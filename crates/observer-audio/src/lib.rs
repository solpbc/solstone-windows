// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Pure seal-time audio transform.

#![forbid(unsafe_code)]

use flacenc::component::BitRepr;
use flacenc::error::Verify;
use flacenc::source::MemSource;
use observer_model::AudioFormat;
use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{
    Async, FixedAsync, Resampler, SincInterpolationParameters, SincInterpolationType,
    WindowFunction,
};
use thiserror::Error;

const TARGET_RATE_HZ: u32 = 16_000;
const OUTPUT_CHANNELS: usize = 2;
const MIN_FLAC_BLOCK_FRAMES: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AudioError {
    #[error("unsupported audio format: {channels} channels, {bits} bits, float={is_float}")]
    UnsupportedFormat {
        channels: u16,
        bits: u16,
        is_float: bool,
    },
    #[error("invalid audio format: sample_rate_hz={sample_rate_hz}, channels={channels}")]
    InvalidFormat { sample_rate_hz: u32, channels: u16 },
    #[error("invalid previous audio mix")]
    InvalidMix,
    #[error("FLAC encode failed: {0}")]
    Encode(String),
    #[error("audio resample failed: {0}")]
    Resample(String),
}

pub fn combine_to_flac(
    mic: Option<(&[u8], AudioFormat)>,
    sys: Option<(&[u8], AudioFormat)>,
) -> Result<Option<Vec<u8>>, AudioError> {
    combine_timed_to_flac(
        mic.map(|(b, f)| (b, f, None)),
        sys.map(|(b, f)| (b, f, None)),
    )
}

pub fn parse_timeline(bytes: &[u8]) -> Vec<(u64, usize)> {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return Vec::new();
    };
    let mut entries = Vec::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        if let (Some(us_str), Some(len_str)) = (parts.next(), parts.next()) {
            if let (Ok(us), Ok(len)) = (us_str.parse::<u64>(), len_str.parse::<usize>()) {
                entries.push((us, len));
            }
        }
    }
    entries
}

pub type TimedSourceInput<'a> = (&'a [u8], AudioFormat, Option<&'a [u8]>);

pub fn combine_timed_to_flac(
    mic: Option<TimedSourceInput<'_>>,
    sys: Option<TimedSourceInput<'_>>,
) -> Result<Option<Vec<u8>>, AudioError> {
    extend_mix(None, mic, sys)
}

fn decode_mix(bytes: &[u8]) -> Result<Vec<i32>, AudioError> {
    let mut reader = claxon::FlacReader::new(bytes).map_err(|_| AudioError::InvalidMix)?;
    let info = reader.streaminfo();
    if info.channels != 2 || info.sample_rate != TARGET_RATE_HZ || info.bits_per_sample != 16 {
        return Err(AudioError::InvalidMix);
    }
    let samples = reader
        .samples()
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| AudioError::InvalidMix)?;
    if samples.is_empty() || info.samples != Some(samples.len() as u64 / 2) {
        return Err(AudioError::InvalidMix);
    }
    Ok(samples)
}

/// Older writers removed microphone PCM first. Verify the remaining track
/// against the entire right channel, including silence after its last sample.
pub fn contains_computer_track(
    bytes: &[u8],
    sys: TimedSourceInput<'_>,
) -> Result<bool, AudioError> {
    let samples = decode_mix(bytes)?;
    let computer = decode_source_timed(sys.0, sys.1, sys.2)?;
    Ok(!computer.is_empty()
        && computer.len() <= samples.len() / 2
        && samples.chunks_exact(2).enumerate().all(|(i, pair)| {
            pair[1] == i32::from(f32_to_i16(computer.get(i).copied().unwrap_or_default()))
        }))
}

