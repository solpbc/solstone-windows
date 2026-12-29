// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Windows platform hooks for the folder source: local clock/offset,
//! `%USERPROFILE%`, NTFS/ReFS directory file IDs, `:Zone.Identifier` alternate
//! data stream reads (without hydrating cloud placeholders), Cloud Files API
//! (`CfApi`) sync-root detection, bounded hydration with timeout, bounded
//! safe release of app-downloaded copies, hidden/system and reparse-point
//! attribute checks, Windows screenshot recognition, and WIC image conversion.

use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use folders_source::{
    classify::path_starts_with_ci, CloudDownloadPauseReason, CloudFetchOutcome,
    CloudReleaseOutcome, ConvertedImage, EntryReparseKind, FileKind, FolderPlatform,
    ZoneIdentifier,
};
#[cfg(any(windows, test))]
use solstone_folder_sync::files as folder_sync;
use solstone_folder_sync::photo_sync::PhotoPrepareFailure;

const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
const GAME_BAR_KEYWORD: &[u8; 18] = b"Microsoft.GameDVR.";
const MAX_PNG_CHUNKS: usize = 4_096;

#[cfg(windows)]
const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
#[cfg(windows)]
const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;
#[cfg(any(windows, test))]
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
#[cfg(windows)]
const FILE_ATTRIBUTE_OFFLINE: u32 = 0x1000;
#[cfg(windows)]
const FILE_ATTRIBUTE_RECALL_ON_OPEN: u32 = 0x0004_0000;
#[cfg(windows)]
const FILE_ATTRIBUTE_PINNED: u32 = 0x0008_0000;
#[cfg(windows)]
const FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;
#[cfg(any(windows, test))]
const IO_REPARSE_TAG_CLOUD_VALUE: u32 = 0x9000_001A;
#[cfg(any(windows, test))]
const IO_REPARSE_TAG_CLOUD_MASK_VALUE: u32 = 0x0000_F000;
#[cfg(any(windows, test))]
const IO_REPARSE_TAG_ONEDRIVE_VALUE: u32 = 0x8000_0021;
#[cfg(windows)]
const MAX_ZONE_ID_BYTES: u64 = 16 * 1024;
#[cfg(windows)]
const PLACEHOLDER_INFO_BUF_BYTES: usize = 5120;
#[cfg(windows)]
const WINDOWS_TICKS_TO_UNIX_EPOCH: i128 = 116_444_736_000_000_000;
#[cfg(windows)]
const CANCEL_WAIT_MS: u32 = 2_000;
#[cfg(windows)]
const RELEASE_CALL_TIMEOUT: Duration = Duration::from_secs(5);
#[cfg(windows)]
const MAX_CONCURRENT_RELEASE_THREADS: usize = 4;

static SYSTEM_SUSPENDING: AtomicBool = AtomicBool::new(false);
#[cfg(windows)]
static ACTIVE_RELEASE_THREADS: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

/// Mark whether Windows is currently suspending/sleeping so automatic cloud
/// downloads pause immediately.
pub fn set_system_suspending(suspending: bool) {
    SYSTEM_SUSPENDING.store(suspending, Ordering::Release);
}

/// Windows implementation of [`FolderPlatform`].
#[derive(Debug, Default)]
pub struct WindowsFolders;

impl FolderPlatform for WindowsFolders {
    fn now_ms(&self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
            .unwrap_or(0)
    }

    fn offset_s_at(&self, epoch_secs: i64) -> i32 {
        let Ok(secs) = u64::try_from(epoch_secs) else {
            return 0;
        };
        crate::WindowsLocalOffset
            .local_utc_offset_seconds(secs)
            .ok()
            .and_then(|offset| i32::try_from(offset).ok())
            .unwrap_or(0)
    }

    fn home_dir(&self) -> PathBuf {
        std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map(PathBuf::from)
            .unwrap_or_else(crate::local_data_root)
    }

    #[cfg(windows)]
    fn open_file(&self, root: &Path, path: &Path) -> std::io::Result<fs::File> {
        use std::io;
        use std::os::windows::fs::OpenOptionsExt;
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::Storage::FileSystem::{
            FILE_FLAG_OPEN_NO_RECALL, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_DELETE,
            FILE_SHARE_READ, FILE_SHARE_WRITE,
        };

        // Pre-check on an attribute-only reparse handle before opening for read
        // so hidden/system files, non-cloud reparse points, and dehydrated cloud
        // placeholders are rejected without requesting a data open.
        let pre_tag = cfapi::query_attribute_tag(path)?;
        if is_hidden_or_system_attrs(pre_tag.FileAttributes)
            || (pre_tag.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
                && !is_cloud_reparse_tag(pre_tag.ReparseTag))
            || cfapi::is_dehydrated_placeholder(pre_tag.FileAttributes, pre_tag.ReparseTag)
        {
            return Err(io::Error::other("file is not available locally"));
        }

        // Open without recalling cloud data and without following symlinks/junctions.
        // Re-validate attributes, reparse tag, placeholder hydration state, and final
        // path on this exact handle before returning it for reading.
        let file = fs::OpenOptions::new()
            .read(true)
            .share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE).0)
            .custom_flags((FILE_FLAG_OPEN_NO_RECALL | FILE_FLAG_OPEN_REPARSE_POINT).0)
            .open(path)?;
        let handle = HANDLE(file.as_raw_handle());
        let tag_info = cfapi::handle_attribute_tag(handle)?;
        if is_hidden_or_system_attrs(tag_info.FileAttributes) {
            return Err(io::Error::other("file is not available locally"));
        }
        if tag_info.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
            && !is_cloud_reparse_tag(tag_info.ReparseTag)
        {
            return Err(io::Error::other("file is not available locally"));
        }
        if cfapi::is_dehydrated_placeholder(tag_info.FileAttributes, tag_info.ReparseTag) {
            return Err(io::Error::other("file is not available locally"));
        }
        let resolved = cfapi::final_path_by_handle(handle)?;
        if !path_starts_with_ci(
            &folders_source::classify::strip_verbatim_prefix(&resolved),
            &folders_source::classify::strip_verbatim_prefix(root),
        ) {
            return Err(io::Error::other("outside selected folder"));
        }
        Ok(file)
    }

    fn file_ids_in_dir(&self, dir: &Path) -> HashMap<OsString, String> {
        crate::dir_file_ids::file_ids_in_dir(dir)
            .into_iter()
            .map(|(name, id)| (OsString::from(name), id))
            .collect()
    }

    fn read_zone_identifier(&self, root: &Path, path: &Path) -> Option<ZoneIdentifier> {
        read_zone_identifier(root, path)
    }

    fn is_hidden_or_system(&self, meta: &fs::Metadata) -> bool {
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            is_hidden_or_system_attrs(meta.file_attributes())
        }
        #[cfg(not(windows))]
        {
            let _ = meta;
            false
        }
    }

    fn is_reparse_point(&self, meta: &fs::Metadata) -> bool {
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
        }
        #[cfg(not(windows))]
        {
            let _ = meta;
            false
        }
    }

    fn is_symlink_or_non_cloud_reparse(
        &self,
        path: &Path,
        sym_meta: &fs::Metadata,
    ) -> std::io::Result<bool> {
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if sym_meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0 {
                return Ok(false);
            }
            cfapi::query_attribute_tag(path).map(|info| !is_cloud_reparse_tag(info.ReparseTag))
        }
        #[cfg(not(windows))]
        {
            let _ = path;
            Ok(sym_meta.file_type().is_symlink() || self.is_reparse_point(sym_meta))
        }
    }

    fn is_cloud_placeholder(&self, path: &Path, meta: &fs::Metadata) -> bool {
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            let attrs = meta.file_attributes();
            if folder_sync::is_placeholder(meta) || attrs_are_online_only(attrs) {
                return true;
            }
            if attrs & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                if let Ok(info) = cfapi::query_attribute_tag(path) {
                    return cfapi::is_dehydrated_placeholder(info.FileAttributes, info.ReparseTag);
                }
            }
            false
        }
        #[cfg(not(windows))]
        {
            let _ = (path, meta);
            false
        }
    }

    fn classify_entry_reparse(
        &self,
        path: &Path,
        sym_meta: &fs::Metadata,
    ) -> std::io::Result<EntryReparseKind> {
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            classify_win_reparse(
                sym_meta.file_attributes(),
                || {
                    cfapi::query_attribute_tag(path)
                        .map(|info| (info.FileAttributes, info.ReparseTag))
                },
                cfapi::is_partial_cloud_placeholder,
            )
        }
        #[cfg(not(windows))]
        {
            if self.is_symlink_or_non_cloud_reparse(path, sym_meta)? {
                Ok(EntryReparseKind::SymlinkOrNonCloud)
            } else if self.is_cloud_placeholder(path, sym_meta) {
                Ok(EntryReparseKind::CloudPlaceholder)
            } else {
                Ok(EntryReparseKind::Regular)
            }
        }
    }

    fn is_cloud_folder(&self, path: &Path) -> bool {
        #[cfg(windows)]
        {
            cfapi::is_under_sync_root(path)
        }
        #[cfg(not(windows))]
        {
            let _ = path;
            false
        }
    }

    fn private_intervals(&self) -> Option<&screenshots_source::privacy::History> {
        Some(crate::screenshots::private_intervals())
    }

    fn screenshots_own_folder(&self) -> Option<PathBuf> {
        crate::screenshots::own_folder()
    }

    fn is_screenshot_by_name(&self, path: &Path) -> bool {
        let own = crate::screenshots::own_folder();
        self.is_screenshot_by_name_with_own(path, own.as_deref())
    }

    fn is_screenshot_by_name_with_own(&self, path: &Path, own_folder: Option<&Path>) -> bool {
        if let Some(own) = own_folder {
            if path_starts_with_ci(path, own) {
                return true;
            }
        }
        path.file_stem()
            .and_then(|s| s.to_str())
            .is_some_and(screenshots_source::rules::has_name_stamp)
    }

    fn is_screenshot_by_content(
        &self,
        root: &Path,
        path: &Path,
        extension: Option<&str>,
    ) -> Option<bool> {
        if !extension.is_some_and(|ext| ext.eq_ignore_ascii_case("png")) {
            return Some(false);
        }
        let mut file = self.open_file(root, path).ok()?;
        try_png_has_game_bar_marker_bounded(&mut file).ok()
    }

    fn cloud_download_pause_reason(&self) -> CloudDownloadPauseReason {
        if SYSTEM_SUSPENDING.load(Ordering::Acquire) {
            return CloudDownloadPauseReason::SystemSuspending;
        }
        if !crate::network_available() {
            return CloudDownloadPauseReason::Offline;
        }
        let cost = crate::connection_cost();
        if matches!(
            cost.kind,
            crate::PlatformConnectionCostKind::Fixed | crate::PlatformConnectionCostKind::Variable
        ) || cost.roaming
            || cost.background_restricted
        {
            return CloudDownloadPauseReason::MeteredNetwork;
        }
        if crate::battery_saver_on() {
            return CloudDownloadPauseReason::BatterySaver;
        }
        CloudDownloadPauseReason::None
    }

    fn fetch_from_cloud(&self, root: &Path, path: &Path, timeout: Duration) -> CloudFetchOutcome {
        #[cfg(windows)]
        {
            cfapi::fetch_from_cloud_win(root, path, timeout, None)
        }
        #[cfg(not(windows))]
        {
            let _ = (root, path, timeout);
            CloudFetchOutcome::Failed
        }
    }

    #[cfg(windows)]
    fn fetch_cloud_photo(
        &self,
        root: &Path,
        path: &Path,
        timeout: Duration,
        stamp: &mut Option<folders_source::PhotoStamp>,
    ) -> CloudFetchOutcome {
        cfapi::fetch_from_cloud_win(root, path, timeout, Some(stamp))
    }

    #[cfg(windows)]
    fn release_cloud_job(&self, job: &folders_source::CloudReleaseJob) -> CloudReleaseOutcome {
        release_cloud_download_bounded(
            &job.root,
            &job.abs_path,
            job.expected_size,
            job.expected_mtime_ns,
            job.photo_inode,
        )
    }

    fn release_cloud_download(
        &self,
        root: &Path,
        path: &Path,
        expected_size: u64,
        expected_mtime_ns: i128,
    ) -> CloudReleaseOutcome {
        #[cfg(windows)]
        {
            release_cloud_download_bounded(root, path, expected_size, expected_mtime_ns, None)
        }
        #[cfg(not(windows))]
        {
            let _ = (root, path, expected_size, expected_mtime_ns);
            CloudReleaseOutcome::KeepLocal
        }
    }

    fn convert_image(
        &self,
        bytes: &[u8],
        kind: FileKind,
        max_pixels: u64,
        max_bytes: u64,
    ) -> Option<ConvertedImage> {
        match kind {
            FileKind::Screenshot => {
                crate::screenshots::to_png_with_limits(bytes, max_pixels, max_bytes)
                    .ok()
                    .map(|out| ConvertedImage {
                        bytes: out,
                        extension: "png",
                        content_type: "image/png",
                    })
            }
            FileKind::Photo => {
                crate::screenshots::to_jpeg_with_limits(bytes, max_pixels, max_bytes)
                    .map(|out| ConvertedImage {
                        bytes: out,
                        extension: "jpg",
                        content_type: "image/jpeg",
                    })
                    .or_else(|_| {
                        crate::screenshots::to_png_with_limits(bytes, max_pixels, max_bytes).map(
                            |out| ConvertedImage {
                                bytes: out,
                                extension: "png",
                                content_type: "image/png",
                            },
                        )
                    })
                    .ok()
            }
            _ => None,
        }
    }

    fn device_name(&self) -> String {
        std::env::var("COMPUTERNAME")
            .ok()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty() && s.len() <= 64)
            .unwrap_or_else(|| "Windows".to_owned())
    }

    fn file_id_for_path(&self, path: &Path) -> Option<String> {
        crate::dir_file_ids::file_id_for_path(path)
    }

    fn prepare_photo_preview_512(
        &self,
        bytes: &[u8],
        max_edge: u32,
        max_bytes: u64,
    ) -> Result<Vec<u8>, PhotoPrepareFailure> {
        crate::screenshots::prepare_photo_preview_512(bytes, max_edge, max_bytes)
    }
}

/// Scan PNG chunk headers sequentially using `Seek` to skip pixel payloads (`IDAT`)
/// and check only the 18-byte keyword prefix of `iTXt` chunks for Windows Game Bar's
/// `Microsoft.GameDVR.` marker. Bounded at `MAX_PNG_CHUNKS` chunks with checked
/// arithmetic so multi-MB non-Game-Bar PNG photos incur `< 4 KiB` of reads.
/// Returns `Ok(false)` for valid non-Game-Bar PNGs and truncated/non-PNG files,
/// and `Err` on underlying OS I/O errors so callers never cache an unknown probe.
pub(crate) fn try_png_has_game_bar_marker_bounded<R: Read + Seek>(
    reader: &mut R,
) -> std::io::Result<bool> {
    let file_len = reader.seek(SeekFrom::End(0))?;
    if file_len < 8 {
        return Ok(false);
    }
    reader.seek(SeekFrom::Start(0))?;
    let mut sig = [0u8; 8];
    match reader.read_exact(&mut sig) {
        Ok(()) => {}
        Err(err) if err.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(false),
        Err(err) => return Err(err),
    }
    if &sig != PNG_SIGNATURE {
        return Ok(false);
    }
    let mut pos: u64 = 8;
    for _ in 0..MAX_PNG_CHUNKS {
        if pos.checked_add(8).is_none_or(|end| end > file_len) {
            return Ok(false);
        }
        let mut header = [0u8; 8];
        match reader.read_exact(&mut header) {
            Ok(()) => {}
            Err(err) if err.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(false),
            Err(err) => return Err(err),
        }
        let chunk_len = u64::from(u32::from_be_bytes([
            header[0], header[1], header[2], header[3],
        ]));
        let kind = [header[4], header[5], header[6], header[7]];
        let Some(data_start) = pos.checked_add(8) else {
            return Ok(false);
        };
        let Some(next_pos) = data_start
            .checked_add(chunk_len)
            .and_then(|end| end.checked_add(4))
        else {
            return Ok(false);
        };
        if next_pos > file_len {
            return Ok(false);
        }
        if &kind == b"iTXt" && chunk_len >= GAME_BAR_KEYWORD.len() as u64 {
            let mut prefix = [0u8; 18];
            match reader.read_exact(&mut prefix) {
                Ok(()) => {}
                Err(err) if err.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(false),
                Err(err) => return Err(err),
            }
            if &prefix == GAME_BAR_KEYWORD {
                return Ok(true);
            }
        }
        if &kind == b"IEND" {
            return Ok(false);
        }
        reader.seek(SeekFrom::Start(next_pos))?;
        pos = next_pos;
    }
    Ok(false)
}

