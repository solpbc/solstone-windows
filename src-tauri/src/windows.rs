// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! On-demand windows: Settings, About, and the paired journal.
//!
//! A current journal can stay hidden between opens. The process stays
//! tray-resident. None is auto-shown at launch. Settings panes: Status + Sources
//! (Wave 1); Pairing (Wave 2). Our bundled window roots carry AutomationIds
//! from the contract SoT (`observer_contract::settings::WINDOW_ROOT`,
//! `observer_contract::about::WINDOW_ROOT`); the journal is external content.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use std::time::Instant;

use observer_log::{
    classify_journal_open_failure, strip_cap, usable_failure_reason, UsableFailureReason,
};
use tauri::webview::{PageLoadEvent, ScrollBarStyle};
use tauri::{Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tokio::sync::{oneshot, Notify};

const WEBVIEW_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,OverscrollHistoryNavigation,msExperimentalScrolling --disable-pinch";
// Generous by design: first WebView2 startup plus the loopback bridge and PL/TLS
// dial can be slow. A delayed real success is preferable to a spurious failure.
const JOURNAL_READY_TIMEOUT: Duration = Duration::from_secs(45);

/// Every window here shares one WebView2 user data folder, and WebView2 refuses to
/// start a webview whose environment options differ from a webview already running
/// in that folder. Every window takes its options from here so they always match.
/// Pass `Some(profile_name)` for the paired journal window's persistent named profile
/// inside that single shared environment; pass `None` for Settings and About (`Default`).
fn shared_webview_environment<'a>(
    app: &tauri::AppHandle,
    builder: WebviewWindowBuilder<'a, tauri::Wry, tauri::AppHandle>,
    profile_name: Option<&str>,
) -> tauri::Result<WebviewWindowBuilder<'a, tauri::Wry, tauri::AppHandle>> {
    let builder = builder
        .additional_browser_args(WEBVIEW_ARGS)
        .scroll_bar_style(ScrollBarStyle::FluentOverlay);
    let bootstrap = serde_json::json!({
        "locale": observer_model::i18n::locale(),
        "formatLocale": platform_win::locale::format_locale(),
    });
    let builder =
        builder.initialization_script(format!("globalThis.__SOLSTONE_LOCALE__ = {bootstrap};"));
    #[cfg(windows)]
    let builder = {
        // Tauri's default WebView2 UDF is appLocalDataDir. Keep it shared by all
        // windows, matching the prior factory's profile and browser flags.
        let directory = app.path().app_local_data_dir()?;
        let environment = match profile_name {
            Some(name) => platform_win::locale::webview_environment_with_profile(
                &directory,
                WEBVIEW_ARGS,
                name,
            ),
            None => platform_win::locale::webview_environment(&directory, WEBVIEW_ARGS),
        }
        .map_err(|error| tauri::Error::Io(std::io::Error::other(error.to_string())))?;
        builder.with_environment(environment)
    };
    #[cfg(not(windows))]
    let _ = (app, profile_name);
    Ok(builder)
}

fn prepared_journal_profiles() -> &'static std::sync::Mutex<HashMap<PathBuf, String>> {
    static PREPARED: OnceLock<std::sync::Mutex<HashMap<PathBuf, String>>> = OnceLock::new();
    PREPARED.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

struct PreparedProfileGuard {
    state_path: PathBuf,
}

impl PreparedProfileGuard {
    fn set(state_path: PathBuf, profile_name: String) -> Self {
        prepared_journal_profiles()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(state_path.clone(), profile_name);
        Self { state_path }
    }
}

impl Drop for PreparedProfileGuard {
    fn drop(&mut self) {
        prepared_journal_profiles()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&self.state_path);
    }
}

fn take_prepared_journal_profile(state_path: &Path) -> Option<String> {
    prepared_journal_profiles()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .remove(state_path)
}

fn live_journal_profiles() -> &'static std::sync::Mutex<HashMap<String, String>> {
    static LIVE: OnceLock<std::sync::Mutex<HashMap<String, String>>> = OnceLock::new();
    LIVE.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

#[cfg(windows)]
fn remember_live_journal_profile(label: &str, profile_name: &str) {
    live_journal_profiles()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(label.to_owned(), profile_name.to_owned());
}

fn live_journal_profile(label: &str) -> Option<String> {
    live_journal_profiles()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(label)
        .cloned()
}

#[cfg(windows)]
fn forget_live_journal_profile(label: &str) -> Option<String> {
    live_journal_profiles()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .remove(label)
}

fn snapshot_live_journal_profiles() -> BTreeSet<String> {
    live_journal_profiles()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .values()
        .cloned()
        .collect()
}

type BridgeShutdownMap =
    std::sync::Mutex<HashMap<PathBuf, Vec<tauri::async_runtime::JoinHandle<()>>>>;

fn draining_journal_bridges() -> &'static BridgeShutdownMap {
    static DRAINING: OnceLock<BridgeShutdownMap> = OnceLock::new();
    DRAINING.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

fn active_bridge_generations() -> &'static std::sync::Mutex<HashMap<PathBuf, u64>> {
    static GENERATIONS: OnceLock<std::sync::Mutex<HashMap<PathBuf, u64>>> = OnceLock::new();
    GENERATIONS.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

fn next_bridge_generation(state_path: &Path) -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let generation = NEXT.fetch_add(1, Ordering::Relaxed);
    active_bridge_generations()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(state_path.to_path_buf(), generation);
    generation
}

fn current_bridge_generation(state_path: &Path) -> Option<u64> {
    active_bridge_generations()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(state_path)
        .copied()
}

pub(crate) fn enqueue_draining_journal_bridge(
    state_path: PathBuf,
    handle: pl_transport_win::journal_bridge::JournalBridgeHandle,
) {
    let task = tauri::async_runtime::spawn(async move {
        handle.shutdown_and_wait().await;
    });
    draining_journal_bridges()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .entry(state_path)
        .or_default()
        .push(task);
}

#[cfg(windows)]
fn take_journal_controller(
    window: &WebviewWindow,
) -> Option<platform_win::dashboard_hello::WebViewController> {
    thread_local! {
        static SLOT: std::cell::RefCell<Option<platform_win::dashboard_hello::WebViewController>> =
            const { std::cell::RefCell::new(None) };
    }
    if window
        .with_webview(|webview| {
            let controller = webview.controller();
            SLOT.with(|slot| *slot.borrow_mut() = Some(controller));
        })
        .is_err()
    {
        return None;
    }
    SLOT.with(|slot| slot.borrow_mut().take())
}

/// Sweep retired and orphaned pairing-scoped journal WebView2 profiles under
/// Tauri's `app_local_data_dir()` (plus `WEBVIEW2_USER_DATA_FOLDER` if set).
pub(crate) fn sweep_pending_journal_origins(app: &tauri::AppHandle) {
    let Some(state) = app.try_state::<crate::app::AppState>() else {
        return;
    };
    let default_udf = match app.path().app_local_data_dir() {
        Ok(dir) => dir,
        Err(error) => {
            tracing::warn!(
                target: "window",
                error = %error,
                "unable to resolve app_local_data_dir for journal profile sweep"
            );
            return;
        }
    };
    let roots = pl_transport_win::journal_origin::effective_udf_roots(&default_udf);
    let live = snapshot_live_journal_profiles();
    let report = pl_transport_win::journal_origin::sweep_pending_under(
        &state.sync_config.state_path,
        &roots,
        &live,
    );
    if !report.removed.is_empty() || !report.retained.is_empty() {
        tracing::info!(
            target: "window",
            removed = report.removed.len(),
            retained = report.retained.len(),
            "journal profile sweep"
        );
    }
}

fn spawn_journal_origin_sweep(app: &tauri::AppHandle) {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        sweep_pending_journal_origins(&handle);
    });
}

fn sweep_if_no_other_windows(app: &tauri::AppHandle, closing_label: &str) {
    let other_open = app
        .webview_windows()
        .keys()
        .any(|label| label != closing_label);
    if !other_open {
        spawn_journal_origin_sweep(app);
    }
}

fn caption_is_dark(window: &WebviewWindow) -> bool {
    matches!(window.theme(), Ok(tauri::Theme::Dark))
}

/// Day ground, used only until the page reports the sun-arc frame.
fn caption_stand_in(dark: bool) -> (u8, u8, u8) {
    if dark {
        (0x39, 0x2E, 0x26)
    } else {
        (0xFE, 0xFC, 0xF8)
    }
}

type CaptionColors = std::sync::Mutex<std::collections::HashMap<String, (u8, u8, u8)>>;

fn caption_colors() -> &'static CaptionColors {
    static COLORS: OnceLock<CaptionColors> = OnceLock::new();
    COLORS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

fn remembered_caption(label: &str) -> Option<(u8, u8, u8)> {
    caption_colors()
        .lock()
        .ok()
        .and_then(|colors| colors.get(label).copied())
}

fn remember_caption(label: &str, color: (u8, u8, u8)) {
    if let Ok(mut colors) = caption_colors().lock() {
        colors.insert(label.to_string(), color);
    }
}

/// Color the native caption and hide its text. Decorations stay, so Windows
/// keeps drawing the buttons. A refused call (Windows 10) leaves the system
/// caption in place.
fn paint_caption(window: &WebviewWindow, red: u8, green: u8, blue: u8) {
    remember_caption(window.label(), (red, green, blue));
    #[cfg(windows)]
    {
        if let Ok(hwnd) = window.hwnd() {
            let _ = platform_win::caption_color::apply_caption_colors(
                hwnd.0 as isize,
                red,
                green,
                blue,
            );
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (window, red, green, blue);
    }
}

pub(crate) fn paint_caption_rgb(window: &WebviewWindow, red: u8, green: u8, blue: u8) {
    // Home has no title bar to color.
    if window.label() == "settings" {
        return;
    }
    paint_caption(window, red, green, blue);
}

fn paint_remembered_caption(window: &WebviewWindow) {
    let (red, green, blue) = remembered_caption(window.label())
        .unwrap_or_else(|| caption_stand_in(caption_is_dark(window)));
    paint_caption(window, red, green, blue);
}

fn bind_caption(window: &WebviewWindow) {
    paint_remembered_caption(window);
    let caption_window = window.clone();
    window.on_window_event(move |event| {
        if matches!(
            event,
            tauri::WindowEvent::ThemeChanged(_) | tauri::WindowEvent::Focused(true)
        ) {
            paint_remembered_caption(&caption_window);
        }
    });
}

pub(crate) fn settings_proof_eligible(app: &tauri::AppHandle) -> bool {
    app.get_webview_window("settings").is_some_and(|window| {
        #[cfg(windows)]
        {
            window
                .hwnd()
                .is_ok_and(|hwnd| platform_win::window_focus::is_foreground_root(hwnd.0 as isize))
        }
        #[cfg(not(windows))]
        {
            window.is_visible().unwrap_or(false)
                && !window.is_minimized().unwrap_or(true)
                && window.is_focused().unwrap_or(false)
        }
    })
}

pub(crate) fn revoke_settings_proof(app: &tauri::AppHandle, force_notice: bool) {
    let mut revoked = false;
    if let Some(state) = app.try_state::<crate::app::AppState>() {
        if let Ok(mut proof) = state.proof.lock() {
            if proof.source().is_some() {
                proof.close();
                revoked = true;
            }
        }
        if revoked {
            let _ = state
                .commands
                .send(capture_engine::EngineCommand::ClearPreviews);
        }
    }
    if revoked || force_notice {
        let _ = app.emit_to("settings", "proof://inactive", ());
    }
}

pub enum OpenJournalError {
    Unpaired,
    OpenFailed,
    ConnectionChanged,
}

impl OpenJournalError {
    pub fn token(&self) -> &'static str {
        match self {
            Self::Unpaired => "unpaired",
            Self::OpenFailed => "open_failed",
            Self::ConnectionChanged => "connection_changed",
        }
    }
}

