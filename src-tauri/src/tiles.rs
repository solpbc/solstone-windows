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

use std::collections::HashSet;
use std::path::Path;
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
    /// True once `observe` has recorded a real pairing/health snapshot.
    /// Prevents `sync` from treating pre-observation `Input::default()` as an unpair.
    observed: bool,
    /// Bumped on every connect and reconnect.
    connection: u64,
}

struct Shared {
    input: watch::Sender<Input>,
    wake: Notify,
    home_visible: AtomicBool,
    tile_open: AtomicBool,
    journal_windows: Mutex<HashSet<String>>,
    state: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    state: State,
    /// Strictly monotonic publication counter for live journal-window
    /// `tile.open` availability updates.
    offer_version: u64,
    /// Last availability pushed to a registered journal window `(label, on, version)`.
    last_pushed: Option<(String, bool, u64)>,
}

fn offer_on(is_paired: bool, state: &State) -> bool {
    is_paired
        && !state.binding.is_empty()
        && state.synced
        && state.availability != Availability::Off
}

fn offer_decision(is_paired: bool, state: &State) -> Option<bool> {
    plan::offer(
        is_paired,
        !state.binding.is_empty() && state.synced,
        state.availability != Availability::Off,
    )
}

fn should_skip_unobserved_sync(input: &Input) -> bool {
    !input.observed
}

impl Inner {
    fn apply_publish(
        &mut self,
        next: State,
        is_paired: bool,
        active_journal_label: Option<&str>,
    ) -> (bool, crate::web_tile::Published, Option<(bool, u64)>) {
        let binding_changed = next.binding != self.state.binding;
        if binding_changed {
            // Reset dedupe tracking across bindings while preserving whether
            // the current window previously received `on = true`.
            let was_on_for_active = active_journal_label.is_some_and(
                |label| matches!(&self.last_pushed, Some((prev, true, _)) if prev == label),
            );
            self.last_pushed = if was_on_for_active {
                active_journal_label.map(|label| (label.to_owned(), true, self.offer_version))
            } else {
                None
            };
        }
        self.offer_version = self.offer_version.saturating_add(1);
        let seen = crate::web_tile::Published {
            binding: next.binding.clone(),
            on: next.availability != Availability::Off,
            available_on: matches!(next.availability, Availability::On(_)),
            synced: next.synced,
            read: next.read,
            lock_revision: next.lock_revision.clone(),
        };
        let changed = view_of(&self.state) != view_of(&next);
        self.state = next;
        let push = if let Some(label) = active_journal_label {
            let offered_now = offer_on(is_paired, &self.state);
            let should_push = if self.state.synced {
                !matches!(
                    &self.last_pushed,
                    Some((prev_label, prev_on, _)) if prev_label == label && *prev_on == offered_now
                )
            } else {
                // Binding reset / unpaired while a journal window remained open:
                // turn off tiles if we had previously turned them on for this label.
                matches!(
                    &self.last_pushed,
                    Some((prev_label, true, _)) if prev_label == label
                )
            };
            if should_push {
                let version = self.offer_version;
                self.last_pushed = Some((label.to_owned(), offered_now, version));
                Some((offered_now, version))
            } else {
                None
            }
        } else {
            None
        };
        (changed, seen, push)
    }

    fn plan_sync_for_window(&mut self, label: &str, is_paired: bool) -> Option<(bool, u64)> {
        if !self.state.synced {
            return None;
        }
        let offered_now = offer_on(is_paired, &self.state);
        self.offer_version = self.offer_version.saturating_add(1);
        let version = self.offer_version;
        self.last_pushed = Some((label.to_owned(), offered_now, version));
        Some((offered_now, version))
    }

    fn clear_pushed_for_label(&mut self, label: &str) {
        if self
            .last_pushed
            .as_ref()
            .is_some_and(|(prev, _, _)| prev == label)
        {
            self.last_pushed = None;
        }
    }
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
    // A list in flight across a local removal or revocation is no longer usable.
    pin_epoch: u64,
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
            pin_epoch: 0,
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
        journal_windows: Mutex::default(),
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
            observed: true,
            connection: 0,
        },
        None => Input {
            observed: true,
            ..Input::default()
        },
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

