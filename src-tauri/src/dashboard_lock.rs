// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::Instant;

use journal_window::continuity::PageFailure;
use journal_window::dashboard_lock::{
    apply_cover_and_title, derive_view_state, Admission, CoverApplyOutcome, PaintCoalescer,
    PaintOutcome,
};
use journal_window::import_host::DashboardAction;
use observer_model::i18n::message;
use platform_win::dashboard_hello::{self as hello, Availability};
use serde_json::json;
use tauri::{Manager, WebviewWindow};
use tauri_plugin_opener::OpenerExt;

struct View {
    label: String,
    unlocked_title: String,
    applied_title: Option<String>,
    admission: Admission,
    document: Option<String>,
    document_epoch: u64,
    pin: bool,
    pin_handoff_pending: bool,
    pin_handoff_sent: bool,
    failed: bool,
    loaded: bool,
    page: journal_window::continuity::Page,
    details_open: bool,
    reload_on_show: bool,
    can_keep: bool,
}
struct Device {
    enabled: bool,
    availability: Availability,
    epoch: u64,
    changing: bool,
    opened_settings_from_journal: bool,
    view: Option<View>,
    /// The last `dashboardLock.policy` seconds any journal document sent; the
    /// tile window's limits.
    policy_seconds: Option<u64>,
    /// The last Hello availability that wasn't `Busy` (a probe in flight or
    /// one that failed), for the open tile's lock.
    known_availability: Option<Availability>,
}
fn preference() -> std::path::PathBuf {
    platform_win::local_data_root().join("dashboard-hello.enabled")
}
static DEVICE: LazyLock<Mutex<Device>> = LazyLock::new(|| {
    Mutex::new(Device {
        // An unreadable marker must keep the view covered.
        enabled: preference().try_exists().unwrap_or(true),
        availability: Availability::Busy,
        epoch: 0,
        changing: false,
        opened_settings_from_journal: false,
        view: None,
        policy_seconds: None,
        known_availability: None,
    })
});
fn device() -> MutexGuard<'static, Device> {
    DEVICE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}
fn current<'a>(d: &'a mut Device, label: &str) -> Option<&'a mut View> {
    d.view.as_mut().filter(|v| v.label == label)
}
fn copy(key: &str) -> String {
    message(&format!("windows.dashboardlock.{key}"), &[])
}
fn masked_window_title() -> String {
    message("windows.desktop.shared.copy.setupjournalcardheading", &[])
}
pub fn initially_covered() -> bool {
    device().enabled
}

pub fn journal_covered(label: &str) -> bool {
    let mut d = device();
    let availability = d.availability;
    let enabled = d.enabled;
    let Some(v) = current(&mut d, label) else {
        return false;
    };
    v.page.covered()
        || derive_view_state(
            availability,
            enabled,
            v.pin,
            v.pin_handoff_pending,
            &v.admission,
        )
        .covered
}
fn window_is_dark(window: &WebviewWindow) -> bool {
    matches!(window.theme(), Ok(tauri::Theme::Dark))
}
fn open_options(app: &tauri::AppHandle) -> Result<(), String> {
    app.opener()
        .open_url("ms-settings:signinoptions", None::<&str>)
        .map_err(|e| e.to_string())
}

pub struct OwnedDialogGuard {
    window: WebviewWindow,
}

impl Drop for OwnedDialogGuard {
    fn drop(&mut self) {
        let is_foreground = self
            .window
            .hwnd()
            .is_ok_and(|h| platform_win::window_focus::is_foreground_root(h.0 as isize));
        if let Some(v) = current(&mut device(), self.window.label()) {
            v.admission.exit_owned_dialog(is_foreground, Instant::now());
        }
        paint(&self.window);
    }
}

pub fn enter_owned_dialog(window: &WebviewWindow) -> OwnedDialogGuard {
    if let Some(v) = current(&mut device(), window.label()) {
        v.admission.enter_owned_dialog(Instant::now());
    }
    OwnedDialogGuard {
        window: window.clone(),
    }
}

#[tauri::command]
pub fn dashboard_hello_options(window: WebviewWindow) -> Result<(), String> {
    crate::logs::require_settings(&window)?;
    open_options(window.app_handle())
}

fn status(d: &Device) -> serde_json::Value {
    json!({"enabled": d.enabled, "availability": d.availability.as_str()})
}

