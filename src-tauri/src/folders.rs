// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The folder source, wired into the Windows app: paired protocol-v3 upload
//! path, journal facet/supported/estimate fetches, computer pause, overlap
//! discovery against Obsidian and screenshots, native Windows folder picker,
//! and IPC commands for the Settings window.
//!
//! All state, walks, sorting, and staging live in `folders-source`; Windows
//! metadata (`Zone.Identifier` ADS, WIC conversion, NTFS file IDs) lives in
//! `platform-win::folders`. Nothing here stores journal identity.

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use folders_source::{
    classify_photo_upload_response, decode_photo_route_response, outcome_for, parse_estimate,
    parse_facets, parse_optional_metadata_ack, parse_supported_list, photo_envelope_window,
    stage_with_parts, BackfillEstimate, BoxFuture, Capability, DeliveryOutcome, EstimateItem,
    FacetOption, FacetsAvailability, FolderActionRequest, FolderDeclaration, FolderDeliveryReply,
    FolderPlatform, FolderTransport, FoldersHandle, Journal, OverlapContext, OverlapProvider,
    Paused, PhotoRouteOutcome, PhotoUploadOutcome, SegmentDelivery, SupportedList, CAPABILITY,
    FOLDER_PHOTOS_CAPABILITY,
};
use observer_model::i18n::message;
use observer_model::{JournalLink, PairingPhase, PauseReason, ScreenshotsState};
use pl_transport_win::source_upload::{
    upload_collection_photo as transport_upload_collection_photo, upload_folder_segment,
    FolderReply, PhotoUploadReply,
};
use pl_transport_win::{ObserverClient, RouteError, TransportError};
use serde::Deserialize;
use solstone_folder_sync::photo_contract::{
    FolderPhotoConfigureRequest, FolderPhotoNonCopyResponse, FolderPhotoScanBatchRequest,
    FolderPhotoScanBatchResponse, FolderPhotoScanChangesRequest, FolderPhotoScanChangesResponse,
    FolderPhotoScanFinishRequest, FolderPhotoScanFinishResponse, FolderPhotoScanStartRequest,
    FolderPhotoScanStartResponse, FolderPhotoStatusRequest, FolderPhotoStatusResponse,
    FolderPhotoWantedResponse, MetaPhotoUpload, PhotoCollectionStatus, WantedNonCopyReport,
};
use tauri::Manager;

static HANDLE: OnceLock<FoldersHandle> = OnceLock::new();

type LoadClient = Arc<
    dyn Fn() -> Pin<Box<dyn Future<Output = Option<Arc<ObserverClient>>> + Send>> + Send + Sync,
>;
type Heard = Arc<dyn Fn() + Send + Sync>;
type StatusFlag = Arc<dyn Fn() -> bool + Send + Sync>;

/// The paired journal, over the app's framed mTLS upload path.
pub(crate) struct ClientJournal {
    load_client: LoadClient,
    platform: Arc<dyn FolderPlatform>,
    heard: Heard,
    paired_check: StatusFlag,
    offline_check: StatusFlag,
    asked: Mutex<Option<Arc<ObserverClient>>>,
    last_folder_photos: Mutex<Option<Capability>>,
}

impl ClientJournal {
    pub(crate) fn new(
        load_client: LoadClient,
        platform: Arc<dyn FolderPlatform>,
        heard: Heard,
        paired_check: StatusFlag,
        offline_check: StatusFlag,
    ) -> Self {
        Self {
            load_client,
            platform,
            heard,
            paired_check,
            offline_check,
            asked: Mutex::new(None),
            last_folder_photos: Mutex::new(None),
        }
    }

    async fn current_verified_client(&self) -> Option<Arc<ObserverClient>> {
        let client = (self.load_client)().await?;
        let matches = self
            .asked
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .as_ref()
            .is_some_and(|asked| Arc::ptr_eq(asked, &client));
        matches.then_some(client)
    }

    fn map_photo_route<T: serde::de::DeserializeOwned>(
        &self,
        res: Result<spl_core::http::HttpResponse, RouteError>,
    ) -> PhotoRouteOutcome<T> {
        match res {
            Ok(resp) => {
                (self.heard)();
                decode_photo_route_response(resp.status, &resp.body)
            }
            Err(RouteError::Transport(TransportError::Rejected { status: 403, .. })) => {
                (self.heard)();
                PhotoRouteOutcome::Forbidden
            }
            Err(RouteError::Transport(TransportError::Rejected { status, body })) => {
                (self.heard)();
                decode_photo_route_response(status, body.as_bytes())
            }
            Err(_) => PhotoRouteOutcome::Transient,
        }
    }
}

impl Journal for ClientJournal {
    type Upload = SegmentDelivery;
    type Reply = Option<DeliveryOutcome>;

