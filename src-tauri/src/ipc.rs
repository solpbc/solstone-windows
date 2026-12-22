// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The shell -> backend command surface.
//!
//! These are user **intents**. They ask the engine to do something; they never
//! set UI state. The webview cannot mint status — it has no input but the
//! `health://changed` event it subscribes to — so "status earned, never
//! asserted" holds by construction. Commands mirror the boundary contract:
//! `pause / resume / get_health / open_settings / open_about`.

use capture_engine::EngineCommand;
use observer_model::HealthDump;
use observer_model::PauseReason;
use pl_transport_win::credential::PairedState;

/// Ask the engine to pause. `reason` is an owner-meaningful token;
/// `duration_secs` bounds an operator pause (auto-resume after it elapses) and is
/// `None` for an indefinite "until I resume" pause.
#[tauri::command]
pub fn pause(
    state: tauri::State<'_, crate::app::AppState>,
    reason: String,
    duration_secs: Option<u64>,
) -> Result<(), String> {
    let reason = match reason.as_str() {
        "session_locked" => PauseReason::SessionLocked,
        "system_suspending" => PauseReason::SystemSuspending,
        _ => PauseReason::Operator,
    };
    state
        .commands
        .send(EngineCommand::Pause {
            reason,
            duration_secs,
        })
        .map_err(|error| error.to_string())?;
    crate::folders::cancel_cloud_downloads();
    Ok(())
}

/// Ask the engine to resume.
#[tauri::command]
pub fn resume(state: tauri::State<'_, crate::app::AppState>) -> Result<(), String> {
    state
        .commands
        .send(EngineCommand::Resume)
        .map_err(|error| error.to_string())?;
    crate::folders::wake();
    Ok(())
}

/// Retry desktop activity alone without clearing an active owner pause.
#[tauri::command]
pub fn retry_desktop_activity(state: tauri::State<'_, crate::app::AppState>) -> Result<(), String> {
    state
        .commands
        .send(EngineCommand::RetryDesktopActivity)
        .map_err(|error| error.to_string())
}

/// Request the same draining process exit as the tray's Quit action.
#[tauri::command]
pub fn quit(app: tauri::AppHandle) {
    crate::lifecycle::quit(&app);
}

/// Read the counter file for the settings window.
///
/// This does not create the file, does not open a backup, and does not add the
/// document to health. No file, a backup alone, an unreadable file, and a
/// failed read are all no rows.
#[tauri::command]
pub fn get_source_counters() -> Option<source_counters::WindowCounterPayload> {
    match source_counters::read_window_counters(&platform_win::local_data_root()) {
        Ok(read) => source_counters::window_payload(&read),
        Err(error) => {
            tracing::warn!(target: "storage", %error, "counter window read failed");
            None
        }
    }
}

/// Return the current honest health snapshot (same payload as `--dump-state`
/// and `/healthz`).
#[tauri::command]
pub fn get_health(state: tauri::State<'_, crate::app::AppState>) -> Result<HealthDump, String> {
    state
        .health
        .lock()
        .map(|health| health.clone())
        .map_err(|_| "health mutex poisoned".to_string())
}

/// Where the owner's gathered media lives on this PC, for the Status surface.
/// `bytes` is a capped walk of the segments directory. Zero is an empty or
/// missing directory, which the pane reads as nothing yet.
const KEPT_WALK_CAP: u32 = 10_000;

#[derive(serde::Serialize)]
pub struct StorageInfo {
    root: String,
    bytes: Option<u64>,
}

fn kept_bytes(root: &std::path::Path) -> u64 {
    let mut bytes = 0u64;
    let mut seen = 0u32;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            seen = seen.saturating_add(1);
            if seen > KEPT_WALK_CAP {
                return bytes;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_symlink() {
                continue;
            }
            if kind.is_dir() {
                stack.push(entry.path());
                continue;
            }
            if kind.is_file() {
                if let Ok(meta) = entry.metadata() {
                    bytes = bytes.saturating_add(meta.len());
                }
            }
        }
    }
    bytes
}

#[tauri::command]
pub fn storage_info() -> StorageInfo {
    let root = platform_win::segments_dir();
    StorageInfo {
        bytes: Some(kept_bytes(&root)),
        root: root.to_string_lossy().into_owned(),
    }
}

/// Open (create on demand) the Settings window.
#[tauri::command]
pub async fn open_settings(app: tauri::AppHandle) -> Result<(), String> {
    crate::windows::open_settings(&app).map_err(|e| e.to_string())
}

/// Open (create on demand) the About window.
#[tauri::command]
pub async fn open_about(app: tauri::AppHandle) -> Result<(), String> {
    crate::windows::open_about(&app).map_err(|e| e.to_string())
}

/// Open (create-or-focus) the native journal window backed by the loopback bridge.
/// Refuses before creating any listener/window when not paired.
#[tauri::command]
pub async fn open_journal(
    app: tauri::AppHandle,
    state: tauri::State<'_, crate::app::AppState>,
) -> Result<(), String> {
    crate::windows::open_journal(&state, &app, Some(&app))
        .await
        .map_err(|e| e.token().to_string())
}

/// The Windows release-history page — the in-app "read the full notes online"
/// link's destination, the analog of macOS `UpdatesCopy.releaseNotesOnlineURL`.
const RELEASE_NOTES_URL: &str = "https://solstone.app/releases/windows";