fn active_journal_host(
    app: &tauri::AppHandle,
) -> Option<(String, Arc<crate::journal_import::Host>)> {
    let state = app.try_state::<AppState>()?;
    let host = state
        .journal_import_host
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    host
}

/// Resolve the result against the live pairing, save and publish in one turn.
/// The caller finishes all network work before entering.
fn publish(
    app: &tauri::AppHandle,
    binding: &str,
    update: impl FnOnce(&State, &Path) -> Option<State>,
) {
    let shared = app.state::<Shared>();
    let (changed, active_journal, push) = {
        let mut inner = shared
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let state = app.state::<AppState>();
        let is_paired = {
            let Ok(sync) = state.sync.lock() else { return };
            let paired = sync.pairing.phase == PairingPhase::Paired;
            if !binding.is_empty() && (!paired || sync.pairing.binding != binding) {
                return;
            }
            paired
        };
        let Some(next) = update(&inner.state, &state.sync_config.state_path) else {
            return;
        };
        let active_journal = active_journal_host(app);
        let active_label = active_journal.as_ref().map(|(label, _)| label.as_str());
        let (changed, seen, push) = inner.apply_publish(next, is_paired, active_label);
        // Preserve status publication order through synchronous tile revocation.
        crate::web_tile::published(&seen);
        (changed, active_journal, push)
    };
    if changed {
        let _ = app.emit_to("settings", "tiles://changed", ());
    }
    if let (Some((label, host)), Some((on, version))) = (active_journal, push) {
        if let Some(window) = app.get_webview_window(&label) {
            host.set_tiles_available(&window, on, version);
        }
    }
}

fn snapshot(app: &tauri::AppHandle) -> State {
    app.state::<Shared>()
        .state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .state
        .clone()
}

/// A refused write belongs to a retired or replaced pairing. An I/O failure
/// still allows the current pairing to use the new list in memory.
fn save(path: &Path, binding: &str, stored: Option<&Stored>) -> bool {
    match pins::store(path, binding, stored) {
        Ok(written) => written,
        Err(error) => {
            tracing::warn!(%error, "could not update the stored tile pins");
            true
        }
    }
}

enum PinUpdate {
    Keep,
    Refused,
    Retry,
    List { epoch: u64, stored: Stored },
}

impl PinUpdate {
    fn from_reply(mut start: State, status: &mut pins::StatusTiles, reply: PinsReply) -> Self {
        match reply {
            PinsReply::Replace(snapshot) => {
                start.stored.pins_rev = Some(snapshot.pins_rev);
                start.stored.items = snapshot.items;
            }
            PinsReply::NotModified => {
                if let Availability::On(rev) = &status.availability {
                    start.stored.pins_rev = Some(rev.clone());
                }
            }
            PinsReply::Off => {
                status.availability = Availability::Off;
                return Self::Keep;
            }
            PinsReply::Unavailable => {
                tracing::info!("the journal refused tiles to this device");
                return Self::Refused;
            }
            PinsReply::Corrupt => {
                tracing::warn!("the journal's tiles registry is unreadable; keeping the last pins");
                return Self::Keep;
            }
            PinsReply::Failed => return Self::Retry,
        }
        Self::List {
            epoch: start.pin_epoch,
            stored: start.stored,
        }
    }
}

impl State {
    fn load(path: &Path, binding: &str) -> Self {
        let mut next = Self {
            binding: binding.to_owned(),
            ..Self::default()
        };
        if !binding.is_empty() {
            if let Some(stored) = pins::read(path, binding) {
                next.stored = stored;
                next.availability = Availability::Unknown;
            }
        }
        next
    }

