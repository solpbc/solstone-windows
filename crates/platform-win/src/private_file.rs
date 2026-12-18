// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Private files on the user's local NTFS volume.

use std::ffi::OsString;
use std::fs::File;
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::path::{Component, Components, Path, PathBuf};
use std::sync::OnceLock;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{LocalFree, GENERIC_READ, GENERIC_WRITE, HANDLE, HLOCAL};
use windows::Win32::Globalization::{CompareStringOrdinal, CSTR_EQUAL};
use windows::Win32::Security::Authorization::{
    ConvertSecurityDescriptorToStringSecurityDescriptorW,
    ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo, SDDL_REVISION_1,
    SE_FILE_OBJECT,
};
use windows::Win32::Security::{
    DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR,
    SECURITY_ATTRIBUTES,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, GetDriveTypeW, GetFileInformationByHandle, GetFinalPathNameByHandleW,
    GetVolumeInformationByHandleW, BY_HANDLE_FILE_INFORMATION, CREATE_NEW,
    FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_NAME_NORMALIZED, FILE_SHARE_DELETE, FILE_SHARE_READ, OPEN_EXISTING,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{FOLDERID_LocalAppData, SHGetKnownFolderPath, KF_FLAG_DONT_VERIFY};

/// Resolve the non-roaming known folder without the development fallback.
#[allow(unsafe_code)]
pub fn local_root() -> io::Result<PathBuf> {
    // SAFETY: shell owns the source string until we copy and release it.
    let path = unsafe {
        let raw = SHGetKnownFolderPath(
            &FOLDERID_LocalAppData,
            KF_FLAG_DONT_VERIFY,
            HANDLE::default(),
        )?;
        let path = PathBuf::from(OsString::from_wide(raw.as_wide()));
        CoTaskMemFree(Some(raw.0.cast()));
        path
    };
    if !matches!(path.components().next(), Some(std::path::Component::Prefix(p)) if matches!(p.kind(), std::path::Prefix::Disk(_)))
        || !path.is_absolute()
    {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let drive = path
        .as_os_str()
        .encode_wide()
        .take(3)
        .chain([0])
        .collect::<Vec<_>>();
    // SAFETY: a terminated drive root. Only DRIVE_FIXED is supported.
    if unsafe { GetDriveTypeW(PCWSTR(drive.as_ptr())) } != 3 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(path)
}

fn expected_acl() -> io::Result<&'static str> {
    static EXPECTED: OnceLock<String> = OnceLock::new();
    if let Some(acl) = EXPECTED.get() {
        return Ok(acl.as_str());
    }
    let sid = crate::browser_pipe::current_user_sid()?;
    let acl = format!("O:{sid}D:P(A;;FA;;;{sid})");
    Ok(EXPECTED.get_or_init(|| acl).as_str())
}

#[allow(unsafe_code)]
fn check_acl(handle: HANDLE, expected: &str) -> io::Result<()> {
    let fields = OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION;
    let mut sd = PSECURITY_DESCRIPTOR::default();
    let mut text = PWSTR::null();
    // SAFETY: both APIs return local allocations. Copy before release, including
    // the error path if conversion fails. Compare the entire protected DACL.
    let actual = unsafe {
        GetSecurityInfo(
            handle,
            SE_FILE_OBJECT,
            fields,
            None,
            None,
            None,
            None,
            Some(&mut sd),
        )
        .ok()?;
        let result = ConvertSecurityDescriptorToStringSecurityDescriptorW(
            sd,
            SDDL_REVISION_1,
            fields,
            &mut text,
            None,
        );
        let _ = LocalFree(HLOCAL(sd.0));
        result?;
        let actual = text.to_string();
        let _ = LocalFree(HLOCAL(text.0.cast()));
        actual.map_err(io::Error::other)?
    };
    if actual != expected {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(())
}

#[allow(unsafe_code)]
fn wide_equal_ignore_case(a: &[u16], b: &[u16]) -> bool {
    if a.len() != b.len() || i32::try_from(a.len()).is_err() {
        return false;
    }
    // SAFETY: both slices have identical length fitting in i32 (guarding the
    // windows crate's internal length conversion) and stay live for the call.
    unsafe { CompareStringOrdinal(a, b, true) == CSTR_EQUAL }
}

/// Ordinal case-insensitive comparison for Windows paths.
pub fn paths_equal_ignore_case(a: &Path, b: &Path) -> bool {
    let a: Vec<u16> = a.as_os_str().encode_wide().collect();
    let b: Vec<u16> = b.as_os_str().encode_wide().collect();
    wide_equal_ignore_case(&a, &b)
}

fn strip_prefix_ignore_case<'a>(path: &'a Path, base: &Path) -> Option<Components<'a>> {
    let mut path_comps = path.components();
    for base_comp in base.components() {
        let path_comp = path_comps.next()?;
        match (base_comp, path_comp) {
            (Component::Prefix(a), Component::Prefix(b)) if a.kind() == b.kind() => {}
            (Component::RootDir, Component::RootDir) => {}
            (Component::Normal(a), Component::Normal(b))
                if paths_equal_ignore_case(Path::new(a), Path::new(b)) => {}
            _ => return None,
        }
    }
    Some(path_comps)
}

