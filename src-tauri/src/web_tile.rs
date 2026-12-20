// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The tile view: one tile at a time, in its own top-level window.
//!
//! Every entry (the journal's `tile.open`, a home card, a `solstone://tile/`
//! link, the tile's own reload) runs `tile_host::plan::run_open`, which owns
//! the order of the steps; this file supplies its effects. The tile runs in the
//! `tile-host` controller with its own WebView2 environment, always
//! `Hardened`. Its reads go to the journal's session `/data` route and nowhere
//! else; only `tile_reply` reaches it, and a `host_action` the journal sends is
//! checked and acted on here. Lock events, a lock-revision change, the pairing
//! changing or tiles going off close it.

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, OnceLock};
use std::time::{Duration, Instant};

use observer_model::i18n::{message, Value as Arg};
use pl_transport_win::tile_pins::{PinOrigin, UnpinReply};
use pl_transport_win::tile_view::{self, RelayReply};
use pl_transport_win::ObserverClient;
use serde::Serialize;
use serde_json::Value;
use tauri::Manager;
use tile_host::cache::{Cache, DEFAULT_CAP_BYTES};
use tile_host::plan::{
    self, Entry, Generation, Hello, LinkKnown, LockRevision, ManifestNow, OpenEffects, Outcome,
    ReadEnd, Refusal, Session, SessionGone, SessionSlot, StatusRead, Ticket,
};
use tile_host::window::{MenuItem, MenuLabels, TileWindow, WindowEvent};
use tile_host::{
    descriptor, HardeningProfile, HostKey, OpenOptions, OriginScheme, SolstoneTileHost,
    TilePackage, TilePackageInput, TileScope,
};

/// How long a link waits for the app's first status answer, or a connection.
const LINK_WAIT: Duration = Duration::from_secs(15);
/// How long the other entries wait for a connection.
const ENTRY_WAIT: Duration = Duration::from_secs(2);
/// After a Hello prompt, absence doesn't count for this long.
const PROMPT_GRACE: Duration = Duration::from_secs(5);
/// How often an open tile under the lock checks its time limits.
const LOCK_TICK: Duration = Duration::from_secs(2);

static APP: OnceLock<tauri::AppHandle> = OnceLock::new();
/// Bumped by every lock event. An open captures it before its status read.
static LOCKS: Generation = Generation::new();
/// One open at a time; released when the tile registers.
static OPENING: LazyLock<tokio::sync::Mutex<()>> = LazyLock::new(|| tokio::sync::Mutex::new(()));
/// Authorization for the active tile, including its controller setup.
static OPEN: Mutex<Option<Arc<Live>>> = Mutex::new(None);
/// During reload the old controller closes before the new session opens.
/// Its revision remains a condition of the handoff throughout that interval.
static RELOADING: Mutex<Option<Arc<Live>>> = Mutex::new(None);
/// Hello windows the owner closed before the open finished.
static CANCELLED: LazyLock<Mutex<HashSet<isize>>> = LazyLock::new(Mutex::default);
/// The last pairing a publish named, for the cache purge.
static LAST_BINDING: Mutex<String> = Mutex::new(String::new());
/// The highest status-read sequence published on the current binding.
static LAST_PUBLISHED_READ: AtomicU64 = AtomicU64::new(0);

thread_local! {
    /// The registered tile's UI-thread half.
    static VIEW: RefCell<Option<View>> = const { RefCell::new(None) };
    /// Windows made for a Hello prompt, by handle, until the open registers.
    static PENDING: RefCell<Vec<TileWindow>> = const { RefCell::new(Vec::new()) };
    /// The window a reload keeps while its tile is rebuilt.
    static KEPT: RefCell<Option<TileWindow>> = const { RefCell::new(None) };
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The registered tile, as every thread sees it.
struct Live {
    hwnd: isize,
    tile_id: String,
    binding: String,
    revision: LockRevision,
    manifest_cid: String,
    /// The lock ticket the tile opened under; a reload needs it to hold.
    ticket: Ticket,
    /// Opened under the lock: the away limit applies.
    guarded: bool,
    slot: SessionSlot,
    closed: AtomicBool,
    verifying: AtomicBool,
    reopening: AtomicBool,
    verified_read: AtomicU64,
    cancel: tokio::sync::Notify,
    ready: Mutex<Option<Value>>,
    ready_asked: AtomicBool,
}

impl Live {
    fn alive(&self) -> bool {
        !self.closed.load(Ordering::Acquire) && LOCKS.holds(self.ticket)
    }

    fn revoke(&self) {
        if !self.closed.swap(true, Ordering::AcqRel) {
            self.cancel.notify_waiters();
        }
    }
}

struct View {
    live: Arc<Live>,
    window: TileWindow,
    host: SolstoneTileHost,
    away: plan::Away<Instant>,
}

/// Run `f` on the UI thread later, never inside the caller.
fn defer(f: impl FnOnce() + Send + 'static) {
    let Some(app) = APP.get().cloned() else {
        return;
    };
    tauri::async_runtime::spawn(async move {
        let _ = app.run_on_main_thread(f);
    });
}

/// Run `f` on the UI thread and wait for its answer.
async fn on_ui<T: Send + 'static>(
    app: &tauri::AppHandle,
    f: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.run_on_main_thread(move || {
        let _ = tx.send(f());
    })
    .ok()?;
    rx.await.ok()
}

fn copy(key: &str) -> String {
    message(&format!("windows.tile.{key}"), &[])
}

fn notice(key: &str) {
    let caption = copy("notice.caption");
    let body = copy(key);
    std::thread::spawn(move || platform_win::notice::show(&caption, &body));
}

fn udf_root() -> PathBuf {
    platform_win::local_data_root().join("tile-webview")
}

/// Delete a tile profile once WebView2 lets go of it. Its processes can hold
/// files for a while after close (a crash dump included), so keep trying for
/// about half a minute.
pub(crate) fn remove_profile(dir: PathBuf) {
    std::thread::spawn(move || delete_profile(dir));
}

fn delete_profile(dir: PathBuf) {
    for _ in 0..UDF_DELETE_TRIES {
        if std::fs::remove_dir_all(&dir).is_ok() || !dir.exists() {
            break;
        }
        std::thread::sleep(UDF_DELETE_WAIT);
    }
}

const UDF_DELETE_TRIES: u32 = 60;
const UDF_DELETE_WAIT: Duration = Duration::from_millis(500);

fn cache_root() -> PathBuf {
    platform_win::local_data_root().join("tile-cache")
}

fn cache_for(binding: &str) -> Cache {
    let short: String = binding
        .chars()
        .filter(char::is_ascii_hexdigit)
        .take(16)
        .collect();
    Cache::new(cache_root().join(short), DEFAULT_CAP_BYTES)
}

/// At start: remember the app, and remove any tile profile a previous run
/// left behind.
pub fn init(app: &tauri::AppHandle) {
    let _ = APP.set(app.clone());
    // Snapshot before accepting opens. No background deletion targets the root.
    let root = udf_root();
    if let Ok(entries) = std::fs::read_dir(root) {
        let stale: Vec<_> = entries
            .flatten()
            .filter(|entry| entry.file_name().to_string_lossy().starts_with("udf-"))
            .map(|entry| entry.path())
            .collect();
        if !stale.is_empty() {
            std::thread::spawn(move || {
                for path in stale {
                    delete_profile(path);
                }
            });
        }
    }
}

// ---------------------------------------------------------------- closing

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Why {
    /// No line: the owner closed it, a lock, a reload replacing it.
    Quiet,
    /// "this tile closed. open it again from home if it's still there."
    Closed,
    /// The journal is out of reach.
    Offline,
}

impl Why {
    fn of(gone: SessionGone) -> Self {
        match gone {
            SessionGone::Reopen | SessionGone::Close => Self::Quiet,
            SessionGone::CloseUpdated => Self::Closed,
            SessionGone::Offline => Self::Offline,
        }
    }
}

/// Revoke before dispatch to the UI thread, including opens currently
/// pumping WebView creation messages. A queued close only targets its view.
pub fn lock_event() {
    let target = {
        let open = lock(&OPEN);
        LOCKS.bump();
        open.clone()
    };
    if let Some(live) = target {
        revoke_view(live);
    }
}

