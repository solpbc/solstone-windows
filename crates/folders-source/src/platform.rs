// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Platform seam for the folder source: clock, local UTC offset, home folder,
//! per-directory stable file IDs, NTFS `Zone.Identifier` reads, Windows file
//! attribute checks, screenshot recognition, and on-device image conversion.

use std::collections::HashMap;
use std::ffi::OsString;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{fs, io};

use sha2::{Digest, Sha256};
use solstone_folder_sync::photo_contract::SidecarPairingState;
use solstone_folder_sync::photo_metadata::{
    MAX_SIDECAR_BYTES, inspect_still_header, jpeg_has_metadata_segments,
};
use solstone_folder_sync::photo_sync::{
    PhotoEdge, PhotoEdgeMetadataResult, PhotoFileStat, PhotoIoCounters, PhotoPrepareFailure,
    PreparedPhotoBytes, finalize_edge_metadata,
};

use crate::classify::{
    normalize_path, path_starts_with_ci, strip_verbatim_prefix, symlink_stays_inside,
};
use crate::engine::CLOUD_PER_FILE_TIMEOUT;
use crate::stamp::Stamp;
use crate::types::{CloudDownloadPauseReason, CloudFetchOutcome, CloudReleaseOutcome, FileKind};
use crate::zone_identifier::{ZoneIdentifier, system_time_ms};

/// Maximum source photo bytes decoded on device when preparing a `512px` preview.
pub const MAX_PREVIEW_SOURCE_BYTES: u64 = 256 * 1024 * 1024;

/// Deterministically map a platform file identity string (on Windows NTFS/ReFS,
/// `"{32-hex FILE_ID_128}:{i64 CreationTime}"`) into a 128-bit `(u64, u64)` key
/// for `solstone_folder_sync::photo_sync` so both the 128-bit MFT ID and the
/// 64-bit creation timestamp distinguish reused IDs after delete+recreate.
#[must_use]
pub fn file_id_to_inode(file_id: &str) -> (u64, u64) {
    let digest = Sha256::digest(file_id.as_bytes());
    let lo = u64::from_le_bytes([
        digest[0], digest[1], digest[2], digest[3], digest[4], digest[5], digest[6], digest[7],
    ]);
    let hi = u64::from_le_bytes([
        digest[8], digest[9], digest[10], digest[11], digest[12], digest[13], digest[14],
        digest[15],
    ]);
    (lo, hi)
}

/// The same key, or `None` for an id with no creation time in it: another file can
/// get that id once this one is deleted.
#[must_use]
pub fn lasting_file_id_to_inode(file_id: &str) -> Option<(u64, u64)> {
    file_id.contains(':').then(|| file_id_to_inode(file_id))
}

/// Converted image bytes ready to attach as a companion upload part.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConvertedImage {
    pub bytes: Vec<u8>,
    pub extension: &'static str,
    pub content_type: &'static str,
}

pub(crate) fn is_image_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| {
            screenshots_source::rules::image_kind(&ext.to_ascii_lowercase()).is_some()
        })
}

/// Reparse-point and Cloud Files classification for one directory entry.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EntryReparseKind {
    /// Ordinary non-reparse, locally resident entry.
    Regular,
    /// Symlink, NTFS junction, or non-cloud reparse point requiring root confinement.
    SymlinkOrNonCloud,
    /// Hydrated Cloud Files reparse entry (locally readable without recall).
    CloudHydrated,
    /// Online-only / dehydrated Cloud Files placeholder (must not be read without recall).
    CloudPlaceholder,
}

