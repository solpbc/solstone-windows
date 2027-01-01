// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use crate::i18n::{message, Value};
use crate::{
    AppPhase, ErrorReason, HealthDump, JournalLink, MarkColor, MarkIconSpec, MarkRenderSpec,
    PairingPhase, PauseSnapshot, SourceKind, SourceReport, SourceState, StorageHealth,
    SyncSnapshot,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayVisual {
    Healthy,
    Connecting,
    Paused,
    Offline,
    NeedsPermission,
    Error,
    Off,
}

/// Whether there is anything to pause. `other_source_on` is a source that runs
/// beside capture and leaves the phase idle, so an owner using only that source
/// can still pause it.
pub fn pause_enabled(phase: AppPhase, other_source_on: bool) -> bool {
    matches!(phase, AppPhase::Starting | AppPhase::Observing)
        || (phase == AppPhase::Idle && other_source_on)
}

pub fn resume_enabled(phase: AppPhase) -> bool {
    matches!(phase, AppPhase::Paused)
}

pub fn restart_enabled(phase: AppPhase) -> bool {
    matches!(phase, AppPhase::Error)
}

/// The one menu attention row, in tile order. A fault on a source the owner
/// turned on counts, including a refused permission. Activity is the screen row.
#[allow(clippy::too_many_arguments)]
pub fn attention_source(
    sources: &[SourceReport],
    is_enabled: impl Fn(SourceKind) -> bool,
    browsers_need_attention: bool,
    obsidian_needs_attention: bool,
    screenshots_need_attention: bool,
    folders_need_attention: bool,
    imports_need_attention: bool,
    paused: bool,
    mic_all_disabled: bool,
) -> Option<&'static str> {
    let faulted = |kind: SourceKind| {
        is_enabled(kind)
            && sources.iter().any(|source| {
                source.kind == kind && matches!(source.state, SourceState::Faulted { .. })
            })
    };
    if faulted(SourceKind::Mic) || faulted(SourceKind::SystemAudio) {
        return Some("audio");
    }
    // Missing audio hardware only needs attention when EVERY enabled audio leg
    // cannot start (e.g. mic-only with no mic, or sound-only with no output, or
    // all mics disabled while sound has no output). When computer sound is enabled
    // and can start, a missing microphone stays calm.
    let state_of = |kind: SourceKind| {
        sources
            .iter()
            .find(|source| source.kind == kind)
            .map(|source| &source.state)
    };
    let active = |kind: SourceKind| matches!(state_of(kind), Some(SourceState::Active));
    let mic_missing = matches!(state_of(SourceKind::Mic), Some(SourceState::NoInputDevice));
    let sound_missing = matches!(
        state_of(SourceKind::SystemAudio),
        Some(SourceState::NoInputDevice)
    );
    let mic_can_start = is_enabled(SourceKind::Mic) && !mic_missing && !mic_all_disabled;
    let sound_can_start = is_enabled(SourceKind::SystemAudio) && !sound_missing;
    let any_enabled_missing = (is_enabled(SourceKind::Mic) && mic_missing)
        || (is_enabled(SourceKind::SystemAudio) && sound_missing);
    if !paused
        && any_enabled_missing
        && !mic_can_start
        && !sound_can_start
        && !active(SourceKind::Mic)
        && !active(SourceKind::SystemAudio)
    {
        return Some("audio");
    }
    if faulted(SourceKind::Screen) || faulted(SourceKind::DesktopActivity) {
        return Some("screen");
    }
    if browsers_need_attention {
        return Some("browsers");
    }
    if obsidian_needs_attention {
        return Some("Obsidian");
    }
    if screenshots_need_attention {
        return Some("screenshots");
    }
    if folders_need_attention {
        return Some("folders");
    }
    if imports_need_attention {
        return Some("import");
    }
    None
}

/// How the disabled menu status line reads while paused. `{n}` is whole minutes, rounded up.
pub enum PausedMenuStatus {
    UntilResume,
    LessThanAMinute,
    Minutes(u64),
}

pub fn paused_menu_status(seconds_left: Option<u64>) -> PausedMenuStatus {
    match seconds_left {
        None => PausedMenuStatus::UntilResume,
        Some(secs) if secs < 60 => PausedMenuStatus::LessThanAMinute,
        Some(secs) => PausedMenuStatus::Minutes(secs.div_ceil(60)),
    }
}

fn pairing_notice(sync: &SyncSnapshot) -> Option<String> {
    let id = match sync.pairing.detail.as_deref()? {
        "keyed_retained" | "keyed_unavailable" => "windows.pair.unknown",
        "keyed_unfinished" => "windows.pair.unfinished",
        "keyed_disconnect_failed" => "windows.pair.disconnectfailed",
        "keyed_ended" => "windows.pair.ended",
        _ => return None,
    };
    Some(message(id, &[]))
}

/// Whether this PC has no journal and none on the way: nothing paired, no
/// pairing that ended or failed, and no setup or link part-way through.
pub fn no_journal_yet(dump: &crate::HealthDump) -> bool {
    let setup = &dump.setup;
    let pairing = &dump.sync.pairing;
    pairing.phase == PairingPhase::NotPaired
        && pairing.detail.is_none()
        && !pairing.finish_connecting
        && !pairing.setup_browser_ready
        && setup.handoff_id.is_none()
        && !setup.handoff_deferred
        && !setup.mailbox_busy
        && !setup.handoff_rejected
        && !setup.native_handoff_rejected
        && !setup.handoff_persist_failed
        && !setup.has_deferred_link
}

/// The disabled menu row. While paused it is the time left. Otherwise it is
/// the journal pill.
pub fn menu_status_line(dump: &crate::HealthDump) -> String {
    let status = current_status(dump);
    if dump.pause_save_error.is_some() && dump.storage.is_none() {
        return message(
            "windows.tray.text",
            &[
                ("tooltip", Value::String(&status)),
                (
                    "notice",
                    Value::String(&message("windows.tray.storagefaultforowner", &[])),
                ),
            ],
        );
    }
    status
}

