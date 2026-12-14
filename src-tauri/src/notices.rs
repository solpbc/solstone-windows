// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Journal notice history for one paired Windows app.
//!
//! The presentation rule is `journal_notices`. This module performs the
//! ordinary requests, the toast, and the journal-window open. It does not
//! write a view, and it does not touch a held journal target.

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use journal_notices::{
    binding_hash, classify_device_post, classify_probe, confirmed_absent, deliver, detail_http,
    detail_in_scope, device_post_body, feed_gap, finish_retire, group_digest, history_click,
    history_door, holds_without_probe, host_document, host_update, interrupts_unless_visible,
    named_door, note_open_failed, notice_foreground, parse_changes, parse_detail, parse_snapshot,
    pending_pair, pending_remove, protocol_version, registered_host, removal, resume_target,
    row_from_detail, selection_step, selection_text, visible_notice_sample, Arrival, Book,
    ChangeBody, DetailHttp, DeviceEventKind, DeviceFlushPolicy, DeviceLoadError, DevicePendingBook,
    DevicePostOutcome, DevicePostSnapshot, DoorState, Effect, FeedGap, HistoryClick, HostUpdate,
    ItemText, Lens, NoticeOp, NoticeRow, NoticeState, OpenRecord, PendingRemove, Preferences,
    Probe, ProbeHttp, RegisteredHost, Removal, Resume, RetireFinish, SelectionClock, SelectionStep,
    TapFile, DEVICE_PENDING_CAP,
};
use observer_model::{HealthDump, JournalLink, Notice, PairingPhase, Problem};
use pl_transport_win::ObserverClient;
use tauri::{Emitter, Manager};
use tokio::sync::{watch, Notify};

use crate::app::AppState;

const PENDING_FILE: &str = "notice-pending.json";
const SCOPE_FILE: &str = "notice-scope.json";
const HOLD_FILE: &str = "notice-history-hold.json";
const FEED_FILE: &str = "notice-feed.json";
const PREF_FILE: &str = "notice-alerts.json";
const HISTORY_PATH: &str = "/app/notifications/";

static TAP: Mutex<Option<OpenRecord>> = Mutex::new(None);
static NONCES: AtomicU64 = AtomicU64::new(1);
static COVERED: AtomicBool = AtomicBool::new(false);
static NAVIGATING: AtomicBool = AtomicBool::new(false);

struct Hub {
    input: watch::Sender<Input>,
    wake: Notify,
    door: Mutex<DoorView>,
    retry: AtomicBool,
    device: Mutex<DeviceRuntime>,
}