pub fn open_dashboard_settings(app: &tauri::AppHandle) -> tauri::Result<()> {
    open_settings_internal(app, "dashboard-lock")
}

pub(crate) fn open_settings_internal(
    app: &tauri::AppHandle,
    destination: &'static str,
) -> tauri::Result<()> {
    on_ui_thread(app, move |app| build_settings(&app, destination))
}

fn on_ui_thread(
    app: &tauri::AppHandle,
    build: impl FnOnce(tauri::AppHandle) -> tauri::Result<()> + Send + 'static,
) -> tauri::Result<()> {
    let (sender, receiver) = std::sync::mpsc::channel();
    let handle = app.clone();
    // Tauri executes this inline when already on its main thread. Otherwise
    // only the worker waits; WebView2 creation pumps callbacks on the UI STA.
    app.run_on_main_thread(move || {
        let _ = sender.send(build(handle));
    })?;
    receiver
        .recv()
        .map_err(|_| tauri::Error::FailedToReceiveMessage)?
}

/// Per-window minimized-state transition tracker so `settings://minimized` emits
/// only on genuine `false <-> true` transitions, ignores transient query errors,
/// and never leaks state across recreated Settings windows.
#[derive(Debug, Default)]
pub(crate) struct MinimizedTracker {
    minimized: bool,
}

impl MinimizedTracker {
    pub(crate) fn update<E>(&mut self, query: Result<bool, E>) -> Option<bool> {
        let Ok(next) = query else {
            return None;
        };
        if next == self.minimized {
            return None;
        }
        self.minimized = next;
        Some(next)
    }
}

// There is one settings window. A second click can arrive before its listener
// exists. Only the latest selection belongs to that window.
#[derive(Default)]
struct SettingsNavigation {
    listening: bool,
    pending: Option<&'static str>,
}

impl SettingsNavigation {
    fn begin(&mut self, destination: &'static str) -> String {
        *self = Self::default();
        format!("index.html?route={destination}")
    }

    fn select(&mut self, destination: &'static str) -> Option<&'static str> {
        if self.listening {
            return Some(destination);
        }
        self.pending = Some(destination);
        None
    }

    fn ready(&mut self) -> Option<&'static str> {
        self.listening = true;
        self.pending.take()
    }
}

static SETTINGS_NAV: std::sync::Mutex<SettingsNavigation> =
    std::sync::Mutex::new(SettingsNavigation {
        listening: false,
        pending: None,
    });

#[tauri::command]
pub fn settings_navigation_ready(window: WebviewWindow) -> Option<&'static str> {
    if window.label() != "settings" {
        return None;
    }
    SETTINGS_NAV
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .ready()
}

fn navigate_settings(window: &WebviewWindow, destination: &'static str) -> tauri::Result<()> {
    let target = SETTINGS_NAV
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .select(destination);
    if let Some(target) = target {
        window.emit("settings://navigate", target)?;
    }
    Ok(())
}

fn build_settings(app: &tauri::AppHandle, destination: &'static str) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window("settings") {
        let _ = window.unminimize();
        window.set_focus()?;
        // Focus alone is not navigation. The same event opens the deck or a source page.
        navigate_settings(&window, destination)?;
        tracing::info!(
            target: "window",
            label = "settings",
            action = "focus_existing",
            "window open"
        );
        return Ok(());
    }

    let route = SETTINGS_NAV
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .begin(destination);
    let url = WebviewUrl::App(route.into());

    // The system frame stays, without its bar: `window_top` draws the strip
    // and the buttons over the page. It shows once they are there.
    let builder =
        shared_webview_environment(app, WebviewWindowBuilder::new(app, "settings", url), None)?;
    let builder = if crate::glow::ENABLED {
        builder.initialization_script("globalThis.__SOLSTONE_GLOW__=true;")
    } else {
        builder
    };
    let window = builder
        .title("solstone")
        .inner_size(1180.0, 760.0)
        .min_inner_size(360.0, 480.0)
        .visible(false)
        .on_page_load(|window, payload| {
            if payload.event() == PageLoadEvent::Finished {
                #[cfg(windows)]
                crate::window_top::home_loaded(&window);
            }
        })
        .build()?;
    #[cfg(windows)]
    if let Err(error) = crate::window_top::install(&window, crate::window_top::Kind::Home) {
        // It keeps the system's bar then, which is better than no Home.
        tracing::warn!(target: "window", label = "settings", %error, "window strip");
    }
    #[cfg(windows)]
    if let Err(error) = crate::window_top::fit_new(&window, crate::window_top::Kind::Home) {
        tracing::warn!(target: "window", label = "settings", %error, "window size");
    }
    window.show()?;
    window.set_focus()?;

    let teardown_app = app.clone();
    let minimized_tracker = std::sync::Mutex::new(MinimizedTracker::default());
    window.on_window_event(move |event| {
        if let tauri::WindowEvent::DragDrop(tauri::DragDropEvent::Drop { paths, .. }) = event {
            crate::import::add_paths(teardown_app.clone(), paths.clone());
            if let Some(window) = teardown_app.get_webview_window("settings") {
                let _ = navigate_settings(&window, "import");
            }
        }
        if matches!(
            event,
            tauri::WindowEvent::Resized(_) | tauri::WindowEvent::Focused(_)
        ) {
            if let Some(settings_win) = teardown_app.get_webview_window("settings") {
                let transition = minimized_tracker
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .update(settings_win.is_minimized());
                if let Some(minimized) = transition {
                    let _ = teardown_app.emit_to("settings", "settings://minimized", minimized);
                }
            }
        }
        if matches!(event, tauri::WindowEvent::Focused(true)) {
            crate::import::trigger_reconcile();
        }
        if matches!(event, tauri::WindowEvent::Destroyed) {
            crate::import::cancel_remove(None);
            sweep_if_no_other_windows(&teardown_app, "settings");
        }
        if matches!(event, tauri::WindowEvent::Destroyed)
            || (matches!(event, tauri::WindowEvent::Focused(false))
                && !settings_proof_eligible(&teardown_app))
        {
            revoke_settings_proof(&teardown_app, true);
        }
    });
    tracing::info!(
        target: "window",
        label = "settings",
        action = "create",
        "window open"
    );
    Ok(())
}

/// Open (or focus) the Settings window on the deck, with status in the pane.
pub fn open_settings(app: &tauri::AppHandle) -> tauri::Result<()> {
    open_settings_internal(app, "sources")
}

/// Bring Home to the front as the owner left it.
pub fn show_home(app: &tauri::AppHandle) -> tauri::Result<()> {
    on_ui_thread(app, |app| match app.get_webview_window("settings") {
        Some(window) => {
            let _ = window.unminimize();
            window.set_focus()
        }
        None => build_settings(&app, "sources"),
    })
}

/// Open (or focus) the Settings window on the updates page.
pub fn open_settings_updates(app: &tauri::AppHandle) -> tauri::Result<()> {
    open_settings_internal(app, "updates")
}

/// Outcome returned by [`open_journal_locked`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OpenOutcome {
    Created,
    FocusedExisting,
    OpenedSettings,
    /// The owner closed the window before its page came.
    Closed,
}

/// Outcome returned by the window-launch seam of [`open_journal_locked`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LaunchOutcome {
    Opened,
    HeadlessTest,
    /// The window was closed before its page came.
    Closed,
}

fn journal_open_leads_to_settings(state: &crate::app::AppState) -> bool {
    state.sync.lock().is_ok_and(|sync| {
        observer_model::journal_open_choice(&sync.pairing)
            == observer_model::JournalOpenChoice::Settings
    })
}

/// Dispatch opening the journal based on the pairing state.
pub async fn dispatch_open_journal<T, FSettings, FBridge, FutSettings, FutBridge>(
    choice: observer_model::JournalOpenChoice,
    on_settings: FSettings,
    on_bridge: FBridge,
) -> Result<T, OpenJournalError>
where
    FSettings: FnOnce() -> FutSettings,
    FutSettings: std::future::Future<Output = Result<T, OpenJournalError>>,
    FBridge: FnOnce() -> FutBridge,
    FutBridge: std::future::Future<Output = Result<T, OpenJournalError>>,
{
    match choice {
        observer_model::JournalOpenChoice::Settings => on_settings().await,
        observer_model::JournalOpenChoice::Bridge => on_bridge().await,
    }
}

/// A record request can expire while the journal bridge or window starts.
/// The check travels with the request, including the UI-thread hop.
#[derive(Clone, Default)]
pub(crate) struct NavigationGuard(Option<Arc<dyn Fn() -> bool + Send + Sync>>);

impl NavigationGuard {
    pub(crate) fn new(allowed: impl Fn() -> bool + Send + Sync + 'static) -> Self {
        Self(Some(Arc::new(allowed)))
    }

    fn apply<T>(&self, effect: impl FnOnce() -> tauri::Result<T>) -> tauri::Result<T> {
        if self.0.as_ref().is_some_and(|allowed| !allowed()) {
            return Err(tauri::Error::InvalidWebviewUrl(
                "record no longer available",
            ));
        }
        effect()
    }

    // Both the URL lookup and WebView construction can pump queued work.
    fn navigate(
        &self,
        target: tauri::Url,
        navigate: impl FnOnce(tauri::Url) -> tauri::Result<()>,
    ) -> tauri::Result<()> {
        self.apply(|| navigate(target))
    }
}