fn revoke_view(live: Arc<Live>) {
    live.revoke();
    defer(move || close_if(&live, Why::Quiet));
}

/// What T5 published, every time it publishes.
pub struct Published {
    pub binding: String,
    pub on: bool,
    pub available_on: bool,
    pub synced: bool,
    pub read: u64,
    pub lock_revision: Option<Value>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PackageCheckVerdict {
    Keep,
    Closed,
    Refused,
}

fn package_check_verdict(
    status: u16,
    body: &[u8],
    tile_id: &str,
    manifest_cid: &str,
) -> PackageCheckVerdict {
    if status == 403 {
        return PackageCheckVerdict::Refused;
    }
    if status == 404 || status == 409 {
        let reason = tile_view::reason_code(body);
        if (status == 404 && reason.as_deref() == Some("tile_not_found"))
            || (status == 409 && reason.as_deref() == Some("invalid_state"))
        {
            return PackageCheckVerdict::Closed;
        }
        return PackageCheckVerdict::Keep;
    }
    if status != 200 {
        return PackageCheckVerdict::Keep;
    }
    let Ok(value) = serde_json::from_slice::<Value>(body) else {
        return PackageCheckVerdict::Keep;
    };
    let Some(found_id) = value.get("tile_id").and_then(Value::as_str) else {
        return PackageCheckVerdict::Keep;
    };
    let Some(found_cid) = value.get("manifest_cid").and_then(Value::as_str) else {
        return PackageCheckVerdict::Keep;
    };
    if found_id == tile_id && !found_cid.is_empty() && found_cid != manifest_cid {
        PackageCheckVerdict::Closed
    } else {
        PackageCheckVerdict::Keep
    }
}

struct VerifyGuard(Arc<Live>);
impl Drop for VerifyGuard {
    fn drop(&mut self) {
        self.0.verifying.store(false, Ordering::Release);
    }
}

struct ReopenGuard(Arc<Live>);
impl Drop for ReopenGuard {
    fn drop(&mut self) {
        self.0.verified_read.fetch_max(
            LAST_PUBLISHED_READ.load(Ordering::Acquire),
            Ordering::AcqRel,
        );
        self.0.reopening.store(false, Ordering::Release);
    }
}

fn should_verify_open(live: &Live, seen: &Published, reloading: bool) -> bool {
    !reloading
        && seen.available_on
        && seen.synced
        && seen.read > 0
        && live.alive()
        && !live.reopening.load(Ordering::Acquire)
        && seen.binding == live.binding
        && seen.read > live.verified_read.load(Ordering::Acquire)
}

fn claim_verify(live: &Arc<Live>, seen: &Published, reloading: bool) -> Option<VerifyGuard> {
    if !should_verify_open(live, seen, reloading) {
        return None;
    }
    let guard = live
        .verifying
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .ok()
        .map(|_| VerifyGuard(live.clone()))?;
    // Re-check verified_read after winning the slot in case a concurrent run advanced it.
    if !should_verify_open(live, seen, reloading) {
        return None;
    }
    Some(guard)
}

async fn apply_verify<F, Fut, R>(
    live: Arc<Live>,
    read: u64,
    _guard: VerifyGuard,
    is_reloading: R,
    fetch: F,
) -> Option<Why>
where
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = Option<(u16, Vec<u8>)>>,
    R: Fn() -> bool,
{
    let mut cancelled = std::pin::pin!(live.cancel.notified());
    cancelled.as_mut().enable();
    if !live.alive()
        || live.reopening.load(Ordering::Acquire)
        || is_reloading()
        || read <= live.verified_read.load(Ordering::Acquire)
    {
        return None;
    }
    let outcome = tokio::select! {
        biased;
        () = &mut cancelled => return None,
        res = fetch() => res,
    };
    if !live.alive() || live.reopening.load(Ordering::Acquire) || is_reloading() {
        return None;
    }
    // A newer reopen or verify already advanced verified_read past this poll; drop stale outcome.
    if live.verified_read.fetch_max(read, Ordering::AcqRel) > read {
        return None;
    }
    let (status, body) = outcome?;
    match package_check_verdict(status, &body, &live.tile_id, &live.manifest_cid) {
        PackageCheckVerdict::Keep => None,
        PackageCheckVerdict::Closed => Some(Why::Closed),
        PackageCheckVerdict::Refused => Some(Why::Quiet),
    }
}

fn still_open_and_idle(live: &Arc<Live>) -> bool {
    let open = lock(&OPEN);
    let reloading = lock(&RELOADING);
    reloading.is_none()
        && open.as_ref().is_some_and(|o| Arc::ptr_eq(o, live))
        && live.alive()
        && !live.reopening.load(Ordering::Acquire)
}

fn spawn_verify(live: Arc<Live>, guard: VerifyGuard, read: u64) {
    let Some(app) = APP.get().cloned() else {
        return;
    };
    tauri::async_runtime::spawn(async move {
        let live_for_fetch = live.clone();
        let why = apply_verify(
            live.clone(),
            read,
            guard,
            || lock(&RELOADING).is_some(),
            move || async move {
                let client = crate::tiles::client_for(&app, &live_for_fetch.binding).await?;
                let response = client.tile_package(&live_for_fetch.tile_id).await.ok()?;
                Some((response.status, response.body))
            },
        )
        .await;
        if !still_open_and_idle(&live) {
            return;
        }
        match why {
            Some(Why::Quiet) => revoke_view(live),
            Some(Why::Closed) => close_from_worker(&live, Why::Closed),
            Some(Why::Offline) | None => {}
        }
    });
}

pub fn published(seen: &Published) {
    let claim = {
        let mut last = lock(&LAST_BINDING);
        if seen.binding != *last {
            LAST_PUBLISHED_READ.store(seen.read, Ordering::Release);
        } else {
            LAST_PUBLISHED_READ.fetch_max(seen.read, Ordering::AcqRel);
        }
        if plan::purge_cache(&last, &seen.binding, seen.synced, seen.on) {
            std::thread::spawn(|| {
                let _ = std::fs::remove_dir_all(cache_root());
            });
        }
        let claim = invalidate_if_needed(&last, seen);
        last.clone_from(&seen.binding);
        claim
    };
    if let Some((live, guard, read)) = claim {
        spawn_verify(live, guard, read);
    }
}

fn invalidate_if_needed(last: &str, seen: &Published) -> Option<(Arc<Live>, VerifyGuard, u64)> {
    if (!last.is_empty() && last != seen.binding) || !seen.on {
        lock_event();
        return None;
    }
    let open = lock(&OPEN).clone();
    let reloading = lock(&RELOADING).clone();
    if let Some(live) = open.as_ref().or(reloading.as_ref()).cloned() {
        let now = LockRevision::from_status(seen.lock_revision.as_ref());
        if seen.binding != live.binding || plan::revision_closes(&live.revision, &now) {
            LOCKS.bump();
            revoke_view(live);
            return None;
        }
    }
    let live = open?;
    let guard = claim_verify(&live, seen, reloading.is_some())?;
    Some((live, guard, seen.read))
}

/// Close the registered tile only if it is still `target`.
fn close_if(target: &Arc<Live>, why: Why) {
    close_target(target, why, false);
}

fn close_target(target: &Arc<Live>, why: Why, keep_window: bool) {
    let same = VIEW.with(|v| {
        v.try_borrow().ok().map(|v| {
            v.as_ref()
                .is_some_and(|view| Arc::ptr_eq(&view.live, target))
        })
    });
    match same {
        Some(true) => close_view(why, keep_window),
        Some(false) => {}
        None => {
            let target = target.clone();
            defer(move || close_target(&target, why, keep_window));
        }
    }
}

/// Close the registered tile on the UI thread. `keep_window` on a reload.
fn close_view(why: Why, keep_window: bool) {
    let Some(view) = VIEW.with(|v| v.try_borrow_mut().ok().and_then(|mut v| v.take())) else {
        if VIEW.with(|v| v.try_borrow_mut().is_err()) {
            // Mid-event: try again once the handler returns.
            let current = lock(&OPEN).clone();
            if let Some(live) = current {
                live.revoke();
                defer(move || close_target(&live, why, keep_window));
            }
        }
        return;
    };
    *lock(&OPEN) = None;
    let live = view.live.clone();
    live.revoke();
    view.host.close(false);
    remove_profile(view.host.udf_dir.clone());
    if keep_window {
        KEPT.with(|k| *k.borrow_mut() = Some(view.window));
    } else {
        view.window.destroy();
    }
    if let Some(app) = APP.get().cloned() {
        if !keep_window {
            crate::tiles::set_tile_open(&app, false);
        }
        let binding = live.binding.clone();
        tauri::async_runtime::spawn(async move {
            // Waits for a reopen in flight, so its session is the one closed.
            let Ok(Some(session)) =
                tauri::async_runtime::spawn_blocking(move || live.slot.close()).await
            else {
                return;
            };
            if let Some(client) = crate::tiles::client_for(&app, &binding).await {
                let _ = client.tile_session_close(&session).await;
            }
        });
    }
    match why {
        Why::Quiet => {}
        Why::Closed => notice("notice.closed"),
        Why::Offline => notice("notice.offline"),
    }
}

// ---------------------------------------------------------------- the window

fn menu(pinned: bool) -> MenuLabels {
    MenuLabels {
        reload: copy("menu.reload"),
        more_options: copy("menu.moreoptions"),
        reload_tile: copy("menu.reloadtile"),
        manage: copy("menu.manage"),
        remove: pinned.then(|| message("windows.home.tile.menu.unpin", &[])),
    }
}

fn origin_line(origin: Option<&Value>) -> Option<String> {
    let origin: PinOrigin = serde_json::from_value(origin?.clone()).ok()?;
    match origin {
        PinOrigin::Agent { label } if !descriptor::caption_part(&label).is_empty() => {
            Some(message(
                "windows.home.tile.origin.agent",
                &[("agent", Arg::String(&descriptor::caption_part(&label)))],
            ))
        }
        PinOrigin::OwnerFile => Some(message("windows.home.tile.origin.file", &[])),
        PinOrigin::AtprotoRecord {
            handle_hint: Some(handle),
        } if !descriptor::caption_part(&handle).is_empty() => Some(message(
            "windows.home.tile.origin.record",
            &[("handle", Arg::String(&descriptor::caption_part(&handle)))],
        )),
        PinOrigin::AtprotoRecord { .. } => {
            Some(message("windows.home.tile.origin.record.nohandle", &[]))
        }
        _ => None,
    }
}

/// The window caption: `name · origin`, both made safe for trusted chrome
/// (`descriptor::caption_part`), so a name can't forge or bury the origin.
fn title(name: &str, origin: Option<&Value>) -> String {
    let name = descriptor::caption_part(name);
    let name = if name.is_empty() {
        copy("notice.caption")
    } else {
        name
    };
    match origin_line(origin) {
        Some(origin) => message(
            "windows.tile.window.title",
            &[
                ("name", Arg::String(&name)),
                ("origin", Arg::String(&origin)),
            ],
        ),
        None => name,
    }
}

fn new_window(caption: &str, pinned: bool) -> Option<TileWindow> {
    let made = Rc::new(std::cell::Cell::new(0isize));
    let handle = made.clone();
    let window = TileWindow::create(caption, &menu(pinned), move |event| {
        on_window_event(handle.get(), event);
    })
    .map_err(|error| tracing::warn!(target: "window", label = "tile", %error, "tile window"))
    .ok()?;
    made.set(window.hwnd().0 as isize);
    Some(window)
}

fn on_window_event(hwnd: isize, event: WindowEvent) {
    let is_view = VIEW.with(|v| {
        v.try_borrow()
            .map(|v| {
                v.as_ref()
                    .is_some_and(|view| view.window.hwnd().0 as isize == hwnd)
            })
            .unwrap_or(false)
    });
    if !is_view {
        if matches!(event, WindowEvent::CloseRequested | WindowEvent::Destroyed) {
            // Setup and reentrant callbacks may have authority without
            // a borrowable UI view. Revoke only this window's source.
            let target = lock(&OPEN).clone().filter(|live| live.hwnd == hwnd);
            if let Some(live) = target {
                revoke_view(live);
                return;
            }
        }
        if event == WindowEvent::CloseRequested {
            // A Hello window closed mid-open, or a kept window: the open
            // that owns it sees this at registration.
            lock(&CANCELLED).insert(hwnd);
            PENDING.with(|p| {
                if let Ok(mut pending) = p.try_borrow_mut() {
                    if let Some(at) = pending.iter().position(|w| w.hwnd().0 as isize == hwnd) {
                        pending.remove(at).destroy();
                    }
                }
            });
        }
        return;
    }
    match event {
        WindowEvent::Menu(MenuItem::Reload | MenuItem::ReloadTile) => reload(),
        WindowEvent::Menu(MenuItem::ManageInTiles) => open_journal_page("/app/tiles/".into()),
        WindowEvent::Menu(MenuItem::RemoveFromHome) => remove_from_home(),
        WindowEvent::CloseRequested | WindowEvent::Destroyed => close_view(Why::Quiet, false),
        WindowEvent::Activated(focused) => activated(focused),
        WindowEvent::Resized => with_view(|view| view.host.fit_to_client()),
        WindowEvent::Moved => with_view(|view| view.host.notify_position_changed()),
        WindowEvent::Wake => with_view(|view| {
            view.host.flush_outgoing();
            if view.live.ready_asked.swap(false, Ordering::AcqRel) {
                if let Some(ready) = lock(&view.live.ready).take() {
                    let _ = view.host.send(ready);
                }
            }
        }),
    }
}

fn with_view(f: impl FnOnce(&mut View)) {
    VIEW.with(|v| {
        if let Ok(mut view) = v.try_borrow_mut() {
            if let Some(view) = view.as_mut() {
                f(view);
            }
        }
    });
}

fn activated(focused: bool) {
    let mut target = None;
    with_view(|view| {
        if !view.live.guarded {
            return;
        }
        view.away.focus(focused, Instant::now());
        if crate::dashboard_lock::tile_protected() {
            view.host.set_visible(focused);
        }
        target = Some(view.live.clone());
    });
    // At interval 0 leaving the window closes it now, not at the next tick.
    if let Some(target) = target {
        check_limits(&target);
    }
}

/// Close the tile if it has been away, or the session idle, past the lock's
/// limits (`plan::Away`).
fn check_limits(target: &Arc<Live>) {
    let mut expired = false;
    with_view(|view| {
        if Arc::ptr_eq(&view.live, target) && view.live.guarded {
            expired = view.away.expired(
                Instant::now(),
                crate::dashboard_lock::tile_limits(),
                tile_host::window::input_idle(),
            );
        }
    });
    if expired {
        close_view(Why::Quiet, false);
    }
}

/// While a tile under the lock is open, check its limits every tick.
fn watch_limits(live: Arc<Live>) {
    tauri::async_runtime::spawn(async move {
        while live.alive() {
            tokio::time::sleep(LOCK_TICK).await;
            let target = live.clone();
            defer(move || check_limits(&target));
        }
    });
}

fn reload() {
    let source = lock(&OPEN).clone();
    if let Some(source) = source {
        reload_from(source);
    }
}

fn reload_allowed(source: &Arc<Live>, revision: &LockRevision) -> bool {
    lock(&OPEN).as_ref().is_some_and(|current| {
        Arc::ptr_eq(current, source) && current.alive() && current.revision == *revision
    })
}

fn has_live_tile() -> bool {
    lock(&OPEN).as_ref().is_some_and(|live| live.alive())
}

fn reload_from(source: Arc<Live>) {
    let Some(app) = APP.get().cloned() else {
        return;
    };
    tauri::async_runtime::spawn(async move {
        let _one = OPENING.lock().await;
        if !reload_allowed(&source, &source.revision) {
            return;
        }
        *lock(&RELOADING) = Some(source.clone());
        let outcome = open_serialized(&app, &source.tile_id, Entry::Reload).await;
        *lock(&RELOADING) = None;
        if outcome != Outcome::Opened {
            // A reload that failed after its tile was taken down closes the
            // window it kept, with that cause's line: never an empty window.
            let _ = on_ui(&app, || {
                if let Some(window) = KEPT.with(|k| k.borrow_mut().take()) {
                    lock(&CANCELLED).remove(&(window.hwnd().0 as isize));
                    window.destroy();
                }
            })
            .await;
            // A setup failure may already have consumed KEPT. An early
            // refusal can instead leave the original view fully active.
            if !has_live_tile() {
                crate::tiles::set_tile_open(&app, false);
            }
            tell(&app, Entry::Reload, outcome);
        }
    });
}

fn remove_from_home() {
    let Some(app) = APP.get().cloned() else {
        return;
    };
    let Some(tile_id) = lock(&OPEN).as_ref().map(|live| live.tile_id.clone()) else {
        return;
    };
    tauri::async_runtime::spawn(async move {
        if crate::tiles::unpin(&app, &tile_id).await == UnpinReply::Done {
            defer(move || {
                with_view(|view| {
                    if view.live.tile_id == tile_id {
                        view.window.set_remove_enabled(false);
                    }
                });
            });
        }
    });
}

fn open_journal_page(path: String) {
    let Some(app) = APP.get().cloned() else {
        return;
    };
    tauri::async_runtime::spawn(async move {
        let state = app.state::<crate::app::AppState>();
        let _ = crate::windows::open_journal_at_silent(&state, &app, Some(&app), Some(&path)).await;
    });
}

// ---------------------------------------------------------------- the relay

async fn with_record_lock(
    journal: &tokio::sync::Mutex<()>,
    live: &Live,
    navigate: impl AsyncFnOnce(&tokio::sync::MutexGuard<'_, ()>),
) {
    let guard = journal.lock().await;
    if live.alive() {
        navigate(&guard).await;
    }
}

fn dispatch_record(app: tauri::AppHandle, live: Arc<Live>, path: String) {
    use crate::windows::{self, OpenIntent, OpenJournalError};
    tauri::async_runtime::spawn(async move {
        let state = app.state::<crate::app::AppState>();
        with_record_lock(&state.journal_open_lock, &live, async |guard| {
            let app_ref = &app;
            let state_ref = &*state;
            let active = &*live;
            if !state
                .sync
                .lock()
                .is_ok_and(|s| s.pairing.binding == active.binding)
                || !active.alive()
            {
                return;
            }
            let source = live.clone();
            let navigation = windows::NavigationGuard::new(move || source.alive());
            let surface = windows::RecordSurface {
                app: app_ref,
                guard: navigation.clone(),
            };
            let _ = windows::open_journal_locked(
                guard,
                state_ref,
                &surface,
                OpenIntent::Normal(Some(&path)),
                Some(&active.binding),
                || windows::probe_paired_social_status(state_ref),
                |title, url| async move {
                    if !active.alive() {
                        return Err(OpenJournalError::ConnectionChanged);
                    }
                    windows::launch_guarded_journal_window(
                        app_ref, state_ref, title, url, navigation,
                    )
                    .await
                },
            )
            .await;
        })
        .await;
    });
}

/// One read from the tile, on the crate's worker thread. Blocks until the
/// journal answers or the tile closes. The order (reopen once, retry once,
/// nothing after a close) is `plan::relay_read`'s.
fn relay(app: &tauri::AppHandle, live: &Arc<Live>, payload: Value) -> Result<Value, String> {
    let body = serde_json::to_vec(&payload).map_err(|_| "invalid".to_owned())?;
    let send = |session: &str| {
        tauri::async_runtime::block_on(async {
            // Register for the close signal before checking for it, so a
            // close landing in between still cancels this read.
            let cancelled = live.cancel.notified();
            tokio::pin!(cancelled);
            cancelled.as_mut().enable();
            if !live.alive() {
                return plan::Sent::Cancelled;
            }
            let Some(client) = crate::tiles::client_for(app, &live.binding).await else {
                return plan::Sent::Failed("journal_offline".into());
            };
            tokio::select! {
                biased;
                () = &mut cancelled => plan::Sent::Cancelled,
                answer = client.tile_session_data(session, &body) => {
                    match tile_view::classify_relay(answer.as_ref()) {
                        RelayReply::Reply { tile_reply, open_record } => {
                            plan::Sent::Reply { tile_reply, open_record }
                        }
                        RelayReply::Failed(token) => plan::Sent::Failed(token),
                        RelayReply::SessionGone => plan::Sent::Gone,
                    }
                }
            }
        })
    };
    let alive = || live.alive();
    match plan::relay_read(&live.slot, &alive, send, || reopen(app, live)) {
        ReadEnd::Reply {
            tile_reply,
            open_record,
        } => {
            if let Some(path) = open_record {
                dispatch_record(app.clone(), live.clone(), path);
            }
            Ok(tile_reply)
        }
        ReadEnd::Error(token) => Err(token),
        ReadEnd::Close(gone) => {
            close_from_worker(live, Why::of(gone));
            Err("closed".into())
        }
    }
}

fn close_from_worker(live: &Arc<Live>, why: Why) {
    if !live.alive() {
        return;
    }
    live.revoke();
    let target = live.clone();
    defer(move || close_if(&target, why));
}

/// § 2.2a: one fresh status read and one descriptor read decide whether the
/// lost session was only its idle timeout. Runs once per lost session.
fn reopen(app: &tauri::AppHandle, live: &Arc<Live>) -> Result<String, SessionGone> {
    live.reopening.store(true, Ordering::Release);
    let _reopen = ReopenGuard(live.clone());
    tauri::async_runtime::block_on(async {
        if !live.alive() {
            return Err(SessionGone::Close);
        }
        let Some(client) = crate::tiles::client_for(app, &live.binding).await else {
            return Err(SessionGone::Offline);
        };
        let status = status_read(crate::tiles::fresh_status(app, &live.binding, &client).await);
        let descriptor = client.tile_package(&live.tile_id).await;
        let manifest = match &descriptor {
            Ok(response) if response.status == 200 => {
                match descriptor::parse(&live.tile_id, &response.body) {
                    Ok(found) => Some(found.manifest_cid),
                    Err(_) => None,
                }
            }
            _ => None,
        };
        let now = match (&descriptor, &manifest) {
            (_, Some(cid)) => ManifestNow::Is(cid),
            (Err(_), None) => ManifestNow::Unreachable,
            (Ok(response), None) if matches!(response.status, 502..=504) => {
                ManifestNow::Unreachable
            }
            (Ok(_), None) => ManifestNow::Gone,
        };
        match plan::session_gone(&live.revision, &live.manifest_cid, &status, now) {
            SessionGone::Reopen => {}
            other => return Err(other),
        }
        if !live.alive() {
            return Err(SessionGone::Close);
        }
        let response = match client.tile_session_open(&live.tile_id).await {
            Ok(response) => response,
            Err(_) => return Err(SessionGone::Offline),
        };
        match tile_view::parse_session_open(&live.tile_id, &response.body) {
            Some(opened) if response.status == 200 && opened.manifest_cid == live.manifest_cid => {
                Ok(opened.session_id)
            }
            Some(opened) if response.status == 200 => {
                let _ = client.tile_session_close(&opened.session_id).await;
                Err(SessionGone::CloseUpdated)
            }
            _ => Err(SessionGone::CloseUpdated),
        }
    })
}

fn status_read(status: Option<pl_transport_win::tile_pins::StatusTiles>) -> StatusRead {
    match status {
        None => StatusRead::Unreachable,
        Some(status) => StatusRead::Read {
            tiles_on: status.availability != pl_transport_win::tile_pins::Availability::Off,
            lock: LockRevision::from_status(status.dashboard_lock_revision.as_ref()),
        },
    }
}

// ---------------------------------------------------------------- effects

/// A tile window made for a Hello prompt, by handle.
pub struct Pending(isize);

struct Meta {
    name: String,
    origin: Option<Value>,
}

struct Effects {
    app: tauri::AppHandle,
    tile_id: String,
    client: Mutex<Option<(String, Arc<ObserverClient>)>>,
    meta: Mutex<Option<Meta>>,
    prompted: Mutex<Option<Instant>>,
    hello: Mutex<Option<Hello>>,
}

fn refusal_of(outcome: tile_view::OpenOutcome) -> Refusal {
    match outcome.reason {
        Some("journal_offline") => Refusal::JournalOffline,
        Some("busy") => Refusal::Busy,
        _ => Refusal::NotAvailable,
    }
}

impl Effects {
    fn client(&self) -> Result<(String, Arc<ObserverClient>), Refusal> {
        lock(&self.client).clone().ok_or(Refusal::JournalOffline)
    }

    async fn fetch(
        &self,
        client: &Arc<ObserverClient>,
        cache: &Cache,
        cid: &str,
        size: Option<u64>,
    ) -> Result<Vec<u8>, Refusal> {
        let manifest = size.is_none();
        if let Some(bytes) = cache.get(cid, manifest) {
            return Ok(bytes);
        }
        let answer = match size {
            None => client.tile_manifest(cid).await,
            Some(size) => client.tile_asset(cid, size).await,
        };
        let response = match answer {
            Ok(response) if response.status == 200 => response,
            other => return Err(refusal_of(tile_view::open_failure(other.as_ref()))),
        };
        if !tile_host::verify_cid_v1(cid, &response.body, manifest) {
            return Err(Refusal::NotAvailable);
        }
        cache.put(cid, &response.body, manifest);
        Ok(response.body)
    }
}

impl OpenEffects for Effects {
    type Window = Pending;
    type Package = TilePackage;

    async fn last_known_on(&self) -> bool {
        crate::tiles::last_known_on(&self.app, LINK_WAIT).await
    }

    async fn runtime_version(&self) -> Option<String> {
        tauri::async_runtime::spawn_blocking(|| tile_host::runtime_version().ok().map(|(v, _)| v))
            .await
            .ok()
            .flatten()
    }

    fn lock_ticket(&self) -> Ticket {
        LOCKS.capture()
    }

    fn lock_holds(&self, ticket: Ticket) -> bool {
        LOCKS.holds(ticket)
    }

    async fn status(&self, entry: Entry) -> StatusRead {
        let wait = if entry == Entry::Link {
            LINK_WAIT
        } else {
            ENTRY_WAIT
        };
        let Some((binding, client)) = crate::tiles::client(&self.app, wait).await else {
            return StatusRead::NotConnected;
        };
        let status = status_read(crate::tiles::fresh_status(&self.app, &binding, &client).await);
        *lock(&self.client) = Some((binding, client));
        status
    }

    async fn hello(&self) -> Hello {
        let hello = crate::dashboard_lock::tile_hello(&self.app).await;
        *lock(&self.hello) = Some(hello);
        hello
    }

    fn reload_holds(&self, revision: &LockRevision) -> bool {
        let source = lock(&RELOADING).clone();
        source.is_some_and(|live| reload_allowed(&live, revision))
    }

    async fn focus_if_open(&self, tile_id: &str, revision: &LockRevision) -> bool {
        let tile_id = tile_id.to_owned();
        let revision = revision.clone();
        on_ui(&self.app, move || {
            let mut target = None;
            with_view(|view| {
                let live = &view.live;
                if live.alive()
                    && live.tile_id == tile_id
                    && live.revision == revision
                    && LOCKS.holds(live.ticket)
                {
                    target = Some(view.window.hwnd());
                }
            });
            // Activation events arrive synchronously and borrow the view.
            if let Some(hwnd) = target {
                tile_host::window::focus_window(hwnd);
            }
            target.is_some()
        })
        .await
        .unwrap_or(false)
    }

    async fn hello_window(&self) -> Option<Pending> {
        on_ui(&self.app, || {
            let window = new_window(&copy("notice.caption"), false)?;
            let hwnd = window.hwnd().0 as isize;
            PENDING.with(|p| p.borrow_mut().push(window));
            Some(Pending(hwnd))
        })
        .await
        .flatten()
    }

    async fn hello_prompt(&self, window: &Pending) -> bool {
        let owner = window.0;
        let reason = crate::dashboard_lock::hello_reason();
        let verified = tauri::async_runtime::spawn_blocking(move || {
            platform_win::dashboard_hello::verify(owner, &reason)
        })
        .await
        .unwrap_or(false);
        *lock(&self.prompted) = Some(Instant::now());
        verified && platform_win::is_session_eligible() && !lock(&CANCELLED).contains(&owner)
    }

    fn drop_window(&self, window: Pending) {
        let hwnd = window.0;
        defer(move || {
            lock(&CANCELLED).remove(&hwnd);
            PENDING.with(|p| {
                let mut pending = p.borrow_mut();
                if let Some(at) = pending.iter().position(|w| w.hwnd().0 as isize == hwnd) {
                    pending.remove(at).destroy();
                }
            });
        });
    }

    async fn journal_pin(&self) {
        open_journal_page("/app/tiles/".into());
    }

    async fn close_open_tile(&self, keep_window: bool) {
        let source = lock(&RELOADING).clone();
        let _ = on_ui(&self.app, move || {
            if let Some(live) = source {
                if !reload_allowed(&live, &live.revision) {
                    LOCKS.bump();
                    close_if(&live, Why::Quiet);
                    return;
                }
            }
            close_view(Why::Quiet, keep_window);
        })
        .await;
    }

    async fn package(&self, tile_id: &str) -> Result<(String, TilePackage), Refusal> {
        let (binding, client) = self.client()?;
        let response = match client.tile_package(tile_id).await {
            Ok(response) if response.status == 200 => response,
            other => return Err(refusal_of(tile_view::open_failure(other.as_ref()))),
        };
        let found = descriptor::parse(tile_id, &response.body).map_err(|token| {
            tracing::info!(target: "window", label = "tile", token, "tile descriptor");
            Refusal::NotAvailable
        })?;
        // Refuse a package the host would refuse anyway before fetching any
        // of it. Each size is bounded first, so the total cannot overflow.
        if found.resources.len() > tile_host::package::MAX_RESOURCE_COUNT
            || found
                .resources
                .iter()
                .any(|r| r.size > tile_view::MAX_ASSET_BYTES)
            || found.total_size() > tile_host::package::MAX_TOTAL_BYTES as u64
        {
            return Err(Refusal::NotAvailable);
        }
        let cache = cache_for(&binding);
        let manifest = self
            .fetch(&client, &cache, &found.manifest_cid, None)
            .await?;
        let mut inputs = Vec::with_capacity(found.resources.len());
        for resource in &found.resources {
            let bytes = self
                .fetch(&client, &cache, &resource.cid, Some(resource.size))
                .await?;
            inputs.push(TilePackageInput {
                path: resource.path.clone(),
                content_type: resource.content_type.clone(),
                bytes,
                expected_cid: resource.cid.clone(),
                extra_csp: resource.extra_csp.clone(),
            });
        }
        let package = TilePackage::from_verified_inputs(&manifest, &found.manifest_cid, inputs)
            .map_err(|error| {
                tracing::info!(target: "window", label = "tile", %error, "tile package");
                Refusal::NotAvailable
            })?;
        *lock(&self.meta) = Some(Meta {
            name: found.name,
            origin: found.origin,
        });
        Ok((found.manifest_cid, package))
    }

    async fn session_open(&self, tile_id: &str) -> Result<Session, Refusal> {
        let (_, client) = self.client()?;
        let response = match client.tile_session_open(tile_id).await {
            Ok(response) if response.status == 200 => response,
            other => return Err(refusal_of(tile_view::open_failure(other.as_ref()))),
        };
        let opened =
            tile_view::parse_session_open(tile_id, &response.body).ok_or(Refusal::NotAvailable)?;
        Ok(Session {
            id: opened.session_id,
            manifest_cid: opened.manifest_cid,
            ready: opened.ready,
        })
    }

    fn session_close(&self, session_id: &str) {
        let Ok((_, client)) = self.client() else {
            return;
        };
        let session_id = session_id.to_owned();
        tauri::async_runtime::spawn(async move {
            let _ = client.tile_session_close(&session_id).await;
        });
    }

    fn current_revision(&self) -> LockRevision {
        crate::tiles::lock_revision_now(&self.app)
    }

    async fn register(
        &self,
        window: Option<Pending>,
        package: TilePackage,
        session: &Session,
        revision: LockRevision,
        ticket: Ticket,
        reload: bool,
    ) -> Result<(), Refusal> {
        let Ok((binding, _)) = self.client() else {
            return Err(Refusal::JournalOffline);
        };
        let meta = lock(&self.meta).take();
        let caption = meta
            .as_ref()
            .map(|m| title(&m.name, m.origin.as_ref()))
            .unwrap_or_else(|| copy("notice.caption"));
        let tile_id = self.tile_id.clone();
        let pinned = crate::tiles::pinned(&self.app, &tile_id);
        let hello = lock(&self.hello).unwrap_or(Hello {
            protected: crate::dashboard_lock::tile_protected(),
            journal_admitted: false,
        });
        let guarded = plan::lock_on(&revision, hello);
        let prompted = *lock(&self.prompted);
        let app = self.app.clone();
        let session = session.clone();
        let pending = window.map(|w| w.0);
        on_ui(&self.app, move || {
            register_on_ui(RegisterInput {
                app,
                pending,
                reload,
                package,
                session,
                revision,
                ticket,
                binding,
                tile_id,
                caption,
                pinned,
                guarded,
                prompted,
            })
        })
        .await
        .unwrap_or(Err(Refusal::NotAvailable))
    }
}

struct RegisterInput {
    app: tauri::AppHandle,
    pending: Option<isize>,
    reload: bool,
    package: TilePackage,
    session: Session,
    revision: LockRevision,
    ticket: Ticket,
    binding: String,
    tile_id: String,
    caption: String,
    pinned: bool,
    guarded: bool,
    prompted: Option<Instant>,
}

fn reserve(live: &Arc<Live>) -> bool {
    let mut open = lock(&OPEN);
    if !live.alive() || open.is_some() {
        return false;
    }
    *open = Some(live.clone());
    true
}

fn abandon(live: &Arc<Live>) {
    live.revoke();
    let mut open = lock(&OPEN);
    if open
        .as_ref()
        .is_some_and(|current| Arc::ptr_eq(current, live))
    {
        *open = None;
    }
}

fn register_on_ui(input: RegisterInput) -> Result<(), Refusal> {
    // One tile at a time: a view still registered here (the open flow closes
    // it first, so this is a backstop) is closed, not overwritten.
    close_view(Why::Quiet, false);
    let take_pending = |hwnd: isize| {
        PENDING.with(|p| {
            let mut pending = p.borrow_mut();
            pending
                .iter()
                .position(|w| w.hwnd().0 as isize == hwnd)
                .map(|at| pending.remove(at))
        })
    };
    let window = match (input.pending, input.reload) {
        (Some(hwnd), _) => {
            if lock(&CANCELLED).remove(&hwnd) {
                return Err(Refusal::Locked);
            }
            take_pending(hwnd).ok_or(Refusal::Locked)?
        }
        (None, true) => match KEPT.with(|k| k.borrow_mut().take()) {
            Some(window) => window,
            None => new_window(&input.caption, input.pinned).ok_or(Refusal::NotAvailable)?,
        },
        (None, false) => new_window(&input.caption, input.pinned).ok_or(Refusal::NotAvailable)?,
    };
    if lock(&CANCELLED).remove(&(window.hwnd().0 as isize)) || !LOCKS.holds(input.ticket) {
        window.destroy();
        return Err(Refusal::Locked);
    }
    window.set_title(&input.caption);
    window.set_menu(&menu(input.pinned));
    let revision = input.revision.clone();
    let live = Arc::new(Live {
        hwnd: window.hwnd().0 as isize,
        tile_id: input.tile_id.clone(),
        binding: input.binding.clone(),
        revision: input.revision,
        manifest_cid: input.session.manifest_cid.clone(),
        ticket: input.ticket,
        guarded: input.guarded,
        slot: SessionSlot::new(input.session.id.clone()),
        closed: AtomicBool::new(false),
        verifying: AtomicBool::new(false),
        reopening: AtomicBool::new(false),
        verified_read: AtomicU64::new(LAST_PUBLISHED_READ.load(Ordering::Acquire)),
        cancel: tokio::sync::Notify::new(),
        ready: Mutex::new(Some(input.session.ready.clone())),
        ready_asked: AtomicBool::new(false),
    });
    let scope = TileScope {
        owner_id: input.binding.clone(),
        pin_id: input.tile_id.clone(),
        manifest_cid: input.session.manifest_cid.clone(),
        grant_generation: 1,
    };
    let alive = live.clone();
    let auth: Arc<dyn Fn(&TileScope) -> bool + Send + Sync> = Arc::new(move |_| alive.alive());
    let reader_live = live.clone();
    let reader_app = input.app.clone();
    let reader: tile_host::ReadHandler =
        Arc::new(move |_scope, payload| relay(&reader_app, &reader_live, payload));
    let key_source = live.clone();
    let ready_live = live.clone();
    let waker = window.waker();
    let failed_live = live.clone();
    let profile = udf_root().join(format!("udf-{}", tile_host::new_uuid_v4()));
    let options = OpenOptions {
        // Always Hardened: never a setting, never a fallback.
        profile: HardeningProfile::Hardened,
        scheme: OriginScheme::VirtualHttps,
        udf_dir: profile.clone(),
        fixed_opening_id_for_testing: None,
        on_ready: Some(Box::new(move || {
            ready_live.ready_asked.store(true, Ordering::Release);
            waker.wake();
        })),
        on_reply_queued: Some(Arc::new(move || waker.wake())),
        on_process_failed: Some(Box::new(move || {
            close_from_worker(&failed_live, Why::Closed)
        })),
        on_key: Some(Box::new(move |key| match key {
            HostKey::Close => revoke_view(key_source.clone()),
            HostKey::Reload => {
                let source = key_source.clone();
                defer(move || reload_from(source));
            }
        })),
    };
    let _ = std::fs::create_dir_all(udf_root());
    // Register authority before the first WebView message pump. A transient
    // status change revokes it permanently, even if the revision reverts.
    if !crate::tiles::register_if_current(&input.app, &input.binding, &revision, || reserve(&live))
    {
        window.destroy();
        return Err(Refusal::Locked);
    }
    let host = match SolstoneTileHost::open(
        window.hwnd(),
        input.package,
        scope,
        auth,
        None,
        Some(reader),
        options,
    ) {
        Ok(host) => host,
        Err(error) => {
            tracing::warn!(target: "window", label = "tile", %error, "tile host");
            let refused = if live.alive() {
                Refusal::NotAvailable
            } else {
                Refusal::Locked
            };
            abandon(&live);
            window.destroy();
            remove_profile(profile);
            return Err(refused);
        }
    };
    let hwnd = window.hwnd().0 as isize;
    if input.guarded && crate::dashboard_lock::tile_protected() {
        platform_win::dashboard_hello::protect_preview(hwnd, true);
    }
    host.fit_to_client();
    let mut away = plan::Away::default();
    if let Some(prompted) = input.prompted {
        away.grace(prompted + PROMPT_GRACE);
    }
    if input.guarded {
        // Windows can open the window behind another: it starts away, and
        // covered while the lock protects it.
        let focused = window.is_foreground();
        away.focus(focused, Instant::now());
        if !focused && crate::dashboard_lock::tile_protected() {
            host.set_visible(false);
        }
    }
    if lock(&CANCELLED).remove(&hwnd) || !live.alive() {
        abandon(&live);
        host.close(false);
        remove_profile(profile);
        window.destroy();
        return Err(Refusal::Locked);
    }
    if input.guarded {
        watch_limits(live.clone());
    }
    VIEW.with(|v| {
        *v.borrow_mut() = Some(View {
            live,
            window,
            host,
            away,
        });
    });
    crate::tiles::set_tile_open(&input.app, true);
    Ok(())
}

// ---------------------------------------------------------------- entries

/// Open a tile. Serialized; returns once the tile registers or the open ends.
pub async fn open(app: &tauri::AppHandle, tile_id: &str, entry: Entry) -> Outcome {
    let _one = OPENING.lock().await;
    open_serialized(app, tile_id, entry).await
}

async fn open_serialized(app: &tauri::AppHandle, tile_id: &str, entry: Entry) -> Outcome {
    let effects = Effects {
        app: app.clone(),
        tile_id: tile_id.to_owned(),
        client: Mutex::new(None),
        meta: Mutex::new(None),
        prompted: Mutex::new(None),
        hello: Mutex::new(None),
    };
    let outcome = plan::run_open(&effects, entry, tile_id).await;
    tracing::info!(target: "window", label = "tile", ?entry, ?outcome, "tile open");
    outcome
}

/// Bring Settings forward: what a `solstone://tile/` link did before tiles.
fn surface_settings(app: &tauri::AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let _ = crate::windows::open_settings(&app);
    });
}

