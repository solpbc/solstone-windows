// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use std::cell::Cell;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaintOutcome {
    Settled,
    Coalesced,
    Exhausted,
}

/// Coalesces synchronous re-entrant paint requests on the UI thread into at
/// most `MAX_PASSES` sequential passes instead of recursing.
pub struct PaintCoalescer {
    in_progress: Cell<bool>,
    dirty: Cell<bool>,
}

impl PaintCoalescer {
    pub const MAX_PASSES: usize = 4;

    pub const fn new() -> Self {
        Self {
            in_progress: Cell::new(false),
            dirty: Cell::new(false),
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty.get()
    }

    pub fn run(&self, mut pass: impl FnMut()) -> PaintOutcome {
        if self.in_progress.replace(true) {
            self.dirty.set(true);
            return PaintOutcome::Coalesced;
        }
        struct Guard<'a>(&'a PaintCoalescer);
        impl Drop for Guard<'_> {
            fn drop(&mut self) {
                self.0.in_progress.set(false);
                self.0.dirty.set(false);
            }
        }
        let _guard = Guard(self);
        for _ in 0..Self::MAX_PASSES {
            self.dirty.set(false);
            pass();
            if !self.dirty.get() {
                return PaintOutcome::Settled;
            }
        }
        PaintOutcome::Exhausted
    }
}

impl Default for PaintCoalescer {
    fn default() -> Self {
        Self::new()
    }
}

const PROMPT_HANDOFF_GRACE: Duration = Duration::from_secs(5);
const SETTINGS_HANDOFF_GRACE: Duration = Duration::from_secs(30);
const OWNED_DIALOG_CAP: Duration = Duration::from_secs(600);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelloAvailability {
    Available,
    NotEnrolled,
    Unavailable,
    Unsupported,
    Busy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerifierAvailability {
    Available,
    NotConfiguredForUser,
    DeviceNotPresent,
    DisabledByPolicy,
    Other,
}

impl HelloAvailability {
    pub fn is_unavailable(self) -> bool {
        matches!(
            self,
            Self::NotEnrolled | Self::Unavailable | Self::Unsupported
        )
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Available => "available",
            Self::NotEnrolled => "setup",
            Self::Unavailable => "unavailable",
            Self::Unsupported => "unsupported",
            Self::Busy => "busy",
        }
    }

    pub fn classify(
        build_number: Option<u32>,
        interop_ready: bool,
        verifier: Option<VerifierAvailability>,
    ) -> Self {
        let Some(build) = build_number else {
            return Self::Busy;
        };
        if build < 22000 {
            return Self::Unsupported;
        }
        if !interop_ready {
            return Self::Busy;
        }
        match verifier {
            Some(VerifierAvailability::Available) => Self::Available,
            Some(VerifierAvailability::NotConfiguredForUser) => Self::NotEnrolled,
            Some(
                VerifierAvailability::DeviceNotPresent | VerifierAvailability::DisabledByPolicy,
            ) => Self::Unavailable,
            Some(VerifierAvailability::Other) | None => Self::Busy,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewRenderState {
    pub covered: bool,
    pub protected: bool,
    pub state_supported: bool,
    pub state_enabled: bool,
    pub state_unlocked: bool,
    pub trigger_pin_handoff: bool,
}

pub fn derive_view_state(
    availability: HelloAvailability,
    enabled: bool,
    pin: bool,
    pin_handoff_pending: bool,
    admission: &Admission,
) -> ViewRenderState {
    let unavailable = availability.is_unavailable();
    let active_supported = availability == HelloAvailability::Available;
    let covered = enabled
        && if unavailable {
            pin && pin_handoff_pending
        } else {
            admission.covered()
        };
    let protected = enabled && !unavailable;
    let state_supported = matches!(
        availability,
        HelloAvailability::Available | HelloAvailability::NotEnrolled | HelloAvailability::Busy
    ) || enabled;
    let state_enabled = active_supported && enabled;
    let state_unlocked = state_enabled && admission.unlocked();
    let trigger_pin_handoff = enabled && unavailable && pin && pin_handoff_pending;
    ViewRenderState {
        covered,
        protected,
        state_supported,
        state_enabled,
        state_unlocked,
        trigger_pin_handoff,
    }
}

pub fn scale_px(px_at_96: i32, dpi: u32) -> i32 {
    let dpi = dpi.max(96) as i64;
    ((px_at_96 as i64 * dpi + 48) / 96) as i32
}

/// Return the outer journal window title for the current lock-cover state:
/// the localized generic label while covered, and the journal's resolved mark
/// title (or localized unavailable label) when unlocked.
pub fn effective_window_title<'a>(
    covered: bool,
    unlocked_title: &'a str,
    masked_title: &'a str,
) -> &'a str {
    if covered {
        masked_title
    } else {
        unlocked_title
    }
}

/// Result of applying both the outer window title and the native lock cover.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoverApplyOutcome {
    /// Cover and (when required) masked title are applied.
    Applied,
    /// Uncovered update could not be shown while unprotected; skip page eval.
    Stop,
    /// Masking or covering failed while the window must remain covered or protected.
    CloseFailClosed,
}

