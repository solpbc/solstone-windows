// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Clock-boundary segment rotation math.
//!
//! Segments are aligned to fixed wall-clock boundaries (default: every
//! [`DEFAULT_SEGMENT_SECS`] seconds, i.e. 5 minutes on the clock — `:00`, `:05`,
//! `:10`, …), **not** to the moment capture started. Aligning to the clock keeps
//! segments comparable across sources and restarts.
//!
//! This crate is pure decision logic. All filesystem effects go through the
//! [`SegmentFs`] trait so the rotation boundary function is unit/property-tested
//! against a synthetic clock and a fake fs, on any host.

#![forbid(unsafe_code)]

use observer_model::{CaptureChunk, SegmentKey};

/// Default rotation period: five minutes, aligned to the wall clock.
pub const DEFAULT_SEGMENT_SECS: u64 = 5 * 60;

pub mod duration {
    /// Honest whole-second LEN for the segment key, clamped to [1, period_secs].
    ///
    /// Precedence: retained activity -> audio duration -> (normal-seal only) video end -> ceiling(period).
    pub fn resolve_len_secs(
        audio_secs: Option<f64>,
        video_secs: Option<f64>,
        period_secs: u64,
        retained_activity: bool,
    ) -> u64 {
        let max_period = period_secs.max(1);
        if retained_activity {
            return max_period;
        }
        let raw = audio_secs.or(video_secs).unwrap_or(period_secs as f64);
        (raw.round().max(0.0) as u64).clamp(1, max_period)
    }
}

/// The aligned [`SegmentKey`] that a given instant falls into.
///
/// `index` is derived deterministically from the boundary, so the same instant
/// always maps to the same key regardless of when capture started.
///
/// # Panics
/// Never. `period_secs` of 0 is treated as 1 to avoid division by zero.
pub fn segment_for(now_epoch_secs: u64, period_secs: u64) -> SegmentKey {
    let period = period_secs.max(1);
    let boundary = (now_epoch_secs / period) * period;
    SegmentKey {
        boundary_epoch_secs: boundary,
        index: boundary / period,
    }
}

/// Seconds remaining until the next rotation boundary after `now`.
pub fn seconds_until_next_boundary(now_epoch_secs: u64, period_secs: u64) -> u64 {
    let period = period_secs.max(1);
    period - (now_epoch_secs % period)
}

/// True when `now` has crossed out of `current`'s aligned window — i.e. it is
/// time to seal `current` and open the next segment. This is the single
/// rotation-boundary decision the engine consults each tick.
pub fn should_rotate(current: SegmentKey, now_epoch_secs: u64, period_secs: u64) -> bool {
    segment_for(now_epoch_secs, period_secs) != current
}

/// True when `key` is the segment whose aligned window contains `now` — the one
/// the engine is currently writing, or will re-open and *continue* on restart.
///
/// Recovery uses this as its staleness predicate: leave the live segment
/// untouched, and sweep every other `.incomplete` directory immediately. Any
/// non-live leftover is a genuine orphan — a past window the prior run was
/// sealing when it crashed, or (anomalously, after a backward clock step) a
/// future window. Boundary identity is the correct test because the
/// single-instance gate guarantees no concurrent writer at recovery time, so an
/// age/mtime heuristic is unnecessary and only delays sealing real orphans.
pub fn is_live_segment(key: SegmentKey, now_epoch_secs: u64, period_secs: u64) -> bool {
    key == segment_for(now_epoch_secs, period_secs)
}

/// Filesystem seam for segment lifecycle and per-source chunk writes.
///
/// Real impl lives in `platform-win` (`%LocalAppData%`); tests inject a fake.
/// Open creates an `.incomplete` segment dir, writes append owned chunks to
/// per-source files inside it, and finalize atomically renames it to its sealed
/// name. The `video_end_secs` hint is used only when audio is absent; recovery
/// passes `None`.
pub trait SegmentFs {
    type Error: core::fmt::Debug;

    /// Return an existing incomplete directory without creating any storage.
    fn existing_incomplete(&mut self, key: SegmentKey) -> Result<Option<String>, Self::Error>;

    /// Create and open the `.incomplete` directory for `key`; return its path.
    fn open_incomplete(&mut self, key: SegmentKey) -> Result<String, Self::Error>;

    /// Append one owned chunk to the per-source file for `key`.
    fn write_chunk(&mut self, key: SegmentKey, chunk: &CaptureChunk) -> Result<(), Self::Error>;

    /// Append one line of serialized desktop activity to the activity file for `key`.
    fn append_activity(
        &mut self,
        key: SegmentKey,
        file_name: &str,
        line: &str,
        committed_len: u64,
    ) -> Result<(), Self::Error>;