#[derive(Clone, Default, PartialEq, Eq)]
struct Input {
    binding: String,
    online: bool,
    connection: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct PendingDeviceView {
    pub event_id: String,
    pub kind: String,
    pub at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recovered_at: Option<String>,
    pub read: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct DoorView {
    pub state: String,
    pub alerts_on: bool,
    /// `allowed`, `denied`, or `unknown`. A failed query is `unknown`, not denied.
    pub os: String,
    pub pending_device: Vec<PendingDeviceView>,
    pub device_older_journal: bool,
}

impl Default for DoorView {
    fn default() -> Self {
        Self {
            state: "unpaired".to_owned(),
            alerts_on: false,
            os: "unknown".to_owned(),
            pending_device: Vec::new(),
            device_older_journal: false,
        }
    }
}

struct DeviceRuntime {
    state_path: std::path::PathBuf,
    started: Instant,
    book: Option<DevicePendingBook>,
    binding: String,
    connection: u64,
    policy: DeviceFlushPolicy,
}

impl DeviceRuntime {
    fn new(state_path: std::path::PathBuf) -> Self {
        Self {
            state_path,
            started: Instant::now(),
            book: None,
            binding: String::new(),
            connection: 0,
            policy: DeviceFlushPolicy::default(),
        }
    }

    fn now_secs(&self) -> u64 {
        self.started.elapsed().as_secs()
    }

    fn persist_current(&self) {
        let Some(book) = self.book.as_ref() else {
            return;
        };
        if self.binding.is_empty() {
            return;
        }
        let doc = if book.is_empty() {
            None
        } else {
            Some(book.to_json())
        };
        if let Err(error) =
            pl_transport_win::device_notices::store(&self.state_path, &self.binding, doc.as_deref())
        {
            tracing::warn!(
                target: "notices",
                error = %error,
                "failed to persist local device notice book"
            );
        }
    }

    fn ensure_binding(&mut self, binding: &str, connection: Option<u64>) -> bool {
        if binding.is_empty() {
            let had_state = !self.binding.is_empty() || self.book.is_some();
            self.binding.clear();
            self.book = None;
            self.connection = 0;
            self.policy.sync_connection("", 0);
            return had_state;
        }
        if self.binding != binding {
            let mut book = match pl_transport_win::device_notices::read(&self.state_path) {
                Some(raw) => match DevicePendingBook::load(&raw, binding) {
                    Ok(loaded) => loaded,
                    Err(DeviceLoadError::ForeignBinding) => {
                        tracing::warn!(
                            target: "notices",
                            "discarding foreign local device notice book"
                        );
                        DevicePendingBook::new(binding)
                    }
                    Err(DeviceLoadError::Corrupt) => {
                        tracing::warn!(
                            target: "notices",
                            "ignoring corrupt local device notice book"
                        );
                        DevicePendingBook::new(binding)
                    }
                },
                None => DevicePendingBook::new(binding),
            };
            let pruned = book.on_startup();
            self.binding = binding.to_owned();
            self.book = Some(book);
            self.connection = connection.unwrap_or(0);
            self.policy
                .sync_connection(&binding_hash(binding), self.connection);
            if pruned {
                self.persist_current();
            }
            return true;
        }
        if let Some(conn) = connection {
            if conn != self.connection {
                self.connection = conn;
                self.policy.sync_connection(&binding_hash(binding), conn);
                return true;
            }
        }
        false
    }

    fn record_notice(
        &mut self,
        binding: &str,
        notice: Notice,
        epoch_secs: u64,
        new_id: impl FnOnce() -> std::io::Result<String>,
    ) -> bool {
        if binding.is_empty() {
            return false;
        }
        self.ensure_binding(binding, None);
        let Some(book) = self.book.as_mut() else {
            return false;
        };
        let mutated = match notice {
            Notice::Problem(problem) => {
                let kind = map_problem_kind(problem);
                match new_id() {
                    Ok(event_id) => book.record_problem(event_id, kind, epoch_secs),
                    Err(error) => {
                        tracing::warn!(
                            target: "notices",
                            error = %error,
                            "failed to generate device notice event id"
                        );
                        false
                    }
                }
            }
            Notice::Recovered(problem) => {
                book.record_recovery(map_problem_kind(problem), epoch_secs)
            }
        };
        if mutated {
            self.persist_current();
        }
        mutated
    }

    fn mark_read(&mut self, binding: &str, event_id: &str) -> bool {
        if binding.is_empty() {
            return false;
        }
        self.ensure_binding(binding, None);
        let Some(book) = self.book.as_mut() else {
            return false;
        };
        if !book.mark_read(event_id) {
            return false;
        }
        self.persist_current();
        true
    }

    fn clear_retry_hold(&mut self, binding: &str) -> bool {
        if binding.is_empty() {
            self.policy.clear_hold_and_backoff();
            return false;
        }
        self.ensure_binding(binding, None);
        let was_older = self
            .policy
            .is_older_journal(&binding_hash(binding), self.connection);
        self.policy.clear_hold_and_backoff();
        was_older
            || self
                .book
                .as_ref()
                .is_some_and(DevicePendingBook::has_pending)
    }

    fn projection(&mut self, binding: &str) -> (Vec<PendingDeviceView>, bool) {
        if binding.is_empty() {
            self.ensure_binding("", None);
            return (Vec::new(), false);
        }
        self.ensure_binding(binding, None);
        let pending = self
            .book
            .as_ref()
            .map(|book| {
                book.pending_newest_first()
                    .into_iter()
                    .map(|event| PendingDeviceView {
                        event_id: event.event_id.clone(),
                        kind: event.kind.wire_kind().to_owned(),
                        at: event.at.clone(),
                        recovered_at: event.recovered_at.clone(),
                        read: event.read,
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let older = !pending.is_empty()
            && self
                .policy
                .is_older_journal(&binding_hash(binding), self.connection);
        (pending, older)
    }

    fn next_flushable(
        &mut self,
        binding: &str,
        connection: u64,
        now_secs: u64,
    ) -> Option<DevicePostSnapshot> {
        if binding.is_empty() {
            return None;
        }
        self.ensure_binding(binding, Some(connection));
        if !self
            .policy
            .can_flush(&binding_hash(binding), connection, now_secs)
        {
            return None;
        }
        self.book.as_ref()?.next_pending()
    }

    fn next_retry_delay(
        &mut self,
        binding: &str,
        connection: u64,
        now_secs: u64,
    ) -> Option<Duration> {
        if binding.is_empty() {
            return None;
        }
        self.ensure_binding(binding, Some(connection));
        if !self
            .book
            .as_ref()
            .is_some_and(DevicePendingBook::has_pending)
        {
            return None;
        }
        let bhash = binding_hash(binding);
        if self.policy.can_flush(&bhash, connection, now_secs) {
            return None;
        }
        self.policy
            .next_delay_secs(&bhash, connection, now_secs)
            .map(|secs| Duration::from_secs(secs.max(1)))
    }

    fn finish_post(
        &mut self,
        binding: &str,
        connection: u64,
        sent: &DevicePostSnapshot,
        outcome: DevicePostOutcome,
        now_secs: u64,
    ) -> bool {
        if binding.is_empty() || self.binding != binding {
            return false;
        }
        let bhash = binding_hash(binding);
        let was_older = self.policy.is_older_journal(&bhash, self.connection);
        if self.connection == connection {
            match &outcome {
                DevicePostOutcome::Accepted { .. } | DevicePostOutcome::Deleted => {
                    self.policy.record_success();
                }
                DevicePostOutcome::OlderJournal => {
                    self.policy.record_older_journal(&bhash, connection);
                }
                DevicePostOutcome::RetryLater => {
                    self.policy.record_retryable_failure(now_secs);
                }
            }
        }
        let book_changed = self
            .book
            .as_mut()
            .is_some_and(|book| book.apply_post_result(sent, outcome));
        if book_changed {
            self.persist_current();
        }
        let is_older = self.policy.is_older_journal(&bhash, self.connection);
        book_changed || was_older != is_older
    }
}

fn map_problem_kind(problem: Problem) -> DeviceEventKind {
    match problem {
        Problem::NeedsPermission(_) => DeviceEventKind::WindowsPermission,
        Problem::Stopped => DeviceEventKind::WindowsStopped,
        Problem::Offline => DeviceEventKind::WindowsOffline,
    }
}

fn current_epoch_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}

fn nonce() -> String {
    let n = NONCES.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or(0);
    let mut salt = Vec::with_capacity(24);
    salt.extend_from_slice(&n.to_le_bytes());
    salt.extend_from_slice(&std::process::id().to_le_bytes());
    salt.extend_from_slice(&nanos.to_le_bytes());
    journal_notices::intent_from(&salt)
}

fn root() -> std::path::PathBuf {
    platform_win::local_data_root()
}

fn write_json(path: &Path, value: serde_json::Value) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(
        path,
        serde_json::to_vec(&value).unwrap_or_else(|_| b"{}".to_vec()),
    )
}

pub fn store(dir: &Path, id: &str, digest: &str) -> std::io::Result<()> {
    write_json(
        &dir.join(PENDING_FILE),
        serde_json::json!({"id": id, "digest": digest}),
    )
}

pub fn remember_generation(dir: &Path, generation: &str) -> std::io::Result<()> {
    write_json(
        &dir.join(SCOPE_FILE),
        serde_json::json!({"generation": generation}),
    )
}

fn generation(dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(dir.join(SCOPE_FILE)).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    value.get("generation")?.as_str().map(str::to_owned)
}

fn binding(app: &tauri::AppHandle) -> Option<String> {
    let state = app.state::<AppState>();
    let sync = state.sync.lock().ok()?;
    if sync.pairing.phase != PairingPhase::Paired {
        return None;
    }
    Some(sync.pairing.binding.clone())
}

fn preferences(dir: &Path) -> Preferences {
    let text = std::fs::read_to_string(dir.join(PREF_FILE)).unwrap_or_default();
    Preferences::load(&text)
}

fn save_preferences(dir: &Path, prefs: &Preferences) -> std::io::Result<()> {
    if let Some(parent) = dir.join(PREF_FILE).parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(dir.join(PREF_FILE), prefs.document())
}

fn hold_history(dir: &Path) {
    let _ = write_json(&dir.join(HOLD_FILE), serde_json::json!({"hold": true}));
}

fn take_hold(dir: &Path) -> bool {
    let path = dir.join(HOLD_FILE);
    let held = std::fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .is_some_and(|value| value.get("hold").and_then(|v| v.as_bool()) == Some(true));
    if held {
        let _ = std::fs::remove_file(path);
    }
    held
}

fn pending_matches_binding(
    memory: Option<&OpenRecord>,
    stored: Option<(&str, &str)>,
    binding: &str,
    scope_generation: Option<&str>,
) -> bool {
    let digest = match resume_target(
        memory,
        stored.map(|(id, _)| id),
        stored.map(|(_, digest)| digest),
        false,
        false,
    ) {
        Resume::Open { digest, .. } => digest,
        Resume::Leave => return false,
    };
    scope_generation.is_some_and(|scope_gen| group_digest(binding, scope_gen) == digest)
}

/// True when an unopened notification tap in memory or on disk matches
/// `binding` under the saved scope generation, reusing `resume_target`'s
/// exact precedence so `open.opened == true` never falls through to an
/// undeleted disk file and foreign/stale pending files cannot suppress
/// a genuine pairing's held-link resume.
pub fn has_pending_for_binding(binding: &str) -> bool {
    let dir = root();
    let guard = TAP.lock().unwrap_or_else(|poison| poison.into_inner());
    let stored = stored_pending(&dir);
    let scope_generation = generation(&dir);
    pending_matches_binding(
        guard.as_ref(),
        stored.as_ref().map(|(id, d)| (id.as_str(), d.as_str())),
        binding,
        scope_generation.as_deref(),
    )
}

/// Store a validated notice and open it when the scope digest matches.
/// A mismatch writes nothing. A missing generation or a locked session keeps
/// the pending file and does not navigate.
pub async fn accept(app: &tauri::AppHandle, id: &str, digest: &str) {
    let fresh = nonce();
    let arrival = {
        let mut guard = TAP.lock().unwrap_or_else(|poison| poison.into_inner());
        let arrival = deliver(guard.as_ref(), id, digest, &fresh);
        if let Arrival::Navigate(record) = &arrival {
            *guard = Some(record.clone());
        }
        arrival
    };
    let Arrival::Navigate(record) = arrival else {
        return;
    };
    let dir = root();
    match (binding(app), generation(&dir)) {
        (Some(binding), Some(generation))
            if journal_notices::group_digest(&binding, &generation) == digest =>
        {
            if !store_if_current(&record.intent, id, digest) {
                clear_unopened(&record.intent);
                return;
            }
            if presentation_covered(app) {
                return;
            }
            let path = format!("/app/notifications/{id}");
            let already = view_of(app).path.as_deref() == Some(path.as_str());
            let state = app.state::<AppState>();
            NAVIGATING.store(true, Ordering::Relaxed);
            let started = notice_page_started(
                crate::windows::open_notice_page(&state, app, Some(app), &path).await,
            );
            if !started {
                NAVIGATING.store(false, Ordering::Relaxed);
                clear_unopened(&record.intent);
                show_notice_recovery();
                return;
            }
            if already {
                NAVIGATING.store(false, Ordering::Relaxed);
                publish_open_page(app, &path);
            }
        }
        (Some(_), Some(_)) => {
            let mut guard = TAP.lock().unwrap_or_else(|poison| poison.into_inner());
            if guard
                .as_ref()
                .is_some_and(|open| open.intent == record.intent)
            {
                *guard = None;
            }
        }
        _ => {
            let _ = store_if_current(&record.intent, id, digest);
        }
    }
}

/// Settings, a rejected navigation, or a late failure is not an opened notice.
fn notice_page_started(
    result: Result<crate::windows::OpenOutcome, crate::windows::OpenJournalError>,
) -> bool {
    matches!(
        result,
        Ok(crate::windows::OpenOutcome::Created) | Ok(crate::windows::OpenOutcome::FocusedExisting)
    )
}

fn show_notice_recovery() {
    let Some(aumid) = crate::notify::identity() else {
        return;
    };
    let title = observer_model::i18n::message("windows.notices.section", &[]);
    let body = observer_model::i18n::message("windows.notices.recovery", &[]);
    std::thread::spawn(move || {
        let _ = platform_win::toast::show(&aumid, &title, &body);
    });
}

fn clear_unopened(intent: &str) {
    let mut guard = TAP.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut file = TapFile {
        memory: guard.clone(),
        stored_id: None,
    };
    note_open_failed(&mut file, intent);
    *guard = file.memory;
}

pub fn start(app: tauri::AppHandle) {
    let state_path = app.state::<AppState>().sync_config.state_path.clone();
    let (input, rx) = watch::channel(Input::default());
    app.manage(Hub {
        input,
        wake: Notify::new(),
        door: Mutex::new(DoorView::default()),
        retry: AtomicBool::new(false),
        device: Mutex::new(DeviceRuntime::new(state_path)),
    });
    tauri::async_runtime::spawn(run(app, rx));
}

pub fn record_device_notice(app: &tauri::AppHandle, binding: &str, notice: Notice) {
    let Some(hub) = app.try_state::<Hub>() else {
        return;
    };
    let mutated = hub
        .device
        .lock()
        .map(|mut runtime| {
            runtime.record_notice(
                binding,
                notice,
                current_epoch_secs(),
                pl_transport_win::device_notices::new_event_id,
            )
        })
        .unwrap_or(false);
    if mutated {
        refresh_door_device_view(app, binding);
        hub.wake.notify_one();
    }
}

pub fn observe(app: &tauri::AppHandle, dump: &HealthDump, network: bool) {
    let Some(hub) = app.try_state::<Hub>() else {
        return;
    };
    let state = app.state::<AppState>();
    let Ok(access) = state.credential_access.try_lock() else {
        return;
    };
    let client = access.as_ref().map(|access| access.client_slot().load());
    let pairing = &dump.sync.pairing;
    let mut input = match client.filter(|client| {
        pairing.phase == PairingPhase::Paired
            && client.gate_open()
            && client.journal_identity().client_cert_sha256 == pairing.binding
    }) {
        Some(client) => Input {
            binding: pairing.binding.clone(),
            online: network
                && client.refusal_stop().is_none()
                && !matches!(
                    dump.sync.journal_link,
                    Some(JournalLink::Offline | JournalLink::Connecting)
                ),
            connection: 0,
        },
        None => Input::default(),
    };
    let changed = hub.input.send_if_modified(|old| {
        input.connection = old.connection.wrapping_add(u64::from(
            input.online && (!old.online || old.binding != input.binding),
        ));
        if *old == input {
            false
        } else {
            *old = input.clone();
            true
        }
    });
    if changed && !input.binding.is_empty() {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            resume_notice(&app).await;
        });
    }
}

pub fn retry_probe(app: &tauri::AppHandle) {
    if let Some(hub) = app.try_state::<Hub>() {
        hub.retry.store(true, Ordering::Relaxed);
        let bound = binding(app).unwrap_or_default();
        let cleared = hub
            .device
            .lock()
            .map(|mut runtime| runtime.clear_retry_hold(&bound))
            .unwrap_or(false);
        if cleared && !bound.is_empty() {
            refresh_door_device_view(app, &bound);
        }
        hub.wake.notify_one();
    }
}

#[tauri::command]
pub fn notices_device_mark_read(app: tauri::AppHandle, id: String) -> Result<(), String> {
    let Some(bound) = binding(&app) else {
        return Ok(());
    };
    let Some(hub) = app.try_state::<Hub>() else {
        return Ok(());
    };
    let changed = hub
        .device
        .lock()
        .map(|mut runtime| runtime.mark_read(&bound, &id))
        .unwrap_or(false);
    if changed {
        refresh_door_device_view(&app, &bound);
    }
    Ok(())
}

#[tauri::command]
pub fn notices_device_retry(app: tauri::AppHandle) -> Result<(), String> {
    let Some(bound) = binding(&app) else {
        return Ok(());
    };
    let Some(hub) = app.try_state::<Hub>() else {
        return Ok(());
    };
    let should_wake = hub
        .device
        .lock()
        .map(|mut runtime| runtime.clear_retry_hold(&bound))
        .unwrap_or(false);
    refresh_door_device_view(&app, &bound);
    if should_wake {
        hub.wake.notify_one();
    }
    Ok(())
}

pub fn release_held(app: &tauri::AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        release_held_inner(&app).await;
    });
}