#[allow(unsafe_code)]
mod dir_watch {
    use std::io;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT};
    use windows::Win32::Storage::FileSystem::{
        FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification,
        FILE_NOTIFY_CHANGE, FILE_NOTIFY_CHANGE_ATTRIBUTES, FILE_NOTIFY_CHANGE_DIR_NAME,
        FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SECURITY,
        FILE_NOTIFY_CHANGE_SIZE,
    };
    use windows::Win32::System::Threading::WaitForSingleObject;

    const FILTER: FILE_NOTIFY_CHANGE = FILE_NOTIFY_CHANGE(
        FILE_NOTIFY_CHANGE_FILE_NAME.0
            | FILE_NOTIFY_CHANGE_DIR_NAME.0
            | FILE_NOTIFY_CHANGE_SIZE.0
            | FILE_NOTIFY_CHANGE_LAST_WRITE.0
            | FILE_NOTIFY_CHANGE_ATTRIBUTES.0
            | FILE_NOTIFY_CHANGE_SECURITY.0,
    );

    /// Non-recursive, non-blocking directory change notification handle.
    pub struct DirWatch {
        handle: HANDLE,
    }

    // SAFETY: Win32 directory change notification handles are process-global
    // kernel handles with no thread affinity; callers serialize access.
    unsafe impl Send for DirWatch {}

    impl DirWatch {
        pub fn new(dir: &Path) -> io::Result<Self> {
            let mut wide: Vec<u16> = dir.as_os_str().encode_wide().collect();
            if wide.contains(&0) {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            wide.push(0);
            // SAFETY: `wide` is a live NUL-terminated UTF-16 path.
            let handle =
                unsafe { FindFirstChangeNotificationW(PCWSTR(wide.as_ptr()), false, FILTER) }
                    .map_err(|e| io::Error::from_raw_os_error(e.code().0 & 0xffff))?;
            Ok(Self { handle })
        }

        /// Poll with a zero timeout, re-arming before returning `Ok(true)`.
        pub fn poll_changed(&mut self) -> io::Result<bool> {
            // SAFETY: `self.handle` is a live notification handle owned by `self`
            // and exclusively borrowed via `&mut self`.
            match unsafe { WaitForSingleObject(self.handle, 0) } {
                WAIT_TIMEOUT => Ok(false),
                WAIT_OBJECT_0 => {
                    // SAFETY: re-arms the same live handle before callers inspect disk.
                    unsafe { FindNextChangeNotification(self.handle) }
                        .map_err(|e| io::Error::from_raw_os_error(e.code().0 & 0xffff))?;
                    Ok(true)
                }
                _ => Err(io::Error::last_os_error()),
            }
        }
    }

    impl Drop for DirWatch {
        fn drop(&mut self) {
            // SAFETY: closes the live handle exactly once on drop.
            let _ = unsafe { FindCloseChangeNotification(self.handle) };
        }
    }
}

pub use dir_watch::DirWatch;

/// Volume and file index, stable across a same-volume rename on NTFS.
#[derive(PartialEq, Eq)]
pub struct Identity(u32, u32, u32);

