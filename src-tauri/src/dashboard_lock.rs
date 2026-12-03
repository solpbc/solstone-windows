// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::Instant;

use journal_window::dashboard_lock::Admission;
use journal_window::import_host::DashboardAction;
use observer_model::i18n::message;
use platform_win::dashboard_hello::{self as hello, Availability};
use serde_json::json;
use tauri::{Manager, WebviewWindow};
use tauri_plugin_opener::OpenerExt;

struct View {
    label: String,
    admission: Admission,
    document: Option<String>,
    document_epoch: u64,
    pin: bool,
    pin_fallback: bool,
    failed: bool,
    loaded: bool,
}
struct Device {
    enabled: bool,
    availability: Availability,
    epoch: u64,
    changing: bool,
    view: Option<View>,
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
        view: None,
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
fn open_options(app: &tauri::AppHandle) -> Result<(), String> {
    app.opener()
        .open_url("ms-settings:signinoptions", None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn dashboard_hello_options(window: WebviewWindow) -> Result<(), String> {
    crate::logs::require_settings(&window)?;
    open_options(window.app_handle())
}

fn status(d: &Device) -> serde_json::Value {
    json!({"enabled": d.enabled, "availability": match d.availability {
        Availability::Available => "available",
        Availability::NotEnrolled => "setup",
        Availability::Busy => "busy",
        Availability::Unsupported => "unsupported",
    }})
}

#[tauri::command]
pub async fn dashboard_hello_status(window: WebviewWindow) -> Result<serde_json::Value, String> {
    crate::logs::require_settings(&window)?;
    probe(window.app_handle()).await;
    Ok(status(&device()))
}

async fn probe(app: &tauri::AppHandle) {
    let available = tauri::async_runtime::spawn_blocking(hello::availability)
        .await
        .unwrap_or(Availability::Busy);
    let changed = {
        let mut d = device();
        let changed = d.availability != available;
        d.availability = available;
        if changed {
            if let Some(v) = &mut d.view {
                if available != Availability::Busy {
                    v.admission.lock();
                }
                v.pin_fallback = false;
            }
        }
        changed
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
    let verified =
        tauri::async_runtime::spawn_blocking(move || hello::verify(owner, &copy("reason")))
            .await
            .unwrap_or(false);
    let same_window = window.hwnd().is_ok_and(|hwnd| hwnd.0 as isize == owner);
    let changed = {
        let mut d = device();
        d.changing = false;
        if !verified || d.epoch != epoch || !platform_win::is_session_eligible() || !same_window {
            return Ok(false);
        }
        let path = preference();
        if enabled {
            std::fs::create_dir_all(path.parent().expect("preference parent"))
                .and_then(|()| std::fs::write(path, []))
        } else {
            std::fs::remove_file(path)
        }
        .map_err(|e| e.to_string())?;
        d.enabled = enabled;
        d.epoch = d.epoch.wrapping_add(1);
        if let Some(v) = &mut d.view {
            v.admission.lock();
            v.pin_fallback = false;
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

/// Re-read state on the window thread. No queued UI operation carries a
/// positive verification snapshot across a later lock or a navigation.
fn paint(window: &WebviewWindow) {
    let owner = match window.hwnd() {
        Ok(hwnd) => hwnd.0 as isize,
        Err(_) => return,
    };
    let window_copy = window.clone();
    let painted = window.with_webview(move |webview| {
        let window = window_copy;
        let (protected, covered, document, state, title, button) = {
            let d = device();
            let Some(v) = d.view.as_ref().filter(|v| v.label == window.label()) else { return };
            let supported = d.availability == Availability::Available;
            let unavailable = matches!(d.availability, Availability::NotEnrolled | Availability::Unsupported);
            let covered = d.enabled && !v.pin_fallback && v.admission.covered();
            let button = if unavailable && v.pin { "pin" } else if unavailable { "options" } else { "toggle" };
            let title = if unavailable { "setup" } else if v.failed { "retry" } else { "locked" };
            (d.enabled, covered, v.document.clone(),
                json!({"version":1,"supported":supported,"enabled":supported && d.enabled,
                "unlocked":supported && d.enabled && v.admission.unlocked()}), title, button)
        };
        if !hello::protect_preview(owner, protected) && protected {
            let _ = window.close();
            return;
        }
        if !hello::show_cover(&webview.controller(), owner, covered, &copy(title), &copy(button)) {
            if protected { let _ = window.close(); }
            return;
        }
        if let Some(id) = document {
            let _ = window.eval(format!("if(window.__solstoneDashboardDocument==={})window.solDashboardLock?.deviceState({state})",json!(id)));
        }
    });
    if painted.is_err() && device().enabled {
        let _ = window.close();
    }
}

fn clicked(window: &WebviewWindow) {
    let Ok(owner) = window.hwnd().map(|hwnd| hwnd.0 as isize) else {
        return;
    };
    let ticket = {
        let mut d = device();
        let unavailable = matches!(
            d.availability,
            Availability::NotEnrolled | Availability::Unsupported
        );
        if !d.enabled || d.changing {
            return;
        }
        let Some(v) = current(&mut d, window.label()) else {
            return;
        };
        if unavailable {
            if let Some(doc) = v.document.as_ref().filter(|_| v.pin) {
                // The document revokes any prior PIN admission before acknowledging
                // that it can take over the visible lock.
                let doc = json!(doc);
                drop(d);
                let _ = window.eval(format!("window.__solstoneDashboardUsePin?.({doc})"));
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
            if !platform_win::window_focus::is_foreground_root(owner) {
                v.admission.focus(false, Instant::now());
            }
        }
        paint(&window);
        if !verified {
            probe(window.app_handle()).await;
        }
    });
}

pub fn install(window: &WebviewWindow) -> tauri::Result<()> {
    let owner = window.hwnd()?.0 as isize;
    let win = window.clone();
    hello::install_controls(
        owner,
        &copy("locked"),
        &copy("toggle"),
        move |action| match action {
            hello::WindowAction::Unlock => clicked(&win),
            hello::WindowAction::Activated(focused) => {
                if let Some(v) = current(&mut device(), win.label()) {
                    let was_admitted = v.admission.unlocked();
                    v.admission.focus(focused, Instant::now());
                    if was_admitted && !v.admission.unlocked() {
                        v.failed = false;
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
            admission: Admission::default(),
            document: None,
            document_epoch: 0,
            pin: false,
            pin_fallback: false,
            failed: false,
            loaded: false,
        });
    }
    // Construction here is on the UI STA. Require a successful synchronous
    // cover before any real content can navigate or the outer window can show.
    if device().enabled {
        let ready = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let installed = ready.clone();
        window.with_webview(move |webview| {
            let ok = hello::protect_preview(owner, true)
                && hello::show_cover(
                    &webview.controller(),
                    owner,
                    true,
                    &copy("locked"),
                    &copy("toggle"),
                );
            installed.store(ok, std::sync::atomic::Ordering::Release);
        })?;
        if !ready.load(std::sync::atomic::Ordering::Acquire) {
            return Err(tauri::Error::Io(std::io::Error::other(
                "journal cover unavailable",
            )));
        }
    }
    let w = window.clone();
    window.on_window_event(move |event| match event {
        tauri::WindowEvent::Destroyed => {
            let mut d = device();
            if current(&mut d, w.label()).is_some() {
                d.view = None;
            }
        }
        _ => {}
    });
    let app = window.app_handle().clone();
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
                    && v.loaded
                    && !v.failed
                    && !v.pin_fallback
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
    if let Some(v) = current(&mut device(), window.label()) {
        v.document_epoch = v.document_epoch.wrapping_add(1);
        v.admission.document_changed();
        v.document = None;
        v.loaded = false;
        v.pin = false;
        v.pin_fallback = false;
    }
    paint(window);
}

pub fn document_epoch(window: &WebviewWindow) -> Option<u64> {
    current(&mut device(), window.label()).map(|v| v.document_epoch)
}

pub fn page(window: &WebviewWindow, epoch: u64, document: String, action: DashboardAction) {
    let mut d = device();
    let unavailable = matches!(
        d.availability,
        Availability::NotEnrolled | Availability::Unsupported
    );
    let Some(v) = current(&mut d, window.label()) else {
        return;
    };
    if v.document_epoch != epoch {
        return;
    }
    match action {
        DashboardAction::Policy { pin, seconds } => {
            v.document = Some(document);
            v.pin = pin;
            v.pin_fallback &= pin && unavailable;
            v.admission.set_interval(seconds);
        }
        _ if v.document.as_ref() != Some(&document) => return,
        DashboardAction::Lock => {
            v.admission.lock();
            v.failed = false;
            v.pin_fallback = false;
        }
        DashboardAction::PinReady if unavailable && v.pin => {
            v.pin_fallback = true;
        }
        DashboardAction::PinReady => return,
        DashboardAction::OpenSettings => {
            drop(d);
            let _ = crate::windows::open_dashboard_settings(window.app_handle());
            return;
        }
    }
    drop(d);
    paint(window);
    maybe_prompt(window);
}

pub fn screen_locked(app: &tauri::AppHandle) {
    let label = {
        let mut d = device();
        d.epoch = d.epoch.wrapping_add(1);
        let Some(v) = &mut d.view else { return };
        v.admission.lock();
        v.failed = false;
        v.pin_fallback = false;
        v.label.clone()
    };
    if let Some(w) = app.get_webview_window(&label) {
        paint(&w);
        let _ = w.eval("window.solDashboardLock?.deviceScreenLocked()");
    }
}