#[test]
fn record_navigation_rechecks_authority_after_ui_setup() {
    for revoke in [false, true] {
        let allowed = Arc::new(AtomicBool::new(true));
        let active = allowed.clone();
        let guard = NavigationGuard::new(move || active.load(Ordering::Acquire));
        let mut posted = false;
        let result = guard.apply(|| {
            let url = tauri::Url::parse("https://example.invalid/").unwrap();
            allowed.store(!revoke, Ordering::Release);
            guard.navigate(url, |_| {
                posted = true;
                Ok(())
            })
        });
        assert_eq!(posted, !revoke);
        assert_eq!(result.is_err(), revoke);
    }
}

/// A timed-out (or cancelled) request cannot run when the UI unblocks.
async fn dispatch_record_focus(
    guard: NavigationGuard,
    wait: Duration,
    enqueue: impl FnOnce(NavigationGuard, oneshot::Sender<tauri::Result<bool>>) -> tauri::Result<()>,
) -> tauri::Result<bool> {
    let request = Arc::new(());
    let queued = Arc::downgrade(&request);
    let guarded =
        NavigationGuard::new(move || queued.upgrade().is_some() && guard.apply(|| Ok(())).is_ok());
    let (tx, rx) = oneshot::channel();
    enqueue(guarded, tx)?;
    let result = tokio::time::timeout(wait, rx).await;
    drop(request);
    result
        .ok()
        .and_then(Result::ok)
        .ok_or(tauri::Error::FailedToReceiveMessage)?
}

#[tokio::test]
async fn expired_focus_cannot_navigate_and_the_next_open_proceeds() {
    let journal = tokio::sync::Mutex::new(());
    let mut delayed = None;
    {
        let _held = journal.lock().await;
        let result =
            dispatch_record_focus(NavigationGuard::default(), Duration::ZERO, |guard, tx| {
                delayed = Some((guard, tx));
                Ok(())
            })
            .await;
        assert!(result.is_err());
    }
    let _next = journal.try_lock().unwrap();
    let (stale, _) = delayed.unwrap();
    assert!(stale.apply::<()>(|| panic!("late navigation")).is_err());
    assert!(dispatch_record_focus(
        NavigationGuard::default(),
        Duration::from_secs(1),
        |guard, tx| {
            tx.send(guard.apply(|| Ok(true))).unwrap();
            Ok(())
        }
    )
    .await
    .unwrap());
}

pub(crate) struct RecordSurface<'a> {
    pub app: &'a tauri::AppHandle,
    pub guard: NavigationGuard,
}

impl JournalSurface for RecordSurface<'_> {
    fn open_settings(&self) -> tauri::Result<()> {
        self.guard.apply(|| self.app.open_settings())
    }

    async fn focus_journal_if_present(&self, path: Option<&str>) -> tauri::Result<bool> {
        let app = self.app.clone();
        let guard = self.guard.clone();
        let path = path.map(str::to_owned);
        // open_journal_locked runs off the UI thread. Keep the journal open
        // lock until the UI thread either navigates or rejects the record.
        dispatch_record_focus(guard, Duration::from_secs(5), |guard, tx| {
            self.app.run_on_main_thread(move || {
                let result = guard.apply(|| {
                    let Some(window) = opened_journal_window(&app) else {
                        return Ok(false);
                    };
                    crate::dashboard_lock::reshow(&window, path.is_some())?;
                    if let Some(path) = path {
                        navigate_journal_guarded(&window, &path, &guard)?;
                    }
                    Ok(true)
                });
                let _ = tx.send(result);
            })
        })
        .await
    }

    async fn close_journal(&self) {
        self.app.close_journal().await;
    }
}

pub trait JournalSurface: Send + Sync {
    fn open_settings(&self) -> tauri::Result<()>;
    fn focus_journal_if_present(
        &self,
        path: Option<&str>,
    ) -> impl std::future::Future<Output = tauri::Result<bool>> + Send;
    fn close_journal(&self) -> impl std::future::Future<Output = ()> + Send;
    /// Clear in-memory and disk notice artifacts before a pairing teardown/replacement
    /// completes. Must never acquire `journal_open_lock`, `uploader_slot`, or
    /// `credential_access`.
    fn clear_notices_for_unpair(&self) -> impl std::future::Future<Output = ()> + Send {
        async {}
    }
}

impl JournalSurface for tauri::AppHandle {
    fn open_settings(&self) -> tauri::Result<()> {
        open_settings(self)
    }

    async fn focus_journal_if_present(&self, path: Option<&str>) -> tauri::Result<bool> {
        if let Some(window) = opened_journal_window(self) {
            crate::dashboard_lock::reshow(&window, path.is_some())?;
            if let Some(path) = path {
                navigate_journal(&window, path)?;
            } else if window
                .url()
                .ok()
                .is_some_and(|url| url.path() == journal_window::SOCIAL_JOIN_PATH)
            {
                navigate_journal(&window, "/")?;
            }
            Ok(true)
        } else {
            Ok(false)
        }
    }

    async fn close_journal(&self) {
        let Some(window) = opened_journal_window(self) else {
            spawn_journal_origin_sweep(self);
            return;
        };
        // destroy() only posts a message. Keep the listener until the HWND
        // and its WebView have actually been destroyed.
        let (tx, rx) = tokio::sync::oneshot::channel();
        let app = self.clone();
        let label = window.label().to_owned();
        crate::dashboard_lock::retire(&window);
        let dispatched = self.run_on_main_thread(move || {
            let Some(window) = app.get_webview_window(&label) else {
                let _ = tx.send(());
                return;
            };
            let signal = std::sync::Mutex::new(Some(tx));
            window.on_window_event(move |event| {
                if matches!(event, tauri::WindowEvent::Destroyed) {
                    if let Some(tx) = signal.lock().unwrap().take() {
                        let _ = tx.send(());
                    }
                }
            });
            let _ = window.hide();
            #[cfg(windows)]
            if let Some(name) = live_journal_profile(&label) {
                let state = app.state::<crate::app::AppState>();
                if pl_transport_win::journal_origin::should_retire_live_profile(
                    &state.sync_config.state_path,
                    &name,
                ) {
                    if let Some(controller) = take_journal_controller(&window) {
                        let deleted =
                            platform_win::locale::delete_webview_profile(&controller, &name);
                        tracing::info!(target: "window", label = "journal", deleted,
                            "retired live journal webview profile");
                    }
                }
            }
            let _ = window.destroy();
        });
        if dispatched.is_err()
            || !matches!(
                tokio::time::timeout(Duration::from_secs(5), rx).await,
                Ok(Ok(()))
            )
        {
            // The window still owns the address. A stale window cannot be
            // surfaced again. The bridge now denies new upstream requests.
            tracing::error!("journal destruction unconfirmed, retaining the listener");
            let _ = window.destroy();
        }
    }

    async fn clear_notices_for_unpair(&self) {
        crate::notices::clear_for_unpair_await(self).await;
    }
}

/// Bring an already-open journal window forward without navigating it.
pub(crate) fn surface_existing_journal(app: &tauri::AppHandle) -> bool {
    let Some(window) = opened_journal_window(app) else {
        return false;
    };
    crate::dashboard_lock::reshow(&window, false).is_ok()
}

pub(crate) fn opened_journal_window(app: &tauri::AppHandle) -> Option<WebviewWindow> {
    let state = app.try_state::<crate::app::AppState>()?;
    let labels = state
        .journal_window
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    app.get_webview_window(labels.current()?)
}

#[cfg(test)]
pub struct OpenPairProbe {
    pub setup_bridge_started: tokio::sync::Notify,
    pub release_setup_browser: tokio::sync::Notify,
    pub answer_closed: tokio::sync::Notify,
    pub release_answer_cleanup: tokio::sync::Notify,
    pub open_holds: tokio::sync::Notify,
    pub release_open: tokio::sync::Notify,
    pub pair_at_lock: tokio::sync::Notify,
    pub release_pair: tokio::sync::Notify,
    pub pair_entered_lock: std::sync::atomic::AtomicBool,
}

#[cfg(test)]
impl OpenPairProbe {
    pub fn new() -> Self {
        Self {
            setup_bridge_started: tokio::sync::Notify::new(),
            release_setup_browser: tokio::sync::Notify::new(),
            answer_closed: tokio::sync::Notify::new(),
            release_answer_cleanup: tokio::sync::Notify::new(),
            open_holds: tokio::sync::Notify::new(),
            release_open: tokio::sync::Notify::new(),
            pair_at_lock: tokio::sync::Notify::new(),
            release_pair: tokio::sync::Notify::new(),
            pair_entered_lock: std::sync::atomic::AtomicBool::new(false),
        }
    }
}

fn journal_window_title(mark: Option<&observer_model::MarkRenderSpec>) -> String {
    match mark {
        Some(mark) => format!(
            "{}{}{}",
            mark.words[0].to_lowercase(),
            '\u{00B7}',
            mark.words[1].to_lowercase()
        ),
        None => observer_model::i18n::message("windows.ui.markunavailable", &[]),
    }
}

fn journal_masked_window_title() -> String {
    observer_model::i18n::message("windows.desktop.shared.copy.setupjournalcardheading", &[])
}

/// Open (or focus) the paired journal window.
pub async fn open_journal<S: JournalSurface>(
    state: &crate::app::AppState,
    surface: &S,
    app: Option<&tauri::AppHandle>,
) -> Result<(), OpenJournalError> {
    open_journal_at(state, surface, app, None).await
}

/// Open (or focus) the paired journal window for an explicit `solstone://social/join`
/// invite arrival (or pairing completion for an invite clicked before pairing).
pub async fn open_social_join<S: JournalSurface>(
    state: &crate::app::AppState,
    surface: &S,
    app: Option<&tauri::AppHandle>,
) -> Result<(), OpenJournalError> {
    let result = open_journal_inner_with_probe(state, surface, app, OpenIntent::SocialJoin, || {
        probe_paired_social_status(state)
    })
    .await;
    if matches!(result, Err(OpenJournalError::OpenFailed)) && app.is_some() {
        std::thread::spawn(crate::journal_links::show_failure);
    }
    result.map(|_| ())
}

/// Open (or focus) the paired journal window on one of its pages. A pending
/// journal link still wins: it is the owner's most recent ask.
pub async fn open_journal_at<S: JournalSurface>(
    state: &crate::app::AppState,
    surface: &S,
    app: Option<&tauri::AppHandle>,
    page: Option<&str>,
) -> Result<(), OpenJournalError> {
    let result = open_journal_inner(state, surface, app, page).await;
    if matches!(result, Err(OpenJournalError::OpenFailed)) && app.is_some() {
        std::thread::spawn(crate::journal_links::show_failure);
    }
    result
}

/// Open (or focus) the paired journal window without spawning a Win32 MessageBox
/// on failure; Settings IPC callers surface calm inline state instead.
pub async fn open_journal_at_silent<S: JournalSurface>(
    state: &crate::app::AppState,
    surface: &S,
    app: Option<&tauri::AppHandle>,
    page: Option<&str>,
) -> Result<(), OpenJournalError> {
    open_journal_inner(state, surface, app, page).await
}

