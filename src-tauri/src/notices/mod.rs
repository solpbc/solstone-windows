// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Journal notice history for one paired Windows app.
//!
//! Presentation and protocol rules live in `journal_notices` (backed by the
//! vendored `solstone-notice-presentation` crate). Submodules separate storage
//! atomicity, device-problem history, the feed subscriber, tap/focus handling,
//! and the Settings IPC surface.

mod device;
pub mod ipc;
mod storage;
mod subscriber;
mod tap;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use observer_model::{HealthDump, JournalLink, Notice, PairingPhase};
use tauri::{Emitter, Manager};
use tokio::sync::{watch, Notify};

use crate::app::AppState;

pub use tap::{
    accept, has_pending_for_binding, note_cover, on_document_finished,
    on_journal_page_finished_off_origin, on_journal_window_destroyed, on_journal_window_focused,
    publish_registered_window, release_held,
};

pub(crate) const HISTORY_PATH: &str = "/app/notifications/";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum DoorState {
    #[default]
    Unpaired,
    Offline,
    Older,
    ApiOnly,
    Ready,
    Locked,
}

impl DoorState {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Unpaired => "unpaired",
            Self::Offline => "offline",
            Self::Older => "older",
            Self::ApiOnly => "api_only",
            Self::Ready => "ready",
            Self::Locked => "locked",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HistoryClick {
    Open,
    Retry,
    None,
}

pub(crate) const fn history_click(state: DoorState) -> HistoryClick {
    match state {
        DoorState::Ready | DoorState::Locked => HistoryClick::Open,
        DoorState::Offline | DoorState::Older | DoorState::ApiOnly => HistoryClick::Retry,
        DoorState::Unpaired => HistoryClick::None,
    }
}

/// Combine the subscriber's last probed state with local Windows Hello / lock
/// cover without allowing local uncover to overwrite a remote `423` lock.
pub(crate) const fn effective_door_state(probed: DoorState, locally_covered: bool) -> DoorState {
    if locally_covered && matches!(probed, DoorState::Ready) {
        DoorState::Locked
    } else {
        probed
    }
}

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub(crate) struct Input {
    pub binding: String,
    pub online: bool,
    pub connection: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct PendingDeviceView {
    pub event_id: String,
    pub kind: String,
    pub at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recovered_at: Option<String>,
    pub read: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct DoorView {
    pub state: String,
    pub alerts_on: bool,
    /// `allowed`, `denied`, or `unknown`. A failed query is `unknown`, not denied.
    pub os: String,
    pub pending_device: Vec<PendingDeviceView>,
    pub device_older_journal: bool,
}

impl Default for DoorView {
    fn default() -> Self {
        Self {
            state: DoorState::Unpaired.as_str().to_owned(),
            alerts_on: false,
            os: "unknown".to_owned(),
            pending_device: Vec::new(),
            device_older_journal: false,
        }
    }
}

pub(crate) struct DoorSnapshot {
    pub probed: DoorState,
    pub locally_covered: bool,
    pub alerts_on: bool,
    pub pending_device: Vec<PendingDeviceView>,
    pub device_older_journal: bool,
    pub view: DoorView,
}

impl Default for DoorSnapshot {
    fn default() -> Self {
        Self {
            probed: DoorState::Unpaired,
            locally_covered: false,
            alerts_on: false,
            pending_device: Vec::new(),
            device_older_journal: false,
            view: DoorView::default(),
        }
    }
}

impl DoorSnapshot {
    fn recompute(&mut self, os: &str) -> bool {
        let effective = effective_door_state(self.probed, self.locally_covered);
        let unpaired = effective == DoorState::Unpaired;
        let next = DoorView {
            state: effective.as_str().to_owned(),
            alerts_on: !unpaired && self.alerts_on,
            os: os.to_owned(),
            pending_device: if unpaired {
                Vec::new()
            } else {
                self.pending_device.clone()
            },
            device_older_journal: !unpaired && self.device_older_journal,
        };
        let changed = self.view != next;
        self.view = next;
        changed
    }
}

pub(crate) struct Hub {
    pub state_path: PathBuf,
    pub input: watch::Sender<Input>,
    pub wake: Notify,
    pub door: Mutex<DoorSnapshot>,
    pub retry: AtomicBool,
    pub device: Mutex<device::DeviceRuntime>,
    pub active_os_ids: Mutex<Vec<String>>,
}

impl Hub {
    pub(crate) fn data_dir(&self) -> PathBuf {
        self.state_path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .unwrap_or_else(platform_win::local_data_root)
    }
}

pub(crate) fn data_dir(app: &tauri::AppHandle) -> PathBuf {
    app.try_state::<Hub>()
        .map(|hub| hub.data_dir())
        .unwrap_or_else(platform_win::local_data_root)
}

pub(crate) fn binding(app: &tauri::AppHandle) -> Option<String> {
    let state = app.state::<AppState>();
    let sync = state.sync.lock().ok()?;
    if sync.pairing.phase != PairingPhase::Paired || sync.pairing.binding.is_empty() {
        return None;
    }
    Some(sync.pairing.binding.clone())
}

pub(crate) fn current_door_state(app: &tauri::AppHandle) -> (DoorState, DoorState) {
    app.try_state::<Hub>()
        .and_then(|hub| {
            hub.door.lock().ok().map(|snap| {
                (
                    snap.probed,
                    effective_door_state(snap.probed, snap.locally_covered),
                )
            })
        })
        .unwrap_or((DoorState::Unpaired, DoorState::Unpaired))
}

/// Update `Hub`'s probed state without performing blocking FS or COM I/O.
pub(crate) fn publish_probed_door(
    app: &tauri::AppHandle,
    probed: DoorState,
    alerts_on: Option<bool>,
    device_view: Option<(Vec<PendingDeviceView>, bool)>,
) {
    let Some(hub) = app.try_state::<Hub>() else {
        return;
    };
    let os = crate::notify::cached_os_alerts_token();
    let changed = hub
        .door
        .lock()
        .map(|mut snap| {
            snap.probed = probed;
            if let Some(alerts) = alerts_on {
                snap.alerts_on = alerts;
            }
            if let Some((pending, older)) = device_view {
                snap.pending_device = pending;
                snap.device_older_journal = older;
            } else if probed == DoorState::Unpaired {
                snap.pending_device.clear();
                snap.device_older_journal = false;
            }
            snap.recompute(os)
        })
        .unwrap_or(false);
    if changed {
        let _ = app.emit_to("settings", "notices://changed", ());
    }
}

/// Update local cover state on the UI thread without blocking FS or COM I/O.
/// Returns the previous `locally_covered` value so callers can detect real
/// `covered -> uncovered` transitions.
pub(crate) fn set_locally_covered(app: &tauri::AppHandle, covered: bool) -> bool {
    let Some(hub) = app.try_state::<Hub>() else {
        return false;
    };
    let os = crate::notify::cached_os_alerts_token();
    let (was_covered, changed) = hub
        .door
        .lock()
        .map(|mut snap| {
            let prev = snap.locally_covered;
            snap.locally_covered = covered;
            (prev, snap.recompute(os))
        })
        .unwrap_or((false, false));
    if changed {
        let _ = app.emit_to("settings", "notices://changed", ());
    }
    was_covered
}

pub(crate) fn apply_door_device_view(
    app: &tauri::AppHandle,
    pending_device: Vec<PendingDeviceView>,
    device_older_journal: bool,
) {
    let Some(hub) = app.try_state::<Hub>() else {
        return;
    };
    let os = crate::notify::cached_os_alerts_token();
    let changed = hub
        .door
        .lock()
        .map(|mut snap| {
            snap.pending_device = pending_device;
            snap.device_older_journal = device_older_journal;
            snap.recompute(os)
        })
        .unwrap_or(false);
    if changed {
        let _ = app.emit_to("settings", "notices://changed", ());
    }
}

pub(crate) fn refresh_door_device_view(app: &tauri::AppHandle, binding: &str) {
    let Some(hub) = app.try_state::<Hub>() else {
        return;
    };
    let (pending_device, device_older_journal) = hub
        .device
        .lock()
        .map(|mut runtime| runtime.projection(binding))
        .unwrap_or_default();
    apply_door_device_view(app, pending_device, device_older_journal);
}

pub(crate) fn set_active_os_ids(app: &tauri::AppHandle, os_ids: Vec<String>) {
    if let Some(hub) = app.try_state::<Hub>() {
        if let Ok(mut guard) = hub.active_os_ids.lock() {
            *guard = os_ids;
        }
    }
}

pub(crate) fn take_active_os_ids(app: &tauri::AppHandle) -> Vec<String> {
    app.try_state::<Hub>()
        .and_then(|hub| {
            hub.active_os_ids
                .lock()
                .ok()
                .map(|mut g| std::mem::take(&mut *g))
        })
        .unwrap_or_default()
}

pub fn start(app: tauri::AppHandle) {
    let state_path = app.state::<AppState>().sync_config.state_path.clone();
    let (input, rx) = watch::channel(Input::default());
    app.manage(Hub {
        state_path: state_path.clone(),
        input,
        wake: Notify::new(),
        door: Mutex::new(DoorSnapshot::default()),
        retry: AtomicBool::new(false),
        device: Mutex::new(device::DeviceRuntime::new(state_path)),
        active_os_ids: Mutex::new(Vec::new()),
    });
    tauri::async_runtime::spawn(subscriber::run(app, rx));
}

pub fn record_device_notice(app: &tauri::AppHandle, binding: &str, notice: Notice) {
    let Some(hub) = app.try_state::<Hub>() else {
        return;
    };
    let mutated = hub
        .device
        .lock()
        .map(|mut runtime| {
            runtime.record_notice(
                binding,
                notice,
                device::current_epoch_secs(),
                pl_transport_win::device_notices::new_event_id,
            )
        })
        .unwrap_or(false);
    if mutated {
        refresh_door_device_view(app, binding);
        hub.wake.notify_one();
    }
}

/// Forward pairing and reachability changes to the subscriber without ever
/// locking `credential_access` on the `app.rs` health/tray loop.
pub fn observe(app: &tauri::AppHandle, dump: &HealthDump, network: bool) {
    let Some(hub) = app.try_state::<Hub>() else {
        return;
    };
    let pairing = &dump.sync.pairing;
    let paired = pairing.phase == PairingPhase::Paired && !pairing.binding.is_empty();
    let mut input = if paired {
        Input {
            binding: pairing.binding.clone(),
            online: network
                && !matches!(
                    dump.sync.journal_link,
                    Some(JournalLink::Offline | JournalLink::Connecting)
                ),
            connection: 0,
        }
    } else {
        Input::default()
    };
    let changed = hub.input.send_if_modified(|old| {
        input.connection = old.connection.wrapping_add(u64::from(
            input.online && (!old.online || old.binding != input.binding),
        ));
        if *old == input {
            false
        } else {
            *old = input.clone();
            true
        }
    });
    if changed {
        hub.wake.notify_one();
        if !input.binding.is_empty() {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                tap::resume_notice(&app).await;
            });
        }
    }
}

pub fn retry_probe(app: &tauri::AppHandle) {
    let Some(hub) = app.try_state::<Hub>() else {
        return;
    };
    hub.retry.store(true, Ordering::Relaxed);
    let bound = binding(app).unwrap_or_default();
    let cleared = hub
        .device
        .lock()
        .map(|mut runtime| runtime.clear_retry_hold(&bound))
        .unwrap_or(false);
    if cleared && !bound.is_empty() {
        refresh_door_device_view(app, &bound);
    }
    hub.wake.notify_one();
}

/// Clear in-memory and disk notice artifacts synchronously/awaited BEFORE a
/// pairing teardown or replacement completes, then retire the captured old
/// Action Center toast IDs in the background so slow WinRT COM calls neither
/// block pairing handshakes nor race with a newly confirmed pairing.
///
/// Never acquires `journal_open_lock`, `uploader_slot`, or `credential_access`.
pub async fn clear_for_unpair_await(app: &tauri::AppHandle) {
    clear_notice_artifacts(app, true).await;
}

pub(crate) async fn clear_notice_artifacts(app: &tauri::AppHandle, detach_os_removal: bool) {
    tap::clear_all();
    let mut os_ids = take_active_os_ids(app);
    if let Some(hub) = app.try_state::<Hub>() {
        if let Ok(mut runtime) = hub.device.lock() {
            runtime.ensure_binding("", None);
        }
    }
    let dir = data_dir(app);
    let disk_os_ids =
        tauri::async_runtime::spawn_blocking(move || storage::clear_all_for_unpair(&dir))
            .await
            .unwrap_or_default();
    os_ids.extend(disk_os_ids);
    if binding(app).is_none() {
        publish_probed_door(
            app,
            DoorState::Unpaired,
            Some(false),
            Some((Vec::new(), false)),
        );
    }
    if detach_os_removal {
        tauri::async_runtime::spawn(subscriber::remove_os_ids_async(os_ids));
    } else {
        subscriber::remove_os_ids_async(os_ids).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_lock_is_not_overwritten_by_local_uncover() {
        assert_eq!(
            effective_door_state(DoorState::Ready, true),
            DoorState::Locked
        );
        assert_eq!(
            effective_door_state(DoorState::Ready, false),
            DoorState::Ready
        );
        // Remote 423 stays Locked even when local Hello cover clears.
        assert_eq!(
            effective_door_state(DoorState::Locked, true),
            DoorState::Locked
        );
        assert_eq!(
            effective_door_state(DoorState::Locked, false),
            DoorState::Locked
        );
        assert_eq!(
            effective_door_state(DoorState::Older, true),
            DoorState::Older
        );
    }

    #[test]
    fn door_snapshot_hides_alerts_and_device_items_when_unpaired() {
        let mut snap = DoorSnapshot {
            probed: DoorState::Ready,
            locally_covered: false,
            alerts_on: true,
            pending_device: vec![PendingDeviceView {
                event_id: "0123456789abcdef0123456789abcdef".to_owned(),
                kind: "windows_offline".to_owned(),
                at: "2026-12-14T00:00:00Z".to_owned(),
                recovered_at: None,
                read: false,
            }],
            device_older_journal: true,
            view: DoorView::default(),
        };
        assert!(snap.recompute("allowed"));
        assert_eq!(snap.view.state, "ready");
        assert!(snap.view.alerts_on);
        assert_eq!(snap.view.pending_device.len(), 1);

        snap.probed = DoorState::Unpaired;
        assert!(snap.recompute("allowed"));
        assert_eq!(snap.view.state, "unpaired");
        assert!(!snap.view.alerts_on);
        assert!(snap.view.pending_device.is_empty());
        assert!(!snap.view.device_older_journal);
    }
}
