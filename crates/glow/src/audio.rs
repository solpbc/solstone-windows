// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! A fresh sink for each voice interval. Never join samples across modes or
//! device changes. Use packet time, not delivery time, to trim both edges.

use crate::{invalid, queue::Draft};
use observer_model::{AudioFormat, CaptureChunk, CaptureSink, ScreenFrame, SourceKind};
use std::{io, sync::Mutex};

struct Run {
    restart: bool,
    at: u64,
    format: AudioFormat,
    data: Vec<u8>,
}

fn stride(f: AudioFormat) -> usize {
    usize::from(f.channels) * usize::from(f.bits_per_sample / 8)
}

impl Run {
    fn cut(&self, from: u64, until: u64) -> io::Result<Option<(u64, Vec<f32>)>> {
        let rate = u64::from(self.format.sample_rate_hz);
        let frame = stride(self.format);
        let count = (self.data.len() / frame) as u64;
        let first = from
            .saturating_sub(self.at)
            .saturating_mul(rate)
            .div_ceil(1_000_000);
        let end = count.min(until.saturating_sub(self.at).saturating_mul(rate) / 1_000_000);
        if first >= end {
            return Ok(None);
        }
        let start = self.at + (first * 1_000_000).div_ceil(rate);
        let bytes = &self.data[first as usize * frame..end as usize * frame];
        let mono = observer_audio::microphone_mono(bytes, self.format).map_err(|_| invalid())?;
        Ok(Some((start, mono)))
    }
}

#[derive(Default)]
struct Packets {
    runs: Vec<Run>,
    format: Option<AudioFormat>,
    bytes: usize,
    level: f32,
    new_stream: bool,
    failed: bool,
}

#[derive(Default)]
pub struct Microphone(Mutex<Packets>);

impl CaptureSink for Microphone {
    fn emit_screen_frame(&self, _: ScreenFrame) {}
    fn begin_stream(&self) {
        if let Ok(mut p) = self.0.lock() {
            p.new_stream = true;
        }
    }
    fn emit(&self, c: CaptureChunk) {
        if c.source != SourceKind::Mic || c.data.is_empty() {
            return;
        }
        let (Some(at), Some(format)) = (c.at_us, c.format) else {
            return;
        };
        let Ok(mut p) = self.0.lock() else {
            return;
        };
        if p.failed
            || !(8000..=384000).contains(&format.sample_rate_hz)
            || format.channels == 0
            || !matches!(
                (format.bits_per_sample, format.is_float),
                (16, false) | (32, true)
            )
            || !c.data.len().is_multiple_of(stride(format))
            || p.bytes + c.data.len() > 32 * 1024 * 1024
        {
            p.failed = true;
            return;
        }
        let size = usize::from(format.bits_per_sample / 8);
        let energy: f32 = c
            .data
            .chunks_exact(size)
            .map(|b| {
                let x = if format.is_float {
                    f32::from_le_bytes(b.try_into().unwrap())
                } else {
                    i16::from_le_bytes(b.try_into().unwrap()) as f32 / 32768.
                };
                if x.is_finite() {
                    x * x
                } else {
                    0.
                }
            })
            .sum();
        let rms = (energy / (c.data.len() / size) as f32).sqrt().min(1.);
        if rms.is_finite() {
            p.level = p.level.max(rms);
        }
        p.bytes += c.data.len();
        let restart = p.new_stream || p.format != Some(format);
        p.format = Some(format);
        p.new_stream = false;
        p.runs.push(Run {
            restart,
            at,
            format,
            data: c.data,
        });
    }
}

/// Map peak packet RMS and owner sensitivity to the `[0.0, 1.0]` scene voice
/// level using a logarithmic response curve with soft high-end compression.
pub fn voice_level(peak_rms: f32, sensitivity: f32) -> f32 {
    if !peak_rms.is_finite() || !sensitivity.is_finite() || peak_rms <= 0.0 || sensitivity <= 0.0 {
        return 0.0;
    }
    let scaled = peak_rms * sensitivity;
    if !scaled.is_finite() || scaled <= 0.0 {
        return 0.0;
    }
    let signal = (20.0 * scaled.log10() + 56.0) / 38.0;
    if signal <= 0.0 {
        0.0
    } else if signal <= 0.65 {
        signal
    } else {
        (1.0 - 0.35 * (-(signal - 0.65) / 0.35).exp()).clamp(0.0, 1.0)
    }
}