/// Platform hooks supplied by the host app (on Windows, `platform-win`).
pub trait FolderPlatform: Send + Sync + 'static {
    /// Current wall-clock time in UTC epoch milliseconds.
    fn now_ms(&self) -> i64 {
        match SystemTime::now().duration_since(UNIX_EPOCH) {
            Ok(d) => i64::try_from(d.as_millis()).unwrap_or(i64::MAX),
            Err(_) => 0,
        }
    }

    /// Device-local UTC offset (seconds east of UTC) for the given UTC epoch second.
    fn offset_s_at(&self, epoch_secs: i64) -> i32;

    /// Current timestamp paired with its local UTC offset.
    fn now_stamp(&self) -> Stamp {
        let ms = self.now_ms();
        Stamp::new(ms, self.offset_s_at(ms.div_euclid(1_000)))
    }

    /// Timestamp paired with the local UTC offset that applied at `ms`.
    fn stamp_at(&self, ms: i64) -> Stamp {
        Stamp::new(ms, self.offset_s_at(ms.div_euclid(1_000)))
    }

    /// User's home directory (`USERPROFILE` on Windows), for friendly path labels.
    fn home_dir(&self) -> PathBuf;

    /// Open a local file under the selected root, verifying the opened object on Windows.
    fn open_file(&self, root: &Path, path: &Path) -> io::Result<fs::File> {
        let resolved = fs::canonicalize(path)?;
        if !crate::classify::strip_verbatim_prefix(&resolved).starts_with(root) {
            return Err(io::Error::other("outside selected folder"));
        }
        solstone_folder_sync::files::open_local(&resolved)
    }

    fn private_intervals(&self) -> Option<&screenshots_source::privacy::History> {
        None
    }

    // Check the actual opened object after hydration, including a Game Bar
    // image that was indistinguishable from a photo at listing time.
    fn check_image(&self, path: &Path, file: &fs::File, bytes: &[u8]) -> io::Result<()> {
        if let Some(history) = self.private_intervals()
            && is_image_path(path)
            && (self.is_screenshot_by_name(path)
                || screenshots_source::rules::has_game_bar_marker(bytes))
        {
            history.check(path, &file.metadata()?)?;
        }
        Ok(())
    }

    fn read_file(&self, root: &Path, path: &Path, limit: u64) -> io::Result<Vec<u8>> {
        let file = self.open_file(root, path)?;
        if file.metadata()?.len() > limit {
            return Err(io::Error::other("file exceeds size limit"));
        }
        let mut bytes = Vec::new();
        (&file)
            .take(limit.saturating_add(1))
            .read_to_end(&mut bytes)?;
        self.check_image(path, &file, &bytes)?;
        if bytes.len() as u64 > limit {
            return Err(io::Error::other("file exceeds size limit"));
        }
        Ok(bytes)
    }

    /// Map filename -> stable file identity string for entries in `dir`,
    /// without opening individual files (placeholder-safe on NTFS/ReFS).
    fn file_ids_in_dir(&self, _dir: &Path) -> HashMap<OsString, String> {
        HashMap::new()
    }

    /// Read NTFS `:Zone.Identifier` metadata for a local (non-placeholder) file.
    /// Callers MUST verify `!is_placeholder(&meta)` before calling this.
    fn read_zone_identifier(&self, _root: &Path, _path: &Path) -> Option<ZoneIdentifier> {
        None
    }

    /// Whether directory entry metadata marks a hidden or system entry on Windows.
    fn is_hidden_or_system(&self, _meta: &fs::Metadata) -> bool {
        false
    }

    /// Whether directory entry metadata marks a Windows reparse point (junction/symlink).
    fn is_reparse_point(&self, _meta: &fs::Metadata) -> bool {
        false
    }

    /// Whether a directory entry is a symlink, NTFS junction, or non-cloud reparse point
    /// whose target must be confined inside the selected folder root. Cloud Files
    /// placeholders are NOT symlinks and return `Ok(false)`. Returns `Err` on I/O
    /// failures so callers mark the walk incomplete instead of dropping entries.
    fn is_symlink_or_non_cloud_reparse(
        &self,
        _path: &Path,
        sym_meta: &fs::Metadata,
    ) -> io::Result<bool> {
        Ok(sym_meta.file_type().is_symlink() || self.is_reparse_point(sym_meta))
    }

    /// Whether another disk is mounted at `path`, even while that disk is out.
    fn is_disk_mount(&self, path: &Path) -> bool {
        fs::read_link(path).is_ok_and(|target| target.to_string_lossy().starts_with(r"\\?\Volume{"))
    }

    /// Whether a file or folder entry is an online-only cloud placeholder.
    fn is_cloud_placeholder(&self, _path: &Path, meta: &fs::Metadata) -> bool {
        solstone_folder_sync::files::is_placeholder(meta)
    }

    /// Classify a directory entry's reparse-point and Cloud Files hydration state
    /// in a single platform query so Windows walks avoid querying `FileAttributeTagInfo`
    /// twice for hydrated cloud entries.
    fn classify_entry_reparse(
        &self,
        path: &Path,
        sym_meta: &fs::Metadata,
    ) -> io::Result<EntryReparseKind> {
        if self.is_symlink_or_non_cloud_reparse(path, sym_meta)? {
            Ok(EntryReparseKind::SymlinkOrNonCloud)
        } else if self.is_cloud_placeholder(path, sym_meta) {
            Ok(EntryReparseKind::CloudPlaceholder)
        } else {
            Ok(EntryReparseKind::Regular)
        }
    }

    /// Whether `path` sits inside a registered Cloud Files sync root (for example
    /// OneDrive, SharePoint, Dropbox, or iCloud Drive for Windows).
    fn is_cloud_folder(&self, _path: &Path) -> bool {
        false
    }

    /// Check whether `path` is still present under `root`. When `require_local`
    /// is `true`, the file must also be readable locally (never a dehydrated
    /// cloud placeholder). When `require_local` is `false`, online-only cloud
    /// placeholders count as present without triggering a download.
    fn path_present(&self, root: &Path, path: &Path, require_local: bool) -> bool {
        if require_local {
            return self.open_file(root, path).is_ok();
        }
        let Ok(sym_meta) = fs::symlink_metadata(path) else {
            return false;
        };
        if self.is_hidden_or_system(&sym_meta) {
            return false;
        }
        let canonical_root = crate::classify::normalize_path(root);
        match self.is_symlink_or_non_cloud_reparse(path, &sym_meta) {
            Ok(true) => {
                return crate::classify::symlink_stays_inside(&canonical_root, path)
                    && fs::metadata(path).is_ok_and(|m| m.is_file());
            }
            Err(_) => return false,
            Ok(false) => {}
        }
        crate::classify::path_starts_with_ci(
            &crate::classify::strip_verbatim_prefix(path),
            &canonical_root,
        ) && sym_meta.is_file()
    }

    /// Windows' own Screenshots folder resolved once for a walk, if available.
    /// Callers pass this to [`Self::is_screenshot_by_name_with_own`] to avoid
    /// repeating known-folder lookups on every directory entry.
    fn screenshots_own_folder(&self) -> Option<PathBuf> {
        None
    }

    /// Whether a file path looks like a Windows screenshot from its location or
    /// filename alone, without reading file contents (safe on online-only files).
    fn is_screenshot_by_name(&self, path: &Path) -> bool {
        path.file_stem()
            .and_then(|s| s.to_str())
            .is_some_and(screenshots_source::rules::has_name_stamp)
    }

    /// Like [`Self::is_screenshot_by_name`], reusing a pre-resolved Screenshots
    /// folder path from [`Self::screenshots_own_folder`].
    fn is_screenshot_by_name_with_own(&self, path: &Path, _own_folder: Option<&Path>) -> bool {
        self.is_screenshot_by_name(path)
    }

    /// Whether an already-confirmed-local image file has a content-based
    /// screenshot marker (e.g., Game Bar PNG marker), separate from path and
    /// filename checks. Returns `None` when the file could not be opened or
    /// read reliably (for example a sharing lock or concurrent dehydration) so
    /// callers fail closed instead of caching an unknown result as `false`.
    fn is_screenshot_by_content(
        &self,
        _root: &Path,
        _path: &Path,
        _extension: Option<&str>,
    ) -> Option<bool> {
        Some(false)
    }

    /// Platform-level reason automatic cloud downloads must wait right now
    /// (metered network, battery saver, suspending, or offline).
    fn cloud_download_pause_reason(&self) -> CloudDownloadPauseReason {
        CloudDownloadPauseReason::None
    }

    /// Ask the cloud sync provider to download one online-only file locally,
    /// waiting up to `timeout`. Never claims ownership of an already-local file.
    fn fetch_from_cloud(
        &self,
        _root: &Path,
        _path: &Path,
        _timeout: Duration,
    ) -> CloudFetchOutcome {
        CloudFetchOutcome::Failed
    }

    /// Selected photos must identify the file on the handle that did the download.
    fn fetch_cloud_photo(
        &self,
        root: &Path,
        path: &Path,
        timeout: Duration,
        _stamp: &mut Option<PhotoStamp>,
    ) -> CloudFetchOutcome {
        self.fetch_from_cloud(root, path, timeout)
    }

    fn release_cloud_job(&self, job: &crate::CloudReleaseJob) -> CloudReleaseOutcome {
        if job.photo_inode.is_some() {
            return CloudReleaseOutcome::KeepLocal;
        }
        self.release_cloud_download(
            &job.root,
            &job.abs_path,
            job.expected_size,
            job.expected_mtime_ns,
        )
    }

    /// Release the local copy of a file that THIS app previously downloaded,
    /// only if its size and modification time are still `(expected_size,
    /// expected_mtime_ns)` and neither the file nor an ancestor folder is pinned
    /// or modified. Returns a tri-state outcome distinguishing temporary busy
    /// refusals (retry later) from permanent safety refusals (keep local).
    fn release_cloud_download(
        &self,
        _root: &Path,
        _path: &Path,
        _expected_size: u64,
        _expected_mtime_ns: i128,
    ) -> CloudReleaseOutcome {
        CloudReleaseOutcome::KeepLocal
    }

    /// Convert a `convert_to_png_on_device` image (HEIC/HEIF/TIFF/GIF/BMP)
    /// into PNG (for screenshots) or JPEG/PNG (for photos).
    fn convert_image(
        &self,
        _bytes: &[u8],
        _kind: FileKind,
        _max_pixels: u64,
        _max_bytes: u64,
    ) -> Option<ConvertedImage> {
        None
    }

    /// Friendly host computer name sent on folder-photo collection metadata.
    fn device_name(&self) -> String {
        "Windows".to_owned()
    }

    /// Read the stable file identity string for a single path without hydrating
    /// cloud placeholders. Must agree identically with [`Self::file_ids_in_dir`].
    fn file_id_for_path(&self, path: &Path) -> Option<String> {
        let parent = path.parent()?;
        let name = path.file_name()?.to_os_string();
        self.file_ids_in_dir(parent).remove(&name)
    }

    /// Decode, apply EXIF orientation, downscale (`<= max_edge`, never
    /// upscaling), strip all metadata segments, and JPEG-encode a selected photo
    /// within `max_bytes`.
    fn prepare_photo_preview_512(
        &self,
        _bytes: &[u8],
        _max_edge: u32,
        _max_bytes: u64,
    ) -> Result<Vec<u8>, PhotoPrepareFailure> {
        Err(PhotoPrepareFailure::DecodeFailed(
            "photo preview encoder unavailable".to_owned(),
        ))
    }
}