    /// After an encoder failure a reopened segment may still hold audio
    /// or activity from the previous process, even without new writes.
    fn has_sealable_media(&self, _key: SegmentKey) -> bool {
        false
    }

    /// Atomically seal the `.incomplete` segment for `key` to its final name.
    fn finalize(&mut self, key: SegmentKey, video_end_secs: Option<f64>)
        -> Result<(), Self::Error>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duration_retained_activity_forces_period() {
        assert_eq!(
            duration::resolve_len_secs(Some(42.0), Some(50.0), 300, true),
            300
        );
        assert_eq!(duration::resolve_len_secs(None, None, 300, true), 300);
    }

    #[test]
    fn duration_audio_near_ceiling_rounds_to_period() {
        assert_eq!(
            duration::resolve_len_secs(Some(299.95), None, 300, false),
            300
        );
    }

    #[test]
    fn duration_audio_rounds_to_whole_seconds() {
        assert_eq!(duration::resolve_len_secs(Some(42.4), None, 300, false), 42);
    }

    #[test]
    fn duration_audio_rounds_up_to_minimum_one() {
        assert_eq!(duration::resolve_len_secs(Some(0.3), None, 300, false), 1);
    }

    #[test]
    fn duration_absent_media_uses_ceiling() {
        assert_eq!(duration::resolve_len_secs(None, None, 300, false), 300);
    }

    #[test]
    fn duration_uses_video_when_audio_absent() {
        assert_eq!(
            duration::resolve_len_secs(None, Some(120.0), 300, false),
            120
        );
    }

    #[test]
    fn duration_audio_wins_over_video() {
        assert_eq!(
            duration::resolve_len_secs(Some(50.0), Some(120.0), 300, false),
            50
        );
    }

    #[test]
    fn duration_clamps_to_period() {
        assert_eq!(
            duration::resolve_len_secs(Some(500.0), None, 300, false),
            300
        );
    }

    #[test]
    fn boundary_is_clock_aligned_not_start_aligned() {
        // 12:03:30 -> the :00..:05 window (boundary at 12:00:00 of that period).
        let now = 3 * 60 + 30; // 210s past an aligned :00
        let k = segment_for(now, DEFAULT_SEGMENT_SECS);
        assert_eq!(k.boundary_epoch_secs, 0);
        // 12:06:00 lands in the next window.
        let k2 = segment_for(6 * 60, DEFAULT_SEGMENT_SECS);
        assert_eq!(k2.boundary_epoch_secs, 5 * 60);
        assert_eq!(k2.index, 1);
    }

    #[test]
    fn remaining_counts_down_to_boundary() {
        assert_eq!(seconds_until_next_boundary(0, DEFAULT_SEGMENT_SECS), 300);
        assert_eq!(seconds_until_next_boundary(299, DEFAULT_SEGMENT_SECS), 1);
        assert_eq!(seconds_until_next_boundary(300, DEFAULT_SEGMENT_SECS), 300);
    }

    #[test]
    fn rotates_exactly_at_boundary_crossing() {
        let cur = segment_for(10, DEFAULT_SEGMENT_SECS);
        assert!(!should_rotate(cur, 299, DEFAULT_SEGMENT_SECS));
        assert!(should_rotate(cur, 300, DEFAULT_SEGMENT_SECS));
    }

    #[test]
    fn live_segment_is_only_the_current_window() {
        let now = 6 * 60 + 30; // 12:06:30 -> window index 1 (boundary 300)
        let current = segment_for(now, DEFAULT_SEGMENT_SECS);
        assert!(is_live_segment(current, now, DEFAULT_SEGMENT_SECS));
        // The immediately prior window (index 0) is NOT live — it is an orphan
        // to seal, even seconds after the boundary crossing.
        let prior = segment_for(0, DEFAULT_SEGMENT_SECS);
        assert!(!is_live_segment(prior, now, DEFAULT_SEGMENT_SECS));
        // A future window (clock stepped backward since it was written) is not
        // live either — the engine only ever opens the current window.
        let future = segment_for(now + DEFAULT_SEGMENT_SECS, DEFAULT_SEGMENT_SECS);
        assert!(!is_live_segment(future, now, DEFAULT_SEGMENT_SECS));
    }

    #[test]
    fn property_index_monotonic_across_boundaries() {
        // Walking forward across many periods, the index never decreases and
        // increments by exactly one per period crossed.
        let mut last = segment_for(0, DEFAULT_SEGMENT_SECS);
        for step in 1..50u64 {
            let k = segment_for(step * DEFAULT_SEGMENT_SECS, DEFAULT_SEGMENT_SECS);
            assert_eq!(k.index, last.index + 1);
            last = k;
        }
    }
}