/// Apply the outer journal window title and native lock cover in fail-closed order:
/// - Locking (`covered == true`): mask the outer title *before* showing the cover.
///   If masking fails, still invoke `show_cover(true)` so the DOM is never left
///   uncovered, leave `applied_title` unchanged, and return `CloseFailClosed`
///   regardless of `protected` (covering PIN handoff when `covered && !protected`).
/// - Unlocking (`covered == false`): drop the cover *before* restoring the mark
///   title so the mark is never revealed while covered. A failed unlocked title
///   write leaves `applied_title` uncached so the next paint retries.
pub fn apply_cover_and_title<SetTitle, ShowCover>(
    covered: bool,
    protected: bool,
    unlocked_title: &str,
    masked_title: &str,
    applied_title: &mut Option<String>,
    mut set_title: SetTitle,
    mut show_cover: ShowCover,
) -> CoverApplyOutcome
where
    SetTitle: FnMut(&str) -> bool,
    ShowCover: FnMut(bool) -> bool,
{
    let desired = effective_window_title(covered, unlocked_title, masked_title);
    let title_matches = applied_title.as_deref() == Some(desired);
    if covered {
        if !title_matches {
            if set_title(desired) {
                *applied_title = Some(desired.to_owned());
            } else {
                let _ = show_cover(true);
                return CoverApplyOutcome::CloseFailClosed;
            }
        }
        if !show_cover(true) {
            return CoverApplyOutcome::CloseFailClosed;
        }
        CoverApplyOutcome::Applied
    } else {
        if !show_cover(false) {
            return if protected {
                CoverApplyOutcome::CloseFailClosed
            } else {
                CoverApplyOutcome::Stop
            };
        }
        if !title_matches && set_title(desired) {
            *applied_title = Some(desired.to_owned());
        }
        CoverApplyOutcome::Applied
    }
}

/// One mounted journal window. Admission is never written to disk.
#[derive(Default)]
pub struct Admission {
    admitted: bool,
    away: Option<Instant>,
    timeout: Option<Duration>,
    generation: u64,
    prompting: bool,
    handoff: Option<(Instant, Duration)>,
    owned_dialog_depth: u32,
    owned_dialog_started: Option<Instant>,
}

impl Admission {
    fn effective_timeout(&self) -> Duration {
        self.timeout.unwrap_or(Duration::from_secs(300))
    }

