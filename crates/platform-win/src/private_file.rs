// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Private files on the user's local NTFS volume.

use std::ffi::OsString;
use std::fs::File;
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{LocalFree, GENERIC_READ, GENERIC_WRITE, HANDLE, HLOCAL};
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
    let relative = path
        .strip_prefix(local_root()?)
        .map_err(|_| io::ErrorKind::PermissionDenied)?;
    if name.contains(&0) || !relative.components().all(|p| matches!(p, std::path::Component::Normal(part) if !part.encode_wide().any(|c| c == u16::from(b':')))) {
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
        || !final_name.starts_with(&expected_name)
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