#[tauri::command]
pub async fn dashboard_hello_status(window: WebviewWindow) -> Result<serde_json::Value, String> {
    crate::logs::require_settings(&window)?;
    probe(window.app_handle()).await;
    Ok(status(&device()))
}

fn apply_availability(d: &mut Device, available: Availability) -> bool {
    let prev = d.availability;
    let changed = prev != available;
    d.availability = available;
    // While Hello is enabled, a change in its last known (non-`Busy`) value
    // moves the lock for an open tile: Available, Busy, Unavailable loses
    // protection and closes it. The first answer after start does not.
    if available != Availability::Busy {
        let before = d.known_availability.replace(available);
        if d.enabled && before.is_some_and(|before| before != available) {
            crate::web_tile::lock_event();
        }
    }
    if changed {
        let lost_hello = !prev.is_unavailable() && available.is_unavailable();
        if let Some(v) = &mut d.view {
            if available != Availability::Busy {
                v.admission.lock();
            }
            if d.enabled && lost_hello && v.pin {
                v.pin_handoff_pending = true;
                v.pin_handoff_sent = false;
            } else {
                v.pin_handoff_pending = false;
                v.pin_handoff_sent = false;
            }
        }
    }
    changed
}

async fn probe(app: &tauri::AppHandle) {
    let available = tauri::async_runtime::spawn_blocking(hello::availability)
        .await
        .unwrap_or(Availability::Busy);
    let changed = {
        let mut d = device();
        apply_availability(&mut d, available)
    };
    if changed {
        refresh_view(app);
        let label = device().view.as_ref().map(|v| v.label.clone());
        if let Some(w) = label.and_then(|l| app.get_webview_window(&l)) {
            maybe_prompt(&w);
        }
    }
}

#[tauri::command]
pub async fn dashboard_hello_set(window: WebviewWindow, enabled: bool) -> Result<bool, String> {
    crate::logs::require_settings(&window)?;
    let owner = window.hwnd().map_err(|e| e.to_string())?.0 as isize;
    let epoch = {
        let mut d = device();
        if d.changing
            || d.enabled == enabled
            || d.view.as_ref().is_some_and(|v| v.admission.prompting())
        {
            return Ok(false);
        }
        d.changing = true;
        d.epoch
    };

    // Always re-probe live availability when disabling so we only skip Windows Hello
    // when Hello is genuinely unavailable on this PC right now.
    let live_availability = if !enabled {
        let live = tauri::async_runtime::spawn_blocking(hello::availability)
            .await
            .unwrap_or(Availability::Busy);
        let changed = {
            let mut d = device();
            apply_availability(&mut d, live)
        };
        if changed {
            refresh_view(window.app_handle());
        }
        if live == Availability::Busy {
            device().changing = false;
            return Ok(false);
        }
        Some(live)
    } else {
        None
    };

    let skip_verify = !enabled && live_availability.is_some_and(Availability::is_unavailable);
    let verified = if skip_verify {
        true
    } else {
        tauri::async_runtime::spawn_blocking(move || hello::verify(owner, &copy("reason")))
            .await
            .unwrap_or(false)
    };
    let same_window = window.hwnd().is_ok_and(|hwnd| hwnd.0 as isize == owner);
    let changed = {
        let mut d = device();
        d.changing = false;
        if !verified || d.epoch != epoch || !platform_win::is_session_eligible() || !same_window {
            return Ok(false);
        }
        let path = preference();
        let disk_result = if enabled {
            std::fs::create_dir_all(path.parent().expect("preference parent"))
                .and_then(|()| std::fs::write(path, []))
        } else {
            match std::fs::remove_file(path) {
                Ok(()) => Ok(()),
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(err) => Err(err),
            }
        };
        disk_result.map_err(|e| e.to_string())?;
        d.enabled = enabled;
        d.epoch = d.epoch.wrapping_add(1);
        crate::web_tile::lock_event();
        let from_journal = std::mem::take(&mut d.opened_settings_from_journal);
        if let Some(v) = &mut d.view {
            if enabled && from_journal {
                v.admission.admit_from_settings(Instant::now());
            } else {
                v.admission.lock();
            }
            v.pin_handoff_pending = false;
            v.pin_handoff_sent = false;
        }
        true
    };
    refresh_view(window.app_handle());
    Ok(changed)
}

fn refresh_view(app: &tauri::AppHandle) {
    let label = device().view.as_ref().map(|v| v.label.clone());
    if let Some(window) = label.and_then(|l| app.get_webview_window(&l)) {
        paint(&window);
    }
}