    fn offline(&self, binding: &str, read: u64) -> Option<Self> {
        if self.binding != binding || self.read != read || self.availability == Availability::Off {
            return None;
        }
        let mut next = self.clone();
        next.availability = Availability::Unknown;
        Some(next)
    }

    fn unpin(&self, path: &Path, binding: &str, tile_id: &str) -> Option<Self> {
        if self.binding != binding || self.availability == Availability::Off {
            return None;
        }
        let mut next = self.clone();
        next.pin_epoch = next.pin_epoch.wrapping_add(1);
        next.stored.items.retain(|item| item.tile_id != tile_id);
        next.stored.pins_rev = None;
        next.stored.prune_icons(CHIP_PX);
        save(path, binding, Some(&next.stored)).then_some(next)
    }

    fn with_read(
        &self,
        path: &Path,
        binding: &str,
        read: u64,
        status: &pins::StatusTiles,
        pins: PinUpdate,
    ) -> Option<Self> {
        if self.binding != binding {
            return None;
        }
        if read <= self.read
            && (self.availability == Availability::Off
                || !matches!(pins, PinUpdate::List { epoch, .. } if epoch == self.pin_epoch))
        {
            return None;
        }
        let mut next = self.clone();
        if read > self.read {
            next.read = read;
            next.synced = true;
            next.lock_revision
                .clone_from(&status.dashboard_lock_revision);
            next.availability = status.availability.clone();
            if next.availability == Availability::Off {
                next.pin_epoch = next.pin_epoch.wrapping_add(1);
                next.stored = Stored::default();
                next.refused = false;
                return save(path, binding, None).then_some(next);
            }
        }
        // A newer status alone does not supersede a useful pin fetch.
        match pins {
            PinUpdate::List { epoch, stored } if epoch == self.pin_epoch => {
                if stored != self.stored && !save(path, binding, Some(&stored)) {
                    return None;
                }
                next.stored = stored;
                next.refused = false;
            }
            PinUpdate::Refused => next.refused = true,
            _ => {}
        }
        Some(next)
    }
}

async fn current_paired_client(app: &tauri::AppHandle) -> Option<(String, Arc<ObserverClient>)> {
    let state = app.state::<AppState>();
    let c = pl_transport_win::access::load_current_client(&state.credential_access).await?;
    let binding = {
        let sync = state.sync.lock().ok()?;
        if sync.pairing.phase != PairingPhase::Paired || sync.pairing.binding.is_empty() {
            return None;
        }
        sync.pairing.binding.clone()
    };
    (c.gate_open() && c.journal_identity().client_cert_sha256 == binding).then_some((binding, c))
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
    if should_skip_unobserved_sync(input) {
        return false;
    }
    let binding = input.binding.as_str();
    publish(app, binding, |live, path| {
        if live.binding == binding || app.state::<Shared>().input.borrow().binding != binding {
            return None;
        }
        Some(State::load(path, binding))
    });
    if binding.is_empty() {
        return false;
    }
    let start = snapshot(app);
    if start.binding != binding {
        return false;
    }
    let offline = |live: &State, _: &Path| live.offline(binding, start.read);
    if !input.online {
        publish(app, binding, offline);
        return false;
    }
    let Some(client) = current(app, binding).await else {
        return false;
    };
    let read = READS.issue();
    let mut status = match client.status_document().await {
        Ok(status) => pins::decode_status(&status),
        Err(_) => {
            publish(app, binding, offline);
            return true;
        }
    };
    let mut change = PinUpdate::Keep;
    if let Availability::On(rev) = &status.availability {
        if force_pins || start.stored.pins_rev.as_ref() != Some(rev) || start.refused {
            let reply = client.tile_pins(start.stored.pins_rev.as_deref()).await;
            change = PinUpdate::from_reply(start, &mut status, reply);
            if let PinUpdate::List { stored, .. } = &mut change {
                fetch_icons(&client, stored).await;
            }
        }
    }
    let retry = matches!(change, PinUpdate::Retry);
    if current(app, binding).await.is_some() {
        publish(app, binding, |live, path| {
            live.with_read(path, binding, read, &status, change)
        });
    }
    retry
}

