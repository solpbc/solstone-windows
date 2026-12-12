// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! A fresh sink for each voice interval. Never join samples across modes or
//! device changes. Use packet time, not delivery time, to trim both edges.

use crate::{invalid, queue::Draft};
use observer_model::{AudioFormat, CaptureChunk, CaptureSink, ScreenFrame, SourceKind};
use std::{io, sync::Mutex};

struct Run {
    at: u64,
    format: AudioFormat,
    data: Vec<u8>,
}

fn stride(f: AudioFormat) -> usize {
    usize::from(f.channels) * usize::from(f.bits_per_sample / 8)
}

impl Run {
    fn end(&self) -> u64 {
        self.at
            + (self.data.len() / stride(self.format)) as u64 * 1_000_000
                / u64::from(self.format.sample_rate_hz)
    }

    fn cut(&self, from: u64, until: u64) -> io::Result<Option<(u64, Vec<i16>)>> {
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
        let mut mono =
            observer_audio::microphone_pcm16(bytes, self.format).map_err(|_| invalid())?;
        // Resampler flush may pad the last frame. Keep only complete samples.
        let n = ((end - first) * 16_000 / rate).min(until.saturating_sub(start) * 16 / 1000);
        mono.truncate(n as usize);
        Ok((!mono.is_empty()).then_some((start, mono)))
    }
}

#[derive(Default)]
struct Packets {
    runs: Vec<Run>,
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
        p.level = (energy / (c.data.len() / size) as f32).sqrt().min(1.);
        p.bytes += c.data.len();
        if !p.new_stream {
            if let Some(last) = p
                .runs
                .last_mut()
                .filter(|r| r.format == format && r.end().abs_diff(at) <= 100)
            {
                last.data.extend(c.data);
                return;
            }
        }
        p.new_stream = false;
        p.runs.push(Run {
            at,
            format,
            data: c.data,
        });
    }
}

impl Microphone {
    pub fn level(&self) -> f32 {
        self.0
            .lock()
            .map(|mut p| std::mem::take(&mut p.level))
            .unwrap_or_default()
    }

    /// Periodic calls are made behind the capture frontier. On mode change
    /// the source is joined first and the cutoff is the input event's time.
    pub fn checkpoint(
        &self,
        draft: &mut Draft,
        origin: u64,
        from: &mut u64,
        cutoff: Option<u64>,
    ) -> io::Result<()> {
        let p = std::mem::take(&mut *self.0.lock().map_err(|_| invalid())?);
        let until = cutoff.unwrap_or(u64::MAX / 32);
        if until < origin || *from < origin {
            return Err(invalid());
        }
        for run in p.runs {
            if let Some((start, samples)) = run.cut(*from, until)? {
                for (i, piece) in samples.chunks(960_000).enumerate() {
                    let at = (start - origin) / 1000 + i as u64 * 60_000;
                    let end = at + piece.len() as u64 / 16;
                    draft.voice(at, piece, end)?;
                }
                *from = start + (samples.len() as u64 * 1000).div_ceil(16);
            }
        }
        if p.failed {
            return Err(invalid());
        }
        if let Some(cut) = cutoff {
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
        let mut from = 0;
        for i in 0..3 {
            mic.emit(CaptureChunk {
                source: SourceKind::Mic,
                seq: i,
                data: vec![1; 320],
                format: Some(fmt(16000)),
                at_us: Some(i * 10_000),
            });
            mic.checkpoint(&mut draft, 0, &mut from, (i == 2).then_some(25_000))
                .unwrap();
        }
        assert_eq!(from, 25_000);
        draft.mode(true, 25).unwrap();
        assert!(draft.voice(25, &[1], 25).is_err());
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
                at: 1000,
                format: fmt(rate),
                data: samples,
            };
            let (start, pcm) = run.cut(11000, 21000).unwrap().unwrap();
            assert_eq!(start, 11000);
            assert_eq!(pcm.len(), 160);
            assert!(pcm.iter().all(|s| *s == 0));
            assert!(run.cut(31000, 32000).unwrap().is_none());
            assert!(run.cut(0, 1000).unwrap().is_none());
        }
        let run = Run {
            at: 0,
            format: fmt(16000),
            data: vec![0; 64],
        };
        assert_eq!(run.cut(0, 1063).unwrap().unwrap().1.len(), 17);
    }
}