/// Open the release-history page in the owner's default browser. The webview is a
/// sealed renderer with no navigation power (a raw link would only re-navigate
/// the Settings webview itself); this hands the one outbound affordance to the
/// OS. The URL is fixed here, never passed from the webview, so the renderer can
/// only ever open this exact first-party page — not an arbitrary URL.
#[tauri::command]
pub fn open_release_notes(app: tauri::AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url(RELEASE_NOTES_URL, None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn open_storage_folder(app: tauri::AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let root = platform_win::segments_dir();
    let _ = std::fs::create_dir_all(&root);
    app.opener()
        .open_path(root.to_string_lossy().into_owned(), None::<&str>)
        .map_err(|e| e.to_string())
}

/// Open the Windows privacy page that grants desktop apps the microphone.
#[tauri::command]
pub fn open_microphone_privacy_settings(app: tauri::AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url("ms-settings:privacy-microphone", None::<&str>)
        .map_err(|e| e.to_string())
}

/// Open the Windows sound page. A missing microphone or output is turned on there.
#[tauri::command]
pub fn open_sound_settings(app: tauri::AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url("ms-settings:sound", None::<&str>)
        .map_err(|e| e.to_string())
}

/// Persist a structurally minimal frontend error event.
#[tauri::command]
pub fn log_frontend_error(record: observer_log::FrontendErrorRecord) {
    tracing::error!(
        target: "frontend",
        kind = ?record.kind,
        origin = ?record.origin,
        line = record.line,
        column = record.column,
        "frontend error"
    );
}

/// Record that a view's frontend painted its contract window root. Honest-state:
/// only our own renderer can call this back, and only after stamping the contract
/// root, so `rendered` is *earned*. The view is derived from the calling window's
/// label (not passed by the frontend). Fire-and-forget; unknown labels are ignored.
#[tauri::command]
pub fn view_rendered(window: tauri::WebviewWindow, state: tauri::State<'_, crate::app::AppState>) {
    if let Some(view) = observer_model::View::parse(window.label()) {
        if let Ok(mut health) = state.health.lock() {
            health.views.insert(
                view.label().to_string(),
                observer_model::ViewRenderState::Rendered,
            );
        }
    }
}

/// Pair this observer to a journal from a scanned/pasted pair-link, then start
/// uploading. The pairing handshake runs inline (so the UI sees success/failure),
/// then the upload loop is spawned for the process
/// lifetime. Outcome is also reflected through the health dump's pairing phase.
#[tauri::command]
pub async fn pair(
    app: tauri::AppHandle,
    state: tauri::State<'_, crate::app::AppState>,
    link: String,
) -> Result<(), String> {
    // Tauri builds and moves this future on the main thread before the runtime
    // polls it. With the handshake and the uploader hand-off inline it was large
    // enough to overflow that thread when the owner pressed pair. Boxing keeps the
    // future Tauri moves down to the arguments and one pointer.
    Box::pin(pair_session(&app, &state, link)).await
}

pub async fn pair_session<S: crate::windows::JournalSurface>(
    surface: &S,
    state: &crate::app::AppState,
    link: String,
) -> Result<(), String> {
    pl_transport_win::pairing::check_relay_link(&link).map_err(|_| "insecure_relay".to_owned())?;
    #[cfg(all(windows, feature = "spl2"))]
    if !pl_transport_win::enrollment::setup::legacy_link(&link)
        || (pl_transport_win::enrollment::setup::owns_profile(&state.sync_config.state_path)
            && !pl_transport_win::enrollment::setup::can_start(&state.sync_config.state_path))
    {
        return Box::pin(crate::link_setup::start(
            state,
            crate::link_setup::Offer::Paste(&link),
        ))
        .await;
    }
    // Snapshot everything needed by the uploader; the slot lock below serializes
    // the pairing handshake and replacement so concurrent pair attempts cannot
    // spawn competing uploaders.
    let cfg = state.sync_config.clone();
    let sync = state.sync.clone();

    tracing::info!(
        target: "sync",
        pair_link = %observer_log::redact_pair_link(&link),
        "pairing attempt"
    );

    let journal_bridge = state.journal_bridge.clone();

    let shutdown_bridge = move || {
        let journal_bridge = journal_bridge.clone();
        async move {
            let bridge = journal_bridge
                .lock()
                .ok()
                .and_then(|mut bridge| bridge.take());
            if let Some(bridge) = bridge {
                bridge.shutdown_and_wait().await;
            }
        }
    };

    // Pair holds journal-open across the handshake, so an open waits behind pairing.
    #[cfg(test)]
    if let Some(probe) = &state.probe {
        probe.pair_at_lock.notify_one();
        probe.release_pair.notified().await;
        probe
            .pair_entered_lock
            .store(true, std::sync::atomic::Ordering::SeqCst);
    }
    let _journal_open_guard = state.journal_open_lock.lock().await;

    let close_journal_window = {
        let surface_ref = surface;
        let export_manager = std::sync::Arc::clone(&state.export_manager);
        move || {
            export_manager.cancel_for_unpair();
            surface_ref.close_journal();
            async move {
                surface_ref.clear_notices_for_unpair().await;
            }
        }
    };

    let result = pl_transport_win::session::pair(
        &link,
        &cfg,
        sync,
        &state.uploader_slot,
        &state.credential_access,
        &state.pairing_admission,
        shutdown_bridge,
        close_journal_window,
    )
    .await
    .map(|_| ());

    match result {
        Ok(_) => {
            tracing::info!(target: "sync", outcome = "paired", "pairing result");
            if let Some(data_root) = cfg.state_path.parent() {
                if let Err(error) = pl_transport_win::draft::clear_used_draft(data_root, &link) {
                    tracing::warn!(target: "sync", error = %error, "used pairing link not cleared");
                }
            }
            Ok(())
        }
        Err(error) => {
            let error = error.to_string();
            tracing::warn!(
                target: "sync",
                pair_link = %observer_log::redact_pair_link(&link),
                error = %observer_log::redact_secret("pairing-error", &error),
                "pairing result"
            );
            Err(error)
        }
    }
}

/// Answer the confirmation gate for an awaiting pairing.
#[tauri::command]
pub async fn answer_pairing(
    app: tauri::AppHandle,
    state: tauri::State<'_, crate::app::AppState>,
    binding: String,
    action: String,
) -> Result<(), String> {
    answer_pairing_surface(&app, &state, binding, action).await
}

pub async fn answer_pairing_surface<S: crate::windows::JournalSurface>(
    surface: &S,
    state: &crate::app::AppState,
    binding: String,
    action: String,
) -> Result<(), String> {
    #[cfg(all(windows, feature = "spl2"))]
    if action == "disconnect" {
        return Box::pin(crate::link_setup::disconnect(surface, state, &binding)).await;
    }
    #[cfg(all(windows, feature = "spl2"))]
    if binding.starts_with("keyed-") {
        return Box::pin(crate::link_setup::answer(state, &binding, &action)).await;
    }
    let act = match action.as_str() {
        "confirm" => pl_transport_win::session::PairingAction::Confirm,
        "reject" => pl_transport_win::session::PairingAction::Reject,
        "cancel" => pl_transport_win::session::PairingAction::Cancel,
        _ => return Err(format!("unknown pairing action: {action}")),
    };

    let cfg = state.sync_config.clone();
    let sync = state.sync.clone();

    let _journal_open_guard = state.journal_open_lock.lock().await;
    #[cfg(all(windows, feature = "spl2"))]
    if crate::link_setup::has_owner(state).await
        || pl_transport_win::enrollment::setup::owns_profile(&cfg.state_path)
    {
        return Ok(());
    }
    let effect = pl_transport_win::session::answer(
        act,
        &binding,
        &cfg,
        &sync,
        &state.credential_access,
        &state.uploader_slot,
    )
    .await
    .map_err(|e| e.to_string())?;

    if effect == pl_transport_win::session::AnswerEffect::Closed {
        #[cfg(test)]
        if let Some(probe) = &state.probe {
            probe.answer_closed.notify_one();
            probe.release_answer_cleanup.notified().await;
        }
        let bridge = state
            .journal_bridge
            .lock()
            .ok()
            .and_then(|mut bridge| bridge.take());
        if let Some(bridge) = bridge {
            bridge.shutdown_and_wait().await;
        }
        state.export_manager.cancel_for_unpair();
        surface.clear_notices_for_unpair().await;
        surface.close_journal();
    }

    Ok(())
}

async fn migration_client(
    state: &crate::app::AppState,
) -> Result<std::sync::Arc<pl_transport_win::ObserverClient>, pl_transport_win::TransportError> {
    if let Some(access) = state.credential_access.lock().await.as_ref() {
        return Ok(access.client_slot().load());
    }
    let paired = PairedState::load(&state.sync_config.state_path)?;
    let credential = paired
        .credential
        .ok_or(pl_transport_win::TransportError::NotPaired)?;
    pl_transport_win::ObserverClient::new(
        credential,
        std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
    )
    .map(std::sync::Arc::new)
}

#[derive(Debug, Clone, Copy, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MigrationUiIssue {
    Offline,
    Unsupported,
    StorageUnavailable,
    DecisionRefused,
    TargetMissing,
    KeyRefused,
}

#[derive(Debug, serde::Serialize)]
pub struct MigrationUiSnapshot {
    migration: Option<pl_transport_win::migration::MigrationView>,
    issue: Option<MigrationUiIssue>,
}

fn migration_ui_issue(error: &pl_transport_win::TransportError) -> MigrationUiIssue {
    use pl_transport_win::TransportError as E;
    match error {
        E::ClientKeyProtectionRefused => MigrationUiIssue::KeyRefused,
        E::CredentialRecoveryRequired | E::CredentialMalformed | E::Io(_) | E::NotPaired => {
            MigrationUiIssue::StorageUnavailable
        }
        E::NoEndpoint | E::Tls(_) | E::Http(_) | E::Mux(_) => MigrationUiIssue::Offline,
        E::Rejected { status, body } => {
            let value: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let reason = value
                .get("reason_code")
                .or_else(|| value.get("reason"))
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default();
            match reason {
                "migration_protocol_unsupported" => MigrationUiIssue::Unsupported,
                "paired_device_not_found" | "migration_target_conflict" => {
                    MigrationUiIssue::TargetMissing
                }
                _ if *status >= 500 => MigrationUiIssue::Offline,
                _ => MigrationUiIssue::DecisionRefused,
            }
        }
        _ => MigrationUiIssue::DecisionRefused,
    }
}

fn migration_ui_snapshot(
    path: &std::path::Path,
    issue: Option<MigrationUiIssue>,
) -> MigrationUiSnapshot {
    match pl_transport_win::migration::view(path) {
        Ok(migration) => MigrationUiSnapshot { migration, issue },
        Err(error) => MigrationUiSnapshot {
            migration: None,
            issue: Some(migration_ui_issue(&error)),
        },
    }
}

/// Reconcile any saved replacement decision with the journal and return durable owner state.
#[tauri::command]
pub async fn pairing_migration_state(
    state: tauri::State<'_, crate::app::AppState>,
) -> Result<MigrationUiSnapshot, String> {
    let state = state.inner();
    let path = &state.sync_config.state_path;
    let mut issue = None;
    let record = match pl_transport_win::migration::load(path) {
        Ok(record) => record,
        Err(error) => {
            return Ok(migration_ui_snapshot(
                path,
                Some(migration_ui_issue(&error)),
            ));
        }
    };
    if let Some(mut record) = record {
        if record
            .pending_decision
            .as_ref()
            .is_some_and(|decision| decision.result == "target_missing")
        {
            issue = Some(MigrationUiIssue::TargetMissing);
        } else if record
            .pending_decision
            .as_ref()
            .is_some_and(|decision| decision.result == "unknown")
        {
            match migration_client(state).await {
                Ok(client) => {
                    match pl_transport_win::migration::reconcile_saved_decision(
                        path,
                        &mut record,
                        client.as_ref(),
                    )
                    .await
                    {
                        Ok(pl_transport_win::migration::DecisionReconcile::TargetMissing) => {
                            issue = Some(MigrationUiIssue::TargetMissing);
                        }
                        Err(error) => issue = Some(migration_ui_issue(&error)),
                        Ok(_) => {}
                    }
                }
                Err(error) => issue = Some(migration_ui_issue(&error)),
            }
        }
    }
    let classify_result = pl_transport_win::migration::classify_admitted_fresh_pair_offer(
        path,
        |admitted| {
            let admitted = admitted.clone();
            let state_path = path.to_path_buf();
            async move {
                let client = {
                    let access_guard = state.credential_access.lock().await;
                    if let Some(access) = access_guard.as_ref() {
                        let client = access.client_slot().load();
                        if !pl_transport_win::migration::credential_matches_admitted_fresh_pair(
                            client.credential(),
                            &admitted,
                        )? {
                            return Ok(
                                pl_transport_win::migration::AdmittedFreshPairRead::Superseded,
                            );
                        }
                        Some(client)
                    } else {
                        None
                    }
                };
                let client = match client {
                    Some(client) => client,
                    None => {
                        let paired = PairedState::load(&state_path)?;
                        let credential = paired
                            .credential
                            .ok_or(pl_transport_win::TransportError::NotPaired)?;
                        if !pl_transport_win::migration::credential_matches_admitted_fresh_pair(
                            &credential,
                            &admitted,
                        )? {
                            return Ok(
                                pl_transport_win::migration::AdmittedFreshPairRead::Superseded,
                            );
                        }
                        std::sync::Arc::new(pl_transport_win::ObserverClient::new(
                            credential,
                            std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
                        )?)
                    }
                };
                match client.list_paired_devices().await {
                    Ok(devices) => Ok(pl_transport_win::migration::AdmittedFreshPairRead::Devices(
                        devices,
                    )),
                    Err(_) => Ok(pl_transport_win::migration::AdmittedFreshPairRead::Unavailable),
                }
            }
        },
        |record| pl_transport_win::migration::save(path, record),
    )
    .await;
    if let Err(error) = classify_result {
        issue = Some(migration_ui_issue(&error));
    }
    Ok(migration_ui_snapshot(path, issue))
}

/// Save an exact v1 decision before reconciling it with the journal.
#[tauri::command]
pub async fn pairing_migration_decide(
    state: tauri::State<'_, crate::app::AppState>,
    choice: pl_transport_win::migration::Choice,
    replaces_cid: Option<String>,
) -> Result<MigrationUiSnapshot, String> {
    let path = &state.sync_config.state_path;
    let mut record = pl_transport_win::migration::load(path)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "migration is unavailable".to_string())?;
    let paired = PairedState::load(path).map_err(|e| e.to_string())?;
    let credential = paired
        .credential
        .as_ref()
        .ok_or_else(|| "not paired".to_string())?;
    let binding =
        pl_transport_win::ack::JournalIdentity::from_credential(credential).client_cert_sha256;
    if record.binding != binding
        || record.pairing_generation
            != pl_transport_win::credential::pairing_generation(&credential.client_cert_pem)
    {
        return Err("migration owner changed".to_string());
    }
    pl_transport_win::migration::persist_decision(path, &mut record, choice, replaces_cid)
        .map_err(|e| e.to_string())?;
    let issue = if record
        .pending_decision
        .as_ref()
        .is_some_and(|decision| decision.result == "target_missing")
    {
        Some(MigrationUiIssue::TargetMissing)
    } else {
        match migration_client(&state).await {
            Ok(client) => match pl_transport_win::migration::reconcile_saved_decision(
                path,
                &mut record,
                client.as_ref(),
            )
            .await
            {
                Ok(pl_transport_win::migration::DecisionReconcile::TargetMissing) => {
                    Some(MigrationUiIssue::TargetMissing)
                }
                Err(error) => Some(migration_ui_issue(&error)),
                Ok(_) => None,
            },
            Err(error) => Some(migration_ui_issue(&error)),
        }
    };
    Ok(migration_ui_snapshot(path, issue))
}

