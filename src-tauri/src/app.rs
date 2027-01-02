// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! App composition root.
//!
//! Wires the tray and the IPC command surface, ensures the per-user autostart
//! login item for the copy that owns it, then runs the tray-resident event
//! loop. No window is auto-shown; Settings/About are created on demand (see
//! [`crate::windows`]). The capture
//! engine is constructed here with the concrete platform sources injected at the
//! `observer-model` trait seam (`capture-wgc` / `capture-wasapi`), keeping the
//! engine itself Windows-agnostic.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use capture_engine::{CaptureEngine, EngineCommand, EngineConfig, Sources, SystemClock};
use observer_model::{
    control_client_exit_code, should_emit, AppPhase, HealthDump, LocalOffset, PauseReason,
    SourceKind, SourceState, SyncSnapshot,
};
use pl_transport_win::service::SyncConfig;
use pl_transport_win::{CredentialAccess, UploaderSlot};
use tauri::{Emitter, Manager};
use tokio::sync::{mpsc, oneshot};

pub struct AppState {
    pub commands: mpsc::UnboundedSender<EngineCommand>,
    pub health: Arc<Mutex<HealthDump>>,
    /// Wave-2 pairing/upload snapshot (shared with the engine + sync layer).
    pub sync: Arc<Mutex<SyncSnapshot>>,
    /// Startup-only raw Windows observation reused by About and native host.
    pub about_observation: observer_model::about::WindowsObservation,
    /// Static identity + paths the sync layer needs to pair/upload.
    pub sync_config: SyncConfig,
    /// Wakes the app's health loop on transfer-activity or quarantine changes.
    pub sync_wake: Arc<tokio::sync::Notify>,
    pub _shutdown: Mutex<Option<oneshot::Sender<()>>>,
    pub shutdown_complete: tokio::sync::watch::Receiver<bool>,
    /// Single uploader lifecycle slot; also serializes pair/replace requests.
    pub uploader_slot: tokio::sync::Mutex<UploaderSlot>,
    /// The sole paired credential transport authority shared by upload and bridge.
    pub credential_access: tokio::sync::Mutex<Option<CredentialAccess>>,
    /// Serializes journal opens so parallel user triggers open one journal window,
    /// not two.
    pub journal_open_lock: Arc<tokio::sync::Mutex<()>>,
    /// How often the owner closed a journal window that was still loading.
    pub journal_loads_closed: std::sync::atomic::AtomicU64,
    /// The journal window's label per attempt, and the one that opened.
    pub journal_window: Mutex<journal_window::JournalWindowLabels>,
    /// Active journal window's label and host bridge, cleared only when that
    /// same label is destroyed.
    pub journal_import_host: Mutex<Option<(String, Arc<crate::journal_import::Host>)>>,
    /// Per-window loopback bridge backing the external journal window.
    pub journal_bridge: Arc<Mutex<Option<pl_transport_win::journal_bridge::JournalBridgeHandle>>>,
    /// Native journal export download manager backing `window.solstoneJournalHost` v2.
    pub export_manager: Arc<pl_transport_win::export_download::ExportTransferManager>,
    #[cfg(all(windows, feature = "spl2"))]
    pub link_setup: tokio::sync::Mutex<pl_transport_win::enrollment::setup::Setup>,
    #[cfg(all(windows, feature = "spl2"))]
    pub keyed_dirty: Arc<std::sync::atomic::AtomicBool>,
    pub pairing_admission: std::sync::atomic::AtomicBool,
    /// Capture-exclusion rules controller (shared with the WGC screen source).
    pub exclusions: crate::exclusions::ExclusionController,
    pub setup: Arc<Mutex<observer_model::setup::SetupAuthority>>,
    pub proof: Arc<Mutex<capture_engine::ProofGate>>,
    #[cfg(test)]
    pub probe: Option<Arc<crate::windows::OpenPairProbe>>,
}

/// The observer's device label for the pairing CSR, best-effort.
pub(crate) fn observer_hostname() -> String {
    std::env::var("COMPUTERNAME")
        .ok()
        .filter(|s| !s.is_empty())
        .or_else(|| std::env::var("HOSTNAME").ok().filter(|s| !s.is_empty()))
        .unwrap_or_else(|| "windows-observer".to_string())
}

fn current_raw_facts() -> pl_transport_win::RawDeviceFacts {
    pl_transport_win::RawDeviceFacts {
        name: Some(observer_hostname()),
        platform: Some("windows".to_string()),
        device_type: None,
        app_id: Some("app.solstone.windows".to_string()),
        app_version: Some(env!("CARGO_PKG_VERSION").to_string()),
    }
}

/// Ensure the per-user login item for the copy that owns it. Run on every launch
/// (not gated on a one-shot install signal) and idempotent: it writes only when
/// the entry is missing or stale, so it self-heals an unregistered install.
/// Velopack's locator — the same one the updater relies on — decides which copy
/// this is:
///
/// - **installed** (Setup / winget): always owns the entry;
///
/// Evaluate and apply the pure start-at-login decision for this copy.
/// Returns true if applying the decision failed (so the health snapshot
/// honestly reports `login_apply_failed = true`).
pub(crate) fn apply_login_decision(choice: bool) -> bool {
    use velopack::locator::{auto_locate_app_manifest, LocationContext};

    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(error) => {
            tracing::warn!(
                target: "lifecycle",
                component = "autostart",
                outcome = "current_exe_failed",
                error = %error,
                "autostart evaluate"
            );
            return true;
        }
    };

    let copy_class =
        match auto_locate_app_manifest(LocationContext::FromSpecifiedAppExecutable(exe.clone())) {
            Ok(locator) if locator.get_is_portable() => observer_model::setup::CopyClass::Portable,
            Ok(_) => observer_model::setup::CopyClass::Installed,
            Err(_) => observer_model::setup::CopyClass::Dev,
        };

    let installed_owner_exists = match installed_login_item_owner() {
        Ok(opt) => Some(opt.is_some()),
        Err(error) => {
            tracing::warn!(
                target: "lifecycle",
                component = "autostart",
                outcome = "installed_owner_check_failed",
                error = %error,
                "autostart evaluate"
            );
            None
        }
    };

    let registry_state =
        match platform_win::autostart::login_item_command(platform_win::autostart::LOGIN_ITEM_NAME)
        {
            Ok(Some(cmd)) => observer_model::setup::RegistryReadState::Present(cmd),
            Ok(None) => observer_model::setup::RegistryReadState::Absent,
            Err(_) => observer_model::setup::RegistryReadState::Unreadable,
        };

    let my_command =
        platform_win::autostart::run_command(&exe, &[observer_model::FROM_AUTOSTART_ARG]);

    let decision = observer_model::setup::evaluate_login_decision(
        copy_class,
        Some(choice),
        &registry_state,
        &my_command,
        installed_owner_exists,
    );

    match decision {
        observer_model::setup::LoginDecision::Ensure => {
            match platform_win::autostart::ensure_login_item(
                platform_win::autostart::LOGIN_ITEM_NAME,
                &exe,
                &[observer_model::FROM_AUTOSTART_ARG],
            ) {
                Ok(platform_win::autostart::EnsureOutcome::Registered) => {
                    tracing::info!(
                        target: "lifecycle",
                        component = "autostart",
                        outcome = "registered",
                        "autostart ensure"
                    );
                    false
                }
                Ok(platform_win::autostart::EnsureOutcome::AlreadyCurrent) => {
                    tracing::info!(
                        target: "lifecycle",
                        component = "autostart",
                        outcome = "already_current",
                        "autostart ensure"
                    );
                    false
                }
                Err(error) => {
                    tracing::warn!(
                        target: "lifecycle",
                        component = "autostart",
                        outcome = "failed",
                        error = %error,
                        "autostart ensure"
                    );
                    true
                }
            }
        }
        observer_model::setup::LoginDecision::Remove => {
            match platform_win::autostart::remove_login_item_if_matches(
                platform_win::autostart::LOGIN_ITEM_NAME,
                &exe,
                &[observer_model::FROM_AUTOSTART_ARG],
            ) {
                Ok(removed) => {
                    tracing::info!(
                        target: "lifecycle",
                        component = "autostart",
                        outcome = if removed { "removed" } else { "already_removed" },
                        "autostart remove"
                    );
                    false
                }
                Err(error) => {
                    tracing::warn!(
                        target: "lifecycle",
                        component = "autostart",
                        outcome = "failed",
                        error = %error,
                        "autostart remove"
                    );
                    true
                }
            }
        }
        observer_model::setup::LoginDecision::Leave => {
            tracing::info!(
                target: "lifecycle",
                component = "autostart",
                outcome = "leave",
                "autostart leave"
            );
            false
        }
        observer_model::setup::LoginDecision::Failed => {
            tracing::warn!(
                target: "lifecycle",
                component = "autostart",
                outcome = "failed",
                "autostart decision failed"
            );
            true
        }
    }
}

fn apply_scheme_decision() {
    use velopack::locator::{auto_locate_app_manifest, LocationContext};

    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let copy_class =
        match auto_locate_app_manifest(LocationContext::FromSpecifiedAppExecutable(exe.clone())) {
            Ok(locator) if locator.get_is_portable() => observer_model::setup::CopyClass::Portable,
            Ok(_) => observer_model::setup::CopyClass::Installed,
            Err(_) => observer_model::setup::CopyClass::Dev,
        };

    let Ok(current) = platform_win::scheme::read_scheme_command() else {
        return;
    };

    match observer_model::scheme::scheme_launch_decision(copy_class, current.as_deref(), &exe) {
        observer_model::scheme::SchemeLaunchDecision::Ensure => {
            if let Some(cmd) = observer_model::scheme::scheme_open_command(&exe, "%1") {
                let _ = platform_win::scheme::ensure_scheme_handler(&cmd);
            }
        }
        observer_model::scheme::SchemeLaunchDecision::Leave => {}
    }
}

fn fill_accepted_progress(
    overlay: &mut observer_model::HandoffOverlay,
    progress: &pl_transport_win::handoff::SetupHandoffProgress,
    now_ms: u64,
) {
    overlay.handoff_id = Some(progress.handoff_id.clone());
    overlay.handoff_revision = Some(progress.accepted_unix_ms);
    overlay.handoff_expired = progress.is_expired(now_ms);
    overlay.handoff_expires_unix_ms = Some(progress.expiry_unix_ms());
}

pub(crate) fn update_handoff_overlay(
    data_root: &std::path::Path,
    sync: &Arc<Mutex<observer_model::SyncSnapshot>>,
    setup: &Arc<Mutex<observer_model::setup::SetupAuthority>>,
    pairing_admission: &std::sync::atomic::AtomicBool,
) {
    if observer_model::setup::SETUP_SEQUENCE_ENABLED {
        update_handoff_overlay_enabled(data_root, sync, setup, pairing_admission);
    }
}

pub(crate) fn update_handoff_overlay_enabled(
    data_root: &std::path::Path,
    sync: &Arc<Mutex<observer_model::SyncSnapshot>>,
    setup: &Arc<Mutex<observer_model::setup::SetupAuthority>>,
    pairing_admission: &std::sync::atomic::AtomicBool,
) {
    let outcome = pl_transport_win::handoff::process_mailbox_live(
        data_root,
        || {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64
        },
        || {
            pairing_admission.load(std::sync::atomic::Ordering::Acquire)
                || matches!(
                    sync.lock().unwrap().pairing.phase,
                    observer_model::PairingPhase::Pairing
                        | observer_model::PairingPhase::AwaitingConfirmation
                )
        },
    );
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    let progress = pl_transport_win::handoff::read_active_progress(data_root);
    let mut overlay = observer_model::HandoffOverlay {
        has_deferred_link: pl_transport_win::draft::read_deferred(data_root).is_some(),
        handoff_rejected: pl_transport_win::draft::deferred_rejected(data_root),
        handoff_persist_failed: progress.is_err(),
        ..observer_model::HandoffOverlay::default()
    };
    let readable = progress
        .as_ref()
        .ok()
        .and_then(|progress| progress.as_ref());
    match &outcome {
        Err(_) => {
            overlay.handoff_persist_failed = true;
            if let Some(progress) = readable {
                fill_accepted_progress(&mut overlay, progress, now_ms);
            }
        }
        Ok(pl_transport_win::handoff::MailboxOutcome::Busy) => {
            overlay.mailbox_busy = true;
            if let Some(progress) = readable {
                fill_accepted_progress(&mut overlay, progress, now_ms);
            }
        }
        Ok(pl_transport_win::handoff::MailboxOutcome::Rejected) => {
            overlay.native_handoff_rejected = true;
            if let Some(progress) = readable {
                fill_accepted_progress(&mut overlay, progress, now_ms);
            }
        }
        Ok(pl_transport_win::handoff::MailboxOutcome::Deferred) => {
            overlay.handoff_deferred = true;
            if let Some(progress) = readable {
                fill_accepted_progress(&mut overlay, progress, now_ms);
            }
        }
        Ok(
            pl_transport_win::handoff::MailboxOutcome::Accepted
            | pl_transport_win::handoff::MailboxOutcome::Replay
            | pl_transport_win::handoff::MailboxOutcome::Absent,
        ) => {
            if let Some(progress) = readable {
                fill_accepted_progress(&mut overlay, progress, now_ms);
            }
        }
    }
    if let Some(progress) = readable {
        // This is a renderer hint only: the action revalidates admission and
        // credential authority. A completed H1 must not hide a distinct H2,
        // while unreadable or inconsistent saved authority stays fail-closed.
        match pl_transport_win::PairedState::load(
            &data_root.join(pl_transport_win::credential::PAIRED_STATE_FILE_NAME),
        ) {
            Ok(paired) if paired.retirement_intent.is_none() => {
                match paired.setup_activation.as_ref() {
                    None => overlay.handoff_new_connection = true,
                    Some(activation) => {
                        let bound = paired.credential.as_ref().is_some_and(|credential| {
                            pl_transport_win::ack::JournalIdentity::from_credential(credential)
                                .client_cert_sha256
                                == activation.binding
                        });
                        if bound {
                            overlay.handoff_new_connection =
                                activation.handoff_id != progress.handoff_id;
                            // The handoff this pairing came from, once its journal has
                            // opened, is finished: nothing is left to continue.
                            if !overlay.handoff_new_connection && paired.setup_browser_opened {
                                overlay.handoff_id = None;
                                overlay.handoff_revision = None;
                                overlay.handoff_expired = false;
                                overlay.handoff_expires_unix_ms = None;
                            }
                        } else {
                            overlay.handoff_persist_failed = true;
                        }
                    }
                }
            }
            Ok(_) => {}
            Err(_) => overlay.handoff_persist_failed = true,
        }
    }
    setup.lock().unwrap().set_handoff_overlay(overlay);
}

