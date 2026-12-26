// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Stable file ids for the entries of one directory, read without opening any of
//! them: a single enumeration of the directory, so a scan never touches a note's
//! data or asks the cloud for a placeholder's.

use std::collections::HashMap;
use std::path::Path;

/// Every entry's stable id in `dir`, by name. Empty on a file system whose ids
/// aren't stable (FAT, exFAT), or when the directory can't be listed.
#[cfg(windows)]
pub fn file_ids_in_dir(dir: &Path) -> HashMap<String, String> {
    imp::read(dir).unwrap_or_default()
}

#[cfg(not(windows))]
pub fn file_ids_in_dir(_dir: &Path) -> HashMap<String, String> {
    HashMap::new()
}

/// Stable file id for one path on NTFS/ReFS (`"{32-hex FILE_ID_128}:{i64 CreationTime}"`),
/// matching [`file_ids_in_dir`] identically without hydrating cloud placeholders.
/// Returns `None` on non-NTFS/ReFS volumes or when the path cannot be queried.
#[cfg(windows)]
pub fn file_id_for_path(path: &Path) -> Option<String> {
    imp::read_one(path).ok().flatten()
}

#[cfg(not(windows))]
pub fn file_id_for_path(_path: &Path) -> Option<String> {
    None
}

#[cfg(windows)]
pub(crate) mod imp {
    use std::collections::HashMap;
    use std::ffi::OsString;
    use std::fs;
    use std::io;
    use std::os::windows::ffi::OsStringExt;
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use std::path::Path;

    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{CloseHandle, ERROR_NO_MORE_FILES, HANDLE};
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FileBasicInfo, FileIdExtdDirectoryInfo, FileIdInfo,
        GetFileInformationByHandleEx, GetVolumeInformationByHandleW, FILE_BASIC_INFO,
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_NO_RECALL, FILE_FLAG_OPEN_REPARSE_POINT,
        FILE_ID_INFO, FILE_LIST_DIRECTORY, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE,
        FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };

    // Offsets in FILE_ID_EXTD_DIR_INFO.
    const NEXT_ENTRY: usize = 0;
    const CREATION_TIME: usize = 8;
    const NAME_LENGTH: usize = 60;
    const FILE_ID: usize = 72;
    const FILE_NAME: usize = 88;

    /// Whether the file system keeps ids across a rename. NTFS and ReFS do; a FAT
    /// family "id" is a position that moves when the file does.
    fn has_stable_ids(handle: HANDLE) -> bool {
        let mut name = [0u16; 32];
        // SAFETY: the name buffer is live and its length is passed by the slice;
        // the handle is open for this call and every other out pointer is absent.
        let ok = unsafe {
            GetVolumeInformationByHandleW(handle, None, None, None, None, Some(&mut name))
        };
        if ok.is_err() {
            return false;
        }
        let end = name.iter().position(|&c| c == 0).unwrap_or(name.len());
        let name = String::from_utf16_lossy(&name[..end]);
        name.eq_ignore_ascii_case("NTFS") || name.eq_ignore_ascii_case("ReFS")
    }

    pub(super) fn read(dir: &Path) -> io::Result<HashMap<String, String>> {
        let handle = fs::OpenOptions::new()
            .access_mode(FILE_LIST_DIRECTORY.0)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0)
            .open(dir)?;
        let raw = HANDLE(handle.as_raw_handle());
        let mut ids = HashMap::new();
        if !has_stable_ids(raw) {
            return Ok(ids);
        }
        // A u64 array keeps the buffer aligned for the 8-byte fields inside it.
        let mut buffer = vec![0u64; 8 * 1024];
        let size = (buffer.len() * 8) as u32;
        loop {
            // SAFETY: the pointer and size describe the live, writable buffer; the
            // handle stays open across the call.
            let listed = unsafe {
                GetFileInformationByHandleEx(
                    raw,
                    FileIdExtdDirectoryInfo,
                    buffer.as_mut_ptr().cast(),
                    size,
                )
            };
            if let Err(error) = listed {
                if error.code() == ERROR_NO_MORE_FILES.to_hresult() {
                    return Ok(ids);
                }
                return Err(error.into());
            }
            // SAFETY: the buffer holds `size` initialized bytes, valid and aligned
            // for the duration of this borrow.
            let bytes =
                unsafe { std::slice::from_raw_parts(buffer.as_ptr().cast::<u8>(), size as usize) };
            collect_entries(bytes, &mut ids);
        }
    }

    struct OwnedHandle(HANDLE);

    impl Drop for OwnedHandle {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                // SAFETY: handle is exclusively owned by this guard.
                unsafe {
                    let _ = CloseHandle(self.0);
                }
            }
        }
    }

    pub(super) fn read_one(path: &Path) -> io::Result<Option<String>> {
        use std::os::windows::ffi::OsStrExt;

        let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
        wide.push(0);
        // SAFETY: `wide` is NUL-terminated; attribute-only reparse open never hydrates placeholders.
        let raw = unsafe {
            CreateFileW(
                PCWSTR(wide.as_ptr()),
                FILE_READ_ATTRIBUTES.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_OPEN_NO_RECALL | FILE_FLAG_OPEN_REPARSE_POINT,
                HANDLE::default(),
            )
        }
        .map_err(|err| io::Error::from_raw_os_error(err.code().0))?;
        let guard = OwnedHandle(raw);
        read_handle(guard.0)
    }

    pub(crate) fn read_handle(handle: HANDLE) -> io::Result<Option<String>> {
        use std::ffi::c_void;
        use std::mem::size_of;
        if !has_stable_ids(handle) {
            return Ok(None);
        }
        let mut id_info = FILE_ID_INFO::default();
        let mut basic = FILE_BASIC_INFO::default();
        // SAFETY: valid handle and exact Win32 struct buffers.
        unsafe {
            GetFileInformationByHandleEx(
                handle,
                FileIdInfo,
                (&mut id_info as *mut FILE_ID_INFO).cast::<c_void>(),
                size_of::<FILE_ID_INFO>() as u32,
            )
            .map_err(|err| io::Error::from_raw_os_error(err.code().0))?;
            GetFileInformationByHandleEx(
                handle,
                FileBasicInfo,
                (&mut basic as *mut FILE_BASIC_INFO).cast::<c_void>(),
                size_of::<FILE_BASIC_INFO>() as u32,
            )
            .map_err(|err| io::Error::from_raw_os_error(err.code().0))?;
        }
        Ok(Some(compose(
            &id_info.FileId.Identifier,
            basic.CreationTime,
        )))
    }

    /// The file id, then the creation time where the file system has one: a
    /// rename keeps both, and a reused id with a new creation time is another file.
    fn compose(id: &[u8], created: i64) -> String {
        let hex: String = id.iter().map(|b| format!("{b:02x}")).collect();
        if created == 0 {
            hex
        } else {
            format!("{hex}:{created}")
        }
    }

    fn collect_entries(bytes: &[u8], ids: &mut HashMap<String, String>) {
        let mut at = 0usize;
        loop {
            let Some(entry) = bytes.get(at..) else { return };
            let read_u32 = |offset: usize| -> Option<u32> {
                Some(u32::from_le_bytes(
                    entry.get(offset..offset + 4)?.try_into().ok()?,
                ))
            };
            let (Some(next), Some(name_len)) = (read_u32(NEXT_ENTRY), read_u32(NAME_LENGTH)) else {
                return;
            };
            let Some(name_bytes) = entry.get(FILE_NAME..FILE_NAME + name_len as usize) else {
                return;
            };
            let units: Vec<u16> = name_bytes
                .chunks_exact(2)
                .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
                .collect();
            if let (Ok(name), Some(id)) = (
                OsString::from_wide(&units).into_string(),
                entry.get(FILE_ID..FILE_ID + 16),
            ) {
                let created = entry
                    .get(CREATION_TIME..CREATION_TIME + 8)
                    .and_then(|bytes| bytes.try_into().ok())
                    .map_or(0, i64::from_le_bytes);
                ids.insert(name, compose(id, created));
            }
            if next == 0 {
                return;
            }
            at += next as usize;
        }
    }

    #[cfg(test)]
    mod tests {
        use super::super::{file_id_for_path, file_ids_in_dir};
        use std::fs;

        #[test]
        fn file_id_for_path_matches_dir_listing_across_create_open_rename_and_recreate() {
            let dir = tempfile::tempdir().unwrap();
            let p = dir.path().join("photo.jpg");
            fs::write(&p, "hello").unwrap();
            let dir_id = file_ids_in_dir(dir.path())
                .remove("photo.jpg")
                .expect("dir listing id");
            assert_eq!(file_id_for_path(&p).as_deref(), Some(dir_id.as_str()));

            // Still succeeds while another handle holds the file open for reading.
            let _open_reader = fs::File::open(&p).unwrap();
            assert_eq!(file_id_for_path(&p).as_deref(), Some(dir_id.as_str()));
            drop(_open_reader);

            let renamed = dir.path().join("renamed.jpg");
            fs::rename(&p, &renamed).unwrap();
            assert_eq!(file_id_for_path(&renamed).as_deref(), Some(dir_id.as_str()));
            assert_eq!(file_id_for_path(&p), None);

            fs::remove_file(&renamed).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(20));
            fs::write(&renamed, "new").unwrap();
            let recreated = file_id_for_path(&renamed).expect("recreated id");
            assert_ne!(recreated, dir_id);
            assert_ne!(
                folders_source::file_id_to_inode(&recreated),
                folders_source::file_id_to_inode(&dir_id)
            );
        }

        #[test]
        fn a_rename_keeps_the_id_and_a_new_file_gets_its_own() {
            let dir = tempfile::tempdir().unwrap();
            fs::write(dir.path().join("a.md"), "x").unwrap();
            fs::write(dir.path().join("b.md"), "y").unwrap();
            let before = file_ids_in_dir(dir.path());
            let a = before.get("a.md").cloned().expect("a.md has an id");
            let b = before.get("b.md").cloned().expect("b.md has an id");
            assert_ne!(a, b);
            fs::rename(dir.path().join("a.md"), dir.path().join("renamed.md")).unwrap();
            let after = file_ids_in_dir(dir.path());
            assert_eq!(after.get("renamed.md"), Some(&a));
            assert_eq!(after.get("b.md"), Some(&b));
            assert!(!after.contains_key("a.md"));
        }

        #[test]
        fn an_in_place_save_keeps_the_id() {
            let dir = tempfile::tempdir().unwrap();
            fs::write(dir.path().join("a.md"), "before").unwrap();
            let first = file_ids_in_dir(dir.path())["a.md"].clone();
            std::thread::sleep(std::time::Duration::from_millis(20));
            fs::write(dir.path().join("a.md"), "after, and longer").unwrap();
            assert_eq!(file_ids_in_dir(dir.path())["a.md"], first);
        }

        #[test]
        fn a_new_file_at_an_old_name_is_a_different_file() {
            let dir = tempfile::tempdir().unwrap();
            fs::write(dir.path().join("a.md"), "x").unwrap();
            let first = file_ids_in_dir(dir.path())["a.md"].clone();
            assert!(first.contains(':'), "the creation time is part of the id");
            fs::remove_file(dir.path().join("a.md")).unwrap();
            fs::write(dir.path().join("a.md"), "x").unwrap();
            assert_ne!(file_ids_in_dir(dir.path())["a.md"], first);
        }

        #[test]
        fn an_absent_directory_lists_nothing() {
            let dir = tempfile::tempdir().unwrap();
            assert!(file_ids_in_dir(&dir.path().join("gone")).is_empty());
        }
    }
}