impl Microphone {
    pub fn level(&self, sensitivity: f32) -> f32 {
        let peak = self
            .0
            .lock()
            .map(|mut p| std::mem::take(&mut p.level))
            .unwrap_or_default();
        voice_level(peak, sensitivity)
    }

    /// Periodic calls are made behind the capture frontier. On mode change
    /// the source is joined first and the cutoff is the input event's time.
    pub fn checkpoint(
        &self,
        draft: &mut Draft,
        origin: u64,
        from: u64,
        cutoff: Option<u64>,
    ) -> io::Result<()> {
        let (runs, failed) = {
            let mut p = self.0.lock().map_err(|_| invalid())?;
            p.bytes = 0;
            (std::mem::take(&mut p.runs), p.failed)
        };
        let until = cutoff.unwrap_or(u64::MAX / 32);
        if until < origin || from < origin {
            return Err(invalid());
        }
        // Cut by packet time, then checkpoint one block per actual stream.
        // Never round the resampler phase or the start of the next packet here.
        let mut packets = runs.into_iter().peekable();
        while let Some(packet) = packets.next() {
            let rate = packet.format.sample_rate_hz;
            let restart = packet.restart;
            let mut first = None;
            let mut block = Vec::new();
            let mut current = packet;
            loop {
                if let Some((at, samples)) = current.cut(from, until)? {
                    first.get_or_insert(at);
                    block.extend(samples);
                }
                let Some(next) = packets.next_if(|p| !p.restart) else {
                    break;
                };
                current = next;
            }
            if let Some(start) = first {
                draft.record(start - origin, rate, &block, restart)?;
            }
        }
        if failed {
            return Err(invalid());
        }
        if let Some(cut) = cutoff {
            draft.trim_at(cut - origin)?;
            draft.mode(false, (cut - origin) / 1000)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fmt(rate: u32) -> AudioFormat {
        AudioFormat {
            channels: 1,
            sample_rate_hz: rate,
            bits_per_sample: 16,
            is_float: false,
        }
    }
    #[test]
    fn periodic_drain_keeps_complete_packets_and_final_cut_keeps_the_prefix() {
        let d = tempfile::tempdir().unwrap();
        let mut draft = Draft::start(
            d.path(),
            "00000000-0000-4000-8000-000000000001".into(),
            "2026-12-12T23:59:58.000-07:00".into(),
        )
        .unwrap();
        let mic = Microphone::default();
        let from = 0;
        for i in 0..3 {
            mic.emit(CaptureChunk {
                source: SourceKind::Mic,
                seq: i,
                data: vec![1; 320],
                format: Some(fmt(16000)),
                at_us: Some(i * 10_000),
            });
            mic.checkpoint(&mut draft, 0, from, (i == 2).then_some(25_000))
                .unwrap();
        }
        draft.mode(true, 25).unwrap();
        assert!(draft.voice(25, &[1], 25).is_err());
    }

    #[test]
    fn delayed_packet_at_typing_is_not_saved() {
        let d = tempfile::tempdir().unwrap();
        let mut draft = Draft::start(
            d.path(),
            "00000000-0000-4000-8000-000000000001".into(),
            "2026-12-12T23:59:58.000-07:00".into(),
        )
        .unwrap();
        let mic = Microphone::default();
        for (seq, at) in [0, 10100, 30000].into_iter().enumerate() {
            mic.emit(CaptureChunk {
                source: SourceKind::Mic,
                seq: seq as u64,
                data: vec![seq as u8 + 1; 320],
                format: Some(fmt(16000)),
                at_us: Some(at),
            });
        }
        mic.checkpoint(&mut draft, 0, 0, Some(30000)).unwrap();
        draft.close(3000).unwrap();
        let q = crate::queue::pending(d.path()).unwrap().pop().unwrap();
        let part: serde_json::Value = serde_json::from_slice(&q.next("a").unwrap().bytes).unwrap();
        use base64::Engine;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(part["items"][0]["data"].as_str().unwrap())
            .unwrap();
        assert_eq!(
            &bytes[44..bytes.len() - 28],
            [vec![1; 320], vec![2; 320]].concat()
        );
    }

    #[test]
    fn trim_before_resampling_and_keep_fractional_millisecond() {
        for rate in [16_000, 44_100, 48_000] {
            let n = rate / 100;
            let samples: Vec<u8> = (0..n * 3)
                .flat_map(|i| {
                    if (n..2 * n).contains(&i) {
                        0i16
                    } else {
                        30000i16
                    }
                    .to_le_bytes()
                })
                .collect();
            let run = Run {
                restart: true,
                at: 1000,
                format: fmt(rate),
                data: samples,
            };
            let (start, pcm) = run.cut(11000, 21000).unwrap().unwrap();
            assert_eq!(start, 11000);
            assert_eq!(pcm.len(), n as usize);
            assert!(pcm.iter().all(|s| *s == 0.));
            assert!(run.cut(31000, 32000).unwrap().is_none());
            assert!(run.cut(0, 1000).unwrap().is_none());
        }
        let run = Run {
            restart: true,
            at: 0,
            format: fmt(16000),
            data: vec![0; 64],
        };
        assert_eq!(run.cut(0, 1063).unwrap().unwrap().1.len(), 17);
    }

    #[test]
    fn voice_level_matches_log_response_and_soft_ceiling() {
        for (rms, expected) in [
            (0.002f32, 0.304f32),
            (0.005, 0.514),
            (0.010, 0.671),
            (0.020, 0.791),
            (0.050, 0.885),
            (0.100, 0.927),
        ] {
            let got = voice_level(rms, 3.0);
            assert!(
                (got - expected).abs() < 0.005,
                "rms={rms}: expected ~{expected}, got {got}"
            );
        }
        for (rms, sens) in [
            (0.0, 3.0),
            (-0.1, 3.0),
            (f32::NAN, 3.0),
            (f32::INFINITY, 3.0),
            (0.01, 0.0),
            (0.01, -1.0),
            (0.01, f32::NAN),
            (0.01, f32::INFINITY),
        ] {
            assert_eq!(voice_level(rms, sens), 0.0);
        }
        assert!(voice_level(0.005, 0.5) < voice_level(0.005, 3.0));
        assert!(voice_level(0.005, 3.0) < voice_level(0.005, 8.0));
    }

    #[test]
    fn emit_retains_peak_rms_between_meter_reads_and_resets_after_read() {
        let mic = Microphone::default();
        let loud: Vec<u8> = (0..160).flat_map(|_| 655i16.to_le_bytes()).collect(); // ~0.020 RMS
        let quiet: Vec<u8> = vec![0; 320];
        mic.emit(CaptureChunk {
            source: SourceKind::Mic,
            seq: 0,
            data: loud,
            format: Some(fmt(16000)),
            at_us: Some(0),
        });
        mic.emit(CaptureChunk {
            source: SourceKind::Mic,
            seq: 1,
            data: quiet,
            format: Some(fmt(16000)),
            at_us: Some(10_000),
        });
        let level = mic.level(3.0);
        assert!((level - voice_level(655.0 / 32768.0, 3.0)).abs() < 0.005);
        assert_eq!(mic.level(3.0), 0.0);
    }

    #[test]
    fn checkpoint_preserves_pending_meter_peak_while_draining_audio_and_propagating_failure() {
        let d = tempfile::tempdir().unwrap();
        let mut draft = Draft::start(
            d.path(),
            "00000000-0000-4000-8000-000000000002".into(),
            "2026-12-12T23:59:58.000-07:00".into(),
        )
        .unwrap();
        let mic = Microphone::default();
        let loud: Vec<u8> = (0..160).flat_map(|_| 328i16.to_le_bytes()).collect(); // ~0.010 RMS
        let quiet: Vec<u8> = vec![0; 320];
        mic.emit(CaptureChunk {
            source: SourceKind::Mic,
            seq: 0,
            data: loud,
            format: Some(fmt(16000)),
            at_us: Some(0),
        });
        mic.emit(CaptureChunk {
            source: SourceKind::Mic,
            seq: 1,
            data: quiet,
            format: Some(fmt(16000)),
            at_us: Some(10_000),
        });
        let from = 0;
        mic.checkpoint(&mut draft, 0, from, None).unwrap();
        {
            let p = mic.0.lock().unwrap();
            assert!(p.runs.is_empty());
            assert_eq!(p.bytes, 0);
        }
        let level = mic.level(3.0);
        assert!((level - voice_level(328.0 / 32768.0, 3.0)).abs() < 0.005);
        assert_eq!(mic.level(3.0), 0.0);

        // An invalid packet marks the sink failed; checkpoint drains and returns Err.
        mic.emit(CaptureChunk {
            source: SourceKind::Mic,
            seq: 2,
            data: vec![0; 3], // unaligned for 16-bit mono
            format: Some(fmt(16000)),
            at_us: Some(20_000),
        });
        assert!(mic.checkpoint(&mut draft, 0, from, None).is_err());
    }
}