/// Open the exact path without following the leaf. On creation apply the
/// restricted descriptor before exposing the file name, even for empty files.
#[allow(unsafe_code)]
pub fn open(path: &Path, create: bool) -> io::Result<(File, Identity)> {
    let expected = expected_acl()?;
    let sddl: Option<Vec<_>> = create.then(|| expected.encode_utf16().chain([0]).collect());
    let name: Vec<_> = path.as_os_str().encode_wide().collect();
    let root = local_root()?;
    let mut relative =
        strip_prefix_ignore_case(path, &root).ok_or(io::ErrorKind::PermissionDenied)?;
    if name.contains(&0)
        || !relative.all(|p| {
            matches!(p, Component::Normal(part) if !part.encode_wide().any(|c| c == u16::from(b':')))
        })
    {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let mut terminated = name.clone();
    terminated.push(0);
    // SAFETY: pointers reference live, terminated strings. CreateFileW copies
    // the descriptor when creating. File takes sole ownership of the handle.
    let file = unsafe {
        let mut sd = PSECURITY_DESCRIPTOR::default();
        let attributes = if let Some(sddl) = &sddl {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                PCWSTR(sddl.as_ptr()),
                SDDL_REVISION_1,
                &mut sd,
                None,
            )?;
            Some(SECURITY_ATTRIBUTES {
                nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: sd.0,
                bInheritHandle: false.into(),
            })
        } else {
            None
        };
        let access = if create {
            GENERIC_READ.0 | GENERIC_WRITE.0
        } else {
            GENERIC_READ.0
        };
        let opened = CreateFileW(
            PCWSTR(terminated.as_ptr()),
            access,
            FILE_SHARE_READ | FILE_SHARE_DELETE,
            attributes.as_ref().map(|a| a as *const SECURITY_ATTRIBUTES),
            if create { CREATE_NEW } else { OPEN_EXISTING },
            FILE_FLAG_OPEN_REPARSE_POINT,
            HANDLE::default(),
        );
        if attributes.is_some() {
            let _ = LocalFree(HLOCAL(sd.0));
        }
        File::from_raw_handle(
            opened
                .map_err(|e| io::Error::from_raw_os_error(e.code().0 & 0xffff))?
                .0,
        )
    };
    let handle = HANDLE(file.as_raw_handle());
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    let mut format = [0u16; 32];
    let expected_name: Vec<u16> = r"\\?\".encode_utf16().chain(name).collect();
    let mut final_name = vec![0u16; expected_name.len() + 1];
    // SAFETY: handle borrows the live file and output buffers have the
    // lengths advertised by their slices.
    let count = unsafe {
        GetFileInformationByHandle(handle, &mut info)?;
        GetVolumeInformationByHandleW(handle, None, None, None, None, Some(&mut format))?;
        GetFinalPathNameByHandleW(handle, &mut final_name, FILE_NAME_NORMALIZED)
    };
    if count as usize != expected_name.len()
        || !wide_equal_ignore_case(&final_name[..expected_name.len()], &expected_name)
        || !format.starts_with(&"NTFS\0".encode_utf16().collect::<Vec<_>>())
        || info.nNumberOfLinks != 1
        || info.dwFileAttributes & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT).0 != 0
        || (info.nFileIndexHigh == 0 && info.nFileIndexLow == 0)
    {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    check_acl(handle, expected)?;
    Ok((
        file,
        Identity(
            info.dwVolumeSerialNumber,
            info.nFileIndexHigh,
            info.nFileIndexLow,
        ),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    #[test]
    fn open_accepts_ntfs_case_variant_and_rejects_missing_or_distinct_paths() {
        let base = local_root().unwrap();
        let dir = tempfile::Builder::new()
            .prefix("solstone-case-test-")
            .tempdir_in(&base)
            .unwrap();
        let leaf = dir.path().file_name().unwrap().to_str().unwrap().to_owned();
        let upper_dir = base.join(leaf.to_ascii_uppercase());
        assert!(paths_equal_ignore_case(dir.path(), &upper_dir));
        assert!(!paths_equal_ignore_case(
            dir.path(),
            &base.join(format!("{leaf}-other"))
        ));

        let upper_file = upper_dir.join("pairing.json");
        let (mut created, created_id) = open(&upper_file, true).unwrap();
        created.write_all(b"case-ok").unwrap();
        drop(created);

        let (mut reopened, reopened_id) = open(&dir.path().join("PAIRING.JSON"), false).unwrap();
        assert!(created_id == reopened_id);
        let mut buf = Vec::new();
        reopened.read_to_end(&mut buf).unwrap();
        assert_eq!(buf, b"case-ok");

        let base_parent = base.parent().unwrap();
        let base_name = base.file_name().unwrap().to_str().unwrap();
        let flipped_name: String = base_name
            .chars()
            .map(|c| {
                if c.is_ascii_lowercase() {
                    c.to_ascii_uppercase()
                } else {
                    c.to_ascii_lowercase()
                }
            })
            .collect();
        assert_ne!(flipped_name, base_name);
        let flipped_base = base_parent.join(&flipped_name);
        let (mut via_flipped, flipped_id) =
            open(&flipped_base.join(&leaf).join("pairing.json"), false).unwrap();
        assert!(created_id == flipped_id);
        buf.clear();
        via_flipped.read_to_end(&mut buf).unwrap();
        assert_eq!(buf, b"case-ok");
        assert_eq!(
            open(&flipped_base.join(&leaf).join("missing.json"), false)
                .err()
                .map(|e| e.kind()),
            Some(io::ErrorKind::NotFound)
        );
        assert_eq!(
            open(
                &base_parent
                    .join(format!("{base_name}x"))
                    .join(&leaf)
                    .join("pairing.json"),
                false
            )
            .err()
            .map(|e| e.kind()),
            Some(io::ErrorKind::PermissionDenied)
        );
        if base_name.is_ascii() && base_name.len() > 1 {
            assert_eq!(
                open(
                    &base_parent
                        .join(&base_name[..base_name.len() - 1])
                        .join(&leaf)
                        .join("pairing.json"),
                    false
                )
                .err()
                .map(|e| e.kind()),
                Some(io::ErrorKind::PermissionDenied)
            );
        }

        assert!(open(
            &base.join(format!("{leaf}-other")).join("pairing.json"),
            false
        )
        .is_err());
        assert!(open(Path::new(r"C:\Windows\System32\drivers\etc\hosts"), false).is_err());
    }
}
