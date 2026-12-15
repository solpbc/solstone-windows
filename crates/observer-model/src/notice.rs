// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Which state changes earn a desktop notification.
//!
//! The tray shows every state as it happens; a notification interrupts, so it
//! is earned only by a problem that holds and is worth the owner's attention.
//! A problem must persist for its dwell time before it is announced, each
//! problem is announced once, a pause (owner or system) is never announced, and
//! a recovery is announced only after its problem was.

use crate::i18n::{message, Value};
use std::time::Duration;

use crate::{source_owner_name, PauseReason, SourceKind, TrayVisual};

/// Offline only means the journal is out of reach: everything is still saved
/// on this PC, so it is worth a notification only once it has lasted.
pub const OFFLINE_DWELL: Duration = Duration::from_secs(30 * 60);
/// A stopped source is losing material, but the engine retries on its own first.
pub const STOPPED_DWELL: Duration = Duration::from_secs(2 * 60);
/// A refused permission does not clear without the owner; the dwell only rides
/// out a momentary reading.
pub const PERMISSION_DWELL: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// Paired, but the journal is out of reach.
    Offline,
    /// A source or storage faulted.
    Stopped,
    /// Windows is refusing a source.
    NeedsPermission(SourceKind),
}

impl Problem {
    fn from_tray(visual: TrayVisual, blocked: Option<SourceKind>) -> Option<Self> {
        match visual {
            TrayVisual::Offline => Some(Self::Offline),
            TrayVisual::Error => Some(Self::Stopped),
            TrayVisual::NeedsPermission => blocked.map(Self::NeedsPermission),
            TrayVisual::Healthy | TrayVisual::Connecting | TrayVisual::Paused | TrayVisual::Off => {
                None
            }
        }
    }