fn current_status(dump: &crate::HealthDump) -> String {
    if dump.storage.is_some() {
        return message("windows.tray.storagefaultforowner", &[]);
    }
    if dump.app_state == AppPhase::Error {
        return owner_fault_detail(&dump.sources, dump.storage.as_ref(), |k| {
            dump.setup.is_enabled(k)
        })
        .unwrap_or_else(|| message("windows.tray.needsarestart", &[]));
    }
    if dump.app_state == AppPhase::Paused {
        let seconds = dump
            .pause
            .as_ref()
            .and_then(|pause| pause.seconds_remaining);
        return match paused_menu_status(seconds) {
            PausedMenuStatus::UntilResume => message("windows.ui.pauseduntilyouresume", &[]),
            PausedMenuStatus::LessThanAMinute => {
                message("windows.ui.pausedlessthanaminuteleft", &[])
            }
            PausedMenuStatus::Minutes(mins) => counted("windows.ui.pausedminutesleft", mins),
        };
    }
    if let Some(notice) = pairing_notice(&dump.sync) {
        return notice;
    }
    let waiting = dump.sync.total_waiting();
    match dump.sync.pairing.phase {
        PairingPhase::NotPaired if dump.sync.pairing.detail.is_none() => {
            if waiting > 0 {
                message(
                    "windows.local.waiting",
                    &[
                        (
                            "count",
                            Value::Cardinal(waiting.min(i32::MAX as u64) as i64),
                        ),
                        ("display", Value::String(&waiting.to_string())),
                    ],
                )
            } else {
                message("windows.ui.onthisdevice", &[])
            }
        }
        PairingPhase::NotPaired => message("windows.desktop.shared.app.notpaired", &[]),
        PairingPhase::Failed if dump.sync.pairing.detail.as_deref() == Some("journal_refused") => {
            if waiting == 0 {
                message("windows.pill.refused", &[])
            } else {
                counted("windows.pill.refusedwaitingcount", waiting)
            }
        }
        PairingPhase::Failed => message("windows.desktop.shared.app.notpaired", &[]),
        PairingPhase::Pairing => message("windows.ui.connecting", &[]),
        PairingPhase::AwaitingConfirmation => {
            if waiting == 0 {
                message("windows.ui.confirmthemark", &[])
            } else {
                counted("windows.pill.heldwaitingcount", waiting)
            }
        }
        PairingPhase::Paired => match dump.sync.journal_link {
            Some(crate::JournalLink::Offline) => {
                if waiting == 0 {
                    message("windows.ui.offline", &[])
                } else {
                    counted("windows.pill.offlinewaitingcount", waiting)
                }
            }
            Some(crate::JournalLink::Connected) => {
                match crate::connected_pill_state(
                    waiting,
                    dump.sync.actively_transferring,
                    dump.sync.syncing_lingers,
                    dump.sync.imports_ready_to_review,
                    dump.sync.imports_held_for_journal,
                ) {
                    crate::ConnectedPillState::Syncing(count) => {
                        counted("windows.pill.syncingcount", count)
                    }
                    crate::ConnectedPillState::SyncingLinger => {
                        message("windows.ui.syncingtoyourjournal", &[])
                    }
                    crate::ConnectedPillState::Waiting(count) => {
                        counted("windows.tray.connectedwaitingcount", count)
                    }
                    crate::ConnectedPillState::JournalUpdate => {
                        message("windows.ui.waitingjournalupdate", &[])
                    }
                    crate::ConnectedPillState::ReadyToReview(count) => {
                        counted("windows.pill.readytoreviewcount", count)
                    }
                    crate::ConnectedPillState::Connected
                        if dump.sync.delivery_confirmed
                            && !dump.sync.holds_uncounted
                            && !dump.sync.has_refused
                            && !dump.sync.imports_need_owner =>
                    {
                        message("windows.tray.connectedallcaughtup", &[])
                    }
                    crate::ConnectedPillState::Connected => message("windows.ui.connected", &[]),
                }
            }
            Some(crate::JournalLink::Connecting) | None => message("windows.ui.connecting", &[]),
        },
    }
}

const FRAME_REACHED_AGO_MS: u64 = 40 * 60 * 1000;

/// A shot can show a paired journal this PC has not reached.
/// Both gates have to be set. A normal launch leaves the live reading alone.
/// The rendered dump changes. Nothing here dials a journal or writes a pair.
pub fn apply_frame_journal(
    dump: &mut HealthDump,
    frame_png: Option<&str>,
    journal: Option<&str>,
    now_ms: u64,
) {
    let Some(frame) = frame_png else {
        return;
    };
    if frame.is_empty() {
        return;
    }
    let Some(raw) = journal else {
        return;
    };
    match raw {
        "connected" => paint_frame(dump, JournalLink::Connected, 0, now_ms),
        "offline" => paint_frame(
            dump,
            JournalLink::Offline,
            0,
            now_ms.saturating_sub(FRAME_REACHED_AGO_MS),
        ),
        other => {
            let Some(count) = other.strip_prefix("offline:") else {
                return;
            };
            let Ok(count) = count.parse::<u64>() else {
                return;
            };
            if count == 0 {
                return;
            }
            paint_frame(
                dump,
                JournalLink::Offline,
                count,
                now_ms.saturating_sub(FRAME_REACHED_AGO_MS),
            );
        }
    }
}

fn paint_frame(dump: &mut HealthDump, link: JournalLink, waiting: u64, reached_ms: u64) {
    dump.sync.pairing.phase = PairingPhase::Paired;
    dump.sync.pairing.mark = Some(frame_mark());
    dump.sync.journal_link = Some(link);
    dump.sync.delivery_confirmed = true;
    dump.sync.upload.pending_segments = waiting;
    dump.sync.upload.last_successful_sync = Some(reached_ms);
}

fn frame_mark() -> MarkRenderSpec {
    MarkRenderSpec {
        icon1: frame_chip("amber", "#E07A3D"),
        icon2: frame_chip("clay", "#C4554A"),
        words: ["bright".into(), "harbor".into()],
    }
}

fn frame_chip(name: &str, hex: &str) -> MarkIconSpec {
    MarkIconSpec {
        name: name.into(),
        svg: r#"<circle cx="12" cy="12" r="4"/>"#.into(),
        color: MarkColor {
            name: name.into(),
            hex: hex.into(),
        },
        rot: 0,
    }
}

/// What the tray says stopped, in owner words. A fault's detail is a diagnostic
/// for the logs and the health dump, never shown here.
pub fn owner_fault_detail(
    sources: &[SourceReport],
    storage: Option<&StorageHealth>,
    is_enabled: impl Fn(crate::SourceKind) -> bool,
) -> Option<String> {
    if storage.is_some() {
        return Some(message("windows.tray.storagefaultforowner", &[]));
    }

    sources
        .iter()
        .filter(|source| is_enabled(source.kind))
        .find_map(|source| match &source.state {
            SourceState::Faulted { reason, .. }
                if !matches!(
                    reason,
                    ErrorReason::AccessDenied | ErrorReason::PolicyUnavailable
                ) =>
            {
                Some(message(
                    "windows.tray.thestoppedgoingintoyourjournal",
                    &[(
                        "value",
                        Value::String(&(source_owner_name(source.kind)).to_string()),
                    )],
                ))
            }
            _ => None,
        })
}

/// The first enabled source that Windows is refusing access to, if any.
pub fn permission_blocked(
    sources: &[SourceReport],
    is_enabled: impl Fn(SourceKind) -> bool,
) -> Option<SourceKind> {
    sources
        .iter()
        .filter(|source| is_enabled(source.kind))
        .find(|source| {
            matches!(
                source.state,
                SourceState::Faulted {
                    reason: ErrorReason::AccessDenied,
                    ..
                }
            )
        })
        .map(|source| source.kind)
}

/// How a source is named in owner-visible copy.
pub fn source_owner_name(kind: SourceKind) -> String {
    match kind {
        SourceKind::Screen => message("windows.ui.screen", &[]),
        SourceKind::SystemAudio => message("windows.desktop.shared.copy.audiosourcesystem", &[]),
        SourceKind::Mic => message("windows.ui.microphone", &[]),
        SourceKind::DesktopActivity => message("windows.ui.desktopactivity", &[]),
    }
}

