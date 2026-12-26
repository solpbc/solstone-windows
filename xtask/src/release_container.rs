// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Read-only executable extraction and cross-container release evidence.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io::{Cursor, Read};

use sha2::{Digest, Sha256};
use zip::ZipArchive;

use crate::artifact_fs::{check_case_collision, validate_relative_path};
use crate::release_receipt::PackagedExecutableEvidence;

const NUPKG_EXECUTABLE: &str = "lib/app/solstone-windows-app.exe";
const PORTABLE_EXECUTABLE: &str = "current/solstone-windows-app.exe";
const NUPKG_OPC_CONTENT_TYPES: &str = "[Content_Types].xml";
const CENTRAL_HEADER_SIGNATURE: u32 = 0x0201_4b50;
const CENTRAL_HEADER_LEN: usize = 46;
const UNIX_TYPE_MASK: u32 = 0o170_000;
const UNIX_REGULAR: u32 = 0o100_000;
const UNIX_DIRECTORY: u32 = 0o040_000;
const UNIX_SPECIAL_PERMISSIONS: u32 = 0o007_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ContainerKind {
    Nupkg,
    Portable,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ReleaseContainerError {
    InvalidArchive {
        container: ContainerKind,
    },
    InvalidEntryName {
        container: ContainerKind,
    },
    DuplicateEntryName {
        container: ContainerKind,
    },
    DuplicateNotice {
        container: ContainerKind,
        member: &'static str,
    },
    EntryCaseCollision {
        container: ContainerKind,
    },
    EncryptedEntry {
        container: ContainerKind,
    },
    UnsafeUnixMode {
        container: ContainerKind,
    },
    CanonicalMemberIsDirectory {
        container: ContainerKind,
    },
    MissingCanonicalMember {
        container: ContainerKind,
    },
    DuplicateCanonicalMember {
        container: ContainerKind,
    },
    EmptyCanonicalMember {
        container: ContainerKind,
    },
    CanonicalMemberSizeMismatch {
        container: ContainerKind,
    },
    CanonicalMemberReadFailed {
        container: ContainerKind,
    },
}

impl fmt::Display for ReleaseContainerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidArchive { container } => write!(
                formatter,
                "{} is not a valid supported ZIP archive; rebuild that container in this transaction",
                container.label()
            ),
            Self::InvalidEntryName { container } => write!(
                formatter,
                "{} contains an unsafe or non-portable entry name; rebuild it with portable relative entry names",
                container.label()
            ),
            Self::DuplicateNotice { container, member } => write!(
                formatter, "{} contains duplicate copies of {member}; rebuild it with one copy", container.label()
            ),
            Self::DuplicateEntryName { container } => write!(
                formatter,
                "{} contains a duplicate entry name; rebuild it with one unique name per entry",
                container.label()
            ),
            Self::EntryCaseCollision { container } => write!(
                formatter,
                "{} contains ASCII case-folding entry collisions; rebuild it with case-unique entry names",
                container.label()
            ),
            Self::EncryptedEntry { container } => write!(
                formatter,
                "{} contains an encrypted entry; rebuild it without archive encryption",
                container.label()
            ),
            Self::UnsafeUnixMode { container } => write!(
                formatter,
                "{} contains a link, special file, or unsafe Unix permission mode; rebuild it with regular files and directories",
                container.label()
            ),
            Self::CanonicalMemberIsDirectory { container } => write!(
                formatter,
                "{} stores the canonical app member as a directory; rebuild it with the executable as one regular file",
                container.label()
            ),
            Self::MissingCanonicalMember { container } => write!(
                formatter,
                "{} is missing the exact canonical app member; rebuild that container in this transaction",
                container.label()
            ),
            Self::DuplicateCanonicalMember { container } => write!(
                formatter,
                "{} contains the canonical app member more than once; rebuild it with exactly one executable member",
                container.label()
            ),
            Self::EmptyCanonicalMember { container } => write!(
                formatter,
                "{} contains an empty canonical app member; rebuild that container in this transaction",
                container.label()
            ),
            Self::CanonicalMemberSizeMismatch { container } => write!(
                formatter,
                "{} canonical app member size disagrees with its streamed bytes; rebuild that container in this transaction",
                container.label()
            ),
            Self::CanonicalMemberReadFailed { container } => write!(
                formatter,
                "{} canonical app member could not be streamed and verified; rebuild that container in this transaction",
                container.label()
            ),
        }
    }
}

