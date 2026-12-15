// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Desktop notifications: the identity they show under, and posting one.
//!
//! Which state changes earn a notification is decided by
//! [`TransitionNotifier`](observer_model::TransitionNotifier).
//!
//! Identity resolution (Velopack locator, icon PNG write, HKCU registration)
//! runs at most once per process via `spawn_blocking` and is cached for all
//! later callers. WinRT alert-setting queries also run on `spawn_blocking`
//! while keeping an atomic cached snapshot for non-blocking UI reads.

use std::sync::atomic::{AtomicU8, Ordering};

use observer_model::Notice;
use platform_win::toast::OsAlerts;
use tokio::sync::OnceCell;

const DISPLAY_NAME: &str = "solstone";
/// The image the notification header shows beside the name. Windows reads it
/// from a file, so it is written under the data root.
const ICON: &[u8] = include_bytes!("../icons/icon.png");
const ICON_FILE_NAME: &str = "notification-icon.png";

const OS_ALERTS_UNKNOWN: u8 = 0;
const OS_ALERTS_ALLOWED: u8 = 1;
const OS_ALERTS_DENIED: u8 = 2;

static IDENTITY_ASYNC: OnceCell<Option<String>> = OnceCell::const_new();
static CACHED_OS_ALERTS: AtomicU8 = AtomicU8::new(OS_ALERTS_UNKNOWN);

fn icon_path() -> std::path::PathBuf {
    platform_win::local_data_root().join(ICON_FILE_NAME)
}

/// Write the icon file unless it already holds these bytes.
fn ensure_icon(path: &std::path::Path) -> std::io::Result<()> {
    if std::fs::read(path).is_ok_and(|bytes| bytes == ICON) {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, ICON)
}

/// Resolve and register the app's AUMID once. Blocking; call via `spawn_blocking`.
fn resolve_identity_blocking() -> Option<String> {
    use velopack::locator::{auto_locate_app_manifest, LocationContext};

    let exe = std::env::current_exe().ok()?;
    let locator =
        auto_locate_app_manifest(LocationContext::FromSpecifiedAppExecutable(exe)).ok()?;
    let aumid = locator.get_app_user_model_id();
    let icon = icon_path();
    // Without the file Windows shows its generic glyph; the toast still works.
    if let Err(error) = ensure_icon(&icon) {
        tracing::warn!(target: "notify", error = %error, "notification icon write failed");
    }
    match platform_win::toast::ensure_identity(&aumid, DISPLAY_NAME, &icon) {
        Ok(_) => Some(aumid),
        Err(error) => {
            tracing::warn!(
                target: "notify",
                error = %error,
                "notification identity registration failed"
            );
            None
        }
    }
}

/// Resolve (at most once per process, off the Tokio/UI threads) and return the
/// cached AUMID. `None` for a build that was not installed.
pub(crate) async fn identity_async() -> Option<String> {
    IDENTITY_ASYNC
        .get_or_init(|| async {
            tauri::async_runtime::spawn_blocking(resolve_identity_blocking)
                .await
                .ok()
                .flatten()
        })
        .await
        .clone()
}

/// Remove this copy's registration and the icon file; the uninstall hook
/// calls it.
pub(crate) fn remove_identity(exe: &std::path::Path) {
    use velopack::locator::{auto_locate_app_manifest, LocationContext};

    if let Ok(locator) = auto_locate_app_manifest(LocationContext::FromSpecifiedAppExecutable(
        exe.to_path_buf(),
    )) {
        let _ = platform_win::toast::remove_identity(&locator.get_app_user_model_id());
    }
    let _ = std::fs::remove_file(icon_path());
}

fn encode_os_alerts(alerts: OsAlerts) -> u8 {
    match alerts {
        OsAlerts::Allowed => OS_ALERTS_ALLOWED,
        OsAlerts::Denied => OS_ALERTS_DENIED,
        OsAlerts::Unknown => OS_ALERTS_UNKNOWN,
    }
}

fn decode_os_alerts(raw: u8) -> OsAlerts {
    match raw {
        OS_ALERTS_ALLOWED => OsAlerts::Allowed,
        OS_ALERTS_DENIED => OsAlerts::Denied,
        _ => OsAlerts::Unknown,
    }
}

pub(crate) fn os_alerts_as_str(alerts: OsAlerts) -> &'static str {
    match alerts {
        OsAlerts::Allowed => "allowed",
        OsAlerts::Denied => "denied",
        OsAlerts::Unknown => "unknown",
    }
}

/// Query Windows' live notification setting on a blocking worker and refresh
/// the atomic snapshot read by synchronous UI-thread helpers.
pub(crate) async fn refresh_os_alerts() -> OsAlerts {
    let Some(aumid) = identity_async().await else {
        CACHED_OS_ALERTS.store(OS_ALERTS_UNKNOWN, Ordering::Relaxed);
        return OsAlerts::Unknown;
    };
    let setting =
        tauri::async_runtime::spawn_blocking(move || platform_win::toast::os_alerts(&aumid))
            .await
            .unwrap_or(OsAlerts::Unknown);
    CACHED_OS_ALERTS.store(encode_os_alerts(setting), Ordering::Relaxed);
    setting
}

/// Last observed OS notification setting token (`allowed` | `denied` | `unknown`).
/// Pure atomic read; safe on UI and Tokio worker threads.
pub(crate) fn cached_os_alerts_token() -> &'static str {
    os_alerts_as_str(decode_os_alerts(CACHED_OS_ALERTS.load(Ordering::Relaxed)))
}

/// Installed, and Windows has not turned toasts off for this app.
/// Refreshes the setting off-thread; a failed setting query stays allowed.
pub(crate) async fn presentation_allowed_async() -> bool {
    let Some(_) = identity_async().await else {
        return false;
    };
    !matches!(refresh_os_alerts().await, OsAlerts::Denied)
}

/// Post `notice` without blocking the caller.
pub(crate) fn post(aumid: &str, notice: Notice) {
    let aumid = aumid.to_string();
    std::thread::spawn(move || {
        match platform_win::toast::show(&aumid, &notice.title(), &notice.body()) {
            Ok(()) => tracing::info!(target: "notify", notice = ?notice, "notification shown"),
            Err(error) => tracing::warn!(
                target: "notify",
                notice = ?notice,
                error = %error,
                "notification failed"
            ),
        }
    });
}