async fn release_held_inner(app: &tauri::AppHandle) {
    if presentation_covered(app) {
        return;
    }
    if let Some(bound) = binding(app) {
        if notices_door(app.clone()).state == "locked" {
            publish_door(app, &bound, DoorState::Ready);
        }
    }
    if take_hold(&root()) {
        open_history(app).await;
    }
    resume_notice(app).await;
}

#[tauri::command]
pub fn notices_door(app: tauri::AppHandle) -> DoorView {
    let mut door = app
        .try_state::<Hub>()
        .and_then(|hub| hub.door.lock().ok().map(|door| door.clone()))
        .unwrap_or_default();
    door.os = crate::notify::os_alerts_token().to_owned();
    door
}

#[tauri::command]
pub fn notices_open_os_settings(app: tauri::AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url("ms-settings:notifications", None::<&str>)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn notices_alerts_set(app: tauri::AppHandle, on: bool) -> Result<(), String> {
    let Some(binding) = binding(&app) else {
        return Err("not paired".to_owned());
    };
    let dir = root();
    let mut prefs = preferences(&dir);
    prefs.set(&binding, on);
    save_preferences(&dir, &prefs).map_err(|_| "could not store the switch".to_owned())?;
    if let Some(hub) = app.try_state::<Hub>() {
        if let Ok(mut door) = hub.door.lock() {
            door.alerts_on = on;
        }
        hub.wake.notify_one();
    }
    let _ = app.emit_to("settings", "notices://changed", ());
    Ok(())
}

#[tauri::command]
pub async fn notices_history_open(app: tauri::AppHandle) -> Result<(), String> {
    let state_name = notices_door(app.clone()).state;
    let Some(state) = named_door(&state_name) else {
        return Ok(());
    };
    match history_click(state) {
        HistoryClick::Retry => {
            retry_probe(&app);
            return Ok(());
        }
        HistoryClick::None => return Ok(()),
        HistoryClick::Open => {}
    }
    if presentation_covered(&app) {
        hold_history(&root());
        return Ok(());
    }
    if state == DoorState::Locked {
        if let Some(bound) = binding(&app) {
            publish_door(&app, &bound, DoorState::Ready);
        }
    }
    let door = history_door(DoorState::Ready, false);
    if door.uses_normal_intent {
        return Ok(());
    }
    if door.open_path.is_some() {
        open_history(&app).await;
    }
    Ok(())
}

async fn open_history(app: &tauri::AppHandle) {
    let state = app.state::<AppState>();
    let _ = crate::windows::open_notice_page(&state, app, Some(app), HISTORY_PATH).await;
    let view = view_of(app);
    let pending = TAP
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .clone();
    if host_update(pending.as_ref(), view.path.as_deref()) == HostUpdate::Quiet {
        publish_host(app, None);
    }
}

fn refresh_door_device_view(app: &tauri::AppHandle, binding: &str) {
    let Some(hub) = app.try_state::<Hub>() else {
        return;
    };
    let (pending_device, device_older_journal) = hub
        .device
        .lock()
        .map(|mut runtime| runtime.projection(binding))
        .unwrap_or_default();
    let changed = hub
        .door
        .lock()
        .map(|mut door| {
            let effective_pending = if door.state == "unpaired" {
                Vec::new()
            } else {
                pending_device
            };
            let effective_older = door.state != "unpaired" && device_older_journal;
            let changed = door.pending_device != effective_pending
                || door.device_older_journal != effective_older;
            door.pending_device = effective_pending;
            door.device_older_journal = effective_older;
            changed
        })
        .unwrap_or(false);
    if changed {
        let _ = app.emit_to("settings", "notices://changed", ());
    }
}

fn publish_door(app: &tauri::AppHandle, binding: &str, state: DoorState) {
    let Some(hub) = app.try_state::<Hub>() else {
        return;
    };
    let (pending_device, device_older_journal) = if state == DoorState::Unpaired {
        (Vec::new(), false)
    } else {
        hub.device
            .lock()
            .map(|mut runtime| runtime.projection(binding))
            .unwrap_or_default()
    };
    let next = DoorView {
        state: match state {
            DoorState::Unpaired => "unpaired",
            DoorState::Offline => "offline",
            DoorState::Older => "older",
            DoorState::ApiOnly => "api_only",
            DoorState::Ready => "ready",
            DoorState::Locked => "locked",
        }
        .to_owned(),
        alerts_on: !binding.is_empty() && preferences(&root()).allows(binding),
        os: crate::notify::os_alerts_token().to_owned(),
        pending_device,
        device_older_journal,
    };
    let changed = hub
        .door
        .lock()
        .map(|mut door| {
            let changed = *door != next;
            *door = next;
            changed
        })
        .unwrap_or(false);
    if changed {
        let _ = app.emit_to("settings", "notices://changed", ());
    }
}

fn has_ready_device_work(app: &tauri::AppHandle, input: &Input) -> bool {
    let Some(hub) = app.try_state::<Hub>() else {
        return false;
    };
    hub.device
        .lock()
        .ok()
        .and_then(|mut runtime| {
            let now = runtime.now_secs();
            runtime.next_flushable(&input.binding, input.connection, now)
        })
        .is_some()
}

fn next_device_retry_delay(app: &tauri::AppHandle, input: &Input) -> Option<Duration> {
    let hub = app.try_state::<Hub>()?;
    let mut runtime = hub.device.lock().ok()?;
    let now = runtime.now_secs();
    runtime.next_retry_delay(&input.binding, input.connection, now)
}

async fn flush_device_runtime<F, Fut>(
    runtime_lock: &Mutex<DeviceRuntime>,
    binding: &str,
    connection: u64,
    still_bound: impl Fn() -> bool,
    mut send: F,
    mut on_change: impl FnMut(),
) where
    F: FnMut(Vec<u8>) -> Fut,
    Fut: std::future::Future<Output = DevicePostOutcome>,
{
    for _ in 0..(DEVICE_PENDING_CAP * 2) {
        if !still_bound() {
            return;
        }
        let snapshot = {
            let Ok(mut runtime) = runtime_lock.lock() else {
                return;
            };
            let now = runtime.now_secs();
            runtime.next_flushable(binding, connection, now)
        };
        let Some(snapshot) = snapshot else {
            return;
        };
        let body = device_post_body(&snapshot);
        let outcome = send(body).await;
        if !still_bound() {
            return;
        }
        let stop_draining = matches!(
            outcome,
            DevicePostOutcome::OlderJournal | DevicePostOutcome::RetryLater
        );
        let changed = {
            let Ok(mut runtime) = runtime_lock.lock() else {
                return;
            };
            let now = runtime.now_secs();
            runtime.finish_post(binding, connection, &snapshot, outcome, now)
        };
        if changed {
            on_change();
        }
        if stop_draining {
            return;
        }
    }
}

async fn flush_device_pending(app: &tauri::AppHandle, client: &ObserverClient, input: &Input) {
    let Some(hub) = app.try_state::<Hub>() else {
        return;
    };
    flush_device_runtime(
        &hub.device,
        &input.binding,
        input.connection,
        || !rx_binding_changed(app, input),
        |body| async move {
            match client.notices_device(&body).await {
                Ok(response) => classify_device_post(response.status, &response.body),
                Err(_) => DevicePostOutcome::RetryLater,
            }
        },
        || refresh_door_device_view(app, &input.binding),
    )
    .await;
}

async fn run(app: tauri::AppHandle, mut rx: watch::Receiver<Input>) {
    let mut stopped_for: Option<(String, DoorState)> = None;
    loop {
        let input = rx.borrow().clone();
        if input.binding.is_empty() {
            stopped_for = None;
            if let Some(hub) = app.try_state::<Hub>() {
                if let Ok(mut runtime) = hub.device.lock() {
                    runtime.ensure_binding("", None);
                }
            }
            publish_door(&app, "", DoorState::Unpaired);
            if rx.changed().await.is_err() {
                break;
            }
            continue;
        }
        if !input.online {
            if let Some(hub) = app.try_state::<Hub>() {
                if let Ok(mut runtime) = hub.device.lock() {
                    runtime.ensure_binding(&input.binding, Some(input.connection));
                }
            }
            publish_door(&app, &input.binding, DoorState::Offline);
            wait_for(&app, &mut rx, Duration::from_secs(15)).await;
            continue;
        }
        let maybe_client = if has_ready_device_work(&app, &input) {
            let client = current(&app, &input.binding).await;
            if let Some(client) = client.as_ref() {
                flush_device_pending(&app, client, &input).await;
            }
            if rx_binding_changed(&app, &input) {
                continue;
            }
            client
        } else {
            None
        };
        let retry = app
            .try_state::<Hub>()
            .is_some_and(|hub| hub.retry.swap(false, Ordering::Relaxed));
        if let Some((binding, state)) = stopped_for.clone() {
            if holds_without_probe(binding == input.binding, retry) {
                publish_door(&app, &input.binding, state);
                let wait = next_device_retry_delay(&app, &input)
                    .unwrap_or(Duration::from_secs(3600))
                    .min(Duration::from_secs(3600));
                wait_for(&app, &mut rx, wait).await;
                continue;
            }
        }
        let client = match maybe_client {
            Some(client) => client,
            None => match current(&app, &input.binding).await {
                Some(client) => client,
                None => {
                    publish_door(&app, &input.binding, DoorState::Offline);
                    wait_for(&app, &mut rx, Duration::from_secs(15)).await;
                    continue;
                }
            },
        };
        match probe(&client).await {
            Probe::Older => {
                stopped_for = Some((input.binding.clone(), DoorState::Older));
                publish_door(&app, &input.binding, DoorState::Older);
            }
            Probe::ApiOnly => {
                stopped_for = Some((input.binding.clone(), DoorState::ApiOnly));
                publish_door(&app, &input.binding, DoorState::ApiOnly);
            }
            Probe::Retry => {
                publish_door(&app, &input.binding, DoorState::Offline);
                wait_for(&app, &mut rx, Duration::from_secs(15)).await;
            }
            Probe::Ready => {
                stopped_for = None;
                match follow(&app, &client, &input).await {
                    Follow::Continue => {}
                    Follow::Partial => {
                        wait_for(&app, &mut rx, Duration::from_secs(15)).await;
                    }
                    Follow::Offline => {
                        let current = rx.borrow().clone();
                        if current.binding != input.binding || !current.online {
                            continue;
                        }
                        publish_door(&app, &input.binding, DoorState::Offline);
                        wait_for(&app, &mut rx, Duration::from_secs(15)).await;
                    }
                }
            }
        }
    }
}

async fn wait_for(app: &tauri::AppHandle, rx: &mut watch::Receiver<Input>, delay: Duration) {
    let hub = app.try_state::<Hub>();
    tokio::select! {
        changed = rx.changed() => { let _ = changed; }
        () = async {
            if let Some(hub) = &hub { hub.wake.notified().await } else { std::future::pending::<()>().await }
        } => {}
        () = tokio::time::sleep(delay) => {}
    }
}

async fn current(app: &tauri::AppHandle, binding: &str) -> Option<std::sync::Arc<ObserverClient>> {
    let state = app.state::<AppState>();
    let client = pl_transport_win::access::load_current_client(&state.credential_access).await?;
    let sync = state.sync.lock().ok()?;
    (client.gate_open()
        && client.journal_identity().client_cert_sha256 == binding
        && sync.pairing.phase == PairingPhase::Paired
        && sync.pairing.binding == binding)
        .then_some(client)
}

async fn probe(client: &ObserverClient) -> Probe {
    let list = client.notices_list(1, None).await;
    let ready = client.notices_ready().await;
    classify_probe(http_probe(list), http_probe(ready))
}

fn http_probe(
    result: Result<spl_core::http::HttpResponse, pl_transport_win::RouteError>,
) -> ProbeHttp {
    match result {
        Err(_) => ProbeHttp {
            transport_ok: false,
            protocol_version: None,
        },
        Ok(response) if response.status == 200 => {
            let version = serde_json::from_slice::<serde_json::Value>(&response.body)
                .ok()
                .as_ref()
                .and_then(protocol_version);
            ProbeHttp {
                transport_ok: true,
                protocol_version: version,
            }
        }
        Ok(response) if response.status == 404 || response.status == 501 => ProbeHttp {
            transport_ok: true,
            protocol_version: None,
        },
        Ok(_) => ProbeHttp {
            transport_ok: false,
            protocol_version: None,
        },
    }
}

enum Follow {
    Continue,
    Partial,
    Offline,
}

async fn follow(app: &tauri::AppHandle, client: &ObserverClient, input: &Input) -> Follow {
    let Some(mut book) = open_book(app, client, input).await else {
        return Follow::Offline;
    };
    let covered = presentation_covered(app);
    publish_door(
        app,
        &input.binding,
        if covered {
            DoorState::Locked
        } else {
            DoorState::Ready
        },
    );
    if !covered && take_hold(&root()) {
        open_history(app).await;
    }
    loop {
        if rx_binding_changed(app, input) {
            return Follow::Continue;
        }
        if has_ready_device_work(app, input) {
            flush_device_pending(app, client, input).await;
            if rx_binding_changed(app, input) {
                return Follow::Continue;
            }
        }
        let since = book.cursor.unwrap_or(0);
        let device_delay = next_device_retry_delay(app, input);
        let response = tokio::select! {
            response = client.notices_changes(book.generation(), since, 25) => Some(response),
            () = until_pairing_changes(app, &input.binding) => return Follow::Offline,
            () = hub_notified(app) => None,
            () = async {
                match device_delay {
                    Some(delay) => tokio::time::sleep(delay).await,
                    None => std::future::pending::<()>().await,
                }
            } => None,
        };
        let Some(response) = response else {
            redecide_outstanding(app, &mut book, &input.binding);
            save_book(&book);
            continue;
        };
        let Ok(response) = response else {
            return Follow::Offline;
        };
        if response.status != 200 {
            return Follow::Offline;
        }
        let Ok(body) = serde_json::from_slice::<serde_json::Value>(&response.body) else {
            return Follow::Offline;
        };
        let Some(changes) = parse_changes(&body) else {
            return Follow::Offline;
        };
        if rx_binding_changed(app, input) {
            return Follow::Continue;
        }
        match feed_gap(book.generation(), &changes) {
            FeedGap::Replace => {
                retire_outstanding(app, &book);
                discard_feed(app);
                book = Book::new(input.binding.clone(), changes.generation.clone());
                let _ = remember_generation(&root(), book.generation());
                if !reconcile(app, client, input, &mut book).await {
                    return Follow::Offline;
                }
                continue;
            }
            FeedGap::Reconcile => {
                book.invalidate_cursor();
                if !reconcile(app, client, input, &mut book).await {
                    return Follow::Offline;
                }
                continue;
            }
            FeedGap::Live => {}
        }
        if !apply_changes(app, client, input, &mut book, &changes).await {
            save_book(&book);
            if rx_binding_changed(app, input) {
                return Follow::Continue;
            }
            return Follow::Partial;
        }
        save_book(&book);
    }
}

/// Snapshot only a book with no stored cursor. A later pass resumes changes
/// at that cursor, so a failed show is not accepted by a fresh catch-up.
async fn open_book(app: &tauri::AppHandle, client: &ObserverClient, input: &Input) -> Option<Book> {
    let mut book = if let Some(generation) = generation(&root()) {
        let mut book = Book::new(input.binding.clone(), generation);
        restore_cache(app, &mut book);
        book
    } else {
        Book::new(input.binding.clone(), String::new())
    };
    if Book::resume_changes(book.cursor) {
        confirm_outstanding(app, client, input, &mut book).await;
        save_book(&book);
        return Some(book);
    }
    if reconcile(app, client, input, &mut book).await {
        Some(book)
    } else {
        None
    }
}

fn rx_binding_changed(app: &tauri::AppHandle, input: &Input) -> bool {
    app.try_state::<Hub>()
        .is_some_and(|hub| hub.input.borrow().binding != input.binding)
}

async fn hub_notified(app: &tauri::AppHandle) {
    match app.try_state::<Hub>() {
        Some(hub) => hub.wake.notified().await,
        None => std::future::pending().await,
    }
}

/// First page only. The changes cursor is that page's revision. Outstanding
/// ids missing from the page are read by id. A later page is not walked.
async fn reconcile(
    app: &tauri::AppHandle,
    client: &ObserverClient,
    input: &Input,
    book: &mut Book,
) -> bool {
    let Ok(response) = client.notices_list(50, None).await else {
        return false;
    };
    if response.status != 200 {
        return false;
    }
    let Ok(body) = serde_json::from_slice::<serde_json::Value>(&response.body) else {
        return false;
    };
    let Some(page) = parse_snapshot(&body) else {
        return false;
    };
    if rx_binding_changed(app, input) {
        return false;
    }
    if !book.generation().is_empty() && page.generation != book.generation() {
        retire_outstanding(app, book);
        discard_feed(app);
        *book = Book::new(input.binding.clone(), page.generation.clone());
    } else if book.generation().is_empty() {
        *book = Book::new(input.binding.clone(), page.generation.clone());
        restore_cache(app, book);
    }
    let _ = remember_generation(&root(), book.generation());
    book.pin_opening_revision(page.revision);
    let lens = catch_up_lens(&input.binding);
    for row in &page.rows {
        apply_reconcile_row(book, row, lens);
    }
    let on_page: Vec<String> = page.rows.iter().map(|row| row.id.clone()).collect();
    let pending = book.confirm_ids(&on_page);
    for id in pending {
        if rx_binding_changed(app, input) {
            return false;
        }
        confirm_one(app, client, input, book, &id, lens).await;
    }
    save_book(book);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        resume_notice(&app).await;
    });
    true
}