#[derive(Clone, Copy)]
pub struct PhotoStamp {
    pub inode: (u64, u64),
    pub size_bytes: u64,
    pub mtime_ns: i128,
}

/// Called after a selected download, before decode or upload.
pub type OnCloudHydrated = Arc<dyn Fn(&Path, &str, PhotoStamp) + Send + Sync>;

/// Pure-tier `PhotoEdge` adapter over [`FolderPlatform`].
///
/// Enforces placeholder safety via `FolderPlatform::open_file` (on Windows,
/// `FILE_FLAG_OPEN_NO_RECALL | FILE_FLAG_OPEN_REPARSE_POINT` plus handle
/// re-validation and root confinement), guarantees ZERO hydration during
/// `inspect_metadata`, hydrates ONLY selected wanted items when `allow_remote`
/// is true, and records every read, hash, preview encode, and hydration on
/// `PhotoIoCounters`.
pub struct PlatformPhotoEdge {
    platform: Arc<dyn FolderPlatform>,
    counters: Arc<PhotoIoCounters>,
    on_cloud_hydrated: Option<OnCloudHydrated>,
}

impl PlatformPhotoEdge {
    #[must_use]
    pub fn new(
        platform: Arc<dyn FolderPlatform>,
        counters: Arc<PhotoIoCounters>,
        on_cloud_hydrated: Option<OnCloudHydrated>,
    ) -> Self {
        Self {
            platform,
            counters,
            on_cloud_hydrated,
        }
    }