/// A card's, link's or reload's outcome, told to the owner where it needs
/// telling. (The journal page tells its own.)
fn tell(app: &tauri::AppHandle, entry: Entry, outcome: Outcome) {
    match outcome {
        Outcome::Opened | Outcome::Refused(Refusal::Locked | Refusal::TilesOff) => {}
        Outcome::Base => surface_settings(app),
        Outcome::Refused(Refusal::JournalOffline) => notice("notice.offline"),
        Outcome::Refused(Refusal::PlatformGate) => notice("notice.gate"),
        Outcome::Refused(Refusal::NotAvailable) if entry == Entry::Link => {
            open_journal_page("/app/tiles/".into());
        }
        Outcome::Refused(Refusal::Busy) => notice("notice.busy"),
        Outcome::Refused(Refusal::NotAvailable) => notice("notice.closed"),
    }
}

/// A `solstone://tile/<id>` link, cold launch or from a second instance.
/// Unless tiles are known on, Settings comes forward at once, as it did
/// before tiles; the open then runs only if status says on.
pub fn open_link(app: &tauri::AppHandle, tile_id: String) {
    let surfaced = crate::tiles::link_known(app) != LinkKnown::On;
    if surfaced {
        surface_settings(app);
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let outcome = open(&app, &tile_id, Entry::Link).await;
        if outcome == Outcome::Base && surfaced {
            let state = app.state::<crate::app::AppState>();
            if state.sync.lock().is_ok_and(|sync| {
                sync.pairing.phase == observer_model::PairingPhase::NotPaired
                    && sync.pairing.detail.is_none()
            }) {
                notice("notice.unpaired");
            }
            return;
        }
        tell(&app, Entry::Link, outcome);
    });
}

