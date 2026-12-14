// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The honest app-state reducer.
//!
//! The cardinal rule: [`AppPhase::Observing`] is **computed**, never set. The UI
//! and the IPC commands feed *intents* ([`AppEvent`]) into [`reduce`]; the
//! resulting phase is derived from the engine's run flag plus the real reported
//! state of the required sources. There is deliberately no public function that
//! sets the phase to `Observing` — the only way to reach it is for the world to
//! actually be in it.

#![forbid(unsafe_code)]

use observer_model::{AppPhase, PauseReason, PauseSnapshot, SourceKind, SourceReport, SourceState};

/// Intents and facts that move the observer's state. UI commands map to the
/// `Requested*` intents; the engine emits the `Source*`/`Engine*` facts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppEvent {
    /// Operator asked to start observing.
    RequestedStart,
    /// Operator (or the system) asked to pause. `expires_at_epoch_secs` is an
    /// absolute auto-resume deadline the caller derives from a chosen duration
    /// against its own clock; `None` is an indefinite pause (the operator's
    /// "until I resume", or a system lock/suspend pause).
    RequestedPause {
        reason: PauseReason,
        expires_at_epoch_secs: Option<u64>,
    },
    /// Operator asked to resume. Ends the owner's pause and any system pause.
    RequestedResume,
    /// The session unlocked or the machine woke. Ends a system pause only; an
    /// owner's pause holds until the owner resumes or its deadline passes.
    SystemResumed,
    /// The owner's timed pause reached its deadline.
    OwnerPauseExpired,
    /// The engine finished construction + recovery and is ready.
    EngineReady,
    /// A source reported new honest state.
    SourceUpdated(SourceReport),
    /// A required source faulted.
    SourceFaulted(SourceKind),
    /// Segment storage entered or left a persistence fault.
    StorageFaultChanged(bool),
    /// Operator or system enabled or disabled a source.
    SourceEnabled { kind: SourceKind, enabled: bool },
}

/// The owner's pause, with its optional absolute deadline for automatic resume.
/// Reducer working memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OwnerPause {
    pub expires_at_epoch_secs: Option<u64>,
}

/// The reducer's working memory. The public [`phase`](Self::phase) is always
/// recomputed from these facts — there is no settable phase field.
#[derive(Debug, Clone, Default)]
pub struct StateMachine {
    engine_ready: bool,
    run_requested: bool,
    screen_enabled: bool,
    system_audio_enabled: bool,
    mic_enabled: bool,
    desktop_activity_enabled: bool,
    /// The owner's pause and a system (lock/suspend) pause are held apart, so
    /// neither ends the other: an unlock does not end the owner's pause, and the
    /// owner's deadline passing does not resume a locked session.
    owner_pause: Option<OwnerPause>,
    system_pause: Option<PauseReason>,
    storage_faulted: bool,
    screen: Option<SourceState>,
    system_audio: Option<SourceState>,
    mic: Option<SourceState>,
    desktop_activity: Option<SourceState>,
}