/// Extract a cloned WebView2 controller handle on the Tauri main UI thread,
/// dropping `with_webview`'s internal `window_id` mutex before any Win32,
/// COM, or `WebviewWindow` call runs. Callers must already be on the UI thread.
pub fn take_controller(window: &WebviewWindow) -> Option<hello::WebViewController> {
    thread_local! {
        static SLOT: std::cell::RefCell<Option<hello::WebViewController>> =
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
        return None;
    }
    SLOT.with(|slot| slot.borrow_mut().take())
}

/// Re-read state on the window thread. No queued UI operation carries a
/// positive verification snapshot across a later lock or a navigation.
fn paint(window: &WebviewWindow) {
    let window_for_main = window.clone();
    let scheduled = window.run_on_main_thread(move || {
        paint_on_main_thread(&window_for_main);
    });
    if scheduled.is_err() {
        let _ = window.destroy();
    }
}

fn paint_on_main_thread(window: &WebviewWindow) {
    thread_local! {
        static PAINT: PaintCoalescer = const { PaintCoalescer::new() };
    }
    let outcome = PAINT.with(|coalescer| {
        coalescer.run(|| {
            paint_once(window, || coalescer.is_dirty());
        })
    });
    if outcome == PaintOutcome::Exhausted {
        tracing::warn!(
            target: "window",
            label = "journal",
            "dashboard lock paint exhausted reentrancy budget"
        );
        let _ = window.destroy();
    }
}

fn paint_once(window: &WebviewWindow, is_dirty: impl Fn() -> bool) {
    let owner = match window.hwnd() {
        Ok(hwnd) => hwnd.0 as isize,
        Err(_) => return,
    };
    let dark = window_is_dark(window);
    if current(&mut device(), window.label()).is_none() {
        return;
    }
    let Some(controller) = take_controller(window) else {
        let _ = window.destroy();
        return;
    };
    let (
        protected,
        covered,
        wordless,
        failure,
        help,
        unlocked_title,
        mut applied_title,
        document,
        state,
        title,
        button,
        trigger_pin_doc,
    ) = {
        let mut d = device();
        let availability = d.availability;
        let enabled = d.enabled;
        let Some(v) = current(&mut d, window.label()) else {
            return;
        };
        let render = derive_view_state(
            availability,
            enabled,
            v.pin,
            v.pin_handoff_pending,
            &v.admission,
        );
        // The existing retry can be needed before Hello can proceed. Never
        // offer or retain a disclosure over a lock or a returning page.
        let failure = v.page.failure();
        let help = failure.filter(|_| !render.covered && !v.page.hidden());
        if help.is_none() {
            v.details_open = false;
        }
        let unavailable = availability.is_unavailable();
        let button = if unavailable && v.pin {
            "pin"
        } else if unavailable {
            "options"
        } else {
            "toggle"
        };
        let title = if v.failed && !unavailable {
            "retry"
        } else {
            "locked"
        };
        let trigger_pin_doc = if render.trigger_pin_handoff && !v.pin_handoff_sent {
            v.document.clone().map(|doc| (doc, render.state_supported))
        } else {
            None
        };
        (
            render.protected || v.page.covered() || v.pin,
            render.covered || v.page.covered(),
            !render.covered && v.page.returning(),
            failure,
            help.map(|reason| (reason, v.details_open)),
            v.unlocked_title.clone(),
            v.applied_title.clone(),
            v.document.clone(),
            json!({
                "version": 1,
                "supported": render.state_supported,
                "enabled": render.state_enabled,
                "unlocked": render.state_unlocked,
            }),
            title,
            button,
            trigger_pin_doc,
        )
    };
    if !hello::protect_preview(owner, protected) && protected {
        let _ = window.destroy();
        return;
    }
    let masked = masked_window_title();
    let heading_copy = if failure.is_some() {
        message("windows.reopen.page", &[])
    } else {
        copy(title)
    };
    let guidance = help.map(|(failure, expanded)| {
        let (hint, reason) = match failure {
            PageFailure::Preview => ("windows.reopen.again", "windows.reopen.preview"),
            PageFailure::Renderer => ("windows.reopen.again", "windows.reopen.closed"),
            PageFailure::Timeout => ("windows.reopen.check", "windows.reopen.timeout"),
            PageFailure::Unverified => ("windows.reopen.check", "windows.reopen.unverified"),
        };
        let mut body = message(hint, &[]);
        let toggle = if expanded {
            body.push_str("\n\n");
            body.push_str(&message(reason, &[]));
            "windows.reopen.hide"
        } else {
            "windows.ui.viewdetails"
        };
        (body, message(toggle, &[]))
    });
    let button_copy = if failure.is_some() {
        message("windows.desktop.shared.copy.tryagain", &[])
    } else {
        copy(button)
    };
    let words = (!wordless).then_some((&*heading_copy, &*button_copy));
    let outcome = apply_cover_and_title(
        covered,
        protected,
        &unlocked_title,
        &masked,
        &mut applied_title,
        |outer_title| hello::set_window_title(owner, outer_title),
        |show| hello::show_cover(&controller, owner, show, dark, words, guidance.as_ref()),
    );
    if let Some(v) = current(&mut device(), window.label()) {
        v.applied_title = applied_title;
    }
    match outcome {
        CoverApplyOutcome::Applied => {}
        CoverApplyOutcome::Stop => return,
        CoverApplyOutcome::CloseFailClosed => {
            let _ = window.destroy();
            return;
        }
    }
    if !covered {
        hello::mute(&controller, false);
    }
    drop(controller);
    crate::notices::note_cover(window.app_handle(), covered);
    crate::window_top::page_shows(window, !covered);
    if is_dirty() {
        return;
    }
    if let Some((doc, state_supported)) = trigger_pin_doc {
        let should_eval = {
            let mut d = device();
            current(&mut d, window.label()).is_some_and(|v| {
                if v.pin_handoff_pending
                    && !v.pin_handoff_sent
                    && v.document.as_deref() == Some(doc.as_str())
                {
                    v.pin_handoff_sent = true;
                    true
                } else {
                    false
                }
            })
        };
        if should_eval {
            let doc = json!(doc);
            let _ = window.eval(format!(
                "window.__solstoneDashboardUsePin?.({doc}, {state_supported})"
            ));
        }
    } else if let Some(id) = document {
        let _ = window.eval(format!(
            "if(window.__solstoneDashboardDocument==={})window.solDashboardLock?.deviceState({state})",
            json!(id)
        ));
    }
}