/// Return other authorized devices with labels kept separate from their CIDs.
#[tauri::command]
pub async fn pairing_migration_devices(
    state: tauri::State<'_, crate::app::AppState>,
) -> Result<Vec<pl_transport_win::device_metadata::PairedDevice>, String> {
    let path = &state.sync_config.state_path;
    let paired = PairedState::load(path).map_err(|error| error.to_string())?;
    let credential = paired.credential.ok_or_else(|| "not paired".to_string())?;
    let current_cid = pl_transport_win::migration::credential_cid(&credential)
        .map_err(|error| error.to_string())?;
    let client = migration_client(&state)
        .await
        .map_err(|error| error.to_string())?;
    client
        .list_paired_devices()
        .await
        .map(|devices| pl_transport_win::migration::without_own_cid(devices, &current_cid))
        .map_err(|error| error.to_string())
}

/// Dismiss the saved fresh-pair offer without submitting a device decision.
#[tauri::command]
pub fn pairing_migration_offer_dismiss(
    state: tauri::State<'_, crate::app::AppState>,
    expected_binding: String,
    expected_generation: [u8; 32],
    expected_revision: u64,
) -> Result<(), String> {
    pl_transport_win::migration::dismiss_fresh_pair_offer(
        &state.sync_config.state_path,
        &expected_binding,
        expected_generation,
        expected_revision,
    )
    .map_err(|e| e.to_string())
}

// ── Capture-exclusion intents ─────────────────────────────────────────────────
// The owner's privacy controls. `set_exclusions` takes effect on the next
// captured frame (it writes the shared rules handle the WGC source reads) and
// persists across restart. Exclusion *activity* (frames redacted / dropped) is
// surfaced through the health dump, not here.

/// The current capture-exclusion rules (for the Settings initial render).
#[tauri::command]
pub fn get_exclusions(
    state: tauri::State<'_, crate::app::AppState>,
) -> observer_exclusion::ExclusionRules {
    state.exclusions.get()
}

/// Replace the capture-exclusion rules. Effective on the next captured frame and
/// reports whether the new rules were persisted to `exclusions.json`.
#[tauri::command]
pub fn set_exclusions(
    state: tauri::State<'_, crate::app::AppState>,
    rules: observer_exclusion::ExclusionRules,
) -> crate::exclusions::SetExclusionsOutcome {
    state.exclusions.set(rules)
}

/// Restore the default capture-exclusion rules (preserving default password-manager
/// app exclusions and private-browsing exclusion) and persist them to `exclusions.json`.
#[tauri::command]
pub fn reset_exclusions(
    window: tauri::WebviewWindow,
    state: tauri::State<'_, crate::app::AppState>,
) -> Result<crate::exclusions::SetExclusionsOutcome, String> {
    crate::logs::require_settings(&window)?;
    Ok(state
        .exclusions
        .set(observer_exclusion::ExclusionRules::default()))
}

/// The distinct running apps the owner can pick to exclude (exe + a friendly
/// label). Picking from this list keys exclusion on a real running process's
/// exe — robust identity, not free-text.
#[tauri::command]
pub fn list_running_apps() -> Vec<observer_exclusion::RunningApp> {
    capture_wgc::list_running_apps()
}

// ── Global pause/resume hotkey ─────────────────────────────────────────────────
// The owner's configurable global hotkey. `set_hotkey` writes the desired config;
// the notification pump reconciles the OS registration on its next poll and writes
// back the honest outcome (Registered / ComboTaken / …), which `get_hotkey`
// surfaces — a taken combo is reported, never a silent no-op.

/// The current hotkey config + its live registration outcome (Settings render).
#[tauri::command]
pub fn get_hotkey(
    ctrl: tauri::State<'_, crate::hotkey::HotkeyController>,
) -> observer_hotkey::HotkeyView {
    ctrl.view()
}

/// Replace the global-hotkey config. Effective on the pump's next reconcile and
/// persisted to `hotkey.json`.
#[tauri::command]
pub fn set_hotkey(
    ctrl: tauri::State<'_, crate::hotkey::HotkeyController>,
    config: observer_hotkey::HotkeyConfig,
) {
    ctrl.set(config);
}

// ── Microphone controls ────────────────────────────────────────────────────────
// Owner device priority + per-device disable + input gain. `set_mic_config` writes
// the shared policy; the mic capture loop reconciles selection + gain on its next
// cadence and publishes the actually-open device id back, which `get_mic_config`
// surfaces as `active_id` — so "active" is earned, not guessed.

/// The current mic config + the actually-open device id (Settings render).
#[tauri::command]
pub fn get_mic_config(ctrl: tauri::State<'_, crate::mic::MicController>) -> observer_mic::MicView {
    ctrl.view()
}

/// Replace the mic config (priority / disabled / gain). Effective on the capture
/// loop's next reconcile and persisted to `mic.json`.
#[tauri::command]
pub fn set_mic_config(
    ctrl: tauri::State<'_, crate::mic::MicController>,
    config: observer_mic::MicConfig,
) {
    ctrl.set(config);
}

/// The live input devices the owner can prioritize / disable (id + friendly name).
#[tauri::command]
pub fn list_mic_devices() -> Vec<observer_mic::MicDeviceRef> {
    capture_wasapi::list_mic_devices()
}

// ── Updater intents ──────────────────────────────────────────────────────────
// User intents for the in-app updater. Like the rest of the IPC surface these
// only *ask* the engine to act; update state is earned from the Velopack result
// and pushed back over `update://changed` — the webview never mints update state.

/// The current honest update snapshot (for the initial render on Settings open).
#[tauri::command]
pub fn update_get(
    ctrl: tauri::State<'_, crate::update::UpdateController>,
) -> observer_update::UpdateView {
    ctrl.view()
}

/// Start a manual update check (also serves the "retry" / "check again" controls).
#[tauri::command]
pub fn update_check_now(ctrl: tauri::State<'_, crate::update::UpdateController>) {
    ctrl.check();
}