pub fn classify_tray(
    app: AppPhase,
    sync: &SyncSnapshot,
    pause: Option<&PauseSnapshot>,
    fault_detail: Option<&str>,
    blocked: Option<SourceKind>,
    deliberate_off: bool,
) -> (TrayVisual, String) {
    let (visual, tooltip) = match (app, blocked) {
        // A pause or a fault outranks a refused permission; otherwise the owner
        // has something to turn on in Windows, whatever else is running.
        (AppPhase::Idle | AppPhase::Starting | AppPhase::Observing, Some(kind))
            if !deliberate_off =>
        {
            let needs = message(
                "windows.tray.theneedspermissioninwindowssettings",
                &[(
                    "value",
                    Value::String(&(source_owner_name(kind)).to_string()),
                )],
            );
            let tooltip = if app == AppPhase::Observing {
                message(
                    "windows.tray.onbut",
                    &[("needs", Value::String(&(needs).to_string()))],
                )
            } else {
                needs
            };
            (TrayVisual::NeedsPermission, tooltip)
        }
        _ => classify_phase(app, sync, pause, fault_detail, deliberate_off),
    };

    // Additive: an unknown-journal sighting never changes the tray's visual or
    // otherwise-computed tooltip, it only appends a notice line — same wording
    // as the Settings detail card, earned independently of app phase or pairing
    // state (a sighting can happen while paired-and-healthy just as easily as
    // while reconnecting).
    match sync.unknown_journals.first() {
        Some(sighting) => {
            let notice = match &sighting.address {
                Some(address) => message(
                    "windows.tray.unknownjournalseenat",
                    &[("name", Value::String(&(address).to_string()))],
                ),
                None => message("windows.tray.unknownjournalseenthroughtherelay", &[]),
            };
            (
                visual,
                message(
                    "windows.ui.arg0arg1",
                    &[
                        ("arg0", Value::String(&(tooltip).to_string())),
                        ("arg1", Value::String(&(notice).to_string())),
                    ],
                ),
            )
        }
        None => (visual, tooltip),
    }
}

fn classify_phase(
    app: AppPhase,
    sync: &SyncSnapshot,
    pause: Option<&PauseSnapshot>,
    fault_detail: Option<&str>,
    deliberate_off: bool,
) -> (TrayVisual, String) {
    if app == AppPhase::Observing {
        if let Some(notice) = pairing_notice(sync) {
            return (TrayVisual::Paused, notice);
        }
    }
    match app {
        AppPhase::Idle => {
            if deliberate_off {
                (
                    TrayVisual::Off,
                    message("windows.desktop.shared.app.microphonemodeoff", &[]),
                )
            } else {
                (
                    TrayVisual::Connecting,
                    message("windows.ui.connectingx3d6df245", &[]),
                )
            }
        }
        AppPhase::Starting => (
            TrayVisual::Connecting,
            message("windows.tray.starting", &[]),
        ),
        AppPhase::Paused => {
            let tooltip = match pause.and_then(|p| p.seconds_remaining) {
                Some(secs) => paused_time_left(secs),
                None => message("windows.ui.pausedxa7a9dc5b", &[]),
            };
            (TrayVisual::Paused, tooltip)
        }
        AppPhase::Error => match fault_detail.filter(|detail| !detail.is_empty()) {
            Some(detail) => (TrayVisual::Error, detail.to_string()),
            None => (
                TrayVisual::Error,
                message("windows.tray.needsarestart", &[]),
            ),
        },
        AppPhase::Observing => match sync.pairing.phase {
            PairingPhase::Pairing => (
                TrayVisual::Connecting,
                message("windows.ui.connectingx3d6df245", &[]),
            ),
            PairingPhase::AwaitingConfirmation if sync.pairing.finish_connecting => (
                TrayVisual::Paused,
                message("windows.ui.finishconnectingtoyourjournal", &[]),
            ),
            PairingPhase::AwaitingConfirmation => (
                TrayVisual::Paused,
                message("windows.tray.solstonewaitingforyoutoconfirmyour", &[]),
            ),
            PairingPhase::NotPaired => (
                TrayVisual::Paused,
                message("windows.tray.onnotconnectedtoajournal", &[]),
            ),
            PairingPhase::Failed if sync.pairing.detail.as_deref() == Some("journal_refused") => {
                let waiting = sync.total_waiting();
                let line = if waiting == 0 {
                    message("windows.pill.refused", &[])
                } else {
                    counted("windows.pill.refusedwaitingcount", waiting)
                };
                (TrayVisual::Paused, line)
            }
            PairingPhase::Failed => (
                TrayVisual::Paused,
                message("windows.tray.onnotconnectedtoajournal", &[]),
            ),
            // The presented link, never the upload counters: see `journal_link`.
            PairingPhase::Paired => match sync.journal_link {
                Some(JournalLink::Connected) => (
                    TrayVisual::Healthy,
                    message("windows.tray.onconnectedtoyourjournal", &[]),
                ),
                Some(JournalLink::Offline) => (
                    TrayVisual::Offline,
                    message("windows.tray.onsavedonthispc", &[]),
                ),
                Some(JournalLink::Connecting) | None => (
                    TrayVisual::Connecting,
                    message("windows.ui.connectingx3d6df245", &[]),
                ),
            },
        },
    }
}

/// The tray tooltip while paused: "paused, 14 min left", "paused, 1 hr 2 min
/// left", "paused, less than a minute left". It rounds a part minute up, the
/// same as the menu's status line, so the tooltip and the menu read the same
/// number at the same moment.
fn paused_time_left(secs: u64) -> String {
    if secs < 60 {
        return message("windows.ui.pausedlessthanaminuteleft", &[]);
    }
    let mins = secs.div_ceil(60);
    match (mins / 60, mins % 60) {
        (0, m) => counted("windows.ui.pausedminutesleft", m),
        (h, 0) => counted("windows.ui.pausedhoursleft", h),
        (h, m) => message(
            "windows.ui.pausedhoursminutesleft",
            &[
                ("hours", Value::String(&counted("windows.ui.hourscount", h))),
                (
                    "minutes",
                    Value::String(&counted("windows.ui.minutescount", m)),
                ),
            ],
        ),
    }
}