pub(crate) fn reload_setup(state: &AppState) {
    let data_root = platform_win::local_data_root();
    update_handoff_overlay(
        &data_root,
        &state.sync,
        &state.setup,
        &state.pairing_admission,
    );
}

/// This executable, when it is the installed (Setup) copy: the only copy that
/// owns per-user shell registrations, so a portable or dev copy never takes them over.
fn installed_copy_exe() -> Option<std::path::PathBuf> {
    use velopack::locator::{auto_locate_app_manifest, LocationContext};

    let exe = std::env::current_exe().ok()?;
    let locator =
        auto_locate_app_manifest(LocationContext::FromSpecifiedAppExecutable(exe.clone())).ok()?;
    (!locator.get_is_portable()).then_some(exe)
}

/// The installed (non-portable) copy the login item currently names, if that
/// executable still exists. An unreadable entry is an error, never "no owner",
/// so a portable copy does not overwrite what it could not read.
fn installed_login_item_owner() -> std::io::Result<Option<std::path::PathBuf>> {
    use velopack::locator::{auto_locate_app_manifest, LocationContext};

    let Some(command) =
        platform_win::autostart::login_item_command(platform_win::autostart::LOGIN_ITEM_NAME)?
    else {
        return Ok(None);
    };
    let Some(exe) = platform_win::autostart::login_item_executable(&command) else {
        return Ok(None);
    };
    let installed = exe.is_file()
        && auto_locate_app_manifest(LocationContext::FromSpecifiedAppExecutable(exe.clone()))
            .is_ok_and(|locator| !locator.get_is_portable());
    Ok(installed.then_some(exe))
}

/// Build the sync config from the per-user data layout + the engine's rotation
/// period (so the uploader derives the same segment keys the writer sealed).
fn build_sync_config() -> SyncConfig {
    let host = observer_hostname();
    let journal_version_path = platform_win::local_data_root().join("journal-version.json");
    let state_path =
        platform_win::local_data_root().join(pl_transport_win::credential::PAIRED_STATE_FILE_NAME);
    SyncConfig {
        device_label: host,
        period_secs: EngineConfig::default().segment_secs,
        state_path,
        segments_root: platform_win::segments_dir(),
        local_offset: Arc::new(platform_win::WindowsLocalOffset),
        journal_version: Arc::new(pl_transport_win::JournalVersionController::new(
            journal_version_path,
        )),
        on_new_confirmation: Arc::new(|| {
            crate::obsidian::restart_send();
            crate::screenshots::restart_setup();
            crate::folders::restart_setup();
        }),
        facts_fn: Arc::new(current_raw_facts),
        confirmation: Arc::new(Mutex::new(String::new())),
        tombstone: Arc::new(Mutex::new(None)),
        liveness: Default::default(),
        transfer_activity: Default::default(),
        #[cfg(feature = "awaiting-hold")]
        awaiting_hold: None,
    }
}

/// What the previous reading fed the presenter, to spot a resume.
#[derive(Default)]
struct LinkWatch {
    was_up: bool,
    had_network: bool,
}

/// Whether the paired journal link should stay up and checking.
///
/// Covers `Observing`, `Idle` (non-engine sources only), `Operator`-only `Paused`,
/// and single-source-fault `AppPhase::Error` (`engine_ready == true`), while
/// stopping probes on OS lock/suspend (`away`), cold `Starting` (`!engine_ready`),
/// or engine channel death (`!engine_ready`).
pub(crate) fn journal_link_up(dump: &HealthDump) -> bool {
    dump.engine_ready
        && dump.sync.pairing.phase == observer_model::PairingPhase::Paired
        && !dump.pause.as_ref().is_some_and(|p| {
            p.away
                || matches!(
                    p.reason,
                    PauseReason::SessionLocked | PauseReason::SystemSuspending
                )
        })
}

/// Feed one health reading to the link presenter, and set when the uploader
/// checks the journal: often on mains power, rarely on battery, never while
/// locked/suspending, not paired, engine down, or Windows reports no network.
/// Back from a lock, sleep or no network, a fresh check goes out at once.
fn present_journal_link(
    presenter: &mut observer_model::LinkPresenter,
    watch: &mut LinkWatch,
    liveness: &pl_transport_win::Liveness,
    dump: &HealthDump,
    now_ms: u64,
) -> Option<observer_model::JournalLink> {
    present_journal_link_with(
        presenter,
        watch,
        liveness,
        dump,
        platform_win::on_mains_power(),
        platform_win::network_available(),
        now_ms,
    )
}

fn present_journal_link_with(
    presenter: &mut observer_model::LinkPresenter,
    watch: &mut LinkWatch,
    liveness: &pl_transport_win::Liveness,
    dump: &HealthDump,
    on_mains_power: bool,
    network: bool,
    now_ms: u64,
) -> Option<observer_model::JournalLink> {
    use observer_model::journal_link::{lease_ms, BACKGROUND_CHECK_SECS, FOREGROUND_CHECK_SECS};

    let up = journal_link_up(dump);
    let check_secs = if on_mains_power {
        FOREGROUND_CHECK_SECS
    } else {
        BACKGROUND_CHECK_SECS
    };
    let checking = up && network;
    liveness.set_cadence(if checking { check_secs } else { 0 });
    if checking && !(watch.was_up && watch.had_network) {
        liveness.resumed();
    }
    watch.was_up = up;
    watch.had_network = network;
    presenter.present(
        observer_model::LinkInput {
            up,
            answered: dump.sync.upload.last_successful_sync,
            lease_ms: lease_ms(check_secs),
            network,
        },
        now_ms,
    )
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct SourceWaitingCounts {
    pub browsers: u64,
    pub obsidian: u64,
    pub screenshots: u64,
    pub folders: u64,
    pub takeout_photos: u64,
    pub glow: u64,
    /// A source keeps something that none of the counts above include.
    pub held_back: bool,
    /// A source holds a refused or failed-for-good item that stays on this PC.
    pub has_refused: bool,
}

fn agent_sessions_have_refused(declarations: &[(&str, &str)], waiting: &[(&str, u64)]) -> bool {
    declarations.iter().any(|(name, state)| {
        *state == "needs_attention"
            && waiting
                .iter()
                .find(|(w_name, _)| w_name == name)
                .is_none_or(|(_, count)| *count == 0)
    })
}

/// When to recount what waits on this computer before a journal is paired.
type LocalCountKey = (Option<String>, bool);

/// No uploader runs while not paired, so nothing else counts the sealed
/// segments waiting here. The engine seals a segment before it publishes the
/// dump that moves or closes the open one, and a storage fault clearing means a
/// held-back seal finished, so either change is a moment to recount. `None`
/// once a pairing exists: the uploader's own rescan counts from then on.
fn local_count_key(
    phase: Option<observer_model::PairingPhase>,
    dump: &HealthDump,
) -> Option<LocalCountKey> {
    (phase == Some(observer_model::PairingPhase::NotPaired))
        .then(|| (dump.segment_dir.clone(), dump.storage.is_some()))
}

// Copy just the live queue fields. A pairing can change independently.
fn copy_queue_status(target: &mut SyncSnapshot, source: &SyncSnapshot) {
    target.upload = source.upload.clone();
    target.imports_waiting = source.imports_waiting;
    target.imports_ready_to_review = source.imports_ready_to_review;
    target.imports_need_owner = source.imports_need_owner;
    target.imports_held_for_journal = source.imports_held_for_journal;
}

/// Overlay shared sync fields (including `upload` counters/sources so non-`rx`
/// wakeups never clobber fresh values with a stale watch snapshot), non-segment
/// waiting counts, canonical deduped `waiting_sources`, and active transfer state.
pub(crate) fn apply_sync_overlay(
    dump: &mut HealthDump,
    shared_sync: &Arc<Mutex<SyncSnapshot>>,
    sources: SourceWaitingCounts,
    actively_transferring: bool,
) {
    let agent_waiting = solstone_agent_sessions::waiting();
    let agent_declarations = solstone_agent_sessions::declarations(false);
    apply_sync_overlay_with_agents(
        dump,
        shared_sync,
        sources,
        actively_transferring,
        &agent_waiting,
        &agent_declarations,
    );
}

fn apply_sync_overlay_with_agents(
    dump: &mut HealthDump,
    shared_sync: &Arc<Mutex<SyncSnapshot>>,
    sources: SourceWaitingCounts,
    actively_transferring: bool,
    agent_waiting: &[(&str, u64)],
    agent_declarations: &[(&str, &str)],
) {
    if let Ok(sync) = shared_sync.lock() {
        copy_queue_status(&mut dump.sync, &sync);
    }
    let mut other_waiting = sources
        .browsers
        .saturating_add(sources.obsidian)
        .saturating_add(sources.screenshots)
        .saturating_add(sources.folders)
        .saturating_add(sources.takeout_photos)
        .saturating_add(sources.glow);
    let mut waiting_sources = Vec::new();
    if dump
        .sync
        .upload
        .waiting_primary_sources
        .iter()
        .any(|s| s == "audio")
    {
        waiting_sources.push("audio".to_string());
    }
    if dump
        .sync
        .upload
        .waiting_primary_sources
        .iter()
        .any(|s| s == "screen")
    {
        waiting_sources.push("screen".to_string());
    }
    if sources.browsers > 0 {
        waiting_sources.push("browsers".to_string());
    }
    for &(name, count) in agent_waiting {
        if count > 0 {
            waiting_sources.push(name.to_owned());
            other_waiting = other_waiting.saturating_add(count);
        }
    }
    if sources.obsidian > 0 {
        waiting_sources.push("obsidian".to_string());
    }
    if sources.screenshots > 0 {
        waiting_sources.push("screenshots".to_string());
    }
    if sources.folders > 0 {
        waiting_sources.push("folders".to_string());
    }
    if dump.sync.imports_waiting > 0 || sources.takeout_photos > 0 {
        waiting_sources.push("import".to_string());
    }
    if sources.glow > 0 {
        waiting_sources.push("glow".to_string());
    }
    dump.sync.other_waiting = other_waiting;
    dump.sync.holds_uncounted = sources.held_back;
    dump.sync.has_refused = sources.has_refused
        || dump.sync.imports_need_owner
        || dump.sync.upload.refused_segments > 0
        || dump.sync.upload.quarantined_segments > 0
        || agent_sessions_have_refused(agent_declarations, agent_waiting);
    dump.sync.waiting_sources = waiting_sources;
    dump.sync.actively_transferring = actively_transferring;
}

fn write_back_sync_overlay(
    shared_sync: &Arc<Mutex<SyncSnapshot>>,
    health: &Arc<Mutex<HealthDump>>,
    dump_sync: &SyncSnapshot,
    link: Option<observer_model::JournalLink>,
    delivery_confirmed: bool,
    actively_transferring: bool,
    syncing_lingers: bool,
) {
    if let Ok(mut sync) = shared_sync.lock() {
        sync.delivery_confirmed = delivery_confirmed;
        sync.journal_link = link;
        sync.other_waiting = dump_sync.other_waiting;
        sync.holds_uncounted = dump_sync.holds_uncounted;
        sync.has_refused = dump_sync.has_refused;
        sync.waiting_sources = dump_sync.waiting_sources.clone();
        sync.actively_transferring = actively_transferring;
        sync.syncing_lingers = syncing_lingers;
    }
    if let Ok(mut h) = health.lock() {
        copy_queue_status(&mut h.sync, dump_sync);
        h.sync.journal_link = link;
        h.sync.delivery_confirmed = delivery_confirmed;
        h.sync.other_waiting = dump_sync.other_waiting;
        h.sync.holds_uncounted = dump_sync.holds_uncounted;
        h.sync.has_refused = dump_sync.has_refused;
        h.sync.waiting_sources = dump_sync.waiting_sources.clone();
        h.sync.actively_transferring = actively_transferring;
        h.sync.syncing_lingers = syncing_lingers;
    }
}

fn teardown_engine_watch_closed(
    health: &Arc<Mutex<HealthDump>>,
    shared_sync: &Arc<Mutex<SyncSnapshot>>,
    liveness: &pl_transport_win::Liveness,
) -> HealthDump {
    liveness.set_cadence(0);
    if let Ok(mut sync) = shared_sync.lock() {
        sync.journal_link = None;
        sync.actively_transferring = false;
        sync.syncing_lingers = false;
    }
    let (
        sources,
        mut sync,
        exclusions,
        views,
        pump_degraded,
        listener_faults,
        setup,
        screenshots_state,
    ) = health
        .lock()
        .map(|h| {
            (
                h.sources.clone(),
                h.sync.clone(),
                h.exclusions.clone(),
                h.views.clone(),
                h.pump_degraded,
                h.listener_faults.clone(),
                h.setup.clone(),
                h.screenshots_state,
            )
        })
        .unwrap_or_default();
    if let Ok(shared) = shared_sync.lock() {
        copy_queue_status(&mut sync, &shared);
    }
    sync.journal_link = None;
    sync.actively_transferring = false;
    sync.syncing_lingers = false;
    let terminal = HealthDump {
        app_state: AppPhase::Error,
        sources,
        frame_rate: None,
        segment_dir: None,
        segment_seconds_remaining: None,
        engine_ready: false,
        version: env!("CARGO_PKG_VERSION").to_string(),
        sync,
        screen_encoder: None,
        exclusions,
        storage: None,
        pause: None,
        pause_save_error: None,
        views,
        pump_degraded,
        listener_faults,
        setup,
        screenshots_state,
    };
    if let Ok(mut h) = health.lock() {
        *h = terminal.clone();
    }
    terminal
}

fn app_phase_label(phase: AppPhase) -> &'static str {
    phase.into()
}