    fn resolve_confined_file(
        &self,
        root: &Path,
        rel_path: &str,
    ) -> Result<(PathBuf, fs::Metadata, bool), PhotoPrepareFailure> {
        let segments = validate_confined_rel_path(rel_path).ok_or(PhotoPrepareFailure::Missing)?;
        if !root.exists() {
            return Err(PhotoPrepareFailure::Unmounted);
        }
        let canonical_root = normalize_path(root);
        let mut current = canonical_root.clone();
        for seg in &segments[..segments.len().saturating_sub(1)] {
            current.push(seg);
            let dir_meta = match fs::symlink_metadata(&current) {
                Ok(m) => m,
                Err(err) if err.kind() == io::ErrorKind::NotFound => {
                    return Err(PhotoPrepareFailure::Missing);
                }
                Err(err) => return Err(PhotoPrepareFailure::Unavailable(err.to_string())),
            };
            if self.platform.is_hidden_or_system(&dir_meta) {
                return Err(PhotoPrepareFailure::Missing);
            }
            let dir_link = matches!(
                self.platform
                    .classify_entry_reparse(&current, &dir_meta)
                    .map_err(|err| PhotoPrepareFailure::Unavailable(err.to_string()))?,
                EntryReparseKind::SymlinkOrNonCloud
            );
            if dir_link && !symlink_stays_inside(&canonical_root, &current) {
                return Err(PhotoPrepareFailure::Missing);
            }
        }
        current.push(segments[segments.len() - 1]);
        let abs_path = current;
        let sym_meta = match fs::symlink_metadata(&abs_path) {
            Ok(m) => m,
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                return Err(PhotoPrepareFailure::Missing);
            }
            Err(err) => return Err(PhotoPrepareFailure::Unavailable(err.to_string())),
        };
        if self.platform.is_hidden_or_system(&sym_meta) {
            return Err(PhotoPrepareFailure::Missing);
        }
        let reparse = self
            .platform
            .classify_entry_reparse(&abs_path, &sym_meta)
            .map_err(|err| PhotoPrepareFailure::Unavailable(err.to_string()))?;
        let is_link = reparse == EntryReparseKind::SymlinkOrNonCloud;
        if is_link && !symlink_stays_inside(&canonical_root, &abs_path) {
            return Err(PhotoPrepareFailure::Missing);
        }
        let (meta, is_placeholder) = if is_link {
            let target_meta = fs::metadata(&abs_path).map_err(|err| {
                if err.kind() == io::ErrorKind::NotFound {
                    PhotoPrepareFailure::Missing
                } else {
                    PhotoPrepareFailure::Unavailable(err.to_string())
                }
            })?;
            let ph = self.platform.is_cloud_placeholder(&abs_path, &target_meta);
            (target_meta, ph)
        } else {
            (sym_meta, reparse == EntryReparseKind::CloudPlaceholder)
        };
        if !meta.is_file() {
            return Err(PhotoPrepareFailure::Missing);
        }
        if !path_starts_with_ci(&strip_verbatim_prefix(&abs_path), &canonical_root) {
            return Err(PhotoPrepareFailure::Missing);
        }
        Ok((abs_path, meta, is_placeholder))
    }

    fn ensure_local_for_selected(
        &self,
        root: &Path,
        rel_path: &str,
        allow_remote: bool,
    ) -> Result<(PathBuf, PathBuf), PhotoPrepareFailure> {
        let canonical_root = normalize_path(root);
        let (abs_path, _meta, is_placeholder) =
            self.resolve_confined_file(&canonical_root, rel_path)?;
        if is_placeholder {
            if !allow_remote {
                return Err(PhotoPrepareFailure::CloudWaiting);
            }
            let mut stamp = None;
            match self.platform.fetch_cloud_photo(
                &canonical_root,
                &abs_path,
                CLOUD_PER_FILE_TIMEOUT,
                &mut stamp,
            ) {
                CloudFetchOutcome::Downloaded => {
                    self.counters.record_remote_hydration();
                    if let (Some(stamp), Some(hook)) = (stamp, &self.on_cloud_hydrated) {
                        hook(&canonical_root, rel_path, stamp);
                    }
                }
                CloudFetchOutcome::AlreadyLocal => {}
                CloudFetchOutcome::Failed => return Err(PhotoPrepareFailure::CloudWaiting),
            }
        }
        Ok((canonical_root, abs_path))
    }

    fn read_confined_bounded(
        &self,
        canonical_root: &Path,
        abs_path: &Path,
        max_bytes: u64,
    ) -> Result<Vec<u8>, PhotoPrepareFailure> {
        let file = self
            .platform
            .open_file(canonical_root, abs_path)
            .map_err(map_open_error)?;
        let len = file
            .metadata()
            .map_err(|err| PhotoPrepareFailure::Unavailable(err.to_string()))?
            .len();
        if len > max_bytes {
            return Err(PhotoPrepareFailure::ExceedsMaxBytes);
        }
        let mut bytes = Vec::with_capacity(usize::try_from(len).unwrap_or(0).min(8 * 1024 * 1024));
        (&file)
            .take(max_bytes.saturating_add(1))
            .read_to_end(&mut bytes)
            .map_err(|err| PhotoPrepareFailure::Unavailable(err.to_string()))?;
        self.platform
            .check_image(abs_path, &file, &bytes)
            .map_err(map_open_error)?;
        if bytes.len() as u64 > max_bytes {
            return Err(PhotoPrepareFailure::ExceedsMaxBytes);
        }
        Ok(bytes)
    }
}