/// Continue a previously closed mix when the same aligned window reopens.
/// Already encoded samples retain their exact values. New timestamps are
/// relative to the window, so skip their leading silence and keep real gaps.
pub fn extend_mix(
    previous: Option<&[u8]>,
    mic: Option<TimedSourceInput<'_>>,
    sys: Option<TimedSourceInput<'_>>,
) -> Result<Option<Vec<u8>>, AudioError> {
    let mut samples = previous.map(decode_mix).transpose()?.unwrap_or_default();
    let previous_frames = samples.len() / 2;
    for (channel, input) in [mic, sys].into_iter().enumerate() {
        let Some((bytes, format, timeline)) = input else {
            continue;
        };
        let mono = decode_source_timed(bytes, format, timeline)?;
        let start = timeline
            .and_then(|t| parse_timeline(t).first().copied())
            .map(|(us, _)| (u128::from(us) * u128::from(TARGET_RATE_HZ) / 1_000_000) as usize)
            .unwrap_or_default()
            .min(mono.len());
        let start = if previous_frames == 0 { 0 } else { start };
        let at = start.max(previous_frames);
        let frames = at + mono.len() - start;
        samples.resize(samples.len().max(frames * 2), 0);
        for (i, sample) in mono[start..].iter().enumerate() {
            samples[(at + i) * 2 + channel] = i32::from(f32_to_i16(*sample));
        }
    }
    if samples.is_empty() {
        return Ok(None);
    }
    encode_flac(&samples).map(Some)
}

fn decode_source_timed(
    bytes: &[u8],
    format: AudioFormat,
    timeline: Option<&[u8]>,
) -> Result<Vec<f32>, AudioError> {
    validate_format(format)?;
    let mono = decode_to_mono(bytes, format)?;
    let Some(timeline_bytes) = timeline else {
        return resample_to_16k(mono, format.sample_rate_hz);
    };

    let entries = parse_timeline(timeline_bytes);
    if entries.is_empty() {
        return resample_to_16k(mono, format.sample_rate_hz);
    }

    let channels = format.channels as usize;
    let bytes_per_sample = (format.bits_per_sample / 8) as usize;
    let frame_size = channels * bytes_per_sample;
    if frame_size == 0 {
        return resample_to_16k(mono, format.sample_rate_hz);
    }

    let mut placed = Vec::<f32>::new();
    let mut byte_offset: usize = 0;

    for (start_us, pcm_len) in entries {
        let chunk_bytes_len = pcm_len.min(bytes.len().saturating_sub(byte_offset));
        let chunk_frames = chunk_bytes_len / frame_size;
        let mono_offset = byte_offset / frame_size;
        if mono_offset >= mono.len() {
            break;
        }
        let end_mono = (mono_offset + chunk_frames).min(mono.len());
        let chunk_mono = &mono[mono_offset..end_mono];
        byte_offset += chunk_bytes_len;

        let mut target_sample =
            ((start_us as u128 * format.sample_rate_hz as u128) / 1_000_000) as usize;
        if target_sample < placed.len() {
            target_sample = placed.len();
        }
        if target_sample > placed.len() {
            placed.resize(target_sample, 0.0);
        }
        placed.extend_from_slice(chunk_mono);
    }

    let remaining_bytes = bytes.len().saturating_sub(byte_offset);
    let remaining_frames = remaining_bytes / frame_size;
    let mono_offset = byte_offset / frame_size;
    if mono_offset < mono.len() && remaining_frames > 0 {
        let end_mono = (mono_offset + remaining_frames).min(mono.len());
        placed.extend_from_slice(&mono[mono_offset..end_mono]);
    }

    resample_to_16k(placed, format.sample_rate_hz)
}

fn validate_format(format: AudioFormat) -> Result<(), AudioError> {
    if format.sample_rate_hz == 0 || format.channels == 0 {
        return Err(AudioError::InvalidFormat {
            sample_rate_hz: format.sample_rate_hz,
            channels: format.channels,
        });
    }
    match (format.is_float, format.bits_per_sample) {
        (false, 16) | (true, 32) => Ok(()),
        _ => Err(AudioError::UnsupportedFormat {
            channels: format.channels,
            bits: format.bits_per_sample,
            is_float: format.is_float,
        }),
    }
}

/// Mix on the input clock. Resample once, after the recording is complete.
pub fn microphone_mono(bytes: &[u8], format: AudioFormat) -> Result<Vec<f32>, AudioError> {
    validate_format(format)?;
    decode_to_mono(bytes, format)
}