fn source_kind_label(kind: SourceKind) -> &'static str {
    kind.into()
}

fn source_state_label(state: &SourceState) -> &'static str {
    match state {
        SourceState::Active => "active",
        SourceState::Inactive => "inactive",
        SourceState::NoInputDevice => "no_input_device",
        SourceState::Faulted { .. } => "faulted",
    }
}

fn log_health_transitions(previous: Option<&HealthDump>, current: &HealthDump) {
    let Some(previous) = previous else {
        return;
    };

    if previous.app_state != current.app_state {
        tracing::info!(
            target: "health",
            from = app_phase_label(previous.app_state),
            to = app_phase_label(current.app_state),
            "app phase changed"
        );
    }

    for source in &current.sources {
        let previous_state = previous
            .sources
            .iter()
            .find(|previous| previous.kind == source.kind)
            .map(|previous| &previous.state);
        if previous_state == Some(&source.state) {
            continue;
        }

        let from = previous_state.map(source_state_label).unwrap_or("missing");
        let to = source_state_label(&source.state);
        match &source.state {
            SourceState::Faulted { reason, .. } => tracing::warn!(
                target: "health",
                source = source_kind_label(source.kind),
                from,
                to,
                reason = ?reason,
                "source state changed"
            ),
            _ => tracing::info!(
                target: "health",
                source = source_kind_label(source.kind),
                from,
                to,
                "source state changed"
            ),
        }
    }
}

// Keep opening in Rust. The plugin's default script cancels new-window anchor navigation
// before the Journal's native callbacks, then calls an IPC permission that the
// remote dashboard does not have. The shell's fixed-URL commands also use Rust.
pub(crate) fn native_opener_plugin() -> impl tauri::plugin::Plugin<tauri::Wry> {
    tauri_plugin_opener::Builder::new()
        .open_js_links_on_click(false)
        .build()
}

fn open_source_counters(data_root: &std::path::Path) -> Option<source_counters::SharedCounters> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0);
    let offset = match platform_win::WindowsLocalOffset.local_zone(now) {
        Ok(zone) => zone.utc_offset_seconds,
        Err(error) => {
            tracing::warn!(target: "storage", ?error, "counters skipped, local date unavailable");
            return None;
        }
    };
    let today = source_counters::calendar_date(now, offset);
    match source_counters::SharedCounters::open(data_root, &today) {
        Ok(counters) => Some(counters),
        Err(error) => {
            tracing::warn!(target: "storage", %error, "counters unavailable");
            None
        }
    }
}