pub(crate) fn validate_confined_rel_path(rel_path: &str) -> Option<Vec<&str>> {
    if rel_path.is_empty()
        || rel_path.starts_with('/')
        || rel_path.ends_with('/')
        || rel_path.contains('\\')
        || rel_path.contains('\0')
        || rel_path.contains(':')
    {
        return None;
    }
    let mut out = Vec::new();
    for seg in rel_path.split('/') {
        if seg.is_empty() || seg == "." || seg == ".." {
            return None;
        }
        let mut comps = Path::new(seg).components();
        match (comps.next(), comps.next()) {
            (Some(Component::Normal(_)), None) => out.push(seg),
            _ => return None,
        }
    }
    (!out.is_empty()).then_some(out)
}

fn map_open_error(err: io::Error) -> PhotoPrepareFailure {
    if err.kind() == io::ErrorKind::NotFound {
        PhotoPrepareFailure::Missing
    } else {
        PhotoPrepareFailure::Unavailable(err.to_string())
    }
}

impl PhotoEdge for PlatformPhotoEdge {
    fn stat_photo(&self, root: &Path, rel_path: &str) -> PhotoFileStat {
        match self.resolve_confined_file(root, rel_path) {
            Ok((abs_path, meta, is_placeholder)) => {
                let inode = self
                    .platform
                    .file_id_for_path(&abs_path)
                    .map(|id| file_id_to_inode(&id));
                let mtime_ms = meta.modified().map(system_time_ms).unwrap_or(0);
                PhotoFileStat::Present {
                    inode,
                    size_bytes: meta.len(),
                    mtime_ms,
                    resident: !is_placeholder,
                    is_placeholder,
                }
            }
            Err(PhotoPrepareFailure::Unmounted) => PhotoFileStat::Unmounted,
            Err(PhotoPrepareFailure::Missing) => PhotoFileStat::Missing,
            Err(_) => PhotoFileStat::Unavailable,
        }
    }