impl std::error::Error for ReleaseContainerError {}

impl ContainerKind {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Nupkg => "full nupkg",
            Self::Portable => "portable ZIP",
        }
    }

    fn canonical_member(self) -> &'static str {
        match self {
            Self::Nupkg => NUPKG_EXECUTABLE,
            Self::Portable => PORTABLE_EXECUTABLE,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Notice {
    ThirdParty,
    Rust,
}

pub(crate) const NOTICES: [Notice; 2] = [Notice::ThirdParty, Notice::Rust];

impl Notice {
    pub fn name(self) -> &'static str {
        match self {
            Self::ThirdParty => "THIRD_PARTY_NOTICES.md",
            Self::Rust => "RUST_DEPENDENCY_NOTICES.txt",
        }
    }

    pub(crate) fn member(self, container: ContainerKind) -> &'static str {
        match (self, container) {
            (Self::ThirdParty, ContainerKind::Nupkg) => "lib/app/THIRD_PARTY_NOTICES.md",
            (Self::ThirdParty, ContainerKind::Portable) => "current/THIRD_PARTY_NOTICES.md",
            (Self::Rust, ContainerKind::Nupkg) => "lib/app/RUST_DEPENDENCY_NOTICES.txt",
            (Self::Rust, ContainerKind::Portable) => "current/RUST_DEPENDENCY_NOTICES.txt",
        }
    }

    pub(crate) fn verify(
        self,
        full: &[u8],
        zip: &[u8],
        expected: PackagedExecutableEvidence,
    ) -> Result<VerifiedNotice, NoticeError> {
        let read = |bytes: &[u8], kind| {
            let member = self.member(kind);
            ContainerMemberReader::read(bytes, kind, member)
                .map_err(|cause| NoticeError::Read { member, cause })
        };
        let nupkg = read(full, ContainerKind::Nupkg)?;
        let portable = read(zip, ContainerKind::Portable)?;
        if nupkg != expected || portable != expected {
            return Err(NoticeError::Mismatch {
                notice: self,
                expected,
                nupkg,
                portable,
            });
        }
        Ok(VerifiedNotice {
            notice: self,
            expected,
            nupkg,
            portable,
        })
    }
}

pub(crate) struct VerifiedNotice {
    pub notice: Notice,
    expected: PackagedExecutableEvidence,
    nupkg: PackagedExecutableEvidence,
    portable: PackagedExecutableEvidence,
}

impl VerifiedNotice {
    pub fn matches(&self, installed: &PackagedExecutableEvidence) -> bool {
        installed == &self.expected && installed == &self.nupkg && installed == &self.portable
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NoticeError {
    Read {
        member: &'static str,
        cause: ReleaseContainerError,
    },
    Mismatch {
        notice: Notice,
        expected: PackagedExecutableEvidence,
        nupkg: PackagedExecutableEvidence,
        portable: PackagedExecutableEvidence,
    },
}

impl fmt::Display for NoticeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use ReleaseContainerError::*;
        match self {
            Self::Read { member, cause } => {
                let reason = match cause {
                    MissingCanonicalMember { .. } => "is missing",
                    CanonicalMemberIsDirectory { .. } => "is a directory",
                    DuplicateCanonicalMember { .. } => "appears more than once",
                    EmptyCanonicalMember { .. } => "is empty",
                    CanonicalMemberSizeMismatch { .. } => "has an inconsistent size",
                    CanonicalMemberReadFailed { .. } => "could not be verified",
                    _ => return write!(f, "Could not verify {member}. {cause}"),
                };
                write!(f, "{member} {reason}; rebuild and finalize the package again")
            }
            Self::Mismatch { notice, expected, nupkg, portable } => write!(
                f, "Packaged copies disagree with {} (source sha256={}, bytes={}, full nupkg sha256={}, bytes={}, portable ZIP sha256={}, bytes={}); rebuild both containers and retry",
                notice.name(), expected.sha256, expected.bytes, nupkg.sha256, nupkg.bytes, portable.sha256, portable.bytes
            )
        }
    }
}