/// Boot the tray-resident observer.
pub fn run(
    open_view: Option<observer_model::View>,
    surface_on_launch: bool,
    reload_setup: bool,
    ingress: observer_model::journal_target::LaunchIngressPlan,
) {
    let open_journal_on_launch = ingress.open_journal();
    let warm_journal_verb = ingress.warm_journal_verb();
    let show_failure = ingress.show_failure_on_unacknowledged();
    let journal_link_on_launch = ingress.journal_link;
    let social_join_on_launch = ingress.social_join;
    let web_tile_on_launch = ingress.web_tile;
    let notice_on_launch = ingress.notice;
    drop(ingress.steps);
    tracing::info!(
        target: "lifecycle",
        version = env!("CARGO_PKG_VERSION"),
        build = if cfg!(debug_assertions) { "debug" } else { "release" },
        "boot"
    );

    let app = tauri::Builder::default()
        .manage(crate::logs::LogExports::default())
        // Backend-only browser/folder access. Bundled renderers use fixed-destination
        // commands; the Journal uses native origin-based navigation callbacks.
        // No opener:* permission is granted to either webview.
        .plugin(native_opener_plugin())
        .invoke_handler(tauri::generate_handler![
            crate::ipc::pause,
            crate::ipc::resume,
            crate::ipc::retry_desktop_activity,
            crate::ipc::quit,
            crate::ipc::get_health,
            crate::ipc::list_quarantined_segments,
            crate::ipc::remove_quarantined_segment,
            crate::ipc::get_source_counters,
            crate::import_discovery::import_discovery_state,
            crate::import_discovery::import_discovery_action,
            crate::import_discovery::takeout_photos_state,
            crate::import_discovery::takeout_photos_action,
            crate::ipc::import_status,
            crate::ipc::import_choose_files,
            crate::ipc::import_open_journal_page,
            crate::ipc::import_open_journal_item,
            crate::ipc::sources_catalog,
            crate::ipc::open_journal_path,
            crate::ipc::import_send_again,
            crate::ipc::import_reconcile,
            crate::ipc::import_remove,
            crate::ipc::import_cancel,
            crate::ipc::import_prepare_remove,
            crate::ipc::import_cancel_remove,
            crate::ipc::import_retry,
            crate::ipc::import_dismiss_interrupted,
            crate::ipc::import_reopen_store,
            crate::logs::read_recent_logs,
            crate::logs::save_recent_logs,
            crate::ipc::open_settings,
            crate::ipc::settings_is_minimized,
            crate::windows::settings_navigation_ready,
            crate::ipc::open_about,
            crate::ipc::open_journal,
            crate::ipc::log_frontend_error,
            crate::ipc::view_rendered,
            crate::ipc::pair,
            crate::ipc::get_exclusions,
            crate::ipc::set_exclusions,
            crate::ipc::reset_exclusions,
            crate::ipc::list_running_apps,
            crate::ipc::get_hotkey,
            crate::ipc::set_hotkey,
            crate::ipc::get_mic_config,
            crate::ipc::set_mic_config,
            crate::ipc::list_mic_devices,
            crate::ipc::update_get,
            crate::ipc::update_check_now,
            crate::ipc::update_download,
            crate::ipc::update_install,
            crate::ipc::update_dismiss,
            crate::ipc::update_set_auto_check,
            crate::ipc::update_set_auto_download,
            crate::ipc::update_set_interval,
            crate::ipc::open_release_notes,
            crate::ipc::storage_info,
            crate::ipc::open_storage_folder,
            crate::ipc::open_microphone_privacy_settings,
            crate::ipc::open_sound_settings,
            crate::ipc::answer_pairing,
            crate::ipc::pairing_migration_state,
            crate::ipc::pairing_migration_decide,
            crate::ipc::pairing_migration_devices,
            crate::ipc::pairing_migration_offer_dismiss,
            crate::ipc::browser_status,
            crate::dashboard_lock::dashboard_hello_status,
            crate::dashboard_lock::dashboard_hello_set,
            crate::dashboard_lock::dashboard_hello_options,
            crate::ipc::open_browser_store,
            crate::ipc::browser_discard_refused,
            crate::ipc::browser_reopen_custody,
            crate::ipc::obsidian_status,
            crate::ipc::agent_sessions_status,
            crate::ipc::agent_sessions_set,
            crate::shared_sources::known_sources,
            crate::tiles::tiles_view,
            crate::tiles::tiles_watch,
            crate::tiles::tile_icon,
            crate::tiles::tile_unpin,
            crate::web_tile::open_web_tile,
            crate::glow::glow_state,
            crate::glow::glow_devices,
            crate::glow::glow_open,
            crate::glow::glow_settings,
            crate::ipc::obsidian_found_vaults,
            crate::ipc::obsidian_use_found_vault,
            crate::ipc::obsidian_choose_folder,
            crate::ipc::obsidian_turn_off,
            crate::ipc::obsidian_continue_warning,
            crate::ipc::obsidian_cancel_warning,
            crate::ipc::obsidian_try_again,
            crate::ipc::screenshots_status,
            crate::ipc::screenshots_turn_on,
            crate::ipc::screenshots_turn_off,
            crate::ipc::screenshots_choose_folder,
            crate::ipc::screenshots_confirm,
            crate::ipc::screenshots_try_again,
            crate::ipc::folders_status,
            crate::ipc::folders_pick_folder,
            crate::ipc::folders_check_path,
            crate::ipc::folders_action,
            crate::ipc::set_caption_color,
            crate::ipc::set_audio_tile,
            crate::ipc::set_computer_sound,
            crate::ipc::open_journal_setup,
            crate::ipc::open_help,
            crate::ipc::open_support_report,
            crate::ipc::set_source_enabled,
            crate::ipc::set_desktop_activity_through_pause,
            crate::ipc::set_desktop_activity_window_titles,
            crate::ipc::set_desktop_activity_page_addresses,
            crate::ipc::set_start_at_login,
            crate::ipc::set_wizard_step,
            crate::ipc::dismiss_notice,
            crate::ipc::retry_save,
            crate::ipc::set_proof_consumer,
            crate::ipc::pairing_prefill,
            crate::control::take_pairing_prompt,
            crate::ipc::finish_connecting,
            crate::ipc::open_setup_journal,
            crate::ipc::retry_setup_link,
            crate::ipc::connect_native_handoff,
            crate::ipc::find_local_journal,
            crate::ipc::connect_found_journal,
            crate::ipc::use_deferred_link,
            crate::ipc::dismiss_deferred_link,
            crate::notices::ipc::notices_door,
            crate::notices::ipc::notices_alerts_set,
            crate::notices::ipc::notices_history_open,
            crate::notices::ipc::notices_open_os_settings,
            crate::notices::ipc::notices_device_mark_read,
            crate::notices::ipc::notices_device_retry,
        ])
        .setup(move |app| {
            match crate::lifecycle::acquire_single_instance() {
                platform_win::InstanceLock::AlreadyRunning => {
                    tracing::info!(
                        target: "lifecycle",
                        outcome = "already_running",
                        "single instance"
                    );
                    let acknowledged = if std::env::args().any(|arg| arg == "--windows-share-ready") {
                        crate::control::signal_share_ready()
                    } else if let Some(notice) = notice_on_launch.as_deref() {
                        journal_notices::parse_launch(notice)
                            .is_some_and(|parsed| crate::control::signal_notice(&parsed.id, &parsed.digest))
                    } else if social_join_on_launch {
                        crate::control::signal_social_join()
                    } else if journal_link_on_launch {
                        crate::control::signal_open_journal(warm_journal_verb)
                    } else if let Some(tile_id) = &web_tile_on_launch {
                        // An app without tiles brought Settings forward here.
                        crate::control::signal_web_tile(tile_id) || crate::control::signal_surface()
                    } else if reload_setup {
                        crate::control::signal_reload_setup()
                    } else if open_journal_on_launch {
                        crate::control::signal_open_journal(warm_journal_verb)
                    } else if let Some(view) = open_view {
                        // `--open-view` has to mean the same thing whether or not
                        // the app is already running. This branch used to fall
                        // through to the surface verb, so `--open-view about`
                        // against a live instance opened Settings and reported
                        // nothing wrong -- the flag lied rather than failed.
                        match view {
                            observer_model::View::Settings => crate::control::signal_surface(),
                            observer_model::View::About => crate::control::signal_surface_about(),
                        }
                    } else if surface_on_launch {
                        crate::control::signal_surface()
                    } else {
                        true
                    };
                    // The pinned Wry runtime turns RequestExit(code) into
                    // ControlFlow::Exit, losing a nonzero acknowledgement
                    // result. This instance owns no engine or capture tasks:
                    // clean up Tauri before returning the exact client result.
                    app.handle().cleanup_before_exit();
                    if show_failure && !acknowledged {
                        crate::journal_links::show_failure();
                    }
                    std::process::exit(control_client_exit_code(acknowledged));
                }
                platform_win::InstanceLock::Acquired => {
                    tracing::info!(
                        target: "lifecycle",
                        outcome = "acquired",
                        "single instance"
                    );
                    // These are read once and saved whole, so no other launch moves them.
                    crate::log_restore(&platform_win::setup_over::finish_interrupted_stores(
                        &platform_win::local_data_root(),
                    ));
                }
            }

            crate::web_tile::init(app.handle());
            let share_launch = std::env::args().any(|arg| arg == "--windows-share-ready");
            // Only a genuine owning GUI start may apply a pending package.
            // Diagnostics and second-instance launches never reach this point.
            let mut startup_apply_failed = false;
            if !share_launch && std::env::var_os("VELOPACK_RESTART").is_none() {
                match crate::update::startup_apply_verified() {
                    crate::update::ApplyOutcome::Started => {
                        // Every way this process ends itself says so in the log.
                        tracing::info!(target: "lifecycle", outcome = "update_handover", "exit");
                        app.handle().cleanup_before_exit();
                        std::process::exit(0);
                    }
                    crate::update::ApplyOutcome::NothingPending => {}
                    crate::update::ApplyOutcome::Failed(error) => {
                        startup_apply_failed = true;
                        tracing::warn!(target: "update", step = "startup_apply", %error, "startup apply skipped");
                    }
                }
            }

            if installed_copy_exe().is_some() {
                std::thread::spawn(|| crate::share_target::register(crate::share_target::Registration::Repair));
            }

            // Setup stops the app without letting it clear this, so a silent
            // Setup knows to start it again; the owner's Quit clears it.
            if let Err(error) =
                platform_win::setup_restart::mark_running(&platform_win::local_data_root())
            {
                tracing::warn!(target: "lifecycle", %error, "running mark not written");
            }

            // Only the owning instance may classify setup or change login registration.
            let data_root = platform_win::local_data_root();
            let load_outcome = observer_model::setup::load_for_startup(
                &data_root, observer_model::setup::SETUP_SEQUENCE_ENABLED,
            );
            let setup = match observer_model::setup::startup_load(load_outcome) {
                observer_model::setup::StartupLoad::Abort => {
                    tracing::warn!(
                        target: "lifecycle",
                        component = "setup",
                        outcome = "abort",
                        "setup classification aborted"
                    );
                    return Ok(());
                }
                observer_model::setup::StartupLoad::Ready(setup) => setup,
            };

            // Unknown login does not change the login registration.
            let login_apply_failed = match setup.login_choice {
                Some(choice) => apply_login_decision(choice),
                None => false,
            };
            if observer_model::setup::SETUP_SEQUENCE_ENABLED {
                apply_scheme_decision();
            }

            // Capture-exclusion rules: load persisted owner policy and share the
            // handle with the WGC source so edits take effect on the next frame.
            let exclusions = crate::exclusions::ExclusionController::new(
                platform_win::local_data_root().join("exclusions.json"),
            );

            // Microphone controls: load persisted device priority/disable/gain and
            // share the handles with the WASAPI mic source (it reconciles the
            // selected device + gain live and publishes the open device id back).
            let mic =
                crate::mic::MicController::new(platform_win::local_data_root().join("mic.json"));

            let sources = Sources {
                screen: Box::new(capture_wgc::WgcScreenSource::new(exclusions.rules_handle(), exclusions.availability_handle())),
                screen_encoder: Box::new(capture_screen_encode::MfScreenEncoder::new()),
                system_audio: Box::new(capture_wasapi::WasapiSystemAudioSource::new()),
                mic: Box::new(
                    capture_wasapi::WasapiMicSource::new(mic.config_handle(), mic.active_handle())
                        .with_all_disabled(mic.all_disabled_handle()),
                ),
                desktop_activity: Box::new(platform_win::DesktopActivityProbe::new()),
            };
            let engine_config = EngineConfig::default();
            let source_counters = open_source_counters(&data_root);
            let mut recovery =
                platform_win::LocalRecoveryFs::new(platform_win::segments_dir(), engine_config.segment_secs);
            if let Some(counters) = source_counters.clone() {
                recovery.set_counters(counters);
            }
            let mut slot = UploaderSlot::new();
            let mut segment_fs = platform_win::LocalSegmentFs::default();
            if let Some(counters) = source_counters.clone() {
                segment_fs.set_counters(counters);
            }
            {
                let upload_wake = slot.wake();
                segment_fs.set_on_sealed(Arc::new(move || upload_wake.notify_one()));
            }
            tracing::info!(target: "engine", operation = "start", "engine start");
            let (mut engine, _outcomes) = CaptureEngine::new(
                sources,
                engine_config,
                &mut recovery,
                segment_fs,
                Box::new(SystemClock),
            )?;
            if let Some(counters) = source_counters.clone() {
                engine.set_counters(counters);
            }
            let health = engine.health_handle();
            let sync = engine.sync_handle();
            let about_observation = platform_win::about_observation::windows_about_observation();
            let about_app_line = observer_model::about::render_windows_app_line(
                env!("CARGO_PKG_VERSION"),
                &about_observation,
            );
            if let Ok(mut snapshot) = sync.lock() {
                snapshot.about_app_line = about_app_line;
                if snapshot.journal_display_line.is_empty() {
                    snapshot.journal_display_line = observer_model::about::localized_unknown_journal_line();
                }
                snapshot.about_block = observer_model::about::compose_about_block(
                    &snapshot.about_app_line,
                    &snapshot.journal_display_line,
                );
            }
            if observer_model::setup::SETUP_SEQUENCE_ENABLED {
                engine.set_setup_root(data_root.clone());
            }
            let mut setup_snapshot = setup.config.to_snapshot();
            setup_snapshot.login_apply_failed = login_apply_failed;
            setup_snapshot.setup_read_failed = setup.setup_read_failed;
            engine.set_source_choices(setup_snapshot);

            // The owner's pause outlives a restart: restore it before any source
            // can start, so a held pause captures nothing at launch.
            engine.hold_owner_pause_in(Box::new(capture_engine::FilePauseStore::new(
                platform_win::local_data_root().join("pause.txt"),
            )));
            engine.set_exclusion_rules_handle(exclusions.rules_handle());
            engine.set_exclusion_availability_handle(exclusions.availability_handle());
            engine.start();
            tracing::info!(target: "engine", outcome = "started", "engine start");

            let watch_rx = engine.health_watch();
            let preview_rx = engine.preview_watch();
            tauri::async_runtime::spawn({
                let app = app.handle().clone();
                let mut rx = preview_rx;
                async move {
                    while rx.changed().await.is_ok() {
                        let snapshot = rx.borrow_and_update().clone();
                        if !crate::windows::settings_proof_eligible(&app) {
                            crate::windows::revoke_settings_proof(&app, false);
                            continue;
                        }
                        let _ = app.emit_to("settings", "preview://changed", &snapshot);
                    }
                }
            });
            let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
            let (shutdown_tx, shutdown_rx) = oneshot::channel();
            let (shutdown_complete_tx, shutdown_complete_rx) = tokio::sync::watch::channel(false);

            // Resume an existing pairing: if a credential is on disk, start the
            // upload loop now. A fresh pairing is started by the
            // `pair` IPC command instead.
            let sync_config = build_sync_config();
            pl_transport_win::delivery_record::keep(
                &sync_config.transfer_activity,
                platform_win::local_data_root().join("first-delivery.json"),
            );
            let sync_wake = Arc::new(tokio::sync::Notify::new());
            {
                let wake_cb = Arc::clone(&sync_wake);
                sync_config
                    .transfer_activity
                    .set_on_change(Arc::new(move || wake_cb.notify_one()));
            }
            {
                let wake_cb = Arc::clone(&sync_wake);
                platform_win::on_network_changed(Arc::new(move || wake_cb.notify_one()));
            }
            // Seed quarantined_segments once at startup even when unpaired so
            // technical details diagnostics match list_quarantined_segments.
            {
                use pl_transport_win::sealed::{LocalSealedStore, SealedStore};
                let initial_quarantined = LocalSealedStore::new(
                    &sync_config.segments_root,
                    sync_config.period_secs,
                )
                .quarantined_media_dirs()
                .unwrap_or(0);
                if let Ok(mut snapshot) = sync.lock() {
                    snapshot.upload.quarantined_segments = initial_quarantined;
                }
            }
            let liveness = sync_config.liveness.clone();
            let transfer_activity = sync_config.transfer_activity.clone();
            #[cfg(all(windows, feature = "spl2"))]
            let mut link_setup = pl_transport_win::enrollment::setup::Setup::default();
            #[cfg(all(windows, feature = "spl2"))]
            let legacy_resume = if let Some(pairing) = link_setup
                .resume(&sync_config.state_path)
                .unwrap_or_else(|_| Some(pl_transport_win::enrollment::setup::unreadable()))
            {
                sync.lock().unwrap().pairing = pairing;
                false
            } else {
                true
            };
            #[cfg(not(all(windows, feature = "spl2")))]
            let legacy_resume = true;
            let credential_access = if legacy_resume {
                tauri::async_runtime::block_on(
                    pl_transport_win::service::launch_resume(&sync_config, &sync, &mut slot),
                )
            } else {
                None
            };
            #[cfg_attr(not(all(windows, feature = "spl2")), allow(unused_mut))]
            let mut resumed_confirmed_binding = credential_access.as_ref().and_then(|access| {
                let client = access.client_slot().load();
                client
                    .gate_open()
                    .then(|| client.journal_identity().client_cert_sha256.clone())
            });
            let pairing_admission = std::sync::atomic::AtomicBool::new(false);
            update_handoff_overlay(&data_root, &sync, &engine.setup_authority(), &pairing_admission);

            let export_loader_app = app.handle().clone();
            let export_opener = Arc::new(
                pl_transport_win::export_download::BridgeExportOpener::from_loader(Arc::new(
                    move || {
                        let app = export_loader_app.clone();
                        Box::pin(async move {
                            let state = app.state::<AppState>();
                            pl_transport_win::access::load_current_client(&state.credential_access)
                                .await
                        })
                    },
                )),
            );
            let export_manager = Arc::new(
                pl_transport_win::export_download::ExportTransferManager::new(
                    export_opener,
                    Arc::new(platform_win::file_picker::available_disk_bytes),
                    Arc::new(platform_win::file_picker::replace_file_atomic),
                    Arc::new(|| {
                        let hold = platform_win::power_hold::PowerHold::acquire(
                            &observer_model::i18n::message("windows.export.savingfromjournal", &[]),
                        );
                        Some(Box::new(hold) as pl_transport_win::export_download::PowerHoldGuard)
                    }),
                ),
            );

            app.manage(AppState {
                commands: cmd_tx.clone(),
                health: health.clone(),
                sync: sync.clone(),
                setup: engine.setup_authority(),
                proof: engine.proof_gate(),
                about_observation: about_observation.clone(),
                sync_config,
                sync_wake: Arc::clone(&sync_wake),
                _shutdown: Mutex::new(Some(shutdown_tx)),
                shutdown_complete: shutdown_complete_rx,
                uploader_slot: tokio::sync::Mutex::new(slot),
                credential_access: tokio::sync::Mutex::new(credential_access),
                journal_open_lock: Arc::new(tokio::sync::Mutex::new(())),
                journal_loads_closed: std::sync::atomic::AtomicU64::new(0),
                journal_window: Mutex::new(Default::default()),
                journal_import_host: Mutex::new(None),
                journal_bridge: Arc::new(Mutex::new(None)),
                export_manager: Arc::clone(&export_manager),
                #[cfg(all(windows, feature = "spl2"))]
                link_setup: tokio::sync::Mutex::new(link_setup),
                #[cfg(all(windows, feature = "spl2"))]
                keyed_dirty: Arc::new(std::sync::atomic::AtomicBool::new(false)),
                pairing_admission,
                exclusions,
                #[cfg(test)]
                probe: None,
            });
            if legacy_resume && observer_model::setup::SETUP_SEQUENCE_ENABLED {
                crate::ipc::recover_setup_browser_completion(&app.state::<AppState>());
            }
            #[cfg(all(windows, feature = "spl2"))]
            if !legacy_resume {
                crate::link_setup::reconcile_origin(&app.state::<AppState>());
            }
            crate::windows::sweep_pending_journal_origins(app.handle());

            // The browser extension's native host (compiled in only with the
            // `browser-host` feature): endpoint, custody, gate and delivery.
            #[cfg(feature = "browser-host")]
            crate::browser::start(
                app.handle().clone(),
                installed_copy_exe(),
                source_counters.clone(),
            );

            // The Obsidian vault source: scan, hold, deliver when asked.
            crate::obsidian::start(app.handle().clone(), source_counters.clone());
            // The screenshots source: the folder, the count, then each one as it's taken.
            crate::glow::init(app.handle());
            crate::screenshots::start(app.handle().clone(), source_counters.clone());
            // The folder source: owner-chosen folders, deterministic sorting, 5-min windows.
            crate::folders::start(app.handle().clone(), source_counters.clone());
            #[cfg(all(windows, feature = "spl2"))]
            if !legacy_resume {
                resumed_confirmed_binding = tauri::async_runtime::block_on(
                    crate::link_setup::resume_confirmed(&app.state::<AppState>()),
                );
            }
            crate::import::start(app.handle().clone(), source_counters.clone());
            crate::import_discovery::start(app.handle().clone());
            crate::shared_sources::start(app.handle().clone(), source_counters);
            // Pinned tiles on home: dark unless the journal advertises tiles.
            crate::tiles::start(app.handle().clone());
            crate::notices::start(app.handle().clone());

            // In-app updater: construct the Velopack-backed controller (honest
            // state earned from the feed, persisted next to pairing.json),
            // rehydrate any staged-pending-restart update, and start the owned
            // background-check timer. Manager construction fails cleanly off a
            // Velopack install (dev tree) -> surfaced as the honest "unavailable".
            let updater = crate::update::UpdateController::new(
                app.handle().clone(),
                platform_win::local_data_root().join("update.json"),
                startup_apply_failed,
            );
            app.manage(updater.clone());
            updater.spawn_timer();

            // Global pause/resume hotkey: load the owner's persisted combo and
            // share its handles with the notification pump, which owns the Win32
            // registration (it must live on the pump's message-loop thread) and
            // reports the honest outcome back for Settings to render.
            let hotkey = crate::hotkey::HotkeyController::new(
                platform_win::local_data_root().join("hotkey.json"),
            );
            app.manage(hotkey.clone());
            app.manage(mic.clone());

            let mut tray_menu = crate::tray::init(app, cmd_tx.clone())?;

            tauri::async_runtime::spawn(async move {
                let exit = engine.run(shutdown_rx, cmd_rx).await;
                drop(engine);
                shutdown_complete_tx.send_replace(true);
                tracing::info!(target: "engine", reason = ?exit, "capture engine loop exited");
            });

            tauri::async_runtime::spawn({
                let health = health.clone();
                async move {
                    match platform_win::browser_pipe::session_pipe_name(
                        observer_contract::HEALTH_PIPE_PREFIX,
                    )
                    .and_then(platform_win::browser_pipe::PipeListener::bind)
                    {
                        Ok(listener) => {
                            crate::health::serve_pipe(listener, health).await;
                        }
                        Err(error) => {
                            tracing::error!(
                                target: "health",
                                pipe_prefix = observer_contract::HEALTH_PIPE_PREFIX,
                                error = %error,
                                "health pipe bind failed"
                            );
                            crate::health::record_listener_fault(
                                &health,
                                crate::health::ListenerSlot::Health,
                                format!("bind: {error}"),
                            );
                        }
                    }
                }
            });

            tauri::async_runtime::spawn({
                let app = app.handle().clone();
                let health = health.clone();
                async move {
                    match platform_win::browser_pipe::session_pipe_name(
                        observer_contract::CONTROL_PIPE_PREFIX,
                    )
                    .and_then(platform_win::browser_pipe::PipeListener::bind)
                    {
                        Ok(listener) => {
                            crate::control::serve(app, listener).await;
                        }
                        Err(error) => {
                            tracing::error!(
                                target: "control",
                                pipe_prefix = observer_contract::CONTROL_PIPE_PREFIX,
                                error = %error,
                                "control pipe bind failed"
                            );
                            crate::health::record_listener_fault(
                                &health,
                                crate::health::ListenerSlot::Control,
                                format!("bind: {error}"),
                            );
                        }
                    }
                }
            });

            tauri::async_runtime::spawn({
                let app = app.handle().clone();
                let health = health.clone();
                let shared_sync = sync.clone();
                let liveness = liveness.clone();
                let transfer_activity = transfer_activity.clone();
                let sync_wake = Arc::clone(&sync_wake);
                let mut rx = watch_rx;
                let mut previous_pairing = shared_sync.lock().ok().map(|s| s.pairing.phase);
                let mut previous_link = shared_sync.lock().ok().and_then(|s| s.journal_link);
                let mut prev_sessions_pairing = shared_sync
                    .lock()
                    .ok()
                    .map(|s| (s.pairing.phase, s.pairing.binding.clone()));
                let mut prev_operator_paused = health
                    .lock()
                    .ok()
                    .is_some_and(|h| is_operator_paused(&h));
                let mut suppress_initial_held_link_binding = arm_cold_notice_boot_suppression(
                    notice_on_launch.as_deref(),
                    resumed_confirmed_binding.as_deref(),
                );
                let (segments_root, period_secs) = {
                    let cfg = &app.state::<AppState>().sync_config;
                    (cfg.segments_root.clone(), cfg.period_secs)
                };
                async move {
                    let mut previous: Option<HealthDump> = None;
                    let mut current_journal: Option<(String, String)> = None;
                    let mut local_counted: Option<LocalCountKey> = None;
                    let notify_id = crate::notify::identity_async().await;
                    let mut notifier = observer_model::TransitionNotifier::default();
                    let mut presenter = observer_model::LinkPresenter::default();
                    let mut linger_presenter = observer_model::SyncLingerPresenter::new();
                    let mut link_watch = LinkWatch::default();
                    let started = tokio::time::Instant::now();
                    // Obsidian turning on/off or changing sealed_waiting changes status without a new engine dump.
                    let mut obsidian_changes = crate::obsidian::status_changes();
                    // Coding-agent session waiting/needs_attention changes wake health even while capture is paused/off.
                    let mut agent_sessions_changes = crate::obsidian::sessions_changes();
                    // So does the screenshots folder state or waiting count changing.
                    let mut screenshots_changes = crate::screenshots::status_changes();
                    let mut folders_changes = crate::folders::state_changes();
                    let mut import_changes = crate::import::on_changes();
                    let mut discovery_changes = crate::import_discovery::on_changes();
                    let mut glow_changes = crate::glow::on_changes();
                    let mut mic_changes = app.state::<crate::mic::MicController>().on_changes();
                    let mut browser_changes = crate::browser::on_changes();
                    // And an update the menu names, or stops naming.
                    let mut update_notice = app.state::<crate::update::UpdateController>().notice();
                    loop {
                        #[cfg(all(windows, feature = "spl2"))]
                        crate::link_setup::settle(&app, &app.state::<AppState>()).await;
                        let mut dump = rx.borrow_and_update().clone();
                        let phase = shared_sync.lock().ok().map(|s| s.pairing.phase);
                        let key = local_count_key(phase, &dump);
                        if key.is_some() && key != local_counted {
                            let (root, sync) = (segments_root.clone(), shared_sync.clone());
                            let _ = tauri::async_runtime::spawn_blocking(move || {
                                pl_transport_win::service::publish_local_waiting(
                                    &root,
                                    period_secs,
                                    &sync,
                                )
                            })
                            .await;
                        }
                        local_counted = key;
                        let takeout_photos = crate::import_discovery::takeout_photos_status();
                        let source_waiting = SourceWaitingCounts {
                            browsers: crate::browser::sealed_waiting(),
                            obsidian: crate::obsidian::sealed_waiting(),
                            screenshots: crate::screenshots::sealed_waiting(),
                            folders: crate::folders::sealed_waiting(),
                            takeout_photos: takeout_photos.waiting,
                            glow: crate::glow::sealed_waiting(),
                            held_back: crate::obsidian::holds_back()
                                || crate::screenshots::holds_back()
                                || crate::folders::holds_back()
                                || crate::glow::holds_back()
                                || takeout_photos.holds_back,
                            has_refused: crate::browser::has_refused()
                                || crate::obsidian::has_refused()
                                || crate::screenshots::has_refused()
                                || crate::folders::has_refused()
                                || crate::glow::has_refused()
                                || takeout_photos.has_refused,
                        };
                        let actively_transferring = transfer_activity.is_active();
                        apply_sync_overlay(
                            &mut dump,
                            &shared_sync,
                            source_waiting,
                            actively_transferring,
                        );
                        // One presented link for the tray, its notices and Settings.
                        let elapsed_ms = started.elapsed().as_millis() as u64;
                        let link = present_journal_link(
                            &mut presenter,
                            &mut link_watch,
                            &liveness,
                            &dump,
                            elapsed_ms,
                        );
                        let connected = link == Some(observer_model::JournalLink::Connected);
                        let syncing_lingers = linger_presenter.update(
                            connected,
                            dump.sync.total_waiting(),
                            actively_transferring,
                            elapsed_ms,
                        );
                        dump.sync.journal_link = link;
                        dump.sync.syncing_lingers = syncing_lingers;
                        let journal_read = read_current_journal(
                            &app.state::<AppState>().credential_access,
                            &mut current_journal,
                        );
                        let delivery_confirmed = observer_model::delivery_confirmed(
                            journal_for(&current_journal, &dump.sync.pairing.binding),
                            transfer_activity.delivered_to().as_deref(),
                            crate::import::delivered_to().as_deref(),
                        );
                        dump.sync.delivery_confirmed = delivery_confirmed;
                        write_back_sync_overlay(
                            &shared_sync,
                            &health,
                            &dump.sync,
                            link,
                            delivery_confirmed,
                            actively_transferring,
                            syncing_lingers,
                        );
                        let pairing_changed_for_folders = prev_sessions_pairing
                            .as_ref()
                            .map(|(p, b)| (*p, b.as_str()))
                            != Some((
                                dump.sync.pairing.phase,
                                dump.sync.pairing.binding.as_str(),
                            ));
                        let link_changed_for_folders = link != previous_link;
                        if should_wake_sessions_on_health_tick(
                            prev_sessions_pairing
                                .as_ref()
                                .map(|(p, b)| (*p, b.as_str())),
                            prev_operator_paused,
                            &dump,
                        ) {
                            crate::obsidian::wake_sessions();
                        }
                        if pairing_changed_for_folders || link_changed_for_folders {
                            crate::folders::wake();
                        }
                        prev_sessions_pairing = Some((
                            dump.sync.pairing.phase,
                            dump.sync.pairing.binding.clone(),
                        ));
                        prev_operator_paused = is_operator_paused(&dump);
                        let mut contended = !journal_read;
                        contended |=
                            crate::shared_sources::observe(&app, &dump, link_watch.had_network);
                        contended |= crate::tiles::observe(&app, &dump, link_watch.had_network);
                        crate::import_discovery::observe(&dump.sync.pairing);
                        // Classify and record lasting local problems/recoveries on the
                        // pre-frame dump before waking `notices::observe`, so an
                        // `Offline -> Connected` recovery attaches `recovered_at` before
                        // the flusher wakes and screenshot frames never drive notices.
                        let (live_visual, live_blocked) = crate::tray::classify_for_notice(&dump);
                        let notice_now_secs = started.elapsed().as_secs();
                        if let Some(notice) = notifier.observe_with_pause(
                            live_visual,
                            live_blocked,
                            dump.pause.as_ref().map(|p| p.reason),
                            notice_now_secs,
                        ) {
                            handle_local_notice(&app, &dump, notify_id.as_deref(), notice);
                        }
                        crate::notices::observe(&app, &dump, link_watch.had_network);
                        contended |= crate::glow::observe(&dump, link_watch.had_network);
                        // After the transport copy, so a frame never becomes a real pair.
                        let now_ms = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|elapsed| elapsed.as_millis() as u64)
                            .unwrap_or(0);
                        observer_model::apply_frame_journal(
                            &mut dump,
                            std::env::var("SOLSTONE_FRAME_PNG").ok().as_deref(),
                            std::env::var("SOLSTONE_JOURNAL").ok().as_deref(),
                            now_ms,
                        );
                        log_health_transitions(previous.as_ref(), &dump);
                        // Resume a link held through pairing, including same-PC
                        // pairing, once the ordinary confirmation gate opens —
                        // except when this launch or active state is serving a
                        // notification click, so held `journal-target.json`
                        // survives cold notice activation untouched.
                        if should_resume_held_link_on_pair(
                            previous_pairing,
                            dump.sync.pairing.phase,
                            &dump.sync.pairing.binding,
                            &mut suppress_initial_held_link_binding,
                            || crate::notices::has_pending_for_binding(&dump.sync.pairing.binding),
                        ) {
                            let app = app.clone();
                            tauri::async_runtime::spawn(async move {
                                let state = app.state::<AppState>();
                                let root = state.sync_config.state_path.parent().expect("per-user state root");
                                let has_open_link = pl_transport_win::journal_target::read(root)
                                    .is_ok_and(|p| p.target.is_some() && !p.invalid_notice);
                                let has_pending_social = pl_transport_win::journal_target::read_social_join(root)
                                    .is_ok_and(|held| held.space_ref.is_some() && held.pending_on_pair);
                                if has_open_link {
                                    crate::control::open_journal_from_control(&state, &app, Some(&app)).await;
                                } else if has_pending_social {
                                    crate::control::open_social_join_from_control(&state, &app, Some(&app)).await;
                                }
                            });
                        }
                        if dump.sync.pairing.phase == observer_model::PairingPhase::Paired
                            && (previous_pairing
                                .is_some_and(|phase| phase != observer_model::PairingPhase::Paired)
                                || (link == Some(observer_model::JournalLink::Connected)
                                    && previous_link
                                        != Some(observer_model::JournalLink::Connected)))
                        {
                            crate::import::trigger_reconcile();
                        }
                        previous_pairing = Some(dump.sync.pairing.phase);
                        previous_link = link;
                        if previous.as_ref().is_some_and(|prev| prev.pause != dump.pause) {
                            if dump.pause.is_some() {
                                crate::folders::cancel_cloud_downloads();
                            } else {
                                crate::folders::wake();
                            }
                        }
                        let changed = previous
                            .as_ref()
                            .is_none_or(|prev| should_emit(prev, &dump));
                        previous = Some(dump.clone());
                        let notice = *update_notice.borrow_and_update();
                        let mic_all_disabled = app.state::<crate::mic::MicController>().is_all_disabled();
                        let _ = crate::tray::apply_state(
                            &mut tray_menu,
                            &dump,
                            notice,
                            mic_all_disabled,
                        );
                        if changed {
                            let _ = app.emit("health://changed", &dump);
                        }
                        // The next reading, or the moment the link, linger, or
                        // transfer-activity window would change on its own.
                        // Reuse the exact `elapsed_ms` / `notice_now_secs` sampled
                        // when observing above so a clock tick mid-iteration never
                        // filters out a deadline that just became due.
                        let link_next = presenter
                            .next_change_ms(elapsed_ms)
                            .map(|at| started + Duration::from_millis(at));
                        let linger_next = linger_presenter
                            .next_change_ms(elapsed_ms)
                            .map(|at| started + Duration::from_millis(at));
                        let transfer_next = transfer_activity
                            .next_decay_deadline()
                            .map(tokio::time::Instant::from_std);
                        let notifier_next = notifier
                            .next_change_secs(notice_now_secs)
                            .map(|at| started + Duration::from_secs(at));
                        let contention_next = contended
                            .then(|| tokio::time::Instant::now() + Duration::from_millis(100));
                        let next_change = [
                            link_next,
                            linger_next,
                            transfer_next,
                            notifier_next,
                            contention_next,
                        ]
                        .into_iter()
                        .flatten()
                        .min();
                        tokio::select! {
                            changed = rx.changed() => {
                                if changed.is_err() {
                                    break;
                                }
                            }
                            _ = sync_wake.notified() => {}
                            _ = async {
                                match next_change {
                                    Some(at) => tokio::time::sleep_until(at).await,
                                    None => std::future::pending().await,
                                }
                            } => {}
                            _ = async {
                                match import_changes.as_mut() {
                                    Some(changes) => { let _ = changes.changed().await; }
                                    None => std::future::pending::<()>().await,
                                }
                            } => {}
                            _ = async {
                                match browser_changes.as_mut() {
                                    Some(changes) => {
                                        if changes.changed().await.is_err() {
                                            std::future::pending::<()>().await;
                                        }
                                    }
                                    None => std::future::pending::<()>().await,
                                }
                            } => {
                                let _ = app.emit_to("settings", "browser://changed", ());
                            }
                            _ = async {
                                match screenshots_changes.as_mut() {
                                    Some(changes) => {
                                        if changes.changed().await.is_err() {
                                            std::future::pending::<()>().await;
                                        }
                                    }
                                    None => std::future::pending::<()>().await,
                                }
                            } => {}
                            _ = async {
                                match folders_changes.as_mut() {
                                    Some(changes) => {
                                        if changes.changed().await.is_err() {
                                            std::future::pending::<()>().await;
                                        }
                                    }
                                    None => std::future::pending::<()>().await,
                                }
                            } => {
                                let _ = app.emit_to("settings", "folders://changed", ());
                            }
                            _ = async {
                                match obsidian_changes.as_mut() {
                                    Some(changes) => {
                                        if changes.changed().await.is_err() {
                                            std::future::pending::<()>().await;
                                        }
                                    }
                                    None => std::future::pending::<()>().await,
                                }
                            } => {}
                            _ = async {
                                if agent_sessions_changes.changed().await.is_err() {
                                    std::future::pending::<()>().await;
                                }
                            } => {}
                            _ = async {
                                if discovery_changes.changed().await.is_err() {
                                    std::future::pending::<()>().await;
                                }
                            } => {
                                let _ = app.emit_to("settings", "import-discovery://changed", ());
                            }
                            _ = async {
                                if glow_changes.changed().await.is_err() {
                                    std::future::pending::<()>().await;
                                }
                            } => {}
                            _ = async {
                                if mic_changes.changed().await.is_err() {
                                    std::future::pending::<()>().await;
                                }
                            } => {}
                            _ = async {
                                if update_notice.changed().await.is_err() {
                                    std::future::pending::<()>().await;
                                }
                            } => {}
                        }
                    }

                    crate::glow::interrupt();
                    let terminal =
                        teardown_engine_watch_closed(&health, &shared_sync, &liveness);
                    crate::shared_sources::observe(
                        &app,
                        &terminal,
                        platform_win::network_available(),
                    );
                    crate::tiles::observe(&app, &terminal, platform_win::network_available());
                    crate::notices::observe(&app, &terminal, platform_win::network_available());
                    log_health_transitions(previous.as_ref(), &terminal);
                    crate::tray::apply_state(
                        &mut tray_menu,
                        &terminal,
                        *update_notice.borrow(),
                        app.state::<crate::mic::MicController>().is_all_disabled(),
                    );
                    let _ = app.emit("health://changed", &terminal);
                }
            });

            std::thread::spawn({
                let dashboard_app = app.handle().clone();
                let cmd_tx = cmd_tx.clone();
                let health = health.clone();
                let hotkey_desired = hotkey.desired_handle();
                let hotkey_outcome = hotkey.outcome_handle();
                let hotkey = hotkey.clone();
                let export_manager = Arc::clone(&export_manager);
                let pump_sync_wake = Arc::clone(&sync_wake);
                move || {
                    let mut pump =
                        platform_win::NotificationPump::with_hotkey(hotkey_desired, hotkey_outcome);
                    hotkey.set_waker(pump.waker());
                    crate::glow::setup_pump(&mut pump);
                    platform_win::mark_pump_registration_finished(!pump.is_degraded());
                    if pump.is_degraded() {
                        platform_win::set_pump_degraded(true);
                    }
                    if let Ok(mut h) = health.lock() {
                        h.pump_degraded = pump.is_degraded();
                    }
                    loop {
                        for notification in pump.poll() {
                            if matches!(notification, platform_win::SystemNotification::SessionLocked | platform_win::SystemNotification::Suspending) {
                                crate::glow::interrupt();
                            }
                            let command = match notification {
                                platform_win::SystemNotification::SessionLocked => {
                                    crate::import_discovery::power(&dashboard_app, false);
                                    crate::dashboard_lock::screen_locked(&dashboard_app);
                                    Some(EngineCommand::Pause {
                                        reason: PauseReason::SessionLocked,
                                        duration_secs: None,
                                    })
                                }
                                platform_win::SystemNotification::Suspending => {
                                    crate::import_discovery::power(&dashboard_app, false);
                                    crate::dashboard_lock::screen_locked(&dashboard_app);
                                    crate::import::on_system_suspending();
                                    crate::folders::on_system_suspending();
                                    export_manager.pause_for_sleep();
                                    Some(EngineCommand::Pause {
                                        reason: PauseReason::SystemSuspending,
                                        duration_secs: None,
                                    })
                                }
                                platform_win::SystemNotification::ResumedAutomatic => {
                                    crate::import_discovery::power(&dashboard_app, true);
                                    crate::import::on_system_resumed();
                                    crate::folders::on_system_resumed();
                                    None
                                }
                                // Ends the lock/suspend pause only; an owner's
                                // pause holds until the owner resumes.
                                platform_win::SystemNotification::SessionUnlocked
                                | platform_win::SystemNotification::Resumed => {
                                    crate::import_discovery::power(&dashboard_app, true);
                                    crate::import::on_system_resumed();
                                    crate::folders::on_system_resumed();
                                    if platform_win::is_session_eligible() {
                                        crate::dashboard_lock::screen_unlocked(&dashboard_app);
                                        crate::notices::release_held(&dashboard_app);
                                        Some(EngineCommand::SystemResume)
                                    } else {
                                        Some(EngineCommand::Pause {
                                            reason: PauseReason::SessionLocked,
                                            duration_secs: None,
                                        })
                                    }
                                }
                                platform_win::SystemNotification::DisplayChanged => {
                                    Some(EngineCommand::DisplayChanged)
                                }
                                platform_win::SystemNotification::PowerStatusChanged => {
                                    pump_sync_wake.notify_one();
                                    None
                                }
                                // The owner pressed the global hotkey -> toggle.
                                platform_win::SystemNotification::GlowPressed => {
                                    crate::glow::open();
                                    None
                                }
                                platform_win::SystemNotification::HotkeyPressed => {
                                    Some(EngineCommand::TogglePause)
                                }
                            };
                            if let Some(command) = command {
                                let _ = cmd_tx.send(command);
                            }
                        }
                        // Sleep until a notification, a hotkey press, or a
                        // hotkey change arrives.
                        pump.wait();
                    }
                }
            });

            // Honor `--open-view` only in the mutex-holding instance (we're past the
            // AlreadyRunning early-return). No explicit view surfaces Settings only
            // for user-visible launches; autostart stays tray-first.
            let handle = app.handle();
            let pending_link = pl_transport_win::journal_target::read(&platform_win::local_data_root())
                .is_ok_and(|pending| pending.target.is_some() || pending.invalid_notice);
            if let Some(notice) = notice_on_launch.clone() {
                let handle = handle.clone();
                tauri::async_runtime::spawn(async move {
                    if let Some(parsed) = journal_notices::parse_launch(&notice) {
                        crate::notices::accept(&handle, &parsed.id, &parsed.digest).await;
                    }
                });
            } else if social_join_on_launch {
                let handle = handle.clone();
                tauri::async_runtime::spawn(crate::journal_links::open_social_join(handle));
            } else if journal_link_on_launch || pending_link {
                let handle = handle.clone();
                tauri::async_runtime::spawn(crate::journal_links::open(handle, journal_link_on_launch));
            } else if let Some(tile_id) = web_tile_on_launch.clone() {
                crate::web_tile::open_link(handle, tile_id);
            } else if open_journal_on_launch {
                let handle = handle.clone();
                tauri::async_runtime::spawn(async move {
                    let state = handle.state::<crate::app::AppState>();
                    open_journal_from_launch(&state, &handle, Some(&handle)).await;
                });
            } else {
                match open_view {
                Some(view) => {
                    let result = match view {
                        observer_model::View::Settings => crate::windows::open_settings(handle),
                        observer_model::View::About => crate::windows::open_about(handle),
                    };
                    if let Err(error) = result {
                        tracing::warn!(target: "window", view = view.label(), error = %error, "open-view failed");
                    }
                }
                None if surface_on_launch => {
                    if let Err(error) = crate::windows::open_settings(handle) {
                        tracing::warn!(target: "window", view = "settings", error = %error, "launch-surface failed");
                    }
                }
                None => {}
                }
            }

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building the observer");

    app.run(|app, event| {
        if let tauri::RunEvent::Exit = event {
            // The event loop's last word, whoever asked for it.
            tracing::info!(target: "lifecycle", outcome = "event_loop_exit", "exit");
            // Signing out of Windows, or quitting again while the app closes, comes here
            // before the sources have saved. Once they have, this returns at once.
            tauri::async_runtime::block_on(shutdown_sources());
            return;
        }
        if let tauri::RunEvent::ExitRequested { code, api, .. } = event {
            let Some(code) = code else {
                api.prevent_exit();
                return;
            };
            let Some(state) = app.try_state::<AppState>() else {
                tracing::info!(target: "lifecycle", outcome = "requested_before_state", code, "exit");
                return;
            };
            if *state.shutdown_complete.borrow() {
                return;
            }
            tracing::info!(target: "lifecycle", outcome = "requested", code, "exit");
            api.prevent_exit();
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                let sources = tauri::async_runtime::spawn(shutdown_sources());
                crate::glow::shutdown().await;
                let (shutdown, mut complete) = {
                    let state = app.state::<AppState>();
                    let shutdown = state._shutdown.lock().ok().and_then(|mut slot| slot.take());
                    (shutdown, state.shutdown_complete.clone())
                };
                if let Some(shutdown) = shutdown {
                    let _ = shutdown.send(());
                }
                let is_complete =
                    tokio::time::timeout(Duration::from_secs(5), complete.wait_for(|done| *done))
                        .await
                        .is_ok_and(|done| done.is_ok());
                let _ = sources.await;
                if is_complete {
                    app.exit(code);
                } else {
                    tracing::error!(target: "engine", "engine shutdown did not complete");
                }
            });
        }
    });
}