pub(crate) async fn probe_paired_social_status(
    state: &crate::app::AppState,
) -> pl_transport_win::SocialJoinCapability {
    let access = state.credential_access.lock().await.clone();
    match access {
        Some(access) => access.client_slot().load().probe_social_status().await,
        None => pl_transport_win::SocialJoinCapability::Unreachable,
    }
}

pub(crate) fn navigate_journal_window(window: &WebviewWindow, path: &str) -> tauri::Result<()> {
    navigate_journal(window, path)
}

#[cfg(windows)]
#[derive(Clone, Copy)]
enum JournalPageRead {
    Selection,
    VisibleNotice,
}

#[cfg(windows)]
fn read_journal_page(
    window: &WebviewWindow,
    kind: JournalPageRead,
    done: impl FnOnce(Option<String>) + Send + 'static,
) {
    use std::sync::{Arc, Mutex};

    let slot = Arc::new(Mutex::new(Some(done)));
    let slot_for_thread = Arc::clone(&slot);
    let window = window.clone();
    let hopped = window.clone().run_on_main_thread(move || {
        thread_local! {
            static SLOT: std::cell::RefCell<Option<platform_win::dashboard_hello::WebViewController>> =
                const { std::cell::RefCell::new(None) };
        }
        let _ = SLOT.with(|slot| slot.borrow_mut().take());
        if window
            .with_webview(|webview| {
                let controller = webview.controller();
                SLOT.with(|slot| *slot.borrow_mut() = Some(controller));
            })
            .is_err()
        {
            if let Some(done) = slot_for_thread
                .lock()
                .unwrap_or_else(|poison| poison.into_inner())
                .take()
            {
                done(None);
            }
            return;
        }
        let Some(controller) = SLOT.with(|slot| slot.borrow_mut().take()) else {
            if let Some(done) = slot_for_thread
                .lock()
                .unwrap_or_else(|poison| poison.into_inner())
                .take()
            {
                done(None);
            }
            return;
        };
        let slot_for_read = Arc::clone(&slot_for_thread);
        let finish = move |text| {
            if let Some(done) = slot_for_read
                .lock()
                .unwrap_or_else(|poison| poison.into_inner())
                .take()
            {
                done(text);
            }
        };
        match kind {
            JournalPageRead::Selection => {
                platform_win::page_eval::begin_selection_read(&controller, finish);
            }
            JournalPageRead::VisibleNotice => {
                platform_win::page_eval::begin_visible_notice_read(&controller, finish);
            }
        }
    });
    if hopped.is_err() {
        if let Some(done) = slot
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .take()
        {
            done(None);
        }
    }
}

#[cfg(windows)]
pub(crate) fn read_notice_selection(
    window: &WebviewWindow,
    done: impl FnOnce(Option<String>) + Send + 'static,
) {
    read_journal_page(window, JournalPageRead::Selection, done);
}

#[cfg(windows)]
pub(crate) fn read_visible_notice(
    window: &WebviewWindow,
    done: impl FnOnce(Option<String>) + Send + 'static,
) {
    read_journal_page(window, JournalPageRead::VisibleNotice, done);
}

fn navigate_journal(window: &WebviewWindow, path: &str) -> tauri::Result<()> {
    navigate_journal_guarded(window, path, &NavigationGuard::default())
}