    fn dwell(self) -> Duration {
        match self {
            Self::Offline => OFFLINE_DWELL,
            Self::Stopped => STOPPED_DWELL,
            Self::NeedsPermission(_) => PERMISSION_DWELL,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    Problem(Problem),
    Recovered(Problem),
}

impl Notice {
    pub fn title(self) -> String {
        match self {
            Self::Problem(Problem::Offline) => {
                message("windows.notice.yourjournalisoutofreach", &[])
            }
            Self::Problem(Problem::Stopped) => message("windows.notice.intakeranintoaproblem", &[]),
            Self::Problem(Problem::NeedsPermission(kind)) => message(
                "windows.notice.theneedsyourpermission",
                &[(
                    "value",
                    Value::String(&(source_owner_name(kind)).to_string()),
                )],
            ),
            Self::Recovered(Problem::Offline) => {
                message("windows.notice.yourjournalisbackinreach", &[])
            }
            Self::Recovered(Problem::Stopped) => {
                message("windows.notice.intakeisrunningagain", &[])
            }
            Self::Recovered(Problem::NeedsPermission(kind)) => message(
                "windows.notice.theisback",
                &[(
                    "value",
                    Value::String(&(source_owner_name(kind)).to_string()),
                )],
            ),
        }
    }

    pub fn body(self) -> String {
        match self {
            Self::Problem(Problem::Offline) => {
                message("windows.notice.solstoneisstilloneverythingissaved", &[])
            }
            Self::Problem(Problem::Stopped) => {
                message("windows.notice.thesolstoneiconinthetaskbarsays", &[])
            }
            Self::Problem(Problem::NeedsPermission(kind)) => message(
                "windows.notice.windowsprivacysettingsareblockingitturn",
                &[(
                    "value",
                    Value::String(&(source_owner_name(kind)).to_string()),
                )],
            ),
            Self::Recovered(Problem::Offline) => {
                message("windows.notice.everythingsavedonthispcisgoing", &[])
            }
            Self::Recovered(Problem::Stopped) => {
                message("windows.notice.everythingyouturnedonisgoinginto", &[])
            }
            Self::Recovered(Problem::NeedsPermission(_)) => {
                message("windows.notice.itsgoingintoyourjournalagain", &[])
            }
        }
    }
}

/// Folds each tray reading into at most one notice.
#[derive(Debug, Default)]
pub struct TransitionNotifier {
    pending: Option<(Problem, u64)>,
    announced: Option<Problem>,
}

impl TransitionNotifier {
    /// Observe the tray state at `now_secs` (any monotonic seconds clock).
    pub fn observe(
        &mut self,
        visual: TrayVisual,
        blocked: Option<SourceKind>,
        now_secs: u64,
    ) -> Option<Notice> {
        self.observe_with_pause(visual, blocked, None, now_secs)
    }

    /// Observe the tray state together with the active pause reason, if any.
    ///
    /// System pauses (`SessionLocked` / `SystemSuspending`) suspend dwell timing
    /// without clearing an already-announced problem, so unlock still emits
    /// `Recovered` if the problem cleared and suppresses duplicate problem
    /// notices if it persists. An owner pause (`Operator` / `None`) or `Off`
    /// ends any active problem quietly.
    pub fn observe_with_pause(
        &mut self,
        visual: TrayVisual,
        blocked: Option<SourceKind>,
        pause: Option<PauseReason>,
        now_secs: u64,
    ) -> Option<Notice> {
        if let Some(problem) = Problem::from_tray(visual, blocked) {
            if self.announced == Some(problem) {
                self.pending = None;
                return None;
            }
            let since = match self.pending {
                Some((pending, since)) if pending == problem => since,
                _ => {
                    self.pending = Some((problem, now_secs));
                    now_secs
                }
            };
            if now_secs.saturating_sub(since) >= problem.dwell().as_secs() {
                self.pending = None;
                self.announced = Some(problem);
                return Some(Notice::Problem(problem));
            }
            return None;
        }

        match visual {
            TrayVisual::Healthy => {
                self.pending = None;
                self.announced.take().map(Notice::Recovered)
            }
            TrayVisual::Paused
                if matches!(
                    pause,
                    Some(PauseReason::SessionLocked | PauseReason::SystemSuspending)
                ) =>
            {
                self.pending = None;
                None
            }
            // The owner chose this; whatever was wrong is no longer the thing
            // to report.
            TrayVisual::Paused | TrayVisual::Off => {
                self.pending = None;
                self.announced = None;
                None
            }
            // The engine passes through starting each time it retries a stopped
            // source, so that does not end the wait for a stop to clear.
            _ => {
                if !matches!(self.pending, Some((Problem::Stopped, _))) {
                    self.pending = None;
                }
                None
            }
        }
    }

    /// The earliest `now_secs` at which a pending dwell could fire on its own
    /// without a state change. Returns `None` when no problem is pending or the
    /// deadline has already passed (e.g. while `Connecting` holds a `Stopped`
    /// dwell across retries, avoiding a hot spin).
    pub fn next_change_secs(&self, now_secs: u64) -> Option<u64> {
        self.pending
            .map(|(problem, since)| since.saturating_add(problem.dwell().as_secs()))
            .filter(|&deadline| deadline > now_secs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_change_secs_tracks_pending_dwell_and_avoids_spin_during_connecting() {
        let mut notifier = TransitionNotifier::default();
        let dwell = Problem::Stopped.dwell().as_secs();

        // Healthy / idle has no scheduled timer.
        assert_eq!(notifier.observe(TrayVisual::Healthy, None, 10), None);
        assert_eq!(notifier.next_change_secs(10), None);

        // Entering Error schedules exact dwell deadline.
        assert_eq!(notifier.observe(TrayVisual::Error, None, 10), None);
        assert_eq!(notifier.next_change_secs(10), Some(10 + dwell));
        assert_eq!(notifier.next_change_secs(10 + dwell - 1), Some(10 + dwell));

        // Passing the deadline while in Connecting retains pending Stopped
        // without returning a past timestamp that would busy-spin sleep_until.
        assert_eq!(
            notifier.observe(TrayVisual::Connecting, None, 10 + dwell),
            None
        );
        assert_eq!(notifier.next_change_secs(10 + dwell), None);

        // Returning to Error immediately fires the retained dwell notice.
        assert_eq!(
            notifier.observe(TrayVisual::Error, None, 10 + dwell + 1),
            Some(Notice::Problem(Problem::Stopped))
        );
        assert_eq!(notifier.next_change_secs(10 + dwell + 1), None);
    }

    fn run(notifier: &mut TransitionNotifier, steps: &[(TrayVisual, u64)]) -> Vec<Notice> {
        steps
            .iter()
            .filter_map(|(visual, at)| notifier.observe(*visual, None, *at))
            .collect()
    }

    #[test]
    fn brief_upload_error_that_clears_on_its_own_produces_no_notice() {
        let mut notifier = TransitionNotifier::default();
        let mut steps = vec![(TrayVisual::Healthy, 0)];
        // A short outage shows offline for a while, then clears on its own.
        steps.extend((1..=20).map(|t| (TrayVisual::Offline, t)));
        steps.extend((21..=40).map(|t| (TrayVisual::Healthy, t)));
        assert!(run(&mut notifier, &steps).is_empty());
    }

    #[test]
    fn brief_source_fault_that_recovers_produces_no_notice() {
        let mut notifier = TransitionNotifier::default();
        let steps = [
            (TrayVisual::Healthy, 0),
            (TrayVisual::Error, 1),
            (TrayVisual::Connecting, 3),
            (TrayVisual::Healthy, 5),
        ];
        assert!(run(&mut notifier, &steps).is_empty());
    }

    #[test]
    fn offline_that_holds_is_announced_once_then_its_recovery() {
        let mut notifier = TransitionNotifier::default();
        let dwell = OFFLINE_DWELL.as_secs();
        let steps = [
            (TrayVisual::Healthy, 0),
            (TrayVisual::Offline, 10),
            (TrayVisual::Offline, 10 + dwell - 1),
            (TrayVisual::Offline, 10 + dwell),
            (TrayVisual::Offline, 10 + dwell * 3),
            (TrayVisual::Healthy, 10 + dwell * 3 + 1),
            (TrayVisual::Healthy, 10 + dwell * 3 + 2),
        ];
        assert_eq!(
            run(&mut notifier, &steps),
            vec![
                Notice::Problem(Problem::Offline),
                Notice::Recovered(Problem::Offline)
            ]
        );
    }

    #[test]
    fn a_stop_that_keeps_failing_through_retries_is_announced() {
        let mut notifier = TransitionNotifier::default();
        let mut steps = Vec::new();
        let mut t = 0;
        while t <= STOPPED_DWELL.as_secs() + 10 {
            steps.push((TrayVisual::Error, t));
            steps.push((TrayVisual::Connecting, t + 1));
            t += 5;
        }
        assert_eq!(
            run(&mut notifier, &steps),
            vec![Notice::Problem(Problem::Stopped)]
        );
    }

    #[test]
    fn pauses_are_never_announced_and_end_a_problem_quietly() {
        let mut notifier = TransitionNotifier::default();
        let dwell = STOPPED_DWELL.as_secs();
        let steps = [
            (TrayVisual::Paused, 0),
            (TrayVisual::Paused, 10 * dwell),
            (TrayVisual::Error, 10 * dwell + 1),
            (TrayVisual::Error, 11 * dwell + 1),
            (TrayVisual::Paused, 11 * dwell + 2),
            (TrayVisual::Healthy, 11 * dwell + 3),
        ];
        assert_eq!(
            run(&mut notifier, &steps),
            vec![Notice::Problem(Problem::Stopped)]
        );
    }

    #[test]
    fn refused_permission_is_announced_after_its_short_dwell() {
        let mut notifier = TransitionNotifier::default();
        let mic = Some(SourceKind::Mic);
        let dwell = PERMISSION_DWELL.as_secs();
        assert_eq!(notifier.observe(TrayVisual::NeedsPermission, mic, 0), None);
        assert_eq!(
            notifier.observe(TrayVisual::NeedsPermission, mic, dwell),
            Some(Notice::Problem(Problem::NeedsPermission(SourceKind::Mic)))
        );
        assert_eq!(
            notifier.observe(TrayVisual::NeedsPermission, mic, dwell * 5),
            None
        );
        assert_eq!(
            notifier.observe(TrayVisual::Healthy, None, dwell * 5 + 1),
            Some(Notice::Recovered(Problem::NeedsPermission(SourceKind::Mic)))
        );
    }

    #[test]
    fn connecting_after_offline_does_not_carry_the_offline_wait() {
        let mut notifier = TransitionNotifier::default();
        let dwell = OFFLINE_DWELL.as_secs();
        let steps = [
            (TrayVisual::Offline, 0),
            (TrayVisual::Connecting, 1),
            (TrayVisual::Offline, dwell),
        ];
        assert!(run(&mut notifier, &steps).is_empty());
    }

    #[test]
    fn session_lock_and_suspend_preserve_announced_problem_across_unlock() {
        let dwell = OFFLINE_DWELL.as_secs();
        for reason in [PauseReason::SessionLocked, PauseReason::SystemSuspending] {
            // Case 1: recovers while locked/sleeping -> emits Recovered on unlock.
            let mut notifier = TransitionNotifier::default();
            assert_eq!(
                notifier.observe_with_pause(TrayVisual::Offline, None, None, 0),
                None
            );
            assert_eq!(
                notifier.observe_with_pause(TrayVisual::Offline, None, None, dwell),
                Some(Notice::Problem(Problem::Offline))
            );
            assert_eq!(
                notifier.observe_with_pause(TrayVisual::Paused, None, Some(reason), dwell + 5),
                None
            );
            assert_eq!(
                notifier.observe_with_pause(TrayVisual::Healthy, None, None, dwell + 60),
                Some(Notice::Recovered(Problem::Offline))
            );

            // Case 2: still failing after unlock -> never re-announces a duplicate Problem.
            let mut still_failing = TransitionNotifier::default();
            assert_eq!(
                still_failing.observe_with_pause(TrayVisual::Offline, None, None, 0),
                None
            );
            assert_eq!(
                still_failing.observe_with_pause(TrayVisual::Offline, None, None, dwell),
                Some(Notice::Problem(Problem::Offline))
            );
            assert_eq!(
                still_failing.observe_with_pause(
                    TrayVisual::Paused,
                    None,
                    Some(reason),
                    dwell + 10
                ),
                None
            );
            assert_eq!(
                still_failing.observe_with_pause(TrayVisual::Offline, None, None, dwell + 20),
                None
            );
            assert_eq!(
                still_failing.observe_with_pause(TrayVisual::Offline, None, None, dwell * 3),
                None
            );
            assert_eq!(
                still_failing.observe_with_pause(TrayVisual::Healthy, None, None, dwell * 3 + 1),
                Some(Notice::Recovered(Problem::Offline))
            );
        }

        // Negative twin: Operator pause still ends an active problem quietly.
        let mut op = TransitionNotifier::default();
        assert_eq!(
            op.observe_with_pause(TrayVisual::Offline, None, None, 0),
            None
        );
        assert_eq!(
            op.observe_with_pause(TrayVisual::Offline, None, None, dwell),
            Some(Notice::Problem(Problem::Offline))
        );
        assert_eq!(
            op.observe_with_pause(
                TrayVisual::Paused,
                None,
                Some(PauseReason::Operator),
                dwell + 5
            ),
            None
        );
        assert_eq!(
            op.observe_with_pause(TrayVisual::Healthy, None, None, dwell + 10),
            None
        );
    }
}
