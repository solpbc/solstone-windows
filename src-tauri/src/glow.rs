// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Paired native input, independent of dashboard unlock and tile sessions.
//! A single worker owns delivery. The private window has its own STA.

use crate::{app::AppState, hotkey::HotkeyController};
use glow_input::{
    audio::Microphone,
    queue::{self, Draft, Outcome},
};
use observer_hotkey::HotkeyConfig;
use observer_mic::MicDeviceRef;
use observer_model::{
    i18n::message, monotonic_us, ErrorReason, HealthDump, MicSource, PairingPhase, SourceState,
};
use pl_transport_win::{ClientSlot, ObserverClient};
use platform_win::screenshots::{private_intervals, WindowsScreenshots};
use screenshots_source::{privacy::Moment, Platform};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs, io,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex, OnceLock,
    },
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use tile_host::{
    glow_window::{self, Input},
    scene::{self, Cache, Scene},
};
use tokio::sync::Notify;

pub(crate) const ENABLED: bool = true;

#[derive(Serialize, Deserialize, Clone)]
struct Settings {
    scene: Scene,
    sensitivity: f32,
    mic: Option<MicDeviceRef>,
    shortcut: HotkeyConfig,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            scene: Scene::Stars,
            sensitivity: 3.,
            mic: None,
            shortcut: HotkeyConfig::default(),
        }
    }
}
#[derive(Default, Serialize, Deserialize)]
struct Preferences {
    settings: Settings,
    guided: String,
}
struct State {
    root: PathBuf,
    cache: Cache,
    prefs: Preferences,
    binding: String,
    ready: bool,
    network: bool,
    connected: bool,
    waiting: usize,
    /// Glow items are kept here that `waiting` leaves out.
    held: bool,
    conflict: bool,
    failure: Option<&'static str>,
}
impl State {
    fn persist(&self) -> io::Result<()> {
        let tmp = self.root.join("settings.new");
        fs::write(&tmp, serde_json::to_vec(&self.prefs)?)?;
        fs::rename(tmp, self.root.join("settings.json"))
    }
    fn offered(&self) -> bool {
        !self.binding.is_empty() && self.binding == self.cache.binding()
    }
    fn sealed_waiting_count(&self) -> u64 {
        if self.binding.is_empty() || !self.offered() {
            0
        } else {
            self.waiting as u64
        }
    }
    fn error(&mut self, e: &io::Error) {
        self.failure = Some(if e.kind() == io::ErrorKind::StorageFull {
            "state.savefailed.storagefull"
        } else {
            "state.savefailed.generic"
        });
    }
    fn clear(&mut self) {
        interrupt();
        self.ready = false;
        self.waiting = 0;
        self.held = false;
        self.conflict = false;
        self.prefs.guided.clear();
        if let Err(e) = self.cache.revoke().and_then(|_| self.persist()) {
            self.error(&e);
        }
    }
    fn apply_outbox_counts(&mut self, pending: Option<&io::Result<Vec<queue::Pending>>>) {
        let binding = self.binding.clone();
        if binding.is_empty() {
            self.waiting = 0;
            self.held = false;
            self.conflict = false;
            return;
        }
        let offered = self.offered();
        match pending {
            Some(Ok(q)) => {
                let conflict = q.iter().any(|g| g.conflict(&binding));
                let eligible = q.iter().filter(|g| !g.conflict(&binding)).count();
                self.conflict = conflict;
                if offered {
                    self.waiting = eligible;
                    self.held = false;
                } else {
                    self.waiting = 0;
                    self.held = eligible > 0;
                }
            }
            Some(Err(e)) if e.kind() == io::ErrorKind::NotFound => {
                self.waiting = 0;
                self.held = false;
                self.conflict = false;
            }
            Some(Err(e)) => {
                self.waiting = 0;
                if offered {
                    self.error(e);
                } else {
                    self.held = false;
                    self.conflict = false;
                }
            }
            None => {
                self.waiting = 0;
                self.held = false;
                self.conflict = false;
            }
        }
    }
}

fn apply_counts_and_notify(
    state: &Mutex<State>,
    binding: &str,
    pending: Option<&io::Result<Vec<queue::Pending>>>,
) {
    {
        let mut st = state.lock().unwrap_or_else(|p| p.into_inner());
        if st.binding == binding {
            st.apply_outbox_counts(pending);
        }
    }
    notify_changes();
}

struct Service {
    state: Mutex<State>,
    hotkey: HotkeyController,
    wake: Notify,
    changed: Notify,
    app: AppHandle,
}
static SERVICE: OnceLock<Service> = OnceLock::new();
static CHANGES: OnceLock<tokio::sync::watch::Sender<u64>> = OnceLock::new();
static OPEN: Mutex<Option<Arc<Lease>>> = Mutex::new(None);
static QUITTING: AtomicBool = AtomicBool::new(false);

fn changes_tx() -> &'static tokio::sync::watch::Sender<u64> {
    CHANGES.get_or_init(|| tokio::sync::watch::channel(0u64).0)
}

fn notify_changes() {
    changes_tx().send_modify(|n| *n = n.wrapping_add(1));
}

pub fn on_changes() -> tokio::sync::watch::Receiver<u64> {
    changes_tx().subscribe()
}

/// Sealed non-conflicted glow items genuinely queued for the active paired journal.
/// Glow items are kept here that the waiting count leaves out.
pub fn holds_back() -> bool {
    SERVICE.get().is_some_and(|s| s.lock().held)
}

/// A queued glow item conflicted with the paired journal.
pub fn has_refused() -> bool {
    SERVICE.get().is_some_and(|s| s.lock().conflict)
}

pub fn sealed_waiting() -> u64 {
    let Some(s) = SERVICE.get() else {
        return 0;
    };
    s.lock().sealed_waiting_count()
}