fn retry_picture(window: &WebviewWindow) -> bool {
    let retry = current(&mut device(), window.label()).is_some_and(|v| v.page.retry_frame());
    if retry {
        paint(window);
    }
    retry
}

pub fn screen_unlocked(app: &tauri::AppHandle) {
    let label = device().view.as_ref().map(|v| v.label.clone());
    if let Some(w) = label.and_then(|label| app.get_webview_window(&label)) {
        retry_picture(&w);
    }
}

fn clicked(window: &WebviewWindow) {
    if retry_picture(window) {
        return;
    }
    let retry = current(&mut device(), window.label())
        .filter(|v| v.page.offline() && !v.page.hidden())
        .map(|v| v.page.retry());
    if let Some(update) = retry {
        if let Some(state) = update {
            send(window, state);
        } else if window
            .url()
            .is_ok_and(|u| u.path() == journal_window::OFFLINE_PATH)
        {
            let _ = window.eval("document.querySelector('a.retry')?.click()");
        } else if window.reload().is_err() {
            let _ = window.destroy();
        }
        return;
    }
    let Ok(owner) = window.hwnd().map(|hwnd| hwnd.0 as isize) else {
        return;
    };
    let ticket = {
        let mut d = device();
        let unavailable = d.availability.is_unavailable();
        let state_supported = matches!(
            d.availability,
            Availability::Available | Availability::NotEnrolled | Availability::Busy
        ) || d.enabled;
        if !d.enabled || d.changing {
            return;
        }
        let Some(v) = current(&mut d, window.label()) else {
            return;
        };
        if v.page.covered() {
            return;
        }
        if unavailable {
            if let Some(doc) = v.document.as_ref().filter(|_| v.pin) {
                let doc = json!(doc);
                drop(d);
                let _ = window.eval(format!(
                    "window.__solstoneDashboardUsePin?.({doc}, {state_supported})"
                ));
            } else {
                drop(d);
                let _ = open_options(window.app_handle());
            }
            return;
        }
        let Some(ticket) = v.admission.begin_prompt() else {
            return;
        };
        ticket
    };
    let window = window.clone();
    tauri::async_runtime::spawn(async move {
        let verified =
            tauri::async_runtime::spawn_blocking(move || hello::verify(owner, &copy("reason")))
                .await
                .unwrap_or(false);
        {
            let mut d = device();
            if !d.enabled {
                return;
            }
            let Some(v) = current(&mut d, window.label()) else {
                return;
            };
            let Some(admitted) = v
                .admission
                .finish_prompt(ticket, verified && platform_win::is_session_eligible())
            else {
                return;
            };
            v.failed = !admitted;
            if admitted && !platform_win::window_focus::is_foreground_root(owner) {
                v.admission.await_focus_return(Instant::now());
            }
        }
        paint(&window);
        if !verified {
            probe(window.app_handle()).await;
        }
    });
}