/// Download the currently-available update.
#[tauri::command]
pub fn update_download(ctrl: tauri::State<'_, crate::update::UpdateController>) {
    ctrl.download();
}

/// Apply the staged update and relaunch into it.
#[tauri::command]
pub fn update_install(ctrl: tauri::State<'_, crate::update::UpdateController>) {
    ctrl.install();
}

/// Dismiss an available/failed block back to idle.
#[tauri::command]
pub fn update_dismiss(ctrl: tauri::State<'_, crate::update::UpdateController>) {
    ctrl.dismiss();
}

/// Persist the "check for updates automatically" toggle.
#[tauri::command]
pub fn update_set_auto_check(ctrl: tauri::State<'_, crate::update::UpdateController>, on: bool) {
    ctrl.set_auto_check(on);
}

/// Persist the "download updates in the background" toggle.
#[tauri::command]
pub fn update_set_auto_download(ctrl: tauri::State<'_, crate::update::UpdateController>, on: bool) {
    ctrl.set_auto_download(on);
}

/// Persist the check-frequency preference (`day` / `week` / `month`).
#[tauri::command]
pub fn update_set_interval(
    ctrl: tauri::State<'_, crate::update::UpdateController>,
    interval: String,
) {
    let iv = match interval.as_str() {
        "day" => observer_update::CheckInterval::Day,
        "month" => observer_update::CheckInterval::Month,
        _ => observer_update::CheckInterval::Week,
    };
    ctrl.set_interval(iv);
}

/// The browser path's status for the Settings row: capture and delivery
/// states, connected browsers, and what is held (counts only, never text).
/// `None` in a build without the browser host.
#[tauri::command]
pub fn browser_status() -> Option<serde_json::Value> {
    #[cfg(feature = "browser-host")]
    {
        crate::browser::status().and_then(|s| serde_json::to_value(s).ok())
    }
    #[cfg(not(feature = "browser-host"))]
    {
        None
    }
}

/// The owner discards browser pages still waiting to be sent. Returns the
/// number of snapshotted periods that remain; `None` without the browser host.
#[tauri::command]
pub fn browser_discard_waiting() -> Option<serde_json::Value> {
    #[cfg(feature = "browser-host")]
    {
        crate::browser::discard_waiting().map(|left| serde_json::json!({"left": left}))
    }
    #[cfg(not(feature = "browser-host"))]
    {
        None
    }
}

/// Re-open a failed local browser custody store and immediately retry delivery.
#[tauri::command]
pub fn browser_reopen_custody() -> Option<serde_json::Value> {
    #[cfg(feature = "browser-host")]
    {
        crate::browser::reopen_custody().and_then(|status| serde_json::to_value(status).ok())
    }
    #[cfg(not(feature = "browser-host"))]
    {
        None
    }
}

/// The screenshots source's current state for the Settings window.
#[tauri::command]
pub fn screenshots_status() -> Option<serde_json::Value> {
    crate::screenshots::status()
}

#[tauri::command]
pub async fn screenshots_turn_on() -> Option<serde_json::Value> {
    crate::screenshots::turn_on().await
}

#[tauri::command]
pub async fn screenshots_turn_off() -> Option<serde_json::Value> {
    crate::screenshots::turn_off().await
}

#[tauri::command]
pub async fn screenshots_choose_folder(
    window: tauri::WebviewWindow,
) -> Result<Option<serde_json::Value>, String> {
    crate::screenshots::choose_folder(window).await
}

/// Bring in what was counted for the chosen span.
#[tauri::command]
pub async fn screenshots_confirm(span: screenshots_source::Span) -> Option<serde_json::Value> {
    crate::screenshots::confirm(span).await
}

/// Read the folder again: a failed count, or screenshots that couldn't be read.
#[tauri::command]
pub async fn screenshots_try_again() -> Option<serde_json::Value> {
    crate::screenshots::try_again().await
}

/// Current state of all configured folders for the Settings window.
#[tauri::command]
pub fn folders_status() -> Option<serde_json::Value> {
    crate::folders::status()
}

/// Open the native Windows folder picker for adding or repointing a folder.
#[tauri::command]
pub async fn folders_pick_folder(window: tauri::WebviewWindow) -> Result<Option<String>, String> {
    crate::folders::pick_folder(window).await
}

/// Check a chosen folder path for readability, duplicates, and overlaps.
#[tauri::command]
pub async fn folders_check_path(path: String) -> Option<serde_json::Value> {
    crate::folders::check_path(path).await
}

/// Apply one folder source action and return the updated snapshot.
#[tauri::command]
pub async fn folders_action(
    request: folders_source::FolderActionRequest,
) -> Option<serde_json::Value> {
    crate::folders::action(request).await
}

/// The Obsidian source's current state for the Settings window.
#[tauri::command]
pub fn obsidian_status() -> Option<serde_json::Value> {
    crate::obsidian::status()
}

/// The vaults Obsidian lists on this computer, whose folders still have
/// `.obsidian`. Off the main thread: a folder on an unreachable network drive
/// can take a while to answer.
#[tauri::command(async)]
pub fn obsidian_found_vaults() -> Vec<obsidian_source::FoundVault> {
    crate::obsidian::found()
}

#[tauri::command]
pub async fn obsidian_use_found_vault(path: String) -> Result<Option<serde_json::Value>, String> {
    crate::obsidian::use_found_vault(path).await
}

#[tauri::command]
pub async fn obsidian_choose_folder(
    window: tauri::WebviewWindow,
) -> Result<Option<serde_json::Value>, String> {
    crate::obsidian::choose_folder(window).await
}

#[tauri::command]
pub async fn obsidian_turn_off() -> Option<serde_json::Value> {
    crate::obsidian::turn_off().await
}

#[tauri::command]
pub async fn obsidian_continue_warning() -> Option<serde_json::Value> {
    crate::obsidian::continue_warning().await
}

#[tauri::command]
pub async fn obsidian_cancel_warning() -> Option<serde_json::Value> {
    crate::obsidian::cancel_warning().await
}

#[tauri::command]
pub async fn obsidian_try_again() -> Option<serde_json::Value> {
    crate::obsidian::try_again().await
}