async fn confirm_outstanding(
    app: &tauri::AppHandle,
    client: &ObserverClient,
    input: &Input,
    book: &mut Book,
) {
    let ids: Vec<String> = book
        .outstanding()
        .into_iter()
        .map(|posted| posted.id)
        .collect();
    let lens = catch_up_lens(&input.binding);
    for id in ids {
        if rx_binding_changed(app, input) {
            return;
        }
        confirm_one(app, client, input, book, &id, lens).await;
    }
}

async fn confirm_one(
    app: &tauri::AppHandle,
    client: &ObserverClient,
    input: &Input,
    book: &mut Book,
    id: &str,
    lens: Lens,
) {
    let Ok(response) = client.notices_item(id).await else {
        return;
    };
    if rx_binding_changed(app, input) {
        return;
    }
    match detail_http(response.status) {
        DetailHttp::Absent => {
            let revision = book.per_id_revision(id).unwrap_or(0);
            apply_reconcile_row(book, &confirmed_absent(id, revision), lens);
            return;
        }
        DetailHttp::Retry => return,
        DetailHttp::Ok => {}
    }
    let Ok(body) = serde_json::from_slice::<serde_json::Value>(&response.body) else {
        return;
    };
    let Some((detail, _)) = parse_detail(&body) else {
        return;
    };
    if !detail_in_scope(&detail, book.generation(), id) {
        return;
    }
    let revision = book
        .per_id_revision(id)
        .unwrap_or(detail.collection_revision);
    apply_reconcile_row(book, &row_from_detail(&detail, revision, false), lens);
}