fn root() -> PathBuf {
    platform_win::local_data_root().join("glow")
}
fn outbox() -> PathBuf {
    root().join("outbox")
}
fn copy(key: &str) -> String {
    message(&format!("windows.glow.{key}"), &[])
}
fn guide_copy(microphone_refused: bool) -> glow_window::Copy {
    use observer_model::i18n::glow_guide_keys as k;
    glow_window::Copy {
        locale: observer_model::i18n::locale(),
        title: copy("name"),
        guide_title: message(k::TITLE, &[]),
        guide_body: message(
            if microphone_refused {
                k::BODY_MIC_DENIED
            } else {
                k::BODY
            },
            &[],
        ),
        guide_mic_refused: microphone_refused,
        guide_tiles: [
            glow_window::GuideTileCopy {
                title: message(k::TILE_OPEN_TITLE, &[]),
                caption: message(k::TILE_OPEN_CAPTION, &[]),
            },
            glow_window::GuideTileCopy {
                title: message(k::TILE_TYPE_TITLE, &[]),
                caption: message(k::TILE_TYPE_CAPTION, &[]),
            },
            glow_window::GuideTileCopy {
                title: message(k::TILE_VOICE_TITLE, &[]),
                caption: message(k::TILE_VOICE_CAPTION, &[]),
            },
            glow_window::GuideTileCopy {
                title: message(k::TILE_FINISH_TITLE, &[]),
                caption: message(k::TILE_FINISH_CAPTION, &[]),
            },
        ],
        guide_footer_shortcuts: message(k::FOOTER_SHORTCUTS, &[]),
        guide_footer: message(k::FOOTER, &[]),
        guide_pause_a11y: message(k::PAUSE_A11Y, &[]),
        guide_play_a11y: message(k::PLAY_A11Y, &[]),
        accept: message(k::CTA, &[]),
        editor: copy("editor.placeholder.a11y"),
        close: copy("close.a11y"),
        voice: copy("mode.voice.a11y"),
        typing: copy("mode.type.a11y"),
        settings: copy("settings.openossettings"),
    }
}
fn moment() -> Moment {
    let ms = WindowsScreenshots.now_ms();
    Moment {
        ms,
        offset_s: WindowsScreenshots
            .offset_at(ms.div_euclid(1000))
            .unwrap_or_default(),
    }
}
fn stamp(m: Moment) -> String {
    let secs = m.ms.div_euclid(1000) + i64::from(m.offset_s);
    let (y, mo, d) = screenshots_source::rules::civil_from_days(secs.div_euclid(86400));
    let h = secs.rem_euclid(86400) / 3600;
    let min = secs.rem_euclid(3600) / 60;
    let s = secs.rem_euclid(60);
    let offset = m.offset_s.unsigned_abs() / 60;
    format!(
        "{y:04}-{mo:02}-{d:02}T{h:02}:{min:02}:{s:02}.{:03}{}{:02}:{:02}",
        m.ms.rem_euclid(1000),
        if m.offset_s < 0 { '-' } else { '+' },
        offset / 60,
        offset % 60
    )
}

impl Service {
    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }
    fn publish_ui(&self) {
        let key = {
            let state = self.lock();
            if state.ready {
                state.prefs.settings.shortcut
            } else {
                HotkeyConfig::default()
            }
        };
        self.hotkey.activate(key);
        let _ = self.app.emit_to("settings", "glow://changed", ());
    }
    fn publish(&self) {
        self.publish_ui();
        notify_changes();
    }
    fn count(&self) {
        let binding = self.lock().binding.clone();
        let pending = (!binding.is_empty()).then(|| queue::pending(&outbox()));
        apply_counts_and_notify(&self.state, &binding, pending.as_ref());
        self.publish_ui();
    }
    fn apply_pending_counts(
        &self,
        binding: &str,
        pending: io::Result<Vec<queue::Pending>>,
    ) -> Option<Vec<queue::Pending>> {
        apply_counts_and_notify(&self.state, binding, Some(&pending));
        self.publish_ui();
        pending.ok()
    }
    fn disable(&self) {
        self.lock().clear();
        self.count();
    }
}

pub fn init(app: &AppHandle) {
    if !ENABLED {
        return;
    }
    // Close a crash interval at startup, even if automatic intake is off.
    let _ = private_intervals();
    let dir = root();
    let Ok(cache) = Cache::open(&dir) else {
        return;
    };
    let prefs = fs::read(dir.join("settings.json"))
        .ok()
        .and_then(|v| serde_json::from_slice(&v).ok())
        .unwrap_or_default();
    let mut state = State {
        root: dir,
        cache,
        prefs,
        binding: String::new(),
        network: false,
        connected: false,
        ready: false,
        waiting: 0,
        held: false,
        conflict: false,
        failure: None,
    };
    if let Err(e) = queue::recover(&outbox()) {
        state.error(&e);
    }
    let hotkey = HotkeyController::new(root().join("shortcut.json"));
    let service = SERVICE.get_or_init(|| Service {
        state: Mutex::new(state),
        hotkey,
        wake: Notify::new(),
        changed: Notify::new(),
        app: app.clone(),
    });
    service.count();
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::select! {
                _=service.wake.notified()=>(),
                _=tokio::time::sleep(Duration::from_secs(180))=>(),
            }
            tokio::select! {
                biased;
                _=service.changed.notified()=>(),
                _=sync(service)=>(),
            }
        }
    });
}

pub fn setup_pump(pump: &mut platform_win::NotificationPump) {
    if let Some(s) = SERVICE.get() {
        pump.set_glow_hotkey(s.hotkey.desired_handle(), s.hotkey.outcome_handle());
        s.hotkey.set_waker(pump.waker());
    }
}

pub fn ready() -> bool {
    SERVICE.get().is_some_and(|s| s.lock().ready)
}

pub fn observe(dump: &HealthDump, network: bool) -> bool {
    let Some(s) = SERVICE.get() else {
        return false;
    };
    // A watch snapshot can still say unpaired while the uploader starts.
    // Retain the verified cache for the saved credential, but grant access
    // only after that same binding is live and confirmed.
    let app = s.app.state::<AppState>();
    let Ok(access) = app.credential_access.try_lock() else {
        return true;
    };
    let slot = access.as_ref().map(|a| a.client_slot());
    drop(access);
    let saved = slot
        .filter(|slot| !slot.is_retired())
        .map(|slot| slot.load())
        .filter(|c| c.source_advert() != Some(pl_transport_win::client::SourceAdvert::Revoked));
    let identity = saved
        .as_ref()
        .map(|c| c.journal_identity().client_cert_sha256)
        .unwrap_or_default();
    let Ok(sync) = app.sync.lock() else {
        interrupt();
        return false;
    };
    let p = &sync.pairing;
    let confirmed = p.phase == PairingPhase::Paired
        && p.mark.is_some()
        && p.binding == identity
        && saved.is_some_and(|c| c.gate_open() && c.refusal_stop().is_none());
    drop(sync);
    let binding = if confirmed { identity.as_str() } else { "" };
    let connected = dump.sync.journal_link == Some(observer_model::JournalLink::Connected);
    let mut st = s.lock();
    let replace = st.binding != binding;
    let purge = !st.cache.binding().is_empty() && st.cache.binding() != identity;
    if purge {
        st.clear();
    }
    if replace {
        interrupt();
        st.binding = binding.into();
        st.conflict =
            queue::pending(&outbox()).is_ok_and(|q| q.iter().any(|g| g.conflict(binding)));
        st.ready = st.cache.load(binding).is_ok();
        s.changed.notify_waiters();
    }
    let wake = replace || network != st.network || (connected && !st.connected);
    st.connected = connected;
    st.network = network;
    drop(st);
    if replace || purge {
        s.count();
        s.wake.notify_one();
    } else if wake {
        s.publish();
        s.wake.notify_one();
    }
    false
}