pub struct ExecutableContainerReader;

impl ExecutableContainerReader {
    pub fn read_nupkg(
        archive_bytes: &[u8],
    ) -> Result<PackagedExecutableEvidence, ReleaseContainerError> {
        ContainerMemberReader::read_nupkg(archive_bytes, ContainerKind::Nupkg.canonical_member())
    }

    pub fn read_portable(
        archive_bytes: &[u8],
    ) -> Result<PackagedExecutableEvidence, ReleaseContainerError> {
        ContainerMemberReader::read_portable(
            archive_bytes,
            ContainerKind::Portable.canonical_member(),
        )
    }
}

pub struct ContainerMemberReader;

impl ContainerMemberReader {
    pub fn read_nupkg(
        archive_bytes: &[u8],
        canonical_member: &str,
    ) -> Result<PackagedExecutableEvidence, ReleaseContainerError> {
        Self::read(archive_bytes, ContainerKind::Nupkg, canonical_member)
    }

    pub fn read_portable(
        archive_bytes: &[u8],
        canonical_member: &str,
    ) -> Result<PackagedExecutableEvidence, ReleaseContainerError> {
        Self::read(archive_bytes, ContainerKind::Portable, canonical_member)
    }

    /// The exact bytes of one member of the full nupkg, under the same archive
    /// checks as its evidence.
    pub fn extract_nupkg(
        archive_bytes: &[u8],
        member: &str,
    ) -> Result<Vec<u8>, ReleaseContainerError> {
        Self::extract(archive_bytes, ContainerKind::Nupkg, member)
    }

    /// The exact bytes of one member of the portable ZIP, under the same archive
    /// checks as its evidence.
    pub fn extract_portable(
        archive_bytes: &[u8],
        member: &str,
    ) -> Result<Vec<u8>, ReleaseContainerError> {
        Self::extract(archive_bytes, ContainerKind::Portable, member)
    }

    fn extract(
        archive_bytes: &[u8],
        container: ContainerKind,
        member: &str,
    ) -> Result<Vec<u8>, ReleaseContainerError> {
        let mut bytes = Vec::new();
        Self::stream(archive_bytes, container, member, &mut |chunk| {
            bytes.extend_from_slice(chunk);
        })?;
        Ok(bytes)
    }

    fn read(
        archive_bytes: &[u8],
        container: ContainerKind,
        canonical_member: &str,
    ) -> Result<PackagedExecutableEvidence, ReleaseContainerError> {
        let mut hasher = Sha256::new();
        let bytes = Self::stream(archive_bytes, container, canonical_member, &mut |chunk| {
            hasher.update(chunk);
        })?;
        Ok(PackagedExecutableEvidence {
            sha256: format!("{:x}", hasher.finalize()),
            bytes,
        })
    }