fn catch_up_lens(binding: &str) -> Lens {
    Lens::catch_up().gated(
        preferences(&root()).allows(binding),
        crate::notify::identity().is_some(),
    )
}

fn apply_reconcile_row(book: &mut Book, row: &NoticeRow, lens: Lens) {
    let seen = book.consider(row, lens);
    let completed = match seen.decision.effect {
        Effect::Local | Effect::Sealed => {
            tracing::warn!(target: "notices", "reconcile tried to post");
            false
        }
        Effect::Reset => false,
        Effect::Clear => remove_notice(&seen.tag, &seen.group),
        Effect::Inline | Effect::Ignore => true,
    };
    book.commit(row, seen.decision, completed);
}

fn redecide_outstanding(app: &tauri::AppHandle, book: &mut Book, binding: &str) {
    let lens = catch_up_lens(binding);
    let ids: Vec<String> = book
        .outstanding()
        .into_iter()
        .map(|posted| posted.id)
        .collect();
    for id in ids {
        let revision = book.per_id_revision(&id).unwrap_or(0);
        let row = NoticeRow {
            id,
            feed_revision: revision,
            state: NoticeState::Event,
            read: false,
            alert: false,
            op: NoticeOp::Upsert,
        };
        let seen = book.consider(&row, lens);
        if seen.decision.effect == Effect::Clear {
            let completed = remove_notice(&seen.tag, &seen.group);
            book.commit(&row, seen.decision, completed);
        }
    }
    let _ = app;
}

async fn apply_changes(
    app: &tauri::AppHandle,
    client: &ObserverClient,
    input: &Input,
    book: &mut Book,
    changes: &ChangeBody,
) -> bool {
    let mut every = true;
    for row in &changes.rows {
        if rx_binding_changed(app, input) {
            return false;
        }
        if row.op == NoticeOp::Cancel {
            if !perform(app, book, input.binding.as_str(), row, None, None) {
                every = false;
            }
            continue;
        }
        let detail = client.notices_item(&row.id).await;
        let Ok(response) = detail else {
            every = false;
            continue;
        };
        match detail_http(response.status) {
            DetailHttp::Absent => {
                if rx_binding_changed(app, input) {
                    return false;
                }
                if !perform(
                    app,
                    book,
                    input.binding.as_str(),
                    &confirmed_absent(&row.id, row.feed_revision),
                    None,
                    None,
                ) {
                    every = false;
                }
                continue;
            }
            DetailHttp::Retry => {
                every = false;
                continue;
            }
            DetailHttp::Ok => {}
        }
        let Ok(body) = serde_json::from_slice::<serde_json::Value>(&response.body) else {
            every = false;
            continue;
        };
        let Some((detail, text)) = parse_detail(&body) else {
            every = false;
            continue;
        };
        if rx_binding_changed(app, input) || !detail_in_scope(&detail, book.generation(), &row.id) {
            every = false;
            continue;
        }
        let merged = row_from_detail(&detail, row.feed_revision, row.alert);
        // A URL cannot prove the open detail. Read the getter only when this
        // arrival would alert, after the detail is in scope, and only on the
        // uncovered journal. The page can change during the detail fetch.
        let background = book.consider(&merged, presentation_lens(input.binding.as_str(), false));
        let visible = if interrupts_unless_visible(background.decision.effect) {
            let view = view_of(app);
            if journal_label(app).is_some() && !view.covered {
                sample_visible_notice(app).await
            } else {
                None
            }
        } else {
            None
        };
        if rx_binding_changed(app, input) {
            return false;
        }
        if !perform(
            app,
            book,
            input.binding.as_str(),
            &merged,
            Some(&text),
            visible.as_deref(),
        ) {
            every = false;
        }
    }
    book.advance_cursor(changes.revision, every);
    every
}