pub fn install(window: &WebviewWindow, unlocked_title: String) -> tauri::Result<()> {
    let owner = window.hwnd()?.0 as isize;
    let dark = window_is_dark(window);
    let win = window.clone();
    hello::install_controls(
        owner,
        &copy("locked"),
        &copy("toggle"),
        dark,
        move |action| match action {
            hello::WindowAction::Unlock => clicked(&win),
            hello::WindowAction::Details => {
                if let Some(v) = current(&mut device(), win.label()) {
                    v.details_open = !v.details_open;
                }
                paint(&win);
            }
            hello::WindowAction::FrameFailed => {
                if let Some(v) = current(&mut device(), win.label()) {
                    v.page.frame_failed();
                }
                paint(&win);
            }
            hello::WindowAction::Restored => {
                retry_picture(&win);
            }
            hello::WindowAction::Activated(focused) => {
                {
                    let mut d = device();
                    if focused && !d.changing {
                        d.opened_settings_from_journal = false;
                    }
                    if let Some(v) = current(&mut d, win.label()) {
                        if focused {
                            v.page.retry_frame();
                        }
                        let was_admitted = v.admission.unlocked();
                        v.admission.focus(focused, Instant::now());
                        if was_admitted && !v.admission.unlocked() {
                            v.failed = false;
                        }
                    }
                }
                paint(&win);
                if focused {
                    let w = win.clone();
                    tauri::async_runtime::spawn(async move {
                        if device().availability != Availability::Available {
                            probe(w.app_handle()).await;
                        }
                        maybe_prompt(&w);
                    });
                }
            }
        },
    )
    .map_err(|e| tauri::Error::Io(std::io::Error::other(e.to_string())))?;
    {
        let mut d = device();
        d.view = Some(View {
            label: window.label().to_owned(),
            unlocked_title: unlocked_title.clone(),
            applied_title: None,
            admission: Admission::default(),
            document: None,
            document_epoch: 0,
            pin: false,
            pin_handoff_pending: false,
            pin_handoff_sent: false,
            failed: false,
            loaded: false,
            page: Default::default(),
            details_open: false,
            reload_on_show: false,
            can_keep: false,
        });
    }
    // Construction here is on the UI STA. Require a successful synchronous
    // cover and masked outer title before any real content can navigate or show.
    if device().enabled {
        let masked = masked_window_title();
        let heading_copy = copy("locked");
        let button_copy = copy("toggle");
        let mut applied_title = None;
        let ok = take_controller(window).is_some_and(|controller| {
            hello::protect_preview(owner, true)
                && apply_cover_and_title(
                    true,
                    true,
                    &unlocked_title,
                    &masked,
                    &mut applied_title,
                    |outer_title| hello::set_window_title(owner, outer_title),
                    |show| {
                        hello::show_cover(
                            &controller,
                            owner,
                            show,
                            dark,
                            Some((&heading_copy, &button_copy)),
                            None,
                        )
                    },
                ) == CoverApplyOutcome::Applied
        });
        if let Some(v) = current(&mut device(), window.label()) {
            v.applied_title = applied_title;
        }
        if !ok {
            return Err(tauri::Error::Io(std::io::Error::other(
                "journal cover unavailable",
            )));
        }
    } else if hello::set_window_title(owner, &unlocked_title) {
        if let Some(v) = current(&mut device(), window.label()) {
            v.applied_title = Some(unlocked_title);
        }
    }
    let w = window.clone();
    window.on_window_event(move |event| match event {
        tauri::WindowEvent::Destroyed => {
            let cleared = {
                let mut d = device();
                if current(&mut d, w.label()).is_some() {
                    d.view = None;
                    d.opened_settings_from_journal = false;
                    true
                } else {
                    false
                }
            };
            if cleared {
                crate::notices::on_journal_window_destroyed(w.app_handle(), w.label());
            }
        }
        tauri::WindowEvent::ThemeChanged(_) => {
            paint(&w);
        }
        _ => {}
    });
    let app = window.app_handle().clone();
    watch_connection(window);
    tauri::async_runtime::spawn(async move {
        probe(&app).await;
    });
    Ok(())
}