#[cfg(test)]
pub(crate) fn png_has_game_bar_marker_bounded<R: Read + Seek>(reader: &mut R) -> bool {
    try_png_has_game_bar_marker_bounded(reader).unwrap_or(false)
}

#[cfg(windows)]
fn is_hidden_or_system_attrs(attrs: u32) -> bool {
    attrs & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM) != 0
}

#[cfg(windows)]
fn attrs_are_online_only(attrs: u32) -> bool {
    attrs
        & (FILE_ATTRIBUTE_OFFLINE
            | FILE_ATTRIBUTE_RECALL_ON_OPEN
            | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS)
        != 0
}

#[cfg(any(windows, test))]
fn is_cloud_reparse_tag(tag: u32) -> bool {
    (tag & !IO_REPARSE_TAG_CLOUD_MASK_VALUE) == IO_REPARSE_TAG_CLOUD_VALUE
        || tag == IO_REPARSE_TAG_ONEDRIVE_VALUE
}

/// Pure Windows reparse/cloud-placeholder classifier. When
/// `FILE_ATTRIBUTE_REPARSE_POINT` is set, the reparse tag is always inspected
/// before any online-only/placeholder check so an offline-attributed symlink
/// or junction still classifies as `SymlinkOrNonCloud` and stays root-confined.
#[cfg(any(windows, test))]
fn classify_win_reparse(
    sym_attrs: u32,
    query_tag: impl FnOnce() -> std::io::Result<(u32, u32)>,
    is_partial_cloud: impl FnOnce(u32, u32) -> bool,
) -> std::io::Result<EntryReparseKind> {
    if sym_attrs & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        let (tag_attrs, reparse_tag) = query_tag()?;
        if tag_attrs & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            if !is_cloud_reparse_tag(reparse_tag) {
                return Ok(EntryReparseKind::SymlinkOrNonCloud);
            }
            if folder_sync::attrs_are_placeholder(tag_attrs)
                || is_partial_cloud(tag_attrs, reparse_tag)
            {
                return Ok(EntryReparseKind::CloudPlaceholder);
            }
            return Ok(EntryReparseKind::CloudHydrated);
        }
        return Ok(if folder_sync::attrs_are_placeholder(tag_attrs) {
            EntryReparseKind::CloudPlaceholder
        } else {
            EntryReparseKind::Regular
        });
    }
    Ok(if folder_sync::attrs_are_placeholder(sym_attrs) {
        EntryReparseKind::CloudPlaceholder
    } else {
        EntryReparseKind::Regular
    })
}

#[cfg(windows)]
fn is_pin_safe_to_release(
    attrs: u32,
    pin_state: windows::Win32::Storage::CloudFilters::CF_PIN_STATE,
) -> bool {
    use windows::Win32::Storage::CloudFilters::{CF_PIN_STATE_UNPINNED, CF_PIN_STATE_UNSPECIFIED};
    attrs & FILE_ATTRIBUTE_PINNED == 0
        && matches!(pin_state, CF_PIN_STATE_UNSPECIFIED | CF_PIN_STATE_UNPINNED)
}

#[cfg(windows)]
fn wide_null(path: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    wide.push(0);
    wide
}

/// Run synchronous CfApi release calls on a bounded worker thread so a stalled
/// sync provider can never wedge the folder worker past [`RELEASE_CALL_TIMEOUT`].
#[cfg(windows)]
fn release_cloud_download_bounded(
    root: &Path,
    path: &Path,
    expected_size: u64,
    expected_mtime_ns: i128,
    photo_inode: Option<(u64, u64)>,
) -> CloudReleaseOutcome {
    struct ReleaseThreadSlot;
    impl Drop for ReleaseThreadSlot {
        fn drop(&mut self) {
            ACTIVE_RELEASE_THREADS.fetch_sub(1, Ordering::AcqRel);
        }
    }

    let prev = ACTIVE_RELEASE_THREADS.fetch_add(1, Ordering::AcqRel);
    if prev >= MAX_CONCURRENT_RELEASE_THREADS {
        ACTIVE_RELEASE_THREADS.fetch_sub(1, Ordering::AcqRel);
        return CloudReleaseOutcome::Busy;
    }

    let root_owned = root.to_path_buf();
    let path_owned = path.to_path_buf();
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let spawned = std::thread::Builder::new()
        .name("cloud-release".into())
        .spawn(move || {
            let _slot = ReleaseThreadSlot;
            let outcome = cfapi::release_cloud_download_sync(
                &root_owned,
                &path_owned,
                expected_size,
                expected_mtime_ns,
                photo_inode,
            );
            let _ = tx.send(outcome);
        });
    if spawned.is_err() {
        ACTIVE_RELEASE_THREADS.fetch_sub(1, Ordering::AcqRel);
        return CloudReleaseOutcome::Busy;
    }
    release_result(&rx, RELEASE_CALL_TIMEOUT, photo_inode.is_some())
}

// The thread can still succeed after timeout. A retry could release a
// selected photo the owner has since opened again.
#[cfg(any(windows, test))]
fn release_result(
    rx: &std::sync::mpsc::Receiver<CloudReleaseOutcome>,
    timeout: Duration,
    selected: bool,
) -> CloudReleaseOutcome {
    rx.recv_timeout(timeout).unwrap_or(if selected {
        CloudReleaseOutcome::KeepLocal
    } else {
        CloudReleaseOutcome::Busy
    })
}

#[test]
fn selected_photo_does_not_retry_an_unknown_release_result() {
    let (tx, rx) = std::sync::mpsc::channel();
    assert_eq!(
        release_result(&rx, Duration::ZERO, true),
        CloudReleaseOutcome::KeepLocal
    );
    tx.send(CloudReleaseOutcome::Released).unwrap();
    assert_eq!(rx.recv().unwrap(), CloudReleaseOutcome::Released);
    tx.send(CloudReleaseOutcome::Busy).unwrap();
    assert_eq!(
        release_result(&rx, Duration::ZERO, true),
        CloudReleaseOutcome::Busy
    );
}