/// One sample of the page's visible detail. A miss is not evidence to suppress.
async fn sample_visible_notice(app: &tauri::AppHandle) -> Option<String> {
    let view = view_of(app);
    if view.covered || view.locked {
        return None;
    }
    let label = journal_label(app)?;
    let window = app.get_webview_window(&label)?;
    read_visible_sample(&window).await
}

#[cfg(windows)]
async fn read_visible_sample(window: &tauri::WebviewWindow) -> Option<String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    crate::windows::read_visible_notice(window, move |text| {
        let _ = tx.send(text);
    });
    match tokio::time::timeout(Duration::from_millis(1_000), rx).await {
        Ok(Ok(text)) => visible_notice_sample(text.as_deref()),
        _ => None,
    }
}

#[cfg(not(windows))]
async fn read_visible_sample(window: &tauri::WebviewWindow) -> Option<String> {
    let _ = window;
    None
}

fn presentation_lens(binding: &str, foreground: bool) -> Lens {
    let mut lens = Lens::live(foreground);
    lens.preference = preferences(&root()).allows(binding);
    lens.permission = crate::notify::presentation_allowed();
    lens
}

fn perform(
    app: &tauri::AppHandle,
    book: &mut Book,
    binding: &str,
    row: &journal_notices::NoticeRow,
    text: Option<&ItemText>,
    visible: Option<&str>,
) -> bool {
    let view = view_of(app);
    let foreground = notice_foreground(visible, &row.id, view.covered, view.locked);
    let seen = book.consider(row, presentation_lens(binding, foreground));
    let completed = match seen.decision.effect {
        Effect::Local | Effect::Sealed => match text {
            Some(text) if !text.title.is_empty() && !text.body.is_empty() => {
                post_notice(&seen.tag, &seen.group, &seen.launch, text)
            }
            _ => false,
        },
        Effect::Clear => remove_notice(&seen.tag, &seen.group),
        // A passive inline update does not open a page and does not create a tap.
        Effect::Inline => true,
        Effect::Ignore | Effect::Reset => true,
    };
    let pending = TAP
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .clone();
    let may_quiet = match seen.decision.effect {
        Effect::Inline => true,
        Effect::Local | Effect::Sealed => completed,
        Effect::Clear | Effect::Ignore | Effect::Reset => false,
    };
    if may_quiet && host_update(pending.as_ref(), view.path.as_deref()) == HostUpdate::Quiet {
        publish_host(app, None);
    }
    book.commit(row, seen.decision, completed);
    match seen.decision.effect {
        Effect::Local | Effect::Sealed | Effect::Clear => completed,
        Effect::Reset => false,
        Effect::Ignore | Effect::Inline => true,
    }
}

struct SeenView {
    path: Option<String>,
    covered: bool,
    locked: bool,
    visible: Option<bool>,
}

fn view_of(app: &tauri::AppHandle) -> SeenView {
    let locked = !platform_win::is_session_eligible();
    let label = journal_label(app);
    let hello = label
        .as_deref()
        .is_some_and(|label| crate::dashboard_lock::journal_covered(label));
    let window = label.and_then(|label| app.get_webview_window(&label));
    let Some(window) = window else {
        let covered = locked || hello;
        return SeenView {
            path: None,
            covered,
            locked,
            visible: if covered { Some(false) } else { None },
        };
    };
    let path = window.url().ok().map(|url| url.path().to_owned());
    let shown = window.is_visible().ok();
    let minimized = window.is_minimized().unwrap_or(false);
    let covered = locked || hello || minimized || shown == Some(false);
    SeenView {
        path,
        covered,
        locked,
        visible: if covered { Some(false) } else { shown },
    }
}

fn publish_host(app: &tauri::AppHandle, tap: Option<&OpenRecord>) {
    let view = view_of(app);
    let Some(label) = journal_label(app) else {
        return;
    };
    eval_host(app, &label, &host_document(view.visible, tap));
}

fn host_script(document: &str) -> String {
    format!(
        "window.__solstoneNoticeHost={document};window.dispatchEvent(new Event('solstone:notice-host'));"
    )
}

fn eval_host(app: &tauri::AppHandle, label: &str, document: &str) {
    if let Some(window) = app.get_webview_window(label) {
        let _ = window.eval(host_script(document));
    }
}

struct SelectionWatch {
    label: String,
    intent: String,
    reads: u8,
    started: Instant,
}

fn begin_selection(app: &tauri::AppHandle, label: &str, intent: &str) {
    read_selection(
        app,
        SelectionWatch {
            label: label.to_owned(),
            intent: intent.to_owned(),
            reads: 0,
            started: Instant::now(),
        },
    );
}

fn publish_open_page(app: &tauri::AppHandle, path: &str) {
    let Some(label) = journal_label(app) else {
        return;
    };
    let eval_label = label.clone();
    apply_registered_host(app, &label, Some(path), |document| {
        eval_host(app, &eval_label, document);
    });
}

fn apply_registered_host(
    app: &tauri::AppHandle,
    label: &str,
    path: Option<&str>,
    eval: impl FnOnce(&str),
) {
    let current = journal_label(app);
    let pending = TAP
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .clone();
    let visible = view_of(app).visible.or(Some(false));
    match registered_host(current.as_deref(), label, visible, pending.as_ref(), path) {
        RegisteredHost::Hold => {}
        RegisteredHost::Quiet { document } => {
            eval(&document);
            NAVIGATING.store(false, Ordering::Relaxed);
        }
        RegisteredHost::Selection { document, intent } => {
            eval(&document);
            NAVIGATING.store(false, Ordering::Relaxed);
            if visible == Some(true) {
                begin_selection(app, label, &intent);
            }
        }
    }
}

fn post_notice(tag: &str, group: &str, launch: &str, text: &ItemText) -> bool {
    let Some(aumid) = crate::notify::identity() else {
        return false;
    };
    platform_win::toast::show_journal(&aumid, &text.title, &text.body, tag, group, launch).is_ok()
}

fn remove_notice(tag: &str, group: &str) -> bool {
    let identity = crate::notify::identity();
    let removed = identity
        .as_deref()
        .is_some_and(|aumid| platform_win::toast::remove_journal(aumid, tag, group).is_ok());
    removal(identity.is_some(), removed) == Removal::Done
}

fn session_covered() -> bool {
    !platform_win::is_session_eligible()
}

fn discard_feed(app: &tauri::AppHandle) {
    let path = root().join(FEED_FILE);
    if let Ok(text) = std::fs::read_to_string(&path) {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
            retire_cached(app, &value);
        }
    }
    let _ = std::fs::remove_file(path);
}

fn save_book(book: &Book) {
    let Ok(mut value) = serde_json::from_str::<serde_json::Value>(&book.to_cache()) else {
        return;
    };
    if let serde_json::Value::Object(map) = &mut value {
        map.insert("group".to_owned(), serde_json::Value::String(book.group()));
    }
    let _ = write_json(&root().join(FEED_FILE), value);
}

fn restore_cache(app: &tauri::AppHandle, book: &mut Book) {
    let Ok(text) = std::fs::read_to_string(root().join(FEED_FILE)) else {
        return;
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
        return;
    };
    let same = value.get("group").and_then(|group| group.as_str()) == Some(book.group().as_str());
    if !same {
        retire_cached(app, &value);
        return;
    }
    book.load_cache(&text);
}

fn retire_cached(app: &tauri::AppHandle, value: &serde_json::Value) {
    let Some(group) = value.get("group").and_then(|group| group.as_str()) else {
        return;
    };
    let Some(ids) = value.get("ids").and_then(|ids| ids.as_object()) else {
        return;
    };
    for (id, rec) in ids {
        if rec.get("outstanding").and_then(|flag| flag.as_bool()) == Some(true) {
            let _ = remove_notice(&journal_notices::tag_for(id), group);
        }
    }
    let _ = app;
}

fn retire_outstanding(app: &tauri::AppHandle, book: &Book) {
    for posted in book.outstanding() {
        let _ = remove_notice(&posted.tag, &posted.group);
    }
    let _ = app;
}

fn journal_label(app: &tauri::AppHandle) -> Option<String> {
    app.state::<AppState>()
        .journal_window
        .lock()
        .ok()
        .and_then(|labels| labels.current().map(str::to_owned))
}

fn presentation_covered(app: &tauri::AppHandle) -> bool {
    session_covered()
        || journal_label(app).is_some_and(|label| crate::dashboard_lock::journal_covered(&label))
}

fn stored_pending(dir: &Path) -> Option<(String, String)> {
    let text = std::fs::read_to_string(dir.join(PENDING_FILE)).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    pending_pair(value.get("id")?.as_str()?, value.get("digest")?.as_str()?)
}