    /// Validates the whole archive, then streams one exact regular member to
    /// `sink` and returns its verified size.
    fn stream(
        archive_bytes: &[u8],
        container: ContainerKind,
        canonical_member: &str,
        sink: &mut dyn FnMut(&[u8]),
    ) -> Result<u64, ReleaseContainerError> {
        validate_relative_path(canonical_member)
            .map_err(|_| ReleaseContainerError::InvalidEntryName { container })?;
        let mut archive = ZipArchive::new(Cursor::new(archive_bytes))
            .map_err(|_| ReleaseContainerError::InvalidArchive { container })?;
        let names =
            central_directory_names(archive_bytes, archive.central_directory_start(), container)?;
        let canonical_count = names
            .iter()
            .filter(|name| name.as_str() == canonical_member)
            .count();
        if canonical_count > 1 {
            return Err(ReleaseContainerError::DuplicateCanonicalMember { container });
        }

        validate_entry_names(&names, container)?;
        if names.len() != archive.len() {
            return Err(ReleaseContainerError::InvalidArchive { container });
        }

        let mut target_index = None;
        let mut target_is_directory = false;
        for (index, central_name) in names.iter().enumerate() {
            let entry = archive
                .by_index_raw(index)
                .map_err(|_| ReleaseContainerError::InvalidArchive { container })?;
            if entry
                .name()
                .map_err(|_| ReleaseContainerError::InvalidArchive { container })?
                != central_name.as_str()
            {
                return Err(ReleaseContainerError::InvalidArchive { container });
            }
            if entry.encrypted() {
                return Err(ReleaseContainerError::EncryptedEntry { container });
            }

            let mode = entry.unix_mode();
            let directory_by_mode =
                mode.is_some_and(|mode| mode & UNIX_TYPE_MASK == UNIX_DIRECTORY);
            let is_directory = entry.is_dir() || directory_by_mode;
            let is_target_directory =
                central_name.trim_end_matches('/') == canonical_member && is_directory;
            if is_target_directory {
                target_is_directory = true;
            }
            // zip normalizes special permission bits; the release policy checks
            // the original archive attributes before accepting its bytes.
            let special_bits = (entry.external_attributes() >> 16) & 0o7000;
            if unsafe_unix_mode(mode, entry.is_dir()) || special_bits != 0 {
                if is_target_directory {
                    continue;
                }
                return Err(ReleaseContainerError::UnsafeUnixMode { container });
            }
            if central_name == canonical_member {
                target_index = Some(index);
            }
        }

        if target_is_directory {
            return Err(ReleaseContainerError::CanonicalMemberIsDirectory { container });
        }
        let target_index =
            target_index.ok_or(ReleaseContainerError::MissingCanonicalMember { container })?;
        let mut member = archive
            .by_index(target_index)
            .map_err(|_| ReleaseContainerError::CanonicalMemberReadFailed { container })?;
        let declared_size = member.size();
        if declared_size == 0 {
            return Err(ReleaseContainerError::EmptyCanonicalMember { container });
        }

        let mut actual_size = 0_u64;
        let mut buffer = [0_u8; 64 * 1024];
        loop {
            let read = member
                .read(&mut buffer)
                .map_err(|_| ReleaseContainerError::CanonicalMemberReadFailed { container })?;
            if read == 0 {
                break;
            }
            actual_size = actual_size
                .checked_add(u64::try_from(read).map_err(|_| {
                    ReleaseContainerError::CanonicalMemberSizeMismatch { container }
                })?)
                .ok_or(ReleaseContainerError::CanonicalMemberSizeMismatch { container })?;
            sink(&buffer[..read]);
        }
        if actual_size != declared_size {
            return Err(ReleaseContainerError::CanonicalMemberSizeMismatch { container });
        }
        Ok(actual_size)
    }
}

/// The names of every non-directory member Velopack would treat as a PE image
/// (`.exe`, `.dll`, `.node`, any case), in archive order, after the same entry
/// name checks the member readers apply.
pub fn pe_member_names(
    archive_bytes: &[u8],
    container: ContainerKind,
) -> Result<Vec<String>, ReleaseContainerError> {
    let archive = ZipArchive::new(Cursor::new(archive_bytes))
        .map_err(|_| ReleaseContainerError::InvalidArchive { container })?;
    let names =
        central_directory_names(archive_bytes, archive.central_directory_start(), container)?;
    validate_entry_names(&names, container)?;
    Ok(names
        .into_iter()
        .filter(|name| !name.ends_with('/'))
        .filter(|name| {
            let lower = name.to_ascii_lowercase();
            [".exe", ".dll", ".node"]
                .iter()
                .any(|extension| lower.ends_with(extension))
        })
        .collect())
}

pub fn compare_executable_baseline(
    nupkg: &PackagedExecutableEvidence,
    portable: &PackagedExecutableEvidence,
) -> Option<PackagedExecutableEvidence> {
    (nupkg == portable).then(|| nupkg.clone())
}