#[tauri::command]
pub fn open_browser_store(app: tauri::AppHandle, brand: String) -> Result<bool, String> {
    #[cfg(feature = "browser-host")]
    {
        use tauri_plugin_opener::OpenerExt;
        let Some(entry) = browser_host::stores::get(&brand) else {
            return Err("unknown browser".to_string());
        };
        // Only a browser Windows says is installed is launched by path; by bare
        // name, a missing one brings up Windows' own "cannot find" dialog first.
        if let Some(exe) = platform_win::app_paths::registered_executable(entry.executable) {
            let exe = exe.to_string_lossy().into_owned();
            if app.opener().open_url(entry.url, Some(exe)).is_ok() {
                return Ok(true);
            }
        }
        if app.opener().open_url(entry.url, None::<&str>).is_ok() {
            return Ok(true);
        }
        Ok(false)
    }
    #[cfg(not(feature = "browser-host"))]
    {
        let _ = (app, brand);
        Err("unknown browser".to_string())
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct WizardStepResult {
    pub saved: bool,
    pub proof_generation: u64,
}

pub(crate) fn publish_setup(state: &crate::app::AppState) {
    let projection = if let Ok(auth) = state.setup.lock() {
        auth.projection()
    } else {
        return;
    };
    if let Ok(mut health) = state.health.lock() {
        health.setup = projection;
    }
}

fn require_setup_sequence() -> Result<(), String> {
    if observer_model::setup::SETUP_SEQUENCE_ENABLED {
        Ok(())
    } else {
        Err("setup sequence is unavailable in this build".into())
    }
}

/// The page reports the sun-arc color at the top edge. The caption follows it.
#[tauri::command]
pub fn set_caption_color(window: tauri::WebviewWindow, red: u8, green: u8, blue: u8) {
    crate::windows::paint_caption_rgb(&window, red, green, blue);
}

/// Turn the audio tile on or off in one save.
#[tauri::command]
pub fn set_audio_tile(
    state: tauri::State<'_, crate::app::AppState>,
    on: bool,
) -> Result<(), String> {
    require_setup_sequence()?;
    let (saved, mic, system_audio) = {
        let mut auth = state
            .setup
            .lock()
            .map_err(|_| "failed to acquire setup lock")?;
        let saved = auth.set_audio_tile(on);
        let projection = auth.projection();
        (saved, projection.mic, projection.system_audio)
    };
    if saved {
        let _ = state.commands.send(EngineCommand::SetSourceEnabled {
            kind: observer_model::SourceKind::Mic,
            enabled: mic,
        });
        let _ = state.commands.send(EngineCommand::SetSourceEnabled {
            kind: observer_model::SourceKind::SystemAudio,
            enabled: system_audio,
        });
    }
    publish_setup(&state);
    if !saved {
        return Err("failed to save audio".to_string());
    }
    Ok(())
}

/// Remember computer sound. The live key changes only while the tile is on.
#[tauri::command]
pub fn set_computer_sound(
    state: tauri::State<'_, crate::app::AppState>,
    wanted: bool,
) -> Result<(), String> {
    require_setup_sequence()?;
    let (saved, system_audio) = {
        let mut auth = state
            .setup
            .lock()
            .map_err(|_| "failed to acquire setup lock")?;
        let saved = auth.set_computer_sound(wanted);
        let projection = auth.projection();
        (saved, projection.system_audio)
    };
    if saved {
        let _ = state.commands.send(EngineCommand::SetSourceEnabled {
            kind: observer_model::SourceKind::SystemAudio,
            enabled: system_audio,
        });
    }
    publish_setup(&state);
    if !saved {
        return Err("failed to save computer sound".to_string());
    }
    Ok(())
}

/// Open the Windows journal setup page in the owner's browser.
#[tauri::command]
pub fn open_journal_setup(app: tauri::AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url("https://solstone.app/install#windows", None::<&str>)
        .map_err(|e| e.to_string())
}

/// Open the help page in the owner's browser. The address is fixed here.
#[tauri::command]
pub fn open_help(app: tauri::AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url(crate::support::HELP_URL, None::<&str>)
        .map_err(|e| e.to_string())
}

/// Open the support report for this PC. The address is built here, not passed in.
#[tauri::command]
pub fn open_support_report(
    app: tauri::AppHandle,
    state: tauri::State<'_, crate::app::AppState>,
) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let dump = state
        .health
        .lock()
        .map(|health| health.clone())
        .map_err(|_| "health mutex poisoned".to_string())?;
    app.opener()
        .open_url(crate::support::report_url(&dump), None::<&str>)
        .map_err(|e| e.to_string())
}

/// Enable or disable a single capture source.
#[tauri::command]
pub fn set_source_enabled(
    state: tauri::State<'_, crate::app::AppState>,
    kind: observer_model::SourceKind,
    enabled: bool,
) -> Result<(), String> {
    require_setup_sequence()?;
    {
        let mut auth = state
            .setup
            .lock()
            .map_err(|_| "failed to acquire setup lock")?;
        let running = auth.set_source(kind, enabled);
        let _ = state.commands.send(EngineCommand::SetSourceEnabled {
            kind,
            enabled: running,
        });
    }
    publish_setup(&state);
    Ok(())
}

/// Keep desktop activity on through the main pause and with screen off.
#[tauri::command]
pub fn set_desktop_activity_through_pause(
    state: tauri::State<'_, crate::app::AppState>,
    enabled: bool,
) -> Result<(), String> {
    require_setup_sequence()?;
    let persisted = {
        let mut auth = state
            .setup
            .lock()
            .map_err(|_| "failed to acquire setup lock")?;
        let persisted = auth.set_desktop_activity_through_pause(enabled);
        if !enabled || persisted {
            let _ = state
                .commands
                .send(EngineCommand::SetDesktopActivityThroughPause { enabled });
        }
        persisted
    };
    publish_setup(&state);
    if !persisted {
        return Err("failed to save setup preference".to_string());
    }
    Ok(())
}

/// Set the desktop activity window titles preference.
#[tauri::command]
pub fn set_desktop_activity_window_titles(
    state: tauri::State<'_, crate::app::AppState>,
    enabled: bool,
) -> Result<(), String> {
    require_setup_sequence()?;
    let persisted = {
        let mut auth = state
            .setup
            .lock()
            .map_err(|_| "failed to acquire setup lock")?;
        let persisted = auth.set_desktop_activity_window_titles(enabled);
        if !enabled || persisted {
            let projection = auth.projection();
            let _ = state
                .commands
                .send(EngineCommand::SetDesktopActivityPreferences {
                    window_titles: enabled,
                    page_addresses: projection.desktop_activity_page_addresses,
                });
        }
        persisted
    };
    publish_setup(&state);
    if !persisted {
        return Err("failed to save setup preference".to_string());
    }
    Ok(())
}

/// Set the desktop activity page addresses preference.
#[tauri::command]
pub fn set_desktop_activity_page_addresses(
    state: tauri::State<'_, crate::app::AppState>,
    enabled: bool,
) -> Result<(), String> {
    require_setup_sequence()?;
    let persisted = {
        let mut auth = state
            .setup
            .lock()
            .map_err(|_| "failed to acquire setup lock")?;
        let persisted = auth.set_desktop_activity_page_addresses(enabled);
        if !enabled || persisted {
            let projection = auth.projection();
            let _ = state
                .commands
                .send(EngineCommand::SetDesktopActivityPreferences {
                    window_titles: projection.desktop_activity_window_titles,
                    page_addresses: enabled,
                });
        }
        persisted
    };
    publish_setup(&state);
    if !persisted {
        return Err("failed to save setup preference".to_string());
    }
    Ok(())
}

/// Set the start-at-login preference and evaluate the login item decision.
#[tauri::command]
pub fn set_start_at_login(
    state: tauri::State<'_, crate::app::AppState>,
    enabled: bool,
) -> Result<(), String> {
    require_setup_sequence()?;
    {
        let mut auth = state
            .setup
            .lock()
            .map_err(|_| "failed to acquire setup lock")?;
        let saved = auth.set_start_at_login(enabled);
        let login_failed = if saved || !enabled {
            crate::app::apply_login_decision(enabled)
        } else {
            true
        };
        auth.set_login_apply_failed(login_failed || !saved);
    }
    publish_setup(&state);
    Ok(())
}

/// Advance or change the first-run wizard step.
#[tauri::command]
pub fn set_wizard_step(
    state: tauri::State<'_, crate::app::AppState>,
    step: observer_model::setup::WizardStep,
) -> Result<WizardStepResult, String> {
    require_setup_sequence()?;
    let saved = if let Ok(mut auth) = state.setup.lock() {
        auth.set_wizard_step(step)
    } else {
        return Err("failed to acquire setup lock".to_string());
    };
    let proof_generation = if let Ok(mut proof) = state.proof.lock() {
        if saved {
            proof.close()
        } else {
            proof.generation()
        }
    } else {
        0
    };
    if saved {
        let _ = state.commands.send(EngineCommand::ClearPreviews);
    }
    publish_setup(&state);
    Ok(WizardStepResult {
        saved,
        proof_generation,
    })
}

/// Dismiss the first-run sources notice on Settings Home.
#[tauri::command]
pub fn dismiss_notice(state: tauri::State<'_, crate::app::AppState>) -> Result<bool, String> {
    require_setup_sequence()?;
    let saved = if let Ok(mut auth) = state.setup.lock() {
        auth.dismiss_notice()
    } else {
        return Err("failed to acquire setup lock".to_string());
    };
    publish_setup(&state);
    Ok(saved)
}

/// Retry persisting unsaved source choices or setup settings.
#[tauri::command]
pub fn retry_save(state: tauri::State<'_, crate::app::AppState>) -> Result<(), String> {
    require_setup_sequence()?;
    {
        let mut auth = state
            .setup
            .lock()
            .map_err(|_| "failed to acquire setup lock")?;
        let outcome = auth.retry();
        if let Some(enabled) = auth.pending_login() {
            let login_failed = if outcome.saved || !enabled {
                crate::app::apply_login_decision(enabled)
            } else {
                true
            };
            auth.set_login_apply_failed(login_failed || !outcome.saved);
        }
        if outcome.saved {
            let projection = auth.projection();
            let _ = state
                .commands
                .send(EngineCommand::SetDesktopActivityPreferences {
                    window_titles: projection.desktop_activity_window_titles,
                    page_addresses: projection.desktop_activity_page_addresses,
                });
            let _ = state
                .commands
                .send(EngineCommand::SetDesktopActivityThroughPause {
                    enabled: projection.desktop_activity_through_pause,
                });
        }
        for kind in outcome.started {
            let _ = state.commands.send(EngineCommand::SetSourceEnabled {
                kind,
                enabled: true,
            });
        }
    }
    publish_setup(&state);
    Ok(())
}

/// Open or close the proof consumer gate for a specific source.
#[tauri::command]
pub fn set_proof_consumer(
    app: tauri::AppHandle,
    state: tauri::State<'_, crate::app::AppState>,
    source: Option<observer_model::SourceKind>,
) -> Result<u64, String> {
    if source.is_some() {
        require_setup_sequence()?;
    }
    let eligible = source.is_none() || crate::windows::settings_proof_eligible(&app);
    let generation = {
        let mut proof = state.proof.lock().map_err(|_| "proof state unavailable")?;
        match (source, eligible) {
            (Some(k), true) => proof.open(k),
            _ => proof.close(),
        }
    };
    let _ = state.commands.send(EngineCommand::ClearPreviews);
    if eligible {
        Ok(generation)
    } else {
        Err("proof window is not active".into())
    }
}

#[tauri::command]
pub fn pairing_prefill() -> String {
    if !observer_model::setup::SETUP_SEQUENCE_ENABLED {
        return String::new();
    }
    let data_root = platform_win::local_data_root();
    if let Some(link) = pl_transport_win::draft::read_draft(&data_root) {
        return link;
    }
    if let Ok(Some(progress)) = pl_transport_win::handoff::read_active_progress(&data_root) {
        return progress.pairing_link;
    }
    String::new()
}

#[tauri::command]
pub async fn connect_native_handoff(
    app: tauri::AppHandle,
    state: tauri::State<'_, crate::app::AppState>,
    handoff_id: String,
    revision: u64,
) -> Result<(), String> {
    require_setup_sequence()?;
    Box::pin(connect_native_handoff_surface(
        &app, &state, handoff_id, revision,
    ))
    .await
}

pub async fn connect_native_handoff_surface<S: crate::windows::JournalSurface>(
    surface: &S,
    state: &crate::app::AppState,
    handoff_id: String,
    revision: u64,
) -> Result<(), String> {
    let cfg = state.sync_config.clone();
    let sync = state.sync.clone();
    let journal_bridge = state.journal_bridge.clone();
    let shutdown_bridge = move || {
        let journal_bridge = journal_bridge.clone();
        async move {
            let bridge = journal_bridge
                .lock()
                .ok()
                .and_then(|mut bridge| bridge.take());
            if let Some(bridge) = bridge {
                bridge.shutdown_and_wait().await;
            }
        }
    };
    let _journal_open_guard = state.journal_open_lock.lock().await;
    let close_journal_window = {
        let surface_ref = surface;
        let export_manager = std::sync::Arc::clone(&state.export_manager);
        move || {
            export_manager.cancel_for_unpair();
            surface_ref.close_journal();
            async move {
                surface_ref.clear_notices_for_unpair().await;
            }
        }
    };
    pl_transport_win::session::connect_native_handoff(
        &handoff_id,
        revision,
        &cfg,
        sync,
        &state.uploader_slot,
        &state.credential_access,
        &state.pairing_admission,
        shutdown_bridge,
        close_journal_window,
    )
    .await
    .map_err(|error| setup_transport_error("connect", &error))
}

/// The way to a journal on this computer, when this account's local journal
/// pipe exists. Client connection verifies server owner SID before writing.
fn local_journal_door() -> Option<pl_transport_win::local_journal::LocalJournalDoor> {
    let pipe = pl_transport_win::local_journal::LocalJournalDoor::default_pipe_name()
        .ok()
        .flatten()?;
    platform_win::browser_pipe::pipe_exists(&pipe)
        .then(|| pl_transport_win::local_journal::LocalJournalDoor::at_pipe(pipe))
}

/// Look for a journal to offer, once. The settings window calls this only while it
/// shows the connect step or the journal pane; a window that isn't on screen and
/// an app holding any pairing look for nothing.
#[tauri::command]
pub async fn find_local_journal(
    window: tauri::WebviewWindow,
    state: tauri::State<'_, crate::app::AppState>,
) -> Result<Option<pl_transport_win::local_journal::FoundJournal>, String> {
    if !window.is_visible().unwrap_or(false) || window.is_minimized().unwrap_or(true) {
        return Ok(None);
    }
    if state
        .pairing_admission
        .load(std::sync::atomic::Ordering::Acquire)
    {
        return Ok(None);
    }
    let cfg = state.sync_config.clone();
    let sync = state.sync.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if !pl_transport_win::session::may_offer_found_journal(&cfg, &sync) {
            return None;
        }
        local_journal_door()?.identify()
    })
    .await
    .map_err(|error| error.to_string())
}