/// The journal's `tile.open`: the bridge's status and reason.
pub async fn open_from_dashboard(
    app: &tauri::AppHandle,
    tile_id: &str,
) -> (&'static str, Option<&'static str>) {
    match open(app, tile_id, Entry::Dashboard).await {
        Outcome::Opened => ("opened", None),
        Outcome::Refused(refusal) => (refusal.status(), refusal.reason()),
        Outcome::Base => ("unsupported", None),
    }
}

/// Whether the journal window may offer `tile.open` (`host.tiles`), paired
/// with the monotonic publication version that produced the answer.
pub async fn offered_snapshot(app: &tauri::AppHandle) -> (bool, u64) {
    crate::tiles::offered_snapshot(app, LINK_WAIT).await
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum WebTileOpenResult {
    Opened,
    Unsupported { reason: &'static str },
    Unavailable { reason: &'static str },
}

/// "Open this tile here": a home card's tap.
#[tauri::command]
pub async fn open_web_tile(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    tile_id: String,
    manifest_cid: String,
    title: String,
) -> Result<WebTileOpenResult, String> {
    let _ = (manifest_cid, title);
    crate::logs::require_settings(&window)?;
    if !plan::is_tile_id(&tile_id) {
        return Ok(WebTileOpenResult::Unavailable {
            reason: "not_available",
        });
    }
    let outcome = open(&app, &tile_id, Entry::Card).await;
    tell(&app, Entry::Card, outcome);
    Ok(match outcome {
        Outcome::Opened => WebTileOpenResult::Opened,
        Outcome::Refused(refusal) if refusal.status() == "unsupported" => {
            WebTileOpenResult::Unsupported {
                reason: refusal.reason().unwrap_or("tiles_off"),
            }
        }
        Outcome::Refused(refusal) => WebTileOpenResult::Unavailable {
            reason: refusal.reason().unwrap_or("not_available"),
        },
        Outcome::Base => WebTileOpenResult::Unsupported {
            reason: "tiles_off",
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    static TEST_LOCK: LazyLock<tokio::sync::Mutex<()>> =
        LazyLock::new(|| tokio::sync::Mutex::new(()));

    #[tokio::test]
    async fn publication_and_revocation_prevent_stale_registration_and_record_open() {
        let _guard = TEST_LOCK.lock().await;
        let mut seen = Published {
            binding: "same".into(),
            on: true,
            available_on: true,
            synced: false,
            read: 0,
            lock_revision: Some(Value::String("off".into())),
        };
        assert!(lock(&OPEN).is_none());
        let ticket = LOCKS.capture();
        invalidate_if_needed("same", &seen);
        assert!(LOCKS.holds(ticket));
        seen.binding = "other".into();
        invalidate_if_needed("same", &seen);
        assert!(!LOCKS.holds(ticket));
        let ticket = LOCKS.capture();
        seen.on = false;
        invalidate_if_needed("other", &seen);
        assert!(!LOCKS.holds(ticket));
        let pending = || {
            Arc::new(Live {
                hwnd: 123,
                tile_id: String::new(),
                binding: seen.binding.clone(),
                revision: LockRevision::Off,
                manifest_cid: String::new(),
                ticket: LOCKS.capture(),
                guarded: false,
                slot: SessionSlot::new("session".into()),
                closed: AtomicBool::new(false),
                verifying: AtomicBool::new(false),
                reopening: AtomicBool::new(false),
                verified_read: AtomicU64::new(0),
                cancel: tokio::sync::Notify::new(),
                ready: Mutex::new(None),
                ready_asked: AtomicBool::new(false),
            })
        };
        seen.on = true;
        let opening = pending();
        assert!(reserve(&opening));
        assert!(reload_allowed(&opening, &LockRevision::Off));
        seen.lock_revision = None;
        invalidate_if_needed("other", &seen);
        seen.lock_revision = Some(Value::String("off".into()));
        invalidate_if_needed("other", &seen);
        assert!(!opening.alive());
        assert!(!reload_allowed(&opening, &LockRevision::Off));
        abandon(&opening);
        let handoff = pending();
        assert!(reserve(&handoff));
        assert!(reload_allowed(&handoff, &LockRevision::Off));
        assert!(has_live_tile());
        *lock(&RELOADING) = Some(handoff.clone());
        abandon(&handoff);
        invalidate_if_needed("other", &seen);
        assert!(LOCKS.holds(handoff.ticket));
        seen.lock_revision = None;
        invalidate_if_needed("other", &seen);
        seen.lock_revision = Some(Value::String("off".into()));
        invalidate_if_needed("other", &seen);
        assert!(!LOCKS.holds(handoff.ticket));
        *lock(&RELOADING) = None;
        let locked = pending();
        assert!(reserve(&locked));
        lock_event();
        assert!(!locked.alive());
        abandon(&locked);
        let closing = pending();
        assert!(reserve(&closing));
        revoke_view(closing.clone());
        assert!(!closing.alive());
        abandon(&closing);
        assert!(!has_live_tile());
        let native = pending();
        assert!(reserve(&native));
        on_window_event(native.hwnd, WindowEvent::CloseRequested);
        assert!(!native.alive());
        abandon(&native);
        let live = pending();
        assert!(reserve(&live));
        close_if(&closing, Why::Quiet);
        assert!(has_live_tile());
        assert!(!reload_allowed(&opening, &LockRevision::Off));
        assert!(reload_allowed(&live, &LockRevision::Off));
        abandon(&opening);
        assert!(lock(&OPEN).as_ref().is_some_and(|o| Arc::ptr_eq(o, &live)));
        invalidate_if_needed("other", &seen);
        assert!(live.alive());
        let journal = tokio::sync::Mutex::new(());
        let navigations = std::cell::Cell::new(0);
        with_record_lock(&journal, &live, async |_| navigations.set(1)).await;
        assert_eq!(navigations.get(), 1);
        let guard = journal.lock().await;
        let mut waiting =
            std::pin::pin!(with_record_lock(&journal, &live, async |_| navigations.set(2)));
        let mut cancelled = std::pin::pin!(live.cancel.notified());
        cancelled.as_mut().enable();
        tokio::select! {
            biased;
            _ = &mut waiting => panic!("lock was held"),
            () = async {} => {}
        }
        seen.lock_revision = Some(Value::String("changed".into()));
        invalidate_if_needed("other", &seen);
        assert!(!live.alive());
        *lock(&OPEN) = None;
        drop(guard);
        waiting.await;
        assert_eq!(navigations.get(), 1);
        tokio::time::timeout(Duration::from_secs(1), cancelled)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn package_check_verdict_and_verify_guards() {
        let _guard = TEST_LOCK.lock().await;
        *lock(&OPEN) = None;
        *lock(&RELOADING) = None;
        LAST_PUBLISHED_READ.store(0, Ordering::Release);

        let tid = "tl_0123456789abcdef01234567";
        let cid1 = "bafyreiaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let cid2 = "bafyreibbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        assert_eq!(
            package_check_verdict(403, b"", tid, cid1),
            PackageCheckVerdict::Refused
        );
        assert_eq!(
            package_check_verdict(404, br#"{"reason_code":"tile_not_found"}"#, tid, cid1),
            PackageCheckVerdict::Closed
        );
        assert_eq!(
            package_check_verdict(409, br#"{"reason_code":"invalid_state"}"#, tid, cid1),
            PackageCheckVerdict::Closed
        );
        assert_eq!(
            package_check_verdict(
                200,
                format!(r#"{{"tile_id":"{tid}","manifest_cid":"{cid2}"}}"#).as_bytes(),
                tid,
                cid1
            ),
            PackageCheckVerdict::Closed
        );
        for (status, body) in [
            (
                200u16,
                format!(r#"{{"tile_id":"{tid}","manifest_cid":"{cid1}"}}"#).into_bytes(),
            ),
            (404, b"plain".to_vec()),
            (404, b"{}".to_vec()),
            (404, br#"{"reason_code":"invalid_state"}"#.to_vec()),
            (409, br#"{"reason_code":"tile_not_found"}"#.to_vec()),
            (503, b"".to_vec()),
            (200, b"not json".to_vec()),
            (
                200,
                format!(r#"{{"tile_id":"{tid}","manifest_cid":""}}"#).into_bytes(),
            ),
            (
                200,
                format!(r#"{{"tile_id":"tl_ffffffffffffffffffffffff","manifest_cid":"{cid2}"}}"#)
                    .into_bytes(),
            ),
        ] {
            assert_eq!(
                package_check_verdict(status, &body, tid, cid1),
                PackageCheckVerdict::Keep,
                "expected Keep for status={status}"
            );
        }

        let make_live = |read: u64| {
            Arc::new(Live {
                hwnd: 1,
                tile_id: tid.into(),
                binding: "b1".into(),
                revision: LockRevision::Off,
                manifest_cid: cid1.into(),
                ticket: LOCKS.capture(),
                guarded: false,
                slot: SessionSlot::new("ts_1".into()),
                closed: AtomicBool::new(false),
                verifying: AtomicBool::new(false),
                reopening: AtomicBool::new(false),
                verified_read: AtomicU64::new(read),
                cancel: tokio::sync::Notify::new(),
                ready: Mutex::new(None),
                ready_asked: AtomicBool::new(false),
            })
        };
        let make_seen = |available_on: bool, read: u64| Published {
            binding: "b1".into(),
            on: true,
            available_on,
            synced: true,
            read,
            lock_revision: Some(Value::String("off".into())),
        };

        // Drive the real invalidate_if_needed seam with OPEN and RELOADING.
        let live = make_live(5);
        *lock(&OPEN) = Some(live.clone());
        let seen = make_seen(true, 6);

        // OPEN + RELOADING both Some -> suppressed.
        *lock(&RELOADING) = Some(live.clone());
        assert!(invalidate_if_needed("b1", &seen).is_none());
        *lock(&RELOADING) = None;

        // Unreadable (available_on = false), reopening, and stale read -> suppressed.
        assert!(invalidate_if_needed("b1", &make_seen(false, 6)).is_none());
        assert!(invalidate_if_needed("b1", &make_seen(true, 5)).is_none());
        live.reopening.store(true, Ordering::Release);
        assert!(invalidate_if_needed("b1", &seen).is_none());
        live.reopening.store(false, Ordering::Release);

        // 2-poll dedup while first claim is held.
        let (_, guard1, read1) = invalidate_if_needed("b1", &seen).expect("first claim");
        assert_eq!(read1, 6);
        assert!(invalidate_if_needed("b1", &make_seen(true, 7)).is_none());

        // apply_verify outcomes: 403 -> Quiet, 404/409/changed -> Closed, None -> None.
        let why_403 = apply_verify(
            live.clone(),
            6,
            guard1,
            || false,
            || async { Some((403, Vec::new())) },
        )
        .await;
        assert_eq!(why_403, Some(Why::Quiet));
        assert_eq!(live.verified_read.load(Ordering::Acquire), 6);

        for (r, resp, expected) in [
            (
                7u64,
                Some((404u16, br#"{"reason_code":"tile_not_found"}"#.to_vec())),
                Some(Why::Closed),
            ),
            (
                8,
                Some((409, br#"{"reason_code":"invalid_state"}"#.to_vec())),
                Some(Why::Closed),
            ),
            (
                9,
                Some((
                    200,
                    format!(r#"{{"tile_id":"{tid}","manifest_cid":"{cid2}"}}"#).into_bytes(),
                )),
                Some(Why::Closed),
            ),
            (10, None, None),
        ] {
            let (_, g, _) = invalidate_if_needed("b1", &make_seen(true, r)).expect("claim");
            let why = apply_verify(live.clone(), r, g, || false, move || async move { resp }).await;
            assert_eq!(why, expected);
        }

        // RELOADING flipping true mid-flight drops verdict without advancing verified_read.
        let reloading_flag = Arc::new(AtomicBool::new(false));
        let rf = reloading_flag.clone();
        let (_, g_reload, _) = invalidate_if_needed("b1", &make_seen(true, 11)).expect("claim");
        let why_reload = apply_verify(
            live.clone(),
            11,
            g_reload,
            move || rf.load(Ordering::Acquire),
            move || async move {
                reloading_flag.store(true, Ordering::Release);
                Some((404, br#"{"reason_code":"tile_not_found"}"#.to_vec()))
            },
        )
        .await;
        assert_eq!(why_reload, None);
        assert_eq!(live.verified_read.load(Ordering::Acquire), 10);

        // ReopenGuard advances verified_read from LAST_PUBLISHED_READ and drops stale older verify.
        let (_, g_stale, _) = invalidate_if_needed("b1", &make_seen(true, 12)).expect("claim");
        let live_reopen = live.clone();
        let why_stale = apply_verify(
            live.clone(),
            12,
            g_stale,
            || false,
            move || async move {
                LAST_PUBLISHED_READ.store(15, Ordering::Release);
                live_reopen.reopening.store(true, Ordering::Release);
                let _rg = ReopenGuard(live_reopen.clone());
                drop(_rg);
                Some((403, Vec::new()))
            },
        )
        .await;
        assert_eq!(why_stale, None);
        assert_eq!(live.verified_read.load(Ordering::Acquire), 15);
        assert!(!live.reopening.load(Ordering::Acquire));

        // Cancels cleanly on revoke with timeout on start handshake.
        let (_, guard_cancel, _) = invalidate_if_needed("b1", &make_seen(true, 16)).expect("claim");
        let live_cancel = live.clone();
        let started = Arc::new(tokio::sync::Notify::new());
        let started_inner = started.clone();
        let task = tokio::spawn(async move {
            apply_verify(
                live_cancel,
                16,
                guard_cancel,
                || false,
                move || async move {
                    started_inner.notify_one();
                    std::future::pending().await
                },
            )
            .await
        });
        tokio::time::timeout(Duration::from_secs(2), started.notified())
            .await
            .expect("verify task started");
        live.revoke();
        assert_eq!(task.await.unwrap(), None);
        assert!(!live.verifying.load(Ordering::Acquire));
        *lock(&OPEN) = None;
        *lock(&RELOADING) = None;
    }
}