impl StateMachine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn engine_ready(&self) -> bool {
        self.engine_ready
    }

    pub fn run_requested(&self) -> bool {
        self.run_requested
    }

    pub fn is_source_enabled(&self, kind: SourceKind) -> bool {
        match kind {
            SourceKind::Screen => self.screen_enabled,
            SourceKind::SystemAudio => self.system_audio_enabled,
            SourceKind::Mic => self.mic_enabled,
            SourceKind::DesktopActivity => self.desktop_activity_enabled,
        }
    }

    pub fn any_source_enabled(&self) -> bool {
        self.screen_enabled
            || self.system_audio_enabled
            || self.mic_enabled
            || self.desktop_activity_enabled
    }

    /// The computed phase.
    /// Order: pause -> !run_requested or nothing enabled -> Idle -> !engine_ready -> Starting ->
    /// storage fault or enabled non-AccessDenied fault -> Error -> any enabled Active -> Observing ->
    /// any enabled None or Inactive -> Starting -> else Idle.
    pub fn phase(&self) -> AppPhase {
        if self.owner_pause.is_some() || self.system_pause.is_some() {
            return AppPhase::Paused;
        }
        if !self.run_requested || !self.any_source_enabled() {
            return AppPhase::Idle;
        }
        if !self.engine_ready {
            return AppPhase::Starting;
        }
        if self.storage_faulted || self.any_enabled_faulted() {
            return AppPhase::Error;
        }
        if self.any_enabled_active() {
            AppPhase::Observing
        } else if self.any_enabled_pending() {
            AppPhase::Starting
        } else {
            AppPhase::Idle
        }
    }

    pub fn is_system_paused(&self) -> bool {
        self.system_pause.is_some()
    }

    fn any_enabled_faulted(&self) -> bool {
        let is_faulted = |opt: &Option<SourceState>| {
            matches!(
                opt,
                Some(SourceState::Faulted { reason, .. })
                    if !matches!(
                        reason,
                        observer_model::ErrorReason::AccessDenied
                            | observer_model::ErrorReason::PolicyUnavailable
                    )
            )
        };
        (self.screen_enabled && is_faulted(&self.screen))
            || (self.system_audio_enabled && is_faulted(&self.system_audio))
            || (self.mic_enabled && is_faulted(&self.mic))
            || (self.desktop_activity_enabled && is_faulted(&self.desktop_activity))
    }

    fn any_enabled_active(&self) -> bool {
        let is_active = |opt: &Option<SourceState>| matches!(opt, Some(SourceState::Active));
        (self.screen_enabled && is_active(&self.screen))
            || (self.system_audio_enabled && is_active(&self.system_audio))
            || (self.mic_enabled && is_active(&self.mic))
            || (self.desktop_activity_enabled && is_active(&self.desktop_activity))
    }

    fn any_enabled_pending(&self) -> bool {
        let is_pending =
            |opt: &Option<SourceState>| opt.is_none() || matches!(opt, Some(SourceState::Inactive));
        (self.screen_enabled && is_pending(&self.screen))
            || (self.system_audio_enabled && is_pending(&self.system_audio))
            || (self.mic_enabled && is_pending(&self.mic))
            || (self.desktop_activity_enabled && is_pending(&self.desktop_activity))
    }
    /// The honest pause snapshot for the health dump, given the current clock.
    /// `None` when not paused; `seconds_remaining` is the live countdown to an
    /// automatic resume for a duration-bounded pause, `None` for an indefinite one.
    /// The owner's pause is reported first: it is the one the owner ends.
    pub fn pause_snapshot(&self, now_epoch_secs: u64) -> Option<PauseSnapshot> {
        let away = self.system_pause.is_some();
        match (self.owner_pause, self.system_pause) {
            (Some(owner), _) => Some(PauseSnapshot {
                reason: PauseReason::Operator,
                seconds_remaining: owner
                    .expires_at_epoch_secs
                    .map(|exp| exp.saturating_sub(now_epoch_secs)),
                away,
            }),
            (None, Some(reason)) => Some(PauseSnapshot {
                reason,
                seconds_remaining: None,
                away,
            }),
            (None, None) => None,
        }
    }

    /// The owner's pause, if one is in effect.
    pub fn owner_pause(&self) -> Option<OwnerPause> {
        self.owner_pause
    }

    /// True when a duration-bounded pause has reached its deadline and the engine
    /// should auto-resume. An indefinite pause never expires on a timer.
    pub fn pause_due_to_expire(&self, now_epoch_secs: u64) -> bool {
        self.owner_pause
            .and_then(|p| p.expires_at_epoch_secs)
            .is_some_and(|exp| now_epoch_secs >= exp)
    }
}