/// One press of connect on the journal the owner was offered.
#[tauri::command]
pub async fn connect_found_journal(
    app: tauri::AppHandle,
    state: tauri::State<'_, crate::app::AppState>,
    instance_id: String,
) -> Result<Option<&'static str>, String> {
    #[cfg(all(windows, feature = "spl2"))]
    {
        let _ = app;
        Box::pin(crate::link_setup::start(
            &state,
            crate::link_setup::Offer::Local(&instance_id),
        ))
        .await?;
        Ok(Some("held"))
    }
    #[cfg(not(all(windows, feature = "spl2")))]
    Box::pin(connect_found_journal_surface(&app, &state, instance_id))
        .await
        .map(|()| None)
}

#[cfg(not(all(windows, feature = "spl2")))]
pub async fn connect_found_journal_surface<S: crate::windows::JournalSurface>(
    surface: &S,
    state: &crate::app::AppState,
    instance_id: String,
) -> Result<(), String> {
    let cfg = state.sync_config.clone();
    let sync = state.sync.clone();
    let journal_bridge = state.journal_bridge.clone();
    let shutdown_bridge = move || {
        let journal_bridge = journal_bridge.clone();
        async move {
            let bridge = journal_bridge
                .lock()
                .ok()
                .and_then(|mut bridge| bridge.take());
            if let Some(bridge) = bridge {
                bridge.shutdown_and_wait().await;
            }
        }
    };
    let _journal_open_guard = state.journal_open_lock.lock().await;
    let close_journal_window = {
        let surface_ref = surface;
        let export_manager = std::sync::Arc::clone(&state.export_manager);
        move || {
            export_manager.cancel_for_unpair();
            surface_ref.close_journal();
            async move {
                surface_ref.clear_notices_for_unpair().await;
            }
        }
    };
    let mint = {
        let expected = instance_id.clone();
        let device_label = cfg.device_label.clone();
        move || async move {
            tauri::async_runtime::spawn_blocking(move || {
                local_journal_door()
                    .ok_or_else(|| {
                        pl_transport_win::TransportError::Pairing(
                            "no local journal to connect to".to_string(),
                        )
                    })?
                    .mint_link(&expected, &device_label)
            })
            .await
            .map_err(|error| pl_transport_win::TransportError::Pairing(error.to_string()))?
        }
    };
    let result = pl_transport_win::session::connect_found_journal(
        &instance_id,
        mint,
        &cfg,
        sync,
        &state.uploader_slot,
        &state.credential_access,
        &state.pairing_admission,
        shutdown_bridge,
        close_journal_window,
    )
    .await;
    match result {
        Ok(()) => {
            tracing::info!(target: "sync", outcome = "paired", "same-computer connect result");
            Ok(())
        }
        Err(error) => {
            let reason = pl_transport_win::transport_error_code(&error);
            tracing::warn!(target: "sync", %reason, "same-computer connect result");
            Err(reason)
        }
    }
}

#[tauri::command]
pub fn use_deferred_link(state: tauri::State<'_, crate::app::AppState>) -> Result<String, String> {
    require_setup_sequence()?;
    let data_root = platform_win::local_data_root();
    let link = pl_transport_win::draft::take_deferred(&data_root)
        .map_err(|error| {
            tracing::warn!(target: "setup", reason = ?error.kind(), "setup link write failed");
            "setup_link_use_failed".to_string()
        })?
        .ok_or_else(|| "setup_link_use_failed".to_string())?;
    crate::app::reload_setup(&state);
    Ok(link)
}

#[tauri::command]
pub fn dismiss_deferred_link(state: tauri::State<'_, crate::app::AppState>) -> Result<(), String> {
    require_setup_sequence()?;
    let data_root = platform_win::local_data_root();
    if pl_transport_win::draft::read_deferred(&data_root).is_some() {
        pl_transport_win::draft::dismiss_deferred(&data_root).map_err(|error| {
            tracing::warn!(target: "setup", reason = ?error.kind(), "setup link dismiss failed");
            "setup_link_dismiss_failed".to_string()
        })?;
    } else {
        pl_transport_win::draft::dismiss_rejected(&data_root).map_err(|error| {
            tracing::warn!(target: "setup", reason = ?error.kind(), "setup link dismiss failed");
            "setup_link_dismiss_failed".to_string()
        })?;
    }
    crate::app::reload_setup(&state);
    Ok(())
}

#[tauri::command]
pub fn retry_setup_link(state: tauri::State<'_, crate::app::AppState>) -> Result<(), String> {
    require_setup_sequence()?;
    crate::app::reload_setup(&state);
    let snapshot = state
        .setup
        .lock()
        .map_err(|_| "setup unavailable")?
        .projection();
    let reason = if snapshot.handoff_persist_failed {
        Some("handoff_persist_failed")
    } else if snapshot.mailbox_busy {
        Some("handoff_busy")
    } else if snapshot.native_handoff_rejected {
        Some("handoff_rejected")
    } else if snapshot.handoff_deferred {
        Some("handoff_deferred")
    } else {
        None
    };
    if let Some(reason) = reason {
        return Err(reason.to_string());
    }
    Ok(())
}

fn setup_transport_error(action: &str, error: &pl_transport_win::TransportError) -> String {
    tracing::warn!(target: "setup", action, reason = %pl_transport_win::transport_error_code(error), "setup action failed");
    format!("setup_{action}_failed")
}

#[tauri::command]
pub async fn finish_connecting(
    state: tauri::State<'_, crate::app::AppState>,
    binding: String,
) -> Result<(), String> {
    require_setup_sequence()?;
    let _journal_open = state.journal_open_lock.lock().await;
    pl_transport_win::session::finish_connecting(
        &binding,
        &state.sync_config,
        state.sync.clone(),
        &state.uploader_slot,
        &state.credential_access,
        &state.pairing_admission,
    )
    .await
    .map_err(|error| setup_transport_error("finish", &error))
}