fn central_directory_names(
    archive_bytes: &[u8],
    start: u64,
    container: ContainerKind,
) -> Result<Vec<String>, ReleaseContainerError> {
    let mut position =
        usize::try_from(start).map_err(|_| ReleaseContainerError::InvalidArchive { container })?;
    let mut names = Vec::new();
    while read_u32(archive_bytes, position) == Some(CENTRAL_HEADER_SIGNATURE) {
        let header_end = position
            .checked_add(CENTRAL_HEADER_LEN)
            .ok_or(ReleaseContainerError::InvalidArchive { container })?;
        if header_end > archive_bytes.len() {
            return Err(ReleaseContainerError::InvalidArchive { container });
        }
        let name_len = usize::from(
            read_u16(archive_bytes, position + 28)
                .ok_or(ReleaseContainerError::InvalidArchive { container })?,
        );
        let extra_len = usize::from(
            read_u16(archive_bytes, position + 30)
                .ok_or(ReleaseContainerError::InvalidArchive { container })?,
        );
        let comment_len = usize::from(
            read_u16(archive_bytes, position + 32)
                .ok_or(ReleaseContainerError::InvalidArchive { container })?,
        );
        let name_end = header_end
            .checked_add(name_len)
            .ok_or(ReleaseContainerError::InvalidArchive { container })?;
        let entry_end = name_end
            .checked_add(extra_len)
            .and_then(|end| end.checked_add(comment_len))
            .ok_or(ReleaseContainerError::InvalidArchive { container })?;
        let raw_name = archive_bytes
            .get(header_end..name_end)
            .ok_or(ReleaseContainerError::InvalidArchive { container })?;
        let name = std::str::from_utf8(raw_name)
            .map_err(|_| ReleaseContainerError::InvalidEntryName { container })?;
        names.push(name.to_owned());
        if entry_end > archive_bytes.len() {
            return Err(ReleaseContainerError::InvalidArchive { container });
        }
        position = entry_end;
    }
    Ok(names)
}

fn validate_entry_names(
    names: &[String],
    container: ContainerKind,
) -> Result<(), ReleaseContainerError> {
    let mut exact = BTreeSet::new();
    let mut folded = BTreeMap::new();
    for name in names {
        let spelling = if let Some(directory) = name.strip_suffix('/') {
            if directory.is_empty() || directory.ends_with('/') {
                return Err(ReleaseContainerError::InvalidEntryName { container });
            }
            directory
        } else {
            name.as_str()
        };
        // OPC requires this exact root metadata name. It is nupkg-only and is never extracted;
        // duplicate, case-collision, encryption, mode, and canonical-member checks still apply.
        if !(container == ContainerKind::Nupkg && name == NUPKG_OPC_CONTENT_TYPES) {
            validate_relative_path(spelling)
                .map_err(|_| ReleaseContainerError::InvalidEntryName { container })?;
        }
        if !exact.insert(name.as_str()) {
            // The executable check reads the directory before the notice checks.
            for notice in NOTICES {
                let member = notice.member(container);
                if member == name {
                    return Err(ReleaseContainerError::DuplicateNotice { container, member });
                }
            }
            return Err(ReleaseContainerError::DuplicateEntryName { container });
        }
        check_case_collision(&mut folded, name)
            .map_err(|_| ReleaseContainerError::EntryCaseCollision { container })?;
    }
    Ok(())
}

fn unsafe_unix_mode(mode: Option<u32>, name_is_directory: bool) -> bool {
    let Some(mode) = mode else {
        return false;
    };
    let kind = mode & UNIX_TYPE_MASK;
    let kind_is_safe = matches!(kind, 0 | UNIX_REGULAR | UNIX_DIRECTORY);
    let kind_matches_name = if name_is_directory {
        matches!(kind, 0 | UNIX_DIRECTORY)
    } else {
        matches!(kind, 0 | UNIX_REGULAR)
    };
    !kind_is_safe || !kind_matches_name || mode & UNIX_SPECIAL_PERMISSIONS != 0
}

fn read_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    let value: [u8; 2] = bytes.get(offset..offset.checked_add(2)?)?.try_into().ok()?;
    Some(u16::from_le_bytes(value))
}

fn read_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    let value: [u8; 4] = bytes.get(offset..offset.checked_add(4)?)?.try_into().ok()?;
    Some(u32::from_le_bytes(value))
}