/// The honest-state reduction. Folds one [`AppEvent`] into the machine and
/// returns the freshly *computed* phase. Note: no arm sets `Observing` — it can
/// only emerge from [`StateMachine::phase`] once the world warrants it.
pub fn reduce(state: &mut StateMachine, event: AppEvent) -> AppPhase {
    match event {
        AppEvent::SourceEnabled { kind, enabled } => match kind {
            SourceKind::Screen => state.screen_enabled = enabled,
            SourceKind::SystemAudio => state.system_audio_enabled = enabled,
            SourceKind::Mic => state.mic_enabled = enabled,
            SourceKind::DesktopActivity => state.desktop_activity_enabled = enabled,
        },
        AppEvent::RequestedStart => {
            // Starting does not end a pause: an owner's pause restored at launch holds.
            state.run_requested = true;
        }
        AppEvent::RequestedPause {
            reason: PauseReason::Operator,
            expires_at_epoch_secs,
        } => {
            state.owner_pause = Some(OwnerPause {
                expires_at_epoch_secs,
            });
        }
        AppEvent::RequestedPause { reason, .. } => {
            state.system_pause = Some(reason);
        }
        AppEvent::RequestedResume => {
            state.owner_pause = None;
            state.system_pause = None;
        }
        AppEvent::SystemResumed => {
            state.system_pause = None;
        }
        AppEvent::OwnerPauseExpired => {
            state.owner_pause = None;
        }
        AppEvent::EngineReady => {
            state.engine_ready = true;
        }
        AppEvent::SourceUpdated(report) => match report.kind {
            SourceKind::Screen => state.screen = Some(report.state),
            SourceKind::SystemAudio => state.system_audio = Some(report.state),
            SourceKind::Mic => state.mic = Some(report.state),
            SourceKind::DesktopActivity => state.desktop_activity = Some(report.state),
        },
        AppEvent::SourceFaulted(kind) => {
            let faulted = SourceState::Faulted {
                reason: observer_model::ErrorReason::Unknown,
                detail: "source faulted".into(),
            };
            match kind {
                SourceKind::Screen => state.screen = Some(faulted),
                SourceKind::SystemAudio => state.system_audio = Some(faulted),
                SourceKind::Mic => state.mic = Some(faulted),
                SourceKind::DesktopActivity => state.desktop_activity = Some(faulted),
            }
        }
        AppEvent::StorageFaultChanged(faulted) => {
            state.storage_faulted = faulted;
        }
    }
    state.phase()
}

#[cfg(test)]
mod tests {
    use super::*;
    use observer_model::ErrorReason;

    fn report(kind: SourceKind, state: SourceState) -> SourceReport {
        SourceReport {
            kind,
            state,
            device: None,
        }
    }

    fn enable_all(sm: &mut StateMachine) {
        reduce(
            sm,
            AppEvent::SourceEnabled {
                kind: SourceKind::Screen,
                enabled: true,
            },
        );
        reduce(
            sm,
            AppEvent::SourceEnabled {
                kind: SourceKind::SystemAudio,
                enabled: true,
            },
        );
        reduce(
            sm,
            AppEvent::SourceEnabled {
                kind: SourceKind::Mic,
                enabled: true,
            },
        );
    }

    #[test]
    fn idle_until_start_requested() {
        let sm = StateMachine::new();
        assert_eq!(sm.phase(), AppPhase::Idle);
    }

    #[test]
    fn all_off_is_idle_after_requested_start_and_engine_ready() {
        let mut sm = StateMachine::new();
        reduce(&mut sm, AppEvent::RequestedStart);
        reduce(&mut sm, AppEvent::EngineReady);
        assert_eq!(sm.phase(), AppPhase::Idle);
    }

    #[test]
    fn observing_is_computed_only_when_required_sources_active() {
        let mut sm = StateMachine::new();
        enable_all(&mut sm);
        reduce(&mut sm, AppEvent::RequestedStart);
        reduce(&mut sm, AppEvent::EngineReady);
        // Still Starting: no sources active yet.
        assert_eq!(sm.phase(), AppPhase::Starting);
        reduce(
            &mut sm,
            AppEvent::SourceUpdated(report(SourceKind::Screen, SourceState::Active)),
        );
        assert_eq!(sm.phase(), AppPhase::Observing);
        let p = reduce(
            &mut sm,
            AppEvent::SourceUpdated(report(SourceKind::SystemAudio, SourceState::Active)),
        );
        assert_eq!(p, AppPhase::Observing);
    }

    #[test]
    fn screen_off_plus_system_audio_active_is_observing() {
        let mut sm = StateMachine::new();
        reduce(&mut sm, AppEvent::RequestedStart);
        reduce(&mut sm, AppEvent::EngineReady);
        reduce(
            &mut sm,
            AppEvent::SourceEnabled {
                kind: SourceKind::SystemAudio,
                enabled: true,
            },
        );
        assert_eq!(sm.phase(), AppPhase::Starting);
        reduce(
            &mut sm,
            AppEvent::SourceUpdated(report(SourceKind::SystemAudio, SourceState::Active)),
        );
        assert_eq!(sm.phase(), AppPhase::Observing);
    }