struct Peer {
    client: Arc<ObserverClient>,
    slot: ClientSlot,
    binding: String,
}
impl Peer {
    async fn current(s: &Service) -> Option<Self> {
        let state = s.app.state::<AppState>();
        let slot = state.credential_access.lock().await.as_ref()?.client_slot();
        let client = slot.load();
        let binding = client.journal_identity().client_cert_sha256.clone();
        let peer = Self {
            client,
            slot,
            binding,
        };
        peer.valid(s).then_some(peer)
    }
    fn valid(&self, s: &Service) -> bool {
        let app = s.app.state::<AppState>();
        let current = app.sync.lock().is_ok_and(|sync| {
            sync.pairing.phase == PairingPhase::Paired
                && sync.pairing.mark.is_some()
                && sync.pairing.binding == self.binding
        });
        if current
            && self.client.source_advert() == Some(pl_transport_win::client::SourceAdvert::Revoked)
        {
            let mut state = s.lock();
            if state.binding == self.binding && state.offered() {
                state.clear();
                drop(state);
                s.count();
            }
            return false;
        }
        current
            && !self.binding.is_empty()
            && !self.slot.is_retired()
            && Arc::ptr_eq(&self.slot.load(), &self.client)
            && self.client.gate_open()
            && self.client.refusal_stop().is_none()
            && s.lock().binding == self.binding
    }
}

async fn sync(s: &Service) {
    let Some(peer) = Peer::current(s).await else {
        return;
    };
    let c = &peer.client;
    let Ok(doc) = c.status_document().await else {
        return;
    };
    if !peer.valid(s) {
        return;
    }
    match scene::capability(&doc) {
        Some(true) => (),
        Some(false) => {
            if s.lock().offered() {
                s.disable();
            }
            return;
        }
        None => return,
    }
    let ticket = s.lock().cache.reserve(&peer.binding, moment().ms as u64);
    s.publish();
    if let Ok(Some(t)) = ticket {
        if !peer.valid(s) {
            return;
        }
        if let Ok(response) = c.glow_bundle().await {
            let owner = peer.slot.publication_owner();
            let _publication = owner.lock().unwrap();
            if !peer.valid(s) {
                return;
            }
            if matches!(response.status, 404 | 405) {
                return;
            }
            let mut st = s.lock();
            if response.status == 200
                && st.binding == peer.binding
                && st
                    .cache
                    .publish(t, &response.body, moment().ms as u64)
                    .is_ok()
            {
                st.ready = true;
            }
            drop(st);
            s.count();
        }
    }
    let Some(items) = s.apply_pending_counts(&peer.binding, queue::pending(&outbox())) else {
        return;
    };
    for q in items {
        loop {
            let Ok(request) = q.next(&peer.binding) else {
                break;
            };
            if !peer.valid(s) || !s.lock().offered() {
                return;
            }
            let Ok(response) = c
                .glow_send(
                    request.index.is_none(),
                    &request.bytes,
                    request.session.as_deref(),
                )
                .await
            else {
                return;
            };
            let outcome = {
                let owner = peer.slot.publication_owner();
                let _publication = owner.lock().unwrap();
                if !peer.valid(s) {
                    return;
                }
                let st = s.lock();
                if st.binding != peer.binding || !st.offered() {
                    return;
                }
                q.accept(&peer.binding, request, response.status, &response.body)
            };
            match outcome {
                Ok(Outcome::More) => continue,
                Ok(Outcome::Retired) => {
                    c.note_delivery();
                    s.count();
                    break;
                }
                Ok(Outcome::Conflict) => {
                    s.lock().conflict = true;
                    s.count();
                    break;
                }
                Ok(Outcome::RefreshStatus) => return,
                _ => break,
            }
        }
    }
}

#[tauri::command]
pub fn glow_state(window: WebviewWindow) -> Result<Value, String> {
    crate::logs::require_settings(&window)?;
    let Some(s) = SERVICE.get() else {
        return Ok(Value::Null);
    };
    let st = s.lock();
    if !st.offered() {
        return Ok(Value::Null);
    }
    Ok(
        json!({"binding":st.binding,"ready":st.ready,"network":st.network,"settings":st.prefs.settings,"waiting":st.waiting,
        "failure":st.failure.or_else(|| st.conflict.then_some("state.sendconflict")).map(copy),"shortcut":s.hotkey.view()}),
    )
}

#[tauri::command]
pub async fn glow_devices(window: WebviewWindow) -> Result<Value, String> {
    crate::logs::require_settings(&window)?;
    if !SERVICE.get().is_some_and(|s| s.lock().offered()) {
        return Err("unavailable".into());
    }
    tauri::async_runtime::spawn_blocking(|| {
        json!({
            "devices":capture_wasapi::try_list_mic_devices(),
            "denied":capture_wasapi::microphone_refused()
        })
    })
    .await
    .map_err(|_| "unavailable".into())
}

#[tauri::command]
pub fn glow_settings(window: WebviewWindow, settings: Value) -> Result<(), String> {
    crate::logs::require_settings(&window)?;
    let s = SERVICE.get().ok_or("unavailable")?;
    let next: Settings = serde_json::from_value(settings).map_err(|_| "invalid")?;
    if !(0.5..=8.).contains(&next.sensitivity) {
        return Err("invalid".into());
    }
    let mut st = s.lock();
    if !st.offered() {
        return Err("unavailable".into());
    }
    let previous = std::mem::replace(&mut st.prefs.settings, next);
    if st.persist().is_err() {
        st.prefs.settings = previous;
        return Err("storage".into());
    }
    drop(st);
    s.publish();
    Ok(())
}

