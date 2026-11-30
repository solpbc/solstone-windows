// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Windows platform hooks for the folder source: local clock/offset,
//! `%USERPROFILE%`, NTFS/ReFS directory file IDs, `:Zone.Identifier` alternate
//! data stream reads (without hydrating cloud placeholders), Cloud Files API
//! (`CfApi`) sync-root detection, bounded hydration with timeout, safe release
//! of app-downloaded copies, hidden/system and reparse-point attribute checks,
//! Windows screenshot recognition, and WIC image conversion.

use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use folders_source::{
    classify::path_starts_with_ci, CloudDownloadPauseReason, CloudFetchOutcome, ConvertedImage,
    FileKind, FolderPlatform, ZoneIdentifier,
};
use observer_model::LocalOffset;
#[cfg(windows)]
use solstone_folder_sync::files as folder_sync;

#[cfg(windows)]
const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
#[cfg(windows)]
const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;
#[cfg(windows)]
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
#[cfg(windows)]
const FILE_ATTRIBUTE_OFFLINE: u32 = 0x1000;
#[cfg(windows)]
const FILE_ATTRIBUTE_RECALL_ON_OPEN: u32 = 0x0004_0000;
#[cfg(windows)]
const FILE_ATTRIBUTE_PINNED: u32 = 0x0008_0000;
#[cfg(windows)]
const FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;
#[cfg(windows)]
const MAX_ZONE_ID_BYTES: u64 = 16 * 1024;
#[cfg(windows)]
const PLACEHOLDER_INFO_BUF_BYTES: usize = 5120;
#[cfg(windows)]
const WINDOWS_TICKS_TO_UNIX_EPOCH: i128 = 116_444_736_000_000_000;

static SYSTEM_SUSPENDING: AtomicBool = AtomicBool::new(false);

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
            .local_zone(secs)
            .ok()
            .and_then(|z| i32::try_from(z.utc_offset_seconds).ok())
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
        let pre_tag = query_attribute_tag(path)?;
        if is_hidden_or_system_attrs(pre_tag.FileAttributes)
            || (pre_tag.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
                && !is_cloud_reparse_tag(pre_tag.ReparseTag))
            || is_dehydrated_placeholder(pre_tag.FileAttributes, pre_tag.ReparseTag)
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
        let tag_info = handle_attribute_tag(handle)?;
        if is_hidden_or_system_attrs(tag_info.FileAttributes) {
            return Err(io::Error::other("file is not available locally"));
        }
        if tag_info.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
            && !is_cloud_reparse_tag(tag_info.ReparseTag)
        {
            return Err(io::Error::other("file is not available locally"));
        }
        if is_dehydrated_placeholder(tag_info.FileAttributes, tag_info.ReparseTag) {
            return Err(io::Error::other("file is not available locally"));
        }
        let resolved = final_path_by_handle(handle)?;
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
            query_attribute_tag(path).map(|info| !is_cloud_reparse_tag(info.ReparseTag))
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
                if let Ok(info) = query_attribute_tag(path) {
                    return is_dehydrated_placeholder(info.FileAttributes, info.ReparseTag);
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

    fn is_cloud_folder(&self, path: &Path) -> bool {
        #[cfg(windows)]
        {
            is_under_sync_root(path)
        }
        #[cfg(not(windows))]
        {
            let _ = path;
            false
        }
    }

    fn is_screenshot_by_name(&self, path: &Path) -> bool {
        if let Some(own) = crate::screenshots::own_folder() {
            if path_starts_with_ci(path, &own) {
                return true;
            }
        }
        path.file_stem()
            .and_then(|s| s.to_str())
            .is_some_and(screenshots_source::rules::has_name_stamp)
    }

    fn is_screenshot(&self, root: &Path, path: &Path, extension: Option<&str>) -> bool {
        if self.is_screenshot_by_name(path) {
            return true;
        }
        if extension.is_some_and(|ext| ext.eq_ignore_ascii_case("png")) {
            if let Ok(bytes) = self.read_file(root, path, folders_source::types::MAX_CONTENT_BYTES)
            {
                return screenshots_source::rules::has_game_bar_marker(&bytes);
            }
        }
        false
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
            fetch_from_cloud_win(root, path, timeout)
        }
        #[cfg(not(windows))]
        {
            let _ = (root, path, timeout);
            CloudFetchOutcome::Failed
        }
    }

    fn release_cloud_download(
        &self,
        root: &Path,
        path: &Path,
        expected_size: u64,
        expected_mtime_ns: i128,
    ) -> bool {
        #[cfg(windows)]
        {
            release_cloud_download_win(root, path, expected_size, expected_mtime_ns)
        }
        #[cfg(not(windows))]
        {
            let _ = (root, path, expected_size, expected_mtime_ns);
            false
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

#[cfg(windows)]
fn is_cloud_reparse_tag(tag: u32) -> bool {
    use windows::Win32::System::SystemServices::{
        IO_REPARSE_TAG_CLOUD, IO_REPARSE_TAG_CLOUD_MASK, IO_REPARSE_TAG_ONEDRIVE,
    };
    (tag & !IO_REPARSE_TAG_CLOUD_MASK) == IO_REPARSE_TAG_CLOUD || tag == IO_REPARSE_TAG_ONEDRIVE
}

#[cfg(windows)]
fn is_dehydrated_placeholder(attrs: u32, reparse_tag: u32) -> bool {
    use windows::Win32::Storage::CloudFilters::{
        CfGetPlaceholderStateFromAttributeTag, CF_PLACEHOLDER_STATE_INVALID,
        CF_PLACEHOLDER_STATE_PARTIAL, CF_PLACEHOLDER_STATE_PARTIALLY_ON_DISK,
    };
    if attrs_are_online_only(attrs) {
        return true;
    }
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

#[cfg(windows)]
struct OwnedHandle(windows::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: handle is owned exclusively by this guard.
            unsafe {
                let _ = windows::Win32::Foundation::CloseHandle(self.0);
            }
        }
    }
}

#[cfg(windows)]
struct ProtectedHandle(windows::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl Drop for ProtectedHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: protected handle came from `CfOpenFileWithOplock`.
            unsafe {
                windows::Win32::Storage::CloudFilters::CfCloseHandle(self.0);
            }
        }
    }
}