fn microphone_resampler(sample_rate_hz: u32) -> Result<Async<f32>, AudioError> {
    let params = SincInterpolationParameters {
        sinc_len: 256,
        f_cutoff: 0.95,
        oversampling_factor: 128,
        interpolation: SincInterpolationType::Cubic,
        window: WindowFunction::BlackmanHarris2,
    };
    Async::<f32>::new_sinc(
        TARGET_RATE_HZ as f64 / sample_rate_hz as f64,
        1.0,
        &params,
        1024,
        1,
        FixedAsync::Input,
    )
    .map_err(|err| AudioError::Resample(err.to_string()))
}

/// Read only the committed mono prefix. Keep filter state and fractional
/// phase through both disk checkpoints and upload boundaries.
pub fn microphone_pcm16(
    mut source: impl std::io::Read,
    frames: u64,
    rate: u32,
    mut emit: impl FnMut(&[i16]) -> std::io::Result<()>,
) -> std::io::Result<()> {
    use std::io::Error;
    if !(8000..=384000).contains(&rate) {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    let mut remaining = frames
        .checked_mul(u64::from(TARGET_RATE_HZ))
        .ok_or(std::io::ErrorKind::InvalidData)?
        / u64::from(rate);
    let mut converter = (rate != TARGET_RATE_HZ)
        .then(|| microphone_resampler(rate))
        .transpose()
        .map_err(Error::other)?;
    let mut skip = converter.as_ref().map_or(0, |c| c.output_delay());
    let mut output = vec![0f32; converter.as_ref().map_or(0, |c| c.output_frames_max())];
    let mut left = frames;
    let mut minute = Vec::with_capacity(960_000);
    while remaining > 0 {
        let n = left.min(1024) as usize;
        let mut bytes = [0u8; 4096];
        source.read_exact(&mut bytes[..n * 4])?;
        left -= n as u64;
        let input: [f32; 1024] = std::array::from_fn(|i| {
            f32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap())
        });
        let samples = if let Some(c) = converter.as_mut() {
            let capacity = output.len();
            let input = InterleavedSlice::new(&input[..], 1, input.len()).map_err(Error::other)?;
            let mut adapter =
                InterleavedSlice::new_mut(&mut output, 1, capacity).map_err(Error::other)?;
            let (_, written) = c
                .process_into_buffer(&input, &mut adapter, None)
                .map_err(Error::other)?;
            &output[..written]
        } else {
            &input[..n]
        };
        let drop = skip.min(samples.len());
        skip -= drop;
        for &sample in samples[drop..].iter().take(remaining as usize) {
            minute.push((sample * 32768.).round() as i16);
            remaining -= 1;
            if minute.len() == 960_000 {
                emit(&minute)?;
                minute.clear();
            }
        }
    }
    if !minute.is_empty() {
        emit(&minute)?;
    }
    Ok(())
}

fn decode_to_mono(bytes: &[u8], format: AudioFormat) -> Result<Vec<f32>, AudioError> {
    let channels = format.channels as usize;
    let bytes_per_sample = (format.bits_per_sample / 8) as usize;
    let frame_size =
        channels
            .checked_mul(bytes_per_sample)
            .ok_or(AudioError::UnsupportedFormat {
                channels: format.channels,
                bits: format.bits_per_sample,
                is_float: format.is_float,
            })?;
    let usable_len = bytes.len() / frame_size * frame_size;
    let frame_count = usable_len / frame_size;
    let mut mono = Vec::with_capacity(frame_count);

    for frame in bytes[..usable_len].chunks_exact(frame_size) {
        let mut sum = 0.0f32;
        for channel in 0..channels {
            let offset = channel * bytes_per_sample;
            let sample = if format.is_float {
                f32::from_le_bytes([
                    frame[offset],
                    frame[offset + 1],
                    frame[offset + 2],
                    frame[offset + 3],
                ])
            } else {
                i16::from_le_bytes([frame[offset], frame[offset + 1]]) as f32 / 32768.0
            };
            sum += sample;
        }
        mono.push(sum / channels as f32);
    }

    Ok(mono)
}