    fn capability(&self) -> BoxFuture<'_, Capability> {
        Box::pin(async move {
            let Some(client) = (self.load_client)().await else {
                *self.asked.lock().unwrap_or_else(|p| p.into_inner()) = None;
                *self
                    .last_folder_photos
                    .lock()
                    .unwrap_or_else(|p| p.into_inner()) = None;
                return Capability::Unknown;
            };
            *self.asked.lock().unwrap_or_else(|p| p.into_inner()) = Some(Arc::clone(&client));
            let answer = client.system_capabilities().await;
            if matches!(answer, Ok(_) | Err(TransportError::Rejected { .. })) {
                (self.heard)();
            }
            match answer {
                Ok(listed) => {
                    let photos_cap = if solstone_folder_sync::photo_contract::journal_lists_folder_photos_capability(&listed) {
                        Capability::Supported
                    } else {
                        Capability::NotListed
                    };
                    *self
                        .last_folder_photos
                        .lock()
                        .unwrap_or_else(|p| p.into_inner()) = Some(photos_cap);
                    if listed.iter().any(|name| name == CAPABILITY) {
                        Capability::Supported
                    } else {
                        Capability::NotListed
                    }
                }
                Err(_) => {
                    *self
                        .last_folder_photos
                        .lock()
                        .unwrap_or_else(|p| p.into_inner()) = Some(Capability::Unknown);
                    Capability::Unknown
                }
            }
        })
    }

    fn pairing_unchanged(&self) -> BoxFuture<'_, bool> {
        Box::pin(async move {
            let asked = self.asked.lock().unwrap_or_else(|p| p.into_inner()).clone();
            match (asked, (self.load_client)().await) {
                (Some(asked), Some(current)) => Arc::ptr_eq(&asked, &current),
                (None, None) => true,
                _ => false,
            }
        })
    }

    fn deliver<'a>(
        &'a self,
        upload: &'a SegmentDelivery,
    ) -> BoxFuture<'a, Option<DeliveryOutcome>> {
        Box::pin(async move {
            let Some(client) = (self.load_client)().await else {
                return None;
            };
            if !self
                .asked
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .as_ref()
                .is_some_and(|asked| Arc::ptr_eq(asked, &client))
            {
                return None;
            }
            let delivery = upload.clone();
            let platform = Arc::clone(&self.platform);
            let staged =
                tokio::task::spawn_blocking(move || stage_with_parts(&delivery, &*platform)).await;
            let (folder_meta, parts, sent) = match staged {
                Ok(Ok(pair)) => pair,
                _ => return Some(DeliveryOutcome::Hold),
            };
            if !(self.load_client)()
                .await
                .is_some_and(|current| Arc::ptr_eq(&current, &client))
            {
                return Some(DeliveryOutcome::Hold);
            }
            let reply = upload_folder_segment(
                &client,
                &upload.window.day,
                &upload.window.segment,
                folder_meta,
                parts,
            )
            .await;
            delivery_for(reply, &self.heard, &sent)
        })
    }
}

impl FolderTransport for ClientJournal {
    fn is_paired(&self) -> bool {
        (self.paired_check)()
    }

    fn is_offline(&self) -> bool {
        (self.offline_check)()
    }

