// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Windows.Graphics.Capture screen source.
//!
//! **Platform tier** — this is where the `windows-rs` quarantine and the only
//! permitted `unsafe` live. The crate's whole job is to implement the pure-tier
//! [`ScreenSource`](observer_model::ScreenSource) trait against WGC; the engine
//! is injected the resulting `dyn ScreenSource` and never sees a `windows` type.
//!
//! **Capture exclusions.** WGC captures the whole primary monitor and exposes no
//! per-window exclude (and `SetWindowDisplayAffinity` only governs a process's
//! *own* windows), so excluded surfaces are removed here in software: at each
//! frame the owner's [`ExclusionRules`] are evaluated against the windows present
//! on the captured monitor, and the frame is passed through, has the excluded
//! regions blacked out, or — when an excluded surface can't be safely redacted —
//! dropped whole. The policy + redaction live in the pure `observer-exclusion`
//! crate; this crate only supplies window facts (Win32 enumeration) and applies
//! the verdict to the owned frame buffer before it crosses the sink seam.
//!
//! Off-Windows, this crate exposes the same public source as an honest inert
//! stub so the Linux dev host can compile the workspace.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use observer_exclusion::{
    apply_redaction, evaluate, ExclusionDecision, ExclusionRules, WindowInfo,
};
use observer_model::{normalize_even, CaptureSink, ScreenFrame, ScreenPixelFormat, SourceState};

/// Per-frame capture-exclusion counters, shared between the WGC capture thread
/// (which increments them) and the health reporter (which snapshots them). It
/// lives in the platform crate because it is incremented at the capture seam;
/// only the pure [`observer_model::ExclusionHealth`] snapshot crosses the
/// `ScreenSource` trait, keeping exclusion activity visible in health (never
/// silent) without leaking a platform type into the engine.
#[derive(Debug, Default)]
#[cfg_attr(not(windows), allow(dead_code))]
pub struct ExclusionStats {
    frames_redacted: AtomicU64,
    frames_dropped: AtomicU64,
}

