// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Pure RGBA8/BGRA8 to NV12 conversion.

#![forbid(unsafe_code)]

use observer_model::{ScreenFrame, ScreenPixelFormat};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nv12Frame {
    pub width: u32,
    pub height: u32,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum Nv12Error {
    #[error("NV12 requires nonzero even dimensions, got {width}x{height}")]
    InvalidDimensions { width: u32, height: u32 },
    #[error("screen frame buffer length mismatch: expected {expected} bytes, got {actual}")]
    BufferLengthMismatch { expected: usize, actual: usize },
}

// Pinned Rust 1.96 flags the explicit `% 2` parity guard as manual_is_multiple_of;
// keep the direct modulo check (behavior-identical) rather than edit product logic.
#[allow(clippy::manual_is_multiple_of)]
pub fn rgba_or_bgra_to_nv12(frame: &ScreenFrame) -> Result<Nv12Frame, Nv12Error> {
    let mut bytes = Vec::new();
    let (width, height) = rgba_or_bgra_to_nv12_into(frame, &mut bytes)?;
    Ok(Nv12Frame {
        width,
        height,
        bytes,
    })
}

/// Convert an RGBA8/BGRA8 frame into NV12 inside `dst`, reusing its capacity
/// across frames. Leaves `dst` untouched on error.
#[allow(clippy::manual_is_multiple_of)]
pub fn rgba_or_bgra_to_nv12_into(
    frame: &ScreenFrame,
    dst: &mut Vec<u8>,
) -> Result<(u32, u32), Nv12Error> {
    let width = frame.width;
    let height = frame.height;
    if width == 0 || height == 0 || width % 2 != 0 || height % 2 != 0 {
        return Err(Nv12Error::InvalidDimensions { width, height });
    }

    let pixel_count = (width as usize)
        .checked_mul(height as usize)
        .ok_or(Nv12Error::InvalidDimensions { width, height })?;
    let expected = pixel_count
        .checked_mul(4)
        .ok_or(Nv12Error::InvalidDimensions { width, height })?;
    if frame.pixels.len() != expected {
        return Err(Nv12Error::BufferLengthMismatch {
            expected,
            actual: frame.pixels.len(),
        });
    }

    let y_len = pixel_count;
    let uv_len = pixel_count / 2;
    let total = y_len + uv_len;
    dst.resize(total, 0);

    let width_usize = width as usize;
    let height_usize = height as usize;
    let (y_plane, uv_plane) = dst.split_at_mut(y_len);

    match frame.pixel_format {
        ScreenPixelFormat::Rgba8 => {
            convert_single_pass::<0, 2>(
                &frame.pixels,
                y_plane,
                uv_plane,
                width_usize,
                height_usize,
            );
        }
        ScreenPixelFormat::Bgra8 => {
            convert_single_pass::<2, 0>(
                &frame.pixels,
                y_plane,
                uv_plane,
                width_usize,
                height_usize,
            );
        }
    }

    Ok((width, height))
}

/// Single-pass row-pair conversion reading each source pixel once for both Y
/// and 2x2 averaged UV while preserving the exact BT.601 f32 dot-product order.
fn convert_single_pass<const R_OFF: usize, const B_OFF: usize>(
    pixels: &[u8],
    y_plane: &mut [u8],
    uv_plane: &mut [u8],
    width: usize,
    height: usize,
) {
    let row_bytes = width * 4;
    let half_h = height / 2;
    let half_w = width / 2;

    for y_pair in 0..half_h {
        let y0 = y_pair * 2;
        let src0 = &pixels[y0 * row_bytes..(y0 + 1) * row_bytes];
        let src1 = &pixels[(y0 + 1) * row_bytes..(y0 + 2) * row_bytes];
        let (y_row0, y_rest) = y_plane[y0 * width..(y0 + 2) * width].split_at_mut(width);
        let y_row1 = y_rest;
        let uv_row = &mut uv_plane[y_pair * width..(y_pair + 1) * width];

        for x_pair in 0..half_w {
            let x = x_pair * 2;
            let px0 = x_pair * 8;
            let px1 = px0 + 4;

            let r00 = src0[px0 + R_OFF];
            let g00 = src0[px0 + 1];
            let b00 = src0[px0 + B_OFF];

            let r01 = src0[px1 + R_OFF];
            let g01 = src0[px1 + 1];
            let b01 = src0[px1 + B_OFF];

            let r10 = src1[px0 + R_OFF];
            let g10 = src1[px0 + 1];
            let b10 = src1[px0 + B_OFF];

            let r11 = src1[px1 + R_OFF];
            let g11 = src1[px1 + 1];
            let b11 = src1[px1 + B_OFF];

            y_row0[x] = luma(r00, g00, b00);
            y_row0[x + 1] = luma(r01, g01, b01);
            y_row1[x] = luma(r10, g10, b10);
            y_row1[x + 1] = luma(r11, g11, b11);

            let r_sum = r00 as u16 + r01 as u16 + r10 as u16 + r11 as u16;
            let g_sum = g00 as u16 + g01 as u16 + g10 as u16 + g11 as u16;
            let b_sum = b00 as u16 + b01 as u16 + b10 as u16 + b11 as u16;

            let r = (r_sum as f32) / 4.0;
            let g = (g_sum as f32) / 4.0;
            let b = (b_sum as f32) / 4.0;
            uv_row[x] = chroma_u(r, g, b);
            uv_row[x + 1] = chroma_v(r, g, b);
        }
    }
}

#[inline(always)]
fn luma(r: u8, g: u8, b: u8) -> u8 {
    clamp_round(
        16.0 + 0.257 * r as f32 + 0.504 * g as f32 + 0.098 * b as f32,
        16,
        235,
    )
}

#[inline(always)]
fn chroma_u(r: f32, g: f32, b: f32) -> u8 {
    clamp_round(128.0 - 0.148 * r - 0.291 * g + 0.439 * b, 16, 240)
}

#[inline(always)]
fn chroma_v(r: f32, g: f32, b: f32) -> u8 {
    clamp_round(128.0 + 0.439 * r - 0.368 * g - 0.071 * b, 16, 240)
}

#[inline(always)]
fn clamp_round(value: f32, min: u8, max: u8) -> u8 {
    // Domain for BT.601 Y/U/V is strictly non-negative ([15.x, 240.x]); adding
    // 0.5 and truncating matches f32::round() half-away-from-zero across the
    // entire [16.0, 240.0] range without invoking libm roundf.
    ((value + 0.5_f32) as i32).clamp(min as i32, max as i32) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use observer_model::normalize_even;
    use std::sync::Arc;

    fn frame(
        width: u32,
        height: u32,
        pixel_format: ScreenPixelFormat,
        pixels: Vec<u8>,
    ) -> ScreenFrame {
        ScreenFrame {
            seq: 0,
            arrival_100ns: 0,
            width,
            height,
            pixel_format,
            pixels: Arc::from(pixels),
        }
    }

    fn solid_rgba(r: u8, g: u8, b: u8) -> ScreenFrame {
        let mut pixels = Vec::new();
        for _ in 0..4 {
            pixels.extend_from_slice(&[r, g, b, 255]);
        }
        frame(2, 2, ScreenPixelFormat::Rgba8, pixels)
    }

    fn rgba_gradient(width: u32, height: u32) -> ScreenFrame {
        let mut pixels = Vec::with_capacity(width as usize * height as usize * 4);
        for y in 0..height as usize {
            for x in 0..width as usize {
                pixels.extend_from_slice(&[
                    x as u8,
                    y as u8,
                    (x as u8).wrapping_mul(31).wrapping_add(y as u8),
                    255,
                ]);
            }
        }
        frame(width, height, ScreenPixelFormat::Rgba8, pixels)
    }

    #[test]
    fn normalized_odd_height_rgba_converts_to_nv12() {
        let input = rgba_gradient(4, 3);
        let normalized = normalize_even(&input);

        assert!(rgba_or_bgra_to_nv12(&normalized).is_ok());
    }

    #[test]
    fn normalized_odd_width_rgba_converts_to_nv12() {
        let input = rgba_gradient(3, 4);
        let normalized = normalize_even(&input);

        assert!(rgba_or_bgra_to_nv12(&normalized).is_ok());
    }

    #[test]
    fn solid_colors_match_bt601_limited_range() {
        let cases = [
            (solid_rgba(0, 0, 0), 16, 128, 128),
            (solid_rgba(255, 255, 255), 235, 128, 128),
            (solid_rgba(255, 0, 0), 82, 90, 240),
            (solid_rgba(0, 255, 0), 145, 54, 34),
            (solid_rgba(0, 0, 255), 41, 240, 110),
        ];

        for (input, expected_y, expected_u, expected_v) in cases {
            let out = rgba_or_bgra_to_nv12(&input).unwrap();
            assert_eq!(&out.bytes[..4], &[expected_y; 4]);
            assert_eq!(out.bytes[4], expected_u);
            assert_eq!(out.bytes[5], expected_v);
        }
    }

    #[test]
    fn checker_gradient_sets_expected_luma_and_chroma() {
        let input = frame(
            2,
            2,
            ScreenPixelFormat::Rgba8,
            vec![
                0, 0, 0, 255, // black
                255, 255, 255, 255, // white
                255, 0, 0, 255, // red
                0, 0, 255, 255, // blue
            ],
        );
        let out = rgba_or_bgra_to_nv12(&input).unwrap();

        assert_eq!(&out.bytes[..4], &[16, 235, 82, 41]);
        assert!((out.bytes[4] as i16 - 147).abs() <= 1);
        assert!((out.bytes[5] as i16 - 151).abs() <= 1);
    }

    #[test]
    fn rgba_and_bgra_byte_order_guard_changes_uv() {
        let rgba_red = solid_rgba(255, 0, 0);
        let bgra_blue = frame(2, 2, ScreenPixelFormat::Bgra8, [255, 0, 0, 255].repeat(4));

        let rgba = rgba_or_bgra_to_nv12(&rgba_red).unwrap();
        let bgra = rgba_or_bgra_to_nv12(&bgra_blue).unwrap();

        assert_eq!(&rgba.bytes[4..6], &[90, 240]);
        assert_eq!(&bgra.bytes[4..6], &[240, 110]);
    }

    #[test]
    fn uv_interleave_order_guard_rejects_swapped_planes() {
        let out = rgba_or_bgra_to_nv12(&solid_rgba(255, 0, 0)).unwrap();

        assert_eq!(out.bytes[4], 90);
        assert_eq!(out.bytes[5], 240);
        assert_ne!(&out.bytes[4..6], &[240, 90]);
    }

    fn reference_two_pass_nv12(frame: &ScreenFrame) -> Vec<u8> {
        let width = frame.width as usize;
        let height = frame.height as usize;
        let y_len = width * height;
        let uv_len = y_len / 2;
        let mut bytes = vec![0u8; y_len + uv_len];
        let ref_clamp = |value: f32, min: u8, max: u8| -> u8 {
            (value.round() as i32).clamp(min as i32, max as i32) as u8
        };
        let rgb = |x: usize, y: usize| -> (u8, u8, u8) {
            let i = (y * width + x) * 4;
            match frame.pixel_format {
                ScreenPixelFormat::Rgba8 => {
                    (frame.pixels[i], frame.pixels[i + 1], frame.pixels[i + 2])
                }
                ScreenPixelFormat::Bgra8 => {
                    (frame.pixels[i + 2], frame.pixels[i + 1], frame.pixels[i])
                }
            }
        };
        for y in 0..height {
            for x in 0..width {
                let (r, g, b) = rgb(x, y);
                bytes[y * width + x] = ref_clamp(
                    16.0 + 0.257 * r as f32 + 0.504 * g as f32 + 0.098 * b as f32,
                    16,
                    235,
                );
            }
        }
        for y in (0..height).step_by(2) {
            for x in (0..width).step_by(2) {
                let mut r_sum = 0u16;
                let mut g_sum = 0u16;
                let mut b_sum = 0u16;
                for dy in 0..2 {
                    for dx in 0..2 {
                        let (r, g, b) = rgb(x + dx, y + dy);
                        r_sum += r as u16;
                        g_sum += g as u16;
                        b_sum += b as u16;
                    }
                }
                let r = (r_sum as f32) / 4.0;
                let g = (g_sum as f32) / 4.0;
                let b = (b_sum as f32) / 4.0;
                let uv_index = y_len + (y / 2) * width + x;
                bytes[uv_index] = ref_clamp(128.0 - 0.148 * r - 0.291 * g + 0.439 * b, 16, 240);
                bytes[uv_index + 1] = ref_clamp(128.0 + 0.439 * r - 0.368 * g - 0.071 * b, 16, 240);
            }
        }
        bytes
    }

    #[test]
    fn clamp_round_matches_f32_round_at_every_half_integer_ulp_boundary() {
        for n in 15..=240 {
            let half = n as f32 + 0.5_f32;
            let bits = half.to_bits();
            for delta in -4i32..=4i32 {
                let v = f32::from_bits(bits.wrapping_add_signed(delta));
                let expected = (v.round() as i32).clamp(16, 240) as u8;
                let actual = clamp_round(v, 16, 240);
                assert_eq!(
                    actual,
                    expected,
                    "mismatch at n={n}, delta={delta}, v={v:?} ({:#010x})",
                    v.to_bits()
                );
            }
        }
    }

    #[test]
    fn single_pass_nv12_is_bit_identical_to_two_pass_reference() {
        let edge_triples = [
            (0u8, 240u8, 230u8),
            (0, 0, 0),
            (255, 255, 255),
            (255, 0, 0),
            (0, 255, 0),
            (0, 0, 255),
            (127, 128, 129),
            (1, 2, 3),
        ];

        for fmt in [ScreenPixelFormat::Rgba8, ScreenPixelFormat::Bgra8] {
            for (r, g, b) in edge_triples {
                let px = [r, g, b, 255].repeat(4);
                let input = frame(2, 2, fmt, px);
                let mut dst = Vec::new();
                assert_eq!(rgba_or_bgra_to_nv12_into(&input, &mut dst).unwrap(), (2, 2));
                assert_eq!(dst, reference_two_pass_nv12(&input));
            }

            // Strided RGB grids and non-multiple-of-4/8 even dimensions with non-symmetric
            // corner perturbation hitting all sum % 4 remainders 0..4 across R, G, and B.
            let mut r_rem_seen = [false; 4];
            let mut g_rem_seen = [false; 4];
            let mut b_rem_seen = [false; 4];
            for (w, h) in [(6u32, 6u32), (10, 6), (18, 14), (32, 16)] {
                let mut pixels = Vec::with_capacity((w * h * 4) as usize);
                for y in 0..h {
                    for x in 0..w {
                        let corner = (x & 1) * (y & 1);
                        let bx = x / 2;
                        let by = y / 2;
                        let r = ((x * 37 + y * 53 + corner * ((bx + by) & 3)) & 0xFF) as u8;
                        let g = ((x * 71 + y * 29 + corner * ((bx * 3 + by + 1) & 3)) & 0xFF) as u8;
                        let b = ((x * 13 + y * 97 + corner * ((bx + by * 3 + 2) & 3)) & 0xFF) as u8;
                        pixels.extend_from_slice(&[r, g, b, 255]);
                    }
                }
                let w_usize = w as usize;
                for y in (0..h as usize).step_by(2) {
                    for x in (0..w_usize).step_by(2) {
                        let mut rs = 0usize;
                        let mut gs = 0usize;
                        let mut bs = 0usize;
                        for dy in 0..2 {
                            for dx in 0..2 {
                                let i = ((y + dy) * w_usize + (x + dx)) * 4;
                                rs += pixels[i] as usize;
                                gs += pixels[i + 1] as usize;
                                bs += pixels[i + 2] as usize;
                            }
                        }
                        r_rem_seen[rs % 4] = true;
                        g_rem_seen[gs % 4] = true;
                        b_rem_seen[bs % 4] = true;
                    }
                }
                let input = frame(w, h, fmt, pixels);
                let mut dst = Vec::new();
                assert_eq!(rgba_or_bgra_to_nv12_into(&input, &mut dst).unwrap(), (w, h));
                assert_eq!(dst, reference_two_pass_nv12(&input));
            }
            assert_eq!(
                r_rem_seen, [true; 4],
                "R channel must exercise all sum % 4 remainders"
            );
            assert_eq!(
                g_rem_seen, [true; 4],
                "G channel must exercise all sum % 4 remainders"
            );
            assert_eq!(
                b_rem_seen, [true; 4],
                "B channel must exercise all sum % 4 remainders"
            );
        }
    }

    #[test]
    fn nv12_into_reuses_buffer_and_overwrites_poison_across_grow_shrink_and_errors() {
        let big = rgba_gradient(10, 6);
        let small = rgba_gradient(6, 4);

        // Grow from poison-filled smaller buffer.
        let mut dst = vec![0xAAu8; 16];
        assert_eq!(rgba_or_bgra_to_nv12_into(&big, &mut dst).unwrap(), (10, 6));
        assert_eq!(dst, reference_two_pass_nv12(&big));

        // Same-size repeat preserves exact pointer and capacity without reallocating.
        dst.fill(0xAA);
        let ptr_before = dst.as_ptr();
        let cap_before = dst.capacity();
        assert_eq!(rgba_or_bgra_to_nv12_into(&big, &mut dst).unwrap(), (10, 6));
        assert_eq!(dst.as_ptr(), ptr_before);
        assert_eq!(dst.capacity(), cap_before);
        assert_eq!(dst, reference_two_pass_nv12(&big));

        // Shrink from poison-filled larger buffer writes exact shrunk length and bytes.
        dst.fill(0xAA);
        assert_eq!(rgba_or_bgra_to_nv12_into(&small, &mut dst).unwrap(), (6, 4));
        assert_eq!(dst.len(), 6 * 4 + 6 * 4 / 2);
        assert_eq!(dst, reference_two_pass_nv12(&small));

        // Invalid dimensions and mismatched buffer length return Err and leave dst untouched.
        let snapshot = dst.clone();
        let odd = frame(3, 4, ScreenPixelFormat::Rgba8, vec![0; 3 * 4 * 4]);
        assert!(matches!(
            rgba_or_bgra_to_nv12_into(&odd, &mut dst),
            Err(Nv12Error::InvalidDimensions {
                width: 3,
                height: 4
            })
        ));
        assert_eq!(dst, snapshot);

        let short = frame(4, 4, ScreenPixelFormat::Rgba8, vec![0; 12]);
        assert!(matches!(
            rgba_or_bgra_to_nv12_into(&short, &mut dst),
            Err(Nv12Error::BufferLengthMismatch {
                expected: 64,
                actual: 12
            })
        ));
        assert_eq!(dst, snapshot);
    }
}