/// Let the sources save the owner's last choices. It takes a few seconds at most.
pub(crate) async fn shutdown_sources() {
    tokio::join!(
        crate::folders::shutdown(),
        crate::screenshots::shutdown(),
        crate::obsidian::shutdown(),
    );
}

pub(crate) async fn open_journal_from_launch<S: crate::windows::JournalSurface>(
    state: &crate::app::AppState,
    surface: &S,
    app: Option<&tauri::AppHandle>,
) {
    match crate::windows::open_journal(state, surface, app).await {
        Ok(()) => {}
        Err(
            crate::windows::OpenJournalError::Unpaired
            | crate::windows::OpenJournalError::ConnectionChanged,
        ) => {
            if let Err(error) = surface.open_settings() {
                tracing::warn!(
                    target: "window",
                    label = "settings",
                    error = %error,
                    "open-journal fallback to settings failed"
                );
            }
        }
        Err(error) => {
            tracing::warn!(
                target: "window",
                label = "journal",
                error = error.token(),
                "open-journal failed"
            );
        }
    }
}

fn arm_cold_notice_boot_suppression(
    notice_on_launch: Option<&str>,
    resumed_confirmed_binding: Option<&str>,
) -> Option<String> {
    notice_on_launch.and_then(journal_notices::parse_launch)?;
    resumed_confirmed_binding
        .filter(|binding| !binding.is_empty())
        .map(str::to_owned)
}