    fn fetch_facets(&self) -> BoxFuture<'_, (FacetsAvailability, Vec<FacetOption>)> {
        Box::pin(async move {
            if !self.is_paired() {
                return (FacetsAvailability::Unpaired, Vec::new());
            }
            let Some(client) = (self.load_client)().await else {
                return (FacetsAvailability::Unpaired, Vec::new());
            };
            match client.folder_facets().await {
                Ok(resp) if resp.status == 200 => {
                    (self.heard)();
                    match parse_facets(&resp.body) {
                        Some(list) => (FacetsAvailability::Ready, list),
                        None => (FacetsAvailability::Offline, Vec::new()),
                    }
                }
                Ok(_) => {
                    (self.heard)();
                    (FacetsAvailability::Offline, Vec::new())
                }
                Err(_) => (FacetsAvailability::Offline, Vec::new()),
            }
        })
    }

    fn fetch_supported(&self) -> BoxFuture<'_, Option<SupportedList>> {
        Box::pin(async move {
            let client = (self.load_client)().await?;
            match client.folder_supported().await {
                Ok(resp) if resp.status == 200 => {
                    (self.heard)();
                    parse_supported_list(&resp.body)
                }
                Ok(_) => {
                    (self.heard)();
                    None
                }
                Err(_) => None,
            }
        })
    }

    fn fetch_estimate(
        &self,
        folder_id: String,
        items: Vec<EstimateItem>,
    ) -> BoxFuture<'_, Option<BackfillEstimate>> {
        Box::pin(async move {
            let client = (self.load_client)().await?;
            let payload = serde_json::json!({
                "folder_id": folder_id,
                "items": items,
            });
            let body = serde_json::to_vec(&payload).ok()?;
            match client.folder_estimate(&body).await {
                Ok(resp) if resp.status == 200 => {
                    (self.heard)();
                    parse_estimate(&resp.body)
                }
                Ok(_) => {
                    (self.heard)();
                    None
                }
                Err(_) => None,
            }
        })
    }

    fn folder_photos_capability(&self) -> BoxFuture<'_, Capability> {
        Box::pin(async move {
            // Consume any one-shot capability observed by `capability()` on the
            // same client, then always re-query on subsequent TTL/invalidation
            // probes so live journal upgrades or flag flips are noticed.
            if self.current_verified_client().await.is_some() {
                if let Some(cached) = self
                    .last_folder_photos
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .take()
                {
                    if cached != Capability::Unknown {
                        return cached;
                    }
                }
            }
            let Some(client) = (self.load_client)().await else {
                *self.asked.lock().unwrap_or_else(|p| p.into_inner()) = None;
                *self
                    .last_folder_photos
                    .lock()
                    .unwrap_or_else(|p| p.into_inner()) = None;
                return Capability::Unknown;
            };
            *self.asked.lock().unwrap_or_else(|p| p.into_inner()) = Some(Arc::clone(&client));
            let answer = client.system_capabilities().await;
            if matches!(answer, Ok(_) | Err(TransportError::Rejected { .. })) {
                (self.heard)();
            }
            match answer {
                Ok(listed)
                    if solstone_folder_sync::photo_contract::journal_lists_folder_photos_capability(
                        &listed,
                    ) =>
                {
                    Capability::Supported
                }
                Ok(_) => Capability::NotListed,
                Err(_) => Capability::Unknown,
            }
        })
    }

    fn photo_scan_start(
        &self,
        req: FolderPhotoScanStartRequest,
    ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanStartResponse>> {
        Box::pin(async move {
            let Some(client) = self.current_verified_client().await else {
                return PhotoRouteOutcome::Transient;
            };
            let Ok(body) = serde_json::to_vec(&req) else {
                return PhotoRouteOutcome::Transient;
            };
            let res = client.folder_photos_scan_start(&body).await;
            if !(self.load_client)()
                .await
                .is_some_and(|cur| Arc::ptr_eq(&cur, &client))
            {
                return PhotoRouteOutcome::Transient;
            }
            self.map_photo_route(res)
        })
    }

    fn photo_scan_batch(
        &self,
        req: FolderPhotoScanBatchRequest,
    ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanBatchResponse>> {
        Box::pin(async move {
            let Some(client) = self.current_verified_client().await else {
                return PhotoRouteOutcome::Transient;
            };
            let Ok(body) = serde_json::to_vec(&req) else {
                return PhotoRouteOutcome::Transient;
            };
            let res = client.folder_photos_scan_batch(&body).await;
            if !(self.load_client)()
                .await
                .is_some_and(|cur| Arc::ptr_eq(&cur, &client))
            {
                return PhotoRouteOutcome::Transient;
            }
            self.map_photo_route(res)
        })
    }

    fn photo_scan_finish(
        &self,
        req: FolderPhotoScanFinishRequest,
    ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanFinishResponse>> {
        Box::pin(async move {
            let Some(client) = self.current_verified_client().await else {
                return PhotoRouteOutcome::Transient;
            };
            let Ok(body) = serde_json::to_vec(&req) else {
                return PhotoRouteOutcome::Transient;
            };
            let res = client.folder_photos_scan_finish(&body).await;
            if !(self.load_client)()
                .await
                .is_some_and(|cur| Arc::ptr_eq(&cur, &client))
            {
                return PhotoRouteOutcome::Transient;
            }
            self.map_photo_route(res)
        })
    }

    fn photo_scan_changes(
        &self,
        req: FolderPhotoScanChangesRequest,
    ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanChangesResponse>> {
        Box::pin(async move {
            let Some(client) = self.current_verified_client().await else {
                return PhotoRouteOutcome::Transient;
            };
            let Ok(body) = serde_json::to_vec(&req) else {
                return PhotoRouteOutcome::Transient;
            };
            let res = client.folder_photos_scan_changes(&body).await;
            if !(self.load_client)()
                .await
                .is_some_and(|cur| Arc::ptr_eq(&cur, &client))
            {
                return PhotoRouteOutcome::Transient;
            }
            self.map_photo_route(res)
        })
    }

    fn photo_status(
        &self,
        req: FolderPhotoStatusRequest,
    ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoStatusResponse>> {
        Box::pin(async move {
            let Some(client) = self.current_verified_client().await else {
                return PhotoRouteOutcome::Transient;
            };
            let Ok(body) = serde_json::to_vec(&req) else {
                return PhotoRouteOutcome::Transient;
            };
            let res = client.folder_photos_status(&body).await;
            if !(self.load_client)()
                .await
                .is_some_and(|cur| Arc::ptr_eq(&cur, &client))
            {
                return PhotoRouteOutcome::Transient;
            }
            self.map_photo_route(res)
        })
    }

    fn photo_configure(
        &self,
        req: FolderPhotoConfigureRequest,
    ) -> BoxFuture<'_, PhotoRouteOutcome<PhotoCollectionStatus>> {
        Box::pin(async move {
            let Some(client) = self.current_verified_client().await else {
                return PhotoRouteOutcome::Transient;
            };
            let Ok(body) = serde_json::to_vec(&req) else {
                return PhotoRouteOutcome::Transient;
            };
            let res = client.folder_photos_configure(&body).await;
            if !(self.load_client)()
                .await
                .is_some_and(|cur| Arc::ptr_eq(&cur, &client))
            {
                return PhotoRouteOutcome::Transient;
            }
            self.map_photo_route(res)
        })
    }

    fn photo_wanted(
        &self,
        folder_id: String,
        limit: usize,
    ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoWantedResponse>> {
        Box::pin(async move {
            let Some(client) = self.current_verified_client().await else {
                return PhotoRouteOutcome::Transient;
            };
            let res = client.folder_photos_wanted(&folder_id, limit).await;
            if !(self.load_client)()
                .await
                .is_some_and(|cur| Arc::ptr_eq(&cur, &client))
            {
                return PhotoRouteOutcome::Transient;
            }
            self.map_photo_route(res)
        })
    }

    fn photo_non_copy(
        &self,
        req: WantedNonCopyReport,
    ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoNonCopyResponse>> {
        Box::pin(async move {
            let Some(client) = self.current_verified_client().await else {
                return PhotoRouteOutcome::Transient;
            };
            let Ok(body) = serde_json::to_vec(&req) else {
                return PhotoRouteOutcome::Transient;
            };
            let res = client.folder_photos_non_copy(&body).await;
            if !(self.load_client)()
                .await
                .is_some_and(|cur| Arc::ptr_eq(&cur, &client))
            {
                return PhotoRouteOutcome::Transient;
            }
            self.map_photo_route(res)
        })
    }

    fn upload_collection_photo(
        &self,
        submitted_filename: String,
        bytes: Vec<u8>,
        meta_photo: MetaPhotoUpload,
        captured_at: Option<String>,
    ) -> BoxFuture<'_, PhotoUploadOutcome> {
        Box::pin(async move {
            let Some(client) = self.current_verified_client().await else {
                return PhotoUploadOutcome::StaleCapability;
            };
            let Ok(meta_value) = serde_json::to_value(&meta_photo) else {
                return PhotoUploadOutcome::Hold {
                    status_code: None,
                    reason_code: Some("meta_photo_serialize_failed".to_owned()),
                };
            };
            let (day, segment) =
                photo_envelope_window(captured_at.as_deref(), self.platform.now_ms());
            let content_type = photo_content_type(&submitted_filename);
            let reply = transport_upload_collection_photo(
                &client,
                &day,
                &segment,
                &submitted_filename,
                content_type,
                bytes,
                meta_value,
            )
            .await;
            if !(self.load_client)()
                .await
                .is_some_and(|cur| Arc::ptr_eq(&cur, &client))
            {
                return PhotoUploadOutcome::StaleCapability;
            }
            match reply {
                PhotoUploadReply::Answered { http_status, body } => {
                    (self.heard)();
                    classify_photo_upload_response(http_status, &body, &meta_photo)
                }
                PhotoUploadReply::Forbidden => {
                    (self.heard)();
                    PhotoUploadOutcome::Forbidden
                }
                PhotoUploadReply::Held | PhotoUploadReply::Unreachable => {
                    PhotoUploadOutcome::Hold {
                        status_code: None,
                        reason_code: None,
                    }
                }
            }
        })
    }
}

fn photo_content_type(filename: &str) -> &'static str {
    let ext = filename
        .rsplit('.')
        .next()
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        _ => "application/octet-stream",
    }
}

fn delivery_for(
    reply: FolderReply,
    heard: &Heard,
    sent: &folders_source::SentParts,
) -> Option<DeliveryOutcome> {
    match reply {
        FolderReply::Answered {
            http_status,
            status,
            reason_code,
            refused_files,
            metadata_ack,
        } => {
            heard();
            let _ = parse_optional_metadata_ack(metadata_ack.as_ref());
            let Some(refused_ids) = sent.refused_ids(&refused_files) else {
                return Some(DeliveryOutcome::Hold);
            };
            Some(outcome_for(&FolderDeliveryReply {
                http_status,
                status,
                reason_code,
                refused_ids,
                metadata_ack,
            }))
        }
        FolderReply::Held | FolderReply::Unreachable => Some(DeliveryOutcome::Hold),
    }
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

#[derive(Deserialize)]
struct ObsidianSourceFile {
    #[serde(default)]
    enabled: bool,
    #[serde(default)]
    vault_root: Option<String>,
    #[serde(default)]
    vault_name: Option<String>,
}

fn current_overlap_context() -> OverlapContext {
    let obsidian_file = platform_win::local_data_root()
        .join("obsidian")
        .join("source.json");
    let obsidian = std::fs::read(&obsidian_file)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<ObsidianSourceFile>(&bytes).ok())
        .filter(|src| src.enabled)
        .and_then(|src| {
            let root = src.vault_root.filter(|p| !p.is_empty())?;
            let path = PathBuf::from(&root);
            let name = src
                .vault_name
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| folders_source::classify::folder_name(&path));
            Some((path, name))
        });

    let screenshots = crate::screenshots::source_status().and_then(|st| {
        if matches!(st.state, ScreenshotsState::Off | ScreenshotsState::NotSetUp) {
            return None;
        }
        let folder = st.folder.filter(|p| !p.is_empty())?;
        let path = PathBuf::from(&folder);
        let name = st
            .folder_name
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| folders_source::classify::folder_name(&path));
        Some((path, name))
    });

    OverlapContext {
        obsidian,
        screenshots,
    }
}