#[tauri::command]
pub fn glow_open(window: WebviewWindow, retry: bool) -> Result<(), String> {
    crate::logs::require_settings(&window)?;
    if retry {
        if let Some(s) = SERVICE.get() {
            s.wake.notify_one();
        }
    } else {
        open();
    }
    Ok(())
}

struct Lease {
    allowed: Arc<AtomicBool>,
    cutoff: AtomicU64,
}
impl Lease {
    fn cancel(&self) {
        self.cutoff.fetch_min(monotonic_us(), Ordering::AcqRel);
        self.allowed.store(false, Ordering::Release);
    }
    fn live(&self) -> bool {
        self.allowed.load(Ordering::Acquire) && !QUITTING.load(Ordering::Acquire)
    }
}

pub fn interrupt() {
    if let Some(active) = OPEN.lock().unwrap().as_ref() {
        active.cancel();
    }
}

pub async fn shutdown() {
    if !ENABLED {
        return;
    }
    QUITTING.store(true, Ordering::Release);
    interrupt();
    let _ = tokio::time::timeout(Duration::from_secs(4), async {
        while OPEN.lock().unwrap().is_some() {
            tokio::time::sleep(Duration::from_millis(40)).await;
        }
    })
    .await;
}

struct OpeningGuard;
impl Drop for OpeningGuard {
    fn drop(&mut self) {
        OPEN.lock().unwrap().take();
    }
}
struct Exclusion;
impl Drop for Exclusion {
    fn drop(&mut self) {
        if let Err(e) = private_intervals().end(moment()) {
            if let Some(s) = SERVICE.get() {
                s.lock().error(&e);
            }
        }
    }
}

pub fn open() {
    let Some(s) = SERVICE.get() else {
        return;
    };
    if !ready()
        || QUITTING.load(Ordering::Acquire)
        || platform_win::is_pump_degraded()
        || !platform_win::is_session_eligible()
    {
        return;
    }
    let lease = Arc::new(Lease {
        allowed: Arc::new(AtomicBool::new(true)),
        cutoff: AtomicU64::new(u64::MAX),
    });
    {
        let mut active = OPEN.lock().unwrap();
        if active.is_some() {
            return;
        }
        *active = Some(lease.clone());
    }
    tauri::async_runtime::spawn(async move {
        let _guard = OpeningGuard;
        let commands = s.app.state::<AppState>().commands.clone();
        let Ok(Some(hold)) = tokio::time::timeout(
            Duration::from_secs(5),
            capture_engine::PrivateInput::acquire(&commands),
        )
        .await
        else {
            s.lock().failure = Some("state.openfailed");
            s.publish();
            return;
        };
        let Some(peer) = Peer::current(s).await else {
            return;
        };
        if !lease.live() {
            return;
        }
        let result = tauri::async_runtime::spawn_blocking(move || {
            let _hold = hold;
            if !lease.live() || !peer.valid(s) {
                return Ok(());
            }
            let (package, words, settings, intro) = {
                let mut st = s.lock();
                let bundle = st.cache.load(&peer.binding).map_err(|_| "invalid")?;
                let (pkg, words) = bundle.select(st.prefs.settings.scene);
                st.failure = None;
                (
                    pkg,
                    words,
                    st.prefs.settings.clone(),
                    st.prefs.guided != peer.binding,
                )
            };
            private_intervals().begin(moment()).map_err(|_| "storage")?;
            let _exclusion = Exclusion;
            if !lease.live() || !peer.valid(s) {
                return Ok(());
            }
            let profile = root().join("views").join(tile_host::new_uuid_v4());
            let opening = glow_window::Opening {
                package,
                words,
                profile: profile.clone(),
                allowed: lease.allowed.clone(),
                copy: guide_copy(capture_wasapi::microphone_refused()),
            };
            let named_mic = settings.mic.is_some();
            let session = Session {
                service: s,
                peer,
                lease,
                settings,
                intro,
                origin: 0,
                draft: None,
                startup: StartupCoordinator::new(intro, named_mic),
                voice: None,
                notice: None,
                stopped: false,
            };
            // A dedicated STA, never a reused runtime worker with a different
            // apartment or leftover native callbacks from a previous opening.
            let result =
                std::thread::spawn(move || glow_window::run(opening, Box::new(session))).join();
            crate::web_tile::remove_profile(profile);
            result.map_err(|_| "window")?.map_err(|_| "window")
        })
        .await;
        if !matches!(result, Ok(Ok(()))) {
            s.lock().failure.get_or_insert("state.openfailed");
        }
        s.count();
        s.wake.notify_one();
    });
}

struct Voice {
    mic: capture_wasapi::WasapiMicSource,
    sink: Arc<Microphone>,
    from: u64,
    checkpoint: u64,
    active: bool,
}

impl Drop for Voice {
    fn drop(&mut self) {
        self.mic.stop();
    }
}

trait ArmedMic {
    fn armed_state(&self) -> capture_wasapi::ArmedState;
    fn activate(&mut self, timeout: Duration) -> Result<(), capture_wasapi::ActivateError>;
    fn cancel_arm(&mut self);
}

impl ArmedMic for capture_wasapi::WasapiMicSource {
    fn armed_state(&self) -> capture_wasapi::ArmedState {
        self.armed_state()
    }
    fn activate(&mut self, timeout: Duration) -> Result<(), capture_wasapi::ActivateError> {
        self.activate(timeout)
    }
    fn cancel_arm(&mut self) {
        <Self as MicSource>::stop(self);
    }
}

/// Pre-reveal armed microphone handle. Dropping without moving out stops and
/// joins the parked worker via `ArmedMic::stop` / `WasapiMicSource::drop`.
struct ArmedVoice<M: ArmedMic> {
    mic: M,
    sink: Arc<Microphone>,
    started: Instant,
}

enum StartupOutcome<M: ArmedMic> {
    Activated(M, Arc<Microphone>),
    Fallback { cause: &'static str, link: bool },
    DeferToListen,
}

/// Drives pre-reveal arming, timeout/cause fallback, and post-reveal activation
/// for `Session`. Parameterized over `ArmedMic` so unit tests exercise the exact
/// runtime chokepoint against a real `Draft`.
struct StartupCoordinator<M: ArmedMic> {
    intro: bool,
    named_mic: bool,
    armed: Option<ArmedVoice<M>>,
    pending_fallback: Option<(&'static str, bool)>,
}

impl<M: ArmedMic> StartupCoordinator<M> {
    fn new(intro: bool, named_mic: bool) -> Self {
        Self {
            intro,
            named_mic,
            armed: None,
            pending_fallback: None,
        }
    }

