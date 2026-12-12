// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use observer_model::PairingPhase;
use pl_transport_win::{sources_catalog::SourcesCatalogReply, ObserverClient};
use serde_json::{json, Value};
use solstone_import_archive::{
    discovery::{self, Discovery, Effect},
    photos::{
        transport::{self, Error},
        Controller, OwnedGrant, Peer,
    },
};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock},
    time::Duration,
};
use tauri::{AppHandle, Manager, WebviewWindow};

struct Session {
    app: AppHandle,
    client: Arc<ObserverClient>,
    slot: pl_transport_win::ClientSlot,
    binding: String,
    mark: Value,
}
impl Session {
    fn valid(&self) -> bool {
        let state = self.app.state::<crate::app::AppState>();
        let current = state.sync.lock().is_ok_and(|s| {
            s.pairing.phase == PairingPhase::Paired
                && s.pairing.binding == self.binding
                && s.pairing.mark.is_some()
        });
        current
            && !self.slot.is_retired()
            && Arc::ptr_eq(&self.client, &self.slot.load())
            && self.client.gate_open()
            && self.client.refusal_stop().is_none()
            && self.client.source_advert() != Some(pl_transport_win::client::SourceAdvert::Revoked)
    }
    async fn get(app: &AppHandle) -> Option<Arc<Self>> {
        let slot = app
            .state::<crate::app::AppState>()
            .credential_access
            .lock()
            .await
            .as_ref()?
            .client_slot();
        let client = slot.load();
        let p = app
            .state::<crate::app::AppState>()
            .sync
            .lock()
            .ok()?
            .pairing
            .clone();
        if p.binding.is_empty() || p.binding != client.journal_identity().client_cert_sha256 {
            return None;
        }
        let spec = p.mark?;
        let mark = json!({"words":spec.words.join(" · "),"chips":[{"hex":spec.icon1.color.hex,"rotated":spec.icon1.rot!=0},{"hex":spec.icon2.color.hex,"rotated":spec.icon2.rot!=0}]});
        let value = Arc::new(Self {
            app: app.clone(),
            client,
            slot,
            binding: p.binding,
            mark,
        });
        value.valid().then_some(value)
    }
}
impl Peer for Session {
    fn current(&self) -> bool {
        self.valid()
    }
    fn capability(&self) -> Result<Value, Error> {
        if !self.valid() {
            return Err(Error::Unavailable);
        }
        match tauri::async_runtime::block_on(self.client.sources_catalog()) {
            SourcesCatalogReply::Ok(c) if self.valid() => {
                c.takeout_photos.map(|v| *v).ok_or(Error::Unsupported)
            }
            _ => Err(Error::Unavailable),
        }
    }
    fn post(&self, body: &Value) -> Result<Value, Error> {
        if !self.valid() {
            return Err(Error::Unavailable);
        }
        let (status, bytes) = tauri::async_runtime::block_on(self.client.takeout_photos_post(body))
            .map_err(|_| Error::Unavailable)?;
        if !self.valid() {
            return Err(Error::Unavailable);
        }
        transport::response(status, &bytes)
    }
    fn changed(&self) {}
}