fn maybe_prompt(window: &WebviewWindow) {
    let should = {
        let d = device();
        d.enabled
            && !d.changing
            && d.availability == Availability::Available
            && d.view.as_ref().is_some_and(|v| {
                v.label == window.label()
                    && !v.page.covered()
                    && v.loaded
                    && !v.failed
                    && !v.pin_handoff_pending
                    && !v.admission.unlocked()
            })
    };
    if should
        && window
            .hwnd()
            .is_ok_and(|h| platform_win::window_focus::is_foreground_root(h.0 as isize))
    {
        clicked(window);
    }
}

pub fn loaded(window: &WebviewWindow) {
    if let Some(v) = current(&mut device(), window.label()) {
        v.loaded = true;
    }
    maybe_prompt(window);
}

pub fn navigation(window: &WebviewWindow) {
    {
        let mut d = device();
        d.opened_settings_from_journal = false;
        if let Some(v) = current(&mut d, window.label()) {
            // A navigation that raced a close must never reactivate a hidden
            // document. Explicit targets reopen the view before navigating.
            if v.page.hidden() {
                drop(d);
                let _ = window.destroy();
                return;
            }
            v.page.navigation();
            crate::window_top::navigation();
            v.document_epoch = v.document_epoch.wrapping_add(1);
            v.admission.document_changed();
            v.document = None;
            v.loaded = false;
            v.pin = false;
            v.pin_handoff_pending = false;
            v.pin_handoff_sent = false;
        }
    }
    paint(window);
    watch_response(window);
}

pub fn is_current_document(window: &WebviewWindow, epoch: u64) -> bool {
    current(&mut device(), window.label()).is_some_and(|v| v.document_epoch == epoch)
}

pub fn document_epoch(window: &WebviewWindow) -> Option<serde_json::Value> {
    current(&mut device(), window.label())
        .map(|v| json!({"epoch":v.document_epoch,"recovering":v.page.covered()}))
}

pub fn page(window: &WebviewWindow, epoch: u64, document: String, action: DashboardAction) {
    let mut d = device();
    let unavailable = d.availability.is_unavailable();
    let Some(v) = current(&mut d, window.label()) else {
        return;
    };
    if v.document_epoch != epoch {
        return;
    }
    match action {
        DashboardAction::Cold { local } => v.page.cold_document(local),
        DashboardAction::Policy { pin, seconds } => {
            v.document = Some(document);
            v.pin = pin;
            if !pin || !unavailable {
                v.pin_handoff_pending = false;
                v.pin_handoff_sent = false;
            }
            v.admission.set_interval(seconds);
            d.policy_seconds = Some(seconds);
        }
        // A page lock closes a tile whatever the document said before: the
        // epoch already rules out a departed page, and closing is the safe side.
        DashboardAction::LockEngaged => {
            drop(d);
            crate::web_tile::lock_event();
            return;
        }
        _ if v.document.as_ref() != Some(&document) => return,
        DashboardAction::Lock => {
            crate::web_tile::lock_event();
            v.admission.lock();
            v.failed = false;
            v.pin_handoff_pending = false;
            v.pin_handoff_sent = false;
            d.opened_settings_from_journal = false;
        }
        DashboardAction::PinReady if unavailable && v.pin => {
            v.pin_handoff_pending = false;
            v.pin_handoff_sent = false;
        }
        DashboardAction::PinReady => return,
        DashboardAction::OpenSettings => {
            d.opened_settings_from_journal = true;
            drop(d);
            let app = window.app_handle().clone();
            std::thread::spawn(move || {
                if let Err(error) = crate::windows::open_dashboard_settings(&app) {
                    device().opened_settings_from_journal = false;
                    tracing::warn!(
                        target: "window",
                        label = "journal",
                        %error,
                        "dashboard lock settings open failed"
                    );
                }
            });
            return;
        }
    }
    drop(d);
    paint(window);
    maybe_prompt(window);
}