    fn prepare(
        &mut self,
        live: bool,
        now: Instant,
        spawn_armed: impl FnOnce(Arc<Microphone>) -> M,
    ) -> glow_window::InitialMode {
        if !live || self.intro {
            self.cancel();
            return glow_window::InitialMode::Typing;
        }
        if self.pending_fallback.is_some() {
            return glow_window::InitialMode::Typing;
        }
        let armed = self.armed.get_or_insert_with(|| {
            let sink = Arc::new(Microphone::default());
            let mic = spawn_armed(sink.clone());
            ArmedVoice {
                mic,
                sink,
                started: now,
            }
        });
        let state = armed.mic.armed_state();
        match state {
            capture_wasapi::ArmedState::Armed => glow_window::InitialMode::Voice,
            capture_wasapi::ArmedState::Pending => {
                if now.saturating_duration_since(armed.started) >= Duration::from_secs(1) {
                    self.cancel();
                    self.pending_fallback = Some(("state.micunavailable", false));
                    glow_window::InitialMode::Typing
                } else {
                    glow_window::InitialMode::Pending
                }
            }
            ref failed => {
                let cause = armed_failure_cause(failed, self.named_mic)
                    .unwrap_or(("state.micunavailable", false));
                self.cancel();
                self.pending_fallback = Some(cause);
                glow_window::InitialMode::Typing
            }
        }
    }

    fn finish_start(
        &mut self,
        draft: &mut Draft,
        activate_timeout: Duration,
    ) -> io::Result<StartupOutcome<M>> {
        if let Some(mut armed) = self.armed.take() {
            match armed.mic.activate(activate_timeout) {
                Ok(()) => {
                    if let Err(e) = draft.mode(false, 0) {
                        armed.mic.cancel_arm();
                        return Err(e);
                    }
                    Ok(StartupOutcome::Activated(armed.mic, armed.sink))
                }
                Err(err) => {
                    armed.mic.cancel_arm();
                    let (cause, link) = activate_failure_cause(&err);
                    draft.mode(true, 0)?;
                    Ok(StartupOutcome::Fallback { cause, link })
                }
            }
        } else if let Some((cause, link)) = self.pending_fallback.take() {
            draft.mode(true, 0)?;
            Ok(StartupOutcome::Fallback { cause, link })
        } else {
            Ok(StartupOutcome::DeferToListen)
        }
    }

    fn cancel(&mut self) {
        if let Some(mut armed) = self.armed.take() {
            armed.mic.cancel_arm();
        }
    }
}

impl<M: ArmedMic> Drop for StartupCoordinator<M> {
    fn drop(&mut self) {
        self.cancel();
    }
}

fn armed_failure_cause(
    state: &capture_wasapi::ArmedState,
    named_mic: bool,
) -> Option<(&'static str, bool)> {
    match state {
        capture_wasapi::ArmedState::Pending | capture_wasapi::ArmedState::Armed => None,
        capture_wasapi::ArmedState::AccessDenied => Some(("state.micdenied.desktop", true)),
        capture_wasapi::ArmedState::NoInputDevice if named_mic => {
            Some(("state.micselectedmissing", false))
        }
        capture_wasapi::ArmedState::NoInputDevice => Some(("state.micmissing", false)),
        capture_wasapi::ArmedState::Faulted(_) => Some(("state.micunavailable", false)),
    }
}

fn activate_failure_cause(err: &capture_wasapi::ActivateError) -> (&'static str, bool) {
    match err {
        capture_wasapi::ActivateError::AccessDenied => ("state.micdenied.desktop", true),
        capture_wasapi::ActivateError::DeviceLost => ("state.miclost", false),
        capture_wasapi::ActivateError::NotArmed | capture_wasapi::ActivateError::Unavailable(_) => {
            ("state.micunavailable", false)
        }
    }
}

struct Session {
    service: &'static Service,
    peer: Peer,
    lease: Arc<Lease>,
    settings: Settings,
    intro: bool,
    origin: u64,
    draft: Option<Draft>,
    startup: StartupCoordinator<capture_wasapi::WasapiMicSource>,
    voice: Option<Voice>,
    notice: Option<(String, bool)>,
    stopped: bool,
}

impl Session {
    fn fail(&self, e: io::Error) {
        self.service.lock().error(&e);
        self.lease.cancel();
    }
    fn now(&self) -> u64 {
        monotonic_us().min(self.lease.cutoff.load(Ordering::Acquire))
    }
    fn elapsed(&self) -> u64 {
        self.now().saturating_sub(self.origin) / 1000
    }

    fn listen(&mut self) {
        if !self.live() || self.voice.is_some() {
            return;
        }
        let from = self.now();
        let mut mic = capture_wasapi::WasapiMicSource::single(
            self.settings.mic.as_ref().map(|m| m.id.clone()),
        );
        let sink = Arc::new(Microphone::default());
        if mic.start(sink.clone()).is_err() {
            self.notice = Some((copy("state.micunavailable"), false));
            self.type_in(from);
            return;
        }
        if let Some(draft) = self.draft.as_mut() {
            if let Err(e) = draft.mode(false, from.saturating_sub(self.origin) / 1000) {
                mic.stop();
                self.fail(e);
                return;
            }
        }
        self.voice = Some(Voice {
            mic,
            sink,
            from,
            checkpoint: from,
            active: false,
        });
    }

    fn cut(&mut self, at: u64) -> io::Result<()> {
        if let Some(mut voice) = self.voice.take() {
            voice.mic.stop();
            if let Some(draft) = self.draft.as_mut() {
                voice
                    .sink
                    .checkpoint(draft, self.origin, voice.from, Some(at))?;
            }
        }
        Ok(())
    }

