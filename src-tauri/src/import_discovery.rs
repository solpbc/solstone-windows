// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use observer_model::PairingPhase;
use pl_transport_win::{sources_catalog::SourcesCatalogReply, ObserverClient};
use serde_json::{json, Value};
use solstone_import_archive::{
    discovery::{self, Discovery, Effect},
    photos::{
        transport::{self, Error},
        Controller, OwnedGrant, Peer,
    },
};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock},
    time::Duration,
};
use tauri::{AppHandle, Manager, WebviewWindow};

struct Session {
    app: AppHandle,
    client: Arc<ObserverClient>,
    slot: pl_transport_win::ClientSlot,
    binding: String,
    mark: Value,
}
impl Session {
    fn valid(&self) -> bool {
        let state = self.app.state::<crate::app::AppState>();
        let current = state.sync.lock().is_ok_and(|s| {
            s.pairing.phase == PairingPhase::Paired
                && s.pairing.binding == self.binding
                && s.pairing.mark.is_some()
        });
        current
            && !self.slot.is_retired()
            && Arc::ptr_eq(&self.client, &self.slot.load())
            && self.client.gate_open()
            && self.client.refusal_stop().is_none()
            && self.client.source_advert() != Some(pl_transport_win::client::SourceAdvert::Revoked)
    }
    async fn get(app: &AppHandle) -> Option<Arc<Self>> {
        let slot = app
            .state::<crate::app::AppState>()
            .credential_access
            .lock()
            .await
            .as_ref()?
            .client_slot();
        let client = slot.load();
        let p = app
            .state::<crate::app::AppState>()
            .sync
            .lock()
            .ok()?
            .pairing
            .clone();
        if p.binding.is_empty() || p.binding != client.journal_identity().client_cert_sha256 {
            return None;
        }
        let spec = p.mark?;
        let mark = json!({"words":spec.words.join(" · "),"chips":[{"hex":spec.icon1.color.hex,"rotated":spec.icon1.rot!=0},{"hex":spec.icon2.color.hex,"rotated":spec.icon2.rot!=0}]});
        let value = Arc::new(Self {
            app: app.clone(),
            client,
            slot,
            binding: p.binding,
            mark,
        });
        value.valid().then_some(value)
    }
}
impl Peer for Session {
    fn current(&self) -> bool {
        self.valid()
    }
    fn capability(&self) -> Result<Value, Error> {
        if !self.valid() {
            return Err(Error::Unavailable);
        }
        match tauri::async_runtime::block_on(self.client.sources_catalog()) {
            SourcesCatalogReply::Ok(c) if self.valid() => {
                c.takeout_photos.map(|v| *v).ok_or(Error::Unsupported)
            }
            _ => Err(Error::Unavailable),
        }
    }
    fn post(&self, body: &Value) -> Result<Value, Error> {
        if !self.valid() {
            return Err(Error::Unavailable);
        }
        let (status, bytes) = tauri::async_runtime::block_on(self.client.takeout_photos_post(body))
            .map_err(|_| Error::Unavailable)?;
        if !self.valid() {
            return Err(Error::Unavailable);
        }
        transport::response(status, &bytes)
    }
    fn changed(&self) {
        notify_changes();
    }
}

struct Photos {
    session: Arc<Session>,
    controller: Option<Arc<Controller>>,
    availability: &'static str,
}
static PHOTOS: Mutex<Option<Photos>> = Mutex::new(None);
static ENGINE: OnceLock<Discovery> = OnceLock::new();
static CHANGES: OnceLock<tokio::sync::watch::Sender<u64>> = OnceLock::new();
static WAKE: OnceLock<tokio::sync::Notify> = OnceLock::new();
static OBSERVED_PAIRING: Mutex<PairingObservationState> =
    Mutex::new(PairingObservationState::new());

fn changes_tx() -> &'static tokio::sync::watch::Sender<u64> {
    CHANGES.get_or_init(|| tokio::sync::watch::channel(0u64).0)
}

fn notify_changes() {
    changes_tx().send_modify(|n| *n = n.wrapping_add(1));
}

pub fn on_changes() -> tokio::sync::watch::Receiver<u64> {
    changes_tx().subscribe()
}

fn wake() -> &'static tokio::sync::Notify {
    WAKE.get_or_init(tokio::sync::Notify::new)
}

#[derive(Debug, Default)]
struct PairingObservationState {
    last: Option<(PairingPhase, String, bool)>,
}

impl PairingObservationState {
    const fn new() -> Self {
        Self { last: None }
    }

    /// Record a pairing snapshot and return `true` iff `(phase, binding, has_mark)`
    /// changed since the previous observation.
    fn record(&mut self, pairing: &observer_model::PairingState) -> bool {
        let next = (
            pairing.phase,
            pairing.binding.clone(),
            pairing.mark.is_some(),
        );
        if self.last.as_ref() == Some(&next) {
            return false;
        }
        self.last = Some(next);
        true
    }
}

