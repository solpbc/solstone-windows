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
pub mod note_diff;
pub mod platform;
pub mod stamp;
mod structured_exports;
mod text_exports;
pub mod types;
pub mod wire;
pub mod worker;
pub mod zone_identifier;

pub use engine::{
    CLOUD_CHECK_BUDGET, CLOUD_FAILURE_BACKOFF_MS, CLOUD_FILE_SET_ASIDE_MS,
    CLOUD_MAX_FILES_PER_CHECK, CLOUD_PER_FILE_TIMEOUT, CLOUD_RELEASE_MAX_PER_PASS,
    CLOUD_RELEASE_MAX_RETRIES, CLOUD_RELEASE_RETRY_MS, CloudReleaseJob, DeliveryOutcome, Engine,
    IntakeHook, MAX_ESTIMATE_ITEMS, MAX_UPLOAD_CONTENT_PARTS, OverlapContext, PendingEvent,
    SegmentDelivery, StagedContentFile, stage_delivery,
};
pub use platform::{ConvertedImage, FolderPlatform};
pub use screenshots_source::Span;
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
    CAPABILITY, FolderDeliveryReply, FolderTransport, SOURCE, outcome_for, parse_estimate,
    parse_facets, parse_supported_list,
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
    use std::ffi::OsString;
    use std::fs;
    use std::path::Path;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicI64, Ordering};

    struct FakePlatform {
        ms: AtomicI64,
        offset_s: i32,
        home: PathBuf,
        zones: Mutex<HashMap<PathBuf, ZoneIdentifier>>,
        file_ids: Mutex<HashMap<String, String>>,
        converted: Mutex<Vec<FileKind>>,
        placeholders: Mutex<BTreeSet<PathBuf>>,
        cloud_folders: Mutex<BTreeSet<PathBuf>>,
        pause_reason: Mutex<CloudDownloadPauseReason>,
        fetch_failures: Mutex<BTreeSet<PathBuf>>,
        already_local_on_fetch: Mutex<BTreeSet<PathBuf>>,
        reparse_errors: Mutex<BTreeSet<PathBuf>>,
        busy_releases: Mutex<BTreeSet<PathBuf>>,
        fetched_paths: Mutex<Vec<PathBuf>>,
        released_paths: Mutex<Vec<PathBuf>>,
    }

    impl FakePlatform {
        fn new(ms: i64, offset_s: i32, home: PathBuf) -> Arc<Self> {
            Arc::new(Self {
                ms: AtomicI64::new(ms),
                offset_s,
                home,
                zones: Mutex::new(HashMap::new()),
                file_ids: Mutex::new(HashMap::new()),
                converted: Mutex::new(Vec::new()),
                placeholders: Mutex::new(BTreeSet::new()),
                cloud_folders: Mutex::new(BTreeSet::new()),
                pause_reason: Mutex::new(CloudDownloadPauseReason::None),
                fetch_failures: Mutex::new(BTreeSet::new()),
                already_local_on_fetch: Mutex::new(BTreeSet::new()),
                reparse_errors: Mutex::new(BTreeSet::new()),
                busy_releases: Mutex::new(BTreeSet::new()),
                fetched_paths: Mutex::new(Vec::new()),
                released_paths: Mutex::new(Vec::new()),
            })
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
            let key = classify::normalize_path(path);
            self.zones.lock().unwrap().get(&key).cloned()
        }

        fn open_file(&self, root: &Path, path: &Path) -> std::io::Result<fs::File> {
            let key = classify::normalize_path(path);
            if self.placeholders.lock().unwrap().contains(&key) {
                return Err(std::io::Error::other("file is not available locally"));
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

        fn is_screenshot(&self, _root: &Path, path: &Path, _ext: Option<&str>) -> bool {
            path.file_stem()
                .and_then(|s| s.to_str())
                .is_some_and(screenshots_source::rules::has_name_stamp)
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

    #[tokio::test]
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
        engine.record_outcome(
            &d1,
            DeliveryOutcome::DeliveredWithRefusedContent(vec!["bad.pdf".into()]),
        );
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
            let refused = vec!["refused.pdf".to_string()];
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
}