fn watching(shared: &Shared) -> bool {
    shared.home_visible.load(Ordering::Relaxed)
        || shared.tile_open.load(Ordering::Relaxed)
        || !shared
            .journal_windows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_empty()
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

/// Keep the 30 s status read going while a journal window is open, keyed by
/// window label so a superseded window's teardown never stops polling for its
/// replacement.
pub fn set_journal_open(app: &tauri::AppHandle, label: &str, open: bool) {
    let Some(shared) = app.try_state::<Shared>() else {
        return;
    };
    let should_wake = {
        let mut windows = shared
            .journal_windows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut inner = shared
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        update_journal_windows(&mut windows, &mut inner, label, open)
    };
    if should_wake {
        shared.wake.notify_one();
    }
}

fn update_journal_windows(
    windows: &mut HashSet<String>,
    inner: &mut Inner,
    label: &str,
    open: bool,
) -> bool {
    if open {
        let was_empty = windows.is_empty();
        let inserted = windows.insert(label.to_owned());
        inserted && (was_empty || !inner.state.synced)
    } else {
        windows.remove(label);
        inner.clear_pushed_for_label(label);
        false
    }
}

/// Deliver the latest synced tile availability to a newly registered or
/// reloaded journal window so any `publish()` that landed before registration
/// is never missed.
pub fn sync_journal_window(app: &tauri::AppHandle, label: &str) {
    let Some(shared) = app.try_state::<Shared>() else {
        return;
    };
    let (host, push) = {
        let mut inner = shared
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some((active_label, host)) = active_journal_host(app) else {
            return;
        };
        if active_label != label {
            return;
        }
        let is_paired = paired(app);
        let push = inner.plan_sync_for_window(label, is_paired);
        (host, push)
    };
    if let Some((on, version)) = push {
        if let Some(window) = app.get_webview_window(label) {
            host.set_tiles_available(&window, on, version);
        }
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
        publish(app, &binding, |live, path| {
            live.unpin(path, &binding, tile_id)
        });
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

/// Whether `tile.open` may be offered now and the monotonic publication version
/// that produced the answer: only on a decoded status for this pairing, never
/// from the state a pairing starts from. Waits up to `within` for that answer.
pub async fn offered_snapshot(app: &tauri::AppHandle, within: Duration) -> (bool, u64) {
    let deadline = tokio::time::Instant::now() + within;
    let mut probed_offline = false;
    {
        let shared = app.state::<Shared>();
        let synced = shared
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .state
            .synced;
        if !synced {
            shared.wake.notify_one();
        }
    }
    loop {
        let (state_snap, version) = {
            let shared = app.state::<Shared>();
            let inner = shared
                .state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            (inner.state.clone(), inner.offer_version)
        };
        let is_paired = paired(app);
        let known = offer_decision(is_paired, &state_snap);
        match known {
            Some(offered) => return (offered, version),
            None => {
                if !probed_offline && is_paired {
                    let online = app.state::<Shared>().input.borrow().online;
                    if !online {
                        probed_offline = true;
                        if let Some((binding, client)) = current_paired_client(app).await {
                            let _ = fresh_status(app, &binding, &client).await;
                            continue;
                        }
                    }
                }
                if tokio::time::Instant::now() >= deadline {
                    return (false, version);
                }
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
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
        } else if let Some(paired_client) = current_paired_client(app).await {
            return Some(paired_client);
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
    current(app, binding).await?;
    let mut pins_stale = false;
    publish(app, binding, |live, path| {
        let initial;
        let base = if live.binding.is_empty() {
            initial = State::load(path, binding);
            &initial
        } else {
            live
        };
        let next = base.with_read(path, binding, read, &status, PinUpdate::Keep)?;
        pins_stale = match &status.availability {
            Availability::On(rev) => next.stored.pins_rev.as_ref() != Some(rev),
            _ => true,
        };
        Some(next)
    });
    if pins_stale {
        wake(app);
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
    let inner = shared
        .state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let state = &inner.state;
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn synced_state(binding: &str, status_json: serde_json::Value, read: u64) -> State {
        let decoded = pins::decode_status(&status_json);
        State {
            binding: binding.to_owned(),
            availability: decoded.availability,
            lock_revision: decoded.dashboard_lock_revision,
            refused: false,
            stored: Stored::default(),
            pin_epoch: 0,
            synced: true,
            read,
        }
    }

    #[test]
    fn decoded_status_transitions_preserve_monotonic_versions_and_offline_or_refused_offer() {
        let mut inner = Inner::default();
        let active = Some("journal-1");

        // 1. Initial Off status pushes false with version 1.
        let off_state = synced_state("bind-a", json!({"capabilities": []}), 1);
        let (_, _, push) = inner.apply_publish(off_state, true, active);
        assert_eq!(push, Some((false, 1)));

        // 2. Flip Off -> On pushes true with strictly larger version 2.
        let on_state = synced_state(
            "bind-a",
            json!({"capabilities": ["tiles"], "tiles_pins_rev": "rev-1"}),
            2,
        );
        let (_, _, push) = inner.apply_publish(on_state.clone(), true, active);
        assert_eq!(push, Some((true, 2)));

        // 3. Transient offline (Unknown while synced) keeps tiles offered (no false push).
        let mut offline_state = on_state.clone();
        offline_state.availability = Availability::Unknown;
        let (_, _, push) = inner.apply_publish(offline_state, true, active);
        assert_eq!(push, None);
        assert!(offer_on(true, &inner.state));

        // 4. HTTP 403 on pins (refused = true) still keeps tile.open offered so
        //    open_from_dashboard returns unavailable/not_available rather than unsupported.
        let mut refused_state = on_state;
        refused_state.refused = true;
        let (_, _, push) = inner.apply_publish(refused_state, true, active);
        assert_eq!(push, None);
        assert!(offer_on(true, &inner.state));

        // 5. Explicit Off flips back to false with strictly larger version.
        let off_again = synced_state("bind-a", json!({"capabilities": []}), 3);
        let (_, _, push) = inner.apply_publish(off_again, true, active);
        let (on, version) = push.expect("expected false push on Off");
        assert!(!on);
        assert!(version > 2, "expected version > 2, got {version}");
    }

    #[test]
    fn cold_launch_plan_offer_waits_until_bound_and_synced() {
        // Paired before state.binding is populated must wait (None), never Some(false).
        assert_eq!(offer_decision(true, &State::default()), None);
        assert_eq!(
            offer_decision(
                true,
                &State {
                    binding: "bind-a".into(),
                    synced: false,
                    availability: Availability::Unknown,
                    ..State::default()
                }
            ),
            None
        );
        assert_eq!(
            offer_decision(
                true,
                &State {
                    binding: String::new(),
                    synced: true,
                    availability: Availability::On("rev-1".into()),
                    ..State::default()
                }
            ),
            None
        );
        assert_eq!(
            offer_decision(
                true,
                &synced_state(
                    "bind-a",
                    json!({"capabilities": ["tiles"], "tiles_pins_rev": "rev-1"}),
                    1
                )
            ),
            Some(true)
        );
        assert_eq!(
            offer_decision(
                true,
                &synced_state("bind-a", json!({"capabilities": []}), 1)
            ),
            Some(false)
        );
        assert_eq!(offer_decision(false, &State::default()), Some(false));
        assert!(should_skip_unobserved_sync(&Input::default()));
        assert!(!should_skip_unobserved_sync(&Input {
            observed: true,
            ..Input::default()
        }));
    }

    #[test]
    fn journal_window_lifecycle_handles_preregistration_and_superseded_teardown() {
        let mut inner = Inner::default();
        let mut windows = HashSet::new();

        // Pre-registration publish succeeds while no journal window is registered yet.
        let on_state = synced_state(
            "bind-a",
            json!({"capabilities": ["tiles"], "tiles_pins_rev": "rev-1"}),
            1,
        );
        let (_, _, push) = inner.apply_publish(on_state, true, None);
        assert_eq!(push, None);
        assert_eq!(inner.offer_version, 1);

        // Register journal-1: wakes poller on empty->non-empty and sync delivers the pre-registered state
        // with a strictly bumped version so it dominates any pre-registration host.tiles reply.
        assert!(update_journal_windows(
            &mut windows,
            &mut inner,
            "journal-1",
            true
        ));
        assert_eq!(windows.len(), 1);
        assert_eq!(
            inner.plan_sync_for_window("journal-1", true),
            Some((true, 2))
        );

        // Replace with journal-2 before journal-1 Destroyed arrives.
        assert!(!update_journal_windows(
            &mut windows,
            &mut inner,
            "journal-2",
            true
        ));
        assert_eq!(
            inner.plan_sync_for_window("journal-2", true),
            Some((true, 3))
        );

        // Superseded journal-1 Destroyed must NOT stop watching or wipe journal-2's last_pushed.
        assert!(!update_journal_windows(
            &mut windows,
            &mut inner,
            "journal-1",
            false
        ));
        assert!(windows.contains("journal-2"));
        assert_eq!(inner.last_pushed, Some(("journal-2".into(), true, 3)));

        // Unpair before apply_publish while last_pushed is None strictly bumps offer_version.
        inner.last_pushed = None;
        let version_before = inner.offer_version;
        assert_eq!(
            inner.plan_sync_for_window("journal-2", false),
            Some((false, version_before + 1))
        );

        // Active journal-2 Destroyed clears watching and last_pushed.
        assert!(!update_journal_windows(
            &mut windows,
            &mut inner,
            "journal-2",
            false
        ));
        assert!(windows.is_empty());
        assert_eq!(inner.last_pushed, None);
    }

    const ICON: &str = "bafkreidyipv2axmgxe2kjwqqqmqher2rfb3npr6au6zc77cynfl3zia3lu";

    fn finish_icon(change: &mut PinUpdate) {
        let PinUpdate::List { stored, .. } = change else {
            panic!("list expected")
        };
        stored.icons.insert(
            ICON.into(),
            StoredIcon {
                content_type: "image/png".into(),
                bytes: b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0@\0\0\0@".to_vec(),
            },
        );
    }

    fn fixture() -> (tempfile::TempDir, std::path::PathBuf, State) {
        let dir = tempfile::tempdir().expect("tempdir");
        let state_path = dir.path().join("pairing.json");
        let cred = pl_transport_win::Credential {
            client_key_pem: "TEST-KEY".to_owned(),
            client_cert_pem: "CERT-TILES-TEST".to_owned(),
            ca_chain_pem: vec!["TEST-CA".to_owned()],
            ca_fp_prefix: vec![7; 16],
            instance_id: "inst-tiles-test".to_owned(),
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
        .save(&state_path)
        .expect("save paired state");

        let card = |id: &str| PinItem {
            tile_id: id.into(),
            manifest_cid: "manifest".into(),
            name: id.into(),
            short_name: None,
            theme_color: None,
            background_color: None,
            icons: vec![pins::PinIcon {
                cid: ICON.into(),
                content_type: "image/png".into(),
                sizes: Some("64x64".into()),
                purpose: None,
            }],
            origin: PinOrigin::OwnerFile,
            pinned_at_ms: 1,
        };
        let stored = Stored {
            pins_rev: Some("r1".into()),
            items: vec![card("a"), card("b")],
            ..Stored::default()
        };
        assert!(pins::store(&state_path, &binding, Some(&stored)).unwrap());
        let state = State::load(&state_path, &binding);
        (dir, state_path, state)
    }

    fn on(rev: &str) -> pins::StatusTiles {
        pins::StatusTiles {
            availability: Availability::On(rev.into()),
            dashboard_lock_revision: Some(json!(rev)),
        }
    }

    fn replies(start: &State) -> [PinsReply; 2] {
        [
            PinsReply::Replace(pins::PinsSnapshot {
                pins_rev: "r2".into(),
                items: start.stored.items.clone(),
            }),
            PinsReply::NotModified,
        ]
    }

    #[test]
    fn icons_finishing_after_unpin_keep_the_removal_even_offline() {
        for index in 0..2 {
            let (_dir, path, start) = fixture();
            let binding = &start.binding;
            let mut status = on("r2");
            let mut pending =
                PinUpdate::from_reply(start.clone(), &mut status, replies(&start)[index].clone());
            let removed = start.unpin(&path, binding, "a").unwrap();
            let saved = || std::fs::read(path.with_extension("tiles.json")).unwrap();
            let good = saved();
            finish_icon(&mut pending);
            let next = removed
                .with_read(&path, binding, 2, &status, pending)
                .unwrap();
            let mut inner = Inner::default();
            let (_, seen, _) = inner.apply_publish(next, true, None);
            assert_eq!(seen.lock_revision, Some(json!("r2")));
            assert_eq!(saved(), good);
            let offline = State::load(&path, binding);
            assert_eq!(offline.stored, inner.state.stored);
            assert_eq!(offline.stored.pins_rev, None);
            assert_eq!(view_of(&offline).pins, view_of(&inner.state).pins);
            assert_eq!(view_of(&offline).pins.len(), 1);
            assert_eq!(view_of(&offline).pins[0].tile_id, "b");
        }
    }

    #[test]
    fn an_older_not_modified_can_still_supply_a_missing_icon() {
        let (_dir, path, start) = fixture();
        let binding = &start.binding;
        let mut status = on("r1");
        let mut pending = PinUpdate::from_reply(start.clone(), &mut status, PinsReply::NotModified);
        let live = start
            .with_read(&path, binding, 3, &on("r3"), PinUpdate::Keep)
            .unwrap();
        assert!(view_of(&live).pins[0].icon.is_none());
        finish_icon(&mut pending);
        let next = live.with_read(&path, binding, 2, &status, pending).unwrap();
        assert_eq!(next.lock_revision, Some(json!("r3")));
        assert_eq!(next.availability, Availability::On("r3".into()));
        assert_eq!(view_of(&next).pins[0].icon.as_ref().unwrap().cid, ICON);
        assert_eq!(pins::read(&path, binding).unwrap(), next.stored);
    }

    #[test]
    fn newer_status_keeps_its_lock_and_cards_when_an_older_read_says_off() {
        let (_dir, path, start) = fixture();
        let binding = &start.binding;
        let bytes = || std::fs::read(path.with_extension("tiles.json")).unwrap();
        let saved = bytes();
        let live = start
            .with_read(&path, binding, 3, &on("r3"), PinUpdate::Keep)
            .unwrap();
        assert!(live.offline(binding, start.read).is_none());
        let mut status = on("r2");
        let stale = PinUpdate::from_reply(start.clone(), &mut status, PinsReply::Off);
        assert!(live.with_read(&path, binding, 2, &status, stale).is_none());
        assert_eq!(bytes(), saved);
        assert_eq!(view_of(&live).pins.len(), 2);
        assert_eq!(live.lock_revision, Some(json!("r3")));
        for reply in [
            PinsReply::Unavailable,
            PinsReply::Corrupt,
            PinsReply::Failed,
        ] {
            let mut status = on("r4");
            let change = PinUpdate::from_reply(live.clone(), &mut status, reply.clone());
            let next = live.with_read(&path, binding, 4, &status, change).unwrap();
            assert_eq!(next.refused, reply == PinsReply::Unavailable);
            assert_eq!(view_of(&next).pins, view_of(&live).pins);
            assert_eq!(bytes(), saved);
        }
    }

    #[test]
    fn off_revokes_pending_lists_and_a_late_unpin_cannot_recreate_the_cache() {
        let (_dir, path, start) = fixture();
        let binding = &start.binding;
        let mut status = on("r1");
        let change = PinUpdate::from_reply(start.clone(), &mut status, PinsReply::Off);
        let off = start.with_read(&path, binding, 2, &status, change).unwrap();
        assert!(!offer_on(true, &off));
        assert!(view_of(&off).pins.is_empty());
        assert!(off.unpin(&path, binding, "a").is_none());
        let live = off
            .with_read(&path, binding, 3, &on("r3"), PinUpdate::Keep)
            .unwrap();
        for reply in replies(&start) {
            let delayed = || PinUpdate::from_reply(start.clone(), &mut on("r1"), reply.clone());
            for read in [1, 2] {
                assert!(off
                    .with_read(&path, binding, read, &on("r1"), delayed())
                    .is_none());
            }
            assert!(live
                .with_read(&path, binding, 1, &on("r1"), delayed())
                .is_none());
            assert!(view_of(&live).pins.is_empty());
            assert!(!path.with_extension("tiles.json").exists());
        }
    }

    #[test]
    fn save_eligibility_allows_off_to_on_and_blocks_superseded_revocation() {
        let (_dir, path, start) = fixture();
        let binding = &start.binding;
        let off = start
            .with_read(
                &path,
                binding,
                1,
                &pins::decode_status(&json!({})),
                PinUpdate::Keep,
            )
            .unwrap();
        let fetch =
            || PinUpdate::from_reply(off.clone(), &mut on("r2"), replies(&start)[0].clone());
        let newer = off
            .with_read(&path, binding, 3, &on("r3"), PinUpdate::Keep)
            .unwrap();
        let changed = State::load(&path, "other");
        assert!(changed
            .with_read(&path, binding, 2, &on("r2"), fetch())
            .is_none());
        assert!(changed
            .with_read(&path, binding, 4, &on("r4"), PinUpdate::Keep)
            .is_none());
        assert!(!path.with_extension("tiles.json").exists());
        let next = newer
            .with_read(&path, binding, 2, &on("r2"), fetch())
            .unwrap();
        assert_eq!(next.availability, Availability::On("r3".into()));
        assert_eq!(next.lock_revision, Some(json!("r3")));
        assert_eq!(pins::read(&path, binding).unwrap(), next.stored);
        assert_eq!(view_of(&next).pins.len(), 2);
        let fresh = off
            .with_read(&path, binding, 2, &on("r2"), fetch())
            .unwrap();
        assert_eq!(fresh.stored, next.stored);
        std::fs::remove_file(&path).unwrap();
        let unavailable = pins::decode_status(&json!({}));
        assert!(fresh
            .with_read(&path, binding, 4, &unavailable, PinUpdate::Keep)
            .is_none());
        assert_eq!(pins::read(&path, binding).unwrap(), fresh.stored);
        assert!(off
            .with_read(&path, binding, 2, &on("r2"), fetch())
            .is_none());
    }

    #[test]
    fn apply_publish_sets_available_on_and_read() {
        let mut inner = Inner::default();
        let on_state = synced_state(
            "b1",
            json!({"capabilities": ["tiles"], "tiles_pins_rev": "r1"}),
            4,
        );
        let (_, seen_on, _) = inner.apply_publish(on_state, true, None);
        assert!(seen_on.on);
        assert!(seen_on.available_on);
        assert_eq!(seen_on.read, 4);

        let unreadable_state = synced_state(
            "b1",
            json!({"capabilities": ["tiles"], "tiles_pins_rev": null}),
            5,
        );
        let (_, seen_unreadable, _) = inner.apply_publish(unreadable_state, true, None);
        assert!(seen_unreadable.on);
        assert!(!seen_unreadable.available_on);
        assert_eq!(seen_unreadable.read, 5);

        let off_state = synced_state("b1", json!({"capabilities": []}), 6);
        let (_, seen_off, _) = inner.apply_publish(off_state, true, None);
        assert!(!seen_off.on);
        assert!(!seen_off.available_on);
        assert_eq!(seen_off.read, 6);
    }
}