/// Delete the pending file. `NotFound` is success. Any other error leaves it.
fn remove_pending_file(dir: &Path) -> bool {
    match std::fs::remove_file(dir.join(PENDING_FILE)) {
        Ok(()) => true,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => true,
        Err(_) => false,
    }
}

/// Write the pending file only while this intent is still the in-memory tap.
fn store_if_current(intent: &str, id: &str, digest: &str) -> bool {
    let guard = TAP.lock().unwrap_or_else(|poison| poison.into_inner());
    if guard.as_ref().is_some_and(|open| open.intent == intent) {
        store(&root(), id, digest).is_ok()
    } else {
        false
    }
}

fn url_path(url: &str) -> Option<String> {
    let rest = url.split_once("://")?.1;
    let path = rest.find('/').map(|index| &rest[index..]).unwrap_or("/");
    Some(path.split(['?', '#']).next().unwrap_or(path).to_owned())
}

async fn until_pairing_changes(app: &tauri::AppHandle, binding: &str) {
    let Some(mut rx) = app.try_state::<Hub>().map(|hub| hub.input.subscribe()) else {
        return;
    };
    loop {
        {
            let input = rx.borrow();
            if input.binding != binding || !input.online {
                return;
            }
        }
        if rx.changed().await.is_err() {
            return;
        }
    }
}

async fn resume_notice(app: &tauri::AppHandle) {
    let dir = root();
    let pending = TAP
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .clone();
    let stored = stored_pending(&dir);
    let (id, digest) = match resume_target(
        pending.as_ref(),
        stored.as_ref().map(|(id, _)| id.as_str()),
        stored.as_ref().map(|(_, digest)| digest.as_str()),
        NAVIGATING.load(Ordering::Relaxed),
        presentation_covered(app),
    ) {
        Resume::Leave => return,
        Resume::Open { id, digest } => (id, digest),
    };
    let (Some(bound), Some(generation)) = (binding(app), generation(&dir)) else {
        return;
    };
    if journal_notices::group_digest(&bound, &generation) != digest {
        let mut guard = TAP.lock().unwrap_or_else(|poison| poison.into_inner());
        let file_matches = stored_pending(&dir)
            .as_ref()
            .is_some_and(|(_, stored)| stored == &digest);
        if file_matches && remove_pending_file(&dir) {
            if guard.as_ref().is_some_and(|open| open.digest == digest) {
                *guard = None;
            }
        } else if !file_matches && guard.as_ref().is_some_and(|open| open.digest == digest) {
            *guard = None;
        }
        return;
    }
    if pending.is_none() {
        let record = OpenRecord {
            id: id.clone(),
            digest: digest.clone(),
            intent: nonce(),
            opened: false,
        };
        *TAP.lock().unwrap_or_else(|poison| poison.into_inner()) = Some(record);
    }
    let path = format!("/app/notifications/{id}");
    let already = view_of(app).path.as_deref() == Some(path.as_str());
    let state = app.state::<AppState>();
    NAVIGATING.store(true, Ordering::Relaxed);
    let started =
        notice_page_started(crate::windows::open_notice_page(&state, app, Some(app), &path).await);
    if !started {
        NAVIGATING.store(false, Ordering::Relaxed);
        let intent = TAP
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .as_ref()
            .map(|open| open.intent.clone());
        if let Some(intent) = intent {
            clear_unopened(&intent);
        }
        show_notice_recovery();
        return;
    }
    if already {
        NAVIGATING.store(false, Ordering::Relaxed);
        publish_open_page(app, &path);
    }
}

pub fn on_document_finished(app: &tauri::AppHandle, label: &str, url: &str) {
    let path = url_path(url);
    apply_registered_host(app, label, path.as_deref(), |document| {
        eval_host(app, label, document);
    });
}

/// Publish onto the window that just became the registered journal.
pub fn publish_registered_window(app: &tauri::AppHandle, window: &tauri::WebviewWindow) {
    let path = window.url().ok().map(|url| url.path().to_owned());
    let label = window.label().to_owned();
    apply_registered_host(app, &label, path.as_deref(), |document| {
        let _ = window.eval(host_script(document));
    });
}

pub fn note_cover(app: &tauri::AppHandle, covered: bool) {
    if COVERED.swap(covered, Ordering::Relaxed) == covered {
        return;
    }
    let pending = TAP
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .clone()
        .filter(|open| !open.opened);
    publish_host(app, pending.as_ref());
    if covered {
        if let Some(bound) = binding(app) {
            if notices_door(app.clone()).state == "ready" {
                publish_door(app, &bound, DoorState::Locked);
            }
        }
        return;
    }
    release_held(app);
}

fn on_selection(app: &tauri::AppHandle, raw: Option<String>, watch: SelectionWatch) {
    let text = selection_text(raw.as_deref());
    let memory = TAP
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .clone();
    let stored_id = stored_pending(&root()).map(|(id, _)| id);
    let same_tap = memory
        .as_ref()
        .is_some_and(|open| open.intent == watch.intent && !open.opened);
    let same_window = journal_label(app).as_deref() == Some(watch.label.as_str());
    let elapsed_ms = u64::try_from(watch.started.elapsed().as_millis()).unwrap_or(u64::MAX);
    let file = TapFile { memory, stored_id };
    match selection_step(
        &file,
        view_of(app).visible,
        text.as_deref(),
        SelectionClock {
            reads_already: watch.reads,
            elapsed_ms,
            same_window,
            same_tap,
        },
    ) {
        SelectionStep::Again { after_ms } => {
            let app = app.clone();
            let next = SelectionWatch {
                label: watch.label,
                intent: watch.intent,
                reads: watch.reads.saturating_add(1),
                started: watch.started,
            };
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_millis(after_ms)).await;
                read_selection(&app, next);
            });
        }
        SelectionStep::Retire { .. } => {
            if let Some(body) = text {
                retire_matched(app, &body);
            }
        }
        SelectionStep::Pending | SelectionStep::Ignore => {}
    }
}

fn retire_matched(app: &tauri::AppHandle, body: &str) {
    let dir = root();
    let cleared = {
        let mut guard = TAP.lock().unwrap_or_else(|poison| poison.into_inner());
        let mut file = TapFile {
            memory: guard.clone(),
            stored_id: stored_pending(&dir).map(|(id, _)| id),
        };
        let removed = match pending_remove(&file, body) {
            PendingRemove::ThisFile => remove_pending_file(&dir),
            PendingRemove::LeaveFile | PendingRemove::None => false,
        };
        let finish = finish_retire(&mut file, body, removed);
        *guard = file.memory;
        finish == RetireFinish::Retired
    };
    if cleared {
        let current = TAP
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone();
        publish_host(app, current.as_ref().filter(|open| !open.opened));
    }
}