    fn type_in(&mut self, at: u64) {
        if let Err(e) = self.cut(at) {
            self.fail(e);
            return;
        }
        if let Some(draft) = self.draft.as_mut() {
            if let Err(e) = draft.mode(true, at.saturating_sub(self.origin) / 1000) {
                self.fail(e);
            }
        }
    }
}

impl Input for Session {
    fn live(&self) -> bool {
        !self.stopped && self.lease.live() && self.peer.valid(self.service)
    }
    fn guide(&self) -> bool {
        self.intro
    }
    fn prepare(&mut self) -> glow_window::InitialMode {
        let device = self.settings.mic.as_ref().map(|m| m.id.clone());
        self.startup
            .prepare(self.live(), Instant::now(), move |sink| {
                capture_wasapi::WasapiMicSource::single_armed(device, sink)
            })
    }
    fn start(&mut self) -> bool {
        if !self.live() || self.draft.is_some() || !platform_win::is_session_eligible() {
            self.startup.cancel();
            return false;
        }
        if self.intro {
            let mut st = self.service.lock();
            if st.binding != self.peer.binding {
                return false;
            }
            st.prefs.guided = self.peer.binding.clone();
            if let Err(e) = st.persist() {
                st.error(&e);
                return false;
            }
        }
        self.origin = monotonic_us();
        let mut draft = match Draft::start(&outbox(), tile_host::new_uuid_v4(), stamp(moment())) {
            Ok(d) => d,
            Err(e) => {
                self.startup.cancel();
                self.fail(e);
                return false;
            }
        };
        let outcome = match self
            .startup
            .finish_start(&mut draft, Duration::from_millis(500))
        {
            Ok(o) => o,
            Err(e) => {
                self.draft = Some(draft);
                self.fail(e);
                return false;
            }
        };
        self.draft = Some(draft);
        match outcome {
            StartupOutcome::Activated(mic, sink) => {
                self.voice = Some(Voice {
                    mic,
                    sink,
                    from: self.origin,
                    checkpoint: self.origin,
                    active: true,
                });
            }
            StartupOutcome::Fallback { cause, link } => {
                self.notice = Some((copy(cause), link));
            }
            StartupOutcome::DeferToListen => {
                self.listen();
            }
        }
        self.live()
    }
    fn typing(&self) -> bool {
        self.draft.is_some() && self.voice.is_none()
    }
    fn listening(&self) -> bool {
        self.voice.as_ref().is_some_and(|v| v.active)
    }
    fn switch(&mut self, typing: bool) {
        if !self.live() || self.draft.is_none() {
            return;
        }
        if typing {
            self.type_in(self.now());
        } else {
            self.listen();
        }
    }
    fn begin_edit(&mut self) -> bool {
        if !self.live() {
            return false;
        }
        let Some(d) = self.draft.as_ref() else {
            return false;
        };
        match d.begin_edit() {
            Ok(()) => true,
            Err(e) => {
                self.fail(e);
                false
            }
        }
    }
    fn replace(&mut self, text: String) {
        let ms = self.elapsed();
        if let Some(d) = self.draft.as_mut() {
            if let Err(e) = d.replace(ms, text) {
                self.fail(e);
            }
        }
    }
    fn meter(&mut self) -> f32 {
        let now = self.now();
        let Some(v) = self.voice.as_mut() else {
            return 0.;
        };
        let cause = match v.mic.state() {
            SourceState::Active => {
                v.active = true;
                if now.saturating_sub(v.checkpoint) >= 2_000_000 {
                    v.checkpoint = now;
                    if let Some(d) = self.draft.as_mut() {
                        if let Err(e) = v.sink.checkpoint(d, self.origin, v.from, None) {
                            self.fail(e);
                            return 0.;
                        }
                    }
                }
                return v.sink.level(self.settings.sensitivity);
            }
            SourceState::Inactive if !v.active && now.saturating_sub(v.from) < 1_000_000 => {
                return 0.
            }
            _ if v.active => "state.miclost",
            SourceState::NoInputDevice if self.settings.mic.is_some() => "state.micselectedmissing",
            SourceState::NoInputDevice => "state.micmissing",
            SourceState::Faulted {
                reason: ErrorReason::AccessDenied,
                ..
            } => "state.micdenied.desktop",
            _ => "state.micunavailable",
        };
        self.notice = Some((copy(cause), cause == "state.micdenied.desktop"));
        self.type_in(now);
        0.
    }
    fn notice(&mut self) -> Option<(String, bool)> {
        self.notice.take()
    }
    fn settings(&self) {
        let _ = crate::ipc::open_microphone_privacy_settings(self.service.app.clone());
    }
    fn stop(&mut self) {
        if self.stopped {
            return;
        }
        self.stopped = true;
        self.startup.cancel();
        self.lease.cancel();
        let at = self.now();
        if let Err(e) = self.cut(at) {
            self.fail(e);
        }
        if let Some(d) = self.draft.take() {
            if let Err(e) = d.close(at.saturating_sub(self.origin) / 1000) {
                self.fail(e);
            }
        }
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_coordinator_covers_intro_arming_timeout_fallbacks_activate_and_cancel() {
        use capture_wasapi::{ActivateError, ArmedState};
        use std::sync::atomic::AtomicUsize;

        #[derive(Clone)]
        struct Probe {
            state: Arc<Mutex<ArmedState>>,
            activate_result: Arc<Mutex<Result<(), ActivateError>>>,
            activates: Arc<AtomicUsize>,
            stops: Arc<AtomicUsize>,
        }

        impl Probe {
            fn new(state: ArmedState, activate_result: Result<(), ActivateError>) -> Self {
                Self {
                    state: Arc::new(Mutex::new(state)),
                    activate_result: Arc::new(Mutex::new(activate_result)),
                    activates: Arc::new(AtomicUsize::new(0)),
                    stops: Arc::new(AtomicUsize::new(0)),
                }
            }
        }

        impl ArmedMic for Probe {
            fn armed_state(&self) -> ArmedState {
                self.state.lock().unwrap().clone()
            }
            fn activate(&mut self, _timeout: Duration) -> Result<(), ActivateError> {
                self.activates.fetch_add(1, Ordering::SeqCst);
                self.activate_result.lock().unwrap().clone()
            }
            fn cancel_arm(&mut self) {
                self.stops.fetch_add(1, Ordering::SeqCst);
            }
        }

        let new_draft = |dir: &std::path::Path, id: &str| {
            Draft::start(dir, id.into(), "2026-12-12T23:59:58.000-07:00".into()).unwrap()
        };

        // 1. First-use guide never spawns/arms a mic before `got it`, then defers to listen.
        {
            let dir = tempfile::tempdir().unwrap();
            let mut draft = new_draft(dir.path(), "00000000-0000-4000-8000-000000000011");
            let mut coord = StartupCoordinator::<Probe>::new(true, false);
            let mut spawned = 0usize;
            let mode = coord.prepare(true, Instant::now(), |_| {
                spawned += 1;
                Probe::new(ArmedState::Armed, Ok(()))
            });
            assert_eq!(mode, glow_window::InitialMode::Typing);
            assert_eq!(spawned, 0);
            assert!(matches!(
                coord
                    .finish_start(&mut draft, Duration::from_millis(50))
                    .unwrap(),
                StartupOutcome::DeferToListen
            ));
        }

        // 2. Pre-reveal arming timeout (>1 s) stops armed mic with 0 activates,
        //    resolves Typing, sets state.micunavailable, and switches Draft to typing.
        {
            let dir = tempfile::tempdir().unwrap();
            let mut draft = new_draft(dir.path(), "00000000-0000-4000-8000-000000000012");
            let probe = Probe::new(ArmedState::Pending, Ok(()));
            let t0 = Instant::now();
            let mut coord = StartupCoordinator::new(false, false);
            assert_eq!(
                coord.prepare(true, t0, |_| probe.clone()),
                glow_window::InitialMode::Pending
            );
            assert_eq!(
                coord.prepare(true, t0 + Duration::from_millis(1_000), |_| unreachable!()),
                glow_window::InitialMode::Typing
            );
            assert_eq!(probe.activates.load(Ordering::SeqCst), 0);
            assert_eq!(probe.stops.load(Ordering::SeqCst), 1);
            assert!(matches!(
                coord
                    .finish_start(&mut draft, Duration::from_millis(50))
                    .unwrap(),
                StartupOutcome::Fallback {
                    cause: "state.micunavailable",
                    link: false
                }
            ));
            draft.begin_edit().unwrap();
            draft.replace(10, "typed after timeout".into()).unwrap();
        }

        // 3. Every pre-reveal arming failure maps exact cause, stops worker, and enables edits.
        let arm_cases = [
            (
                ArmedState::AccessDenied,
                false,
                "state.micdenied.desktop",
                true,
            ),
            (
                ArmedState::NoInputDevice,
                true,
                "state.micselectedmissing",
                false,
            ),
            (ArmedState::NoInputDevice, false, "state.micmissing", false),
            (
                ArmedState::Faulted("err".into()),
                false,
                "state.micunavailable",
                false,
            ),
        ];
        for (idx, (arm_state, named, want_cause, want_link)) in arm_cases.into_iter().enumerate() {
            let dir = tempfile::tempdir().unwrap();
            let mut draft = new_draft(
                dir.path(),
                &format!("00000000-0000-4000-8000-00000000002{idx}"),
            );
            let probe = Probe::new(arm_state, Ok(()));
            let mut coord = StartupCoordinator::new(false, named);
            assert_eq!(
                coord.prepare(true, Instant::now(), |_| probe.clone()),
                glow_window::InitialMode::Typing
            );
            assert_eq!(probe.activates.load(Ordering::SeqCst), 0);
            assert_eq!(probe.stops.load(Ordering::SeqCst), 1);
            match coord
                .finish_start(&mut draft, Duration::from_millis(50))
                .unwrap()
            {
                StartupOutcome::Fallback { cause, link } => {
                    assert_eq!(cause, want_cause);
                    assert_eq!(link, want_link);
                }
                _ => panic!("expected fallback for {want_cause}"),
            }
            draft.begin_edit().unwrap();
            draft.replace(10, "first thought".into()).unwrap();
        }

        // 4. Dropping an armed coordinator without calling cancel() (e.g.
        //    abort before reveal) stops the armed mic with zero activates.
        {
            let probe = Probe::new(ArmedState::Armed, Ok(()));
            let mut coord = StartupCoordinator::new(false, false);
            assert_eq!(
                coord.prepare(true, Instant::now(), |_| probe.clone()),
                glow_window::InitialMode::Voice
            );
            drop(coord);
            assert_eq!(probe.activates.load(Ordering::SeqCst), 0);
            assert_eq!(probe.stops.load(Ordering::SeqCst), 1);
        }

        // 5. Successful armed activation stays in voice mode (begin_edit rejected).
        {
            let dir = tempfile::tempdir().unwrap();
            let mut draft = new_draft(dir.path(), "00000000-0000-4000-8000-000000000030");
            let probe = Probe::new(ArmedState::Armed, Ok(()));
            let mut coord = StartupCoordinator::new(false, false);
            assert_eq!(
                coord.prepare(true, Instant::now(), |_| probe.clone()),
                glow_window::InitialMode::Voice
            );
            assert!(matches!(
                coord
                    .finish_start(&mut draft, Duration::from_millis(50))
                    .unwrap(),
                StartupOutcome::Activated(_, _)
            ));
            assert_eq!(probe.activates.load(Ordering::SeqCst), 1);
            assert!(draft.begin_edit().is_err());
        }

        // 6. Post-reveal activate() failures map exact causes, stop mic, and enable typing edits.
        let act_cases = [
            (ActivateError::AccessDenied, "state.micdenied.desktop", true),
            (ActivateError::DeviceLost, "state.miclost", false),
            (
                ActivateError::Unavailable("busy".into()),
                "state.micunavailable",
                false,
            ),
            (ActivateError::NotArmed, "state.micunavailable", false),
        ];
        for (idx, (err, want_cause, want_link)) in act_cases.into_iter().enumerate() {
            let dir = tempfile::tempdir().unwrap();
            let mut draft = new_draft(
                dir.path(),
                &format!("00000000-0000-4000-8000-00000000004{idx}"),
            );
            let probe = Probe::new(ArmedState::Armed, Err(err));
            let mut coord = StartupCoordinator::new(false, false);
            assert_eq!(
                coord.prepare(true, Instant::now(), |_| probe.clone()),
                glow_window::InitialMode::Voice
            );
            match coord
                .finish_start(&mut draft, Duration::from_millis(50))
                .unwrap()
            {
                StartupOutcome::Fallback { cause, link } => {
                    assert_eq!(cause, want_cause);
                    assert_eq!(link, want_link);
                }
                _ => panic!("expected fallback for {want_cause}"),
            }
            assert_eq!(probe.activates.load(Ordering::SeqCst), 1);
            assert_eq!(probe.stops.load(Ordering::SeqCst), 1);
            draft.begin_edit().unwrap();
            draft
                .replace(10, "typed after activate fail".into())
                .unwrap();
        }
    }

    #[test]
    fn opening_time_preserves_local_day_and_offset() {
        assert_eq!(
            stamp(Moment {
                ms: 123,
                offset_s: -7 * 3600
            }),
            "1969-12-31T17:00:00.123-07:00"
        );
        assert_eq!(
            stamp(Moment {
                ms: 123,
                offset_s: 19_800
            }),
            "1970-01-01T05:30:00.123+05:30"
        );
    }

    #[test]
    fn glow_sealed_waiting_gates_on_active_binding_and_clears_on_revoke() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::open(&dir.path().join("cache")).unwrap();
        let mut st = State {
            root: dir.path().to_path_buf(),
            cache,
            prefs: Preferences::default(),
            binding: String::new(),
            ready: false,
            network: true,
            connected: true,
            waiting: 2,
            held: false,
            conflict: false,
            failure: None,
        };
        // Unpaired / unoffered binding reports 0.
        assert_eq!(st.sealed_waiting_count(), 0);
        st.binding = "bind-1".into();
        assert_eq!(st.sealed_waiting_count(), 0);
        // Once cache is reserved for bind-1, offered() is true -> reports waiting.
        assert!(st.cache.reserve("bind-1", 1_000).unwrap().is_some());
        assert!(st.offered());
        assert_eq!(st.sealed_waiting_count(), 2);
        // Binding switch -> !offered() -> 0.
        st.binding = "bind-2".into();
        assert_eq!(st.sealed_waiting_count(), 0);
        // Revoking cache / clearing waiting -> 0.
        st.binding = "bind-1".into();
        st.cache.revoke().unwrap();
        assert_eq!(st.sealed_waiting_count(), 0);
    }