fn navigate_journal_guarded(
    window: &WebviewWindow,
    path: &str,
    guard: &NavigationGuard,
) -> tauri::Result<()> {
    let mut url = window.url()?;
    // Only a ready authenticated journal window reaches this function.
    observer_model::journal_target::set_journal_path(&mut url, path);
    guard.navigate(url, |url| window.navigate(url))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OpenIntent<'a> {
    Normal(Option<&'a str>),
    PhotosReview(&'a str),
    SocialJoin,
    /// A notice or history path. Does not read or clear a held journal target.
    Notice(&'a str),
}

enum PendingClear {
    OpenTarget(String),
    SocialJoin(String),
}

fn clear_pending_target(
    root: &std::path::Path,
    clear: Option<&PendingClear>,
) -> Result<(), OpenJournalError> {
    match clear {
        Some(PendingClear::OpenTarget(target)) => {
            pl_transport_win::journal_target::clear_used(root, target)
                .map_err(|_| OpenJournalError::OpenFailed)
        }
        Some(PendingClear::SocialJoin(space_ref)) => {
            pl_transport_win::journal_target::clear_social_join_used(root, space_ref)
                .map_err(|_| OpenJournalError::OpenFailed)
        }
        None => Ok(()),
    }
}

pub(crate) fn social_join_page_for_target(target: &str) -> String {
    let hold_state = journal_window::SocialJoinHoldState::from_target(target);
    let needs_update_title =
        observer_model::i18n::message("windows.socialjoin.needsupdatetitle", &[]);
    let needs_update_body =
        observer_model::i18n::message("windows.socialjoin.needsupdatebody", &[]);
    let not_ready_title = observer_model::i18n::message("windows.socialjoin.notreadytitle", &[]);
    let not_ready_body = observer_model::i18n::message("windows.socialjoin.notreadybody", &[]);
    let try_again_label =
        observer_model::i18n::message("windows.desktop.shared.copy.tryagain", &[]);
    let open_journal_label =
        observer_model::i18n::message("windows.socialjoin.openyourjournal", &[]);
    let discard_invite_label =
        observer_model::i18n::message("windows.socialjoin.discardinvite", &[]);
    let checking_label = observer_model::i18n::message("windows.socialjoin.checking", &[]);
    let still_needs_update_status =
        observer_model::i18n::message("windows.socialjoin.stillneedsupdate", &[]);
    let still_not_ready_status =
        observer_model::i18n::message("windows.socialjoin.stillnotready", &[]);
    let unreachable_status = observer_model::i18n::message("windows.socialjoin.unreachable", &[]);
    let copy = journal_window::SocialJoinPageCopy {
        needs_update_title: &needs_update_title,
        needs_update_body: &needs_update_body,
        not_ready_title: &not_ready_title,
        not_ready_body: &not_ready_body,
        try_again_label: &try_again_label,
        open_journal_label: &open_journal_label,
        discard_invite_label: &discard_invite_label,
        checking_label: &checking_label,
        still_needs_update_status: &still_needs_update_status,
        still_not_ready_status: &still_not_ready_status,
        unreachable_status: &unreachable_status,
    };
    journal_window::social_join_page_html(observer_model::i18n::locale(), hold_state, &copy)
}

async fn open_journal_inner<S: JournalSurface>(
    state: &crate::app::AppState,
    surface: &S,
    app: Option<&tauri::AppHandle>,
    page: Option<&str>,
) -> Result<(), OpenJournalError> {
    open_journal_inner_with_probe(state, surface, app, OpenIntent::Normal(page), || {
        probe_paired_social_status(state)
    })
    .await
    .map(|_| ())
}

pub(crate) async fn open_notice_page<S: JournalSurface>(
    state: &crate::app::AppState,
    surface: &S,
    app: Option<&tauri::AppHandle>,
    expected_binding: &str,
    path: &str,
) -> Result<OpenOutcome, OpenJournalError> {
    let open_guard = state.journal_open_lock.lock().await;
    open_journal_locked(
        &open_guard,
        state,
        surface,
        OpenIntent::Notice(path),
        Some(expected_binding),
        || async { pl_transport_win::SocialJoinCapability::Unreachable },
        |title, url| async move {
            match app {
                Some(app) => launch_webview_journal_window(app, state, title, url).await,
                None => Ok(LaunchOutcome::HeadlessTest),
            }
        },
    )
    .await
}

/// A turn to open the journal. None when the owner closed the loading window
/// meanwhile, which answers every press made before that.
async fn turn_to_open(state: &crate::app::AppState) -> Option<tokio::sync::MutexGuard<'_, ()>> {
    let closed = state.journal_loads_closed.load(Ordering::SeqCst);
    let turn = state.journal_open_lock.lock().await;
    (state.journal_loads_closed.load(Ordering::SeqCst) == closed).then_some(turn)
}

pub(crate) async fn open_journal_inner_with_probe<S, P, Fut>(
    state: &crate::app::AppState,
    surface: &S,
    app: Option<&tauri::AppHandle>,
    intent: OpenIntent<'_>,
    probe: P,
) -> Result<OpenOutcome, OpenJournalError>
where
    S: JournalSurface,
    P: FnOnce() -> Fut,
    Fut: std::future::Future<Output = pl_transport_win::SocialJoinCapability>,
{
    let Some(open_guard) = turn_to_open(state).await else {
        return Ok(OpenOutcome::Closed);
    };
    open_journal_locked(
        &open_guard,
        state,
        surface,
        intent,
        None,
        probe,
        |title, url| async move {
            match app {
                Some(app) => launch_webview_journal_window(app, state, title, url).await,
                None => Ok(LaunchOutcome::HeadlessTest),
            }
        },
    )
    .await
}

fn setup_binding_still_valid(
    state: &crate::app::AppState,
    access: &pl_transport_win::CredentialAccess,
    expected_binding: &str,
) -> bool {
    let still_paired = state
        .sync
        .lock()
        .map(|sync| {
            sync.pairing.phase == observer_model::PairingPhase::Paired
                && sync.pairing.binding == expected_binding
        })
        .unwrap_or(false);
    let client = access.client_slot().load();
    let live_matches = client.journal_identity().client_cert_sha256 == expected_binding;
    still_paired
        && live_matches
        && client.gate_open()
        && access.client_slot().refusal_stop().is_none()
}

pub(crate) async fn open_journal_locked<S, P, PFut, L, LFut>(
    _open_guard: &tokio::sync::MutexGuard<'_, ()>,
    state: &crate::app::AppState,
    surface: &S,
    intent: OpenIntent<'_>,
    expected_binding: Option<&str>,
    probe: P,
    launch: L,
) -> Result<OpenOutcome, OpenJournalError>
where
    S: JournalSurface,
    P: FnOnce() -> PFut,
    PFut: std::future::Future<Output = pl_transport_win::SocialJoinCapability>,
    L: FnOnce(String, String) -> LFut,
    LFut: std::future::Future<Output = Result<LaunchOutcome, OpenJournalError>>,
{
    let (phase, choice) = state
        .sync
        .lock()
        .map(|s| {
            (
                s.pairing.phase,
                observer_model::journal_open_choice(&s.pairing),
            )
        })
        .unwrap_or((
            observer_model::PairingPhase::NotPaired,
            observer_model::JournalOpenChoice::Bridge,
        ));

    dispatch_open_journal(
        choice,
        || async {
            if expected_binding.is_some() {
                return Err(OpenJournalError::ConnectionChanged);
            }
            if phase == observer_model::PairingPhase::Failed {
                // The page kept from before has nothing left to come back to.
                surface.close_journal().await;
                shutdown_journal_bridge_and_wait(state).await;
            }
            let _ = surface.open_settings();
            Ok(OpenOutcome::OpenedSettings)
        },
        || async {
            let root = state.sync_config.state_path.parent().expect("per-user state root");
            let (target_path, clear_after) = if let OpenIntent::Notice(path) = intent {
                if phase != observer_model::PairingPhase::Paired {
                    if expected_binding.is_some() {
                        return Err(OpenJournalError::ConnectionChanged);
                    }
                    surface.open_settings().map_err(|_| OpenJournalError::OpenFailed)?;
                    return Ok(OpenOutcome::OpenedSettings);
                }
                (Some(path.to_owned()), None)
            } else {
                let mut pending = pl_transport_win::journal_target::read(root)
                    .map_err(|_| OpenJournalError::OpenFailed)?;
                let mut intent = intent;
                if let Some(legacy_target) = pending.target.clone() {
                    if let Some(space_ref) =
                        observer_model::journal_target::space_from_join_path(&legacy_target)
                    {
                        pl_transport_win::journal_target::store_social_join(root, &space_ref)
                            .map_err(|_| OpenJournalError::OpenFailed)?;
                        pl_transport_win::journal_target::clear_used(root, &legacy_target)
                            .map_err(|_| OpenJournalError::OpenFailed)?;
                        pending.target = None;
                        if matches!(intent, OpenIntent::Normal(None)) {
                            intent = OpenIntent::SocialJoin;
                        }
                    }
                }
                let held_social = match pl_transport_win::journal_target::read_social_join(root) {
                    Ok(held) => held,
                    Err(error) => {
                        tracing::warn!(
                            target: "window",
                            label = "journal",
                            error = ?error.kind(),
                            "held social invite unreadable"
                        );
                        if matches!(intent, OpenIntent::SocialJoin) {
                            return Err(OpenJournalError::OpenFailed);
                        }
                        pl_transport_win::journal_target::HeldSocialJoin::default()
                    }
                };
                let has_waiting_link = pending.target.is_some()
                    || (matches!(intent, OpenIntent::SocialJoin) && held_social.space_ref.is_some());
                if has_waiting_link && phase != observer_model::PairingPhase::Paired {
                    if expected_binding.is_some() {
                        return Err(OpenJournalError::ConnectionChanged);
                    }
                    surface.open_settings().map_err(|_| OpenJournalError::OpenFailed)?;
                    return Ok(OpenOutcome::OpenedSettings);
                }

                if phase == observer_model::PairingPhase::Paired {
                    match intent {
                        OpenIntent::Notice(path) => (Some(path.to_owned()), None),
                        OpenIntent::PhotosReview(path) => (Some(path.to_owned()), None),
                        OpenIntent::SocialJoin => {
                            if let Some(space_ref) = held_social.space_ref {
                                if held_social.pending_on_pair {
                                    let _ = pl_transport_win::journal_target::clear_social_join_pending_on_pair(root);
                                }
                                match probe().await {
                                    pl_transport_win::SocialJoinCapability::Supported => (
                                        Some(observer_model::journal_target::join_path(&space_ref)),
                                        Some(PendingClear::SocialJoin(space_ref)),
                                    ),
                                    pl_transport_win::SocialJoinCapability::NeedsUpdate => (
                                        Some(journal_window::SocialJoinHoldState::NeedsUpdate.path()),
                                        None,
                                    ),
                                    pl_transport_win::SocialJoinCapability::NotReady => (
                                        Some(journal_window::SocialJoinHoldState::NotReady.path()),
                                        None,
                                    ),
                                    pl_transport_win::SocialJoinCapability::Unreachable => (
                                        Some(format!("{}?next=%2F", journal_window::OFFLINE_PATH)),
                                        None,
                                    ),
                                }
                            } else {
                                (None, None)
                            }
                        }
                        OpenIntent::Normal(page) => {
                            if let Some(target) = pending.target {
                                (
                                    Some(observer_model::journal_target::held_path(&target)),
                                    Some(PendingClear::OpenTarget(target)),
                                )
                            } else if let Some(page) = page {
                                (Some(page.to_owned()), None)
                            } else if let Some(space_ref) = held_social.space_ref {
                                if held_social.pending_on_pair {
                                    let _ = pl_transport_win::journal_target::clear_social_join_pending_on_pair(root);
                                }
                                match probe().await {
                                    pl_transport_win::SocialJoinCapability::Supported => (
                                        Some(observer_model::journal_target::join_path(&space_ref)),
                                        Some(PendingClear::SocialJoin(space_ref)),
                                    ),
                                    pl_transport_win::SocialJoinCapability::NeedsUpdate
                                    | pl_transport_win::SocialJoinCapability::NotReady
                                    | pl_transport_win::SocialJoinCapability::Unreachable => (None, None),
                                }
                            } else {
                                (None, None)
                            }
                        }
                    }
                } else {
                    (None, None)
                }
            };

            // Verify `expected_binding` BEFORE touching any existing journal
            // window so a stale open for pairing A never navigates or closes a
            // healthy window belonging to pairing B.
            if let Some(expected) = expected_binding {
                let access = state.credential_access.lock().await.clone();
                if !access
                    .as_ref()
                    .is_some_and(|access| setup_binding_still_valid(state, access, expected))
                {
                    return Err(OpenJournalError::ConnectionChanged);
                }
            }

            if surface
                .focus_journal_if_present(target_path.as_deref()).await
                .map_err(|_| OpenJournalError::OpenFailed)?
            {
                if let Some(expected) = expected_binding {
                    let access = state.credential_access.lock().await.clone();
                    if !access
                        .as_ref()
                        .is_some_and(|access| setup_binding_still_valid(state, access, expected))
                    {
                        surface.close_journal().await;
                        shutdown_journal_bridge_and_wait(state).await;
                        return Err(OpenJournalError::ConnectionChanged);
                    }
                }
                clear_pending_target(root, clear_after.as_ref())?;
                tracing::info!(
                    target: "window",
                    label = "journal",
                    action = "focus_existing",
                    "window open"
                );
                return Ok(OpenOutcome::FocusedExisting);
            }

            #[cfg(test)]
            if expected_binding.is_none() && phase == observer_model::PairingPhase::Paired {
                if let Some(probe) = &state.probe {
                    probe.open_holds.notify_one();
                    probe.release_open.notified().await;
                }
            }

            let access = state
                .credential_access
                .lock()
                .await
                .clone()
                .ok_or(OpenJournalError::Unpaired)?;
            if let Some(expected) = expected_binding {
                if !setup_binding_still_valid(state, &access, expected) {
                    return Err(OpenJournalError::ConnectionChanged);
                }
            }
            let client = access.client_slot().load();
            if !client.gate_open() {
                if expected_binding.is_some() {
                    return Err(OpenJournalError::ConnectionChanged);
                }
                let _ = surface.open_settings();
                return Ok(OpenOutcome::OpenedSettings);
            }
            let cred = client.credential();
            let binding = pl_transport_win::ack::JournalIdentity::from_credential(cred)
                .client_cert_sha256;
            let instance_id = cred.instance_id.clone();

            // The window is titled by the mark of the pairing the bridge serves. A
            // cold `--open-journal` gets here before sync has read the pairing
            // state, so the mark comes from that credential, not from sync.
            let title = journal_window_title(
                pl_transport_win::unknown_journals::mark_spec_for_jid(&instance_id).as_ref(),
            );

            let prepared_origin = match pl_transport_win::journal_origin::prepare_for_open(
                &state.sync_config.state_path,
                &binding,
                &instance_id,
            ) {
                Ok(Some(origin)) => origin,
                Ok(None) => return Err(OpenJournalError::ConnectionChanged),
                Err(error) => {
                    tracing::warn!(
                        target: "window",
                        label = "journal",
                        error = %error,
                        "journal origin preparation failed"
                    );
                    log_journal_open_failed();
                    return Err(OpenJournalError::OpenFailed);
                }
            };
            // Wait for any previous bridge (including a closing window's async teardown)
            // before attempting to re-bind the pairing's preferred loopback port.
            drain_journal_bridges(state).await;

            let offline_html: Arc<dyn Fn(&str) -> String + Send + Sync> = Arc::new(|target| {
                let next = journal_window::offline_next_from_target(target);
                journal_window::offline_page_html(
                    observer_model::i18n::locale(),
                    &observer_model::i18n::message("windows.reopen.page", &[]),
                    &observer_model::i18n::message("windows.reopen.check", &[]),
                    (
                        &observer_model::i18n::message("windows.ui.viewdetails", &[]),
                        &observer_model::i18n::message("windows.notices.device.offline.title", &[]),
                    ),
                    &observer_model::i18n::message("windows.desktop.shared.copy.tryagain", &[]),
                    &next,
                )
            });
            let social_join_html: pl_transport_win::journal_bridge::LocalPageRenderer =
                Arc::new(|target| Some(social_join_page_for_target(target)));

            let handle =
                match pl_transport_win::journal_bridge::start_for_window_with_preferred_port(
                    access.clone(),
                    offline_html,
                    social_join_html,
                    prepared_origin.preferred_port,
                )
                .await
                {
                    Ok(handle) => handle,
                    Err(pl_transport_win::journal_bridge::BridgeStartError::AwaitingConfirmation) => {
                        if expected_binding.is_some() {
                            return Err(OpenJournalError::ConnectionChanged);
                        }
                        let _ = surface.open_settings();
                        return Ok(OpenOutcome::OpenedSettings);
                    }
                    Err(pl_transport_win::journal_bridge::BridgeStartError::NotReady) => {
                        return Err(OpenJournalError::Unpaired);
                    }
                    Err(
                        pl_transport_win::journal_bridge::BridgeStartError::Bind(_)
                        | pl_transport_win::journal_bridge::BridgeStartError::Client(_),
                    ) => {
                        log_journal_open_failed();
                        return Err(OpenJournalError::OpenFailed);
                    }
                };

            if let Some(expected) = expected_binding {
                #[cfg(test)]
                if let Some(probe) = &state.probe {
                    probe.setup_bridge_started.notify_one();
                    probe.release_setup_browser.notified().await;
                }
                if !setup_binding_still_valid(state, &access, expected) {
                    handle.shutdown_and_wait().await;
                    return Err(OpenJournalError::ConnectionChanged);
                }
            }

            if prepared_origin.preferred_port != Some(handle.port()) {
                match pl_transport_win::journal_origin::record_port(
                    &state.sync_config.state_path,
                    &binding,
                    &instance_id,
                    handle.port(),
                ) {
                    Ok(true) => {}
                    Ok(false) => {
                        handle.shutdown_and_wait().await;
                        return Err(OpenJournalError::ConnectionChanged);
                    }
                    Err(error) => {
                        tracing::warn!(
                            target: "window",
                            label = "journal",
                            bridge_port = handle.port(),
                            error = %error,
                            "failed to persist preferred journal bridge port"
                        );
                    }
                }
            }

            let initial_path = target_path.as_deref().unwrap_or("/");
            let url = match handle.issue_url_for_path(initial_path) {
                Ok(url) => url,
                Err(_) => {
                    handle.shutdown_and_wait().await;
                    log_journal_open_failed();
                    return Err(OpenJournalError::OpenFailed);
                }
            };
            tracing::info!(
                target: "window",
                label = "journal",
                bridge_port = handle.port(),
                "journal bridge started"
            );
            let replace_result = match state.journal_bridge.lock() {
                Ok(mut guard) => {
                    let previous = guard.replace(handle);
                    next_bridge_generation(&state.sync_config.state_path);
                    Ok(previous)
                }
                Err(_) => Err(handle),
            };
            let previous_bridge = match replace_result {
                Ok(previous) => previous,
                Err(handle) => {
                    handle.shutdown_and_wait().await;
                    log_journal_open_failed();
                    return Err(OpenJournalError::OpenFailed);
                }
            };
            if let Some(old) = previous_bridge {
                old.shutdown_and_wait().await;
            }

            let _profile_guard = PreparedProfileGuard::set(
                state.sync_config.state_path.clone(),
                prepared_origin.profile_name,
            );
            let launch_result = launch(title, url).await;
            drop(_profile_guard);
            match launch_result {
                Ok(LaunchOutcome::Opened) => {}
                Ok(LaunchOutcome::HeadlessTest) => return Ok(OpenOutcome::Created),
                Ok(LaunchOutcome::Closed) => {
                    release_journal_bridge(state).await;
                    return Ok(OpenOutcome::Closed);
                }
                Err(error) => {
                    shutdown_journal_bridge_and_wait(state).await;
                    if expected_binding.is_none() && journal_open_leads_to_settings(state) {
                        let _ = surface.open_settings();
                        return Ok(OpenOutcome::OpenedSettings);
                    }
                    return Err(error);
                }
            }

            if let Some(expected) = expected_binding {
                if !setup_binding_still_valid(state, &access, expected) {
                    surface.close_journal().await;
                    shutdown_journal_bridge_and_wait(state).await;
                    return Err(OpenJournalError::ConnectionChanged);
                }
            }

            clear_pending_target(root, clear_after.as_ref())?;

            tracing::info!(
                target: "window",
                label = "journal",
                action = "create",
                "window open"
            );
            Ok(OpenOutcome::Created)
        },
    )
    .await
}

pub(crate) async fn launch_webview_journal_window(
    app: &tauri::AppHandle,
    state: &crate::app::AppState,
    title: String,
    url: String,
) -> Result<LaunchOutcome, OpenJournalError> {
    launch_guarded_journal_window(app, state, title, url, NavigationGuard::default()).await
}

pub(crate) async fn launch_guarded_journal_window(
    app: &tauri::AppHandle,
    state: &crate::app::AppState,
    title: String,
    url: String,
    navigation: NavigationGuard,
) -> Result<LaunchOutcome, OpenJournalError> {
    let Some(profile_name) = take_prepared_journal_profile(&state.sync_config.state_path)
        .filter(|name| pl_transport_win::journal_origin::is_valid_profile_name(name))
    else {
        tracing::warn!(
            target: "window",
            label = "journal",
            "missing or invalid prepared journal webview profile"
        );
        log_journal_open_failed();
        return Err(OpenJournalError::OpenFailed);
    };
    sweep_pending_journal_origins(app);
    let expected_bridge_generation = current_bridge_generation(&state.sync_config.state_path);
    let page_loaded = Arc::new(Notify::new());
    let page_load_started = Arc::new(AtomicBool::new(false));
    let leaving = Arc::new(Leaving::default());
    let label = state
        .journal_window
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .next_attempt();
    let (window, import_host) = match build_journal_window_on_main_thread(
        app,
        label.clone(),
        profile_name,
        title,
        (url, navigation),
        page_loaded.clone(),
        page_load_started.clone(),
        leaving.clone(),
    )
    .await
    {
        Ok(built) => built,
        Err(error) => {
            tracing::warn!(
                target: "window",
                label = "journal",
                error = %error,
                "journal window construction failed"
            );
            log_journal_open_failed();
            return Err(OpenJournalError::OpenFailed);
        }
    };
    log_journal_window_state(&window, "built");
    let started = Instant::now();
    // A refusal ends the window, and then no page ever loads in it.
    let refused = async {
        while !journal_open_leads_to_settings(state) {
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    };
    let navigated = tokio::select! {
        loaded = tokio::time::timeout(JOURNAL_READY_TIMEOUT, page_loaded.notified()) => loaded.is_ok(),
        () = refused => false,
        () = leaving.gone.notified() => false,
    };
    let elapsed_ms = started.elapsed().as_millis() as u64;
    let usable_reason = journal_window_is_usable(&window);
    leaving.settled.store(true, Ordering::SeqCst);
    // The owner closed it. That is no failure, and nothing is left to say. A
    // window the app itself ended is one.
    if leaving.asked.load(Ordering::SeqCst) && !journal_open_leads_to_settings(state) {
        tracing::info!(target: "window", label = "journal", elapsed_ms, "closed before its page came");
        return Ok(LaunchOutcome::Closed);
    }
    let usable = usable_reason.is_none();
    if !navigated || !usable {
        let bridge_contacted = state
            .journal_bridge
            .lock()
            .ok()
            .and_then(|guard| guard.as_ref().map(|handle| handle.contacted()))
            .unwrap_or(false);
        let page_started = page_load_started.load(Ordering::Relaxed);
        let mode = classify_journal_open_failure(navigated, page_started, bridge_contacted, usable);
        let url = window
            .url()
            .map(|u| strip_cap(u.as_str()))
            .unwrap_or_else(|_| "url_error".to_string());
        tracing::warn!(
            target: "window",
            label = "journal",
            mode = mode.token(),
            usable_failure_reason = usable_reason.as_ref().map(UsableFailureReason::token).unwrap_or("none"),
            bridge_contacted,
            page_load_started = page_started,
            navigated,
            usable,
            url = %url,
            elapsed_ms,
            "journal open failed"
        );
        log_journal_window_state(&window, "readiness_failed");
        window.destroy().ok();
        log_journal_open_failed();
        return Err(OpenJournalError::OpenFailed);
    }

    let teardown_app = app.clone();
    let event_label = label.to_owned();
    window.on_window_event(move |event| {
        if let tauri::WindowEvent::CloseRequested { api, .. } = event {
            if let Some(w) = teardown_app.get_webview_window(&event_label) {
                if crate::dashboard_lock::keep(&w) {
                    api.prevent_close();
                }
            }
        }
        if matches!(event, tauri::WindowEvent::Focused(true)) {
            crate::notices::on_journal_window_focused(&teardown_app, &event_label);
        }
        if matches!(
            event,
            tauri::WindowEvent::CloseRequested { .. }
                | tauri::WindowEvent::Destroyed
                | tauri::WindowEvent::Focused(false)
        ) {
            crate::import::trigger_reconcile();
        }
        if matches!(event, tauri::WindowEvent::Destroyed) {
            crate::notices::on_journal_window_destroyed(&teardown_app, &event_label);
            if let Some(state) = teardown_app.try_state::<crate::app::AppState>() {
                clear_journal_import_host(&state, &event_label);
                crate::tiles::set_journal_open(&teardown_app, &event_label, false);
                if let Ok(mut guard) = state.journal_bridge.lock() {
                    let matches_window = expected_bridge_generation.is_some_and(|generation| {
                        current_bridge_generation(&state.sync_config.state_path) == Some(generation)
                    });
                    if matches_window {
                        if let Some(handle) = guard.take() {
                            // Enqueue while holding `journal_bridge` so a racing
                            // `open_journal_locked` cannot observe both empty.
                            enqueue_draining_journal_bridge(
                                state.sync_config.state_path.clone(),
                                handle,
                            );
                        }
                    }
                }
            } else {
                crate::tiles::set_journal_open(&teardown_app, &event_label, false);
            }
        }
    });
    *state
        .journal_import_host
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) =
        import_host.map(|host| (label.clone(), host));
    state
        .journal_window
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .opened(label.clone());
    crate::tiles::set_journal_open(app, &label, true);
    if app.get_webview_window(&label).is_none() {
        clear_journal_import_host(state, &label);
        crate::tiles::set_journal_open(app, &label, false);
    } else {
        // The first Finished ran before this registration. Publish on this window now.
        crate::notices::publish_registered_window(app, &window);
        crate::tiles::sync_journal_window(app, &label);
    }
    Ok(LaunchOutcome::Opened)
}

fn clear_journal_import_host(state: &crate::app::AppState, label: &str) {
    let mut slot = state
        .journal_import_host
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if slot.as_ref().is_some_and(|(active, _)| active == label) {
        *slot = None;
    }
}

async fn shutdown_journal_bridge_and_wait(state: &crate::app::AppState) {
    let handle = state
        .journal_bridge
        .lock()
        .ok()
        .and_then(|mut guard| guard.take());
    if let Some(handle) = handle {
        handle.shutdown_and_wait().await;
    }
}

/// The same, once the closed window has let go of the port. The next window needs
/// that port: the page's drafts are kept under it.
async fn release_journal_bridge(state: &crate::app::AppState) {
    let handle = state
        .journal_bridge
        .lock()
        .ok()
        .and_then(|mut guard| guard.take());
    if let Some(handle) = handle {
        handle.shutdown_after_window().await;
    }
}

pub(crate) async fn drain_journal_bridges(state: &crate::app::AppState) {
    shutdown_journal_bridge_and_wait(state).await;
    let tasks = draining_journal_bridges()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .remove(&state.sync_config.state_path)
        .unwrap_or_default();
    for task in tasks {
        let _ = task.await;
    }
}

fn log_journal_open_failed() {
    tracing::warn!(
        target: "window",
        label = "journal",
        outcome = "open_failed",
        "window open"
    );
}

fn journal_window_is_usable(window: &WebviewWindow) -> Option<UsableFailureReason> {
    usable_failure_reason(
        window.is_visible().ok(),
        window.is_minimized().ok(),
        window
            .inner_size()
            .ok()
            .map(|size| (size.width, size.height)),
        window
            .outer_size()
            .ok()
            .map(|size| (size.width, size.height)),
    )
}

fn log_journal_window_state(window: &WebviewWindow, stage: &'static str) {
    let inner = window.inner_size().ok();
    let outer = window.outer_size().ok();
    let (inner_width, inner_height) = inner
        .map(|size| (Some(size.width), Some(size.height)))
        .unwrap_or((None, None));
    let (outer_width, outer_height) = outer
        .map(|size| (Some(size.width), Some(size.height)))
        .unwrap_or((None, None));
    tracing::info!(
        target: "window",
        label = "journal",
        stage,
        visible = ?window.is_visible().ok(),
        minimized = ?window.is_minimized().ok(),
        inner_width,
        inner_height,
        outer_width,
        outer_height,
        "journal window state"
    );
}

/// A window that goes before its page came.
#[derive(Default)]
struct Leaving {
    /// It was asked to close, as the owner does. `destroy` doesn't ask.
    asked: AtomicBool,
    /// Its page came, or its end is known: from here a close is any close.
    settled: AtomicBool,
    gone: Notify,
}

// INVARIANT: `open_journal` must always run off the Tauri main thread. The tray
// path spawns it onto `tauri::async_runtime`, and the IPC path is an async
// command. Calling it from setup/main thread would deadlock while waiting for
// this main-thread closure; the `--open-journal` single-instance control verb
// also dispatches onto the async runtime before it calls this function.
async fn build_journal_window_on_main_thread(
    app: &tauri::AppHandle,
    label: String,
    profile_name: String,
    title: String,
    target: (String, NavigationGuard),
    page_loaded: Arc<Notify>,
    page_load_started: Arc<AtomicBool>,
    leaving: Arc<Leaving>,
) -> tauri::Result<(WebviewWindow, Option<Arc<crate::journal_import::Host>>)> {
    let (tx, rx) = oneshot::channel();
    let app_for_main = app.clone();
    app.run_on_main_thread(move || {
        let res = target.1.apply(|| {
            build_journal_window(
                &app_for_main,
                &label,
                &profile_name,
                &title,
                (&target.0, &target.1),
                page_loaded,
                page_load_started,
            )
        });
        if let Ok((window, _)) = &res {
            let app = app_for_main.clone();
            window.on_window_event(move |event| match event {
                tauri::WindowEvent::CloseRequested { .. }
                    if !leaving.settled.load(Ordering::SeqCst) =>
                {
                    leaving.asked.store(true, Ordering::SeqCst);
                    if let Some(state) = app.try_state::<crate::app::AppState>() {
                        state.journal_loads_closed.fetch_add(1, Ordering::SeqCst);
                    }
                }
                tauri::WindowEvent::Destroyed => leaving.gone.notify_one(),
                _ => {}
            });
        }
        let _ = tx.send(res);
    })?;

    rx.await.map_err(|_| tauri::Error::FailedToReceiveMessage)?
}

fn build_journal_window(
    app: &tauri::AppHandle,
    label: &str,
    profile_name: &str,
    title: &str,
    (url, navigation): (&str, &NavigationGuard),
    page_loaded: Arc<Notify>,
    page_load_started: Arc<AtomicBool>,
) -> tauri::Result<(WebviewWindow, Option<Arc<crate::journal_import::Host>>)> {
    if !pl_transport_win::journal_origin::is_valid_profile_name(profile_name) {
        return Err(tauri::Error::InvalidWebviewUrl("journal profile"));
    }
    let parsed: tauri::Url = url.parse().map_err(tauri::Error::InvalidUrl)?;
    let origin = journal_window::JournalOrigin::from_url(&parsed)
        .ok_or(tauri::Error::InvalidWebviewUrl("journal bootstrap origin"))?;
    #[cfg(windows)]
    let bootstrap_url = parsed.clone();
    #[cfg(windows)]
    let initial_title = if crate::dashboard_lock::initially_covered() {
        journal_masked_window_title()
    } else {
        title.to_string()
    };
    #[cfg(not(windows))]
    let initial_title = title.to_string();
    // wry Navigates during build, before with_webview; construct on about:blank,
    // then navigate the bootstrap URL only after comprehensive filtering is installed.
    let placeholder = tauri::Url::parse("about:blank").expect("valid placeholder URL");
    let builder = shared_webview_environment(
        app,
        WebviewWindowBuilder::new(app, label, WebviewUrl::External(placeholder)),
        Some(profile_name),
    )?
    .title(&initial_title)
    .inner_size(1100.0, 800.0)
    .min_inner_size(360.0, 449.0)
    .visible(false);
    // Null until the window is registered. A failed attempt never replaces this.
    let builder = builder.initialization_script(
        "window.__solstoneNoticeHost={v:1,visible:null,intent:null,id:null};window.dispatchEvent(new Event('solstone:notice-host'));",
    );
    let builder = match journal_window::bundled_initialization_script() {
        Ok(script) => builder.initialization_script(script),
        Err(error) => {
            tracing::warn!(
                target: "window",
                label = "journal",
                token = error.token(),
                "journal host contract"
            );
            builder
        }
    };
    // Import handoff and OAuth brokerage: one message channel, from the
    // journal's top page only.
    let import_host = crate::journal_import::Host::new(app, &origin);
    let builder = match &import_host {
        Some((_, script)) => builder.initialization_script(script.clone()),
        None => builder,
    };
    let page_load_auth_host = import_host.as_ref().map(|(host, _)| host.clone());
    let navigation_origin = origin.clone();
    let navigation_app = app.clone();
    let new_window_origin = origin.clone();
    let new_window_app = app.clone();
    let initiating_window = Arc::new(OnceLock::<WebviewWindow>::new());
    let new_window_source = Arc::clone(&initiating_window);
    let page_load_origin = origin.clone();
    let builder = builder
        // Locked Tauri 2.11.2 (`tauri-runtime-wry` 2.11.2) parses the URI before
        // these callbacks. A main-frame navigation whose URI fails `Url::parse` is
        // allowed (`unwrap_or(true)`) and never reaches `on_navigation`. A new-window
        // URI that fails `Url::parse` is denied before `on_new_window`. This repair
        // does not change that bound.
        .on_navigation(move |url| {
            let decision = journal_window::decide(
                &navigation_origin,
                journal_window::RequestKind::MainFrame,
                url,
            );
            let decision = journal_window::apply(
                decision,
                url,
                |destination| {
                    use tauri_plugin_opener::OpenerExt;
                    match navigation_app
                        .opener()
                        .open_url(destination.as_str(), None::<&str>)
                    {
                        Ok(()) => Ok(()),
                        Err(_) => {
                            log_journal_handoff(destination, "open_failed");
                            Err(())
                        }
                    }
                },
                |_| Ok(()),
            );
            if decision.allows_main_frame() {
                tracing::info!(
                    target: "window",
                    label = "journal",
                    scheme = url.scheme(),
                    host = url.host_str().unwrap_or(""),
                    port = ?url.port_or_known_default(),
                    "journal navigation"
                );
            }
            decision.allows_main_frame()
        })
        .on_new_window(move |url, _features| {
            let decision = journal_window::decide(
                &new_window_origin,
                journal_window::RequestKind::NewWindow,
                &url,
            );
            let _ = journal_window::apply(
                decision,
                &url,
                |destination| {
                    use tauri_plugin_opener::OpenerExt;
                    match new_window_app
                        .opener()
                        .open_url(destination.as_str(), None::<&str>)
                    {
                        Ok(()) => Ok(()),
                        Err(_) => {
                            log_journal_handoff(destination, "open_failed");
                            Err(())
                        }
                    }
                },
                |destination| {
                    let Some(window) = new_window_source.get().cloned() else {
                        log_journal_handoff(destination, "closing");
                        return Err(());
                    };
                    let destination = destination.clone();
                    let log_destination = destination.clone();
                    std::thread::spawn(move || {
                        if window.navigate(destination).is_err() {
                            log_journal_handoff(&log_destination, "closing");
                        }
                    });
                    Ok(())
                },
            );
            tauri::webview::NewWindowResponse::Deny
        })
        .on_page_load(move |window, payload| {
            let kind = match payload.event() {
                PageLoadEvent::Started => {
                    crate::dashboard_lock::navigation(&window);
                    if let Some(host) = &page_load_auth_host {
                        host.tear_down_auth();
                    }
                    journal_window::PageLoadKind::Started
                }
                PageLoadEvent::Finished => {
                    let origin_ok = journal_window::JournalOrigin::from_url(payload.url()).as_ref()
                        == Some(&page_load_origin);
                    if origin_ok {
                        crate::dashboard_lock::loaded(&window);
                    }
                    let current = window
                        .app_handle()
                        .try_state::<crate::app::AppState>()
                        .and_then(|state| {
                            state
                                .journal_window
                                .lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner)
                                .current()
                                .map(str::to_owned)
                        });
                    // A warm Finished publishes only for the registered window on the journal origin.
                    if journal_window::notice_finished(
                        current.as_deref(),
                        window.label(),
                        origin_ok,
                    ) == journal_window::NoticeFinished::Publish
                    {
                        crate::notices::on_document_finished(
                            window.app_handle(),
                            window.label(),
                            payload.url().as_str(),
                        );
                        crate::tiles::sync_journal_window(window.app_handle(), window.label());
                    } else if current.as_deref() == Some(window.label()) {
                        crate::notices::on_journal_page_finished_off_origin(
                            window.app_handle(),
                            window.label(),
                        );
                    }
                    journal_window::PageLoadKind::Finished
                }
            };
            let effect =
                journal_window::page_load_effect(&page_load_origin, kind, payload.url().as_str());
            if effect.page_started {
                page_load_started.store(true, Ordering::Relaxed);
            }
            tracing::info!(
                target: "window",
                label = "journal",
                event = match payload.event() {
                    PageLoadEvent::Started => "started",
                    PageLoadEvent::Finished => "finished",
                },
                "journal page load"
            );
            if effect.ready {
                page_loaded.notify_one();
            }
        });

    #[cfg(not(windows))]
    {
        let effect =
            journal_window::filter_install_effect(journal_window::FilterInstall::MissingInterface);
        debug_assert!(effect.fail_closed && !effect.navigate);
        drop(builder);
        return Err(tauri::Error::InvalidWebviewUrl("journal document filter"));
    }

    #[cfg(windows)]
    {
        let window = builder.build()?;
        let owner = window
            .hwnd()
            .inspect_err(|_| {
                let _ = window.destroy();
            })?
            .0 as isize;
        remember_live_journal_profile(label, profile_name);
        {
            let cleanup_app = app.clone();
            let cleanup_label = label.to_owned();
            // Acquire before even attempting the bootstrap. The bridge can
            // retire its opener, but the OS address stays owned on every
            // failure path until the matching native window is destroyed.
            let state = app.state::<crate::app::AppState>();
            let lease = state
                .journal_bridge
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .as_ref()
                .map(|bridge| bridge.hold_until_destroyed());
            let lease = std::sync::Mutex::new(lease);
            window.on_window_event(move |event| {
                if matches!(event, tauri::WindowEvent::Destroyed) {
                    if let Some(hold) = lease
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .take()
                    {
                        // Destroyed can run inside WM_DESTROY, before child
                        // windows are gone. Never wait on the window thread.
                        tauri::async_runtime::spawn(async move {
                            platform_win::dashboard_hello::wait_for_destruction(owner).await;
                            drop(hold);
                        });
                    }
                    forget_live_journal_profile(&cleanup_label);
                    spawn_journal_origin_sweep(&cleanup_app);
                }
            });
        }
        if initiating_window.set(window.clone()).is_err() {
            return Err(journal_build_stopped(
                &window,
                journal_window::BuildFault::InitiatingWindowSet,
                None,
            ));
        }
        let installed = Arc::new(std::sync::Mutex::new(None));
        let installed_for_callback = Arc::clone(&installed);
        let profile_verified = Arc::new(std::sync::Mutex::new(None));
        let profile_verified_for_callback = Arc::clone(&profile_verified);
        let expected_profile = profile_name.to_owned();
        let window_for_callback = window.clone();
        let import_origin = origin.clone();
        let offline_origin = origin.clone();
        let import_app = app.clone();
        let import_label = label.to_string();
        let import_for_view = import_host.as_ref().map(|(host, _)| host.clone());
        let with_webview_result = window.with_webview(move |webview| {
            let verified_path = platform_win::locale::verify_webview_profile(
                &webview.controller(),
                &expected_profile,
            );
            *profile_verified_for_callback
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(verified_path);
            let offline_installed = platform_win::journal_document_filter::install_offline_handler(
                &webview.controller(),
                offline_origin,
            );
            tracing::info!(
                target: "window",
                label = "journal",
                installed = offline_installed,
                "journal offline handler"
            );
            if let Some(host) = import_for_view {
                let installed = platform_win::journal_import_channel::install(
                    &webview.controller(),
                    webview.environment(),
                    &import_origin,
                    move |id, header| {
                        crate::journal_import::receive(
                            &import_app,
                            &import_label,
                            &host,
                            id,
                            header,
                        )
                    },
                );
                tracing::info!(
                    target: "window",
                    label = "journal",
                    installed,
                    "journal import channel"
                );
            }
            let terminate_window = window_for_callback.clone();
            let install = platform_win::journal_document_filter::install_document_filter(
                webview.controller(),
                webview.environment(),
                origin,
                move |_fault| {
                    terminate_window.destroy().ok();
                },
            );
            *installed_for_callback
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(install);
        });
        if with_webview_result.is_err() {
            return Err(journal_build_stopped(
                &window,
                journal_window::BuildFault::WebviewUnavailable,
                None,
            ));
        }

        let installed = installed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        let window_still_present = app.get_webview_window(label).is_some();
        tracing::info!(
            target: "window",
            label = "journal",
            filter = installed.map_or(0, journal_window::FilterInstall::code),
            window_present = window_still_present,
            "journal document filter install"
        );
        let effect = journal_window::deferred_install_effect(window_still_present, installed);
        if !window_still_present {
            return Err(journal_build_stopped(
                &window,
                journal_window::BuildFault::WindowGone,
                installed,
            ));
        }
        let Some(install) = installed else {
            return Err(journal_build_stopped(
                &window,
                journal_window::BuildFault::InstallNotRun,
                None,
            ));
        };
        let verified_profile_path = profile_verified
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
            .flatten();
        if verified_profile_path.is_none() {
            return Err(journal_build_stopped(
                &window,
                journal_window::BuildFault::ProfileMismatch,
                Some(install),
            ));
        }
        if !effect.navigate {
            return Err(journal_build_stopped(
                &window,
                journal_window::BuildFault::FilterRefused,
                Some(install),
            ));
        }
        let returned_import_host = import_host.as_ref().map(|(host, _)| host.clone());
        if let Some((host, _)) = import_host {
            let drop_app = app.clone();
            let drop_label = label.to_string();
            window.on_window_event(move |event| match event {
                tauri::WindowEvent::DragDrop(tauri::DragDropEvent::Drop { paths, .. }) => {
                    if let Some(window) = drop_app.get_webview_window(&drop_label) {
                        crate::journal_import::dropped(&window, &host, paths.clone());
                    }
                }
                tauri::WindowEvent::CloseRequested { .. } | tauri::WindowEvent::Destroyed => {
                    host.tear_down_auth();
                }
                _ => {}
            });
        }
        if let Err(error) = crate::dashboard_lock::install(&window, title.to_string()) {
            let _ = window.destroy();
            return Err(error);
        }
        if let Err(error) = crate::window_top::install(&window, crate::window_top::Kind::Journal) {
            tracing::warn!(target: "window", label = "journal", %error, "window strip");
        }
        if navigation
            .navigate(bootstrap_url, |url| window.navigate(url))
            .is_err()
        {
            return Err(journal_build_stopped(
                &window,
                journal_window::BuildFault::NavigateFailed,
                Some(install),
            ));
        }

        if !crate::window_top::restore(&window) {
            if let Err(error) =
                crate::window_top::fit_new(&window, crate::window_top::Kind::Journal)
            {
                tracing::warn!(target: "window", label = "journal", %error, "window size");
            }
        }
        if let Err(error) = window.show() {
            window.destroy().ok();
            return Err(error);
        }
        window.set_focus().ok();
        tracing::info!(
            target: "window",
            label = "journal",
            visible_after_show = ?window.is_visible().ok(),
            "journal window shown"
        );
        Ok((window, returned_import_host))
    }
}

/// Close a journal window that stopped before the journal was loaded, and name the
/// step in the log. The window never reaches the journal from here.
#[cfg(windows)]
fn journal_build_stopped(
    window: &WebviewWindow,
    fault: journal_window::BuildFault,
    install: Option<journal_window::FilterInstall>,
) -> tauri::Error {
    tracing::warn!(
        target: "window",
        label = "journal",
        token = fault.token(),
        code = fault.code(),
        filter = install.map_or(0, journal_window::FilterInstall::code),
        "journal window build stopped"
    );
    window.destroy().ok();
    tauri::Error::InvalidWebviewUrl("journal document filter")
}

fn log_journal_handoff(url: &tauri::Url, outcome: &'static str) {
    tracing::warn!(
        target: "window",
        label = "journal",
        outcome,
        scheme = url.scheme(),
        host = url.host_str().unwrap_or(""),
        port = ?url.port_or_known_default(),
        "journal handoff"
    );
}

/// Open (or focus) the About window.
pub fn open_about(app: &tauri::AppHandle) -> tauri::Result<()> {
    on_ui_thread(app, |app| build_about(&app))
}

fn build_about(app: &tauri::AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window("about") {
        window.set_focus()?;
        tracing::info!(
            target: "window",
            label = "about",
            action = "focus_existing",
            "window open"
        );
        return Ok(());
    }

    // Native buttons, no caption text, color from the sun-arc ground. Opaque, so that ground is the page and not Mica.
    let window = shared_webview_environment(
        app,
        WebviewWindowBuilder::new(app, "about", WebviewUrl::App("index.html".into())),
        None,
    )?
    .title(observer_model::i18n::message(
        "windows.desktop.shared.app.aboutsolstone",
        &[],
    ))
    .inner_size(360.0, 480.0)
    .visible(true)
    .build()?;
    bind_caption(&window);
    let teardown_app = app.clone();
    window.on_window_event(move |event| {
        if matches!(event, tauri::WindowEvent::Destroyed) {
            sweep_if_no_other_windows(&teardown_app, "about");
        }
    });
    tracing::info!(
        target: "window",
        label = "about",
        action = "create",
        "window open"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_navigation_keeps_only_the_latest_selection_for_this_window() {
        let mut nav = SettingsNavigation::default();
        for (route, expected) in [
            (crate::tray::attention_route("folders"), "folders"),
            (crate::tray::attention_route("Obsidian"), "obsidian"),
            ("updates", "updates"),
        ] {
            assert_eq!(nav.begin(route), format!("index.html?route={expected}"));
            assert_eq!(nav.select("audio"), None);
            assert_eq!(nav.select("import"), None);
            assert_eq!(nav.ready(), Some("import"));
            assert_eq!(nav.ready(), None);
            assert_eq!(nav.select(route), Some(expected));
        }
        nav.begin("updates");
        nav.select("folders");
        nav.begin("sources");
        assert_eq!(nav.ready(), None);
    }

    #[test]
    fn journal_titles_format_mark_unavailable_and_masked_copy() {
        let mark = pl_transport_win::unknown_journals::mark_spec_for_jid(
            "f30ed159-ef46-8e9c-913f-e49f0fe7d201",
        )
        .expect("mark spec for canonical jid");
        let rendered = journal_window_title(Some(&mark));
        let expected = format!(
            "{}\u{00B7}{}",
            mark.words[0].to_lowercase(),
            mark.words[1].to_lowercase()
        );
        assert_eq!(rendered, expected);
        assert_ne!(rendered.to_lowercase(), "solstone");
        assert_eq!(
            journal_window_title(None),
            observer_model::i18n::message("windows.ui.markunavailable", &[])
        );
        assert_eq!(
            journal_masked_window_title(),
            observer_model::i18n::message(
                "windows.desktop.shared.copy.setupjournalcardheading",
                &[]
            )
        );
        assert_ne!(journal_masked_window_title(), rendered);
        assert_ne!(journal_masked_window_title().to_lowercase(), "solstone");
    }

    #[test]
    fn minimized_tracker_emits_only_on_transitions_ignores_errors_and_is_per_window() {
        let mut tracker = MinimizedTracker::default();
        // Starts unminimized: repeated false and Err are silent.
        assert_eq!(tracker.update::<&str>(Ok(false)), None);
        assert_eq!(tracker.update::<&str>(Err("transient")), None);

        // Transition false -> true emits once; repeated true and Err stay silent.
        assert_eq!(tracker.update::<&str>(Ok(true)), Some(true));
        assert_eq!(tracker.update::<&str>(Ok(true)), None);
        assert_eq!(tracker.update::<&str>(Err("transient")), None);

        // Transition true -> false emits once; repeated false stays silent.
        assert_eq!(tracker.update::<&str>(Ok(false)), Some(false));
        assert_eq!(tracker.update::<&str>(Ok(false)), None);

        // A new window gets a fresh tracker starting unminimized (no global leak).
        let mut second_window = MinimizedTracker::default();
        assert_eq!(second_window.update::<&str>(Ok(false)), None);
        assert_eq!(second_window.update::<&str>(Ok(true)), Some(true));
    }
}