    #[test]
    fn disabled_fault_is_not_error() {
        let mut sm = StateMachine::new();
        reduce(&mut sm, AppEvent::RequestedStart);
        reduce(&mut sm, AppEvent::EngineReady);
        reduce(
            &mut sm,
            AppEvent::SourceEnabled {
                kind: SourceKind::SystemAudio,
                enabled: true,
            },
        );
        reduce(
            &mut sm,
            AppEvent::SourceUpdated(report(SourceKind::SystemAudio, SourceState::Active)),
        );
        assert_eq!(sm.phase(), AppPhase::Observing);

        // Screen is disabled, reports Faulted: phase stays Observing
        let p = reduce(
            &mut sm,
            AppEvent::SourceUpdated(report(
                SourceKind::Screen,
                SourceState::Faulted {
                    reason: ErrorReason::EndpointLost,
                    detail: "endpoint lost".into(),
                },
            )),
        );
        assert_eq!(p, AppPhase::Observing);
    }

    #[test]
    fn access_denied_on_enabled_source_is_not_error() {
        let mut sm = StateMachine::new();
        reduce(&mut sm, AppEvent::RequestedStart);
        reduce(&mut sm, AppEvent::EngineReady);
        reduce(
            &mut sm,
            AppEvent::SourceEnabled {
                kind: SourceKind::Mic,
                enabled: true,
            },
        );
        let p = reduce(
            &mut sm,
            AppEvent::SourceUpdated(report(
                SourceKind::Mic,
                SourceState::Faulted {
                    reason: ErrorReason::AccessDenied,
                    detail: "mic access denied".into(),
                },
            )),
        );
        // Not Error; no active sources, no pending sources -> Idle
        assert_eq!(p, AppPhase::Idle);
    }

    #[test]
    fn no_mic_does_not_block_observing() {
        let mut sm = StateMachine::new();
        enable_all(&mut sm);
        reduce(&mut sm, AppEvent::RequestedStart);
        reduce(&mut sm, AppEvent::EngineReady);
        reduce(
            &mut sm,
            AppEvent::SourceUpdated(report(SourceKind::Screen, SourceState::Active)),
        );
        reduce(
            &mut sm,
            AppEvent::SourceUpdated(report(SourceKind::SystemAudio, SourceState::Active)),
        );
        let p = reduce(
            &mut sm,
            AppEvent::SourceUpdated(report(SourceKind::Mic, SourceState::NoInputDevice)),
        );
        assert_eq!(p, AppPhase::Observing);
    }

    #[test]
    fn required_fault_drops_out_of_observing() {
        let mut sm = StateMachine::new();
        enable_all(&mut sm);
        reduce(&mut sm, AppEvent::RequestedStart);
        reduce(&mut sm, AppEvent::EngineReady);
        reduce(
            &mut sm,
            AppEvent::SourceUpdated(report(SourceKind::Screen, SourceState::Active)),
        );
        reduce(
            &mut sm,
            AppEvent::SourceUpdated(report(SourceKind::SystemAudio, SourceState::Active)),
        );
        assert_eq!(sm.phase(), AppPhase::Observing);
        let p = reduce(
            &mut sm,
            AppEvent::SourceUpdated(report(
                SourceKind::SystemAudio,
                SourceState::Faulted {
                    reason: ErrorReason::EndpointLost,
                    detail: "endpoint gone".into(),
                },
            )),
        );
        assert_eq!(p, AppPhase::Error);
    }

    #[test]
    fn storage_fault_drops_out_of_observing_but_pause_still_wins() {
        let mut sm = StateMachine::new();
        enable_all(&mut sm);
        reduce(&mut sm, AppEvent::RequestedStart);
        reduce(&mut sm, AppEvent::EngineReady);
        reduce(
            &mut sm,
            AppEvent::SourceUpdated(report(SourceKind::Screen, SourceState::Active)),
        );
        reduce(
            &mut sm,
            AppEvent::SourceUpdated(report(SourceKind::SystemAudio, SourceState::Active)),
        );
        assert_eq!(sm.phase(), AppPhase::Observing);

        let p = reduce(&mut sm, AppEvent::StorageFaultChanged(true));
        assert_eq!(p, AppPhase::Error);

        let p = reduce(
            &mut sm,
            AppEvent::RequestedPause {
                reason: PauseReason::Operator,
                expires_at_epoch_secs: None,
            },
        );
        assert_eq!(p, AppPhase::Paused);

        reduce(&mut sm, AppEvent::StorageFaultChanged(false));
        reduce(&mut sm, AppEvent::RequestedResume);
        assert_eq!(sm.phase(), AppPhase::Observing);
    }