    fn inspect_metadata(
        &self,
        root: &Path,
        rel_path: &str,
        sidecar_rel_path: Option<&str>,
        sidecar_state: SidecarPairingState,
        _allow_remote: bool,
    ) -> PhotoEdgeMetadataResult {
        // Unselected metadata probes NEVER hydrate Cloud Files placeholders,
        // regardless of `_allow_remote`.
        let canonical_root = normalize_path(root);
        let (abs_path, _meta, is_placeholder) =
            match self.resolve_confined_file(&canonical_root, rel_path) {
                Ok(v) => v,
                Err(_) => return PhotoEdgeMetadataResult::Unavailable,
            };
        if is_placeholder {
            return PhotoEdgeMetadataResult::CloudOnly;
        }
        let mut file = match self.platform.open_file(&canonical_root, &abs_path) {
            Ok(f) => f,
            Err(_) => return PhotoEdgeMetadataResult::Unavailable,
        };
        let extracted = match inspect_still_header(&mut file) {
            Ok(Some(meta)) => meta,
            Ok(None) => return PhotoEdgeMetadataResult::NotSupportedStill,
            Err(_) => return PhotoEdgeMetadataResult::Unavailable,
        };

        let sidecar_bytes = if sidecar_state == SidecarPairingState::Unique
            && let Some(sp) = sidecar_rel_path
            && let Ok((sc_abs, _sc_meta, sc_placeholder)) =
                self.resolve_confined_file(&canonical_root, sp)
            && !sc_placeholder
            && let Ok(sc_file) = self.platform.open_file(&canonical_root, &sc_abs)
        {
            let mut buf = Vec::new();
            match sc_file.take(MAX_SIDECAR_BYTES + 1).read_to_end(&mut buf) {
                Ok(_) if buf.len() as u64 <= MAX_SIDECAR_BYTES => Some(buf),
                _ => None,
            }
        } else {
            None
        };

        let merged = finalize_edge_metadata(
            extracted,
            sidecar_state,
            sidecar_bytes.as_deref(),
            &self.counters,
        );
        PhotoEdgeMetadataResult::Extracted(Box::new(merged))
    }

