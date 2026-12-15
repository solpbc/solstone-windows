// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The tiles client for the home deck. One worker per app: it reads tiles
//! availability from the journal's status (the same coalesced status request
//! the rest of the app uses), keeps the pin list in sync, keeps the last list
//! and its icons for this pairing, and lets the app unpin. The tile view reads
//! this client rather than running its own poller.
//!
//! Decisions (status decode, reply mapping, icon checks, the stored list) live
//! in `pl_transport_win::tile_pins`, which the repository-local gate tests.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use observer_model::{HealthDump, JournalLink, PairingPhase};
use pl_transport_win::tile_pins::{
    self as pins, Availability, PinItem, PinOrigin, PinsReply, Stored, StoredIcon, UnpinReply,
};
use pl_transport_win::ObserverClient;
use serde::Serialize;
use tauri::{Emitter, Manager};
use tile_host::plan::{self, LinkKnown, ReadOrder};
use tokio::sync::{watch, Notify};

use crate::app::AppState;

/// Numbers every status read, so an older answer never overwrites a newer one.
static READS: ReadOrder = ReadOrder::new();

/// The card's chip edge in CSS pixels. The icon chosen is at least twice it.
const CHIP_PX: u32 = 34;
/// How often status is read while home is on screen or a tile is open.
const POLL: Duration = Duration::from_secs(30);

#[derive(Clone, Default, PartialEq, Eq)]
struct Input {
    binding: String,
    online: bool,
    /// Bumped on every connect and reconnect.
    connection: u64,
}

struct Shared {
    input: watch::Sender<Input>,
    wake: Notify,
    home_visible: AtomicBool,
    tile_open: AtomicBool,
    state: Mutex<State>,
}

#[derive(Clone, Debug)]
struct State {
    binding: String,
    availability: Availability,
    lock_revision: Option<serde_json::Value>,
    /// The last pins read for this device was refused. Tiles aren't
    /// available here now; the pairing is untouched.
    refused: bool,
    stored: Stored,
    /// A decoded status for this binding has been applied. Until then
    /// `availability` is only what this pairing stored, or the default.
    synced: bool,
    /// The number of the status read `lock_revision` came from.
    read: u64,
}