#[cfg_attr(not(windows), allow(dead_code))]
impl ExclusionStats {
    fn snapshot(&self, rules_active: bool) -> observer_model::ExclusionHealth {
        observer_model::ExclusionHealth {
            rules_active,
            frames_redacted: self.frames_redacted.load(Ordering::Relaxed),
            frames_dropped: self.frames_dropped.load(Ordering::Relaxed),
        }
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
fn resolve_rules_or_drop(
    rules: &RwLock<ExclusionRules>,
    available: &AtomicBool,
    stats: &ExclusionStats,
) -> Option<ExclusionRules> {
    if !available.load(Ordering::SeqCst) {
        stats.frames_dropped.fetch_add(1, Ordering::Relaxed);
        return None;
    }
    match rules.read() {
        Ok(guard) => Some(guard.clone()),
        Err(_) => {
            stats.frames_dropped.fetch_add(1, Ordering::Relaxed);
            None
        }
    }
}

/// Never pass a prefix as the title: a private marker is at the end.
/// A zero-length read with no error is a real untitled window.
/// Uses a 512-code-unit stack buffer on the first pass so ordinary titles
/// avoid heap allocation, falling back to heap buffers on truncation.
#[cfg(any(windows, test))]
fn complete_title(mut read: impl FnMut(&mut [u16]) -> (usize, u32)) -> Option<String> {
    let mut stack_buf = [0u16; 512];
    let (copied, error) = read(&mut stack_buf);
    if copied == 0 && error != 0 {
        return None;
    }
    if copied < stack_buf.len() - 1 {
        return String::from_utf16(&stack_buf[..copied]).ok();
    }
    for size in [2048, 32769] {
        let mut buf = vec![0u16; size];
        let (copied, error) = read(&mut buf);
        if copied == 0 && error != 0 {
            return None;
        }
        if copied < size - 1 {
            return String::from_utf16(&buf[..copied]).ok();
        }
    }
    None
}

/// Per-enumeration PID -> `(exe_name, identity_uncertain)` cache helper.
/// Callers MUST instantiate a fresh map per enumeration call and drop it
/// before returning so PID reuse across frames can never poison identity.
#[cfg(any(windows, test))]
pub(crate) fn resolve_pid_cached<F>(
    pid: u32,
    cache: &mut std::collections::HashMap<u32, (String, bool)>,
    lookup: F,
) -> (String, bool)
where
    F: FnOnce(u32) -> (String, bool),
{
    if pid == 0 {
        return (String::new(), true);
    }
    if let Some(cached) = cache.get(&pid) {
        return cached.clone();
    }
    let value = lookup(pid);
    cache.insert(pid, value.clone());
    value
}

#[cfg(any(windows, test))]
fn described_window(
    exe_name: String,
    identity_uncertain: bool,
    title: Option<String>,
    bounds: Option<observer_exclusion::Rect>,
) -> WindowInfo {
    WindowInfo {
        exe_name,
        identity_uncertain: identity_uncertain || title.is_none(),
        title: title.unwrap_or_default(),
        bounds,
    }
}

/// Core WGC admission, pre-readback exclusion evaluation, single-copy `Pass`,
/// and `redact_buf`-backed `Redact` flow. Shared directly by
/// `WgcHandler::on_frame_arrived` on Windows and host unit tests on all targets.
#[allow(clippy::too_many_arguments)]
#[cfg_attr(not(windows), allow(dead_code))]
fn process_wgc_frame<E, FEnum, FRead>(
    rules_lock: &RwLock<ExclusionRules>,
    policy_available: &AtomicBool,
    stats: &ExclusionStats,
    sink: &dyn CaptureSink,
    state: &Mutex<SourceState>,
    seq: &AtomicU64,
    width: u32,
    height: u32,
    arrival_100ns: i64,
    pixel_format: ScreenPixelFormat,
    scratch: &mut Vec<u8>,
    redact_buf: &mut Vec<u8>,
    enumerate_windows: FEnum,
    read_nopad_pixels: FRead,
) -> Result<(), E>
where
    FEnum: FnOnce(u32, u32) -> Result<Vec<WindowInfo>, ()>,
    FRead: FnOnce(&mut Vec<u8>, &mut dyn FnMut(&[u8])) -> Result<(), E>,
{
    // Unreadable saved policy must never become default-policy capture.
    // Resolve admission before mapping or copying any frame pixels.
    let Some(rules) = resolve_rules_or_drop(rules_lock, policy_available, stats) else {
        *state.lock().unwrap() = SourceState::Active;
        return Ok(());
    };

    // Capture exclusions, evaluated before mapping or copying GPU pixels.
    // Anything that cannot be safely redacted drops the whole frame (fail
    // closed) without touching frame.buffer(). Skipped entirely when no rule
    // is configured.
    let decision = if rules.is_active() {
        match enumerate_windows(width, height) {
            Ok(windows) => evaluate(&rules, &windows),
            Err(()) => ExclusionDecision::Drop,
        }
    } else {
        ExclusionDecision::Pass
    };

    if matches!(decision, ExclusionDecision::Drop) {
        // A frame that merely stops arriving is not a hold.
        // Only an exclusion drop voids the open interval.
        stats.frames_dropped.fetch_add(1, Ordering::Relaxed);
        sink.note_screen_held();
        *state.lock().unwrap() = SourceState::Active;
        return Ok(());
    }

    let mut pixels_arc: Option<Arc<[u8]>> = None;
    let mut redacted = false;
    read_nopad_pixels(scratch, &mut |nopad_slice| match &decision {
        ExclusionDecision::Pass => {
            pixels_arc = Some(Arc::from(nopad_slice));
        }
        ExclusionDecision::Redact(rects) => {
            redact_buf.clear();
            redact_buf.extend_from_slice(nopad_slice);
            apply_redaction(redact_buf, width, height, pixel_format, rects);
            pixels_arc = Some(Arc::from(redact_buf.as_slice()));
            redacted = true;
        }
        ExclusionDecision::Drop => unreachable!("dropped before readback"),
    })?;

    if redacted {
        stats.frames_redacted.fetch_add(1, Ordering::Relaxed);
    }

    let pixels = pixels_arc.expect("read_nopad_pixels invoked consumer on Ok");
    let frame_seq = seq.fetch_add(1, Ordering::Relaxed);
    let screen_frame = normalize_even(&ScreenFrame {
        seq: frame_seq,
        arrival_100ns,
        width,
        height,
        pixel_format,
        pixels,
    });
    sink.emit_screen_frame(screen_frame);
    *state.lock().unwrap() = SourceState::Active;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_growing_title_never_passes_as_an_ordinary_prefix() {
        assert_eq!(complete_title(|_| (0, 0)), Some(String::new()));
        assert!(complete_title(|_| (0, 5)).is_none());
        assert!(complete_title(|b| (b.len() - 1, 0)).is_none());
        let private = format!("{} Mozilla Firefox Private Browsing", "x".repeat(512));
        let units: Vec<_> = private.encode_utf16().collect();
        let title = complete_title(|buf| {
            let n = units.len().min(buf.len() - 1);
            buf[..n].copy_from_slice(&units[..n]);
            (n, 0)
        })
        .unwrap();
        assert!(observer_exclusion::is_private_window("firefox.exe", &title));
    }

    #[test]
    fn complete_title_buffer_progression_and_invalid_utf16_short_circuit() {
        let run = |units: &[u16]| -> (Option<String>, Vec<usize>) {
            let mut sizes = Vec::new();
            let out = complete_title(|buf| {
                sizes.push(buf.len());
                let n = units.len().min(buf.len() - 1);
                buf[..n].copy_from_slice(&units[..n]);
                (n, 0)
            });
            (out, sizes)
        };

        // 0 and 510 UTF-16 units fit strictly in the 512-unit stack pass (1 read).
        let (out0, sz0) = run(&[]);
        assert_eq!(out0.as_deref(), Some(""));
        assert_eq!(sz0, vec![512]);
        let s510 = "a".repeat(510);
        let (out510, sz510) = run(&s510.encode_utf16().collect::<Vec<_>>());
        assert_eq!(out510.as_deref(), Some(s510.as_str()));
        assert_eq!(sz510, vec![512]);

        // 511, 512, and 2046 trigger the 2048 heap fallback (copied < 2048 - 1).
        for len in [511usize, 512, 2046] {
            let s = "b".repeat(len);
            let (out, sz) = run(&s.encode_utf16().collect::<Vec<_>>());
            assert_eq!(out.as_deref(), Some(s.as_str()), "len={len}");
            assert_eq!(sz, vec![512, 2048], "len={len}");
        }

        // 2047, 2048, and 32767 trigger the 32769 heap fallback (copied < 32769 - 1).
        for len in [2047usize, 2048, 32767] {
            let s = "c".repeat(len);
            let (out, sz) = run(&s.encode_utf16().collect::<Vec<_>>());
            assert_eq!(out.as_deref(), Some(s.as_str()), "len={len}");
            assert_eq!(sz, vec![512, 2048, 32769], "len={len}");
        }

        // 32768 overflows the maximum buffer and fails closed with None.
        let s32768 = "d".repeat(32768);
        let (out_max, sz_max) = run(&s32768.encode_utf16().collect::<Vec<_>>());
        assert_eq!(out_max, None);
        assert_eq!(sz_max, vec![512, 2048, 32769]);

        // Error in stack pass short-circuits at [512].
        let mut err_sz = Vec::new();
        assert_eq!(
            complete_title(|buf| {
                err_sz.push(buf.len());
                (0, 5)
            }),
            None
        );
        assert_eq!(err_sz, vec![512]);

        // Error in 2048 heap pass short-circuits at [512, 2048].
        let mut err2_sz = Vec::new();
        assert_eq!(
            complete_title(|buf| {
                err2_sz.push(buf.len());
                if buf.len() == 512 {
                    (511, 0)
                } else {
                    (0, 5)
                }
            }),
            None
        );
        assert_eq!(err2_sz, vec![512, 2048]);

        // Unpaired UTF-16 surrogate fails closed immediately in stack pass [512] and heap pass [512, 2048].
        let (bad_stack, sz_bad_stack) = run(&[0xD800u16]);
        assert_eq!(bad_stack, None);
        assert_eq!(sz_bad_stack, vec![512]);

        let mut bad_heap_units = vec![b'x' as u16; 511];
        bad_heap_units.push(0xD800u16);
        let (bad_heap, sz_bad_heap) = run(&bad_heap_units);
        assert_eq!(bad_heap, None);
        assert_eq!(sz_bad_heap, vec![512, 2048]);
    }

    #[test]
    fn resolve_pid_cached_deduplicates_within_one_map_and_isolates_across_frames() {
        let mut lookups = 0usize;
        let mut frame1 = std::collections::HashMap::new();

        // pid == 0 always fails closed with 0 lookups.
        assert_eq!(
            resolve_pid_cached(0, &mut frame1, |_| {
                lookups += 1;
                ("never.exe".into(), false)
            }),
            (String::new(), true)
        );
        assert_eq!(lookups, 0);

        // Repeated PIDs within frame 1 invoke lookup once each, including uncertain PIDs.
        for _ in 0..4 {
            assert_eq!(
                resolve_pid_cached(42, &mut frame1, |_| {
                    lookups += 1;
                    ("chrome.exe".into(), false)
                }),
                ("chrome.exe".into(), false)
            );
            assert_eq!(
                resolve_pid_cached(99, &mut frame1, |_| {
                    lookups += 1;
                    (String::new(), true)
                }),
                (String::new(), true)
            );
        }
        assert_eq!(lookups, 2);

        // Fresh map for frame 2 re-queries PID 42 cleanly (PID reuse cannot poison identity).
        let mut frame2 = std::collections::HashMap::new();
        assert_eq!(
            resolve_pid_cached(42, &mut frame2, |_| {
                lookups += 1;
                ("1password.exe".into(), false)
            }),
            ("1password.exe".into(), false)
        );
        assert_eq!(lookups, 3);
    }

    #[test]
    fn unavailable_policy_drops_before_rules_read_and_explicit_repair_restores_frames() {
        let mut configured = ExclusionRules::default();
        configured.excluded_exes.push("private-app.exe".into());
        let rules = RwLock::new(configured.clone());
        let available = AtomicBool::new(false);
        let stats = ExclusionStats::default();
        // A held writer proves unknown-policy admission does not even read rules.
        let writer = rules.write().unwrap();
        assert!(resolve_rules_or_drop(&rules, &available, &stats).is_none());
        assert_eq!(stats.snapshot(true).frames_dropped, 1);
        drop(writer);
        available.store(true, Ordering::SeqCst);
        assert_eq!(
            resolve_rules_or_drop(&rules, &available, &stats),
            Some(configured)
        );
        assert_eq!(stats.snapshot(true).frames_dropped, 1);
    }

    #[test]
    fn poisoned_rules_lock_drops_frame_and_counts_it() {
        let rules = RwLock::new(ExclusionRules::default());
        let stats = ExclusionStats::default();
        let _ = std::panic::catch_unwind(|| {
            let _guard = rules.write().unwrap();
            panic!("poison rules lock");
        });

        assert!(resolve_rules_or_drop(&rules, &AtomicBool::new(true), &stats).is_none());
        assert_eq!(stats.snapshot(false).frames_dropped, 1);
    }

    struct RecordingSink {
        frames: Mutex<Vec<ScreenFrame>>,
        held_calls: AtomicU64,
    }

    impl RecordingSink {
        fn new() -> Self {
            Self {
                frames: Mutex::new(Vec::new()),
                held_calls: AtomicU64::new(0),
            }
        }
    }

    impl CaptureSink for RecordingSink {
        fn emit(&self, _chunk: observer_model::CaptureChunk) {}

        fn emit_screen_frame(&self, frame: ScreenFrame) {
            self.frames.lock().unwrap().push(frame);
        }

        fn note_screen_held(&self) {
            self.held_calls.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[test]
    fn uncertain_title_holds_before_readback_but_an_empty_title_passes() {
        let sink = RecordingSink::new();
        let stats = ExclusionStats::default();
        let seq = AtomicU64::new(0);
        for error in [5, 0] {
            let title = complete_title(|_| (0, error));
            process_wgc_frame::<(), _, _>(
                &RwLock::new(ExclusionRules::default()),
                &AtomicBool::new(true),
                &stats,
                &sink,
                &Mutex::new(SourceState::Active),
                &seq,
                2,
                2,
                0,
                ScreenPixelFormat::Rgba8,
                &mut Vec::new(),
                &mut Vec::new(),
                |_, _| {
                    Ok(vec![described_window(
                        "firefox.exe".into(),
                        false,
                        title,
                        None,
                    )])
                },
                |_, consume| {
                    assert_eq!(error, 0);
                    consume(&[1; 16]);
                    Ok(())
                },
            )
            .unwrap();
        }
        assert_eq!(sink.held_calls.load(Ordering::SeqCst), 1);
        assert_eq!(sink.frames.lock().unwrap().len(), 1);
    }

    #[test]
    fn process_wgc_frame_evaluates_exclusions_before_readback_and_isolates_redact_buf() {
        let mut active_rules = ExclusionRules::default();
        active_rules.excluded_exes.push("secret.exe".into());

        // (a1) ExclusionDecision::Drop never invokes pixel readback, increments frames_dropped,
        // calls note_screen_held(), sets SourceState::Active, and keeps seq/frames unchanged.
        let rules_lock = RwLock::new(active_rules.clone());
        let policy_available = AtomicBool::new(true);
        let stats = ExclusionStats::default();
        let sink = RecordingSink::new();
        let state = Mutex::new(SourceState::Inactive);
        let seq = AtomicU64::new(0);
        let mut scratch = vec![0x5Au8; 16];
        let mut redact_buf = Vec::new();
        let readback_calls = AtomicU64::new(0);

        process_wgc_frame::<String, _, _>(
            &rules_lock,
            &policy_available,
            &stats,
            &sink,
            &state,
            &seq,
            4,
            4,
            100,
            ScreenPixelFormat::Rgba8,
            &mut scratch,
            &mut redact_buf,
            |_w, _h| {
                // Excluded exe with bounds: None forces ExclusionDecision::Drop.
                Ok(vec![WindowInfo {
                    exe_name: "secret.exe".into(),
                    title: "Vault".into(),
                    bounds: None,
                    identity_uncertain: false,
                }])
            },
            |_scratch, _consume| {
                readback_calls.fetch_add(1, Ordering::SeqCst);
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(readback_calls.load(Ordering::SeqCst), 0);
        assert_eq!(stats.snapshot(true).frames_dropped, 1);
        assert_eq!(sink.held_calls.load(Ordering::SeqCst), 1);
        assert_eq!(*state.lock().unwrap(), SourceState::Active);
        assert_eq!(seq.load(Ordering::SeqCst), 0);
        assert!(sink.frames.lock().unwrap().is_empty());

        // (a2) Enumeration Err(()) fails closed without invoking pixel readback.
        *state.lock().unwrap() = SourceState::Inactive;
        process_wgc_frame::<String, _, _>(
            &rules_lock,
            &policy_available,
            &stats,
            &sink,
            &state,
            &seq,
            4,
            4,
            200,
            ScreenPixelFormat::Rgba8,
            &mut scratch,
            &mut redact_buf,
            |_w, _h| Err(()),
            |_scratch, _consume| {
                readback_calls.fetch_add(1, Ordering::SeqCst);
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(readback_calls.load(Ordering::SeqCst), 0);
        assert_eq!(stats.snapshot(true).frames_dropped, 2);
        assert_eq!(sink.held_calls.load(Ordering::SeqCst), 2);
        assert_eq!(*state.lock().unwrap(), SourceState::Active);
        assert_eq!(seq.load(Ordering::SeqCst), 0);

        // (b) !rules.is_active() skips window enumeration and passes exact pixels through.
        let inactive = ExclusionRules {
            excluded_exes: Vec::new(),
            title_patterns: Vec::new(),
            exclude_private_browsing: false,
        };
        assert!(!inactive.is_active());
        let inactive_rules = RwLock::new(inactive);
        let enum_calls = AtomicU64::new(0);
        let src_4x4: Vec<u8> = (0..(4 * 4 * 4)).map(|i| (i % 251) as u8).collect();
        process_wgc_frame::<String, _, _>(
            &inactive_rules,
            &policy_available,
            &stats,
            &sink,
            &state,
            &seq,
            4,
            4,
            300,
            ScreenPixelFormat::Rgba8,
            &mut scratch,
            &mut redact_buf,
            |_w, _h| {
                enum_calls.fetch_add(1, Ordering::SeqCst);
                Ok(vec![])
            },
            |_scratch, consume| {
                consume(&src_4x4);
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(enum_calls.load(Ordering::SeqCst), 0);
        assert_eq!(seq.load(Ordering::SeqCst), 1);
        assert_eq!(
            sink.frames.lock().unwrap()[0].pixels.as_ref(),
            src_4x4.as_slice()
        );

        // (c) Active rules with non-matching window -> Pass emits byte-identical pixels.
        process_wgc_frame::<String, _, _>(
            &rules_lock,
            &policy_available,
            &stats,
            &sink,
            &state,
            &seq,
            4,
            4,
            400,
            ScreenPixelFormat::Rgba8,
            &mut scratch,
            &mut redact_buf,
            |_w, _h| {
                Ok(vec![WindowInfo {
                    exe_name: "notes.exe".into(),
                    title: "Notes".into(),
                    bounds: Some(observer_exclusion::Rect {
                        x: 0,
                        y: 0,
                        width: 2,
                        height: 2,
                    }),
                    identity_uncertain: false,
                }])
            },
            |_scratch, consume| {
                consume(&src_4x4);
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(seq.load(Ordering::SeqCst), 2);
        assert_eq!(
            sink.frames.lock().unwrap()[1].pixels.as_ref(),
            src_4x4.as_slice()
        );

        // (d1) Redact on 8x8 frame preserves scratch contents/len, blacks out excluded rect
        // to [0, 0, 0, 255], leaves unexcluded pixels intact, and increments frames_redacted.
        let src_8x8 = [10u8, 20, 30, 255].repeat(8 * 8);
        scratch = src_8x8.clone();
        process_wgc_frame::<String, _, _>(
            &rules_lock,
            &policy_available,
            &stats,
            &sink,
            &state,
            &seq,
            8,
            8,
            500,
            ScreenPixelFormat::Rgba8,
            &mut scratch,
            &mut redact_buf,
            |_w, _h| {
                Ok(vec![WindowInfo {
                    exe_name: "secret.exe".into(),
                    title: "Vault".into(),
                    bounds: Some(observer_exclusion::Rect {
                        x: 0,
                        y: 0,
                        width: 2,
                        height: 2,
                    }),
                    identity_uncertain: false,
                }])
            },
            |s, consume| {
                consume(s.as_slice());
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(stats.snapshot(true).frames_redacted, 1);
        assert_eq!(
            scratch, src_8x8,
            "scratch must never be mutated by redaction"
        );
        assert_eq!(redact_buf.len(), src_8x8.len());
        {
            let frames = sink.frames.lock().unwrap();
            let f = &frames[2];
            assert_eq!(f.pixels.len(), 8 * 8 * 4);
            // Pixel (0, 0) inside [0..2, 0..2] -> blacked out.
            assert_eq!(&f.pixels[0..4], &[0, 0, 0, 255]);
            // Pixel (3, 3) outside excluded rect -> unchanged source pixel.
            let off = (3 * 8 + 3) * 4;
            assert_eq!(&f.pixels[off..off + 4], &[10, 20, 30, 255]);
        }

        // (d2) Resolution shrink 8x8 -> 4x4 shrinks redact_buf.len() == nopad_slice.len().
        let src_4x4_solid = [44u8, 55, 66, 255].repeat(4 * 4);
        scratch = src_4x4_solid.clone();
        process_wgc_frame::<String, _, _>(
            &rules_lock,
            &policy_available,
            &stats,
            &sink,
            &state,
            &seq,
            4,
            4,
            600,
            ScreenPixelFormat::Rgba8,
            &mut scratch,
            &mut redact_buf,
            |_w, _h| {
                Ok(vec![WindowInfo {
                    exe_name: "secret.exe".into(),
                    title: "Vault".into(),
                    bounds: Some(observer_exclusion::Rect {
                        x: 0,
                        y: 0,
                        width: 2,
                        height: 2,
                    }),
                    identity_uncertain: false,
                }])
            },
            |s, consume| {
                consume(s.as_slice());
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(stats.snapshot(true).frames_redacted, 2);
        assert_eq!(redact_buf.len(), src_4x4_solid.len());
        assert_eq!(scratch, src_4x4_solid);
        {
            let frames = sink.frames.lock().unwrap();
            let f = &frames[3];
            assert_eq!(f.pixels.len(), 4 * 4 * 4);
            assert_eq!(&f.pixels[0..4], &[0, 0, 0, 255]);
            let off = (2 * 4 + 2) * 4;
            assert_eq!(&f.pixels[off..off + 4], &[44, 55, 66, 255]);
        }

        // (d3) Readback Err during Redact leaves frames_redacted unchanged and emits no frame.
        let frames_before = sink.frames.lock().unwrap().len();
        let err = process_wgc_frame::<String, _, _>(
            &rules_lock,
            &policy_available,
            &stats,
            &sink,
            &state,
            &seq,
            4,
            4,
            700,
            ScreenPixelFormat::Rgba8,
            &mut scratch,
            &mut redact_buf,
            |_w, _h| {
                Ok(vec![WindowInfo {
                    exe_name: "secret.exe".into(),
                    title: "Vault".into(),
                    bounds: Some(observer_exclusion::Rect {
                        x: 0,
                        y: 0,
                        width: 2,
                        height: 2,
                    }),
                    identity_uncertain: false,
                }])
            },
            |_s, _consume| Err("gpu surface lost".to_string()),
        );
        assert!(err.is_err());
        assert_eq!(stats.snapshot(true).frames_redacted, 2);
        assert_eq!(sink.frames.lock().unwrap().len(), frames_before);
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod imp {
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::{Arc, Mutex, RwLock};
    use std::time::Duration;

    use observer_exclusion::ExclusionRules;
    use observer_model::{
        CaptureSink, ErrorReason, ExclusionHealth, ScreenPixelFormat, ScreenSource, SourceError,
        SourceState,
    };
    use windows_capture::capture::{CaptureControl, Context, GraphicsCaptureApiHandler};
    use windows_capture::frame::Frame;
    use windows_capture::graphics_capture_api::InternalCaptureControl;
    use windows_capture::monitor::Monitor;
    use windows_capture::settings::{
        ColorFormat, CursorCaptureSettings, DirtyRegionSettings, DrawBorderSettings,
        MinimumUpdateIntervalSettings, SecondaryWindowSettings, Settings,
    };

    use super::{process_wgc_frame, ExclusionStats};

    mod window_enum;

    pub use window_enum::{dump_primary_monitor_windows, list_running_apps};

    type HandlerError = String;

    // ~1 fps cap. At 1080p RGBA8 (~8.3 MB/frame), 1 fps * 300s is ~2.5 GB per
    // five-minute segment and ~15 GB per 30-minute soak; the encoder is deferred.
    const MINIMUM_UPDATE_INTERVAL: Duration = Duration::from_millis(1000);
    const SCREEN_COLOR_FORMAT: ColorFormat = ColorFormat::Rgba8;

    #[derive(Clone)]
    struct HandlerFlags {
        sink: Arc<dyn CaptureSink>,
        state: Arc<Mutex<SourceState>>,
        seq: Arc<AtomicU64>,
        color_format: ColorFormat,
        rules: Arc<RwLock<ExclusionRules>>,
        policy_available: Arc<AtomicBool>,
        stats: Arc<ExclusionStats>,
    }

    struct WgcHandler {
        sink: Arc<dyn CaptureSink>,
        state: Arc<Mutex<SourceState>>,
        seq: Arc<AtomicU64>,
        color_format: ColorFormat,
        rules: Arc<RwLock<ExclusionRules>>,
        policy_available: Arc<AtomicBool>,
        stats: Arc<ExclusionStats>,
        scratch: Vec<u8>,
        redact_buf: Vec<u8>,
    }

    impl WgcHandler {
        fn set_state(&self, state: SourceState) {
            *self.state.lock().unwrap() = state;
        }
    }

    impl GraphicsCaptureApiHandler for WgcHandler {
        type Flags = HandlerFlags;
        type Error = HandlerError;

        fn new(ctx: Context<Self::Flags>) -> Result<Self, Self::Error> {
            Ok(Self {
                sink: ctx.flags.sink,
                state: ctx.flags.state,
                seq: ctx.flags.seq,
                color_format: ctx.flags.color_format,
                rules: ctx.flags.rules,
                policy_available: ctx.flags.policy_available,
                stats: ctx.flags.stats,
                scratch: Vec::new(),
                redact_buf: Vec::new(),
            })
        }

        fn on_frame_arrived(
            &mut self,
            frame: &mut Frame,
            _capture_control: InternalCaptureControl,
        ) -> Result<(), Self::Error> {
            let pixel_format = match self.color_format {
                ColorFormat::Rgba8 => ScreenPixelFormat::Rgba8,
                ColorFormat::Bgra8 => ScreenPixelFormat::Bgra8,
                ColorFormat::Rgba16F => {
                    return Err("unsupported WGC color format Rgba16F".to_string());
                }
            };
            let width = frame.width();
            let height = frame.height();
            let arrival_100ns = frame.timestamp().map(|ts| ts.Duration).unwrap_or(0);

            process_wgc_frame(
                &self.rules,
                &self.policy_available,
                &self.stats,
                self.sink.as_ref(),
                &self.state,
                &self.seq,
                width,
                height,
                arrival_100ns,
                pixel_format,
                &mut self.scratch,
                &mut self.redact_buf,
                window_enum::enumerate_primary_monitor_windows,
                |scratch, consume| {
                    let frame_buffer = frame.buffer().map_err(|err| err.to_string())?;
                    let slice = frame_buffer.as_nopadding_buffer(scratch);
                    consume(slice);
                    Ok(())
                },
            )
        }

        fn on_closed(&mut self) -> Result<(), Self::Error> {
            self.set_state(SourceState::Faulted {
                reason: ErrorReason::EndpointLost,
                detail: "graphics capture item closed".to_string(),
            });
            Ok(())
        }
    }

    /// WGC-backed screen source.
    pub struct WgcScreenSource {
        control: Option<CaptureControl<WgcHandler, HandlerError>>,
        state: Arc<Mutex<SourceState>>,
        last_sink: Option<Arc<dyn CaptureSink>>,
        seq: Arc<AtomicU64>,
        rules: Arc<RwLock<ExclusionRules>>,
        policy_available: Arc<AtomicBool>,
        stats: Arc<ExclusionStats>,
    }

    impl WgcScreenSource {
        /// Construct over the shared exclusion-rules handle. The owner edits the
        /// rules over IPC (writing the same `Arc`), so changes take effect on the
        /// next captured frame without a restart.
        pub fn new(rules: Arc<RwLock<ExclusionRules>>, policy_available: Arc<AtomicBool>) -> Self {
            Self {
                control: None,
                state: Arc::new(Mutex::new(SourceState::Inactive)),
                last_sink: None,
                seq: Arc::new(AtomicU64::new(0)),
                rules,
                policy_available,
                stats: Arc::new(ExclusionStats::default()),
            }
        }

        fn set_state(&self, state: SourceState) {
            *self.state.lock().unwrap() = state;
        }

        fn source_error(detail: impl Into<String>) -> SourceError {
            SourceError::new(ErrorReason::Unknown, detail)
        }

        fn settings(
            &self,
            sink: Arc<dyn CaptureSink>,
        ) -> Result<Settings<HandlerFlags, Monitor>, SourceError> {
            let monitor = Monitor::primary().map_err(|err| Self::source_error(err.to_string()))?;
            Ok(Settings::new(
                monitor,
                CursorCaptureSettings::Default,
                DrawBorderSettings::WithoutBorder,
                SecondaryWindowSettings::Default,
                MinimumUpdateIntervalSettings::Custom(MINIMUM_UPDATE_INTERVAL),
                DirtyRegionSettings::Default,
                SCREEN_COLOR_FORMAT,
                HandlerFlags {
                    sink,
                    state: Arc::clone(&self.state),
                    seq: Arc::clone(&self.seq),
                    color_format: SCREEN_COLOR_FORMAT,
                    rules: Arc::clone(&self.rules),
                    policy_available: Arc::clone(&self.policy_available),
                    stats: Arc::clone(&self.stats),
                },
            ))
        }
    }

    impl ScreenSource for WgcScreenSource {
        fn start(&mut self, sink: Arc<dyn CaptureSink>) -> Result<(), SourceError> {
            self.stop();
            sink.begin_stream();
            self.last_sink = Some(Arc::clone(&sink));
            self.set_state(SourceState::Inactive);
            let settings = match self.settings(sink) {
                Ok(settings) => settings,
                Err(error) => {
                    self.set_state(SourceState::Faulted {
                        reason: error.reason,
                        detail: error.detail.clone(),
                    });
                    return Err(error);
                }
            };
            match WgcHandler::start_free_threaded(settings) {
                Ok(control) => {
                    self.control = Some(control);
                    Ok(())
                }
                Err(err) => {
                    let error = Self::source_error(err.to_string());
                    self.set_state(SourceState::Faulted {
                        reason: error.reason,
                        detail: error.detail.clone(),
                    });
                    Err(error)
                }
            }
        }

        fn stop(&mut self) {
            if let Some(control) = self.control.take() {
                let _ = control.stop();
            }
            self.last_sink = None;
            self.set_state(SourceState::Inactive);
        }

        /// A running WGC session reports `Active`. The capture API is
        /// change-driven, so a static screen delivering no frames is expected and
        /// healthy; there is no frame-freshness heuristic. Accepted residual: a
        /// silently-wedged session that never fires `on_closed()` reports `Active`
        /// indefinitely. A silent-stall watchdog is deferred (YAGNI), and the old
        /// freshness signal did not usefully cover this because it false-fired on
        /// every healthy static screen.
        fn state(&self) -> SourceState {
            if self.last_sink.is_some() && !self.policy_available.load(Ordering::SeqCst) {
                return SourceState::Faulted {
                    reason: ErrorReason::PolicyUnavailable,
                    detail: String::new(),
                };
            }
            self.state.lock().unwrap().clone()
        }

        fn on_display_changed(&mut self) {
            let Some(sink) = self.last_sink.clone() else {
                self.set_state(SourceState::Inactive);
                return;
            };
            if let Err(error) = self.start(sink) {
                self.set_state(SourceState::Faulted {
                    reason: error.reason,
                    detail: error.detail,
                });
            }
        }

        fn exclusion_health(&self) -> Option<ExclusionHealth> {
            let active = self.rules.read().map(|r| r.is_active()).unwrap_or(false);
            Some(self.stats.snapshot(active))
        }
    }

    #[cfg(all(windows, test))]
    mod tests {
        use super::*;

        struct FakeSink;

        impl CaptureSink for FakeSink {
            fn emit(&self, _chunk: observer_model::CaptureChunk) {}

            fn emit_screen_frame(&self, _frame: observer_model::ScreenFrame) {}
        }

        #[test]
        fn on_closed_faults_with_endpoint_lost() {
            let state = Arc::new(Mutex::new(SourceState::Inactive));
            let mut handler = WgcHandler {
                sink: Arc::new(FakeSink),
                state: Arc::clone(&state),
                seq: Arc::new(AtomicU64::new(0)),
                color_format: SCREEN_COLOR_FORMAT,
                rules: Arc::new(RwLock::new(ExclusionRules::default())),
                policy_available: Arc::new(AtomicBool::new(true)),
                stats: Arc::new(ExclusionStats::default()),
                scratch: Vec::new(),
                redact_buf: Vec::new(),
            };

            handler.on_closed().unwrap();

            let got = state.lock().unwrap().clone();
            assert_eq!(
                got,
                SourceState::Faulted {
                    reason: ErrorReason::EndpointLost,
                    detail: "graphics capture item closed".to_string(),
                }
            );
        }

        #[test]
        fn stop_transitions_active_source_to_inactive() {
            let mut src = WgcScreenSource::new(
                Arc::new(RwLock::new(ExclusionRules::default())),
                Arc::new(AtomicBool::new(true)),
            );
            *src.state.lock().unwrap() = SourceState::Active;

            src.stop();

            assert_eq!(src.state(), SourceState::Inactive);
        }

        #[test]
        fn fresh_source_without_frames_reports_inactive() {
            let src = WgcScreenSource::new(
                Arc::new(RwLock::new(ExclusionRules::default())),
                Arc::new(AtomicBool::new(true)),
            );

            assert_eq!(src.state(), SourceState::Inactive);
        }

        #[test]
        fn running_source_reports_unavailable_policy_and_recovers_after_repair() {
            let available = Arc::new(AtomicBool::new(false));
            let mut src = WgcScreenSource::new(
                Arc::new(RwLock::new(ExclusionRules::default())),
                Arc::clone(&available),
            );
            assert_eq!(src.state(), SourceState::Inactive);
            src.last_sink = Some(Arc::new(FakeSink));
            *src.state.lock().unwrap() = SourceState::Active;
            assert_eq!(
                src.state(),
                SourceState::Faulted {
                    reason: ErrorReason::PolicyUnavailable,
                    detail: String::new(),
                }
            );
            available.store(true, Ordering::SeqCst);
            assert_eq!(src.state(), SourceState::Active);
            available.store(false, Ordering::SeqCst);
            src.stop();
            assert_eq!(src.state(), SourceState::Inactive);
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use std::sync::{atomic::AtomicBool, Arc, RwLock};

    use observer_exclusion::{ExclusionRules, RunningApp};
    use observer_model::{CaptureSink, ScreenSource, SourceError, SourceState};

    /// Non-Windows stub: no windows to enumerate.
    pub fn list_running_apps() -> Vec<RunningApp> {
        Vec::new()
    }

    /// Non-Windows stub: no windows to enumerate.
    pub fn dump_primary_monitor_windows() -> Vec<observer_exclusion::WindowInfo> {
        Vec::new()
    }

    /// WGC-backed screen source. Non-Windows stub: never produces frames.
    pub struct WgcScreenSource {
        _rules: Arc<RwLock<ExclusionRules>>,
        _policy_available: Arc<AtomicBool>,
    }

    impl WgcScreenSource {
        pub fn new(rules: Arc<RwLock<ExclusionRules>>, policy_available: Arc<AtomicBool>) -> Self {
            Self {
                _rules: rules,
                _policy_available: policy_available,
            }
        }
    }

    impl ScreenSource for WgcScreenSource {
        fn start(&mut self, _sink: Arc<dyn CaptureSink>) -> Result<(), SourceError> {
            Ok(())
        }

        fn stop(&mut self) {}

        fn state(&self) -> SourceState {
            SourceState::Inactive
        }

        fn on_display_changed(&mut self) {}
    }
}

pub use imp::{dump_primary_monitor_windows, list_running_apps, WgcScreenSource};
