// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Settings-only Tauri IPC commands for notification history, alert preference,
//! and local pending device notices. Every handler validates `require_settings`
//! and offloads blocking disk/COM work onto `spawn_blocking`.

use tauri::{Emitter, Manager};

use super::{
    apply_door_device_view, binding, current_door_state, data_dir, history_click, retry_probe,
    storage, tap, DoorState, DoorView, HistoryClick, Hub,
};

#[tauri::command]
pub async fn notices_door(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
) -> Result<DoorView, String> {
    crate::logs::require_settings(&window)?;
    let setting = crate::notify::refresh_os_alerts().await;
    let os = crate::notify::os_alerts_as_str(setting).to_owned();
    let mut door = app
        .try_state::<Hub>()
        .and_then(|hub| {
            hub.door.lock().ok().map(|mut snap| {
                snap.view.os = os.clone();
                snap.view.clone()
            })
        })
        .unwrap_or_default();
    door.os = os;
    Ok(door)
}

#[tauri::command]
pub async fn notices_open_os_settings(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
) -> Result<(), String> {
    crate::logs::require_settings(&window)?;
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url("ms-settings:notifications", None::<&str>)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn notices_alerts_set(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    on: bool,
) -> Result<(), String> {
    crate::logs::require_settings(&window)?;
    let Some(bound) = binding(&app) else {
        return Err("not paired".to_owned());
    };
    let dir = data_dir(&app);
    let bound_c = bound.clone();
    tauri::async_runtime::spawn_blocking(move || storage::set_alerts_allowed(&dir, &bound_c, on))
        .await
        .map_err(|_| "could not store the switch".to_owned())?
        .map_err(|_| "could not store the switch".to_owned())?;
    if binding(&app).as_deref() == Some(bound.as_str()) {
        if let Some(hub) = app.try_state::<Hub>() {
            if let Ok(mut snap) = hub.door.lock() {
                snap.alerts_on = on;
                snap.view.alerts_on = on && snap.probed != DoorState::Unpaired;
            }
            hub.wake.notify_one();
        }
        let _ = app.emit_to("settings", "notices://changed", ());
    }
    Ok(())
}

#[tauri::command]
pub async fn notices_history_open(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
) -> Result<(), String> {
    crate::logs::require_settings(&window)?;
    let (probed, effective) = current_door_state(&app);
    match history_click(effective) {
        HistoryClick::Retry => {
            retry_probe(&app);
            return Ok(());
        }
        HistoryClick::None => return Ok(()),
        HistoryClick::Open => {}
    }
    if tap::presentation_covered(&app) {
        if let Some(bound) = binding(&app) {
            let dir = data_dir(&app);
            let _ =
                tauri::async_runtime::spawn_blocking(move || storage::hold_history(&dir, &bound))
                    .await;
        }
        crate::windows::surface_existing_journal(&app);
        return Ok(());
    }
    // Remote `423` lock without local cover cannot be flipped to Ready locally,
    // but clicking "Open notification history" must still open the journal window
    // so the owner can unlock it, while waking the subscriber to re-probe.
    if probed == DoorState::Locked {
        retry_probe(&app);
    }
    if let Some(bound) = binding(&app) {
        tap::open_history(&app, &bound).await;
    }
    Ok(())
}

#[tauri::command]
pub async fn notices_device_mark_read(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    id: String,
) -> Result<(), String> {
    crate::logs::require_settings(&window)?;
    let Some(bound) = binding(&app) else {
        return Ok(());
    };
    let app_c = app.clone();
    let updated = tauri::async_runtime::spawn_blocking(move || {
        let hub = app_c.try_state::<Hub>()?;
        let mut runtime = hub.device.lock().ok()?;
        runtime
            .mark_read(&bound, &id)
            .then(|| runtime.projection(&bound))
    })
    .await
    .ok()
    .flatten();
    if let Some((pending, older)) = updated {
        apply_door_device_view(&app, pending, older);
    }
    Ok(())
}

#[tauri::command]
pub async fn notices_device_retry(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
) -> Result<(), String> {
    crate::logs::require_settings(&window)?;
    let Some(bound) = binding(&app) else {
        return Ok(());
    };
    let app_c = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let hub = app_c.try_state::<Hub>()?;
        let mut runtime = hub.device.lock().ok()?;
        let should_wake = runtime.clear_retry_hold(&bound);
        let view = runtime.projection(&bound);
        Some((should_wake, view))
    })
    .await
    .ok()
    .flatten();
    if let Some((should_wake, (pending, older))) = result {
        apply_door_device_view(&app, pending, older);
        if should_wake {
            if let Some(hub) = app.try_state::<Hub>() {
                hub.wake.notify_one();
            }
        }
    }
    Ok(())
}