/// Scoped reference on a [`ProtectedHandle`] via `CfReferenceProtectedHandle`
/// / `CfReleaseProtectedHandle` so the underlying Win32 handle cannot be closed
/// asynchronously on an oplock break while Win32 calls are using it.
#[cfg(windows)]
struct ProtectedHandleRef(windows::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl ProtectedHandleRef {
    fn acquire(protected: &ProtectedHandle) -> Option<Self> {
        // SAFETY: `protected.0` is a live protected handle from `CfOpenFileWithOplock`.
        if unsafe { windows::Win32::Storage::CloudFilters::CfReferenceProtectedHandle(protected.0) }
            .as_bool()
        {
            Some(Self(protected.0))
        } else {
            None
        }
    }

    fn win32_handle(&self) -> windows::Win32::Foundation::HANDLE {
        // SAFETY: we hold an active reference via `CfReferenceProtectedHandle`.
        unsafe {
            windows::Win32::Storage::CloudFilters::CfGetWin32HandleFromProtectedHandle(self.0)
        }
    }
}

#[cfg(windows)]
impl Drop for ProtectedHandleRef {
    fn drop(&mut self) {
        // SAFETY: paired with `CfReferenceProtectedHandle` in `acquire`.
        unsafe {
            windows::Win32::Storage::CloudFilters::CfReleaseProtectedHandle(self.0);
        }
    }
}

#[cfg(windows)]
fn handle_matches_expected_path(
    handle: windows::Win32::Foundation::HANDLE,
    root: &Path,
    expected_path: &Path,
) -> bool {
    let Ok(resolved) = final_path_by_handle(handle) else {
        return false;
    };
    let resolved_clean = folders_source::classify::strip_verbatim_prefix(&resolved);
    let root_clean = folders_source::classify::strip_verbatim_prefix(root);
    let expected_clean = folders_source::classify::strip_verbatim_prefix(expected_path);
    path_starts_with_ci(&resolved_clean, &root_clean)
        && folders_source::classify::paths_equal(&resolved_clean, &expected_clean)
}

#[cfg(windows)]
fn handle_attribute_tag(
    handle: windows::Win32::Foundation::HANDLE,
) -> std::io::Result<windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_TAG_INFO> {
    use std::ffi::c_void;
    use std::io;
    use std::mem::size_of;
    use windows::Win32::Storage::FileSystem::{
        FileAttributeTagInfo, GetFileInformationByHandleEx, FILE_ATTRIBUTE_TAG_INFO,
    };
    let mut info = FILE_ATTRIBUTE_TAG_INFO::default();
    // SAFETY: `handle` is valid and `info` has the exact layout expected for `FileAttributeTagInfo`.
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

#[cfg(windows)]
fn query_attribute_tag(
    path: &Path,
) -> std::io::Result<windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_TAG_INFO> {
    use std::io;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_NO_RECALL,
        FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ,
        FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    let wide = wide_null(path);
    // SAFETY: `wide` is NUL-terminated for the duration of the call; attribute-only open never hydrates.
    let raw = unsafe {
        CreateFileW(
            PCWSTR(wide.as_ptr()),
            FILE_READ_ATTRIBUTES.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_OPEN_NO_RECALL,
            HANDLE::default(),
        )
    }
    .map_err(|err| io::Error::from_raw_os_error(err.code().0))?;
    let guard = OwnedHandle(raw);
    handle_attribute_tag(guard.0)
}

#[cfg(windows)]
fn final_path_by_handle(handle: windows::Win32::Foundation::HANDLE) -> std::io::Result<PathBuf> {
    use std::io;
    use std::os::windows::ffi::OsStringExt;
    use windows::Win32::Storage::FileSystem::{GetFinalPathNameByHandleW, VOLUME_NAME_DOS};
    let mut name = vec![0u16; 512];
    loop {
        // SAFETY: `handle` is valid and `name` is writable for `name.len()` u16 elements.
        let len = unsafe { GetFinalPathNameByHandleW(handle, &mut name, VOLUME_NAME_DOS) } as usize;
        if len == 0 {
            return Err(io::Error::last_os_error());
        }
        if len < name.len() {
            return Ok(PathBuf::from(OsString::from_wide(&name[..len])));
        }
        name.resize(len + 1, 0);
    }
}

#[cfg(windows)]
fn is_under_sync_root(path: &Path) -> bool {
    use std::ffi::c_void;
    use std::mem::size_of;
    use windows::core::PCWSTR;
    use windows::Win32::Storage::CloudFilters::{
        CfGetSyncRootInfoByPath, CF_SYNC_ROOT_BASIC_INFO, CF_SYNC_ROOT_INFO_BASIC,
    };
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

#[cfg(windows)]
fn query_placeholder_standard_info(
    handle: windows::Win32::Foundation::HANDLE,
) -> Option<windows::Win32::Storage::CloudFilters::CF_PLACEHOLDER_STANDARD_INFO> {
    use std::ffi::c_void;
    use std::mem::{offset_of, size_of};
    use windows::Win32::Storage::CloudFilters::{
        CfGetPlaceholderInfo, CF_PLACEHOLDER_INFO_STANDARD, CF_PLACEHOLDER_STANDARD_INFO,
    };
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
    if res.is_err() || (returned as usize) < offset_of!(CF_PLACEHOLDER_STANDARD_INFO, FileIdentity)
    {
        return None;
    }
    // SAFETY: `buf` is 8-byte aligned, zero-initialized, larger than
    // `CF_PLACEHOLDER_STANDARD_INFO`, and `CfGetPlaceholderInfo` wrote every
    // fixed field up through `FileIdentityLength`.
    let info = unsafe { buf.as_ptr().cast::<CF_PLACEHOLDER_STANDARD_INFO>().read() };
    Some(info)
}

#[cfg(windows)]
fn handle_size_and_mtime_ns(handle: windows::Win32::Foundation::HANDLE) -> Option<(u64, i128)> {
    use std::ffi::c_void;
    use std::mem::size_of;
    use windows::Win32::Storage::FileSystem::{
        FileBasicInfo, FileStandardInfo, GetFileInformationByHandleEx, FILE_BASIC_INFO,
        FILE_STANDARD_INFO,
    };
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

#[cfg(windows)]
fn fetch_from_cloud_win(root: &Path, path: &Path, timeout: Duration) -> CloudFetchOutcome {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{ERROR_IO_PENDING, HANDLE, WAIT_OBJECT_0};
    use windows::Win32::Storage::CloudFilters::{CfHydratePlaceholder, CF_HYDRATE_FLAG_NONE};
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAG_OPEN_NO_RECALL, FILE_FLAG_OPEN_REPARSE_POINT, FILE_FLAG_OVERLAPPED,
        FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
    use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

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
    let mut overlapped = OVERLAPPED {
        hEvent: event.0,
        ..OVERLAPPED::default()
    };

    // SAFETY: `handle`, `event`, and `overlapped` stay alive until the I/O finishes or cancels.
    let call = unsafe {
        CfHydratePlaceholder(handle.0, 0, -1, CF_HYDRATE_FLAG_NONE, Some(&mut overlapped))
    };
    let hydrated_ok = match call {
        Ok(()) => true,
        Err(err) if err.code() == ERROR_IO_PENDING.to_hresult() => {
            let timeout_ms = timeout.as_millis().min(u128::from(u32::MAX - 1)) as u32;
            // SAFETY: `event` is a valid event handle.
            let wait = unsafe { WaitForSingleObject(event.0, timeout_ms) };
            let mut transferred = 0u32;
            if wait == WAIT_OBJECT_0 {
                // SAFETY: overlapped operation has completed; check its final status.
                unsafe { GetOverlappedResult(handle.0, &overlapped, &mut transferred, true) }
                    .is_ok()
            } else {
                // Timeout: cancel and wait for kernel completion before dropping `overlapped`.
                // Inspect `GetOverlappedResult` so hydration that completed right at the
                // deadline is still reported as `Downloaded` and tracked for later release.
                // SAFETY: `handle` and `overlapped` remain alive until `GetOverlappedResult` returns.
                unsafe {
                    let _ = CancelIoEx(handle.0, Some(&overlapped));
                    GetOverlappedResult(handle.0, &overlapped, &mut transferred, true).is_ok()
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
            CloudFetchOutcome::Downloaded
        }
        _ => CloudFetchOutcome::Failed,
    }
}

#[cfg(windows)]
fn release_cloud_download_win(
    root: &Path,
    path: &Path,
    expected_size: u64,
    expected_mtime_ns: i128,
) -> bool {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{
        ERROR_ACCESS_DENIED, ERROR_CLOUD_FILE_ACCESS_DENIED,
        ERROR_CLOUD_FILE_CONNECTED_PROVIDER_ONLY, ERROR_CLOUD_FILE_DEHYDRATION_DISALLOWED,
        ERROR_CLOUD_FILE_NOT_SUPPORTED, ERROR_CLOUD_FILE_PROVIDER_NOT_RUNNING, HANDLE,
    };
    use windows::Win32::Storage::CloudFilters::{
        CfDehydratePlaceholder, CfOpenFileWithOplock, CfSetPinState, CF_DEHYDRATE_FLAG_BACKGROUND,
        CF_IN_SYNC_STATE_IN_SYNC, CF_OPEN_FILE_FLAG_EXCLUSIVE, CF_PIN_STATE_UNPINNED,
        CF_PIN_STATE_UNSPECIFIED, CF_SET_PIN_FLAG_NONE,
    };
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAG_OPEN_NO_RECALL, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES,
        FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_WRITE_ATTRIBUTES, OPEN_EXISTING,
    };

    let wide = wide_null(path);

    // Pre-check on a non-exclusive attribute handle so we never request an oplock
    // on a file that isn't a hydrated, unmodified, unpinned cloud placeholder.
    {
        // SAFETY: attribute-only open never hydrates.
        let Ok(raw) = (unsafe {
            CreateFileW(
                PCWSTR(wide.as_ptr()),
                FILE_READ_ATTRIBUTES.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_OPEN_NO_RECALL,
                HANDLE::default(),
            )
        }) else {
            return false;
        };
        let guard = OwnedHandle(raw);
        if !handle_matches_expected_path(guard.0, root, path) {
            return false;
        }
        let Ok(tag_info) = handle_attribute_tag(guard.0) else {
            return false;
        };
        if is_hidden_or_system_attrs(tag_info.FileAttributes)
            || tag_info.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT == 0
            || !is_cloud_reparse_tag(tag_info.ReparseTag)
        {
            return false;
        }
        if is_dehydrated_placeholder(tag_info.FileAttributes, tag_info.ReparseTag) {
            return true;
        }
        let Some((size, mtime_ns)) = handle_size_and_mtime_ns(guard.0) else {
            return false;
        };
        if size != expected_size || mtime_ns != expected_mtime_ns {
            return false;
        }
        let Some(pinfo) = query_placeholder_standard_info(guard.0) else {
            return false;
        };
        if !is_pin_safe_to_release(tag_info.FileAttributes, pinfo.PinState)
            || pinfo.InSyncState != CF_IN_SYNC_STATE_IN_SYNC
            || pinfo.ModifiedDataSize != 0
            || pinfo.OnDiskDataSize <= 0
        {
            return false;
        }
    }

    // Acquire an exclusive Cloud Filter oplock handle so an open reader/writer
    // prevents dehydration instead of racing with the owner.
    // SAFETY: `wide` is NUL-terminated.
    let Ok(prot_raw) =
        (unsafe { CfOpenFileWithOplock(PCWSTR(wide.as_ptr()), CF_OPEN_FILE_FLAG_EXCLUSIVE) })
    else {
        return false;
    };
    let protected = ProtectedHandle(prot_raw);
    let Some(protected_ref) = ProtectedHandleRef::acquire(&protected) else {
        return false;
    };
    let win32_handle = protected_ref.win32_handle();
    if win32_handle.is_invalid() {
        return false;
    }

    // Re-verify invariants under the exclusive oplock.
    if !handle_matches_expected_path(win32_handle, root, path) {
        return false;
    }
    let Ok(oplock_tag) = handle_attribute_tag(win32_handle) else {
        return false;
    };
    if is_hidden_or_system_attrs(oplock_tag.FileAttributes)
        || oplock_tag.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT == 0
        || !is_cloud_reparse_tag(oplock_tag.ReparseTag)
    {
        return false;
    }
    if is_dehydrated_placeholder(oplock_tag.FileAttributes, oplock_tag.ReparseTag) {
        return true;
    }
    let Some((size, mtime_ns)) = handle_size_and_mtime_ns(win32_handle) else {
        return false;
    };
    if size != expected_size || mtime_ns != expected_mtime_ns {
        return false;
    }
    let Some(pinfo) = query_placeholder_standard_info(win32_handle) else {
        return false;
    };
    if !is_pin_safe_to_release(oplock_tag.FileAttributes, pinfo.PinState)
        || pinfo.InSyncState != CF_IN_SYNC_STATE_IN_SYNC
        || pinfo.ModifiedDataSize != 0
    {
        return false;
    }

    // Try direct background dehydration first (zero change to OneDrive pin state).
    // SAFETY: `win32_handle` is referenced via `ProtectedHandleRef` under the exclusive oplock.
    let dehydrate =
        unsafe { CfDehydratePlaceholder(win32_handle, 0, -1, CF_DEHYDRATE_FLAG_BACKGROUND, None) };
    match dehydrate {
        Ok(()) => true,
        Err(err)
            if err.code() == ERROR_CLOUD_FILE_DEHYDRATION_DISALLOWED.to_hresult()
                || err.code() == ERROR_CLOUD_FILE_NOT_SUPPORTED.to_hresult()
                || err.code() == ERROR_CLOUD_FILE_CONNECTED_PROVIDER_ONLY.to_hresult()
                || err.code() == ERROR_CLOUD_FILE_PROVIDER_NOT_RUNNING.to_hresult()
                || err.code() == ERROR_CLOUD_FILE_ACCESS_DENIED.to_hresult()
                || err.code() == ERROR_ACCESS_DENIED.to_hresult() =>
        {
            // Sync root policy disallows direct dehydration (e.g. OneDrive without
            // AUTO_DEHYDRATION_ALLOWED). Only when the owner has made NO pin choice
            // (`UNSPECIFIED`), ask the sync engine to free up space via `UNPINNED`.
            if pinfo.PinState != CF_PIN_STATE_UNSPECIFIED {
                return false;
            }
            drop(protected_ref);
            drop(protected);
            // SAFETY: attribute-only write handle, never hydrates.
            let Ok(raw) = (unsafe {
                CreateFileW(
                    PCWSTR(wide.as_ptr()),
                    (FILE_READ_ATTRIBUTES | FILE_WRITE_ATTRIBUTES).0,
                    FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                    None,
                    OPEN_EXISTING,
                    FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_OPEN_NO_RECALL,
                    HANDLE::default(),
                )
            }) else {
                return false;
            };
            let guard = OwnedHandle(raw);
            if !handle_matches_expected_path(guard.0, root, path) {
                return false;
            }
            let Ok(re_tag) = handle_attribute_tag(guard.0) else {
                return false;
            };
            if is_hidden_or_system_attrs(re_tag.FileAttributes)
                || re_tag.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT == 0
                || !is_cloud_reparse_tag(re_tag.ReparseTag)
            {
                return false;
            }
            if is_dehydrated_placeholder(re_tag.FileAttributes, re_tag.ReparseTag) {
                return true;
            }
            let Some((re_size, re_mtime)) = handle_size_and_mtime_ns(guard.0) else {
                return false;
            };
            if re_size != expected_size || re_mtime != expected_mtime_ns {
                return false;
            }
            let Some(re_info) = query_placeholder_standard_info(guard.0) else {
                return false;
            };
            if re_tag.FileAttributes & FILE_ATTRIBUTE_PINNED != 0
                || re_info.PinState != CF_PIN_STATE_UNSPECIFIED
                || re_info.InSyncState != CF_IN_SYNC_STATE_IN_SYNC
                || re_info.ModifiedDataSize != 0
            {
                return false;
            }
            // SAFETY: valid handle with `FILE_WRITE_ATTRIBUTES` access.
            unsafe { CfSetPinState(guard.0, CF_PIN_STATE_UNPINNED, CF_SET_PIN_FLAG_NONE, None) }
                .is_ok()
        }
        Err(_) => false,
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
        fetch_data_calls: Vec<String>,
        fetch_placeholder_calls: Vec<String>,
        cancel_calls: Vec<String>,
        file_time_ticks: i64,
    }

    struct TestSyncRoot {
        root_path: PathBuf,
        conn_key: Option<CF_CONNECTION_KEY>,
        state_ptr: *mut Arc<Mutex<MockCloudState>>,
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

        let (payload, should_hang) = {
            let mut guard = state.lock().unwrap();
            guard.fetch_data_calls.push(id.clone());
            let hang = guard.hang_id.as_deref() == Some(id.as_str());
            let bytes = guard.files.get(&id).cloned().unwrap_or_default();
            (bytes, hang)
        };

        if should_hang {
            for _ in 0..60 {
                if state.lock().unwrap().cancel_calls.iter().any(|c| c == &id) {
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
        fs::create_dir_all(root_path).unwrap();
        let wide_root = wide_null(root_path);
        let provider_name: Vec<u16> = "SolstoneTestCloud\0".encode_utf16().collect();
        let provider_ver: Vec<u16> = "1.0\0".encode_utf16().collect();
        let sync_id = b"solstone-test-sync-root";
        let reg = CF_SYNC_REGISTRATION {
            StructSize: std::mem::size_of::<CF_SYNC_REGISTRATION>() as u32,
            ProviderName: PCWSTR(provider_name.as_ptr()),
            ProviderVersion: PCWSTR(provider_ver.as_ptr()),
            SyncRootIdentity: sync_id.as_ptr().cast::<c_void>(),
            SyncRootIdentityLength: sync_id.len() as u32,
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

        let state_box = Box::new(state);
        let state_ptr = Box::into_raw(state_box);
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
        TestSyncRoot {
            root_path: root_path.to_path_buf(),
            conn_key: Some(conn_key),
            state_ptr,
        }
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
        let guard = OwnedHandle(raw);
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
        let guard = OwnedHandle(raw);
        query_placeholder_standard_info(guard.0).unwrap().PinState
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
            - 120;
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
            fetch_data_calls: Vec::new(),
            fetch_placeholder_calls: Vec::new(),
            cancel_calls: Vec::new(),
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

        // 1. Sync root detection.
        assert!(wf.is_cloud_folder(&root));
        assert!(!wf.is_cloud_folder(&outside_dir));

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

        // 3. Hydrated cloud placeholder is NOT treated as symlink or placeholder, and open_file SUCCEEDS!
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

        // 6. Hydrate doc.pdf, verify bytes, verify release rejects wrong size/mtime and pinned files,
        //    then dehydrates doc.pdf cleanly when unchanged!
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
        // Wrong size rejected:
        assert!(!wf.release_cloud_download(&root, &root.join("doc.pdf"), 999, doc_mtime_ns));
        // Wrong mtime rejected:
        assert!(!wf.release_cloud_download(
            &root,
            &root.join("doc.pdf"),
            files["doc.pdf"].len() as u64,
            doc_mtime_ns + 1_000_000
        ));
        // Pinned file MUST NOT be released:
        let pinned_meta = fs::symlink_metadata(root.join("pinned.pdf")).unwrap();
        let pinned_mtime_ns = pinned_meta
            .modified()
            .unwrap()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos() as i128;
        assert!(!wf.release_cloud_download(
            &root,
            &root.join("pinned.pdf"),
            files["pinned.pdf"].len() as u64,
            pinned_mtime_ns
        ));
        assert!(!wf.is_cloud_placeholder(
            &root.join("pinned.pdf"),
            &fs::symlink_metadata(root.join("pinned.pdf")).unwrap()
        ));
        assert_eq!(get_pin(&root.join("pinned.pdf")), CF_PIN_STATE_PINNED);

        // Excluded pin state MUST NOT be released:
        set_pin(&root.join("doc.pdf"), CF_PIN_STATE_EXCLUDED);
        assert!(!wf.release_cloud_download(
            &root,
            &root.join("doc.pdf"),
            files["doc.pdf"].len() as u64,
            doc_mtime_ns
        ));
        set_pin(&root.join("doc.pdf"), CF_PIN_STATE_UNSPECIFIED);

        // Inherited pin from a pinned parent folder MUST NOT be released:
        {
            let pinned_dir = root.join("pinned_parent");
            create_dir_placeholder(&sync_dir, "pinned_parent", "dir:pinned_parent", ticks);
            set_pin(&pinned_dir, CF_PIN_STATE_PINNED);
            let inherited_bytes = b"%PDF-1.7\ninherited pin\n".to_vec();
            state.lock().unwrap().files.insert(
                "pinned_parent/inherited.pdf".into(),
                inherited_bytes.clone(),
            );
            create_file_placeholder(
                &pinned_dir,
                "inherited.pdf",
                "pinned_parent/inherited.pdf",
                inherited_bytes.len() as i64,
                ticks,
            );
            let inherited_path = pinned_dir.join("inherited.pdf");
            assert_eq!(
                wf.fetch_from_cloud(&root, &inherited_path, Duration::from_secs(5)),
                CloudFetchOutcome::Downloaded
            );
            set_pin(&inherited_path, CF_PIN_STATE_INHERIT);
            let inherited_mtime_ns = fs::symlink_metadata(&inherited_path)
                .unwrap()
                .modified()
                .unwrap()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos() as i128;
            assert!(!wf.release_cloud_download(
                &root,
                &inherited_path,
                inherited_bytes.len() as u64,
                inherited_mtime_ns
            ));
            assert!(!wf.is_cloud_placeholder(
                &inherited_path,
                &fs::symlink_metadata(&inherited_path).unwrap()
            ));
            let _ = fs::remove_file(&inherited_path);
            let _ = fs::remove_dir(&pinned_dir);
        }

        // Open reader handle (owner viewing the file) prevents exclusive oplock release:
        {
            let _owner_reader = fs::File::open(root.join("doc.pdf")).unwrap();
            assert!(!wf.release_cloud_download(
                &root,
                &root.join("doc.pdf"),
                files["doc.pdf"].len() as u64,
                doc_mtime_ns
            ));
            assert!(!wf.is_cloud_placeholder(
                &root.join("doc.pdf"),
                &fs::symlink_metadata(root.join("doc.pdf")).unwrap()
            ));
        }

        // Unchanged doc.pdf releases cleanly back to online-only placeholder:
        assert!(wf.release_cloud_download(
            &root,
            &root.join("doc.pdf"),
            files["doc.pdf"].len() as u64,
            doc_mtime_ns
        ));
        assert!(wf.is_cloud_placeholder(
            &root.join("doc.pdf"),
            &fs::symlink_metadata(root.join("doc.pdf")).unwrap()
        ));

        // 7. Full folders_source::Engine test against the REAL sync root:
        //    - unpopulated placeholder dir `sub` populates `sub/inner.pdf` via FETCH_PLACEHOLDERS
        //    - `data.bin` delivers metadata-only with ZERO FETCH_DATA
        //    - dehydrating delivered `local.pdf` emits ZERO Removed events!
        state.lock().unwrap().fetch_data_calls.clear();
        state.lock().unwrap().fetch_placeholder_calls.clear();
        create_dir_placeholder(&sync_dir, "sub", "dir:sub", ticks);
        assert!(wf.is_cloud_folder(&root.join("sub")));
        let engine_state = temp.path().join("engine-state");
        let mut engine = folders_source::Engine::open(engine_state, Arc::new(WindowsFolders));
        let id = engine.begin_setup(&root, None).unwrap();
        let preview = engine
            .preview_folder(&id, folders_source::Span::All)
            .unwrap();
        // Unpopulated `sub/` was listed via FETCH_PLACEHOLDERS!
        assert!(state
            .lock()
            .unwrap()
            .fetch_placeholder_calls
            .iter()
            .any(|s| s == "dir:sub"));
        // ZERO FETCH_DATA calls during preview!
        assert!(state.lock().unwrap().fetch_data_calls.is_empty());
        // doc.pdf, slow.pdf, sub/inner.pdf are online-only content items (3); local.pdf & pinned.pdf are local (2); data.bin is details-only (1).
        assert_eq!(preview.cloud_items, 3);
        assert_eq!(preview.content_items, 2);
        assert_eq!(preview.metadata_only_items, 1);

        engine
            .confirm_folder(&id, folders_source::Span::All)
            .unwrap();
        // Deliver local.pdf, pinned.pdf, and online-only data.bin!
        let mut delivered_paths = Vec::new();
        while let Some(del) = engine.next_delivery(false) {
            let (_meta, _parts) = folders_source::stage_delivery(&del, &WindowsFolders).unwrap();
            for ev in &del.events {
                delivered_paths.push(ev.rel_path.clone());
            }
            engine.record_outcome(&del, folders_source::DeliveryOutcome::Delivered);
        }
        assert!(delivered_paths.contains(&"local.pdf".to_owned()));
        assert!(delivered_paths.contains(&"pinned.pdf".to_owned()));
        assert!(delivered_paths.contains(&"data.bin".to_owned()));
        // data.bin delivered WITHOUT any FETCH_DATA!
        assert!(state.lock().unwrap().fetch_data_calls.is_empty());

        // Now dehydrate `local.pdf` (simulating OneDrive "Free up space") and scan:
        let local_mtime_ns = fs::symlink_metadata(root.join("local.pdf"))
            .unwrap()
            .modified()
            .unwrap()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos() as i128;
        assert!(wf.release_cloud_download(
            &root,
            &root.join("local.pdf"),
            files["local.pdf"].len() as u64,
            local_mtime_ns
        ));
        assert!(wf.is_cloud_placeholder(
            &root.join("local.pdf"),
            &fs::symlink_metadata(root.join("local.pdf")).unwrap()
        ));
        engine.scan_all();
        assert!(
            engine.folders()[0].pending.is_empty(),
            "dehydrating delivered local.pdf must NEVER emit Removed: {:?}",
            engine.folders()[0].pending
        );
    }

    #[test]
    fn real_cloud_files_pin_unpinned_fallback_when_direct_dehydration_disallowed() {
        let temp = tempfile::tempdir().unwrap();
        let sync_dir = temp.path().join("PolicySync");
        let now_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64
            - 120;
        let ticks = (now_secs + 11_644_473_600) * 10_000_000;

        let mut files = BTreeMap::new();
        files.insert("note.md".into(), b"# hello from cloud\n".to_vec());
        let state = Arc::new(Mutex::new(MockCloudState {
            files: files.clone(),
            hang_id: None,
            fetch_data_calls: Vec::new(),
            fetch_placeholder_calls: Vec::new(),
            cancel_calls: Vec::new(),
            file_time_ticks: ticks,
        }));

        // Register WITHOUT AUTO_DEHYDRATION_ALLOWED and disconnect the provider
        // before release so this caller is no longer the connected sync provider:
        // CfDehydratePlaceholder refuses direct dehydration and release falls back
        // to CfSetPinState(CF_PIN_STATE_UNPINNED).
        let mut guard = setup_sync_root(&sync_dir, state, false, 0x1112_1314_1516_1718);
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
        guard.disconnect();
        let mtime_ns = fs::symlink_metadata(&note_path)
            .unwrap()
            .modified()
            .unwrap()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos() as i128;
        assert_eq!(get_pin(&note_path), CF_PIN_STATE_UNSPECIFIED);
        assert!(wf.release_cloud_download(
            &root,
            &note_path,
            files["note.md"].len() as u64,
            mtime_ns
        ));
        assert_eq!(get_pin(&note_path), CF_PIN_STATE_UNPINNED);
    }
}
