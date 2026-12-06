// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! On-demand windows: Settings, About, and the paired journal.
//!
//! Windows are created when requested and destroyed on close; the process stays
//! tray-resident. None is auto-shown at launch. Settings panes: Status + Sources
//! (Wave 1); Pairing (Wave 2). Our bundled window roots carry AutomationIds
//! from the contract SoT (`observer_contract::settings::WINDOW_ROOT`,
//! `observer_contract::about::WINDOW_ROOT`); the journal is external content.

use std::sync::atomic::{AtomicBool, Ordering};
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
fn shared_webview_environment<'a>(
    app: &tauri::AppHandle,
    builder: WebviewWindowBuilder<'a, tauri::Wry, tauri::AppHandle>,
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
        let environment = platform_win::locale::webview_environment(&directory, WEBVIEW_ARGS)
            .map_err(|error| tauri::Error::Io(std::io::Error::other(error.to_string())))?;
        builder.with_environment(environment)
    };
    #[cfg(not(windows))]
    let _ = app;
    Ok(builder)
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

fn open_settings_internal(app: &tauri::AppHandle, destination: &str) -> tauri::Result<()> {
    let destination = destination.to_string();
    on_ui_thread(app, move |app| build_settings(&app, &destination))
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

fn build_settings(app: &tauri::AppHandle, destination: &str) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window("settings") {
        window.set_focus()?;
        // Focus alone is not navigation. The same event opens the deck or a source page.
        let _ = window.emit("settings://navigate", destination);
        tracing::info!(
            target: "window",
            label = "settings",
            action = "focus_existing",
            "window open"
        );
        return Ok(());
    }

    let url = if destination == "sources" {
        WebviewUrl::App("index.html?route=sources".into())
    } else if matches!(
        destination,
        "audio"
            | "screen"
            | "browsers"
            | "obsidian"
            | "screenshots"
            | "import"
            | "updates"
            | "dashboard-lock"
    ) {
        WebviewUrl::App(format!("index.html?route={destination}").into())
    } else {
        WebviewUrl::App("index.html".into())
    };

    // Native decorations stay. This window is opaque, so the webview's ground
    // is the ground. About uses this same caption.
    let window = shared_webview_environment(app, WebviewWindowBuilder::new(app, "settings", url))?
        .title("solstone")
        .inner_size(1180.0, 760.0)
        .min_inner_size(360.0, 480.0)
        .visible(true)
        .build()?;
    bind_caption(&window);

    let teardown_app = app.clone();
    window.on_window_event(move |event| {
        if let tauri::WindowEvent::DragDrop(tauri::DragDropEvent::Drop { paths, .. }) = event {
            crate::import::add_paths(teardown_app.clone(), paths.clone());
            if let Some(window) = teardown_app.get_webview_window("settings") {
                let _ = window.emit("settings://navigate", "import");
            }
        }
        if matches!(event, tauri::WindowEvent::Focused(true)) {
            crate::import::trigger_reconcile();
        }
        if matches!(event, tauri::WindowEvent::Destroyed) {
            crate::import::cancel_remove(None);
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

/// Open (or focus) the Settings window on the deck. Same destination as [`open_settings`].
pub fn open_settings_sources(app: &tauri::AppHandle) -> tauri::Result<()> {
    open_settings_internal(app, "sources")
}

/// Open (or focus) the Settings window on the updates page.
pub fn open_settings_updates(app: &tauri::AppHandle) -> tauri::Result<()> {
    open_settings_internal(app, "updates")
}

/// Open (or focus) the Settings window on one source's page.
pub fn open_settings_source(app: &tauri::AppHandle, source: &str) -> tauri::Result<()> {
    let destination = match source {
        "audio" | "screen" | "browsers" | "obsidian" | "screenshots" | "folders" | "import" => {
            source
        }
        _ => "sources",
    };
    open_settings_internal(app, destination)
}

/// Outcome returned by [`open_journal_locked`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OpenOutcome {
    Created,
    FocusedExisting,
    OpenedSettings,
}

/// Outcome returned by the window-launch seam of [`open_journal_locked`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LaunchOutcome {
    Opened,
    HeadlessTest,
}

/// Dispatch opening journal based on pairing phase.
pub async fn dispatch_open_journal<T, FSettings, FBridge, FutSettings, FutBridge>(
    phase: observer_model::PairingPhase,
    on_settings: FSettings,
    on_bridge: FBridge,
) -> Result<T, OpenJournalError>
where
    FSettings: FnOnce() -> FutSettings,
    FutSettings: std::future::Future<Output = Result<T, OpenJournalError>>,
    FBridge: FnOnce() -> FutBridge,
    FutBridge: std::future::Future<Output = Result<T, OpenJournalError>>,
{
    match observer_model::journal_open_choice(phase) {
        observer_model::JournalOpenChoice::Settings => on_settings().await,
        observer_model::JournalOpenChoice::Bridge => on_bridge().await,
    }
}

pub trait JournalSurface: Send + Sync {
    fn open_settings(&self) -> tauri::Result<()>;
    fn focus_journal_if_present(&self, path: Option<&str>) -> tauri::Result<bool>;
    fn close_journal(&self);
}

impl JournalSurface for tauri::AppHandle {
    fn open_settings(&self) -> tauri::Result<()> {
        open_settings(self)
    }

    fn focus_journal_if_present(&self, path: Option<&str>) -> tauri::Result<bool> {
        if let Some(window) = opened_journal_window(self) {
            if let Some(path) = path {
                navigate_journal(&window, path)?;
            } else if window
                .url()
                .ok()
                .is_some_and(|url| url.path() == journal_window::SOCIAL_JOIN_PATH)
            {
                navigate_journal(&window, "/")?;
            }
            window.unminimize()?;
            window.set_focus()?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    fn close_journal(&self) {
        if let Some(window) = opened_journal_window(self) {
            window.close().ok();
        }
    }
}

fn opened_journal_window(app: &tauri::AppHandle) -> Option<WebviewWindow> {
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
        None => format!("mark{}unavailable", '\u{00B7}'),
    }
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
    result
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

fn navigate_journal(window: &WebviewWindow, path: &str) -> tauri::Result<()> {
    let mut url = window.url()?;
    // Only a ready authenticated journal window reaches this function.
    observer_model::journal_target::set_journal_path(&mut url, path);
    window.navigate(url)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OpenIntent<'a> {
    Normal(Option<&'a str>),
    SocialJoin,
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
    journal_window::social_join_page_html(hold_state, &copy)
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
}

pub(crate) async fn open_journal_inner_with_probe<S, P, Fut>(
    state: &crate::app::AppState,
    surface: &S,
    app: Option<&tauri::AppHandle>,
    intent: OpenIntent<'_>,
    probe: P,
) -> Result<(), OpenJournalError>
where
    S: JournalSurface,
    P: FnOnce() -> Fut,
    Fut: std::future::Future<Output = pl_transport_win::SocialJoinCapability>,
{
    let open_guard = state.journal_open_lock.lock().await;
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
    .map(|_| ())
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
    let phase = state
        .sync
        .lock()
        .map(|s| s.pairing.phase)
        .unwrap_or(observer_model::PairingPhase::NotPaired);

    dispatch_open_journal(
        phase,
        || async {
            if expected_binding.is_some() {
                return Err(OpenJournalError::ConnectionChanged);
            }
            let _ = surface.open_settings();
            Ok(OpenOutcome::OpenedSettings)
        },
        || async {
            let root = state.sync_config.state_path.parent().expect("per-user state root");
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

            let (target_path, clear_after) = if phase == observer_model::PairingPhase::Paired {
                match intent {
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
            };

            if surface
                .focus_journal_if_present(target_path.as_deref())
                .map_err(|_| OpenJournalError::OpenFailed)?
            {
                if let Some(expected) = expected_binding {
                    let access = state.credential_access.lock().await.clone();
                    if !access
                        .as_ref()
                        .is_some_and(|access| setup_binding_still_valid(state, access, expected))
                    {
                        surface.close_journal();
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
            // The window is titled by the mark of the pairing the bridge serves. A
            // cold `--open-journal` gets here before sync has read the pairing
            // state, so the mark comes from that credential, not from sync.
            let title = journal_window_title(
                pl_transport_win::unknown_journals::mark_spec_for_jid(
                    &access.client_slot().load().credential().instance_id,
                )
                .as_ref(),
            );

            let offline_html: Arc<dyn Fn(&str) -> String + Send + Sync> = Arc::new(|target| {
                let next = journal_window::offline_next_from_target(target);
                journal_window::offline_page_html(
                    &observer_model::i18n::message("windows.import.holdoffline", &[]),
                    &observer_model::i18n::message("windows.desktop.shared.copy.offlinebody", &[]),
                    &observer_model::i18n::message("windows.desktop.shared.copy.tryagain", &[]),
                    &next,
                )
            });
            let social_join_html: pl_transport_win::journal_bridge::LocalPageRenderer =
                Arc::new(|target| Some(social_join_page_for_target(target)));

            let handle =
                match pl_transport_win::journal_bridge::start_for_window_with_social_join(
                    access.clone(),
                    offline_html,
                    social_join_html,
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
                Ok(mut guard) => Ok(guard.replace(handle)),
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

            match launch(title, url).await {
                Ok(LaunchOutcome::Opened) => {}
                Ok(LaunchOutcome::HeadlessTest) => return Ok(OpenOutcome::Created),
                Err(error) => {
                    shutdown_journal_bridge_and_wait(state).await;
                    return Err(error);
                }
            }

            if let Some(expected) = expected_binding {
                if !setup_binding_still_valid(state, &access, expected) {
                    surface.close_journal();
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
    let page_loaded = Arc::new(Notify::new());
    let page_load_started = Arc::new(AtomicBool::new(false));
    let label = state
        .journal_window
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .next_attempt();
    let window = match build_journal_window_on_main_thread(
        app,
        label.clone(),
        title,
        url,
        page_loaded.clone(),
        page_load_started.clone(),
    )
    .await
    {
        Ok(window) => window,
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
    let navigated = tokio::time::timeout(JOURNAL_READY_TIMEOUT, page_loaded.notified())
        .await
        .is_ok();
    let elapsed_ms = started.elapsed().as_millis() as u64;
    let usable_reason = journal_window_is_usable(&window);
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
        window.close().ok();
        log_journal_open_failed();
        return Err(OpenJournalError::OpenFailed);
    }

    let teardown_app = app.clone();
    window.on_window_event(move |event| {
        if matches!(
            event,
            tauri::WindowEvent::CloseRequested { .. }
                | tauri::WindowEvent::Destroyed
                | tauri::WindowEvent::Focused(false)
        ) {
            crate::import::trigger_reconcile();
        }
        if matches!(event, tauri::WindowEvent::Destroyed) {
            if let Some(state) = teardown_app.try_state::<crate::app::AppState>() {
                if let Ok(mut guard) = state.journal_bridge.lock() {
                    if let Some(handle) = guard.take() {
                        handle.begin_shutdown();
                    }
                }
            }
        }
    });
    state
        .journal_window
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .opened(label);
    Ok(LaunchOutcome::Opened)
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

// INVARIANT: `open_journal` must always run off the Tauri main thread. The tray
// path spawns it onto `tauri::async_runtime`, and the IPC path is an async
// command. Calling it from setup/main thread would deadlock while waiting for
// this main-thread closure; the `--open-journal` single-instance control verb
// also dispatches onto the async runtime before it calls this function.
async fn build_journal_window_on_main_thread(
    app: &tauri::AppHandle,
    label: String,
    title: String,
    url: String,
    page_loaded: Arc<Notify>,
    page_load_started: Arc<AtomicBool>,
) -> tauri::Result<WebviewWindow> {
    let (tx, rx) = oneshot::channel();
    let app_for_main = app.clone();
    app.run_on_main_thread(move || {
        let res = build_journal_window(
            &app_for_main,
            &label,
            &title,
            &url,
            page_loaded,
            page_load_started,
        );
        let _ = tx.send(res);
    })?;

    rx.await.map_err(|_| tauri::Error::FailedToReceiveMessage)?
}

fn build_journal_window(
    app: &tauri::AppHandle,
    label: &str,
    title: &str,
    url: &str,
    page_loaded: Arc<Notify>,
    page_load_started: Arc<AtomicBool>,
) -> tauri::Result<WebviewWindow> {
    let parsed: tauri::Url = url.parse().map_err(tauri::Error::InvalidUrl)?;
    let origin = journal_window::JournalOrigin::from_url(&parsed)
        .ok_or(tauri::Error::InvalidWebviewUrl("journal bootstrap origin"))?;
    #[cfg(windows)]
    let bootstrap_url = parsed.clone();
    // wry Navigates during build, before with_webview; construct on about:blank,
    // then navigate the bootstrap URL only after comprehensive filtering is installed.
    let placeholder = tauri::Url::parse("about:blank").expect("valid placeholder URL");
    let builder = shared_webview_environment(
        app,
        WebviewWindowBuilder::new(app, label, WebviewUrl::External(placeholder)),
    )?
    .title(title)
    .inner_size(1100.0, 800.0)
    .min_inner_size(640.0, 480.0)
    .visible(false);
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
                    if journal_window::JournalOrigin::from_url(payload.url()).as_ref()
                        == Some(&page_load_origin)
                    {
                        crate::dashboard_lock::loaded(&window);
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
        if initiating_window.set(window.clone()).is_err() {
            return Err(journal_build_stopped(
                &window,
                journal_window::BuildFault::InitiatingWindowSet,
                None,
            ));
        }
        let installed = Arc::new(std::sync::Mutex::new(None));
        let installed_for_callback = Arc::clone(&installed);
        let window_for_callback = window.clone();
        let import_origin = origin.clone();
        let offline_origin = origin.clone();
        let import_app = app.clone();
        let import_label = label.to_string();
        let import_for_view = import_host.as_ref().map(|(host, _)| host.clone());
        let with_webview_result = window.with_webview(move |webview| {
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
                    terminate_window.close().ok();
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
        if !effect.navigate {
            return Err(journal_build_stopped(
                &window,
                journal_window::BuildFault::FilterRefused,
                Some(install),
            ));
        }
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
        if let Err(error) = crate::dashboard_lock::install(&window) {
            let _ = window.close();
            return Err(error);
        }
        if window.navigate(bootstrap_url).is_err() {
            return Err(journal_build_stopped(
                &window,
                journal_window::BuildFault::NavigateFailed,
                Some(install),
            ));
        }

        if let Err(error) =
            window.set_size(tauri::Size::Logical(tauri::LogicalSize::new(1100.0, 800.0)))
        {
            window.close().ok();
            return Err(error);
        }
        window.center().ok();
        if let Err(error) = window.show() {
            window.close().ok();
            return Err(error);
        }
        window.set_focus().ok();
        tracing::info!(
            target: "window",
            label = "journal",
            visible_after_show = ?window.is_visible().ok(),
            "journal window shown"
        );
        Ok(window)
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
    window.close().ok();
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

    // Same caption as settings: native buttons, no caption text, color from the
    // sun-arc ground. Opaque, so that ground is the page and not Mica.
    let window = shared_webview_environment(
        app,
        WebviewWindowBuilder::new(app, "about", WebviewUrl::App("index.html".into())),
    )?
    .title(observer_model::i18n::message(
        "windows.desktop.shared.app.aboutsolstone",
        &[],
    ))
    .inner_size(360.0, 480.0)
    .visible(true)
    .build()?;
    bind_caption(&window);
    tracing::info!(
        target: "window",
        label = "about",
        action = "create",
        "window open"
    );
    Ok(())
}