pub fn screen_locked(app: &tauri::AppHandle) {
    crate::web_tile::lock_event();
    let (label, update) = {
        let mut d = device();
        d.epoch = d.epoch.wrapping_add(1);
        d.opened_settings_from_journal = false;
        let Some(v) = &mut d.view else { return };
        v.admission.lock();
        v.failed = false;
        v.pin_handoff_pending = false;
        v.pin_handoff_sent = false;
        (v.label.clone(), v.page.screen_locked())
    };
    if let Some(w) = app.get_webview_window(&label) {
        paint(&w);
        watch_response(&w);
        if let Some(update) = update {
            send(&w, update);
        } else {
            let _ = w.eval("window.solDashboardLock?.deviceScreenLocked()");
        }
    }
}

/// The Hello side of the lock for a tile open, probing first when Hello's
/// availability isn't known yet. Protected follows the journal view's rule.
pub async fn tile_hello(app: &tauri::AppHandle) -> tile_host::plan::Hello {
    if device().availability == Availability::Busy {
        probe(app).await;
    }
    let d = device();
    tile_host::plan::Hello {
        protected: d.enabled && !d.availability.is_unavailable(),
        journal_admitted: d.view.as_ref().is_some_and(|v| v.admission.unlocked()),
    }
}

/// An open tile's limits under the lock: from the last policy a journal
/// document sent this run, else the page's own default of 60 s.
pub fn tile_limits() -> tile_host::plan::Limits {
    tile_host::plan::Limits::from_policy(device().policy_seconds)
}

/// Whether Hello guards the dashboard now (the tile window's blur cover).
pub fn tile_protected() -> bool {
    let d = device();
    d.enabled && !d.availability.is_unavailable()
}

/// The Hello prompt's reason line, shared with the journal view.
pub fn hello_reason() -> String {
    copy("reason")
}

fn send(window: &WebviewWindow, state: serde_json::Value) {
    if window
        .eval(format!("window.__solstoneContinuity?.({state})"))
        .is_err()
    {
        let _ = window.destroy();
    }
}

/// Only the authenticated top document gets here. The navigation epoch is
/// independent of the two sequence numbers inside the document.
pub fn continuity(
    window: &WebviewWindow,
    epoch: u64,
    document: &str,
    message: &serde_json::Value,
) -> Option<serde_json::Value> {
    use journal_window::continuity::Action;
    let mut d = device();
    let v = current(&mut d, window.label())?;
    if epoch != v.document_epoch {
        return None;
    }
    match v.page.message(document, message)? {
        Action::Ready | Action::Blocked => v.page.retry(),
        Action::Settled { .. } => {
            drop(d);
            paint(window);
            maybe_prompt(window);
            Some(json!({}))
        }
        Action::Refused => {
            drop(d);
            let state = window.state::<crate::app::AppState>();
            let guard = state.journal_bridge.lock().ok()?;
            let bridge = guard.as_ref()?;
            let grant = bridge.issue_url_for_path("/_solstone/authorized").ok()?;
            Some(json!({"grant":grant}))
        }
    }
}

/// Called on the window thread. An older journal never sends ready. Its
/// window closes normally, as does a window without native audio control.
pub fn keep(window: &WebviewWindow) -> bool {
    let Some(controller) = take_controller(window) else {
        return false;
    };
    let state = {
        let mut d = device();
        let Some(v) = current(&mut d, window.label()) else {
            return false;
        };
        if !v.can_keep {
            return false;
        }
        let Some(state) = v.page.hide() else {
            return false;
        };
        v.admission.lock();
        v.failed = false;
        state
    };
    if !hello::mute(&controller, true) {
        return false;
    }
    send(window, state);
    paint_on_main_thread(window);
    // A hidden window has no place to keep.
    crate::window_top::remember(window);
    // Replace the last compositor picture *before* Windows hides and caches it.
    if !hello::flush_cover() || window.hide().is_err() {
        return false;
    }
    crate::window_top::put_away();
    crate::tiles::set_journal_open(window.app_handle(), window.label(), false);
    true
}

pub fn retire(window: &WebviewWindow) {
    let state = current(&mut device(), window.label()).and_then(|v| v.page.retire());
    if let Some(state) = state {
        send(window, state);
    }
}

/// No timeout is evidence of a lock decision. It only enables recovery.
fn watch_response(window: &WebviewWindow) {
    let Some(showing) = current(&mut device(), window.label()).and_then(|v| v.page.deadline())
    else {
        return;
    };
    let window = window.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(6)).await;
        let retry = current(&mut device(), window.label()).is_some_and(|v| v.page.silent(showing));
        if retry {
            paint(&window);
        }
    });
}