    #[test]
    fn glow_count_recomputes_conflict_live_clears_on_removal_and_state_clear_resets_flags() {
        let dir = tempfile::tempdir().unwrap();
        let outbox_dir = dir.path().join("outbox");
        let ready_id = "00000000-0000-4000-8000-0000000000aa";
        let mut draft = Draft::start(
            &outbox_dir,
            ready_id.to_owned(),
            "2027-01-01T00:00:00.000Z".to_owned(),
        )
        .unwrap();
        draft.mode(true, 0).unwrap();
        draft.begin_edit().unwrap();
        draft.replace(10, "conflict note".to_owned()).unwrap();
        draft.close(20).unwrap();

        let pending = queue::pending(&outbox_dir).unwrap();
        assert_eq!(pending.len(), 1);
        let req = pending[0].next("bind-1").unwrap();
        assert_eq!(
            pending[0]
                .accept("bind-1", req, 409, br#"{"reason_code":"glow_conflict"}"#)
                .unwrap(),
            Outcome::Conflict
        );
        let ready_dir = outbox_dir.join(format!("ready-{ready_id}"));
        assert!(ready_dir.is_dir());

        let cache = Cache::open(&dir.path().join("cache")).unwrap();
        let state = Mutex::new(State {
            root: dir.path().to_path_buf(),
            cache,
            prefs: Preferences::default(),
            binding: "bind-1".into(),
            ready: true,
            network: true,
            connected: true,
            waiting: 0,
            held: false,
            conflict: false,
            failure: None,
        });
        assert!(state
            .lock()
            .unwrap()
            .cache
            .reserve("bind-1", 1_000)
            .unwrap()
            .is_some());

        let mut changes = on_changes();
        let before = *changes.borrow_and_update();

        // Live outbox count sees the conflicted ready-<id> dir for bind-1 and notifies changes.
        let scan1 = queue::pending(&outbox_dir);
        apply_counts_and_notify(&state, "bind-1", Some(&scan1));
        {
            let st = state.lock().unwrap();
            assert!(st.conflict);
            assert_eq!(st.waiting, 0);
            assert!(!st.held);
        }
        let after_conflict = *changes.borrow_and_update();
        assert!(after_conflict > before);

        // Removing the conflicted ready-<id> dir clears st.conflict on the next count/sync pass.
        fs::remove_dir_all(&ready_dir).unwrap();
        let scan2 = queue::pending(&outbox_dir);
        apply_counts_and_notify(&state, "bind-1", Some(&scan2));
        {
            let st = state.lock().unwrap();
            assert!(!st.conflict);
            assert_eq!(st.waiting, 0);
        }
        let after_remove = *changes.borrow_and_update();
        assert!(after_remove > after_conflict);

        // Missing outbox dir (NotFound) also clears conflict cleanly.
        state.lock().unwrap().conflict = true;
        fs::remove_dir_all(&outbox_dir).unwrap();
        let scan3 = queue::pending(&outbox_dir);
        apply_counts_and_notify(&state, "bind-1", Some(&scan3));
        assert!(!state.lock().unwrap().conflict);
        assert!(*changes.borrow_and_update() > after_remove);

        // State::clear() resets conflict and held too, persisting only inside tempdir root.
        {
            let mut st = state.lock().unwrap();
            st.conflict = true;
            st.held = true;
            st.clear();
            assert!(!st.conflict);
            assert!(!st.held);
            assert_eq!(st.waiting, 0);
            assert!(!st.ready);
        }
        assert!(dir.path().join("settings.json").is_file());
    }

    #[test]
    fn guide_copy_populates_four_non_empty_tiles_and_chrome() {
        let c = guide_copy(false);
        let refused = guide_copy(true);
        assert!(!refused.guide_body.trim().is_empty());
        assert_ne!(refused.guide_body, c.guide_body);
        assert!(refused.guide_mic_refused);
        assert!(!c.guide_mic_refused);
        assert!(!c.guide_title.trim().is_empty());
        assert!(!c.guide_body.trim().is_empty());
        assert!(!c.accept.trim().is_empty());
        assert!(!c.guide_pause_a11y.trim().is_empty());
        assert!(!c.guide_play_a11y.trim().is_empty());
        assert!(!c.guide_footer_shortcuts.trim().is_empty());
        assert!(!c.guide_footer.trim().is_empty());
        assert_eq!(c.guide_tiles.len(), 4);
        for tile in &c.guide_tiles {
            assert!(!tile.title.trim().is_empty());
            assert!(!tile.caption.trim().is_empty());
        }
    }
}