struct Photos {
    session: Arc<Session>,
    controller: Option<Arc<Controller>>,
    availability: &'static str,
}
static PHOTOS: Mutex<Option<Photos>> = Mutex::new(None);
static ENGINE: OnceLock<Discovery> = OnceLock::new();
fn private() -> PathBuf {
    platform_win::local_data_root().join("local-import")
}
fn engine() -> &'static Discovery {
    ENGINE.get_or_init(|| {
        Discovery::new(
            &private(),
            std::env::home_dir().unwrap_or_default(),
            platform_win::screenshots::downloads_folder(),
        )
        .with_photos_slot()
    })
}
fn active() -> bool {
    platform_win::is_session_eligible()
}
fn retire(binding: &str) {
    let mut slot = PHOTOS.lock().unwrap();
    if !slot.as_ref().is_some_and(|p| p.session.binding == binding) {
        return;
    }
    let old = slot.take();
    if let Some(old) = old {
        tauri::async_runtime::spawn_blocking(move || {
            if let Some(c) = &old.controller {
                let _ = c.clear();
            }
        });
    }
}
pub fn start(app: AppHandle) {
    if std::fs::create_dir_all(private()).is_err() {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let mut last = String::new();
        let mut timer = tokio::time::interval(Duration::from_secs(60));
        timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            let periodic = tokio::select! {_=timer.tick()=>true,_=tokio::time::sleep(Duration::from_secs(5))=>false};
            let pairing = app
                .state::<crate::app::AppState>()
                .sync
                .lock()
                .ok()
                .map(|s| s.pairing.clone())
                .unwrap_or_default();
            if pairing.phase != PairingPhase::Paired || pairing.mark.is_none() {
                if !last.is_empty() {
                    engine().update("", "", None, true);
                    retire(&last);
                    last.clear()
                }
                continue;
            }
            if last != pairing.binding || periodic {
                if let Some(s) = Session::get(&app).await {
                    if last != s.binding {
                        if !last.is_empty() {
                            retire(&last);
                        }
                        last = s.binding.clone()
                    }
                    engine().update(
                        &last,
                        s.mark["words"].as_str().unwrap_or_default(),
                        None,
                        !active(),
                    );
                    if engine().subscribed() && active() {
                        run(&app, "tick", "").await;
                    }
                }
            }
        }
    });
}
pub fn power(app: &AppHandle, resume: bool) {
    if !resume {
        engine().suspend();
    } else if engine().subscribed() {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            run(&app, "wake", "").await;
        });
    }
}
fn record_authority(s: &Session) {
    // A weak reference disambiguates allocation reuse without retaining a retired client.
    static PREVIOUS: Mutex<(std::sync::Weak<ObserverClient>, u64)> =
        Mutex::new((std::sync::Weak::new(), 0));
    {
        let mut last = PREVIOUS.lock().unwrap();
        if !last.0.ptr_eq(&Arc::downgrade(&s.client)) {
            last.0 = Arc::downgrade(&s.client);
            last.1 = last.1.wrapping_add(1);
        }
        engine().authority(&s.binding, (last.1, 0));
    }
}
async fn refresh(app: &AppHandle, mandatory: bool) -> Option<Arc<Session>> {
    let s = Session::get(app).await?;
    if !active() {
        return None;
    }
    let response = s.client.sources_catalog().await;
    // Refusal closes the source gate before returning to us. Check identity
    // independently so only the installed peer can retire its own state.
    let state = app.state::<crate::app::AppState>();
    let access = state.credential_access.lock().await;
    let slot = access.as_ref()?.client_slot();
    if slot.is_retired() || !Arc::ptr_eq(&slot.load(), &s.client) {
        return None;
    }
    let catalog = match response {
        SourcesCatalogReply::Ok(c) => Some(
            json!({"version":c.version,"takeout_photos":c.takeout_photos,"import_discovery":c.import_discovery}),
        ),
        SourcesCatalogReply::Offline => None,
        SourcesCatalogReply::Unsupported => Some(Value::Null),
        SourcesCatalogReply::Refused => {
            engine().suspend();
            retire(&s.binding);
            return None;
        }
    };
    if !active() || !s.valid() {
        return None;
    }
    let availability = match catalog.as_ref() {
        None => "journal_offline",
        Some(v) if discovery::dashboard_photos(&v["takeout_photos"]) => "ready",
        Some(_) => "journal_unsupported",
    };
    let mut photos = PHOTOS.lock().unwrap();
    if photos
        .as_ref()
        .is_some_and(|p| !Arc::ptr_eq(&s.client, &p.session.client))
    {
        let old = photos.take().unwrap();
        let clear = old.session.binding != s.binding;
        tauri::async_runtime::spawn_blocking(move || {
            if clear {
                if let Some(c) = &old.controller {
                    let _ = c.clear();
                }
            }
            drop(old);
        });
    }
    let dir = private().join(&s.binding);
    let slot = photos.get_or_insert_with(|| Photos {
        controller: None,
        session: s.clone(),
        availability,
    });
    slot.availability = availability;
    if availability == "ready" {
        use std::os::windows::fs::MetadataExt;
        let local = |p: &std::path::Path| {
            std::fs::symlink_metadata(p)
                .is_ok_and(|m| m.is_dir() && m.file_attributes() & 0x400 == 0)
        };
        if !local(&private()) || std::fs::create_dir_all(&dir).is_err() || !local(&dir) {
            slot.availability = "service_unavailable";
            if let Some(c) = slot.controller.take() {
                tauri::async_runtime::spawn_blocking(move || drop(c));
            }
        } else if slot.controller.is_none() {
            slot.controller = Some(Arc::new(Controller::new(&dir, s.clone())));
        }
    }
    if slot.controller.as_ref().is_some_and(|c| !c.storage_ready()) {
        slot.availability = "service_unavailable";
        if let Some(c) = slot.controller.take() {
            tauri::async_runtime::spawn_blocking(move || drop(c));
        }
    }
    engine().update_local(
        &s.binding,
        s.mark["words"].as_str()?,
        catalog.as_ref(),
        false,
        slot.availability == "ready" && slot.controller.is_some(),
    );
    record_authority(&s);
    if mandatory && catalog.is_none() {
        let _ = engine().action(&s.binding, "offline", "");
        return None;
    }
    Some(s)
}
fn controller(local: bool) -> Option<Arc<Controller>> {
    PHOTOS
        .lock()
        .unwrap()
        .as_ref()
        .filter(|p| (local || p.availability == "ready") && p.session.valid() && active())
        .and_then(|p| p.controller.clone())
}
async fn run(app: &AppHandle, op: &str, id: &str) {
    if op == "tick" && !engine().due() {
        return;
    }
    let mandatory = matches!(op, "choose" | "confirm" | "prepare_photos");
    let session = if mandatory
        || matches!(
            op,
            "enter" | "check_now" | "retry" | "check_folder" | "check_downloads" | "wake" | "tick"
        ) {
        refresh(app, mandatory).await
    } else {
        Session::get(app).await
    };
    let Some(s) = session.filter(|_| active()) else {
        return;
    };
    record_authority(&s);
    let (binding, op, id) = (s.binding.clone(), op.to_owned(), id.to_owned());
    let Ok(Ok(effect)) =
        tauri::async_runtime::spawn_blocking(move || engine().action(&binding, &op, &id)).await
    else {
        return;
    };
    if !s.valid() || !active() {
        if let Effect::Import(c) = effect {
            let _ = engine().finish(&c, false);
        }
        return;
    }
    match effect {
        Effect::None => {}
        Effect::Reveal(path) => {
            let _ = tauri::async_runtime::spawn_blocking(move || {
                platform_win::file_picker::reveal_in_explorer(&path)
            })
            .await;
        }
        Effect::Import(choice) => {
            let choice = Arc::new(choice);
            let copy = choice.clone();
            let guard: pl_transport_win::import_store::DiscoveryPublish =
                Box::new(move |from, to| {
                    if !s.valid() || !active() {
                        return Err(std::io::Error::other("changed"));
                    }
                    let state = s.app.state::<crate::app::AppState>();
                    let access = state
                        .credential_access
                        .try_lock()
                        .map_err(|_| std::io::Error::other("changed"))?;
                    let slot = access
                        .as_ref()
                        .ok_or_else(|| std::io::Error::other("changed"))?
                        .client_slot();
                    slot.publish_current(&s.client, || {
                        engine().publish(&copy, || std::fs::rename(from, to))
                    })
                });
            let accepted = if let Ok(file) = choice.file.try_clone() {
                crate::import::discovered(app, choice.path.clone(), (file, choice.length, guard))
                    .await
            } else {
                false
            };
            let _ = engine().finish(&choice, accepted);
        }
        Effect::Photos(files) => {
            if let Some(c) = controller(false).filter(|_| s.valid()) {
                let grants = files
                    .into_iter()
                    .map(|f| OwnedGrant {
                        file: f.file,
                        length: f.length,
                        relative_name: f.path.file_name().unwrap().to_string_lossy().into_owned(),
                    })
                    .collect();
                let _ =
                    tauri::async_runtime::spawn_blocking(move || c.prepare(grants, "discovery"))
                        .await;
            }
        }
    }
}
fn view(app: &AppHandle) -> Value {
    let binding = app
        .state::<crate::app::AppState>()
        .sync
        .lock()
        .ok()
        .filter(|s| s.pairing.phase == PairingPhase::Paired && s.pairing.mark.is_some())
        .map(|s| s.pairing.binding.clone());
    let Some(binding) = binding.filter(|_| active()) else {
        return json!({"unseen":0,"capability_issue":"offline","locked":true});
    };
    let mut result = engine().state_for(&binding);
    if let Some(folders) = crate::folders::status() {
        for k in ["one_time", "repeat_check"] {
            if let Some(location) = result[k]["location"].as_str() {
                let overlap = folders["folders"].as_array().is_some_and(|v| {
                    v.iter()
                        .filter_map(|f| f["path"].as_str())
                        .any(|p| std::path::Path::new(location).starts_with(p))
                });
                result[k]["overlaps_folders"] = json!(overlap)
            }
        }
    }
    result
}
async fn checked_view(app: &AppHandle) -> Value {
    let Some(s) = Session::get(app).await else {
        engine().suspend();
        return json!({"unseen":0,"capability_issue":"offline","locked":true});
    };
    record_authority(&s);
    let result = view(app);
    if s.valid() && active() {
        result
    } else {
        json!({"unseen":0,"capability_issue":"offline","locked":true})
    }
}
#[tauri::command]
pub async fn import_discovery_state(
    window: WebviewWindow,
    app: AppHandle,
) -> Result<Value, String> {
    crate::logs::require_settings(&window)?;
    Ok(checked_view(&app).await)
}
#[tauri::command]
pub async fn import_discovery_action(
    window: WebviewWindow,
    app: AppHandle,
    action: String,
    id: Option<String>,
) -> Result<Value, String> {
    crate::logs::require_settings(&window)?;
    if !active() || matches!(action.as_str(), "tick" | "wake") {
        return Ok(checked_view(&app).await);
    }
    let id = if action == "check_folder" {
        let Some(path) = crate::folders::pick_folder(window).await? else {
            return Ok(checked_view(&app).await);
        };
        path
    } else {
        id.unwrap_or_default()
    };
    if action == "stop" {
        let Some(session) = Session::get(&app).await else {
            return Ok(checked_view(&app).await);
        };
        record_authority(&session);
        let binding = session.binding.clone();
        let stopped = matches!(
            tauri::async_runtime::spawn_blocking(move || engine().action(&binding, "stop", &id))
                .await,
            Ok(Ok(Effect::None))
        );
        let mut result = checked_view(&app).await;
        if stopped
            && active()
            && session.valid()
            && result.get("repeat_check") == Some(&Value::Null)
        {
            result["stopped"] = json!(true);
        }
        return Ok(result);
    }
    run(&app, &action, &id).await;
    Ok(checked_view(&app).await)
}
// Pair replacement and both warm and cold journal opens serialize on this lock.
async fn locked_review(
    lock: &tokio::sync::Mutex<()>,
    live: impl FnOnce() -> Option<String>,
) -> Option<(tokio::sync::MutexGuard<'_, ()>, String)> {
    let guard = lock.lock().await;
    Some((guard, live()?))
}
fn photo_view() -> Value {
    let guard = PHOTOS.lock().unwrap();
    if let Some(p) = guard.as_ref().filter(|p| active() && p.session.valid()) {
        return json!({"service_available":p.availability!="service_unavailable","availability":p.availability,"destination_mark":p.session.mark,"phase":p.controller.as_ref().map_or_else(||json!({"kind":"idle"}),|c|c.state())});
    }
    json!({"service_available":false,"availability":"service_unavailable","destination_mark":null,"phase":{"kind":"idle"}})
}
#[tauri::command]
pub async fn takeout_photos_state(window: WebviewWindow) -> Result<Value, String> {
    crate::logs::require_settings(&window)?;
    Ok(photo_view())
}
#[tauri::command]
pub async fn takeout_photos_action(
    window: WebviewWindow,
    app: AppHandle,
    action: String,
    id: Option<String>,
) -> Result<Value, String> {
    crate::logs::require_settings(&window)?;
    if !active() {
        return Ok(photo_view());
    }
    if matches!(action.as_str(), "confirm_import" | "select_range") {
        return Ok(photo_view());
    }
    let id = id.unwrap_or_default();
    if action == "start_from_discovery" {
        run(&app, "prepare_photos", &id).await;
        return Ok(photo_view());
    }
    if action == "open_review" {
        use crate::windows::{self, OpenIntent, OpenJournalError};
        let Some(session) = refresh(&app, true).await else {
            return Ok(photo_view());
        };
        let Some(c) = controller(false) else {
            return Ok(photo_view());
        };
        let state = app.state::<crate::app::AppState>();
        let live = || {
            if !session.valid() || !controller(false).is_some_and(|p| Arc::ptr_eq(&p, &c)) {
                return None;
            }
            discovery::photos_review_path(&c.state(), &id)
        };
        let Some((guard, path)) = locked_review(&state.journal_open_lock, live).await else {
            return Ok(photo_view());
        };
        let app_ref = &app;
        let state_ref = &*state;
        windows::open_journal_locked(
            &guard,
            state_ref,
            app_ref,
            OpenIntent::PhotosReview(&path),
            Some(&session.binding),
            || windows::probe_paired_social_status(state_ref),
            |title, url| async move {
                if live().is_none() {
                    return Err(OpenJournalError::ConnectionChanged);
                }
                windows::launch_webview_journal_window(app_ref, state_ref, title, url).await
            },
        )
        .await
        .map_err(|e| e.token().to_string())?;
        return Ok(photo_view());
    }
    if matches!(
        action.as_str(),
        "start_scan" | "retry_run" | "rescan_to_resume"
    ) && refresh(&app, true).await.is_none()
    {
        return Ok(photo_view());
    }
    let local = matches!(
        action.as_str(),
        "cancel_run" | "dismiss_run" | "remove_input_item"
    );
    let Some(c) = controller(local) else {
        return Ok(photo_view());
    };
    if action == "pick_folder" {
        if let Some(folder) = crate::folders::pick_folder(window).await? {
            let path = PathBuf::from(folder);
            let _ = tauri::async_runtime::spawn_blocking(move || {
                if std::env::home_dir().is_some_and(|h| !h.starts_with(&path)) {
                    let Ok(grant) = discovery::DirectoryGrant::open(&path) else {
                        return;
                    };
                    let _ = c.prepare_directory(grant, "manual");
                }
            })
            .await;
        }
    } else if matches!(
        action.as_str(),
        "pick_archives" | "pick_export" | "add_more_parts" | "relocate_export"
    ) {
        let owner = window.hwnd().map_err(|_| "import_window_unavailable")?.0 as isize;
        let _ = tauri::async_runtime::spawn_blocking(move || {
            let Ok(Some(paths)) = platform_win::file_picker::choose_files(owner, None, true) else {
                return;
            };
            if paths.len() > 128 {
                return;
            }
            let mut grants = vec![];
            for path in paths {
                let Ok(file) = discovery::open_archive(&path) else {
                    return;
                };
                let Ok(m) = file.metadata() else { return };
                grants.push(OwnedGrant {
                    file,
                    length: m.len(),
                    relative_name: path.file_name().unwrap().to_string_lossy().into_owned(),
                })
            }
            if action == "add_more_parts" {
                let _ = c.add(grants);
            } else {
                let _ = c.prepare(grants, "manual");
            }
        })
        .await;
    } else {
        let _ = tauri::async_runtime::spawn_blocking(move || c.action(&action, &id)).await;
    }
    Ok(photo_view())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, time::SystemTime};

    #[tokio::test]
    async fn queued_review_cannot_focus_or_launch_after_replacement_or_cancel() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let lock = tokio::sync::Mutex::new(());
        let id = "a".repeat(64);
        for replaced in [false, true] {
            let paired = AtomicBool::new(true);
            let ready = AtomicBool::new(true);
            let current = || {
                if !paired.load(Ordering::Acquire) {
                    return None;
                }
                let kind = if ready.load(Ordering::Acquire) {
                    "ready_to_review"
                } else {
                    "idle"
                };
                discovery::photos_review_path(&json!({"kind":kind, "review_id":id}), &id)
            };
            let (held, _) = locked_review(&lock, current).await.unwrap();
            let (result, ()) = tokio::join!(biased;
                locked_review(&lock, current),
                async {
                    if replaced {paired.store(false,Ordering::Release)} else {ready.store(false,Ordering::Release)}
                    drop(held);
                },
            );
            assert!(result.is_none());
        }
    }

    #[test]
    fn discovery_skips_offline_files_and_unc_locations() {
        let temp = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
        let root = temp.path().join("local");
        fs::create_dir(&root).unwrap();
        let path = root.join("offline.enex");
        fs::write(&path, b"synthetic").unwrap();
        fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(30))
            .unwrap();
        let d = Discovery::new(temp.path(), temp.path().to_owned(), Some(root));
        let cat = json!({"version":1,"import_discovery":{"version":1,"formats":["enex"]}});
        d.update("a", "first", Some(&cat), false);
        for (flag, count) in [("+O", 0), ("-O", 1)] {
            assert!(std::process::Command::new("attrib.exe")
                .arg(flag)
                .arg(&path)
                .status()
                .unwrap()
                .success());
            d.action("a", "check_downloads", "").unwrap();
            let state = d.state_for("a");
            let check = &state["one_time"];
            assert_eq!(check["rows"].as_array().unwrap().len(), count);
            if count == 0 {
                assert_eq!(check["reasons"], json!(["cloud"]));
            }
        }
        d.action("a", "check_folder", r"\\example.invalid\share\Downloads")
            .unwrap();
        let state = d.state_for("a");
        assert_eq!(state["one_time"]["reasons"], json!(["cloud"]));
        assert_eq!(state["one_time"]["rows"], json!([]));
    }

    #[test]
    fn secondary_drive_is_unsupported_without_falling_back_to_downloads() {
        let temp = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
        let downloads = temp.path().join("Downloads");
        fs::create_dir(&downloads).unwrap();
        let d = Discovery::new(temp.path(), temp.path().to_owned(), Some(downloads));
        let cat = json!({"version":1,"import_discovery":{"version":1,"formats":["enex"]}});
        d.update("a", "first", Some(&cat), false);
        // The native test host has a local ReFS volume at R:. No probe of it is needed.
        let folder = if std::env::var("SystemDrive")
            .unwrap()
            .eq_ignore_ascii_case("R:")
        {
            r"S:\solstone-discovery-fixture"
        } else {
            r"R:\solstone-discovery-fixture"
        };
        d.action("a", "check_folder", folder).unwrap();
        let state = d.state_for("a");
        let check = &state["one_time"];
        assert_eq!(check["phase"], "unavailable");
        assert_eq!(check["reasons"], json!(["cloud"]));
        assert_eq!(check["rows"], json!([]));
        assert_eq!(check["can_repeat"], false);
        assert!(state["repeat_check"].is_null());
    }

    #[test]
    fn discovery_native_repeat_loss_and_late_cancellation() {
        // AppData is hidden. Exercise a local checkout instead of weakening the ancestor policy.
        let temp = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
        let home = temp.path();
        let root = home.join("chosen");
        fs::create_dir(&root).unwrap();
        let path = root.join("old.enex");
        fs::write(&path, b"source").unwrap();
        fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(30))
            .unwrap();
        let d = Discovery::new(home, home.to_owned(), Some(root.clone()));
        let cat = json!({"version":1,"import_discovery":{"version":1,"formats":["enex"]}});
        d.update("a", "first", Some(&cat), false);
        d.authority("a", (1, 0));
        let act = |op, key: &Value| d.action("a", op, key["id"].as_str().unwrap_or("")).unwrap();
        act("check_downloads", &Value::Null);
        act("enable_repeat", &d.state_for("a")["one_time"]);
        let row = d.state_for("a")["repeat_check"]["rows"][0].clone();
        assert_eq!(row["name"], "old.enex");
        act("choose", &row);
        let before = d.state_for("a");
        d.authority("a", (3, 0));
        assert!(d
            .action(
                "a",
                "confirm",
                before["confirmation"]["id"].as_str().unwrap()
            )
            .is_err());
        act("check_now", &Value::Null);
        act("choose", &d.state_for("a")["repeat_check"]["rows"][0]);
        let Effect::Import(choice) = act("confirm", &d.state_for("a")["confirmation"]) else {
            panic!()
        };
        act("stop", &d.state_for("a")["repeat_check"]);
        assert!(d.publish(&choice, || panic!("late publication")).is_err());
        drop(choice);
        act("check_downloads", &Value::Null);
        act("enable_repeat", &d.state_for("a")["one_time"]);
        fs::rename(&root, home.join("moved")).unwrap();
        act("check_now", &Value::Null);
        let state = d.state_for("a");
        assert_eq!(state["repeat_check"]["phase"], "paused");
        assert_eq!(state["repeat_check"]["rows"], json!([]));
        assert_eq!(state["unseen"], 0);
    }
}