    pub fn prompting(&self) -> bool {
        self.prompting
    }
    pub fn unlocked(&self) -> bool {
        self.admitted
    }
    pub fn covered(&self) -> bool {
        !self.admitted || self.away.is_some() || self.handoff.is_some()
    }
    pub fn document_changed(&mut self) {
        self.cancel_prompt();
        self.timeout = None;
    }
    fn cancel_prompt(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.prompting = false;
    }
    pub fn lock(&mut self) {
        self.cancel_prompt();
        self.admitted = false;
        self.away = None;
        self.handoff = None;
    }
    pub fn begin_prompt(&mut self) -> Option<u64> {
        if self.prompting || self.admitted {
            return None;
        }
        self.prompting = true;
        Some(self.generation)
    }
    pub fn finish_prompt(&mut self, ticket: u64, verified: bool) -> Option<bool> {
        if !self.prompting || self.generation != ticket {
            return None;
        }
        self.cancel_prompt();
        self.admitted = verified;
        self.away = None;
        self.handoff = None;
        Some(verified)
    }
    /// Keep the journal covered while Windows returns foreground from the Hello dialog
    /// or an owned picker, without immediately expiring an `interval == 0` admission.
    pub fn await_focus_return(&mut self, now: Instant) {
        if !self.admitted {
            return;
        }
        self.away = None;
        self.handoff = Some((now, PROMPT_HANDOFF_GRACE.max(self.effective_timeout())));
    }
    /// Admit an already-open journal view after enabling from Settings without
    /// uncovering it until the owner returns focus to the journal window.
    pub fn admit_from_settings(&mut self, now: Instant) {
        self.cancel_prompt();
        self.admitted = true;
        self.away = None;
        self.handoff = Some((now, SETTINGS_HANDOFF_GRACE.max(self.effective_timeout())));
    }
    pub fn enter_owned_dialog(&mut self, now: Instant) {
        if self.owned_dialog_depth == 0 {
            self.owned_dialog_started = Some(now);
        }
        self.owned_dialog_depth = self.owned_dialog_depth.saturating_add(1);
    }
    pub fn exit_owned_dialog(&mut self, is_foreground: bool, now: Instant) {
        self.owned_dialog_depth = self.owned_dialog_depth.saturating_sub(1);
        if self.owned_dialog_depth > 0 {
            return;
        }
        let expired = self
            .owned_dialog_started
            .take()
            .is_some_and(|started| now.duration_since(started) >= OWNED_DIALOG_CAP);
        if expired {
            self.lock();
            return;
        }
        if !self.admitted {
            return;
        }
        if is_foreground {
            self.away = None;
            self.handoff = None;
        } else {
            self.await_focus_return(now);
        }
    }
    pub fn set_interval(&mut self, seconds: u64) {
        self.timeout = Some(Duration::from_secs(seconds));
    }
    pub fn focus(&mut self, focused: bool, now: Instant) {
        if !self.admitted {
            return;
        }
        if focused {
            if let Some((started, limit)) = self.handoff.take() {
                if now.duration_since(started) >= limit {
                    self.lock();
                } else {
                    self.away = None;
                }
                return;
            }
            if self
                .away
                .is_some_and(|left| now.duration_since(left) >= self.effective_timeout())
            {
                self.lock();
            } else {
                self.away = None;
            }
            return;
        }
        if let Some((started, limit)) = self.handoff {
            if now.duration_since(started) >= limit {
                self.lock();
            }
            return;
        }
        if self.owned_dialog_depth > 0 {
            if self
                .owned_dialog_started
                .is_some_and(|started| now.duration_since(started) >= OWNED_DIALOG_CAP)
            {
                self.lock();
            }
            return;
        }
        self.away.get_or_insert(now);
        if self
            .away
            .is_some_and(|left| now.duration_since(left) >= self.effective_timeout())
        {
            self.lock();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn admitted() -> Admission {
        let mut state = Admission::default();
        let ticket = state.begin_prompt().unwrap();
        assert_eq!(state.finish_prompt(ticket, true), Some(true));
        state
    }
    #[test]
    fn absence_conceals_immediately_and_expires_at_the_boundary() {
        let now = Instant::now();
        let mut state = admitted();
        state.focus(false, now);
        assert!(state.covered());
        state.focus(true, now + Duration::from_secs(299));
        assert!(!state.covered());
        state.set_interval(60);
        state.focus(false, now);
        state.focus(true, now + Duration::from_secs(60));
        assert!(!state.unlocked());
    }
    #[test]
    fn superseded_prompt_cannot_admit_and_a_fresh_prompt_can() {
        let mut state = Admission::default();
        let first = state.begin_prompt().unwrap();
        assert!(state.begin_prompt().is_none());
        state.lock();
        let second = state.begin_prompt().unwrap();
        assert_eq!(state.finish_prompt(first, true), None);
        state.document_changed();
        assert_eq!(state.finish_prompt(second, true), None);
        let third = state.begin_prompt().unwrap();
        state.focus(false, Instant::now());
        assert_eq!(state.finish_prompt(third, true), Some(true));
        state.set_interval(0);
        state.focus(false, Instant::now());
        assert!(!state.unlocked());
    }
    #[test]
    fn document_changed_preserves_admission_and_unfocused_cover() {
        let now = Instant::now();
        let mut state = admitted();
        state.document_changed();
        assert!(state.unlocked());
        assert!(!state.covered());
        state.focus(false, now);
        state.document_changed();
        assert!(state.unlocked());
        assert!(state.covered());
    }
    #[test]
    fn immediate_interval_hello_handoff_avoids_loop_and_still_locks_on_real_blur() {
        let t0 = Instant::now();
        let mut state = Admission::default();
        state.set_interval(0);
        let ticket = state.begin_prompt().unwrap();
        assert_eq!(state.finish_prompt(ticket, true), Some(true));
        // Hello broker still owns foreground when verify returns.
        state.await_focus_return(t0);
        assert!(state.covered());
        assert!(state.unlocked());
        state.focus(false, t0 + Duration::from_millis(50));
        assert!(state.unlocked());
        state.focus(true, t0 + Duration::from_millis(120));
        assert!(state.unlocked());
        assert!(!state.covered());
        // Genuine focus loss afterwards locks immediately.
        state.focus(false, t0 + Duration::from_secs(2));
        assert!(!state.unlocked());
        assert!(state.covered());
        // Expired handoff locks instead of opening stale admission.
        let t2 = t0 + Duration::from_secs(10);
        let ticket2 = state.begin_prompt().unwrap();
        assert_eq!(state.finish_prompt(ticket2, true), Some(true));
        state.await_focus_return(t2);
        state.focus(true, t2 + Duration::from_secs(6));
        assert!(!state.unlocked());
    }
    #[test]
    fn handoff_never_shortens_configured_grace_interval() {
        let t0 = Instant::now();
        let mut state = admitted();
        state.set_interval(60);
        state.await_focus_return(t0);
        state.focus(true, t0 + Duration::from_secs(30));
        assert!(state.unlocked());
        assert!(!state.covered());
    }
    #[test]
    fn owned_dialog_preserves_zero_interval_under_both_win32_orderings_and_caps_abandoned_pickers()
    {
        let t0 = Instant::now();
        // Ordering A: Win32 restores WM_ACTIVATE(true) BEFORE exit_owned_dialog runs.
        let mut a = admitted();
        a.set_interval(0);
        a.enter_owned_dialog(t0);
        a.focus(false, t0 + Duration::from_millis(10));
        a.focus(true, t0 + Duration::from_secs(2));
        a.exit_owned_dialog(true, t0 + Duration::from_secs(2));
        assert!(a.unlocked());
        assert!(!a.covered());

        // Ordering B: exit_owned_dialog runs while dialog still owns foreground, then WM_ACTIVATE(true).
        let mut b = admitted();
        b.set_interval(0);
        b.enter_owned_dialog(t0);
        b.focus(false, t0 + Duration::from_millis(10));
        b.exit_owned_dialog(false, t0 + Duration::from_secs(2));
        assert!(b.covered());
        b.focus(
            true,
            t0 + Duration::from_secs(2) + Duration::from_millis(40),
        );
        assert!(b.unlocked());
        assert!(!b.covered());

        // Screen lock during owned dialog stays locked on exit without underflow.
        let mut c = admitted();
        c.set_interval(0);
        c.enter_owned_dialog(t0);
        c.lock();
        c.exit_owned_dialog(true, t0 + Duration::from_secs(1));
        c.exit_owned_dialog(true, t0 + Duration::from_secs(2));
        assert!(!c.unlocked());
        assert!(c.covered());

        // Abandoned dialog past cap revokes admission.
        let mut d = admitted();
        d.set_interval(0);
        d.enter_owned_dialog(t0);
        d.focus(false, t0 + OWNED_DIALOG_CAP);
        assert!(!d.unlocked());
    }
    #[test]
    fn settings_enable_admits_within_dwell_time_and_respects_lock() {
        let t0 = Instant::now();
        let mut state = Admission::default();
        state.set_interval(0);
        state.admit_from_settings(t0);
        assert!(state.covered());
        assert!(state.unlocked());
        state.focus(true, t0 + Duration::from_secs(12));
        assert!(state.unlocked());
        assert!(!state.covered());

        // Lock clears settings handoff unconditionally.
        state.admit_from_settings(t0);
        state.lock();
        state.focus(true, t0 + Duration::from_secs(1));
        assert!(!state.unlocked());
    }
    #[test]
    fn availability_classification_view_derivation_and_dpi_scaling() {
        assert_eq!(
            HelloAvailability::classify(None, true, Some(VerifierAvailability::Available)),
            HelloAvailability::Busy
        );
        assert_eq!(
            HelloAvailability::classify(Some(19045), true, Some(VerifierAvailability::Available)),
            HelloAvailability::Unsupported
        );
        assert_eq!(
            HelloAvailability::classify(Some(22631), false, None),
            HelloAvailability::Busy
        );
        assert_eq!(
            HelloAvailability::classify(
                Some(22631),
                true,
                Some(VerifierAvailability::DeviceNotPresent)
            ),
            HelloAvailability::Unavailable
        );
        assert_eq!(
            HelloAvailability::classify(
                Some(22631),
                true,
                Some(VerifierAvailability::DisabledByPolicy)
            ),
            HelloAvailability::Unavailable
        );
        assert_eq!(
            HelloAvailability::classify(
                Some(22631),
                true,
                Some(VerifierAvailability::NotConfiguredForUser)
            ),
            HelloAvailability::NotEnrolled
        );
        assert_eq!(
            HelloAvailability::classify(Some(22631), true, Some(VerifierAvailability::Available)),
            HelloAvailability::Available
        );
        assert_eq!(
            HelloAvailability::classify(Some(22631), true, None),
            HelloAvailability::Busy
        );

        let locked = Admission::default();
        // Win11 Unavailable + switch off: no circular journal button.
        let win11_no_hw =
            derive_view_state(HelloAvailability::Unavailable, false, false, false, &locked);
        assert!(!win11_no_hw.state_supported && !win11_no_hw.covered && !win11_no_hw.protected);
        // Win11 NotEnrolled + switch on + no-PIN: drops cover, pauses preview, keeps journal settings button.
        let paused_no_pin =
            derive_view_state(HelloAvailability::NotEnrolled, true, false, false, &locked);
        assert!(
            paused_no_pin.state_supported
                && !paused_no_pin.state_enabled
                && !paused_no_pin.covered
                && !paused_no_pin.protected
        );
        // Win11 Unavailable + switch on + PIN + handoff pending: holds cover until PinReady.
        let paused_pin =
            derive_view_state(HelloAvailability::Unavailable, true, true, true, &locked);
        assert!(
            paused_pin.covered
                && paused_pin.trigger_pin_handoff
                && paused_pin.state_supported
                && !paused_pin.state_enabled
        );
        let paused_pin_done =
            derive_view_state(HelloAvailability::Unavailable, true, true, false, &locked);
        assert!(!paused_pin_done.covered && !paused_pin_done.trigger_pin_handoff);
        // Busy stays fail-closed.
        let busy = derive_view_state(HelloAvailability::Busy, true, false, false, &locked);
        assert!(busy.covered && busy.protected && !busy.state_enabled);

        assert_eq!(scale_px(480, 96), 480);
        assert_eq!(scale_px(480, 144), 720);
        assert_eq!(scale_px(480, 192), 960);
    }

    #[test]
    fn paint_coalescer_coalesces_reentrancy_bounds_loops_and_recovers_from_panic() {
        let coalescer = PaintCoalescer::new();
        let mut passes = 0;
        assert_eq!(
            coalescer.run(|| {
                passes += 1;
                assert!(!coalescer.is_dirty());
            }),
            PaintOutcome::Settled
        );
        assert_eq!(passes, 1);

        // Multiple re-entrant calls during pass 1 coalesce into a single pass 2,
        // and pass 1 sees is_dirty() == true immediately after re-entry.
        let mut passes = 0;
        let mut dirty_seen = false;
        assert_eq!(
            coalescer.run(|| {
                passes += 1;
                if passes == 1 {
                    assert_eq!(
                        coalescer.run(|| panic!("must not recurse")),
                        PaintOutcome::Coalesced
                    );
                    assert_eq!(
                        coalescer.run(|| panic!("must not recurse")),
                        PaintOutcome::Coalesced
                    );
                    dirty_seen = coalescer.is_dirty();
                } else {
                    assert!(!coalescer.is_dirty());
                }
            }),
            PaintOutcome::Settled
        );
        assert!(dirty_seen);
        assert_eq!(passes, 2);

        // Unbounded re-entrancy terminates at MAX_PASSES, signals Exhausted,
        // and clears both flags so subsequent runs still execute cleanly.
        let mut passes = 0;
        assert_eq!(
            coalescer.run(|| {
                passes += 1;
                assert_eq!(coalescer.run(|| {}), PaintOutcome::Coalesced);
            }),
            PaintOutcome::Exhausted
        );
        assert_eq!(passes, PaintCoalescer::MAX_PASSES);
        assert!(!coalescer.is_dirty());
        let mut after_exhausted = 0;
        assert_eq!(
            coalescer.run(|| after_exhausted += 1),
            PaintOutcome::Settled
        );
        assert_eq!(after_exhausted, 1);

        // Panic unwind resets both in_progress and dirty.
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            coalescer.run(|| {
                assert_eq!(coalescer.run(|| {}), PaintOutcome::Coalesced);
                panic!("simulated paint panic");
            });
        }));
        assert!(panicked.is_err());
        assert!(!coalescer.is_dirty());
        let mut after_panic = 0;
        assert_eq!(coalescer.run(|| after_panic += 1), PaintOutcome::Settled);
        assert_eq!(after_panic, 1);
    }

    #[test]
    fn effective_window_title_masks_mark_and_unavailable_titles_while_covered() {
        assert_eq!(
            effective_window_title(true, "amber\u{00B7}cedar", "your journal"),
            "your journal"
        );
        assert_eq!(
            effective_window_title(false, "amber\u{00B7}cedar", "your journal"),
            "amber\u{00B7}cedar"
        );
        assert_eq!(
            effective_window_title(true, "mark\u{00B7}unavailable", "your journal"),
            "your journal"
        );
        assert_eq!(
            effective_window_title(false, "mark\u{00B7}unavailable", "your journal"),
            "mark\u{00B7}unavailable"
        );
    }

    #[test]
    fn apply_cover_and_title_orders_transitions_retries_and_fails_closed() {
        let mut applied = None;
        let events = std::cell::RefCell::new(Vec::new());
        let outcome = apply_cover_and_title(
            true,
            true,
            "amber\u{00B7}cedar",
            "your journal",
            &mut applied,
            |title| {
                events.borrow_mut().push(format!("title:{title}"));
                true
            },
            |covered| {
                events.borrow_mut().push(format!("cover:{covered}"));
                true
            },
        );
        assert_eq!(outcome, CoverApplyOutcome::Applied);
        assert_eq!(
            events.borrow().as_slice(),
            &["title:your journal", "cover:true"]
        );
        assert_eq!(applied.as_deref(), Some("your journal"));

        // Redundant covered repaint skips WM_SETTEXT churn once cached.
        events.borrow_mut().clear();
        let outcome = apply_cover_and_title(
            true,
            true,
            "amber\u{00B7}cedar",
            "your journal",
            &mut applied,
            |title| {
                events.borrow_mut().push(format!("title:{title}"));
                true
            },
            |covered| {
                events.borrow_mut().push(format!("cover:{covered}"));
                true
            },
        );
        assert_eq!(outcome, CoverApplyOutcome::Applied);
        assert_eq!(events.borrow().as_slice(), &["cover:true"]);

        // Unlock drops the cover *before* restoring the mark title.
        events.borrow_mut().clear();
        let outcome = apply_cover_and_title(
            false,
            true,
            "amber\u{00B7}cedar",
            "your journal",
            &mut applied,
            |title| {
                events.borrow_mut().push(format!("title:{title}"));
                false
            },
            |covered| {
                events.borrow_mut().push(format!("cover:{covered}"));
                true
            },
        );
        assert_eq!(outcome, CoverApplyOutcome::Applied);
        assert_eq!(
            events.borrow().as_slice(),
            &["cover:false", "title:amber\u{00B7}cedar"]
        );
        // Failed unlocked title write does not cache, so next paint retries.
        assert_eq!(applied.as_deref(), Some("your journal"));

        events.borrow_mut().clear();
        let outcome = apply_cover_and_title(
            false,
            true,
            "amber\u{00B7}cedar",
            "your journal",
            &mut applied,
            |title| {
                events.borrow_mut().push(format!("title:{title}"));
                true
            },
            |covered| {
                events.borrow_mut().push(format!("cover:{covered}"));
                true
            },
        );
        assert_eq!(outcome, CoverApplyOutcome::Applied);
        assert_eq!(
            events.borrow().as_slice(),
            &["cover:false", "title:amber\u{00B7}cedar"]
        );
        assert_eq!(applied.as_deref(), Some("amber\u{00B7}cedar"));

        // Failed cover hide when unlocking never reveals the mark title.
        let mut locked_applied = Some("your journal".to_owned());
        events.borrow_mut().clear();
        let outcome = apply_cover_and_title(
            false,
            true,
            "amber\u{00B7}cedar",
            "your journal",
            &mut locked_applied,
            |title| {
                events.borrow_mut().push(format!("title:{title}"));
                true
            },
            |covered| {
                events.borrow_mut().push(format!("cover:{covered}"));
                false
            },
        );
        assert_eq!(outcome, CoverApplyOutcome::CloseFailClosed);
        assert_eq!(events.borrow().as_slice(), &["cover:false"]);
        assert_eq!(locked_applied.as_deref(), Some("your journal"));

        // Failed mask write while covered closes fail-closed even when protected == false
        // (lost-Hello PIN handoff), and still invokes show_cover(true) so the DOM stays hidden.
        for protected in [true, false] {
            let mut unlocked_applied = Some("amber\u{00B7}cedar".to_owned());
            events.borrow_mut().clear();
            let outcome = apply_cover_and_title(
                true,
                protected,
                "amber\u{00B7}cedar",
                "your journal",
                &mut unlocked_applied,
                |title| {
                    events.borrow_mut().push(format!("title:{title}"));
                    false
                },
                |covered| {
                    events.borrow_mut().push(format!("cover:{covered}"));
                    true
                },
            );
            assert_eq!(outcome, CoverApplyOutcome::CloseFailClosed);
            assert_eq!(
                events.borrow().as_slice(),
                &["title:your journal", "cover:true"]
            );
            assert_eq!(unlocked_applied.as_deref(), Some("amber\u{00B7}cedar"));
        }

        // Failed cover show while covered && !protected also closes fail-closed.
        let mut pin_applied = None;
        let outcome = apply_cover_and_title(
            true,
            false,
            "amber\u{00B7}cedar",
            "your journal",
            &mut pin_applied,
            |_| true,
            |_| false,
        );
        assert_eq!(outcome, CoverApplyOutcome::CloseFailClosed);
    }
}