/// Open the folder source and start its background worker off the setup path.
pub fn start(app: tauri::AppHandle, counters: Option<source_counters::SharedCounters>) {
    let client_app = app.clone();
    let load_client: LoadClient = Arc::new(move || {
        let app = client_app.clone();
        Box::pin(async move {
            let state = app.state::<crate::app::AppState>();
            pl_transport_win::access::load_current_client(&state.credential_access).await
        })
    });

    let heard_app = app.clone();
    let heard: Heard = Arc::new(move || {
        let state = heard_app.state::<crate::app::AppState>();
        if let Ok(mut sync) = state.sync.lock() {
            sync.upload.record_answer(now_millis());
        };
    });

    let paired_app = app.clone();
    let paired_check: StatusFlag = Arc::new(move || {
        let state = paired_app.state::<crate::app::AppState>();
        state
            .sync
            .lock()
            .map(|s| s.pairing.phase == PairingPhase::Paired)
            .unwrap_or(false)
    });

    let offline_app = app.clone();
    let offline_check: StatusFlag = Arc::new(move || {
        if !platform_win::network_available() {
            return true;
        }
        let state = offline_app.state::<crate::app::AppState>();
        state
            .sync
            .lock()
            .map(|s| {
                s.pairing.phase != PairingPhase::Paired
                    || matches!(s.journal_link, Some(JournalLink::Offline))
            })
            .unwrap_or(true)
    });

    // Only the owner's pause holds delivery; scanning continues without skipping.
    let paused_app = app.clone();
    let paused: Paused = Arc::new(move || {
        let state = paused_app.state::<crate::app::AppState>();
        state
            .health
            .lock()
            .map(|h| matches!(h.pause, Some(p) if p.reason == PauseReason::Operator))
            .unwrap_or(false)
    });

    let overlap_provider: OverlapProvider = Arc::new(current_overlap_context);
    let platform: Arc<dyn FolderPlatform> = Arc::new(platform_win::folders::WindowsFolders);
    let journal = Arc::new(ClientJournal::new(
        load_client,
        Arc::clone(&platform),
        heard,
        paired_check,
        offline_check,
    ));
    let state_dir = platform_win::local_data_root().join("folders");
    let (handle, work) = folders_source::start(
        state_dir,
        platform,
        journal,
        paused,
        overlap_provider,
        counters,
    );
    let _ = HANDLE.set(handle);
    platform_win::on_network_available(Arc::new(|| {
        crate::folders::wake();
    }));
    tauri::async_runtime::spawn(work);
}

fn handle() -> Option<&'static FoldersHandle> {
    HANDLE.get()
}

/// The app is quitting: save the owner's last choices first.
pub async fn shutdown() {
    if let Some(handle) = handle() {
        handle.shutdown().await;
    }
}

/// The owner confirmed a newly paired journal: restart setup on active/paused folders.
pub fn restart_setup() {
    if let Some(h) = handle() {
        h.restart_setup();
    }
}

/// Nudge the worker immediately (for example, when whole-computer pause toggles).
pub fn wake() {
    if let Some(h) = handle() {
        h.wake();
    }
}

