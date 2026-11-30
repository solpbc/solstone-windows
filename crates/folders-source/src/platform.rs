// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Platform seam for the folder source: clock, local UTC offset, home folder,
//! per-directory stable file IDs, NTFS `Zone.Identifier` reads, Windows file
//! attribute checks, screenshot recognition, and on-device image conversion.

use std::collections::HashMap;
use std::ffi::OsString;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{fs, io};

use crate::stamp::Stamp;
use crate::types::{CloudDownloadPauseReason, CloudFetchOutcome, CloudReleaseOutcome, FileKind};
use crate::zone_identifier::ZoneIdentifier;

/// Converted image bytes ready to attach as a companion upload part.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConvertedImage {
    pub bytes: Vec<u8>,
    pub extension: &'static str,
    pub content_type: &'static str,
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

    fn read_file(&self, root: &Path, path: &Path, limit: u64) -> io::Result<Vec<u8>> {
        let file = self.open_file(root, path)?;
        if file.metadata()?.len() > limit {
            return Err(io::Error::other("file exceeds size limit"));
        }
        let mut bytes = Vec::new();
        file.take(limit.saturating_add(1)).read_to_end(&mut bytes)?;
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

    /// Whether a file or folder entry is an online-only cloud placeholder.
    fn is_cloud_placeholder(&self, _path: &Path, meta: &fs::Metadata) -> bool {
        solstone_folder_sync::files::is_placeholder(meta)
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

    /// Whether a file path looks like a Windows screenshot from its location or
    /// filename alone, without reading file contents (safe on online-only files).
    fn is_screenshot_by_name(&self, path: &Path) -> bool {
        path.file_stem()
            .and_then(|s| s.to_str())
            .is_some_and(screenshots_source::rules::has_name_stamp)
    }

    /// Whether an already-confirmed-local image file is a Windows screenshot
    /// (inside Windows' Screenshots folder, Snipping Tool / legacy filename,
    /// or Game Bar PNG marker).
    fn is_screenshot(&self, _root: &Path, _path: &Path, _extension: Option<&str>) -> bool {
        false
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
}