/// A message about one count.
fn counted(id: &str, count: u64) -> String {
    message(
        id,
        &[("count", Value::Cardinal(count.min(i32::MAX as u64) as i64))],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ErrorReason, PairingState, PauseReason, SourceKind, UploadStatus};

    fn sync(phase: PairingPhase) -> SyncSnapshot {
        SyncSnapshot {
            pairing: PairingState {
                phase,
                journal_label: None,
                detail: None,
                ..Default::default()
            },
            upload: UploadStatus::default(),
            ..Default::default()
        }
    }

    fn tray_visual(
        app: AppPhase,
        sync: &SyncSnapshot,
        pause: Option<&PauseSnapshot>,
        fault_detail: Option<&str>,
    ) -> TrayVisual {
        classify_tray(app, sync, pause, fault_detail, None, false).0
    }

    fn faulted_source(kind: SourceKind, detail: impl Into<String>) -> SourceReport {
        SourceReport {
            kind,
            state: SourceState::Faulted {
                reason: ErrorReason::EndpointLost,
                detail: detail.into(),
            },
            device: None,
        }
    }

    #[test]
    fn classify_connecting_visuals() {
        let idle = SyncSnapshot::default();
        assert_eq!(
            tray_visual(AppPhase::Idle, &idle, None, None),
            TrayVisual::Connecting
        );
        assert_eq!(
            tray_visual(AppPhase::Starting, &idle, None, None),
            TrayVisual::Connecting
        );
        assert_eq!(
            tray_visual(
                AppPhase::Observing,
                &sync(PairingPhase::Pairing),
                None,
                None
            ),
            TrayVisual::Connecting
        );
    }

    #[test]
    fn classify_paused_visuals() {
        let idle = SyncSnapshot::default();
        let indefinite = PauseSnapshot {
            reason: PauseReason::Operator,
            seconds_remaining: None,
            away: false,
        };
        assert_eq!(
            tray_visual(AppPhase::Paused, &idle, Some(&indefinite), None),
            TrayVisual::Paused
        );

        let bounded = PauseSnapshot {
            reason: PauseReason::Operator,
            seconds_remaining: Some(14 * 60 + 30),
            away: false,
        };
        assert_eq!(
            tray_visual(AppPhase::Paused, &idle, Some(&bounded), None),
            TrayVisual::Paused
        );

        assert_eq!(
            tray_visual(
                AppPhase::Observing,
                &sync(PairingPhase::NotPaired),
                None,
                None
            ),
            TrayVisual::Paused
        );
        assert_eq!(
            tray_visual(AppPhase::Observing, &sync(PairingPhase::Failed), None, None),
            TrayVisual::Paused
        );
    }

    #[test]
    fn observing_paired_shows_the_presented_link() {
        let mut paired = sync(PairingPhase::Paired);
        for (link, visual) in [
            (Some(JournalLink::Connected), TrayVisual::Healthy),
            (Some(JournalLink::Connecting), TrayVisual::Connecting),
            (Some(JournalLink::Offline), TrayVisual::Offline),
            (None, TrayVisual::Connecting),
        ] {
            paired.journal_link = link;
            assert_eq!(
                tray_visual(AppPhase::Observing, &paired, None, None),
                visual
            );
        }
    }

    #[test]
    fn upload_counters_do_not_decide_the_link() {
        // A rejected segment, a failed tick or uploads this session are not
        // the link: the journal answered, or it did not.
        let mut paired = sync(PairingPhase::Paired);
        paired.journal_link = Some(JournalLink::Connected);
        paired.upload = UploadStatus {
            recent_error_count: 1,
            last_error_reason: Some("http_503".into()),
            last_error: Some("http_413".into()),
            failed_segments: 4,
            ..UploadStatus::default()
        };
        assert_eq!(
            tray_visual(AppPhase::Observing, &paired, None, None),
            TrayVisual::Healthy
        );

        paired.journal_link = Some(JournalLink::Connecting);
        paired.upload = UploadStatus {
            uploaded_segments: 3,
            last_successful_sync: Some(1),
            ..UploadStatus::default()
        };
        assert_eq!(
            tray_visual(AppPhase::Observing, &paired, None, None),
            TrayVisual::Connecting
        );
    }

    #[test]
    fn observing_not_paired_is_paused_not_offline() {
        let visual = tray_visual(
            AppPhase::Observing,
            &sync(PairingPhase::NotPaired),
            None,
            None,
        );
        assert_eq!(visual, TrayVisual::Paused);
        assert_ne!(visual, TrayVisual::Offline);
    }

    #[test]
    fn observing_failed_is_paused_not_error() {
        let visual = tray_visual(AppPhase::Observing, &sync(PairingPhase::Failed), None, None);
        assert_eq!(visual, TrayVisual::Paused);
        assert_ne!(visual, TrayVisual::Error);
    }

    #[test]
    fn storage_fault_outranks_and_never_shows_its_diagnostic() {
        let sources = vec![faulted_source(SourceKind::Screen, "screen gone")];
        let storage = StorageHealth {
            detail: "Os { code: 112, kind: StorageFull }".into(),
        };

        let detail = owner_fault_detail(&sources, Some(&storage), |_| true).unwrap();
        assert!(!detail.contains("Os {"));
        assert!(!detail.contains("screen gone"));
    }

    #[test]
    fn source_fault_names_the_source_not_its_diagnostic() {
        let sources = vec![faulted_source(
            SourceKind::Screen,
            "[breaker-open] graphics capture item closed",
        )];
        let detail = owner_fault_detail(&sources, None, |_| true);

        let (visual, tooltip) = classify_tray(
            AppPhase::Error,
            &SyncSnapshot::default(),
            None,
            detail.as_deref(),
            None,
            false,
        );
        assert_eq!(visual, TrayVisual::Error);
        assert!(tooltip.contains(&source_owner_name(SourceKind::Screen)));
        assert!(!tooltip.contains("graphics capture"));
    }

    #[test]
    fn no_fault_detail_uses_error_fallback() {
        assert_eq!(owner_fault_detail(&[], None, |_| true), None);
        assert_eq!(
            tray_visual(AppPhase::Error, &SyncSnapshot::default(), None, None),
            TrayVisual::Error
        );
    }

    #[test]
    fn tray_action_enablement_matches_phase() {
        assert!(pause_enabled(AppPhase::Starting, false));
        assert!(pause_enabled(AppPhase::Observing, false));
        assert!(!pause_enabled(AppPhase::Paused, false));
        assert!(!pause_enabled(AppPhase::Error, false));

        // Idle has nothing to pause, unless a source beside capture is on.
        assert!(!pause_enabled(AppPhase::Idle, false));
        assert!(pause_enabled(AppPhase::Idle, true));
        assert!(!pause_enabled(AppPhase::Paused, true));
        assert!(!pause_enabled(AppPhase::Error, true));

        assert!(!resume_enabled(AppPhase::Starting));
        assert!(!resume_enabled(AppPhase::Observing));
        assert!(resume_enabled(AppPhase::Paused));
        assert!(!resume_enabled(AppPhase::Error));

        assert!(!restart_enabled(AppPhase::Starting));
        assert!(!restart_enabled(AppPhase::Observing));
        assert!(!restart_enabled(AppPhase::Paused));
        assert!(restart_enabled(AppPhase::Error));
    }

    #[test]
    fn remaining_formats_minutes_and_hours() {
        for (secs, line) in [
            (0, "paused, less than a minute left"),
            (59, "paused, less than a minute left"),
            (60, "paused, 1 min left"),
            (14 * 60 + 30, "paused, 15 min left"),
            (60 * 60, "paused, 1 hr left"),
            (62 * 60, "paused, 1 hr 2 min left"),
        ] {
            assert_eq!(paused_time_left(secs), line, "{secs}s");
        }
    }

    #[test]
    fn tooltip_and_menu_read_the_same_minutes() {
        for secs in [60, 61, 14 * 60 + 1, 14 * 60 + 30, 15 * 60, 58 * 60 + 1] {
            let PausedMenuStatus::Minutes(menu) = paused_menu_status(Some(secs)) else {
                panic!("{secs}s should read in minutes");
            };
            assert_eq!(
                paused_time_left(secs),
                counted("windows.ui.pausedminutesleft", menu),
                "{secs}s"
            );
        }
    }

    fn sample_mark() -> crate::MarkRenderSpec {
        crate::MarkRenderSpec {
            icon1: crate::MarkIconSpec {
                name: "piano".into(),
                svg: "<path d=\"...\"/>".into(),
                color: crate::MarkColor {
                    name: "blue".into(),
                    hex: "#3b82f6".into(),
                },
                rot: 45,
            },
            icon2: crate::MarkIconSpec {
                name: "key".into(),
                svg: "<path d=\"...\"/>".into(),
                color: crate::MarkColor {
                    name: "purple".into(),
                    hex: "#a855f7".into(),
                },
                rot: 0,
            },
            words: ["liquefy".into(), "smock".into()],
        }
    }

    fn sighting(address: Option<&str>) -> crate::UnknownJournalSighting {
        crate::UnknownJournalSighting {
            address: address.map(|a| a.to_string()),
            expected_mark: sample_mark(),
            responding_mark: None,
        }
    }

    #[test]
    fn unknown_journal_sighting_appends_notice_with_address() {
        let mut clean = sync(PairingPhase::Paired);
        clean.journal_link = Some(JournalLink::Connected);
        clean.unknown_journals = vec![sighting(Some("192.168.1.50:7657"))];

        let (visual, tooltip) = classify_tray(AppPhase::Observing, &clean, None, None, None, false);
        assert_eq!(visual, TrayVisual::Healthy);
        assert_eq!(
            tooltip,
            "on, connected to your journal\nunknown journal seen at 192.168.1.50:7657"
        );
    }

    #[test]
    fn unknown_journal_sighting_appends_notice_through_relay() {
        let mut clean = sync(PairingPhase::Paired);
        clean.journal_link = Some(JournalLink::Connected);
        clean.unknown_journals = vec![sighting(None)];

        let (_, tooltip) = classify_tray(AppPhase::Observing, &clean, None, None, None, false);
        assert_eq!(
            tooltip,
            "on, connected to your journal\nunknown journal seen through the relay"
        );
    }

    #[test]
    fn unknown_journal_sighting_appends_regardless_of_phase() {
        let paused_sync = SyncSnapshot {
            unknown_journals: vec![sighting(Some("10.0.0.1:443"))],
            ..Default::default()
        };
        let indefinite = PauseSnapshot {
            reason: PauseReason::Operator,
            seconds_remaining: None,
            away: false,
        };

        let (visual, tooltip) = classify_tray(
            AppPhase::Paused,
            &paused_sync,
            Some(&indefinite),
            None,
            None,
            false,
        );
        assert_eq!(visual, TrayVisual::Paused);
        assert_eq!(tooltip, "paused\nunknown journal seen at 10.0.0.1:443");
    }

    #[test]
    fn no_unknown_journal_sighting_leaves_tooltip_untouched() {
        let idle = SyncSnapshot::default();
        let (_, tooltip) = classify_tray(AppPhase::Idle, &idle, None, None, None, false);
        assert_eq!(tooltip, "connecting");
        assert!(!tooltip.contains('\n'));
    }

    #[test]
    fn mark_confirmation_classify_tray_awaiting_confirmation_tooltip() {
        let awaiting_sync = sync(PairingPhase::AwaitingConfirmation);
        let (visual, tooltip) =
            classify_tray(AppPhase::Observing, &awaiting_sync, None, None, None, false);
        assert_eq!(visual, TrayVisual::Paused);
        assert_eq!(
            tooltip,
            "solstone · waiting for you to confirm your journal's mark"
        );

        let mut with_sighting = awaiting_sync;
        with_sighting.unknown_journals = vec![sighting(Some("10.0.0.1:443"))];
        let (visual, tooltip) =
            classify_tray(AppPhase::Observing, &with_sighting, None, None, None, false);
        assert_eq!(visual, TrayVisual::Paused);
        assert_eq!(
            tooltip,
            "solstone · waiting for you to confirm your journal's mark\nunknown journal seen at 10.0.0.1:443"
        );
    }

    #[test]
    fn finish_connecting_tooltip_asks_for_no_mark() {
        let mut finishing = sync(PairingPhase::AwaitingConfirmation);
        finishing.pairing.finish_connecting = true;
        let (visual, tooltip) =
            classify_tray(AppPhase::Observing, &finishing, None, None, None, false);
        assert_eq!(visual, TrayVisual::Paused);
        assert!(!tooltip.contains("mark"));
    }

    #[test]
    fn classify_deliberate_off_visual() {
        let idle = SyncSnapshot::default();
        let (visual, tooltip) = classify_tray(AppPhase::Idle, &idle, None, None, None, true);
        assert_eq!(visual, TrayVisual::Off);
        assert_eq!(tooltip, "off");

        // Without deliberate_off, Idle stays connecting
        let (visual2, tooltip2) = classify_tray(AppPhase::Idle, &idle, None, None, None, false);
        assert_eq!(visual2, TrayVisual::Connecting);
        assert_eq!(tooltip2, "connecting");
    }

    #[test]
    fn refused_permission_is_never_shown_as_healthy() {
        let mut clean = sync(PairingPhase::Paired);
        clean.journal_link = Some(JournalLink::Connected);
        let blocked = Some(SourceKind::Mic);

        let (visual, _) = classify_tray(AppPhase::Observing, &clean, None, None, blocked, false);
        assert_eq!(visual, TrayVisual::NeedsPermission);
        // With nothing else enabled the reducer reports idle; still not "connecting".
        let (visual, _) = classify_tray(AppPhase::Idle, &clean, None, None, blocked, false);
        assert_eq!(visual, TrayVisual::NeedsPermission);
    }

    #[test]
    fn pause_and_fault_outrank_a_refused_permission() {
        let idle = SyncSnapshot::default();
        let blocked = Some(SourceKind::Mic);
        let pause = PauseSnapshot {
            reason: PauseReason::Operator,
            seconds_remaining: None,
            away: false,
        };
        let (visual, _) =
            classify_tray(AppPhase::Paused, &idle, Some(&pause), None, blocked, false);
        assert_eq!(visual, TrayVisual::Paused);
        let (visual, _) = classify_tray(AppPhase::Error, &idle, None, None, blocked, false);
        assert_eq!(visual, TrayVisual::Error);
    }

    #[test]
    fn permission_blocked_reads_only_enabled_access_denied_sources() {
        let denied = SourceReport {
            kind: SourceKind::Mic,
            state: SourceState::Faulted {
                reason: ErrorReason::AccessDenied,
                detail: String::new(),
            },
            device: None,
        };
        let other_fault = faulted_source(SourceKind::Screen, "screen gone");
        let sources = [other_fault, denied];
        assert_eq!(
            permission_blocked(&sources, |_| true),
            Some(SourceKind::Mic)
        );
        assert_eq!(
            permission_blocked(&sources, |kind| kind != SourceKind::Mic),
            None
        );
    }

    #[test]
    fn owner_fault_detail_skips_disabled_source() {
        let sources = [
            faulted_source(SourceKind::Screen, "screen broken"),
            faulted_source(SourceKind::Mic, "mic broken"),
        ];
        // Screen is disabled, mic is enabled -> names the mic
        let detail = owner_fault_detail(&sources, None, |k| k == SourceKind::Mic).unwrap();
        assert!(detail.contains(&source_owner_name(SourceKind::Mic)));

        // All disabled -> returns None
        let detail_none = owner_fault_detail(&sources, None, |_| false);
        assert_eq!(detail_none, None);
    }

    fn denied(kind: SourceKind) -> SourceReport {
        SourceReport {
            kind,
            state: SourceState::Faulted {
                reason: ErrorReason::AccessDenied,
                detail: "denied".into(),
            },
            device: None,
        }
    }

    #[test]
    fn attention_names_the_first_source_and_skips_one_that_is_off() {
        let mic = [
            denied(SourceKind::Mic),
            faulted_source(SourceKind::Screen, "x"),
        ];
        assert_eq!(
            attention_source(
                &mic,
                |_| true,
                true,
                true,
                false,
                false,
                false,
                false,
                false
            ),
            Some("audio")
        );
        let screen = [faulted_source(SourceKind::DesktopActivity, "x")];
        assert_eq!(
            attention_source(
                &screen,
                |_| true,
                false,
                false,
                false,
                false,
                false,
                false,
                false
            ),
            Some("screen")
        );
        assert_eq!(
            attention_source(&[], |_| true, true, true, false, false, false, false, false),
            Some("browsers")
        );
        assert_eq!(
            attention_source(
                &[],
                |_| true,
                false,
                true,
                false,
                false,
                false,
                false,
                false
            ),
            Some("Obsidian")
        );
        assert_eq!(
            attention_source(
                &[],
                |_| true,
                false,
                false,
                true,
                false,
                false,
                false,
                false
            ),
            Some("screenshots")
        );
        assert_eq!(
            attention_source(
                &[],
                |_| true,
                false,
                false,
                false,
                true,
                false,
                false,
                false
            ),
            Some("folders")
        );
        assert_eq!(
            attention_source(
                &[],
                |_| true,
                false,
                false,
                false,
                false,
                true,
                false,
                false
            ),
            Some("import")
        );
        assert_eq!(
            attention_source(&[], |_| true, false, true, true, true, true, false, false),
            Some("Obsidian"),
            "in tile order"
        );
        assert_eq!(
            attention_source(
                &[],
                |_| true,
                false,
                false,
                false,
                false,
                false,
                false,
                false
            ),
            None
        );
        let off = [denied(SourceKind::Mic)];
        assert_eq!(
            attention_source(
                &off,
                |_| false,
                false,
                false,
                false,
                false,
                false,
                false,
                false
            ),
            None
        );
    }

    #[test]
    fn missing_audio_hardware_only_triggers_attention_when_no_enabled_leg_can_start() {
        let missing_mic_sound_starting = [
            SourceReport {
                kind: SourceKind::Mic,
                state: SourceState::NoInputDevice,
                device: None,
            },
            SourceReport {
                kind: SourceKind::SystemAudio,
                state: SourceState::Inactive,
                device: None,
            },
        ];
        // Both enabled, mic missing, computer sound starting: stays calm.
        assert_eq!(
            attention_source(
                &missing_mic_sound_starting,
                |k| matches!(k, SourceKind::Mic | SourceKind::SystemAudio),
                false,
                false,
                false,
                false,
                false,
                false,
                false
            ),
            None
        );
        // Mic-only enabled and mic missing: needs attention unless paused.
        assert_eq!(
            attention_source(
                &missing_mic_sound_starting,
                |k| k == SourceKind::Mic,
                false,
                false,
                false,
                false,
                false,
                false,
                false
            ),
            Some("audio")
        );
        assert_eq!(
            attention_source(
                &missing_mic_sound_starting,
                |k| k == SourceKind::Mic,
                false,
                false,
                false,
                false,
                false,
                true,
                false
            ),
            None
        );
        // Sound-only enabled and sound missing: needs attention.
        let missing_sound_mic_inactive = [
            SourceReport {
                kind: SourceKind::Mic,
                state: SourceState::Inactive,
                device: None,
            },
            SourceReport {
                kind: SourceKind::SystemAudio,
                state: SourceState::NoInputDevice,
                device: None,
            },
        ];
        // Mic starting (not all disabled) while sound missing: stays calm.
        assert_eq!(
            attention_source(
                &missing_sound_mic_inactive,
                |k| matches!(k, SourceKind::Mic | SourceKind::SystemAudio),
                false,
                false,
                false,
                false,
                false,
                false,
                false
            ),
            None
        );
        // All mics disabled + sound missing: matches audioTile needs attention.
        assert_eq!(
            attention_source(
                &missing_sound_mic_inactive,
                |k| matches!(k, SourceKind::Mic | SourceKind::SystemAudio),
                false,
                false,
                false,
                false,
                false,
                false,
                true
            ),
            Some("audio")
        );
        // PolicyUnavailable is excluded from owner_fault_detail so unrelated errors name the real fault.
        let policy_and_mic = [
            SourceReport {
                kind: SourceKind::Screen,
                state: SourceState::Faulted {
                    reason: ErrorReason::PolicyUnavailable,
                    detail: String::new(),
                },
                device: None,
            },
            SourceReport {
                kind: SourceKind::Mic,
                state: SourceState::Faulted {
                    reason: ErrorReason::EndpointLost,
                    detail: "gone".into(),
                },
                device: None,
            },
        ];
        let detail = owner_fault_detail(&policy_and_mic, None, |_| true).unwrap();
        assert!(detail.contains("microphone"), "got: {detail}");
        assert!(!detail.contains("screen"), "got: {detail}");
    }

    #[test]
    fn menu_only_reports_a_journal_update_when_other_work_is_quiet() {
        let mut idle = dump_with(PairingPhase::Paired, Some(crate::JournalLink::Connected), 0);
        let wire = serde_json::to_value(&idle).unwrap();
        let caught_up = menu_status_line(&idle);
        idle.sync.imports_held_for_journal = true;
        assert_eq!(serde_json::to_value(&idle).unwrap(), wire);
        let held = message("windows.ui.waitingjournalupdate", &[]);
        assert_eq!(menu_status_line(&idle), held);
        assert_ne!(held, caught_up);
        assert_eq!(idle.sync.total_waiting(), 0);
        idle.sync.imports_ready_to_review = 2;
        assert_eq!(menu_status_line(&idle), held);
        idle.sync.imports_held_for_journal = false;
        assert_eq!(
            menu_status_line(&idle),
            counted("windows.pill.readytoreviewcount", 2)
        );

        let unchanged = |mut dump: HealthDump| {
            let expected = menu_status_line(&dump);
            dump.sync.imports_held_for_journal = true;
            assert_eq!(menu_status_line(&dump), expected);
        };
        let mut other = idle.clone();
        other.storage = Some(StorageHealth {
            detail: "full".into(),
        });
        unchanged(other);
        for phase in [AppPhase::Paused, AppPhase::Error] {
            let mut other = idle.clone();
            other.app_state = phase;
            unchanged(other);
        }
        unchanged(dump_with(PairingPhase::AwaitingConfirmation, None, 0));
        unchanged(dump_with(
            PairingPhase::Paired,
            Some(crate::JournalLink::Offline),
            0,
        ));
        idle.sync.syncing_lingers = true;
        unchanged(idle.clone());
        idle.sync.other_waiting = 1;
        unchanged(idle.clone());
        idle.sync.actively_transferring = true;
        unchanged(idle);
    }

    #[test]
    fn menu_status_line_keeps_ready_to_review_even_when_import_fault_exists() {
        let mut review = dump_with(PairingPhase::Paired, Some(crate::JournalLink::Connected), 0);
        review.sync.imports_ready_to_review = 2;
        assert_eq!(menu_status_line(&review), "2 ready to review");

        // Import faults belong on the import tile and do not suppress ready-to-review.
        let mut fault_and_review = review.clone();
        fault_and_review.sync.imports_need_owner = true;
        assert_eq!(menu_status_line(&fault_and_review), "2 ready to review");

        // Waiting items outrank ready-to-review, splitting active syncing, linger, and calm waiting.
        let mut waiting_and_review = review.clone();
        waiting_and_review.sync.imports_waiting = 1;
        let calm_waiting = menu_status_line(&waiting_and_review);
        assert_ne!(calm_waiting, menu_status_line(&review));
        assert!(calm_waiting.contains('1'));

        let mut syncing_and_review = waiting_and_review.clone();
        syncing_and_review.sync.actively_transferring = true;
        let active_syncing = menu_status_line(&syncing_and_review);
        assert_ne!(active_syncing, calm_waiting);
        assert!(active_syncing.contains('1'));

        let mut linger_and_review = review.clone();
        linger_and_review.sync.syncing_lingers = true;
        let linger_line = menu_status_line(&linger_and_review);
        assert_ne!(linger_line, menu_status_line(&review));
        assert!(!linger_line.chars().any(|ch| ch.is_ascii_digit()));

        // Non-segment other_waiting counts toward total_waiting().
        let mut other_waiting =
            dump_with(PairingPhase::Paired, Some(crate::JournalLink::Connected), 0);
        other_waiting.sync.other_waiting = 3;
        let other_line = menu_status_line(&other_waiting);
        assert!(other_line.contains('3'));
    }

    fn dump_with(
        phase: PairingPhase,
        link: Option<crate::JournalLink>,
        pending: u64,
    ) -> crate::HealthDump {
        crate::HealthDump {
            app_state: AppPhase::Observing,
            sources: Vec::new(),
            frame_rate: None,
            segment_dir: None,
            segment_seconds_remaining: None,
            engine_ready: true,
            version: "test".into(),
            sync: SyncSnapshot {
                pairing: PairingState {
                    phase,
                    ..Default::default()
                },
                upload: UploadStatus {
                    pending_segments: pending,
                    ..Default::default()
                },
                journal_link: link,
                ..Default::default()
            },
            screen_encoder: None,
            exclusions: None,
            storage: None,
            pause: None,
            views: Default::default(),
            pump_degraded: false,
            listener_faults: Default::default(),
            setup: Default::default(),
            pause_save_error: None,
            screenshots_state: None,
        }
    }

    #[test]
    fn menu_status_uses_the_pill_and_rounds_a_pause() {
        let connected = dump_with(PairingPhase::Paired, Some(crate::JournalLink::Connected), 0);
        let offline = dump_with(PairingPhase::Paired, Some(crate::JournalLink::Offline), 3);
        assert_ne!(menu_status_line(&connected), menu_status_line(&offline));
        assert!(menu_status_line(&offline).contains('3'));
        let mut local = dump_with(PairingPhase::NotPaired, None, 0);
        assert!(!menu_status_line(&local).contains('0'));
        local.sync.imports_waiting = 1;
        local.sync.other_waiting = 3;
        assert!(menu_status_line(&local).contains('4'));
        assert_ne!(
            menu_status_line(&local),
            menu_status_line(&dump_with(PairingPhase::Failed, None, 4))
        );
        let mut refused_idle = dump_with(PairingPhase::Failed, None, 0);
        refused_idle.sync.pairing.detail = Some("journal_refused".into());
        assert_eq!(
            menu_status_line(&refused_idle),
            message("windows.pill.refused", &[])
        );
        let mut refused_waiting = dump_with(PairingPhase::Failed, None, 4);
        refused_waiting.sync.pairing.detail = Some("journal_refused".into());
        assert_eq!(
            menu_status_line(&refused_waiting),
            counted("windows.pill.refusedwaitingcount", 4)
        );
        let mut first_attempt_failed = dump_with(PairingPhase::Failed, None, 0);
        first_attempt_failed.sync.pairing.detail = Some("pair_link".into());
        assert_eq!(
            menu_status_line(&first_attempt_failed),
            message("windows.desktop.shared.app.notpaired", &[])
        );
        let mut storage_fault =
            dump_with(PairingPhase::Paired, Some(crate::JournalLink::Connected), 0);
        storage_fault.storage = Some(StorageHealth {
            detail: "disk full".into(),
        });
        assert_eq!(
            menu_status_line(&storage_fault),
            message("windows.tray.storagefaultforowner", &[])
        );
        let mut app_error = dump_with(PairingPhase::Paired, Some(crate::JournalLink::Connected), 0);
        app_error.app_state = AppPhase::Error;
        assert_eq!(
            menu_status_line(&app_error),
            message("windows.tray.needsarestart", &[])
        );

        let mut paused = dump_with(PairingPhase::Paired, Some(crate::JournalLink::Connected), 0);
        paused.app_state = AppPhase::Paused;
        paused.pause = Some(PauseSnapshot {
            reason: PauseReason::Operator,
            seconds_remaining: Some(61),
            away: false,
        });
        let one_minute = {
            let mut dump = paused.clone();
            dump.pause = Some(PauseSnapshot {
                reason: PauseReason::Operator,
                seconds_remaining: Some(60),
                away: false,
            });
            menu_status_line(&dump)
        };
        let two_minutes = menu_status_line(&paused);
        assert!(two_minutes.contains('2'));
        assert_ne!(two_minutes, one_minute);
        paused.pause = Some(PauseSnapshot {
            reason: PauseReason::Operator,
            seconds_remaining: None,
            away: false,
        });
        assert_ne!(menu_status_line(&paused), two_minutes);
    }

    #[test]
    fn tray_and_menu_show_retained_unfinished_and_ended_pairing() {
        for (phase, detail, id) in [
            (
                PairingPhase::Failed,
                "keyed_retained",
                "windows.pair.unknown",
            ),
            (
                PairingPhase::AwaitingConfirmation,
                "keyed_unfinished",
                "windows.pair.unfinished",
            ),
            (PairingPhase::NotPaired, "keyed_ended", "windows.pair.ended"),
        ] {
            let mut dump = dump_with(phase, None, 4);
            dump.sync.pairing.detail = Some(detail.into());
            let expected = message(id, &[]);
            assert_eq!(menu_status_line(&dump), expected);
            assert_eq!(
                classify_phase(AppPhase::Observing, &dump.sync, None, None, false),
                (TrayVisual::Paused, expected)
            );
        }
    }

    #[test]
    fn menu_status_line_is_never_blank() {
        let phases = [
            PairingPhase::NotPaired,
            PairingPhase::Failed,
            PairingPhase::Pairing,
            PairingPhase::AwaitingConfirmation,
            PairingPhase::Paired,
        ];
        for phase in phases {
            for link in [
                None,
                Some(crate::JournalLink::Connected),
                Some(crate::JournalLink::Connecting),
                Some(crate::JournalLink::Offline),
            ] {
                for pending in [0, 4] {
                    let line = menu_status_line(&dump_with(phase, link, pending));
                    assert!(!line.trim().is_empty());
                }
            }
        }
        let quiet = menu_status_line(&dump_with(
            PairingPhase::Paired,
            Some(crate::JournalLink::Offline),
            0,
        ));
        let counted = menu_status_line(&dump_with(
            PairingPhase::Paired,
            Some(crate::JournalLink::Offline),
            4,
        ));
        assert_ne!(quiet, counted);
        assert!(counted.contains('4'));
        assert!(!quiet.chars().any(|ch| ch.is_ascii_digit()));
        assert!(quiet.contains("offline"));
    }

    #[test]
    fn a_journal_is_offered_only_with_none_here_and_none_on_the_way() {
        let local = dump_with(PairingPhase::NotPaired, None, 3);
        assert!(no_journal_yet(&local));
        assert!(!no_journal_yet(&dump_with(
            PairingPhase::Paired,
            Some(crate::JournalLink::Connected),
            0,
        )));
        let on_the_way: [fn(&mut crate::HealthDump); 5] = [
            |dump| dump.sync.pairing.detail = Some("keyed_ended".into()),
            |dump| dump.sync.pairing.finish_connecting = true,
            |dump| dump.sync.pairing.setup_browser_ready = true,
            |dump| dump.setup.handoff_id = Some("handoff".into()),
            |dump| dump.setup.has_deferred_link = true,
        ];
        for change in on_the_way {
            let mut dump = local.clone();
            change(&mut dump);
            assert!(!no_journal_yet(&dump));
        }
    }

    #[test]
    fn frame_journal_stays_off_without_both_gates() {
        let mut dump = dump_with(PairingPhase::NotPaired, None, 0);
        let before = dump.clone();
        apply_frame_journal(&mut dump, None, Some("connected"), 1_000);
        assert_eq!(dump, before);
        apply_frame_journal(&mut dump, Some(""), Some("connected"), 1_000);
        assert_eq!(dump, before);
        apply_frame_journal(&mut dump, Some("frame"), None, 1_000);
        assert_eq!(dump, before);
        apply_frame_journal(&mut dump, Some("frame"), Some("nope"), 1_000);
        assert_eq!(dump, before);
        apply_frame_journal(&mut dump, Some("frame"), Some("offline:0"), 1_000);
        assert_eq!(dump, before);
        apply_frame_journal(&mut dump, Some("frame"), Some("offline:no"), 1_000);
        assert_eq!(dump, before);
    }

    #[test]
    fn frame_journal_connected_and_offline_are_a_paired_reading() {
        let now = 1_700_000_000_000_u64;
        let mut connected = dump_with(PairingPhase::NotPaired, None, 4);
        apply_frame_journal(&mut connected, Some("frame"), Some("connected"), now);
        assert_eq!(connected.sync.pairing.phase, PairingPhase::Paired);
        assert_eq!(connected.sync.journal_link, Some(JournalLink::Connected));
        assert_eq!(connected.sync.upload.pending_segments, 0);
        assert_eq!(connected.sync.upload.last_successful_sync, Some(now));
        assert_eq!(
            connected
                .sync
                .pairing
                .mark
                .as_ref()
                .map(|mark| mark.words.clone()),
            Some(["bright".into(), "harbor".into()])
        );
        assert_eq!(
            menu_status_line(&connected),
            crate::i18n::message("windows.tray.connectedallcaughtup", &[])
        );

        // Something kept back can't go in yet, so connected is all it says.
        connected.sync.holds_uncounted = true;
        assert_eq!(
            menu_status_line(&connected),
            crate::i18n::message("windows.ui.connected", &[])
        );
        connected.sync.holds_uncounted = false;

        // A refused or failed-for-good item stays on this PC, so connected is all it says.
        connected.sync.has_refused = true;
        assert_eq!(
            menu_status_line(&connected),
            crate::i18n::message("windows.ui.connected", &[])
        );
        connected.sync.has_refused = false;

        // A journal that has taken nothing in is connected, and no more.
        connected.sync.delivery_confirmed = false;
        assert_eq!(
            menu_status_line(&connected),
            crate::i18n::message("windows.ui.connected", &[])
        );

        let mut offline = dump_with(PairingPhase::NotPaired, None, 0);
        apply_frame_journal(&mut offline, Some("frame"), Some("offline:12"), now);
        assert_eq!(offline.sync.journal_link, Some(JournalLink::Offline));
        assert_eq!(offline.sync.upload.pending_segments, 12);
        assert_eq!(
            offline.sync.upload.last_successful_sync,
            Some(now - 40 * 60 * 1000)
        );
        assert_eq!(menu_status_line(&offline), "offline · 12 waiting");

        let mut quiet = dump_with(PairingPhase::NotPaired, None, 9);
        apply_frame_journal(&mut quiet, Some("frame"), Some("offline"), now);
        assert_eq!(quiet.sync.upload.pending_segments, 0);
        assert_eq!(menu_status_line(&quiet), "offline");
    }

    #[test]
    fn menu_status_line_precedence_with_has_refused_and_sync_snapshot_serde_default() {
        let mut base = dump_with(PairingPhase::Paired, Some(crate::JournalLink::Connected), 0);
        base.sync.delivery_confirmed = true;
        let caught_up = message("windows.tray.connectedallcaughtup", &[]);
        let connected = message("windows.ui.connected", &[]);
        assert_eq!(menu_status_line(&base), caught_up);

        // Refused or unconfirmed delivery drops from caught up to bare connected.
        let mut refused = base.clone();
        refused.sync.has_refused = true;
        assert_eq!(menu_status_line(&refused), connected);

        // Ordinary import faults never claim caught up even before overlay runs.
        let mut import_fault = base.clone();
        import_fault.sync.imports_need_owner = true;
        assert_eq!(menu_status_line(&import_fault), connected);

        // holds_uncounted + has_refused stays bare connected in the tray.
        let mut both_held = refused.clone();
        both_held.sync.holds_uncounted = true;
        assert_eq!(menu_status_line(&both_held), connected);

        // Higher-priority states outrank both holds_uncounted and has_refused.
        let mut with_review = both_held.clone();
        with_review.sync.imports_ready_to_review = 2;
        assert_eq!(
            menu_status_line(&with_review),
            counted("windows.pill.readytoreviewcount", 2)
        );

        let mut with_journal_hold = with_review.clone();
        with_journal_hold.sync.imports_held_for_journal = true;
        assert_eq!(
            menu_status_line(&with_journal_hold),
            message("windows.ui.waitingjournalupdate", &[])
        );

        let mut with_linger = with_journal_hold.clone();
        with_linger.sync.syncing_lingers = true;
        assert_eq!(
            menu_status_line(&with_linger),
            message("windows.ui.syncingtoyourjournal", &[])
        );

        let mut with_waiting = with_linger.clone();
        with_waiting.sync.other_waiting = 3;
        assert_eq!(
            menu_status_line(&with_waiting),
            counted("windows.tray.connectedwaitingcount", 3)
        );

        // SyncSnapshot serde round-trip defaults missing has_refused to false and preserves true.
        let mut raw = serde_json::to_value(SyncSnapshot::default()).unwrap();
        raw.as_object_mut().unwrap().remove("has_refused");
        let decoded: SyncSnapshot = serde_json::from_value(raw).unwrap();
        assert!(!decoded.has_refused);

        let snap_true = SyncSnapshot {
            has_refused: true,
            ..Default::default()
        };
        let wire = serde_json::to_string(&snap_true).unwrap();
        let round_trip: SyncSnapshot = serde_json::from_str(&wire).unwrap();
        assert!(round_trip.has_refused);
    }

    #[test]
    fn paused_menu_status_rounds_up_and_keeps_indefinite_apart() {
        assert!(matches!(
            paused_menu_status(None),
            PausedMenuStatus::UntilResume
        ));
        assert!(matches!(
            paused_menu_status(Some(59)),
            PausedMenuStatus::LessThanAMinute
        ));
        assert!(matches!(
            paused_menu_status(Some(60)),
            PausedMenuStatus::Minutes(1)
        ));
        assert!(matches!(
            paused_menu_status(Some(61)),
            PausedMenuStatus::Minutes(2)
        ));
    }
}