    fn hash_accessible_original(
        &self,
        root: &Path,
        rel_path: &str,
        max_bytes: u64,
        allow_remote: bool,
    ) -> Result<(String, u64), PhotoPrepareFailure> {
        let (canonical_root, abs_path) =
            self.ensure_local_for_selected(root, rel_path, allow_remote)?;
        let mut file = self
            .platform
            .open_file(&canonical_root, &abs_path)
            .map_err(map_open_error)?;
        let len = file
            .metadata()
            .map_err(|err| PhotoPrepareFailure::Unavailable(err.to_string()))?
            .len();
        if len > max_bytes {
            return Err(PhotoPrepareFailure::ExceedsMaxBytes);
        }
        let mut hasher = Sha256::new();
        let mut total = 0u64;
        let mut buf = [0u8; 64 * 1024];
        loop {
            let n = file
                .read(&mut buf)
                .map_err(|err| PhotoPrepareFailure::Unavailable(err.to_string()))?;
            if n == 0 {
                break;
            }
            total = total.saturating_add(n as u64);
            if total > max_bytes {
                return Err(PhotoPrepareFailure::ExceedsMaxBytes);
            }
            hasher.update(&buf[..n]);
        }
        self.counters.record_full_read();
        self.counters.record_original_hash();
        let digest = hasher.finalize();
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        Ok((hex, total))
    }

    fn read_original_for_upload(
        &self,
        root: &Path,
        rel_path: &str,
        max_bytes: u64,
        allow_remote: bool,
    ) -> Result<PreparedPhotoBytes, PhotoPrepareFailure> {
        let (canonical_root, abs_path) =
            self.ensure_local_for_selected(root, rel_path, allow_remote)?;
        let bytes = self.read_confined_bounded(&canonical_root, &abs_path, max_bytes)?;
        self.counters.record_full_read();
        self.counters.record_original_hash();
        self.counters.record_original_preparation();
        let digest = Sha256::digest(&bytes);
        let original_sha256: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        Ok(PreparedPhotoBytes {
            bytes,
            original_sha256: Some(original_sha256),
        })
    }

    fn prepare_preview_512(
        &self,
        root: &Path,
        rel_path: &str,
        max_edge: u32,
        max_bytes: u64,
        allow_remote: bool,
    ) -> Result<Vec<u8>, PhotoPrepareFailure> {
        let (canonical_root, abs_path) =
            self.ensure_local_for_selected(root, rel_path, allow_remote)?;
        let bytes =
            self.read_confined_bounded(&canonical_root, &abs_path, MAX_PREVIEW_SOURCE_BYTES)?;
        self.counters.record_full_read();
        let preview = self
            .platform
            .prepare_photo_preview_512(&bytes, max_edge, max_bytes)?;
        if preview.len() as u64 > max_bytes || jpeg_has_metadata_segments(&preview) {
            return Err(PhotoPrepareFailure::DecodeFailed(
                "prepared preview violated size or metadata-strip invariant".to_owned(),
            ));
        }
        self.counters.record_preview_preparation();
        Ok(preview)
    }
}