/// Narrow unsafe quarantine for Win32 handle/reparse queries and Windows Cloud
/// Files API (`cldapi.dll`) calls.
#[cfg(windows)]
#[allow(unsafe_code)]
mod cfapi {
    use super::*;
    use std::ffi::c_void;
    use std::io;
    use std::mem::{offset_of, size_of};
    use std::os::windows::ffi::OsStringExt;
    use windows::core::{HRESULT, PCWSTR};
    use windows::Win32::Foundation::{
        CloseHandle, ERROR_CLOUD_FILE_CONNECTED_PROVIDER_ONLY,
        ERROR_CLOUD_FILE_DEHYDRATION_DISALLOWED, ERROR_CLOUD_FILE_IN_USE,
        ERROR_CLOUD_FILE_NETWORK_UNAVAILABLE, ERROR_CLOUD_FILE_NOT_SUPPORTED,
        ERROR_CLOUD_FILE_PROVIDER_NOT_RUNNING, ERROR_CLOUD_FILE_PROVIDER_TERMINATED,
        ERROR_CLOUD_FILE_REQUEST_ABORTED, ERROR_CLOUD_FILE_REQUEST_CANCELED,
        ERROR_CLOUD_FILE_REQUEST_TIMEOUT, ERROR_CLOUD_FILE_UNSUCCESSFUL,
        ERROR_CLOUD_FILE_US_MESSAGE_TIMEOUT, ERROR_IO_PENDING, ERROR_LOCK_VIOLATION,
        ERROR_OPLOCK_NOT_GRANTED, ERROR_SHARING_VIOLATION, HANDLE, WAIT_OBJECT_0,
    };
    use windows::Win32::Storage::CloudFilters::{
        CfCloseHandle, CfDehydratePlaceholder, CfGetPlaceholderInfo,
        CfGetPlaceholderStateFromAttributeTag, CfGetSyncRootInfoByPath,
        CfGetWin32HandleFromProtectedHandle, CfHydratePlaceholder, CfOpenFileWithOplock,
        CfReferenceProtectedHandle, CfReleaseProtectedHandle, CfSetPinState,
        CF_DEHYDRATE_FLAG_NONE, CF_HYDRATE_FLAG_NONE, CF_IN_SYNC_STATE_IN_SYNC,
        CF_OPEN_FILE_FLAG_EXCLUSIVE, CF_PIN_STATE_EXCLUDED, CF_PIN_STATE_PINNED,
        CF_PIN_STATE_UNPINNED, CF_PIN_STATE_UNSPECIFIED, CF_PLACEHOLDER_INFO_STANDARD,
        CF_PLACEHOLDER_STANDARD_INFO, CF_PLACEHOLDER_STATE_INVALID, CF_PLACEHOLDER_STATE_PARTIAL,
        CF_PLACEHOLDER_STATE_PARTIALLY_ON_DISK, CF_SET_PIN_FLAG_NONE, CF_SYNC_ROOT_BASIC_INFO,
        CF_SYNC_ROOT_INFO_BASIC,
    };
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FileAttributeTagInfo, FileBasicInfo, FileStandardInfo,
        GetFileInformationByHandleEx, GetFinalPathNameByHandleW, FILE_ATTRIBUTE_TAG_INFO,
        FILE_BASIC_INFO, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_NO_RECALL,
        FILE_FLAG_OPEN_REPARSE_POINT, FILE_FLAG_OVERLAPPED, FILE_READ_ATTRIBUTES,
        FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_STANDARD_INFO,
        FILE_WRITE_ATTRIBUTES, OPEN_EXISTING, VOLUME_NAME_DOS,
    };
    use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
    use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

    pub(super) struct OwnedHandle(pub(super) HANDLE);

    impl Drop for OwnedHandle {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                // SAFETY: handle is owned exclusively by this guard.
                unsafe {
                    let _ = CloseHandle(self.0);
                }
            }
        }
    }

    struct ProtectedHandle(HANDLE);

    impl Drop for ProtectedHandle {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                // SAFETY: protected handle came from `CfOpenFileWithOplock`.
                unsafe {
                    CfCloseHandle(self.0);
                }
            }
        }
    }

    /// Scoped reference on a [`ProtectedHandle`] via `CfReferenceProtectedHandle`
    /// / `CfReleaseProtectedHandle` so the underlying Win32 handle cannot be
    /// closed asynchronously on an oplock break while Win32 calls use it.
    struct ProtectedHandleRef(HANDLE);

    impl ProtectedHandleRef {
        fn acquire(protected: &ProtectedHandle) -> Option<Self> {
            // SAFETY: `protected.0` is a live protected handle from `CfOpenFileWithOplock`.
            if unsafe { CfReferenceProtectedHandle(protected.0) }.as_bool() {
                Some(Self(protected.0))
            } else {
                None
            }
        }

        fn win32_handle(&self) -> HANDLE {
            // SAFETY: we hold an active reference via `CfReferenceProtectedHandle`.
            unsafe { CfGetWin32HandleFromProtectedHandle(self.0) }
        }
    }

    impl Drop for ProtectedHandleRef {
        fn drop(&mut self) {
            // SAFETY: paired with `CfReferenceProtectedHandle` in `acquire`.
            unsafe {
                CfReleaseProtectedHandle(self.0);
            }
        }
    }

    pub(super) fn is_partial_cloud_placeholder(attrs: u32, reparse_tag: u32) -> bool {
        if attrs & FILE_ATTRIBUTE_REPARSE_POINT != 0 && is_cloud_reparse_tag(reparse_tag) {
            // SAFETY: pure attribute/tag bit inspection inside cldapi.dll.
            let state = unsafe { CfGetPlaceholderStateFromAttributeTag(attrs, reparse_tag) };
            return state != CF_PLACEHOLDER_STATE_INVALID
                && (state.0
                    & (CF_PLACEHOLDER_STATE_PARTIAL.0 | CF_PLACEHOLDER_STATE_PARTIALLY_ON_DISK.0))
                    != 0;
        }
        false
    }

    pub(super) fn is_dehydrated_placeholder(attrs: u32, reparse_tag: u32) -> bool {
        attrs_are_online_only(attrs) || is_partial_cloud_placeholder(attrs, reparse_tag)
    }

    pub(super) fn handle_attribute_tag(handle: HANDLE) -> io::Result<FILE_ATTRIBUTE_TAG_INFO> {
        let mut info = FILE_ATTRIBUTE_TAG_INFO::default();
        // SAFETY: `handle` is valid and `info` has the exact layout for `FileAttributeTagInfo`.
        unsafe {
            GetFileInformationByHandleEx(
                handle,
                FileAttributeTagInfo,
                (&mut info as *mut FILE_ATTRIBUTE_TAG_INFO).cast::<c_void>(),
                size_of::<FILE_ATTRIBUTE_TAG_INFO>() as u32,
            )
        }
        .map_err(|err| io::Error::from_raw_os_error(err.code().0))?;
        Ok(info)
    }

    pub(super) fn query_attribute_tag(path: &Path) -> io::Result<FILE_ATTRIBUTE_TAG_INFO> {
        let wide = wide_null(path);
        // SAFETY: `wide` is NUL-terminated for the duration of the call; attribute-only open never hydrates.
        let raw = unsafe {
            CreateFileW(
                PCWSTR(wide.as_ptr()),
                FILE_READ_ATTRIBUTES.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS
                    | FILE_FLAG_OPEN_REPARSE_POINT
                    | FILE_FLAG_OPEN_NO_RECALL,
                HANDLE::default(),
            )
        }
        .map_err(|err| io::Error::from_raw_os_error(err.code().0))?;
        let guard = OwnedHandle(raw);
        handle_attribute_tag(guard.0)
    }

    pub(super) fn final_path_by_handle(handle: HANDLE) -> io::Result<PathBuf> {
        let mut name = vec![0u16; 512];
        loop {
            // SAFETY: `handle` is valid and `name` is writable for `name.len()` u16 elements.
            let len =
                unsafe { GetFinalPathNameByHandleW(handle, &mut name, VOLUME_NAME_DOS) } as usize;
            if len == 0 {
                return Err(io::Error::last_os_error());
            }
            if len < name.len() {
                return Ok(PathBuf::from(OsString::from_wide(&name[..len])));
            }
            name.resize(len + 1, 0);
        }
    }

    fn handle_matches_expected_path(handle: HANDLE, root: &Path, expected_path: &Path) -> bool {
        let Ok(resolved) = final_path_by_handle(handle) else {
            return false;
        };
        let resolved_clean = folders_source::classify::strip_verbatim_prefix(&resolved);
        let root_clean = folders_source::classify::strip_verbatim_prefix(root);
        let expected_clean = folders_source::classify::strip_verbatim_prefix(expected_path);
        path_starts_with_ci(&resolved_clean, &root_clean)
            && folders_source::classify::paths_equal(&resolved_clean, &expected_clean)
    }

    pub(super) fn is_under_sync_root(path: &Path) -> bool {
        let wide = wide_null(path);
        let mut info = CF_SYNC_ROOT_BASIC_INFO::default();
        // SAFETY: `wide` is NUL-terminated and `info` is fixed-size `CF_SYNC_ROOT_BASIC_INFO`.
        unsafe {
            CfGetSyncRootInfoByPath(
                PCWSTR(wide.as_ptr()),
                CF_SYNC_ROOT_INFO_BASIC,
                (&mut info as *mut CF_SYNC_ROOT_BASIC_INFO).cast::<c_void>(),
                size_of::<CF_SYNC_ROOT_BASIC_INFO>() as u32,
                None,
            )
        }
        .is_ok()
    }

    pub(super) fn query_placeholder_standard_info(
        handle: HANDLE,
    ) -> Option<CF_PLACEHOLDER_STANDARD_INFO> {
        // Use `u64` backing so the buffer is 8-byte aligned for `CF_PLACEHOLDER_STANDARD_INFO`.
        let mut buf = vec![0u64; PLACEHOLDER_INFO_BUF_BYTES / size_of::<u64>()];
        let buf_bytes = buf.len() * size_of::<u64>();
        let mut returned = 0u32;
        // SAFETY: `buf` is writable for `buf_bytes` bytes and 8-byte aligned.
        let res = unsafe {
            CfGetPlaceholderInfo(
                handle,
                CF_PLACEHOLDER_INFO_STANDARD,
                buf.as_mut_ptr().cast::<c_void>(),
                buf_bytes as u32,
                Some(&mut returned),
            )
        };
        if res.is_err()
            || (returned as usize) < offset_of!(CF_PLACEHOLDER_STANDARD_INFO, FileIdentity)
        {
            return None;
        }
        // SAFETY: `buf` is 8-byte aligned, zero-initialized, larger than
        // `CF_PLACEHOLDER_STANDARD_INFO`, and `CfGetPlaceholderInfo` wrote every
        // fixed field up through `FileIdentityLength`.
        let info = unsafe { buf.as_ptr().cast::<CF_PLACEHOLDER_STANDARD_INFO>().read() };
        Some(info)
    }

    /// Walk every ancestor directory from `path.parent()` up through the sync
    /// root on attribute-only handles (never hydrating or listing entries).
    /// Returns `Ok(true)` if any ancestor is pinned or excluded, `Ok(false)` if
    /// none is, or `Err(())` if an ancestor could not be opened/queried.
    fn has_pinned_ancestor(path: &Path) -> Result<bool, ()> {
        let mut current = path.parent();
        while let Some(dir) = current {
            if dir.as_os_str().is_empty() || !is_under_sync_root(dir) {
                break;
            }
            let wide = wide_null(dir);
            // SAFETY: attribute-only directory open never hydrates or triggers listing.
            let raw = unsafe {
                CreateFileW(
                    PCWSTR(wide.as_ptr()),
                    FILE_READ_ATTRIBUTES.0,
                    FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                    None,
                    OPEN_EXISTING,
                    FILE_FLAG_BACKUP_SEMANTICS
                        | FILE_FLAG_OPEN_REPARSE_POINT
                        | FILE_FLAG_OPEN_NO_RECALL,
                    HANDLE::default(),
                )
            }
            .map_err(|_| ())?;
            let guard = OwnedHandle(raw);
            let tag = handle_attribute_tag(guard.0).map_err(|_| ())?;
            if tag.FileAttributes & FILE_ATTRIBUTE_PINNED != 0 {
                return Ok(true);
            }
            if let Some(pinfo) = query_placeholder_standard_info(guard.0) {
                if matches!(pinfo.PinState, CF_PIN_STATE_PINNED | CF_PIN_STATE_EXCLUDED) {
                    return Ok(true);
                }
            }
            current = dir.parent();
        }
        Ok(false)
    }

    fn handle_size_and_mtime_ns(handle: HANDLE) -> Option<(u64, i128)> {
        let mut basic = FILE_BASIC_INFO::default();
        let mut std_info = FILE_STANDARD_INFO::default();
        // SAFETY: valid handle and exact Win32 struct buffers.
        unsafe {
            GetFileInformationByHandleEx(
                handle,
                FileBasicInfo,
                (&mut basic as *mut FILE_BASIC_INFO).cast::<c_void>(),
                size_of::<FILE_BASIC_INFO>() as u32,
            )
            .ok()?;
            GetFileInformationByHandleEx(
                handle,
                FileStandardInfo,
                (&mut std_info as *mut FILE_STANDARD_INFO).cast::<c_void>(),
                size_of::<FILE_STANDARD_INFO>() as u32,
            )
            .ok()?;
        }
        let size = u64::try_from(std_info.EndOfFile).ok()?;
        let mtime_ns = (i128::from(basic.LastWriteTime) - WINDOWS_TICKS_TO_UNIX_EPOCH) * 100;
        Some((size, mtime_ns))
    }

    fn is_busy_hresult(code: HRESULT) -> bool {
        code == ERROR_SHARING_VIOLATION.to_hresult()
            || code == ERROR_LOCK_VIOLATION.to_hresult()
            || code == ERROR_OPLOCK_NOT_GRANTED.to_hresult()
            || code == ERROR_CLOUD_FILE_IN_USE.to_hresult()
            || code == ERROR_CLOUD_FILE_PROVIDER_NOT_RUNNING.to_hresult()
            || code == ERROR_CLOUD_FILE_CONNECTED_PROVIDER_ONLY.to_hresult()
            || code == ERROR_CLOUD_FILE_PROVIDER_TERMINATED.to_hresult()
            || code == ERROR_CLOUD_FILE_REQUEST_TIMEOUT.to_hresult()
            || code == ERROR_CLOUD_FILE_REQUEST_ABORTED.to_hresult()
            || code == ERROR_CLOUD_FILE_REQUEST_CANCELED.to_hresult()
            || code == ERROR_CLOUD_FILE_US_MESSAGE_TIMEOUT.to_hresult()
            || code == ERROR_CLOUD_FILE_NETWORK_UNAVAILABLE.to_hresult()
            || code == ERROR_CLOUD_FILE_UNSUCCESSFUL.to_hresult()
    }

    fn is_policy_dehydration_disallowed(code: HRESULT) -> bool {
        code == ERROR_CLOUD_FILE_DEHYDRATION_DISALLOWED.to_hresult()
            || code == ERROR_CLOUD_FILE_NOT_SUPPORTED.to_hresult()
    }

    fn handle_inode(handle: HANDLE) -> Option<(u64, u64)> {
        crate::dir_file_ids::imp::read_handle(handle)
            .ok()
            .flatten()
            .map(|id| folders_source::file_id_to_inode(&id))
    }

    pub(super) fn fetch_from_cloud_win(
        root: &Path,
        path: &Path,
        timeout: Duration,
        stamp: Option<&mut Option<folders_source::PhotoStamp>>,
    ) -> CloudFetchOutcome {
        // First verify on an attribute-only reparse handle so we never follow a symlink.
        let Ok(pre_info) = query_attribute_tag(path) else {
            return CloudFetchOutcome::Failed;
        };
        if is_hidden_or_system_attrs(pre_info.FileAttributes) {
            return CloudFetchOutcome::Failed;
        }
        if pre_info.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
            && !is_cloud_reparse_tag(pre_info.ReparseTag)
        {
            return CloudFetchOutcome::Failed;
        }
        if !is_dehydrated_placeholder(pre_info.FileAttributes, pre_info.ReparseTag) {
            return CloudFetchOutcome::AlreadyLocal;
        }

        let wide = wide_null(path);
        // SAFETY: `wide` is NUL-terminated. Open with `FILE_READ_ATTRIBUTES` only
        // (never `FILE_READ_DATA`): on `CF_HYDRATION_POLICY_FULL` sync roots, opening
        // with `FILE_READ_DATA` triggers synchronous hydration inside `CreateFileW`
        // before `CfHydratePlaceholder` can run overlapped with our timeout. Per Win32
        // docs, `CfHydratePlaceholder` accepts an attribute-only handle.
        let Ok(raw) = (unsafe {
            CreateFileW(
                PCWSTR(wide.as_ptr()),
                FILE_READ_ATTRIBUTES.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED | FILE_FLAG_OPEN_NO_RECALL | FILE_FLAG_OPEN_REPARSE_POINT,
                HANDLE::default(),
            )
        }) else {
            return CloudFetchOutcome::Failed;
        };
        let handle = OwnedHandle(raw);

        if !handle_matches_expected_path(handle.0, root, path) {
            return CloudFetchOutcome::Failed;
        }

        let Ok(tag_info) = handle_attribute_tag(handle.0) else {
            return CloudFetchOutcome::Failed;
        };
        if is_hidden_or_system_attrs(tag_info.FileAttributes)
            || (tag_info.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
                && !is_cloud_reparse_tag(tag_info.ReparseTag))
        {
            return CloudFetchOutcome::Failed;
        }
        if !is_dehydrated_placeholder(tag_info.FileAttributes, tag_info.ReparseTag) {
            return CloudFetchOutcome::AlreadyLocal;
        }

        // SAFETY: manual-reset, initially non-signaled unnamed event.
        let Ok(event_raw) = (unsafe { CreateEventW(None, true, false, PCWSTR::null()) }) else {
            return CloudFetchOutcome::Failed;
        };
        let event = OwnedHandle(event_raw);
        // Heap-allocate `OVERLAPPED` so it can be deliberately leaked if an
        // unresponsive sync provider ignores `CancelIoEx` past `CANCEL_WAIT_MS`.
        let mut overlapped = Box::new(OVERLAPPED {
            hEvent: event.0,
            ..OVERLAPPED::default()
        });

        // SAFETY: `handle`, `event`, and heap-allocated `overlapped` stay alive
        // until the I/O finishes or are intentionally leaked on cancel expiry.
        let call = unsafe {
            CfHydratePlaceholder(
                handle.0,
                0,
                -1,
                CF_HYDRATE_FLAG_NONE,
                Some(&mut *overlapped),
            )
        };
        let hydrated_ok = match call {
            Ok(()) => true,
            Err(err) if err.code() == ERROR_IO_PENDING.to_hresult() => {
                let timeout_ms = timeout.as_millis().min(u128::from(u32::MAX - 1)) as u32;
                // SAFETY: `event` is a valid event handle.
                let wait = unsafe { WaitForSingleObject(event.0, timeout_ms) };
                let mut transferred = 0u32;
                if wait == WAIT_OBJECT_0 {
                    // SAFETY: event is already signaled; `bWait=false` never blocks.
                    unsafe { GetOverlappedResult(handle.0, &*overlapped, &mut transferred, false) }
                        .is_ok()
                } else {
                    // Timeout: issue `CancelIoEx`, then bound the cancel wait so an
                    // unresponsive sync provider cannot stall the worker indefinitely.
                    // SAFETY: `handle`, `event`, and `overlapped` remain live during wait.
                    let cancel_wait = unsafe {
                        let _ = CancelIoEx(handle.0, Some(&*overlapped));
                        WaitForSingleObject(event.0, CANCEL_WAIT_MS)
                    };
                    if cancel_wait == WAIT_OBJECT_0 {
                        // Completed right at or after cancel; safe to inspect and drop.
                        unsafe {
                            GetOverlappedResult(handle.0, &*overlapped, &mut transferred, false)
                        }
                        .is_ok()
                    } else {
                        // Provider ignored cancellation beyond `CANCEL_WAIT_MS`.
                        // Deliberately leak the handle, event, and heap OVERLAPPED so
                        // late kernel completion cannot write to freed memory.
                        std::mem::forget(handle);
                        std::mem::forget(event);
                        let _ = Box::into_raw(overlapped);
                        return CloudFetchOutcome::Failed;
                    }
                }
            }
            Err(_) => false,
        };

        if !hydrated_ok {
            return CloudFetchOutcome::Failed;
        }
        match handle_attribute_tag(handle.0) {
            Ok(post) if !is_dehydrated_placeholder(post.FileAttributes, post.ReparseTag) => {
                if let Some(stamp) = stamp {
                    *stamp = handle_inode(handle.0)
                        .zip(handle_size_and_mtime_ns(handle.0))
                        .map(
                            |(inode, (size_bytes, mtime_ns))| folders_source::PhotoStamp {
                                inode,
                                size_bytes,
                                mtime_ns,
                            },
                        );
                }
                CloudFetchOutcome::Downloaded
            }
            _ => CloudFetchOutcome::Failed,
        }
    }

    pub(super) fn release_cloud_download_sync(
        root: &Path,
        path: &Path,
        expected_size: u64,
        expected_mtime_ns: i128,
        photo_inode: Option<(u64, u64)>,
    ) -> CloudReleaseOutcome {
        let wide = wide_null(path);

        // Pre-check on a non-exclusive attribute handle so we never request an
        // oplock on a file that isn't a hydrated, unmodified, unpinned cloud
        // placeholder with no pinned ancestor folders.
        //
        // Note: `cldflt.sys` hides `FILE_ATTRIBUTE_REPARSE_POINT` (reporting
        // `ReparseTag == 0`) on hydrated cloud placeholders for non-provider
        // processes. Reject non-cloud reparse points (symlinks/junctions) when
        // the reparse bit is present, and rely on `CfGetPlaceholderInfo` on the
        // same handle to confirm the file is a real cloud placeholder.
        {
            // SAFETY: attribute-only open never hydrates.
            let raw = match unsafe {
                CreateFileW(
                    PCWSTR(wide.as_ptr()),
                    FILE_READ_ATTRIBUTES.0,
                    FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                    None,
                    OPEN_EXISTING,
                    FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_OPEN_NO_RECALL,
                    HANDLE::default(),
                )
            } {
                Ok(h) => h,
                Err(err) if is_busy_hresult(err.code()) => return CloudReleaseOutcome::Busy,
                Err(_) => return CloudReleaseOutcome::KeepLocal,
            };
            let guard = OwnedHandle(raw);
            if !handle_matches_expected_path(guard.0, root, path) {
                return CloudReleaseOutcome::KeepLocal;
            }
            let Ok(tag_info) = handle_attribute_tag(guard.0) else {
                return CloudReleaseOutcome::KeepLocal;
            };
            if is_hidden_or_system_attrs(tag_info.FileAttributes)
                || (tag_info.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
                    && !is_cloud_reparse_tag(tag_info.ReparseTag))
            {
                return CloudReleaseOutcome::KeepLocal;
            }
            if is_dehydrated_placeholder(tag_info.FileAttributes, tag_info.ReparseTag) {
                return CloudReleaseOutcome::Released;
            }
            let Some((size, mtime_ns)) = handle_size_and_mtime_ns(guard.0) else {
                return CloudReleaseOutcome::KeepLocal;
            };
            if size != expected_size || mtime_ns != expected_mtime_ns {
                return CloudReleaseOutcome::KeepLocal;
            }
            let Some(pinfo) = query_placeholder_standard_info(guard.0) else {
                return CloudReleaseOutcome::KeepLocal;
            };
            if !is_pin_safe_to_release(tag_info.FileAttributes, pinfo.PinState)
                || pinfo.InSyncState != CF_IN_SYNC_STATE_IN_SYNC
                || pinfo.ModifiedDataSize != 0
                || pinfo.OnDiskDataSize <= 0
            {
                return CloudReleaseOutcome::KeepLocal;
            }
            match has_pinned_ancestor(path) {
                Ok(true) => return CloudReleaseOutcome::KeepLocal,
                Err(()) => return CloudReleaseOutcome::Busy,
                Ok(false) => {}
            }
        }

        // Acquire an exclusive Cloud Filter oplock (`OPLOCK_LEVEL_CACHE_READ |
        // OPLOCK_LEVEL_CACHE_HANDLE`, share-none, read-only) so any open
        // reader/writer refuses the oplock instead of racing with the owner.
        // Verified on Windows 11 24H2 that `CfDehydratePlaceholder` succeeds on
        // this read-only exclusive oplock handle from a non-provider process.
        // SAFETY: `wide` is NUL-terminated.
        let prot_raw = match unsafe {
            CfOpenFileWithOplock(PCWSTR(wide.as_ptr()), CF_OPEN_FILE_FLAG_EXCLUSIVE)
        } {
            Ok(h) => h,
            Err(err) if is_busy_hresult(err.code()) => return CloudReleaseOutcome::Busy,
            Err(_) => return CloudReleaseOutcome::KeepLocal,
        };
        let protected = ProtectedHandle(prot_raw);
        let Some(protected_ref) = ProtectedHandleRef::acquire(&protected) else {
            return CloudReleaseOutcome::Busy;
        };
        let win32_handle = protected_ref.win32_handle();
        if win32_handle.is_invalid() {
            return CloudReleaseOutcome::Busy;
        }

        // Re-verify all invariants under the exclusive oplock.
        if !handle_matches_expected_path(win32_handle, root, path)
            || (photo_inode.is_some() && handle_inode(win32_handle) != photo_inode)
        {
            return CloudReleaseOutcome::KeepLocal;
        }
        let Ok(oplock_tag) = handle_attribute_tag(win32_handle) else {
            return CloudReleaseOutcome::KeepLocal;
        };
        if is_hidden_or_system_attrs(oplock_tag.FileAttributes)
            || (oplock_tag.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
                && !is_cloud_reparse_tag(oplock_tag.ReparseTag))
        {
            return CloudReleaseOutcome::KeepLocal;
        }
        if is_dehydrated_placeholder(oplock_tag.FileAttributes, oplock_tag.ReparseTag) {
            return CloudReleaseOutcome::Released;
        }
        let Some((size, mtime_ns)) = handle_size_and_mtime_ns(win32_handle) else {
            return CloudReleaseOutcome::KeepLocal;
        };
        if size != expected_size || mtime_ns != expected_mtime_ns {
            return CloudReleaseOutcome::KeepLocal;
        }
        let Some(pinfo) = query_placeholder_standard_info(win32_handle) else {
            return CloudReleaseOutcome::KeepLocal;
        };
        if !is_pin_safe_to_release(oplock_tag.FileAttributes, pinfo.PinState)
            || pinfo.InSyncState != CF_IN_SYNC_STATE_IN_SYNC
            || pinfo.ModifiedDataSize != 0
        {
            return CloudReleaseOutcome::KeepLocal;
        }
        match has_pinned_ancestor(path) {
            Ok(true) => return CloudReleaseOutcome::KeepLocal,
            Err(()) => return CloudReleaseOutcome::Busy,
            Ok(false) => {}
        }

        // Try direct user-context dehydration first (zero change to pin state).
        // SAFETY: `win32_handle` is referenced via `ProtectedHandleRef` under the exclusive oplock.
        let dehydrate =
            unsafe { CfDehydratePlaceholder(win32_handle, 0, -1, CF_DEHYDRATE_FLAG_NONE, None) };
        match dehydrate {
            Ok(()) => CloudReleaseOutcome::Released,
            Err(err) if is_policy_dehydration_disallowed(err.code()) => {
                // Only when a running provider's policy explicitly disallows
                // direct dehydration (never on PROVIDER_NOT_RUNNING,
                // CONNECTED_PROVIDER_ONLY, or ACCESS_DENIED), and only when the
                // file has no pin choice (`UNSPECIFIED`) and no pinned ancestor
                // folder, ask the running sync engine to free up space via
                // `UNPINNED`.
                if pinfo.PinState != CF_PIN_STATE_UNSPECIFIED {
                    return CloudReleaseOutcome::KeepLocal;
                }
                drop(protected_ref);
                drop(protected);
                // SAFETY: attribute-only write handle, never hydrates.
                let raw = match unsafe {
                    CreateFileW(
                        PCWSTR(wide.as_ptr()),
                        (FILE_READ_ATTRIBUTES | FILE_WRITE_ATTRIBUTES).0,
                        FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                        None,
                        OPEN_EXISTING,
                        FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_OPEN_NO_RECALL,
                        HANDLE::default(),
                    )
                } {
                    Ok(h) => h,
                    Err(err) if is_busy_hresult(err.code()) => return CloudReleaseOutcome::Busy,
                    Err(_) => return CloudReleaseOutcome::KeepLocal,
                };
                let guard = OwnedHandle(raw);
                if !handle_matches_expected_path(guard.0, root, path)
                    || (photo_inode.is_some() && handle_inode(guard.0) != photo_inode)
                {
                    return CloudReleaseOutcome::KeepLocal;
                }
                let Ok(re_tag) = handle_attribute_tag(guard.0) else {
                    return CloudReleaseOutcome::KeepLocal;
                };
                if is_hidden_or_system_attrs(re_tag.FileAttributes)
                    || (re_tag.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
                        && !is_cloud_reparse_tag(re_tag.ReparseTag))
                {
                    return CloudReleaseOutcome::KeepLocal;
                }
                if is_dehydrated_placeholder(re_tag.FileAttributes, re_tag.ReparseTag) {
                    return CloudReleaseOutcome::Released;
                }
                let Some((re_size, re_mtime)) = handle_size_and_mtime_ns(guard.0) else {
                    return CloudReleaseOutcome::KeepLocal;
                };
                if re_size != expected_size || re_mtime != expected_mtime_ns {
                    return CloudReleaseOutcome::KeepLocal;
                }
                let Some(re_info) = query_placeholder_standard_info(guard.0) else {
                    return CloudReleaseOutcome::KeepLocal;
                };
                if re_tag.FileAttributes & FILE_ATTRIBUTE_PINNED != 0
                    || re_info.PinState != CF_PIN_STATE_UNSPECIFIED
                    || re_info.InSyncState != CF_IN_SYNC_STATE_IN_SYNC
                    || re_info.ModifiedDataSize != 0
                {
                    return CloudReleaseOutcome::KeepLocal;
                }
                match has_pinned_ancestor(path) {
                    Ok(true) => return CloudReleaseOutcome::KeepLocal,
                    Err(()) => return CloudReleaseOutcome::Busy,
                    Ok(false) => {}
                }
                // SAFETY: valid handle with `FILE_WRITE_ATTRIBUTES` access.
                match unsafe {
                    CfSetPinState(guard.0, CF_PIN_STATE_UNPINNED, CF_SET_PIN_FLAG_NONE, None)
                } {
                    Ok(()) => CloudReleaseOutcome::Released,
                    Err(err) if is_busy_hresult(err.code()) => CloudReleaseOutcome::Busy,
                    Err(_) => CloudReleaseOutcome::KeepLocal,
                }
            }
            Err(err) if is_busy_hresult(err.code()) => CloudReleaseOutcome::Busy,
            Err(_) => CloudReleaseOutcome::KeepLocal,
        }
    }
}