/// Observe pairing transitions from the app health loop (before screenshot-frame
/// overrides) and wake `import_discovery`'s private `Notify` only when the
/// pairing tuple actually changes.
pub fn observe(pairing: &observer_model::PairingState) {
    let changed = OBSERVED_PAIRING
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .record(pairing);
    if changed {
        wake().notify_one();
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
struct StartStepOutcome {
    retired_binding: Option<String>,
    state_changed: bool,
    run_tick: bool,
}

/// Pure pairing/unlock reconciliation step for `import_discovery::start()`.
/// Handles unpairing, binding changes, and unsubscribed lock -> unlock recovery
/// when `last == pairing.binding` and `!discovery.subscribed()`.
fn apply_start_pairing_step(
    discovery: &Discovery,
    last: &mut String,
    pairing: &observer_model::PairingState,
    session: Option<(&str, &str)>,
    session_active: bool,
) -> StartStepOutcome {
    if pairing.phase != PairingPhase::Paired || pairing.mark.is_none() {
        if !last.is_empty() {
            discovery.update("", "", None, true);
            let retired = std::mem::take(last);
            return StartStepOutcome {
                retired_binding: Some(retired),
                state_changed: true,
                run_tick: false,
            };
        }
        return StartStepOutcome::default();
    }

    let Some((binding, words)) = session else {
        return StartStepOutcome::default();
    };

    let mut retired_binding = None;
    let binding_changed = last.as_str() != binding;
    if binding_changed {
        if !last.is_empty() {
            retired_binding = Some(std::mem::take(last));
        }
        *last = binding.to_string();
    }

    let before = discovery.state_for(last);
    discovery.update(last, words, None, !session_active);
    let after = discovery.state_for(last);
    let state_changed = binding_changed || before != after;
    let run_tick = discovery.subscribed() && session_active;

    StartStepOutcome {
        retired_binding,
        state_changed,
        run_tick,
    }
}

fn apply_discovery_suspend(discovery: &Discovery) {
    discovery.suspend();
    notify_changes();
}

fn apply_discovery_offline(discovery: &Discovery, binding: &str) {
    let _ = discovery.action(binding, "offline", "");
    notify_changes();
}

fn apply_discovery_action(
    discovery: &Discovery,
    binding: &str,
    op: &str,
    id: &str,
) -> Result<Effect, ()> {
    let before = discovery.state_for(binding);
    let result = discovery.action(binding, op, id).map_err(|_| ());
    if discovery.state_for(binding) != before {
        notify_changes();
    }
    result
}

fn apply_discovery_finish(discovery: &Discovery, choice: &discovery::Choice, accepted: bool) {
    let _ = discovery.finish(choice, accepted);
    notify_changes();
}

fn takeout_photos_phase_needs_attention(phase: &Value) -> bool {
    let kind = phase.get("kind").and_then(Value::as_str);
    let reason = phase.get("reason").and_then(Value::as_str);
    match kind {
        Some("failed") => !matches!(reason, Some("no_photos" | "journal_unsupported")),
        Some("interrupted") => {
            matches!(
                reason,
                Some("source_missing" | "source_changed" | "journal_error")
            )
        }
        _ => false,
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TakeoutPhotosStatus {
    pub waiting: u64,
    pub holds_back: bool,
    pub has_refused: bool,
}

pub(crate) fn takeout_photos_phase_status(phase: &Value) -> TakeoutPhotosStatus {
    let kind = phase.get("kind").and_then(Value::as_str);
    let reason = phase.get("reason").and_then(Value::as_str);
    let waiting = if kind == Some("transferring") {
        phase
            .get("pending_to_deliver")
            .and_then(Value::as_u64)
            .unwrap_or(0)
    } else {
        0
    };
    let has_refused =
        kind == Some("failed") && !matches!(reason, Some("no_photos" | "journal_unsupported"));
    let holds_back = match kind {
        Some("interrupted")
            if phase.get("stage_before_interrupt").and_then(Value::as_str)
                == Some("transferring")
                && phase
                    .get("auto_resumes_when_online")
                    .and_then(Value::as_bool)
                    != Some(true) =>
        {
            if let Some(remaining) = phase.get("remaining_count").and_then(Value::as_u64) {
                remaining > 0
            } else if let Some(chosen_total) = phase.get("chosen_total").and_then(Value::as_u64) {
                let received = phase
                    .get("received_count")
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                chosen_total > received
            } else {
                true
            }
        }
        _ => false,
    };
    TakeoutPhotosStatus {
        waiting,
        holds_back,
        has_refused,
    }
}

/// Active Takeout Photos waiting count, held-back state, and refusal state parsed once.
pub fn takeout_photos_status() -> TakeoutPhotosStatus {
    let guard = PHOTOS.lock().unwrap();
    let Some(p) = guard.as_ref().filter(|p| active() && p.session.valid()) else {
        return TakeoutPhotosStatus::default();
    };
    let Some(controller) = p.controller.as_ref() else {
        return TakeoutPhotosStatus::default();
    };
    takeout_photos_phase_status(&controller.state())
}

/// True when Takeout Photos has an active valid session whose current phase
/// requires owner attention (mirroring `takeoutPhotosTileSignal`).
pub fn takeout_photos_needs_attention() -> bool {
    let guard = PHOTOS.lock().unwrap();
    let Some(p) = guard.as_ref().filter(|p| active() && p.session.valid()) else {
        return false;
    };
    let Some(controller) = p.controller.as_ref() else {
        return false;
    };
    takeout_photos_phase_needs_attention(&controller.state())
}
fn private() -> PathBuf {
    platform_win::local_data_root().join("local-import")
}
fn engine() -> &'static Discovery {
    ENGINE.get_or_init(|| {
        Discovery::new(
            &private(),
            std::env::home_dir().unwrap_or_default(),
            platform_win::screenshots::downloads_folder(),
        )
        .with_photos_slot()
        .with_small_mixed_notes_slot()
    })
}
fn active() -> bool {
    platform_win::is_session_eligible()
}
fn retire(binding: &str) {
    let mut slot = PHOTOS.lock().unwrap();
    if !slot.as_ref().is_some_and(|p| p.session.binding == binding) {
        return;
    }
    let old = slot.take();
    drop(slot);
    if let Some(old) = old {
        tauri::async_runtime::spawn_blocking(move || {
            if let Some(c) = &old.controller {
                let _ = c.clear();
            }
        });
    }
    notify_changes();
}
pub fn start(app: AppHandle) {
    if std::fs::create_dir_all(private()).is_err() {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let mut last = String::new();
        let mut timer = tokio::time::interval(Duration::from_secs(60));
        timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut first = true;
        let mut was_subscribed = false;
        loop {
            if !first {
                let subscribed = engine().subscribed();
                if subscribed {
                    if !was_subscribed {
                        timer.reset();
                    }
                    tokio::select! {
                        _ = timer.tick() => {}
                        _ = wake().notified() => {}
                    }
                } else {
                    wake().notified().await;
                }
                was_subscribed = subscribed;
            }
            first = false;

            let pairing = app
                .state::<crate::app::AppState>()
                .sync
                .lock()
                .ok()
                .map(|s| s.pairing.clone())
                .unwrap_or_default();
            let session = if pairing.phase == PairingPhase::Paired && pairing.mark.is_some() {
                Session::get(&app).await
            } else {
                None
            };
            let session_ref = session.as_ref().map(|s| {
                (
                    s.binding.as_str(),
                    s.mark["words"].as_str().unwrap_or_default(),
                )
            });
            let outcome =
                apply_start_pairing_step(engine(), &mut last, &pairing, session_ref, active());
            if let Some(old_binding) = outcome.retired_binding {
                retire(&old_binding);
            }
            if outcome.state_changed {
                notify_changes();
            }
            if outcome.run_tick {
                run(&app, "tick", "").await;
            }
        }
    });
}
pub fn power(app: &AppHandle, resume: bool) {
    if !resume {
        apply_discovery_suspend(engine());
    } else {
        // Wake `start()` so an unsubscribed paired session still unlocks via
        // `engine().update(..., !active())` and notifies listeners.
        wake().notify_one();
        if engine().subscribed() {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                run(&app, "wake", "").await;
            });
        }
    }
}
fn record_authority(s: &Session) {
    // A weak reference disambiguates allocation reuse without retaining a retired client.
    static PREVIOUS: Mutex<(std::sync::Weak<ObserverClient>, u64)> =
        Mutex::new((std::sync::Weak::new(), 0));
    {
        let mut last = PREVIOUS.lock().unwrap();
        if !last.0.ptr_eq(&Arc::downgrade(&s.client)) {
            last.0 = Arc::downgrade(&s.client);
            last.1 = last.1.wrapping_add(1);
        }
        engine().authority(&s.binding, (last.1, 0));
    }
}
async fn refresh(app: &AppHandle, mandatory: bool) -> Option<Arc<Session>> {
    let s = Session::get(app).await?;
    if !active() {
        return None;
    }
    let response = s.client.sources_catalog().await;
    // Refusal closes the source gate before returning to us. Check identity
    // independently so only the installed peer can retire its own state.
    let state = app.state::<crate::app::AppState>();
    let access = state.credential_access.lock().await;
    let slot = access.as_ref()?.client_slot();
    if slot.is_retired() || !Arc::ptr_eq(&slot.load(), &s.client) {
        return None;
    }
    let catalog = match response {
        SourcesCatalogReply::Ok(c) => Some(
            json!({"version":c.version,"takeout_photos":c.takeout_photos,"import_discovery":c.import_discovery}),
        ),
        SourcesCatalogReply::Offline => None,
        SourcesCatalogReply::Unsupported => Some(Value::Null),
        SourcesCatalogReply::Refused => {
            apply_discovery_suspend(engine());
            retire(&s.binding);
            return None;
        }
    };
    if !active() || !s.valid() {
        return None;
    }
    let availability = match catalog.as_ref() {
        None => "journal_offline",
        Some(v) if discovery::dashboard_photos(&v["takeout_photos"]) => "ready",
        Some(_) => "journal_unsupported",
    };
    let mut photos = PHOTOS.lock().unwrap();
    if photos
        .as_ref()
        .is_some_and(|p| !Arc::ptr_eq(&s.client, &p.session.client))
    {
        let old = photos.take().unwrap();
        let clear = old.session.binding != s.binding;
        tauri::async_runtime::spawn_blocking(move || {
            if clear {
                if let Some(c) = &old.controller {
                    let _ = c.clear();
                }
            }
            drop(old);
        });
    }
    let dir = private().join(&s.binding);
    let slot = photos.get_or_insert_with(|| Photos {
        controller: None,
        session: s.clone(),
        availability,
    });
    slot.availability = availability;
    if availability == "ready" {
        use std::os::windows::fs::MetadataExt;
        let local = |p: &std::path::Path| {
            std::fs::symlink_metadata(p)
                .is_ok_and(|m| m.is_dir() && m.file_attributes() & 0x400 == 0)
        };
        if !local(&private()) || std::fs::create_dir_all(&dir).is_err() || !local(&dir) {
            slot.availability = "service_unavailable";
            if let Some(c) = slot.controller.take() {
                tauri::async_runtime::spawn_blocking(move || drop(c));
            }
        } else if slot.controller.is_none() {
            slot.controller = Some(Arc::new(Controller::new(&dir, s.clone())));
        }
    }
    if slot.controller.as_ref().is_some_and(|c| !c.storage_ready()) {
        slot.availability = "service_unavailable";
        if let Some(c) = slot.controller.take() {
            tauri::async_runtime::spawn_blocking(move || drop(c));
        }
    }
    engine().update_local(
        &s.binding,
        s.mark["words"].as_str()?,
        catalog.as_ref(),
        false,
        slot.availability == "ready" && slot.controller.is_some(),
    );
    drop(photos);
    notify_changes();
    record_authority(&s);
    if mandatory && catalog.is_none() {
        apply_discovery_offline(engine(), &s.binding);
        return None;
    }
    Some(s)
}
fn controller(local: bool) -> Option<Arc<Controller>> {
    PHOTOS
        .lock()
        .unwrap()
        .as_ref()
        .filter(|p| (local || p.availability == "ready") && p.session.valid() && active())
        .and_then(|p| p.controller.clone())
}
async fn run(app: &AppHandle, op: &str, id: &str) {
    if op == "tick" && !engine().due() {
        return;
    }
    let mandatory = matches!(op, "choose" | "confirm" | "prepare_photos");
    let session = if mandatory
        || matches!(
            op,
            "enter" | "check_now" | "retry" | "check_folder" | "check_downloads" | "wake" | "tick"
        ) {
        refresh(app, mandatory).await
    } else {
        Session::get(app).await
    };
    let Some(s) = session.filter(|_| active()) else {
        return;
    };
    record_authority(&s);
    let (binding, op, id) = (s.binding.clone(), op.to_owned(), id.to_owned());
    let op_for_wake = op.clone();
    let Ok(Ok(effect)) = tauri::async_runtime::spawn_blocking(move || {
        apply_discovery_action(engine(), &binding, &op, &id)
    })
    .await
    else {
        return;
    };
    if matches!(op_for_wake.as_str(), "enable_repeat" | "stop") {
        wake().notify_one();
    }
    if !s.valid() || !active() {
        if let Effect::Import(c) = effect {
            apply_discovery_finish(engine(), &c, false);
        }
        return;
    }
    match effect {
        Effect::None => {}
        Effect::Reveal(path) => {
            let _ = tauri::async_runtime::spawn_blocking(move || {
                platform_win::file_picker::reveal_in_explorer(&path)
            })
            .await;
        }
        Effect::Import(choice) => {
            let choice = Arc::new(choice);
            let copy = choice.clone();
            let guard: pl_transport_win::import_store::DiscoveryPublish =
                Box::new(move |from, to| {
                    if !s.valid() || !active() {
                        return Err(std::io::Error::other("changed"));
                    }
                    let state = s.app.state::<crate::app::AppState>();
                    let access = state
                        .credential_access
                        .try_lock()
                        .map_err(|_| std::io::Error::other("changed"))?;
                    let slot = access
                        .as_ref()
                        .ok_or_else(|| std::io::Error::other("changed"))?
                        .client_slot();
                    slot.publish_current(&s.client, || {
                        engine().publish(&copy, || std::fs::rename(from, to))
                    })
                });
            let accepted = if let Ok(file) = choice.file.try_clone() {
                crate::import::discovered(app, choice.path.clone(), (file, choice.length, guard))
                    .await
            } else {
                false
            };
            apply_discovery_finish(engine(), &choice, accepted);
        }
        Effect::Photos(files) => {
            if let Some(c) = controller(false).filter(|_| s.valid()) {
                let grants = files
                    .into_iter()
                    .map(|f| OwnedGrant {
                        file: f.file,
                        length: f.length,
                        relative_name: f.path.file_name().unwrap().to_string_lossy().into_owned(),
                    })
                    .collect();
                let _ =
                    tauri::async_runtime::spawn_blocking(move || c.prepare(grants, "discovery"))
                        .await;
            }
        }
    }
}
fn view(app: &AppHandle) -> Value {
    let binding = app
        .state::<crate::app::AppState>()
        .sync
        .lock()
        .ok()
        .filter(|s| s.pairing.phase == PairingPhase::Paired && s.pairing.mark.is_some())
        .map(|s| s.pairing.binding.clone());
    let Some(binding) = binding.filter(|_| active()) else {
        return json!({"unseen":0,"capability_issue":"offline","locked":true});
    };
    let mut result = engine().state_for(&binding);
    if let Some(folders) = crate::folders::status() {
        for k in ["one_time", "repeat_check"] {
            if let Some(location) = result[k]["location"].as_str() {
                let overlap = folders["folders"].as_array().is_some_and(|v| {
                    v.iter()
                        .filter_map(|f| f["path"].as_str())
                        .any(|p| std::path::Path::new(location).starts_with(p))
                });
                result[k]["overlaps_folders"] = json!(overlap)
            }
        }
    }
    result
}
async fn checked_view(app: &AppHandle) -> Value {
    let Some(s) = Session::get(app).await else {
        engine().suspend();
        return json!({"unseen":0,"capability_issue":"offline","locked":true});
    };
    record_authority(&s);
    let result = view(app);
    if s.valid() && active() {
        result
    } else {
        json!({"unseen":0,"capability_issue":"offline","locked":true})
    }
}
#[tauri::command]
pub async fn import_discovery_state(
    window: WebviewWindow,
    app: AppHandle,
) -> Result<Value, String> {
    crate::logs::require_settings(&window)?;
    Ok(checked_view(&app).await)
}
#[tauri::command]
pub async fn import_discovery_action(
    window: WebviewWindow,
    app: AppHandle,
    action: String,
    id: Option<String>,
) -> Result<Value, String> {
    crate::logs::require_settings(&window)?;
    if !active() || matches!(action.as_str(), "tick" | "wake") {
        return Ok(checked_view(&app).await);
    }
    let id = if action == "check_folder" {
        let Some(path) = crate::folders::pick_folder(window).await? else {
            return Ok(checked_view(&app).await);
        };
        path
    } else {
        id.unwrap_or_default()
    };
    if action == "stop" {
        let Some(session) = Session::get(&app).await else {
            return Ok(checked_view(&app).await);
        };
        record_authority(&session);
        let binding = session.binding.clone();
        let stopped = matches!(
            tauri::async_runtime::spawn_blocking(move || {
                apply_discovery_action(engine(), &binding, "stop", &id)
            })
            .await,
            Ok(Ok(Effect::None))
        );
        wake().notify_one();
        let mut result = checked_view(&app).await;
        if stopped
            && active()
            && session.valid()
            && result.get("repeat_check") == Some(&Value::Null)
        {
            result["stopped"] = json!(true);
        }
        return Ok(result);
    }
    run(&app, &action, &id).await;
    Ok(checked_view(&app).await)
}
// Pair replacement and both warm and cold journal opens serialize on this lock.
async fn locked_review(
    lock: &tokio::sync::Mutex<()>,
    live: impl FnOnce() -> Option<String>,
) -> Option<(tokio::sync::MutexGuard<'_, ()>, String)> {
    let guard = lock.lock().await;
    Some((guard, live()?))
}
fn photo_view() -> Value {
    let guard = PHOTOS.lock().unwrap();
    if let Some(p) = guard.as_ref().filter(|p| active() && p.session.valid()) {
        return json!({"service_available":p.availability!="service_unavailable","availability":p.availability,"destination_mark":p.session.mark,"phase":p.controller.as_ref().map_or_else(||json!({"kind":"idle"}),|c|c.state())});
    }
    json!({"service_available":false,"availability":"service_unavailable","destination_mark":null,"phase":{"kind":"idle"}})
}
#[tauri::command]
pub async fn takeout_photos_state(window: WebviewWindow) -> Result<Value, String> {
    crate::logs::require_settings(&window)?;
    Ok(photo_view())
}
#[tauri::command]
pub async fn takeout_photos_action(
    window: WebviewWindow,
    app: AppHandle,
    action: String,
    id: Option<String>,
) -> Result<Value, String> {
    crate::logs::require_settings(&window)?;
    if !active() {
        return Ok(photo_view());
    }
    if matches!(action.as_str(), "confirm_import" | "select_range") {
        return Ok(photo_view());
    }
    let id = id.unwrap_or_default();
    if action == "start_from_discovery" {
        run(&app, "prepare_photos", &id).await;
        return Ok(photo_view());
    }
    if action == "open_review" {
        use crate::windows::{self, OpenIntent, OpenJournalError};
        let Some(session) = refresh(&app, true).await else {
            return Ok(photo_view());
        };
        let Some(c) = controller(false) else {
            return Ok(photo_view());
        };
        let state = app.state::<crate::app::AppState>();
        let live = || {
            if !session.valid() || !controller(false).is_some_and(|p| Arc::ptr_eq(&p, &c)) {
                return None;
            }
            discovery::photos_review_path(&c.state(), &id)
        };
        let Some((guard, path)) = locked_review(&state.journal_open_lock, live).await else {
            return Ok(photo_view());
        };
        let app_ref = &app;
        let state_ref = &*state;
        windows::open_journal_locked(
            &guard,
            state_ref,
            app_ref,
            OpenIntent::PhotosReview(&path),
            Some(&session.binding),
            || windows::probe_paired_social_status(state_ref),
            |title, url| async move {
                if live().is_none() {
                    return Err(OpenJournalError::ConnectionChanged);
                }
                windows::launch_webview_journal_window(app_ref, state_ref, title, url).await
            },
        )
        .await
        .map_err(|e| e.token().to_string())?;
        return Ok(photo_view());
    }
    if matches!(
        action.as_str(),
        "start_scan" | "retry_run" | "rescan_to_resume"
    ) && refresh(&app, true).await.is_none()
    {
        return Ok(photo_view());
    }
    let local = matches!(
        action.as_str(),
        "cancel_run" | "dismiss_run" | "remove_input_item"
    );
    let Some(c) = controller(local) else {
        return Ok(photo_view());
    };
    if action == "pick_folder" {
        match crate::folders::pick_folder(window).await {
            Ok(None) => {}
            Ok(Some(folder)) => {
                let _ = tauri::async_runtime::spawn_blocking(move || {
                    c.pick(&action, &[PathBuf::from(folder)])
                })
                .await;
            }
            Err(_) => {
                let _ = c.reject_pick(&action, false);
            }
        }
    } else if matches!(
        action.as_str(),
        "pick_archives" | "pick_export" | "add_more_parts" | "relocate_export"
    ) {
        let owner = window.hwnd().map_err(|_| "import_window_unavailable")?.0 as isize;
        let _ = tauri::async_runtime::spawn_blocking(move || {
            match platform_win::file_picker::choose_files(owner, None, true) {
                Ok(None) => Ok(()),
                Ok(Some(paths)) => c.pick(&action, &paths),
                Err(_) => c.reject_pick(&action, false),
            }
        })
        .await;
    } else {
        let _ = tauri::async_runtime::spawn_blocking(move || c.action(&action, &id)).await;
    }
    notify_changes();
    Ok(photo_view())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, time::SystemTime};

    #[tokio::test]
    async fn queued_review_cannot_focus_or_launch_after_replacement_or_cancel() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let lock = tokio::sync::Mutex::new(());
        let id = "a".repeat(64);
        for replaced in [false, true] {
            let paired = AtomicBool::new(true);
            let ready = AtomicBool::new(true);
            let current = || {
                if !paired.load(Ordering::Acquire) {
                    return None;
                }
                let kind = if ready.load(Ordering::Acquire) {
                    "ready_to_review"
                } else {
                    "idle"
                };
                discovery::photos_review_path(&json!({"kind":kind, "review_id":id}), &id)
            };
            let (held, _) = locked_review(&lock, current).await.unwrap();
            let (result, ()) = tokio::join!(biased;
                locked_review(&lock, current),
                async {
                    if replaced {paired.store(false,Ordering::Release)} else {ready.store(false,Ordering::Release)}
                    drop(held);
                },
            );
            assert!(result.is_none());
        }
    }

    #[test]
    fn discovery_skips_offline_files_and_unc_locations() {
        let temp = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
        let root = temp.path().join("local");
        fs::create_dir(&root).unwrap();
        let path = root.join("offline.enex");
        fs::write(&path, b"synthetic").unwrap();
        fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(30))
            .unwrap();
        let d = Discovery::new(temp.path(), temp.path().to_owned(), Some(root));
        let cat = json!({"version":1,"import_discovery":{"version":1,"formats":["enex"]}});
        d.update("a", "first", Some(&cat), false);
        for (flag, count) in [("+O", 0), ("-O", 1)] {
            assert!(std::process::Command::new("attrib.exe")
                .arg(flag)
                .arg(&path)
                .status()
                .unwrap()
                .success());
            d.action("a", "check_downloads", "").unwrap();
            let state = d.state_for("a");
            let check = &state["one_time"];
            assert_eq!(check["rows"].as_array().unwrap().len(), count);
            if count == 0 {
                assert_eq!(check["reasons"], json!(["cloud"]));
            }
        }
        d.action("a", "check_folder", r"\\example.invalid\share\Downloads")
            .unwrap();
        let state = d.state_for("a");
        assert_eq!(state["one_time"]["reasons"], json!(["cloud"]));
        assert_eq!(state["one_time"]["rows"], json!([]));
    }

    #[test]
    fn secondary_drive_is_unsupported_without_falling_back_to_downloads() {
        let temp = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
        let downloads = temp.path().join("Downloads");
        fs::create_dir(&downloads).unwrap();
        let d = Discovery::new(temp.path(), temp.path().to_owned(), Some(downloads));
        let cat = json!({"version":1,"import_discovery":{"version":1,"formats":["enex"]}});
        d.update("a", "first", Some(&cat), false);
        // The native test host has a local ReFS volume at R:. No probe of it is needed.
        let folder = if std::env::var("SystemDrive")
            .unwrap()
            .eq_ignore_ascii_case("R:")
        {
            r"S:\solstone-discovery-fixture"
        } else {
            r"R:\solstone-discovery-fixture"
        };
        d.action("a", "check_folder", folder).unwrap();
        let state = d.state_for("a");
        let check = &state["one_time"];
        assert_eq!(check["phase"], "unavailable");
        assert_eq!(check["reasons"], json!(["cloud"]));
        assert_eq!(check["rows"], json!([]));
        assert_eq!(check["can_repeat"], false);
        assert!(state["repeat_check"].is_null());
    }

    #[test]
    fn discovery_native_repeat_loss_and_late_cancellation() {
        // AppData is hidden. Exercise a local checkout instead of weakening the ancestor policy.
        let temp = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
        let home = temp.path();
        let root = home.join("chosen");
        fs::create_dir(&root).unwrap();
        let path = root.join("old.enex");
        fs::write(&path, b"source").unwrap();
        fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(30))
            .unwrap();
        let d = Discovery::new(home, home.to_owned(), Some(root.clone()));
        let cat = json!({"version":1,"import_discovery":{"version":1,"formats":["enex"]}});
        d.update("a", "first", Some(&cat), false);
        d.authority("a", (1, 0));
        let act = |op, key: &Value| d.action("a", op, key["id"].as_str().unwrap_or("")).unwrap();
        act("check_downloads", &Value::Null);
        act("enable_repeat", &d.state_for("a")["one_time"]);
        let row = d.state_for("a")["repeat_check"]["rows"][0].clone();
        assert_eq!(row["name"], "old.enex");
        act("choose", &row);
        let before = d.state_for("a");
        d.authority("a", (3, 0));
        assert!(d
            .action(
                "a",
                "confirm",
                before["confirmation"]["id"].as_str().unwrap()
            )
            .is_err());
        act("check_now", &Value::Null);
        act("choose", &d.state_for("a")["repeat_check"]["rows"][0]);
        let Effect::Import(choice) = act("confirm", &d.state_for("a")["confirmation"]) else {
            panic!()
        };
        act("stop", &d.state_for("a")["repeat_check"]);
        assert!(d.publish(&choice, || panic!("late publication")).is_err());
        drop(choice);
        act("check_downloads", &Value::Null);
        act("enable_repeat", &d.state_for("a")["one_time"]);
        fs::rename(&root, home.join("moved")).unwrap();
        act("check_now", &Value::Null);
        let state = d.state_for("a");
        assert_eq!(state["repeat_check"]["phase"], "paused");
        assert_eq!(state["repeat_check"]["rows"], json!([]));
        assert_eq!(state["unseen"], 0);
    }

    fn stored_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut cd = Vec::new();
        for (name, data) in entries {
            let off = bytes.len() as u32;
            let n = name.len() as u16;
            let len = data.len() as u32;
            let mut lh = [0u8; 30];
            lh[0..4].copy_from_slice(&0x04034b50u32.to_le_bytes());
            lh[4..6].copy_from_slice(&20u16.to_le_bytes());
            lh[18..22].copy_from_slice(&len.to_le_bytes());
            lh[22..26].copy_from_slice(&len.to_le_bytes());
            lh[26..28].copy_from_slice(&n.to_le_bytes());
            let mut ch = [0u8; 46];
            ch[0..4].copy_from_slice(&0x02014b50u32.to_le_bytes());
            ch[6..30].copy_from_slice(&lh[4..28]);
            ch[42..46].copy_from_slice(&off.to_le_bytes());
            cd.extend_from_slice(&ch);
            cd.extend_from_slice(name.as_bytes());
            bytes.extend_from_slice(&lh);
            bytes.extend_from_slice(name.as_bytes());
            bytes.extend_from_slice(data);
        }
        let cd_start = bytes.len() as u32;
        let cd_len = cd.len() as u32;
        bytes.extend_from_slice(&cd);
        let mut eocd = [0u8; 22];
        eocd[0..4].copy_from_slice(&0x06054b50u32.to_le_bytes());
        eocd[8..10].copy_from_slice(&(entries.len() as u16).to_le_bytes());
        eocd[10..12].copy_from_slice(&(entries.len() as u16).to_le_bytes());
        eocd[12..16].copy_from_slice(&cd_len.to_le_bytes());
        eocd[16..20].copy_from_slice(&cd_start.to_le_bytes());
        bytes.extend_from_slice(&eocd);
        bytes
    }

    fn write_settled(path: &std::path::Path, data: &[u8]) {
        fs::write(path, data).unwrap();
        fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(30))
            .unwrap();
    }

    fn write_sparse_stored_zip(path: &std::path::Path, entries: &[(&str, u64)]) -> u64 {
        use std::io::{Seek, SeekFrom, Write};
        let mut file = fs::File::create(path).unwrap();
        let mut offset = 0u64;
        let mut cd = Vec::new();
        for &(name, len) in entries {
            let n = name.len() as u16;
            let len32 = u32::try_from(len).unwrap();
            let off32 = u32::try_from(offset).unwrap();
            let mut lh = [0u8; 30];
            lh[0..4].copy_from_slice(&0x04034b50u32.to_le_bytes());
            lh[4..6].copy_from_slice(&20u16.to_le_bytes());
            lh[18..22].copy_from_slice(&len32.to_le_bytes());
            lh[22..26].copy_from_slice(&len32.to_le_bytes());
            lh[26..28].copy_from_slice(&n.to_le_bytes());
            let mut ch = [0u8; 46];
            ch[0..4].copy_from_slice(&0x02014b50u32.to_le_bytes());
            ch[6..30].copy_from_slice(&lh[4..28]);
            ch[42..46].copy_from_slice(&off32.to_le_bytes());
            cd.extend_from_slice(&ch);
            cd.extend_from_slice(name.as_bytes());
            file.seek(SeekFrom::Start(offset)).unwrap();
            file.write_all(&lh).unwrap();
            file.write_all(name.as_bytes()).unwrap();
            offset += 30 + name.len() as u64 + len;
        }
        let cd_start = offset;
        file.seek(SeekFrom::Start(cd_start)).unwrap();
        file.write_all(&cd).unwrap();
        let mut eocd = [0u8; 22];
        eocd[0..4].copy_from_slice(&0x06054b50u32.to_le_bytes());
        eocd[8..10].copy_from_slice(&(entries.len() as u16).to_le_bytes());
        eocd[10..12].copy_from_slice(&(entries.len() as u16).to_le_bytes());
        eocd[12..16].copy_from_slice(&u32::try_from(cd.len()).unwrap().to_le_bytes());
        eocd[16..20].copy_from_slice(&u32::try_from(cd_start).unwrap().to_le_bytes());
        file.write_all(&eocd).unwrap();
        let total = cd_start + cd.len() as u64 + 22;
        assert_eq!(file.metadata().unwrap().len(), total);
        file.set_modified(SystemTime::now() - Duration::from_secs(30))
            .unwrap();
        total
    }

    #[test]
    fn small_mixed_takeout_with_photos_offers_whole_zip_notes_and_enforces_cutoffs() {
        let temp = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
        let home = temp.path();
        let downloads = home.join("Downloads");
        fs::create_dir(&downloads).unwrap();

        let qualifying = stored_zip(&[
            ("Takeout/Keep/note.json", &[b'k'; 9000]),
            ("Takeout/Google Photos/Album/a.jpg", &[b'p'; 500]),
        ]);
        let under_80 = stored_zip(&[
            ("Takeout/Keep/note.json", &[b'k'; 100]),
            ("Takeout/Google Photos/Album/a.jpg", &[b'p'; 5000]),
        ]);
        write_settled(
            &downloads.join("takeout-20261212T000000Z-001.zip"),
            &qualifying,
        );
        write_settled(&downloads.join("mostly-photos.zip"), &under_80);
        write_settled(
            &downloads.join("takeout-20261212T111111Z-001.zip"),
            &qualifying,
        );
        write_settled(
            &downloads.join("takeout-20261212T111111Z-002.zip"),
            &stored_zip(&[("Takeout/Keep/p2.json", b"{}")]),
        );
        let k = "Takeout/Keep/note.json";
        let p = "Takeout/Google Photos/Album/a.jpg";
        let overhead =
            ((30 + k.len()) + (30 + p.len()) + (46 + k.len()) + (46 + p.len()) + 22) as u64;
        let keep_big = 90_000_000u64;
        let over_100 = write_sparse_stored_zip(
            &downloads.join("over-100mib.zip"),
            &[(k, keep_big), (p, (100 << 20) + 1 - overhead - keep_big)],
        );
        assert_eq!(over_100, (100 << 20) + 1);

        let cat = json!({
            "version": 1,
            "import_discovery": {"version": 1, "formats": ["keep", "blogger"]},
            "takeout_photos": {"version": 2, "mode": "in_place", "review": "dashboard"},
        });

        // Default off: no whole-ZIP notes offer and choose fails closed.
        let default_off =
            Discovery::new(home, home.to_owned(), Some(downloads.clone())).with_photos_slot();
        default_off.update_local("a", "first", Some(&cat), false, true);
        default_off.action("a", "check_downloads", "").unwrap();
        let default_rows = default_off.state_for("a")["one_time"]["rows"]
            .as_array()
            .unwrap()
            .clone();
        assert_eq!(default_rows.len(), 4, "{default_rows:?}");
        assert!(default_rows
            .iter()
            .any(|r| r["name"] == "takeout-20261212T000000Z-001.zip"));
        for row in &default_rows {
            assert!(row["whole_zip_notes_kind"].is_null());
            assert!(default_off
                .action("a", "choose", row["id"].as_str().unwrap())
                .is_err());
        }

        // Opted in: qualifying single ZIP offers Keep with whole_file_with_photos scope;
        // under-80%, > 100 MiB, and multi-part controls stay local.
        let d = Discovery::new(home, home.to_owned(), Some(downloads))
            .with_photos_slot()
            .with_small_mixed_notes_slot();
        d.update_local("a", "first", Some(&cat), false, true);
        d.action("a", "check_downloads", "").unwrap();
        let rows = d.state_for("a")["one_time"]["rows"]
            .as_array()
            .unwrap()
            .clone();
        assert_eq!(rows.len(), 4, "{rows:?}");
        let find = |name: &str| rows.iter().find(|r| r["name"] == name).unwrap().clone();

        let single = find("takeout-20261212T000000Z-001.zip");
        assert_eq!(single["kind"], "takeout_photos");
        assert_eq!(single["includes_photos"], true);
        assert_eq!(single["whole_zip_notes_kind"], "keep");

        let small = find("mostly-photos.zip");
        assert!(small["whole_zip_notes_kind"].is_null());
        assert!(d
            .action("a", "choose", small["id"].as_str().unwrap())
            .is_err());

        let over = find("over-100mib.zip");
        assert_eq!(over["kind"], "takeout_photos");
        assert!(over["whole_zip_notes_kind"].is_null());
        assert!(d
            .action("a", "choose", over["id"].as_str().unwrap())
            .is_err());

        let multi = find("takeout-20261212T111111Z-001.zip");
        assert!(multi["whole_zip_notes_kind"].is_null());
        assert!(d
            .action("a", "choose", multi["id"].as_str().unwrap())
            .is_err());

        d.action("a", "choose", single["id"].as_str().unwrap())
            .unwrap();
        let confirm = d.state_for("a")["confirmation"].clone();
        assert_eq!(confirm["scope"], "whole_file_with_photos");
        let Effect::Import(choice) = d
            .action("a", "confirm", confirm["id"].as_str().unwrap())
            .unwrap()
        else {
            panic!("expected Effect::Import");
        };
        assert_eq!(choice.kind, "keep");
        d.finish(&choice, true).unwrap();
        let remaining = d.state_for("a")["one_time"]["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["name"] == "takeout-20261212T000000Z-001.zip")
            .unwrap()
            .clone();
        assert_eq!(remaining["kind"], "takeout_photos");
        assert!(remaining["whole_zip_notes_kind"].is_null());
    }

    #[test]
    fn takeout_photos_phase_attention_matches_non_transient_outcomes_only() {
        for calm in [
            json!({"kind": "idle"}),
            json!({"kind": "scanning"}),
            json!({"kind": "failed", "reason": "no_photos"}),
            json!({"kind": "failed", "reason": "journal_unsupported"}),
            json!({"kind": "interrupted", "reason": "journal_offline"}),
            json!({"kind": "interrupted", "reason": "app_restarted"}),
        ] {
            assert!(
                !takeout_photos_phase_needs_attention(&calm),
                "expected calm for {calm}"
            );
        }
        for attention in [
            json!({"kind": "failed", "reason": "limit"}),
            json!({"kind": "failed", "reason": "corrupt_archive"}),
            json!({"kind": "interrupted", "reason": "source_missing"}),
            json!({"kind": "interrupted", "reason": "source_changed"}),
            json!({"kind": "interrupted", "reason": "journal_error"}),
        ] {
            assert!(
                takeout_photos_phase_needs_attention(&attention),
                "expected attention for {attention}"
            );
        }
    }

    #[test]
    fn takeout_photos_phase_status_tracks_waiting_holds_back_and_has_refused() {
        assert_eq!(
            takeout_photos_phase_status(&json!({"kind": "transferring", "pending_to_deliver": 5})),
            TakeoutPhotosStatus {
                waiting: 5,
                holds_back: false,
                has_refused: false,
            }
        );
        for non_transferring in [
            json!({"kind": "idle", "pending_to_deliver": 5}),
            json!({"kind": "scanning", "pending_to_deliver": 5}),
            json!({"kind": "ready_to_review", "pending_to_deliver": 5}),
            json!({"kind": "interrupted", "pending_to_deliver": 5}),
            json!({"kind": "completed", "pending_to_deliver": 5}),
            json!({"kind": "failed", "pending_to_deliver": 5}),
            json!({"kind": "transferring"}),
        ] {
            assert_eq!(
                takeout_photos_phase_status(&non_transferring).waiting,
                0,
                "expected 0 for {non_transferring}"
            );
        }

        // app_restarted checkpoint omits remaining_count and chosen_total -> fails closed to holds_back.
        assert_eq!(
            takeout_photos_phase_status(&json!({
                "kind": "interrupted",
                "stage_before_interrupt": "transferring",
                "reason": "app_restarted",
                "auto_resumes_when_online": false
            })),
            TakeoutPhotosStatus {
                waiting: 0,
                holds_back: true,
                has_refused: false,
            }
        );
        // Explicit remaining_count: 0 clears holds_back; > 0 holds back.
        assert!(
            !takeout_photos_phase_status(&json!({
                "kind": "interrupted",
                "stage_before_interrupt": "transferring",
                "reason": "source_changed",
                "remaining_count": 0,
                "auto_resumes_when_online": false
            }))
            .holds_back
        );
        assert!(
            takeout_photos_phase_status(&json!({
                "kind": "interrupted",
                "stage_before_interrupt": "transferring",
                "reason": "source_changed",
                "remaining_count": 2,
                "auto_resumes_when_online": false
            }))
            .holds_back
        );
        // Falls back to chosen_total vs received_count (NOT done_total).
        assert!(
            !takeout_photos_phase_status(&json!({
                "kind": "interrupted",
                "stage_before_interrupt": "transferring",
                "chosen_total": 4,
                "received_count": 4,
                "auto_resumes_when_online": false
            }))
            .holds_back
        );
        assert!(
            takeout_photos_phase_status(&json!({
                "kind": "interrupted",
                "stage_before_interrupt": "transferring",
                "chosen_total": 4,
                "received_count": 2,
                "auto_resumes_when_online": false
            }))
            .holds_back
        );
        assert!(
            takeout_photos_phase_status(&json!({
                "kind": "interrupted",
                "stage_before_interrupt": "transferring",
                "chosen_total": 4,
                "done_total": 4,
                "auto_resumes_when_online": false
            }))
            .holds_back
        );
        // Auto-resuming or scanning interrupts do not hold back.
        assert!(
            !takeout_photos_phase_status(&json!({
                "kind": "interrupted",
                "stage_before_interrupt": "transferring",
                "reason": "journal_offline",
                "auto_resumes_when_online": true
            }))
            .holds_back
        );
        assert!(
            !takeout_photos_phase_status(&json!({
                "kind": "interrupted",
                "stage_before_interrupt": "scanning",
                "reason": "source_missing",
                "auto_resumes_when_online": false
            }))
            .holds_back
        );

        // Failed phases set has_refused except no_photos and journal_unsupported.
        for refused in [
            json!({"kind": "failed", "reason": "limit"}),
            json!({"kind": "failed", "reason": "corrupt_archive"}),
            json!({"kind": "failed", "reason": "other"}),
            json!({"kind": "failed"}),
        ] {
            assert!(
                takeout_photos_phase_status(&refused).has_refused,
                "expected has_refused for {refused}"
            );
        }
        for not_refused in [
            json!({"kind": "failed", "reason": "no_photos"}),
            json!({"kind": "failed", "reason": "journal_unsupported"}),
            json!({"kind": "completed"}),
            json!({"kind": "idle"}),
        ] {
            assert!(
                !takeout_photos_phase_status(&not_refused).has_refused,
                "expected !has_refused for {not_refused}"
            );
        }
    }

    #[test]
    fn pairing_observation_dedups_and_wakes_only_on_tuple_change() {
        use observer_model::PairingState;

        let mut obs = PairingObservationState::new();
        let unpaired = PairingState::default();
        assert!(obs.record(&unpaired), "first snapshot registers");
        assert!(!obs.record(&unpaired), "identical snapshot dedups");

        let mut paired_no_mark = PairingState {
            phase: PairingPhase::Paired,
            binding: "bind-a".into(),
            ..Default::default()
        };
        assert!(obs.record(&paired_no_mark));
        assert!(!obs.record(&paired_no_mark));

        let mark = pl_transport_win::unknown_journals::mark_spec_for_jid(
            "f30ed159-ef46-8e9c-913f-e49f0fe7d201",
        )
        .expect("mark spec");
        paired_no_mark.mark = Some(mark.clone());
        assert!(
            obs.record(&paired_no_mark),
            "mark.is_some() flip triggers wake"
        );
        assert!(!obs.record(&paired_no_mark));

        let paired_b = PairingState {
            phase: PairingPhase::Paired,
            binding: "bind-b".into(),
            mark: Some(mark),
            ..Default::default()
        };
        assert!(obs.record(&paired_b), "binding change triggers wake");
        assert!(obs.record(&unpaired), "unpair triggers wake");

        // Also verify `observe()` delivers a permit on `wake()` iff the tuple changes.
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        rt.block_on(async {
            // Drain any permit left by earlier tests.
            let _ = tokio::time::timeout(Duration::from_millis(5), wake().notified()).await;
            let unique_a = PairingState {
                phase: PairingPhase::Paired,
                binding: "observe-wake-test-a".into(),
                ..Default::default()
            };
            observe(&unique_a);
            assert!(
                tokio::time::timeout(Duration::from_millis(50), wake().notified())
                    .await
                    .is_ok(),
                "new pairing tuple must wake import_discovery::wake()"
            );
            observe(&unique_a);
            assert!(
                tokio::time::timeout(Duration::from_millis(20), wake().notified())
                    .await
                    .is_err(),
                "identical pairing tuple must NOT wake import_discovery::wake()"
            );
        });
    }

    #[test]
    fn discovery_mutations_notify_and_unsubscribed_lock_unlock_recovers() {
        use observer_model::PairingState;

        // AppData is hidden on Windows; use a temp directory under current_dir like
        // `discovery_native_repeat_loss_and_late_cancellation`.
        let temp = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
        let home = temp.path();
        let downloads = home.join("dl");
        fs::create_dir(&downloads).unwrap();
        let sample = downloads.join("note.enex");
        fs::write(&sample, b"source").unwrap();
        fs::File::options()
            .write(true)
            .open(&sample)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(30))
            .unwrap();

        let d = Discovery::new(home, home.to_owned(), Some(downloads));
        let mark = pl_transport_win::unknown_journals::mark_spec_for_jid(
            "f30ed159-ef46-8e9c-913f-e49f0fe7d201",
        )
        .expect("mark spec");
        let paired = PairingState {
            phase: PairingPhase::Paired,
            binding: "bind-1".into(),
            mark: Some(mark),
            ..Default::default()
        };

        let mut rx = on_changes();
        let before_ver = *rx.borrow_and_update();

        // 1. Initial paired step unlocks discovery (unsubscribed); unlocked state omits "locked".
        let mut last = String::new();
        let step1 =
            apply_start_pairing_step(&d, &mut last, &paired, Some(("bind-1", "a · b")), true);
        assert_eq!(last, "bind-1");
        assert!(step1.state_changed);
        assert!(!step1.run_tick);
        assert!(!d.subscribed());
        assert!(d.state_for("bind-1").get("locked").is_none());

        // 2. Suspend (`power(false)` / `Refused`) increments `on_changes()` and sets `locked: true`.
        apply_discovery_suspend(&d);
        let v_suspend = *rx.borrow_and_update();
        assert!(v_suspend > before_ver);
        assert_eq!(d.state_for("bind-1")["locked"], json!(true));

        // 3. Subsequent wake step while paired & unsubscribed with `last == pairing.binding`
        // runs `update(..., !active)` and unlocks discovery cleanly.
        let step_unlock =
            apply_start_pairing_step(&d, &mut last, &paired, Some(("bind-1", "a · b")), true);
        assert!(
            step_unlock.state_changed,
            "unsubscribed lock -> unlock must report state_changed so notify_changes fires"
        );
        assert!(d.state_for("bind-1").get("locked").is_none());

        // 4. `apply_discovery_offline` increments `on_changes()`.
        apply_discovery_offline(&d, "bind-1");
        let v_offline = *rx.borrow_and_update();
        assert!(v_offline > v_suspend);

        // 5. Real action lifecycle: check_downloads -> enable_repeat -> choose -> confirm ->
        // finish -> error mutation -> stale_stop no-op -> real stop.
        let cat = json!({"version":1,"import_discovery":{"version":1,"formats":["enex"]}});
        d.update("bind-1", "a · b", Some(&cat), false);
        d.authority("bind-1", (1, 0));

        assert!(apply_discovery_action(&d, "bind-1", "check_downloads", "").is_ok());
        let v_check = *rx.borrow_and_update();
        assert!(v_check > v_offline);

        let one_time_id = d.state_for("bind-1")["one_time"]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(apply_discovery_action(&d, "bind-1", "enable_repeat", &one_time_id).is_ok());
        assert!(d.subscribed());
        let v_repeat = *rx.borrow_and_update();
        assert!(v_repeat > v_check);

        // Real error that mutates `s.issue` (non-stale_stop) must still notify.
        assert!(apply_discovery_action(&d, "bind-1", "choose", "nonexistent-row-id").is_err());
        let v_err = *rx.borrow_and_update();
        assert!(v_err > v_repeat);
        assert!(!d.state_for("bind-1")["issue"].is_null());

        // No-op `stale_stop` must NOT fire a spurious change notification.
        assert!(apply_discovery_action(&d, "bind-1", "stop", "wrong-repeat-id").is_err());
        assert_eq!(*rx.borrow_and_update(), v_err);

        // Full choose -> confirm -> apply_discovery_finish notifies on finish.
        let row_id = d.state_for("bind-1")["repeat_check"]["rows"][0]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(apply_discovery_action(&d, "bind-1", "choose", &row_id).is_ok());
        let confirm_id = d.state_for("bind-1")["confirmation"]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let Effect::Import(choice) =
            apply_discovery_action(&d, "bind-1", "confirm", &confirm_id).unwrap()
        else {
            panic!("expected Effect::Import");
        };
        let v_confirm = *rx.borrow_and_update();
        assert!(v_confirm > v_err);
        apply_discovery_finish(&d, &choice, true);
        let v_finish = *rx.borrow_and_update();
        assert!(v_finish > v_confirm);

        // Real `stop` with matching repeat_check id unsubscribes and notifies.
        let repeat_id = d.state_for("bind-1")["repeat_check"]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(apply_discovery_action(&d, "bind-1", "stop", &repeat_id).is_ok());
        assert!(!d.subscribed());
        let v_stop = *rx.borrow_and_update();
        assert!(v_stop > v_finish);
    }
}