pub(crate) fn setup_journal_error_token(error: &str) -> &'static str {
    if error == "setup progress could not be saved" {
        "setup_browser_completion_failed"
    } else {
        "setup_browser_failed"
    }
}

#[tauri::command]
pub async fn open_setup_journal(
    app: tauri::AppHandle,
    state: tauri::State<'_, crate::app::AppState>,
    binding: String,
) -> Result<(), String> {
    require_setup_sequence()?;
    open_setup_journal_inner(&app, &state, &binding, |title, url| {
        crate::windows::launch_webview_journal_window(&app, &state, title, url)
    })
    .await
    .map_err(|error| {
        tracing::warn!(
            target: "setup",
            reason = "setup_browser_failed",
            "setup browser action failed"
        );
        setup_journal_error_token(&error).to_string()
    })
}

/// The production first-open action and its native lifecycle tests share this
/// composition. The only injected seam is the journal window launcher.
#[cfg(test)]
pub(crate) async fn open_setup_journal_with<S, F>(
    surface: &S,
    state: &crate::app::AppState,
    expected_binding: &str,
    launch_window: F,
) -> Result<(), String>
where
    S: crate::windows::JournalSurface,
    F: FnOnce(&str) -> Result<(), String>,
{
    open_setup_journal_inner(surface, state, expected_binding, |_title, url| async move {
        launch_window(&url)
            .map(|()| crate::windows::LaunchOutcome::Opened)
            .map_err(|_| crate::windows::OpenJournalError::OpenFailed)
    })
    .await
}

async fn open_setup_journal_inner<S, L, LFut>(
    surface: &S,
    state: &crate::app::AppState,
    expected_binding: &str,
    launch_window: L,
) -> Result<(), String>
where
    S: crate::windows::JournalSurface,
    L: FnOnce(String, String) -> LFut,
    LFut: std::future::Future<
        Output = Result<crate::windows::LaunchOutcome, crate::windows::OpenJournalError>,
    >,
{
    let journal_open = state.journal_open_lock.lock().await;
    let _slot = state.uploader_slot.lock().await;
    let access = state
        .credential_access
        .lock()
        .await
        .clone()
        .ok_or_else(|| "no credential access".to_string())?;
    let client = access.client_slot().load();
    let live_binding = client.journal_identity().client_cert_sha256;
    if expected_binding.is_empty() || live_binding != expected_binding {
        return Err("setup connection changed".into());
    }
    if !client.gate_open() || access.client_slot().refusal_stop().is_some() {
        return Err("setup connection changed".into());
    }
    let pairing = state
        .sync
        .lock()
        .map_err(|_| "poisoned".to_string())?
        .pairing
        .clone();
    if pairing.phase != observer_model::PairingPhase::Paired || pairing.binding != live_binding {
        return Err("not paired".into());
    }
    let step = state
        .setup
        .lock()
        .map_err(|_| "setup unavailable".to_string())?
        .projection()
        .wizard;
    if !matches!(
        step,
        observer_model::setup::WizardStep::Connection | observer_model::setup::WizardStep::Done
    ) {
        return Err("source setup is unfinished".into());
    }
    #[cfg(all(windows, feature = "spl2"))]
    let keyed = client.keyed_status().is_some();
    #[cfg(not(all(windows, feature = "spl2")))]
    let keyed = false;
    let already_opened = if keyed {
        if !pairing.setup_browser_ready {
            return Err("setup connection changed".into());
        }
        false
    } else {
        let paired =
            PairedState::load(&state.sync_config.state_path).map_err(|error| error.to_string())?;
        if paired.retirement_intent.is_some()
            || paired
                .setup_activation
                .as_ref()
                .is_none_or(|activation| activation.binding != live_binding)
            || paired.credential.as_ref().is_none_or(|credential| {
                pl_transport_win::ack::JournalIdentity::from_credential(credential)
                    .client_cert_sha256
                    != live_binding
            })
        {
            return Err("setup connection changed".into());
        }
        paired.setup_browser_opened
    };
    if !already_opened {
        let outcome = crate::windows::open_journal_locked(
            &journal_open,
            state,
            surface,
            crate::windows::OpenIntent::Normal(None),
            Some(&live_binding),
            || crate::windows::probe_paired_social_status(state),
            launch_window,
        )
        .await
        .map_err(|error| match error {
            crate::windows::OpenJournalError::ConnectionChanged => {
                "setup connection changed".to_string()
            }
            crate::windows::OpenJournalError::Unpaired => "not paired".to_string(),
            crate::windows::OpenJournalError::OpenFailed => {
                "journal window failed to open".to_string()
            }
        })?;
        match outcome {
            crate::windows::OpenOutcome::Created => {
                tracing::info!(
                    target: "window",
                    label = "setup_journal",
                    "opening setup journal in window"
                );
            }
            crate::windows::OpenOutcome::FocusedExisting => {}
            crate::windows::OpenOutcome::OpenedSettings => {
                return Err("setup connection changed".into());
            }
        }
    }
    if keyed {
        if !client.gate_open() {
            return Err("setup connection changed".into());
        }
    } else {
        PairedState::mark_setup_browser_opened(&state.sync_config.state_path, &live_binding)
            .map_err(|error| match error {
                pl_transport_win::StorageError::Transport(
                    pl_transport_win::TransportError::Pairing(_),
                ) => "setup connection changed".to_string(),
                _ => "setup progress could not be saved".to_string(),
            })?;
    }
    finish_setup_after_browser(state)?;
    state
        .sync
        .lock()
        .map_err(|_| "poisoned".to_string())?
        .pairing
        .setup_browser_ready = false;
    // Recompute from this pairing's own data root so the finished handoff stops
    // offering itself on home.
    if let Some(data_root) = state.sync_config.state_path.parent() {
        crate::app::update_handoff_overlay(
            data_root,
            &state.sync,
            &state.setup,
            &state.pairing_admission,
        );
    }
    publish_setup(state);
    Ok(())
}

fn finish_setup_after_browser(state: &crate::app::AppState) -> Result<(), String> {
    let saved = {
        let mut setup = state
            .setup
            .lock()
            .map_err(|_| "setup unavailable".to_string())?;
        setup.projection().wizard == observer_model::setup::WizardStep::Done
            || setup.set_wizard_step(observer_model::setup::WizardStep::Done)
    };
    publish_setup(state);
    if !saved {
        return Err("setup progress could not be saved".into());
    }
    if let Ok(mut proof) = state.proof.lock() {
        proof.close();
    }
    let _ = state.commands.send(EngineCommand::ClearPreviews);
    Ok(())
}

/// Recover a crash after the durable browser-open record but before setup.json.
/// This never opens a browser or repeats the source steps.
pub(crate) fn recover_setup_browser_completion(state: &crate::app::AppState) {
    let Ok(paired) = PairedState::load(&state.sync_config.state_path) else {
        return;
    };
    let Some(credential) = paired.credential.as_ref() else {
        return;
    };
    let binding =
        pl_transport_win::ack::JournalIdentity::from_credential(credential).client_cert_sha256;
    let step = state
        .setup
        .lock()
        .ok()
        .map(|setup| setup.projection().wizard);
    if !paired.setup_browser_opened
        || paired.retirement_intent.is_some()
        || paired
            .setup_activation
            .as_ref()
            .is_none_or(|activation| activation.binding != binding)
        || *state.sync_config.confirmation.lock().unwrap() != binding
        || step != Some(observer_model::setup::WizardStep::Connection)
    {
        return;
    }
    let failed = finish_setup_after_browser(state).is_err();
    if let Ok(mut sync) = state.sync.lock() {
        sync.pairing.setup_browser_ready = failed;
    }
}

#[tauri::command]
pub fn import_status(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
) -> Result<Option<crate::import::Document>, String> {
    crate::logs::require_settings(&window)?;
    Ok(crate::import::status(&app))
}

#[tauri::command]
pub async fn import_choose_files(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
) -> Result<(), String> {
    crate::logs::require_settings(&window)?;
    let owner = window.hwnd().map_err(|_| "import_window_unavailable")?.0 as isize;
    let paths = tauri::async_runtime::spawn_blocking(move || {
        platform_win::file_picker::choose_files(owner, None, true)
    })
    .await
    .map_err(|_| "import_dialog_failed")?
    .map_err(|_| "import_dialog_failed")?;
    if let Some(paths) = paths.filter(|paths| !paths.is_empty()) {
        crate::import::add_paths(app, paths);
    }
    Ok(())
}

/// The import tile's more imports: the journal's own import page, opened in the
/// journal window.
#[tauri::command]
pub async fn import_open_journal_page(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    state: tauri::State<'_, crate::app::AppState>,
) -> Result<(), String> {
    crate::logs::require_settings(&window)?;
    crate::windows::open_journal_at_silent(&state, &app, Some(&app), Some("/app/import/"))
        .await
        .map_err(|e| e.token().to_string())
}