/// Read `<path>:Zone.Identifier` on NTFS without ever hydrating a cloud
/// placeholder. Returns `None` when absent, unreadable, or empty.
#[cfg(windows)]
fn read_zone_identifier(root: &Path, path: &Path) -> Option<ZoneIdentifier> {
    use std::io::Read;
    // Never open an alternate stream on an online-only cloud placeholder.
    let sym = fs::symlink_metadata(path).ok()?;
    if !sym.is_file() || WindowsFolders.is_cloud_placeholder(path, &sym) {
        return None;
    }

    let mut ads = OsString::from(path.as_os_str());
    ads.push(":Zone.Identifier");
    let file = WindowsFolders.open_file(root, Path::new(&ads)).ok()?;
    let mut bytes = Vec::new();
    file.take(MAX_ZONE_ID_BYTES).read_to_end(&mut bytes).ok()?;
    let parsed = folders_source::parse_zone_identifier(&bytes);
    (!parsed.is_empty()).then_some(parsed)
}

#[cfg(not(windows))]
fn read_zone_identifier(_root: &Path, _path: &Path) -> Option<ZoneIdentifier> {
    None
}

#[cfg(all(test, windows))]
#[allow(unsafe_code)]
mod win_tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::ffi::c_void;
    use std::io::Write;
    use std::sync::{Arc, Mutex};
    use windows::core::{GUID, PCWSTR};
    use windows::Win32::Foundation::{HANDLE, NTSTATUS, STATUS_CLOUD_FILE_DEHYDRATION_DISALLOWED};
    use windows::Win32::Storage::CloudFilters::*;
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL, FILE_BASIC_INFO,
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_NO_RECALL, FILE_FLAG_OPEN_REPARSE_POINT,
        FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
        FILE_WRITE_ATTRIBUTES, OPEN_EXISTING,
    };

    const CHILD_MODE_ENV: &str = "SOLSTONE_CLOUD_TEST_CHILD_MODE";
    const CHILD_ROOT_ENV: &str = "SOLSTONE_CLOUD_TEST_ROOT";
    const CHILD_PATH_ENV: &str = "SOLSTONE_CLOUD_TEST_PATH";
    const CHILD_SIZE_ENV: &str = "SOLSTONE_CLOUD_TEST_SIZE";
    const CHILD_MTIME_ENV: &str = "SOLSTONE_CLOUD_TEST_MTIME_NS";
    const CHILD_STATE_ENV: &str = "SOLSTONE_CLOUD_TEST_STATE_DIR";

    /// Helper invoked in a separate non-provider child process by the Cloud
    /// Files tests so `cldflt.sys` treats the caller as a genuine external app
    /// (firing `FETCH_PLACEHOLDERS`, `NOTIFY_DEHYDRATE`, and sync-root policy
    /// checks rather than bypassing them for the provider's own process).
    #[test]
    fn external_cloud_files_child_helper() {
        let Ok(mode) = std::env::var(CHILD_MODE_ENV) else {
            return;
        };
        let wf = WindowsFolders;
        match mode.as_str() {
            "release" => {
                let root = PathBuf::from(std::env::var(CHILD_ROOT_ENV).unwrap());
                let path = PathBuf::from(std::env::var(CHILD_PATH_ENV).unwrap());
                let size: u64 = std::env::var(CHILD_SIZE_ENV).unwrap().parse().unwrap();
                let mtime_ns: i128 = std::env::var(CHILD_MTIME_ENV).unwrap().parse().unwrap();
                let outcome = wf.release_cloud_download(&root, &path, size, mtime_ns);
                let is_ph = wf.is_cloud_placeholder(&path, &fs::symlink_metadata(&path).unwrap());
                let pin = get_pin(&path).0;
                println!("CHILD_OUTCOME={outcome:?}");
                println!("CHILD_IS_PLACEHOLDER={is_ph}");
                println!("CHILD_PIN={pin}");
            }
            "preview_and_deliver" => {
                let root = PathBuf::from(std::env::var(CHILD_ROOT_ENV).unwrap());
                let state_dir = PathBuf::from(std::env::var(CHILD_STATE_ENV).unwrap());
                let mut engine = folders_source::Engine::open(state_dir, Arc::new(WindowsFolders));
                let id = engine.begin_setup(&root, None).unwrap();
                let preview = engine
                    .preview_folder(&id, folders_source::Span::All)
                    .unwrap();
                assert_eq!(
                    preview.cloud_items, 3,
                    "expected 3 online-only items (doc.pdf, slow.pdf, sub/inner.pdf), got {preview:?}"
                );
                assert_eq!(preview.content_items, 2);
                assert_eq!(preview.metadata_only_items, 1);

                engine
                    .confirm_folder(&id, folders_source::Span::All)
                    .unwrap();
                let mut delivered_paths = Vec::new();
                while let Some(del) = engine.next_delivery(false) {
                    let (_meta, _parts) =
                        folders_source::stage_delivery(&del, &WindowsFolders).unwrap();
                    for ev in &del.events {
                        delivered_paths.push(ev.rel_path.clone());
                    }
                    engine.record_outcome(&del, folders_source::DeliveryOutcome::Delivered);
                }
                assert!(
                    delivered_paths.contains(&"local.pdf".to_owned()),
                    "expected local.pdf in delivered_paths={delivered_paths:?}"
                );
                assert!(
                    delivered_paths.contains(&"pinned.pdf".to_owned()),
                    "expected pinned.pdf in delivered_paths={delivered_paths:?}"
                );
                assert!(
                    delivered_paths.contains(&"data.bin".to_owned()),
                    "expected data.bin in delivered_paths={delivered_paths:?}"
                );
                println!("CHILD_PREVIEW_AND_DELIVER_OK");
            }
            "scan_after_dehydrate" => {
                let state_dir = PathBuf::from(std::env::var(CHILD_STATE_ENV).unwrap());
                let mut engine = folders_source::Engine::open(state_dir, Arc::new(WindowsFolders));
                engine.scan_all();
                assert!(
                    engine.folders()[0].pending.is_empty(),
                    "dehydrating delivered local.pdf must NEVER emit Removed: {:?}",
                    engine.folders()[0].pending
                );
                println!("CHILD_SCAN_OK");
            }
            "photo_placeholders_scan_and_select" => {
                let root = PathBuf::from(std::env::var(CHILD_ROOT_ENV).unwrap());
                let state_dir = PathBuf::from(std::env::var(CHILD_STATE_ENV).unwrap());
                let platform = Arc::new(WindowsFolders);
                let mut engine = folders_source::Engine::open(state_dir.clone(), platform.clone());
                engine.set_journal_lists_folder_photos(Some(true));
                let id = engine.begin_setup(&root, None).unwrap();
                engine.set_downloads_from_cloud(&id, true);

                // file_id_for_path matches file_ids_in_dir on dehydrated placeholders without hydrating.
                let dir_ids = platform.file_ids_in_dir(&root);
                for name in ["unselected.jpg", "unselected.png", "selected.jpg"] {
                    let expected = dir_ids
                        .get(std::ffi::OsStr::new(name))
                        .expect("placeholder dir file_id");
                    assert_eq!(
                        platform.file_id_for_path(&root.join(name)).as_deref(),
                        Some(expected.as_str())
                    );
                }

                let (preview, items) = engine
                    .preview_folder_with_items(&id, folders_source::Span::All)
                    .unwrap();
                assert_eq!(preview.cloud_items, 0);
                assert!(items.iter().all(|i| !i.has_content));

                engine
                    .confirm_folder(&id, folders_source::Span::All)
                    .unwrap();
                engine.run_pending_photo_probes();
                engine.scan_all();
                while let Some(del) = engine.next_delivery(false) {
                    let (_meta, _parts) =
                        folders_source::stage_delivery(&del, &WindowsFolders).unwrap();
                    engine.record_outcome(&del, folders_source::DeliveryOutcome::Delivered);
                }

                let before_snap = engine.photo_counters().snapshot();
                assert_eq!(before_snap.remote_hydrations, 0);
                assert_eq!(before_snap.full_reads, 0);
                assert_eq!(before_snap.original_hashes, 0);

                let (_start, batches, _finish) = engine
                    .next_photo_full_scan(&id, "WinTestPC")
                    .expect("photo full scan");
                let cands = &batches[0].candidates;
                let selected_cid = cands
                    .iter()
                    .find(|c| c.relative_path == "selected.jpg")
                    .expect("selected.jpg candidate")
                    .candidate_id
                    .clone();
                for name in ["unselected.jpg", "unselected.png", "selected.jpg"] {
                    let c = cands.iter().find(|c| c.relative_path == name).expect(name);
                    assert_eq!(
                        c.availability,
                        solstone_folder_sync::photo_contract::CloudAvailability::CloudOnly
                    );
                }

                let collection = solstone_folder_sync::photo_contract::PhotoCollectionRef::Folder {
                    device_cid: "dev-win-cloud".to_owned(),
                    folder_id: id.clone(),
                };
                let status = solstone_folder_sync::photo_contract::PhotoCollectionStatus {
                    contract_version: 1,
                    collection: collection.clone(),
                    display_name: "PhotoSync".to_owned(),
                    state: solstone_folder_sync::photo_contract::PhotoCollectionState::On,
                    substate: "idle".to_owned(),
                    interpretation: Some(folders_source::FolderInterpretation::Mixed),
                    keep_originals: false,
                    selection_revision: Some("sel-1".to_owned()),
                    attention: None,
                    device_attention: Vec::new(),
                    counts: solstone_folder_sync::photo_contract::PhotoCollectionCounts::default(),
                    history_estimates: Default::default(),
                    upgrade_state: solstone_folder_sync::photo_contract::FolderPhotoUpgradeState::SharedPhotoPathActive,
                    recognized_export: None,
                };
                engine.mark_photo_full_scan_completed(&id, status.clone());
                let init_cfg =
                    engine.next_photo_configure(&id).unwrap_or(
                        solstone_folder_sync::photo_contract::FolderPhotoConfigureRequest {
                            folder_id: id.clone(),
                            initial_range: Some(
                                solstone_folder_sync::photo_contract::RangeSpec::none(),
                            ),
                            ..Default::default()
                        },
                    );
                engine.mark_photo_configure_applied(&id, &init_cfg, status);
                engine.record_photo_wanted(
                    &id,
                    collection.clone(),
                    Some("sel-1".to_owned()),
                    false,
                    None,
                    vec![solstone_folder_sync::photo_contract::CollectionWantedItem {
                        candidate_id: selected_cid.clone(),
                        submitter_local_id: Some(selected_cid.clone()),
                        cloud_id: None,
                        relative_path: Some("selected.jpg".to_owned()),
                        wanted_revision: "wrev-cloud-1".to_owned(),
                        selection_revision: "sel-1".to_owned(),
                        delivery_mode:
                            solstone_folder_sync::photo_contract::PhotoDeliveryMode::Preview512,
                        max_edge: Some(512),
                        max_bytes: 2 * 1024 * 1024,
                        captured_at: Some("2025-06-15T10:20:30Z".to_owned()),
                        reason_kind: "keep".to_owned(),
                        can_report_gone: true,
                        lease_expires_at: None,
                    }],
                );

                let folders_source::WantedPrepBatch {
                    root: prep_root,
                    allow_remote,
                    folder_healthy: healthy,
                    mut items,
                } = engine
                    .photo_wanted_prep_context(&id, false, true)
                    .expect("prep context");
                assert!(allow_remote && healthy && items.len() == 1);
                let (wanted_item, mut ps_snap) = items.remove(0);

                let sd_sidecar = state_dir.clone();
                let fid_sidecar = id.clone();
                let edge = folders_source::PlatformPhotoEdge::new(
                    platform.clone(),
                    engine.photo_counters(),
                    Some(Arc::new(move |root, rel, stamp| {
                        folders_source::record_photo_cloud_hydrated_sidecar(
                            &sd_sidecar,
                            &fid_sidecar,
                            root,
                            rel,
                            stamp,
                        );
                    })),
                );
                let prepared = ps_snap.prepare_wanted_upload(
                    &edge,
                    &prep_root,
                    &wanted_item,
                    allow_remote,
                    healthy,
                );
                engine.absorb_photo_cloud_requested_sidecar(&id);
                let submitted_meta = match prepared {
                    solstone_folder_sync::photo_sync::WantedPreparationOutcome::Upload {
                        filename,
                        bytes,
                        meta_photo,
                        ..
                    } => {
                        assert_eq!(filename, "library_photo.jpg");
                        assert!(
                            !solstone_folder_sync::photo_metadata::jpeg_has_metadata_segments(
                                &bytes
                            )
                        );
                        assert!(meta_photo.sender_original_sha256.is_some());
                        meta_photo
                    }
                    other => panic!("expected Upload for selected.jpg, got {other:?}"),
                };

                // While pending_wanted holds selected.jpg, release does NOT run (anti-thrash).
                assert!(engine.take_due_cloud_releases(16).is_empty());

                // PixelReceiptAck clears pending_wanted and allows safe dehydration.
                let receipt = solstone_folder_sync::photo_contract::PixelReceiptAck {
                    ack_kind: "pixel_receipt".to_owned(),
                    collection,
                    candidate_id: selected_cid,
                    wanted_revision: "wrev-cloud-1".to_owned(),
                    rendition: solstone_folder_sync::photo_contract::RenditionIdentity {
                        rendition_kind:
                            solstone_folder_sync::photo_contract::RenditionKind::Preview,
                        revision: None,
                        edit_id: None,
                        parent_original_sha256: None,
                        transform_reason: None,
                    },
                    receipt_id: Some("rcpt-cloud-1".to_owned()),
                    coordinate: None,
                    digests: None,
                    client_class:
                        solstone_folder_sync::photo_contract::PixelReceiptClientClass::Delivered,
                };
                assert!(engine.apply_photo_receipt_ack(&id, &submitted_meta, &receipt));
                let mut replaced = engine.take_due_cloud_releases(1).pop().unwrap();
                replaced.photo_inode.as_mut().unwrap().0 ^= 1;
                assert_eq!(
                    platform.release_cloud_job(&replaced),
                    CloudReleaseOutcome::KeepLocal
                );
                engine.flush_cloud_releases();
                assert!(
                    platform.is_cloud_placeholder(
                        &root.join("selected.jpg"),
                        &fs::symlink_metadata(root.join("selected.jpg")).unwrap()
                    ),
                    "selected.jpg must dehydrate after PixelReceiptAck"
                );
                let after_snap = engine.photo_counters().snapshot();
                assert_eq!(after_snap.remote_hydrations, 1);
                assert_eq!(after_snap.preview_preparations, 1);
                println!("CHILD_PHOTO_CLOUD_OK");
            }
            other => panic!("unknown child mode: {other}"),
        }
    }

    fn run_child_release(root: &Path, path: &Path, size: u64, mtime_ns: i128) -> (String, String) {
        let exe = std::env::current_exe().expect("test binary path");
        let output = std::process::Command::new(exe)
            .args([
                "--exact",
                "folders::win_tests::external_cloud_files_child_helper",
                "--nocapture",
            ])
            .env(CHILD_MODE_ENV, "release")
            .env(CHILD_ROOT_ENV, root)
            .env(CHILD_PATH_ENV, path)
            .env(CHILD_SIZE_ENV, size.to_string())
            .env(CHILD_MTIME_ENV, mtime_ns.to_string())
            .output()
            .expect("spawn external release child");
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        assert!(
            output.status.success(),
            "child release failed ({:?})\nstdout:\n{stdout}\nstderr:\n{stderr}",
            output.status
        );
        (stdout, stderr)
    }

    fn run_child_engine_step(mode: &str, root: &Path, state_dir: &Path) -> String {
        let exe = std::env::current_exe().expect("test binary path");
        let output = std::process::Command::new(exe)
            .args([
                "--exact",
                "folders::win_tests::external_cloud_files_child_helper",
                "--nocapture",
            ])
            .env(CHILD_MODE_ENV, mode)
            .env(CHILD_ROOT_ENV, root)
            .env(CHILD_STATE_ENV, state_dir)
            .output()
            .expect("spawn external engine child");
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        assert!(
            output.status.success(),
            "child {mode} failed ({:?})\nstdout:\n{stdout}\nstderr:\n{stderr}",
            output.status
        );
        stdout
    }

    #[test]
    fn reads_real_ntfs_zone_identifier_ads() {
        let dir = tempfile::tempdir().unwrap();
        let file_path = dir.path().join("downloaded.pdf");
        fs::write(&file_path, b"%PDF-1.7\n").unwrap();

        let mut ads_path = OsString::from(file_path.as_os_str());
        ads_path.push(":Zone.Identifier");
        let mut ads = fs::File::create(Path::new(&ads_path)).unwrap();
        ads.write_all(
            b"[ZoneTransfer]\r\nZoneId=3\r\nReferrerUrl=https://example.org/docs\r\nHostUrl=https://cdn.example.org/downloaded.pdf\r\n",
        )
        .unwrap();
        drop(ads);

        let root = folders_source::classify::normalize_path(dir.path());
        assert_eq!(
            WindowsFolders.read_file(&root, &file_path, 1024).unwrap(),
            b"%PDF-1.7\n"
        );
        let stream = WindowsFolders
            .read_file(&root, Path::new(&ads_path), MAX_ZONE_ID_BYTES)
            .unwrap();
        assert!(stream.starts_with(b"[ZoneTransfer]"));
        let parsed = WindowsFolders
            .read_zone_identifier(&root, &file_path)
            .unwrap();
        assert_eq!(parsed.zone_id, Some(3));
        assert_eq!(
            parsed.origin_url.as_deref(),
            Some("https://cdn.example.org/downloaded.pdf")
        );
        assert_eq!(
            parsed.referrer_url.as_deref(),
            Some("https://example.org/docs")
        );
    }

    struct MockCloudState {
        files: BTreeMap<String, Vec<u8>>,
        hang_id: Option<String>,
        ignore_cancel_id: Option<String>,
        shutdown: Arc<AtomicBool>,
        fetch_data_calls: Vec<String>,
        fetch_placeholder_calls: Vec<String>,
        cancel_calls: Vec<String>,
        dehydrate_notify_calls: Vec<String>,
        file_time_ticks: i64,
    }

    /// Serialize Windows Cloud Files sync-root registration/unregistration tests
    /// within the same user profile so concurrent `CfRegisterSyncRoot` /
    /// `CfUnregisterSyncRoot` calls never race in SyncRootManager (`0x80070490`).
    static SYNC_ROOT_TEST_LOCK: Mutex<()> = Mutex::new(());

    struct TestSyncRoot {
        root_path: PathBuf,
        conn_key: Option<CF_CONNECTION_KEY>,
        state_ptr: *mut Arc<Mutex<MockCloudState>>,
        _lock: std::sync::MutexGuard<'static, ()>,
    }

    impl TestSyncRoot {
        fn disconnect(&mut self) {
            if let Some(key) = self.conn_key.take() {
                unsafe {
                    let _ = CfDisconnectSyncRoot(key);
                }
            }
        }
    }

    impl Drop for TestSyncRoot {
        fn drop(&mut self) {
            if !self.state_ptr.is_null() {
                unsafe {
                    (*self.state_ptr)
                        .lock()
                        .unwrap()
                        .shutdown
                        .store(true, Ordering::Release);
                }
            }
            self.disconnect();
            unsafe {
                let wide = wide_null(&self.root_path);
                let _ = CfUnregisterSyncRoot(PCWSTR(wide.as_ptr()));
                if !self.state_ptr.is_null() {
                    let _ = Box::from_raw(self.state_ptr);
                }
            }
        }
    }

    unsafe extern "system" fn on_fetch_data(
        callback_info: *const CF_CALLBACK_INFO,
        callback_params: *const CF_CALLBACK_PARAMETERS,
    ) {
        let info = &*callback_info;
        let params = &(*callback_params).Anonymous.FetchData;
        let state = &*(info.CallbackContext.cast::<Arc<Mutex<MockCloudState>>>());
        let id_slice = std::slice::from_raw_parts(
            info.FileIdentity.cast::<u8>(),
            info.FileIdentityLength as usize,
        );
        let id = String::from_utf8_lossy(id_slice).into_owned();

        let (payload, should_hang, ignore_cancel, shutdown) = {
            let mut guard = state.lock().unwrap();
            guard.fetch_data_calls.push(id.clone());
            let hang = guard.hang_id.as_deref() == Some(id.as_str());
            let ignore = guard.ignore_cancel_id.as_deref() == Some(id.as_str());
            let bytes = guard.files.get(&id).cloned().unwrap_or_default();
            (bytes, hang, ignore, Arc::clone(&guard.shutdown))
        };

        if ignore_cancel {
            // Simulate a wedged sync provider that ignores `CANCEL_FETCH_DATA`
            // and never completes `FETCH_DATA` until test teardown.
            for _ in 0..400 {
                if shutdown.load(Ordering::Acquire) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            return;
        }

        if should_hang {
            for _ in 0..60 {
                if shutdown.load(Ordering::Acquire)
                    || state.lock().unwrap().cancel_calls.iter().any(|c| c == &id)
                {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            return;
        }

        let offset = params.RequiredFileOffset.max(0) as usize;
        let remaining = payload.len().saturating_sub(offset);
        let len = (params.RequiredLength.max(0) as usize).min(remaining);
        let slice = &payload[offset..offset + len];

        let op_info = CF_OPERATION_INFO {
            StructSize: std::mem::size_of::<CF_OPERATION_INFO>() as u32,
            Type: CF_OPERATION_TYPE_TRANSFER_DATA,
            ConnectionKey: info.ConnectionKey,
            TransferKey: info.TransferKey,
            CorrelationVector: std::ptr::null(),
            SyncStatus: std::ptr::null(),
            RequestKey: info.RequestKey,
        };
        let mut op_params = CF_OPERATION_PARAMETERS::default();
        op_params.ParamSize = (std::mem::offset_of!(CF_OPERATION_PARAMETERS, Anonymous)
            + std::mem::size_of::<CF_OPERATION_PARAMETERS_0_6>())
            as u32;
        op_params.Anonymous.TransferData = CF_OPERATION_PARAMETERS_0_6 {
            Flags: CF_OPERATION_TRANSFER_DATA_FLAG_NONE,
            CompletionStatus: NTSTATUS(0),
            Buffer: slice.as_ptr().cast::<c_void>(),
            Offset: params.RequiredFileOffset,
            Length: len as i64,
        };
        let _ = CfExecute(&op_info, &mut op_params);
    }

    unsafe extern "system" fn on_cancel_fetch_data(
        callback_info: *const CF_CALLBACK_INFO,
        _callback_params: *const CF_CALLBACK_PARAMETERS,
    ) {
        let info = &*callback_info;
        let state = &*(info.CallbackContext.cast::<Arc<Mutex<MockCloudState>>>());
        let id_slice = std::slice::from_raw_parts(
            info.FileIdentity.cast::<u8>(),
            info.FileIdentityLength as usize,
        );
        let id = String::from_utf8_lossy(id_slice).into_owned();
        state.lock().unwrap().cancel_calls.push(id);
    }

    unsafe extern "system" fn on_fetch_placeholders(
        callback_info: *const CF_CALLBACK_INFO,
        _callback_params: *const CF_CALLBACK_PARAMETERS,
    ) {
        let info = &*callback_info;
        let state = &*(info.CallbackContext.cast::<Arc<Mutex<MockCloudState>>>());
        let id_slice = std::slice::from_raw_parts(
            info.FileIdentity.cast::<u8>(),
            info.FileIdentityLength as usize,
        );
        let dir_id = String::from_utf8_lossy(id_slice).into_owned();

        let (child_name, child_id, child_len, file_time_ticks) = {
            let mut guard = state.lock().unwrap();
            guard.fetch_placeholder_calls.push(dir_id.clone());
            if dir_id == "dir:sub" {
                let bytes = guard
                    .files
                    .get("sub/inner.pdf")
                    .cloned()
                    .unwrap_or_default();
                (
                    Some("inner.pdf"),
                    "sub/inner.pdf".to_owned(),
                    bytes.len() as i64,
                    guard.file_time_ticks,
                )
            } else {
                (None, String::new(), 0, guard.file_time_ticks)
            }
        };

        let op_info = CF_OPERATION_INFO {
            StructSize: std::mem::size_of::<CF_OPERATION_INFO>() as u32,
            Type: CF_OPERATION_TYPE_TRANSFER_PLACEHOLDERS,
            ConnectionKey: info.ConnectionKey,
            TransferKey: info.TransferKey,
            CorrelationVector: std::ptr::null(),
            SyncStatus: std::ptr::null(),
            RequestKey: info.RequestKey,
        };
        let mut op_params = CF_OPERATION_PARAMETERS::default();
        op_params.ParamSize = (std::mem::offset_of!(CF_OPERATION_PARAMETERS, Anonymous)
            + std::mem::size_of::<CF_OPERATION_PARAMETERS_0_7>())
            as u32;

        if let Some(name) = child_name {
            let name_wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
            let id_bytes = child_id.as_bytes();
            let mut entries = [CF_PLACEHOLDER_CREATE_INFO {
                RelativeFileName: PCWSTR(name_wide.as_ptr()),
                FsMetadata: CF_FS_METADATA {
                    BasicInfo: FILE_BASIC_INFO {
                        CreationTime: file_time_ticks,
                        LastAccessTime: file_time_ticks,
                        LastWriteTime: file_time_ticks,
                        ChangeTime: file_time_ticks,
                        FileAttributes: FILE_ATTRIBUTE_NORMAL.0,
                    },
                    FileSize: child_len,
                },
                FileIdentity: id_bytes.as_ptr().cast::<c_void>(),
                FileIdentityLength: id_bytes.len() as u32,
                Flags: CF_PLACEHOLDER_CREATE_FLAG_MARK_IN_SYNC,
                Result: windows::core::HRESULT(0),
                CreateUsn: 0,
            }];
            op_params.Anonymous.TransferPlaceholders = CF_OPERATION_PARAMETERS_0_7 {
                Flags: CF_OPERATION_TRANSFER_PLACEHOLDERS_FLAG_DISABLE_ON_DEMAND_POPULATION,
                CompletionStatus: NTSTATUS(0),
                PlaceholderTotalCount: 1,
                PlaceholderArray: entries.as_mut_ptr(),
                PlaceholderCount: 1,
                EntriesProcessed: 0,
            };
            let _ = CfExecute(&op_info, &mut op_params);
        } else {
            op_params.Anonymous.TransferPlaceholders = CF_OPERATION_PARAMETERS_0_7 {
                Flags: CF_OPERATION_TRANSFER_PLACEHOLDERS_FLAG_DISABLE_ON_DEMAND_POPULATION,
                CompletionStatus: NTSTATUS(0),
                PlaceholderTotalCount: 0,
                PlaceholderArray: std::ptr::null_mut(),
                PlaceholderCount: 0,
                EntriesProcessed: 0,
            };
            let _ = CfExecute(&op_info, &mut op_params);
        }
    }

    unsafe extern "system" fn on_notify_dehydrate_disallow(
        callback_info: *const CF_CALLBACK_INFO,
        _callback_params: *const CF_CALLBACK_PARAMETERS,
    ) {
        let info = &*callback_info;
        let state = &*(info.CallbackContext.cast::<Arc<Mutex<MockCloudState>>>());
        let id_slice = std::slice::from_raw_parts(
            info.FileIdentity.cast::<u8>(),
            info.FileIdentityLength as usize,
        );
        let id = String::from_utf8_lossy(id_slice).into_owned();
        state.lock().unwrap().dehydrate_notify_calls.push(id);

        let op_info = CF_OPERATION_INFO {
            StructSize: std::mem::size_of::<CF_OPERATION_INFO>() as u32,
            Type: CF_OPERATION_TYPE_ACK_DEHYDRATE,
            ConnectionKey: info.ConnectionKey,
            TransferKey: info.TransferKey,
            CorrelationVector: std::ptr::null(),
            SyncStatus: std::ptr::null(),
            RequestKey: info.RequestKey,
        };
        let mut op_params = CF_OPERATION_PARAMETERS::default();
        op_params.ParamSize = (std::mem::offset_of!(CF_OPERATION_PARAMETERS, Anonymous)
            + std::mem::size_of::<CF_OPERATION_PARAMETERS_0_1>())
            as u32;
        op_params.Anonymous.AckDehydrate = CF_OPERATION_PARAMETERS_0_1 {
            Flags: CF_OPERATION_ACK_DEHYDRATE_FLAG_NONE,
            CompletionStatus: STATUS_CLOUD_FILE_DEHYDRATION_DISALLOWED,
            FileIdentity: info.FileIdentity,
            FileIdentityLength: info.FileIdentityLength,
        };
        let _ = CfExecute(&op_info, &mut op_params);
    }

    fn setup_sync_root(
        root_path: &Path,
        state: Arc<Mutex<MockCloudState>>,
        allow_auto_dehydration: bool,
        guid_tail: u64,
    ) -> TestSyncRoot {
        let lock = SYNC_ROOT_TEST_LOCK
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        fs::create_dir_all(root_path).unwrap();
        let wide_root = wide_null(root_path);
        let provider_name: Vec<u16> = format!("SolstoneTestCloud-{guid_tail:016x}\0")
            .encode_utf16()
            .collect();
        let provider_ver: Vec<u16> = "1.0\0".encode_utf16().collect();
        let sync_id = format!("solstone-test-sync-root-{guid_tail:016x}");
        let sync_id_bytes = sync_id.as_bytes();
        let reg = CF_SYNC_REGISTRATION {
            StructSize: std::mem::size_of::<CF_SYNC_REGISTRATION>() as u32,
            ProviderName: PCWSTR(provider_name.as_ptr()),
            ProviderVersion: PCWSTR(provider_ver.as_ptr()),
            SyncRootIdentity: sync_id_bytes.as_ptr().cast::<c_void>(),
            SyncRootIdentityLength: sync_id_bytes.len() as u32,
            FileIdentity: std::ptr::null(),
            FileIdentityLength: 0,
            ProviderId: GUID::from_values(0x5015_704E, 0x2611, 0x49CF, guid_tail.to_le_bytes()),
        };
        let policies = CF_SYNC_POLICIES {
            StructSize: std::mem::size_of::<CF_SYNC_POLICIES>() as u32,
            Hydration: CF_HYDRATION_POLICY {
                Primary: CF_HYDRATION_POLICY_FULL,
                Modifier: if allow_auto_dehydration {
                    CF_HYDRATION_POLICY_MODIFIER_AUTO_DEHYDRATION_ALLOWED
                } else {
                    CF_HYDRATION_POLICY_MODIFIER_NONE
                },
            },
            Population: CF_POPULATION_POLICY {
                Primary: CF_POPULATION_POLICY_FULL,
                Modifier: CF_POPULATION_POLICY_MODIFIER_NONE,
            },
            InSync: CF_INSYNC_POLICY_TRACK_FILE_LAST_WRITE_TIME,
            HardLink: CF_HARDLINK_POLICY_NONE,
            PlaceholderManagement: CF_PLACEHOLDER_MANAGEMENT_POLICY_DEFAULT,
        };
        unsafe {
            CfRegisterSyncRoot(
                PCWSTR(wide_root.as_ptr()),
                &reg,
                &policies,
                CF_REGISTER_FLAG_DISABLE_ON_DEMAND_POPULATION_ON_ROOT,
            )
            .expect("CfRegisterSyncRoot must succeed for current user");
        }

        // Construct the guard right after registration so a panic in
        // `CfConnectSyncRoot` still unregisters the sync root on unwind.
        let state_ptr = Box::into_raw(Box::new(state));
        let mut guard = TestSyncRoot {
            root_path: root_path.to_path_buf(),
            conn_key: None,
            state_ptr,
            _lock: lock,
        };

        let mut callbacks = vec![
            CF_CALLBACK_REGISTRATION {
                Type: CF_CALLBACK_TYPE_FETCH_DATA,
                Callback: Some(on_fetch_data),
            },
            CF_CALLBACK_REGISTRATION {
                Type: CF_CALLBACK_TYPE_CANCEL_FETCH_DATA,
                Callback: Some(on_cancel_fetch_data),
            },
            CF_CALLBACK_REGISTRATION {
                Type: CF_CALLBACK_TYPE_FETCH_PLACEHOLDERS,
                Callback: Some(on_fetch_placeholders),
            },
        ];
        if !allow_auto_dehydration {
            callbacks.push(CF_CALLBACK_REGISTRATION {
                Type: CF_CALLBACK_TYPE_NOTIFY_DEHYDRATE,
                Callback: Some(on_notify_dehydrate_disallow),
            });
        }
        callbacks.push(CF_CALLBACK_REGISTRATION {
            Type: CF_CALLBACK_TYPE_NONE,
            Callback: None,
        });
        let conn_key = unsafe {
            CfConnectSyncRoot(
                PCWSTR(wide_root.as_ptr()),
                callbacks.as_ptr(),
                Some(state_ptr.cast::<c_void>()),
                CF_CONNECT_FLAG_NONE,
            )
            .expect("CfConnectSyncRoot must succeed")
        };
        guard.conn_key = Some(conn_key);
        guard
    }

    fn create_file_placeholder(root: &Path, rel_name: &str, id: &str, size: i64, ticks: i64) {
        let wide_root = wide_null(root);
        let wide_name: Vec<u16> = rel_name.encode_utf16().chain(std::iter::once(0)).collect();
        let id_bytes = id.as_bytes();
        let mut items = [CF_PLACEHOLDER_CREATE_INFO {
            RelativeFileName: PCWSTR(wide_name.as_ptr()),
            FsMetadata: CF_FS_METADATA {
                BasicInfo: FILE_BASIC_INFO {
                    CreationTime: ticks,
                    LastAccessTime: ticks,
                    LastWriteTime: ticks,
                    ChangeTime: ticks,
                    FileAttributes: FILE_ATTRIBUTE_NORMAL.0,
                },
                FileSize: size,
            },
            FileIdentity: id_bytes.as_ptr().cast::<c_void>(),
            FileIdentityLength: id_bytes.len() as u32,
            Flags: CF_PLACEHOLDER_CREATE_FLAG_MARK_IN_SYNC,
            Result: windows::core::HRESULT(0),
            CreateUsn: 0,
        }];
        unsafe {
            CfCreatePlaceholders(
                PCWSTR(wide_root.as_ptr()),
                &mut items,
                CF_CREATE_FLAG_STOP_ON_ERROR,
                None,
            )
            .expect("CfCreatePlaceholders file");
        }
        assert!(
            items[0].Result.is_ok(),
            "placeholder result: {:?}",
            items[0].Result
        );
    }

    fn create_dir_placeholder(root: &Path, rel_name: &str, id: &str, ticks: i64) {
        let wide_root = wide_null(root);
        let wide_name: Vec<u16> = rel_name.encode_utf16().chain(std::iter::once(0)).collect();
        let id_bytes = id.as_bytes();
        let mut items = [CF_PLACEHOLDER_CREATE_INFO {
            RelativeFileName: PCWSTR(wide_name.as_ptr()),
            FsMetadata: CF_FS_METADATA {
                BasicInfo: FILE_BASIC_INFO {
                    CreationTime: ticks,
                    LastAccessTime: ticks,
                    LastWriteTime: ticks,
                    ChangeTime: ticks,
                    FileAttributes: FILE_ATTRIBUTE_DIRECTORY.0,
                },
                FileSize: 0,
            },
            FileIdentity: id_bytes.as_ptr().cast::<c_void>(),
            FileIdentityLength: id_bytes.len() as u32,
            Flags: CF_PLACEHOLDER_CREATE_FLAG_MARK_IN_SYNC,
            Result: windows::core::HRESULT(0),
            CreateUsn: 0,
        }];
        unsafe {
            CfCreatePlaceholders(
                PCWSTR(wide_root.as_ptr()),
                &mut items,
                CF_CREATE_FLAG_STOP_ON_ERROR,
                None,
            )
            .expect("CfCreatePlaceholders dir");
        }
        assert!(
            items[0].Result.is_ok(),
            "dir placeholder result: {:?}",
            items[0].Result
        );
    }

    fn set_pin(path: &Path, pin: CF_PIN_STATE) {
        let wide = wide_null(path);
        let raw = unsafe {
            CreateFileW(
                PCWSTR(wide.as_ptr()),
                (FILE_READ_ATTRIBUTES | FILE_WRITE_ATTRIBUTES).0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS
                    | FILE_FLAG_OPEN_REPARSE_POINT
                    | FILE_FLAG_OPEN_NO_RECALL,
                HANDLE::default(),
            )
        }
        .unwrap();
        let guard = cfapi::OwnedHandle(raw);
        unsafe { CfSetPinState(guard.0, pin, CF_SET_PIN_FLAG_NONE, None) }.unwrap();
    }

    fn get_pin(path: &Path) -> CF_PIN_STATE {
        let wide = wide_null(path);
        let raw = unsafe {
            CreateFileW(
                PCWSTR(wide.as_ptr()),
                FILE_READ_ATTRIBUTES.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_OPEN_NO_RECALL,
                HANDLE::default(),
            )
        }
        .unwrap();
        let guard = cfapi::OwnedHandle(raw);
        cfapi::query_placeholder_standard_info(guard.0)
            .unwrap()
            .PinState
    }

    #[test]
    fn real_cloud_files_hydration_release_pin_protection_and_no_false_delete() {
        let temp = tempfile::tempdir().unwrap();
        let sync_dir = temp.path().join("CloudSync");
        let outside_dir = temp.path().join("PlainLocal");
        fs::create_dir_all(&outside_dir).unwrap();

        let now_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64
            - 900;
        let ticks = (now_secs + 11_644_473_600) * 10_000_000;

        let mut files = BTreeMap::new();
        files.insert(
            "doc.pdf".into(),
            b"%PDF-1.7\nreal cloud pdf content\n".to_vec(),
        );
        files.insert(
            "slow.pdf".into(),
            b"%PDF-1.7\nslow hanging content\n".to_vec(),
        );
        files.insert("local.pdf".into(), b"%PDF-1.7\nalready hydrated\n".to_vec());
        files.insert("pinned.pdf".into(), b"%PDF-1.7\npinned by owner\n".to_vec());
        files.insert(
            "data.bin".into(),
            b"BINARY_DETAILS_ONLY_NEVER_FETCHED".to_vec(),
        );
        files.insert(
            "sub/inner.pdf".into(),
            b"%PDF-1.7\nnested placeholder\n".to_vec(),
        );

        let state = Arc::new(Mutex::new(MockCloudState {
            files: files.clone(),
            hang_id: Some("slow.pdf".into()),
            ignore_cancel_id: None,
            shutdown: Arc::new(AtomicBool::new(false)),
            fetch_data_calls: Vec::new(),
            fetch_placeholder_calls: Vec::new(),
            cancel_calls: Vec::new(),
            dehydrate_notify_calls: Vec::new(),
            file_time_ticks: ticks,
        }));

        let _guard = setup_sync_root(&sync_dir, Arc::clone(&state), true, 0x0102_0304_0506_0708);
        create_file_placeholder(
            &sync_dir,
            "doc.pdf",
            "doc.pdf",
            files["doc.pdf"].len() as i64,
            ticks,
        );
        create_file_placeholder(
            &sync_dir,
            "slow.pdf",
            "slow.pdf",
            files["slow.pdf"].len() as i64,
            ticks,
        );
        create_file_placeholder(
            &sync_dir,
            "local.pdf",
            "local.pdf",
            files["local.pdf"].len() as i64,
            ticks,
        );
        create_file_placeholder(
            &sync_dir,
            "pinned.pdf",
            "pinned.pdf",
            files["pinned.pdf"].len() as i64,
            ticks,
        );
        create_file_placeholder(
            &sync_dir,
            "data.bin",
            "data.bin",
            files["data.bin"].len() as i64,
            ticks,
        );

        let root = folders_source::classify::normalize_path(&sync_dir);
        let wf = WindowsFolders;

        // 1. Sync root detection and non-cloud file refusal.
        assert!(wf.is_cloud_folder(&root));
        assert!(!wf.is_cloud_folder(&outside_dir));
        let plain_file = outside_dir.join("plain.pdf");
        fs::write(&plain_file, b"%PDF-1.7\nplain local\n").unwrap();
        let plain_meta = fs::symlink_metadata(&plain_file).unwrap();
        let plain_mtime_ns = plain_meta
            .modified()
            .unwrap()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos() as i128;
        assert_eq!(
            wf.release_cloud_download(&outside_dir, &plain_file, plain_meta.len(), plain_mtime_ns),
            CloudReleaseOutcome::KeepLocal
        );

        // 2. Hydrate local.pdf & pinned.pdf up front, and pin pinned.pdf.
        assert_eq!(
            wf.fetch_from_cloud(&root, &root.join("local.pdf"), Duration::from_secs(5)),
            CloudFetchOutcome::Downloaded
        );
        assert_eq!(
            wf.fetch_from_cloud(&root, &root.join("pinned.pdf"), Duration::from_secs(5)),
            CloudFetchOutcome::Downloaded
        );
        set_pin(&root.join("pinned.pdf"), CF_PIN_STATE_PINNED);
        state.lock().unwrap().fetch_data_calls.clear();

        // 3. Hydrated cloud placeholder is NOT treated as symlink or placeholder, and open_file SUCCEEDS.
        let local_meta = fs::symlink_metadata(root.join("local.pdf")).unwrap();
        assert!(!wf
            .is_symlink_or_non_cloud_reparse(&root.join("local.pdf"), &local_meta)
            .unwrap());
        assert!(!wf.is_cloud_placeholder(&root.join("local.pdf"), &local_meta));
        assert_eq!(
            wf.read_file(&root, &root.join("local.pdf"), 1024).unwrap(),
            files["local.pdf"]
        );
        // Asking to fetch an already-local file returns AlreadyLocal with ZERO FETCH_DATA calls.
        assert_eq!(
            wf.fetch_from_cloud(&root, &root.join("local.pdf"), Duration::from_secs(5)),
            CloudFetchOutcome::AlreadyLocal
        );
        assert!(state.lock().unwrap().fetch_data_calls.is_empty());

        // 4. Dehydrated placeholder is detected and refused by open_file with ZERO FETCH_DATA calls.
        let doc_meta = fs::symlink_metadata(root.join("doc.pdf")).unwrap();
        assert!(!wf
            .is_symlink_or_non_cloud_reparse(&root.join("doc.pdf"), &doc_meta)
            .unwrap());
        assert!(wf.is_cloud_placeholder(&root.join("doc.pdf"), &doc_meta));
        assert!(wf.open_file(&root, &root.join("doc.pdf")).is_err());
        assert!(state.lock().unwrap().fetch_data_calls.is_empty());

        // 5. Timeout cancellation on hanging provider returns Failed promptly.
        let t0 = std::time::Instant::now();
        assert_eq!(
            wf.fetch_from_cloud(&root, &root.join("slow.pdf"), Duration::from_millis(250)),
            CloudFetchOutcome::Failed
        );
        assert!(
            t0.elapsed() < Duration::from_secs(2),
            "timeout took {:?}",
            t0.elapsed()
        );
        state.lock().unwrap().fetch_data_calls.clear();

        // 6. Hydrate doc.pdf, verify bytes, verify release rejects wrong size/mtime,
        //    pinned files, pinned ancestor folders (with UNSPECIFIED child!), returns
        //    Busy on an open reader, and dehydrates doc.pdf from a separate non-provider
        //    process without mutating PinState!
        assert_eq!(
            wf.fetch_from_cloud(&root, &root.join("doc.pdf"), Duration::from_secs(5)),
            CloudFetchOutcome::Downloaded
        );
        assert_eq!(
            wf.read_file(&root, &root.join("doc.pdf"), 1024).unwrap(),
            files["doc.pdf"]
        );
        let doc_hydrated_meta = fs::symlink_metadata(root.join("doc.pdf")).unwrap();
        let doc_mtime_ns = doc_hydrated_meta
            .modified()
            .unwrap()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos() as i128;
        // Wrong size rejected as KeepLocal:
        assert_eq!(
            wf.release_cloud_download(&root, &root.join("doc.pdf"), 999, doc_mtime_ns),
            CloudReleaseOutcome::KeepLocal
        );
        // Wrong mtime rejected as KeepLocal:
        assert_eq!(
            wf.release_cloud_download(
                &root,
                &root.join("doc.pdf"),
                files["doc.pdf"].len() as u64,
                doc_mtime_ns + 1_000_000
            ),
            CloudReleaseOutcome::KeepLocal
        );
        // Pinned file MUST NOT be released:
        let pinned_meta = fs::symlink_metadata(root.join("pinned.pdf")).unwrap();
        let pinned_mtime_ns = pinned_meta
            .modified()
            .unwrap()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos() as i128;
        assert_eq!(
            wf.release_cloud_download(
                &root,
                &root.join("pinned.pdf"),
                files["pinned.pdf"].len() as u64,
                pinned_mtime_ns
            ),
            CloudReleaseOutcome::KeepLocal
        );
        assert!(!wf.is_cloud_placeholder(
            &root.join("pinned.pdf"),
            &fs::symlink_metadata(root.join("pinned.pdf")).unwrap()
        ));
        assert_eq!(get_pin(&root.join("pinned.pdf")), CF_PIN_STATE_PINNED);

        // Excluded pin state MUST NOT be released:
        set_pin(&root.join("doc.pdf"), CF_PIN_STATE_EXCLUDED);
        assert_eq!(
            wf.release_cloud_download(
                &root,
                &root.join("doc.pdf"),
                files["doc.pdf"].len() as u64,
                doc_mtime_ns
            ),
            CloudReleaseOutcome::KeepLocal
        );
        set_pin(&root.join("doc.pdf"), CF_PIN_STATE_UNSPECIFIED);

        // Pinned ancestor folder with child left UNSPECIFIED (direct child and nested
        // grandchild) MUST NOT be released — proves ancestor walk without forcing INHERIT!
        // Create and hydrate children BEFORE pinning the parent non-recursively so the
        // children themselves remain CF_PIN_STATE_UNSPECIFIED.
        {
            let pinned_dir = root.join("pinned_parent");
            create_dir_placeholder(&sync_dir, "pinned_parent", "dir:pinned_parent", ticks);
            let nested_dir = pinned_dir.join("unpinned_sub");
            create_dir_placeholder(&pinned_dir, "unpinned_sub", "dir:unpinned_sub", ticks);

            let child_bytes = b"%PDF-1.7\nunspecified child under pinned parent\n".to_vec();
            let deep_bytes = b"%PDF-1.7\ndeep unspecified child under pinned ancestor\n".to_vec();
            {
                let mut g = state.lock().unwrap();
                g.files
                    .insert("pinned_parent/child.pdf".into(), child_bytes.clone());
                g.files.insert(
                    "pinned_parent/unpinned_sub/deep.pdf".into(),
                    deep_bytes.clone(),
                );
            }
            create_file_placeholder(
                &pinned_dir,
                "child.pdf",
                "pinned_parent/child.pdf",
                child_bytes.len() as i64,
                ticks,
            );
            create_file_placeholder(
                &nested_dir,
                "deep.pdf",
                "pinned_parent/unpinned_sub/deep.pdf",
                deep_bytes.len() as i64,
                ticks,
            );

            let child_path = pinned_dir.join("child.pdf");
            let deep_path = nested_dir.join("deep.pdf");
            assert_eq!(
                wf.fetch_from_cloud(&root, &child_path, Duration::from_secs(5)),
                CloudFetchOutcome::Downloaded
            );
            assert_eq!(
                wf.fetch_from_cloud(&root, &deep_path, Duration::from_secs(5)),
                CloudFetchOutcome::Downloaded
            );
            // Pin only the ancestor folder (CF_SET_PIN_FLAG_NONE, non-recursive).
            set_pin(&pinned_dir, CF_PIN_STATE_PINNED);
            // Explicitly ensure neither child was forced to INHERIT or PINNED.
            assert_eq!(get_pin(&child_path), CF_PIN_STATE_UNSPECIFIED);
            assert_eq!(get_pin(&deep_path), CF_PIN_STATE_UNSPECIFIED);

            let child_mtime = fs::symlink_metadata(&child_path)
                .unwrap()
                .modified()
                .unwrap()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos() as i128;
            let deep_mtime = fs::symlink_metadata(&deep_path)
                .unwrap()
                .modified()
                .unwrap()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos() as i128;

            assert_eq!(
                wf.release_cloud_download(
                    &root,
                    &child_path,
                    child_bytes.len() as u64,
                    child_mtime
                ),
                CloudReleaseOutcome::KeepLocal
            );
            assert_eq!(
                wf.release_cloud_download(&root, &deep_path, deep_bytes.len() as u64, deep_mtime),
                CloudReleaseOutcome::KeepLocal
            );
            assert!(
                !wf.is_cloud_placeholder(&child_path, &fs::symlink_metadata(&child_path).unwrap())
            );
            assert!(
                !wf.is_cloud_placeholder(&deep_path, &fs::symlink_metadata(&deep_path).unwrap())
            );

            let _ = fs::remove_file(&deep_path);
            let _ = fs::remove_dir(&nested_dir);
            let _ = fs::remove_file(&child_path);
            let _ = fs::remove_dir(&pinned_dir);
        }

        // Open reader handle (owner viewing the file) MUST return Busy (not KeepLocal):
        {
            let _owner_reader = fs::File::open(root.join("doc.pdf")).unwrap();
            assert_eq!(
                wf.release_cloud_download(
                    &root,
                    &root.join("doc.pdf"),
                    files["doc.pdf"].len() as u64,
                    doc_mtime_ns
                ),
                CloudReleaseOutcome::Busy
            );
            assert!(!wf.is_cloud_placeholder(
                &root.join("doc.pdf"),
                &fs::symlink_metadata(root.join("doc.pdf")).unwrap()
            ));
        }

        // Unchanged doc.pdf releases cleanly from a SEPARATE NON-PROVIDER PROCESS
        // via CfOpenFileWithOplock(EXCLUSIVE) + CfDehydratePlaceholder(NONE),
        // leaving PinState == UNSPECIFIED!
        let (child_stdout, _) = run_child_release(
            &root,
            &root.join("doc.pdf"),
            files["doc.pdf"].len() as u64,
            doc_mtime_ns,
        );
        assert!(
            child_stdout.contains("CHILD_OUTCOME=Released"),
            "external release stdout:\n{child_stdout}"
        );
        assert!(
            child_stdout.contains("CHILD_IS_PLACEHOLDER=true"),
            "external release did not dehydrate:\n{child_stdout}"
        );
        assert!(
            child_stdout.contains("CHILD_PIN=0"),
            "direct external dehydration must not alter PinState:\n{child_stdout}"
        );
        assert!(wf.is_cloud_placeholder(
            &root.join("doc.pdf"),
            &fs::symlink_metadata(root.join("doc.pdf")).unwrap()
        ));

        // 7. Full folders_source::Engine test from a SEPARATE NON-PROVIDER PROCESS:
        //    - unpopulated placeholder dir `sub` populates `sub/inner.pdf` via FETCH_PLACEHOLDERS
        //    - `data.bin` delivers metadata-only with ZERO FETCH_DATA
        //    - dehydrating delivered `local.pdf` emits ZERO Removed events!
        state.lock().unwrap().fetch_data_calls.clear();
        state.lock().unwrap().fetch_placeholder_calls.clear();
        create_dir_placeholder(&sync_dir, "sub", "dir:sub", ticks);
        assert!(wf.is_cloud_folder(&root.join("sub")));
        let engine_state = temp.path().join("engine-state");
        let preview_out = run_child_engine_step("preview_and_deliver", &root, &engine_state);
        assert!(preview_out.contains("CHILD_PREVIEW_AND_DELIVER_OK"));
        // Unpopulated `sub/` was listed via real FETCH_PLACEHOLDERS callback!
        assert!(
            state
                .lock()
                .unwrap()
                .fetch_placeholder_calls
                .iter()
                .any(|s| s == "dir:sub"),
            "expected FETCH_PLACEHOLDERS for dir:sub, got {:?}",
            state.lock().unwrap().fetch_placeholder_calls
        );
        // ZERO FETCH_DATA calls during preview or data.bin delivery!
        assert!(
            state.lock().unwrap().fetch_data_calls.is_empty(),
            "unexpected FETCH_DATA calls: {:?}",
            state.lock().unwrap().fetch_data_calls
        );

        // Now dehydrate `local.pdf` (simulating OneDrive "Free up space") and scan from child:
        let local_mtime_ns = fs::symlink_metadata(root.join("local.pdf"))
            .unwrap()
            .modified()
            .unwrap()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos() as i128;
        assert_eq!(
            wf.release_cloud_download(
                &root,
                &root.join("local.pdf"),
                files["local.pdf"].len() as u64,
                local_mtime_ns
            ),
            CloudReleaseOutcome::Released
        );
        assert!(wf.is_cloud_placeholder(
            &root.join("local.pdf"),
            &fs::symlink_metadata(root.join("local.pdf")).unwrap()
        ));
        let scan_out = run_child_engine_step("scan_after_dehydrate", &root, &engine_state);
        assert!(scan_out.contains("CHILD_SCAN_OK"));
    }

    #[test]
    fn real_cloud_files_pin_unpinned_fallback_when_direct_dehydration_disallowed() {
        let temp = tempfile::tempdir().unwrap();
        let sync_dir = temp.path().join("PolicySync");
        let now_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64
            - 900;
        let ticks = (now_secs + 11_644_473_600) * 10_000_000;

        let mut files = BTreeMap::new();
        files.insert("note.md".into(), b"# hello from cloud\n".to_vec());
        let state = Arc::new(Mutex::new(MockCloudState {
            files: files.clone(),
            hang_id: None,
            ignore_cancel_id: None,
            shutdown: Arc::new(AtomicBool::new(false)),
            fetch_data_calls: Vec::new(),
            fetch_placeholder_calls: Vec::new(),
            cancel_calls: Vec::new(),
            dehydrate_notify_calls: Vec::new(),
            file_time_ticks: ticks,
        }));

        // Register WITHOUT AUTO_DEHYDRATION_ALLOWED and KEEP the provider CONNECTED
        // with `on_notify_dehydrate_disallow`, then invoke release from a SEPARATE
        // non-provider child process so cldflt.sys REALLY invokes NOTIFY_DEHYDRATE
        // and refuses direct dehydration with ERROR_CLOUD_FILE_DEHYDRATION_DISALLOWED.
        let _guard = setup_sync_root(&sync_dir, Arc::clone(&state), false, 0x1112_1314_1516_1718);
        create_file_placeholder(
            &sync_dir,
            "note.md",
            "note.md",
            files["note.md"].len() as i64,
            ticks,
        );

        let root = folders_source::classify::normalize_path(&sync_dir);
        let note_path = root.join("note.md");
        let wf = WindowsFolders;
        assert_eq!(
            wf.fetch_from_cloud(&root, &note_path, Duration::from_secs(5)),
            CloudFetchOutcome::Downloaded
        );
        let mtime_ns = fs::symlink_metadata(&note_path)
            .unwrap()
            .modified()
            .unwrap()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos() as i128;
        assert_eq!(get_pin(&note_path), CF_PIN_STATE_UNSPECIFIED);

        let (child_stdout, _) =
            run_child_release(&root, &note_path, files["note.md"].len() as u64, mtime_ns);
        let notify_calls = state.lock().unwrap().dehydrate_notify_calls.clone();
        assert!(
            child_stdout.contains("CHILD_OUTCOME=Released"),
            "child policy-refusal stdout (notify_calls={notify_calls:?}):\n{child_stdout}"
        );
        assert!(
            notify_calls.iter().any(|id| id == "note.md"),
            "connected provider's on_notify_dehydrate_disallow must have fired, got {notify_calls:?}"
        );
        assert_eq!(get_pin(&note_path), CF_PIN_STATE_UNPINNED);
    }

    #[test]
    fn real_cloud_files_unresponsive_provider_cancel_wait_is_bounded() {
        let temp = tempfile::tempdir().unwrap();
        let sync_dir = temp.path().join("StuckSync");
        let now_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64
            - 900;
        let ticks = (now_secs + 11_644_473_600) * 10_000_000;

        let mut files = BTreeMap::new();
        files.insert("stuck.pdf".into(), b"%PDF-1.7\nnever arrives\n".to_vec());
        let shutdown = Arc::new(AtomicBool::new(false));
        let state = Arc::new(Mutex::new(MockCloudState {
            files: files.clone(),
            hang_id: None,
            ignore_cancel_id: Some("stuck.pdf".into()),
            shutdown: Arc::clone(&shutdown),
            fetch_data_calls: Vec::new(),
            fetch_placeholder_calls: Vec::new(),
            cancel_calls: Vec::new(),
            dehydrate_notify_calls: Vec::new(),
            file_time_ticks: ticks,
        }));

        let _guard = setup_sync_root(&sync_dir, Arc::clone(&state), true, 0x2122_2324_2526_2728);
        create_file_placeholder(
            &sync_dir,
            "stuck.pdf",
            "stuck.pdf",
            files["stuck.pdf"].len() as i64,
            ticks,
        );

        let root = folders_source::classify::normalize_path(&sync_dir);
        let stuck_path = root.join("stuck.pdf");
        let wf = WindowsFolders;

        let t0 = std::time::Instant::now();
        assert_eq!(
            wf.fetch_from_cloud(&root, &stuck_path, Duration::from_millis(200)),
            CloudFetchOutcome::Failed
        );
        let elapsed = t0.elapsed();
        assert!(
            elapsed < Duration::from_secs(5),
            "cancel wait must be bounded by CANCEL_WAIT_MS even when provider ignores cancel, took {elapsed:?}"
        );
        assert!(
            state
                .lock()
                .unwrap()
                .fetch_data_calls
                .iter()
                .any(|id| id == "stuck.pdf"),
            "expected stuck.pdf to enter the unresponsive FETCH_DATA callback"
        );
        shutdown.store(true, Ordering::Release);
    }

    #[test]
    fn real_cloud_files_photo_placeholders_zero_hydration_until_selected() {
        let temp = tempfile::tempdir().unwrap();
        let sync_dir = temp.path().join("PhotoSync");
        let engine_state = temp.path().join("engine_state");
        let now_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64
            - 900;
        let ticks = (now_secs + 11_644_473_600) * 10_000_000;

        // Build a real 100x80 JPEG via WIC so prepare_photo_preview_512 decodes it cleanly.
        let real_jpg = {
            use windows::Win32::Graphics::Imaging::{
                CLSID_WICImagingFactory, GUID_ContainerFormatJpeg, GUID_WICPixelFormat24bppBGR,
                IWICBitmapFrameEncode, IWICImagingFactory, WICBitmapEncoderNoCache,
            };
            use windows::Win32::System::Com::StructuredStorage::CreateStreamOnHGlobal;
            use windows::Win32::System::Com::{
                CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
                COINIT_MULTITHREADED, STREAM_SEEK_END, STREAM_SEEK_SET,
            };
            unsafe {
                struct ComGuard(bool);
                impl Drop for ComGuard {
                    fn drop(&mut self) {
                        if self.0 {
                            unsafe { CoUninitialize() };
                        }
                    }
                }
                let init = CoInitializeEx(None, COINIT_MULTITHREADED);
                let _com_guard = ComGuard(init.is_ok());
                let factory: IWICImagingFactory =
                    CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).unwrap();
                let output = CreateStreamOnHGlobal(None, true).unwrap();
                let encoder = factory
                    .CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null())
                    .unwrap();
                encoder
                    .Initialize(&output, WICBitmapEncoderNoCache)
                    .unwrap();
                let mut target: Option<IWICBitmapFrameEncode> = None;
                encoder
                    .CreateNewFrame(&mut target, std::ptr::null_mut())
                    .unwrap();
                let target = target.unwrap();
                target.Initialize(None).unwrap();
                target.SetSize(100, 80).unwrap();
                let mut fmt = GUID_WICPixelFormat24bppBGR;
                target.SetPixelFormat(&mut fmt).unwrap();
                let bgr = vec![0x66u8; 100 * 80 * 3];
                target.WritePixels(80, 100 * 3, &bgr).unwrap();
                target.Commit().unwrap();
                encoder.Commit().unwrap();
                let mut size = 0u64;
                output.Seek(0, STREAM_SEEK_END, Some(&mut size)).unwrap();
                output.Seek(0, STREAM_SEEK_SET, None).unwrap();
                let mut buf = vec![0u8; size as usize];
                let mut read = 0u32;
                output
                    .Read(buf.as_mut_ptr().cast(), size as u32, Some(&mut read))
                    .ok()
                    .unwrap();
                buf.truncate(read as usize);
                buf
            }
        };

        let mut files = BTreeMap::new();
        files.insert("unselected.jpg".into(), real_jpg.clone());
        files.insert(
            "unselected.png".into(),
            b"\x89PNG\r\n\x1a\n\0\0\0\0IEND\xaeB`\x82".to_vec(),
        );
        files.insert("selected.jpg".into(), real_jpg);
        let state = Arc::new(Mutex::new(MockCloudState {
            files: files.clone(),
            hang_id: None,
            ignore_cancel_id: None,
            shutdown: Arc::new(AtomicBool::new(false)),
            fetch_data_calls: Vec::new(),
            fetch_placeholder_calls: Vec::new(),
            cancel_calls: Vec::new(),
            dehydrate_notify_calls: Vec::new(),
            file_time_ticks: ticks,
        }));

        let _guard = setup_sync_root(&sync_dir, Arc::clone(&state), true, 0x3132_3334_3536_3738);
        for (name, bytes) in &files {
            create_file_placeholder(&sync_dir, name, name, bytes.len() as i64, ticks);
        }

        let root = folders_source::classify::normalize_path(&sync_dir);
        let stdout =
            run_child_engine_step("photo_placeholders_scan_and_select", &root, &engine_state);
        assert!(
            stdout.contains("CHILD_PHOTO_CLOUD_OK"),
            "child photo cloud test output:\n{stdout}"
        );
        let fetches = state.lock().unwrap().fetch_data_calls.clone();
        assert_eq!(
            fetches,
            vec!["selected.jpg".to_owned()],
            "ONLY selected.jpg may incur FETCH_DATA; unselected.jpg and unselected.png must stay untouched"
        );
    }
}