fn read_selection(app: &tauri::AppHandle, watch: SelectionWatch) {
    if journal_label(app).as_deref() != Some(watch.label.as_str()) {
        return;
    }
    let same_tap = TAP
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .as_ref()
        .is_some_and(|open| open.intent == watch.intent && !open.opened);
    if !same_tap || view_of(app).visible != Some(true) {
        return;
    }
    let Some(window) = app.get_webview_window(&watch.label) else {
        return;
    };
    let app = app.clone();
    #[cfg(windows)]
    crate::windows::read_notice_selection(&window, move |text| {
        on_selection(&app, text, watch);
    });
    #[cfg(not(windows))]
    {
        let _ = (window, app, watch);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_matches_binding_respects_opened_memory_and_scope_digest() {
        let binding = "binding-current";
        let scope_gen = "gen-1";
        let matching = group_digest(binding, scope_gen);
        let foreign = group_digest("binding-other", scope_gen);
        let id = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

        assert!(
            pending_matches_binding(None, Some((id, &matching)), binding, Some(scope_gen)),
            "stored pending tap for current binding suppresses held-link resume"
        );
        assert!(
            !pending_matches_binding(None, Some((id, &foreign)), binding, Some(scope_gen)),
            "stale/foreign pending file on disk must not block genuine pairing resume"
        );
        assert!(
            !pending_matches_binding(None, Some((id, &matching)), binding, None),
            "missing scope generation cannot match a binding"
        );
        let opened = OpenRecord {
            id: id.to_owned(),
            digest: matching.clone(),
            intent: "intent-1".to_owned(),
            opened: true,
        };
        assert!(
            !pending_matches_binding(
                Some(&opened),
                Some((id, &matching)),
                binding,
                Some(scope_gen)
            ),
            "already-opened in-memory tap must not fall through to leftover disk file"
        );
        let unopened = OpenRecord {
            id: id.to_owned(),
            digest: matching.clone(),
            intent: "intent-2".to_owned(),
            opened: false,
        };
        assert!(
            pending_matches_binding(Some(&unopened), None, binding, Some(scope_gen)),
            "unopened in-memory tap matching current binding suppresses held-link resume"
        );
    }

    fn save_test_pairing(state_path: &Path, cert_pem: &str) -> String {
        let cred = pl_transport_win::Credential {
            client_key_pem: "TEST-KEY".to_owned(),
            client_cert_pem: cert_pem.to_owned(),
            ca_chain_pem: vec!["TEST-CA".to_owned()],
            ca_fp_prefix: vec![7; 16],
            instance_id: "inst-test".to_owned(),
            home_label: "pc".to_owned(),
            endpoints: Vec::new(),
            relay_origin: None,
            device_token: None,
            device_token_expires_at: None,
        };
        let binding =
            pl_transport_win::ack::JournalIdentity::from_credential(&cred).client_cert_sha256;
        pl_transport_win::PairedState {
            credential: Some(cred),
            ..Default::default()
        }
        .save(state_path)
        .unwrap();
        binding
    }

    #[tokio::test]
    async fn device_runtime_persists_offline_restarts_retries_same_id_and_coalesces_recoveries() {
        let dir = tempfile::tempdir().unwrap();
        let state_path = dir.path().join("pairing.json");
        let binding = save_test_pairing(&state_path, "CERT-A");

        // Record an offline problem and mark it read explicitly in local Settings before restart.
        let mut rt1 = DeviceRuntime::new(state_path.clone());
        assert!(rt1.record_notice(
            &binding,
            Notice::Problem(Problem::Offline),
            1_700_000_000,
            || Ok("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_owned()),
        ));
        assert!(rt1.mark_read(&binding, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"));
        assert!(!rt1.mark_read(&binding, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"));

        // Simulated process restart loads the unsynced offline occurrence from disk.
        let rt2 = Mutex::new(DeviceRuntime::new(state_path.clone()));
        {
            let mut guard = rt2.lock().unwrap();
            let (pending, older) = guard.projection(&binding);
            assert!(!older);
            assert_eq!(pending.len(), 1);
            assert_eq!(pending[0].event_id, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
            assert!(pending[0].read);
        }

        // First flush attempt loses the response -> retained unchanged with same event_id & at.
        let mut sent_bodies: Vec<serde_json::Value> = Vec::new();
        flush_device_runtime(
            &rt2,
            &binding,
            1,
            || true,
            |body| {
                sent_bodies.push(serde_json::from_slice(&body).unwrap());
                async { DevicePostOutcome::RetryLater }
            },
            || {},
        )
        .await;
        assert_eq!(sent_bodies.len(), 1);
        assert_eq!(
            sent_bodies[0]["event_id"],
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
        );
        assert_eq!(sent_bodies[0]["read"], true);
        assert!(sent_bodies[0].get("recovered_at").is_none());

        // Reconnect (`connection = 2`) clears backoff and delivers the exact same event_id & at.
        let mut second_bodies: Vec<serde_json::Value> = Vec::new();
        flush_device_runtime(
            &rt2,
            &binding,
            2,
            || true,
            |body| {
                second_bodies.push(serde_json::from_slice(&body).unwrap());
                async {
                    DevicePostOutcome::Accepted {
                        id: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_owned(),
                    }
                }
            },
            || {},
        )
        .await;
        assert_eq!(second_bodies, sent_bodies);
        assert!(rt2.lock().unwrap().projection(&binding).0.is_empty());
        assert!(pl_transport_win::device_notices::read(&state_path).is_none());

        // Recovery before first sync coalesces into ONE combined POST.
        assert!(rt2.lock().unwrap().record_notice(
            &binding,
            Notice::Problem(Problem::Stopped),
            1_700_000_500,
            || Ok("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".to_owned()),
        ));
        assert!(rt2.lock().unwrap().record_notice(
            &binding,
            Notice::Recovered(Problem::Stopped),
            1_700_000_700,
            || unreachable!("recovery never allocates a new id"),
        ));
        let mut combined: Vec<serde_json::Value> = Vec::new();
        flush_device_runtime(
            &rt2,
            &binding,
            2,
            || true,
            |body| {
                combined.push(serde_json::from_slice(&body).unwrap());
                async {
                    DevicePostOutcome::Accepted {
                        id: "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".to_owned(),
                    }
                }
            },
            || {},
        )
        .await;
        assert_eq!(combined.len(), 1);
        assert_eq!(combined[0]["event_id"], "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb");
        assert_eq!(combined[0]["kind"], "windows_stopped");
        assert!(combined[0].get("recovered_at").is_some());

        // Recovery after sync reuses the exact event_id and original `at`.
        assert!(rt2.lock().unwrap().record_notice(
            &binding,
            Notice::Problem(Problem::NeedsPermission(observer_model::SourceKind::Mic)),
            1_700_001_000,
            || Ok("cccccccccccccccccccccccccccccccc".to_owned()),
        ));
        let mut synced_first: Vec<serde_json::Value> = Vec::new();
        flush_device_runtime(
            &rt2,
            &binding,
            2,
            || true,
            |body| {
                synced_first.push(serde_json::from_slice(&body).unwrap());
                async {
                    DevicePostOutcome::Accepted {
                        id: "cccccccccccccccccccccccccccccccc".to_owned(),
                    }
                }
            },
            || {},
        )
        .await;
        assert_eq!(synced_first.len(), 1);
        assert!(synced_first[0].get("recovered_at").is_none());
        assert!(rt2.lock().unwrap().record_notice(
            &binding,
            Notice::Recovered(Problem::NeedsPermission(observer_model::SourceKind::Mic)),
            1_700_001_060,
            || unreachable!(),
        ));
        let mut synced_recovery: Vec<serde_json::Value> = Vec::new();
        flush_device_runtime(
            &rt2,
            &binding,
            2,
            || true,
            |body| {
                synced_recovery.push(serde_json::from_slice(&body).unwrap());
                async {
                    DevicePostOutcome::Accepted {
                        id: "cccccccccccccccccccccccccccccccc".to_owned(),
                    }
                }
            },
            || {},
        )
        .await;
        assert_eq!(synced_recovery.len(), 1);
        assert_eq!(synced_recovery[0]["event_id"], synced_first[0]["event_id"]);
        assert_eq!(synced_recovery[0]["at"], synced_first[0]["at"]);
        assert!(synced_recovery[0].get("recovered_at").is_some());
    }

    #[tokio::test]
    async fn device_runtime_handles_404_405_older_journal_and_refuses_cross_pairing_flush() {
        let dir = tempfile::tempdir().unwrap();
        let state_path = dir.path().join("pairing.json");
        let binding_a = save_test_pairing(&state_path, "CERT-A");

        let rt = Mutex::new(DeviceRuntime::new(state_path.clone()));
        assert!(rt.lock().unwrap().record_notice(
            &binding_a,
            Notice::Problem(Problem::Offline),
            1_700_000_000,
            || Ok("dddddddddddddddddddddddddddddddd".to_owned()),
        ));

        for status in [404u16, 405u16] {
            rt.lock().unwrap().clear_retry_hold(&binding_a);
            let mut attempts = 0usize;
            flush_device_runtime(
                &rt,
                &binding_a,
                1,
                || true,
                |_| {
                    attempts += 1;
                    async move { classify_device_post(status, b"") }
                },
                || {},
            )
            .await;
            assert_eq!(attempts, 1);
            let (pending, older) = rt.lock().unwrap().projection(&binding_a);
            assert_eq!(pending.len(), 1);
            assert!(
                older,
                "HTTP {status} must hold flush and mark older journal"
            );
            // Same connection does not re-attempt while held.
            let mut second_attempts = 0usize;
            flush_device_runtime(
                &rt,
                &binding_a,
                1,
                || true,
                |_| {
                    second_attempts += 1;
                    async { DevicePostOutcome::RetryLater }
                },
                || {},
            )
            .await;
            assert_eq!(second_attempts, 0);
        }

        // Re-pair to binding B discards pairing A's pending file and refuses cross-pairing flush.
        let binding_b = save_test_pairing(&state_path, "CERT-B");
        assert!(pl_transport_win::device_notices::read(&state_path).is_none());
        let (pending_b, older_b) = rt.lock().unwrap().projection(&binding_b);
        assert!(pending_b.is_empty());
        assert!(!older_b);

        // Even if an in-flight POST for binding A finishes after switching to B, B is untouched.
        let snap = DevicePostSnapshot {
            event_id: "dddddddddddddddddddddddddddddddd".to_owned(),
            kind: DeviceEventKind::WindowsOffline,
            at: "2023-11-14T22:13:20Z".to_owned(),
            read: false,
            recovered_at: None,
        };
        assert!(!rt.lock().unwrap().finish_post(
            &binding_a,
            1,
            &snap,
            DevicePostOutcome::OlderJournal,
            10,
        ));
        assert!(!rt.lock().unwrap().projection(&binding_b).1);
    }
}