fn should_resume_held_link_on_pair(
    previous_pairing: Option<observer_model::PairingPhase>,
    current_pairing: observer_model::PairingPhase,
    current_binding: &str,
    suppress_initial_binding: &mut Option<String>,
    notice_pending_for_binding: impl FnOnce() -> bool,
) -> bool {
    match current_pairing {
        observer_model::PairingPhase::Failed => {
            suppress_initial_binding.take();
            return false;
        }
        observer_model::PairingPhase::Paired => {}
        observer_model::PairingPhase::NotPaired
        | observer_model::PairingPhase::Pairing
        | observer_model::PairingPhase::AwaitingConfirmation => {
            return false;
        }
    }
    let suppressed_binding = suppress_initial_binding.take();
    if !previous_pairing.is_some_and(|phase| phase != observer_model::PairingPhase::Paired) {
        return false;
    }
    if suppressed_binding.as_deref() == Some(current_binding) {
        return false;
    }
    !notice_pending_for_binding()
}

fn is_operator_paused(dump: &observer_model::HealthDump) -> bool {
    matches!(
        dump.pause,
        Some(ref pause) if pause.reason == observer_model::PauseReason::Operator
    )
}

fn should_wake_on_pairing_ready(
    previous: Option<(observer_model::PairingPhase, &str)>,
    dump: &observer_model::HealthDump,
) -> bool {
    dump.sync.pairing.phase == observer_model::PairingPhase::Paired
        && previous
            != Some((
                observer_model::PairingPhase::Paired,
                dump.sync.pairing.binding.as_str(),
            ))
}

/// The journal the paired credential names, as its binding and instance, kept
/// from the last time it could be read. Pairing and connecting hold the lock
/// across the network, so the status loop never waits on it: `false` means read
/// again shortly.
fn read_current_journal(
    access: &tokio::sync::Mutex<Option<CredentialAccess>>,
    kept: &mut Option<(String, String)>,
) -> bool {
    let Ok(access) = access.try_lock() else {
        return false;
    };
    *kept = access.as_ref().map(|access| {
        let identity = access.client_slot().load().journal_identity();
        (identity.client_cert_sha256, identity.instance_id)
    });
    true
}

/// The kept journal's instance, only while status is about that same pairing.
fn journal_for<'a>(kept: &'a Option<(String, String)>, binding: &str) -> Option<&'a str> {
    kept.as_ref()
        .filter(|(held, _)| held == binding)
        .map(|(_, instance)| instance.as_str())
}

fn should_wake_sessions_on_health_tick(
    previous_pairing: Option<(observer_model::PairingPhase, &str)>,
    previous_operator_paused: bool,
    dump: &observer_model::HealthDump,
) -> bool {
    should_wake_on_pairing_ready(previous_pairing, dump)
        || (previous_operator_paused && !is_operator_paused(dump))
}

fn verified_device_notice_binding(dump: &observer_model::HealthDump) -> Option<&str> {
    (dump.sync.pairing.phase == observer_model::PairingPhase::Paired
        && !dump.sync.pairing.binding.is_empty())
    .then_some(dump.sync.pairing.binding.as_str())
}