    #[test]
    fn pause_overrides_even_when_sources_active() {
        let mut sm = StateMachine::new();
        enable_all(&mut sm);
        reduce(&mut sm, AppEvent::RequestedStart);
        reduce(&mut sm, AppEvent::EngineReady);
        reduce(
            &mut sm,
            AppEvent::SourceUpdated(report(SourceKind::Screen, SourceState::Active)),
        );
        reduce(
            &mut sm,
            AppEvent::SourceUpdated(report(SourceKind::SystemAudio, SourceState::Active)),
        );
        let p = reduce(
            &mut sm,
            AppEvent::RequestedPause {
                reason: PauseReason::Operator,
                expires_at_epoch_secs: None,
            },
        );
        assert_eq!(p, AppPhase::Paused);

        // SourceEnabled during pause does not clear pause
        let p = reduce(
            &mut sm,
            AppEvent::SourceEnabled {
                kind: SourceKind::Screen,
                enabled: false,
            },
        );
        assert_eq!(p, AppPhase::Paused);
    }

    #[test]
    fn indefinite_pause_has_no_remaining_and_never_expires() {
        let mut sm = StateMachine::new();
        reduce(
            &mut sm,
            AppEvent::RequestedPause {
                reason: PauseReason::Operator,
                expires_at_epoch_secs: None,
            },
        );
        let snap = sm.pause_snapshot(1_000).expect("paused");
        assert_eq!(snap.reason, PauseReason::Operator);
        assert_eq!(snap.seconds_remaining, None);
        assert!(!sm.pause_due_to_expire(u64::MAX));
    }

    #[test]
    fn duration_pause_counts_down_then_expires() {
        let mut sm = StateMachine::new();
        // Paused at t=1000 for 900s -> deadline 1900.
        reduce(
            &mut sm,
            AppEvent::RequestedPause {
                reason: PauseReason::Operator,
                expires_at_epoch_secs: Some(1_900),
            },
        );
        assert_eq!(
            sm.pause_snapshot(1_000).unwrap().seconds_remaining,
            Some(900)
        );
        assert_eq!(
            sm.pause_snapshot(1_870).unwrap().seconds_remaining,
            Some(30)
        );
        assert!(!sm.pause_due_to_expire(1_899));
        assert!(sm.pause_due_to_expire(1_900));
        // Past the deadline, remaining saturates at 0 rather than underflowing.
        assert_eq!(sm.pause_snapshot(2_000).unwrap().seconds_remaining, Some(0));
    }

    #[test]
    fn resume_clears_pause_snapshot() {
        let mut sm = StateMachine::new();
        reduce(
            &mut sm,
            AppEvent::RequestedPause {
                reason: PauseReason::Operator,
                expires_at_epoch_secs: Some(1_900),
            },
        );
        reduce(&mut sm, AppEvent::RequestedResume);
        assert!(sm.pause_snapshot(1_000).is_none());
        assert!(!sm.pause_due_to_expire(u64::MAX));
    }
    #[test]
    fn unlock_does_not_end_the_owners_pause() {
        let mut sm = StateMachine::new();
        reduce(
            &mut sm,
            AppEvent::RequestedPause {
                reason: PauseReason::Operator,
                expires_at_epoch_secs: None,
            },
        );
        reduce(
            &mut sm,
            AppEvent::RequestedPause {
                reason: PauseReason::SessionLocked,
                expires_at_epoch_secs: None,
            },
        );
        let p = reduce(&mut sm, AppEvent::SystemResumed);
        assert_eq!(p, AppPhase::Paused);
        let snap = sm.pause_snapshot(1_000).expect("still paused");
        assert_eq!(snap.reason, PauseReason::Operator);
        assert!(!snap.away);
        assert_eq!(
            sm.owner_pause(),
            Some(OwnerPause {
                expires_at_epoch_secs: None
            })
        );
    }