/// Cooperatively stop any in-progress cloud download batch (for example, on
/// whole-computer pause or system suspend).
pub fn cancel_cloud_downloads() {
    if let Some(h) = handle() {
        h.cancel_cloud_downloads();
    }
}

/// Windows is about to sleep/suspend: stop any in-progress cloud download batch
/// and prevent new cloud downloads until resume.
pub fn on_system_suspending() {
    platform_win::folders::set_system_suspending(true);
    cancel_cloud_downloads();
}

/// Windows resumed from sleep/suspend: clear the suspend gate and wake the worker.
pub fn on_system_resumed() {
    platform_win::folders::set_system_suspending(false);
    wake();
}

/// Monotonic change receiver for the tray and shared-sources publisher.
pub fn state_changes() -> Option<tokio::sync::watch::Receiver<u64>> {
    handle().map(FoldersHandle::state_changes)
}

/// Per-folder declarations for `PUT /app/network/api/clients/self/sources`.
pub(crate) fn declared_folders() -> Vec<FolderDeclaration> {
    let Some(h) = handle() else {
        return Vec::new();
    };
    if h.document().journal_lists == Some(false) {
        return Vec::new();
    }
    h.declared_folders()
}

/// Whether any configured folder currently needs attention (missing or unreadable).
pub fn needs_attention() -> bool {
    handle().is_some_and(FoldersHandle::needs_attention)
}

/// Sealed closed-window folder events and eligible folder photos genuinely queued to sync.
pub fn sealed_waiting() -> u64 {
    handle().map_or(0, FoldersHandle::sealed_waiting)
}

/// Folder items are kept here that the waiting count leaves out.
pub fn holds_back() -> bool {
    handle().is_some_and(FoldersHandle::holds_back)
}

/// Any active folder holds a refused file or unreadable entry.
pub fn has_refused() -> bool {
    handle().is_some_and(FoldersHandle::has_refused)
}

/// Current folders status snapshot serialized for the Settings window.
pub fn status() -> Option<serde_json::Value> {
    let h = handle()?;
    serde_json::to_value(h.document()).ok()
}

/// Open the native Windows folder picker (`IFileOpenDialog`, `FOS_PICKFOLDERS`).
/// Returns `Ok(None)` when cancelled.
pub async fn pick_folder(window: tauri::WebviewWindow) -> Result<Option<String>, String> {
    crate::logs::require_settings(&window)?;
    let owner = window.hwnd().map_err(|_| "folders_window_unavailable")?.0 as isize;
    let chosen = tauri::async_runtime::spawn_blocking(move || {
        platform_win::folder_picker::choose_folder(
            owner,
            &message("windows.folders.pickertitle", &[]),
        )
    })
    .await
    .map_err(|_| "folders_dialog_failed")?
    .map_err(|_| "folders_dialog_failed")?;
    let Some(path) = chosen else {
        return Ok(None);
    };
    let Some(path) = path.to_str().map(str::to_owned) else {
        return Err("folders_unusable_path".into());
    };
    Ok(Some(path))
}

/// Validate a candidate path for readability, duplicates, and overlaps.
pub async fn check_path(path: String) -> Option<serde_json::Value> {
    let h = handle()?;
    serde_json::to_value(h.check_path(path).await).ok()
}