fn resample_to_16k(input: Vec<f32>, sample_rate_hz: u32) -> Result<Vec<f32>, AudioError> {
    if sample_rate_hz == TARGET_RATE_HZ || input.is_empty() {
        return Ok(input);
    }

    let mut resampler = microphone_resampler(sample_rate_hz)?;
    let output_frames = resampler.process_all_needed_output_len(input.len());
    let input_adapter = InterleavedSlice::new(&input, 1, input.len())
        .map_err(|err| AudioError::Resample(err.to_string()))?;
    let mut output = vec![0.0; output_frames];
    let mut output_adapter = InterleavedSlice::new_mut(&mut output, 1, output_frames)
        .map_err(|err| AudioError::Resample(err.to_string()))?;
    let (_, written) = resampler
        .process_all_into_buffer(&input_adapter, &mut output_adapter, input.len(), None)
        .map_err(|err| AudioError::Resample(err.to_string()))?;
    output.truncate(written);
    Ok(output)
}

fn f32_to_i16(sample: f32) -> i16 {
    if !sample.is_finite() {
        return 0;
    }
    (sample.clamp(-1.0, 1.0) * 32767.0).round() as i16
}

fn encode_flac(samples: &[i32]) -> Result<Vec<u8>, AudioError> {
    let config = flacenc::config::Encoder::default()
        .into_verified()
        .map_err(|err| AudioError::Encode(format!("{err:?}")))?;
    let frame_count = samples.len() / OUTPUT_CHANNELS;
    let mut padded;
    let encode_samples = if (1..MIN_FLAC_BLOCK_FRAMES).contains(&frame_count) {
        padded = samples.to_vec();
        padded.resize(MIN_FLAC_BLOCK_FRAMES * OUTPUT_CHANNELS, 0);
        padded.as_slice()
    } else {
        samples
    };
    let source =
        MemSource::from_samples(encode_samples, OUTPUT_CHANNELS, 16, TARGET_RATE_HZ as usize);
    let stream = flacenc::encode_with_fixed_block_size(&config, source, config.block_size)
        .map_err(|err| AudioError::Encode(err.to_string()))?;
    let mut sink = flacenc::bitsink::ByteSink::new();
    stream
        .write(&mut sink)
        .map_err(|err| AudioError::Encode(err.to_string()))?;
    Ok(sink.as_slice().to_vec())
}

