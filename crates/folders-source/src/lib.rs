// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The folder source on Windows: watches one or more owner-chosen folders,
//! sorts files against the journal's supported list, tracks note edits and
//! one-hour document revisions, reads Windows `Zone.Identifier` metadata and
//! converts images through the platform seam, and delivers five-minute
//! activity segments over the paired protocol-v3 upload path.

#![forbid(unsafe_code)]

pub mod classify;
pub mod engine;
pub mod platform;
pub mod stamp;
mod text_exports;
pub mod types;
pub mod wire;
pub mod worker;
pub mod zone_identifier;

pub use engine::{
    CLOUD_CHECK_BUDGET, CLOUD_FAILURE_BACKOFF_MS, CLOUD_FILE_SET_ASIDE_MS,
    CLOUD_MAX_FILES_PER_CHECK, CLOUD_PER_FILE_TIMEOUT, CLOUD_RELEASE_MAX_PER_PASS,
    CLOUD_RELEASE_MAX_RETRIES, CLOUD_RELEASE_RETRY_MS, CloudReleaseJob, DeliveryOutcome, Engine,
    ExistingFiles, INVENTORY_THROUGH_CHECKPOINT_MS, IntakeHook, MAX_ESTIMATE_ITEMS,
    MAX_UPLOAD_CONTENT_PARTS, OverlapContext, PendingEvent, PendingPhotoProbePlan, SegmentDelivery,
    SentParts, StagedContentFile, WantedPrepBatch, record_photo_cloud_hydrated_sidecar,
    stage_delivery, stage_with_parts, walk_existing_files_for_opt_in,
    walk_existing_files_for_opt_in_with_options,
};
pub use platform::{
    ConvertedImage, EntryReparseKind, FolderPlatform, MAX_PREVIEW_SOURCE_BYTES, OnCloudHydrated,
    PhotoStamp, PlatformPhotoEdge, file_id_to_inode,
};
pub use screenshots_source::Span;
pub use solstone_folder_sync::photo_contract::{FolderInterpretation, PhotoCollectionStatus};
pub use solstone_folder_sync::photo_sync::{PhotoEdge, PhotoIoCounters, PhotoIoSnapshot};
pub use solstone_folder_sync::worker::{BoxFuture, Capability, Journal};
pub use stamp::{Stamp, Window};
pub use types::{
    ActivityVerb, BackfillEstimate, CloudDownloadPauseReason, CloudFetchOutcome,
    CloudReleaseOutcome, DeliveryMode, EstimateItem, FacetOption, FacetsAvailability, FileKind,
    FolderActionRequest, FolderAttention, FolderDeclaration, FolderDeclaredState, FolderKinds,
    FolderMode, FolderSummary, FoldersDocument, OverlapTarget, PathCheckResult, PlatformMetadata,
    PreviewSummary, SupportedList,
};
pub use wire::{
    CAPABILITY, FOLDER_PHOTOS_CAPABILITY, FolderDeliveryReply, FolderTransport, PHOTOS_SOURCE,
    PhotoRouteOutcome, PhotoUploadOutcome, SOURCE, classify_photo_upload_response,
    decode_photo_route_response, outcome_for, parse_estimate, parse_facets,
    parse_optional_metadata_ack, parse_supported_list, photo_envelope_window,
};
pub use worker::{FoldersHandle, OverlapProvider, Paused};
pub use zone_identifier::{
    ZoneIdentifier, extension_lower, guess_mime, origin_domain, parse_zone_identifier,
};

use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;

use source_counters::SharedCounters;

/// Start the folder source: returns a handle for the rest of the app and a
/// future that runs the background worker on the caller's async runtime.
pub fn start<T: FolderTransport>(
    state_dir: PathBuf,
    platform: Arc<dyn FolderPlatform>,
    transport: Arc<T>,
    paused: Paused,
    overlap_provider: OverlapProvider,
    counters: Option<SharedCounters>,
) -> (FoldersHandle, impl Future<Output = ()> + Send + 'static) {
    worker::spawn_worker(
        state_dir,
        platform,
        transport,
        paused,
        overlap_provider,
        counters,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeSet, HashMap};
    use std::ffi::{OsStr, OsString};
    use std::fs;
    use std::path::Path;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicI64, Ordering};

    struct FakePlatform {
        privacy: std::sync::OnceLock<screenshots_source::privacy::History>,
        ms: AtomicI64,
        offset_s: i32,
        home: PathBuf,
        zones: Mutex<HashMap<PathBuf, ZoneIdentifier>>,
        file_ids: Mutex<HashMap<String, String>>,
        replace_after_fetch: std::sync::atomic::AtomicBool,
        converted: Mutex<Vec<FileKind>>,
        placeholders: Mutex<BTreeSet<PathBuf>>,
        cloud_folders: Mutex<BTreeSet<PathBuf>>,
        pause_reason: Mutex<CloudDownloadPauseReason>,
        fetch_failures: Mutex<BTreeSet<PathBuf>>,
        already_local_on_fetch: Mutex<BTreeSet<PathBuf>>,
        reparse_errors: Mutex<BTreeSet<PathBuf>>,
        busy_releases: Mutex<BTreeSet<PathBuf>>,
        opened_paths: Mutex<BTreeSet<PathBuf>>,
        /// The file that can't be opened, because something else is using it.
        locked: Mutex<Option<String>>,
        /// The file this app isn't allowed to open.
        denied: Mutex<Option<String>>,
        /// Runs each time a file is opened.
        on_open: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
        fetched_paths: Mutex<Vec<PathBuf>>,
        released_paths: Mutex<Vec<PathBuf>>,
        on_prepare_preview: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
        zone_reads: std::sync::atomic::AtomicUsize,
        content_screenshot_probes: std::sync::atomic::AtomicUsize,
        content_screenshots: Mutex<BTreeSet<PathBuf>>,
        content_screenshot_probe_errors: Mutex<BTreeSet<PathBuf>>,
    }

    impl FakePlatform {
        fn new(ms: i64, offset_s: i32, home: PathBuf) -> Arc<Self> {
            Arc::new(Self {
                privacy: Default::default(),
                ms: AtomicI64::new(ms),
                offset_s,
                home,
                zones: Mutex::new(HashMap::new()),
                file_ids: Mutex::new(HashMap::new()),
                replace_after_fetch: Default::default(),
                converted: Mutex::new(Vec::new()),
                placeholders: Mutex::new(BTreeSet::new()),
                cloud_folders: Mutex::new(BTreeSet::new()),
                pause_reason: Mutex::new(CloudDownloadPauseReason::None),
                fetch_failures: Mutex::new(BTreeSet::new()),
                already_local_on_fetch: Mutex::new(BTreeSet::new()),
                reparse_errors: Mutex::new(BTreeSet::new()),
                busy_releases: Mutex::new(BTreeSet::new()),
                opened_paths: Mutex::new(BTreeSet::new()),
                locked: Mutex::default(),
                denied: Mutex::default(),
                on_open: Mutex::default(),
                fetched_paths: Mutex::new(Vec::new()),
                released_paths: Mutex::new(Vec::new()),
                on_prepare_preview: Mutex::new(None),
                zone_reads: std::sync::atomic::AtomicUsize::new(0),
                content_screenshot_probes: std::sync::atomic::AtomicUsize::new(0),
                content_screenshots: Mutex::new(BTreeSet::new()),
                content_screenshot_probe_errors: Mutex::new(BTreeSet::new()),
            })
        }

        fn reset_walk_probe_counts(&self) {
            self.zone_reads.store(0, Ordering::SeqCst);
            self.content_screenshot_probes.store(0, Ordering::SeqCst);
        }

        fn zone_read_count(&self) -> usize {
            self.zone_reads.load(Ordering::SeqCst)
        }

        fn content_screenshot_probe_count(&self) -> usize {
            self.content_screenshot_probes.load(Ordering::SeqCst)
        }

        fn set_content_screenshot(&self, path: &Path, is_shot: bool) {
            let key = classify::normalize_path(path);
            let mut guard = self.content_screenshots.lock().unwrap();
            if is_shot {
                guard.insert(key);
            } else {
                guard.remove(&key);
            }
        }

        fn set_content_screenshot_probe_error(&self, path: &Path, fail: bool) {
            let key = classify::normalize_path(path);
            let mut guard = self.content_screenshot_probe_errors.lock().unwrap();
            if fail {
                guard.insert(key);
            } else {
                guard.remove(&key);
            }
        }

        fn lock(&self, name: Option<&str>) {
            *self.locked.lock().unwrap() = name.map(str::to_owned);
        }

        fn set_on_prepare_preview(&self, hook: Option<Arc<dyn Fn() + Send + Sync>>) {
            *self.on_prepare_preview.lock().unwrap() = hook;
        }

        fn set_busy_release(&self, path: &Path, busy: bool) {
            let key = classify::normalize_path(path);
            let mut guard = self.busy_releases.lock().unwrap();
            if busy {
                guard.insert(key);
            } else {
                guard.remove(&key);
            }
        }

        fn set_reparse_error(&self, path: &Path, fail: bool) {
            let key = classify::normalize_path(path);
            let mut guard = self.reparse_errors.lock().unwrap();
            if fail {
                guard.insert(key);
            } else {
                guard.remove(&key);
            }
        }

        fn set_placeholder(&self, path: &Path, online_only: bool) {
            let key = classify::normalize_path(path);
            let mut guard = self.placeholders.lock().unwrap();
            if online_only {
                guard.insert(key);
            } else {
                guard.remove(&key);
            }
        }

        fn set_cloud_folder(&self, path: &Path, is_cloud: bool) {
            let key = classify::normalize_path(path);
            let mut guard = self.cloud_folders.lock().unwrap();
            if is_cloud {
                guard.insert(key);
            } else {
                guard.remove(&key);
            }
        }

        fn set_pause_reason(&self, reason: CloudDownloadPauseReason) {
            *self.pause_reason.lock().unwrap() = reason;
        }

        fn set_fetch_failure(&self, path: &Path, fail: bool) {
            let key = classify::normalize_path(path);
            let mut guard = self.fetch_failures.lock().unwrap();
            if fail {
                guard.insert(key);
            } else {
                guard.remove(&key);
            }
        }

        fn set_already_local_on_fetch(&self, path: &Path) {
            let key = classify::normalize_path(path);
            self.already_local_on_fetch.lock().unwrap().insert(key);
        }

        fn take_fetched(&self) -> Vec<PathBuf> {
            std::mem::take(&mut *self.fetched_paths.lock().unwrap())
        }

        fn take_released(&self) -> Vec<PathBuf> {
            std::mem::take(&mut *self.released_paths.lock().unwrap())
        }

        fn advance_ms(&self, delta: i64) {
            self.ms.fetch_add(delta, Ordering::SeqCst);
        }

        fn set_zone(&self, path: &Path, zone: ZoneIdentifier) {
            let key = classify::normalize_path(path);
            self.zones.lock().unwrap().insert(key, zone);
        }

        fn set_file_id(&self, name: &str, id: &str) {
            self.file_ids
                .lock()
                .unwrap()
                .insert(name.to_owned(), id.to_owned());
        }
    }

    impl FolderPlatform for FakePlatform {
        fn now_ms(&self) -> i64 {
            self.ms.load(Ordering::SeqCst)
        }

        fn offset_s_at(&self, _epoch_secs: i64) -> i32 {
            self.offset_s
        }

        fn home_dir(&self) -> PathBuf {
            self.home.clone()
        }

        fn file_ids_in_dir(&self, _dir: &Path) -> HashMap<OsString, String> {
            self.file_ids
                .lock()
                .unwrap()
                .iter()
                .map(|(k, v)| (OsString::from(k), v.clone()))
                .collect()
        }

        fn read_zone_identifier(&self, _root: &Path, path: &Path) -> Option<ZoneIdentifier> {
            self.zone_reads.fetch_add(1, Ordering::SeqCst);
            let key = classify::normalize_path(path);
            self.zones.lock().unwrap().get(&key).cloned()
        }

        fn open_file(&self, root: &Path, path: &Path) -> std::io::Result<fs::File> {
            let key = classify::normalize_path(path);
            self.opened_paths.lock().unwrap().insert(key.clone());
            if let Some(on_open) = &*self.on_open.lock().unwrap() {
                on_open();
            }
            if self.placeholders.lock().unwrap().contains(&key) {
                return Err(std::io::Error::other("file is not available locally"));
            }
            let name = path.file_name().and_then(OsStr::to_str);
            if self.locked.lock().unwrap().as_deref() == name {
                return Err(std::io::Error::from_raw_os_error(32));
            }
            if self.denied.lock().unwrap().as_deref() == name {
                return Err(std::io::ErrorKind::PermissionDenied.into());
            }
            let resolved = fs::canonicalize(path)?;
            if !classify::strip_verbatim_prefix(&resolved).starts_with(root) {
                return Err(std::io::Error::other("outside selected folder"));
            }
            solstone_folder_sync::files::open_local(&resolved)
        }

        fn is_symlink_or_non_cloud_reparse(
            &self,
            path: &Path,
            sym_meta: &fs::Metadata,
        ) -> std::io::Result<bool> {
            let key = classify::normalize_path(path);
            if self.reparse_errors.lock().unwrap().contains(&key) {
                return Err(std::io::Error::other("transient reparse tag query error"));
            }
            Ok(sym_meta.file_type().is_symlink() || self.is_reparse_point(sym_meta))
        }

        fn is_cloud_placeholder(&self, path: &Path, _meta: &fs::Metadata) -> bool {
            let key = classify::normalize_path(path);
            self.placeholders.lock().unwrap().contains(&key)
        }

        fn is_cloud_folder(&self, path: &Path) -> bool {
            let key = classify::normalize_path(path);
            self.cloud_folders.lock().unwrap().contains(&key)
        }

        fn cloud_download_pause_reason(&self) -> CloudDownloadPauseReason {
            *self.pause_reason.lock().unwrap()
        }

        fn fetch_from_cloud(
            &self,
            _root: &Path,
            path: &Path,
            _timeout: std::time::Duration,
        ) -> CloudFetchOutcome {
            let key = classify::normalize_path(path);
            self.fetched_paths.lock().unwrap().push(key.clone());
            if self.fetch_failures.lock().unwrap().contains(&key) {
                return CloudFetchOutcome::Failed;
            }
            let was_placeholder = self.placeholders.lock().unwrap().remove(&key);
            if !was_placeholder || self.already_local_on_fetch.lock().unwrap().contains(&key) {
                return CloudFetchOutcome::AlreadyLocal;
            }
            CloudFetchOutcome::Downloaded
        }

        fn fetch_cloud_photo(
            &self,
            root: &Path,
            path: &Path,
            timeout: std::time::Duration,
            stamp: &mut Option<PhotoStamp>,
        ) -> CloudFetchOutcome {
            let outcome = self.fetch_from_cloud(root, path, timeout);
            if let Some(id) = self.file_id_for_path(path) {
                let meta = fs::metadata(path).unwrap();
                *stamp = Some(PhotoStamp {
                    inode: file_id_to_inode(&id),
                    size_bytes: meta.len(),
                    mtime_ns: meta
                        .modified()
                        .unwrap()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_nanos() as i128,
                });
            }
            if self.replace_after_fetch.swap(false, Ordering::SeqCst) {
                self.set_file_id(path.file_name().unwrap().to_str().unwrap(), "replacement");
            }
            outcome
        }

        fn release_cloud_job(&self, job: &CloudReleaseJob) -> CloudReleaseOutcome {
            if let Some(inode) = job.photo_inode
                && self
                    .file_id_for_path(&job.abs_path)
                    .map(|id| file_id_to_inode(&id))
                    != Some(inode)
            {
                return CloudReleaseOutcome::KeepLocal;
            }
            self.release_cloud_download(
                &job.root,
                &job.abs_path,
                job.expected_size,
                job.expected_mtime_ns,
            )
        }

        fn release_cloud_download(
            &self,
            _root: &Path,
            path: &Path,
            expected_size: u64,
            expected_mtime_ns: i128,
        ) -> CloudReleaseOutcome {
            let key = classify::normalize_path(path);
            if self.busy_releases.lock().unwrap().contains(&key) {
                return CloudReleaseOutcome::Busy;
            }
            let Ok(meta) = fs::symlink_metadata(path) else {
                return CloudReleaseOutcome::KeepLocal;
            };
            let mtime_ns = meta
                .modified()
                .ok()
                .map(|t| match t.duration_since(std::time::UNIX_EPOCH) {
                    Ok(d) => d.as_nanos() as i128,
                    Err(e) => -(e.duration().as_nanos() as i128),
                })
                .unwrap_or(0);
            if meta.len() != expected_size || mtime_ns != expected_mtime_ns {
                return CloudReleaseOutcome::KeepLocal;
            }
            self.placeholders.lock().unwrap().insert(key.clone());
            self.released_paths.lock().unwrap().push(key);
            CloudReleaseOutcome::Released
        }

        fn private_intervals(&self) -> Option<&screenshots_source::privacy::History> {
            self.privacy.get()
        }
        fn is_screenshot_by_content(
            &self,
            _root: &Path,
            path: &Path,
            _ext: Option<&str>,
        ) -> Option<bool> {
            self.content_screenshot_probes
                .fetch_add(1, Ordering::SeqCst);
            let key = classify::normalize_path(path);
            if self
                .content_screenshot_probe_errors
                .lock()
                .unwrap()
                .contains(&key)
            {
                return None;
            }
            Some(self.content_screenshots.lock().unwrap().contains(&key))
        }

        fn convert_image(
            &self,
            bytes: &[u8],
            kind: FileKind,
            _max_pixels: u64,
            _max_bytes: u64,
        ) -> Option<ConvertedImage> {
            self.converted.lock().unwrap().push(kind);
            let mut out = b"CONVERTED:".to_vec();
            out.extend_from_slice(bytes);
            match kind {
                FileKind::Screenshot => Some(ConvertedImage {
                    bytes: out,
                    extension: "png",
                    content_type: "image/png",
                }),
                _ => Some(ConvertedImage {
                    bytes: out,
                    extension: "jpg",
                    content_type: "image/jpeg",
                }),
            }
        }

        fn device_name(&self) -> String {
            "TestWinPC".to_owned()
        }

        fn prepare_photo_preview_512(
            &self,
            bytes: &[u8],
            _max_edge: u32,
            max_bytes: u64,
        ) -> Result<Vec<u8>, solstone_folder_sync::photo_sync::PhotoPrepareFailure> {
            let hook = self.on_prepare_preview.lock().unwrap().clone();
            if let Some(hook) = hook {
                hook();
            }
            let stripped = solstone_folder_sync::photo_metadata::strip_jpeg_metadata(bytes)
                .unwrap_or_else(|| {
                    vec![
                        0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x0B, 0x08, 0x00, 0x01, 0x00, 0x01, 0x01,
                        0x01, 0x11, 0x00, 0xFF, 0xD9,
                    ]
                });
            if stripped.len() as u64 > max_bytes {
                return Err(solstone_folder_sync::photo_sync::PhotoPrepareFailure::ExceedsMaxBytes);
            }
            Ok(stripped)
        }
    }

    fn write_settled(path: &Path, bytes: &[u8]) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, bytes).unwrap();
    }

    /// Let the test acknowledge one segment at a time while the worker owns its engine.
    struct GatedJournal(tokio::sync::mpsc::UnboundedSender<tokio::sync::oneshot::Sender<()>>);

    impl Journal for GatedJournal {
        type Upload = SegmentDelivery;
        type Reply = Option<DeliveryOutcome>;

        fn capability(&self) -> BoxFuture<'_, Capability> {
            Box::pin(async { Capability::Supported })
        }
        fn pairing_unchanged(&self) -> BoxFuture<'_, bool> {
            Box::pin(async { true })
        }
        fn deliver<'a>(&'a self, _: &'a SegmentDelivery) -> BoxFuture<'a, Self::Reply> {
            Box::pin(async move {
                let (ack, wait) = tokio::sync::oneshot::channel();
                self.0.send(ack).ok()?;
                wait.await.ok()?;
                Some(DeliveryOutcome::Delivered)
            })
        }
    }

    impl FolderTransport for GatedJournal {
        fn is_paired(&self) -> bool {
            true
        }
        fn is_offline(&self) -> bool {
            false
        }
        fn fetch_facets(&self) -> BoxFuture<'_, (FacetsAvailability, Vec<FacetOption>)> {
            Box::pin(async { (FacetsAvailability::Offline, vec![]) })
        }
        fn fetch_supported(&self) -> BoxFuture<'_, Option<SupportedList>> {
            Box::pin(async { Some(SupportedList::default()) })
        }
        fn fetch_estimate(
            &self,
            _: String,
            _: Vec<EstimateItem>,
        ) -> BoxFuture<'_, Option<BackfillEstimate>> {
            Box::pin(async { None })
        }
    }

    #[tokio::test(start_paused = true)]
    async fn publishes_each_photo_segment_and_services_pause_before_draining_backfill() {
        use std::time::{Duration, UNIX_EPOCH};
        let temp = tempfile::tempdir().unwrap();
        let state = temp.path().join("state");
        let home = temp.path().join("home");
        let folder = home.join("pictures");
        let platform = FakePlatform::new(1_790_000_000_000, 0, home);
        let mut engine = Engine::open(state.clone(), platform.clone());
        for i in 1..=3 {
            let path = folder.join(format!("{i}.jpg"));
            write_settled(&path, b"photo");
            fs::File::options()
                .write(true)
                .open(path)
                .unwrap()
                .set_modified(UNIX_EPOCH + Duration::from_secs(1_789_000_000 + 600 * i))
                .unwrap();
        }
        let id = engine.begin_setup(&folder, None).unwrap();
        engine.confirm_folder(&id, Span::All).unwrap();
        drop(engine);

        let (tx, mut uploads) = tokio::sync::mpsc::unbounded_channel();
        let (handle, worker) = start(
            state,
            platform,
            Arc::new(GatedJournal(tx)),
            Arc::new(|| false),
            Arc::new(OverlapContext::default),
            None,
        );
        let task = tokio::spawn(worker);
        tokio::time::timeout(Duration::from_secs(15), async {
            uploads.recv().await.unwrap().send(()).unwrap();
            let second = uploads.recv().await.unwrap();
            assert_eq!(handle.document().folders[0].progress, Some([1, 3]));
            let pause = handle.action(FolderActionRequest::Pause { id: id.clone() });
            tokio::pin!(pause);
            // Queue pause deterministically while the second upload awaits its receipt.
            tokio::select! { biased; _ = &mut pause => panic!("upload still in flight"), () = async {} => {} }
            second.send(()).unwrap();
            let paused = pause.await;
            assert_eq!(paused.folders[0].mode, FolderMode::Paused);
            assert_eq!(paused.folders[0].progress, Some([2, 3]));
            let resumed = handle.action(FolderActionRequest::Resume { id }).await;
            assert_eq!(resumed.folders[0].mode, FolderMode::On);
            let last = uploads.recv().await.unwrap();
            let mut changes = handle.state_changes();
            last.send(()).unwrap();
            while handle.document().folders[0].waiting != 0 {
                changes.changed().await.unwrap();
            }
            assert_eq!(handle.document().folders[0].items_taken_in, 3);
        }).await.expect("worker must publish progress, pause and finish after resume");
        drop(handle);
        task.await.unwrap();
    }

    #[test]
    fn arrival_dates_survive_empty_scans_skips_and_upgrade() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("Files");
        fs::create_dir_all(&root).unwrap();
        let state = tmp.path().join("state");
        let start = 1_795_689_610_000_i64;
        let old = start - 86_400_000 * 100;
        let clock = FakePlatform::new(start, 0, tmp.path().to_owned());
        let open = || Engine::open(state.clone(), clock.clone());
        let put = |name: &str, ms: i64| {
            let path = root.join(name);
            fs::write(&path, b"example").unwrap();
            fs::File::options()
                .write(true)
                .open(path)
                .unwrap()
                .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_millis(ms as u64))
                .unwrap();
        };
        let mut engine = open();
        let id = engine.begin_setup(&root, None).unwrap();
        engine.preview_folder(&id, Span::All).unwrap();
        assert_eq!(engine.folders()[0].inventory, Default::default());
        engine.confirm_folder(&id, Span::All).unwrap();
        let mut engine = open();
        put("copy.bin", old);
        put("late.bin", start + 60_000);
        clock.advance_ms(172_800_000);
        engine.scan_all();
        clock.advance_ms(310_000);
        let mut engine = open();
        let mut sent = 0;
        while let Some(d) = engine.next_delivery(false) {
            let (_, parts) = stage_delivery(&d, &*clock).unwrap();
            let bytes = &parts[0].bytes;
            let line: serde_json::Value = serde_json::from_slice(bytes.as_slice()).unwrap();
            let ev = &d.events[0];
            assert_eq!(line["already_there"], false);
            assert_eq!(
                ev.event_ms,
                if ev.rel_path == "copy.bin" {
                    start + 172_800_000
                } else {
                    start + 60_000
                }
            );
            assert_eq!(d.window, clock.stamp_at(ev.event_ms).window());
            assert_eq!(line["at"], clock.stamp_at(ev.event_ms).rfc3339());
            assert_eq!(
                line["modified_at"],
                clock.stamp_at(ev.metadata.modified_ms).rfc3339()
            );
            engine.record_outcome(&d, DeliveryOutcome::Delivered);
            sent += 1;
        }
        assert_eq!(sent, 2);
        let file = state.join("ledger.json");
        fs::remove_file(root.join("copy.bin")).unwrap();
        fs::remove_file(root.join("late.bin")).unwrap();
        let ledger = serde_json::json!({"v":1,"folders":[{
            "id":id, "name":"Files", "label":"Files", "path":root, "mode":"on",
            "folder_seen":true, "returning":true, "last_checked_ms":start
        }]});
        fs::write(&file, serde_json::to_vec(&ledger).unwrap()).unwrap();
        put("unknown.bin", old);
        let mut engine = open();
        engine.scan_all();
        let ev = &engine.folders()[0].pending[0];
        assert_eq!((ev.already_there, ev.event_ms), (None, old));
        let kinds = FolderKinds {
            other: false,
            ..Default::default()
        };
        engine.set_kinds(&id, kinds);
        let fresh = clock.now_ms();
        put("skipped.bin", fresh);
        put("active.md", fresh);
        engine.scan_all();
        clock.advance_ms(310_000);
        let mut engine = open();
        engine.scan_all();
        let mut engine = open();
        engine.set_kinds(&id, FolderKinds::default());
        put("new.bin", old);
        clock.advance_ms(10_000);
        engine.scan_all();
        for (name, expected) in [
            ("skipped.bin", (Some(true), fresh)),
            ("active.md", (Some(false), fresh)),
            ("new.bin", (Some(false), clock.now_ms())),
        ] {
            let ev = engine.folders()[0]
                .pending
                .iter()
                .find(|e| e.rel_path == name)
                .unwrap();
            assert_eq!((ev.already_there, ev.event_ms), expected);
        }

        // A change in the next window must not replace the arrival.
        clock.advance_ms(310_000);
        let edit = clock.now_ms();
        put("new.bin", edit);
        clock.advance_ms(10_000);
        engine.scan_all();
        let events: Vec<_> = engine.folders()[0]
            .pending
            .iter()
            .filter(|e| e.rel_path == "new.bin")
            .collect();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].verb, ActivityVerb::Added);
        assert_eq!(events[1].verb, ActivityVerb::Edited);
        assert_eq!(events[1].event_ms, edit);
    }

    #[test]
    fn extending_history_distinguishes_an_exclusion_from_a_new_copy() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("Work");
        fs::create_dir_all(&root).unwrap();
        let state = tmp.path().join("state");
        let start = 1_795_689_610_000;
        let clock = FakePlatform::new(start, 0, tmp.path().to_owned());
        let mut engine = Engine::open(state.clone(), clock.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        for (name, span) in [("before.bin", Span::Nothing), ("copy.bin", Span::All)] {
            let path = root.join(name);
            fs::write(&path, b"data").unwrap();
            fs::File::options()
                .write(true)
                .open(path)
                .unwrap()
                .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_500_000_000))
                .unwrap();
            clock.advance_ms(310_000);
            engine.confirm_folder(&id, span).unwrap();
        }
        let events = &engine.folders()[0].pending;
        assert_eq!(events.len(), 2);
        for ev in events {
            let before = ev.rel_path == "before.bin";
            assert_eq!(ev.already_there, Some(before));
            assert_eq!(
                ev.event_ms,
                if before {
                    1_500_000_000_000
                } else {
                    clock.now_ms()
                }
            );
        }
    }

    #[test]
    fn scenario_1_setup_preview_mixed_folder_zone_id_and_wic_staging() {
        let root_tmp = tempfile::tempdir().unwrap();
        let state_dir = root_tmp.path().join("state");
        let home = root_tmp.path().join("home");
        let folder = home.join("Downloads");
        fs::create_dir_all(&folder).unwrap();

        // Write files BEFORE advancing fake clock far ahead so they are well settled.
        write_settled(
            &folder.join("notes.md"),
            b"# Plan\n\nShip Windows folder source.\n",
        );
        write_settled(&folder.join("doc.pdf"), b"%PDF-1.7\n1 0 obj\nendobj\n");
        write_settled(
            &folder.join("call.vtt"),
            b"WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nHello\n",
        );
        write_settled(
            &folder.join("Screenshot 2026-11-27 140500.bmp"),
            b"BM_FAKE_SCREENSHOT",
        );
        write_settled(&folder.join("camera.heic"), b"HEIC_FAKE_PHOTO");
        write_settled(&folder.join("installer.exe"), b"MZ_BINARY");
        write_settled(&folder.join("partial.zip.crdownload"), b"incomplete");
        write_settled(&folder.join("Thumbs.db"), b"junk");

        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            + 600_000;
        let platform = FakePlatform::new(now_ms, -7 * 3600, home);
        platform.set_zone(
            &folder.join("installer.exe"),
            ZoneIdentifier {
                zone_id: Some(3),
                origin_url: Some("https://releases.example.org/installer.exe".into()),
                referrer_url: Some("https://releases.example.org/download".into()),
            },
        );

        let mut engine = Engine::open(state_dir, platform.clone());
        let id = engine.begin_setup(&folder, None).unwrap();
        engine.set_facet(
            &id,
            Some(FacetOption {
                name: "work".into(),
                title: "Work".into(),
                color: None,
            }),
        );

        let (preview, estimate_items) = engine.preview_folder_with_items(&id, Span::All).unwrap();
        assert_eq!(preview.total_items, 6);
        assert_eq!(preview.content_items, 5);
        assert_eq!(preview.metadata_only_items, 1);
        assert_eq!(preview.notes, 1);
        assert_eq!(preview.documents, 1);
        assert_eq!(preview.transcripts, 1);
        assert_eq!(preview.screenshots, 1);
        assert_eq!(preview.photos, 1);
        assert_eq!(preview.other, 1);
        assert_eq!(estimate_items.len(), 6);
        // Nothing declared while still setting up.
        assert!(engine.declared_folders(false).is_empty());

        engine.confirm_folder(&id, Span::All).unwrap();
        assert_eq!(
            engine.declared_folders(false),
            vec![FolderDeclaration {
                id: id.clone(),
                state: FolderDeclaredState::On,
            }]
        );

        let mut content = Vec::new();
        let mut jsonl = String::new();
        while let Some(delivery) = engine.next_delivery(false) {
            let (meta, parts) = stage_delivery(&delivery, &*platform).unwrap();
            assert_eq!(meta.v, 1);
            assert_eq!(meta.id, id);
            assert_eq!(meta.name, "Downloads");
            assert_eq!(meta.facet.as_deref(), Some("work"));
            assert!(parts[0].filename.starts_with("folder_"));
            assert!(parts[0].filename.ends_with(".jsonl"));
            jsonl.push_str(std::str::from_utf8(&parts[0].bytes).unwrap());
            content.extend(parts.into_iter().skip(1));
            engine.record_outcome(&delivery, DeliveryOutcome::Delivered);
        }
        assert_eq!(content.len(), 5);
        assert_eq!(platform.converted.lock().unwrap().len(), 2);
        assert!(content.iter().any(|p| p.filename.ends_with(".png")));
        assert!(content.iter().any(|p| p.filename.ends_with(".jpg")));

        let exe_line: serde_json::Value = jsonl
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .find(|v: &serde_json::Value| v["path"] == "installer.exe")
            .unwrap();
        assert_eq!(exe_line["part"], serde_json::Value::Null);
        assert_eq!(exe_line["platform"]["zone_id"], 3);
        assert_eq!(
            exe_line["platform"]["origin_url"],
            "https://releases.example.org/installer.exe"
        );
        assert_eq!(
            exe_line["platform"]["referrer_url"],
            "https://releases.example.org/download"
        );
    }

    #[test]
    fn scenario_note_edit_revert_rename_delete_pause_and_refused_fallback() {
        let root_tmp = tempfile::tempdir().unwrap();
        let state_dir = root_tmp.path().join("state");
        let home = root_tmp.path().join("home");
        let folder = home.join("Work");
        fs::create_dir_all(&folder).unwrap();

        let base_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            + 600_000;
        let platform = FakePlatform::new(base_ms, -7 * 3600, home);

        write_settled(&folder.join("todo.md"), b"line 1\nline 2\n");
        write_settled(&folder.join("bad.pdf"), b"not really a pdf");
        platform.set_file_id("todo.md", "ntfs-id-1");

        let mut engine = Engine::open(state_dir.clone(), platform.clone());
        let id = engine.begin_setup(&folder, None).unwrap();
        engine.confirm_folder(&id, Span::All).unwrap();

        // Deliver initial batch, simulating journal refusing bad.pdf content.
        let d1 = engine.next_delivery(false).unwrap();
        let (_, _, sent) = stage_with_parts(&d1, &*platform).unwrap();
        let legacy = observer_pl::ingest::RefusedFile {
            path: "bad.pdf".into(),
            part: None,
            reason_code: None,
            detail: None,
        };
        let ids = sent.refused_ids(&[legacy]).unwrap();
        engine.record_outcome(&d1, DeliveryOutcome::DeliveredWithRefusedContent(ids));
        // bad.pdf is re-queued metadata-only and fallback_to_details incremented.
        assert_eq!(engine.folders()[0].fallback_to_details, 1);
        let d_fb = engine.next_delivery(false).unwrap();
        assert_eq!(d_fb.events.len(), 1);
        assert_eq!(d_fb.events[0].rel_path, "bad.pdf");
        assert_eq!(d_fb.events[0].delivery, DeliveryMode::MetadataOnly);
        engine.record_outcome(&d_fb, DeliveryOutcome::Delivered);

        // Pause holds delivery without skipping scans!
        assert!(engine.pause_folder(&id));
        assert_eq!(
            engine.declared_folders(false),
            vec![FolderDeclaration {
                id: id.clone(),
                state: FolderDeclaredState::Paused,
            }]
        );
        write_settled(&folder.join("while_paused.txt"), b"added while paused");
        // Advance clock past settle + 5-min window
        platform.advance_ms(600_000);
        engine.scan_all();
        platform.advance_ms(310_000);
        // Held while paused!
        assert!(engine.next_delivery(false).is_none());
        // Resume delivers it right away without losing it.
        assert!(engine.resume_folder(&id));
        let d_paused = engine.next_delivery(false).unwrap();
        assert_eq!(d_paused.events[0].rel_path, "while_paused.txt");
        engine.record_outcome(&d_paused, DeliveryOutcome::Delivered);

        // Delete-before-send: add a temp note, scan, then delete before window closes.
        write_settled(&folder.join("ephemeral.md"), b"never sent");
        platform.advance_ms(600_000);
        engine.scan_all();
        fs::remove_file(folder.join("ephemeral.md")).unwrap();
        engine.scan_all();
        assert!(engine.next_delivery(false).is_none());

        // Rename via stable NTFS file_id emits `renamed` with `previous_path`.
        fs::rename(folder.join("todo.md"), folder.join("tasks.md")).unwrap();
        platform.set_file_id("tasks.md", "ntfs-id-1");
        platform.advance_ms(600_000);
        engine.scan_all();
        // Advance past the 5-minute window close for the rename event.
        platform.advance_ms(300_000);
        let mut new_rules = engine.supported_list().clone();
        new_rules.ruleset_version += 1;
        engine.set_supported_list(new_rules);
        let d_ren = engine.next_delivery(false).unwrap();
        assert_eq!(d_ren.events[0].verb, ActivityVerb::Renamed);
        assert!(d_ren.content_files.is_empty());
        assert_eq!(d_ren.events[0].rel_path, "tasks.md");
        assert_eq!(d_ren.events[0].previous_path.as_deref(), Some("todo.md"));
        engine.record_outcome(&d_ren, DeliveryOutcome::Delivered);

        // Turn off drops declarations and stops scanning.
        assert!(engine.turn_off_folder(&id));
        assert!(engine.declared_folders(false).is_empty());

        // Turn back on & confirm, then restart_setup (Principle 9) resets to SettingUp.
        assert!(engine.turn_on_folder(&id));
        engine.confirm_folder(&id, Span::Nothing).unwrap();
        engine.restart_setup();
        assert_eq!(engine.folders()[0].mode, FolderMode::SettingUp);
        assert!(engine.declared_folders(false).is_empty());
    }

    /// A folder that is on, with `text` in `a.md` already in the journal.
    struct NoteFolder {
        tmp: tempfile::TempDir,
        folder: PathBuf,
        platform: Arc<FakePlatform>,
        ids: u32,
        engine: Engine,
    }

    impl NoteFolder {
        fn new(text: &str) -> Self {
            let tmp = tempfile::tempdir().unwrap();
            let folder = tmp.path().join("Notes");
            fs::create_dir_all(&folder).unwrap();
            let platform = FakePlatform::new(1_795_689_610_000, 0, tmp.path().to_path_buf());
            let mut engine = Engine::open(tmp.path().join("state"), platform.clone());
            let id = engine.begin_setup(&folder, None).unwrap();
            engine.confirm_folder(&id, Span::Nothing).unwrap();
            let mut this = Self {
                tmp,
                folder,
                platform,
                ids: 0,
                engine,
            };
            this.save("a.md", text);
            assert_eq!(this.take(), [sent("added", "a.md", Some(text))]);
            this
        }

        /// Save a file now, then look once it has settled.
        fn save(&mut self, name: &str, text: &str) {
            self.save_at(name, text, self.platform.now_ms());
        }

        fn save_at(&mut self, name: &str, text: &str, ms: i64) {
            if !self.folder.join(name).exists() {
                self.ids += 1;
                self.platform.set_file_id(name, &format!("id-{}", self.ids));
            }
            self.write(name, text, ms);
            self.look();
        }

        fn write(&self, name: &str, text: impl AsRef<[u8]>, ms: i64) {
            let path = self.folder.join(name);
            fs::write(&path, text).unwrap();
            let at = std::time::UNIX_EPOCH + std::time::Duration::from_millis(ms as u64);
            let file = fs::File::options().write(true).open(path).unwrap();
            file.set_modified(at).unwrap();
        }

        fn rename(&self, from: &str, to: &str) {
            fs::rename(self.folder.join(from), self.folder.join(to)).unwrap();
            let id = self.platform.file_ids.lock().unwrap().remove(from).unwrap();
            self.platform.set_file_id(to, &id);
        }

        fn look(&mut self) {
            self.platform.advance_ms(5_000);
            self.engine.scan_all();
        }

        fn next_window(&self) {
            self.platform.advance_ms(310_000);
        }

        fn reopen(&mut self) {
            self.engine = Engine::open(self.tmp.path().join("state"), self.platform.clone());
        }

        /// Leave other changes waiting, as an earlier version could, and start again.
        fn change_waiting(&mut self, change: impl FnOnce(&mut Vec<PendingEvent>)) {
            let mut pending = self.engine.folders()[0].pending.clone();
            change(&mut pending);
            self.change_list(|folder| {
                folder["pending"] = serde_json::to_value(pending).unwrap();
            });
        }

        /// Start again with a list that doesn't say what bytes a file had.
        fn forget_bytes(&mut self, name: &str) {
            self.change_list(|folder| {
                folder["files"][name]["content_hash"] = serde_json::Value::Null;
            });
        }

        /// Change the saved folder, as an earlier version could, and start again.
        fn change_list(&mut self, change: impl FnOnce(&mut serde_json::Value)) {
            let path = self.tmp.path().join("state/ledger.json");
            let mut ledger: serde_json::Value =
                serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            change(&mut ledger["folders"][0]);
            fs::write(&path, ledger.to_string()).unwrap();
            self.reopen();
        }

        /// Everything that goes once the current window closes, in order.
        fn take(&mut self) -> Vec<Sent> {
            self.next_window();
            let mut out = Vec::new();
            while let Some(segment) = self.engine.next_delivery(false) {
                stage_delivery(&segment, &*self.platform).unwrap();
                out.extend(segment.events.iter().map(|ev| {
                    let name = match ev.previous_path.as_deref() {
                        Some(from) => format!("{from} -> {}", ev.rel_path),
                        None => ev.rel_path.clone(),
                    };
                    sent(ev.verb.as_str(), &name, ev.note_payload.as_deref())
                }));
                self.engine
                    .record_outcome(&segment, DeliveryOutcome::Delivered);
            }
            out
        }
    }

    type Sent = (String, String, Option<String>);

    fn sent(verb: &str, name: &str, text: Option<&str>) -> Sent {
        (verb.into(), name.into(), text.map(str::to_owned))
    }

    #[test]
    fn bringing_in_older_files_keeps_a_paused_folder_paused_and_an_off_one_off() {
        let mut f = NoteFolder::new("A");
        let id = f.engine.folders()[0].id.clone();
        f.platform.set_file_id("old.md", "id-old");
        f.write("old.md", "old", f.platform.now_ms() - 60 * 86_400_000);
        f.engine.confirm_folder(&id, Span::ThirtyDays).unwrap();
        assert!(f.take().is_empty());
        assert!(f.engine.pause_folder(&id));
        f.platform.reset_walk_probe_counts();
        f.engine.confirm_folder(&id, Span::All).unwrap();
        assert!(f.platform.zone_read_count() > 0);
        assert_eq!(f.engine.folders()[0].mode, FolderMode::Paused);
        f.save("new.md", "new");
        assert!(f.take().is_empty());
        f.reopen();
        assert!(f.engine.resume_folder(&id));
        let mut went = f.take();
        went.sort();
        assert_eq!(
            went,
            [
                sent("added", "new.md", Some("new")),
                sent("added", "old.md", Some("old")),
            ]
        );
        assert!(f.engine.turn_off_folder(&id));
        f.platform.reset_walk_probe_counts();
        assert!(f.engine.confirm_folder(&id, Span::All).is_err());
        assert_eq!(f.platform.zone_read_count(), 0);
        assert_eq!(f.engine.folders()[0].mode, FolderMode::Off);
        assert!(f.take().is_empty());
    }

    #[test]
    fn a_note_renamed_and_edited_before_the_next_look_sends_its_new_text() {
        let mut f = NoteFolder::new("one\n");
        f.save("plain.md", "same\n");
        f.take();

        f.platform.opened_paths.lock().unwrap().clear();
        f.rename("a.md", "b.md");
        f.rename("plain.md", "moved.md");
        f.save("b.md", "one\ntwo\n");
        let opened = f.platform.opened_paths.lock().unwrap().clone();
        let edited = classify::normalize_path(&f.folder.join("b.md"));
        assert_eq!(
            Vec::from_iter(opened),
            [edited],
            "only the edited note is read"
        );
        f.reopen();
        f.look();
        f.next_window();
        let segment = f.engine.next_delivery(false).unwrap();
        let (_, parts) = stage_delivery(&segment, &*f.platform).unwrap();
        let lines: Vec<serde_json::Value> = std::str::from_utf8(&parts[0].bytes)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0]["event"], "renamed");
        assert_eq!(lines[0]["previous_path"], "a.md");
        assert_eq!(lines[0]["path"], "b.md");
        assert_eq!(lines[0]["part"], parts[1].filename.as_str());
        assert_eq!(parts[1].bytes, b"one\ntwo\n");
        assert_eq!(lines[1]["previous_path"], "plain.md");
        assert!(lines[1]["part"].is_null(), "a plain rename carries no text");
        f.engine
            .record_outcome(&segment, DeliveryOutcome::Delivered);

        f.reopen();
        f.look();
        assert_eq!(f.take(), []);
        f.save("b.md", "one\ntwo\nthree\n");
        assert_eq!(
            f.take(),
            [sent("edited", "b.md", Some("one\ntwo\nthree\n"))]
        );
    }

    #[test]
    fn a_waiting_edit_goes_with_the_note_when_it_is_renamed() {
        let mut f = NoteFolder::new("one\n");
        f.save("a.md", "one\ntwo\n");
        f.next_window();
        let late = f.engine.next_delivery(false).unwrap();
        f.rename("a.md", "b.md");
        f.look();
        // The edit's own receipt arrives after the rename was seen.
        f.engine.record_outcome(&late, DeliveryOutcome::Delivered);
        assert_eq!(
            f.take(),
            [sent("renamed", "a.md -> b.md", Some("one\ntwo\n"))]
        );

        f.save("b.md", "three\n");
        f.next_window();
        f.rename("b.md", "c.md");
        f.look();
        assert_eq!(f.take(), [sent("renamed", "b.md -> c.md", Some("three\n"))]);
    }

    #[test]
    fn a_rename_and_an_edit_in_one_window_both_reach_the_journal() {
        let mut f = NoteFolder::new("one\n");
        f.rename("a.md", "b.md");
        f.look();
        f.save("b.md", "two\n");
        assert_eq!(f.take(), [sent("renamed", "a.md -> b.md", Some("two\n"))]);

        // An edit in a later window goes after the rename.
        f.rename("b.md", "a.md");
        f.look();
        f.next_window();
        f.save("a.md", "2\n");
        assert_eq!(
            f.take(),
            [
                sent("renamed", "b.md -> a.md", None),
                sent("edited", "a.md", Some("2\n"))
            ]
        );
        f.rename("a.md", "b.md");
        f.save("b.md", "two\n");
        f.take();

        // Taking the edit back leaves the rename.
        f.rename("b.md", "c.md");
        f.look();
        f.save("c.md", "three\n");
        f.save("c.md", "two\n");
        assert_eq!(f.take(), [sent("renamed", "b.md -> c.md", None)]);
    }

    #[test]
    fn what_happens_at_the_old_name_stays_in_order_with_a_rename() {
        // Something new at the old name, then an edit at the new one.
        let mut f = NoteFolder::new("one\n");
        f.rename("a.md", "b.md");
        f.look();
        f.save("a.md", "new\n");
        f.next_window();
        f.save("b.md", "two\n");
        assert_eq!(
            f.take(),
            [
                sent("renamed", "a.md -> b.md", None),
                sent("added", "a.md", Some("new\n")),
                sent("edited", "b.md", Some("two\n"))
            ]
        );

        // Renamed away and back: only new text is news.
        f.rename("b.md", "c.md");
        f.look();
        f.rename("c.md", "b.md");
        f.look();
        assert_eq!(f.take(), []);

        // Renamed, then gone before that went: the journal knows the old name.
        f.rename("b.md", "c.md");
        f.look();
        fs::remove_file(f.folder.join("c.md")).unwrap();
        f.look();
        assert_eq!(f.take(), [sent("removed", "b.md", None)]);

        // Gone, back and renamed before any of it went.
        fs::remove_file(f.folder.join("a.md")).unwrap();
        f.look();
        f.save("a.md", "back\n");
        f.rename("a.md", "d.md");
        f.look();
        assert_eq!(
            f.take(),
            [
                sent("removed", "a.md", None),
                sent("added", "d.md", Some("back\n"))
            ]
        );
    }

    #[test]
    fn two_notes_that_swap_names_both_keep_their_text() {
        let mut f = NoteFolder::new("one\n");
        f.save("c.md", "three\n");
        f.take();
        for (from, to) in [("a.md", "tmp.md"), ("c.md", "a.md"), ("tmp.md", "c.md")] {
            f.rename(from, to);
            f.look();
        }
        f.save("c.md", "one, edited\n");
        f.save("a.md", "three, edited\n");
        assert_eq!(
            f.take(),
            [
                sent("renamed", "a.md -> c.md", None),
                sent("renamed", "c.md -> a.md", Some("three, edited\n")),
                sent("edited", "c.md", Some("one, edited\n"))
            ]
        );
    }

    #[test]
    fn a_note_renamed_onto_a_deleted_one_goes_after_that_removal() {
        for edited_first in [true, false] {
            let mut f = NoteFolder::new("one\n");
            f.save("c.md", "three\n");
            f.take();
            f.rename("a.md", "b.md");
            f.look();
            if edited_first {
                f.save("b.md", "one, edited\n");
            }
            fs::remove_file(f.folder.join("c.md")).unwrap();
            f.look();
            f.next_window();
            f.rename("b.md", "c.md");
            f.look();
            if !edited_first {
                f.save("c.md", "one, edited\n");
            }
            assert_eq!(
                f.take(),
                [
                    sent("renamed", "a.md -> c.md", None),
                    sent("removed", "c.md", None),
                    sent("edited", "c.md", Some("one, edited\n"))
                ]
            );
        }
    }

    #[test]
    fn a_new_note_renamed_onto_a_name_just_left_ends_there() {
        for in_a_later_window in [false, true] {
            let mut f = NoteFolder::new("one\n");
            f.save("n.md", "new\n");
            if in_a_later_window {
                f.next_window();
            }
            fs::remove_file(f.folder.join("a.md")).unwrap();
            f.look();
            f.rename("n.md", "a.md");
            f.look();
            assert_eq!(
                f.take(),
                [
                    sent("removed", "a.md", None),
                    sent("added", "a.md", Some("new\n"))
                ]
            );
        }

        let mut f = NoteFolder::new("one\n");
        f.save("n.md", "new\n");
        f.save("a.md", "one, edited\n");
        f.rename("a.md", "aside.md");
        f.look();
        f.rename("n.md", "a.md");
        f.look();
        assert_eq!(
            f.take(),
            [
                sent("renamed", "a.md -> aside.md", Some("one, edited\n")),
                sent("added", "a.md", Some("new\n"))
            ]
        );
    }

    #[test]
    fn a_deleted_note_stays_deleted_whatever_had_its_name_since() {
        let mut f = NoteFolder::new("one\n");
        fs::remove_file(f.folder.join("a.md")).unwrap();
        f.look();
        f.save("a.md", "new\n");
        f.save("a.md", "new, edited\n");
        fs::remove_file(f.folder.join("a.md")).unwrap();
        f.look();
        assert_eq!(f.take(), [sent("removed", "a.md", None)]);

        // Another note's edit and undo at that name.
        let mut f = NoteFolder::new("one\n");
        f.save("c.md", "three\n");
        f.take();
        fs::remove_file(f.folder.join("c.md")).unwrap();
        f.look();
        f.rename("a.md", "c.md");
        f.look();
        f.save("c.md", "one, edited\n");
        f.save("c.md", "one\n");
        assert_eq!(
            f.take(),
            [
                sent("removed", "c.md", None),
                sent("renamed", "a.md -> c.md", None)
            ]
        );

        // Renamed, then deleted while something else is at the old name.
        for older_copy in [false, true] {
            let mut f = NoteFolder::new("one\n");
            let saved = f.platform.now_ms();
            f.rename("a.md", "b.md");
            f.look();
            fs::remove_file(f.folder.join("b.md")).unwrap();
            let ms = if older_copy {
                saved
            } else {
                f.platform.now_ms()
            };
            f.save_at("a.md", "other\n", ms);
            if !older_copy {
                fs::remove_file(f.folder.join("a.md")).unwrap();
                f.look();
            }
            let mut expected = vec![sent("removed", "a.md", None)];
            if older_copy {
                expected.push(sent("added", "a.md", Some("other\n")));
            }
            assert_eq!(f.take(), expected);
        }
    }

    #[test]
    fn a_rename_an_earlier_version_left_behind_holds_nothing() {
        for renamed_on in [false, true] {
            let mut f = NoteFolder::new("one\n");
            if renamed_on {
                f.rename("a.md", "c.md");
                f.look();
                f.take();
            }
            // It stayed at `b.md`, a name the note had only for a moment.
            let path = f.tmp.path().join("state/ledger.json");
            let mut ledger: serde_json::Value =
                serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            let left = serde_json::json!({
                "id": "left", "rel_path": "b.md", "previous_path": "a.md", "verb": "renamed",
                "kind": "note", "delivery": "metadata_only", "event_ms": 1_795_689_930_000_i64,
                "observed_ms": 1_795_689_930_000_i64, "offset_s": 0,
                "window": {"day": "20261126", "segment": "104500_300"},
                "window_end_ms": 1_795_690_200_000_i64,
                "metadata": {
                    "size_bytes": 4, "modified_ms": 1_795_689_610_000_i64,
                    "extension": "md", "mime": "text/markdown",
                },
                "note_is_diff": false, "is_revision": false, "backfill": false,
                "content_refused": false, "tries": 0,
            });
            ledger["folders"][0]["pending"]
                .as_array_mut()
                .unwrap()
                .push(left);
            fs::write(&path, ledger.to_string()).unwrap();
            f.platform.advance_ms(600_000);
            f.reopen();
            assert_eq!(f.engine.folders()[0].pending.len(), 1);

            f.save("a.md", "two\n");
            let verb = if renamed_on { "added" } else { "edited" };
            assert_eq!(f.take(), [sent(verb, "a.md", Some("two\n"))]);
            fs::remove_file(f.folder.join("a.md")).unwrap();
            f.look();
            assert_eq!(f.take(), [sent("removed", "a.md", None)]);
            assert_eq!(f.engine.folders()[0].pending.len(), 0);
        }
    }

    #[test]
    fn a_change_sent_without_an_answer_is_followed_not_rewritten() {
        // An undone edit: the journal may have it, so the text goes again.
        let mut f = NoteFolder::new("one\n");
        f.save("a.md", "two\n");
        let later = f.platform.now_ms() + 1_000;
        f.next_window();
        let segment = f.engine.next_delivery(false).unwrap();
        f.engine.record_outcome(&segment, DeliveryOutcome::Hold);
        f.save_at("a.md", "one\n", later);
        assert_eq!(f.take(), [sent("edited", "a.md", Some("one\n"))]);

        // A rename with its text: a later edit gets its own line.
        f.rename("a.md", "b.md");
        f.save("b.md", "two\n");
        f.save("a.md", "new\n");
        let later = f.platform.now_ms() + 1_000;
        f.next_window();
        let segment = f.engine.next_delivery(false).unwrap();
        f.engine.record_outcome(&segment, DeliveryOutcome::Hold);
        f.save_at("b.md", "three\n", later);
        assert_eq!(
            f.take(),
            [
                sent("renamed", "a.md -> b.md", Some("two\n")),
                sent("added", "a.md", Some("new\n")),
                sent("edited", "b.md", Some("three\n")),
            ]
        );
    }

    #[test]
    fn an_unanswered_change_is_undone_after_a_rename_or_another_edit() {
        // The journal may have "two", so what replaces it has to say so.
        for renamed in [true, false] {
            let mut f = NoteFolder::new("one\n");
            f.save("a.md", "two\n");
            let later = f.platform.now_ms() + 1_000;
            f.next_window();
            let segment = f.engine.next_delivery(false).unwrap();
            f.engine.record_outcome(&segment, DeliveryOutcome::Hold);
            let name = if renamed {
                f.rename("a.md", "b.md");
                f.look();
                f.save("b.md", "one\n");
                "b.md"
            } else {
                f.save_at("a.md", "three\n", later);
                f.save_at("a.md", "one\n", later + 1_000);
                "a.md"
            };
            let taken = f.take();
            assert_eq!(taken.last(), Some(&sent("edited", name, Some("one\n"))));
        }
    }

    #[test]
    fn import_progress_finishes_when_a_waiting_note_is_renamed() {
        let mut f = NoteFolder::new("one\n");
        // It is the only note left to bring in.
        fs::remove_file(f.folder.join("a.md")).unwrap();
        f.look();
        f.take();
        f.write("old.md", "old\n", f.platform.now_ms() - 86_400_000);
        f.platform.set_file_id("old.md", "id-old");
        f.engine.restart_setup();
        let id = f.engine.folders()[0].id.clone();
        f.engine.confirm_folder(&id, Span::All).unwrap();
        assert!(f.engine.folders()[0].backfill_total > 0);
        f.rename("old.md", "new.md");
        f.look();
        assert_eq!(f.take(), [sent("added", "new.md", Some("old\n"))]);
        assert_eq!(f.engine.folders()[0].backfill_total, 0);
    }

    #[test]
    fn a_newer_note_an_earlier_version_sent_first_survives_the_old_ones_removal() {
        let mut f = NoteFolder::new("one\n");
        f.rename("a.md", "b.md");
        f.look();
        f.next_window();
        f.save("a.md", "new\n");
        let path = f.tmp.path().join("state/ledger.json");
        let mut ledger: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let folder = &mut ledger["folders"][0];
        let pending = folder["pending"].as_array_mut().unwrap();
        pending.retain(|ev| ev["verb"] == "renamed");
        assert_eq!(pending.len(), 1);
        folder["files"]["a.md"]["delivered_to_journal"] = true.into();
        fs::write(&path, ledger.to_string()).unwrap();
        f.reopen();
        fs::remove_file(f.folder.join("b.md")).unwrap();
        f.look();
        assert_eq!(f.take(), []);
    }

    #[test]
    fn a_newly_paired_journal_gets_a_note_whose_rename_was_waiting() {
        for sent_before_setup in [false, true] {
            let mut f = NoteFolder::new("one\n");
            f.rename("a.md", "b.md");
            f.look();
            f.engine.restart_setup();
            if sent_before_setup {
                assert_eq!(f.take(), [sent("renamed", "a.md -> b.md", None)]);
            }
            let id = f.engine.folders()[0].id.clone();
            f.engine.confirm_folder(&id, Span::All).unwrap();
            assert_eq!(f.take(), [sent("added", "b.md", Some("one\n"))]);
        }
    }

    #[test]
    fn a_new_note_at_the_old_name_waits_for_a_rename_that_is_left_out() {
        let mut f = NoteFolder::new("one\n");
        f.rename("a.md", "b.md");
        f.save("b.md", "two\n");
        f.save("a.md", "new\n");
        f.next_window();
        let aside = f.tmp.path().join("aside.md");
        fs::rename(f.folder.join("b.md"), &aside).unwrap();
        assert!(f.engine.next_delivery(false).is_none());
        fs::rename(&aside, f.folder.join("b.md")).unwrap();
        assert_eq!(
            f.take(),
            [
                sent("renamed", "a.md -> b.md", Some("two\n")),
                sent("added", "a.md", Some("new\n"))
            ]
        );

        // An earlier removal that has to try again holds the two after it.
        fs::remove_file(f.folder.join("b.md")).unwrap();
        f.look();
        f.next_window();
        for step in [30_000, 120_000, 600_000, 0] {
            let removal = f.engine.next_delivery(false).unwrap();
            f.engine.record_outcome(&removal, DeliveryOutcome::Hold);
            f.platform.advance_ms(step);
        }
        f.rename("a.md", "b.md");
        f.look();
        f.save("a.md", "newer\n");
        f.next_window();
        assert!(f.engine.next_delivery(false).is_none());
        f.platform.advance_ms(1_800_000);
        assert_eq!(
            f.take(),
            [
                sent("removed", "b.md", None),
                sent("renamed", "a.md -> b.md", None),
                sent("added", "a.md", Some("newer\n"))
            ]
        );
    }

    #[test]
    fn a_note_renamed_after_the_look_still_sends_its_waiting_edit() {
        let mut f = NoteFolder::new("one\n");
        f.save("a.md", "two\n");
        f.next_window();
        f.rename("a.md", "b.md");
        assert!(f.engine.next_delivery(false).is_none());
        f.look();
        assert_eq!(f.take(), [sent("renamed", "a.md -> b.md", Some("two\n"))]);
    }

    #[test]
    fn a_details_only_file_renamed_and_edited_keeps_its_rename() {
        let mut f = NoteFolder::new("one\n");
        f.save("a.zip", "zip");
        f.take();
        f.rename("a.zip", "b.zip");
        f.save("b.zip", "zip, longer");
        assert_eq!(
            f.take(),
            [
                sent("edited", "b.zip", None),
                sent("renamed", "a.zip -> b.zip", None)
            ]
        );
    }

    #[test]
    fn a_renamed_note_still_being_written_is_not_a_removal() {
        let mut f = NoteFolder::new("one\n");
        f.rename("a.md", "b.md");
        f.write("b.md", "two\n", f.platform.now_ms());
        f.engine.scan_all();
        f.look();
        assert_eq!(f.take(), [sent("renamed", "a.md -> b.md", Some("two\n"))]);
    }

    #[test]
    fn a_delivered_document_renamed_and_edited_keeps_its_one_hour_wait() {
        let mut f = NoteFolder::new("one\n");
        f.save("draft.pdf", "%PDF-1.4 v1");
        f.take();
        f.rename("draft.pdf", "final.pdf");
        f.save("final.pdf", "%PDF-1.4 v2");
        assert_eq!(f.take(), [sent("renamed", "draft.pdf -> final.pdf", None)]);
        f.platform.advance_ms(60 * 60 * 1000);
        f.look();
        assert_eq!(f.take(), [sent("revised", "final.pdf", None)]);

        // A revision already waiting follows its document.
        f.save("final.pdf", "%PDF-1.4 v3");
        f.platform.advance_ms(65 * 60 * 1000);
        f.look();
        f.rename("final.pdf", "sent.pdf");
        f.look();
        assert_eq!(
            f.take(),
            [
                sent("renamed", "final.pdf -> sent.pdf", None),
                sent("revised", "sent.pdf", None)
            ]
        );
    }

    #[test]
    fn note_edits_compare_lines_and_keep_the_full_text() {
        for (before, after, changed) in [
            ("", "\n", true),
            ("a", "", true),
            ("a", "a\n", false),
            ("a\n", "a\n\n", true),
            ("a\nb\n", "a\r\nb\r\n", false),
            ("a\n", "a\r", true),
            ("café\n", "cafe\u{301}\r\n", true),
            (&"x\n".repeat(501), &"y\n".repeat(501), true),
        ] {
            let mut f = NoteFolder::new(before);
            f.save("a.md", after);
            if changed {
                assert_eq!(f.take(), [sent("edited", "a.md", Some(after))]);
            } else {
                assert_eq!(f.take(), []);
            }
        }
    }

    #[test]
    fn only_an_undo_in_the_same_window_can_drop_the_restored_lines() {
        let mut f = NoteFolder::new("A\n");
        f.save("a.md", "B\n");
        f.save("a.md", "A\r\n");
        assert_eq!(f.take(), []);

        f.save("a.md", "B\n");
        f.next_window();
        f.save("a.md", "A\r\n");
        f.reopen();
        assert_eq!(
            f.take(),
            [
                sent("edited", "a.md", Some("B\n")),
                sent("edited", "a.md", Some("A\r\n"))
            ]
        );
    }

    #[test]
    fn an_edit_undone_in_a_later_window_ends_on_the_restored_text() {
        let mut f = NoteFolder::new("A\n");
        // Undone in the same window: nothing to say.
        f.save("a.md", "B\n");
        f.save("a.md", "A\n");
        assert_eq!(f.take(), []);

        f.save("a.md", "B\n");
        f.next_window();
        f.save("a.md", "A\n");
        f.save("other.md", "newest\n");
        f.reopen();
        f.next_window();

        // The edit is waiting to try again: its undo waits with it, others go on.
        let newest = f.engine.next_delivery(false).unwrap();
        assert_eq!(newest.events.len(), 1);
        assert_eq!(newest.events[0].rel_path, "other.md");
        f.engine.record_outcome(&newest, DeliveryOutcome::Delivered);
        let edit = f.engine.next_delivery(false).unwrap();
        assert_eq!(edit.events[0].note_payload.as_deref(), Some("B\n"));
        f.engine.record_outcome(&edit, DeliveryOutcome::Hold);
        assert!(f.engine.next_delivery(false).is_none());

        assert_eq!(
            f.take(),
            [
                sent("edited", "a.md", Some("B\n")),
                sent("edited", "a.md", Some("A\n"))
            ]
        );
        f.reopen();
        f.look();
        assert_eq!(f.take(), []);
    }

    #[test]
    fn a_note_in_a_window_that_keeps_failing_goes_on_its_own_in_order() {
        let mut f = NoteFolder::new("A\n");
        f.save("a.md", "B\n");
        f.save("bad.pdf", "%PDF-1.4");
        f.next_window();
        f.save("a.md", "A\n");
        f.next_window();
        for step in [30_000, 120_000, 600_000, 1_800_000] {
            let both = f.engine.next_delivery(false).unwrap();
            assert_eq!(both.events.len(), 2);
            f.engine.record_outcome(&both, DeliveryOutcome::Hold);
            assert!(f.engine.next_delivery(false).is_none(), "the undo waits");
            f.platform.advance_ms(step);
        }
        for text in ["B\n", "A\n"] {
            let alone = f.engine.next_delivery(false).unwrap();
            assert_eq!(alone.events.len(), 1);
            assert_eq!(alone.events[0].note_payload.as_deref(), Some(text));
            f.engine.record_outcome(&alone, DeliveryOutcome::Delivered);
        }
        assert_eq!(f.take(), [sent("added", "bad.pdf", None)]);
    }

    #[test]
    fn a_new_note_isnt_held_by_a_failing_window_two_changes_back() {
        let mut f = NoteFolder::new("one\n");
        f.save("c.md", "three\n");
        f.take();
        f.save("bad.pdf", "%PDF-1.4");
        fs::remove_file(f.folder.join("c.md")).unwrap();
        f.look();
        f.rename("a.md", "c.md");
        f.look();
        f.next_window();
        f.save("a.md", "new\n");
        f.next_window();
        for step in [30_000, 120_000, 600_000, 1_800_000] {
            let all = f.engine.next_delivery(false).unwrap();
            assert_eq!(all.events.len(), 3);
            f.engine.record_outcome(&all, DeliveryOutcome::Hold);
            f.platform.advance_ms(step);
        }
        let mut names = Vec::new();
        while let Some(segment) = f.engine.next_delivery(false) {
            let is_bad = segment.events.iter().any(|ev| ev.rel_path == "bad.pdf");
            names.extend(segment.events.iter().map(|ev| ev.rel_path.clone()));
            let outcome = if is_bad {
                DeliveryOutcome::Hold
            } else {
                DeliveryOutcome::Delivered
            };
            f.engine.record_outcome(&segment, outcome);
        }
        assert_eq!(names, ["c.md", "c.md", "a.md", "bad.pdf"]);
    }

    #[test]
    fn an_older_copy_put_back_is_newer_than_what_the_journal_has() {
        let mut f = NoteFolder::new("A\n");
        let first = f.platform.now_ms() - 60_000;
        f.save("a.md", "B\n");
        f.take();
        let second = f.platform.now_ms() - 300_000;
        for (text, ms) in [("A\n", first), ("B\n", second)] {
            // A list saved by an earlier version has no time for the last change.
            let path = f.tmp.path().join("state/ledger.json");
            let mut list: serde_json::Value =
                serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            let note = list["folders"][0]["files"]["a.md"].as_object_mut().unwrap();
            let held = note["last_note_ms"].as_i64().unwrap();
            if text == "A\n" {
                note.remove("last_note_ms");
                fs::write(&path, serde_json::to_vec(&list).unwrap()).unwrap();
                f.reopen();
            }
            f.save_at("a.md", text, ms);
            f.next_window();
            let segment = f.engine.next_delivery(false).unwrap();
            assert_eq!(segment.events[0].note_payload.as_deref(), Some(text));
            assert!(segment.events[0].event_ms > held);
            assert_eq!(
                stamp::Stamp::new(segment.events[0].event_ms, 0).window(),
                segment.window
            );
            f.engine
                .record_outcome(&segment, DeliveryOutcome::Delivered);
        }

        // Moved out and back with its own time, before its removal has gone.
        let aside = f.tmp.path().join("aside.md");
        fs::rename(f.folder.join("a.md"), &aside).unwrap();
        f.look();
        fs::rename(&aside, f.folder.join("a.md")).unwrap();
        f.look();
        assert_eq!(
            f.take(),
            [
                sent("removed", "a.md", None),
                sent("added", "a.md", Some("B\n"))
            ]
        );
    }

    #[test]
    fn a_restored_copy_with_an_older_file_time_goes_after_the_edit_it_undoes() {
        let mut f = NoteFolder::new("A\n");
        let saved = f.platform.now_ms();
        f.next_window();
        f.save("a.md", "B\n");
        f.next_window();
        f.save_at("a.md", "A\n", saved);
        f.next_window();
        let edit = f.engine.next_delivery(false).unwrap();
        f.engine.record_outcome(&edit, DeliveryOutcome::Delivered);
        let restored = f.engine.next_delivery(false).unwrap();
        assert_eq!(edit.events[0].note_payload.as_deref(), Some("B\n"));
        assert_eq!(restored.events[0].note_payload.as_deref(), Some("A\n"));
        assert!(restored.events[0].event_ms > edit.events[0].event_ms);
    }

    #[test]
    fn a_note_put_back_with_its_old_time_is_a_new_change() {
        // Gone by removal, by a rename with other text, and as a document.
        for (case, back_on) in [(0, false), (0, true), (1, false), (1, true), (2, false)] {
            let mut f = NoteFolder::new("one\n");
            let id = f.engine.folders()[0].id.clone();
            if case == 2 {
                f.save("a.md", &long_note(2));
                f.platform.advance_ms(3_700_000);
                f.look();
                f.take();
            }
            let first_ms = f.engine.folders()[0].files["a.md"].mtime_ns / 1_000_000;
            if case == 1 {
                f.rename("a.md", "b.md");
                f.save("b.md", "one\ntwo\n");
            } else {
                fs::remove_file(f.folder.join("a.md")).unwrap();
                f.look();
            }
            assert_eq!(f.take().len(), 1);
            if back_on {
                f.engine.turn_off_folder(&id);
                f.engine.turn_on_folder(&id);
            }
            f.reopen();
            f.write("a.md", "one\n", i64::try_from(first_ms).unwrap());
            let now_ms = f.platform.now_ms();
            if back_on {
                f.engine.confirm_folder(&id, Span::All).unwrap();
            }
            f.look();
            let waiting = &f.engine.folders()[0].pending;
            let back = waiting.iter().find(|ev| ev.rel_path == "a.md").unwrap();
            assert!(back.event_ms >= now_ms, "case {case} back on {back_on}");
            assert!(
                f.take().contains(&sent("added", "a.md", Some("one\n"))),
                "case {case} back on {back_on}"
            );
            assert!(!f.engine.folders()[0].left_names.contains_key("a.md"));
        }
    }

    #[test]
    fn text_an_earlier_version_left_at_a_notes_old_name_still_goes() {
        let mut f = NoteFolder::new("one\n");
        f.save("a.md", "one\ntwo\n");
        let edit = f.engine.folders()[0].pending.clone();
        f.rename("a.md", "b.md");
        f.look();
        f.change_waiting(|pending| {
            for ev in pending.iter_mut() {
                ev.delivery = DeliveryMode::MetadataOnly;
                ev.content_hash = None;
                ev.note_payload = None;
            }
            pending.splice(0..0, edit);
        });
        f.look();
        let whole = sent("renamed", "a.md -> b.md", Some("one\ntwo\n"));
        assert_eq!(f.take(), [whole]);
        assert!(f.engine.folders()[0].pending.is_empty());
    }

    /// Enough prose to count as a document once it has two levels of heading.
    fn long_note(headings: usize) -> String {
        let mut text = "# Part one\n".to_owned();
        for n in 0..180 {
            text +=
                &format!("This is an ordinary sentence of prose, number {n}, in a long note.\n");
        }
        text + if headings > 1 { "## Part two\n" } else { "" }
    }

    #[test]
    fn a_note_that_was_a_document_for_a_while_holds_nothing() {
        // Sent before, and a document until it is undone.
        let mut f = NoteFolder::new("one\n");
        f.save("a.md", &long_note(1));
        f.take();
        f.save("a.md", &long_note(2));
        assert_eq!(f.engine.folders()[0].files["a.md"].kind, FileKind::Document);
        assert_eq!(f.take(), []);
        f.save("a.md", &long_note(1));
        f.platform.advance_ms(3_700_000);
        f.look();
        f.save("other.md", "other\n");
        assert_eq!(f.take(), [sent("added", "other.md", Some("other\n"))]);
        assert!(f.engine.folders()[0].pending.is_empty());

        // Never sent, and cut short in a later window.
        f.save("draft.md", &long_note(2));
        f.save("beside.md", "beside\n");
        f.next_window();
        f.save("draft.md", "short\n");
        assert_eq!(
            f.take(),
            [
                sent("added", "draft.md", Some("short\n")),
                sent("added", "beside.md", Some("beside\n"))
            ]
        );

        // An earlier version left the document's change waiting, in one case marked as
        // the note that the file is now.
        for (name, kind) in [("c.md", FileKind::Document), ("d.md", FileKind::Note)] {
            let beside = format!("beside {name}\n");
            f.save(name, &long_note(2));
            f.save("beside.md", &beside);
            let mut left = f.engine.folders()[0].pending.clone();
            for ev in left.iter_mut().filter(|ev| ev.rel_path == name) {
                ev.kind = kind;
            }
            f.next_window();
            f.save(name, "short\n");
            f.change_waiting(|pending| {
                pending.retain(|ev| ev.rel_path == name);
                pending.extend(left);
            });
            assert_eq!(
                f.take(),
                [
                    sent("added", name, Some("short\n")),
                    sent("edited", "beside.md", Some(&beside))
                ]
            );
        }
    }

    #[cfg(unix)]
    #[allow(clippy::join_absolute_paths)] // The name only looks like one here.
    #[test]
    fn files_on_a_disk_that_is_out_arent_taken_for_deleted_or_renamed() {
        let mut f = NoteFolder::new("one\n");
        // A link named as Windows names a disk mounted in a folder, and a plain one.
        // Both dangle while what they lead to is out.
        let names = [("card", r"\\?\Volume{1}"), ("plain", r"\plain")];
        for (link, name) in names {
            fs::create_dir(f.folder.join(name)).unwrap();
            std::os::unix::fs::symlink(name, f.folder.join(link)).unwrap();
        }
        let notes = ["card/kept.md", "card/gone.md", "plain/a.md", "beside.md"];
        for name in notes {
            f.save(name, name);
        }
        assert_eq!(f.take().len(), notes.len());

        for (link, name) in names {
            fs::rename(f.folder.join(name), f.tmp.path().join(link)).unwrap();
        }
        fs::remove_file(f.folder.join("beside.md")).unwrap();
        f.save("copy.md", "card/kept.md");
        let mut went = f.take();
        went.sort();
        assert_eq!(
            went,
            [
                sent("added", "copy.md", Some("card/kept.md")),
                sent("removed", "beside.md", None),
                sent("removed", "plain/a.md", None)
            ]
        );

        fs::rename(f.tmp.path().join("card"), f.folder.join(names[0].1)).unwrap();
        fs::remove_file(f.folder.join("card/gone.md")).unwrap();
        f.look();
        assert_eq!(f.take(), [sent("removed", "card/gone.md", None)]);
    }

    /// Bytes no note can have.
    const NOT_TEXT: &[u8] = b"\xff\xfe not utf-8";

    #[test]
    fn a_waiting_document_that_can_only_go_as_details_holds_nothing() {
        for (was_sent, takes_other) in [(false, true), (true, true), (false, false)] {
            let mut f = NoteFolder::new("one\n");
            let id = f.engine.folders()[0].id.clone();
            let kinds = FolderKinds {
                other: takes_other,
                ..FolderKinds::default()
            };
            f.engine.set_kinds(&id, kinds);
            f.save("essay.md", &long_note(2));
            if was_sent {
                f.take();
                f.save("essay.md", &(long_note(2) + "more\n"));
                f.platform.advance_ms(3_700_000);
                f.look();
                assert!(f.engine.folders()[0].pending[0].is_revision);
            }
            f.save("beside.md", "beside\n");
            f.next_window();
            f.write("essay.md", NOT_TEXT, f.platform.now_ms());
            f.look();
            let mut expected = Vec::new();
            if takes_other {
                expected.push(sent("edited", "essay.md", None));
            }
            expected.push(sent("added", "beside.md", Some("beside\n")));
            assert_eq!(f.take(), expected);
            assert!(f.engine.folders()[0].pending.is_empty());
        }
    }

    #[test]
    fn a_document_edited_again_before_its_revision_goes_holds_nothing() {
        let mut f = NoteFolder::new("one\n");
        f.save("essay.md", &long_note(2));
        f.take();
        f.save("essay.md", &(long_note(2) + "more\n"));
        f.save("beside.md", "beside\n");
        f.platform.advance_ms(3_700_000);
        f.look();
        assert!(
            f.engine.folders()[0]
                .pending
                .iter()
                .any(|ev| ev.is_revision)
        );
        f.save("essay.md", &(long_note(2) + "more again\n"));
        assert_eq!(f.take(), [sent("added", "beside.md", Some("beside\n"))]);
        f.platform.advance_ms(3_700_000);
        f.look();
        assert_eq!(f.take(), [sent("revised", "essay.md", None)]);
        assert!(f.engine.folders()[0].pending.is_empty());
    }

    #[test]
    fn a_picture_edited_before_it_goes_is_sent_as_it_is_now() {
        for from_earlier_version in [false, true] {
            let mut f = NoteFolder::new("one\n");
            f.engine.set_journal_lists_folder_photos(Some(false));
            f.save("photo.png", "first");
            let first = f.engine.folders()[0].pending.clone();
            assert!(first[0].content_hash.is_some());
            f.save("beside.md", "beside\n");
            f.save("photo.png", "second, cropped");
            if from_earlier_version {
                f.change_waiting(|pending| {
                    pending.retain(|ev| ev.rel_path != "photo.png");
                    pending.extend(first);
                });
                f.engine.set_journal_lists_folder_photos(Some(false));
                f.look();
            }
            f.next_window();
            let segment = f.engine.next_delivery(false).unwrap();
            let (_, parts) = stage_delivery(&segment, &*f.platform).unwrap();
            assert!(parts.iter().any(|part| part.bytes == b"second, cropped"));
            f.engine
                .record_outcome(&segment, DeliveryOutcome::Delivered);
            assert!(f.engine.folders()[0].pending.is_empty());

            // Once sent, a later edit to it isn't.
            f.save("photo.png", "third");
            assert_eq!(f.take(), []);
        }
    }

    #[test]
    fn a_document_an_earlier_version_renamed_and_edited_at_once_still_goes() {
        for now in [long_note(2) + "more\n", "short\n".to_owned()] {
            let mut f = NoteFolder::new("one\n");
            f.save("draft.md", &long_note(2));
            f.save("beside.md", "beside\n");
            // It kept the first bytes' hash with the new size and time.
            f.rename("draft.md", "final.md");
            f.look();
            let changed_ms = f.platform.now_ms();
            f.write("final.md", &now, changed_ms);
            f.change_list(|folder| {
                let file = &mut folder["files"]["final.md"];
                file["size_bytes"] = now.len().into();
                file["mtime_ns"] = (changed_ms * 1_000_000).into();
                // A change to a file that has since gone was left too.
                let pending = folder["pending"].as_array_mut().unwrap();
                let mut gone = pending[0].clone();
                gone["id"] = "gone".into();
                gone["rel_path"] = "gone.md".into();
                pending.push(gone);
            });
            f.look();
            let text = (now.len() < 100).then_some(now.as_str());
            let mut went = f.take();
            went.sort();
            assert_eq!(
                went,
                [
                    sent("added", "beside.md", Some("beside\n")),
                    sent("added", "final.md", text)
                ]
            );
            assert!(f.engine.folders()[0].pending.is_empty());
        }
    }

    #[test]
    fn a_new_note_goes_after_the_removal_of_any_file_with_its_name() {
        for older_copy in [false, true] {
            let mut f = NoteFolder::new("one\n");
            f.write("b.md", NOT_TEXT, f.platform.now_ms());
            f.look();
            assert_eq!(f.take(), [sent("added", "b.md", None)]);
            let saved = f.platform.now_ms();
            fs::remove_file(f.folder.join("b.md")).unwrap();
            f.look();
            f.next_window();
            let saved = if older_copy {
                saved
            } else {
                f.platform.now_ms()
            };
            f.save_at("b.md", "new\n", saved);
            assert_eq!(
                f.take(),
                [
                    sent("removed", "b.md", None),
                    sent("added", "b.md", Some("new\n"))
                ]
            );
        }
    }

    #[test]
    fn a_renamed_document_cut_down_to_a_note_goes_after_its_rename() {
        let mut f = NoteFolder::new("one\n");
        f.save("draft.md", &long_note(2));
        f.take();
        f.rename("draft.md", "final.md");
        f.look();
        f.next_window();
        f.save("final.md", "short\n");
        f.next_window();
        // Only the first upload goes before the note is deleted.
        let first = f.engine.next_delivery(false).unwrap();
        assert_eq!(first.events[0].verb, ActivityVerb::Renamed);
        f.engine.record_outcome(&first, DeliveryOutcome::Delivered);
        fs::remove_file(f.folder.join("final.md")).unwrap();
        f.look();
        assert_eq!(f.take(), [sent("removed", "final.md", None)]);
    }

    #[test]
    fn only_names_a_note_can_have_are_remembered() {
        let mut f = NoteFolder::new("one\n");
        f.save("report.pdf", "%PDF");
        f.save("b.TXT", "two\n");
        f.take();
        for name in ["a.md", "b.TXT", "report.pdf"] {
            fs::remove_file(f.folder.join(name)).unwrap();
        }
        f.look();
        f.take();
        let left: Vec<_> = f.engine.folders()[0].left_names.keys().collect();
        assert_eq!(left, ["a.md", "b.TXT"]);
    }

    #[test]
    fn a_note_an_earlier_version_put_back_goes_after_its_removal() {
        for edited_since in [false, true] {
            let mut f = NoteFolder::new("one\n");
            let saved = f.platform.now_ms();
            fs::remove_file(f.folder.join("a.md")).unwrap();
            f.next_window();
            f.look();
            f.save_at("a.md", "older copy\n", saved);
            // It gave the note its own old time.
            let stamp = f.platform.stamp_at(saved);
            f.change_waiting(|pending| {
                for ev in pending {
                    if ev.verb == ActivityVerb::Added {
                        ev.event_ms = saved;
                        ev.window = stamp.window();
                        ev.window_end_ms = stamp.window_end_ms();
                    }
                }
            });
            let mut expected = vec![
                sent("removed", "a.md", None),
                sent("added", "a.md", Some("older copy\n")),
            ];
            if edited_since {
                f.next_window();
                f.save("a.md", "newer\n");
                expected.push(sent("added", "a.md", Some("newer\n")));
            }
            f.next_window();
            f.reopen();
            assert_eq!(f.take(), expected);
        }
    }

    #[test]
    fn a_document_an_earlier_version_sent_can_be_cut_back_to_the_note_it_was() {
        let mut f = NoteFolder::new("one\n");
        f.save("a.md", &long_note(2));
        f.platform.advance_ms(3_700_000);
        f.look();
        assert_eq!(f.take(), [sent("revised", "a.md", None)]);
        f.change_list(|folder| folder["files"]["a.md"]["last_note_text"] = "one\n".into());
        f.save("a.md", "one\n");
        assert_eq!(f.take().last().unwrap().2.as_deref(), Some("one\n"));
    }

    #[test]
    fn a_downloaded_document_is_still_freed_after_a_restart() {
        // What happens before the next look, and whether the file is read again then.
        for (meanwhile, is_read_again) in [
            ("nothing", false),
            ("nothing", true),
            ("turned off", false),
            ("turned off", true),
            ("in use", true),
            ("renamed", false),
            ("renamed", true),
        ] {
            let case = format!("{meanwhile}, read again: {is_read_again}");
            let mut f = NoteFolder::new("one\n");
            let id = f.engine.folders()[0].id.clone();
            let mut kinds = FolderKinds {
                notes: false,
                other: false,
                ..FolderKinds::default()
            };
            f.engine.set_kinds(&id, kinds);
            f.engine.set_downloads_from_cloud(&id, true);
            f.platform.set_file_id("essay.md", "id-essay");
            f.write("essay.md", long_note(2), f.platform.now_ms());
            let mut name = "essay.md";
            f.platform.set_placeholder(&f.folder.join(name), true);
            f.look();
            f.look();
            assert_eq!(f.engine.folders()[0].pending.len(), 1);

            f.reopen();
            if is_read_again {
                f.forget_bytes(name);
            }
            match meanwhile {
                "turned off" => {
                    kinds.documents = false;
                    f.engine.set_kinds(&id, kinds);
                }
                "in use" => {
                    f.platform.lock(Some(name));
                    f.look();
                    f.platform.lock(None);
                }
                "renamed" => {
                    f.rename(name, "moved.md");
                    name = "moved.md";
                }
                _ => {}
            }
            f.look();
            let sent: &[Sent] = if meanwhile == "turned off" {
                &[]
            } else {
                &[sent("added", name, None)]
            };
            assert_eq!(f.take(), sent, "{case}");
            f.engine.flush_cloud_releases();
            let freed = [f.folder.join(name)];
            assert_eq!(f.platform.take_released(), freed, "{case}");
        }
    }

    #[test]
    fn a_waiting_document_is_read_at_a_start_only_when_its_record_doesnt_match() {
        let mut f = NoteFolder::new("one\n");
        f.save("essay.md", &long_note(2));
        for is_read_again in [false, true] {
            f.reopen();
            if is_read_again {
                f.forget_bytes("essay.md");
            }
            f.platform.opened_paths.lock().unwrap().clear();
            f.look();
            let was_read = !f.platform.opened_paths.lock().unwrap().is_empty();
            assert_eq!(was_read, is_read_again);
        }
        assert_eq!(f.take(), [sent("added", "essay.md", None)]);
    }

    #[test]
    fn a_new_version_left_with_the_old_hash_by_an_earlier_version_still_goes() {
        let mut f = NoteFolder::new("one\n");
        f.save("paper.pdf", "a paper");
        f.take();
        f.save("paper.pdf", "a paper, revised");
        f.platform.advance_ms(3_700_000);
        f.look();
        let old = f.engine.folders()[0].files["a.md"].content_hash.clone();
        assert_eq!(f.engine.folders()[0].pending.len(), 1);
        f.change_list(|folder| {
            folder["pending"][0]["content_hash"] = old.clone().into();
            folder["files"]["paper.pdf"]["content_hash"] = old.into();
        });

        f.look();
        f.platform.advance_ms(3_700_000);
        f.look();
        assert_eq!(f.take(), [sent("revised", "paper.pdf", None)]);
    }

    fn transcript(said: &str) -> String {
        format!(
            r#"{{"version":"1.0.0","segments":[{{"startTime":0,"endTime":1,"body":"{said}"}}]}}"#
        )
    }

    #[test]
    fn a_new_transcript_in_use_at_its_first_look_goes_in_full_once_it_can_be_read() {
        for is_downloaded in [false, true] {
            let mut f = NoteFolder::new("one\n");
            let id = f.engine.folders()[0].id.clone();
            let mut rules = SupportedList::default();
            rules.transcript_extensions.insert("json".into());
            f.engine.set_supported_list(rules);
            f.engine.set_downloads_from_cloud(&id, is_downloaded);
            f.write("talk.json", transcript("Hello."), f.platform.now_ms());
            let path = f.folder.join("talk.json");
            f.platform.set_placeholder(&path, is_downloaded);
            f.platform.lock(Some("talk.json"));
            f.write("closed.json", transcript("Hi."), f.platform.now_ms());
            *f.platform.denied.lock().unwrap() = Some("closed.json".into());
            f.save("b.md", "b\n");
            let waiting = |f: &NoteFolder| {
                let waiting = &f.engine.folders()[0].pending;
                let mut waiting: Vec<_> = waiting
                    .iter()
                    .map(|ev| (ev.rel_path.clone(), ev.kind, ev.delivery))
                    .collect();
                waiting.sort_by(|a, b| a.0.cmp(&b.0));
                waiting
            };
            // The note beside it doesn't wait, nor do the details of a file that this app
            // isn't allowed to read.
            let (note, full) = (FileKind::Note, DeliveryMode::Content);
            let (other, details) = (FileKind::Other, DeliveryMode::MetadataOnly);
            assert_eq!(
                waiting(&f),
                [
                    ("b.md".into(), note, full),
                    ("closed.json".into(), other, details)
                ]
            );
            f.take();

            f.platform.lock(None);
            f.look();
            assert_eq!(
                waiting(&f),
                [("talk.json".into(), FileKind::Transcript, full)]
            );
            assert_eq!(f.take(), [sent("added", "talk.json", None)]);
            f.engine.flush_cloud_releases();
            let freed = if is_downloaded { vec![path] } else { vec![] };
            assert_eq!(f.platform.take_released(), freed);
        }
    }

    #[test]
    fn a_confirmed_revision_survives_pairing_and_today_rolling_over() {
        for confirm_first in [false, true] {
            for chat in [false, true] {
                let mut f = NoteFolder::new("A");
                let id = f.engine.folders()[0].id.clone();
                f.engine.set_kinds(
                    &id,
                    FolderKinds {
                        transcripts: false,
                        other: true,
                        ..FolderKinds::default()
                    },
                );
                let name = if chat { "b.txt" } else { "b.pdf" };
                f.save(name, "original");
                f.take();
                let until_midnight = 86_400_000 - f.platform.now_ms().rem_euclid(86_400_000);
                f.platform.advance_ms(until_midnight + 86_400_000 - 600_000);
                let edit = if chat {
                    format!("user: hello\nassistant: hi\n{}", long_note(2))
                } else {
                    "%PDF-1.4 revised".to_owned()
                };
                let saved = f.platform.now_ms();
                f.save(name, &edit);
                f.platform.advance_ms(900_000);
                f.engine.restart_setup();
                let mut rules = SupportedList::default();
                rules.transcript_extensions.insert("txt".into());
                f.engine.set_supported_list(rules);
                if confirm_first {
                    f.engine.confirm_folder(&id, Span::Nothing).unwrap();
                }
                f.look();
                assert!(f.engine.next_delivery(false).is_none());
                assert_eq!(
                    f.engine.folders()[0].files[name].pending_revision_save_ms,
                    Some(saved)
                );
                f.platform.advance_ms(2_700_000);
                f.look();
                if !confirm_first {
                    f.engine.confirm_folder(&id, Span::Nothing).unwrap();
                }
                let d = f.engine.next_delivery(false).unwrap();
                assert_eq!(d.events[0].event_ms, saved);
                let (_, parts) = stage_delivery(&d, &*f.platform).unwrap();
                if chat {
                    assert_eq!(d.events[0].kind, FileKind::Transcript);
                    assert_eq!(parts.len(), 1);
                } else {
                    assert_eq!(d.events[0].verb, ActivityVerb::Revised);
                    assert_eq!(parts[1].bytes, edit.as_bytes());
                }
                f.engine.record_outcome(&d, DeliveryOutcome::Delivered);
                assert!(f.take().is_empty());
            }
        }
    }

    #[test]
    fn the_first_list_also_applies_to_a_document_in_its_one_hour_wait() {
        for transcripts in [false, true] {
            let mut f = NoteFolder::new("A");
            let id = f.engine.folders()[0].id.clone();
            f.engine.set_kinds(
                &id,
                FolderKinds {
                    transcripts,
                    other: true,
                    ..FolderKinds::default()
                },
            );
            f.save("b.txt", "ordinary");
            f.take();
            let chat = format!("user: hello\nassistant: hi\n{}", long_note(2));
            f.save("b.txt", &chat);
            assert!(
                f.engine.folders()[0].files["b.txt"]
                    .pending_revision_save_ms
                    .is_some()
            );
            let mut rules = SupportedList::default();
            rules.transcript_extensions.insert("txt".into());
            f.next_window();
            f.engine.set_supported_list(rules);
            f.look();
            if transcripts {
                assert!(f.engine.next_delivery(false).is_none());
            }
            f.platform.advance_ms(3_700_000);
            f.look();
            let d = f.engine.next_delivery(false).unwrap();
            let (_, parts) = stage_delivery(&d, &*f.platform).unwrap();
            assert_eq!(d.events[0].kind, FileKind::Transcript);
            if transcripts {
                assert_eq!(parts[1].bytes, chat.as_bytes());
            } else {
                assert_eq!(parts.len(), 1);
            }
            f.engine.record_outcome(&d, DeliveryOutcome::Delivered);
            assert!(f.take().is_empty());
        }
    }

    #[test]
    fn a_chat_recognized_while_waiting_keeps_its_kind_after_a_rename() {
        let mut f = NoteFolder::new("A");
        f.rename("a.md", "b.txt");
        let chat = "user: hello\nassistant: hi\n";
        f.save("b.txt", chat);
        let mut rules = SupportedList::default();
        rules.transcript_extensions.insert("txt".into());
        f.engine.set_supported_list(rules);
        f.rename("b.txt", "c.txt");
        f.look();
        f.next_window();
        let d = f.engine.next_delivery(false).unwrap();
        let (_, parts) = stage_delivery(&d, &*f.platform).unwrap();
        let line: serde_json::Value = serde_json::from_slice(&parts[0].bytes).unwrap();
        assert_eq!(line["kind_hint"], "transcripts");
        assert_eq!(parts[1].bytes, chat.as_bytes());
    }

    #[test]
    fn ignoring_a_later_chat_keeps_the_earlier_note() {
        for other in [false, true] {
            earlier_note_before_chat(other);
        }
    }

    fn earlier_note_before_chat(other: bool) {
        let mut f = NoteFolder::new("A");
        let id = f.engine.folders()[0].id.clone();
        f.engine.set_kinds(
            &id,
            FolderKinds {
                transcripts: false,
                other,
                ..FolderKinds::default()
            },
        );
        f.save("b.txt", "ordinary");
        f.next_window();
        f.save("b.txt", "user: hello\nassistant: hi\n");
        let mut rules = SupportedList::default();
        rules.transcript_extensions.insert("txt".into());
        f.engine.set_supported_list(rules);
        let path = f.folder.join("b.txt");
        f.platform.set_placeholder(&path, true);
        f.look();
        // Details can go without a local copy. The earlier note cannot.
        let details = f.take();
        assert_eq!(details.len(), usize::from(other));
        assert!(details.iter().all(|e| e.2.is_none()));
        f.platform.set_placeholder(&path, false);
        f.look();
        assert_eq!(f.take(), [sent("added", "b.txt", Some("ordinary"))]);
    }

    #[test]
    fn an_online_only_note_keeps_both_windows_until_local_again() {
        for download in [false, true] {
            let mut f = NoteFolder::new("A");
            f.save("a.md", "B");
            f.next_window();
            f.save("a.md", "A");
            f.next_window();
            let edit = f.engine.next_delivery(false).unwrap();
            f.engine.record_outcome(&edit, DeliveryOutcome::Hold);
            let path = f.folder.join("a.md");
            f.platform.set_placeholder(&path, true);
            f.engine.set_supported_list(SupportedList::default());
            f.look();
            assert!(f.take().is_empty());
            assert!(f.platform.take_fetched().is_empty());
            if download {
                let id = f.engine.folders()[0].id.clone();
                f.engine.set_downloads_from_cloud(&id, true);
                f.look();
                assert_eq!(f.platform.take_fetched().len(), 1);
            } else {
                f.platform.set_placeholder(&path, false);
            }
            f.look();
            assert_eq!(
                f.take(),
                [
                    sent("edited", "a.md", Some("B")),
                    sent("edited", "a.md", Some("A"))
                ]
            );
        }
    }

    #[test]
    fn a_diff_is_never_staged_or_remembered_as_the_whole_note() {
        let mut f = NoteFolder::new("A");
        f.save("a.md", "B");
        f.change_waiting(|events| {
            events[0].note_payload = Some("+B".to_owned());
            events[0].note_is_diff = true;
        });
        f.engine.set_supported_list(SupportedList::default());
        f.next_window();
        let d = f.engine.next_delivery(false).unwrap();
        let (_, parts) = stage_delivery(&d, &*f.platform).unwrap();
        assert_eq!(parts[1].bytes, b"B");
        f.engine.record_outcome(&d, DeliveryOutcome::Delivered);
        assert_ne!(
            f.engine.folders()[0].files["a.md"]
                .last_note_text
                .as_deref(),
            Some("+B")
        );
        f.save("a.md", "A");
        assert_eq!(f.take()[0].2.as_deref(), Some("A"));
    }

    #[test]
    fn supported_list_keeps_each_window_while_the_file_is_busy() {
        for tried in [false, true] {
            let mut f = NoteFolder::new("A");
            let id = f.engine.folders()[0].id.clone();
            f.engine.set_kinds(
                &id,
                FolderKinds {
                    transcripts: false,
                    ..FolderKinds::default()
                },
            );
            f.save("a.md", "B");
            f.next_window();
            f.save("a.md", "A");
            f.next_window();
            if tried {
                let edit = f.engine.next_delivery(false).unwrap();
                f.engine.record_outcome(&edit, DeliveryOutcome::Hold);
            }
            f.reopen();
            f.platform.lock(Some("a.md"));
            let mut rules = SupportedList::default();
            rules.transcript_extensions.insert("txt".into());
            f.engine.set_supported_list(rules);
            f.platform.lock(None);
            f.look();
            if tried {
                assert!(f.engine.next_delivery(false).is_none());
            }
            assert_eq!(
                f.take(),
                [
                    sent("edited", "a.md", Some("B")),
                    sent("edited", "a.md", Some("A"))
                ]
            );
        }
    }

    #[test]
    fn supported_list_stages_the_text_from_each_window_under_its_own_kind() {
        for (first, hint) in [
            ("user: hello\nassistant: hi\n", "transcripts"),
            ("longer than the new limit", "documents"),
        ] {
            let mut f = NoteFolder::new("A");
            f.save("b.txt", first);
            f.next_window();
            f.save("b.txt", "last");
            f.next_window();
            let mut rules = SupportedList::default();
            rules.transcript_extensions.insert("txt".into());
            if hint == "documents" {
                rules.max_note_bytes = 10;
            }
            f.platform.lock(Some("b.txt"));
            f.engine.set_supported_list(rules);
            f.platform.lock(None);
            f.look();
            for (expected, kind) in [(first, hint), ("last", "notes")] {
                let d = f.engine.next_delivery(false).unwrap();
                let (_, parts) = stage_delivery(&d, &*f.platform).unwrap();
                let line: serde_json::Value = serde_json::from_slice(&parts[0].bytes).unwrap();
                assert_eq!(line["kind_hint"], kind);
                assert_eq!(parts[1].bytes, expected.as_bytes());
                assert_eq!(
                    line["content_hash"],
                    solstone_folder_sync::files::sha256_hex(expected.as_bytes())
                );
                f.engine.record_outcome(&d, DeliveryOutcome::Delivered);
                assert_eq!(
                    f.engine.folders()[0].files["b.txt"]
                        .last_note_text
                        .as_deref(),
                    (kind == "notes").then_some(expected)
                );
            }
            assert!(f.engine.folders()[0].pending.is_empty());
        }
    }

    #[test]
    fn supported_list_excludes_a_held_chat_even_after_a_rename_or_a_later_edit() {
        for rename in [false, true] {
            for other in [false, true] {
                let mut f = NoteFolder::new("A");
                let id = f.engine.folders()[0].id.clone();
                f.engine.set_kinds(
                    &id,
                    FolderKinds {
                        transcripts: false,
                        other,
                        ..FolderKinds::default()
                    },
                );
                if rename {
                    f.rename("a.md", "b.txt");
                }
                f.save("b.txt", "user: hello\nassistant: hi\n");
                assert!(f.engine.folders()[0].pending[0].note_payload.is_some());
                if rename {
                    assert_eq!(f.engine.folders()[0].pending[0].verb, ActivityVerb::Renamed);
                }
                f.next_window();
                f.save("b.txt", "last");
                f.next_window();
                let mut rules = SupportedList::default();
                rules.transcript_extensions.insert("txt".into());
                f.engine.set_supported_list(rules);
                let mut texts = Vec::new();
                let mut details = 0;
                while let Some(d) = f.engine.next_delivery(false) {
                    let (_, parts) = stage_delivery(&d, &*f.platform).unwrap();
                    if parts.len() == 1 {
                        assert_eq!(d.events[0].delivery, DeliveryMode::MetadataOnly);
                        details += 1;
                    }
                    texts.extend(parts.into_iter().skip(1).map(|part| part.bytes));
                    f.engine.record_outcome(&d, DeliveryOutcome::Delivered);
                }
                assert_eq!(texts, [b"last".to_vec()]);
                assert_eq!(details, usize::from(other));
                assert!(f.engine.folders()[0].pending.is_empty());
            }
        }
    }

    #[test]
    fn a_waiting_change_that_cant_be_read_outlasts_a_new_supported_list() {
        for (name, text, has_transcripts) in [
            ("a.md", "one\ntwo\n".to_owned(), true),
            ("a.md", "one\ntwo\n".to_owned(), false),
            ("talk.json", transcript("Hello."), true),
            // A note until the new list says it's a chat, and those are off.
            ("chat.txt", "user: hello\nassistant: hi\n".to_owned(), false),
        ] {
            let waiting = |unread: &str| {
                let mut f = NoteFolder::new("one\n");
                let id = f.engine.folders()[0].id.clone();
                let kinds = FolderKinds {
                    transcripts: has_transcripts,
                    ..FolderKinds::default()
                };
                f.engine.set_kinds(&id, kinds);
                let mut rules = SupportedList::default();
                rules.transcript_extensions.insert("json".into());
                f.engine.set_supported_list(rules.clone());
                f.save(name, &text);
                f.reopen();

                let path = f.folder.join(name);
                f.platform.lock((unread == "in use").then_some(name));
                f.platform.set_placeholder(&path, unread == "online only");
                rules.transcript_extensions.insert("txt".into());
                f.engine.set_supported_list(rules);
                f.platform.lock(None);
                f.platform.set_placeholder(&path, false);
                f.look();
                let waiting = f.engine.folders()[0].pending.iter();
                waiting
                    .map(|ev| {
                        let text = ev.note_payload.clone();
                        (ev.rel_path.clone(), ev.kind, ev.delivery, text)
                    })
                    .collect::<Vec<_>>()
            };
            let expected = waiting("");
            assert_eq!(expected.len(), 1);
            for unread in ["in use", "online only"] {
                assert_eq!(waiting(unread), expected, "{name} {unread}");
            }
        }
    }

    #[test]
    fn a_transcript_in_use_at_setup_goes_in_full_and_an_older_one_stays_out() {
        const DAY_MS: i64 = 86_400_000;
        for in_use in ["talk.json", "old.json"] {
            let mut f = NoteFolder::new("one\n");
            let id = f.engine.folders()[0].id.clone();
            let mut rules = SupportedList::default();
            rules.transcript_extensions.insert("json".into());
            f.engine.set_supported_list(rules);
            let now_ms = f.platform.now_ms();
            f.write("talk.json", transcript("Hello."), now_ms - DAY_MS);
            f.write("old.json", transcript("Hi."), now_ms - 60 * DAY_MS);
            // Both were left out until older files were asked for.
            f.engine.confirm_folder(&id, Span::Nothing).unwrap();
            assert!(f.engine.folders()[0].files["talk.json"].excluded_before_span);

            f.platform.lock(Some(in_use));
            f.engine.confirm_folder(&id, Span::ThirtyDays).unwrap();
            f.platform.lock(None);
            f.look();
            let folder = &f.engine.folders()[0];
            let waiting = folder.pending.iter();
            let waiting: Vec<_> = waiting
                .map(|ev| (ev.rel_path.as_str(), ev.kind, ev.delivery))
                .collect();
            assert_eq!(
                waiting,
                [("talk.json", FileKind::Transcript, DeliveryMode::Content)]
            );
            assert!(folder.files["old.json"].excluded_before_span);
        }
    }

    #[test]
    fn an_edit_to_a_file_in_use_goes_once_it_can_be_read() {
        for (name, text, edited, was_sent) in [
            ("essay.md", long_note(2), long_note(2) + "more\n", false),
            ("essay.md", long_note(2), "short\n".to_owned(), false),
            (
                "talk.json",
                transcript("Hello."),
                transcript("Goodbye."),
                false,
            ),
            ("b.md", "two\n".to_owned(), "three\n".to_owned(), true),
        ] {
            let edit = |is_in_use: bool| {
                let mut f = NoteFolder::new("one\n");
                let mut rules = SupportedList::default();
                rules.transcript_extensions.insert("json".into());
                f.engine.set_supported_list(rules);
                f.save(name, &text);
                if was_sent {
                    f.take();
                }
                f.platform.lock(is_in_use.then_some(name));
                f.save(name, &edited);
                f.platform.lock(None);
                f.save("other.md", "other\n");
                let mut edited = f.take();
                edited.sort();
                // Then the edit is undone.
                f.save(name, &text);
                let kind = f.engine.folders()[0].files[name].kind;
                (edited, f.take(), kind)
            };
            let expected = edit(false);
            assert_eq!(expected.0.len(), 2, "{name}");
            assert_eq!(edit(true), expected, "{name}");
        }
    }

    #[test]
    fn a_stopped_look_leaves_the_rest_for_the_next_one() {
        use std::sync::atomic::{AtomicBool, AtomicUsize};
        // How many files it read, whether it finished, and what goes after the next look.
        let look_until = |stop_after: usize| {
            let mut f = NoteFolder::new("one\n");
            // Without file ids, a rename is told by its bytes.
            for name in ["edited.md", "moved.md"] {
                f.write(name, format!("{name}\n"), f.platform.now_ms());
            }
            f.look();
            f.take();
            for (name, text) in [("edited.md", "again\n"), ("b.md", "b\n"), ("c.md", "c\n")] {
                f.write(name, text, f.platform.now_ms());
            }
            fs::rename(f.folder.join("moved.md"), f.folder.join("there.md")).unwrap();
            f.platform.advance_ms(5_000);

            let checked_ms = f.engine.folders()[0].last_checked_ms;
            let reads = Arc::new(AtomicUsize::new(0));
            let stop = Arc::new(AtomicBool::new(stop_after == 0));
            let (count, flag) = (Arc::clone(&reads), Arc::clone(&stop));
            *f.platform.on_open.lock().unwrap() = Some(Box::new(move || {
                let nth = count.fetch_add(1, Ordering::SeqCst) + 1;
                flag.store(nth >= stop_after, Ordering::SeqCst);
            }));
            f.engine
                .scan_all_with_options(true, CloudDownloadPauseReason::None, Some(&stop));
            *f.platform.on_open.lock().unwrap() = None;
            let is_finished = f.engine.folders()[0].last_checked_ms != checked_ms;

            f.look();
            let mut sent = f.take();
            sent.sort();
            (reads.load(Ordering::SeqCst), is_finished, sent)
        };
        let (reads, is_finished, all) = look_until(usize::MAX);
        assert_eq!((reads, is_finished, all.len()), (4, true, 4), "{all:?}");
        for stop_after in 0..reads {
            assert_eq!(look_until(stop_after), (stop_after, false, all.clone()));
        }
    }

    #[test]
    fn a_stopped_look_keeps_the_count_of_what_waits_to_be_downloaded() {
        use std::sync::atomic::AtomicBool;
        let mut f = NoteFolder::new("one\n");
        f.write("cloud.md", "online\n", f.platform.now_ms());
        f.platform.set_placeholder(&f.folder.join("cloud.md"), true);
        f.look();
        let waiting = |f: &NoteFolder| {
            let folder = &f.engine.folders()[0];
            (folder.cloud_waiting, folder.cloud_waiting_bytes)
        };
        assert_eq!(waiting(&f), (1, 7));

        for name in ["b.md", "d.md"] {
            f.write(name, "new\n", f.platform.now_ms());
        }
        f.platform.advance_ms(5_000);
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        *f.platform.on_open.lock().unwrap() = Some(Box::new(move || {
            flag.store(true, Ordering::SeqCst);
        }));
        f.engine
            .scan_all_with_options(true, CloudDownloadPauseReason::None, Some(&stop));
        assert_eq!(f.engine.folders()[0].pending.len(), 1);
        assert_eq!(waiting(&f), (1, 7));
    }

    #[test]
    fn a_long_note_cut_short_and_undone_still_goes_when_notes_are_off() {
        for was_sent in [false, true] {
            let mut f = NoteFolder::new("one\n");
            let id = f.engine.folders()[0].id.clone();
            let kinds = FolderKinds {
                notes: false,
                other: false,
                ..FolderKinds::default()
            };
            f.engine.set_kinds(&id, kinds);
            let essay = long_note(2);
            let saved = f.platform.now_ms();
            f.save("essay.md", &essay);
            let (essay, saved) = if was_sent {
                f.take();
                let saved = f.platform.now_ms();
                f.save("essay.md", &(essay.clone() + "more\n"));
                f.platform.advance_ms(3_700_000);
                f.look();
                (essay + "more\n", saved)
            } else {
                (essay, saved)
            };
            f.save("essay.md", "short\n");
            assert_eq!(f.engine.folders()[0].pending, []);
            // The undo gives it its old time back too.
            f.save_at("essay.md", &essay, saved);
            f.platform.advance_ms(3_700_000);
            f.look();
            let verb = if was_sent { "revised" } else { "added" };
            assert_eq!(f.take(), [sent(verb, "essay.md", None)]);
        }
    }

    #[test]
    fn a_wait_an_earlier_version_left_for_a_file_sent_as_details_ends() {
        let mut f = NoteFolder::new("one\n");
        f.save("essay.md", &long_note(2));
        f.take();
        f.save("essay.md", &(long_note(2) + "more\n"));
        f.change_list(|folder| {
            folder["files"]["essay.md"]["delivery"] = "metadata_only".into();
        });
        f.platform.advance_ms(3_700_000);
        f.look();
        assert_eq!(f.take(), []);
    }

    #[test]
    fn a_note_that_became_a_document_and_back_ends_in_the_journal() {
        let mut f = NoteFolder::new("one\n");
        let (short, long) = (long_note(1), long_note(2));
        f.save("a.md", &short);
        f.take();
        f.save("a.md", &long);
        f.platform.advance_ms(3_700_000);
        f.look();
        assert_eq!(f.take(), [sent("revised", "a.md", None)]);
        f.save("a.md", &short);
        assert_eq!(f.take(), [sent("added", "a.md", Some(&short))]);
    }

    #[test]
    fn a_note_deleted_once_it_is_a_document_leaves_the_journal() {
        let mut f = NoteFolder::new("one\n");
        f.rename("a.md", "b.md");
        f.look();
        f.save("b.md", &long_note(2));
        // Something new has its old name, and is gone too before it's sent.
        fs::remove_file(f.folder.join("b.md")).unwrap();
        f.save("a.md", "new\n");
        fs::remove_file(f.folder.join("a.md")).unwrap();
        f.look();
        assert_eq!(f.take(), [sent("removed", "a.md", None)]);
    }

    #[test]
    fn only_the_refused_part_of_two_edits_falls_back_to_details() {
        for (index, accepted) in [(0, true), (1, true), (0, false), (1, false)] {
            let mut f = NoteFolder::new("one\n");
            f.save("a.md", "one\ntwo\n");
            f.save("a.md", &long_note(2));
            f.platform.advance_ms(3_700_000);
            f.look();
            let batch = f.engine.next_delivery(false).unwrap();
            let (_, files, sent) = stage_with_parts(&batch, &*f.platform).unwrap();
            assert_eq!(batch.events.len(), 2);
            let target = &batch.content_files[index].event_id;
            let mut file = observer_pl::ingest::RefusedFile {
                path: "a.md".into(),
                part: None,
                reason_code: None,
                detail: None,
            };
            assert!(sent.refused_ids(std::slice::from_ref(&file)).is_none());
            file.part = Some("missing".into());
            assert!(sent.refused_ids(std::slice::from_ref(&file)).is_none());
            file.part = Some(
                files
                    .iter()
                    .filter(|p| p.filename.starts_with("c_"))
                    .nth(index)
                    .unwrap()
                    .filename
                    .clone(),
            );
            assert!(sent.refused_ids(&[file.clone(), file.clone()]).is_none());
            let ids = sent.refused_ids(&[file]).unwrap();
            assert_eq!(ids, vec![target.clone()]);
            f.engine.record_outcome(
                &batch,
                if accepted {
                    DeliveryOutcome::DeliveredWithRefusedContent(ids)
                } else {
                    DeliveryOutcome::AllFilesRefused(ids)
                },
            );
            let pending = &f.engine.folders()[0].pending;
            assert_eq!(pending.len(), if accepted { 1 } else { 2 });
            assert_eq!(
                pending
                    .iter()
                    .filter(|e| e.content_refused)
                    .map(|e| &e.id)
                    .collect::<Vec<_>>(),
                vec![target]
            );
        }
    }

    #[test]
    fn a_document_goes_after_the_note_it_was() {
        for renamed in [false, true] {
            let mut f = NoteFolder::new("one\n");
            f.save("a.md", "one\ntwo\n");
            f.save("a.md", &long_note(2));
            let name = if renamed { "b.md" } else { "a.md" };
            if renamed {
                f.rename("a.md", "b.md");
                f.look();
            }
            f.platform.advance_ms(3_700_000);
            f.look();
            let went = f.take();
            let changes: Vec<_> = went.iter().map(|(verb, ..)| verb.as_str()).collect();
            assert_eq!(
                changes,
                if renamed {
                    vec!["renamed", "revised"]
                } else {
                    vec!["edited", "revised"]
                }
            );
            assert_eq!(went[0].2.as_deref(), Some("one\ntwo\n"));
            assert_eq!(went[1], sent("revised", name, None));
        }
    }

    #[test]
    fn a_new_note_goes_after_the_removal_of_a_document_with_its_name() {
        let mut f = NoteFolder::new("one\n");
        f.save("a.md", &long_note(2));
        f.platform.advance_ms(3_700_000);
        f.look();
        f.take();
        fs::remove_file(f.folder.join("a.md")).unwrap();
        f.look();
        f.next_window();
        f.save("a.md", "new\n");
        assert_eq!(
            f.take(),
            [
                sent("removed", "a.md", None),
                sent("added", "a.md", Some("new\n"))
            ]
        );
    }

    #[test]
    fn a_note_deleted_and_put_back_ends_in_the_journal() {
        let mut f = NoteFolder::new("A\n");
        fs::remove_file(f.folder.join("a.md")).unwrap();
        f.look();
        f.next_window();
        f.save("a.md", "A\n");
        assert_eq!(
            f.take(),
            [
                sent("removed", "a.md", None),
                sent("added", "a.md", Some("A\n"))
            ]
        );
    }

    #[test]
    fn a_renamed_note_that_goes_online_only_sends_its_name_then_its_text() {
        let mut f = NoteFolder::new("one\n");
        f.rename("a.md", "b.md");
        f.save("b.md", "two\n");
        let path = f.folder.join("b.md");
        f.platform.set_placeholder(&path, true);
        f.platform.opened_paths.lock().unwrap().clear();
        f.look();
        assert_eq!(f.take(), [sent("renamed", "a.md -> b.md", None)]);
        assert!(f.platform.opened_paths.lock().unwrap().is_empty());
        f.platform.set_placeholder(&path, false);
        f.look();
        assert_eq!(f.take(), [sent("edited", "b.md", Some("two\n"))]);
    }

    #[test]
    fn an_undone_edit_still_goes_to_a_journal_paired_since() {
        let mut f = NoteFolder::new("A\n");
        f.save("a.md", "B\n");
        f.engine.restart_setup();
        let id = f.engine.folders()[0].id.clone();
        f.engine.confirm_folder(&id, Span::Nothing).unwrap();
        f.save("a.md", "A\n");
        assert_eq!(f.take(), [sent("added", "a.md", Some("A\n"))]);
    }

    #[test]
    fn scenario_document_revision_waits_for_one_hour_cooldown() {
        let root_tmp = tempfile::tempdir().unwrap();
        let state_dir = root_tmp.path().join("state");
        let home = root_tmp.path().join("home");
        let folder = home.join("Docs");
        fs::create_dir_all(&folder).unwrap();

        let base_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            + 600_000;
        let platform = FakePlatform::new(base_ms, 0, home);

        write_settled(&folder.join("spec.pdf"), b"%PDF-1.7\nv1\n");
        let mut engine = Engine::open(state_dir, platform.clone());
        let id = engine.begin_setup(&folder, None).unwrap();
        engine.confirm_folder(&id, Span::All).unwrap();
        let d1 = engine.next_delivery(false).unwrap();
        engine.record_outcome(&d1, DeliveryOutcome::Delivered);

        // Edit the PDF (changes size and content)
        write_settled(
            &folder.join("spec.pdf"),
            b"%PDF-1.7\nv2 with more content\n",
        );
        platform.advance_ms(600_000);
        engine.scan_all();
        // Not due yet: 10 minutes < 60 minutes cool-down.
        assert!(engine.next_delivery(false).is_none());

        // Advance past 1 hour + 5 min window
        platform.advance_ms(3_900_000);
        engine.scan_all();
        let d2 = engine.next_delivery(false).unwrap();
        assert_eq!(d2.events.len(), 1);
        assert_eq!(d2.events[0].verb, ActivityVerb::Revised);
        assert!(d2.events[0].is_revision);
        engine.record_outcome(&d2, DeliveryOutcome::Delivered);
        let revision = folder.join("spec.pdf");
        write_settled(&revision, b"%PDF-1.7\nv3\n");
        fs::File::options()
            .write(true)
            .open(&revision)
            .unwrap()
            .set_modified(
                std::time::UNIX_EPOCH
                    + std::time::Duration::from_millis((platform.now_ms() - 60_000) as u64),
            )
            .unwrap();
        engine.scan_all();
        assert!(
            engine.folders()[0].files["spec.pdf"]
                .pending_revision_save_ms
                .is_some()
        );
        assert!(engine.turn_off_folder(&id));
        assert!(
            engine.folders()[0].files["spec.pdf"]
                .pending_revision_save_ms
                .is_none()
        );
    }

    #[test]
    fn ledger_contains_zero_journal_identity() {
        let root_tmp = tempfile::tempdir().unwrap();
        let state_dir = root_tmp.path().join("state");
        let home = root_tmp.path().join("home");
        let folder = home.join("Notes");
        fs::create_dir_all(&folder).unwrap();
        let platform = FakePlatform::new(1_800_000_000_000, 0, home);
        let mut engine = Engine::open(state_dir.clone(), platform);
        let _ = engine.begin_setup(&folder, None).unwrap();
        let raw = fs::read_to_string(state_dir.join("ledger.json")).unwrap();
        assert!(!raw.contains("journal_id"));
        assert!(!raw.contains("jid"));
        assert!(!raw.contains("fingerprint"));
    }

    #[test]
    fn span_nothing_starts_at_local_midnight_including_earlier_today() {
        let root_tmp = tempfile::tempdir().unwrap();
        let state_dir = root_tmp.path().join("state");
        let home = root_tmp.path().join("home");
        let folder = home.join("TodayOnly");
        fs::create_dir_all(&folder).unwrap();

        // Pick a real UTC timestamp near now so OS mtimes on files created right now
        // fall strictly between local midnight and "now + 2h".
        let real_now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        // Choose an offset so local time of `real_now_ms` is midday (12:00 local).
        let utc_sec_of_day = (real_now_ms / 1000).rem_euclid(86_400);
        let offset_s = (12 * 3600 - utc_sec_of_day) as i32;
        let platform = FakePlatform::new(real_now_ms + 3_600_000, offset_s, home);

        write_settled(&folder.join("today.md"), b"written earlier today");
        let mut engine = Engine::open(state_dir, platform);
        let id = engine.begin_setup(&folder, None).unwrap();
        let preview = engine.preview_folder(&id, Span::Nothing).unwrap();
        assert_eq!(preview.total_items, 1);
    }

    #[test]
    fn file_names_in_any_language_leave_the_whole_folder_to_go() {
        let root_tmp = tempfile::tempdir().unwrap();
        let state_dir = root_tmp.path().join("state");
        let home = root_tmp.path().join("home");
        let folder = home.join("Work");
        let mut names = [
            "Réunion d'équipe été 2026.md",
            "receipt – hotel in Denver.txt",
            "रिपोर्ट सारांश.pdf",
            "撮影した写真集.docx",
            "한글파일이름들.md",
            "plan.md",
        ];
        for name in names {
            write_settled(&folder.join(name), name.as_bytes());
        }
        let platform = FakePlatform::new(1_900_000_000_000, 0, home);
        let mut engine = Engine::open(state_dir.clone(), platform.clone());
        let id = engine.begin_setup(&folder, None).unwrap();
        engine.confirm_folder(&id, Span::All).unwrap();
        drop(engine);

        let mut engine = Engine::open(state_dir, platform);
        engine.scan_all();
        let mut sent = Vec::new();
        while let Some(delivery) = engine.next_delivery(false) {
            sent.extend(delivery.events.iter().map(|event| event.rel_path.clone()));
            engine.record_outcome(&delivery, DeliveryOutcome::Delivered);
        }
        sent.sort();
        names.sort();
        assert_eq!(sent, names);
    }

    #[test]
    fn rename_and_delete_before_send_work_alongside_unrelated_partial_download() {
        let root_tmp = tempfile::tempdir().unwrap();
        let state_dir = root_tmp.path().join("state");
        let home = root_tmp.path().join("home");
        let folder = home.join("Downloads");
        fs::create_dir_all(&folder).unwrap();

        let base_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            + 600_000;
        let platform = FakePlatform::new(base_ms, 0, home);

        write_settled(
            &folder.join("standup.vtt"),
            b"WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nHi\n",
        );
        write_settled(
            &folder.join("other.iso.crdownload"),
            b"in progress download",
        );
        platform.set_file_id("standup.vtt", "ntfs-vtt-1");

        let mut engine = Engine::open(state_dir, platform.clone());
        let id = engine.begin_setup(&folder, None).unwrap();
        engine.confirm_folder(&id, Span::All).unwrap();
        let d1 = engine.next_delivery(false).unwrap();
        assert_eq!(d1.events.len(), 1);
        engine.record_outcome(&d1, DeliveryOutcome::Delivered);

        // Rename standup.vtt -> weekly-sync.vtt while other.iso.crdownload is still present.
        fs::rename(folder.join("standup.vtt"), folder.join("weekly-sync.vtt")).unwrap();
        platform.set_file_id("weekly-sync.vtt", "ntfs-vtt-1");
        platform.advance_ms(600_000);
        engine.scan_all();
        platform.advance_ms(300_000);
        let d_ren = engine.next_delivery(false).unwrap();
        assert_eq!(d_ren.events.len(), 1);
        assert_eq!(d_ren.events[0].verb, ActivityVerb::Renamed);
        assert_eq!(d_ren.events[0].rel_path, "weekly-sync.vtt");
        assert_eq!(
            d_ren.events[0].previous_path.as_deref(),
            Some("standup.vtt")
        );
        assert_eq!(d_ren.events[0].delivery, DeliveryMode::MetadataOnly);
        engine.record_outcome(&d_ren, DeliveryOutcome::Delivered);

        // Create and delete an ephemeral note inside an open 5-minute window while
        // other.iso.crdownload is still present; delete-before-send must drop it.
        write_settled(&folder.join("ephemeral.md"), b"gone before send");
        let eph_mtime_ms = fs::metadata(folder.join("ephemeral.md"))
            .unwrap()
            .modified()
            .unwrap()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        // Put fake clock 10 seconds after mtime (settled, still inside open 5-minute window).
        let now_in_window = eph_mtime_ms + 10_000;
        let delta = now_in_window - platform.now_ms();
        if delta > 0 {
            platform.advance_ms(delta);
        }
        // Set mtime inside the current fake window so the window stays open.
        let open_window_start = (platform.now_ms() / 300_000) * 300_000;
        let _ = open_window_start;
        engine.scan_all();
        fs::remove_file(folder.join("ephemeral.md")).unwrap();
        engine.scan_all();
        platform.advance_ms(600_000);
        assert!(engine.next_delivery(false).is_none());
    }
    #[test]
    fn confirmed_queue_follows_pairing_without_starting_history_or_resuming_pause() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("selected");
        let state = dir.path().join("app");
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            + 600_000;
        let platform = FakePlatform::new(now, 0, dir.path().to_owned());
        write_settled(&root.join("waiting.txt"), b"confirmed while offline");
        let mut engine = Engine::open(state.clone(), platform.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        engine.confirm_folder(&id, Span::All).unwrap();
        engine.restart_setup();
        write_settled(&root.join("new-history.txt"), b"belongs to new setup");
        let mut engine = Engine::open(state, platform.clone());
        engine.scan_all();
        assert_eq!(engine.folders()[0].mode, FolderMode::SettingUp);
        assert!(engine.next_delivery(true).is_none());
        let held = engine.next_delivery(false).unwrap();
        let end = held.events[0].window_end_ms;
        assert_eq!(engine.sealed_waiting_count(end - 1, Some(true)), 0);
        assert_eq!(engine.sealed_waiting_count(end, Some(true)), 1);
        assert_eq!(engine.sealed_waiting_count(end, None), 1);
        assert_eq!(engine.sealed_waiting_count(end, Some(false)), 0);
        engine.record_outcome(&held, DeliveryOutcome::Hold);
        assert!(engine.next_delivery(false).is_none());
        assert_eq!(engine.sealed_waiting_count(now, Some(true)), 1);
        platform.advance_ms(600_000);
        let held = engine.next_delivery(false).unwrap();
        assert_eq!(
            held.events
                .iter()
                .map(|ev| ev.rel_path.as_str())
                .collect::<Vec<_>>(),
            ["waiting.txt"]
        );
        engine.record_outcome(&held, DeliveryOutcome::Delivered);
        assert!(engine.next_delivery(false).is_none());
        engine.confirm_folder(&id, Span::All).unwrap();
        engine.pause_folder(&id);
        engine.restart_setup();
        assert_eq!(engine.sealed_waiting_count(now, Some(true)), 0);
        assert!(engine.next_delivery(false).is_none());
        engine.confirm_folder(&id, Span::All).unwrap();
        assert!(engine.next_delivery(false).is_none());
        assert!(engine.resume_folder(&id));
        let history = engine.next_delivery(false).unwrap();
        assert!(
            history
                .events
                .iter()
                .any(|ev| ev.rel_path == "new-history.txt")
        );

        fs::rename(&root, dir.path().join("moved")).unwrap();
        engine.scan_all();
        assert!(engine.folders()[0].attention.is_some());
        engine.restart_setup();
        assert_eq!(engine.sealed_waiting_count(platform.now_ms(), None), 0);
        assert!(engine.next_delivery(false).is_none());
        assert!(!engine.folders()[0].pending.is_empty());
    }

    #[test]
    fn only_ordinary_table_is_estimated_and_staged_with_transcripts_disabled() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("selected");
        fs::create_dir(&root).unwrap();
        let table = b"id\tname\n0\tHi".as_slice();
        for (name, bytes) in [
            ("table.tsv", table),
            ("valid.tsv", b" start\tend\ttext \n0\t1\tHi"),
            ("damaged.tsv", b" start\tend\ttext \nx\t1\tHi"),
            ("unfinished.tsv.part", table),
        ] {
            write_settled(&root.join(name), bytes);
        }
        let platform = FakePlatform::new(2_000_000_000_000, 0, dir.path().to_owned());
        let mut engine = Engine::open(dir.path().join("state"), platform.clone());
        let mut rules = SupportedList::default();
        rules.transcript_extensions.insert("tsv".into());
        rules.document_extensions.insert("tsv".into());
        engine.set_supported_list(rules);
        let id = engine.begin_setup(&root, None).unwrap();
        engine.set_kinds(
            &id,
            FolderKinds {
                transcripts: false,
                other: false,
                ..FolderKinds::default()
            },
        );
        let (summary, items) = engine.preview_folder_with_items(&id, Span::All).unwrap();
        assert_eq!(summary.content_items, 1);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].path, "table.tsv");
        assert!(items[0].has_content);
        assert_eq!(items[0].kind_hint.as_deref(), Some("documents"));
        assert_eq!(
            items[0].content_hash,
            Some(solstone_folder_sync::files::sha256_hex(table))
        );
        assert!(engine.next_delivery(false).is_none());

        engine.confirm_folder(&id, Span::All).unwrap();
        engine.scan_all();
        let delivery = engine.next_delivery(false).unwrap();
        assert_eq!(delivery.events.len(), 1);
        assert_eq!(delivery.content_files.len(), 1);
        assert_eq!(delivery.content_files[0].rel_path, "table.tsv");
        let (_, parts) = stage_delivery(&delivery, &*platform).unwrap();
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[1].bytes, table);
        engine.record_outcome(&delivery, DeliveryOutcome::Delivered);
        engine.scan_all();
        assert!(engine.next_delivery(false).is_none());
    }

    #[test]
    fn offline_confirmation_uses_negotiated_kinds_before_first_upload() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("selected");
        let platform = FakePlatform::new(2_000_000_000_000, 0, dir.path().to_owned());
        write_settled(&root.join("read.docx"), b"document");
        write_settled(&root.join("chat.txt"), b"user: hello\nassistant: hi");
        let mut engine = Engine::open(dir.path().join("app"), platform.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        engine.set_kinds(
            &id,
            FolderKinds {
                transcripts: false,
                ..FolderKinds::default()
            },
        );
        engine.confirm_folder(&id, Span::All).unwrap();
        let mut rules = SupportedList::default();
        rules.document_extensions.insert("docx".into());
        rules.transcript_extensions.insert("txt".into());
        engine.set_supported_list(rules);
        let mut delivery = engine.next_delivery(false).unwrap();
        let chat = delivery
            .events
            .iter()
            .find(|ev| ev.rel_path == "chat.txt")
            .unwrap();
        assert_eq!(
            (chat.kind, chat.delivery),
            (FileKind::Transcript, DeliveryMode::MetadataOnly)
        );
        assert!(chat.note_payload.is_none());
        assert_eq!(delivery.content_files.len(), 1);
        assert_eq!(delivery.content_files[0].kind, FileKind::Document);
        delivery.folder_name = "日".repeat(100);
        let (meta, _) = stage_delivery(&delivery, &*platform).unwrap();
        assert_eq!(meta.name, "日".repeat(42));
    }

    #[test]
    fn disabling_a_kind_downgrades_or_drops_confirmed_waiting_content() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("source");
        write_settled(&root.join("private.md"), b"confirmed then deselected");
        let platform = FakePlatform::new(2_000_000_000_000, 0, dir.path().to_owned());
        let mut engine = Engine::open(dir.path().join("app"), platform);
        let id = engine.begin_setup(&root, None).unwrap();
        engine.confirm_folder(&id, Span::All).unwrap();
        let mut kinds = FolderKinds {
            notes: false,
            ..Default::default()
        };
        engine.set_kinds(&id, kinds);
        let details = engine.next_delivery(false).unwrap();
        assert!(details.content_files.is_empty());
        assert!(details.events[0].note_payload.is_none());
        kinds.other = false;
        engine.set_kinds(&id, kinds);
        assert!(engine.next_delivery(false).is_none());
    }

    #[test]
    fn selected_refusals_keep_details_with_other_off_across_restart() {
        for mixed in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path().join("selected");
            let state = dir.path().join("app");
            let platform = FakePlatform::new(2_000_000_000_000, 0, dir.path().to_owned());
            write_settled(&root.join("refused.pdf"), b"test document");
            if mixed {
                write_settled(&root.join("accepted.txt"), b"separate note");
            }
            let mut engine = Engine::open(state.clone(), platform.clone());
            let id = engine.begin_setup(&root, None).unwrap();
            let kinds = FolderKinds {
                other: false,
                ..FolderKinds::default()
            };
            engine.set_kinds(&id, kinds);
            engine.confirm_folder(&id, Span::All).unwrap();
            let delivery = engine.next_delivery(false).unwrap();
            let refused = vec![
                delivery
                    .events
                    .iter()
                    .find(|e| e.rel_path == "refused.pdf")
                    .unwrap()
                    .id
                    .clone(),
            ];
            let outcome = if mixed {
                DeliveryOutcome::DeliveredWithRefusedContent(refused)
            } else {
                DeliveryOutcome::AllFilesRefused(refused)
            };
            engine.record_outcome(&delivery, outcome);
            let mut reopened = Engine::open(state, platform);
            let mut rules = SupportedList::default();
            rules.document_extensions.insert("docx".into());
            reopened.set_supported_list(rules.clone());
            let fallback = reopened.next_delivery(false).unwrap();
            assert_eq!(fallback.events.len(), 1);
            assert_eq!(fallback.events[0].delivery, DeliveryMode::MetadataOnly);
            assert!(fallback.content_files.is_empty());
            assert_eq!(
                classify::classify_file(
                    Some("pdf"),
                    rules.max_content_bytes + 1,
                    false,
                    None,
                    kinds,
                    &rules
                )
                .1,
                DeliveryMode::MetadataOnly
            );
            assert_eq!(
                classify::classify_file(Some("bin"), 100, false, None, kinds, &rules).1,
                DeliveryMode::Ignore
            );
        }
    }

    #[test]
    fn staging_rechecks_a_queued_note_and_splits_dense_windows() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("selected");
        let platform = FakePlatform::new(2_000_000_000_000, 0, dir.path().to_owned());
        for i in 0..300 {
            write_settled(&root.join(format!("item-{i}.bin")), b"metadata only");
        }
        let mut engine = Engine::open(dir.path().join("app"), platform.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        engine.confirm_folder(&id, Span::All).unwrap();
        let mut received = 0;
        while let Some(delivery) = engine.next_delivery(false) {
            assert!(delivery.events.len() < 300);
            received += delivery.events.len();
            engine.record_outcome(&delivery, DeliveryOutcome::Delivered);
        }
        assert_eq!(received, 300);
        write_settled(&root.join("note.md"), b"private draft");
        engine.scan_all();
        platform.advance_ms(310_000);
        let delivery = engine.next_delivery(false).unwrap();
        fs::remove_file(root.join("note.md")).unwrap();
        assert!(stage_delivery(&delivery, &*platform).is_err());
        engine.scan_all();
        assert!(engine.next_delivery(false).is_none());
    }

    #[test]
    fn dehydrated_file_and_placeholder_folder_never_emit_false_removed() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("OneDrive");
        let state = dir.path().join("app");
        let base_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            + 600_000;
        let platform = FakePlatform::new(base_ms, 0, dir.path().to_owned());

        write_settled(&root.join("report.pdf"), b"%PDF-1.7\nhello\n");
        write_settled(
            &root.join("sub").join("notes.md"),
            b"# nested\nstill here\n",
        );

        let mut engine = Engine::open(state, platform.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        engine.confirm_folder(&id, Span::All).unwrap();
        while let Some(delivery) = engine.next_delivery(false) {
            engine.record_outcome(&delivery, DeliveryOutcome::Delivered);
        }
        assert!(engine.folders()[0].files["report.pdf"].delivered_to_journal);
        assert!(engine.folders()[0].files["sub/notes.md"].delivered_to_journal);

        // OneDrive frees up space on report.pdf and marks sub/ as a cloud placeholder folder.
        platform.set_placeholder(&root.join("report.pdf"), true);
        platform.set_placeholder(&root.join("sub"), true);
        platform.advance_ms(600_000);
        engine.scan_all();
        platform.advance_ms(600_000);

        assert!(
            engine.folders()[0].pending.is_empty(),
            "dehydrating a file or folder must never emit Removed: {:?}",
            engine.folders()[0].pending
        );
        assert!(engine.next_delivery(false).is_none());
        assert!(engine.folders()[0].files.contains_key("report.pdf"));
        assert!(engine.folders()[0].files.contains_key("sub/notes.md"));
    }

    #[test]
    fn private_capture_does_not_become_a_folder_photo() {
        use screenshots_source::privacy::{History, Moment};
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("Pictures");
        let platform = FakePlatform::new(0, 0, d.path().to_path_buf());
        let shot = root.join("Screenshot (2).png");
        write_settled(&shot, b"private");
        let ms = fs::metadata(&shot)
            .unwrap()
            .modified()
            .unwrap()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        platform.ms.store(ms + 600_000, Ordering::SeqCst);
        let m = Moment { ms, offset_s: 0 };
        let h = platform.privacy.get_or_init(|| History::open(d.path(), m));
        h.begin(m).unwrap();
        h.end(m).unwrap();
        write_settled(&root.join("photo.jpg"), b"photo");
        write_settled(&root.join("memo.md"), b"# local");
        let mut engine = Engine::open(d.path().join("app"), platform.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        let preview = engine.preview_folder(&id, Span::All).unwrap();
        assert_eq!(preview.screenshots, 0);
        engine.confirm_folder(&id, Span::All).unwrap();
        engine.scan_all();
        assert!(!engine.folders()[0].files.contains_key("Screenshot (2).png"));
        assert_eq!(
            engine::walk_existing_files_for_opt_in(&root, platform.as_ref())
                .files
                .len(),
            2
        );
        assert!(platform.read_file(&root, &shot, 1024).is_err());
        assert_eq!(
            platform
                .read_file(&root, &root.join("photo.jpg"), 1024)
                .unwrap(),
            b"photo"
        );
    }

    #[test]
    fn cloud_off_never_downloads_and_delivers_details_only_from_metadata() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("OneDrive");
        let state = dir.path().join("app");
        let base_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            + 600_000;
        let platform = FakePlatform::new(base_ms, 0, dir.path().to_owned());
        platform.set_cloud_folder(&root, true);

        let pdf = root.join("deck.pdf");
        let note = root.join("sub").join("memo.md");
        let bin = root.join("data.bin");
        write_settled(&pdf, b"%PDF-1.7\n1234567890\n");
        write_settled(&note, b"# hello\nworld\n");
        write_settled(&bin, b"binary payload never read");
        platform.set_placeholder(&pdf, true);
        platform.set_placeholder(&root.join("sub"), true);
        platform.set_placeholder(&note, true);
        platform.set_placeholder(&bin, true);

        let mut engine = Engine::open(state, platform.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        assert!(!engine.folders()[0].downloads_from_cloud);
        assert!(engine.folders()[0].is_cloud_folder);

        // Preview with downloads OFF: counts cloud_items separately, includes only details-only data.bin.
        let (preview, _) = engine.preview_folder_with_items(&id, Span::All).unwrap();
        assert_eq!(preview.cloud_items, 2);
        assert_eq!(preview.cloud_bytes, 20 + 14);
        assert_eq!(preview.total_items, 1);
        assert_eq!(preview.metadata_only_items, 1);
        assert_eq!(preview.content_items, 0);
        assert!(platform.take_fetched().is_empty());

        engine.confirm_folder(&id, Span::All).unwrap();
        engine.scan_all();
        assert!(platform.take_fetched().is_empty());
        assert_eq!(engine.folders()[0].cloud_waiting, 2);
        assert_eq!(engine.folders()[0].cloud_waiting_bytes, 34);

        // Details-only online-only file delivers from metadata with ZERO download.
        let delivery = engine.next_delivery(false).unwrap();
        assert_eq!(delivery.events.len(), 1);
        assert_eq!(delivery.events[0].rel_path, "data.bin");
        assert_eq!(delivery.events[0].delivery, DeliveryMode::MetadataOnly);
        assert!(delivery.content_files.is_empty());
        let (_meta, parts) = stage_delivery(&delivery, &*platform).unwrap();
        assert_eq!(parts.len(), 1);
        engine.record_outcome(&delivery, DeliveryOutcome::Delivered);
        assert!(platform.take_fetched().is_empty());
        assert!(platform.take_released().is_empty());
    }

    #[test]
    fn cloud_on_downloads_only_eligible_content_skipping_details_out_of_range_over_limit_and_disabled()
     {
        use std::time::{Duration, UNIX_EPOCH};
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("OneDrive");
        let state = dir.path().join("app");
        let now_secs: u64 = 1_790_000_000;
        let platform = FakePlatform::new((now_secs as i64) * 1_000, 0, dir.path().to_owned());
        platform.set_cloud_folder(&root, true);

        let set_mtime = |p: &Path, secs: u64| {
            fs::File::options()
                .write(true)
                .open(p)
                .unwrap()
                .set_modified(UNIX_EPOCH + Duration::from_secs(secs))
                .unwrap();
        };

        let in_range_secs = now_secs - 3_600;
        let old_secs = now_secs - 90 * 86_400; // older than 30 days

        let note = root.join("note.md");
        let doc = root.join("doc.pdf");
        let nested = root.join("sub").join("inner.pdf");
        let bin = root.join("details.bin");
        let old = root.join("old.pdf");
        let huge = root.join("huge.pdf");
        let photo = root.join("disabled.jpg");

        write_settled(&note, b"# recent note");
        write_settled(&doc, b"%PDF-1.7\nok");
        write_settled(&nested, b"%PDF-1.7\nnested");
        write_settled(&bin, b"details only");
        write_settled(&old, b"%PDF-1.7\nold");
        write_settled(&huge, &[b'X'; 200]);
        write_settled(&photo, b"JPEGDATA");

        for (p, t) in [
            (&note, in_range_secs),
            (&doc, in_range_secs - 60),
            (&nested, in_range_secs - 120),
            (&bin, in_range_secs),
            (&old, old_secs),
            (&huge, in_range_secs),
            (&photo, in_range_secs),
        ] {
            set_mtime(p, t);
            platform.set_placeholder(p, true);
        }
        platform.set_placeholder(&root.join("sub"), true);

        let mut engine = Engine::open(state, platform.clone());
        let rules = SupportedList {
            max_content_bytes: 100,
            ..SupportedList::default()
        };
        engine.set_supported_list(rules);

        let id = engine.begin_setup(&root, None).unwrap();
        engine.set_kinds(
            &id,
            FolderKinds {
                photos: false,
                ..FolderKinds::default()
            },
        );
        engine.set_downloads_from_cloud(&id, true);

        let (preview, _) = engine
            .preview_folder_with_items(&id, Span::ThirtyDays)
            .unwrap();
        assert_eq!(preview.cloud_items, 3);
        assert_eq!(preview.content_items, 3);
        // details.bin + huge.pdf (> 100B) + disabled.jpg (photos off, other on) -> 3 metadata-only
        assert_eq!(preview.metadata_only_items, 3);
        assert_eq!(preview.total_items, 6);

        engine.confirm_folder(&id, Span::ThirtyDays).unwrap();
        assert!(platform.take_fetched().is_empty());

        engine.scan_all();
        let fetched: BTreeSet<String> = platform
            .take_fetched()
            .into_iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            fetched,
            BTreeSet::from([
                "doc.pdf".to_owned(),
                "inner.pdf".to_owned(),
                "note.md".to_owned(),
            ])
        );
        let opened = platform.opened_paths.lock().unwrap();
        assert!(opened.contains(&classify::normalize_path(&note)));
        for withheld in [&bin, &old, &huge, &photo] {
            assert!(!opened.contains(&classify::normalize_path(withheld)));
        }
        assert_eq!(engine.folders()[0].cloud_waiting, 0);
    }

    #[test]
    fn cloud_downloads_respect_budget_newest_first_and_ruled_out_passes() {
        use std::time::{Duration, UNIX_EPOCH};
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("OneDrive");
        let state = dir.path().join("app");
        let now_secs: u64 = 1_790_000_000;
        let platform = FakePlatform::new((now_secs as i64) * 1_000, 0, dir.path().to_owned());
        platform.set_cloud_folder(&root, true);

        for i in 1..=20u64 {
            let p = root.join(format!("doc-{i:02}.pdf"));
            write_settled(&p, format!("%PDF-1.7\nitem {i}").as_bytes());
            fs::File::options()
                .write(true)
                .open(&p)
                .unwrap()
                .set_modified(UNIX_EPOCH + Duration::from_secs(now_secs - 10_000 + i * 60))
                .unwrap();
            platform.set_placeholder(&p, true);
        }

        let mut engine = Engine::open(state, platform.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        engine.set_downloads_from_cloud(&id, true);
        engine.confirm_folder(&id, Span::All).unwrap();

        // 1. Ruled-out passes must never download.
        engine.pause_folder(&id);
        engine.scan_all();
        assert!(platform.take_fetched().is_empty());
        engine.resume_folder(&id);

        // Whole-computer pause (allow_cloud_fetch = false)
        engine.scan_all_with_options(false, CloudDownloadPauseReason::None, None);
        assert!(platform.take_fetched().is_empty());

        for reason in [
            CloudDownloadPauseReason::BatterySaver,
            CloudDownloadPauseReason::MeteredNetwork,
            CloudDownloadPauseReason::SystemSuspending,
            CloudDownloadPauseReason::Offline,
        ] {
            platform.set_pause_reason(reason);
            engine.scan_all();
            assert!(
                platform.take_fetched().is_empty(),
                "must not download during {reason:?}"
            );
            assert_eq!(engine.folders()[0].cloud_pause_reason, reason);
        }
        platform.set_pause_reason(CloudDownloadPauseReason::None);

        // 2. Bounded per-check budget: max 16 newest first.
        engine.scan_all();
        let first_batch: Vec<String> = platform
            .take_fetched()
            .into_iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(first_batch.len(), CLOUD_MAX_FILES_PER_CHECK);
        assert_eq!(first_batch[0], "doc-20.pdf");
        assert_eq!(first_batch[15], "doc-05.pdf");
        assert_eq!(engine.folders()[0].cloud_waiting, 4);

        // Next check brings in the remaining 4 oldest.
        engine.scan_all();
        let second_batch: Vec<String> = platform
            .take_fetched()
            .into_iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            second_batch,
            vec!["doc-04.pdf", "doc-03.pdf", "doc-02.pdf", "doc-01.pdf"]
        );
        assert_eq!(engine.folders()[0].cloud_waiting, 0);
    }

    #[test]
    fn cloud_failing_file_is_set_aside_with_backoff_and_rest_still_come() {
        use std::time::{Duration, UNIX_EPOCH};
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("OneDrive");
        let state = dir.path().join("app");
        let now_secs: u64 = 1_790_000_000;
        let platform = FakePlatform::new((now_secs as i64) * 1_000, 0, dir.path().to_owned());

        let broken = root.join("broken.pdf");
        let good1 = root.join("good1.pdf");
        let good2 = root.join("good2.pdf");
        for (p, age) in [(&broken, 100u64), (&good1, 200u64), (&good2, 300u64)] {
            write_settled(p, b"%PDF-1.7\nbody");
            fs::File::options()
                .write(true)
                .open(p)
                .unwrap()
                .set_modified(UNIX_EPOCH + Duration::from_secs(now_secs - age))
                .unwrap();
            platform.set_placeholder(p, true);
        }
        platform.set_fetch_failure(&broken, true);

        let mut engine = Engine::open(state, platform.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        engine.set_downloads_from_cloud(&id, true);
        engine.confirm_folder(&id, Span::All).unwrap();

        // Pass 1: broken.pdf (newest) fails -> set aside 30m, backoff 2m.
        engine.scan_all();
        assert_eq!(platform.take_fetched().len(), 1);
        assert_eq!(engine.folders()[0].cloud_waiting, 3);

        // Pass 2: 1 minute later (still inside 2-minute backoff) -> zero attempts.
        platform.advance_ms(60_000);
        engine.scan_all();
        assert!(platform.take_fetched().is_empty());

        // Pass 3: 2 more minutes later (past 2m backoff, inside 30m set-aside) -> good1 & good2 come in!
        platform.advance_ms(120_000);
        engine.scan_all();
        let fetched: Vec<String> = platform
            .take_fetched()
            .into_iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(fetched, vec!["good1.pdf", "good2.pdf"]);
        assert_eq!(engine.folders()[0].cloud_waiting, 1);

        // Pass 4: 30 minutes later, broken.pdf recovers and comes in.
        platform.set_fetch_failure(&broken, false);
        platform.advance_ms(CLOUD_FILE_SET_ASIDE_MS + 1_000);
        engine.scan_all();
        let retry: Vec<String> = platform
            .take_fetched()
            .into_iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(retry, vec!["broken.pdf"]);
        assert_eq!(engine.folders()[0].cloud_waiting, 0);
    }

    #[test]
    fn cloud_releases_only_what_this_app_downloaded_after_ack_and_only_if_unchanged() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("OneDrive");
        let state = dir.path().join("app");
        let base_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            + 600_000;
        let platform = FakePlatform::new(base_ms, 0, dir.path().to_owned());

        let local = root.join("already-local.pdf");
        let fetched = root.join("from-cloud.pdf");
        let owner_opened = root.join("owner-hydrated.pdf");
        let edited = root.join("edited-before-ack.pdf");
        write_settled(&local, b"%PDF-1.7\nlocal");
        write_settled(&fetched, b"%PDF-1.7\ncloud");
        write_settled(&owner_opened, b"%PDF-1.7\nowner");
        write_settled(&edited, b"%PDF-1.7\nedited");

        platform.set_placeholder(&fetched, true);
        platform.set_placeholder(&owner_opened, true);
        platform.set_already_local_on_fetch(&owner_opened);
        platform.set_placeholder(&edited, true);

        let mut engine = Engine::open(state, platform.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        engine.set_downloads_from_cloud(&id, true);
        engine.confirm_folder(&id, Span::All).unwrap();
        engine.scan_all();

        // Turn off downloads right after fetching: already-downloaded copies
        // MUST still release once acknowledged!
        engine.set_downloads_from_cloud(&id, false);

        // Before delivery & on Hold: nothing released.
        assert!(platform.take_released().is_empty());
        let d_hold = engine.next_delivery(false).unwrap();
        engine.record_outcome(&d_hold, DeliveryOutcome::Hold);
        assert!(platform.take_released().is_empty());

        // Owner edits `edited-before-ack.pdf` on disk before journal acknowledges.
        platform.advance_ms(60_000);
        write_settled(&edited, b"%PDF-1.7\nedited by owner locally now longer");

        while let Some(delivery) = engine.next_delivery(false) {
            engine.record_outcome(&delivery, DeliveryOutcome::Delivered);
        }
        // Releases are queued off-lock; flush them now.
        engine.flush_cloud_releases();

        let released: Vec<String> = platform
            .take_released()
            .into_iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(released, vec!["from-cloud.pdf"]);
        assert!(platform.is_cloud_placeholder(&fetched, &fs::symlink_metadata(&fetched).unwrap()));
        assert!(!platform.is_cloud_placeholder(&local, &fs::symlink_metadata(&local).unwrap()));
        assert!(
            !platform
                .is_cloud_placeholder(&owner_opened, &fs::symlink_metadata(&owner_opened).unwrap())
        );
        assert!(!platform.is_cloud_placeholder(&edited, &fs::symlink_metadata(&edited).unwrap()));
    }

    #[test]
    fn local_transcript_detection_does_not_expand_cloud_downloads() {
        for (downloads, documents) in [(false, false), (false, true), (true, false), (true, true)] {
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path().join("OneDrive");
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as i64;
            let platform = FakePlatform::new(now + 600_000, 0, dir.path().to_owned());
            platform.set_cloud_folder(&root, true);
            for name in ["table.csv", "sheet.tsv", "page.html"] {
                let path = root.join(name);
                write_settled(&path, b"ordinary document");
                platform.set_placeholder(&path, true);
            }
            let mut engine = Engine::open(dir.path().join("state"), platform.clone());
            engine.set_supported_list(crate::wire::parse_supported_list(br#"{"kinds":{"documents":{"extensions":["pdf","csv","tsv","html"]},"transcripts":{"extensions":["vtt","json","tsv","csv","html"]}}}"#).unwrap());
            let id = engine.begin_setup(&root, None).unwrap();
            engine.set_kinds(
                &id,
                FolderKinds {
                    documents,
                    transcripts: true,
                    ..FolderKinds::default()
                },
            );
            engine.set_downloads_from_cloud(&id, downloads);
            engine.confirm_folder(&id, Span::All).unwrap();
            engine.scan_all();
            assert_eq!(
                platform.take_fetched().len(),
                if downloads && documents { 3 } else { 0 }
            );
        }
    }

    #[test]
    fn ambiguous_ignored_cloud_file_releases_immediately_and_never_redownloads() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("OneDrive");
        let state = dir.path().join("app");
        let base_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            + 600_000;
        let platform = FakePlatform::new(base_ms, 0, dir.path().to_owned());

        let config = root.join("config.json");
        write_settled(&config, br#"{"port":8080}"#);
        platform.set_placeholder(&config, true);

        let mut engine = Engine::open(state, platform.clone());
        let mut rules = SupportedList::default();
        rules.transcript_extensions.insert("json".into());
        engine.set_supported_list(rules);

        let id = engine.begin_setup(&root, None).unwrap();
        engine.set_kinds(
            &id,
            FolderKinds {
                notes: false,
                documents: false,
                transcripts: true,
                screenshots: false,
                photos: false,
                other: false,
            },
        );
        engine.set_downloads_from_cloud(&id, true);
        engine.confirm_folder(&id, Span::All).unwrap();

        // Scan 1: fetches config.json to inspect transcript layout, classifies as Ignore, queues release.
        engine.scan_all();
        engine.flush_cloud_releases();
        assert_eq!(platform.take_fetched().len(), 1);
        assert_eq!(platform.take_released().len(), 1);
        assert!(engine.next_delivery(false).is_none());

        // Scan 2: remembered in ledger as Ignore -> zero re-downloads!
        engine.scan_all();
        assert!(platform.take_fetched().is_empty());
        assert_eq!(engine.folders()[0].cloud_waiting, 0);
    }

    #[test]
    fn stale_cloud_requested_after_redehydration_never_releases_owner_opened_file() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("OneDrive");
        let state = dir.path().join("app");
        let base_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            + 600_000;
        let platform = FakePlatform::new(base_ms, 0, dir.path().to_owned());

        let doc = root.join("plan.pdf");
        write_settled(&doc, b"%PDF-1.7\noriginal\n");
        platform.set_placeholder(&doc, true);

        let mut engine = Engine::open(state, platform.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        engine.set_downloads_from_cloud(&id, true);
        engine.confirm_folder(&id, Span::All).unwrap();

        // App downloads plan.pdf, queues it, then before delivery the OS dehydrates
        // it and the owner turns the switch off, then opens it themselves locally.
        engine.scan_all();
        assert_eq!(platform.take_fetched().len(), 1);
        platform.set_placeholder(&doc, true);
        engine.set_downloads_from_cloud(&id, false);
        engine.scan_all();
        assert!(engine.folders()[0].pending.is_empty());

        // Owner later opens plan.pdf locally (hydrated by owner, NOT the app).
        platform.set_placeholder(&doc, false);
        engine.scan_all();
        let del = engine
            .next_delivery(false)
            .expect("owner-opened doc queues");
        assert!(
            !engine.folders()[0].files["plan.pdf"].fetched_from_cloud,
            "owner-opened file must not be marked fetched_from_cloud"
        );
        engine.record_outcome(&del, DeliveryOutcome::Delivered);
        engine.flush_cloud_releases();
        assert!(
            platform.take_released().is_empty(),
            "owner-opened file must never be released due to stale cloud_requested state"
        );
        assert!(!platform.is_cloud_placeholder(&doc, &fs::symlink_metadata(&doc).unwrap()));
    }

    #[test]
    fn busy_release_retries_later_while_keep_local_clears_ownership() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("OneDrive");
        let state = dir.path().join("app");
        let base_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            + 600_000;
        let platform = FakePlatform::new(base_ms, 0, dir.path().to_owned());

        let busy_doc = root.join("reading.pdf");
        let edited_doc = root.join("edited.pdf");
        write_settled(&busy_doc, b"%PDF-1.7\nreading\n");
        write_settled(&edited_doc, b"%PDF-1.7\nedited\n");
        platform.set_placeholder(&busy_doc, true);
        platform.set_placeholder(&edited_doc, true);

        let mut engine = Engine::open(state, platform.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        engine.set_downloads_from_cloud(&id, true);
        engine.confirm_folder(&id, Span::All).unwrap();
        engine.scan_all();

        // Owner has `reading.pdf` open when journal acknowledges, and edits `edited.pdf`.
        platform.set_busy_release(&busy_doc, true);
        platform.advance_ms(60_000);
        write_settled(&edited_doc, b"%PDF-1.7\nedited longer by owner\n");

        while let Some(del) = engine.next_delivery(false) {
            engine.record_outcome(&del, DeliveryOutcome::Delivered);
        }

        // First off-lock release pass: `reading.pdf` is Busy (kept queued for retry),
        // `edited.pdf` returns KeepLocal (ownership cleared, removed from queue).
        engine.flush_cloud_releases();
        assert!(platform.take_released().is_empty());
        assert!(engine.folders()[0].files["reading.pdf"].fetched_from_cloud);
        assert!(!engine.folders()[0].files["edited.pdf"].fetched_from_cloud);
        assert_eq!(engine.folders()[0].pending_cloud_releases.len(), 1);
        assert_eq!(
            engine.folders()[0].pending_cloud_releases[0].rel_path,
            "reading.pdf"
        );

        // Before retry backoff elapses, nothing is due yet.
        assert!(engine.take_due_cloud_releases(16).is_empty());

        // Owner closes `reading.pdf`; once backoff elapses, it releases cleanly.
        platform.set_busy_release(&busy_doc, false);
        platform.advance_ms(CLOUD_RELEASE_RETRY_MS + 1_000);
        engine.flush_cloud_releases();
        assert_eq!(platform.take_released().len(), 1);
        assert!(engine.folders()[0].pending_cloud_releases.is_empty());
        assert!(!engine.folders()[0].files["reading.pdf"].fetched_from_cloud);
        assert!(
            platform.is_cloud_placeholder(&busy_doc, &fs::symlink_metadata(&busy_doc).unwrap())
        );
        assert!(
            !platform
                .is_cloud_placeholder(&edited_doc, &fs::symlink_metadata(&edited_doc).unwrap())
        );
    }

    #[test]
    fn turning_folder_off_still_releases_a_busy_download_later() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("OneDrive");
        let state = dir.path().join("app");
        let base_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            + 600_000;
        let platform = FakePlatform::new(base_ms, 0, dir.path().to_owned());

        let doc = root.join("reading.pdf");
        write_settled(&doc, b"%PDF-1.7\nreading\n");
        platform.set_placeholder(&doc, true);

        let mut engine = Engine::open(state, platform.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        engine.set_downloads_from_cloud(&id, true);
        engine.confirm_folder(&id, Span::All).unwrap();
        engine.scan_all();
        assert_eq!(platform.take_fetched().len(), 1);

        // The journal has the file, but the owner has it open, so release is Busy.
        platform.set_busy_release(&doc, true);
        while let Some(del) = engine.next_delivery(false) {
            engine.record_outcome(&del, DeliveryOutcome::Delivered);
        }
        engine.flush_cloud_releases();
        assert!(platform.take_released().is_empty());
        assert_eq!(engine.folders()[0].pending_cloud_releases.len(), 1);

        // Turning the folder off must not strand the copy this app downloaded.
        assert!(engine.turn_off_folder(&id));
        assert_eq!(engine.folders()[0].pending_cloud_releases.len(), 1);

        platform.set_busy_release(&doc, false);
        platform.advance_ms(CLOUD_RELEASE_RETRY_MS + 1_000);
        engine.flush_cloud_releases();
        assert_eq!(platform.take_released().len(), 1);
        assert!(engine.folders()[0].pending_cloud_releases.is_empty());
        assert!(platform.is_cloud_placeholder(&doc, &fs::symlink_metadata(&doc).unwrap()));
    }

    #[test]
    fn unpopulated_cloud_dir_is_deferred_while_paused_without_false_removed() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("OneDrive");
        let state = dir.path().join("app");
        let base_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            + 600_000;
        let platform = FakePlatform::new(base_ms, 0, dir.path().to_owned());

        let sub = root.join("nested");
        let doc = sub.join("report.pdf");
        write_settled(&doc, b"%PDF-1.7\nnested\n");

        let mut engine = Engine::open(state, platform.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        engine.confirm_folder(&id, Span::All).unwrap();
        let del = engine.next_delivery(false).expect("initial delivery");
        engine.record_outcome(&del, DeliveryOutcome::Delivered);

        // Mark `nested/` as an unpopulated cloud placeholder dir while metered.
        platform.set_placeholder(&sub, true);
        platform.set_pause_reason(CloudDownloadPauseReason::MeteredNetwork);
        engine.scan_all();
        platform.advance_ms(6 * 60 * 1_000);
        engine.scan_all();
        assert!(
            engine.folders()[0].pending.is_empty(),
            "deferring an unpopulated cloud placeholder folder while metered must never emit Removed"
        );
    }

    #[test]
    fn transient_reparse_query_error_marks_walk_incomplete_without_false_removed() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("OneDrive");
        let state = dir.path().join("app");
        let base_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            + 600_000;
        let platform = FakePlatform::new(base_ms, 0, dir.path().to_owned());

        let doc = root.join("report.pdf");
        write_settled(&doc, b"%PDF-1.7\nreport\n");

        let mut engine = Engine::open(state, platform.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        engine.confirm_folder(&id, Span::All).unwrap();
        let del = engine.next_delivery(false).expect("initial delivery");
        engine.record_outcome(&del, DeliveryOutcome::Delivered);

        // Transient error querying reparse tag must treat walk as incomplete, not deleted.
        platform.set_reparse_error(&doc, true);
        engine.scan_all();
        platform.advance_ms(6 * 60 * 1_000);
        engine.scan_all();
        assert!(
            engine.folders()[0].pending.is_empty(),
            "transient reparse-tag query failure must never emit Removed"
        );
    }

    #[test]
    fn dehydrated_pending_content_file_unwedges_instead_of_stalling() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("OneDrive");
        let state = dir.path().join("app");
        let base_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            + 600_000;
        let platform = FakePlatform::new(base_ms, 0, dir.path().to_owned());

        let doc = root.join("queued.pdf");
        write_settled(&doc, b"%PDF-1.7\nqueued\n");

        let mut engine = Engine::open(state, platform.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        engine.confirm_folder(&id, Span::All).unwrap();
        assert_eq!(engine.folders()[0].pending.len(), 1);

        // Before delivery completes, OneDrive frees up space on queued.pdf.
        platform.set_placeholder(&doc, true);
        engine.scan_all();
        assert!(
            engine.folders()[0].pending.is_empty(),
            "dehydrated queued Content event must un-wedge back to cloud_waiting"
        );
        assert_eq!(engine.folders()[0].cloud_waiting, 1);

        // Turning cloud downloads ON recovers and delivers it cleanly.
        engine.set_downloads_from_cloud(&id, true);
        engine.scan_all();
        assert_eq!(platform.take_fetched().len(), 1);
        let del = engine.next_delivery(false).expect("recovered delivery");
        assert_eq!(del.events[0].rel_path, "queued.pdf");
        assert!(engine.folders()[0].files["queued.pdf"].fetched_from_cloud);
    }

    #[test]
    fn restart_setup_readmits_previously_delivered_online_only_files() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("OneDrive");
        let state = dir.path().join("app");
        let base_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            + 600_000;
        let platform = FakePlatform::new(base_ms, 0, dir.path().to_owned());

        let doc = root.join("older.pdf");
        write_settled(&doc, b"%PDF-1.7\nolder\n");

        let mut engine = Engine::open(state, platform.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        engine.confirm_folder(&id, Span::All).unwrap();
        let del = engine.next_delivery(false).expect("initial delivery");
        engine.record_outcome(&del, DeliveryOutcome::Delivered);

        // OneDrive later frees up space on older.pdf, then the owner restarts setup.
        platform.set_placeholder(&doc, true);
        engine.restart_setup();
        let id2 = engine.begin_setup(&root, None).unwrap();
        let preview = engine.preview_folder(&id2, Span::All).unwrap();
        assert_eq!(preview.cloud_items, 1);
        engine.confirm_folder(&id2, Span::All).unwrap();
        assert_eq!(engine.folders()[0].cloud_waiting, 1);

        // Turning downloads ON brings older.pdf back in cleanly.
        engine.set_downloads_from_cloud(&id2, true);
        engine.scan_all();
        assert_eq!(platform.take_fetched().len(), 1);
    }

    #[test]
    fn out_of_range_modified_cloud_placeholder_stays_excluded() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("OneDrive");
        let state = dir.path().join("app");
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        // Set platform clock 2 years ahead of file mtime so Span::ThirtyDays excludes the file.
        let platform = FakePlatform::new(now_ms + 730 * 86_400_000, 0, dir.path().to_owned());

        let old_doc = root.join("ancient.pdf");
        write_settled(&old_doc, b"%PDF-1.7\nold\n");
        platform.set_placeholder(&old_doc, true);

        let mut engine = Engine::open(state, platform.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        engine.set_downloads_from_cloud(&id, true);
        engine.confirm_folder(&id, Span::ThirtyDays).unwrap();
        engine.scan_all();
        assert!(platform.take_fetched().is_empty());
        assert_eq!(engine.folders()[0].cloud_waiting, 0);

        // Rewrite with slightly larger size while mtime is still far before span_from_ms.
        write_settled(&old_doc, b"%PDF-1.7\nold-still-ancient\n");
        platform.set_placeholder(&old_doc, true);
        engine.scan_all();
        assert!(
            platform.take_fetched().is_empty(),
            "modified cloud placeholder still before span_from_ms must never download"
        );
        assert_eq!(engine.folders()[0].cloud_waiting, 0);
    }

    fn minimal_jpeg_with_exif_date(dt: &str) -> Vec<u8> {
        let mut tiff = Vec::new();
        tiff.extend_from_slice(b"II");
        tiff.extend_from_slice(&42u16.to_le_bytes());
        tiff.extend_from_slice(&8u32.to_le_bytes());
        tiff.extend_from_slice(&1u16.to_le_bytes());
        tiff.extend_from_slice(&0x8769u16.to_le_bytes());
        tiff.extend_from_slice(&4u16.to_le_bytes());
        tiff.extend_from_slice(&1u32.to_le_bytes());
        let exif_ifd_offset: u32 = 8 + 2 + 12 + 4;
        tiff.extend_from_slice(&exif_ifd_offset.to_le_bytes());
        tiff.extend_from_slice(&0u32.to_le_bytes());

        let mut dt_bytes = dt.as_bytes().to_vec();
        dt_bytes.push(0);
        let dt_offset: u32 = exif_ifd_offset + 2 + 12 + 4;
        tiff.extend_from_slice(&1u16.to_le_bytes());
        tiff.extend_from_slice(&0x9003u16.to_le_bytes());
        tiff.extend_from_slice(&2u16.to_le_bytes());
        tiff.extend_from_slice(&(dt_bytes.len() as u32).to_le_bytes());
        tiff.extend_from_slice(&dt_offset.to_le_bytes());
        tiff.extend_from_slice(&0u32.to_le_bytes());
        tiff.extend_from_slice(&dt_bytes);

        let mut app1_payload = b"Exif\0\0".to_vec();
        app1_payload.extend_from_slice(&tiff);
        let app1_len = (app1_payload.len() + 2) as u16;

        let mut jpg = vec![0xFF, 0xD8, 0xFF, 0xE1];
        jpg.extend_from_slice(&app1_len.to_be_bytes());
        jpg.extend_from_slice(&app1_payload);
        jpg.extend_from_slice(&[
            0xFF, 0xC0, 0x00, 0x0B, 0x08, 0x00, 0x50, 0x00, 0x64, 0x01, 0x01, 0x11, 0x00,
        ]);
        jpg.extend_from_slice(&[0xFF, 0xD9]);
        jpg
    }

    #[test]
    fn shared_photo_path_keeps_folder_activity_metadata_only_and_never_hydrates_unselected_placeholders()
     {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Mixed");
        let state = dir.path().join("app");
        let base_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            + 600_000;
        let platform = FakePlatform::new(base_ms, 0, dir.path().to_owned());

        let jpg_bytes = minimal_jpeg_with_exif_date("2025:06:15 10:20:30");
        let local_photo = root.join("local.jpg");
        let cloud_jpg = root.join("cloud_photo.jpg");
        let cloud_png = root.join("cloud_pic.png");
        let note = root.join("note.md");
        let pkg_photo = root.join("My.photoslibrary").join("hidden.jpg");
        write_settled(&local_photo, &jpg_bytes);
        write_settled(&cloud_jpg, &jpg_bytes);
        write_settled(&cloud_png, &jpg_bytes);
        write_settled(&note, b"hello mixed folder\n");
        write_settled(&pkg_photo, &jpg_bytes);
        platform.set_placeholder(&cloud_jpg, true);
        platform.set_placeholder(&cloud_png, true);

        let mut engine = Engine::open(state, platform.clone());
        engine.set_journal_lists_folder_photos(Some(true));
        let id = engine.begin_setup(&root, None).unwrap();
        assert_eq!(engine.folders()[0].photo_path_opted_in, Some(true));

        let (preview, estimate_items) = engine
            .preview_folder_with_items(&id, Span::All)
            .expect("preview");
        assert_eq!(preview.photos, 3);
        assert_eq!(preview.notes, 1);
        assert_eq!(preview.cloud_items, 0);
        assert!(
            estimate_items
                .iter()
                .any(|i| i.path == "note.md" && i.has_content)
        );
        assert!(
            estimate_items
                .iter()
                .filter(|i| i.path.ends_with(".jpg") || i.path.ends_with(".png"))
                .all(|i| !i.has_content),
        );

        engine.set_downloads_from_cloud(&id, true);
        engine.confirm_folder(&id, Span::All).unwrap();
        engine.run_pending_photo_probes();

        // Reconnect supported list must NEVER promote photos or .png placeholders to Content.
        let negotiated = SupportedList {
            ruleset_version: 9,
            ..Default::default()
        };
        engine.set_supported_list(negotiated);

        assert!(platform.take_fetched().is_empty());
        let counters = engine.photo_counters().snapshot();
        assert_eq!(counters.remote_hydrations, 0);
        assert_eq!(counters.full_reads, 0);
        assert_eq!(counters.original_hashes, 0);
        assert_eq!(counters.header_reads, 1);

        let del = engine.next_delivery(false).expect("mixed segment");
        assert_eq!(del.content_files.len(), 1);
        assert_eq!(del.content_files[0].rel_path, "note.md");
        assert!(
            del.events
                .iter()
                .filter(|e| e.kind == FileKind::Photo)
                .all(|e| e.delivery == DeliveryMode::MetadataOnly)
        );
        assert!(
            !del.events
                .iter()
                .any(|e| e.rel_path.contains(".photoslibrary")),
        );

        let (start, batches, _finish) = engine
            .next_photo_full_scan(&id, "TestWinPC")
            .expect("full photo scan");
        assert_eq!(start.device_kind.as_deref(), Some("windows"));
        assert_eq!(start.total_items, 3);
        let cands = &batches[0].candidates;
        assert!(cands.iter().any(|c| c.relative_path == "local.jpg"
            && c.availability
                == solstone_folder_sync::photo_contract::CloudAvailability::LocalAvailable
            && !matches!(
                c.capture_time,
                solstone_folder_sync::photo_contract::CaptureTimeEvidence::Missing
            )));
        assert!(cands.iter().any(|c| c.relative_path == "cloud_photo.jpg"
            && c.availability
                == solstone_folder_sync::photo_contract::CloudAvailability::CloudOnly));
        assert!(cands.iter().any(|c| c.relative_path == "cloud_pic.png"
            && c.availability
                == solstone_folder_sync::photo_contract::CloudAvailability::CloudOnly));
    }

    #[test]
    fn existing_folder_opt_in_excludes_pre_existing_across_renames_until_history_unlocked() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("LegacyPhotos");
        let state = dir.path().join("app");
        let base_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            + 600_000;
        let platform = FakePlatform::new(base_ms, 0, dir.path().to_owned());

        let jpg_bytes = minimal_jpeg_with_exif_date("2025:01:02 03:04:05");
        let old_photo = root.join("old.jpg");
        write_settled(&old_photo, &jpg_bytes);
        platform.set_file_id(
            "old.jpg",
            "00000000000000000000000000000001:133000000000000000",
        );

        let mut engine = Engine::open(state, platform.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        engine.confirm_folder(&id, Span::All).unwrap();
        assert_eq!(engine.folders()[0].photo_path_opted_in, None);

        engine.set_journal_lists_folder_photos(Some(true));
        assert_eq!(engine.folders()[0].photo_path_opted_in, None);
        assert!(engine.photo_sync_folder_ids().is_empty());

        assert!(engine.set_photo_path(&id, true, false));
        let (start, batches, _finish) = engine
            .next_photo_full_scan(&id, "TestWinPC")
            .expect("bootstrap 0-item scan");
        assert_eq!(start.total_items, 0);
        assert!(batches.is_empty());

        let status = solstone_folder_sync::photo_contract::PhotoCollectionStatus {
            contract_version: 1,
            collection: solstone_folder_sync::photo_contract::PhotoCollectionRef::Folder {
                device_cid: "dev-1".to_owned(),
                folder_id: id.clone(),
            },
            display_name: "LegacyPhotos".to_owned(),
            state: solstone_folder_sync::photo_contract::PhotoCollectionState::On,
            substate: "idle".to_owned(),
            interpretation: Some(FolderInterpretation::Mixed),
            keep_originals: false,
            selection_revision: Some("sel-1".to_owned()),
            attention: None,
            device_attention: Vec::new(),
            counts: solstone_folder_sync::photo_contract::PhotoCollectionCounts::default(),
            history_estimates: Default::default(),
            upgrade_state:
                solstone_folder_sync::photo_contract::FolderPhotoUpgradeState::SharedPhotoPathActive,
            recognized_export: None,
        };
        engine.mark_photo_full_scan_completed(&id, status.clone());
        let cfg = engine
            .next_photo_configure(&id)
            .expect("bootstrap configure");
        assert_eq!(
            cfg.initial_range,
            Some(solstone_folder_sync::photo_contract::RangeSpec::none())
        );
        assert!(cfg.range.is_none());
        assert!(cfg.widen_range.is_none());
        assert!(cfg.interpretation.is_none());
        assert!(cfg.keep_originals.is_none());
        assert!(cfg.paused.is_none());
        engine.mark_photo_configure_applied(&id, &cfg, status.clone());

        fs::rename(&old_photo, root.join("old_renamed.jpg")).unwrap();
        platform.set_file_id(
            "old_renamed.jpg",
            "00000000000000000000000000000001:133000000000000000",
        );
        let new_photo = root.join("new.jpg");
        write_settled(&new_photo, &jpg_bytes);
        platform.set_file_id(
            "new.jpg",
            "00000000000000000000000000000002:133000000000000099",
        );

        engine.scan_all();
        let changes = engine.next_photo_changes(&id);
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].added_or_updated.len(), 1);
        assert_eq!(changes[0].added_or_updated[0].relative_path, "new.jpg");

        let doc_before = engine.document(
            Vec::new(),
            FacetsAvailability::Ready,
            false,
            true,
            false,
            Some(true),
        );
        assert!(doc_before.folders[0].has_held_out_photo_history);
        assert!(!doc_before.folders[0].older_photo_history_scanned);
        assert!(!doc_before.folders[0].photo_history_opted_in);

        // Explicit ScanOlderPhotoHistory scans held-out old_renamed.jpg metadata-only
        // WITHOUT sending any explicit historical range or widen_range!
        assert!(engine.scan_older_photo_history(&id));
        assert!(
            engine.next_photo_full_scan(&id, "TestWinPC").is_none(),
            "ScanOlderPhotoHistory must wait for walk+probe before emitting full scan"
        );
        engine.scan_all();
        let (start2, batches2, _) = engine
            .next_photo_full_scan(&id, "TestWinPC")
            .expect("history full scan");
        assert!(
            !start2.activate,
            "ScanOlderPhotoHistory routine scan must send activate: false"
        );
        assert_eq!(start2.total_items, 2);
        assert!(
            batches2[0]
                .candidates
                .iter()
                .any(|c| c.relative_path == "old_renamed.jpg")
        );
        let mut status_choose = status;
        status_choose.state = solstone_folder_sync::photo_contract::PhotoCollectionState::SettingUp;
        status_choose.substate = "choose".to_owned();
        status_choose.upgrade_state =
            solstone_folder_sync::photo_contract::FolderPhotoUpgradeState::PendingChoice;
        engine.mark_photo_full_scan_completed(&id, status_choose);
        let doc_scanned = engine.document(
            Vec::new(),
            FacetsAvailability::Ready,
            false,
            true,
            false,
            Some(true),
        );
        assert!(!doc_scanned.folders[0].has_held_out_photo_history);
        assert!(doc_scanned.folders[0].older_photo_history_scanned);
        assert!(!doc_scanned.folders[0].photo_history_opted_in);
        if let Some(cfg2) = engine.next_photo_configure(&id) {
            assert!(cfg2.range.is_none());
            assert!(cfg2.widen_range.is_none());
            assert_eq!(
                cfg2.initial_range,
                Some(solstone_folder_sync::photo_contract::RangeSpec::none())
            );
        }
    }

    struct Recovery {
        dir: tempfile::TempDir,
        platform: Arc<FakePlatform>,
        state: PathBuf,
        root: PathBuf,
        id: String,
        path: PathBuf,
        backup: PathBuf,
    }

    impl Recovery {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path().join("cloud");
            fs::create_dir(&root).unwrap();
            let platform = FakePlatform::new(2_000_000_000_000, 0, dir.path().to_owned());
            let state = dir.path().join("state");
            let mut engine = Engine::open(state.clone(), platform.clone());
            engine.set_journal_lists_folder_photos(Some(true));
            let id = engine.begin_setup(&root, None).unwrap();
            engine.confirm_folder(&id, Span::All).unwrap();
            let path = state
                .join("photos")
                .join(format!("{id}.cloud_requested.json"));
            let backup = path.with_extension("json.bak");
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            let f = Self {
                dir,
                platform,
                state,
                root,
                id,
                path,
                backup,
            };
            f.download("a.jpg");
            f
        }

        fn open(&self) -> Engine {
            Engine::open(self.state.clone(), self.platform.clone())
        }

        fn download(&self, name: &str) {
            self.platform.set_file_id(name, name);
            let file = self.root.join(name);
            write_settled(&file, b"photo");
            let mt = fs::metadata(&file)
                .unwrap()
                .modified()
                .unwrap()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos() as i128;
            record_photo_cloud_hydrated_sidecar(
                &self.state,
                &self.id,
                &classify::normalize_path(&self.root),
                name,
                PhotoStamp {
                    inode: file_id_to_inode(name),
                    size_bytes: 5,
                    mtime_ns: mt,
                },
            );
        }
    }

    #[tokio::test]
    async fn cloud_sidecar_save_failure_never_reaches_worker_before_restart() {
        for startup in [false, true] {
            let f = Recovery::new();
            let bytes = fs::read(&f.path).unwrap();
            fs::remove_file(&f.path).unwrap();
            let mut engine = f.open();
            let blocked = f.state.join("ledger.json.tmp");
            fs::create_dir(&blocked).unwrap();
            fs::write(&f.backup, bytes).unwrap();
            if startup {
                engine = f.open();
            } else {
                engine.absorb_photo_cloud_requested_sidecar(&f.id);
            }
            let mut state = Some(engine);
            worker::drain_for_test(&mut state).await;
            assert!(f.platform.take_released().is_empty());
            assert!(
                state.unwrap().folders()[0]
                    .pending_cloud_releases
                    .is_empty()
            );
            assert!(f.backup.exists());
            fs::remove_dir(blocked).unwrap();
            f.download("b.jpg");
            let mut recovered = Some(f.open());
            assert!(!f.path.exists() && !f.backup.exists());
            worker::drain_for_test(&mut recovered).await;
            assert_eq!(f.platform.take_released().len(), 2);
            f.platform.set_placeholder(&f.root.join("a.jpg"), false);
            f.open().flush_cloud_releases();
            assert!(f.platform.take_released().is_empty());
        }
    }

    #[test]
    fn cloud_sidecar_bad_primary_survives_startup_and_another_download() {
        for invalid in [
            None,
            Some("["),
            Some(r#"[{"rel_path":"../escape.jpg","size_bytes":1,"mtime_ns":1}]"#),
        ] {
            let f = Recovery::new();
            fs::rename(&f.path, &f.backup).unwrap();
            let backup = fs::read(&f.backup).unwrap();
            if let Some(contents) = invalid {
                fs::write(&f.path, contents).unwrap();
            } else {
                fs::create_dir(&f.path).unwrap();
            }
            f.open().flush_cloud_releases();
            f.download("b.jpg");
            assert_eq!(fs::read(&f.backup).unwrap(), backup);
            assert!(f.platform.take_released().is_empty());
            if let Some(contents) = invalid {
                assert_eq!(fs::read(&f.path).unwrap(), contents.as_bytes());
                fs::remove_file(&f.path).unwrap();
            } else {
                fs::remove_dir(&f.path).unwrap();
            }
            f.open().flush_cloud_releases();
            assert_eq!(f.platform.take_released().len(), 1);
        }
    }

    #[tokio::test]
    async fn cloud_sidecar_failed_claim_allows_documents_and_failed_busy_save_holds() {
        let f = Recovery::new();
        drop(f.open());
        let ledger = f.state.join("ledger.json");
        let mut data: serde_json::Value =
            serde_json::from_slice(&fs::read(&ledger).unwrap()).unwrap();
        let jobs = data["folders"][0]["pending_cloud_releases"]
            .as_array_mut()
            .unwrap();
        let mut note = jobs[0].clone();
        note.as_object_mut().unwrap().remove("photo_inode");
        note["rel_path"] = "note.md".into();
        jobs.push(note);
        let doc = f.root.join("note.md");
        write_settled(&doc, b"notes");
        jobs[1]["mtime_ns"] = (fs::metadata(&doc)
            .unwrap()
            .modified()
            .unwrap()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos() as u64)
            .into();
        fs::write(ledger, serde_json::to_vec(&data).unwrap()).unwrap();
        let blocked = f.state.join("ledger.json.tmp");
        fs::create_dir(&blocked).unwrap();
        let mut state = Some(f.open());
        worker::drain_for_test(&mut state).await;
        assert_eq!(
            f.platform.take_released(),
            vec![classify::normalize_path(&doc)]
        );
        fs::remove_dir(&blocked).unwrap();
        let mut engine = state.unwrap();
        let job = engine.take_due_cloud_releases(1).pop().unwrap();
        assert!(engine.claim_cloud_release(&job));
        fs::create_dir(&blocked).unwrap();
        engine.finish_cloud_release(&job, CloudReleaseOutcome::Busy);
        assert!(engine.take_due_cloud_releases(1).is_empty());
        fs::remove_dir(blocked).unwrap();
        f.platform.advance_ms(CLOUD_RELEASE_RETRY_MS + 1);
        engine.flush_cloud_releases();
        assert_eq!(f.platform.take_released(), vec![job.abs_path]);
    }

    #[test]
    fn cloud_sidecar_identity_comes_from_download_before_callback() {
        for replaced in [true, false] {
            let f = Recovery::new();
            fs::remove_file(&f.path).unwrap();
            f.platform.set_placeholder(&f.root.join("a.jpg"), true);
            f.platform
                .replace_after_fetch
                .store(replaced, Ordering::SeqCst);
            let (state, id) = (f.state.clone(), f.id.clone());
            let edge = PlatformPhotoEdge::new(
                f.platform.clone(),
                Arc::default(),
                Some(Arc::new(move |root, rel, stamp| {
                    record_photo_cloud_hydrated_sidecar(&state, &id, root, rel, stamp);
                })),
            );
            edge.hash_accessible_original(&f.root, "a.jpg", 100, true)
                .unwrap();
            f.open().flush_cloud_releases();
            assert_eq!(f.platform.take_released().len(), usize::from(!replaced));
        }
    }

    #[test]
    fn cloud_sidecar_upgrade_preserves_only_proven_jobs_and_busy_delay() {
        for (backup, overlap) in [(true, false), (false, false), (false, true)] {
            let f = Recovery::new();
            let ledger = f.state.join("ledger.json");
            let mut data: serde_json::Value =
                serde_json::from_slice(&fs::read(&ledger).unwrap()).unwrap();
            let folder = &mut data["folders"][0];
            let job = serde_json::json!({"rel_path":"a.jpg","size_bytes":5,"mtime_ns":70});
            folder["files"]["a.jpg"] = serde_json::json!({
                "rel_path":"a.jpg","size_bytes":5,"mtime_ns":70,"file_id":"original",
                "kind":"photo","delivery":"metadata_only"
            });
            folder["pending_cloud_releases"] = serde_json::json!([
                {"rel_path":"a.jpg","size_bytes":5,"mtime_ns":70,"attempts":2,"retry_after_ms":2_000_000_001_000_i64},
                {"rel_path":"unknown.jpg","size_bytes":5,"mtime_ns":70},
                {"rel_path":"note.md","size_bytes":7,"mtime_ns":100}
            ]);
            fs::write(&ledger, serde_json::to_vec(&data).unwrap()).unwrap();
            if backup {
                fs::remove_file(&ledger).unwrap();
                fs::write(
                    f.state.join("ledger.json.bak"),
                    serde_json::to_vec(&data).unwrap(),
                )
                .unwrap();
            }
            if overlap {
                fs::write(&f.path, serde_json::to_vec(&[job]).unwrap()).unwrap();
            } else {
                fs::remove_file(&f.path).unwrap();
            }
            let engine = f.open();
            let due = engine.take_due_cloud_releases(8);
            assert_eq!(due.len(), 1);
            assert_eq!(due[0].rel_path, "note.md");
            let queue = &engine.folders()[0].pending_cloud_releases;
            assert_eq!(queue.len(), if backup { 1 } else { 2 });
            if !backup {
                assert_eq!(queue[0].photo_inode, Some(file_id_to_inode("original")));
                assert_eq!(queue[0].attempts, 2);
            }
        }
    }

    #[test]
    fn cloud_sidecar_repoint_does_not_release_a_matching_copy() {
        let f = Recovery::new();
        let bytes = fs::read(&f.path).unwrap();
        fs::remove_file(&f.path).unwrap();
        let mut engine = f.open();
        let other = f.dir.path().join("other");
        fs::create_dir(&other).unwrap();
        fs::rename(f.root.join("a.jpg"), other.join("a.jpg")).unwrap();
        fs::write(&f.path, &bytes).unwrap();
        engine.repoint_folder(&f.id, &other).unwrap();
        f.open().flush_cloud_releases();
        assert!(f.platform.take_released().is_empty());
        fs::write(&f.backup, bytes).unwrap();
        f.open().flush_cloud_releases();
        assert!(f.platform.take_released().is_empty());
    }

    #[test]
    fn cloud_sidecar_owner_reopen_after_claim_or_observed_dehydration() {
        for (committed, blocked_cleanup) in [(false, false), (true, true), (false, true)] {
            let f = Recovery::new();
            let tmp = f.state.join("ledger.json.tmp");
            let blocked = if committed { &f.backup } else { &tmp };
            fs::create_dir(blocked).unwrap();
            let mut engine = f.open();
            assert!(f.path.exists());
            if blocked_cleanup && !committed {
                fs::remove_dir(&tmp).unwrap();
                fs::create_dir(&f.backup).unwrap();
            }
            let photo = f.root.join("a.jpg");
            f.platform.set_placeholder(&photo, true);
            engine.scan_all();
            f.platform.set_placeholder(&photo, false);
            fs::remove_dir(if blocked_cleanup { &f.backup } else { &tmp }).unwrap();
            let mut restarted = f.open();
            assert!(restarted.folders()[0].pending_cloud_releases.is_empty());
            restarted.flush_cloud_releases();
            assert!(f.platform.take_released().is_empty());
        }

        let f = Recovery::new();
        let mut engine = f.open();
        let job = engine.take_due_cloud_releases(1).pop().unwrap();
        assert!(engine.claim_cloud_release(&job));
        assert_eq!(
            f.platform.release_cloud_job(&job),
            CloudReleaseOutcome::Released
        );
        f.platform.set_placeholder(&job.abs_path, false);
        // Stop before saving the outcome. Neither ledger generation can re-arm the release.
        f.open().flush_cloud_releases();
        fs::remove_file(f.state.join("ledger.json")).unwrap();
        f.open().flush_cloud_releases();
        assert_eq!(f.platform.take_released().len(), 1);
    }

    #[test]
    fn cloud_sidecar_replay_keeps_busy_delay_and_respects_changed_files() {
        let f = Recovery::new();
        f.download("b.jpg");
        f.download("c.jpg");
        let bytes = fs::read(&f.path).unwrap();
        let mut engine = f.open();
        let busy = f.root.join("a.jpg");
        f.platform.set_busy_release(&busy, true);
        f.platform.set_file_id("b.jpg", "replacement");
        write_settled(&f.root.join("c.jpg"), b"edited");
        engine.flush_cloud_releases();
        assert!(f.platform.take_released().is_empty());
        assert_eq!(engine.folders()[0].pending_cloud_releases.len(), 1);
        f.platform.set_busy_release(&busy, false);
        // Simulate a second startup at the save-before-cleanup boundary for the busy job.
        let mut rows: Vec<serde_json::Value> = serde_json::from_slice(&bytes).unwrap();
        rows.truncate(1);
        fs::write(&f.path, serde_json::to_vec(&rows).unwrap()).unwrap();
        let mut reopened = f.open();
        assert!(reopened.take_due_cloud_releases(1).is_empty());
        f.platform.advance_ms(CLOUD_RELEASE_RETRY_MS + 1);
        reopened.flush_cloud_releases();
        assert_eq!(
            f.platform.take_released(),
            vec![classify::normalize_path(&busy)]
        );
    }

    #[test]
    fn cloud_sidecar_unknown_ledger_preserves_evidence_but_removal_clears_it() {
        let f = Recovery::new();
        let ledger = f.state.join("ledger.json");
        let saved = fs::read(&ledger).unwrap();
        fs::write(&ledger, b"{").unwrap();
        assert!(f.open().folders().is_empty());
        assert!(f.path.exists());
        fs::write(ledger, saved).unwrap();
        fs::write(&f.backup, b"[").unwrap();
        fs::write(&f.path, b"[").unwrap();
        assert!(f.open().remove_folder(&f.id));
        assert!(!f.path.exists() && !f.backup.exists());
    }

    #[test]
    fn cloud_sidecar_crash_recovery_and_pending_wanted_anti_thrash_work() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("OneDrive");
        let state = dir.path().join("app");
        let base_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            + 600_000;
        let platform = FakePlatform::new(base_ms, 0, dir.path().to_owned());

        let jpg_bytes = minimal_jpeg_with_exif_date("2025:08:10 12:00:00");
        let photo = root.join("cloud_selected.jpg");
        platform.set_file_id("cloud_selected.jpg", "original");
        write_settled(&photo, &jpg_bytes);
        let meta = fs::symlink_metadata(&photo).unwrap();
        let size = meta.len();
        let mtime_ns = meta
            .modified()
            .unwrap()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos() as i128;

        let mut engine = Engine::open(state.clone(), platform.clone());
        engine.set_journal_lists_folder_photos(Some(true));
        let id = engine.begin_setup(&root, None).unwrap();
        engine.confirm_folder(&id, Span::All).unwrap();
        engine.run_pending_photo_probes();
        // Deliver the initial MetadataOnly folder activity segment so ONLY
        // `pending_wanted` (not `folder.pending`) guards the cloud release.
        let seg = engine
            .next_delivery(false)
            .expect("initial activity segment");
        engine.record_outcome(&seg, DeliveryOutcome::Delivered);
        assert!(engine.folders()[0].pending.is_empty());

        let cid = engine
            .photo_state(&id)
            .unwrap()
            .items
            .keys()
            .next()
            .unwrap()
            .clone();
        let collection = solstone_folder_sync::photo_contract::PhotoCollectionRef::Folder {
            device_cid: "dev-1".to_owned(),
            folder_id: id.clone(),
        };
        let status = solstone_folder_sync::photo_contract::PhotoCollectionStatus {
            contract_version: 1,
            collection: collection.clone(),
            display_name: "OneDrive".to_owned(),
            state: solstone_folder_sync::photo_contract::PhotoCollectionState::On,
            substate: "idle".to_owned(),
            interpretation: Some(FolderInterpretation::Mixed),
            keep_originals: false,
            selection_revision: Some("sel-1".to_owned()),
            attention: None,
            device_attention: Vec::new(),
            counts: solstone_folder_sync::photo_contract::PhotoCollectionCounts::default(),
            history_estimates: Default::default(),
            upgrade_state:
                solstone_folder_sync::photo_contract::FolderPhotoUpgradeState::SharedPhotoPathActive,
            recognized_export: None,
        };
        engine.mark_photo_full_scan_completed(&id, status);
        engine.record_photo_wanted(
            &id,
            collection.clone(),
            Some("sel-1".to_owned()),
            false,
            None,
            vec![solstone_folder_sync::photo_contract::CollectionWantedItem {
                candidate_id: cid.clone(),
                submitter_local_id: Some(cid.clone()),
                cloud_id: None,
                relative_path: Some("cloud_selected.jpg".to_owned()),
                wanted_revision: "wrev-1".to_owned(),
                selection_revision: "sel-1".to_owned(),
                delivery_mode: solstone_folder_sync::photo_contract::PhotoDeliveryMode::Preview512,
                max_edge: Some(512),
                max_bytes: 2 * 1024 * 1024,
                captured_at: Some("2025-08-10T12:00:00Z".to_owned()),
                reason_kind: "keep".to_owned(),
                can_report_gone: true,
                lease_expires_at: None,
            }],
        );

        // Previous versions persisted only this array, without a root or inode.
        fs::write(
            state
                .join("photos")
                .join(format!("{id}.cloud_requested.json")),
            format!(
                r#"[{{"rel_path":"cloud_selected.jpg","size_bytes":{size},"mtime_ns":{mtime_ns}}}]"#
            ),
        )
        .unwrap();
        drop(engine);

        let persisted =
            fs::read_to_string(state.join("photos").join(format!("{id}.json"))).unwrap();
        assert!(!persisted.contains("dev-1"));

        let mut reopened = Engine::open(state, platform.clone());
        reopened.set_journal_lists_folder_photos(Some(true));
        assert!(
            reopened.take_due_cloud_releases(16).is_empty(),
            "held pending_wanted photo must not dehydrate before delivery or release"
        );

        let meta_ack = solstone_folder_sync::photo_contract::MetadataAck::new(
            collection.clone(),
            solstone_folder_sync::photo_contract::PhotoSegmentCoordinate {
                day: "20250810".to_owned(),
                stream: "folder".to_owned(),
                segment: "120000_300".to_owned(),
            },
            1,
            1,
        );
        reopened.apply_photo_metadata_ack(&id, &meta_ack).unwrap();
        assert!(!reopened.photo_state(&id).unwrap().pending_wanted.is_empty());

        reopened.hydrate_photo_collection(&id, collection.clone());
        let submitted = solstone_folder_sync::photo_contract::MetaPhotoUpload {
            v: 1,
            asset_id: cid.clone(),
            cloud_id: None,
            collection: collection.clone(),
            wanted_revision: "wrev-1".to_owned(),
            delivery_mode: solstone_folder_sync::photo_contract::PhotoDeliveryMode::Preview512,
            rendition_kind: solstone_folder_sync::photo_contract::RenditionKind::Preview,
            sender_original_sha256: None,
            submitter_local_id: Some(cid.clone()),
            rendition: None,
        };
        let receipt = solstone_folder_sync::photo_contract::PixelReceiptAck {
            ack_kind: "pixel_receipt".to_owned(),
            collection,
            candidate_id: cid,
            wanted_revision: "wrev-1".to_owned(),
            rendition: solstone_folder_sync::photo_contract::RenditionIdentity {
                rendition_kind: solstone_folder_sync::photo_contract::RenditionKind::Preview,
                revision: None,
                edit_id: None,
                parent_original_sha256: None,
                transform_reason: None,
            },
            receipt_id: Some("rcpt-1".to_owned()),
            coordinate: None,
            digests: None,
            client_class: solstone_folder_sync::photo_contract::PixelReceiptClientClass::Delivered,
        };
        assert!(reopened.apply_photo_receipt_ack(&id, &submitted, &receipt));
        assert!(reopened.photo_state(&id).unwrap().pending_wanted.is_empty());
        let due = reopened.take_due_cloud_releases(16);
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].rel_path, "cloud_selected.jpg");
        reopened.flush_cloud_releases();
        assert_eq!(platform.take_released().len(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn production_worker_drives_full_photo_lifecycle_preview_and_original() {
        use solstone_folder_sync::photo_contract::{
            CollectionWantedItem, FolderPhotoConfigureRequest, FolderPhotoNonCopyResponse,
            FolderPhotoScanBatchRequest, FolderPhotoScanBatchResponse,
            FolderPhotoScanChangesRequest, FolderPhotoScanChangesResponse,
            FolderPhotoScanFinishRequest, FolderPhotoScanFinishResponse,
            FolderPhotoScanStartRequest, FolderPhotoScanStartResponse, FolderPhotoStatusRequest,
            FolderPhotoStatusResponse, FolderPhotoWantedResponse, MetaPhotoUpload,
            PhotoCollectionCounts, PhotoCollectionRef, PhotoCollectionState, PhotoDeliveryMode,
            PixelReceiptAck, PixelReceiptClientClass, RenditionIdentity, WantedNonCopyReport,
        };
        use std::sync::atomic::AtomicBool;

        struct FakePhotoTransport {
            scans: Mutex<Vec<String>>,
            configures: Mutex<Vec<FolderPhotoConfigureRequest>>,
            uploads: Mutex<Vec<(String, Vec<u8>, MetaPhotoUpload)>>,
            non_copies: Mutex<Vec<WantedNonCopyReport>>,
            delivered_ids: Mutex<BTreeSet<String>>,
            deliver_original: AtomicBool,
            hold_next_upload: AtomicBool,
            candidate_ids: Mutex<Vec<String>>,
        }

        impl FakePhotoTransport {
            fn make_status(folder_id: &str, keep_originals: bool) -> PhotoCollectionStatus {
                PhotoCollectionStatus {
                    contract_version: 1,
                    collection: PhotoCollectionRef::Folder {
                        device_cid: "dev-win-1".to_owned(),
                        folder_id: folder_id.to_owned(),
                    },
                    display_name: "Photos".to_owned(),
                    state: PhotoCollectionState::On,
                    substate: "idle".to_owned(),
                    interpretation: Some(FolderInterpretation::Mixed),
                    keep_originals,
                    selection_revision: Some("sel-1".to_owned()),
                    attention: None,
                    device_attention: Vec::new(),
                    counts: PhotoCollectionCounts::default(),
                    history_estimates: Default::default(),
                    upgrade_state: solstone_folder_sync::photo_contract::FolderPhotoUpgradeState::SharedPhotoPathActive,
                    recognized_export: None,
                }
            }
        }

        impl Journal for FakePhotoTransport {
            type Upload = SegmentDelivery;
            type Reply = Option<DeliveryOutcome>;

            fn capability(&self) -> BoxFuture<'_, Capability> {
                Box::pin(async { Capability::Supported })
            }

            fn pairing_unchanged(&self) -> BoxFuture<'_, bool> {
                Box::pin(async { true })
            }

            fn deliver<'a>(&'a self, _upload: &'a Self::Upload) -> BoxFuture<'a, Self::Reply> {
                Box::pin(async { Some(DeliveryOutcome::Delivered) })
            }
        }

        impl FolderTransport for FakePhotoTransport {
            fn is_paired(&self) -> bool {
                true
            }
            fn is_offline(&self) -> bool {
                false
            }
            fn fetch_facets(&self) -> BoxFuture<'_, (FacetsAvailability, Vec<FacetOption>)> {
                Box::pin(async { (FacetsAvailability::Ready, Vec::new()) })
            }
            fn fetch_supported(&self) -> BoxFuture<'_, Option<SupportedList>> {
                Box::pin(async { Some(SupportedList::default()) })
            }
            fn fetch_estimate(
                &self,
                _folder_id: String,
                _items: Vec<EstimateItem>,
            ) -> BoxFuture<'_, Option<BackfillEstimate>> {
                Box::pin(async { None })
            }
            fn folder_photos_capability(&self) -> BoxFuture<'_, Capability> {
                Box::pin(async { Capability::Supported })
            }
            fn photo_scan_start(
                &self,
                req: FolderPhotoScanStartRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanStartResponse>> {
                self.scans.lock().unwrap().push(req.folder_id.clone());
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoScanStartResponse {
                        ok: true,
                        collection: PhotoCollectionRef::Folder {
                            device_cid: "dev-win-1".to_owned(),
                            folder_id: req.folder_id,
                        },
                    })
                })
            }
            fn photo_scan_batch(
                &self,
                req: FolderPhotoScanBatchRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanBatchResponse>> {
                let mut ids = self.candidate_ids.lock().unwrap();
                for c in &req.candidates {
                    if !ids.contains(&c.candidate_id) {
                        ids.push(c.candidate_id.clone());
                    }
                }
                let n = req.candidates.len() as u64;
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoScanBatchResponse {
                        ok: true,
                        accepted: n,
                    })
                })
            }
            fn photo_scan_finish(
                &self,
                req: FolderPhotoScanFinishRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanFinishResponse>> {
                let keep = self.deliver_original.load(Ordering::Acquire);
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoScanFinishResponse {
                        ok: true,
                        selection_revision: "sel-1".to_owned(),
                        status: Self::make_status(&req.folder_id, keep),
                    })
                })
            }
            fn photo_scan_changes(
                &self,
                req: FolderPhotoScanChangesRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanChangesResponse>> {
                let mut ids = self.candidate_ids.lock().unwrap();
                for c in &req.added_or_updated {
                    if !ids.contains(&c.candidate_id) {
                        ids.push(c.candidate_id.clone());
                    }
                }
                let keep = self.deliver_original.load(Ordering::Acquire);
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoScanChangesResponse {
                        ok: true,
                        selection_revision: "sel-2".to_owned(),
                        status: Self::make_status(&req.folder_id, keep),
                    })
                })
            }
            fn photo_status(
                &self,
                req: FolderPhotoStatusRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoStatusResponse>> {
                let keep = self.deliver_original.load(Ordering::Acquire);
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoStatusResponse {
                        ok: true,
                        status: Self::make_status(&req.folder_id, keep),
                    })
                })
            }
            fn photo_configure(
                &self,
                req: FolderPhotoConfigureRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<PhotoCollectionStatus>> {
                if let Some(ko) = req.keep_originals {
                    self.deliver_original.store(ko, Ordering::Release);
                }
                self.configures.lock().unwrap().push(req.clone());
                let keep = self.deliver_original.load(Ordering::Acquire);
                Box::pin(
                    async move { PhotoRouteOutcome::Ok(Self::make_status(&req.folder_id, keep)) },
                )
            }
            fn photo_wanted(
                &self,
                folder_id: String,
                _limit: usize,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoWantedResponse>> {
                let ids = self.candidate_ids.lock().unwrap().clone();
                let done = self.delivered_ids.lock().unwrap().clone();
                let mode = if self.deliver_original.load(Ordering::Acquire) {
                    PhotoDeliveryMode::Original
                } else {
                    PhotoDeliveryMode::Preview512
                };
                let wanted: Vec<CollectionWantedItem> = ids
                    .into_iter()
                    .filter(|cid| !done.contains(cid))
                    .map(|cid| CollectionWantedItem {
                        candidate_id: cid.clone(),
                        submitter_local_id: Some(cid),
                        cloud_id: None,
                        relative_path: None,
                        wanted_revision: "wrev-1".to_owned(),
                        selection_revision: "sel-1".to_owned(),
                        delivery_mode: mode,
                        max_edge: Some(512),
                        max_bytes: if mode == PhotoDeliveryMode::Original {
                            64 * 1024 * 1024
                        } else {
                            2 * 1024 * 1024
                        },
                        captured_at: Some("2025-06-15T10:20:30Z".to_owned()),
                        reason_kind: "keep".to_owned(),
                        can_report_gone: true,
                        lease_expires_at: None,
                    })
                    .collect();
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoWantedResponse {
                        collection: PhotoCollectionRef::Folder {
                            device_cid: "dev-win-1".to_owned(),
                            folder_id,
                        },
                        selection_revision: Some("sel-1".to_owned()),
                        backpressured: false,
                        paused: false,
                        range: None,
                        remaining: wanted.len() as u64,
                        wanted,
                    })
                })
            }
            fn photo_non_copy(
                &self,
                req: WantedNonCopyReport,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoNonCopyResponse>> {
                self.non_copies.lock().unwrap().push(req.clone());
                self.delivered_ids
                    .lock()
                    .unwrap()
                    .insert(req.candidate_id.clone());
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoNonCopyResponse {
                        ok: true,
                        status: "ok".to_owned(),
                        candidate_id: req.candidate_id,
                        wanted_revision: req.wanted_revision,
                    })
                })
            }
            fn upload_collection_photo(
                &self,
                submitted_filename: String,
                bytes: Vec<u8>,
                meta_photo: MetaPhotoUpload,
                _captured_at: Option<String>,
            ) -> BoxFuture<'_, PhotoUploadOutcome> {
                if self.hold_next_upload.swap(false, Ordering::AcqRel) {
                    return Box::pin(async {
                        PhotoUploadOutcome::Hold {
                            status_code: Some(503),
                            reason_code: Some("journal_busy".to_owned()),
                        }
                    });
                }
                self.uploads
                    .lock()
                    .unwrap()
                    .push((submitted_filename, bytes, meta_photo.clone()));
                self.delivered_ids
                    .lock()
                    .unwrap()
                    .insert(meta_photo.asset_id.clone());
                Box::pin(async move {
                    PhotoUploadOutcome::Receipt(Box::new(PixelReceiptAck {
                        ack_kind: "pixel_receipt".to_owned(),
                        collection: meta_photo.collection,
                        candidate_id: meta_photo.asset_id,
                        wanted_revision: meta_photo.wanted_revision,
                        rendition: RenditionIdentity {
                            rendition_kind: meta_photo.rendition_kind,
                            revision: None,
                            edit_id: None,
                            parent_original_sha256: None,
                            transform_reason: None,
                        },
                        receipt_id: Some("rcpt-live-1".to_owned()),
                        coordinate: None,
                        digests: None,
                        client_class: PixelReceiptClientClass::Delivered,
                    }))
                })
            }
        }

        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Photos");
        let state = dir.path().join("app");
        let base_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            + 600_000;
        let platform = FakePlatform::new(base_ms, 0, dir.path().to_owned());
        let jpg_bytes = minimal_jpeg_with_exif_date("2025:06:15 10:20:30");
        let cloud_photo = root.join("selected_cloud.jpg");
        write_settled(&cloud_photo, &jpg_bytes);
        platform.set_file_id("selected_cloud.jpg", "selected");
        platform.set_placeholder(&cloud_photo, true);

        let transport = Arc::new(FakePhotoTransport {
            scans: Mutex::new(Vec::new()),
            configures: Mutex::new(Vec::new()),
            uploads: Mutex::new(Vec::new()),
            non_copies: Mutex::new(Vec::new()),
            delivered_ids: Mutex::new(BTreeSet::new()),
            deliver_original: AtomicBool::new(false),
            hold_next_upload: AtomicBool::new(true),
            candidate_ids: Mutex::new(Vec::new()),
        });

        let (handle, fut) = start(
            state,
            platform.clone(),
            transport.clone(),
            Arc::new(|| false),
            Arc::new(OverlapContext::default),
            None,
        );
        let worker = tokio::spawn(fut);

        let mut rx = handle.state_changes();
        for _ in 0..20 {
            if handle.document().journal_lists_folder_photos == Some(true) {
                break;
            }
            let _ = tokio::time::timeout(std::time::Duration::from_millis(200), rx.changed()).await;
        }
        assert_eq!(handle.document().journal_lists_folder_photos, Some(true));

        let doc = handle
            .action(FolderActionRequest::BeginSetup {
                path: root.display().to_string(),
                overlap: None,
            })
            .await;
        let id = doc.folders[0].id.clone();
        assert!(doc.folders[0].photo_path_opted_in);

        let _ = handle
            .action(FolderActionRequest::SetDownloadsFromCloud {
                id: id.clone(),
                enabled: true,
            })
            .await;
        let _ = handle
            .action(FolderActionRequest::Confirm {
                id: id.clone(),
                span: Span::All,
            })
            .await;

        // First upload hits 503 Hold -> hydrated file stays local (zero dehydrate-on-Hold thrash);
        // retry delivers and dehydrates once PixelReceiptAck arrives!
        for _ in 0..40 {
            if !transport.uploads.lock().unwrap().is_empty()
                && !platform.released_paths.lock().unwrap().is_empty()
            {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            handle.wake();
        }

        let uploads = transport.uploads.lock().unwrap().clone();
        assert_eq!(uploads.len(), 1, "expected 1 uploaded preview_512");
        assert_eq!(uploads[0].0, "library_photo.jpg");
        assert!(!solstone_folder_sync::photo_metadata::jpeg_has_metadata_segments(&uploads[0].1));
        assert!(uploads[0].2.sender_original_sha256.is_some());

        assert_eq!(platform.take_fetched().len(), 1);
        assert_eq!(platform.take_released().len(), 1);
        let snap = handle.photo_counters().unwrap().snapshot();
        assert_eq!(
            snap.remote_hydrations, 1,
            "503 Hold must keep hydrated copy local with zero re-hydration on retry"
        );
        assert_eq!(snap.preview_preparations, 2);
        assert_eq!(snap.original_hashes, 2);

        // Turn keep_originals ON and drop a new local photo -> uploads exact original bytes!
        let _ = handle
            .action(FolderActionRequest::SetKeepOriginals {
                id: id.clone(),
                enabled: true,
            })
            .await;
        let orig_photo = root.join("orig_keep.jpg");
        write_settled(&orig_photo, &jpg_bytes);
        let _ = handle
            .action(FolderActionRequest::Retry { id: id.clone() })
            .await;
        for _ in 0..40 {
            if transport.uploads.lock().unwrap().len() >= 2 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            handle.wake();
        }
        let uploads = transport.uploads.lock().unwrap().clone();
        assert_eq!(
            uploads.len(),
            2,
            "expected second upload as photo_original.jpg"
        );
        assert_eq!(uploads[1].0, "photo_original.jpg");
        assert_eq!(
            uploads[1].1, jpg_bytes,
            "original upload must send exact untouched bytes"
        );
        assert_eq!(uploads[1].2.delivery_mode, PhotoDeliveryMode::Original);

        let _ = handle
            .action(FolderActionRequest::TurnOff { id: id.clone() })
            .await;
        for _ in 0..20 {
            if transport
                .configures
                .lock()
                .unwrap()
                .iter()
                .any(|c| c.turn_off)
            {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        assert!(
            transport
                .configures
                .lock()
                .unwrap()
                .iter()
                .any(|c| c.turn_off)
        );

        drop(handle);
        let _ = tokio::time::timeout(std::time::Duration::from_secs(2), worker).await;
    }

    #[test]
    fn photo_edge_rejects_path_traversal_and_escaping_intermediate_symlinks() {
        use crate::platform::PlatformPhotoEdge;
        use solstone_folder_sync::photo_sync::{PhotoEdge, PhotoFileStat, PhotoIoCounters};

        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("folder");
        let outside = tmp.path().join("outside");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&outside).unwrap();
        let secret = outside.join("secret.jpg");
        fs::write(&secret, minimal_jpeg_with_exif_date("2025:06:01 10:00:00")).unwrap();
        fs::write(
            root.join("ok.jpg"),
            minimal_jpeg_with_exif_date("2025:06:01 10:00:00"),
        )
        .unwrap();

        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside, root.join("linkdir")).unwrap();

        let platform: Arc<dyn FolderPlatform> =
            FakePlatform::new(1_760_000_000_000, 0, tmp.path().to_path_buf());
        let counters = Arc::new(PhotoIoCounters::default());
        let edge = PlatformPhotoEdge::new(platform, Arc::clone(&counters), None);

        assert!(matches!(
            edge.stat_photo(&root, "ok.jpg"),
            PhotoFileStat::Present { .. }
        ));
        for bad in [
            "",
            "../outside/secret.jpg",
            "sub/../../outside/secret.jpg",
            "/etc/passwd",
            "C:\\Windows\\win.ini",
            "a\\b.jpg",
            "ok.jpg:Zone.Identifier",
            ".",
            "..",
            "ok.jpg/",
            "linkdir/secret.jpg",
        ] {
            assert_eq!(
                edge.stat_photo(&root, bad),
                PhotoFileStat::Missing,
                "must reject traversal path {bad:?}"
            );
            assert!(
                edge.hash_accessible_original(&root, bad, 1024 * 1024, false)
                    .is_err(),
                "must refuse read for {bad:?}"
            );
        }
        assert_eq!(counters.snapshot().full_reads, 0);
    }

    #[tokio::test(start_paused = true)]
    async fn photo_worker_rechecks_pause_and_photo_opt_out_after_blocked_prepare_before_upload() {
        use solstone_folder_sync::photo_contract::{
            CollectionWantedItem, FolderPhotoConfigureRequest, FolderPhotoNonCopyResponse,
            FolderPhotoScanBatchRequest, FolderPhotoScanBatchResponse,
            FolderPhotoScanChangesRequest, FolderPhotoScanChangesResponse,
            FolderPhotoScanFinishRequest, FolderPhotoScanFinishResponse,
            FolderPhotoScanStartRequest, FolderPhotoScanStartResponse, FolderPhotoStatusRequest,
            FolderPhotoStatusResponse, FolderPhotoWantedResponse, MetaPhotoUpload,
            PhotoCollectionCounts, PhotoCollectionRef, PhotoCollectionState, PhotoCollectionStatus,
            PhotoDeliveryMode, PixelReceiptAck, PixelReceiptClientClass, RenditionIdentity,
            RenditionKind, WantedNonCopyReport,
        };
        use std::sync::atomic::AtomicBool;
        use std::sync::mpsc as std_mpsc;

        struct BlockingPhotoTransport {
            configures: Mutex<Vec<FolderPhotoConfigureRequest>>,
            uploads: Mutex<Vec<(String, Vec<u8>, MetaPhotoUpload)>>,
            delivered_ids: Mutex<BTreeSet<String>>,
            candidate_ids: Mutex<Vec<String>>,
        }

        impl BlockingPhotoTransport {
            fn make_status(folder_id: &str) -> PhotoCollectionStatus {
                PhotoCollectionStatus {
                    contract_version: 1,
                    collection: PhotoCollectionRef::Folder {
                        device_cid: "dev-win".to_owned(),
                        folder_id: folder_id.to_owned(),
                    },
                    display_name: "Photos".to_owned(),
                    state: PhotoCollectionState::On,
                    substate: "idle".to_owned(),
                    interpretation: Some(FolderInterpretation::PersonalPhotoCollection),
                    keep_originals: false,
                    selection_revision: Some("sel-1".to_owned()),
                    attention: None,
                    device_attention: Vec::new(),
                    counts: PhotoCollectionCounts::default(),
                    history_estimates: Default::default(),
                    upgrade_state: Default::default(),
                    recognized_export: None,
                }
            }
        }

        impl Journal for BlockingPhotoTransport {
            type Upload = SegmentDelivery;
            type Reply = Option<DeliveryOutcome>;
            fn capability(&self) -> BoxFuture<'_, Capability> {
                Box::pin(async { Capability::Supported })
            }
            fn pairing_unchanged(&self) -> BoxFuture<'_, bool> {
                Box::pin(async { true })
            }
            fn deliver<'a>(
                &'a self,
                _upload: &'a Self::Upload,
            ) -> BoxFuture<'a, Option<DeliveryOutcome>> {
                Box::pin(async { Some(DeliveryOutcome::Delivered) })
            }
        }

        impl FolderTransport for BlockingPhotoTransport {
            fn is_paired(&self) -> bool {
                true
            }
            fn is_offline(&self) -> bool {
                false
            }
            fn fetch_facets(&self) -> BoxFuture<'_, (FacetsAvailability, Vec<FacetOption>)> {
                Box::pin(async { (FacetsAvailability::Ready, Vec::new()) })
            }
            fn fetch_supported(&self) -> BoxFuture<'_, Option<SupportedList>> {
                Box::pin(async { None })
            }
            fn fetch_estimate(
                &self,
                _folder_id: String,
                _items: Vec<EstimateItem>,
            ) -> BoxFuture<'_, Option<BackfillEstimate>> {
                Box::pin(async { None })
            }
            fn folder_photos_capability(&self) -> BoxFuture<'_, Capability> {
                Box::pin(async { Capability::Supported })
            }
            fn photo_scan_start(
                &self,
                req: FolderPhotoScanStartRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanStartResponse>> {
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoScanStartResponse {
                        ok: true,
                        collection: PhotoCollectionRef::Folder {
                            device_cid: "dev-win".to_owned(),
                            folder_id: req.folder_id,
                        },
                    })
                })
            }
            fn photo_scan_batch(
                &self,
                req: FolderPhotoScanBatchRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanBatchResponse>> {
                let mut ids = self.candidate_ids.lock().unwrap();
                for c in &req.candidates {
                    if !ids.contains(&c.candidate_id) {
                        ids.push(c.candidate_id.clone());
                    }
                }
                let accepted = req.candidates.len() as u64;
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoScanBatchResponse { ok: true, accepted })
                })
            }
            fn photo_scan_finish(
                &self,
                req: FolderPhotoScanFinishRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanFinishResponse>> {
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoScanFinishResponse {
                        ok: true,
                        selection_revision: "sel-1".to_owned(),
                        status: Self::make_status(&req.folder_id),
                    })
                })
            }
            fn photo_scan_changes(
                &self,
                req: FolderPhotoScanChangesRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanChangesResponse>> {
                let mut ids = self.candidate_ids.lock().unwrap();
                for c in &req.added_or_updated {
                    if !ids.contains(&c.candidate_id) {
                        ids.push(c.candidate_id.clone());
                    }
                }
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoScanChangesResponse {
                        ok: true,
                        selection_revision: "sel-1".to_owned(),
                        status: Self::make_status(&req.folder_id),
                    })
                })
            }
            fn photo_status(
                &self,
                req: FolderPhotoStatusRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoStatusResponse>> {
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoStatusResponse {
                        ok: true,
                        status: Self::make_status(&req.folder_id),
                    })
                })
            }
            fn photo_configure(
                &self,
                req: FolderPhotoConfigureRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<PhotoCollectionStatus>> {
                let fid = req.folder_id.clone();
                self.configures.lock().unwrap().push(req);
                Box::pin(async move { PhotoRouteOutcome::Ok(Self::make_status(&fid)) })
            }
            fn photo_wanted(
                &self,
                folder_id: String,
                _limit: usize,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoWantedResponse>> {
                let ids = self.candidate_ids.lock().unwrap().clone();
                let done = self.delivered_ids.lock().unwrap().clone();
                let wanted: Vec<CollectionWantedItem> = ids
                    .into_iter()
                    .filter(|cid| !done.contains(cid))
                    .map(|cid| CollectionWantedItem {
                        candidate_id: cid.clone(),
                        submitter_local_id: Some(cid),
                        cloud_id: None,
                        relative_path: None,
                        wanted_revision: "wrev-1".to_owned(),
                        selection_revision: "sel-1".to_owned(),
                        delivery_mode: PhotoDeliveryMode::Preview512,
                        max_edge: Some(512),
                        max_bytes: 2 * 1024 * 1024,
                        captured_at: Some("2025-06-15T10:20:30Z".to_owned()),
                        reason_kind: "keep".to_owned(),
                        lease_expires_at: None,
                        can_report_gone: true,
                    })
                    .collect();
                let remaining = wanted.len() as u64;
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoWantedResponse {
                        collection: PhotoCollectionRef::Folder {
                            device_cid: "dev-win".to_owned(),
                            folder_id,
                        },
                        selection_revision: Some("sel-1".to_owned()),
                        backpressured: false,
                        paused: false,
                        range: None,
                        remaining,
                        wanted,
                    })
                })
            }
            fn photo_non_copy(
                &self,
                req: WantedNonCopyReport,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoNonCopyResponse>> {
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoNonCopyResponse {
                        ok: true,
                        status: format!("{:?}", req.status),
                        candidate_id: req.candidate_id,
                        wanted_revision: req.wanted_revision,
                    })
                })
            }
            fn upload_collection_photo(
                &self,
                submitted_filename: String,
                bytes: Vec<u8>,
                meta_photo: MetaPhotoUpload,
                _captured_at: Option<String>,
            ) -> BoxFuture<'_, PhotoUploadOutcome> {
                self.delivered_ids
                    .lock()
                    .unwrap()
                    .insert(meta_photo.asset_id.clone());
                self.uploads
                    .lock()
                    .unwrap()
                    .push((submitted_filename, bytes, meta_photo.clone()));
                Box::pin(async move {
                    PhotoUploadOutcome::Receipt(Box::new(PixelReceiptAck {
                        ack_kind: "pixel_receipt".to_owned(),
                        collection: meta_photo.collection,
                        candidate_id: meta_photo.asset_id,
                        wanted_revision: meta_photo.wanted_revision,
                        rendition: RenditionIdentity {
                            rendition_kind: RenditionKind::Preview,
                            revision: None,
                            edit_id: None,
                            parent_original_sha256: None,
                            transform_reason: None,
                        },
                        receipt_id: Some("rcpt-1".to_owned()),
                        coordinate: None,
                        digests: None,
                        client_class: PixelReceiptClientClass::Delivered,
                    }))
                })
            }
        }

        // Case 1: Whole-computer pause flips to true while prepare_wanted_upload is blocked.
        // Resuming preparation must NOT upload pixels while paused; unpausing later delivers once.
        {
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path().join("PhotosPause");
            let state = dir.path().join("app");
            let base_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as i64
                + 600_000;
            let platform = FakePlatform::new(base_ms, 0, dir.path().to_owned());
            write_settled(
                &root.join("shot.jpg"),
                &minimal_jpeg_with_exif_date("2025:06:15 10:20:30"),
            );

            let (entered_tx, mut entered_rx) = tokio::sync::mpsc::unbounded_channel::<()>();
            let (release_tx, release_rx) = std_mpsc::channel::<()>();
            let release_rx = Mutex::new(release_rx);
            let entered_tx = Mutex::new(Some(entered_tx));
            platform.set_on_prepare_preview(Some(Arc::new(move || {
                if let Some(tx) = entered_tx.lock().unwrap().take() {
                    let _ = tx.send(());
                    let _ = release_rx.lock().unwrap().recv();
                }
            })));

            let paused_flag = Arc::new(AtomicBool::new(false));
            let paused_cb_flag = Arc::clone(&paused_flag);
            let transport = Arc::new(BlockingPhotoTransport {
                configures: Mutex::new(Vec::new()),
                uploads: Mutex::new(Vec::new()),
                delivered_ids: Mutex::new(BTreeSet::new()),
                candidate_ids: Mutex::new(Vec::new()),
            });
            let (handle, fut) = start(
                state,
                platform.clone(),
                transport.clone(),
                Arc::new(move || paused_cb_flag.load(Ordering::Acquire)),
                Arc::new(OverlapContext::default),
                None,
            );
            let worker = tokio::spawn(fut);
            for _ in 0..40 {
                if handle.document().journal_lists_folder_photos == Some(true) {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
            let doc = handle
                .action(FolderActionRequest::BeginSetup {
                    path: root.display().to_string(),
                    overlap: None,
                })
                .await;
            let id = doc.folders[0].id.clone();
            let _ = handle
                .action(FolderActionRequest::Confirm {
                    id: id.clone(),
                    span: Span::All,
                })
                .await;

            // Wait until the worker enters prepare_photo_preview_512 inside spawn_blocking.
            tokio::time::timeout(std::time::Duration::from_secs(10), entered_rx.recv())
                .await
                .expect("worker must enter prepare_photo_preview_512")
                .unwrap();

            // Flip whole-computer pause ON while preparation is blocked, then release preparation.
            paused_flag.store(true, Ordering::Release);
            handle.wake();
            let _ = release_tx.send(());

            // Give the worker ample time to process the resume and confirm ZERO uploads occur.
            tokio::time::sleep(std::time::Duration::from_millis(400)).await;
            assert!(
                transport.uploads.lock().unwrap().is_empty(),
                "whole-computer pause during blocked prepare must prevent upload on resume"
            );

            // Unpause and confirm the retained wanted item cleanly delivers once.
            platform.set_on_prepare_preview(None);
            paused_flag.store(false, Ordering::Release);
            handle.wake();
            for _ in 0..40 {
                if !transport.uploads.lock().unwrap().is_empty() {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                handle.wake();
            }
            assert_eq!(transport.uploads.lock().unwrap().len(), 1);

            drop(handle);
            let _ = tokio::time::timeout(std::time::Duration::from_secs(2), worker).await;
        }

        // Case 2: Folder photo opt-out (SetPhotoPath { enabled: false }) AND folder Pause
        // arriving via handle.action while prepare_wanted_upload is blocked must prevent upload.
        // Off then holds even when the app quits without waiting for that preparation.
        for opt_out_mode in [
            "photo_off",
            "folder_pause",
            "kinds_photos_off",
            "off_then_quit",
        ] {
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path().join(format!("Photos_{opt_out_mode}"));
            let state = dir.path().join("app");
            let base_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as i64
                + 600_000;
            let platform = FakePlatform::new(base_ms, 0, dir.path().to_owned());
            write_settled(
                &root.join("shot.jpg"),
                &minimal_jpeg_with_exif_date("2025:06:15 10:20:30"),
            );

            let (entered_tx, mut entered_rx) = tokio::sync::mpsc::unbounded_channel::<()>();
            let (release_tx, release_rx) = std_mpsc::channel::<()>();
            let release_rx = Mutex::new(release_rx);
            let entered_tx = Mutex::new(Some(entered_tx));
            platform.set_on_prepare_preview(Some(Arc::new(move || {
                if let Some(tx) = entered_tx.lock().unwrap().take() {
                    let _ = tx.send(());
                    let _ = release_rx.lock().unwrap().recv();
                }
            })));

            let transport = Arc::new(BlockingPhotoTransport {
                configures: Mutex::new(Vec::new()),
                uploads: Mutex::new(Vec::new()),
                delivered_ids: Mutex::new(BTreeSet::new()),
                candidate_ids: Mutex::new(Vec::new()),
            });
            let (handle, fut) = start(
                state.clone(),
                platform.clone(),
                transport.clone(),
                Arc::new(|| false),
                Arc::new(OverlapContext::default),
                None,
            );
            let worker = tokio::spawn(fut);
            for _ in 0..40 {
                if handle.document().journal_lists_folder_photos == Some(true) {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
            let doc = handle
                .action(FolderActionRequest::BeginSetup {
                    path: root.display().to_string(),
                    overlap: None,
                })
                .await;
            let id = doc.folders[0].id.clone();
            let _ = handle
                .action(FolderActionRequest::Confirm {
                    id: id.clone(),
                    span: Span::All,
                })
                .await;

            // Wait until the worker enters prepare_photo_preview_512 inside spawn_blocking.
            tokio::time::timeout(std::time::Duration::from_secs(10), entered_rx.recv())
                .await
                .expect("worker must enter prepare_photo_preview_512")
                .unwrap();

            // Enqueue the stop/opt-out action while preparation is blocked.
            let action_req = match opt_out_mode {
                "photo_off" => FolderActionRequest::SetPhotoPath {
                    id: id.clone(),
                    enabled: false,
                    include_history: false,
                },
                "folder_pause" => FolderActionRequest::Pause { id: id.clone() },
                "off_then_quit" => FolderActionRequest::TurnOff { id: id.clone() },
                _ => FolderActionRequest::SetKinds {
                    id: id.clone(),
                    kinds: FolderKinds {
                        photos: false,
                        ..FolderKinds::default()
                    },
                },
            };
            let handle_for_action = handle.clone();
            let action_task =
                tokio::spawn(async move { handle_for_action.action(action_req).await });

            // Yield so action_task pushes Command::Action into the channel before release.
            // Not a sleep: the paused clock is stopped while preparation is blocked.
            tokio::task::yield_now().await;
            if opt_out_mode == "off_then_quit" {
                let quitting = handle.clone();
                let quit = tokio::spawn(async move { quitting.shutdown().await });
                tokio::task::yield_now().await;
                tokio::time::advance(std::time::Duration::from_secs(4)).await;
                for _ in 0..200 {
                    if worker.is_finished() {
                        break;
                    }
                    let wait = || std::thread::sleep(std::time::Duration::from_millis(5));
                    tokio::task::spawn_blocking(wait).await.unwrap();
                }
                assert!(worker.is_finished(), "it waited for the preparation");
                quit.await.unwrap();
                let _ = release_tx.send(());
                let open = Engine::open(state, platform);
                assert_eq!(open.folders()[0].mode, FolderMode::Off);
                continue;
            }
            let _ = release_tx.send(());

            let after_doc = tokio::time::timeout(std::time::Duration::from_secs(5), action_task)
                .await
                .expect("action must complete promptly after prepare unblocks")
                .unwrap();

            // Allow one extra pass to flush turn_off / verify zero uploads follow.
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
            assert!(
                transport.uploads.lock().unwrap().is_empty(),
                "mode={opt_out_mode}: stop/opt-out during blocked prepare must prevent upload on resume"
            );
            match opt_out_mode {
                "photo_off" => {
                    assert!(!after_doc.folders[0].photo_path_opted_in);
                    assert!(
                        transport
                            .configures
                            .lock()
                            .unwrap()
                            .iter()
                            .any(|c| c.turn_off),
                        "photo_off must flush turn_off to journal"
                    );
                }
                "folder_pause" => {
                    assert_eq!(after_doc.folders[0].mode, FolderMode::Paused);
                }
                _ => {
                    assert!(!after_doc.folders[0].kinds.photos);
                    assert!(
                        transport
                            .configures
                            .lock()
                            .unwrap()
                            .iter()
                            .any(|c| c.turn_off),
                        "kinds_photos_off must flush turn_off to journal"
                    );
                }
            }

            drop(handle);
            let _ = tokio::time::timeout(std::time::Duration::from_secs(2), worker).await;
        }
    }

    #[tokio::test(start_paused = true)]
    async fn production_worker_swapped_receipt_ack_rejects_mismatch_keeps_cloud_copy_and_recovers_on_retry()
     {
        use solstone_folder_sync::photo_contract::{
            CollectionWantedItem, FolderPhotoConfigureRequest, FolderPhotoNonCopyResponse,
            FolderPhotoScanBatchRequest, FolderPhotoScanBatchResponse,
            FolderPhotoScanChangesRequest, FolderPhotoScanChangesResponse,
            FolderPhotoScanFinishRequest, FolderPhotoScanFinishResponse,
            FolderPhotoScanStartRequest, FolderPhotoScanStartResponse, FolderPhotoStatusRequest,
            FolderPhotoStatusResponse, FolderPhotoWantedResponse, MetaPhotoUpload,
            PhotoCollectionCounts, PhotoCollectionRef, PhotoCollectionState, PhotoDeliveryMode,
            PixelReceiptAck, PixelReceiptClientClass, RenditionIdentity, RenditionKind,
            WantedNonCopyReport,
        };

        struct SwappedAckTransport {
            candidate_ids: Mutex<Vec<String>>,
            delivered_ids: Mutex<BTreeSet<String>>,
            upload_attempts: Mutex<Vec<(String, String)>>,
            swapped_once: std::sync::atomic::AtomicBool,
            swapped_http_once: std::sync::atomic::AtomicBool,
            accepted_renditions: Mutex<std::collections::BTreeMap<String, RenditionIdentity>>,
            platform: Arc<FakePlatform>,
            releases_seen_before_valid_ack: Mutex<Vec<usize>>,
        }

        impl SwappedAckTransport {
            fn make_status(folder_id: &str) -> PhotoCollectionStatus {
                PhotoCollectionStatus {
                    contract_version: 1,
                    collection: PhotoCollectionRef::Folder {
                        device_cid: "dev-win-swap".to_owned(),
                        folder_id: folder_id.to_owned(),
                    },
                    display_name: "SwapPhotos".to_owned(),
                    state: PhotoCollectionState::On,
                    substate: "idle".to_owned(),
                    interpretation: Some(FolderInterpretation::Mixed),
                    keep_originals: false,
                    selection_revision: Some("sel-swap-1".to_owned()),
                    attention: None,
                    device_attention: Vec::new(),
                    counts: PhotoCollectionCounts::default(),
                    history_estimates: Default::default(),
                    upgrade_state: solstone_folder_sync::photo_contract::FolderPhotoUpgradeState::SharedPhotoPathActive,
                    recognized_export: None,
                }
            }
        }

        impl Journal for SwappedAckTransport {
            type Upload = SegmentDelivery;
            type Reply = Option<DeliveryOutcome>;
            fn capability(&self) -> BoxFuture<'_, Capability> {
                Box::pin(async { Capability::Supported })
            }
            fn pairing_unchanged(&self) -> BoxFuture<'_, bool> {
                Box::pin(async { true })
            }
            fn deliver<'a>(
                &'a self,
                _upload: &'a Self::Upload,
            ) -> BoxFuture<'a, Option<DeliveryOutcome>> {
                Box::pin(async { Some(DeliveryOutcome::Delivered) })
            }
        }

        impl FolderTransport for SwappedAckTransport {
            fn is_paired(&self) -> bool {
                true
            }
            fn is_offline(&self) -> bool {
                false
            }
            fn fetch_facets(&self) -> BoxFuture<'_, (FacetsAvailability, Vec<FacetOption>)> {
                Box::pin(async { (FacetsAvailability::Ready, Vec::new()) })
            }
            fn fetch_supported(&self) -> BoxFuture<'_, Option<SupportedList>> {
                Box::pin(async { Some(SupportedList::default()) })
            }
            fn fetch_estimate(
                &self,
                _folder_id: String,
                _items: Vec<EstimateItem>,
            ) -> BoxFuture<'_, Option<BackfillEstimate>> {
                Box::pin(async { None })
            }
            fn folder_photos_capability(&self) -> BoxFuture<'_, Capability> {
                Box::pin(async { Capability::Supported })
            }
            fn photo_scan_start(
                &self,
                req: FolderPhotoScanStartRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanStartResponse>> {
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoScanStartResponse {
                        ok: true,
                        collection: PhotoCollectionRef::Folder {
                            device_cid: "dev-win-swap".to_owned(),
                            folder_id: req.folder_id,
                        },
                    })
                })
            }
            fn photo_scan_batch(
                &self,
                req: FolderPhotoScanBatchRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanBatchResponse>> {
                let mut ids = self.candidate_ids.lock().unwrap();
                for c in &req.candidates {
                    if !ids.contains(&c.candidate_id) {
                        ids.push(c.candidate_id.clone());
                    }
                }
                let accepted = req.candidates.len() as u64;
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoScanBatchResponse { ok: true, accepted })
                })
            }
            fn photo_scan_finish(
                &self,
                req: FolderPhotoScanFinishRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanFinishResponse>> {
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoScanFinishResponse {
                        ok: true,
                        selection_revision: "sel-swap-1".to_owned(),
                        status: Self::make_status(&req.folder_id),
                    })
                })
            }
            fn photo_scan_changes(
                &self,
                req: FolderPhotoScanChangesRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanChangesResponse>> {
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoScanChangesResponse {
                        ok: true,
                        selection_revision: "sel-swap-1".to_owned(),
                        status: Self::make_status(&req.folder_id),
                    })
                })
            }
            fn photo_status(
                &self,
                req: FolderPhotoStatusRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoStatusResponse>> {
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoStatusResponse {
                        ok: true,
                        status: Self::make_status(&req.folder_id),
                    })
                })
            }
            fn photo_configure(
                &self,
                req: FolderPhotoConfigureRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<PhotoCollectionStatus>> {
                Box::pin(async move { PhotoRouteOutcome::Ok(Self::make_status(&req.folder_id)) })
            }
            fn photo_wanted(
                &self,
                folder_id: String,
                _limit: usize,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoWantedResponse>> {
                let ids = self.candidate_ids.lock().unwrap().clone();
                let done = self.delivered_ids.lock().unwrap().clone();
                let wanted: Vec<CollectionWantedItem> = ids
                    .into_iter()
                    .filter(|cid| !done.contains(cid))
                    .map(|cid| CollectionWantedItem {
                        candidate_id: cid.clone(),
                        submitter_local_id: Some(cid.clone()),
                        cloud_id: None,
                        relative_path: None,
                        wanted_revision: format!("wrev-{cid}"),
                        selection_revision: "sel-swap-1".to_owned(),
                        delivery_mode: PhotoDeliveryMode::Preview512,
                        max_edge: Some(512),
                        max_bytes: 2 * 1024 * 1024,
                        captured_at: Some("2025-06-15T10:20:30Z".to_owned()),
                        reason_kind: "keep".to_owned(),
                        lease_expires_at: None,
                        can_report_gone: true,
                    })
                    .collect();
                let remaining = wanted.len() as u64;
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoWantedResponse {
                        collection: PhotoCollectionRef::Folder {
                            device_cid: "dev-win-swap".to_owned(),
                            folder_id,
                        },
                        selection_revision: Some("sel-swap-1".to_owned()),
                        backpressured: false,
                        paused: false,
                        range: None,
                        remaining,
                        wanted,
                    })
                })
            }
            fn photo_non_copy(
                &self,
                req: WantedNonCopyReport,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoNonCopyResponse>> {
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoNonCopyResponse {
                        ok: true,
                        status: "ok".to_owned(),
                        candidate_id: req.candidate_id,
                        wanted_revision: req.wanted_revision,
                    })
                })
            }
            fn upload_collection_photo(
                &self,
                _submitted_filename: String,
                _bytes: Vec<u8>,
                meta_photo: MetaPhotoUpload,
                _captured_at: Option<String>,
            ) -> BoxFuture<'_, PhotoUploadOutcome> {
                let ids = self.candidate_ids.lock().unwrap().clone();
                assert_eq!(ids.len(), 2, "expected two pending candidates");
                let other_cid = ids
                    .iter()
                    .find(|c| *c != &meta_photo.asset_id)
                    .unwrap()
                    .clone();
                self.upload_attempts.lock().unwrap().push((
                    meta_photo.asset_id.clone(),
                    meta_photo.wanted_revision.clone(),
                ));

                // 1st attempt for A: return a swapped Receipt directly (exercising Engine/worker guard).
                if !self.swapped_once.swap(true, Ordering::AcqRel) {
                    return Box::pin(async move {
                        PhotoUploadOutcome::Receipt(Box::new(PixelReceiptAck {
                            ack_kind: "pixel_receipt".to_owned(),
                            collection: meta_photo.collection,
                            candidate_id: other_cid.clone(),
                            wanted_revision: format!("wrev-{other_cid}"),
                            rendition: RenditionIdentity {
                                rendition_kind: RenditionKind::Preview,
                                revision: None,
                                edit_id: None,
                                parent_original_sha256: None,
                                transform_reason: None,
                            },
                            receipt_id: Some("rcpt-swapped-worker".to_owned()),
                            coordinate: None,
                            digests: None,
                            client_class: PixelReceiptClientClass::Delivered,
                        }))
                    });
                }

                // 2nd attempt for A: swapped HTTP 200 through classify_photo_upload_response -> HOLD!
                if !self.swapped_http_once.swap(true, Ordering::AcqRel) {
                    self.releases_seen_before_valid_ack
                        .lock()
                        .unwrap()
                        .push(self.platform.released_paths.lock().unwrap().len());
                    let swapped_body = serde_json::json!({
                        "status": "ok",
                        "pixel_receipt_ack": {
                            "ack_kind": "pixel_receipt",
                            "collection": meta_photo.collection,
                            "candidate_id": other_cid,
                            "wanted_revision": format!("wrev-{other_cid}"),
                            "rendition": { "rendition_kind": "preview" },
                            "client_class": "delivered"
                        }
                    });
                    let out = classify_photo_upload_response(
                        200,
                        &serde_json::to_vec(&swapped_body).unwrap(),
                        &meta_photo,
                    );
                    assert_eq!(
                        out,
                        PhotoUploadOutcome::Hold {
                            status_code: Some(200),
                            reason_code: Some("mismatched_pixel_receipt_ack".to_owned()),
                        }
                    );
                    return Box::pin(async move { out });
                }

                // 3rd & 4th attempts: valid duplicate (canonical Original rendition) for A, then ok for B!
                let is_first_valid = self.delivered_ids.lock().unwrap().is_empty();
                if is_first_valid {
                    self.releases_seen_before_valid_ack
                        .lock()
                        .unwrap()
                        .push(self.platform.released_paths.lock().unwrap().len());
                }
                self.delivered_ids
                    .lock()
                    .unwrap()
                    .insert(meta_photo.asset_id.clone());
                let body = if is_first_valid {
                    serde_json::json!({
                        "status": "duplicate",
                        "pixel_receipt_ack": {
                            "ack_kind": "pixel_receipt",
                            "collection": meta_photo.collection,
                            "candidate_id": meta_photo.asset_id,
                            "wanted_revision": meta_photo.wanted_revision,
                            "rendition": {
                                "rendition_kind": "original",
                                "revision": "rev-canonical-orig"
                            },
                            "client_class": "delivered"
                        }
                    })
                } else {
                    serde_json::json!({
                        "status": "ok",
                        "pixel_receipt_ack": {
                            "ack_kind": "pixel_receipt",
                            "collection": meta_photo.collection,
                            "candidate_id": meta_photo.asset_id,
                            "wanted_revision": meta_photo.wanted_revision,
                            "rendition": { "rendition_kind": "preview" },
                            "client_class": "delivered"
                        }
                    })
                };
                let outcome = classify_photo_upload_response(
                    200,
                    &serde_json::to_vec(&body).unwrap(),
                    &meta_photo,
                );
                if let PhotoUploadOutcome::Receipt(ref ack) = outcome {
                    self.accepted_renditions
                        .lock()
                        .unwrap()
                        .insert(ack.candidate_id.clone(), ack.rendition.clone());
                }
                Box::pin(async move { outcome })
            }
        }

        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("SwapPhotos");
        let state = dir.path().join("app");
        let base_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            + 600_000;
        let platform = FakePlatform::new(base_ms, 0, dir.path().to_owned());
        let jpg_bytes = minimal_jpeg_with_exif_date("2025:06:15 10:20:30");
        let p1 = root.join("a.jpg");
        let p2 = root.join("b.jpg");
        write_settled(&p1, &jpg_bytes);
        write_settled(&p2, &jpg_bytes);
        platform.set_file_id("a.jpg", "a");
        platform.set_file_id("b.jpg", "b");
        platform.set_placeholder(&p1, true);
        platform.set_placeholder(&p2, true);

        let transport = Arc::new(SwappedAckTransport {
            candidate_ids: Mutex::new(Vec::new()),
            delivered_ids: Mutex::new(BTreeSet::new()),
            upload_attempts: Mutex::new(Vec::new()),
            swapped_once: std::sync::atomic::AtomicBool::new(false),
            swapped_http_once: std::sync::atomic::AtomicBool::new(false),
            accepted_renditions: Mutex::new(std::collections::BTreeMap::new()),
            platform: platform.clone(),
            releases_seen_before_valid_ack: Mutex::new(Vec::new()),
        });

        let (handle, fut) = start(
            state,
            platform.clone(),
            transport.clone(),
            Arc::new(|| false),
            Arc::new(OverlapContext::default),
            None,
        );
        let worker = tokio::spawn(fut);
        for _ in 0..40 {
            if handle.document().journal_lists_folder_photos == Some(true) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        let doc = handle
            .action(FolderActionRequest::BeginSetup {
                path: root.display().to_string(),
                overlap: None,
            })
            .await;
        let id = doc.folders[0].id.clone();
        let _ = handle
            .action(FolderActionRequest::SetDownloadsFromCloud {
                id: id.clone(),
                enabled: true,
            })
            .await;
        let _ = handle
            .action(FolderActionRequest::Confirm {
                id: id.clone(),
                span: Span::All,
            })
            .await;

        // Wait for BOTH items to finish after the two swapped-ACK rejections!
        let mut last_attempts = 0usize;
        for _ in 0..80 {
            if transport.delivered_ids.lock().unwrap().len() == 2
                && platform.released_paths.lock().unwrap().len() == 2
            {
                break;
            }
            let cur = transport.upload_attempts.lock().unwrap().len();
            if cur > last_attempts {
                last_attempts = cur;
                let _ = handle
                    .action(FolderActionRequest::Retry { id: id.clone() })
                    .await;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }

        let attempts = transport.upload_attempts.lock().unwrap().clone();
        assert_eq!(
            attempts.len(),
            4,
            "expected A (worker swapped) -> A (HTTP swapped) -> A (dup canonical) -> B (ok), got {attempts:?}"
        );
        assert_eq!(attempts[0].0, attempts[1].0);
        assert_eq!(attempts[1].0, attempts[2].0);
        assert_ne!(attempts[2].0, attempts[3].0);
        assert_eq!(
            *transport.releases_seen_before_valid_ack.lock().unwrap(),
            vec![0, 0],
            "swapped ACKs must NEVER trigger premature cloud-copy eviction before a valid matching ACK"
        );
        assert_eq!(platform.take_released().len(), 2);
        // 2 initial MetadataOnly folder activity events (a.jpg + b.jpg) + 2 valid photo receipts = 4
        // (swapped ACKs NEVER increment items_taken_in). Synchronize with the worker loop via
        // RefreshFacets so the post-release document snapshot has been published before reading it.
        let final_doc = handle.action(FolderActionRequest::RefreshFacets).await;
        assert_eq!(
            final_doc.folders[0].items_taken_in, 4,
            "swapped ACKs must never increment items_taken_in"
        );

        let renditions = transport.accepted_renditions.lock().unwrap().clone();
        let first_cid = &attempts[0].0;
        assert_eq!(
            renditions[first_cid].rendition_kind,
            RenditionKind::Original,
            "duplicate ACK must preserve canonical Original rendition metadata"
        );
        assert_eq!(
            renditions[first_cid].revision.as_deref(),
            Some("rev-canonical-orig")
        );

        drop(handle);
        let _ = tokio::time::timeout(std::time::Duration::from_secs(2), worker).await;
    }

    #[test]
    fn confirm_folder_span_all_never_unlocks_photo_history_or_emits_explicit_range() {
        use solstone_folder_sync::photo_contract::{
            CollectionRangeEstimate, FolderPhotoUpgradeState, PhotoCollectionCounts,
            PhotoCollectionRef, PhotoCollectionState, PhotoCollectionStatus, RangeSpec,
        };
        use std::collections::BTreeMap;

        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Trips");
        let state = dir.path().join("app");
        let base_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            + 600_000;
        let platform = FakePlatform::new(base_ms, 0, dir.path().to_owned());
        write_settled(&root.join("note.md"), b"trip note");
        write_settled(
            &root.join("old.jpg"),
            &minimal_jpeg_with_exif_date("2025:01:10 10:00:00"),
        );

        let mut engine = Engine::open(state.clone(), platform.clone());
        engine.set_journal_lists_folder_photos(Some(true));
        let id = engine.begin_setup(&root, None).unwrap();
        assert!(
            engine.set_photo_interpretation(&id, FolderInterpretation::PersonalPhotoCollection)
        );
        assert!(engine.set_keep_originals(&id, true));

        engine.confirm_folder(&id, Span::All).unwrap();
        // Before walk+probe finishes, full scan MUST wait!
        assert!(
            engine.next_photo_full_scan(&id, "WinBox").is_none(),
            "new folder must wait for pending photo metadata probes before full scan"
        );
        engine.run_pending_photo_probes();

        let doc = engine.document(
            Vec::new(),
            FacetsAvailability::Ready,
            false,
            true,
            false,
            Some(true),
        );
        assert!(
            !doc.folders[0].photo_history_opted_in,
            "confirm_folder(Span::All) must never set photo_history_opted_in = true"
        );

        let col = PhotoCollectionRef::Folder {
            device_cid: "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
                .to_owned(),
            folder_id: id.clone(),
        };
        let make_status = |chosen_none: bool, chosen_30d: bool, keep_orig: bool| {
            let mut est = BTreeMap::new();
            est.insert(
                "none".to_owned(),
                CollectionRangeEstimate {
                    covered: chosen_none,
                    ..Default::default()
                },
            );
            est.insert(
                "30d".to_owned(),
                CollectionRangeEstimate {
                    covered: chosen_30d,
                    delta_photos: if chosen_30d { 0 } else { 1 },
                    ..Default::default()
                },
            );
            PhotoCollectionStatus {
                contract_version: 1,
                collection: col.clone(),
                display_name: "Trips".to_owned(),
                state: if chosen_none || chosen_30d {
                    PhotoCollectionState::On
                } else {
                    PhotoCollectionState::SettingUp
                },
                substate: if chosen_none || chosen_30d {
                    "steady".to_owned()
                } else {
                    "choose".to_owned()
                },
                interpretation: Some(FolderInterpretation::PersonalPhotoCollection),
                keep_originals: keep_orig,
                selection_revision: Some("srev-1".to_owned()),
                attention: None,
                device_attention: Vec::new(),
                counts: PhotoCollectionCounts::default(),
                history_estimates: est,
                upgrade_state: if chosen_none || chosen_30d {
                    FolderPhotoUpgradeState::SharedPhotoPathActive
                } else {
                    FolderPhotoUpgradeState::PendingChoice
                },
                recognized_export: None,
            }
        };

        let (start, batches, _finish) = engine.next_photo_full_scan(&id, "WinBox").unwrap();
        assert!(
            !start.activate,
            "brand-new collection setup must send activate: false"
        );
        assert_eq!(
            start.interpretation,
            Some(FolderInterpretation::PersonalPhotoCollection)
        );
        assert_eq!(start.keep_originals, Some(true));
        assert_eq!(batches.len(), 1);
        engine.mark_photo_scan_started(&id, col.clone());
        engine.mark_photo_full_scan_completed(&id, make_status(false, false, true));

        // After scan/start ACK cleared matching setup dirty flags, configure sends ONLY
        // conditional initial_range:"none" — NEVER replaying keep_originals/interpretation
        // over a newer journal edit, and NEVER sending range/widen_range/paused!
        let cfg = engine.next_photo_configure(&id).unwrap();
        assert_eq!(cfg.initial_range, Some(RangeSpec::none()));
        assert!(cfg.range.is_none());
        assert!(cfg.widen_range.is_none());
        assert!(cfg.interpretation.is_none());
        assert!(cfg.keep_originals.is_none());
        assert!(cfg.paused.is_none());
        engine.mark_photo_configure_applied(&id, &cfg, make_status(true, false, true));
        assert!(engine.next_photo_configure(&id).is_none());

        // Repeating confirm_folder(Span::All) while active NEVER unlocks history or emits configure!
        engine.confirm_folder(&id, Span::All).unwrap();
        engine.run_pending_photo_probes();
        assert!(engine.next_photo_configure(&id).is_none());
        let doc2 = engine.document(
            Vec::new(),
            FacetsAvailability::Ready,
            false,
            true,
            false,
            Some(true),
        );
        assert!(!doc2.folders[0].photo_history_opted_in);

        // Idempotent SetPhotoPath(enabled=true, include_history=true) preserves items & queues zero range!
        assert!(engine.set_photo_path_with_listing(
            &id,
            true,
            true,
            engine::ExistingFiles::default()
        ));
        assert_eq!(engine.photo_state(&id).unwrap().items.len(), 1);
        assert!(engine.photo_state(&id).unwrap().scan_completed);
        assert!(engine.next_photo_configure(&id).is_none());

        // Pause -> resume emits paused=Some(true) then Some(false) (independent of computer_paused!).
        assert!(engine.pause_folder(&id));
        let p_cfg = engine.next_photo_configure(&id).unwrap();
        assert_eq!(p_cfg.paused, Some(true));
        assert!(p_cfg.interpretation.is_none());
        assert!(p_cfg.keep_originals.is_none());
        engine.mark_photo_configure_applied(&id, &p_cfg, make_status(true, false, true));
        assert!(engine.resume_folder(&id));
        let r_cfg = engine.next_photo_configure(&id).unwrap();
        assert_eq!(r_cfg.paused, Some(false));
        engine.mark_photo_configure_applied(&id, &r_cfg, make_status(true, false, true));

        // turn_off -> flushed -> turn_on clears pending_photo_turn_offs, sets activate_on_full_scan,
        // re-seeds dirty settings, and confirm_folder emits conditional initial_range:"none".
        assert!(engine.turn_off_folder(&id));
        engine.mark_photo_turn_off_completed(&id);
        assert!(engine.turn_on_folder(&id));
        assert!(!engine.photo_state(&id).unwrap().scan_completed);
        assert!(engine.photo_state(&id).unwrap().last_status.is_none());
        assert!(engine.photo_state(&id).unwrap().activate_on_full_scan);
        assert!(!engine.photo_state(&id).unwrap().keep_originals_dirty);
        assert!(!engine.photo_state(&id).unwrap().interpretation_dirty);
        engine.confirm_folder(&id, Span::All).unwrap();
        engine.run_pending_photo_probes();
        // Durable activate spend fail-closed check (cross-platform Linux + Windows NTFS):
        // with prior owner_reactivate_on_full_scan=true persisted on disk, create a blocking
        // directory at photos/<id>.json.tmp so atomic_write_with_backup fails ->
        // next_photo_full_scan MUST return None (zero network!), retain pending intent
        // in memory AND on disk across reload, then succeed once cleared!
        {
            let photos_dir = state.join("photos");
            let state_file = photos_dir.join(format!("{id}.json"));
            let on_disk_before = fs::read_to_string(&state_file).unwrap();
            assert!(
                on_disk_before.contains("\"owner_reactivate_on_full_scan\":true")
                    || on_disk_before.contains("\"owner_reactivate_on_full_scan\": true"),
                "prior owner_reactivate_on_full_scan=true must be persisted on disk before fault injection"
            );
            assert!(
                !on_disk_before.contains("\"activate_on_full_scan\""),
                "ambiguous legacy activate_on_full_scan key must not be serialized"
            );
            let blocker_tmp = photos_dir.join(format!("{id}.json.tmp"));
            fs::create_dir_all(&blocker_tmp).unwrap();
            let blocked = engine.next_photo_full_scan(&id, "WinBox");
            assert!(
                blocked.is_none(),
                "failed durable spend write must return None without emitting scan/start"
            );
            assert!(
                engine
                    .next_photo_status_report(&id, "WinBox", false)
                    .is_none()
                    && engine.next_photo_configure(&id).is_none()
                    && engine.next_photo_changes(&id).is_empty()
                    && !engine.can_poll_photo_wanted(&id, false),
                "failed durable spend write must keep all photo network producers silent"
            );
            assert!(
                engine.photo_state(&id).unwrap().activate_on_full_scan
                    && engine.photo_state(&id).unwrap().initial_seed_pending
                    && !engine
                        .photo_state(&id)
                        .unwrap()
                        .needs_initial_seed_reconcile,
                "failed durable spend write must restore activate_on_full_scan=true, initial_seed_pending=true, and needs_initial_seed_reconcile=false in memory"
            );
            let reloaded = Engine::open(state.clone(), platform.clone());
            assert!(
                reloaded.photo_state(&id).unwrap().activate_on_full_scan
                    && reloaded.photo_state(&id).unwrap().initial_seed_pending
                    && !reloaded
                        .photo_state(&id)
                        .unwrap()
                        .needs_initial_seed_reconcile,
                "reloaded state after failed durable spend must retain activate_on_full_scan=true and initial_seed_pending=true"
            );
            fs::remove_dir_all(&blocker_tmp).unwrap();
        }
        let (start_re, _, _) = engine.next_photo_full_scan(&id, "WinBox").unwrap();
        assert!(
            start_re.activate,
            "explicit turn_on_folder must send activate: true once after clean durable spend"
        );
        assert!(
            !engine.photo_state(&id).unwrap().activate_on_full_scan
                && !engine.photo_state(&id).unwrap().initial_seed_pending
                && engine
                    .photo_state(&id)
                    .unwrap()
                    .needs_initial_seed_reconcile,
            "activate_on_full_scan and initial_seed_pending must be durably spent before sending scan/start"
        );
        let reloaded_spent = Engine::open(state.clone(), platform.clone());
        let ps_reloaded = reloaded_spent.photo_state(&id).unwrap();
        assert!(
            !ps_reloaded.activate_on_full_scan
                && !ps_reloaded.initial_seed_pending
                && ps_reloaded.needs_initial_seed_reconcile,
            "reloaded state after clean durable spend must persist spent flags and needs_initial_seed_reconcile=true"
        );
        engine = reloaded_spent;
        engine.set_journal_lists_folder_photos(Some(true));
        assert!(
            engine.next_photo_full_scan(&id, "WinBox").is_none(),
            "lost-reply retry must reconcile via status before sending retry scan/start"
        );
        assert!(
            engine
                .next_photo_status_report(&id, "WinBox", false)
                .is_some(),
            "needs_initial_seed_reconcile must trigger POST .../status"
        );
        engine.mark_photo_status_reported(
            &id,
            "authorized".to_owned(),
            None,
            make_status(false, false, true),
        );
        let (start_re_retry, _, _) = engine.next_photo_full_scan(&id, "WinBox").unwrap();
        assert!(!start_re_retry.activate);
        assert!(start_re_retry.interpretation.is_none());
        assert!(start_re_retry.keep_originals.is_none());
        assert!(start_re_retry.facet.is_none());
        assert_eq!(
            start_re.interpretation,
            Some(FolderInterpretation::PersonalPhotoCollection)
        );
        assert_eq!(start_re.keep_originals, Some(true));
        engine.mark_photo_scan_started(&id, col.clone());
        engine.mark_photo_full_scan_completed(&id, make_status(false, false, true));
        let cfg_re = engine.next_photo_configure(&id).unwrap();
        assert_eq!(cfg_re.initial_range, Some(RangeSpec::none()));
        assert!(cfg_re.range.is_none());
        assert!(cfg_re.interpretation.is_none());
        assert!(cfg_re.keep_originals.is_none());
        engine.mark_photo_configure_applied(&id, &cfg_re, make_status(true, false, true));

        // set_kinds(photos: false -> true) while turn_off is STILL PENDING does NOT re-dirty settings!
        let no_photos = FolderKinds {
            photos: false,
            ..FolderKinds::default()
        };
        assert!(engine.pause_folder(&id));
        assert!(engine.resume_folder(&id));
        assert!(engine.set_kinds(&id, no_photos));
        assert!(engine.pending_photo_turn_offs().contains(&id));
        assert!(engine.set_kinds(&id, FolderKinds::default()));
        assert!(!engine.pending_photo_turn_offs().contains(&id));
        assert!(!engine.photo_state(&id).unwrap().keep_originals_dirty);
        assert!(!engine.photo_state(&id).unwrap().interpretation_dirty);
        assert!(engine.photo_state(&id).unwrap().activate_on_full_scan);
        assert_eq!(
            engine.photo_state(&id).unwrap().pending_initial_range,
            Some(RangeSpec::none())
        );

        // A resume still waiting when photos were switched off survives a restart.
        engine = Engine::open(state.clone(), platform.clone());
        engine.set_journal_lists_folder_photos(Some(true));
        assert!(!engine.photo_state(&id).unwrap().initial_seed_pending);
        assert!(!engine.pending_photo_turn_offs().contains(&id));
        engine.scan_all();
        let (start, _, _) = engine.next_photo_full_scan(&id, "Desk").unwrap();
        assert!(start.activate);
        assert!(start.interpretation.is_some());
        assert!(start.keep_originals.is_none() && start.facet.is_none());
        engine.mark_photo_scan_started(&id, col.clone());
        engine.mark_photo_full_scan_completed(&id, make_status(false, true, true));
        let resume = engine.next_photo_configure(&id).unwrap();
        assert_eq!(resume.paused, Some(false));
        assert!(resume.initial_range.is_none() && resume.range.is_none());
        assert!(resume.keep_originals.is_none() && resume.interpretation.is_none());
        assert!(resume.facet.is_none());
        engine.mark_photo_configure_applied(&id, &resume, make_status(false, true, true));

        // repoint_folder resets items, requires walk before full scan, and keeps
        // activate_on_full_scan = false (ordinary repoint is not a photo re-enable).
        let root2 = dir.path().join("TripsMoved");
        fs::create_dir_all(&root2).unwrap();
        engine.repoint_folder(&id, &root2).unwrap();
        let ps_rep = engine.photo_state(&id).unwrap();
        assert!(ps_rep.items.is_empty());
        assert!(ps_rep.needs_full_scan);
        assert!(!ps_rep.activate_on_full_scan);
        assert!(ps_rep.needs_walk_before_full_scan);
        assert_eq!(ps_rep.pending_initial_range, Some(RangeSpec::none()));

        // restart_setup on a paused folder preserves pause_dirty through confirm_folder!
        assert!(engine.pause_folder(&id));
        engine.restart_setup();
        assert!(engine.photo_state(&id).unwrap().pause_dirty);
        engine.confirm_folder(&id, Span::All).unwrap();
        assert_eq!(engine.folders()[0].mode, FolderMode::Paused);
        assert!(engine.photo_state(&id).unwrap().pause_dirty);
    }

    /// A confirmed folder with photo choices on, and the journal not asked yet.
    struct PhotoFolder {
        tmp: tempfile::TempDir,
        root: PathBuf,
        platform: Arc<FakePlatform>,
        ids: u32,
        id: String,
        engine: Engine,
    }

    impl PhotoFolder {
        fn new() -> Self {
            let tmp = tempfile::tempdir().unwrap();
            let root = tmp.path().join("Photos");
            fs::create_dir_all(&root).unwrap();
            let platform = FakePlatform::new(1_795_689_610_000, 0, tmp.path().to_path_buf());
            let mut engine = Engine::open(tmp.path().join("state"), platform.clone());
            let id = engine.begin_setup(&root, None).unwrap();
            engine.set_journal_lists_folder_photos(Some(true));
            engine.confirm_folder(&id, Span::Nothing).unwrap();
            assert_eq!(engine.folders()[0].photo_path_opted_in, Some(true));
            let mut this = Self {
                tmp,
                root,
                platform,
                ids: 0,
                id,
                engine,
            };
            this.reopen();
            this
        }

        fn reopen(&mut self) {
            self.engine = Engine::open(self.tmp.path().join("state"), self.platform.clone());
        }

        fn save(&mut self, name: &str, bytes: &[u8]) {
            let path = self.root.join(name);
            if !path.exists() {
                // The number a deleted file had, given out again at another time.
                self.ids += 1;
                let file = name.rsplit('/').next().unwrap();
                self.platform.set_file_id(file, &format!("id:{}", self.ids));
            }
            fs::write(&path, bytes).unwrap();
            let at = std::time::UNIX_EPOCH
                + std::time::Duration::from_millis(self.platform.now_ms() as u64);
            let file = fs::File::options().write(true).open(path).unwrap();
            file.set_modified(at).unwrap();
            self.platform.advance_ms(5_000);
        }

        fn rename(&self, from: &str, to: &str) {
            fs::rename(self.root.join(from), self.root.join(to)).unwrap();
            let [from, to] = [from, to].map(|path| path.rsplit('/').next().unwrap());
            let id = self.platform.file_ids.lock().unwrap().remove(from).unwrap();
            self.platform.set_file_id(to, &id);
        }

        fn state_file(&self) -> PathBuf {
            let photos = self.tmp.path().join("state/photos");
            photos.join(format!("{}.json", self.id))
        }

        /// Every file sent, and whether its bytes went.
        fn take(&mut self) -> Vec<(String, bool)> {
            self.platform.advance_ms(310_000);
            let mut out = Vec::new();
            while let Some(segment) = self.engine.next_delivery(false) {
                out.extend(segment.events.iter().map(|ev| {
                    let has_bytes = segment
                        .content_files
                        .iter()
                        .any(|file| file.event_id == ev.id);
                    (ev.rel_path.clone(), has_bytes)
                }));
                self.engine
                    .record_outcome(&segment, DeliveryOutcome::Delivered);
            }
            out
        }

        fn list(&self) -> engine::ExistingFiles {
            engine::walk_existing_files_for_opt_in(&self.root, self.platform.as_ref())
        }

        /// The photos a look asks about, which are the ones not held out.
        fn new_photos(&mut self) -> Vec<String> {
            self.engine
                .scan_all_with_options(false, CloudDownloadPauseReason::None, None);
            let plans = self.engine.take_pending_photo_probes();
            let probes = plans.into_iter().flat_map(|plan| plan.probes);
            probes.map(|probe| probe.rel_path).collect()
        }

        fn is_held_out(&self, name: &str) -> bool {
            let state = self.engine.photo_state(&self.id).unwrap();
            state.is_pre_opt_in_excluded(name)
        }
    }

    /// Keep the list and the photo state from being replaced, whoever asks, with a folder
    /// that has something in it where the new file is first written.
    fn block_saves(f: &PhotoFolder, is_blocked: bool) {
        let state = f.tmp.path().join("state");
        for tmp in [
            state.join("ledger.json.tmp"),
            f.state_file().with_extension("json.tmp"),
        ] {
            if is_blocked {
                fs::create_dir_all(tmp.join("in-the-way")).unwrap();
            } else {
                fs::remove_dir_all(tmp).unwrap();
            }
        }
    }

    fn is_choice_unsaved(engine: &Engine) -> bool {
        engine
            .document(vec![], FacetsAvailability::Ready, false, true, false, None)
            .choice_unsaved
    }

    fn is_add_refused(engine: &Engine) -> bool {
        engine
            .document(vec![], FacetsAvailability::Ready, false, true, false, None)
            .add_refused
    }

    /// A folder with photo choices on and a note waiting to go.
    fn folder_with_waiting_note() -> PhotoFolder {
        let mut f = PhotoFolder::new();
        f.save("a.md", b"note\n");
        f.engine.scan_all();
        assert_eq!(f.engine.folders()[0].pending.len(), 1);
        assert!(f.state_file().exists());
        f
    }

    #[test]
    fn a_choice_that_cant_be_saved_counts_at_once_and_is_saved_later() {
        type Choose = fn(&mut Engine, &str);
        type IsMade = fn(&[engine::FolderRecord]) -> bool;
        let choices: [(&str, Choose, IsMade); 6] = [
            (
                "off",
                |engine, id| assert!(engine.turn_off_folder(id)),
                |folders| folders[0].mode == FolderMode::Off,
            ),
            (
                "pause",
                |engine, id| assert!(engine.pause_folder(id)),
                |folders| folders[0].mode == FolderMode::Paused,
            ),
            (
                "notes off",
                |engine, id| {
                    let kinds = FolderKinds {
                        notes: false,
                        other: false,
                        ..FolderKinds::default()
                    };
                    assert!(engine.set_kinds(id, kinds));
                },
                |folders| !folders[0].kinds.notes,
            ),
            (
                "photo choices off",
                |engine, id| assert!(engine.set_photo_path(id, false, false)),
                |folders| folders[0].photo_path_opted_in != Some(true),
            ),
            (
                "downloads off",
                |engine, id| assert!(engine.set_downloads_from_cloud(id, false)),
                |folders| !folders[0].downloads_from_cloud,
            ),
            (
                "removed",
                |engine, id| assert!(engine.remove_folder(id)),
                |folders| folders.is_empty(),
            ),
        ];
        for (name, choose, is_made) in choices {
            let mut f = folder_with_waiting_note();
            let id = f.id.clone();
            assert!(f.engine.set_downloads_from_cloud(&id, true));
            let list = f.tmp.path().join("state/ledger.json");
            let (before, photos) = (fs::read(&list).unwrap(), fs::read(f.state_file()).unwrap());

            block_saves(&f, true);
            choose(&mut f.engine, &id);
            f.engine.save_what_is_owed();
            assert!(is_made(f.engine.folders()), "{name}");
            assert!(is_choice_unsaved(&f.engine), "{name}");
            // A restart now goes back to the choice before, and finds all it needs.
            assert_eq!(fs::read(&list).unwrap(), before, "{name}");
            assert_eq!(fs::read(f.state_file()).unwrap(), photos, "{name}");
            if !matches!(name, "photo choices off" | "downloads off") {
                f.engine.scan_all();
                assert!(f.take().is_empty(), "{name}");
            }

            block_saves(&f, false);
            f.engine.save_what_is_owed();
            assert!(!is_choice_unsaved(&f.engine), "{name}");
            f.reopen();
            assert!(is_made(f.engine.folders()), "{name}");
            let keeps_photos = !matches!(name, "photo choices off" | "removed");
            assert_eq!(f.state_file().exists(), keeps_photos, "{name}");
        }
    }

    #[test]
    fn a_downloaded_copy_is_freed_only_after_the_choice_that_drops_it_is_saved() {
        let mut f = PhotoFolder::new();
        let id = f.id.clone();
        f.engine.set_downloads_from_cloud(&id, true);
        f.save("a.md", b"note\n");
        f.platform.set_placeholder(&f.root.join("a.md"), true);
        f.engine.scan_all();
        assert_eq!(f.engine.folders()[0].pending.len(), 1);
        block_saves(&f, true);
        let kinds = FolderKinds {
            notes: false,
            other: false,
            ..FolderKinds::default()
        };
        assert!(f.engine.set_kinds(&id, kinds));
        f.engine.flush_cloud_releases();
        assert!(f.platform.take_released().is_empty());
        block_saves(&f, false);
        f.engine.save_what_is_owed();
        f.engine.flush_cloud_releases();
        assert_eq!(f.platform.take_released().len(), 1);
    }

    #[test]
    fn a_receipt_that_cant_be_saved_is_saved_later_without_a_notice() {
        let mut f = folder_with_waiting_note();
        block_saves(&f, true);
        assert_eq!(f.take(), [("a.md".to_owned(), true)]);
        assert!(!is_choice_unsaved(&f.engine));
        block_saves(&f, false);
        let open = || Engine::open(f.tmp.path().join("state"), f.platform.clone());
        assert_eq!(open().folders()[0].pending.len(), 1);
        f.engine.save_what_is_owed();
        assert!(open().folders()[0].pending.is_empty());
    }

    #[test]
    fn a_list_that_cant_be_read_just_now_comes_back_whole() {
        for (pairs, restarts) in [(false, false), (false, true), (true, false), (true, true)] {
            let case = format!("pairs {pairs} restarts {restarts}");
            let mut f = folder_with_waiting_note();
            let id = f.id.clone();
            let state = f.tmp.path().join("state");
            let (list, aside) = (state.join("ledger.json"), f.tmp.path().join("list.json"));
            // A folder where the file should be can't be read as one, whoever asks.
            fs::rename(&list, &aside).unwrap();
            fs::create_dir(&list).unwrap();
            let backup = fs::read(state.join("ledger.json.bak")).unwrap();

            f.reopen();
            assert!(f.engine.folders().is_empty(), "{case}");
            let other = f.tmp.path().join("Other");
            fs::create_dir(&other).unwrap();
            assert!(f.engine.begin_setup(&other, None).is_err(), "{case}");
            assert!(is_add_refused(&f.engine), "{case}");
            assert!(!is_choice_unsaved(&f.engine), "{case}");
            if pairs {
                f.engine.restart_setup();
            }
            f.engine.scan_all();
            assert!(f.take().is_empty(), "{case}");
            f.engine.save_what_is_owed();
            assert!(!f.engine.read_list_again(), "{case}");
            assert!(list.is_dir() && f.state_file().exists(), "{case}");
            assert_eq!(fs::read(state.join("ledger.json.bak")).unwrap(), backup);

            fs::remove_dir(&list).unwrap();
            fs::rename(&aside, &list).unwrap();
            if restarts {
                f.reopen();
            } else {
                assert!(f.engine.read_list_again(), "{case}");
            }
            assert!(!is_add_refused(&f.engine), "{case}");
            assert!(!is_choice_unsaved(&f.engine), "{case}");
            assert_eq!(f.engine.folders()[0].pending.len(), 1, "{case}");
            assert!(f.engine.photo_state(&id).is_some(), "{case}");
            let mode = if pairs {
                FolderMode::SettingUp
            } else {
                FolderMode::On
            };
            assert_eq!(f.engine.folders()[0].mode, mode, "{case}");
            // It is asked for only once.
            assert!(!state.join("setup-owed").exists(), "{case}");
        }
    }

    #[test]
    fn a_list_from_a_newer_or_damaged_file_is_kept_and_an_older_on_never_takes_its_place() {
        let mut f = folder_with_waiting_note();
        let id = f.id.clone();
        let state = f.tmp.path().join("state");
        let list = state.join("ledger.json");
        let backup = state.join("ledger.json.bak");
        assert!(f.engine.turn_off_folder(&id));
        let older = fs::read(&backup).unwrap();
        assert!(String::from_utf8_lossy(&older).contains("\"mode\": \"on\""));
        for (name, bytes) in [
            ("ledger.json.unread", &b"{"[..]),
            ("ledger.json.unread-2", &b"{\"v\":99,\"folders\":[]}"[..]),
        ] {
            fs::write(&list, bytes).unwrap();
            fs::write(&backup, &older).unwrap();
            f.reopen();
            assert!(f.engine.folders().is_empty());
            f.engine.scan_all();
            f.engine.restart_setup();
            f.engine.save_what_is_owed();
            assert!(!f.engine.read_list_again());
            assert_eq!(fs::read(&list).unwrap(), bytes);
            assert_eq!(fs::read(&backup).unwrap(), older);

            // The app stops after the old list is moved and before the new one is saved.
            let root = f.tmp.path().join(name);
            fs::create_dir(&root).unwrap();
            block_saves(&f, true);
            f.engine.begin_setup(&root, None).unwrap();
            assert!(is_choice_unsaved(&f.engine));
            assert_eq!(fs::read(state.join(name)).unwrap(), bytes);
            let open = || Engine::open(state.clone(), f.platform.clone());
            assert!(open().folders().is_empty());

            block_saves(&f, false);
            f.engine.save_what_is_owed();
            let reopened = open();
            assert_eq!(reopened.folders().len(), 1);
            assert_eq!(reopened.folders()[0].path, classify::normalize_path(&root));
            assert_eq!(
                fs::read(state.join(format!("{name}.bak"))).unwrap(),
                older,
                "the older copy is kept too"
            );
            assert!(f.state_file().exists());
        }
    }

    #[test]
    fn the_notice_goes_once_photo_choices_are_saved_too() {
        let mut f = PhotoFolder::new();
        let id = f.id.clone();
        let tmp = f.state_file().with_extension("json.tmp");
        fs::create_dir_all(tmp.join("in-the-way")).unwrap();
        assert!(f.engine.scan_older_photo_history(&id));
        assert!(is_choice_unsaved(&f.engine));
        f.engine.save_what_is_owed();
        assert!(is_choice_unsaved(&f.engine));

        fs::remove_dir_all(&tmp).unwrap();
        // The next look saves the photo state itself, before anything is tried again.
        f.engine.mark_photo_scan_restart(&id);
        f.engine.save_what_is_owed();
        assert!(!is_choice_unsaved(&f.engine));
    }

    #[test]
    fn photo_state_of_folders_that_are_gone_is_deleted_unless_a_list_was_set_aside() {
        let mut f = folder_with_waiting_note();
        let state = f.tmp.path().join("state");
        let gone = state.join("photos/gone.json");
        fs::write(&gone, b"{}").unwrap();
        let aside = state.join("ledger.json.unread");
        fs::write(&aside, b"not a list").unwrap();
        f.reopen();
        assert!(gone.exists() && f.state_file().exists());

        fs::remove_file(&aside).unwrap();
        f.reopen();
        assert!(!gone.exists());
        assert!(f.state_file().exists(), "one in use stays");
    }

    #[test]
    fn the_saved_list_is_there_all_through_a_save() {
        let mut f = folder_with_waiting_note();
        let id = f.id.clone();
        let list = f.tmp.path().join("state/ledger.json");
        let is_done = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let watcher = std::thread::spawn({
            let is_done = Arc::clone(&is_done);
            move || {
                let is_missing = |path: &Path| {
                    fs::metadata(path).is_err_and(|err| err.kind() == std::io::ErrorKind::NotFound)
                };
                let mut times_missing = 0;
                while !is_done.load(Ordering::Acquire) {
                    times_missing += usize::from(is_missing(&list));
                }
                times_missing
            }
        });
        for _ in 0..500 {
            assert!(f.engine.pause_folder(&id));
            assert!(f.engine.resume_folder(&id));
        }
        is_done.store(true, Ordering::Release);
        assert_eq!(watcher.join().unwrap(), 0);
    }

    #[test]
    fn opted_in_photos_wait_unread_until_the_journal_says_how_they_go() {
        for (listed, photo_bytes_go) in [(true, false), (false, true)] {
            let mut f = PhotoFolder::new();
            f.save("a.jpg", b"jpeg");
            f.save("a.md", b"note\n");
            f.engine.scan_all();
            f.save("a.jpg", b"jpeg, edited");
            f.engine.scan_all();
            let photo = classify::normalize_path(&f.root.join("a.jpg"));
            assert!(!f.platform.opened_paths.lock().unwrap().contains(&photo));
            assert_eq!(
                f.take(),
                [("a.md".to_owned(), true)],
                "only the photo waits"
            );
            assert_eq!(f.engine.folders()[0].pending.len(), 1);

            f.engine.set_journal_lists_folder_photos(Some(listed));
            f.engine.scan_all();
            assert_eq!(f.take(), [("a.jpg".to_owned(), photo_bytes_go)]);
        }

        // A folder that never chose this sends its photos whatever is known.
        for listed in [None, Some(false), Some(true)] {
            let mut f = PhotoFolder::new();
            let id = f.id.clone();
            f.engine.set_photo_path(&id, false, false);
            f.engine.set_journal_lists_folder_photos(listed);
            f.save("a.jpg", b"jpeg");
            f.engine.scan_all();
            assert_eq!(f.take(), [("a.jpg".to_owned(), true)]);
        }
    }

    #[test]
    fn an_opted_in_online_only_photo_isnt_downloaded_before_the_journal_answers() {
        let mut f = PhotoFolder::new();
        let id = f.id.clone();
        f.engine.set_downloads_from_cloud(&id, true);
        f.save("a.jpg", b"jpeg");
        f.save("a.md", b"note\n");
        for name in ["a.jpg", "a.md"] {
            f.platform.set_placeholder(&f.root.join(name), true);
        }
        let look = |f: &mut PhotoFolder| {
            f.engine
                .scan_all_with_options(true, CloudDownloadPauseReason::None, None);
            f.platform.fetched_paths.lock().unwrap().clone()
        };
        let name = |name: &str| classify::normalize_path(&f.root.join(name));
        let (photo, note) = (name("a.jpg"), name("a.md"));
        assert_eq!(look(&mut f), std::slice::from_ref(&note));
        f.engine.set_journal_lists_folder_photos(Some(false));
        assert_eq!(look(&mut f), [note, photo]);
    }

    #[test]
    fn opting_in_changes_photos_that_are_already_waiting() {
        let mut f = PhotoFolder::new();
        let id = f.id.clone();
        f.engine.set_photo_path(&id, false, false);
        f.engine.set_journal_lists_folder_photos(Some(true));
        f.save("a.jpg", b"jpeg");
        f.engine.scan_all();
        assert_eq!(
            f.engine.folders()[0].pending[0].delivery,
            DeliveryMode::Content
        );
        assert!(f.engine.set_photo_path(&id, true, false));
        assert_eq!(f.take(), [("a.jpg".to_owned(), false)]);
    }

    #[test]
    fn photos_already_there_stay_held_out_when_opt_in_cant_list_the_whole_folder() {
        for listed_some in [false, true] {
            let mut f = PhotoFolder::new();
            let id = f.id.clone();
            f.engine.set_journal_lists_folder_photos(Some(true));
            f.engine.set_photo_path(&id, false, false);
            f.save("a.jpg", b"jpeg");
            f.save("b.jpg", b"jpeg");
            let locked = f.root.join("b.jpg");
            f.platform.set_reparse_error(&locked, true);
            let listing = if listed_some {
                f.list()
            } else {
                engine::ExistingFiles::default()
            };
            assert!(!listing.complete);
            assert!(
                f.engine
                    .set_photo_path_with_listing(&id, true, false, listing)
            );

            // Still can't see all of it, then can. Nothing there by then is new.
            f.reopen();
            f.engine.set_journal_lists_folder_photos(Some(true));
            assert_eq!(f.new_photos(), [""; 0]);
            f.platform.set_reparse_error(&locked, false);
            f.engine.scan_all();
            assert!(f.is_held_out("a.jpg") && f.is_held_out("b.jpg"));
            assert!(!f.engine.photo_state(&id).unwrap().inventory_owed);
            f.save("new.jpg", b"jpeg");
            assert_eq!(f.new_photos(), ["new.jpg"]);
        }
    }

    #[test]
    fn a_complete_opt_in_listing_brings_in_the_next_photo_even_offline() {
        let mut f = PhotoFolder::new();
        let id = f.id.clone();
        f.engine.set_photo_path(&id, false, false);
        f.save("old.jpg", b"jpeg");
        let listing = f.list();
        assert!(
            f.engine
                .set_photo_path_with_listing(&id, true, false, listing)
        );
        assert!(!f.engine.photo_state(&id).unwrap().inventory_owed);

        // While the journal can't be asked, a rename is still followed.
        f.rename("old.jpg", "moved.jpg");
        f.engine.scan_all();
        f.save("old.jpg", b"another");
        f.engine.scan_all();
        f.reopen();
        f.engine.set_journal_lists_folder_photos(Some(true));
        assert_eq!(f.new_photos(), ["old.jpg"]);
    }

    #[test]
    fn lost_photo_state_holds_out_what_is_there_and_keeps_its_bytes() {
        const NEWER: &[u8] = b"{\"schema\": 99}";
        for corrupt in [false, true] {
            let mut f = PhotoFolder::new();
            let id = f.id.clone();
            let path = f.state_file();
            let backup = path.with_extension("json.bak");
            let unread = path.with_extension("json.unread");
            assert!(path.exists());
            if corrupt {
                // Its older backup reads fine, and must not come back.
                fs::copy(&path, &backup).unwrap();
                fs::write(&path, NEWER).unwrap();
            } else {
                fs::remove_file(&path).unwrap();
                let _ = fs::remove_file(&backup);
            }
            f.save("old.jpg", b"jpeg");
            for _ in 0..2 {
                // Twice, because the first start sets the unread state aside.
                f.reopen();
                f.reopen();
                f.engine.set_journal_lists_folder_photos(Some(true));
                f.engine.scan_all();
                assert!(f.is_held_out("old.jpg"));
            }
            assert_eq!(fs::read(&unread).ok(), corrupt.then(|| NEWER.to_vec()));

            f.reopen();
            assert!(f.engine.scan_older_photo_history(&id));
            let state = f.engine.photo_state(&id).unwrap();
            assert!(!state.has_held_out_photo_history());
            f.engine.set_photo_path(&id, false, false);
            assert!(!unread.exists());
        }
    }

    #[test]
    fn photo_state_that_cant_be_read_just_now_is_left_alone_until_it_can() {
        let mut f = PhotoFolder::new();
        let id = f.id.clone();
        let path = f.state_file();
        let unread = path.with_extension("json.unread");
        let kept = f.tmp.path().join("kept.json");
        // A folder where the file should be can't be read as one, whoever asks.
        fs::rename(&path, &kept).unwrap();
        fs::create_dir(&path).unwrap();
        f.reopen();
        f.engine.set_journal_lists_folder_photos(Some(true));
        f.save("new.jpg", b"jpeg");
        f.save("a.md", b"note\n");
        f.engine.scan_all();
        f.engine.scan_all();
        assert!(f.engine.photo_state(&id).is_none());
        assert_eq!(f.take(), [("a.md".to_owned(), true)]);
        assert!(path.is_dir() && !unread.exists());

        fs::remove_dir(&path).unwrap();
        fs::rename(&kept, &path).unwrap();
        assert_eq!(f.new_photos(), ["new.jpg"]);
        assert!(!f.is_held_out("new.jpg"));
        assert_eq!(f.take(), [("new.jpg".to_owned(), false)]);

        // A new choice doesn't wait for it.
        let _ = fs::remove_file(path.with_extension("json.bak"));
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        f.reopen();
        assert!(f.engine.set_keep_originals(&id, true));
        assert!(f.engine.photo_state(&id).unwrap().inventory_owed);
        assert!(path.is_file() && unread.is_dir());
    }

    #[test]
    fn photo_ids_dont_start_again_when_choices_do() {
        let mut f = PhotoFolder::new();
        let id = f.id.clone();
        let from_clock = f.platform.now_ms() as u64;
        f.engine.set_photo_path(&id, false, false);
        f.engine.set_photo_path(&id, true, false);
        assert_eq!(f.engine.photo_state(&id).unwrap().next_seq, from_clock);
    }

    #[cfg(unix)]
    #[allow(clippy::join_absolute_paths)] // The name only looks like one here.
    #[test]
    fn a_held_out_photo_on_a_disk_inside_the_folder_waits_for_the_disk() {
        for opted_in_while_out in [false, true] {
            // A link named as Windows names a disk mounted in a folder. It dangles
            // while the disk is out.
            let mut f = PhotoFolder::new();
            let id = f.id.clone();
            f.engine.set_photo_path(&id, false, false);
            let name = r"\\?\Volume{1}";
            let (disk, out) = (f.root.join(name), f.tmp.path().join("out"));
            fs::create_dir(&disk).unwrap();
            std::os::unix::fs::symlink(name, f.root.join("card")).unwrap();
            f.save("card/old.jpg", b"older jpeg");
            f.engine.scan_all();
            if opted_in_while_out {
                fs::rename(&disk, &out).unwrap();
            }
            let listing = f.list();
            assert_eq!(listing.complete, !opted_in_while_out);
            assert!(
                f.engine
                    .set_photo_path_with_listing(&id, true, false, listing)
            );
            if !opted_in_while_out {
                fs::rename(&disk, &out).unwrap();
            }
            f.engine.set_journal_lists_folder_photos(Some(true));
            for _ in 0..2 {
                f.engine.scan_all();
                assert!(f.is_held_out("card/old.jpg"));
            }

            // Renamed elsewhere, and back with a new one beside it.
            fs::rename(&out, &disk).unwrap();
            f.rename("card/old.jpg", "card/moved.jpg");
            if opted_in_while_out {
                assert_eq!(f.new_photos(), [""; 0]);
                f.engine.scan_all();
            }
            f.save("card/new.jpg", b"jpeg");
            assert_eq!(f.new_photos(), ["card/new.jpg"]);
            f.engine.scan_all();
            assert!(f.is_held_out("card/moved.jpg"));

            // Deleted there, its name is free.
            fs::remove_file(f.root.join("card/moved.jpg")).unwrap();
            f.engine.scan_all();
            assert!(!f.is_held_out("card/moved.jpg"));
        }
    }

    #[test]
    fn finding_a_folder_again_keeps_its_older_photos_held_out() {
        let mut f = PhotoFolder::new();
        let id = f.id.clone();
        f.engine.set_photo_path(&id, false, false);
        f.save("old.jpg", b"jpeg");
        f.engine.scan_all();
        f.engine.set_photo_path(&id, true, false);
        f.engine.scan_all();
        let moved = f.tmp.path().join("Moved");
        fs::rename(&f.root, &moved).unwrap();
        f.engine.repoint_folder(&id, &moved).unwrap();
        f.engine.set_journal_lists_folder_photos(Some(true));
        f.engine.scan_all();
        assert!(f.is_held_out("old.jpg"));
    }

    #[test]
    fn offline_photo_downgrade_and_legacy_05d176c0_upgrade_cases_a_and_b() {
        use solstone_folder_sync::photo_contract::{
            CollectionRangeEstimate, FolderPhotoUpgradeState, PhotoCollectionCounts,
            PhotoCollectionRef, PhotoCollectionState, PhotoCollectionStatus, RangeSpec,
        };
        use std::collections::BTreeMap;

        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Legacy");
        let state = dir.path().join("app");
        fs::create_dir_all(&root).unwrap();
        let base_ms = 1_784_116_800_000i64;
        let platform = FakePlatform::new(base_ms, 0, dir.path().to_owned());

        // 1. Offline-queued FileKind::Photo Content event gets downgraded when folder_photos becomes Some(true).
        let mut engine = Engine::open(state.clone(), platform.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        write_settled(
            &root.join("offline.jpg"),
            &minimal_jpeg_with_exif_date("2025:06:15 10:00:00"),
        );
        engine.confirm_folder(&id, Span::All).unwrap();
        engine.set_photo_path_with_listing(&id, true, false, engine::ExistingFiles::default());
        // Force a legacy photo_history_opted_in=Some(true) in persisted ledger.json + Case A photo state.
        drop(engine);
        let ledger_path = state.join("ledger.json");
        let mut ledger_val: serde_json::Value =
            serde_json::from_slice(&fs::read(&ledger_path).unwrap()).unwrap();
        ledger_val["folders"][0]["photo_history_opted_in"] = serde_json::json!(true);
        fs::write(
            &ledger_path,
            serde_json::to_vec_pretty(&ledger_val).unwrap(),
        )
        .unwrap();

        let photos_dir = state.join("photos");
        fs::create_dir_all(&photos_dir).unwrap();
        fs::write(
            photos_dir.join(format!("{id}.json")),
            serde_json::to_vec(&serde_json::json!({
                "schema": 1,
                "next_seq": 2,
                "scan_completed": true,
                "needs_full_scan": false,
                "bootstrap_zero_scan_pending": false,
                "config_dirty": false,
                "pending_range": null,
                "pending_widen_range": null
            }))
            .unwrap(),
        )
        .unwrap();

        let mut reopened = Engine::open(state.clone(), platform.clone());
        reopened.set_journal_lists_folder_photos(Some(true));
        assert!(reopened.next_photo_configure(&id).is_none());
        let doc_unhydrated = reopened.document(
            Vec::new(),
            FacetsAvailability::Ready,
            false,
            true,
            false,
            Some(true),
        );
        assert!(
            !doc_unhydrated.folders[0].photo_history_opted_in,
            "local legacy photo_history_opted_in=Some(true) must be ignored before journal hydration"
        );
        assert!(
            reopened
                .next_photo_status_report(&id, "WinBox", false)
                .is_some()
        );

        let col = PhotoCollectionRef::Folder {
            device_cid: "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
                .to_owned(),
            folder_id: id.clone(),
        };
        let make_status = |none_cov: bool, d30_cov: bool| PhotoCollectionStatus {
            contract_version: 1,
            collection: col.clone(),
            display_name: "Legacy".to_owned(),
            state: PhotoCollectionState::On,
            substate: "steady".to_owned(),
            interpretation: Some(FolderInterpretation::PersonalPhotoCollection),
            keep_originals: true,
            selection_revision: Some("srev-a".to_owned()),
            attention: None,
            device_attention: Vec::new(),
            counts: PhotoCollectionCounts::default(),
            history_estimates: BTreeMap::from([
                (
                    "none".to_owned(),
                    CollectionRangeEstimate {
                        covered: none_cov,
                        ..Default::default()
                    },
                ),
                (
                    "30d".to_owned(),
                    CollectionRangeEstimate {
                        covered: d30_cov,
                        ..Default::default()
                    },
                ),
            ]),
            upgrade_state: FolderPhotoUpgradeState::SharedPhotoPathActive,
            recognized_export: None,
        };
        // Day-31 under chosen_range=="none": both none.covered AND 30d.covered are true -> MUST be false!
        reopened.mark_photo_status_reported(
            &id,
            "authorized".to_owned(),
            None,
            make_status(true, true),
        );
        let doc_day31 = reopened.document(
            Vec::new(),
            FacetsAvailability::Ready,
            false,
            true,
            false,
            Some(true),
        );
        assert!(!doc_day31.folders[0].photo_history_opted_in);
        assert_eq!(
            doc_day31.folders[0].photo_interpretation,
            FolderInterpretation::PersonalPhotoCollection
        );
        assert!(doc_day31.folders[0].keep_originals);

        // Journal confirms 30d (none.covered=false, 30d.covered=true) -> true!
        reopened.mark_photo_status_reported(
            &id,
            "authorized".to_owned(),
            None,
            make_status(false, true),
        );
        let doc_30d = reopened.document(
            Vec::new(),
            FacetsAvailability::Ready,
            false,
            true,
            false,
            Some(true),
        );
        assert!(doc_30d.folders[0].photo_history_opted_in);

        // 2. Legacy 05d176c0 upgrade Case B: unsynced pending_widen_range:"all", needs_full_scan:true,
        //    empty items -> discards legacy widen, gates full scan behind walk+probe!
        fs::write(
            photos_dir.join(format!("{id}.json")),
            serde_json::to_vec(&serde_json::json!({
                "schema": 1,
                "next_seq": 1,
                "scan_completed": true,
                "needs_full_scan": true,
                "bootstrap_zero_scan_pending": false,
                "config_dirty": true,
                "pending_range": null,
                "pending_widen_range": "all"
            }))
            .unwrap(),
        )
        .unwrap();
        let mut reopened_b = Engine::open(state, platform);
        reopened_b.set_journal_lists_folder_photos(Some(true));
        assert!(
            reopened_b.next_photo_full_scan(&id, "WinBox").is_none(),
            "Case B with empty items must wait for walk+probe before full scan"
        );
        assert_eq!(
            reopened_b.photo_state(&id).unwrap().pending_initial_range,
            Some(RangeSpec::none())
        );
        assert!(
            reopened_b
                .photo_state(&id)
                .unwrap()
                .needs_walk_before_full_scan
        );
        assert!(!reopened_b.photo_state(&id).unwrap().activate_on_full_scan);
    }

    #[tokio::test(start_paused = true)]
    async fn production_worker_15_9_0_http_boundary_fails_closed_without_range_fallback() {
        use solstone_folder_sync::photo_contract::{
            FolderPhotoConfigureRequest, FolderPhotoNonCopyResponse, FolderPhotoScanBatchRequest,
            FolderPhotoScanBatchResponse, FolderPhotoScanChangesRequest,
            FolderPhotoScanChangesResponse, FolderPhotoScanFinishRequest,
            FolderPhotoScanFinishResponse, FolderPhotoScanStartRequest,
            FolderPhotoScanStartResponse, FolderPhotoStatusRequest, FolderPhotoStatusResponse,
            FolderPhotoWantedResponse, MetaPhotoUpload, PhotoCollectionStatus, WantedNonCopyReport,
        };
        use std::io::{Read, Write};
        use std::net::{TcpListener, TcpStream};

        fn http_json(
            addr: std::net::SocketAddr,
            method: &str,
            path: &str,
            body: Option<&[u8]>,
        ) -> serde_json::Value {
            let mut stream = TcpStream::connect(addr).unwrap();
            let req = match body {
                Some(b) => format!(
                    "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    b.len()
                ),
                None => format!(
                    "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n"
                ),
            };
            stream.write_all(req.as_bytes()).unwrap();
            if let Some(b) = body {
                stream.write_all(b).unwrap();
            }
            let mut resp = Vec::new();
            stream.read_to_end(&mut resp).unwrap();
            let pos = resp
                .windows(4)
                .position(|w| w == b"\r\n\r\n")
                .expect("HTTP separator");
            serde_json::from_slice(&resp[pos + 4..]).unwrap()
        }

        // Real local TCP/HTTP server modeling 15.9.0 (f9e5cbaf1139):
        // ConfigureBody has NO `initial_range` field so serde ignores it and returns
        // 200 OK with substate="choose" and all history_estimates covered=false!
        #[derive(serde::Deserialize)]
        struct Legacy159ConfigureBody {
            folder_id: String,
            #[serde(default)]
            range: Option<serde_json::Value>,
            #[serde(default)]
            widen_range: Option<serde_json::Value>,
        }

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        listener.set_nonblocking(true).unwrap();
        let stop_srv = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stop_srv_bg = Arc::clone(&stop_srv);
        let raw_configures: Arc<Mutex<Vec<serde_json::Value>>> = Arc::new(Mutex::new(Vec::new()));
        let raw_configures_srv = Arc::clone(&raw_configures);
        let saw_legacy_range = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let saw_legacy_range_srv = Arc::clone(&saw_legacy_range);
        let device_cid =
            "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_owned();
        let cid_srv = device_cid.clone();

        let server_thread = std::thread::spawn(move || {
            while !stop_srv_bg.load(Ordering::Acquire) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let mut buf = Vec::new();
                        let mut tmp = [0u8; 4096];
                        let mut header_end = None;
                        let mut content_len = 0usize;
                        loop {
                            let n = match stream.read(&mut tmp) {
                                Ok(0) | Err(_) => break,
                                Ok(n) => n,
                            };
                            buf.extend_from_slice(&tmp[..n]);
                            if header_end.is_none()
                                && let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n")
                            {
                                header_end = Some(pos + 4);
                                let hdrs = String::from_utf8_lossy(&buf[..pos]);
                                for line in hdrs.lines() {
                                    if let Some((k, v)) = line.split_once(':')
                                        && k.trim().eq_ignore_ascii_case("content-length")
                                    {
                                        content_len = v.trim().parse().unwrap_or(0);
                                    }
                                }
                            }
                            if let Some(end) = header_end
                                && buf.len() >= end + content_len
                            {
                                break;
                            }
                        }
                        let Some(end) = header_end else {
                            continue;
                        };
                        let head = String::from_utf8_lossy(&buf[..end]);
                        let path = head
                            .lines()
                            .next()
                            .and_then(|l| l.split_whitespace().nth(1))
                            .unwrap_or("/");
                        let body = &buf[end..buf.len().min(end + content_len)];
                        let make_choose_status = |fid: &str| {
                            serde_json::json!({
                                "contract_version": 1,
                                "collection": {
                                    "kind": "folder",
                                    "device_cid": cid_srv,
                                    "folder_id": fid,
                                },
                                "display_name": "Trips159",
                                "state": "setting_up",
                                "substate": "choose",
                                "interpretation": "mixed",
                                "keep_originals": false,
                                "selection_revision": "srev-159",
                                "device_attention": [],
                                "counts": {
                                    "scanned_total": 1,
                                    "selected": 0,
                                    "received": 0,
                                    "pending_analysis": 0,
                                    "in_journal": 0,
                                    "waiting_on_device": 0,
                                    "available": 1,
                                    "left_out": 0,
                                    "undated": 0,
                                    "unavailable": 0,
                                    "selected_originals": 0,
                                    "moved_to_trash_by_owner": 0
                                },
                                "history_estimates": {
                                    "none": { "photos": 0, "days": 0, "segments": 0, "thoughts": 0, "delta_photos": 0, "delta_days": 0, "delta_segments": 0, "delta_thoughts": 0, "covered": false, "left_out": 0 },
                                    "all": { "photos": 1, "days": 1, "segments": 1, "thoughts": 1, "delta_photos": 1, "delta_days": 1, "delta_segments": 1, "delta_thoughts": 1, "covered": false, "left_out": 0 }
                                },
                                "upgrade_state": "pending_choice"
                            })
                        };
                        let resp_json = if path.ends_with("/scan/start") {
                            let val: serde_json::Value = serde_json::from_slice(body).unwrap();
                            let fid = val["folder_id"].as_str().unwrap();
                            serde_json::json!({
                                "ok": true,
                                "collection": { "kind": "folder", "device_cid": cid_srv, "folder_id": fid }
                            })
                        } else if path.ends_with("/scan/batch") {
                            let val: serde_json::Value = serde_json::from_slice(body).unwrap();
                            let n = val["candidates"].as_array().map_or(0, Vec::len);
                            serde_json::json!({ "ok": true, "accepted": n })
                        } else if path.ends_with("/scan/finish") {
                            let val: serde_json::Value = serde_json::from_slice(body).unwrap();
                            let fid = val["folder_id"].as_str().unwrap();
                            serde_json::json!({
                                "ok": true,
                                "selection_revision": "srev-159",
                                "status": make_choose_status(fid)
                            })
                        } else if path.ends_with("/configure") {
                            let raw_val: serde_json::Value = serde_json::from_slice(body).unwrap();
                            raw_configures_srv.lock().unwrap().push(raw_val);
                            let parsed: Legacy159ConfigureBody =
                                serde_json::from_slice(body).unwrap();
                            if parsed.range.is_some() || parsed.widen_range.is_some() {
                                saw_legacy_range_srv.store(true, Ordering::SeqCst);
                            }
                            make_choose_status(&parsed.folder_id)
                        } else if path.ends_with("/status") {
                            let val: serde_json::Value = serde_json::from_slice(body).unwrap();
                            let fid = val["folder_id"].as_str().unwrap();
                            serde_json::json!({ "ok": true, "status": make_choose_status(fid) })
                        } else if path.contains("/wanted") {
                            let fid = path
                                .split("folder_id=")
                                .nth(1)
                                .and_then(|s| s.split('&').next())
                                .unwrap_or("unknown");
                            serde_json::json!({
                                "collection": { "kind": "folder", "device_cid": cid_srv, "folder_id": fid },
                                "selection_revision": "srev-159",
                                "backpressured": false,
                                "paused": false,
                                "range": null,
                                "remaining": 0,
                                "wanted": []
                            })
                        } else {
                            serde_json::json!({ "ok": true })
                        };
                        let resp_bytes = serde_json::to_vec(&resp_json).unwrap();
                        let http = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            resp_bytes.len()
                        );
                        let _ = stream.write_all(http.as_bytes());
                        let _ = stream.write_all(&resp_bytes);
                    }
                    Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(std::time::Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
        });

        struct Http159Transport {
            addr: std::net::SocketAddr,
            uploads: Arc<Mutex<usize>>,
        }
        impl Journal for Http159Transport {
            type Upload = SegmentDelivery;
            type Reply = Option<DeliveryOutcome>;
            fn capability(&self) -> BoxFuture<'_, Capability> {
                Box::pin(async { Capability::Supported })
            }
            fn pairing_unchanged(&self) -> BoxFuture<'_, bool> {
                Box::pin(async { true })
            }
            fn deliver<'a>(&'a self, _: &'a SegmentDelivery) -> BoxFuture<'a, Self::Reply> {
                Box::pin(async { Some(DeliveryOutcome::Delivered) })
            }
        }
        impl FolderTransport for Http159Transport {
            fn is_paired(&self) -> bool {
                true
            }
            fn is_offline(&self) -> bool {
                false
            }
            fn fetch_facets(&self) -> BoxFuture<'_, (FacetsAvailability, Vec<FacetOption>)> {
                Box::pin(async { (FacetsAvailability::Ready, Vec::new()) })
            }
            fn fetch_supported(&self) -> BoxFuture<'_, Option<SupportedList>> {
                Box::pin(async { None })
            }
            fn fetch_estimate(
                &self,
                _: String,
                _: Vec<EstimateItem>,
            ) -> BoxFuture<'_, Option<BackfillEstimate>> {
                Box::pin(async { None })
            }
            fn folder_photos_capability(&self) -> BoxFuture<'_, Capability> {
                Box::pin(async { Capability::Supported })
            }
            fn photo_scan_start(
                &self,
                req: FolderPhotoScanStartRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanStartResponse>> {
                let addr = self.addr;
                Box::pin(async move {
                    let body = serde_json::to_vec(&req).unwrap();
                    let v = tokio::task::spawn_blocking(move || {
                        http_json(
                            addr,
                            "POST",
                            "/app/devices/ingest/folder/photos/scan/start",
                            Some(&body),
                        )
                    })
                    .await
                    .unwrap();
                    PhotoRouteOutcome::Ok(serde_json::from_value(v).unwrap())
                })
            }
            fn photo_scan_batch(
                &self,
                req: FolderPhotoScanBatchRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanBatchResponse>> {
                let addr = self.addr;
                Box::pin(async move {
                    let body = serde_json::to_vec(&req).unwrap();
                    let v = tokio::task::spawn_blocking(move || {
                        http_json(
                            addr,
                            "POST",
                            "/app/devices/ingest/folder/photos/scan/batch",
                            Some(&body),
                        )
                    })
                    .await
                    .unwrap();
                    PhotoRouteOutcome::Ok(serde_json::from_value(v).unwrap())
                })
            }
            fn photo_scan_finish(
                &self,
                req: FolderPhotoScanFinishRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanFinishResponse>> {
                let addr = self.addr;
                Box::pin(async move {
                    let body = serde_json::to_vec(&req).unwrap();
                    let v = tokio::task::spawn_blocking(move || {
                        http_json(
                            addr,
                            "POST",
                            "/app/devices/ingest/folder/photos/scan/finish",
                            Some(&body),
                        )
                    })
                    .await
                    .unwrap();
                    PhotoRouteOutcome::Ok(serde_json::from_value(v).unwrap())
                })
            }
            fn photo_scan_changes(
                &self,
                req: FolderPhotoScanChangesRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanChangesResponse>> {
                let addr = self.addr;
                Box::pin(async move {
                    let body = serde_json::to_vec(&req).unwrap();
                    let v = tokio::task::spawn_blocking(move || {
                        http_json(
                            addr,
                            "POST",
                            "/app/devices/ingest/folder/photos/scan/changes",
                            Some(&body),
                        )
                    })
                    .await
                    .unwrap();
                    PhotoRouteOutcome::Ok(serde_json::from_value(v).unwrap())
                })
            }
            fn photo_status(
                &self,
                req: FolderPhotoStatusRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoStatusResponse>> {
                let addr = self.addr;
                Box::pin(async move {
                    let body = serde_json::to_vec(&req).unwrap();
                    let v = tokio::task::spawn_blocking(move || {
                        http_json(
                            addr,
                            "POST",
                            "/app/devices/ingest/folder/photos/status",
                            Some(&body),
                        )
                    })
                    .await
                    .unwrap();
                    PhotoRouteOutcome::Ok(serde_json::from_value(v).unwrap())
                })
            }
            fn photo_configure(
                &self,
                req: FolderPhotoConfigureRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<PhotoCollectionStatus>> {
                let addr = self.addr;
                Box::pin(async move {
                    let body = serde_json::to_vec(&req).unwrap();
                    let v = tokio::task::spawn_blocking(move || {
                        http_json(
                            addr,
                            "POST",
                            "/app/devices/ingest/folder/photos/configure",
                            Some(&body),
                        )
                    })
                    .await
                    .unwrap();
                    PhotoRouteOutcome::Ok(serde_json::from_value(v).unwrap())
                })
            }
            fn photo_wanted(
                &self,
                folder_id: String,
                limit: usize,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoWantedResponse>> {
                let addr = self.addr;
                Box::pin(async move {
                    let path = format!(
                        "/app/devices/ingest/folder/photos/wanted?folder_id={folder_id}&limit={limit}"
                    );
                    let v =
                        tokio::task::spawn_blocking(move || http_json(addr, "GET", &path, None))
                            .await
                            .unwrap();
                    PhotoRouteOutcome::Ok(serde_json::from_value(v).unwrap())
                })
            }
            fn photo_non_copy(
                &self,
                req: WantedNonCopyReport,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoNonCopyResponse>> {
                let addr = self.addr;
                Box::pin(async move {
                    let body = serde_json::to_vec(&req).unwrap();
                    let v = tokio::task::spawn_blocking(move || {
                        http_json(
                            addr,
                            "POST",
                            "/app/devices/ingest/folder/photos/non-copy",
                            Some(&body),
                        )
                    })
                    .await
                    .unwrap();
                    PhotoRouteOutcome::Ok(serde_json::from_value(v).unwrap())
                })
            }
            fn upload_collection_photo(
                &self,
                _: String,
                _: Vec<u8>,
                _: MetaPhotoUpload,
                _: Option<String>,
            ) -> BoxFuture<'_, PhotoUploadOutcome> {
                *self.uploads.lock().unwrap() += 1;
                Box::pin(async {
                    PhotoUploadOutcome::Hold {
                        status_code: Some(500),
                        reason_code: None,
                    }
                })
            }
        }

        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Trips159");
        let state = dir.path().join("app");
        let base_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            + 600_000;
        let platform = FakePlatform::new(base_ms, 0, dir.path().to_owned());
        write_settled(
            &root.join("old_180d.jpg"),
            &minimal_jpeg_with_exif_date("2025:01:10 10:00:00"),
        );

        let uploads = Arc::new(Mutex::new(0usize));
        let transport = Arc::new(Http159Transport {
            addr,
            uploads: Arc::clone(&uploads),
        });
        let (handle, fut) = start(
            state,
            platform,
            transport,
            Arc::new(|| false),
            Arc::new(OverlapContext::default),
            None,
        );
        let worker = tokio::spawn(fut);
        for _ in 0..40 {
            if handle.document().journal_lists_folder_photos == Some(true) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        let doc = handle
            .action(FolderActionRequest::BeginSetup {
                path: root.display().to_string(),
                overlap: None,
            })
            .await;
        let id = doc.folders[0].id.clone();
        let _ = handle
            .action(FolderActionRequest::Confirm {
                id: id.clone(),
                span: Span::All,
            })
            .await;

        for _ in 0..80 {
            if !raw_configures.lock().unwrap().is_empty() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        // Trigger an extra pass via Retry: MUST NOT retry configure or fall back to range!
        let _ = handle
            .action(FolderActionRequest::Retry { id: id.clone() })
            .await;
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;

        let sent_cfgs = raw_configures.lock().unwrap().clone();
        assert_eq!(
            sent_cfgs.len(),
            1,
            "15.9.0 ignored initial_range must fail closed after 1 attempt with zero fallback: {sent_cfgs:?}"
        );
        assert_eq!(sent_cfgs[0]["initial_range"], "none");
        assert!(sent_cfgs[0].get("range").is_none());
        assert!(sent_cfgs[0].get("widen_range").is_none());
        assert!(sent_cfgs[0].get("paused").is_none());
        assert!(sent_cfgs[0].get("keep_originals").is_none());
        assert!(sent_cfgs[0].get("interpretation").is_none());
        assert!(!saw_legacy_range.load(Ordering::SeqCst));
        assert_eq!(*uploads.lock().unwrap(), 0);

        let final_doc = handle.document();
        assert!(!final_doc.folders[0].photo_history_opted_in);
        assert_eq!(
            final_doc.folders[0]
                .photo_status
                .as_ref()
                .map(|s| s.substate.as_str()),
            Some("choose")
        );

        drop(handle);
        let _ = tokio::time::timeout(std::time::Duration::from_secs(2), worker).await;
        stop_srv.store(true, Ordering::Release);
        let _ = server_thread.join();
    }

    #[tokio::test(start_paused = true)]
    async fn production_worker_live_h_confirmation_and_routine_rescan_tombstone_guard() {
        use solstone_folder_sync::photo_contract::{
            CollectionRangeEstimate, CollectionWantedItem, FolderPhotoConfigureRequest,
            FolderPhotoNonCopyResponse, FolderPhotoScanBatchRequest, FolderPhotoScanBatchResponse,
            FolderPhotoScanChangesRequest, FolderPhotoScanChangesResponse,
            FolderPhotoScanFinishRequest, FolderPhotoScanFinishResponse,
            FolderPhotoScanStartRequest, FolderPhotoScanStartResponse, FolderPhotoStatusRequest,
            FolderPhotoStatusResponse, FolderPhotoUpgradeState, FolderPhotoWantedResponse,
            MetaPhotoUpload, PhotoCollectionCounts, PhotoCollectionRef, PhotoCollectionState,
            PhotoCollectionStatus, PhotoDeliveryMode, RangeSpec, WantedNonCopyReport,
        };
        use std::collections::BTreeMap;

        struct LiveRaceTransport {
            scan_starts: Mutex<Vec<FolderPhotoScanStartRequest>>,
            scan_finishes: Mutex<Vec<FolderPhotoScanFinishRequest>>,
            uploads: Mutex<usize>,
            live_status_override: Mutex<Option<PhotoCollectionStatus>>,
            live_wanted_rev_range: Mutex<Option<(String, Option<RangeSpec>)>>,
            turned_off_tombstone: std::sync::atomic::AtomicBool,
            fail_next_wanted_restart: std::sync::atomic::AtomicBool,
            saw_rejected_turned_off: std::sync::atomic::AtomicBool,
            candidate_ids: Mutex<Vec<String>>,
        }

        impl LiveRaceTransport {
            fn base_status(folder_id: &str) -> PhotoCollectionStatus {
                PhotoCollectionStatus {
                    contract_version: 1,
                    collection: PhotoCollectionRef::Folder {
                        device_cid: "sha256:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc".to_owned(),
                        folder_id: folder_id.to_owned(),
                    },
                    display_name: "RacePhotos".to_owned(),
                    state: PhotoCollectionState::On,
                    substate: "steady".to_owned(),
                    interpretation: Some(FolderInterpretation::Mixed),
                    keep_originals: false,
                    selection_revision: Some("srev-1".to_owned()),
                    attention: None,
                    device_attention: Vec::new(),
                    counts: PhotoCollectionCounts::default(),
                    history_estimates: BTreeMap::from([(
                        "none".to_owned(),
                        CollectionRangeEstimate {
                            covered: true,
                            ..Default::default()
                        },
                    )]),
                    upgrade_state: FolderPhotoUpgradeState::SharedPhotoPathActive,
                    recognized_export: None,
                }
            }
        }

        impl Journal for LiveRaceTransport {
            type Upload = SegmentDelivery;
            type Reply = Option<DeliveryOutcome>;
            fn capability(&self) -> BoxFuture<'_, Capability> {
                Box::pin(async { Capability::Supported })
            }
            fn pairing_unchanged(&self) -> BoxFuture<'_, bool> {
                Box::pin(async { true })
            }
            fn deliver<'a>(&'a self, _: &'a SegmentDelivery) -> BoxFuture<'a, Self::Reply> {
                Box::pin(async { Some(DeliveryOutcome::Delivered) })
            }
        }

        impl FolderTransport for LiveRaceTransport {
            fn is_paired(&self) -> bool {
                true
            }
            fn is_offline(&self) -> bool {
                false
            }
            fn fetch_facets(&self) -> BoxFuture<'_, (FacetsAvailability, Vec<FacetOption>)> {
                Box::pin(async { (FacetsAvailability::Ready, Vec::new()) })
            }
            fn fetch_supported(&self) -> BoxFuture<'_, Option<SupportedList>> {
                Box::pin(async { None })
            }
            fn fetch_estimate(
                &self,
                _: String,
                _: Vec<EstimateItem>,
            ) -> BoxFuture<'_, Option<BackfillEstimate>> {
                Box::pin(async { None })
            }
            fn folder_photos_capability(&self) -> BoxFuture<'_, Capability> {
                Box::pin(async { Capability::Supported })
            }
            fn photo_scan_start(
                &self,
                req: FolderPhotoScanStartRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanStartResponse>> {
                let activate = req.activate;
                let fid = req.folder_id.clone();
                self.scan_starts.lock().unwrap().push(req);
                if !activate && self.turned_off_tombstone.load(Ordering::Acquire) {
                    self.saw_rejected_turned_off.store(true, Ordering::Release);
                    return Box::pin(async {
                        PhotoRouteOutcome::Rejected {
                            status: 400,
                            reason_code: Some("photo_collection_turned_off".to_owned()),
                        }
                    });
                }
                if activate {
                    self.turned_off_tombstone.store(false, Ordering::Release);
                }
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoScanStartResponse {
                        ok: true,
                        collection: PhotoCollectionRef::Folder {
                            device_cid: "sha256:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc".to_owned(),
                            folder_id: fid,
                        },
                    })
                })
            }
            fn photo_scan_batch(
                &self,
                req: FolderPhotoScanBatchRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanBatchResponse>> {
                let mut ids = self.candidate_ids.lock().unwrap();
                for c in &req.candidates {
                    if !ids.contains(&c.candidate_id) {
                        ids.push(c.candidate_id.clone());
                    }
                }
                let accepted = req.candidates.len() as u64;
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoScanBatchResponse { ok: true, accepted })
                })
            }
            fn photo_scan_finish(
                &self,
                req: FolderPhotoScanFinishRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanFinishResponse>> {
                let fid = req.folder_id.clone();
                self.scan_finishes.lock().unwrap().push(req);
                let status = self
                    .live_status_override
                    .lock()
                    .unwrap()
                    .clone()
                    .unwrap_or_else(|| Self::base_status(&fid));
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoScanFinishResponse {
                        ok: true,
                        selection_revision: "srev-1".to_owned(),
                        status,
                    })
                })
            }
            fn photo_scan_changes(
                &self,
                req: FolderPhotoScanChangesRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanChangesResponse>> {
                let status = Self::base_status(&req.folder_id);
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoScanChangesResponse {
                        ok: true,
                        selection_revision: "srev-1".to_owned(),
                        status,
                    })
                })
            }
            fn photo_status(
                &self,
                req: FolderPhotoStatusRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoStatusResponse>> {
                if self.turned_off_tombstone.load(Ordering::Acquire) {
                    return Box::pin(async {
                        PhotoRouteOutcome::Rejected {
                            status: 400,
                            reason_code: Some("photo_collection_turned_off".to_owned()),
                        }
                    });
                }
                let status = self
                    .live_status_override
                    .lock()
                    .unwrap()
                    .clone()
                    .unwrap_or_else(|| Self::base_status(&req.folder_id));
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoStatusResponse { ok: true, status })
                })
            }
            fn photo_configure(
                &self,
                req: FolderPhotoConfigureRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<PhotoCollectionStatus>> {
                if req.turn_off {
                    self.turned_off_tombstone.store(true, Ordering::Release);
                }
                let status = self
                    .live_status_override
                    .lock()
                    .unwrap()
                    .clone()
                    .unwrap_or_else(|| Self::base_status(&req.folder_id));
                Box::pin(async move { PhotoRouteOutcome::Ok(status) })
            }
            fn photo_wanted(
                &self,
                folder_id: String,
                _: usize,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoWantedResponse>> {
                if self.fail_next_wanted_restart.swap(false, Ordering::AcqRel) {
                    return Box::pin(async { PhotoRouteOutcome::ScanRestart });
                }
                let (sel_rev, rng) = self
                    .live_wanted_rev_range
                    .lock()
                    .unwrap()
                    .clone()
                    .map_or((Some("srev-1".to_owned()), None), |(r, rg)| (Some(r), rg));
                let wanted: Vec<CollectionWantedItem> =
                    if self.turned_off_tombstone.load(Ordering::Acquire) {
                        self.candidate_ids
                            .lock()
                            .unwrap()
                            .iter()
                            .map(|cid| CollectionWantedItem {
                                candidate_id: cid.clone(),
                                submitter_local_id: Some(cid.clone()),
                                cloud_id: None,
                                relative_path: None,
                                wanted_revision: "wrev-no-upload".to_owned(),
                                selection_revision: "srev-1".to_owned(),
                                delivery_mode: PhotoDeliveryMode::Preview512,
                                max_edge: Some(512),
                                max_bytes: 2 * 1024 * 1024,
                                captured_at: Some("2025-06-15T10:20:30Z".to_owned()),
                                reason_kind: "keep".to_owned(),
                                can_report_gone: true,
                                lease_expires_at: None,
                            })
                            .collect()
                    } else {
                        Vec::new()
                    };
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoWantedResponse {
                        collection: PhotoCollectionRef::Folder {
                            device_cid: "sha256:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc".to_owned(),
                            folder_id,
                        },
                        selection_revision: sel_rev,
                        backpressured: false,
                        paused: false,
                        range: rng,
                        remaining: 0,
                        wanted,
                    })
                })
            }
            fn photo_non_copy(
                &self,
                req: WantedNonCopyReport,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoNonCopyResponse>> {
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoNonCopyResponse {
                        ok: true,
                        status: "ok".to_owned(),
                        candidate_id: req.candidate_id,
                        wanted_revision: req.wanted_revision,
                    })
                })
            }
            fn upload_collection_photo(
                &self,
                _: String,
                _: Vec<u8>,
                _: MetaPhotoUpload,
                _: Option<String>,
            ) -> BoxFuture<'_, PhotoUploadOutcome> {
                *self.uploads.lock().unwrap() += 1;
                Box::pin(async {
                    PhotoUploadOutcome::Hold {
                        status_code: Some(500),
                        reason_code: None,
                    }
                })
            }
        }

        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("RacePhotos");
        let state = dir.path().join("app");
        let base_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            + 600_000;
        let platform = FakePlatform::new(base_ms, 0, dir.path().to_owned());
        write_settled(
            &root.join("shot.jpg"),
            &minimal_jpeg_with_exif_date("2025:06:15 10:20:30"),
        );

        let transport = Arc::new(LiveRaceTransport {
            scan_starts: Mutex::new(Vec::new()),
            scan_finishes: Mutex::new(Vec::new()),
            uploads: Mutex::new(0),
            live_status_override: Mutex::new(None),
            live_wanted_rev_range: Mutex::new(None),
            turned_off_tombstone: std::sync::atomic::AtomicBool::new(false),
            fail_next_wanted_restart: std::sync::atomic::AtomicBool::new(false),
            saw_rejected_turned_off: std::sync::atomic::AtomicBool::new(false),
            candidate_ids: Mutex::new(Vec::new()),
        });

        let (handle, fut) = start(
            state,
            platform,
            transport.clone(),
            Arc::new(|| false),
            Arc::new(OverlapContext::default),
            None,
        );
        let worker = tokio::spawn(fut);
        for _ in 0..40 {
            if handle.document().journal_lists_folder_photos == Some(true) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        let doc = handle
            .action(FolderActionRequest::BeginSetup {
                path: root.display().to_string(),
                overlap: None,
            })
            .await;
        let id = doc.folders[0].id.clone();
        let _ = handle
            .action(FolderActionRequest::Confirm {
                id: id.clone(),
                span: Span::All,
            })
            .await;

        // Wait for initial scan_finish (brand-new collection sends activate: false!).
        for _ in 0..60 {
            if !transport.scan_finishes.lock().unwrap().is_empty() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert_eq!(transport.scan_starts.lock().unwrap().len(), 1);
        assert!(
            !transport.scan_starts.lock().unwrap()[0].activate,
            "brand-new collection setup must send activate: false"
        );
        assert!(!handle.document().folders[0].photo_history_opted_in);

        // 1. Live H confirmation (30d + PersonalPhotoCollection + keep_originals=true) refreshes
        //    FolderSummary without restarting the worker!
        let mut h_status = LiveRaceTransport::base_status(&id);
        h_status.interpretation = Some(FolderInterpretation::PersonalPhotoCollection);
        h_status.keep_originals = true;
        h_status.selection_revision = Some("srev-h-30d".to_owned());
        h_status.history_estimates = BTreeMap::from([
            (
                "none".to_owned(),
                CollectionRangeEstimate {
                    covered: false,
                    ..Default::default()
                },
            ),
            (
                "30d".to_owned(),
                CollectionRangeEstimate {
                    covered: true,
                    ..Default::default()
                },
            ),
        ]);
        *transport.live_status_override.lock().unwrap() = Some(h_status);
        *transport.live_wanted_rev_range.lock().unwrap() =
            Some(("srev-h-30d".to_owned(), Some(RangeSpec::days_30())));
        let _ = handle
            .action(FolderActionRequest::Retry { id: id.clone() })
            .await;
        for _ in 0..60 {
            let d = handle.document();
            let f = &d.folders[0];
            if f.photo_history_opted_in
                && f.keep_originals
                && f.photo_interpretation == FolderInterpretation::PersonalPhotoCollection
            {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        let refreshed = handle.document();
        assert!(
            refreshed.folders[0].photo_history_opted_in,
            "live H confirmation must refresh photo_history_opted_in without restart"
        );
        assert!(refreshed.folders[0].keep_originals);
        assert_eq!(
            refreshed.folders[0].photo_interpretation,
            FolderInterpretation::PersonalPhotoCollection
        );

        // 2. H writes turned_off tombstone racing a routine full rescan (409 ScanRestart):
        //    worker MUST send activate: false, leave tombstone intact, and upload 0 pixels!
        transport
            .turned_off_tombstone
            .store(true, Ordering::Release);
        transport
            .fail_next_wanted_restart
            .store(true, Ordering::Release);
        for _ in 0..80 {
            if transport.saw_rejected_turned_off.load(Ordering::Acquire) {
                break;
            }
            let _ = handle
                .action(FolderActionRequest::Retry { id: id.clone() })
                .await;
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert!(
            transport.saw_rejected_turned_off.load(Ordering::Acquire),
            "routine rescan must send activate: false and hit turned_off tombstone"
        );
        assert!(
            transport.turned_off_tombstone.load(Ordering::Acquire),
            "routine rescan must NEVER clear H's turned_off tombstone"
        );
        assert!(
            !transport
                .scan_starts
                .lock()
                .unwrap()
                .last()
                .unwrap()
                .activate,
            "routine rescan scan/start must send activate: false"
        );
        assert_eq!(*transport.uploads.lock().unwrap(), 0);

        // 3. Explicit device re-enable (TurnOff -> TurnOn -> Confirm) sends activate: true,
        //    clears tombstone, and finishes full scan cleanly!
        let _ = handle
            .action(FolderActionRequest::TurnOff { id: id.clone() })
            .await;
        let _ = handle
            .action(FolderActionRequest::TurnOn { id: id.clone() })
            .await;
        let _ = handle
            .action(FolderActionRequest::Confirm {
                id: id.clone(),
                span: Span::All,
            })
            .await;
        for _ in 0..80 {
            if !transport.turned_off_tombstone.load(Ordering::Acquire)
                && transport.scan_finishes.lock().unwrap().len() >= 2
            {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert!(
            !transport.turned_off_tombstone.load(Ordering::Acquire),
            "explicit device TurnOff -> TurnOn -> Confirm must send activate: true and clear tombstone"
        );
        assert!(
            transport
                .scan_starts
                .lock()
                .unwrap()
                .last()
                .unwrap()
                .activate
        );
        assert!(transport.scan_finishes.lock().unwrap().len() >= 2);

        drop(handle);
        let _ = tokio::time::timeout(std::time::Duration::from_secs(2), worker).await;
    }

    #[tokio::test(start_paused = true)]
    async fn production_worker_spent_activate_lost_reply_legacy_repoint_wanted_pause_and_setup_edit_race()
     {
        use solstone_folder_sync::photo_contract::{
            CollectionRangeEstimate, CollectionWantedItem, FolderPhotoConfigureRequest,
            FolderPhotoNonCopyResponse, FolderPhotoScanBatchRequest, FolderPhotoScanBatchResponse,
            FolderPhotoScanChangesRequest, FolderPhotoScanChangesResponse,
            FolderPhotoScanFinishRequest, FolderPhotoScanFinishResponse,
            FolderPhotoScanStartRequest, FolderPhotoScanStartResponse, FolderPhotoStatusRequest,
            FolderPhotoStatusResponse, FolderPhotoUpgradeState, FolderPhotoWantedResponse,
            MetaPhotoUpload, PhotoCollectionCounts, PhotoCollectionRef, PhotoCollectionState,
            PhotoCollectionStatus, PhotoDeliveryMode, PixelReceiptAck, PixelReceiptClientClass,
            RenditionIdentity, RenditionKind, WantedNonCopyReport,
        };
        use std::collections::BTreeMap;

        #[derive(Default)]
        struct EdgeCaseTransport {
            scan_starts: Mutex<Vec<FolderPhotoScanStartRequest>>,
            statuses: Mutex<Vec<FolderPhotoStatusRequest>>,
            configures: Mutex<Vec<FolderPhotoConfigureRequest>>,
            uploads: Mutex<Vec<MetaPhotoUpload>>,
            candidate_ids: Mutex<Vec<String>>,
            turned_off_tombstone: std::sync::atomic::AtomicBool,
            drop_next_scan_start_reply_and_turn_off: std::sync::atomic::AtomicBool,
            drop_next_scan_start_reply_after_apply: std::sync::atomic::AtomicBool,
            drop_next_scan_start_before_arrival: std::sync::atomic::AtomicBool,
            report_never_set_up_when_uncreated: std::sync::atomic::AtomicBool,
            collection_created: std::sync::atomic::AtomicBool,
            scan_start_dropped_count: std::sync::atomic::AtomicUsize,
            rejected_turned_off_count: std::sync::atomic::AtomicUsize,
            journal_paused: std::sync::atomic::AtomicBool,
            hold_next_upload: std::sync::atomic::AtomicBool,
            held_uploads: std::sync::atomic::AtomicUsize,
            wanted_polls: std::sync::atomic::AtomicUsize,
            enqueue_wanted_once: Mutex<Option<CollectionWantedItem>>,
            h_edit_after_scan_start: Mutex<Option<(FolderInterpretation, bool)>>,
            h_facet_after_scan_start: Mutex<Option<String>>,
            live_facet: Mutex<Option<String>>,
            fail_next_scan_finish: std::sync::atomic::AtomicBool,
            scan_finish_interrupted: std::sync::atomic::AtomicUsize,
            legacy_15_9_unconditional_scan_originals: std::sync::atomic::AtomicBool,
            live_status_override: Mutex<Option<PhotoCollectionStatus>>,
        }

        impl EdgeCaseTransport {
            fn base_status(folder_id: &str) -> PhotoCollectionStatus {
                PhotoCollectionStatus {
                    contract_version: 1,
                    collection: PhotoCollectionRef::Folder {
                        device_cid: "sha256:dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd".to_owned(),
                        folder_id: folder_id.to_owned(),
                    },
                    display_name: "EdgePhotos".to_owned(),
                    state: PhotoCollectionState::On,
                    substate: "steady".to_owned(),
                    interpretation: Some(FolderInterpretation::Mixed),
                    keep_originals: false,
                    selection_revision: Some("srev-1".to_owned()),
                    attention: None,
                    device_attention: Vec::new(),
                    counts: PhotoCollectionCounts::default(),
                    history_estimates: BTreeMap::from([(
                        "none".to_owned(),
                        CollectionRangeEstimate {
                            covered: false,
                            ..Default::default()
                        },
                    )]),
                    upgrade_state: FolderPhotoUpgradeState::PendingChoice,
                    recognized_export: None,
                }
            }
        }

        impl Journal for EdgeCaseTransport {
            type Upload = SegmentDelivery;
            type Reply = Option<DeliveryOutcome>;
            fn capability(&self) -> BoxFuture<'_, Capability> {
                Box::pin(async { Capability::Supported })
            }
            fn pairing_unchanged(&self) -> BoxFuture<'_, bool> {
                Box::pin(async { true })
            }
            fn deliver<'a>(&'a self, _: &'a SegmentDelivery) -> BoxFuture<'a, Self::Reply> {
                Box::pin(async { Some(DeliveryOutcome::Delivered) })
            }
        }

        impl FolderTransport for EdgeCaseTransport {
            fn is_paired(&self) -> bool {
                true
            }
            fn is_offline(&self) -> bool {
                false
            }
            fn fetch_facets(&self) -> BoxFuture<'_, (FacetsAvailability, Vec<FacetOption>)> {
                Box::pin(async { (FacetsAvailability::Ready, Vec::new()) })
            }
            fn fetch_supported(&self) -> BoxFuture<'_, Option<SupportedList>> {
                Box::pin(async { None })
            }
            fn fetch_estimate(
                &self,
                _: String,
                _: Vec<EstimateItem>,
            ) -> BoxFuture<'_, Option<BackfillEstimate>> {
                Box::pin(async { None })
            }
            fn folder_photos_capability(&self) -> BoxFuture<'_, Capability> {
                Box::pin(async { Capability::Supported })
            }
            fn photo_scan_start(
                &self,
                req: FolderPhotoScanStartRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanStartResponse>> {
                if self
                    .drop_next_scan_start_before_arrival
                    .swap(false, Ordering::AcqRel)
                {
                    self.scan_start_dropped_count.fetch_add(1, Ordering::AcqRel);
                    return Box::pin(async { PhotoRouteOutcome::Transient });
                }
                let activate = req.activate;
                let fid = req.folder_id.clone();
                let req_interp = req.interpretation;
                let req_ko = req.keep_originals;
                let req_facet = req.facet.clone();
                self.scan_starts.lock().unwrap().push(req);
                if !activate && self.turned_off_tombstone.load(Ordering::Acquire) {
                    self.rejected_turned_off_count
                        .fetch_add(1, Ordering::AcqRel);
                    return Box::pin(async {
                        PhotoRouteOutcome::Rejected {
                            status: 400,
                            reason_code: Some("photo_collection_turned_off".to_owned()),
                        }
                    });
                }
                if activate {
                    self.turned_off_tombstone.store(false, Ordering::Release);
                }
                if self
                    .drop_next_scan_start_reply_and_turn_off
                    .swap(false, Ordering::AcqRel)
                {
                    self.turned_off_tombstone.store(true, Ordering::Release);
                    return Box::pin(async { PhotoRouteOutcome::Transient });
                }
                let is_fresh = !self.collection_created.swap(true, Ordering::AcqRel);
                if is_fresh
                    || self
                        .legacy_15_9_unconditional_scan_originals
                        .load(Ordering::Acquire)
                {
                    let mut guard = self.live_status_override.lock().unwrap();
                    let st = guard.get_or_insert_with(|| Self::base_status(&fid));
                    if is_fresh && let Some(interp) = req_interp {
                        st.interpretation = Some(interp);
                    }
                    if let Some(ko) = req_ko {
                        st.keep_originals = ko;
                    }
                    if let Some(f) = req_facet {
                        *self.live_facet.lock().unwrap() = Some(f);
                    }
                }
                if let Some((interp, ko)) = self.h_edit_after_scan_start.lock().unwrap().take() {
                    let mut st = Self::base_status(&fid);
                    st.interpretation = Some(interp);
                    st.keep_originals = ko;
                    *self.live_status_override.lock().unwrap() = Some(st);
                }
                if let Some(hf) = self.h_facet_after_scan_start.lock().unwrap().take() {
                    *self.live_facet.lock().unwrap() = Some(hf);
                }
                if self
                    .drop_next_scan_start_reply_after_apply
                    .swap(false, Ordering::AcqRel)
                {
                    self.scan_start_dropped_count.fetch_add(1, Ordering::AcqRel);
                    return Box::pin(async { PhotoRouteOutcome::Transient });
                }
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoScanStartResponse {
                        ok: true,
                        collection: PhotoCollectionRef::Folder {
                            device_cid: "sha256:dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd".to_owned(),
                            folder_id: fid,
                        },
                    })
                })
            }
            fn photo_scan_batch(
                &self,
                req: FolderPhotoScanBatchRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanBatchResponse>> {
                let mut ids = self.candidate_ids.lock().unwrap();
                for c in &req.candidates {
                    if !ids.contains(&c.candidate_id) {
                        ids.push(c.candidate_id.clone());
                    }
                }
                let accepted = req.candidates.len() as u64;
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoScanBatchResponse { ok: true, accepted })
                })
            }
            fn photo_scan_finish(
                &self,
                req: FolderPhotoScanFinishRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanFinishResponse>> {
                if self.fail_next_scan_finish.swap(false, Ordering::AcqRel) {
                    self.scan_finish_interrupted.fetch_add(1, Ordering::AcqRel);
                    return Box::pin(async { PhotoRouteOutcome::Transient });
                }
                let st = self
                    .live_status_override
                    .lock()
                    .unwrap()
                    .clone()
                    .unwrap_or_else(|| Self::base_status(&req.folder_id));
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoScanFinishResponse {
                        ok: true,
                        selection_revision: "srev-1".to_owned(),
                        status: st,
                    })
                })
            }
            fn photo_scan_changes(
                &self,
                req: FolderPhotoScanChangesRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanChangesResponse>> {
                let st = self
                    .live_status_override
                    .lock()
                    .unwrap()
                    .clone()
                    .unwrap_or_else(|| Self::base_status(&req.folder_id));
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoScanChangesResponse {
                        ok: true,
                        selection_revision: "srev-1".to_owned(),
                        status: st,
                    })
                })
            }
            fn photo_status(
                &self,
                req: FolderPhotoStatusRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoStatusResponse>> {
                if self.turned_off_tombstone.load(Ordering::Acquire) {
                    return Box::pin(async {
                        PhotoRouteOutcome::Rejected {
                            status: 400,
                            reason_code: Some("photo_collection_turned_off".to_owned()),
                        }
                    });
                }
                let fid = req.folder_id.clone();
                self.statuses.lock().unwrap().push(req);
                let mut st = if self
                    .report_never_set_up_when_uncreated
                    .load(Ordering::Acquire)
                    && !self.collection_created.load(Ordering::Acquire)
                {
                    let mut never = Self::base_status(&fid);
                    never.state = PhotoCollectionState::ReadyToSetUp;
                    never.substate = "never_set_up".to_owned();
                    never.interpretation = None;
                    never.keep_originals = false;
                    never.selection_revision = None;
                    never
                } else {
                    self.live_status_override
                        .lock()
                        .unwrap()
                        .clone()
                        .unwrap_or_else(|| Self::base_status(&fid))
                };
                if self.journal_paused.load(Ordering::Acquire) {
                    st.state = PhotoCollectionState::Paused;
                }
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoStatusResponse {
                        ok: true,
                        status: st,
                    })
                })
            }
            fn photo_configure(
                &self,
                req: FolderPhotoConfigureRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<PhotoCollectionStatus>> {
                let mut st = self
                    .live_status_override
                    .lock()
                    .unwrap()
                    .clone()
                    .unwrap_or_else(|| Self::base_status(&req.folder_id));
                if req.turn_off {
                    self.turned_off_tombstone.store(true, Ordering::Release);
                }
                if let Some(interp) = req.interpretation {
                    st.interpretation = Some(interp);
                }
                if let Some(ko) = req.keep_originals {
                    st.keep_originals = ko;
                }
                if req.initial_range.is_some() {
                    st.state = PhotoCollectionState::On;
                    st.substate = "steady".to_owned();
                    st.upgrade_state = FolderPhotoUpgradeState::SharedPhotoPathActive;
                    st.history_estimates.insert(
                        "none".to_owned(),
                        CollectionRangeEstimate {
                            covered: true,
                            ..Default::default()
                        },
                    );
                }
                *self.live_status_override.lock().unwrap() = Some(st.clone());
                self.configures.lock().unwrap().push(req);
                Box::pin(async move { PhotoRouteOutcome::Ok(st) })
            }
            fn photo_wanted(
                &self,
                folder_id: String,
                _: usize,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoWantedResponse>> {
                self.wanted_polls.fetch_add(1, Ordering::AcqRel);
                let paused = self.journal_paused.load(Ordering::Acquire);
                let wanted = if paused {
                    Vec::new()
                } else {
                    self.enqueue_wanted_once
                        .lock()
                        .unwrap()
                        .take()
                        .into_iter()
                        .collect()
                };
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoWantedResponse {
                        collection: PhotoCollectionRef::Folder {
                            device_cid: "sha256:dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd".to_owned(),
                            folder_id,
                        },
                        selection_revision: Some("srev-1".to_owned()),
                        backpressured: false,
                        paused,
                        range: None,
                        remaining: 0,
                        wanted,
                    })
                })
            }
            fn photo_non_copy(
                &self,
                req: WantedNonCopyReport,
            ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoNonCopyResponse>> {
                Box::pin(async move {
                    PhotoRouteOutcome::Ok(FolderPhotoNonCopyResponse {
                        ok: true,
                        status: "ok".to_owned(),
                        candidate_id: req.candidate_id,
                        wanted_revision: req.wanted_revision,
                    })
                })
            }
            fn upload_collection_photo(
                &self,
                _: String,
                _: Vec<u8>,
                meta_photo: MetaPhotoUpload,
                _: Option<String>,
            ) -> BoxFuture<'_, PhotoUploadOutcome> {
                if self.hold_next_upload.swap(false, Ordering::AcqRel) {
                    self.held_uploads.fetch_add(1, Ordering::AcqRel);
                    return Box::pin(async {
                        PhotoUploadOutcome::Hold {
                            status_code: Some(503),
                            reason_code: Some("transient".to_owned()),
                        }
                    });
                }
                self.uploads.lock().unwrap().push(meta_photo.clone());
                Box::pin(async move {
                    PhotoUploadOutcome::Receipt(Box::new(PixelReceiptAck {
                        ack_kind: "pixel_receipt".to_owned(),
                        collection: meta_photo.collection,
                        candidate_id: meta_photo.asset_id,
                        wanted_revision: meta_photo.wanted_revision,
                        rendition: RenditionIdentity {
                            rendition_kind: RenditionKind::Preview,
                            revision: None,
                            edit_id: None,
                            parent_original_sha256: None,
                            transform_reason: None,
                        },
                        receipt_id: Some("rcpt-ok".to_owned()),
                        coordinate: None,
                        digests: None,
                        client_class: PixelReceiptClientClass::Delivered,
                    }))
                })
            }
        }

        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("EdgePhotos");
        let state = dir.path().join("app");
        let base_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            + 600_000;
        let platform = FakePlatform::new(base_ms, 0, dir.path().to_owned());
        write_settled(
            &root.join("shot.jpg"),
            &minimal_jpeg_with_exif_date("2025:06:15 10:20:30"),
        );

        let transport = Arc::new(EdgeCaseTransport {
            h_edit_after_scan_start: Mutex::new(Some((FolderInterpretation::Mixed, false))),
            ..EdgeCaseTransport::default()
        });

        let (handle, fut) = start(
            state.clone(),
            platform.clone(),
            transport.clone(),
            Arc::new(|| false),
            Arc::new(OverlapContext::default),
            None,
        );
        let worker = tokio::spawn(fut);
        for _ in 0..40 {
            if handle.document().journal_lists_folder_photos == Some(true) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        let doc = handle
            .action(FolderActionRequest::BeginSetup {
                path: root.display().to_string(),
                overlap: None,
            })
            .await;
        let id = doc.folders[0].id.clone();

        // Part 1: First setup with local PersonalPhotoCollection + keep_originals=true ->
        // sent in scan/start, cleared on scan/start ACK -> H edits to Mixed + false before configure ->
        // configure sends ONLY initial_range:"none" so H's newer edit wins!
        let _ = handle
            .action(FolderActionRequest::SetPhotoInterpretation {
                id: id.clone(),
                interpretation: FolderInterpretation::PersonalPhotoCollection,
            })
            .await;
        let _ = handle
            .action(FolderActionRequest::SetKeepOriginals {
                id: id.clone(),
                enabled: true,
            })
            .await;
        let _ = handle
            .action(FolderActionRequest::Confirm {
                id: id.clone(),
                span: Span::All,
            })
            .await;
        for _ in 0..60 {
            if !transport.configures.lock().unwrap().is_empty() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        {
            let starts = transport.scan_starts.lock().unwrap();
            assert_eq!(starts.len(), 1);
            assert!(!starts[0].activate);
            assert_eq!(
                starts[0].interpretation,
                Some(FolderInterpretation::PersonalPhotoCollection)
            );
            assert_eq!(starts[0].keep_originals, Some(true));
            let cfgs = transport.configures.lock().unwrap();
            assert_eq!(cfgs.len(), 1);
            assert_eq!(
                cfgs[0].initial_range,
                Some(solstone_folder_sync::photo_contract::RangeSpec::none())
            );
            assert!(cfgs[0].interpretation.is_none());
            assert!(cfgs[0].keep_originals.is_none());
            let live = transport.live_status_override.lock().unwrap();
            assert_eq!(
                live.as_ref().unwrap().interpretation,
                Some(FolderInterpretation::Mixed)
            );
            assert!(!live.as_ref().unwrap().keep_originals);
        }

        // Part 2: Retained lease after transient 503 Hold + /wanted reports paused:true, wanted:[] ->
        // Step 7 MUST NOT read/prep/upload while paused; unpausing resumes retained lease cleanly!
        let cid = transport.candidate_ids.lock().unwrap()[0].clone();
        transport.hold_next_upload.store(true, Ordering::Release);
        *transport.enqueue_wanted_once.lock().unwrap() = Some(CollectionWantedItem {
            candidate_id: cid.clone(),
            submitter_local_id: Some(cid.clone()),
            cloud_id: None,
            relative_path: Some("shot.jpg".to_owned()),
            wanted_revision: "wrev-pause-win".to_owned(),
            selection_revision: "srev-1".to_owned(),
            delivery_mode: PhotoDeliveryMode::Preview512,
            max_edge: Some(512),
            max_bytes: 2 * 1024 * 1024,
            captured_at: Some("2025-06-15T10:20:30Z".to_owned()),
            reason_kind: "keep".to_owned(),
            can_report_gone: true,
            lease_expires_at: None,
        });
        let _ = handle
            .action(FolderActionRequest::Retry { id: id.clone() })
            .await;
        for _ in 0..60 {
            if transport.held_uploads.load(Ordering::Acquire) >= 1 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert_eq!(transport.held_uploads.load(Ordering::Acquire), 1);

        // H pauses -> /wanted returns paused:true, wanted:[]!
        transport.journal_paused.store(true, Ordering::Release);
        let snap_before_pause = handle.photo_counters().unwrap().snapshot();
        for _ in 0..3 {
            let _ = handle
                .action(FolderActionRequest::Retry { id: id.clone() })
                .await;
            tokio::time::sleep(std::time::Duration::from_millis(80)).await;
        }
        let snap_after_pause = handle.photo_counters().unwrap().snapshot();
        assert_eq!(
            snap_after_pause.preview_preparations, snap_before_pause.preview_preparations,
            "Step 7 must NOT prepare retained lease while /wanted reports paused:true"
        );
        assert_eq!(
            snap_after_pause.original_hashes, snap_before_pause.original_hashes,
            "Step 7 must NOT read/hash retained lease while /wanted reports paused:true"
        );
        assert!(
            transport.uploads.lock().unwrap().is_empty(),
            "Step 7 must NOT upload while /wanted reports paused:true"
        );

        // H unpauses -> /wanted returns paused:false, wanted:[] -> retained lease delivers!
        transport.journal_paused.store(false, Ordering::Release);
        let _ = handle
            .action(FolderActionRequest::Retry { id: id.clone() })
            .await;
        for _ in 0..60 {
            if !transport.uploads.lock().unwrap().is_empty() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert_eq!(transport.uploads.lock().unwrap().len(), 1);
        assert_eq!(transport.uploads.lock().unwrap()[0].asset_id, cid);

        // Part 3a: Lost scan/start(activate:true) reply + H turns off before retry ->
        // retry sends activate:false and preserves H tombstone!
        transport
            .turned_off_tombstone
            .store(true, Ordering::Release);
        transport
            .drop_next_scan_start_reply_and_turn_off
            .store(true, Ordering::Release);
        let _ = handle
            .action(FolderActionRequest::TurnOff { id: id.clone() })
            .await;
        let _ = handle
            .action(FolderActionRequest::TurnOn { id: id.clone() })
            .await;
        let _ = handle
            .action(FolderActionRequest::Confirm {
                id: id.clone(),
                span: Span::All,
            })
            .await;
        for _ in 0..80 {
            if transport.rejected_turned_off_count.load(Ordering::Acquire) >= 1 {
                break;
            }
            let _ = handle
                .action(FolderActionRequest::Retry { id: id.clone() })
                .await;
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert!(transport.turned_off_tombstone.load(Ordering::Acquire));
        {
            let starts = transport.scan_starts.lock().unwrap();
            assert!(starts.len() >= 3);
            assert!(starts[1].activate);
            assert!(!starts.last().unwrap().activate);
        }

        // Part 3b: Ordinary Repoint while H tombstone stands sends activate:false and preserves tombstone!
        let moved = dir.path().join("EdgePhotosMoved");
        fs::create_dir_all(&moved).unwrap();
        write_settled(
            &moved.join("shot.jpg"),
            &minimal_jpeg_with_exif_date("2025:06:15 10:20:30"),
        );
        let rej_before = transport.rejected_turned_off_count.load(Ordering::Acquire);
        let _ = handle
            .action(FolderActionRequest::Repoint {
                id: id.clone(),
                path: moved.display().to_string(),
            })
            .await;
        for _ in 0..60 {
            if transport.rejected_turned_off_count.load(Ordering::Acquire) > rej_before {
                break;
            }
            let _ = handle
                .action(FolderActionRequest::Retry { id: id.clone() })
                .await;
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert!(transport.turned_off_tombstone.load(Ordering::Acquire));
        assert!(
            !transport
                .scan_starts
                .lock()
                .unwrap()
                .last()
                .unwrap()
                .activate
        );

        drop(handle);
        let _ = tokio::time::timeout(std::time::Duration::from_secs(2), worker).await;

        // Part 3c: Legacy pre-fix `!scan_completed` AND ambiguous `activate_on_full_scan:true`
        // state on disk with H tombstone MUST both ignore legacy activation and send activate:false!
        fs::write(
            state.join("photos").join(format!("{id}.json")),
            serde_json::to_vec(&serde_json::json!({
                "schema": 1,
                "next_seq": 1,
                "scan_completed": false,
                "needs_full_scan": true,
                "activate_on_full_scan": true,
                "bootstrap_zero_scan_pending": false,
                "config_dirty": true,
                "pending_range": "all"
            }))
            .unwrap(),
        )
        .unwrap();
        let transport2 = Arc::new(EdgeCaseTransport {
            turned_off_tombstone: std::sync::atomic::AtomicBool::new(true),
            ..EdgeCaseTransport::default()
        });
        let (handle2, fut2) = start(
            state.clone(),
            platform.clone(),
            transport2.clone(),
            Arc::new(|| false),
            Arc::new(OverlapContext::default),
            None,
        );
        let worker2 = tokio::spawn(fut2);
        for _ in 0..60 {
            if transport2.rejected_turned_off_count.load(Ordering::Acquire) >= 1 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert!(transport2.turned_off_tombstone.load(Ordering::Acquire));
        assert!(!transport2.scan_starts.lock().unwrap()[0].activate);
        assert!(transport2.uploads.lock().unwrap().is_empty());

        drop(handle2);
        let _ = tokio::time::timeout(std::time::Duration::from_secs(2), worker2).await;

        // Part 4: Interrupted scan/finish -> device SetKeepOriginals(true) while scan_completed=false
        // -> retry scan/start omits keep_originals -> configure delivers keep_originals: Some(true)!
        let state_p4 = dir.path().join("state_p4");
        let transport3 = Arc::new(EdgeCaseTransport {
            fail_next_scan_finish: std::sync::atomic::AtomicBool::new(true),
            ..EdgeCaseTransport::default()
        });
        let (handle3, fut3) = start(
            state_p4,
            platform.clone(),
            transport3.clone(),
            Arc::new(|| false),
            Arc::new(OverlapContext::default),
            None,
        );
        let worker3 = tokio::spawn(fut3);
        let doc3 = handle3
            .action(FolderActionRequest::BeginSetup {
                path: root.to_string_lossy().into_owned(),
                overlap: None,
            })
            .await;
        let id3 = doc3.folders[0].id.clone();
        let _ = handle3
            .action(FolderActionRequest::Confirm {
                id: id3.clone(),
                span: Span::All,
            })
            .await;
        for _ in 0..80 {
            if transport3.scan_finish_interrupted.load(Ordering::Acquire) >= 1 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert_eq!(
            transport3.scan_finish_interrupted.load(Ordering::Acquire),
            1
        );
        let _ = handle3
            .action(FolderActionRequest::SetKeepOriginals {
                id: id3.clone(),
                enabled: true,
            })
            .await;
        let _ = handle3
            .action(FolderActionRequest::Retry { id: id3.clone() })
            .await;
        for _ in 0..80 {
            if !transport3.configures.lock().unwrap().is_empty() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        {
            let starts3 = transport3.scan_starts.lock().unwrap();
            assert_eq!(starts3.len(), 2);
            assert!(
                starts3[0].keep_originals.is_none(),
                "fresh default keep_originals=false must be omitted on scan/start"
            );
            assert!(
                starts3[1].keep_originals.is_none(),
                "retry scan/start must omit dirty keep_originals so it flows once via configure"
            );
            let cfgs3 = transport3.configures.lock().unwrap();
            assert_eq!(cfgs3.len(), 1);
            assert_eq!(
                cfgs3[0].initial_range,
                Some(solstone_folder_sync::photo_contract::RangeSpec::none())
            );
            assert_eq!(
                cfgs3[0].keep_originals,
                Some(true),
                "explicit device originals edit during scan_completed=false MUST be sent via configure"
            );
        }
        drop(handle3);
        let _ = tokio::time::timeout(std::time::Duration::from_secs(2), worker3).await;

        // Part 5 (15.9 prior-journal behavior): H edits keep_originals=true after interrupted
        // setup (NO device edit); 15.9 mock unconditionally applies Some(keep_originals) on
        // scan/start; retry scan/start + configure MUST omit keep_originals so H choice survives!
        let state_p5 = dir.path().join("state_p5");
        let transport4 = Arc::new(EdgeCaseTransport {
            h_edit_after_scan_start: Mutex::new(Some((FolderInterpretation::Mixed, true))),
            fail_next_scan_finish: std::sync::atomic::AtomicBool::new(true),
            legacy_15_9_unconditional_scan_originals: std::sync::atomic::AtomicBool::new(true),
            ..EdgeCaseTransport::default()
        });
        let (handle4, fut4) = start(
            state_p5,
            platform.clone(),
            transport4.clone(),
            Arc::new(|| false),
            Arc::new(OverlapContext::default),
            None,
        );
        let worker4 = tokio::spawn(fut4);
        let doc4 = handle4
            .action(FolderActionRequest::BeginSetup {
                path: root.to_string_lossy().into_owned(),
                overlap: None,
            })
            .await;
        let id4 = doc4.folders[0].id.clone();
        let _ = handle4
            .action(FolderActionRequest::Confirm {
                id: id4.clone(),
                span: Span::All,
            })
            .await;
        for _ in 0..80 {
            if transport4.scan_finish_interrupted.load(Ordering::Acquire) >= 1 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert_eq!(
            transport4.scan_finish_interrupted.load(Ordering::Acquire),
            1
        );
        // No device edit — retry directly!
        let _ = handle4
            .action(FolderActionRequest::Retry { id: id4.clone() })
            .await;
        for _ in 0..80 {
            if !transport4.configures.lock().unwrap().is_empty() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        {
            let starts4 = transport4.scan_starts.lock().unwrap();
            assert_eq!(starts4.len(), 2);
            assert!(starts4[0].keep_originals.is_none());
            assert!(starts4[1].keep_originals.is_none());
            assert!(starts4[1].interpretation.is_none());
            assert!(starts4[1].facet.is_none());
            let cfgs4 = transport4.configures.lock().unwrap();
            assert_eq!(cfgs4.len(), 1);
            assert!(cfgs4[0].keep_originals.is_none());
            assert!(cfgs4[0].interpretation.is_none());
            assert!(
                transport4
                    .live_status_override
                    .lock()
                    .unwrap()
                    .as_ref()
                    .is_some_and(|s| s.keep_originals),
                "H originals=true edit after interrupted setup must survive retry on 15.9"
            );
        }
        drop(handle4);
        let _ = tokio::time::timeout(std::time::Duration::from_secs(2), worker4).await;

        // Part 6 (15.9 lost reply): initial non-default keep_originals=true + facet="Work" applied
        // by 15.9 journal, reply drops, H switches keep_originals=false and facet="Family". On retry,
        // Step 2 POST .../status sees existing collection -> retry scan/start omits all initial seed
        // fields so H's choices survive on 15.9!
        let state_p6 = dir.path().join("state_p6");
        let transport5 = Arc::new(EdgeCaseTransport {
            drop_next_scan_start_reply_after_apply: std::sync::atomic::AtomicBool::new(true),
            report_never_set_up_when_uncreated: std::sync::atomic::AtomicBool::new(true),
            legacy_15_9_unconditional_scan_originals: std::sync::atomic::AtomicBool::new(true),
            h_edit_after_scan_start: Mutex::new(Some((
                FolderInterpretation::PersonalPhotoCollection,
                false,
            ))),
            h_facet_after_scan_start: Mutex::new(Some("Family".to_owned())),
            ..EdgeCaseTransport::default()
        });
        let (handle5, fut5) = start(
            state_p6,
            platform.clone(),
            transport5.clone(),
            Arc::new(|| false),
            Arc::new(OverlapContext::default),
            None,
        );
        let worker5 = tokio::spawn(fut5);
        let doc5 = handle5
            .action(FolderActionRequest::BeginSetup {
                path: root.to_string_lossy().into_owned(),
                overlap: None,
            })
            .await;
        let id5 = doc5.folders[0].id.clone();
        let _ = handle5
            .action(FolderActionRequest::SetPhotoInterpretation {
                id: id5.clone(),
                interpretation: FolderInterpretation::PersonalPhotoCollection,
            })
            .await;
        let _ = handle5
            .action(FolderActionRequest::SetKeepOriginals {
                id: id5.clone(),
                enabled: true,
            })
            .await;
        let _ = handle5
            .action(FolderActionRequest::SetFacet {
                id: id5.clone(),
                facet: Some(FacetOption {
                    name: "Work".to_owned(),
                    title: "Work".to_owned(),
                    color: None,
                }),
            })
            .await;
        let _ = handle5
            .action(FolderActionRequest::Confirm {
                id: id5.clone(),
                span: Span::All,
            })
            .await;
        for _ in 0..80 {
            if transport5.scan_start_dropped_count.load(Ordering::Acquire) >= 1 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert_eq!(
            transport5.scan_start_dropped_count.load(Ordering::Acquire),
            1
        );
        let _ = handle5
            .action(FolderActionRequest::Retry { id: id5.clone() })
            .await;
        for _ in 0..80 {
            if !transport5.configures.lock().unwrap().is_empty() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        {
            let starts5 = transport5.scan_starts.lock().unwrap();
            assert_eq!(starts5.len(), 2);
            assert_eq!(starts5[0].keep_originals, Some(true));
            assert_eq!(starts5[0].facet.as_deref(), Some("Work"));
            assert!(!transport5.statuses.lock().unwrap().is_empty());
            assert!(starts5[1].keep_originals.is_none());
            assert!(starts5[1].facet.is_none());
            assert!(starts5[1].interpretation.is_none());
            let cfgs5 = transport5.configures.lock().unwrap();
            assert_eq!(cfgs5.len(), 1);
            assert!(cfgs5[0].keep_originals.is_none());
            assert!(cfgs5[0].facet.is_none());
            assert!(cfgs5[0].interpretation.is_none());
            assert!(
                !transport5
                    .live_status_override
                    .lock()
                    .unwrap()
                    .as_ref()
                    .unwrap()
                    .keep_originals,
                "H keep_originals=false after lost reply must survive 15.9 retry"
            );
            assert_eq!(
                transport5.live_facet.lock().unwrap().as_deref(),
                Some("Family"),
                "H facet edit after lost reply must survive 15.9 retry"
            );
        }
        drop(handle5);
        let _ = tokio::time::timeout(std::time::Duration::from_secs(2), worker5).await;

        // Part 7 (first scan/start never arrived): Step 2 POST .../status returns
        // ReadyToSetUp / "never_set_up" with interpretation: None -> safely re-arms
        // initial_seed_pending so retry scan/start delivers initial keep_originals=true + facet!
        let state_p7 = dir.path().join("state_p7");
        let transport6 = Arc::new(EdgeCaseTransport {
            drop_next_scan_start_before_arrival: std::sync::atomic::AtomicBool::new(true),
            report_never_set_up_when_uncreated: std::sync::atomic::AtomicBool::new(true),
            legacy_15_9_unconditional_scan_originals: std::sync::atomic::AtomicBool::new(true),
            ..EdgeCaseTransport::default()
        });
        let (handle6, fut6) = start(
            state_p7,
            platform,
            transport6.clone(),
            Arc::new(|| false),
            Arc::new(OverlapContext::default),
            None,
        );
        let worker6 = tokio::spawn(fut6);
        let doc6 = handle6
            .action(FolderActionRequest::BeginSetup {
                path: root.to_string_lossy().into_owned(),
                overlap: None,
            })
            .await;
        let id6 = doc6.folders[0].id.clone();
        let _ = handle6
            .action(FolderActionRequest::SetPhotoInterpretation {
                id: id6.clone(),
                interpretation: FolderInterpretation::PersonalPhotoCollection,
            })
            .await;
        let _ = handle6
            .action(FolderActionRequest::SetKeepOriginals {
                id: id6.clone(),
                enabled: true,
            })
            .await;
        let _ = handle6
            .action(FolderActionRequest::SetFacet {
                id: id6.clone(),
                facet: Some(FacetOption {
                    name: "Work".to_owned(),
                    title: "Work".to_owned(),
                    color: None,
                }),
            })
            .await;
        let _ = handle6
            .action(FolderActionRequest::Confirm {
                id: id6.clone(),
                span: Span::All,
            })
            .await;
        for _ in 0..80 {
            if transport6.scan_start_dropped_count.load(Ordering::Acquire) >= 1 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert_eq!(
            transport6.scan_start_dropped_count.load(Ordering::Acquire),
            1
        );
        let _ = handle6
            .action(FolderActionRequest::Retry { id: id6.clone() })
            .await;
        for _ in 0..80 {
            if !transport6.configures.lock().unwrap().is_empty() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        {
            let starts6 = transport6.scan_starts.lock().unwrap();
            assert_eq!(starts6.len(), 1);
            assert!(!transport6.statuses.lock().unwrap().is_empty());
            assert_eq!(
                starts6[0].interpretation,
                Some(FolderInterpretation::PersonalPhotoCollection)
            );
            assert_eq!(starts6[0].keep_originals, Some(true));
            assert_eq!(starts6[0].facet.as_deref(), Some("Work"));
            let cfgs6 = transport6.configures.lock().unwrap();
            assert_eq!(cfgs6.len(), 1);
            assert!(cfgs6[0].keep_originals.is_none());
            assert!(cfgs6[0].facet.is_none());
            assert!(cfgs6[0].interpretation.is_none());
            assert!(
                transport6
                    .live_status_override
                    .lock()
                    .unwrap()
                    .as_ref()
                    .unwrap()
                    .keep_originals,
                "initial keep_originals=true must land after never_set_up reconciliation"
            );
            assert_eq!(
                transport6.live_facet.lock().unwrap().as_deref(),
                Some("Work"),
                "initial facet must land after never_set_up reconciliation"
            );
        }
        drop(handle6);
        let _ = tokio::time::timeout(std::time::Duration::from_secs(2), worker6).await;
    }

    #[test]
    fn facet_clear_emits_explicit_null_only_on_named_to_none_and_omits_otherwise() {
        use solstone_folder_sync::photo_contract::{
            FolderPhotoUpgradeState, PhotoCollectionCounts, PhotoCollectionRef,
            PhotoCollectionState, PhotoCollectionStatus,
        };
        let dir = tempfile::tempdir().unwrap();
        let state = dir.path().join("state");
        let root = dir.path().join("FacetPhotos");
        fs::create_dir_all(&root).unwrap();
        let platform = FakePlatform::new(1_760_000_000_000, 0, dir.path().to_path_buf());
        let mut engine = Engine::open(state, platform);
        engine.set_journal_lists_folder_photos(Some(true));
        let id = engine.begin_setup(&root, None).unwrap();
        engine.confirm_folder(&id, Span::All).unwrap();
        engine.run_pending_photo_probes();
        let col = PhotoCollectionRef::Folder {
            device_cid: "sha256:facetwintest".to_owned(),
            folder_id: id.clone(),
        };
        let status = PhotoCollectionStatus {
            contract_version: 1,
            collection: col.clone(),
            display_name: "FacetPhotos".to_owned(),
            state: PhotoCollectionState::On,
            substate: "steady".to_owned(),
            interpretation: Some(FolderInterpretation::Mixed),
            keep_originals: false,
            selection_revision: Some("srev-1".to_owned()),
            attention: None,
            device_attention: Vec::new(),
            counts: PhotoCollectionCounts::default(),
            history_estimates: std::collections::BTreeMap::new(),
            upgrade_state: FolderPhotoUpgradeState::SharedPhotoPathActive,
            recognized_export: None,
        };
        let (start, _, _) = engine.next_photo_full_scan(&id, "WinBox").unwrap();
        assert!(start.facet.is_none());
        engine.mark_photo_scan_started(&id, col);
        engine.mark_photo_full_scan_completed(&id, status.clone());
        let init_cfg = engine.next_photo_configure(&id).unwrap();
        assert!(
            serde_json::to_value(&init_cfg)
                .unwrap()
                .as_object()
                .unwrap()
                .get("facet")
                .is_none(),
            "bootstrap configure must omit facet"
        );
        engine.mark_photo_configure_applied(&id, &init_cfg, status.clone());

        // 1. None -> None and blank string must NOT dirty facet or emit facet:null!
        assert!(engine.set_facet(&id, None));
        assert!(engine.next_photo_configure(&id).is_none());
        assert!(engine.set_facet(
            &id,
            Some(FacetOption {
                name: "   ".to_owned(),
                title: "Blank".to_owned(),
                color: None,
            })
        ));
        assert!(engine.next_photo_configure(&id).is_none());

        // 2. None -> Named ("Work") sets facet_dirty and encodes "facet": "Work".
        assert!(engine.set_facet(
            &id,
            Some(FacetOption {
                name: " Work ".to_owned(),
                title: "Work".to_owned(),
                color: None,
            })
        ));
        let set_cfg = engine.next_photo_configure(&id).unwrap();
        assert_eq!(
            serde_json::to_value(&set_cfg).unwrap()["facet"],
            serde_json::json!("Work")
        );
        engine.mark_photo_configure_applied(&id, &set_cfg, status.clone());
        assert!(engine.next_photo_configure(&id).is_none());

        // 3. Named -> same Named ("Work") is a no-op (omits facet).
        assert!(engine.set_facet(
            &id,
            Some(FacetOption {
                name: "Work".to_owned(),
                title: "Work".to_owned(),
                color: None,
            })
        ));
        assert!(engine.next_photo_configure(&id).is_none());

        // 4. Deliberate Named -> None encodes explicit "facet": null, and concurrent re-assignment
        //    during in-flight ACK preserves facet_dirty so "Family" still flushes!
        assert!(engine.set_facet(&id, None));
        let clear_cfg = engine.next_photo_configure(&id).unwrap();
        assert_eq!(
            serde_json::to_value(&clear_cfg)
                .unwrap()
                .as_object()
                .unwrap()
                .get("facet"),
            Some(&serde_json::Value::Null),
            "deliberate named->none clear must encode explicit JSON facet: null"
        );
        assert!(engine.set_facet(
            &id,
            Some(FacetOption {
                name: "Family".to_owned(),
                title: "Family".to_owned(),
                color: None,
            })
        ));
        engine.mark_photo_configure_applied(&id, &clear_cfg, status.clone());
        let fam_cfg = engine
            .next_photo_configure(&id)
            .expect("concurrent re-assignment during facet:null in-flight must still flush");
        assert_eq!(
            serde_json::to_value(&fam_cfg).unwrap()["facet"],
            serde_json::json!("Family")
        );
        engine.mark_photo_configure_applied(&id, &fam_cfg, status.clone());

        // 5. Clean named -> none clear clears facet_dirty on ACK; subsequent configure omits facet!
        assert!(engine.set_facet(&id, None));
        let clear_cfg2 = engine.next_photo_configure(&id).unwrap();
        assert_eq!(
            serde_json::to_value(&clear_cfg2)
                .unwrap()
                .as_object()
                .unwrap()
                .get("facet"),
            Some(&serde_json::Value::Null)
        );
        engine.mark_photo_configure_applied(&id, &clear_cfg2, status.clone());
        assert!(engine.next_photo_configure(&id).is_none());
        assert!(engine.pause_folder(&id));
        let pause_cfg = engine.next_photo_configure(&id).unwrap();
        assert!(
            serde_json::to_value(&pause_cfg)
                .unwrap()
                .as_object()
                .unwrap()
                .get("facet")
                .is_none(),
            "subsequent configure after facet:null ACK must omit facet"
        );
    }

    #[test]
    fn sealed_waiting_count_excludes_unclosed_paused_off_and_unsupported_journal() {
        let dir = tempfile::tempdir().unwrap();
        let state = dir.path().join("state");
        let root = dir.path().join("Docs");
        fs::create_dir_all(&root).unwrap();
        let base_ms = 1_760_000_000_000i64;
        let platform = FakePlatform::new(base_ms, 0, dir.path().to_path_buf());
        let mut engine = Engine::open(state, platform.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        engine.confirm_folder(&id, Span::All).unwrap();

        // Add a fresh file inside the currently-open 5-minute window.
        let note = root.join("fresh.md");
        write_settled(&note, b"hello");
        fs::File::options()
            .write(true)
            .open(&note)
            .unwrap()
            .set_modified(
                std::time::UNIX_EPOCH + std::time::Duration::from_millis((base_ms - 5_000) as u64),
            )
            .unwrap();
        engine.scan_all();

        // Before the 5-minute window closes, sealed_waiting_count is 0.
        assert_eq!(engine.sealed_waiting_count(base_ms, Some(true)), 0);
        // Once now_ms advances past the window close, sealed_waiting_count is 1.
        let after_window = base_ms + 600_000;
        assert_eq!(engine.sealed_waiting_count(after_window, Some(true)), 1);
        assert!(!engine.holds_back(after_window, Some(true)));
        // Unsupported journal -> 0.
        assert_eq!(engine.sealed_waiting_count(after_window, Some(false)), 0);
        assert!(engine.holds_back(after_window, Some(false)));
        // Paused -> 0.
        assert!(engine.pause_folder(&id));
        assert_eq!(engine.sealed_waiting_count(after_window, Some(true)), 0);
        assert!(engine.holds_back(after_window, Some(true)));
        // Off -> 0.
        assert!(engine.resume_folder(&id));
        assert_eq!(engine.sealed_waiting_count(after_window, Some(true)), 1);
        assert!(engine.turn_off_folder(&id));
        assert_eq!(engine.sealed_waiting_count(after_window, Some(true)), 0);
        assert!(!engine.holds_back(after_window, Some(true)));
    }

    #[test]
    fn holds_back_covers_setup_again_and_online_only_files_still_to_download() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("OneDrive");
        fs::create_dir_all(&root).unwrap();
        let platform = FakePlatform::new(1_790_000_000_000, 0, dir.path().to_owned());
        platform.set_cloud_folder(&root, true);
        let doc = root.join("doc.pdf");
        write_settled(&doc, b"%PDF-1.7\nok");
        // An hour before the fake clock, so the file reads as finished.
        fs::File::options()
            .write(true)
            .open(&doc)
            .unwrap()
            .set_modified(
                std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_790_000_000 - 3_600),
            )
            .unwrap();
        platform.set_placeholder(&doc, true);
        platform.set_pause_reason(CloudDownloadPauseReason::MeteredNetwork);

        let mut engine = Engine::open(dir.path().join("app"), platform.clone());
        let held = |engine: &Engine| engine.holds_back(1_790_000_000_000, Some(true));
        let id = engine.begin_setup(&root, None).unwrap();
        assert!(!held(&engine), "first setup has promised nothing");
        engine.set_downloads_from_cloud(&id, true);
        engine.confirm_folder(&id, Span::All).unwrap();
        engine.scan_all();
        assert_eq!(
            engine.sealed_waiting_count(1_790_000_000_000, Some(true)),
            0
        );
        assert!(held(&engine), "the file is still to download");
        engine.set_downloads_from_cloud(&id, false);
        engine.scan_all();
        assert!(!held(&engine), "the owner chose not to download it");

        engine.restart_setup();
        assert!(held(&engine), "waiting to be set up again");
        assert!(engine.turn_off_folder(&id));
        assert!(!held(&engine));
    }

    #[test]
    fn steady_state_rescan_skips_ads_and_content_screenshot_probes_until_file_changes() {
        let dir = tempfile::tempdir().unwrap();
        let state = dir.path().join("state");
        let root = dir.path().join("Mixed");
        fs::create_dir_all(&root).unwrap();
        let png = root.join("clip.png");
        let note = root.join("memo.md");
        let doc = root.join("notes.txt");
        write_settled(&png, b"\x89PNG\r\n\x1a\n1234");
        write_settled(&note, b"# memo");
        write_settled(&doc, b"plain text");

        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            + 600_000;
        let platform = FakePlatform::new(now_ms, 0, dir.path().to_path_buf());
        platform.set_zone(
            &png,
            ZoneIdentifier {
                zone_id: Some(3),
                origin_url: Some("https://example.test/clip.png".into()),
                referrer_url: None,
            },
        );
        let mut engine = Engine::open(state, platform.clone());
        let id = engine.begin_setup(&root, None).unwrap();

        // Preview and opt-in walk never read ADS.
        platform.reset_walk_probe_counts();
        let _ = engine.preview_folder(&id, Span::All).unwrap();
        assert_eq!(platform.zone_read_count(), 0);

        platform.reset_walk_probe_counts();
        let opt_in = engine::walk_existing_files_for_opt_in(&root, platform.as_ref());
        assert_eq!(opt_in.files.len(), 3);
        assert_eq!(platform.zone_read_count(), 0);

        // Confirm seeds tracked files and local screenshot probe cache.
        engine.confirm_folder(&id, Span::All).unwrap();

        // Immediate steady-state rescan makes zero ADS and zero content-screenshot probes.
        platform.reset_walk_probe_counts();
        engine.scan_all();
        assert_eq!(platform.zone_read_count(), 0);
        assert_eq!(platform.content_screenshot_probe_count(), 0);

        // Second rescan stays zero.
        engine.scan_all();
        assert_eq!(platform.zone_read_count(), 0);
        assert_eq!(platform.content_screenshot_probe_count(), 0);

        // Modifying clip.png (size + marker) invalidates both caches and reclassifies as Screenshot.
        platform.set_content_screenshot(&png, true);
        write_settled(&png, b"\x89PNG\r\n\x1a\n1234-updated-gamebar");
        platform.reset_walk_probe_counts();
        engine.scan_all();
        assert_eq!(platform.zone_read_count(), 1);
        assert_eq!(platform.content_screenshot_probe_count(), 1);
        assert_eq!(
            engine.folders()[0].files.get("clip.png").unwrap().kind,
            FileKind::Screenshot
        );
    }

    #[test]
    fn placeholder_to_local_hydration_probes_content_screenshot_at_same_size_and_mtime() {
        let dir = tempfile::tempdir().unwrap();
        let state = dir.path().join("state");
        let root = dir.path().join("CloudPhotos");
        fs::create_dir_all(&root).unwrap();
        let png = root.join("capture.png");
        write_settled(&png, b"\x89PNG\r\n\x1a\n12345678");
        let mtime_ms = fs::metadata(&png)
            .unwrap()
            .modified()
            .unwrap()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;

        let platform = FakePlatform::new(mtime_ms + 600_000, 0, dir.path().to_path_buf());
        platform.set_cloud_folder(&root, true);

        let mut engine = Engine::open(state, platform.clone());
        engine.set_journal_lists_folder_photos(Some(true));
        let id = engine.begin_setup(&root, None).unwrap();
        // Start local (cached as non-screenshot false), then dehydrate while walk is incomplete
        // (via a second unreadable sibling), then re-hydrate at identical size & mtime as a Game Bar
        // screenshot in a private interval: dehydration must evict the prior cached `false`.
        engine.confirm_folder(&id, Span::All).unwrap();
        assert_eq!(
            engine.folders()[0].files.get("capture.png").unwrap().kind,
            FileKind::Photo
        );

        let sibling = root.join("busy.txt");
        write_settled(&sibling, b"sibling");
        platform.set_reparse_error(&sibling, true);
        platform.set_placeholder(&png, true);
        engine.scan_all();
        assert!(!engine.folders()[0].last_walk_complete);
        platform.set_reparse_error(&sibling, false);

        // Once re-hydrated locally at identical size & mtime, this PNG has a Game Bar marker
        // and falls in a private interval.
        platform.set_content_screenshot(&png, true);
        let m = screenshots_source::privacy::Moment {
            ms: mtime_ms,
            offset_s: 0,
        };
        let h = platform
            .privacy
            .get_or_init(|| screenshots_source::privacy::History::open(dir.path(), m));
        h.begin(m).unwrap();
        h.end(m).unwrap();

        platform.set_placeholder(&png, false);
        platform.reset_walk_probe_counts();
        engine.scan_all();
        assert_eq!(platform.content_screenshot_probe_count(), 1);
        // Detected as a private screenshot -> omitted from walk and excluded from photo state.
        assert!(!engine.folders()[0].files.contains_key("capture.png"));
        assert!(engine.photo_state(&id).is_none_or(|ps| ps.items.is_empty()));
    }

    #[test]
    fn transient_content_screenshot_probe_error_is_not_cached_and_fails_closed() {
        let dir = tempfile::tempdir().unwrap();
        let state = dir.path().join("state");
        let root = dir.path().join("LockedPng");
        fs::create_dir_all(&root).unwrap();
        let shot = root.join("gamebar.png");
        write_settled(&shot, b"\x89PNG\r\n\x1a\n1234");
        let mtime_ms = fs::metadata(&shot)
            .unwrap()
            .modified()
            .unwrap()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;

        let platform = FakePlatform::new(mtime_ms + 600_000, 0, dir.path().to_path_buf());
        platform.set_content_screenshot(&shot, true);
        platform.set_content_screenshot_probe_error(&shot, true);
        let m = screenshots_source::privacy::Moment {
            ms: mtime_ms,
            offset_s: 0,
        };
        let h = platform
            .privacy
            .get_or_init(|| screenshots_source::privacy::History::open(dir.path(), m));
        h.begin(m).unwrap();
        h.end(m).unwrap();

        let mut engine = Engine::open(state, platform.clone());
        engine.set_journal_lists_folder_photos(Some(true));
        let id = engine.begin_setup(&root, None).unwrap();
        engine.confirm_folder(&id, Span::All).unwrap();
        // Transient sharing/read error fails closed: walk incomplete, file not tracked or leaked.
        assert!(!engine.folders()[0].last_walk_complete);
        assert_eq!(engine.folders()[0].cant_read, 1);
        assert!(!engine.folders()[0].files.contains_key("gamebar.png"));
        assert!(engine.photo_state(&id).is_none_or(|ps| ps.items.is_empty()));

        // Clear transient lock: next scan MUST re-probe (was NOT negative-cached), recognize
        // the Game Bar screenshot, and exclude it via private_intervals cleanly.
        platform.set_content_screenshot_probe_error(&shot, false);
        platform.reset_walk_probe_counts();
        engine.scan_all();
        assert_eq!(platform.content_screenshot_probe_count(), 1);
        assert!(engine.folders()[0].last_walk_complete);
        assert_eq!(engine.folders()[0].cant_read, 0);
        assert!(!engine.folders()[0].files.contains_key("gamebar.png"));
        assert!(engine.photo_state(&id).is_none_or(|ps| ps.items.is_empty()));
    }

    #[test]
    fn rename_and_non_supported_image_ext_enforce_privacy_and_photo_walk_without_reprobing() {
        let dir = tempfile::tempdir().unwrap();
        let state = dir.path().join("state");
        let root = dir.path().join("Shots");
        fs::create_dir_all(&root).unwrap();
        let photo = root.join("photo.png");
        let avif = root.join("Screenshot 2026-11-13 014542.avif");
        write_settled(&photo, b"same-bytes");
        write_settled(&avif, b"avif-bytes");
        let mtime_ms = fs::metadata(&photo)
            .unwrap()
            .modified()
            .unwrap()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;

        let platform = FakePlatform::new(mtime_ms + 600_000, 0, dir.path().to_path_buf());
        let m = screenshots_source::privacy::Moment {
            ms: mtime_ms,
            offset_s: 0,
        };
        let _ = platform
            .privacy
            .get_or_init(|| screenshots_source::privacy::History::open(dir.path(), m));

        let mut engine = Engine::open(state, platform.clone());
        engine.set_journal_lists_folder_photos(Some(true));
        let id = engine.begin_setup(&root, None).unwrap();
        engine.confirm_folder(&id, Span::All).unwrap();
        // .avif is outside default SupportedList image extensions -> tracked as FileKind::Other.
        assert_eq!(
            engine.folders()[0]
                .files
                .get("Screenshot 2026-11-13 014542.avif")
                .unwrap()
                .kind,
            FileKind::Other
        );

        // Rename photo.png -> Screenshot 2026-11-13 020000.png with unchanged size/mtime.
        let renamed = root.join("Screenshot 2026-11-13 020000.png");
        fs::rename(&photo, &renamed).unwrap();
        platform.reset_walk_probe_counts();
        engine.scan_all();
        // Name-stamped screenshot is recognized in-memory with 0 content probes and excluded from photo state.
        assert_eq!(platform.content_screenshot_probe_count(), 0);
        assert!(engine.photo_state(&id).is_none_or(|ps| ps.items.is_empty()));

        // Now record a private interval covering both files' mtime: steady-state rescan excludes
        // BOTH the renamed PNG and the .avif screenshot with 0 content probes.
        // The interval spans a minute past the first file's mtime: the .avif was written after
        // photo.png, and a file clock ticks no finer than milliseconds (about 15.6 ms on NTFS),
        // so an instant-wide interval would hold the .avif only when both writes shared a tick.
        let h = platform.privacy.get().unwrap();
        h.begin(m).unwrap();
        h.end(screenshots_source::privacy::Moment {
            ms: mtime_ms + 60_000,
            offset_s: 0,
        })
        .unwrap();
        platform.reset_walk_probe_counts();
        engine.scan_all();
        assert_eq!(platform.content_screenshot_probe_count(), 0);
        assert!(engine.folders()[0].files.is_empty());
    }

    #[test]
    fn unchanged_content_screenshot_still_enforces_privacy_with_zero_reprobes() {
        let dir = tempfile::tempdir().unwrap();
        let state = dir.path().join("state");
        let root = dir.path().join("GameBar");
        fs::create_dir_all(&root).unwrap();
        let shot = root.join("capture.png");
        write_settled(&shot, b"\x89PNG\r\n\x1a\n1234");
        let mtime_ms = fs::metadata(&shot)
            .unwrap()
            .modified()
            .unwrap()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;

        let platform = FakePlatform::new(mtime_ms + 600_000, 0, dir.path().to_path_buf());
        platform.set_content_screenshot(&shot, true);
        let m = screenshots_source::privacy::Moment {
            ms: mtime_ms,
            offset_s: 0,
        };
        let h = platform
            .privacy
            .get_or_init(|| screenshots_source::privacy::History::open(dir.path(), m));

        let mut engine = Engine::open(state, platform.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        engine.confirm_folder(&id, Span::All).unwrap();
        assert_eq!(
            engine.folders()[0].files.get("capture.png").unwrap().kind,
            FileKind::Screenshot
        );

        // Recording a matching interval excludes the unchanged cached screenshot with 0 content probes.
        h.begin(m).unwrap();
        h.end(m).unwrap();
        platform.reset_walk_probe_counts();
        engine.scan_all();
        assert_eq!(platform.content_screenshot_probe_count(), 0);
        assert!(!engine.folders()[0].files.contains_key("capture.png"));
    }

    #[test]
    fn intake_hook_batches_accepted_ids_and_skips_all_refused() {
        let dir = tempfile::tempdir().unwrap();
        let state = dir.path().join("state");
        let root = dir.path().join("Notes");
        fs::create_dir_all(&root).unwrap();
        let a = root.join("a.md");
        let b = root.join("b.md");
        let c = root.join("c.md");
        write_settled(&a, b"# a");
        write_settled(&b, b"# b");
        write_settled(&c, b"# c");
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            + 600_000;
        let platform = FakePlatform::new(now_ms, 0, dir.path().to_path_buf());

        let calls: Arc<Mutex<Vec<Vec<String>>>> = Arc::new(Mutex::new(Vec::new()));
        let calls_ref = Arc::clone(&calls);
        let mut engine = Engine::open(state, platform.clone());
        engine.set_intake_hook(Arc::new(move |ids, _| {
            calls_ref.lock().unwrap().push(ids.to_vec());
        }));
        let id = engine.begin_setup(&root, None).unwrap();
        engine.confirm_folder(&id, Span::All).unwrap();

        // 1. All-refused segment must invoke intake_hook zero times.
        let delivery = engine.next_delivery(false).unwrap();
        assert_eq!(delivery.events.len(), 3);
        let all_ids: Vec<String> = delivery.events.iter().map(|e| e.id.clone()).collect();
        engine.record_outcome(
            &delivery,
            DeliveryOutcome::DeliveredWithRefusedContent(all_ids),
        );
        assert!(calls.lock().unwrap().is_empty());

        // 2. Now the fallback metadata-only events deliver together -> single batched hook call.
        let delivery2 = engine.next_delivery(false).unwrap();
        assert_eq!(delivery2.events.len(), 3);
        let expected_ids: Vec<String> = delivery2.events.iter().map(|e| e.id.clone()).collect();
        engine.record_outcome(&delivery2, DeliveryOutcome::Delivered);
        {
            let recorded = calls.lock().unwrap();
            assert_eq!(recorded.len(), 1);
            assert_eq!(recorded[0], expected_ids);
        }

        // 3. Partial refusal: create 2 new notes, refuse one, accept one -> 1 hook call with 1 ID.
        calls.lock().unwrap().clear();
        write_settled(&root.join("d.md"), b"# d");
        write_settled(&root.join("e.md"), b"# e");
        engine.scan_all();
        platform.advance_ms(310_000);
        let delivery3 = engine.next_delivery(false).unwrap();
        assert_eq!(delivery3.events.len(), 2);
        let refused_id = delivery3.events[0].id.clone();
        let accepted_id = delivery3.events[1].id.clone();
        engine.record_outcome(
            &delivery3,
            DeliveryOutcome::DeliveredWithRefusedContent(vec![refused_id]),
        );
        let recorded = calls.lock().unwrap();
        assert_eq!(recorded.len(), 1);
        assert_eq!(recorded[0], vec![accepted_id]);
    }

    struct IdleTestTransport {
        paired: std::sync::atomic::AtomicBool,
        offline: std::sync::atomic::AtomicBool,
        cap: Mutex<Capability>,
        photo_cap: Mutex<Capability>,
        supported: Mutex<Option<SupportedList>>,
        cap_calls: std::sync::atomic::AtomicUsize,
        photo_cap_calls: std::sync::atomic::AtomicUsize,
        supported_calls: std::sync::atomic::AtomicUsize,
        facets_calls: std::sync::atomic::AtomicUsize,
        sends: std::sync::atomic::AtomicUsize,
        content: Mutex<Vec<StagedContentFile>>,
        /// Which call never gets an answer.
        unanswered: Mutex<&'static str>,
    }

    impl IdleTestTransport {
        fn new(paired: bool, offline: bool, cap: Capability, photo_cap: Capability) -> Arc<Self> {
            Arc::new(Self {
                paired: std::sync::atomic::AtomicBool::new(paired),
                offline: std::sync::atomic::AtomicBool::new(offline),
                cap: Mutex::new(cap),
                photo_cap: Mutex::new(photo_cap),
                supported: Mutex::new(Some(SupportedList::default())),
                cap_calls: std::sync::atomic::AtomicUsize::new(0),
                photo_cap_calls: std::sync::atomic::AtomicUsize::new(0),
                supported_calls: std::sync::atomic::AtomicUsize::new(0),
                facets_calls: std::sync::atomic::AtomicUsize::new(0),
                sends: std::sync::atomic::AtomicUsize::new(0),
                content: Mutex::default(),
                unanswered: Mutex::new(""),
            })
        }

        async fn answer(&self, call: &str) {
            if *self.unanswered.lock().unwrap() == call {
                std::future::pending::<()>().await;
            }
        }
    }

    impl Journal for IdleTestTransport {
        type Upload = SegmentDelivery;
        type Reply = Option<DeliveryOutcome>;

        fn capability(&self) -> BoxFuture<'_, Capability> {
            Box::pin(async move {
                self.cap_calls.fetch_add(1, Ordering::SeqCst);
                self.answer("capability").await;
                *self.cap.lock().unwrap()
            })
        }

        fn pairing_unchanged(&self) -> BoxFuture<'_, bool> {
            Box::pin(async { true })
        }

        fn deliver<'a>(&'a self, d: &'a SegmentDelivery) -> BoxFuture<'a, Self::Reply> {
            Box::pin(async move {
                self.sends.fetch_add(1, Ordering::SeqCst);
                self.content.lock().unwrap().extend(d.content_files.clone());
                self.answer("send").await;
                Some(DeliveryOutcome::Delivered)
            })
        }
    }

    impl FolderTransport for IdleTestTransport {
        fn is_paired(&self) -> bool {
            self.paired.load(Ordering::Acquire)
        }

        fn is_offline(&self) -> bool {
            self.offline.load(Ordering::Acquire)
        }

        fn fetch_facets(&self) -> BoxFuture<'_, (FacetsAvailability, Vec<FacetOption>)> {
            Box::pin(async move {
                self.facets_calls.fetch_add(1, Ordering::SeqCst);
                (FacetsAvailability::Ready, vec![])
            })
        }

        fn fetch_supported(&self) -> BoxFuture<'_, Option<SupportedList>> {
            Box::pin(async move {
                self.supported_calls.fetch_add(1, Ordering::SeqCst);
                self.supported.lock().unwrap().clone()
            })
        }

        fn fetch_estimate(
            &self,
            _: String,
            _: Vec<EstimateItem>,
        ) -> BoxFuture<'_, Option<BackfillEstimate>> {
            Box::pin(async { None })
        }

        fn folder_photos_capability(&self) -> BoxFuture<'_, Capability> {
            Box::pin(async move {
                self.photo_cap_calls.fetch_add(1, Ordering::SeqCst);
                *self.photo_cap.lock().unwrap()
            })
        }
    }

    /// Waits until the worker has nothing left to do before its next timer. The
    /// paused clock moves only when no task can run and no blocking call is in
    /// flight, so these tests don't depend on how fast the host is.
    async fn settle_blocking() {
        tokio::time::sleep(std::time::Duration::from_millis(1)).await;
    }

    /// A folder that is on, and a worker for it that hasn't run yet.
    struct WorkerFolder {
        f: PhotoFolder,
        transport: Arc<IdleTestTransport>,
        handle: FoldersHandle,
    }

    impl WorkerFolder {
        fn new() -> (Self, impl Future<Output = ()> + Send + 'static) {
            let mut f = folder_with_waiting_note();
            let id = f.id.clone();
            f.engine.set_photo_path(&id, false, false);
            // The note's five minutes are over.
            f.platform.advance_ms(310_000);
            let supported = Capability::Supported;
            let transport = IdleTestTransport::new(true, false, supported, Capability::NotListed);
            let (handle, worker) = start(
                f.tmp.path().join("state"),
                f.platform.clone(),
                Arc::clone(&transport),
                Arc::new(|| false),
                Arc::new(OverlapContext::default),
                None,
            );
            let this = Self {
                f,
                transport,
                handle,
            };
            (this, worker)
        }

        fn off(&self) -> FolderActionRequest {
            FolderActionRequest::TurnOff {
                id: self.f.id.clone(),
            }
        }

        /// Ask for something without waiting for the answer.
        async fn ask(&self, req: FolderActionRequest) {
            let handle = self.handle.clone();
            tokio::spawn(async move { handle.action(req).await });
            tokio::task::yield_now().await;
        }

        fn saved_modes(&self) -> Vec<FolderMode> {
            let open = Engine::open(self.f.tmp.path().join("state"), self.f.platform.clone());
            open.folders().iter().map(|folder| folder.mode).collect()
        }
    }

    #[tokio::test(start_paused = true)]
    async fn the_worker_waits_for_the_first_list_and_keeps_it_across_a_failed_refresh() {
        use std::time::Duration;
        let (mut w, worker) = WorkerFolder::new();
        w.f.engine.set_kinds(
            &w.f.id,
            FolderKinds {
                transcripts: false,
                other: true,
                ..FolderKinds::default()
            },
        );
        w.f.save("b.txt", b"user: hello\nassistant: hi\n");
        w.f.platform.advance_ms(310_000);
        *w.transport.supported.lock().unwrap() = None;
        tokio::spawn(worker);
        settle_blocking().await;
        assert!(w.transport.supported_calls.load(Ordering::SeqCst) > 0);
        assert_eq!(w.transport.sends.load(Ordering::SeqCst), 0);
        w.f.reopen();
        assert_eq!(w.f.engine.folders()[0].pending.len(), 2);

        let mut rules = SupportedList::default();
        rules.transcript_extensions.insert("txt".into());
        *w.transport.supported.lock().unwrap() = Some(rules);
        tokio::time::sleep(Duration::from_secs(90)).await;
        let sent = || {
            w.transport
                .content
                .lock()
                .unwrap()
                .iter()
                .map(|c| (c.rel_path.clone(), c.kind, c.note_payload.clone()))
                .collect::<Vec<_>>()
        };
        let note = ("a.md".to_owned(), FileKind::Note, Some("note\n".to_owned()));
        assert_eq!(sent(), std::slice::from_ref(&note));

        *w.transport.supported.lock().unwrap() = None;
        w.f.save("c.md", b"later");
        w.f.platform.advance_ms(310_000);
        tokio::time::sleep(Duration::from_secs(360)).await;
        assert!(w.transport.supported_calls.load(Ordering::SeqCst) >= 3);
        let later = ("c.md".to_owned(), FileKind::Note, Some("later".to_owned()));
        assert_eq!(sent(), [note, later]);
        w.handle.shutdown().await;
    }

    #[tokio::test(start_paused = true)]
    async fn the_worker_saves_an_off_choice_later_even_for_its_only_folder() {
        use std::time::Duration;
        let (mut w, worker) = WorkerFolder::new();
        tokio::spawn(worker);
        settle_blocking().await;
        let tmp = w.f.tmp.path().join("state/ledger.json.tmp");

        fs::create_dir_all(tmp.join("in-the-way")).unwrap();
        assert!(w.handle.action(w.off()).await.choice_unsaved);
        tokio::time::sleep(Duration::from_secs(60)).await;
        assert!(w.handle.document().choice_unsaved);
        assert_eq!(w.saved_modes(), [FolderMode::On]);
        assert_eq!(w.transport.sends.load(Ordering::SeqCst), 1);

        fs::remove_dir_all(&tmp).unwrap();
        w.f.save("b.md", b"after\n");
        w.f.platform.advance_ms(310_000);
        tokio::time::sleep(Duration::from_secs(6)).await;
        assert!(!w.handle.document().choice_unsaved);
        assert_eq!(w.saved_modes(), [FolderMode::Off]);
        assert_eq!(w.transport.sends.load(Ordering::SeqCst), 1);

        // Quitting tries once more.
        fs::create_dir_all(tmp.join("in-the-way")).unwrap();
        let remove = FolderActionRequest::Remove { id: w.f.id.clone() };
        assert!(w.handle.action(remove).await.choice_unsaved);
        settle_blocking().await;
        fs::remove_dir_all(&tmp).unwrap();
        w.handle.shutdown().await;
        assert_eq!(w.saved_modes(), []);
    }

    #[tokio::test(start_paused = true)]
    async fn the_worker_reads_a_list_again_without_a_restart() {
        let (w, worker) = WorkerFolder::new();
        let list = w.f.tmp.path().join("state/ledger.json");
        let aside = w.f.tmp.path().join("list.json");
        fs::rename(&list, &aside).unwrap();
        fs::create_dir(&list).unwrap();
        tokio::spawn(worker);
        tokio::time::sleep(std::time::Duration::from_secs(60)).await;
        assert!(w.handle.document().folders.is_empty());
        assert_eq!(w.transport.sends.load(Ordering::SeqCst), 0);

        fs::remove_dir(&list).unwrap();
        fs::rename(&aside, &list).unwrap();
        tokio::time::sleep(std::time::Duration::from_secs(12)).await;
        assert_eq!(w.handle.document().folders.len(), 1);
        assert_eq!(w.transport.sends.load(Ordering::SeqCst), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn an_off_still_waiting_at_quit_is_saved() {
        let (w, worker) = WorkerFolder::new();
        w.ask(w.off()).await;
        // Both are waiting before the worker first runs.
        let handle = w.handle.clone();
        let quit = tokio::spawn(async move { handle.shutdown().await });
        tokio::task::yield_now().await;
        tokio::spawn(worker);
        quit.await.unwrap();
        assert_eq!(w.saved_modes(), [FolderMode::Off]);
        // Asked again once it has, it returns at once.
        let again = tokio::time::Instant::now();
        w.handle.shutdown().await;
        assert!(again.elapsed().is_zero());
    }

    /// On the real clock: the paused one stands still while files are read.
    #[tokio::test]
    async fn an_off_chosen_during_a_long_look_is_saved_at_quit() {
        use std::sync::atomic::AtomicBool;
        use std::time::Duration;
        let (mut w, worker) = WorkerFolder::new();
        for n in 0..80 {
            w.f.save(&format!("{n}.md"), b"new\n");
        }
        let is_looking = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&is_looking);
        *w.f.platform.on_open.lock().unwrap() = Some(Box::new(move || {
            flag.store(true, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(100));
        }));
        tokio::spawn(worker);
        while !is_looking.load(Ordering::SeqCst) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        w.ask(w.off()).await;
        let asked = tokio::time::Instant::now();
        w.handle.shutdown().await;
        let took = asked.elapsed();
        assert_eq!(w.saved_modes(), [FolderMode::Off]);
        assert!(took < Duration::from_secs(4), "{took:?}");
    }

    #[tokio::test(start_paused = true)]
    async fn an_off_chosen_during_a_call_that_outlasts_quitting_is_saved() {
        use std::time::Duration;
        for call in ["send", "capability"] {
            let (w, worker) = WorkerFolder::new();
            *w.transport.unanswered.lock().unwrap() = call;
            tokio::spawn(worker);
            tokio::time::sleep(Duration::from_secs(1)).await;
            let sends = w.transport.sends.load(Ordering::SeqCst);
            assert_eq!(sends, usize::from(call == "send"));
            w.ask(w.off()).await;
            let asked = tokio::time::Instant::now();
            w.handle.shutdown().await;
            assert!(asked.elapsed() < Duration::from_secs(4), "{call}");
            assert_eq!(w.saved_modes(), [FolderMode::Off], "{call}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn zero_folders_worker_parks_and_hydrates_on_demand_without_double_offline_dial() {
        use std::time::Duration;
        let temp = tempfile::tempdir().unwrap();
        let state = temp.path().join("state");
        let home = temp.path().join("home");
        let folder = home.join("docs");
        fs::create_dir_all(&folder).unwrap();
        write_settled(&folder.join("custom.xnote"), b"custom note body");
        let platform = FakePlatform::new(1_790_000_000_000, 0, home);
        // Boot unpaired so boot performs 0 transport calls, then transition to paired.
        let transport =
            IdleTestTransport::new(false, false, Capability::NotListed, Capability::NotListed);
        let paused_calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let paused_cb = Arc::clone(&paused_calls);
        let (handle, worker) = start(
            state.clone(),
            platform.clone(),
            Arc::clone(&transport),
            Arc::new(move || {
                paused_cb.fetch_add(1, Ordering::SeqCst);
                false
            }),
            Arc::new(OverlapContext::default),
            None,
        );
        let task = tokio::spawn(worker);
        settle_blocking().await;

        let boot_publishes = paused_calls.load(Ordering::SeqCst);
        // 0 folders: 60 s passes with 0 scans, 0 transport calls, and 0 post-boot publishes.
        for _ in 0..12 {
            tokio::time::advance(Duration::from_secs(5)).await;
            settle_blocking().await;
        }
        assert_eq!(transport.cap_calls.load(Ordering::SeqCst), 0);
        assert_eq!(transport.photo_cap_calls.load(Ordering::SeqCst), 0);
        assert_eq!(transport.supported_calls.load(Ordering::SeqCst), 0);
        assert_eq!(paused_calls.load(Ordering::SeqCst), boot_publishes);

        // Become paired while parked (0 folders): RefreshFacets against an older journal
        // (NotListed) hydrates cap_cache on demand and returns journal_lists == Some(false).
        transport.paired.store(true, Ordering::Release);
        let doc = handle.action(FolderActionRequest::RefreshFacets).await;
        assert_eq!(doc.journal_lists, Some(false));
        assert_eq!(transport.cap_calls.load(Ordering::SeqCst), 1);

        // Switch journal to capable + photo-capable with a custom supported extension;
        // restart_setup clears caches; BeginSetup + Preview hydrates before classifying!
        *transport.cap.lock().unwrap() = Capability::Supported;
        *transport.photo_cap.lock().unwrap() = Capability::Supported;
        let mut custom_sup = SupportedList::default();
        custom_sup.note_extensions.insert("xnote".to_owned());
        *transport.supported.lock().unwrap() = Some(custom_sup);
        handle.restart_setup();
        settle_blocking().await;

        let setup_doc = handle
            .action(FolderActionRequest::BeginSetup {
                path: folder.to_string_lossy().into_owned(),
                overlap: None,
            })
            .await;
        assert_eq!(setup_doc.journal_lists, Some(true));
        assert_eq!(setup_doc.journal_lists_folder_photos, Some(true));
        let fid = setup_doc.folders[0].id.clone();

        let prev_doc = handle
            .action(FolderActionRequest::Preview {
                id: fid.clone(),
                span: Span::All,
            })
            .await;
        let preview = prev_doc.folders[0]
            .preview
            .as_ref()
            .expect("preview present");
        assert!(
            preview.notes >= 1,
            "custom supported extension xnote must be classified in Preview reply: {:?}",
            preview
        );

        // Negative twin: confirm 1 On folder -> >= 10 active scan cycles over 60 s.
        let _ = handle
            .action(FolderActionRequest::Confirm {
                id: fid.clone(),
                span: Span::All,
            })
            .await;
        settle_blocking().await;
        let active_before = paused_calls.load(Ordering::SeqCst);
        for _ in 0..12 {
            tokio::time::advance(Duration::from_secs(5)).await;
            settle_blocking().await;
        }
        assert!(
            paused_calls.load(Ordering::SeqCst) - active_before >= 10,
            "1 On folder should keep 5 s polling cadence, got delta {}",
            paused_calls.load(Ordering::SeqCst) - active_before
        );

        drop(handle);
        let _ = task.await;

        // Offline hydration check: paired + offline issues at most 1 capability probe (no double-dial).
        let state2 = temp.path().join("state2");
        let off_transport =
            IdleTestTransport::new(true, true, Capability::Unknown, Capability::Unknown);
        let (h2, w2) = start(
            state2,
            platform.clone(),
            Arc::clone(&off_transport),
            Arc::new(|| false),
            Arc::new(OverlapContext::default),
            None,
        );
        let t2 = tokio::spawn(w2);
        settle_blocking().await;
        let _ = h2.action(FolderActionRequest::RefreshFacets).await;
        assert!(off_transport.cap_calls.load(Ordering::SeqCst) <= 1);
        assert_eq!(off_transport.photo_cap_calls.load(Ordering::SeqCst), 0);
        assert_eq!(off_transport.supported_calls.load(Ordering::SeqCst), 0);
        drop(h2);
        let _ = t2.await;
    }

    #[tokio::test(start_paused = true)]
    async fn an_old_offline_reading_doesnt_stop_the_photo_question_once_the_journal_answers() {
        let temp = tempfile::tempdir().unwrap();
        let transport =
            IdleTestTransport::new(true, true, Capability::Supported, Capability::Supported);
        let platform = FakePlatform::new(1_795_689_610_000, 0, temp.path().to_path_buf());
        let (handle, worker) = start(
            temp.path().join("state"),
            platform,
            Arc::clone(&transport),
            Arc::new(|| false),
            Arc::new(OverlapContext::default),
            None,
        );
        let task = tokio::spawn(worker);
        settle_blocking().await;
        let doc = handle.action(FolderActionRequest::RefreshFacets).await;
        assert!(doc.offline);
        assert_eq!(doc.journal_lists_folder_photos, Some(true));
        drop(handle);
        let _ = task.await;
    }

    #[tokio::test(start_paused = true)]
    async fn off_folder_drains_retrying_cloud_release_and_undrainable_photo_turnoff_parks() {
        use std::time::{Duration, UNIX_EPOCH};
        let temp = tempfile::tempdir().unwrap();
        let state = temp.path().join("state");
        let home = temp.path().join("home");
        let folder = home.join("cloud");
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("doc.txt");
        write_settled(&file, b"hello cloud");
        fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(UNIX_EPOCH + Duration::from_secs(1_789_000_000))
            .unwrap();

        let platform = FakePlatform::new(1_790_000_000_000, 0, home);
        let cloud_key = classify::normalize_path(&folder);
        platform.cloud_folders.lock().unwrap().insert(cloud_key);
        let file_key = classify::normalize_path(&file);
        platform
            .placeholders
            .lock()
            .unwrap()
            .insert(file_key.clone());
        platform
            .busy_releases
            .lock()
            .unwrap()
            .insert(file_key.clone());

        // Seed an Off folder with a pending_cloud_releases item and a pending_photo_turn_off.
        {
            let mut eng = Engine::open(state.clone(), platform.clone());
            eng.set_journal_lists_folder_photos(Some(true));
            let id = eng.begin_setup(&folder, None).unwrap();
            eng.set_downloads_from_cloud(&id, true);
            eng.set_photo_path(&id, true, false);
            eng.confirm_folder(&id, Span::All).unwrap();
            eng.scan_all_with_options(true, CloudDownloadPauseReason::None, None);
            let d = eng.next_delivery(false).expect("closed window delivery");
            eng.record_outcome(&d, DeliveryOutcome::Delivered);
            eng.turn_off_folder(&id);
            assert!(
                eng.has_active_work(false),
                "pending_cloud_releases must keep has_active_work(false) true"
            );
            assert!(!eng.pending_photo_turn_offs().is_empty());
        }

        // Pair to a journal where folder_photos is NotListed so pending_photo_turn_offs is undrainable.
        let transport =
            IdleTestTransport::new(true, false, Capability::Supported, Capability::NotListed);
        let paused_calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let paused_cb = Arc::clone(&paused_calls);
        let (handle, worker) = start(
            state,
            platform.clone(),
            Arc::clone(&transport),
            Arc::new(move || {
                paused_cb.fetch_add(1, Ordering::SeqCst);
                false
            }),
            Arc::new(OverlapContext::default),
            None,
        );
        let task = tokio::spawn(worker);
        // Wait for the initial publish + first active pass (which hits Busy on the cloud
        // release, setting retry_after_ms = +5 min, and caches photo_cap = NotListed) WITHOUT
        // sending any command that would preempt `drain_due_cloud_releases`.
        settle_blocking().await;
        // Now Pass 1 has completed `drain_due_cloud_releases`; CheckPath synchronizes to `wait()`.
        let _ = handle
            .check_path(folder.to_string_lossy().into_owned())
            .await;
        assert!(platform.released_paths.lock().unwrap().is_empty());

        // Clear Busy and advance platform clock past CLOUD_RELEASE_RETRY_MS (5 min): worker drains release!
        platform.busy_releases.lock().unwrap().clear();
        platform.ms.fetch_add(6 * 60 * 1000, Ordering::SeqCst);
        tokio::time::advance(Duration::from_secs(5)).await;
        settle_blocking().await;
        assert!(
            !platform.released_paths.lock().unwrap().is_empty(),
            "Off folder retrying pending_cloud_releases should drain once retry cooldown expires"
        );

        // Wait until the worker finishes `finish_cloud_release` and returns to `wait()`
        // (a CheckPath command can only be handled once the active pass has completed).
        let _ = handle
            .check_path(folder.to_string_lossy().into_owned())
            .await;
        settle_blocking().await;
        // Once cloud release drained and photo_cap == NotListed, worker must park (0 further turns over 60 s).
        let parked_count = paused_calls.load(Ordering::SeqCst);
        for _ in 0..12 {
            tokio::time::advance(Duration::from_secs(5)).await;
            settle_blocking().await;
        }
        assert_eq!(
            paused_calls.load(Ordering::SeqCst),
            parked_count,
            "after cloud release drains and folder_photos is NotListed, worker must park without 5 s spinning"
        );

        drop(handle);
        let _ = task.await;
    }

    fn write_sw_file(root: &Path, rel: &str, bytes: &[u8], mtime_ms: i64) {
        let path = root.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&path, bytes).unwrap();
        let at = std::time::UNIX_EPOCH + std::time::Duration::from_millis(mtime_ms as u64);
        let file = fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(at).unwrap();
    }

    fn minimal_sw_png() -> Vec<u8> {
        vec![
            137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1,
            8, 6, 0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 156, 99, 248, 207,
            192, 240, 31, 0, 5, 0, 1, 255, 137, 153, 61, 29, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66,
            96, 130,
        ]
    }

    #[test]
    fn software_packages_setup_preview_toggle_serialization_and_recheck_failure_clearing() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().to_path_buf();
        let root = tmp.path().join("MyWork");
        let state = tmp.path().join("state");
        let now_ms = 1_795_689_610_000i64;
        let t = now_ms - 60_000;

        write_sw_file(&root, "notes/todo.md", b"# todo\n", t);
        write_sw_file(
            &root,
            "app/node_modules/pkg/index.js",
            b"module.exports=1;",
            t,
        );
        write_sw_file(&root, "app/__pycache__/m.cpython-312.pyc", b"pyc", t);
        fs::create_dir_all(root.join("empty_app/node_modules")).unwrap();

        let platform = FakePlatform::new(now_ms, 0, home);
        let mut engine = Engine::open(state.clone(), platform.clone());
        let id = engine.begin_setup(&root, None).unwrap();

        let prev = engine.preview_folder(&id, Span::ThirtyDays).unwrap();
        assert_eq!(prev.total_items, 1);
        assert_eq!(prev.excluded_packages, vec!["app/node_modules".to_owned()]);
        assert_eq!(
            engine.folders()[0].excluded_packages,
            vec!["app/node_modules".to_owned()]
        );
        assert!(!engine.folders()[0].includes_software_packages());

        // Ledger omits default/false software-package fields when off.
        let ledger_json = fs::read_to_string(state.join("ledger.json")).unwrap();
        assert!(!ledger_json.contains("include_software_packages"));
        assert!(!ledger_json.contains("software_span_prefixes"));
        assert!(!ledger_json.contains("excluded_software_package"));

        // Turning ON includes package files and clears excluded_packages.
        assert!(engine.set_include_software_packages(&id, true));
        assert!(engine.folders()[0].excluded_packages.is_empty());
        assert!(!engine.folders()[0].software_packages_rechecking);
        let prev_on = engine.preview_folder(&id, Span::ThirtyDays).unwrap();
        assert_eq!(prev_on.total_items, 3);
        assert!(prev_on.excluded_packages.is_empty());

        // Turning OFF sets software_packages_rechecking until preview finishes.
        assert!(engine.set_include_software_packages(&id, false));
        assert!(engine.folders()[0].software_packages_rechecking);
        let prev_off = engine.preview_folder(&id, Span::ThirtyDays).unwrap();
        assert!(!engine.folders()[0].software_packages_rechecking);
        assert_eq!(
            prev_off.excluded_packages,
            vec!["app/node_modules".to_owned()]
        );

        // Failed preview clears software_packages_rechecking so it never strands true.
        assert!(engine.set_include_software_packages(&id, true));
        assert!(engine.set_include_software_packages(&id, false));
        assert!(engine.folders()[0].software_packages_rechecking);
        fs::remove_dir_all(&root).unwrap();
        let prev_fail = engine.preview_folder(&id, Span::ThirtyDays).unwrap();
        assert!(prev_fail.failed);
        assert!(!engine.folders()[0].software_packages_rechecking);

        // Deserializing pre-change ledger.json bytes without new fields defaults cleanly.
        let legacy_dir = tmp.path().join("legacy_state");
        fs::create_dir_all(&legacy_dir).unwrap();
        let legacy_root = tmp.path().join("LegacyFolder");
        fs::create_dir_all(&legacy_root).unwrap();
        let legacy_json = serde_json::json!({
            "v": 1,
            "folders": [{
                "id": "legacy-12345678",
                "path": legacy_root,
                "name": "LegacyFolder",
                "label": "LegacyFolder",
                "mode": "on",
                "returning": true,
                "kinds": { "notes": true, "documents": true, "transcripts": true, "screenshots": true, "photos": true, "other": true },
                "files": {
                    "notes/a.md": {
                        "rel_path": "notes/a.md",
                        "size_bytes": 5,
                        "mtime_ns": 1000,
                        "kind": "note",
                        "delivery": "content",
                        "delivered_to_journal": true
                    }
                },
                "pending": []
            }]
        });
        fs::write(
            legacy_dir.join("ledger.json"),
            serde_json::to_vec_pretty(&legacy_json).unwrap(),
        )
        .unwrap();
        let legacy_eng = Engine::open(legacy_dir, platform);
        assert_eq!(legacy_eng.folders().len(), 1);
        assert!(!legacy_eng.folders()[0].includes_software_packages());
        assert!(legacy_eng.folders()[0].excluded_packages.is_empty());
        assert!(!legacy_eng.folders()[0].files["notes/a.md"].excluded_software_package);
    }

    #[test]
    fn software_packages_upgrade_zero_removed_both_phases_and_gc_twins() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().to_path_buf();
        let root = tmp.path().join("UpgradeProj");
        let state = tmp.path().join("state");
        fs::create_dir_all(&state).unwrap();
        let now_ms = 1_795_689_610_000i64;
        let t = now_ms - 10 * 60_000;

        // Phase-A board core (boards.txt + platform.txt markers)
        write_sw_file(&root, "hardware/vendor/board-a/boards.txt", b"b", t);
        write_sw_file(&root, "hardware/vendor/board-a/platform.txt", b"p", t);
        write_sw_file(&root, "hardware/vendor/board-a/cores/a.c", b"c", t);
        write_sw_file(&root, "hardware/vendor/board-a/variants/b.h", b"h", t);

        // Phase-B-only board core (cores/ + variants/, >= 30 files, NO .txt markers)
        for i in 0..16 {
            write_sw_file(
                &root,
                &format!("hardware/vendor/board-b/cores/c{i:02}.c"),
                b"int x;",
                t,
            );
            write_sw_file(
                &root,
                &format!("hardware/vendor/board-b/variants/v{i:02}.h"),
                b"int y;",
                t,
            );
        }

        // Owner files outside (one stays, one deleted from disk)
        write_sw_file(&root, "sketch/my-note.md", b"# my note\n", t);

        let canonical_root = classify::normalize_path(&root);
        let seed = serde_json::json!({
            "v": 1,
            "folders": [{
                "id": "upgrade-12345678",
                "path": canonical_root,
                "name": "UpgradeProj",
                "label": "UpgradeProj",
                "mode": "on",
                "returning": true,
                "folder_seen": true,
                "kinds": { "notes": true, "documents": true, "transcripts": true, "screenshots": true, "photos": true, "other": true },
                "files": {
                    "hardware/vendor/board-a/cores/a.c": {
                        "rel_path": "hardware/vendor/board-a/cores/a.c",
                        "size_bytes": 1,
                        "mtime_ns": i128::from(t) * 1_000_000,
                        "kind": "other",
                        "delivery": "metadata_only",
                        "delivered_to_journal": true
                    },
                    "hardware/vendor/board-b/cores/c00.c": {
                        "rel_path": "hardware/vendor/board-b/cores/c00.c",
                        "size_bytes": 6,
                        "mtime_ns": i128::from(t) * 1_000_000,
                        "kind": "other",
                        "delivery": "metadata_only",
                        "delivered_to_journal": true
                    },
                    "sketch/my-note.md": {
                        "rel_path": "sketch/my-note.md",
                        "size_bytes": 10,
                        "mtime_ns": i128::from(t) * 1_000_000,
                        "kind": "note",
                        "delivery": "content",
                        "delivered_to_journal": true
                    },
                    "sketch/deleted.md": {
                        "rel_path": "sketch/deleted.md",
                        "size_bytes": 10,
                        "mtime_ns": i128::from(t) * 1_000_000,
                        "kind": "note",
                        "delivery": "content",
                        "delivered_to_journal": true
                    }
                },
                "pending": [
                    {
                        "id": "ev-a",
                        "rel_path": "hardware/vendor/board-a/cores/a.c",
                        "verb": "edited",
                        "kind": "other",
                        "delivery": "metadata_only",
                        "event_ms": t,
                        "observed_ms": t,
                        "offset_s": 0,
                        "window": { "day": "2026-11-26", "segment": "0000" },
                        "window_end_ms": t + 300_000,
                        "metadata": { "size_bytes": 1, "modified_ms": t }
                    },
                    {
                        "id": "ev-b",
                        "rel_path": "hardware/vendor/board-b/cores/c00.c",
                        "verb": "edited",
                        "kind": "other",
                        "delivery": "metadata_only",
                        "event_ms": t,
                        "observed_ms": t,
                        "offset_s": 0,
                        "window": { "day": "2026-11-26", "segment": "0000" },
                        "window_end_ms": t + 300_000,
                        "metadata": { "size_bytes": 6, "modified_ms": t }
                    }
                ]
            }]
        });
        fs::write(
            state.join("ledger.json"),
            serde_json::to_vec_pretty(&seed).unwrap(),
        )
        .unwrap();

        let platform = FakePlatform::new(now_ms, 0, home);
        let mut engine = Engine::open(state, platform.clone());
        engine.scan_all();

        let folder = &engine.folders()[0];
        let removed: Vec<&str> = folder
            .pending
            .iter()
            .filter(|e| e.verb == ActivityVerb::Removed)
            .map(|e| e.rel_path.as_str())
            .collect();
        assert_eq!(removed, vec!["sketch/deleted.md"]);
        assert!(
            !folder
                .pending
                .iter()
                .any(|e| e.rel_path.starts_with("hardware/vendor/"))
        );
        assert_eq!(
            folder.excluded_packages,
            vec![
                "hardware/vendor/board-a".to_owned(),
                "hardware/vendor/board-b".to_owned(),
            ]
        );
        assert!(folder.files["hardware/vendor/board-a/cores/a.c"].excluded_software_package);
        assert!(folder.files["hardware/vendor/board-b/cores/c00.c"].excluded_software_package);

        // GC negative twin: unreadable parent dir (`complete == false`) preserves retired records.
        platform.set_reparse_error(&root.join("hardware"), true);
        engine.scan_all();
        assert!(!engine.folders()[0].last_walk_complete);
        assert!(
            engine.folders()[0]
                .files
                .contains_key("hardware/vendor/board-a/cores/a.c")
        );
        assert!(
            engine.folders()[0]
                .files
                .contains_key("hardware/vendor/board-b/cores/c00.c")
        );
        assert_eq!(
            engine.folders()[0].excluded_packages,
            vec![
                "hardware/vendor/board-a".to_owned(),
                "hardware/vendor/board-b".to_owned(),
            ]
        );
        platform.set_reparse_error(&root.join("hardware"), false);

        // GC positive twin: delete both packages on disk while OFF -> zero removed, records reclaimed.
        fs::remove_dir_all(root.join("hardware/vendor/board-a")).unwrap();
        fs::remove_dir_all(root.join("hardware/vendor/board-b")).unwrap();
        engine.scan_all();
        let folder = &engine.folders()[0];
        assert!(folder.last_walk_complete);
        assert!(
            !folder
                .files
                .contains_key("hardware/vendor/board-a/cores/a.c")
        );
        assert!(
            !folder
                .files
                .contains_key("hardware/vendor/board-b/cores/c00.c")
        );
        assert!(
            !folder
                .pending
                .iter()
                .any(|e| e.rel_path.starts_with("hardware/vendor/"))
        );
    }

    #[test]
    fn software_packages_on_off_on_zero_duplicates_note_diff_revision_cancel_and_returning_confirm()
    {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().to_path_buf();
        let root = tmp.path().join("RoundTrip");
        let state = tmp.path().join("state");
        let mut now_ms = 1_795_689_610_000i64;
        let t0 = now_ms - 10 * 60_000;

        write_sw_file(&root, "pkg/boards.txt", b"b", t0);
        write_sw_file(&root, "pkg/platform.txt", b"p", t0);
        write_sw_file(&root, "pkg/cores/a.c", b"v1", t0);
        write_sw_file(&root, "pkg/variants/b.h", b"h", t0);
        write_sw_file(&root, "pkg/readme.md", b"line1\n", t0);
        write_sw_file(&root, "pkg/guide.pdf", b"%PDF-1.4 v1", t0);

        let platform = FakePlatform::new(now_ms, 0, home);
        let mut engine = Engine::open(state, platform.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        assert!(engine.set_include_software_packages(&id, true));
        engine.confirm_folder(&id, Span::All).unwrap();

        // Deliver initial batch.
        now_ms += 10 * 60_000;
        platform.ms.store(now_ms, Ordering::SeqCst);
        while let Some(del) = engine.next_delivery(false) {
            engine.record_outcome(&del, DeliveryOutcome::Delivered);
        }

        // Edit details-only file and deliver it as `edited`, and arm 1-hour revision on guide.pdf.
        let t2 = now_ms - 10_000;
        write_sw_file(&root, "pkg/cores/a.c", b"v2-edited", t2);
        write_sw_file(&root, "pkg/guide.pdf", b"%PDF-1.4 v2-rev", t2);
        engine.scan_all();
        assert!(
            engine.folders()[0].files["pkg/guide.pdf"]
                .pending_revision_save_ms
                .is_some()
        );
        now_ms += 10 * 60_000;
        platform.ms.store(now_ms, Ordering::SeqCst);
        while let Some(del) = engine.next_delivery(false) {
            engine.record_outcome(&del, DeliveryOutcome::Delivered);
        }

        // Turn OFF -> scan -> zero removed, revision cancelled even after > 1 hour.
        assert!(engine.set_include_software_packages(&id, false));
        engine.scan_all();
        assert!(engine.folders()[0].pending.is_empty());
        assert!(
            engine.folders()[0].files["pkg/guide.pdf"]
                .pending_revision_save_ms
                .is_none()
        );
        assert!(engine.folders()[0].files["pkg/cores/a.c"].excluded_software_package);

        now_ms += 90 * 60_000;
        platform.ms.store(now_ms, Ordering::SeqCst);
        engine.scan_all();
        assert!(engine.folders()[0].pending.is_empty());

        // Edit pkg/readme.md while OFF, leave pkg/cores/a.c unchanged.
        write_sw_file(&root, "pkg/readme.md", b"line1\nline2\n", now_ms - 10_000);
        engine.scan_all();
        assert!(engine.folders()[0].pending.is_empty());

        // Turn ON -> scan -> zero duplicate for pkg/cores/a.c, net edit for pkg/readme.md.
        assert!(engine.set_include_software_packages(&id, true));
        engine.scan_all();
        let pending = &engine.folders()[0].pending;
        assert!(!pending.iter().any(|e| e.rel_path == "pkg/cores/a.c"));
        let readme_ev = pending
            .iter()
            .find(|e| e.rel_path == "pkg/readme.md")
            .expect("edited note should queue");
        assert_eq!(readme_ev.verb, ActivityVerb::Edited);

        // Deliver, turn folder OFF -> returning setup with include_software_packages = true ->
        // previously delivered package files skipped in preview & confirm, subsequent edit queues.
        now_ms += 10 * 60_000;
        platform.ms.store(now_ms, Ordering::SeqCst);
        while let Some(del) = engine.next_delivery(false) {
            engine.record_outcome(&del, DeliveryOutcome::Delivered);
        }
        assert!(engine.set_include_software_packages(&id, false));
        engine.scan_all();
        assert!(engine.turn_off_folder(&id));
        assert!(engine.turn_on_folder(&id));
        assert!(engine.set_include_software_packages(&id, true));
        let prev = engine.preview_folder(&id, Span::All).unwrap();
        assert_eq!(prev.total_items, 0);
        engine.confirm_folder(&id, Span::All).unwrap();
        assert!(engine.folders()[0].pending.is_empty());
        assert!(!engine.folders()[0].files["pkg/cores/a.c"].excluded_software_package);

        now_ms += 10_000;
        platform.ms.store(now_ms, Ordering::SeqCst);
        write_sw_file(&root, "pkg/cores/a.c", b"v3-after-return", now_ms - 5_000);
        engine.scan_all();
        assert!(
            engine.folders()[0]
                .pending
                .iter()
                .any(|e| e.rel_path == "pkg/cores/a.c")
        );
    }

    #[test]
    fn software_packages_off_to_on_span_kinds_arrival_unsettled_yield_paused_and_late_package() {
        const DAY_MS: i64 = 86_400_000;
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().to_path_buf();
        let root = tmp.path().join("SpanProj");
        let state = tmp.path().join("state");
        let now_ms = 1_795_689_610_000i64;
        let old_ms = now_ms - 60 * DAY_MS;
        let recent_ms = now_ms - 5 * DAY_MS;

        write_sw_file(&root, "owner.md", b"# owner\n", recent_ms);
        write_sw_file(&root, "pkg/boards.txt", b"b", recent_ms);
        write_sw_file(&root, "pkg/platform.txt", b"p", recent_ms);
        write_sw_file(&root, "pkg/cores/a.c", b"c", recent_ms);
        write_sw_file(&root, "pkg/variants/b.h", b"h", recent_ms);
        write_sw_file(&root, "pkg/old.md", b"# old\n", old_ms);
        write_sw_file(&root, "pkg/recent.md", b"# recent\n", recent_ms);
        write_sw_file(&root, "pkg/doc.pdf", b"%PDF-1.4", recent_ms);
        write_sw_file(&root, "pkg/fresh.md", b"# unsettled\n", now_ms - 500);
        write_sw_file(&root, "sibling/s.md", b"# sib\n", recent_ms);

        let platform = FakePlatform::new(now_ms, 0, home);
        let mut engine = Engine::open(state, platform.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        assert!(engine.set_kinds(
            &id,
            FolderKinds {
                notes: true,
                documents: false,
                transcripts: false,
                screenshots: false,
                photos: false,
                other: true,
            },
        ));
        engine.confirm_folder(&id, Span::ThirtyDays).unwrap();
        assert!(engine.folders()[0].last_walk_complete);

        // Make unrelated sibling dir unreachable (`complete == false`), copy old file outside, flip ON.
        platform.set_reparse_error(&root.join("sibling"), true);
        write_sw_file(&root, "copied_in.md", b"# copied\n", old_ms);
        assert!(engine.set_include_software_packages(&id, true));
        engine.scan_all();

        let folder = &engine.folders()[0];
        assert!(folder.files["pkg/old.md"].excluded_before_span);
        assert!(!folder.pending.iter().any(|e| e.rel_path == "pkg/old.md"));
        let doc_ev = folder
            .pending
            .iter()
            .find(|e| e.rel_path == "pkg/doc.pdf")
            .expect("pdf falls back to metadata-only when documents=false, other=true");
        assert_eq!(doc_ev.delivery, DeliveryMode::MetadataOnly);
        let recent_ev = folder
            .pending
            .iter()
            .find(|e| e.rel_path == "pkg/recent.md")
            .unwrap();
        assert_eq!(recent_ev.already_there, Some(true));
        assert_eq!(recent_ev.event_ms, recent_ms);
        let outside_ev = folder
            .pending
            .iter()
            .find(|e| e.rel_path == "copied_in.md")
            .unwrap();
        assert_eq!(outside_ev.already_there, Some(false));
        assert_eq!(outside_ev.event_ms, now_ms);
        // Unsettled pkg/fresh.md keeps `pkg` in software_span_prefixes & inventory.outside.
        assert!(folder.software_span_prefixes.contains("pkg"));
        assert!(folder.inventory.has_outside_ci("pkg"));

        // Advance past SETTLE_MS -> pkg/fresh.md settles with already_there=true and `pkg` clears
        // even though unrelated `sibling` is still unreadable.
        let settle_now = now_ms + 5_000;
        platform.ms.store(settle_now, Ordering::SeqCst);
        engine.scan_all();
        let folder = &engine.folders()[0];
        let fresh_ev = folder
            .pending
            .iter()
            .find(|e| e.rel_path == "pkg/fresh.md")
            .unwrap();
        assert_eq!(fresh_ev.already_there, Some(true));
        assert_eq!(fresh_ev.event_ms, now_ms - 500);
        assert!(!folder.software_span_prefixes.contains("pkg"));
        assert!(!folder.inventory.has_outside_ci("pkg"));
        platform.set_reparse_error(&root.join("sibling"), false);

        // Mid-scan `is_stopped` yield retention: flip OFF -> add second old package file -> flip ON ->
        // interrupt mid-remaining_new via `on_open` -> `pkg2` stays in software_span_prefixes & outside!
        assert!(engine.set_include_software_packages(&id, false));
        write_sw_file(&root, "pkg2/boards.txt", b"b", recent_ms);
        write_sw_file(&root, "pkg2/platform.txt", b"p", recent_ms);
        write_sw_file(&root, "pkg2/cores/a.c", b"c", recent_ms);
        write_sw_file(&root, "pkg2/variants/b.h", b"h", recent_ms);
        write_sw_file(&root, "pkg2/a.md", b"# a\n", recent_ms);
        write_sw_file(&root, "pkg2/z_old.md", b"# z old\n", old_ms);
        engine.scan_all();
        assert!(
            engine.folders()[0]
                .excluded_packages
                .contains(&"pkg2".to_owned())
        );
        assert!(engine.set_include_software_packages(&id, true));

        use std::sync::atomic::AtomicBool;
        let stop = Arc::new(AtomicBool::new(false));
        let stop_hook = Arc::clone(&stop);
        *platform.on_open.lock().unwrap() = Some(Box::new(move || {
            stop_hook.store(true, Ordering::Release);
        }));
        engine.scan_all_with_options(false, CloudDownloadPauseReason::None, Some(&stop));
        *platform.on_open.lock().unwrap() = None;
        assert!(
            engine.folders()[0].software_span_prefixes.contains("pkg2"),
            "is_stopped yield must retain pkg2 in software_span_prefixes"
        );
        assert!(engine.folders()[0].inventory.has_outside_ci("pkg2"));

        // Resume full scan -> z_old.md still gated by span_from_ms and pkg2 clears cleanly.
        engine.scan_all();
        assert!(engine.folders()[0].files["pkg2/z_old.md"].excluded_before_span);
        assert!(!engine.folders()[0].software_span_prefixes.contains("pkg2"));

        // Paused folder parity: flipping OFF/ON runs local scan/retirement with 0 uploads and 0 cloud fetches.
        engine.set_downloads_from_cloud(&id, true);
        let _ = platform.take_fetched();
        assert!(engine.pause_folder(&id));
        assert!(engine.set_include_software_packages(&id, false));
        engine.scan_all();
        assert!(
            engine.folders()[0]
                .excluded_packages
                .contains(&"pkg".to_owned())
        );
        assert!(engine.next_delivery(false).is_none());
        assert!(platform.take_fetched().is_empty());

        // Paused OFF -> ON with downloads_from_cloud == true: old file excluded_before_span,
        // recent settled file queued with already_there == Some(true) + own modified date,
        // cloud placeholder inside pkg/ triggers 0 fetches while paused, and 0 uploads until resumed.
        write_sw_file(&root, "pkg/paused_old.md", b"# paused old\n", old_ms);
        write_sw_file(
            &root,
            "pkg/paused_recent.md",
            b"# paused recent\n",
            recent_ms,
        );
        write_sw_file(&root, "pkg/paused_cloud.md", b"# paused cloud\n", recent_ms);
        platform.set_placeholder(&root.join("pkg/paused_cloud.md"), true);
        assert!(engine.set_include_software_packages(&id, true));
        engine.scan_all();
        assert!(
            engine.folders()[0].files["pkg/paused_old.md"].excluded_before_span,
            "paused OFF->ON must still enforce span_from_ms"
        );
        let paused_recent = engine.folders()[0]
            .pending
            .iter()
            .find(|ev| ev.rel_path == "pkg/paused_recent.md")
            .expect("paused OFF->ON must queue recent settled package file locally");
        assert_eq!(paused_recent.already_there, Some(true));
        assert_eq!(paused_recent.event_ms, recent_ms);
        assert!(
            engine.next_delivery(false).is_none(),
            "paused folder must emit 0 uploads on OFF->ON"
        );
        assert!(
            platform.take_fetched().is_empty(),
            "paused folder must trigger 0 cloud fetches even when downloads_from_cloud == true"
        );

        // Flip back OFF while still paused, then resume and verify late package exclusion.
        assert!(engine.set_include_software_packages(&id, false));
        engine.scan_all();
        assert!(engine.resume_folder(&id));
        write_sw_file(
            &root,
            "late/node_modules/a.js",
            b"export {};",
            settle_now - 5_000,
        );
        engine.scan_all();
        let folder = &engine.folders()[0];
        assert!(
            folder
                .excluded_packages
                .contains(&"late/node_modules".to_owned())
        );
        assert!(
            !folder
                .pending
                .iter()
                .any(|e| e.rel_path.starts_with("late/node_modules/"))
        );
        assert!(folder.attention.is_none());
    }

    #[test]
    fn software_packages_photo_path_off_to_on_none_and_30d_restart_timeout() {
        use solstone_folder_sync::photo_contract::{
            CollectionRangeEstimate, FolderPhotoUpgradeState, PhotoCollectionCounts,
            PhotoCollectionRef, PhotoCollectionState, PhotoCollectionStatus,
        };
        use solstone_folder_sync::photo_metadata::{ExtractedPhotoMetadata, StillFormat};
        use solstone_folder_sync::photo_sync::{PhotoEdgeMetadataResult, PhotoMetadataProbeResult};
        use std::collections::BTreeMap;

        const DAY_MS: i64 = 86_400_000;
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().to_path_buf();
        let root = tmp.path().join("PhotoProj");
        let state = tmp.path().join("state");
        let now_ms = 1_795_689_610_000i64;
        let old_ms = now_ms - 10 * DAY_MS;

        write_sw_file(&root, "pkg/boards.txt", b"a", old_ms);
        write_sw_file(&root, "pkg/platform.txt", b"b", old_ms);
        write_sw_file(&root, "pkg/cores/a.c", b"c", old_ms);
        write_sw_file(&root, "pkg/variants/b.h", b"d", old_ms);
        write_sw_file(&root, "pkg/icon.png", &minimal_sw_png(), old_ms);
        write_sw_file(&root, "pkg/icon2.png", &minimal_sw_png(), old_ms);
        write_sw_file(&root, "outside.png", &minimal_sw_png(), old_ms);

        // Opting into photo path while OFF must not walk excluded packages.
        let opt_in_platform = FakePlatform::new(now_ms, 0, home.clone());
        let opt_in = walk_existing_files_for_opt_in_with_options(&root, &*opt_in_platform, false);
        assert!(opt_in.files.iter().any(|e| e.rel_path == "outside.png"));
        assert!(!opt_in.files.iter().any(|e| e.rel_path.starts_with("pkg/")));

        let platform = FakePlatform::new(now_ms, 0, home);
        let mut engine = Engine::open(state.clone(), platform.clone());
        engine.set_journal_lists_folder_photos(Some(true));
        let id = engine.begin_setup(&root, None).unwrap();
        engine.confirm_folder(&id, Span::All).unwrap();
        engine.run_pending_photo_probes();

        let base_status = |opted_in_history: bool| {
            let mut estimates = BTreeMap::new();
            estimates.insert(
                "30d".to_owned(),
                CollectionRangeEstimate {
                    photos: 1,
                    days: 1,
                    segments: 1,
                    thoughts: 1,
                    delta_photos: 1,
                    delta_days: 1,
                    delta_segments: 1,
                    delta_thoughts: 1,
                    covered: opted_in_history,
                    earliest_date: None,
                    left_out: 0,
                    left_out_reasons: BTreeMap::new(),
                },
            );
            PhotoCollectionStatus {
                contract_version: 1,
                collection: PhotoCollectionRef::Folder {
                    device_cid: "dev_1".to_owned(),
                    folder_id: id.clone(),
                },
                display_name: "PhotoProj".to_owned(),
                state: PhotoCollectionState::On,
                substate: "steady".to_owned(),
                interpretation: Some(FolderInterpretation::Mixed),
                keep_originals: false,
                selection_revision: Some("rev-1".to_owned()),
                attention: None,
                device_attention: Vec::new(),
                counts: PhotoCollectionCounts::default(),
                history_estimates: estimates,
                upgrade_state: FolderPhotoUpgradeState::SharedPhotoPathActive,
                recognized_export: None,
            }
        };

        assert!(engine.next_photo_full_scan(&id, "windows").is_some());
        engine.mark_photo_full_scan_completed(&id, base_status(false));

        // Case 1: range == "none" -> flipping ON holds pkg/icon.png in pre_opt_in_excluded
        // BEFORE plan_metadata_probes -> 0 probes and 0 scan/changes.
        assert!(engine.set_include_software_packages(&id, true));
        engine.scan_all_with_options(false, CloudDownloadPauseReason::None, None);
        let plans = engine.take_pending_photo_probes();
        assert_eq!(plans.len(), 1);
        assert!(
            !plans[0].probes.iter().any(|p| p.rel_path == "pkg/icon.png"),
            "range=none must emit 0 EXIF/header probes for uncovered package PNGs"
        );
        engine.apply_photo_probe_results(plans.into_iter().next().unwrap(), Vec::new());
        assert!(
            engine
                .photo_state(&id)
                .unwrap()
                .is_pre_opt_in_excluded("pkg/icon.png")
        );
        assert!(engine.next_photo_changes(&id).iter().all(|c| {
            c.added_or_updated
                .iter()
                .all(|u| u.relative_path != "pkg/icon.png")
        }));

        // Case 2: range == "30d" (persisted history_opted_in across restart with last_status == None).
        assert!(engine.set_include_software_packages(&id, false));
        engine.scan_all();
        engine.mark_photo_status_reported(&id, "authorized".to_owned(), None, base_status(true));
        let mut engine = Engine::open(state, platform);
        engine.set_journal_lists_folder_photos(Some(true));
        assert!(engine.photo_state(&id).unwrap().last_status.is_none());
        assert!(
            engine
                .photo_state(&id)
                .unwrap()
                .has_photo_history_opted_in()
        );

        // Flip ON -> take probe plan -> simulate partial probe pass (only pkg/icon.png returns,
        // pkg/icon2.png still pending) -> needs_full_scan is set from pkg/icon.png, yet
        // next_photo_full_scan MUST stay None while uncovered_software_prefixes is non-empty.
        assert!(engine.set_include_software_packages(&id, true));
        engine.scan_all_with_options(false, CloudDownloadPauseReason::None, None);
        let plan1 = engine
            .take_pending_photo_probes()
            .into_iter()
            .next()
            .unwrap();
        let icon1_probe = plan1
            .probes
            .iter()
            .find(|p| p.rel_path == "pkg/icon.png")
            .cloned()
            .expect("range=30d must plan probe for pkg/icon.png");
        assert!(
            plan1.probes.iter().any(|p| p.rel_path == "pkg/icon2.png"),
            "range=30d must also plan probe for pkg/icon2.png"
        );
        let icon1_res = PhotoMetadataProbeResult {
            request: icon1_probe,
            outcome: PhotoEdgeMetadataResult::Extracted(Box::new(ExtractedPhotoMetadata {
                format: Some(StillFormat::Png),
                width: Some(1),
                height: Some(1),
                ..ExtractedPhotoMetadata::default()
            })),
        };
        engine.apply_photo_probe_results(plan1, vec![icon1_res]);
        assert!(engine.photo_state(&id).unwrap().needs_full_scan);
        assert!(
            !engine
                .photo_state(&id)
                .unwrap()
                .uncovered_software_prefixes
                .is_empty(),
            "partial pass with pkg/icon2.png still unprobed must retain uncovered_software_prefixes"
        );
        assert!(
            engine.next_photo_full_scan(&id, "windows").is_none(),
            "next_photo_full_scan must stay blocked while uncovered_software_prefixes is non-empty"
        );
        assert!(engine.next_photo_changes(&id).iter().all(|c| {
            c.added_or_updated
                .iter()
                .all(|u| !u.relative_path.starts_with("pkg/"))
        }));

        // Complete the second probe -> uncovered_software_prefixes clears and full scan includes both.
        engine.scan_all_with_options(false, CloudDownloadPauseReason::None, None);
        let plan2 = engine
            .take_pending_photo_probes()
            .into_iter()
            .next()
            .unwrap();
        let icon2_probe = plan2
            .probes
            .iter()
            .find(|p| p.rel_path == "pkg/icon2.png")
            .cloned()
            .expect("second pass must plan probe for pkg/icon2.png");
        let icon2_res = PhotoMetadataProbeResult {
            request: icon2_probe,
            outcome: PhotoEdgeMetadataResult::Extracted(Box::new(ExtractedPhotoMetadata {
                format: Some(StillFormat::Png),
                width: Some(1),
                height: Some(1),
                ..ExtractedPhotoMetadata::default()
            })),
        };
        engine.apply_photo_probe_results(plan2, vec![icon2_res]);
        assert!(
            engine
                .photo_state(&id)
                .unwrap()
                .uncovered_software_prefixes
                .is_empty()
        );
        let (_start, batches, _finish) = engine
            .next_photo_full_scan(&id, "windows")
            .expect("full scan must fire once all uncovered package PNGs finish probing");
        let scanned_paths: BTreeSet<String> = batches
            .iter()
            .flat_map(|b| b.candidates.iter().map(|c| c.relative_path.clone()))
            .collect();
        assert!(scanned_paths.contains("pkg/icon.png"));
        assert!(scanned_paths.contains("pkg/icon2.png"));

        // Stale off-lock photo probe epoch discarded after ON -> OFF flip:
        // create a fresh pkg/icon3.png so stale_plan has a real pending probe,
        // flip OFF + scan, then deliver an Extracted probe result for stale_plan.
        write_sw_file(&root, "pkg/icon3.png", &minimal_sw_png(), now_ms - 10_000);
        engine.scan_all_with_options(false, CloudDownloadPauseReason::None, None);
        let stale_plan = engine
            .take_pending_photo_probes()
            .into_iter()
            .next()
            .unwrap();
        let icon3_probe = stale_plan
            .probes
            .iter()
            .find(|p| p.rel_path == "pkg/icon3.png")
            .cloned()
            .expect("stale plan must include pending probe for pkg/icon3.png");
        assert!(engine.set_include_software_packages(&id, false));
        engine.scan_all();
        assert!(
            !engine
                .photo_state(&id)
                .unwrap()
                .items
                .values()
                .any(|item| item.rel_path.starts_with("pkg/")),
            "flipping OFF must retire package photos from photo_state.items"
        );
        let stale_res = PhotoMetadataProbeResult {
            request: icon3_probe,
            outcome: PhotoEdgeMetadataResult::Extracted(Box::new(ExtractedPhotoMetadata {
                format: Some(StillFormat::Png),
                width: Some(1),
                height: Some(1),
                ..ExtractedPhotoMetadata::default()
            })),
        };
        engine.apply_photo_probe_results(stale_plan, vec![stale_res]);
        assert!(
            !engine
                .photo_state(&id)
                .unwrap()
                .items
                .values()
                .any(|item| item.rel_path == "pkg/icon3.png"),
            "stale photo probe plan from before ON->OFF must be discarded"
        );
    }

    #[test]
    fn software_packages_stage1_to_3_zero_probes_on_tier2_with_negative_twin_and_entry_errors() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().to_path_buf();
        let root = tmp.path().join("SdkProj");
        let state = tmp.path().join("state");
        let now_ms = 1_795_689_610_000i64;
        let t = now_ms - 60_000;

        // Tier-2 SDK (bin/ + lib/ + include/, >= 30 files, NO Tier-1 markers) with local PNG + placeholder.
        for i in 0..12 {
            write_sw_file(&root, &format!("sdk/bin/tool{i:02}"), b"exe", t);
            write_sw_file(&root, &format!("sdk/lib/lib{i:02}.lib"), b"lib", t);
            write_sw_file(&root, &format!("sdk/include/h{i:02}.h"), b"#pragma once", t);
        }
        write_sw_file(&root, "sdk/include/diagram.png", &minimal_sw_png(), t);
        write_sw_file(&root, "sdk/lib/cloud.bin", b"placeholder", t);

        let platform = FakePlatform::new(now_ms, 0, home);
        platform.set_placeholder(&root.join("sdk/lib/cloud.bin"), true);
        let mut engine = Engine::open(state, platform.clone());
        let id = engine.begin_setup(&root, None).unwrap();

        platform.reset_walk_probe_counts();
        engine.confirm_folder(&id, Span::All).unwrap();
        assert_eq!(
            engine.folders()[0].excluded_packages,
            vec!["sdk".to_owned()]
        );
        assert_eq!(platform.zone_read_count(), 0);
        assert_eq!(platform.content_screenshot_probe_count(), 0);
        assert!(!engine.folders()[0].is_cloud_folder);
        assert!(engine.folders()[0].files.is_empty());

        // Negative twin 1: add local PNG + cloud placeholder OUTSIDE sdk/ -> probes run only on owner files.
        write_sw_file(&root, "owner.png", &minimal_sw_png(), t);
        write_sw_file(&root, "owner_cloud.txt", b"cloud", t);
        platform.set_placeholder(&root.join("owner_cloud.txt"), true);
        platform.reset_walk_probe_counts();
        engine.scan_all();
        assert_eq!(platform.content_screenshot_probe_count(), 1);
        assert_eq!(platform.zone_read_count(), 1);
        assert!(engine.folders()[0].is_cloud_folder);

        // Negative twin 2: toggle ON -> probes inside sdk/ run.
        assert!(engine.set_include_software_packages(&id, true));
        platform.reset_walk_probe_counts();
        engine.scan_all();
        assert!(platform.content_screenshot_probe_count() >= 1);
        assert!(platform.zone_read_count() >= 36);

        // Per-entry reparse error inside candidate `node_modules` prevents partial classification
        // and records `node_modules` unreachable (`complete == false`).
        assert!(engine.set_include_software_packages(&id, false));
        write_sw_file(&root, "node_modules/a.js", b"1", t);
        platform.set_reparse_error(&root.join("node_modules/a.js"), true);
        engine.scan_all();
        assert!(!engine.folders()[0].last_walk_complete);
        assert!(
            !engine.folders()[0]
                .excluded_packages
                .contains(&"node_modules".to_owned())
        );
        platform.set_reparse_error(&root.join("node_modules/a.js"), false);
        engine.scan_all();
        assert!(
            engine.folders()[0]
                .excluded_packages
                .contains(&"node_modules".to_owned())
        );
    }

    #[test]
    fn software_packages_preserved_tier2_with_blocked_subdir_never_leaks_files_or_photos() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().to_path_buf();
        let root = tmp.path().join("BlockedSdk");
        let state = tmp.path().join("state");
        let now_ms = 1_795_689_610_000i64;
        let t = now_ms - 600_000;

        // Tier-2 SDK (bin/ + lib/ + include/, >= 30 files, no Tier-1 markers) + PNG + owner note.
        for i in 0..12 {
            write_sw_file(&root, &format!("sdk/bin/tool{i:02}"), b"exe", t);
            write_sw_file(&root, &format!("sdk/lib/lib{i:02}.lib"), b"lib", t);
            write_sw_file(&root, &format!("sdk/include/h{i:02}.h"), b"#pragma once", t);
        }
        write_sw_file(&root, "sdk/include/diagram.png", &minimal_sw_png(), t);
        write_sw_file(&root, "owner.md", b"# owner\n", t);

        let platform = FakePlatform::new(now_ms, 0, home);
        let mut engine = Engine::open(state, platform.clone());
        engine.set_journal_lists_folder_photos(Some(true));
        let id = engine.begin_setup(&root, None).unwrap();

        // Start ON so sdk/bin/tool00 is delivered, then flip OFF so sdk is retired & excluded.
        assert!(engine.set_include_software_packages(&id, true));
        engine.confirm_folder(&id, Span::All).unwrap();
        engine.run_pending_photo_probes();
        platform.advance_ms(600_000);
        while let Some(d) = engine.next_delivery(false) {
            engine.record_outcome(&d, DeliveryOutcome::Delivered);
        }
        assert!(engine.folders()[0].files["sdk/bin/tool00"].delivered_to_journal);

        assert!(engine.set_include_software_packages(&id, false));
        engine.scan_all();
        engine.run_pending_photo_probes();
        assert_eq!(
            engine.folders()[0].excluded_packages,
            vec!["sdk".to_owned()]
        );
        assert!(engine.folders()[0].files["sdk/bin/tool00"].excluded_software_package);

        // Add a brand-new readable file inside sdk/include/ and mark sdk/lib as a cloud-placeholder
        // dir scanned under MeteredNetwork (allow_cloud_dir_list == false) so sdk/lib enters
        // unreachable_prefixes and Stage 2 skips "sdk".
        write_sw_file(&root, "sdk/include/new_header.h", b"// new\n", t + 10_000);
        platform.set_placeholder(&root.join("sdk/lib"), true);
        engine.scan_all_with_options(false, CloudDownloadPauseReason::MeteredNetwork, None);
        engine.run_pending_photo_probes();

        let folder = &engine.folders()[0];
        assert_eq!(
            folder.excluded_packages,
            vec!["sdk".to_owned()],
            "sdk must remain preserved in excluded_packages while sdk/lib is cloud-deferred"
        );
        assert!(
            folder.files["sdk/bin/tool00"].excluded_software_package,
            "delivered sdk file must keep excluded_software_package == true"
        );
        assert!(
            !folder
                .pending
                .iter()
                .any(|ev| ev.rel_path.starts_with("sdk/")),
            "readable sibling files under preserved sdk must never leak into pending"
        );
        assert!(
            !engine
                .photo_state(&id)
                .unwrap()
                .items
                .values()
                .any(|item| item.rel_path.starts_with("sdk/")),
            "readable images under preserved sdk must never leak into photo_state.items"
        );
    }

    #[test]
    fn inspect_inventory_depth_isolation_and_fail_closed_schema_drift() {
        use serde::Serialize;
        use solstone_folder_sync::arrival::{Arrival, Inventory};

        let mut inv = Inventory::default();
        let fp_empty = engine::inspect_inventory(&inv).expect("empty inventory inspects");
        assert_eq!(fp_empty.through, None);

        // Complete walk sets through = Some(1000); structural digest must change on None -> Some.
        let empty = BTreeSet::new();
        inv.finish(1_000, true, &empty, &empty, |_| false);
        let fp1 = engine::inspect_inventory(&inv).expect("complete inventory inspects");
        assert_eq!(fp1.through, Some(1_000));
        assert_ne!(fp1.structural_digest, fp_empty.structural_digest);

        // Pure through advance preserves structural_digest identically.
        inv.finish(2_000, true, &empty, &empty, |_| false);
        let fp2 = engine::inspect_inventory(&inv).expect("advanced inventory inspects");
        assert_eq!(fp2.through, Some(2_000));
        assert_eq!(fp2.structural_digest, fp1.structural_digest);

        // A file literally named "through" in skipped, settling, or outside must NEVER
        // corrupt top-level `through` and MUST change `structural_digest`.
        let mut with_skipped = inv.clone();
        with_skipped.skipped("through");
        let fp_sk = engine::inspect_inventory(&with_skipped).unwrap();
        assert_eq!(fp_sk.through, Some(2_000));
        assert_ne!(fp_sk.structural_digest, fp2.structural_digest);

        let mut with_settling = inv.clone();
        with_settling.defer(
            "through",
            Arrival {
                already_there: Some(false),
                at_ms: 2_000,
            },
        );
        let fp_st = engine::inspect_inventory(&with_settling).unwrap();
        assert_eq!(fp_st.through, Some(2_000));
        assert_ne!(fp_st.structural_digest, fp2.structural_digest);

        let mut with_outside = inv.clone();
        let outside = BTreeSet::from(["through".to_owned()]);
        with_outside.finish(2_000, true, &outside, &empty, |_| false);
        let fp_out = engine::inspect_inventory(&with_outside).unwrap();
        assert_eq!(fp_out.through, Some(2_000));
        assert_ne!(fp_out.structural_digest, fp2.structural_digest);

        // Schema drift: missing top-level "through" or wrong-typed "through" fails closed.
        #[derive(Serialize)]
        struct MissingThrough {
            skipped: Vec<String>,
        }
        assert!(engine::inspect_inventory_value(&MissingThrough { skipped: vec![] }).is_err());

        #[derive(Serialize)]
        struct WrongThroughType {
            through: Option<String>,
        }
        assert!(
            engine::inspect_inventory_value(&WrongThroughType {
                through: Some("1000".to_owned()),
            })
            .is_err()
        );
    }

    #[test]
    fn deferred_inventory_through_skips_idle_rewrites_checkpoints_and_persists_structural_changes()
    {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("Watched");
        let state = tmp.path().join("state");
        fs::create_dir_all(&root).unwrap();
        let t0 = 1_795_689_610_000i64;
        let platform = FakePlatform::new(t0, 0, tmp.path().to_path_buf());

        let write_at = |name: &str, body: &[u8], ms: i64| {
            let p = root.join(name);
            if let Some(parent) = p.parent() {
                fs::create_dir_all(parent).unwrap();
            }
            fs::write(&p, body).unwrap();
            let at = std::time::UNIX_EPOCH + std::time::Duration::from_millis(ms as u64);
            fs::File::options()
                .write(true)
                .open(p)
                .unwrap()
                .set_modified(at)
                .unwrap();
        };

        write_at("existing.md", b"hello\n", t0 - 60_000);
        let mut engine = Engine::open(state.clone(), platform.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        engine.confirm_folder(&id, Span::All).unwrap();
        // Settle initial state & deliver pending.
        platform.advance_ms(310_000);
        while let Some(d) = engine.next_delivery(false) {
            engine.record_outcome(&d, DeliveryOutcome::Delivered);
        }
        engine.scan_all();
        let ledger_path = state.join("ledger.json");
        let baseline_bytes = fs::read(&ledger_path).unwrap();
        let scan0_ms = platform.now_ms();

        // 10 consecutive clock-advancing idle scans within < 15 minutes must NOT rewrite ledger.json.
        for _ in 0..10 {
            platform.advance_ms(5_000);
            engine.scan_all();
            assert!(!engine.owes_a_retry());
            assert_eq!(
                fs::read(&ledger_path).unwrap(),
                baseline_bytes,
                "idle scan with only inventory.through advancing must not rewrite ledger.json"
            );
        }
        let scan10_ms = platform.now_ms();
        assert!(scan10_ms > scan0_ms);

        // In-memory inventory.through DID advance: a file copied in with mtime between scan0 and scan10
        // gets at_ms == now_ms (proving in-memory sight_ci parity).
        let mid_mtime = scan0_ms + 15_000;
        let in_mem_sight = engine.folders()[0].inventory.sight_ci(
            "copied.bin",
            mid_mtime,
            scan10_ms + 5_000,
            false,
        );
        assert_eq!(in_mem_sight.already_there, Some(false));
        assert_eq!(in_mem_sight.at_ms, scan10_ms + 5_000);

        // Advancing >= 15 minutes triggers a checkpoint write.
        platform.advance_ms(INVENTORY_THROUGH_CHECKPOINT_MS);
        engine.scan_all();
        let checkpoint_bytes = fs::read(&ledger_path).unwrap();
        assert_ne!(checkpoint_bytes, baseline_bytes);

        // Backward system clock step (now_ms < persisted_through) persists immediately.
        platform.ms.fetch_sub(60_000, Ordering::SeqCst);
        engine.scan_all();
        let backward_bytes = fs::read(&ledger_path).unwrap();
        assert_ne!(backward_bytes, checkpoint_bytes);

        // Isolated structural changes persist immediately within < 15 minutes:
        // (a) settling: brand-new file with recent mtime enters inventory.settling.
        platform.advance_ms(5_000);
        let settle_t = platform.now_ms();
        write_at("fresh.md", b"brand new\n", settle_t);
        engine.scan_all();
        let after_settling = fs::read(&ledger_path).unwrap();
        assert_ne!(after_settling, backward_bytes);
        // Settle and deliver fresh.md so skipped/outside tests start clean.
        platform.advance_ms(310_000);
        engine.scan_all();
        while let Some(d) = engine.next_delivery(false) {
            engine.record_outcome(&d, DeliveryOutcome::Delivered);
        }
        let clean_bytes = fs::read(&ledger_path).unwrap();

        // (b) skipped: disable "other" kind, add settled .bin so it enters inventory.skipped.
        engine.set_kinds(
            &id,
            FolderKinds {
                other: false,
                ..FolderKinds::default()
            },
        );
        let before_skipped = fs::read(&ledger_path).unwrap();
        assert_ne!(before_skipped, clean_bytes);
        platform.advance_ms(5_000);
        write_at("ignored.bin", b"bin", platform.now_ms() - 60_000);
        engine.scan_all();
        let after_skipped = fs::read(&ledger_path).unwrap();
        assert_ne!(after_skipped, before_skipped);

        // (c) outside: inject a reparse error on a child entry so unreachable_prefixes populates outside.
        platform.advance_ms(5_000);
        write_at("flaky.md", b"hi\n", platform.now_ms() - 60_000);
        platform
            .reparse_errors
            .lock()
            .unwrap()
            .insert(classify::normalize_path(&root.join("flaky.md")));
        engine.scan_all();
        let after_outside = fs::read(&ledger_path).unwrap();
        assert_ne!(after_outside, after_skipped);
        platform.reparse_errors.lock().unwrap().clear();
        engine.scan_all();

        // (d) set_supported_list mutation persists immediately even within < 15 minutes.
        engine.set_kinds(&id, FolderKinds::default());
        write_at("reclass.xyz", b"plain text\n", platform.now_ms() - 60_000);
        platform.advance_ms(5_000);
        engine.scan_all();
        assert_eq!(
            engine.folders()[0]
                .pending
                .iter()
                .find(|ev| ev.rel_path == "reclass.xyz")
                .map(|ev| (ev.kind, ev.delivery)),
            Some((FileKind::Other, DeliveryMode::MetadataOnly))
        );
        let before_sup = fs::read(&ledger_path).unwrap();
        let mut next_sup = SupportedList::default();
        next_sup.note_extensions.insert("xyz".to_owned());
        engine.set_supported_list(next_sup);
        let after_sup = fs::read(&ledger_path).unwrap();
        assert_ne!(after_sup, before_sup);
        let reopened = Engine::open(state.clone(), platform.clone());
        assert_eq!(
            reopened.folders()[0]
                .pending
                .iter()
                .find(|ev| ev.rel_path == "reclass.xyz")
                .map(|ev| (ev.kind, ev.delivery)),
            Some((FileKind::Note, DeliveryMode::Content))
        );

        // (e) Local touch/edit of a tracked file (same-hash mtime bump) must persist immediately
        // even within < 15 minutes.
        write_at("existing.md", b"hello\n", platform.now_ms() - 60_000);
        platform.advance_ms(5_000);
        engine.scan_all();
        let before_touch = fs::read(&ledger_path).unwrap();
        let new_mtime = platform.now_ms() - 10_000;
        write_at("existing.md", b"hello\n", new_mtime);
        platform.advance_ms(5_000);
        engine.scan_all();
        assert_ne!(
            fs::read(&ledger_path).unwrap(),
            before_touch,
            "mtime update on a tracked file must persist immediately"
        );

        // (f) Unmatched disappeared delivered file with has_other == true (a -> b offline,
        // new a created and scanned, then b deleted before rename sent) must persist immediately.
        platform.set_file_id("dup_a.bin", "id:dup-rename");
        write_at("dup_a.bin", b"orig", platform.now_ms() - 60_000);
        platform.advance_ms(310_000);
        engine.scan_all();
        while let Some(d) = engine.next_delivery(false) {
            engine.record_outcome(&d, DeliveryOutcome::Delivered);
        }
        platform.set_file_id("dup_b.bin", "id:dup-rename");
        fs::rename(root.join("dup_a.bin"), root.join("dup_b.bin")).unwrap();
        platform.advance_ms(5_000);
        engine.scan_all();
        platform.set_file_id("dup_a.bin", "id:dup-replacement");
        write_at("dup_a.bin", b"replacement", platform.now_ms() - 60_000);
        platform.advance_ms(5_000);
        engine.scan_all();
        let before_disappear = fs::read(&ledger_path).unwrap();
        fs::remove_file(root.join("dup_b.bin")).unwrap();
        platform.advance_ms(5_000);
        engine.scan_all();
        assert_ne!(
            fs::read(&ledger_path).unwrap(),
            before_disappear,
            "removing a disappeared tracked file must persist immediately"
        );
        let reopened_after_del = Engine::open(state, platform);
        assert!(
            !reopened_after_del.folders()[0]
                .files
                .contains_key("dup_b.bin")
        );

        // (g) Incomplete walk (through: None -> None) must NOT rewrite ledger.json on idle scans,
        // and an isolated through: None -> Some(_) completion (identical structural digest) MUST persist immediately.
        let root2 = tmp.path().join("Incomplete");
        let state2 = tmp.path().join("state2");
        fs::create_dir_all(&root2).unwrap();
        fs::write(root2.join("blocked.md"), b"blocked\n").unwrap();
        let platform2 = FakePlatform::new(t0, 0, tmp.path().to_path_buf());
        platform2
            .reparse_errors
            .lock()
            .unwrap()
            .insert(classify::normalize_path(&root2.join("blocked.md")));
        let mut engine2 = Engine::open(state2.clone(), platform2.clone());
        let id2 = engine2.begin_setup(&root2, None).unwrap();
        engine2.confirm_folder(&id2, Span::Nothing).unwrap();
        platform2.advance_ms(5_000);
        engine2.scan_all();
        assert_eq!(
            engine::inspect_inventory(&engine2.folders()[0].inventory)
                .unwrap()
                .through,
            None
        );
        let ledger2_path = state2.join("ledger.json");
        let incomplete_bytes = fs::read(&ledger2_path).unwrap();
        for _ in 0..5 {
            platform2.advance_ms(5_000);
            engine2.scan_all();
            assert_eq!(
                engine::inspect_inventory(&engine2.folders()[0].inventory)
                    .unwrap()
                    .through,
                None
            );
            assert_eq!(
                fs::read(&ledger2_path).unwrap(),
                incomplete_bytes,
                "stable incomplete walk (through: None -> None) must not rewrite ledger.json"
            );
        }

        // Repoint to an empty clean folder: resets persisted inventory to Default (through: None,
        // empty structural sets), so the next scan tests an isolated None -> Some(_) transition.
        platform2.reparse_errors.lock().unwrap().clear();
        let root3 = tmp.path().join("CleanEmpty");
        fs::create_dir_all(&root3).unwrap();
        engine2.repoint_folder(&id2, &root3).unwrap();
        assert_eq!(
            engine::inspect_inventory(&engine2.folders()[0].inventory)
                .unwrap()
                .through,
            None
        );
        let before_none_to_some = fs::read(&ledger2_path).unwrap();
        platform2.advance_ms(5_000);
        engine2.scan_all();
        assert!(
            engine::inspect_inventory(&engine2.folders()[0].inventory)
                .unwrap()
                .through
                .is_some()
        );
        assert_ne!(
            fs::read(&ledger2_path).unwrap(),
            before_none_to_some,
            "isolated through: None -> Some(_) completion must persist immediately"
        );
        let reopened2 = Engine::open(state2, platform2);
        assert!(
            engine::inspect_inventory(&reopened2.folders()[0].inventory)
                .unwrap()
                .through
                .is_some()
        );
    }

    #[test]
    fn failed_structural_save_retries_on_subsequent_scan_and_flush_deferred_guards_faults() {
        let mut f = PhotoFolder::new();
        let ledger_path = f.tmp.path().join("state/ledger.json");
        f.engine.scan_all();
        let settled_bytes = fs::read(&ledger_path).unwrap();

        // Defer a through-only advance, then block saves and trigger a structural change (settling).
        f.platform.advance_ms(5_000);
        f.engine.scan_all();
        assert_eq!(fs::read(&ledger_path).unwrap(), settled_bytes);

        block_saves(&f, true);
        let now = f.platform.now_ms();
        fs::write(f.root.join("new_note.md"), b"unsaved structural\n").unwrap();
        let at = std::time::UNIX_EPOCH + std::time::Duration::from_millis(now as u64);
        fs::File::options()
            .write(true)
            .open(f.root.join("new_note.md"))
            .unwrap()
            .set_modified(at)
            .unwrap();
        f.engine.scan_all();
        assert!(f.engine.owes_a_retry());
        assert_eq!(fs::read(&ledger_path).unwrap(), settled_bytes);

        // Unblock saves BEFORE calling flush_deferred_writes so the disk is writable:
        // flush_deferred_writes must still be a no-op while unsaved is set!
        block_saves(&f, false);
        f.engine.flush_deferred_writes();
        assert_eq!(
            fs::read(&ledger_path).unwrap(),
            settled_bytes,
            "flush_deferred_writes must not write while unsaved is set"
        );
        assert!(f.engine.owes_a_retry());

        // Calling scan_all() directly (without save_what_is_owed first) retries and persists
        // because persisted_inventory still holds the old on-disk fingerprint.
        f.engine.scan_all();
        assert_ne!(fs::read(&ledger_path).unwrap(), settled_bytes);
        assert!(!f.engine.owes_a_retry());

        // list_fault guard: corrupt ledger so Engine opens with list_fault, flush_deferred_writes is a no-op.
        let bad_dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(bad_dir.path()).unwrap();
        fs::write(bad_dir.path().join("ledger.json"), b"{corrupt").unwrap();
        let faulted = Engine::open(bad_dir.path().to_path_buf(), f.platform.clone());
        faulted.flush_deferred_writes();
        assert_eq!(
            fs::read(bad_dir.path().join("ledger.json")).unwrap(),
            b"{corrupt"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn worker_shutdown_flushes_deferred_through_and_publish_snapshot_suppresses_last_checked_only()
     {
        use std::time::Duration;
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("SyncDir");
        let state = tmp.path().join("state");
        fs::create_dir_all(&root).unwrap();
        let t0 = 1_795_689_610_000i64;
        let platform = FakePlatform::new(t0, 0, tmp.path().to_path_buf());
        let transport =
            IdleTestTransport::new(true, false, Capability::Supported, Capability::NotListed);

        let (handle, fut) = start(
            state.clone(),
            platform.clone(),
            transport.clone(),
            Arc::new(|| false),
            Arc::new(OverlapContext::default),
            None,
        );
        let worker = tokio::spawn(fut);
        let mut rx = handle.state_changes();

        // Top-level FoldersDocument change with ZERO folders must still emit on changes_tx.
        for _ in 0..20 {
            if handle.document().journal_lists == Some(true) {
                break;
            }
            let _ = tokio::time::timeout(Duration::from_millis(200), rx.changed()).await;
        }
        assert_eq!(handle.document().journal_lists, Some(true));

        let doc = handle
            .action(FolderActionRequest::BeginSetup {
                path: root.display().to_string(),
                overlap: None,
            })
            .await;
        let id = doc.folders[0].id.clone();
        let _ = handle
            .action(FolderActionRequest::Confirm {
                id: id.clone(),
                span: Span::All,
            })
            .await;
        settle_blocking().await;
        let t1 = t0;
        assert_eq!(handle.document().folders[0].last_checked_ms, Some(t1));
        let ledger_before_idle = fs::read(state.join("ledger.json")).unwrap();

        // Drain any pending change notification, advance fake clock to t2 > t1, and advance
        // paused tokio time past LOOK_EVERY (5 s) so the worker runs an idle scan without wall-clock sleep.
        let _ = rx.borrow_and_update();
        platform.advance_ms(30_000);
        let t2 = platform.now_ms();
        tokio::time::sleep(Duration::from_secs(6)).await;
        settle_blocking().await;
        assert_eq!(
            handle.document().folders[0].last_checked_ms,
            Some(t2),
            "published document must still update last_checked_ms"
        );
        assert!(
            !rx.has_changed().unwrap(),
            "Some(t1) -> Some(t2) last_checked_ms-only advance must not emit on changes_tx"
        );
        assert_eq!(
            fs::read(state.join("ledger.json")).unwrap(),
            ledger_before_idle,
            "deferred idle scan must not rewrite ledger.json before shutdown"
        );

        // Negative twins on docs_differ_meaningfully: None -> Some emits, non-last_checked_ms
        // FolderSummary change on same tick as Some(t1) -> Some(t2) emits, top-level change emits.
        let base_doc = handle.document();
        let mut none_doc = base_doc.clone();
        none_doc.folders[0].last_checked_ms = None;
        assert!(worker::docs_differ_meaningfully(&none_doc, &base_doc));
        let mut t_only = base_doc.clone();
        t_only.folders[0].last_checked_ms = Some(t2 + 5_000);
        assert!(!worker::docs_differ_meaningfully(&base_doc, &t_only));
        let mut waiting_and_t = t_only.clone();
        waiting_and_t.folders[0].waiting += 1;
        assert!(worker::docs_differ_meaningfully(&base_doc, &waiting_and_t));
        let mut zero_prev = FoldersDocument {
            v: 1,
            ..FoldersDocument::default()
        };
        let mut zero_next = zero_prev.clone();
        zero_next.journal_lists_folder_photos = Some(true);
        assert!(worker::docs_differ_meaningfully(&zero_prev, &zero_next));
        zero_prev.offline = false;
        zero_next = zero_prev.clone();
        zero_next.offline = true;
        assert!(worker::docs_differ_meaningfully(&zero_prev, &zero_next));
        zero_next = zero_prev.clone();
        zero_next.computer_paused = true;
        assert!(worker::docs_differ_meaningfully(&zero_prev, &zero_next));

        // Clean worker shutdown MUST flush deferred inventory.through = t2 to ledger.json.
        handle.shutdown().await;
        let _ = worker.await;
        let reopened = Engine::open(state.clone(), platform.clone());
        let sight = reopened.folders()[0].inventory.sight_ci(
            "after_restart.bin",
            t1 + 10_000,
            t2 + 5_000,
            false,
        );
        assert_eq!(sight.already_there, Some(false));
        assert_eq!(
            sight.at_ms,
            t2 + 5_000,
            "reopened engine must see flushed through == t2 after clean shutdown"
        );
    }

    #[test]
    fn record_photo_wanted_skips_save_on_identical_and_runtime_only_drift() {
        use solstone_folder_sync::photo_contract::{
            CollectionWantedItem, PhotoCollectionRef, PhotoDeliveryMode,
        };

        let mut f = PhotoFolder::new();
        let id = f.id.clone();
        let collection = PhotoCollectionRef::Folder {
            device_cid: "dev-1".to_owned(),
            folder_id: id.clone(),
        };
        let item_v1 = CollectionWantedItem {
            candidate_id: "cand-1".to_owned(),
            cloud_id: Some("cloud-1".to_owned()),
            submitter_local_id: Some("local-1".to_owned()),
            relative_path: Some("photo.jpg".to_owned()),
            wanted_revision: "rev-1".to_owned(),
            selection_revision: "sel-1".to_owned(),
            delivery_mode: PhotoDeliveryMode::Preview512,
            max_edge: Some(512),
            max_bytes: 2 * 1024 * 1024,
            captured_at: None,
            reason_kind: "keep".to_owned(),
            can_report_gone: true,
            lease_expires_at: None,
        };

        // First call mutates pending_wanted -> persists photo_state.json.
        f.engine.record_photo_wanted(
            &id,
            collection.clone(),
            Some("sel-1".to_owned()),
            false,
            None,
            vec![item_v1.clone()],
        );
        let state_file = f.state_file();
        assert!(state_file.exists());

        // Hydrate status so needs_immediate_photo_status_refresh starts false before drift test.
        use solstone_folder_sync::photo_contract::{
            FolderPhotoUpgradeState, PhotoCollectionCounts, PhotoCollectionState,
        };
        let status = PhotoCollectionStatus {
            contract_version: 1,
            collection: collection.clone(),
            display_name: "Photos".to_owned(),
            state: PhotoCollectionState::On,
            substate: "steady".to_owned(),
            interpretation: Some(FolderInterpretation::PersonalPhotoCollection),
            keep_originals: false,
            selection_revision: Some("sel-1".to_owned()),
            attention: None,
            device_attention: Vec::new(),
            counts: PhotoCollectionCounts::default(),
            history_estimates: std::collections::BTreeMap::new(),
            upgrade_state: FolderPhotoUpgradeState::SharedPhotoPathActive,
            recognized_export: None,
        };
        f.engine
            .mark_photo_status_reported(&id, "authorized".to_owned(), None, status);
        assert!(
            !f.engine.needs_immediate_photo_status_refresh(&id),
            "status refresh flag must start false before drift"
        );

        // Overwrite with sentinel bytes; identical wanted response must NOT write disk.
        let sentinel = b"SENTINEL_UNTOUCHED";
        fs::write(&state_file, sentinel).unwrap();
        f.engine.record_photo_wanted(
            &id,
            collection.clone(),
            Some("sel-1".to_owned()),
            false,
            None,
            vec![item_v1.clone()],
        );
        assert!(!f.engine.needs_immediate_photo_status_refresh(&id));
        assert_eq!(
            fs::read(&state_file).unwrap(),
            sentinel,
            "identical wanted response must not rewrite photo_state.json"
        );

        // Empty-wanted runtime drift (selection_revision + paused flip) sets
        // needs_immediate_photo_status_refresh from false -> true while skipping disk write!
        f.engine.record_photo_wanted(
            &id,
            collection.clone(),
            Some("sel-2".to_owned()),
            true,
            None,
            vec![],
        );
        assert!(f.engine.needs_immediate_photo_status_refresh(&id));
        assert!(f.engine.photo_state(&id).unwrap().journal_paused);
        assert_eq!(
            fs::read(&state_file).unwrap(),
            sentinel,
            "empty-wanted runtime drift must not rewrite photo_state.json"
        );

        // Negative twin: changed wanted_revision DOES persist photo_state.json.
        let mut item_v2 = item_v1;
        item_v2.wanted_revision = "rev-2".to_owned();
        f.engine.record_photo_wanted(
            &id,
            collection,
            Some("sel-2".to_owned()),
            false,
            None,
            vec![item_v2],
        );
        assert_ne!(
            fs::read(&state_file).unwrap(),
            sentinel,
            "changed wanted_revision must persist photo_state.json"
        );
    }

    #[test]
    fn confirm_folder_batched_dedup_preserves_order_and_handles_2000_files() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("Big");
        let state = tmp.path().join("state");
        fs::create_dir_all(&root).unwrap();
        let t0 = 1_795_689_610_000i64;
        let platform = FakePlatform::new(t0, 0, tmp.path().to_path_buf());

        let write_old = |name: &str, body: &[u8]| {
            let p = root.join(name);
            fs::write(&p, body).unwrap();
            let at =
                std::time::UNIX_EPOCH + std::time::Duration::from_millis((t0 - 120_000) as u64);
            fs::File::options()
                .write(true)
                .open(p)
                .unwrap()
                .set_modified(at)
                .unwrap();
        };

        let mut engine = Engine::open(state, platform.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        // Confirm empty folder first, then seed 3 pre-existing pending entries and 2,003 files
        // on disk before re-confirming with Span::All.
        engine.confirm_folder(&id, Span::Nothing).unwrap();
        assert!(engine.folders()[0].pending.is_empty());

        write_old("held_note.md", b"held note\n");
        write_old("cloud_note.md", b"cloud note");
        write_old("meta_renamed_kept.bin", b"kept\n");
        write_old("meta_renamed_replaced.bin", b"replaced\n");
        for i in 0..2_000 {
            write_old(&format!("file_{i:04}.bin"), b"x");
        }
        let stamp = platform.stamp_at(t0 - 60_000);
        let mk_ev =
            |rel: &str, verb: ActivityVerb, delivery: DeliveryMode, kind: FileKind| PendingEvent {
                id: format!("pre-{rel}"),
                rel_path: rel.to_owned(),
                previous_path: (verb == ActivityVerb::Renamed).then(|| format!("old-{rel}")),
                verb,
                already_there: Some(true),
                kind,
                delivery,
                event_ms: stamp.ms,
                observed_ms: stamp.ms,
                offset_s: stamp.offset_s,
                window: stamp.window(),
                window_end_ms: stamp.window_end_ms(),
                metadata: PlatformMetadata {
                    size_bytes: 5,
                    modified_ms: stamp.ms,
                    created_ms: Some(stamp.ms),
                    extension: Some("bin".to_owned()),
                    mime: None,
                    origin_url: None,
                    referrer_url: None,
                    origin_domain: None,
                    zone_id: None,
                },
                content_hash: None,
                note_payload: None,
                note_is_diff: false,
                is_revision: false,
                backfill: true,
                retry_at_ms: None,
                content_refused: false,
                tries: 0,
            };
        {
            // Re-open or inject through confirm_folder by writing ledger with seeded pending.
            let ledger_path = engine.state_dir().join("ledger.json");
            let mut doc: serde_json::Value =
                serde_json::from_slice(&fs::read(&ledger_path).unwrap()).unwrap();
            let pending = doc["folders"][0]["pending"].as_array_mut().unwrap();
            pending.push(
                serde_json::to_value(mk_ev(
                    "held_note.md",
                    ActivityVerb::Added,
                    DeliveryMode::Content,
                    FileKind::Note,
                ))
                .unwrap(),
            );
            pending.push(
                serde_json::to_value(mk_ev(
                    "ghost_renamed.bin",
                    ActivityVerb::Renamed,
                    DeliveryMode::MetadataOnly,
                    FileKind::Other,
                ))
                .unwrap(),
            );
            pending.push(
                serde_json::to_value(mk_ev(
                    "meta_renamed_replaced.bin",
                    ActivityVerb::Renamed,
                    DeliveryMode::MetadataOnly,
                    FileKind::Other,
                ))
                .unwrap(),
            );
            fs::write(&ledger_path, serde_json::to_vec(&doc).unwrap()).unwrap();
        }
        let mut engine = Engine::open(engine.state_dir().to_path_buf(), platform.clone());
        assert_eq!(
            engine.folders()[0].pending.len(),
            3,
            "seeded pending entries must survive reopen"
        );
        // Mark a content-eligible .md file as a cloud placeholder to verify exact cloud_waiting accounting.
        platform.set_placeholder(&root.join("cloud_note.md"), true);
        engine.confirm_folder(&id, Span::All).unwrap();

        let folder = &engine.folders()[0];
        // Pre-existing held_note.md and non-replaced ghost_renamed.bin stay at positions 0 and 1.
        assert_eq!(folder.pending[0].id, "pre-held_note.md");
        assert_eq!(folder.pending[1].id, "pre-ghost_renamed.bin");
        // Replaced MetadataOnly Renamed entry must be gone and replaced by Added in walk order.
        assert!(
            !folder
                .pending
                .iter()
                .any(|ev| ev.id == "pre-meta_renamed_replaced.bin")
        );
        assert!(folder.pending[2..].iter().any(|ev| {
            ev.rel_path == "meta_renamed_replaced.bin" && ev.verb == ActivityVerb::Added
        }));
        // All 2,000 + 2 local files minus held_note.md (held) and cloud_note.md (cloud_waiting)
        // = 2,002 newly queued + 2 kept = 2,004.
        assert_eq!(folder.pending.len(), 2_004);
        assert_eq!(folder.cloud_waiting, 1);
        assert_eq!(folder.cloud_waiting_bytes, 10);
        assert_eq!(
            folder.backfill_total,
            folder.pending.iter().filter(|ev| ev.backfill).count() as u64
        );
    }

    #[test]
    fn photo_wanted_prep_context_projects_minimal_state_with_full_parity() {
        use solstone_folder_sync::photo_contract::{
            CollectionWantedItem, FolderPhotoCandidate, PhotoCollectionRef, PhotoDeliveryMode,
        };
        use solstone_folder_sync::photo_sync::{PreOptInEntry, TrackedPhotoItem, build_revision};

        let mut f = PhotoFolder::new();
        let id = f.id.clone();
        let jpg = minimal_jpeg_with_exif_date("2025:06:15 10:20:30");
        let write_photo = |name: &str, bytes: &[u8]| -> (u64, i64) {
            let p = f.root.join(name);
            fs::write(&p, bytes).unwrap();
            let meta = fs::metadata(&p).unwrap();
            let mtime_ms = meta
                .modified()
                .unwrap()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as i64;
            (meta.len(), mtime_ms)
        };

        let (sz_orig, mt_orig) = write_photo("orig.jpg", &jpg);
        let (sz_edit, mt_edit) = write_photo("edited.jpg", &jpg);
        let (sz_side, mt_side) = write_photo("edited.xmp", b"<xmp/>");
        let (sz_prev, mt_prev) = write_photo("prev.jpg", &jpg);
        let (sz_cloud, mt_cloud) = write_photo("cloud.jpg", &jpg);
        f.platform.set_placeholder(&f.root.join("cloud.jpg"), true);

        let rev_orig = build_revision(sz_orig, mt_orig, None);
        let rev_edit = build_revision(sz_edit, mt_edit, Some((sz_side, mt_side)));
        let rev_prev = build_revision(sz_prev, mt_prev, None);
        let rev_cloud = build_revision(sz_cloud, mt_cloud, None);

        let collection = PhotoCollectionRef::Folder {
            device_cid: "dev-1".to_owned(),
            folder_id: id.clone(),
        };
        let mk_tracked = |cid: &str,
                          rel: &str,
                          rev: &str,
                          edited: bool,
                          sidecar: Option<&str>|
         -> TrackedPhotoItem {
            let candidate: FolderPhotoCandidate = serde_json::from_value(serde_json::json!({
                "candidate_id": cid,
                "item_id": format!("local-{cid}"),
                "relative_path": rel,
                "edited": edited,
            }))
            .unwrap();
            TrackedPhotoItem {
                candidate_id: cid.to_owned(),
                rel_path: rel.to_owned(),
                inode: None,
                size_bytes: 100,
                mtime_ms: 1_000,
                sidecar_path: sidecar.map(str::to_owned),
                sidecar_sig: sidecar.map(|_| (sz_side, mt_side)),
                revision: rev.to_owned(),
                edited,
                candidate,
                synced_revision: Some(rev.to_owned()),
                synced_rel_path: Some(rel.to_owned()),
                synced_availability: None,
                deferred_post_opt_in: false,
                reprobe_required: false,
            }
        };

        // Populate 1,000 unrelated items + rejected_headers + pre_opt_in_excluded to verify pruning.
        {
            let ps = f.engine.photo_state(&id).unwrap().clone();
            let mut big = ps;
            big.scan_completed = true;
            big.needs_full_scan = false;
            big.needs_walk_before_full_scan = false;
            big.activate_on_full_scan = false;
            big.pending_initial_range = None;
            big.interpretation_dirty = false;
            big.keep_originals_dirty = false;
            big.facet_dirty = false;
            big.pause_dirty = false;
            big.bootstrap_zero_scan_pending = false;
            big.runtime_collection = Some(collection.clone());
            for i in 0..1_000 {
                let cid = format!("bulk-{i:04}");
                big.items.insert(
                    cid.clone(),
                    mk_tracked(&cid, &format!("bulk_{i:04}.jpg"), "r", false, None),
                );
                big.rejected_headers
                    .insert(format!("bad_{i:04}.jpg"), (12, 34));
            }
            big.pre_opt_in_excluded.push(PreOptInEntry {
                rel_path: "old.jpg".to_owned(),
                inode: None,
                lasting_id: None,
                size_bytes: Some(1),
                on_mount: false,
            });
            big.items.insert(
                "c-orig".to_owned(),
                mk_tracked("c-orig", "orig.jpg", &rev_orig, false, None),
            );
            big.items.insert(
                "c-edit".to_owned(),
                mk_tracked("c-edit", "edited.jpg", &rev_edit, true, Some("edited.xmp")),
            );
            big.items.insert(
                "c-prev".to_owned(),
                mk_tracked("c-prev", "prev.jpg", &rev_prev, false, None),
            );
            big.items.insert(
                "c-rev".to_owned(),
                mk_tracked("c-rev", "orig.jpg", "stale-rev", false, None),
            );
            big.items.insert(
                "c-gone".to_owned(),
                mk_tracked("c-gone", "missing.jpg", "r-gone", false, None),
            );
            big.items.insert(
                "c-cloud".to_owned(),
                mk_tracked("c-cloud", "cloud.jpg", &rev_cloud, false, None),
            );
            let ps_path = f.state_file();
            fs::write(&ps_path, serde_json::to_vec(&big).unwrap()).unwrap();
        }
        f.reopen();
        f.engine.set_journal_lists_folder_photos(Some(true));

        let mk_wanted =
            |cid: &str, rev: &str, mode: PhotoDeliveryMode, gone: bool| CollectionWantedItem {
                candidate_id: cid.to_owned(),
                cloud_id: Some(format!("cloud-{cid}")),
                submitter_local_id: Some(format!("local-{cid}")),
                relative_path: None,
                wanted_revision: rev.to_owned(),
                selection_revision: "sel-1".to_owned(),
                delivery_mode: mode,
                max_edge: Some(512),
                max_bytes: 2 * 1024 * 1024,
                captured_at: None,
                reason_kind: "keep".to_owned(),
                can_report_gone: gone,
                lease_expires_at: None,
            };
        let wanted = vec![
            mk_wanted("c-orig", &rev_orig, PhotoDeliveryMode::Original, true),
            mk_wanted("c-edit", &rev_edit, PhotoDeliveryMode::Original, true),
            mk_wanted("c-prev", &rev_prev, PhotoDeliveryMode::Preview512, true),
            mk_wanted("c-rev", "stale-rev", PhotoDeliveryMode::Original, true),
            mk_wanted("c-gone", "r-gone", PhotoDeliveryMode::Original, true),
            mk_wanted("c-untracked", "r-un", PhotoDeliveryMode::Original, false),
            mk_wanted("c-cloud", &rev_cloud, PhotoDeliveryMode::Original, true),
        ];
        f.engine
            .record_photo_wanted(&id, collection.clone(), None, false, None, wanted);

        let batch = f
            .engine
            .photo_wanted_prep_context(&id, false, false)
            .expect("prep batch");
        assert_eq!(batch.items.len(), 7);
        let full_state = f.engine.photo_state(&id).unwrap().clone();
        assert!(full_state.items.len() >= 1_006);

        let edge = PlatformPhotoEdge::new(f.platform.clone(), f.engine.photo_counters(), None);
        for (item, mut minimal) in batch.items {
            assert!(minimal.items.len() <= 1);
            assert_eq!(minimal.pending_wanted.len(), 1);
            assert!(minimal.rejected_headers.is_empty());
            assert!(minimal.pre_opt_in_excluded.is_empty());
            if item.candidate_id == "c-untracked" {
                assert_eq!(minimal.items.len(), 0);
            } else {
                assert_eq!(minimal.items.len(), 1);
            }

            let mut full_copy = full_state.clone();
            let got = minimal.prepare_wanted_upload(
                &edge,
                &batch.root,
                &item,
                batch.allow_remote,
                batch.folder_healthy,
            );
            let expected = full_copy.prepare_wanted_upload(
                &edge,
                &batch.root,
                &item,
                batch.allow_remote,
                batch.folder_healthy,
            );
            assert_eq!(got, expected, "parity mismatch for {}", item.candidate_id);
            match (item.candidate_id.as_str(), &got) {
                (
                    "c-orig",
                    solstone_folder_sync::photo_sync::WantedPreparationOutcome::Upload {
                        meta_photo,
                        ..
                    },
                ) => {
                    assert_eq!(
                        meta_photo.rendition_kind,
                        solstone_folder_sync::photo_contract::RenditionKind::Original
                    );
                }
                (
                    "c-edit",
                    solstone_folder_sync::photo_sync::WantedPreparationOutcome::Upload {
                        meta_photo,
                        ..
                    },
                ) => {
                    assert_eq!(
                        meta_photo.rendition_kind,
                        solstone_folder_sync::photo_contract::RenditionKind::Edited
                    );
                }
                (
                    "c-prev",
                    solstone_folder_sync::photo_sync::WantedPreparationOutcome::Upload {
                        meta_photo,
                        ..
                    },
                ) => {
                    assert_eq!(meta_photo.delivery_mode, PhotoDeliveryMode::Preview512);
                }
                (
                    "c-rev",
                    solstone_folder_sync::photo_sync::WantedPreparationOutcome::NonCopy(r),
                ) => {
                    assert_eq!(
                        r.status,
                        solstone_folder_sync::photo_contract::WantedNonCopyStatus::RevisionChanged
                    );
                }
                (
                    "c-gone",
                    solstone_folder_sync::photo_sync::WantedPreparationOutcome::NonCopy(r),
                ) => {
                    assert_eq!(
                        r.status,
                        solstone_folder_sync::photo_contract::WantedNonCopyStatus::Gone
                    );
                }
                (
                    "c-untracked",
                    solstone_folder_sync::photo_sync::WantedPreparationOutcome::NonCopy(r),
                ) => {
                    assert_eq!(
                        r.status,
                        solstone_folder_sync::photo_contract::WantedNonCopyStatus::NotPresent
                    );
                }
                (
                    "c-cloud",
                    solstone_folder_sync::photo_sync::WantedPreparationOutcome::NonCopy(r),
                ) => {
                    assert_eq!(
                        r.status,
                        solstone_folder_sync::photo_contract::WantedNonCopyStatus::CloudWaiting
                    );
                }
                (cid, other) => panic!("unexpected outcome for {cid}: {other:?}"),
            }

            // HoldOffline parity when folder_healthy == false.
            let mut full_unhealthy = full_state.clone();
            let mut min_unhealthy = minimal.clone();
            let got_hold =
                min_unhealthy.prepare_wanted_upload(&edge, &batch.root, &item, false, false);
            assert_eq!(
                got_hold,
                solstone_folder_sync::photo_sync::WantedPreparationOutcome::HoldOffline
            );
            assert_eq!(
                got_hold,
                full_unhealthy.prepare_wanted_upload(&edge, &batch.root, &item, false, false),
            );

            // NeedsCollectionHydration parity when runtime_collection == None.
            let mut full_no_col = full_state.clone();
            full_no_col.runtime_collection = None;
            let mut min_no_col = minimal.clone();
            min_no_col.runtime_collection = None;
            let got_no_col =
                min_no_col.prepare_wanted_upload(&edge, &batch.root, &item, false, true);
            assert_eq!(
                got_no_col,
                solstone_folder_sync::photo_sync::WantedPreparationOutcome::NeedsCollectionHydration
            );
            assert_eq!(
                got_no_col,
                full_no_col.prepare_wanted_upload(&edge, &batch.root, &item, false, true),
            );
        }
    }

    #[test]
    fn walk_and_photo_edge_use_single_classify_entry_reparse_call() {
        use std::sync::atomic::AtomicUsize;

        struct CountingPlatform {
            inner: Arc<FakePlatform>,
            classify_calls: AtomicUsize,
            legacy_reparse_calls: AtomicUsize,
            legacy_placeholder_calls: AtomicUsize,
            hydrated_cloud: Mutex<BTreeSet<PathBuf>>,
        }

        impl FolderPlatform for CountingPlatform {
            fn now_ms(&self) -> i64 {
                self.inner.now_ms()
            }
            fn offset_s_at(&self, epoch_secs: i64) -> i32 {
                self.inner.offset_s_at(epoch_secs)
            }
            fn home_dir(&self) -> PathBuf {
                self.inner.home_dir()
            }
            fn is_symlink_or_non_cloud_reparse(
                &self,
                path: &Path,
                sym_meta: &fs::Metadata,
            ) -> std::io::Result<bool> {
                self.legacy_reparse_calls.fetch_add(1, Ordering::SeqCst);
                self.inner.is_symlink_or_non_cloud_reparse(path, sym_meta)
            }
            fn is_cloud_placeholder(&self, path: &Path, meta: &fs::Metadata) -> bool {
                self.legacy_placeholder_calls.fetch_add(1, Ordering::SeqCst);
                self.inner.is_cloud_placeholder(path, meta)
            }
            fn classify_entry_reparse(
                &self,
                path: &Path,
                sym_meta: &fs::Metadata,
            ) -> std::io::Result<EntryReparseKind> {
                self.classify_calls.fetch_add(1, Ordering::SeqCst);
                let key = classify::normalize_path(path);
                if sym_meta.file_type().is_symlink() {
                    return Ok(EntryReparseKind::SymlinkOrNonCloud);
                }
                if self.inner.placeholders.lock().unwrap().contains(&key) {
                    return Ok(EntryReparseKind::CloudPlaceholder);
                }
                if self.hydrated_cloud.lock().unwrap().contains(&key) {
                    return Ok(EntryReparseKind::CloudHydrated);
                }
                Ok(EntryReparseKind::Regular)
            }
        }

        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("CloudRoot");
        fs::create_dir_all(root.join("sub")).unwrap();
        fs::write(root.join("sub/photo.jpg"), b"jpg").unwrap();
        fs::write(root.join("sub/hydrated.jpg"), b"jpg").unwrap();
        fs::write(root.join("sub/dehydrated.jpg"), b"jpg").unwrap();

        let inner = FakePlatform::new(1_795_689_610_000, 0, tmp.path().to_path_buf());
        inner.set_placeholder(&root.join("sub/dehydrated.jpg"), true);
        let plat = Arc::new(CountingPlatform {
            inner: inner.clone(),
            classify_calls: AtomicUsize::new(0),
            legacy_reparse_calls: AtomicUsize::new(0),
            legacy_placeholder_calls: AtomicUsize::new(0),
            hydrated_cloud: Mutex::new(BTreeSet::from([classify::normalize_path(
                &root.join("sub/hydrated.jpg"),
            )])),
        });

        // 1. walk_folder via preview/confirm: 4 entries (sub, sub/photo.jpg, sub/hydrated.jpg, sub/dehydrated.jpg)
        // must invoke classify_entry_reparse once each and make 0 legacy calls.
        let mut engine = Engine::open(tmp.path().join("state"), plat.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        engine.preview_folder(&id, Span::All).unwrap();
        assert_eq!(plat.classify_calls.load(Ordering::SeqCst), 4);
        assert_eq!(plat.legacy_reparse_calls.load(Ordering::SeqCst), 0);
        assert_eq!(plat.legacy_placeholder_calls.load(Ordering::SeqCst), 0);

        // 2. PlatformPhotoEdge::stat_photo (resolve_confined_file) on nested paths:
        // 2 components per path ("sub" + leaf) = 6 classify calls across 3 files, 0 legacy calls!
        plat.classify_calls.store(0, Ordering::SeqCst);
        let edge = PlatformPhotoEdge::new(plat.clone(), engine.photo_counters(), None);
        for rel in ["sub/photo.jpg", "sub/hydrated.jpg", "sub/dehydrated.jpg"] {
            let st = edge.stat_photo(&root, rel);
            match (rel, st) {
                (
                    "sub/dehydrated.jpg",
                    solstone_folder_sync::photo_sync::PhotoFileStat::Present {
                        is_placeholder: true,
                        ..
                    },
                ) => {}
                (
                    "sub/photo.jpg" | "sub/hydrated.jpg",
                    solstone_folder_sync::photo_sync::PhotoFileStat::Present {
                        is_placeholder: false,
                        ..
                    },
                ) => {}
                other => panic!("unexpected stat for {rel}: {other:?}"),
            }
        }
        assert_eq!(plat.classify_calls.load(Ordering::SeqCst), 6);
        assert_eq!(plat.legacy_reparse_calls.load(Ordering::SeqCst), 0);
        assert_eq!(plat.legacy_placeholder_calls.load(Ordering::SeqCst), 0);

        // 3. Negative twin: symlink inside root classifies as SymlinkOrNonCloud and calls
        // is_cloud_placeholder on the resolved target; escaping symlink is rejected.
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(root.join("sub/photo.jpg"), root.join("sub/link.jpg"))
                .unwrap();
            let outside = tmp.path().join("outside.jpg");
            fs::write(&outside, b"secret").unwrap();
            std::os::unix::fs::symlink(&outside, root.join("sub/escape.jpg")).unwrap();

            plat.legacy_placeholder_calls.store(0, Ordering::SeqCst);
            let st = edge.stat_photo(&root, "sub/link.jpg");
            assert!(matches!(
                st,
                solstone_folder_sync::photo_sync::PhotoFileStat::Present { .. }
            ));
            assert_eq!(plat.legacy_placeholder_calls.load(Ordering::SeqCst), 1);

            let esc = edge.stat_photo(&root, "sub/escape.jpg");
            assert!(matches!(
                esc,
                solstone_folder_sync::photo_sync::PhotoFileStat::Missing
            ));
        }
    }

    #[test]
    fn has_refused_tracks_outcomes_fallback_edits_renames_kinds_and_legacy_ledger() {
        let dir = tempfile::tempdir().unwrap();
        let state = dir.path().join("state");
        let root = dir.path().join("Docs");
        fs::create_dir_all(&root).unwrap();

        let base_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            + 600_000;
        let platform = FakePlatform::new(base_ms, 0, dir.path().to_path_buf());
        let set_mtime = |path: &Path, ms: i64| {
            fs::File::options()
                .write(true)
                .open(path)
                .unwrap()
                .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_millis(ms as u64))
                .unwrap();
        };

        // 1. DeliveredWithRefusedContent(ev.id) -> has_refused stays true after automatic MetadataOnly fallback.
        let note_a = root.join("alpha.md");
        write_settled(&note_a, b"# alpha");
        set_mtime(&note_a, base_ms - 10_000);

        let mut engine = Engine::open(state.clone(), platform.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        engine.confirm_folder(&id, Span::All).unwrap();
        assert!(!engine.has_refused());

        platform.advance_ms(310_000);
        let d1 = engine.next_delivery(false).unwrap();
        assert_eq!(d1.events.len(), 1);
        assert_ne!(
            d1.events[0].id, d1.events[0].rel_path,
            "fixture must exercise ev.id != ev.rel_path mapping"
        );
        let ev_id = d1.events[0].id.clone();
        engine.record_outcome(
            &d1,
            DeliveryOutcome::DeliveredWithRefusedContent(vec![ev_id]),
        );
        assert!(engine.has_refused());

        // Automatic MetadataOnly fallback delivers cleanly, MUST keep has_refused == true!
        let d1_fallback = engine.next_delivery(false).unwrap();
        assert_eq!(d1_fallback.events[0].delivery, DeliveryMode::MetadataOnly);
        engine.record_outcome(&d1_fallback, DeliveryOutcome::Delivered);
        assert!(
            engine.has_refused(),
            "MetadataOnly fallback acceptance must not clear refused_files"
        );

        // Unreadable edit keeps has_refused == true.
        *platform.denied.lock().unwrap() = Some("alpha.md".into());
        fs::write(&note_a, b"# alpha edited while unreadable").unwrap();
        let edit_ms = platform.now_ms() - 5_000;
        set_mtime(&note_a, edit_ms);
        engine.scan_all();
        assert!(engine.has_refused());
        *platform.denied.lock().unwrap() = None;

        // Readable edit with new bytes clears refused_files, and clean Content delivery keeps it clear.
        fs::write(&note_a, b"# alpha fixed").unwrap();
        let fix_ms = platform.now_ms() - 4_000;
        set_mtime(&note_a, fix_ms);
        engine.scan_all();
        assert!(!engine.has_refused());
        platform.advance_ms(310_000);
        let d1_clean = engine.next_delivery(false).unwrap();
        assert_eq!(d1_clean.events[0].delivery, DeliveryMode::Content);
        engine.record_outcome(&d1_clean, DeliveryOutcome::Delivered);
        assert!(!engine.has_refused());

        // 2. AllFilesRefused(vec![]) with Content events + MetadataOnly fallback keeps has_refused,
        //    then rename carries old_rel -> new_rel, and deletion of new_rel clears has_refused.
        let note_b = root.join("beta.md");
        write_settled(&note_b, b"# beta");
        let b_ms = platform.now_ms() - 5_000;
        set_mtime(&note_b, b_ms);
        platform
            .file_ids
            .lock()
            .unwrap()
            .insert("beta.md".into(), "fid-beta".into());
        engine.scan_all();
        platform.advance_ms(310_000);
        let d2 = engine.next_delivery(false).unwrap();
        assert_eq!(d2.events[0].delivery, DeliveryMode::Content);
        engine.record_outcome(&d2, DeliveryOutcome::AllFilesRefused(vec![]));
        assert!(engine.has_refused());

        let d2_fb = engine.next_delivery(false).unwrap();
        assert_eq!(d2_fb.events[0].delivery, DeliveryMode::MetadataOnly);
        engine.record_outcome(&d2_fb, DeliveryOutcome::Delivered);
        assert!(engine.has_refused());

        // Rename beta.md -> beta-moved.md carries refused_files.
        let note_b_moved = root.join("beta-moved.md");
        fs::rename(&note_b, &note_b_moved).unwrap();
        {
            let mut fids = platform.file_ids.lock().unwrap();
            fids.remove("beta.md");
            fids.insert("beta-moved.md".into(), "fid-beta".into());
        }
        engine.scan_all();
        assert!(
            engine.has_refused(),
            "rename must carry old_rel -> new_rel in refused_files"
        );
        assert!(engine.folders()[0].refused_files.contains("beta-moved.md"));
        assert!(!engine.folders()[0].refused_files.contains("beta.md"));

        // Deleting beta-moved.md clears refused_files.
        fs::remove_file(&note_b_moved).unwrap();
        engine.scan_all();
        assert!(!engine.has_refused());

        // Drain the rename/removal events for beta-moved.md, verifying a Removed-only
        // AllFilesRefused reply does not falsely set has_refused.
        platform.advance_ms(310_000);
        while let Some(drain) = engine.next_delivery(false) {
            if drain.events.iter().all(|e| e.verb == ActivityVerb::Removed) {
                engine.record_outcome(&drain, DeliveryOutcome::AllFilesRefused(vec![]));
                assert!(
                    !engine.has_refused(),
                    "Removed-only AllFilesRefused must not set has_refused"
                );
            } else {
                engine.record_outcome(&drain, DeliveryOutcome::Delivered);
            }
        }

        // 3a. Refused Document clears when set_kinds disables documents EVEN WHEN kinds.other == true.
        let mut kinds = engine.folders()[0].kinds;
        kinds.other = true;
        engine.set_kinds(&id, kinds);
        let doc_c = root.join("gamma.pdf");
        write_settled(&doc_c, b"%PDF-1.4\nbody");
        let c_ms = platform.now_ms() - 5_000;
        set_mtime(&doc_c, c_ms);
        engine.scan_all();
        platform.advance_ms(310_000);
        let d3 = engine.next_delivery(false).unwrap();
        let gamma_ev = d3
            .events
            .iter()
            .find(|ev| ev.rel_path == "gamma.pdf")
            .expect("expected gamma.pdf in delivery batch");
        engine.record_outcome(
            &d3,
            DeliveryOutcome::DeliveredWithRefusedContent(vec![gamma_ev.id.clone()]),
        );
        assert!(engine.has_refused());

        // Disable documents while keeping kinds.other == true -> must clear refused_files!
        let mut no_docs = engine.folders()[0].kinds;
        no_docs.documents = false;
        no_docs.other = true;
        engine.set_kinds(&id, no_docs);
        assert!(
            !engine.has_refused(),
            "disabling a file's kind must clear refused_files even when kinds.other is true"
        );

        // 3b. AllFilesRefused with converted == 0 (genuine MetadataOnly Other event in pending)
        //     sets has_refused and clears when kinds.other is disabled.
        let bin_c = root.join("archive.bin");
        write_settled(&bin_c, b"\x00\x01\x02binary");
        let bin_ms = platform.now_ms() - 5_000;
        set_mtime(&bin_c, bin_ms);
        engine.scan_all();
        platform.advance_ms(310_000);
        let d3_meta = engine.next_delivery(false).unwrap();
        assert_eq!(d3_meta.events.len(), 1);
        assert_eq!(d3_meta.events[0].rel_path, "archive.bin");
        assert_eq!(d3_meta.events[0].delivery, DeliveryMode::MetadataOnly);
        engine.record_outcome(&d3_meta, DeliveryOutcome::AllFilesRefused(vec![]));
        assert!(
            engine.has_refused(),
            "AllFilesRefused with converted == 0 must set has_refused"
        );
        let mut no_other = engine.folders()[0].kinds;
        no_other.other = false;
        engine.set_kinds(&id, no_other);
        assert!(!engine.has_refused());

        // 4. InvalidPermanent sets has_refused; clean Content delivery clears it;
        //    turn_off_folder and restart_setup clear refused_files and cant_read.
        let note_d = root.join("delta.md");
        write_settled(&note_d, b"# delta");
        let d_ms = platform.now_ms() - 5_000;
        set_mtime(&note_d, d_ms);
        engine.scan_all();
        platform.advance_ms(310_000);
        let d4 = engine.next_delivery(false).unwrap();
        engine.record_outcome(&d4, DeliveryOutcome::InvalidPermanent);
        assert!(engine.has_refused());

        // Clean Content delivery of the same rel_path clears refused_files.
        let mut clean_delivery = d4.clone();
        clean_delivery.events[0].delivery = DeliveryMode::Content;
        engine.record_outcome(&clean_delivery, DeliveryOutcome::Delivered);
        assert!(!engine.has_refused());

        // InvalidPermanent again -> turn_off_folder clears both refused_files and cant_read.
        engine.record_outcome(&d4, DeliveryOutcome::InvalidPermanent);
        assert!(engine.has_refused());
        assert!(engine.turn_off_folder(&id));
        assert!(!engine.has_refused());
        assert_eq!(engine.folders()[0].cant_read, 0);

        // Turn back on, refuse again, and verify restart_setup clears refused_files + cant_read.
        assert!(engine.turn_on_folder(&id));
        engine.confirm_folder(&id, Span::All).unwrap();
        let note_e = root.join("epsilon.md");
        write_settled(&note_e, b"# epsilon");
        let e_ms = platform.now_ms() - 5_000;
        set_mtime(&note_e, e_ms);
        engine.scan_all();
        platform.advance_ms(310_000);
        let d5 = engine.next_delivery(false).unwrap();
        engine.record_outcome(&d5, DeliveryOutcome::InvalidPermanent);
        assert!(engine.has_refused());
        engine.restart_setup();
        assert!(!engine.has_refused());
        assert_eq!(engine.folders()[0].cant_read, 0);

        // 5. Pre-change ledger JSON (without refused_files field) decodes cleanly.
        let ledger_path = state.join("ledger.json");
        let mut raw: serde_json::Value =
            serde_json::from_slice(&fs::read(&ledger_path).unwrap()).unwrap();
        raw["folders"][0]
            .as_object_mut()
            .unwrap()
            .remove("refused_files");
        fs::write(&ledger_path, serde_json::to_vec_pretty(&raw).unwrap()).unwrap();
        let reopened = Engine::open(state, platform);
        assert!(!reopened.has_refused());
    }

    #[test]
    fn editing_refused_screenshot_without_replacement_keeps_has_refused() {
        let dir = tempfile::tempdir().unwrap();
        let state = dir.path().join("state");
        let root = dir.path().join("RefusedShot");
        fs::create_dir_all(&root).unwrap();

        let base_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            + 600_000;
        let platform = FakePlatform::new(base_ms, 0, dir.path().to_path_buf());
        let set_mtime = |path: &Path, ms: i64| {
            fs::File::options()
                .write(true)
                .open(path)
                .unwrap()
                .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_millis(ms as u64))
                .unwrap();
        };
        let shot = root.join("Screenshot 2027-01-01 120000.png");
        write_settled(&shot, b"\x89PNG\r\n\x1a\nfirst-copy");
        set_mtime(&shot, base_ms - 10_000);

        let mut engine = Engine::open(state, platform.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        let mut kinds = engine.folders()[0].kinds;
        kinds.screenshots = true;
        engine.set_kinds(&id, kinds);
        engine.confirm_folder(&id, Span::All).unwrap();

        platform.advance_ms(310_000);
        let d = engine.next_delivery(false).unwrap();
        assert_eq!(d.events.len(), 1);
        assert_eq!(d.events[0].kind, FileKind::Screenshot);
        assert_eq!(d.events[0].delivery, DeliveryMode::Content);
        engine.record_outcome(
            &d,
            DeliveryOutcome::DeliveredWithRefusedContent(vec![d.events[0].id.clone()]),
        );
        assert!(engine.has_refused());

        // Deliver the automatic MetadataOnly fallback so the screenshot is no longer
        // waiting and delivered_to_journal stays false.
        let d_fb = engine.next_delivery(false).unwrap();
        assert_eq!(d_fb.events[0].delivery, DeliveryMode::MetadataOnly);
        engine.record_outcome(&d_fb, DeliveryOutcome::Delivered);
        assert!(engine.has_refused());

        // Editing a screenshot does not queue a replacement delivery, so it MUST NOT
        // clear refused_files / has_refused.
        fs::write(&shot, b"\x89PNG\r\n\x1a\nedited-copy-bytes").unwrap();
        let edit_ms = platform.now_ms() - 5_000;
        set_mtime(&shot, edit_ms);
        engine.scan_all();
        platform.advance_ms(310_000);
        assert!(
            engine.next_delivery(false).is_none(),
            "screenshot edit after refusal must not queue a replacement delivery"
        );
        assert!(
            engine.has_refused(),
            "editing a refused screenshot without queuing a replacement must keep has_refused"
        );

        // Removing the refused screenshot clears has_refused.
        fs::remove_file(&shot).unwrap();
        engine.scan_all();
        assert!(!engine.has_refused());
    }

    #[test]
    fn has_refused_counts_active_folder_cant_read_and_clears_on_turn_off_or_restart_setup() {
        let dir = tempfile::tempdir().unwrap();
        let state = dir.path().join("state");
        let root = dir.path().join("UnreadableSub");
        let sub = root.join("locked");
        fs::create_dir_all(&sub).unwrap();
        fs::write(sub.join("a.md"), b"# a").unwrap();

        let base_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            + 600_000;
        let platform = FakePlatform::new(base_ms, 0, dir.path().to_path_buf());
        let mut engine = Engine::open(state, platform.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        engine.confirm_folder(&id, Span::All).unwrap();
        assert_eq!(engine.folders()[0].cant_read, 0);
        assert!(!engine.has_refused());

        // Inject a cross-platform reparse query error so the walk records unreadable > 0 -> cant_read > 0.
        platform.set_reparse_error(&sub, true);
        engine.scan_all();
        assert!(
            engine.folders()[0].cant_read > 0,
            "reparse error on subdirectory must produce cant_read > 0"
        );
        assert!(engine.has_refused());

        // turn_off_folder clears cant_read and has_refused.
        assert!(engine.turn_off_folder(&id));
        assert_eq!(engine.folders()[0].cant_read, 0);
        assert!(!engine.has_refused());

        // Turning back on with the reparse error still active restores cant_read > 0 -> has_refused,
        // and restart_setup clears both.
        assert!(engine.turn_on_folder(&id));
        engine.confirm_folder(&id, Span::All).unwrap();
        engine.scan_all();
        assert!(engine.folders()[0].cant_read > 0);
        assert!(engine.has_refused());
        engine.restart_setup();
        assert_eq!(engine.folders()[0].cant_read, 0);
        assert!(!engine.has_refused());
    }

    #[tokio::test(start_paused = true)]
    async fn worker_has_refused_flips_and_advances_state_changes() {
        struct RefusingTransport {
            outcomes: Mutex<std::collections::VecDeque<DeliveryOutcome>>,
        }

        impl Journal for RefusingTransport {
            type Upload = SegmentDelivery;
            type Reply = Option<DeliveryOutcome>;

            fn capability(&self) -> BoxFuture<'_, Capability> {
                Box::pin(async { Capability::Supported })
            }
            fn pairing_unchanged(&self) -> BoxFuture<'_, bool> {
                Box::pin(async { true })
            }
            fn deliver<'a>(&'a self, d: &'a SegmentDelivery) -> BoxFuture<'a, Self::Reply> {
                let first_id = d.events.first().map(|e| e.id.clone()).unwrap_or_default();
                let next = self
                    .outcomes
                    .lock()
                    .unwrap()
                    .pop_front()
                    .unwrap_or(DeliveryOutcome::Delivered);
                let resolved = match next {
                    DeliveryOutcome::DeliveredWithRefusedContent(ids) if ids.is_empty() => {
                        DeliveryOutcome::DeliveredWithRefusedContent(vec![first_id])
                    }
                    other => other,
                };
                Box::pin(async move { Some(resolved) })
            }
        }

        impl FolderTransport for RefusingTransport {
            fn is_paired(&self) -> bool {
                true
            }
            fn is_offline(&self) -> bool {
                false
            }
            fn fetch_facets(&self) -> BoxFuture<'_, (FacetsAvailability, Vec<FacetOption>)> {
                Box::pin(async { (FacetsAvailability::Ready, vec![]) })
            }
            fn fetch_supported(&self) -> BoxFuture<'_, Option<SupportedList>> {
                Box::pin(async { Some(SupportedList::default()) })
            }
            fn fetch_estimate(
                &self,
                _: String,
                _: Vec<EstimateItem>,
            ) -> BoxFuture<'_, Option<BackfillEstimate>> {
                Box::pin(async { None })
            }
            fn folder_photos_capability(&self) -> BoxFuture<'_, Capability> {
                Box::pin(async { Capability::NotListed })
            }
        }

        let mut f = folder_with_waiting_note();
        let id = f.id.clone();
        f.engine.set_photo_path(&id, false, false);
        f.platform.advance_ms(310_000);

        let transport = Arc::new(RefusingTransport {
            outcomes: Mutex::new(std::collections::VecDeque::from([
                DeliveryOutcome::DeliveredWithRefusedContent(vec![]),
                DeliveryOutcome::Delivered,
            ])),
        });
        let (handle, worker) = start(
            f.tmp.path().join("state"),
            f.platform.clone(),
            transport,
            Arc::new(|| false),
            Arc::new(OverlapContext::default),
            None,
        );
        let mut changes = handle.state_changes();
        let task = tokio::spawn(worker);

        // Wait for initial refusal + automatic MetadataOnly fallback delivery.
        tokio::time::timeout(std::time::Duration::from_secs(5), async {
            while !handle.has_refused() {
                changes.changed().await.unwrap();
            }
        })
        .await
        .expect("worker must publish has_refused == true and advance state_changes");
        assert!(handle.has_refused());

        // Turn off the folder -> has_refused clears and state_changes advances again.
        let before_rev = *changes.borrow_and_update();
        handle.action(FolderActionRequest::TurnOff { id }).await;
        assert!(!handle.has_refused());
        assert!(*changes.borrow_and_update() > before_rev);

        handle.shutdown().await;
        let _ = task.await;
    }
}