/// Deep-link directly to `/app/import/<id>` after strict ASCII `^[0-9]{8}_[0-9]{6}$` validation.
#[tauri::command]
pub async fn import_open_journal_item(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    state: tauri::State<'_, crate::app::AppState>,
    id: String,
) -> Result<(), String> {
    crate::logs::require_settings(&window)?;
    let Some(path) = observer_model::import_item_journal_path(&id) else {
        return Err("invalid_import_id".into());
    };
    crate::windows::open_journal_at_silent(&state, &app, Some(&app), Some(&path))
        .await
        .map_err(|e| e.token().to_string())
}

#[tauri::command]
pub fn import_send_again(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    id: String,
) -> Result<(), String> {
    crate::logs::require_settings(&window)?;
    crate::import::send_again(&app, &id).map_err(|_| "import_send_again_failed".into())
}

#[tauri::command]
pub fn import_reconcile(window: tauri::WebviewWindow) -> Result<(), String> {
    crate::logs::require_settings(&window)?;
    crate::import::trigger_reconcile();
    Ok(())
}

#[tauri::command]
pub fn import_remove(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    id: String,
) -> Result<(), String> {
    crate::logs::require_settings(&window)?;
    crate::import::remove(&app, &id).map_err(|_| "import_remove_failed".into())
}

#[tauri::command]
pub fn import_cancel(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    id: String,
) -> Result<(), String> {
    crate::logs::require_settings(&window)?;
    crate::import::cancel_upload(&app, &id).map_err(|_| "import_cancel_failed".into())
}

#[tauri::command]
pub fn import_retry(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    id: String,
) -> Result<(), String> {
    crate::logs::require_settings(&window)?;
    crate::import::retry(&app, &id).map_err(|_| "import_retry_failed".into())
}

#[tauri::command]
pub fn import_dismiss_interrupted(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
) -> Result<(), String> {
    crate::logs::require_settings(&window)?;
    crate::import::dismiss_interrupted(&app).map_err(|_| "import_dismiss_failed".into())
}

#[tauri::command]
pub async fn import_reopen_store(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
) -> Result<Option<crate::import::Document>, String> {
    crate::logs::require_settings(&window)?;
    let reopen_app = app.clone();
    let _ = tauri::async_runtime::spawn_blocking(move || crate::import::reopen_store(&reopen_app))
        .await;
    Ok(crate::import::status(&app))
}

#[tauri::command]
pub fn import_prepare_remove(
    window: tauri::WebviewWindow,
    id: String,
) -> Result<Option<crate::import::RemovePrompt>, String> {
    crate::logs::require_settings(&window)?;
    Ok(crate::import::prepare_remove(&id))
}

#[tauri::command]
pub fn import_cancel_remove(window: tauri::WebviewWindow, id: String) -> Result<(), String> {
    crate::logs::require_settings(&window)?;
    crate::import::cancel_remove(Some(&id));
    Ok(())
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum SourcesCatalogOutcome {
    Ok {
        binding: String,
        self_cid: Option<String>,
        catalog: pl_transport_win::sources_catalog::SourcesCatalog,
    },
    Unpaired,
    Refused {
        binding: String,
        self_cid: Option<String>,
    },
    Unsupported {
        binding: String,
        self_cid: Option<String>,
    },
    Offline {
        binding: String,
        self_cid: Option<String>,
    },
}

/// Report whether the Settings window is currently minimized so startup UI
/// gating stays accurate if the window was minimized before initial render.
#[tauri::command]
pub fn settings_is_minimized(window: tauri::WebviewWindow) -> Result<bool, String> {
    crate::logs::require_settings(&window)?;
    Ok(window.is_minimized().unwrap_or(false))
}

/// Fetch the read-only journal sources & importers catalog over the ordinary
/// authenticated transport, returning this PC's `self_cid` so cross-device rows
/// exclude the local machine.
#[tauri::command]
pub async fn sources_catalog(
    window: tauri::WebviewWindow,
    state: tauri::State<'_, crate::app::AppState>,
) -> Result<SourcesCatalogOutcome, String> {
    crate::logs::require_settings(&window)?;
    let Some(client) =
        pl_transport_win::access::load_current_client(&state.credential_access).await
    else {
        return Ok(SourcesCatalogOutcome::Unpaired);
    };
    let pairing = match state.sync.lock() {
        Ok(sync) => sync.pairing.clone(),
        Err(_) => return Ok(SourcesCatalogOutcome::Unpaired),
    };
    let binding = client.journal_identity().client_cert_sha256;
    if pairing.phase != observer_model::PairingPhase::Paired
        || !client.gate_open()
        || binding != pairing.binding
    {
        return Ok(SourcesCatalogOutcome::Unpaired);
    }
    let self_cid = pl_transport_win::migration::credential_cid(client.credential()).ok();
    if client.refusal_stop().is_some()
        || client.source_advert() == Some(pl_transport_win::client::SourceAdvert::Revoked)
    {
        return Ok(SourcesCatalogOutcome::Refused { binding, self_cid });
    }
    match client.sources_catalog().await {
        pl_transport_win::sources_catalog::SourcesCatalogReply::Ok(catalog) => {
            Ok(SourcesCatalogOutcome::Ok {
                binding,
                self_cid,
                catalog,
            })
        }
        pl_transport_win::sources_catalog::SourcesCatalogReply::Unsupported => {
            Ok(SourcesCatalogOutcome::Unsupported { binding, self_cid })
        }
        pl_transport_win::sources_catalog::SourcesCatalogReply::Refused => {
            Ok(SourcesCatalogOutcome::Refused { binding, self_cid })
        }
        pl_transport_win::sources_catalog::SourcesCatalogReply::Offline => {
            Ok(SourcesCatalogOutcome::Offline { binding, self_cid })
        }
    }
}

/// Open (or focus and navigate) the journal window to a strictly validated
/// canonical 1-hop `/app/sources/...` or `/app/import/...` destination.
#[tauri::command]
pub async fn open_journal_path(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    state: tauri::State<'_, crate::app::AppState>,
    path: String,
) -> Result<(), String> {
    crate::logs::require_settings(&window)?;
    if !observer_model::journal_target::is_valid_sources_or_import_path(&path) {
        return Err("invalid_journal_path".into());
    }
    crate::windows::open_journal_at_silent(&state, &app, Some(&app), Some(&path))
        .await
        .map_err(|e| e.token().to_string())
}

/// Remove one quarantined segment directory safely, recount quarantined media dirs
/// immediately into `sync` and `health`, and wake the health loop.
pub(crate) fn remove_quarantined_and_recount(
    segments_root: &std::path::Path,
    period_secs: u64,
    sync: &std::sync::Arc<std::sync::Mutex<observer_model::SyncSnapshot>>,
    health: &std::sync::Arc<std::sync::Mutex<observer_model::HealthDump>>,
    sync_wake: &std::sync::Arc<tokio::sync::Notify>,
    name: &str,
) -> Result<u64, String> {
    use pl_transport_win::sealed::{LocalSealedStore, SealedStore};
    let store = LocalSealedStore::new(segments_root, period_secs);
    store
        .remove_quarantined_segment(name)
        .map_err(|e| e.to_string())?;
    let remaining = store.quarantined_media_dirs().unwrap_or(0);
    if let Ok(mut snap) = sync.lock() {
        snap.upload.quarantined_segments = remaining;
    }
    if let Ok(mut h) = health.lock() {
        h.sync.upload.quarantined_segments = remaining;
    }
    sync_wake.notify_one();
    Ok(remaining)
}

/// List quarantined segment directories on disk for the Settings technical details pane.
#[tauri::command]
pub fn list_quarantined_segments(
    window: tauri::WebviewWindow,
    state: tauri::State<'_, crate::app::AppState>,
) -> Result<Vec<pl_transport_win::sealed::QuarantinedSegmentInfo>, String> {
    crate::logs::require_settings(&window)?;
    let store = pl_transport_win::sealed::LocalSealedStore::new(
        &state.sync_config.segments_root,
        state.sync_config.period_secs,
    );
    store.list_quarantined_segments().map_err(|e| e.to_string())
}

/// Remove one flat, non-reparse quarantined segment directory on disk from Settings
/// technical details, immediately recounting `quarantined_segments` and waking health.
#[tauri::command]
pub fn remove_quarantined_segment(
    window: tauri::WebviewWindow,
    state: tauri::State<'_, crate::app::AppState>,
    name: String,
) -> Result<u64, String> {
    crate::logs::require_settings(&window)?;
    remove_quarantined_and_recount(
        &state.sync_config.segments_root,
        state.sync_config.period_secs,
        &state.sync,
        &state.health,
        &state.sync_wake,
        &name,
    )
}

#[tauri::command]
pub async fn agent_sessions_status() -> Result<serde_json::Value, String> {
    crate::obsidian::sessions("status", String::new(), String::new()).await
}

#[tauri::command]
pub async fn agent_sessions_set(
    agent: String,
    action: String,
) -> Result<serde_json::Value, String> {
    if !matches!(action.as_str(), "on" | "once" | "off") {
        return Err("invalid_action".to_owned());
    }
    let out = crate::obsidian::sessions(&action, agent, String::new()).await?;
    crate::obsidian::wake_sessions();
    Ok(out)
}