#[cfg(test)]
mod png_marker_tests {
    use super::*;
    use std::io::{Cursor, Read, Seek, SeekFrom};

    struct CountingReader<R> {
        inner: R,
        bytes_read: u64,
    }

    impl<R: Read> Read for CountingReader<R> {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let n = self.inner.read(buf)?;
            self.bytes_read = self.bytes_read.saturating_add(n as u64);
            Ok(n)
        }
    }

    impl<R: Seek> Seek for CountingReader<R> {
        fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
            self.inner.seek(pos)
        }
    }

    fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(12 + data.len());
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        out.extend_from_slice(&[0u8; 4]); // dummy CRC
        out
    }

    #[test]
    fn bounded_png_scanner_detects_game_bar_before_and_after_idat_without_reading_idat() {
        // 4 MiB IDAT payload + Game Bar iTXt before IDAT
        let mut before = PNG_SIGNATURE.to_vec();
        before.extend_from_slice(&png_chunk(b"IHDR", &[0u8; 13]));
        before.extend_from_slice(&png_chunk(b"iTXt", b"Microsoft.GameDVR.Title\0hello"));
        before.extend_from_slice(&png_chunk(b"IDAT", &vec![0xABu8; 4 * 1024 * 1024]));
        before.extend_from_slice(&png_chunk(b"IEND", &[]));
        let mut reader = CountingReader {
            inner: Cursor::new(before),
            bytes_read: 0,
        };
        assert!(png_has_game_bar_marker_bounded(&mut reader));
        assert!(reader.bytes_read < 1024);

        // 4 MiB IDAT payload + Game Bar iTXt AFTER IDAT (seeks over 4 MiB IDAT!)
        let mut after = PNG_SIGNATURE.to_vec();
        after.extend_from_slice(&png_chunk(b"IHDR", &[0u8; 13]));
        after.extend_from_slice(&png_chunk(b"IDAT", &vec![0xCDu8; 4 * 1024 * 1024]));
        after.extend_from_slice(&png_chunk(b"iTXt", b"Microsoft.GameDVR.App\0game"));
        after.extend_from_slice(&png_chunk(b"IEND", &[]));
        let mut reader = CountingReader {
            inner: Cursor::new(after),
            bytes_read: 0,
        };
        assert!(png_has_game_bar_marker_bounded(&mut reader));
        assert!(
            reader.bytes_read < 1024,
            "must seek past 4 MiB IDAT, read {}",
            reader.bytes_read
        );

        // 4 MiB non-Game-Bar PNG photo reads < 1 KiB and returns false.
        let mut plain = PNG_SIGNATURE.to_vec();
        plain.extend_from_slice(&png_chunk(b"IHDR", &[0u8; 13]));
        plain.extend_from_slice(&png_chunk(b"IDAT", &vec![0xEFu8; 4 * 1024 * 1024]));
        plain.extend_from_slice(&png_chunk(b"IEND", &[]));
        let mut reader = CountingReader {
            inner: Cursor::new(plain),
            bytes_read: 0,
        };
        assert!(!png_has_game_bar_marker_bounded(&mut reader));
        assert!(
            reader.bytes_read < 1024,
            "non-Game-Bar 4 MiB PNG read {} bytes",
            reader.bytes_read
        );
    }

    #[test]
    fn bounded_png_scanner_rejects_corrupt_u32_max_length_and_excess_chunks() {
        let mut corrupt = PNG_SIGNATURE.to_vec();
        corrupt.extend_from_slice(&u32::MAX.to_be_bytes());
        corrupt.extend_from_slice(b"IDAT");
        corrupt.extend_from_slice(&[0u8; 16]);
        assert!(!png_has_game_bar_marker_bounded(&mut Cursor::new(corrupt)));

        let mut many = PNG_SIGNATURE.to_vec();
        for _ in 0..(MAX_PNG_CHUNKS + 20) {
            many.extend_from_slice(&png_chunk(b"tEXt", b"a"));
        }
        many.extend_from_slice(&png_chunk(b"iTXt", b"Microsoft.GameDVR.Late\0x"));
        many.extend_from_slice(&png_chunk(b"IEND", &[]));
        assert!(!png_has_game_bar_marker_bounded(&mut Cursor::new(many)));
    }

    #[test]
    fn classify_win_reparse_handles_cloud_symlinks_offline_and_concurrent_removal() {
        const ATTR_NORMAL: u32 = 0x80;
        const ATTR_OFFLINE: u32 = 0x1000;
        const TAG_SYMLINK: u32 = 0xA000_000C;
        const TAG_CLOUD_3: u32 = IO_REPARSE_TAG_CLOUD_VALUE | 0x3000;

        // 1. Regular non-reparse file never calls query_tag.
        let mut queried = 0usize;
        let kind = classify_win_reparse(
            ATTR_NORMAL,
            || {
                queried += 1;
                Ok((ATTR_NORMAL, 0))
            },
            |_, _| false,
        )
        .unwrap();
        assert_eq!(kind, EntryReparseKind::Regular);
        assert_eq!(queried, 0);

        // 2. Non-reparse FILE_ATTRIBUTE_OFFLINE classifies as CloudPlaceholder without query_tag.
        let kind = classify_win_reparse(
            ATTR_OFFLINE,
            || {
                queried += 1;
                Ok((ATTR_OFFLINE, 0))
            },
            |_, _| false,
        )
        .unwrap();
        assert_eq!(kind, EntryReparseKind::CloudPlaceholder);
        assert_eq!(queried, 0);

        // 3. Hydrated cloud reparse entry queries tag once and returns CloudHydrated.
        let kind = classify_win_reparse(
            FILE_ATTRIBUTE_REPARSE_POINT,
            || {
                queried += 1;
                Ok((FILE_ATTRIBUTE_REPARSE_POINT, TAG_CLOUD_3))
            },
            |_, _| false,
        )
        .unwrap();
        assert_eq!(kind, EntryReparseKind::CloudHydrated);
        assert_eq!(queried, 1);

        // 4. Dehydrated cloud reparse via attrs_are_placeholder == true.
        let kind = classify_win_reparse(
            FILE_ATTRIBUTE_REPARSE_POINT,
            || Ok((FILE_ATTRIBUTE_REPARSE_POINT | ATTR_OFFLINE, TAG_CLOUD_3)),
            |_, _| false,
        )
        .unwrap();
        assert_eq!(kind, EntryReparseKind::CloudPlaceholder);

        // 5. Dehydrated cloud reparse via CfApi partial-state predicate (attrs_are_placeholder == false).
        let kind = classify_win_reparse(
            FILE_ATTRIBUTE_REPARSE_POINT,
            || Ok((FILE_ATTRIBUTE_REPARSE_POINT, IO_REPARSE_TAG_ONEDRIVE_VALUE)),
            |_, _| true,
        )
        .unwrap();
        assert_eq!(kind, EntryReparseKind::CloudPlaceholder);

        // 6. Offline-attributed symlink MUST classify as SymlinkOrNonCloud, never CloudPlaceholder!
        let kind = classify_win_reparse(
            FILE_ATTRIBUTE_REPARSE_POINT | ATTR_OFFLINE,
            || Ok((FILE_ATTRIBUTE_REPARSE_POINT | ATTR_OFFLINE, TAG_SYMLINK)),
            |_, _| true,
        )
        .unwrap();
        assert_eq!(kind, EntryReparseKind::SymlinkOrNonCloud);

        // 7. Concurrent reparse removal between symlink_metadata and query_attribute_tag.
        let kind = classify_win_reparse(
            FILE_ATTRIBUTE_REPARSE_POINT,
            || Ok((ATTR_NORMAL, 0)),
            |_, _| true,
        )
        .unwrap();
        assert_eq!(kind, EntryReparseKind::Regular);
        let kind = classify_win_reparse(
            FILE_ATTRIBUTE_REPARSE_POINT,
            || Ok((ATTR_OFFLINE, 0)),
            |_, _| false,
        )
        .unwrap();
        assert_eq!(kind, EntryReparseKind::CloudPlaceholder);
    }

    #[cfg(windows)]
    #[test]
    fn cloud_reparse_tag_constants_match_windows_sdk() {
        use windows::Win32::System::SystemServices::{
            IO_REPARSE_TAG_CLOUD, IO_REPARSE_TAG_CLOUD_MASK, IO_REPARSE_TAG_ONEDRIVE,
        };
        assert_eq!(IO_REPARSE_TAG_CLOUD_VALUE, IO_REPARSE_TAG_CLOUD);
        assert_eq!(IO_REPARSE_TAG_CLOUD_MASK_VALUE, IO_REPARSE_TAG_CLOUD_MASK);
        assert_eq!(IO_REPARSE_TAG_ONEDRIVE_VALUE, IO_REPARSE_TAG_ONEDRIVE);
    }
}