fn dispatch_local_notice(
    dump: &observer_model::HealthDump,
    notify_id: Option<&str>,
    notice: observer_model::Notice,
    record: impl FnOnce(&str, observer_model::Notice),
    post_toast: impl FnOnce(&str, observer_model::Notice),
) {
    if let Some(binding) = verified_device_notice_binding(dump) {
        record(binding, notice);
    }
    if let Some(id) = notify_id {
        post_toast(id, notice);
    }
}

fn handle_local_notice(
    app: &tauri::AppHandle,
    dump: &observer_model::HealthDump,
    notify_id: Option<&str>,
    notice: observer_model::Notice,
) {
    dispatch_local_notice(
        dump,
        notify_id,
        notice,
        |binding, notice| crate::notices::record_device_notice(app, binding, notice),
        crate::notify::post,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use observer_model::journal_link::FOREGROUND_CHECK_SECS;
    use observer_model::{JournalLink, PairingPhase, PauseSnapshot};

    #[test]
    fn a_busy_credential_keeps_the_last_journal_and_never_answers_for_another() {
        let access = tokio::sync::Mutex::new(None);
        let mut kept = Some(("binding".to_owned(), "instance".to_owned()));
        let held = access.try_lock().expect("unused lock");
        assert!(!read_current_journal(&access, &mut kept));
        assert_eq!(journal_for(&kept, "binding"), Some("instance"));
        assert_eq!(journal_for(&kept, "another"), None);
        drop(held);
        assert!(read_current_journal(&access, &mut kept));
        assert_eq!(journal_for(&kept, "binding"), None);
    }

    fn paired_ready_dump(phase: AppPhase) -> HealthDump {
        let mut dump: HealthDump = serde_json::from_value(serde_json::json!({
            "app_state": "observing",
            "engine_ready": true,
            "version": "test",
            "sources": []
        }))
        .unwrap();
        dump.app_state = phase;
        dump.sync.pairing.phase = PairingPhase::Paired;
        dump.sync.upload.last_successful_sync = Some(1_000);
        dump
    }

    #[test]
    fn engine_watch_channel_close_clears_journal_link_and_stops_liveness() {
        let mut initial = paired_ready_dump(AppPhase::Observing);
        initial.sync.journal_link = Some(JournalLink::Connected);
        let health = Arc::new(Mutex::new(initial));
        let mut sync = SyncSnapshot::default();
        sync.pairing.phase = PairingPhase::Paired;
        sync.journal_link = Some(JournalLink::Connected);
        sync.imports_waiting = 2;
        let shared_sync = Arc::new(Mutex::new(sync));
        let liveness = pl_transport_win::Liveness::default();
        liveness.set_cadence(FOREGROUND_CHECK_SECS);
        assert_eq!(liveness.cadence_secs(), FOREGROUND_CHECK_SECS);

        let terminal = teardown_engine_watch_closed(&health, &shared_sync, &liveness);
        assert_eq!(terminal.app_state, AppPhase::Error);
        assert!(!terminal.engine_ready);
        assert_eq!(terminal.sync.journal_link, None);
        assert_eq!(terminal.sync.imports_waiting, 2);
        assert_eq!(shared_sync.lock().unwrap().journal_link, None);
        assert_eq!(health.lock().unwrap().sync.journal_link, None);
        assert_eq!(liveness.cadence_secs(), 0);
    }

    #[test]
    fn present_journal_link_keeps_paired_non_away_phases_up_and_stops_on_lock_suspend_or_engine_down(
    ) {
        let mut presenter = observer_model::LinkPresenter::default();
        let mut watch = LinkWatch::default();
        let liveness = pl_transport_win::Liveness::default();
        let mut now_ms = 0;

        for phase in [AppPhase::Observing, AppPhase::Idle, AppPhase::Error] {
            let dump = paired_ready_dump(phase);
            assert!(journal_link_up(&dump));
            let link = present_journal_link_with(
                &mut presenter,
                &mut watch,
                &liveness,
                &dump,
                true,
                true,
                now_ms,
            );
            assert_eq!(link, Some(JournalLink::Connected));
            assert_eq!(liveness.cadence_secs(), FOREGROUND_CHECK_SECS);
            now_ms += 1_000;
        }

        let mut operator_paused = paired_ready_dump(AppPhase::Paused);
        operator_paused.pause = Some(PauseSnapshot {
            reason: PauseReason::Operator,
            seconds_remaining: Some(900),
            away: false,
        });
        assert!(journal_link_up(&operator_paused));
        assert_eq!(
            present_journal_link_with(
                &mut presenter,
                &mut watch,
                &liveness,
                &operator_paused,
                true,
                true,
                now_ms,
            ),
            Some(JournalLink::Connected)
        );
        assert_eq!(liveness.cadence_secs(), FOREGROUND_CHECK_SECS);
        now_ms += 1_000;

        for away_pause in [
            PauseSnapshot {
                reason: PauseReason::SessionLocked,
                seconds_remaining: None,
                away: true,
            },
            PauseSnapshot {
                reason: PauseReason::SystemSuspending,
                seconds_remaining: None,
                away: true,
            },
            PauseSnapshot {
                reason: PauseReason::Operator,
                seconds_remaining: Some(600),
                away: true,
            },
        ] {
            let mut away_dump = paired_ready_dump(AppPhase::Paused);
            away_dump.pause = Some(away_pause);
            assert!(!journal_link_up(&away_dump));
            assert_eq!(
                present_journal_link_with(
                    &mut presenter,
                    &mut watch,
                    &liveness,
                    &away_dump,
                    true,
                    true,
                    now_ms,
                ),
                None
            );
            assert_eq!(liveness.cadence_secs(), 0);
            now_ms += 1_000;
        }

        for phase in [AppPhase::Starting, AppPhase::Error] {
            let mut down = paired_ready_dump(phase);
            down.engine_ready = false;
            assert!(!journal_link_up(&down));
            assert_eq!(
                present_journal_link_with(
                    &mut presenter,
                    &mut watch,
                    &liveness,
                    &down,
                    true,
                    true,
                    now_ms,
                ),
                None
            );
            assert_eq!(liveness.cadence_secs(), 0);
            now_ms += 1_000;
        }
    }

    #[test]
    fn cold_notice_boot_suppression_arming_and_clearing() {
        let valid = "solstone://notice/v1/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa?s=0123456789abcdef";
        let binding_a = "binding-a";
        let binding_b = "binding-b";
        let never_called = || -> bool {
            panic!("steady-state or boot-suppressed tick must not probe pending notice")
        };

        assert_eq!(
            arm_cold_notice_boot_suppression(Some(valid), Some(binding_a)).as_deref(),
            Some(binding_a)
        );
        assert_eq!(
            arm_cold_notice_boot_suppression(Some(valid), None),
            None,
            "unconfirmed/awaiting-confirmation or unpaired boot must not arm suppression"
        );
        assert_eq!(
            arm_cold_notice_boot_suppression(Some(valid), Some("")),
            None
        );
        assert_eq!(
            arm_cold_notice_boot_suppression(Some("solstone://notice/v1/bad"), Some(binding_a)),
            None,
            "unparseable launch argument must not arm suppression"
        );
        assert_eq!(
            arm_cold_notice_boot_suppression(None, Some(binding_a)),
            None
        );

        // Ordering A: boot starts NotPaired, transitions to Paired for the same binding
        // (suppressed once without calling disk probe), then later unpair -> re-pair resumes.
        let mut suppress = arm_cold_notice_boot_suppression(Some(valid), Some(binding_a));
        assert!(!should_resume_held_link_on_pair(
            Some(PairingPhase::NotPaired),
            PairingPhase::Paired,
            binding_a,
            &mut suppress,
            never_called,
        ));
        assert!(
            suppress.is_none(),
            "boot transition consumes one-shot binding"
        );
        assert!(should_resume_held_link_on_pair(
            Some(PairingPhase::NotPaired),
            PairingPhase::Paired,
            binding_a,
            &mut suppress,
            || false,
        ));

        // Ordering B: steady-state Paired -> Paired clears suppression and never calls disk probe.
        let mut suppress = arm_cold_notice_boot_suppression(Some(valid), Some(binding_a));
        assert!(!should_resume_held_link_on_pair(
            Some(PairingPhase::Paired),
            PairingPhase::Paired,
            binding_a,
            &mut suppress,
            never_called,
        ));
        assert!(
            suppress.is_none(),
            "already-Paired boot tick must still clear one-shot binding"
        );
        assert!(should_resume_held_link_on_pair(
            Some(PairingPhase::NotPaired),
            PairingPhase::Paired,
            binding_a,
            &mut suppress,
            || false,
        ));

        // Ordering C: previous_pairing was Paired, first dump is stale NotPaired
        // (keeps suppression armed), second dump transitions NotPaired -> Paired.
        let mut suppress = arm_cold_notice_boot_suppression(Some(valid), Some(binding_a));
        assert!(!should_resume_held_link_on_pair(
            Some(PairingPhase::Paired),
            PairingPhase::NotPaired,
            "",
            &mut suppress,
            never_called,
        ));
        assert_eq!(suppress.as_deref(), Some(binding_a));
        assert!(!should_resume_held_link_on_pair(
            Some(PairingPhase::NotPaired),
            PairingPhase::Paired,
            binding_a,
            &mut suppress,
            never_called,
        ));
        assert!(suppress.is_none());

        // Ordering D: revoked while closed -> Failed -> Pairing -> AwaitingConfirmation -> Paired
        // clears suppression on Failed so genuine new pairing still resumes held links.
        let mut suppress = arm_cold_notice_boot_suppression(Some(valid), Some(binding_a));
        assert!(!should_resume_held_link_on_pair(
            Some(PairingPhase::NotPaired),
            PairingPhase::Failed,
            "",
            &mut suppress,
            never_called,
        ));
        assert!(suppress.is_none(), "Failed ends the boot-hydration window");
        assert!(!should_resume_held_link_on_pair(
            Some(PairingPhase::Failed),
            PairingPhase::Pairing,
            "",
            &mut suppress,
            never_called,
        ));
        assert!(!should_resume_held_link_on_pair(
            Some(PairingPhase::Pairing),
            PairingPhase::AwaitingConfirmation,
            binding_b,
            &mut suppress,
            never_called,
        ));
        assert!(should_resume_held_link_on_pair(
            Some(PairingPhase::AwaitingConfirmation),
            PairingPhase::Paired,
            binding_b,
            &mut suppress,
            || false,
        ));

        // Ordering E: intermediate Pairing / AwaitingConfirmation ticks keep
        // suppression armed for binding_a, while a different binding_b still resumes.
        let mut suppress = arm_cold_notice_boot_suppression(Some(valid), Some(binding_a));
        assert!(!should_resume_held_link_on_pair(
            Some(PairingPhase::NotPaired),
            PairingPhase::Pairing,
            "",
            &mut suppress,
            never_called,
        ));
        assert_eq!(suppress.as_deref(), Some(binding_a));
        assert!(!should_resume_held_link_on_pair(
            Some(PairingPhase::Pairing),
            PairingPhase::AwaitingConfirmation,
            binding_a,
            &mut suppress,
            never_called,
        ));
        assert_eq!(suppress.as_deref(), Some(binding_a));
        assert!(!should_resume_held_link_on_pair(
            Some(PairingPhase::AwaitingConfirmation),
            PairingPhase::Paired,
            binding_a,
            &mut suppress,
            never_called,
        ));
        assert!(suppress.is_none());

        let mut suppress = arm_cold_notice_boot_suppression(Some(valid), Some(binding_a));
        assert!(!should_resume_held_link_on_pair(
            Some(PairingPhase::NotPaired),
            PairingPhase::Pairing,
            "",
            &mut suppress,
            never_called,
        ));
        assert!(should_resume_held_link_on_pair(
            Some(PairingPhase::AwaitingConfirmation),
            PairingPhase::Paired,
            binding_b,
            &mut suppress,
            || false,
        ));

        // Different binding on first Paired tick does not inherit boot suppression.
        let mut suppress = arm_cold_notice_boot_suppression(Some(valid), Some(binding_a));
        assert!(should_resume_held_link_on_pair(
            Some(PairingPhase::NotPaired),
            PairingPhase::Paired,
            binding_b,
            &mut suppress,
            || false,
        ));

        // Active matching notice suppresses resume even after boot binding is cleared.
        assert!(!should_resume_held_link_on_pair(
            Some(PairingPhase::AwaitingConfirmation),
            PairingPhase::Paired,
            binding_b,
            &mut suppress,
            || true,
        ));
    }

    #[test]
    fn local_notice_dispatch_records_without_toast_id_and_only_for_verified_pairings() {
        use observer_model::{Notice, PairingPhase, Problem};

        let mut paired = paired_ready_dump(AppPhase::Observing);
        paired.sync.pairing.binding = "binding-verified".to_owned();

        // Missing toast identity (`notify_id = None`) still records device history.
        let mut recorded = Vec::new();
        let mut toasted = Vec::new();
        dispatch_local_notice(
            &paired,
            None,
            Notice::Problem(Problem::Offline),
            |binding, notice| recorded.push((binding.to_owned(), notice)),
            |id, notice| toasted.push((id.to_owned(), notice)),
        );
        assert_eq!(
            recorded,
            vec![(
                "binding-verified".to_owned(),
                Notice::Problem(Problem::Offline)
            )]
        );
        assert!(toasted.is_empty());

        // Present toast identity still records even if the toast callback fails/no-ops.
        recorded.clear();
        dispatch_local_notice(
            &paired,
            Some("solstone.app.id"),
            Notice::Problem(Problem::Stopped),
            |binding, notice| recorded.push((binding.to_owned(), notice)),
            |id, notice| toasted.push((id.to_owned(), notice)),
        );
        assert_eq!(
            recorded,
            vec![(
                "binding-verified".to_owned(),
                Notice::Problem(Problem::Stopped)
            )]
        );
        assert_eq!(
            toasted,
            vec![(
                "solstone.app.id".to_owned(),
                Notice::Problem(Problem::Stopped)
            )]
        );

        // Unverified / unpaired phases never record device history.
        for phase in [
            PairingPhase::NotPaired,
            PairingPhase::Pairing,
            PairingPhase::AwaitingConfirmation,
            PairingPhase::Failed,
        ] {
            let mut dump = paired_ready_dump(AppPhase::Observing);
            dump.sync.pairing.phase = phase;
            dump.sync.pairing.binding = "binding-unverified".to_owned();
            let mut count = 0usize;
            dispatch_local_notice(
                &dump,
                None,
                Notice::Problem(Problem::Offline),
                |_, _| count += 1,
                |_, _| {},
            );
            assert_eq!(count, 0, "phase {phase:?} must not record device history");
        }
    }

    #[test]
    fn pre_frame_classification_ignores_screenshot_frame_and_recovers_offline_before_observe() {
        use observer_model::{
            JournalLink, Notice, PairingPhase, Problem, TransitionNotifier, TrayVisual,
        };

        // Screenshot-frame override applied after `classify_for_notice` never turns an
        // unpaired dump into a verified pairing or triggers TransitionNotifier.
        let mut unpaired = paired_ready_dump(AppPhase::Observing);
        unpaired.sync.pairing.phase = PairingPhase::NotPaired;
        unpaired.sync.pairing.binding.clear();
        let (visual, blocked) = crate::tray::classify_for_notice(&unpaired);
        let mut notifier = TransitionNotifier::default();
        assert!(notifier.observe(visual, blocked, 0).is_none());
        assert!(verified_device_notice_binding(&unpaired).is_none());
        observer_model::apply_frame_journal(
            &mut unpaired,
            Some("frame.png"),
            Some("offline"),
            1_700_000_000_000,
        );
        assert_eq!(
            crate::tray::classify_for_notice(&unpaired).0,
            TrayVisual::Offline,
            "post-frame dump still renders the requested tray visual"
        );

        // Live `Offline -> Connected` emits `Recovered(Offline)` before `notices::observe`.
        let mut dump = paired_ready_dump(AppPhase::Observing);
        dump.sync.pairing.binding = "binding-live".to_owned();
        dump.sync.journal_link = Some(JournalLink::Offline);

        let mut live_notifier = TransitionNotifier::default();
        let (v0, b0) = crate::tray::classify_for_notice(&dump);
        assert_eq!(v0, TrayVisual::Offline);
        assert!(live_notifier.observe(v0, b0, 0).is_none());
        assert_eq!(
            live_notifier.observe(v0, b0, observer_model::notice::OFFLINE_DWELL.as_secs()),
            Some(Notice::Problem(Problem::Offline))
        );

        dump.sync.journal_link = Some(JournalLink::Connected);
        let mut order: Vec<&'static str> = Vec::new();
        let (v1, b1) = crate::tray::classify_for_notice(&dump);
        assert_eq!(v1, TrayVisual::Healthy);
        if let Some(notice) =
            live_notifier.observe(v1, b1, observer_model::notice::OFFLINE_DWELL.as_secs() + 5)
        {
            assert_eq!(notice, Notice::Recovered(Problem::Offline));
            dispatch_local_notice(
                &dump,
                None,
                notice,
                |_, _| order.push("record_device_notice"),
                |_, _| {},
            );
        }
        order.push("notices_observe");
        assert_eq!(order, vec!["record_device_notice", "notices_observe"]);
    }

    #[test]
    fn unpaired_waiting_count_is_retaken_after_each_seal_and_left_to_the_uploader_once_paired() {
        let mut dump = paired_ready_dump(AppPhase::Observing);
        dump.segment_dir = Some("segments\\5992637.incomplete".into());
        let open = local_count_key(Some(PairingPhase::NotPaired), &dump);
        assert!(open.is_some());
        // Rotation sealed the segment and opened the next one.
        dump.segment_dir = Some("segments\\5992638.incomplete".into());
        assert_ne!(local_count_key(Some(PairingPhase::NotPaired), &dump), open);
        // Screen off seals it and opens nothing.
        dump.segment_dir = None;
        assert_ne!(local_count_key(Some(PairingPhase::NotPaired), &dump), open);
        for phase in [
            PairingPhase::Paired,
            PairingPhase::Pairing,
            PairingPhase::AwaitingConfirmation,
        ] {
            assert_eq!(local_count_key(Some(phase), &dump), None);
        }
    }

    #[test]
    fn apply_sync_overlay_copies_fresh_upload_fields_and_teardown_clears_transfer_flags() {
        let shared_sync = Arc::new(Mutex::new(SyncSnapshot {
            upload: observer_model::UploadStatus {
                pending_segments: 2,
                refused_segments: 1,
                quarantined_segments: 3,
                waiting_primary_sources: vec!["audio".into(), "screen".into()],
                ..Default::default()
            },
            imports_waiting: 4,
            imports_held_for_journal: true,
            ..Default::default()
        }));
        // Simulate a stale `rx` snapshot with zero upload counts on a non-rx wakeup.
        let mut stale = paired_ready_dump(AppPhase::Observing);
        stale.sync.upload.pending_segments = 0;
        stale.sync.upload.quarantined_segments = 0;

        apply_sync_overlay(
            &mut stale,
            &shared_sync,
            SourceWaitingCounts {
                browsers: 1,
                obsidian: 0,
                screenshots: 2,
                folders: 0,
                takeout_photos: 0,
                glow: 1,
                held_back: true,
                has_refused: false,
            },
            true,
        );
        assert_eq!(stale.sync.upload.pending_segments, 2);
        assert_eq!(stale.sync.upload.refused_segments, 1);
        assert_eq!(stale.sync.upload.quarantined_segments, 3);
        assert_eq!(stale.sync.other_waiting, 4);
        assert_eq!(stale.sync.total_waiting(), 10);
        assert!(stale.sync.imports_held_for_journal);
        assert!(stale.sync.holds_uncounted);
        assert!(stale.sync.has_refused);
        assert_eq!(stale.sync.pairing.phase, PairingPhase::Paired);
        assert!(stale.sync.actively_transferring);
        assert_eq!(
            stale.sync.waiting_sources,
            vec![
                "audio",
                "screen",
                "browsers",
                "screenshots",
                "import",
                "glow"
            ]
        );

        // Teardown clears actively_transferring and syncing_lingers.
        let health = Arc::new(Mutex::new(stale));
        {
            let mut s = shared_sync.lock().unwrap();
            s.actively_transferring = true;
            s.syncing_lingers = true;
        }
        let liveness = pl_transport_win::Liveness::default();
        let terminal = teardown_engine_watch_closed(&health, &shared_sync, &liveness);
        assert!(!terminal.sync.actively_transferring);
        assert!(!terminal.sync.syncing_lingers);
        assert!(!shared_sync.lock().unwrap().actively_transferring);
        assert!(!shared_sync.lock().unwrap().syncing_lingers);
    }

    #[test]
    fn remove_quarantined_and_recount_updates_sync_and_health_when_unpaired() {
        let dir = tempfile::tempdir().unwrap();
        let seg = dir.path().join("quarantine").join("42");
        std::fs::create_dir_all(&seg).unwrap();
        std::fs::write(seg.join("audio.flac"), b"FLAC").unwrap();

        let sync = Arc::new(Mutex::new(SyncSnapshot {
            upload: observer_model::UploadStatus {
                quarantined_segments: 1,
                ..Default::default()
            },
            ..Default::default()
        }));
        let health = Arc::new(Mutex::new(paired_ready_dump(AppPhase::Observing)));
        health.lock().unwrap().sync.upload.quarantined_segments = 1;
        let wake = Arc::new(tokio::sync::Notify::new());

        let remaining = crate::ipc::remove_quarantined_and_recount(
            dir.path(),
            300,
            &sync,
            &health,
            &wake,
            "42",
        )
        .unwrap();
        assert_eq!(remaining, 0);
        assert_eq!(sync.lock().unwrap().upload.quarantined_segments, 0);
        assert_eq!(health.lock().unwrap().sync.upload.quarantined_segments, 0);
    }

    #[test]
    fn sync_overlay_and_write_back_propagate_every_refusal_source_to_sync_and_health() {
        let base_sync = || Arc::new(Mutex::new(SyncSnapshot::default()));
        let base_health = || Arc::new(Mutex::new(paired_ready_dump(AppPhase::Observing)));

        // Clean baseline: has_refused stays false in dump, shared_sync, and health.
        {
            let shared_sync = base_sync();
            let health = base_health();
            let mut dump = paired_ready_dump(AppPhase::Observing);
            apply_sync_overlay_with_agents(
                &mut dump,
                &shared_sync,
                SourceWaitingCounts::default(),
                false,
                &[("claude_code", 0), ("codex", 0)],
                &[("claude_code", "on")],
            );
            write_back_sync_overlay(
                &shared_sync,
                &health,
                &dump.sync,
                Some(observer_model::JournalLink::Connected),
                true,
                false,
                false,
            );
            assert!(!dump.sync.has_refused);
            assert!(!shared_sync.lock().unwrap().has_refused);
            assert!(!health.lock().unwrap().sync.has_refused);
        }

        // Each refusal source sets has_refused in dump, shared_sync, and health.
        let cases: Vec<(
            &str,
            SyncSnapshot,
            SourceWaitingCounts,
            Vec<(&str, u64)>,
            Vec<(&str, &str)>,
            bool,
        )> = vec![
            (
                "imports_need_owner",
                SyncSnapshot {
                    imports_need_owner: true,
                    ..Default::default()
                },
                SourceWaitingCounts::default(),
                vec![],
                vec![],
                true,
            ),
            (
                "refused_segments",
                SyncSnapshot {
                    upload: observer_model::UploadStatus {
                        refused_segments: 1,
                        ..Default::default()
                    },
                    ..Default::default()
                },
                SourceWaitingCounts::default(),
                vec![],
                vec![],
                true,
            ),
            (
                "quarantined_segments",
                SyncSnapshot {
                    upload: observer_model::UploadStatus {
                        quarantined_segments: 2,
                        ..Default::default()
                    },
                    ..Default::default()
                },
                SourceWaitingCounts::default(),
                vec![],
                vec![],
                true,
            ),
            (
                "sources_has_refused",
                SyncSnapshot::default(),
                SourceWaitingCounts {
                    has_refused: true,
                    ..Default::default()
                },
                vec![],
                vec![],
                true,
            ),
            (
                "agent_needs_attention_zero_waiting",
                SyncSnapshot::default(),
                SourceWaitingCounts::default(),
                vec![("claude_code", 0), ("codex", 0)],
                vec![("codex", "needs_attention")],
                true,
            ),
            (
                "agent_needs_attention_nonzero_waiting_stays_in_waiting",
                SyncSnapshot::default(),
                SourceWaitingCounts::default(),
                vec![("claude_code", 0), ("codex", 2)],
                vec![("codex", "needs_attention")],
                false,
            ),
        ];

        for (label, sync_state, sources, agent_waiting, agent_decls, expect_refused) in cases {
            let shared_sync = Arc::new(Mutex::new(sync_state));
            let health = base_health();
            let mut dump = paired_ready_dump(AppPhase::Observing);
            apply_sync_overlay_with_agents(
                &mut dump,
                &shared_sync,
                sources,
                false,
                &agent_waiting,
                &agent_decls,
            );
            write_back_sync_overlay(
                &shared_sync,
                &health,
                &dump.sync,
                Some(observer_model::JournalLink::Connected),
                true,
                false,
                false,
            );
            assert_eq!(dump.sync.has_refused, expect_refused, "dump: {label}");
            assert_eq!(
                shared_sync.lock().unwrap().has_refused,
                expect_refused,
                "shared_sync: {label}"
            );
            assert_eq!(
                health.lock().unwrap().sync.has_refused,
                expect_refused,
                "health: {label}"
            );
        }
    }

    #[test]
    fn sessions_wake_transition_covers_boot_unpause_and_pairing_changes() {
        let mut dump = paired_ready_dump(AppPhase::Observing);
        dump.sync.pairing.binding = "binding-a".into();
        // Same paired binding and never paused -> no wake.
        assert!(!should_wake_sessions_on_health_tick(
            Some((PairingPhase::Paired, "binding-a")),
            false,
            &dump,
        ));
        // Boot-pause clearance before iteration 1 (None or SessionLocked) wakes.
        assert!(should_wake_sessions_on_health_tick(
            Some((PairingPhase::Paired, "binding-a")),
            true,
            &dump,
        ));
        let mut locked = dump.clone();
        locked.pause = Some(observer_model::PauseSnapshot {
            reason: observer_model::PauseReason::SessionLocked,
            seconds_remaining: None,
            away: true,
        });
        assert!(should_wake_sessions_on_health_tick(
            Some((PairingPhase::Paired, "binding-a")),
            true,
            &locked,
        ));
        // Still operator-paused -> no wake.
        let mut op_paused = dump.clone();
        op_paused.pause = Some(observer_model::PauseSnapshot {
            reason: observer_model::PauseReason::Operator,
            seconds_remaining: None,
            away: false,
        });
        assert!(!should_wake_sessions_on_health_tick(
            Some((PairingPhase::Paired, "binding-a")),
            true,
            &op_paused,
        ));
        // Phase transition NotPaired / AwaitingConfirmation -> Paired wakes.
        assert!(should_wake_sessions_on_health_tick(
            Some((PairingPhase::AwaitingConfirmation, "binding-a")),
            false,
            &dump,
        ));
        // Binding change Paired(A) -> Paired(B) wakes.
        let mut dump_b = dump.clone();
        dump_b.sync.pairing.binding = "binding-b".into();
        assert!(should_wake_sessions_on_health_tick(
            Some((PairingPhase::Paired, "binding-a")),
            false,
            &dump_b,
        ));
    }
}