pub fn reshow(window: &WebviewWindow, targeted: bool) -> tauri::Result<()> {
    if current(&mut device(), window.label()).is_some_and(|v| !v.page.retired()) {
        // Under the cover, and before the page hears that it shows again.
        crate::window_top::before_show(window);
    }
    let (state, reload) = {
        let mut d = device();
        let Some(v) = current(&mut d, window.label()) else {
            return Err(tauri::Error::InvalidWebviewUrl("retired journal"));
        };
        if v.page.retired() {
            return Err(tauri::Error::InvalidWebviewUrl("retired journal"));
        }
        // Opening a hidden, dead page is an explicit owner action.
        (v.page.show(), std::mem::take(&mut v.reload_on_show))
    };
    if let Some(state) = state {
        crate::tiles::set_journal_open(window.app_handle(), window.label(), true);
        watch_response(window);
        // A fragment target can keep this document. It needs the showing
        // too. A replacement gets its own epoch and ignores the old session.
        if !reload {
            send(window, state);
        } else if !targeted {
            window.reload()?;
        }
    }
    retry_picture(window);
    window.unminimize()?;
    window.show()?;
    window.set_focus()
}

fn watch_connection(window: &WebviewWindow) {
    use pl_transport_win::journal_bridge::Connection;
    let state = window.state::<crate::app::AppState>();
    let Some(mut rx) = state
        .journal_bridge
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|b| b.connection()))
    else {
        return;
    };
    let app = window.app_handle().clone();
    let label = window.label().to_owned();
    if let Some(controller) = take_controller(window) {
        let app = app.clone();
        let label = label.clone();
        let registered = hello::on_renderer_loss(&controller, move || {
            let Some(w) = app.get_webview_window(&label) else {
                return;
            };
            crate::window_top::navigation();
            {
                let mut d = device();
                let Some(v) = current(&mut d, &label) else {
                    return;
                };
                if v.page.hidden() {
                    v.reload_on_show = true;
                    return;
                }
                if !v.page.recover_renderer() {
                    v.document_epoch = v.document_epoch.wrapping_add(1);
                    drop(d);
                    paint(&w);
                    return;
                }
            }
            if w.reload().is_err() {
                let _ = w.destroy();
            }
        });
        if let Some(v) = current(&mut device(), window.label()) {
            v.can_keep = registered;
        }
    }
    tauri::async_runtime::spawn(async move {
        let mut last = Connection::Unknown;
        loop {
            let next = *rx.borrow_and_update();
            let Some(w) = app.get_webview_window(&label) else {
                break;
            };
            if next == Connection::Refused {
                let showing = current(&mut device(), &label).is_some_and(|v| !v.page.hidden());
                retire(&w);
                // Destroying takes a turn or two, and Settings may start first.
                let _ = w.hide();
                let _ = w.destroy();
                if showing {
                    // The journal refuses this PC. Settings says so, in place
                    // of a window that closes without a word.
                    let _ = crate::windows::open_settings(&app);
                }
                break;
            }
            if last != next {
                // A transient carrier loss must not make the journal cover an
                // admitted PIN page. An owner wake bypasses this grace period.
                if next == Connection::Unavailable {
                    match tokio::time::timeout(std::time::Duration::from_secs(15), rx.changed())
                        .await
                    {
                        Ok(Ok(())) => continue,
                        Ok(Err(_)) => break,
                        Err(_) => {}
                    }
                }
                last = next;
                let update = current(&mut device(), &label).and_then(|v| match next {
                    Connection::Available => v.page.connection(true),
                    Connection::Unavailable => v.page.connection(false),
                    _ => None,
                });
                if let Some(state) = update {
                    send(&w, state);
                }
            }
            let delay = if next == Connection::Unavailable {
                5
            } else {
                30
            };
            match tokio::time::timeout(std::time::Duration::from_secs(delay), rx.changed()).await {
                Ok(Ok(())) => continue,
                Ok(Err(_)) => break,
                Err(_) => {}
            }
            if next == Connection::Unavailable {
                // The bridge dials on demand. An unavailable hint suppresses
                // policy reads, so let the page ask again even without a stream.
                let retry = current(&mut device(), &label).and_then(|v| v.page.retry());
                if let Some(state) = retry {
                    send(&w, state);
                }
            }
            if hello::low_memory() {
                let _ = w.clone().run_on_main_thread(move || {
                    if current(&mut device(), w.label()).is_some_and(|v| v.page.hidden()) {
                        retire(&w);
                        let _ = w.destroy();
                    }
                });
            }
        }
    });
}