pub fn flac_duration_secs(flac: &[u8]) -> Option<f64> {
    if flac.len() < 42 || &flac[0..4] != b"fLaC" || (flac[4] & 0x7f) != 0 {
        return None;
    }

    let field = u64::from_be_bytes(flac[18..26].try_into().ok()?);
    let rate = (field >> 44) & 0xF_FFFF;
    let total = field & 0xF_FFFF_FFFF;
    if rate == 0 || total == 0 {
        return None;
    }

    Some(total as f64 / rate as f64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use claxon::FlacReader;
    use std::f32::consts::TAU;
    use std::io::Cursor;

    fn i16_format(sample_rate_hz: u32, channels: u16) -> AudioFormat {
        AudioFormat {
            sample_rate_hz,
            channels,
            bits_per_sample: 16,
            is_float: false,
        }
    }

    fn f32_format(sample_rate_hz: u32, channels: u16) -> AudioFormat {
        AudioFormat {
            sample_rate_hz,
            channels,
            bits_per_sample: 32,
            is_float: true,
        }
    }

    fn i16_bytes(samples: &[i16]) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(samples.len() * 2);
        for sample in samples {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        bytes
    }

    fn f32_bytes(samples: &[f32]) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(samples.len() * 4);
        for sample in samples {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        bytes
    }

    fn decode(bytes: &[u8]) -> (u32, u32, u32, Vec<i32>) {
        let mut reader = FlacReader::new(Cursor::new(bytes)).unwrap();
        let info = reader.streaminfo();
        let sample_rate = info.sample_rate;
        let channels = info.channels;
        let bits_per_sample = info.bits_per_sample;
        let samples = reader
            .samples()
            .collect::<Result<Vec<i32>, claxon::Error>>()
            .unwrap();
        (sample_rate, channels, bits_per_sample, samples)
    }

    fn left(samples: &[i32]) -> Vec<i32> {
        samples.chunks_exact(2).map(|frame| frame[0]).collect()
    }

    fn right(samples: &[i32]) -> Vec<i32> {
        samples.chunks_exact(2).map(|frame| frame[1]).collect()
    }

    #[test]
    fn flac_duration_reads_streaminfo_total_samples() {
        let pcm = i16_bytes(&[1000; 32_000]);
        let flac = combine_to_flac(Some((&pcm, i16_format(16_000, 1))), None)
            .unwrap()
            .unwrap();

        let duration = flac_duration_secs(&flac).unwrap();

        assert!((duration - 2.0).abs() < f64::EPSILON);
    }

    #[test]
    fn flac_duration_uses_padded_count_for_sub_minimum_block() {
        let pcm = i16_bytes(&[1000]);
        let flac = combine_to_flac(Some((&pcm, i16_format(16_000, 1))), None)
            .unwrap()
            .unwrap();

        let duration = flac_duration_secs(&flac).unwrap();

        assert!((duration - (16.0 / 16_000.0)).abs() < f64::EPSILON);
    }

    #[test]
    fn flac_duration_rejects_invalid_or_truncated_input() {
        assert_eq!(flac_duration_secs(b"XXXX"), None);
        assert_eq!(flac_duration_secs(&[0; 41]), None);
    }

    #[test]
    fn ac2_encodes_flac_that_decodes_to_16k_stereo_16_bit() {
        let pcm = i16_bytes(&[1000; 16]);
        let flac = combine_to_flac(Some((&pcm, i16_format(16_000, 1))), None)
            .unwrap()
            .unwrap();

        let (rate, channels, bits, samples) = decode(&flac);

        assert_eq!(rate, 16_000);
        assert_eq!(channels, 2);
        assert_eq!(bits, 16);
        assert_eq!(samples.len(), 32);
    }

    #[test]
    fn encodes_sub_minimum_block_audio_as_valid_flac() {
        let mic = i16_bytes(&[1000]);
        let sys = i16_bytes(&[-2000]);
        let flac = combine_to_flac(
            Some((&mic, i16_format(16_000, 1))),
            Some((&sys, i16_format(16_000, 1))),
        )
        .unwrap()
        .unwrap();

        let (_, _, _, samples) = decode(&flac);

        assert_eq!(samples.len(), MIN_FLAC_BLOCK_FRAMES * OUTPUT_CHANNELS);
        assert!((samples[0] - 1000).abs() <= 1);
        assert!((samples[1] + 2000).abs() <= 1);
        assert!(left(&samples)[1..].iter().all(|sample| *sample == 0));
        assert!(right(&samples)[1..].iter().all(|sample| *sample == 0));
    }

    #[test]
    fn ac3_channel_zero_is_mic_and_channel_one_is_system() {
        let mic = i16_bytes(&[16_384; 16]);
        let sys = i16_bytes(&[-16_384; 16]);
        let flac = combine_to_flac(
            Some((&mic, i16_format(16_000, 1))),
            Some((&sys, i16_format(16_000, 1))),
        )
        .unwrap()
        .unwrap();

        let (_, _, _, samples) = decode(&flac);

        for frame in samples.chunks_exact(2) {
            assert!((frame[0] - 16_384).abs() <= 1);
            assert!((frame[1] + 16_384).abs() <= 1);
        }
    }

    #[test]
    fn ac4_resamples_48000_and_44100_to_about_16000_frames() {
        for rate in [48_000, 44_100] {
            let input = vec![0.25; rate as usize];
            let bytes = f32_bytes(&input);
            let flac = combine_to_flac(Some((&bytes, f32_format(rate, 1))), None)
                .unwrap()
                .unwrap();

            let (_, _, _, samples) = decode(&flac);
            let frames = samples.len() / 2;
            assert!(
                (15_900..=16_100).contains(&frames),
                "{rate} Hz produced {frames} frames"
            );
        }
    }

    #[test]
    fn ac4_sinc_resampler_filters_above_target_nyquist() {
        let rate = 48_000;
        let tone = 12_000.0;
        let input: Vec<f32> = (0..rate)
            .map(|n| (TAU * tone * n as f32 / rate as f32).sin())
            .collect();
        let bytes = f32_bytes(&input);
        let flac = combine_to_flac(Some((&bytes, f32_format(rate, 1))), None)
            .unwrap()
            .unwrap();

        let (_, _, _, samples) = decode(&flac);
        let left = left(&samples);
        let rms = (left
            .iter()
            .map(|sample| (*sample as f32) * (*sample as f32))
            .sum::<f32>()
            / left.len() as f32)
            .sqrt();
        assert!(rms < 2500.0, "rms was {rms}");
    }

    #[test]
    fn ac5_downmixes_multichannel_before_resampling() {
        let pcm = i16_bytes(&[10_000, -10_000].repeat(16));
        let flac = combine_to_flac(Some((&pcm, i16_format(16_000, 2))), None)
            .unwrap()
            .unwrap();

        let (_, _, _, samples) = decode(&flac);

        assert!(left(&samples).iter().all(|sample| sample.abs() <= 1));
    }

    #[test]
    fn ac6_rejects_unsupported_integer_formats() {
        for bits in [24, 32] {
            let err = combine_to_flac(
                Some((
                    &[0; 16],
                    AudioFormat {
                        sample_rate_hz: 16_000,
                        channels: 1,
                        bits_per_sample: bits,
                        is_float: false,
                    },
                )),
                None,
            )
            .unwrap_err();

            assert!(matches!(err, AudioError::UnsupportedFormat { bits: b, .. } if b == bits));
        }
    }

    #[test]
    fn ac7_pads_shorter_or_absent_source_with_zeroes() {
        let mic = i16_bytes(&[1000; 20]);
        let sys = i16_bytes(&[-1000; 16]);
        let flac = combine_to_flac(
            Some((&mic, i16_format(16_000, 1))),
            Some((&sys, i16_format(16_000, 1))),
        )
        .unwrap()
        .unwrap();
        let (_, _, _, samples) = decode(&flac);

        assert_eq!(samples.len(), 40);
        assert_eq!(&right(&samples)[16..], &[0, 0, 0, 0]);

        let flac = combine_to_flac(Some((&mic, i16_format(16_000, 1))), None)
            .unwrap()
            .unwrap();
        let (_, _, _, samples) = decode(&flac);
        assert!(right(&samples).iter().all(|sample| *sample == 0));
        assert!(left(&samples).iter().any(|sample| *sample != 0));
    }

    #[test]
    fn ac8_drops_partial_frame_and_clamps_float_samples() {
        let mut partial = i16_bytes(&[1000; 16]);
        partial.push(0x7f);
        let flac = combine_to_flac(Some((&partial, i16_format(16_000, 1))), None)
            .unwrap()
            .unwrap();
        let (_, _, _, samples) = decode(&flac);
        assert_eq!(samples.len(), 32);

        let mut float_samples = vec![0.0; 16];
        float_samples[0] = 2.0;
        float_samples[1] = -2.0;
        let floats = f32_bytes(&float_samples);
        let flac = combine_to_flac(Some((&floats, f32_format(16_000, 1))), None)
            .unwrap()
            .unwrap();
        let (_, _, _, samples) = decode(&flac);
        assert_eq!(&left(&samples)[..2], &[32_767, -32_767]);
    }

    #[test]
    fn ac12_no_sources_returns_none() {
        assert_eq!(combine_to_flac(None, None).unwrap(), None);
    }

    #[test]
    fn empty_or_sub_frame_pcm_returns_none_without_empty_flac() {
        assert_eq!(
            combine_to_flac(Some((&[], i16_format(16_000, 1))), None).unwrap(),
            None
        );
        assert_eq!(
            combine_to_flac(Some((&[0x7f], i16_format(16_000, 1))), None).unwrap(),
            None
        );
        assert_eq!(
            combine_to_flac(None, Some((&[1, 2, 3], f32_format(48_000, 1)))).unwrap(),
            None
        );
    }

    #[test]
    fn deterministic_for_identical_inputs() {
        let mic = i16_bytes(&[1, 2, 3, 4, 5, 6, 7, 8].repeat(2));
        let first = combine_to_flac(Some((&mic, i16_format(16_000, 1))), None)
            .unwrap()
            .unwrap();
        let second = combine_to_flac(Some((&mic, i16_format(16_000, 1))), None)
            .unwrap()
            .unwrap();

        assert_eq!(first, second);
    }

    #[test]
    fn mic_samples_start_later_stay_at_offset() {
        let sys_pcm = i16_bytes(&[1000; 1600]);
        let mic_pcm = i16_bytes(&[2000; 1600]);
        let sys_timeline = b"0 3200\n";
        let mic_timeline = b"100000 3200\n"; // 100ms = 1600 samples at 16kHz

        let flac = combine_timed_to_flac(
            Some((&mic_pcm, i16_format(16_000, 1), Some(mic_timeline))),
            Some((&sys_pcm, i16_format(16_000, 1), Some(sys_timeline))),
        )
        .unwrap()
        .unwrap();

        let (_, _, _, samples) = decode(&flac);
        let l = left(&samples);
        let r = right(&samples);

        assert_eq!(l.len(), 3200);
        // Mic was silent for first 1600 samples, then active at offset 1600
        assert!(l[..1600].iter().all(|s| *s == 0));
        assert!(l[1600..3200].iter().all(|s| *s == 2000));

        // System audio active for first 1600 samples, then silent
        assert!(r[..1600].iter().all(|s| *s == 1000));
        assert!(r[1600..3200].iter().all(|s| *s == 0));
    }

    #[test]
    fn audio_gap_stays_silent() {
        let pcm = i16_bytes(&[1000; 320]); // two chunks of 160 samples each (320 bytes each)
                                           // chunk 1 at 0 (160 samples = 10ms), chunk 2 at 100ms (1600 samples)
        let timeline = b"0 320\n100000 320\n";

        let flac = combine_timed_to_flac(None, Some((&pcm, i16_format(16_000, 1), Some(timeline))))
            .unwrap()
            .unwrap();

        let (_, _, _, samples) = decode(&flac);
        let r = right(&samples);

        assert_eq!(r.len(), 1760);
        assert!(r[..160].iter().all(|s| *s == 1000));
        // Gap between 160 and 1600 is silent
        assert!(r[160..1600].iter().all(|s| *s == 0));
        assert!(r[1600..1760].iter().all(|s| *s == 1000));
    }

    #[test]
    fn simultaneous_zero_offset_keeps_channels() {
        let mic_pcm = i16_bytes(&[3000; 160]);
        let sys_pcm = i16_bytes(&[4000; 160]);
        let timeline = b"0 320\n";

        let flac = combine_timed_to_flac(
            Some((&mic_pcm, i16_format(16_000, 1), Some(timeline))),
            Some((&sys_pcm, i16_format(16_000, 1), Some(timeline))),
        )
        .unwrap()
        .unwrap();

        let (_, _, _, samples) = decode(&flac);
        let l = left(&samples);
        let r = right(&samples);

        assert_eq!(l[0], 3000);
        assert_eq!(r[0], 4000);
    }

    #[test]
    fn none_timeline_seals_through_combine_to_flac() {
        let mic_pcm = i16_bytes(&[1000; 160]);
        let sys_pcm = i16_bytes(&[2000; 160]);

        let flac_legacy = combine_to_flac(
            Some((&mic_pcm, i16_format(16_000, 1))),
            Some((&sys_pcm, i16_format(16_000, 1))),
        )
        .unwrap()
        .unwrap();

        let flac_timed = combine_timed_to_flac(
            Some((&mic_pcm, i16_format(16_000, 1), None)),
            Some((&sys_pcm, i16_format(16_000, 1), None)),
        )
        .unwrap()
        .unwrap();

        assert_eq!(flac_legacy, flac_timed);
    }
}