impl Default for State {
    fn default() -> Self {
        Self {
            binding: String::new(),
            availability: Availability::Off,
            lock_revision: None,
            refused: false,
            stored: Stored::default(),
            synced: false,
            read: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IconRef {
    cid: String,
    content_type: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PinView {
    tile_id: String,
    manifest_cid: String,
    name: String,
    short_name: Option<String>,
    theme_color: Option<String>,
    background_color: Option<String>,
    origin: PinOrigin,
    /// Present only once the bytes are on this device.
    icon: Option<IconRef>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    binding: String,
    availability: Availability,
    dashboard_lock_revision: Option<serde_json::Value>,
    refused: bool,
    pins: Vec<PinView>,
}

fn view_of(state: &State) -> View {
    // Tiles dark: no cards and nothing stored is drawn.
    let pins = if state.availability == Availability::Off {
        Vec::new()
    } else {
        state
            .stored
            .items
            .iter()
            .map(|item| PinView {
                tile_id: item.tile_id.clone(),
                manifest_cid: item.manifest_cid.clone(),
                name: item.name.clone(),
                short_name: item.short_name.clone(),
                theme_color: item.theme_color.clone(),
                background_color: item.background_color.clone(),
                origin: item.origin.clone(),
                icon: pins::pick_icon(&item.icons, CHIP_PX)
                    .filter(|icon| state.stored.icons.contains_key(&icon.cid))
                    .map(|icon| IconRef {
                        cid: icon.cid.clone(),
                        content_type: icon.content_type.clone(),
                    }),
            })
            .collect()
    };
    View {
        binding: state.binding.clone(),
        availability: state.availability.clone(),
        dashboard_lock_revision: state.lock_revision.clone(),
        refused: state.refused,
        pins,
    }
}

pub fn start(app: tauri::AppHandle) {
    let (input, rx) = watch::channel(Input::default());
    app.manage(Shared {
        input,
        wake: Notify::new(),
        home_visible: AtomicBool::new(false),
        tile_open: AtomicBool::new(false),
        state: Mutex::default(),
    });
    tauri::async_runtime::spawn(run(app, rx));
}

/// Called from the health subscription beside the shared-sources observer.
pub fn observe(app: &tauri::AppHandle, dump: &HealthDump, network: bool) -> bool {
    let state = app.state::<AppState>();
    let Ok(access) = state.credential_access.try_lock() else {
        return true;
    };
    let client = access.as_ref().map(|a| a.client_slot().load());
    let pairing = &dump.sync.pairing;
    let mut input = match client.filter(|c| {
        pairing.phase == PairingPhase::Paired
            && c.gate_open()
            && c.journal_identity().client_cert_sha256 == pairing.binding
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
    app.state::<Shared>().input.send_if_modified(|old| {
        input.connection = old.connection.wrapping_add(u64::from(
            input.online && (!old.online || old.binding != input.binding),
        ));
        if *old == input {
            false
        } else {
            *old = input;
            true
        }
    });
    false
}

fn publish(app: &tauri::AppHandle, mut next: State) {
    let shared = app.state::<Shared>();
    let changed = {
        let mut state = shared.state.lock().unwrap();
        // A pass built on an older status read keeps the newer read's lock.
        if next.binding == state.binding && next.read < state.read {
            next.lock_revision.clone_from(&state.lock_revision);
            next.read = state.read;
            next.synced |= state.synced;
        }
        let seen = crate::web_tile::Published {
            binding: next.binding.clone(),
            on: next.availability != Availability::Off,
            synced: next.synced,
            lock_revision: next.lock_revision.clone(),
        };
        let changed = view_of(&state) != view_of(&next);
        *state = next;
        // Preserve status publication order through synchronous tile revocation.
        crate::web_tile::published(&seen);
        changed
    };
    if changed {
        let _ = app.emit_to("settings", "tiles://changed", ());
    }
}

fn snapshot(app: &tauri::AppHandle) -> State {
    app.state::<Shared>().state.lock().unwrap().clone()
}

fn save(app: &tauri::AppHandle, binding: &str, stored: Option<&Stored>) {
    let state = app.state::<AppState>();
    if let Err(error) = pins::store(&state.sync_config.state_path, binding, stored) {
        tracing::warn!(%error, "could not update the stored tile pins");
    }
}

async fn current(app: &tauri::AppHandle, binding: &str) -> Option<Arc<ObserverClient>> {
    let state = app.state::<AppState>();
    let c = pl_transport_win::access::load_current_client(&state.credential_access).await?;
    let sync = state.sync.lock().ok()?;
    (c.gate_open()
        && c.journal_identity().client_cert_sha256 == binding
        && sync.pairing.phase == PairingPhase::Paired
        && sync.pairing.binding == binding)
        .then_some(c)
}

/// Fetch the icons the current cards draw that aren't on this device yet.
async fn fetch_icons(client: &ObserverClient, stored: &mut Stored) {
    let wanted: Vec<(String, String)> = stored
        .items
        .iter()
        .filter_map(|item| pins::pick_icon(&item.icons, CHIP_PX))
        .filter(|icon| !stored.icons.contains_key(&icon.cid))
        .map(|icon| (icon.cid.clone(), icon.content_type.clone()))
        .collect();
    for (cid, content_type) in wanted {
        if stored.icons.contains_key(&cid) {
            continue;
        }
        if let Some(bytes) = client.tile_icon(&cid, &content_type).await {
            stored.icons.insert(
                cid,
                StoredIcon {
                    content_type,
                    bytes,
                },
            );
        }
    }
    stored.prune_icons(CHIP_PX);
}

/// One pass. Returns whether a transient failure wants an early retry.
async fn sync(app: &tauri::AppHandle, input: &Input, force_pins: bool) -> bool {
    let mut next = snapshot(app);
    if next.binding != input.binding {
        // A new pairing (or none): start from what this pairing stored.
        next = State {
            binding: input.binding.clone(),
            ..State::default()
        };
        if !input.binding.is_empty() {
            let state = app.state::<AppState>();
            if let Some(stored) = pins::read(&state.sync_config.state_path, &input.binding) {
                next.stored = stored;
                next.availability = Availability::Unknown;
            }
        }
        publish(app, next.clone());
    }
    if input.binding.is_empty() {
        return false;
    }
    if !input.online {
        if next.availability != Availability::Off {
            next.availability = Availability::Unknown;
        }
        publish(app, next);
        return false;
    }
    let Some(client) = current(app, &input.binding).await else {
        return false;
    };
    let read = READS.issue();
    let status = match client.status_document().await {
        Ok(status) => pins::decode_status(&status),
        Err(_) => {
            if next.availability != Availability::Off {
                next.availability = Availability::Unknown;
            }
            publish(app, next);
            return true;
        }
    };
    next.lock_revision = status.dashboard_lock_revision;
    next.synced = true;
    next.read = read;
    let rev = match status.availability {
        Availability::Off => {
            // The first status that says off clears what this pairing kept.
            if !next.stored.items.is_empty() || next.stored.pins_rev.is_some() {
                save(app, &input.binding, None);
            }
            next.stored = Stored::default();
            next.availability = Availability::Off;
            next.refused = false;
            publish(app, next);
            return false;
        }
        // Status never decodes to unknown; both keep the last list.
        Availability::Unreadable | Availability::Unknown => {
            next.availability = Availability::Unreadable;
            publish(app, next);
            return false;
        }
        Availability::On(rev) => rev,
    };
    next.availability = Availability::On(rev.clone());
    if !force_pins && next.stored.pins_rev.as_deref() == Some(rev.as_str()) && !next.refused {
        publish(app, next);
        return false;
    }
    let mut retry = false;
    match client.tile_pins(next.stored.pins_rev.as_deref()).await {
        PinsReply::Replace(snapshot) => {
            let mut stored = Stored {
                pins_rev: Some(snapshot.pins_rev),
                items: snapshot.items,
                icons: std::mem::take(&mut next.stored.icons),
            };
            fetch_icons(&client, &mut stored).await;
            if current(app, &input.binding).await.is_none() {
                return false;
            }
            save(app, &input.binding, Some(&stored));
            next.stored = stored;
            next.refused = false;
        }
        PinsReply::NotModified => {
            next.stored.pins_rev = Some(rev);
            next.refused = false;
            let before = next.stored.icons.len();
            fetch_icons(&client, &mut next.stored).await;
            if next.stored.icons.len() != before {
                save(app, &input.binding, Some(&next.stored));
            }
        }
        PinsReply::Off => {
            save(app, &input.binding, None);
            next.stored = Stored::default();
            next.availability = Availability::Off;
        }
        PinsReply::Unavailable => {
            // Not now, for this device. Never an unpair.
            tracing::info!("the journal refused tiles to this device");
            next.refused = true;
        }
        PinsReply::Corrupt => {
            tracing::warn!("the journal's tiles registry is unreadable; keeping the last pins");
        }
        PinsReply::Failed => retry = true,
    }
    publish(app, next);
    retry
}

fn watching(shared: &Shared) -> bool {
    shared.home_visible.load(Ordering::Relaxed) || shared.tile_open.load(Ordering::Relaxed)
}

async fn run(app: tauri::AppHandle, mut input: watch::Receiver<Input>) {
    let shared = app.state::<Shared>();
    let mut retry = false;
    let mut last_connection = None;
    loop {
        let next = input.borrow_and_update().clone();
        let reconnect = last_connection != Some(next.connection);
        last_connection = Some(next.connection);
        retry = sync(&app, &next, reconnect || retry).await;
        let delay = if retry {
            Some(Duration::from_secs(15))
        } else if next.online && watching(&shared) {
            Some(POLL)
        } else {
            None
        };
        tokio::select! {
            changed = input.changed() => if changed.is_err() { break },
            () = shared.wake.notified() => {},
            () = async {
                match delay {
                    Some(delay) => tokio::time::sleep(delay).await,
                    None => std::future::pending::<()>().await,
                }
            } => {},
        }
    }
}

/// What the tile view reads: whether tiles are on for this pairing.
#[allow(dead_code)] // The tile view's seam.
pub fn availability(app: &tauri::AppHandle) -> Availability {
    snapshot(app).availability
}

/// The dashboard lock revision, exactly as status last sent it.
#[allow(dead_code)] // The tile view's seam.
pub fn dashboard_lock_revision(app: &tauri::AppHandle) -> Option<serde_json::Value> {
    snapshot(app).lock_revision
}

/// The pinned tiles, in the journal's order. Empty while tiles are off.
#[allow(dead_code)] // The tile view's seam.
pub fn pins(app: &tauri::AppHandle) -> Vec<PinItem> {
    let state = snapshot(app);
    if state.availability == Availability::Off {
        Vec::new()
    } else {
        state.stored.items
    }
}

/// Keep the 30 s status read going while a tile is open, so a lock change
/// reaches an open tile.
#[allow(dead_code)] // The tile view's seam.
pub fn set_tile_open(app: &tauri::AppHandle, open: bool) {
    let shared = app.state::<Shared>();
    if shared.tile_open.swap(open, Ordering::Relaxed) != open && open {
        shared.wake.notify_one();
    }
}

/// Unpin a tile from home. On success the card leaves at once and the list
/// is read again.
pub async fn unpin(app: &tauri::AppHandle, tile_id: &str) -> UnpinReply {
    let binding = snapshot(app).binding;
    let Some(client) = current(app, &binding).await else {
        return UnpinReply::Failed;
    };
    let reply = client.unpin_tile(tile_id).await;
    if reply == UnpinReply::Done {
        let mut next = snapshot(app);
        if next.binding == binding {
            next.stored.items.retain(|item| item.tile_id != tile_id);
            next.stored.pins_rev = None;
            next.stored.prune_icons(CHIP_PX);
            save(app, &binding, Some(&next.stored));
            publish(app, next);
        }
        app.state::<Shared>().wake.notify_one();
    }
    reply
}

fn paired(app: &tauri::AppHandle) -> bool {
    let state = app.state::<AppState>();
    let paired = state
        .sync
        .lock()
        .map(|sync| sync.pairing.phase == PairingPhase::Paired)
        .unwrap_or(false);
    paired
}

/// What a link may do now, from what the app last knew. Reads nothing.
pub fn link_known(app: &tauri::AppHandle) -> LinkKnown {
    let state = snapshot(app);
    let bound = !state.binding.is_empty();
    plan::link_known(
        paired(app),
        bound && state.synced,
        state.availability != Availability::Off,
        bound && !state.stored.items.is_empty(),
    )
}

/// The tile view's link check: tiles were on when this app last knew. Waits
/// up to `within` while paired and unanswered; reads nothing itself.
pub async fn last_known_on(app: &tauri::AppHandle, within: Duration) -> bool {
    let deadline = tokio::time::Instant::now() + within;
    loop {
        match link_known(app) {
            LinkKnown::On => return true,
            LinkKnown::Off => return false,
            LinkKnown::Wait if tokio::time::Instant::now() >= deadline => return false,
            LinkKnown::Wait => tokio::time::sleep(Duration::from_millis(200)).await,
        }
    }
}

/// Whether `tile.open` may be offered now: only on a decoded status for this
/// pairing, never from the state a pairing starts from. Waits up to `within`
/// for that answer.
pub async fn offered(app: &tauri::AppHandle, within: Duration) -> bool {
    let deadline = tokio::time::Instant::now() + within;
    loop {
        let state = snapshot(app);
        let bound = !state.binding.is_empty();
        let known = plan::offer(
            paired(app) && bound,
            state.synced,
            state.availability != Availability::Off,
        );
        match known {
            Some(on) => return on,
            None if tokio::time::Instant::now() >= deadline => return false,
            None => tokio::time::sleep(Duration::from_millis(200)).await,
        }
    }
}

/// The client for the current pairing, waiting up to `within` for it to
/// connect.
pub async fn client(
    app: &tauri::AppHandle,
    within: Duration,
) -> Option<(String, Arc<ObserverClient>)> {
    let deadline = tokio::time::Instant::now() + within;
    loop {
        let binding = snapshot(app).binding;
        if !binding.is_empty() {
            if let Some(client) = current(app, &binding).await {
                return Some((binding, client));
            }
        }
        if tokio::time::Instant::now() >= deadline {
            return None;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

/// The client for `binding` only, now.
pub async fn client_for(app: &tauri::AppHandle, binding: &str) -> Option<Arc<ObserverClient>> {
    current(app, binding).await
}

/// One fresh status read for a tile open or a lost session, decoded. Not a
/// poller: one call per open or per lost session. Its answer becomes the
/// client's own (in read order), so home, the open tile and the open's
/// recheck all see the same revision; pins follow on the worker.
pub async fn fresh_status(
    app: &tauri::AppHandle,
    binding: &str,
    client: &ObserverClient,
) -> Option<pins::StatusTiles> {
    let read = READS.issue();
    let status = pins::decode_status(&client.status_document().await.ok()?);
    let mut next = snapshot(app);
    // An older read finishing late never overwrites a newer one.
    if next.binding == binding && read > next.read {
        next.lock_revision
            .clone_from(&status.dashboard_lock_revision);
        next.synced = true;
        next.read = read;
        let pins_stale = match &status.availability {
            Availability::On(rev) => next.stored.pins_rev.as_deref() != Some(rev.as_str()),
            _ => true,
        };
        next.availability = match &status.availability {
            Availability::Unknown => Availability::Unreadable,
            other => other.clone(),
        };
        publish(app, next);
        if pins_stale {
            wake(app);
        }
    }
    Some(status)
}

/// Register only against the pairing and capability whose status authorized the view.
pub fn register_if_current(
    app: &tauri::AppHandle,
    binding: &str,
    revision: &plan::LockRevision,
    register: impl FnOnce() -> bool,
) -> bool {
    let shared = app.state::<Shared>();
    let state = shared.state.lock().unwrap();
    state.binding == binding
        && state.availability != Availability::Off
        && plan::LockRevision::from_status(state.lock_revision.as_ref()) == *revision
        && register()
}

/// The dashboard lock revision this app holds now, as the tile view reads it.
pub fn lock_revision_now(app: &tauri::AppHandle) -> tile_host::plan::LockRevision {
    tile_host::plan::LockRevision::from_status(snapshot(app).lock_revision.as_ref())
}

/// Whether `tile_id` is on home now.
pub fn pinned(app: &tauri::AppHandle, tile_id: &str) -> bool {
    pins(app).iter().any(|item| item.tile_id == tile_id)
}

/// Read status again soon (after the tile view learned something changed).
pub fn wake(app: &tauri::AppHandle) {
    app.state::<Shared>().wake.notify_one();
}

#[tauri::command]
pub fn tiles_view(window: tauri::WebviewWindow, app: tauri::AppHandle) -> Option<View> {
    crate::logs::require_settings(&window).ok()?;
    Some(view_of(&snapshot(&app)))
}

/// The home deck tells the client whether it's on screen. Coming on screen
/// (window focus included) reads status at once.
#[tauri::command]
pub fn tiles_watch(window: tauri::WebviewWindow, app: tauri::AppHandle, home: bool) {
    if crate::logs::require_settings(&window).is_err() {
        return;
    }
    let shared = app.state::<Shared>();
    shared.home_visible.store(home, Ordering::Relaxed);
    if home {
        shared.wake.notify_one();
    }
}

/// One stored icon's bytes, base64. Only icons a current card draws.
#[tauri::command]
pub fn tile_icon(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    cid: String,
) -> Option<String> {
    crate::logs::require_settings(&window).ok()?;
    let state = snapshot(&app);
    if state.availability == Availability::Off {
        return None;
    }
    state
        .stored
        .icons
        .get(&cid)
        .map(|icon| pins::encode_icon(&icon.bytes))
}

#[tauri::command]
pub async fn tile_unpin(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    tile_id: String,
) -> Result<(), String> {
    crate::logs::require_settings(&window)?;
    match unpin(&app, &tile_id).await {
        UnpinReply::Done => Ok(()),
        UnpinReply::Unavailable => Err("unavailable".into()),
        UnpinReply::Failed => Err("failed".into()),
    }
}