    #[test]
    fn pause_snapshot_carries_away_whenever_system_pause_is_active() {
        let mut sm = StateMachine::new();
        reduce(
            &mut sm,
            AppEvent::RequestedPause {
                reason: PauseReason::Operator,
                expires_at_epoch_secs: Some(1_900),
            },
        );
        let owner_only = sm.pause_snapshot(1_000).expect("operator pause");
        assert_eq!(owner_only.reason, PauseReason::Operator);
        assert!(!owner_only.away);

        for system_reason in [PauseReason::SessionLocked, PauseReason::SystemSuspending] {
            reduce(
                &mut sm,
                AppEvent::RequestedPause {
                    reason: system_reason,
                    expires_at_epoch_secs: None,
                },
            );
            let combined = sm.pause_snapshot(1_000).expect("operator + system pause");
            assert_eq!(combined.reason, PauseReason::Operator);
            assert!(combined.away);

            reduce(&mut sm, AppEvent::SystemResumed);
            let resumed = sm.pause_snapshot(1_000).expect("operator pause remains");
            assert_eq!(resumed.reason, PauseReason::Operator);
            assert!(!resumed.away);
        }

        reduce(&mut sm, AppEvent::RequestedResume);
        for system_reason in [PauseReason::SessionLocked, PauseReason::SystemSuspending] {
            reduce(
                &mut sm,
                AppEvent::RequestedPause {
                    reason: system_reason,
                    expires_at_epoch_secs: None,
                },
            );
            let sys_only = sm.pause_snapshot(1_000).expect("system pause");
            assert_eq!(sys_only.reason, system_reason);
            assert!(sys_only.away);
            reduce(&mut sm, AppEvent::SystemResumed);
        }
    }

    #[test]
    fn owner_deadline_does_not_resume_a_locked_session() {
        let mut sm = StateMachine::new();
        reduce(&mut sm, AppEvent::RequestedStart);
        reduce(
            &mut sm,
            AppEvent::RequestedPause {
                reason: PauseReason::Operator,
                expires_at_epoch_secs: Some(1_900),
            },
        );
        reduce(
            &mut sm,
            AppEvent::RequestedPause {
                reason: PauseReason::SessionLocked,
                expires_at_epoch_secs: None,
            },
        );
        assert!(sm.pause_due_to_expire(1_900));
        let p = reduce(&mut sm, AppEvent::OwnerPauseExpired);
        assert_eq!(p, AppPhase::Paused);
        assert_eq!(
            sm.pause_snapshot(1_900).unwrap().reason,
            PauseReason::SessionLocked
        );
        assert_eq!(sm.owner_pause(), None);
        let p = reduce(&mut sm, AppEvent::SystemResumed);
        assert_ne!(p, AppPhase::Paused);
    }

    #[test]
    fn start_keeps_a_restored_owner_pause() {
        let mut sm = StateMachine::new();
        reduce(
            &mut sm,
            AppEvent::RequestedPause {
                reason: PauseReason::Operator,
                expires_at_epoch_secs: None,
            },
        );
        let p = reduce(&mut sm, AppEvent::RequestedStart);
        assert_eq!(p, AppPhase::Paused);
    }

    #[test]
    fn owner_resume_ends_both_pauses() {
        let mut sm = StateMachine::new();
        reduce(&mut sm, AppEvent::RequestedStart);
        for reason in [PauseReason::Operator, PauseReason::SystemSuspending] {
            reduce(
                &mut sm,
                AppEvent::RequestedPause {
                    reason,
                    expires_at_epoch_secs: None,
                },
            );
        }
        let p = reduce(&mut sm, AppEvent::RequestedResume);
        assert_ne!(p, AppPhase::Paused);
        assert!(sm.pause_snapshot(0).is_none());
    }

    #[test]
    fn observing_with_desktop_activity_only() {
        let mut sm = StateMachine::new();
        reduce(
            &mut sm,
            AppEvent::SourceEnabled {
                kind: SourceKind::DesktopActivity,
                enabled: true,
            },
        );
        reduce(&mut sm, AppEvent::RequestedStart);
        reduce(&mut sm, AppEvent::EngineReady);
        assert_eq!(sm.phase(), AppPhase::Starting);

        let p = reduce(
            &mut sm,
            AppEvent::SourceUpdated(report(SourceKind::DesktopActivity, SourceState::Active)),
        );
        assert_eq!(p, AppPhase::Observing);
    }
}