/// Execute one folder action and return the updated `FoldersDocument`.
pub async fn action(req: FolderActionRequest) -> Option<serde_json::Value> {
    let h = handle()?;
    serde_json::to_value(h.action(req).await).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::ffi::OsString;
    use std::path::Path;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex as StdMutex;

    use folders_source::{Engine, Span, ZoneIdentifier};
    use pl_transport_win::credential::{Credential, EndpointAddr};
    use rcgen::{CertificateParams, KeyPair, PKCS_ECDSA_P256_SHA256};
    use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
    use rustls::ServerConfig;
    use spl_core::frame::{Frame, FrameDecoder, FLAG_CLOSE, FLAG_DATA};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use tokio_rustls::TlsAcceptor;

    struct StubPlatform {
        ms: i64,
        home: PathBuf,
    }

    impl FolderPlatform for StubPlatform {
        fn now_ms(&self) -> i64 {
            self.ms
        }
        fn offset_s_at(&self, _epoch_secs: i64) -> i32 {
            -7 * 3600
        }
        fn home_dir(&self) -> PathBuf {
            self.home.clone()
        }
        fn file_ids_in_dir(&self, _dir: &Path) -> HashMap<OsString, String> {
            HashMap::new()
        }
        fn read_zone_identifier(&self, _root: &Path, _path: &Path) -> Option<ZoneIdentifier> {
            Some(ZoneIdentifier {
                zone_id: Some(3),
                origin_url: Some("https://example.org/file.md".into()),
                referrer_url: None,
            })
        }
    }

    fn self_signed() -> (CertificateDer<'static>, PrivateKeyDer<'static>) {
        let key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
        let params = CertificateParams::new(vec!["spl.local".to_string()]).unwrap();
        let cert = params.self_signed(&key).unwrap();
        (
            CertificateDer::from(cert.der().to_vec()),
            PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der())),
        )
    }

    fn credential(pin: Vec<u8>, port: u16) -> Credential {
        let key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
        let params = CertificateParams::new(vec!["observer.test".to_string()]).unwrap();
        let cert = params.self_signed(&key).unwrap();
        Credential {
            client_key_pem: key.serialize_pem(),
            client_cert_pem: cert.pem(),
            ca_chain_pem: vec![cert.pem()],
            ca_fp_prefix: pin,
            instance_id: "test-instance".into(),
            home_label: "Home".into(),
            endpoints: vec![EndpointAddr {
                host: "127.0.0.1".into(),
                port,
            }],
            relay_origin: None,
            device_token: None,
            device_token_expires_at: None,
        }
    }

    async fn start_journal(
        answers: Vec<(u16, String)>,
    ) -> (Arc<ObserverClient>, Arc<StdMutex<Vec<Vec<u8>>>>) {
        let (cert, key) = self_signed();
        let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let requests = Arc::new(StdMutex::new(Vec::new()));
        let seen = Arc::clone(&requests);
        let config = ServerConfig::builder_with_provider(Arc::new({
            #[allow(deprecated)]
            {
                rustls::crypto::ring::default_provider()
            }
        }))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![cert], key)
        .unwrap();
        let acceptor = TlsAcceptor::from(Arc::new(config));
        tokio::spawn(async move {
            for (status, body) in answers {
                let (tcp, _) = listener.accept().await.unwrap();
                let mut tls = acceptor.accept(tcp).await.unwrap();
                let mut decoder = FrameDecoder::new();
                let mut request = Vec::new();
                let mut stream_id = 1u32;
                let mut closed = false;
                let mut buf = [0u8; 8192];
                while !closed {
                    let n = tls.read(&mut buf).await.unwrap();
                    if n == 0 {
                        break;
                    }
                    decoder.feed(&buf[..n]);
                    for frame in decoder.drain().unwrap() {
                        stream_id = frame.stream_id;
                        if frame.flags & FLAG_DATA != 0 {
                            request.extend_from_slice(&frame.payload);
                        }
                        if frame.flags & FLAG_CLOSE != 0 {
                            closed = true;
                        }
                    }
                }
                seen.lock().unwrap().push(request);
                let reason = if status == 200 { "OK" } else { "Refused" };
                let response = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                );
                let frame = Frame::new(stream_id, FLAG_DATA | FLAG_CLOSE, response.into_bytes());
                tls.write_all(&frame.encode().unwrap()).await.unwrap();
                tls.flush().await.unwrap();
                let _ = tls.shutdown().await;
            }
        });
        let client = Arc::new(
            ObserverClient::new(
                credential(pin, port),
                Arc::new(std::sync::atomic::AtomicBool::new(true)),
            )
            .unwrap(),
        );
        (client, requests)
    }

    #[tokio::test]
    async fn folder_wire_routes_and_ingest_deliver_end_to_end() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("Downloads");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("note.md"), b"# Hello\nfrom windows\n").unwrap();

        let now_ms = std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            + 600_000;
        let platform: Arc<dyn FolderPlatform> = Arc::new(StubPlatform {
            ms: now_ms,
            home: dir.path().to_path_buf(),
        });

        let mut engine = Engine::open(dir.path().join("state"), Arc::clone(&platform));
        let id = engine.begin_setup(&folder, None).unwrap();
        engine.confirm_folder(&id, Span::All).unwrap();
        let delivery = engine.next_delivery(false).unwrap();

        let (client, requests) = start_journal(vec![
            (200, r#"{"capabilities":["folder"]}"#.into()),
            (200, r#"{"facets":[{"name":"work","title":"Work"}]}"#.into()),
            (
                200,
                r#"{"version":1,"ruleset_version":8,"kinds":{"notes":{"extensions":["md"]}}}"#
                    .into(),
            ),
            (200, r#"{"segments":1,"days":1,"thoughts":1}"#.into()),
            (
                200,
                r#"{"status":"ok","segment":"140500_300","file_descriptors":[]}"#.into(),
            ),
        ])
        .await;

        let heard_count = Arc::new(AtomicUsize::new(0));
        let heard_c = Arc::clone(&heard_count);
        let load: LoadClient = Arc::new(move || {
            let c = Arc::clone(&client);
            Box::pin(async move { Some(c) })
        });
        let journal = ClientJournal::new(
            load,
            platform,
            Arc::new(move || {
                heard_c.fetch_add(1, Ordering::SeqCst);
            }),
            Arc::new(|| true),
            Arc::new(|| false),
        );

        assert_eq!(journal.capability().await, Capability::Supported);
        let (avail, facets) = journal.fetch_facets().await;
        assert_eq!(avail, FacetsAvailability::Ready);
        assert_eq!(facets.len(), 1);
        assert!(journal.fetch_supported().await.is_some());
        let est = journal.fetch_estimate(id.clone(), vec![]).await.unwrap();
        assert_eq!(est.segments, 1);
        assert_eq!(
            journal.deliver(&delivery).await,
            Some(DeliveryOutcome::Delivered)
        );
        assert_eq!(heard_count.load(Ordering::SeqCst), 5);

        let seen = requests.lock().unwrap();
        let ingest_body = String::from_utf8_lossy(&seen[4]);
        assert!(ingest_body.contains(r#""source":"folder""#));
        assert!(ingest_body.contains(r#""zone_id":3"#));
        assert!(ingest_body.contains("c_01.md"));
        assert!(ingest_body.contains("folder_"));
    }

    #[tokio::test]
    async fn folder_photo_wire_routes_and_pixel_ingest_deliver_over_framed_mtls() {
        use solstone_folder_sync::photo_contract::{
            FolderInterpretation, FolderPhotoConfigureRequest, FolderPhotoScanBatchRequest,
            FolderPhotoScanChangesRequest, FolderPhotoScanFinishRequest,
            FolderPhotoScanStartRequest, FolderPhotoStatusRequest, MetaPhotoUpload,
            PhotoCollectionRef, PhotoDeliveryMode, RenditionKind, WantedNonCopyReport,
            WantedNonCopyStatus,
        };

        let dir = tempfile::tempdir().unwrap();
        let platform: Arc<dyn FolderPlatform> = Arc::new(StubPlatform {
            ms: 1_784_116_800_000,
            home: dir.path().to_path_buf(),
        });

        let status_json = serde_json::json!({
            "contract_version": 1,
            "collection": {"kind": "folder", "device_cid": "dev-win", "folder_id": "photos-1"},
            "display_name": "Photos",
            "state": "on",
            "substate": "idle",
            "interpretation": "mixed",
            "keep_originals": false,
            "counts": {
                "scanned_total": 1, "selected": 1, "received": 0, "pending_analysis": 0,
                "in_journal": 0, "waiting_on_device": 1, "available": 1, "left_out": 0,
                "undated": 0, "unavailable": 0, "selected_originals": 0, "moved_to_trash_by_owner": 0
            }
        });
        let (client, requests) = start_journal(vec![
            (200, r#"{"capabilities":["folder","folder_photos_v2"]}"#.into()),
            (
                200,
                serde_json::json!({
                    "ok": true,
                    "collection": {"kind": "folder", "device_cid": "dev-win", "folder_id": "photos-1"}
                })
                .to_string(),
            ),
            (200, r#"{"ok":true,"accepted":1}"#.into()),
            (
                200,
                serde_json::json!({"ok": true, "selection_revision": "sel-1", "status": status_json})
                    .to_string(),
            ),
            (200, status_json.to_string()),
            (
                200,
                serde_json::json!({"ok": true, "selection_revision": "sel-2", "status": status_json})
                    .to_string(),
            ),
            (
                200,
                serde_json::json!({"ok": true, "status": status_json}).to_string(),
            ),
            (
                200,
                serde_json::json!({
                    "collection": {"kind": "folder", "device_cid": "dev-win", "folder_id": "photos-1"},
                    "selection_revision": "sel-2",
                    "backpressured": false,
                    "paused": false,
                    "remaining": 1,
                    "wanted": [{
                        "candidate_id": "fp-1",
                        "wanted_revision": "wrev-1",
                        "selection_revision": "sel-2",
                        "delivery_mode": "preview_512",
                        "max_edge": 512,
                        "max_bytes": 2097152,
                        "captured_at": "2025-07-04T19:30:00-06:00",
                        "reason_kind": "keep",
                        "can_report_gone": true
                    }]
                })
                .to_string(),
            ),
            (
                200,
                r#"{"ok":true,"status":"cloud_waiting","candidate_id":"fp-1","wanted_revision":"wrev-1"}"#.into(),
            ),
            (
                200,
                serde_json::json!({
                    "status": "ok",
                    "segment": "193000_1",
                    "pixel_receipt_ack": {
                        "ack_kind": "pixel_receipt",
                        "collection": {"kind": "folder", "device_cid": "dev-win", "folder_id": "photos-1"},
                        "candidate_id": "fp-1",
                        "wanted_revision": "wrev-1",
                        "rendition": {"rendition_kind": "preview"},
                        "client_class": "delivered"
                    }
                })
                .to_string(),
            ),
            (200, r#"{"capabilities":["folder"]}"#.into()),
            (200, r#"{"capabilities":["folder","folder_photos"]}"#.into()),
            (200, r#"{"facets":[]}"#.into()),
        ])
        .await;

        let active_client = Arc::new(StdMutex::new(Some(Arc::clone(&client))));
        let load_ref = Arc::clone(&active_client);
        let load: LoadClient = Arc::new(move || {
            let cur = load_ref.lock().unwrap().clone();
            Box::pin(async move { cur })
        });
        let heard_count = Arc::new(AtomicUsize::new(0));
        let heard_c = Arc::clone(&heard_count);
        let journal = ClientJournal::new(
            load,
            platform,
            Arc::new(move || {
                heard_c.fetch_add(1, Ordering::SeqCst);
            }),
            Arc::new(|| true),
            Arc::new(|| false),
        );

        assert_eq!(journal.capability().await, Capability::Supported);
        assert_eq!(
            journal.folder_photos_capability().await,
            Capability::Supported
        );

        assert!(matches!(
            journal
                .photo_scan_start(FolderPhotoScanStartRequest {
                    folder_id: "photos-1".into(),
                    scan_id: Some("scan-1".into()),
                    activate: true,
                    display_name: Some("Photos".into()),
                    device_name: Some("WinBox".into()),
                    device_kind: Some("windows".into()),
                    access_state: Some("authorized".into()),
                    total_items: 1,
                    interpretation: Some(FolderInterpretation::Mixed),
                    keep_originals: Some(false),
                    facet: None,
                    recognized_export: None,
                })
                .await,
            PhotoRouteOutcome::Ok(_)
        ));
        assert!(matches!(
            journal
                .photo_scan_batch(FolderPhotoScanBatchRequest {
                    folder_id: "photos-1".into(),
                    scan_id: Some("scan-1".into()),
                    batch_index: 0,
                    candidates: vec![],
                    items_checked: 1,
                })
                .await,
            PhotoRouteOutcome::Ok(_)
        ));
        assert!(matches!(
            journal
                .photo_scan_finish(FolderPhotoScanFinishRequest {
                    folder_id: "photos-1".into(),
                    scan_id: Some("scan-1".into()),
                    items_checked: 1,
                    earliest_item_at: None,
                    access_state: Some("authorized".into()),
                    waiting_count: 0,
                    recognized_export: None,
                })
                .await,
            PhotoRouteOutcome::Ok(_)
        ));
        assert!(matches!(
            journal
                .photo_configure(FolderPhotoConfigureRequest {
                    folder_id: "photos-1".into(),
                    ..FolderPhotoConfigureRequest::default()
                })
                .await,
            PhotoRouteOutcome::Ok(_)
        ));
        assert!(matches!(
            journal
                .photo_scan_changes(FolderPhotoScanChangesRequest {
                    folder_id: "photos-1".into(),
                    added_or_updated: vec![],
                    removed_ids: vec![],
                    complete_listing: true,
                    access_state: Some("authorized".into()),
                    waiting_count: 0,
                    recognized_export: None,
                })
                .await,
            PhotoRouteOutcome::Ok(_)
        ));
        assert!(matches!(
            journal
                .photo_status(FolderPhotoStatusRequest {
                    folder_id: "photos-1".into(),
                    display_name: Some("Photos".into()),
                    device_name: Some("WinBox".into()),
                    device_kind: Some("windows".into()),
                    access_state: "authorized".into(),
                    attention_code: None,
                    attention_detail: None,
                    waiting_count: 0,
                    scan_paused: false,
                    source_enabled: true,
                    recognized_export: None,
                })
                .await,
            PhotoRouteOutcome::Ok(_)
        ));
        let wanted = match journal.photo_wanted("photos-1".into(), 20).await {
            PhotoRouteOutcome::Ok(w) => w,
            other => panic!("expected wanted Ok, got {other:?}"),
        };
        assert_eq!(wanted.wanted.len(), 1);
        assert!(matches!(
            journal
                .photo_non_copy(WantedNonCopyReport {
                    collection: PhotoCollectionRef::Folder {
                        device_cid: "dev-win".into(),
                        folder_id: "photos-1".into(),
                    },
                    candidate_id: "fp-1".into(),
                    submitter_local_id: None,
                    wanted_revision: "wrev-1".into(),
                    status: WantedNonCopyStatus::CloudWaiting,
                    current_revision: None,
                    detail: None,
                })
                .await,
            PhotoRouteOutcome::Ok(_)
        ));

        let upload = journal
            .upload_collection_photo(
                "library_photo.jpg".into(),
                vec![0xFF, 0xD8, 0xFF, 0xD9],
                MetaPhotoUpload {
                    v: 1,
                    asset_id: "fp-1".into(),
                    cloud_id: None,
                    collection: PhotoCollectionRef::Folder {
                        device_cid: "dev-win".into(),
                        folder_id: "photos-1".into(),
                    },
                    wanted_revision: "wrev-1".into(),
                    delivery_mode: PhotoDeliveryMode::Preview512,
                    rendition_kind: RenditionKind::Preview,
                    sender_original_sha256: None,
                    submitter_local_id: Some("fp-1".into()),
                    rendition: None,
                },
                Some("2025-07-04T19:30:00-06:00".into()),
            )
            .await;
        assert!(matches!(upload, PhotoUploadOutcome::Receipt(ack) if ack.candidate_id == "fp-1"));
        assert_eq!(heard_count.load(Ordering::SeqCst), 10);

        {
            assert_eq!(
                ObserverClient::FOLDER_PHOTOS_HEADER_NAME,
                solstone_folder_sync::photo_contract::FOLDER_PHOTOS_HEADER_NAME
            );
            assert_eq!(
                ObserverClient::FOLDER_PHOTOS_HEADER_VALUE,
                solstone_folder_sync::photo_contract::FOLDER_PHOTOS_HEADER_VALUE
            );
            let seen = requests.lock().unwrap();
            // All 8 scoped /app/devices/ingest/folder/photos/* routes carry X-Solstone-Folder-Photos: 2.
            for idx in 1..=8 {
                let raw = String::from_utf8_lossy(&seen[idx]);
                assert!(
                    raw.to_ascii_lowercase()
                        .contains("x-solstone-folder-photos: 2\r\n"),
                    "scoped folder-photo route #{idx} must include X-Solstone-Folder-Photos: 2, got:\n{raw}"
                );
            }
            let wanted_req = String::from_utf8_lossy(&seen[7]);
            assert!(wanted_req
                .contains("/app/devices/ingest/folder/photos/wanted?folder_id=photos-1&limit=20"));
            let ingest_req = String::from_utf8_lossy(&seen[9]);
            assert!(
                !ingest_req
                    .to_ascii_lowercase()
                    .contains("x-solstone-folder-photos:"),
                "multipart photo receipt ingest must NOT carry X-Solstone-Folder-Photos"
            );
            assert!(ingest_req.contains(r#""source":"photos""#));
            assert!(ingest_req.contains(r#""day":"20250704""#));
            assert!(ingest_req.contains(r#""segment":"193000_1""#));
            assert!(ingest_req.contains("library_photo.jpg"));
            assert!(ingest_req.contains(r#""wanted_revision":"wrev-1""#));
        }

        // Subsequent capability re-probe on the same client must hit the server
        // live (not return a sticky cache) so flag flips are noticed (neither -> NotListed,
        // legacy folder_photos-only -> Supported), and ordinary folder_facets omits the
        // scoped X-Solstone-Folder-Photos header.
        assert_eq!(
            journal.folder_photos_capability().await,
            Capability::NotListed
        );
        assert_eq!(
            journal.folder_photos_capability().await,
            Capability::Supported
        );
        let _ = journal.fetch_facets().await;
        {
            let seen = requests.lock().unwrap();
            let facets_req = String::from_utf8_lossy(seen.last().unwrap());
            assert!(facets_req.contains("/app/devices/ingest/folder/facets"));
            assert!(
                !facets_req
                    .to_ascii_lowercase()
                    .contains("x-solstone-folder-photos:"),
                "ordinary folder_facets must NOT carry X-Solstone-Folder-Photos"
            );
        }
        assert_eq!(heard_count.load(Ordering::SeqCst), 13);

        // Pairing change (client disappears or replaced) returns StaleCapability.
        *active_client.lock().unwrap() = None;
        let stale = journal
            .upload_collection_photo(
                "library_photo.jpg".into(),
                vec![0xFF, 0xD8, 0xFF, 0xD9],
                MetaPhotoUpload {
                    v: 1,
                    asset_id: "fp-1".into(),
                    cloud_id: None,
                    collection: PhotoCollectionRef::Folder {
                        device_cid: "dev-win".into(),
                        folder_id: "photos-1".into(),
                    },
                    wanted_revision: "wrev-1".into(),
                    delivery_mode: PhotoDeliveryMode::Preview512,
                    rendition_kind: RenditionKind::Preview,
                    sender_original_sha256: None,
                    submitter_local_id: None,
                    rendition: None,
                },
                None,
            )
            .await;
        assert_eq!(stale, PhotoUploadOutcome::StaleCapability);
    }
}
