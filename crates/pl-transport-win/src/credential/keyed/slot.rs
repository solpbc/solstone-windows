// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The file contains only a version prefix and a sealed record. A vacancy
//! also gets a fresh revision so a delayed issuance cannot reuse an old one.

use crate::credential::{self, pairing_writer, publish_staged_file};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};
use zeroize::{Zeroize, Zeroizing};

const PREFIX: &[u8] = b"SPL2-WIN-1\0";
const LIMIT: u64 = 1024 * 1024;
const MAX_STAGE_ATTEMPTS: usize = 64;
static SLOT_GENERATION: AtomicU64 = AtomicU64::new(0);
static STAGE_SEQ: AtomicU64 = AtomicU64::new(0);
type Digest = [u8; 32];
#[derive(Debug)]
pub(crate) struct Unavailable;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReadError {
    Busy,
    Unavailable,
}
type Result<T> = std::result::Result<T, Unavailable>;

pub(crate) fn generation() -> u64 {
    SLOT_GENERATION.load(Ordering::Acquire)
}

fn take_stage_seq() -> u64 {
    #[cfg(test)]
    if let Some(seq) = tests::STAGE_SEQ_OVERRIDE.get() {
        tests::STAGE_SEQ_OVERRIDE.set(Some(seq.wrapping_add(1)));
        return seq;
    }
    STAGE_SEQ.fetch_add(1, Ordering::Relaxed)
}

fn map_lock_error(err: credential::StorageError) -> ReadError {
    match err {
        credential::StorageError::WriteFailed(io) if io.kind() == io::ErrorKind::WouldBlock => {
            ReadError::Busy
        }
        _ => ReadError::Unavailable,
    }
}

#[derive(Serialize, Deserialize, PartialEq, Eq, Clone)]
#[serde(deny_unknown_fields)]
pub(crate) struct Identity {
    pub jid: String,
    pub handle: [u8; 16],
    pub cid: Digest,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Hosted {
    pub origin: String,
    pub bundle: Vec<u8>,
}

/// Supplied only by the verified enrollment callback with the local key.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Direct {
    pub identity: Identity,
    pub ca: Vec<u8>,
    pub leaf: Vec<u8>,
    pub private_key: Vec<u8>,
    pub device: Digest,
    pub addresses: Vec<Ipv4Addr>,
    pub port: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hosted: Option<Hosted>,
    // Only a verified owner-socket enrollment may set this. A pasted
    // link to loopback still needs the ordinary comparison prompt.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub local: bool,
}

impl Direct {
    pub(crate) fn public_credential(&self) -> credential::Credential {
        fn certificate(der: &[u8]) -> String {
            use base64::Engine as _;
            let b64 = base64::engine::general_purpose::STANDARD.encode(der);
            let mut pem = String::from("-----BEGIN CERTIFICATE-----\n");
            for line in b64.as_bytes().chunks(64) {
                pem.push_str(std::str::from_utf8(line).expect("ASCII base64"));
                pem.push('\n');
            }
            pem.push_str("-----END CERTIFICATE-----\n");
            pem
        }
        let record = self;
        crate::credential::Credential {
            client_key_pem: String::new(),
            client_cert_pem: certificate(&record.leaf),
            ca_chain_pem: vec![certificate(&record.ca)],
            ca_fp_prefix: spl_core::ca::sha256(&record.ca)[..16].to_vec(),
            instance_id: record.identity.jid.clone(),
            home_label: String::new(),
            endpoints: Vec::new(),
            relay_origin: None,
            device_token: None,
            device_token_expires_at: None,
        }
    }

    fn valid(&self) -> bool {
        (!self.local || (self.hosted.is_none() && self.addresses == [Ipv4Addr::LOCALHOST]))
            && !self.private_key.is_empty()
            && !self.leaf.is_empty()
            && spl_core::ca::sha256(&self.leaf) == self.identity.cid
            && spl_core::ca::extract_spki_der(&self.ca)
                .ok()
                .and_then(|key| spl_core::relay_window::jid_from_spki(&key).ok())
                .is_some_and(|jid| jid == self.identity.jid)
            && match &self.hosted {
                None => {
                    self.port != 0
                        && (1..=4).contains(&self.addresses.len())
                        && self
                            .addresses
                            .iter()
                            .all(|ip| (1..224).contains(&ip.octets()[0]))
                }
                Some(route) => {
                    // Validate the stored binding independently of freshness.
                    // Expiry blocks the dial, not local inspection or abandonment.
                    use spl_core::pairlink::v2::{Access, Route};
                    self.addresses.is_empty()
                        && self.port == 0
                        && Access::decode(
                            &route.bundle,
                            &Route::Relay(route.origin.clone()),
                            &self.identity.jid,
                            0,
                        )
                        .is_some()
                }
            }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Unconfirmed,
    Approved,
    Confirmed,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum Record {
    Vacant,
    Paired {
        direct: Box<Direct>,
        state: State,
        #[serde(default)]
        reset_sources: bool,
    },
}

impl Drop for Hosted {
    fn drop(&mut self) {
        self.bundle.zeroize();
    }
}

impl Drop for Direct {
    fn drop(&mut self) {
        self.device.zeroize();
        self.private_key.zeroize();
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Action {
    Approve,
    Mismatch,
    Abandon,
    TrafficOk,
    Revoked,
}

pub(crate) struct Snapshot {
    attempt: Arc<()>,
    revision: Option<Digest>,
    record: Record,
    generation: u64,
}

impl Snapshot {
    pub(crate) fn revision(&self) -> Option<[u8; 32]> {
        self.revision
    }
    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }
    pub(crate) fn identity(&self) -> Option<&Identity> {
        match &self.record {
            Record::Paired { direct, .. } => Some(&direct.identity),
            Record::Vacant => None,
        }
    }
    pub(crate) fn is_local(&self) -> bool {
        matches!(&self.record, Record::Paired { direct, .. } if direct.local)
    }
    pub(crate) fn state(&self) -> Option<State> {
        match self.record {
            Record::Paired { state, .. } => Some(state),
            Record::Vacant => None,
        }
    }
    pub(crate) fn proof(&self) -> Result<Proof> {
        match &self.record {
            Record::Paired {
                direct,
                state: State::Approved | State::Confirmed,
                ..
            } => Ok(Proof {
                device: Zeroizing::new(direct.device),
                addresses: direct.addresses.clone(),
                port: direct.port,
                hosted: direct.hosted.as_ref().map(|route| Hosted {
                    origin: route.origin.clone(),
                    bundle: route.bundle.clone(),
                }),
            }),
            _ => Err(Unavailable),
        }
    }
    pub(crate) fn confirmed(&self) -> Result<&Direct> {
        match &self.record {
            Record::Paired {
                direct,
                state: State::Confirmed,
                ..
            } => Ok(direct),
            _ => Err(Unavailable),
        }
    }
}

pub(crate) struct Proof {
    pub device: Zeroizing<Digest>,
    pub addresses: Vec<Ipv4Addr>,
    pub port: u16,
    pub hosted: Option<Hosted>,
}

pub(crate) struct Slot {
    path: PathBuf,
    attempt: Arc<()>,
    #[cfg(test)]
    fault: Option<Fault>,
}

#[cfg(test)]
#[derive(Clone, Copy, PartialEq)]
enum Fault {
    BeforeRename,
    BeforeFlush,
    Substitute,
    Disappear,
    RemoveAfterVerification,
}

#[cfg(windows)]
mod native {
    use super::*;
    use crate::credential::{DpapiProtector, Protector};
    pub(super) use platform_win::private_file::open;
    use windows::Win32::Security::Cryptography::CRYPTPROTECT_LOCAL_MACHINE;

    pub(super) fn seal(clear: &[u8]) -> Result<Vec<u8>> {
        let inner = Zeroizing::new(DpapiProtector.protect(clear).map_err(|_| Unavailable)?);
        DpapiProtector::protect_with_flags(&inner, CRYPTPROTECT_LOCAL_MACHINE)
            .map_err(|_| Unavailable)
    }

    pub(super) fn unseal(blob: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
        let inner = Zeroizing::new(DpapiProtector.unprotect(blob).map_err(|_| Unavailable)?);
        DpapiProtector
            .unprotect(&inner)
            .map(Zeroizing::new)
            .map_err(|_| Unavailable)
    }
}

#[cfg(all(test, not(windows)))]
mod native {
    use super::*;
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};

    pub(super) fn open(path: &Path, create: bool) -> io::Result<(File, (u64, u64))> {
        if !create && !fs::symlink_metadata(path)?.is_file() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let file = File::options()
            .read(true)
            .write(create)
            .create_new(create)
            .mode(0o600)
            .open(path)?;
        let meta = file.metadata()?;
        if meta.nlink() != 1 {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok((file, (meta.dev(), meta.ino())))
    }

    // Host tests model randomized envelopes. Only Windows exercises DPAPI.
    pub(super) fn seal(clear: &[u8]) -> Result<Vec<u8>> {
        static SERIAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let mut out = SERIAL
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            .to_le_bytes()
            .to_vec();
        out.extend(clear.iter().map(|b| b ^ 0xa5));
        Ok(out)
    }

    pub(super) fn unseal(blob: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
        Ok(Zeroizing::new(
            blob.get(8..)
                .ok_or(Unavailable)?
                .iter()
                .map(|b| b ^ 0xa5)
                .collect(),
        ))
    }
}

// Routing only. Every read of the record still goes through load.
pub(crate) fn has_prefix(path: &Path) -> bool {
    let mut file = {
        #[cfg(windows)]
        {
            use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
            use windows::Win32::Storage::FileSystem::{
                FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT,
            };
            let Ok(file) = File::options()
                .read(true)
                .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
                .open(path)
            else {
                return false;
            };
            let Ok(meta) = file.metadata() else {
                return false;
            };
            if !meta.is_file() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
                return false;
            }
            file
        }
        #[cfg(not(windows))]
        {
            let Ok(meta) = fs::symlink_metadata(path) else {
                return false;
            };
            if !meta.is_file() {
                return false;
            }
            let Ok(file) = File::open(path) else {
                return false;
            };
            file
        }
    };
    let mut prefix = [0; PREFIX.len()];
    file.read_exact(&mut prefix).is_ok() && prefix == PREFIX
}

// Called under the existing owner-state guard by the origin and notice
// readers. Take only the file lock here. Re-entering the mutex would deadlock.
pub(crate) fn identity_locked(path: &Path) -> Result<Option<crate::ack::JournalIdentity>> {
    let root = path.parent().ok_or(Unavailable)?;
    let slot = Slot::at(root)?;
    if slot.path != path {
        return Err(Unavailable);
    }
    let _file = super::writer(path).map_err(|_| Unavailable)?;
    match &slot.read_locked()?.record {
        Record::Paired {
            direct,
            state: State::Confirmed,
            ..
        } => Ok(Some(crate::ack::JournalIdentity::from_credential(
            &direct.public_credential(),
        ))),
        _ => Ok(None),
    }
}

impl Slot {
    #[cfg(windows)]
    pub(crate) fn local() -> Result<Self> {
        let root = platform_win::private_file::local_root()
            .map_err(|_| Unavailable)?
            .join("Solstone");
        if root != platform_win::local_data_root() {
            return Err(Unavailable);
        }
        Self::at(&root)
    }

    pub(crate) fn at(root: &Path) -> Result<Self> {
        fs::create_dir_all(root).map_err(|_| Unavailable)?;
        let meta = fs::symlink_metadata(root).map_err(|_| Unavailable)?;
        if !meta.is_dir() {
            return Err(Unavailable);
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
            if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
                return Err(Unavailable);
            }
        }
        Ok(Self {
            path: root.join(credential::PAIRED_STATE_FILE_NAME),
            attempt: Arc::new(()),
            #[cfg(test)]
            fault: None,
        })
    }

    fn read_raw_locked(&self) -> Result<Option<Vec<u8>>> {
        #[cfg(test)]
        tests::READS.set(tests::READS.get() + 1);
        for path in [
            credential::refused_pairing_path(&self.path),
            credential::key_recovery_evidence_path(&self.path),
        ] {
            match fs::symlink_metadata(path) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                _ => return Err(Unavailable),
            }
        }
        let (file, _) = match native::open(&self.path, false) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(Unavailable),
            Ok(found) => found,
        };
        let bytes = read_bytes(&file)?;
        if !bytes.starts_with(PREFIX) {
            return Err(Unavailable);
        }
        Ok(Some(bytes))
    }

    fn read_revision_locked(&self) -> Result<Option<Digest>> {
        Ok(self.read_raw_locked()?.as_deref().map(spl_core::ca::sha256))
    }

    fn read_locked(&self) -> Result<Snapshot> {
        let current_gen = generation();
        match self.read_raw_locked()? {
            None => Ok(Snapshot {
                attempt: self.attempt.clone(),
                revision: None,
                record: Record::Vacant,
                generation: current_gen,
            }),
            Some(bytes) => self.decode(&bytes, current_gen),
        }
    }

    fn decode(&self, bytes: &[u8], current_gen: u64) -> Result<Snapshot> {
        #[cfg(test)]
        tests::UNSEALS.set(tests::UNSEALS.get() + 1);
        let clear = native::unseal(bytes.strip_prefix(PREFIX).ok_or(Unavailable)?)?;
        let record: Record = serde_json::from_slice(&clear).map_err(|_| Unavailable)?;
        if matches!(&record,Record::Paired{direct,..} if !direct.valid()) {
            return Err(Unavailable);
        }
        Ok(Snapshot {
            attempt: self.attempt.clone(),
            revision: Some(spl_core::ca::sha256(bytes)),
            record,
            generation: current_gen,
        })
    }

    pub(crate) fn reopen_path(&self) -> Result<Self> {
        Self::at(self.path.parent().ok_or(Unavailable)?)
    }

    pub(crate) fn load_checked(&self) -> std::result::Result<Snapshot, ReadError> {
        let _guard = pairing_writer(&self.path).map_err(map_lock_error)?;
        self.read_locked().map_err(|_| ReadError::Unavailable)
    }

    pub(crate) fn revision_checked(&self) -> std::result::Result<Option<Digest>, ReadError> {
        let _guard = pairing_writer(&self.path).map_err(map_lock_error)?;
        self.read_revision_locked()
            .map_err(|_| ReadError::Unavailable)
    }

    pub(crate) fn load(&self) -> Result<Snapshot> {
        self.load_checked().map_err(|_| Unavailable)
    }

    fn publish(&self, record: Record) -> Result<Snapshot> {
        let mut count = CountingWriter(0);
        serde_json::to_writer(&mut count, &record).map_err(|_| Unavailable)?;
        let mut clear = Zeroizing::new(vec![0u8; count.0]);
        let mut cursor = io::Cursor::new(clear.as_mut_slice());
        serde_json::to_writer(&mut cursor, &record).map_err(|_| Unavailable)?;
        if cursor.position() as usize != count.0 {
            return Err(Unavailable);
        }
        let mut bytes = PREFIX.to_vec();
        #[cfg(test)]
        tests::SEALS.set(tests::SEALS.get() + 1);
        bytes.extend(native::seal(&clear)?);
        drop(clear);
        if bytes.len() as u64 > LIMIT {
            return Err(Unavailable);
        }
        let pid = std::process::id();
        let (name, mut stage, identity) = (0..MAX_STAGE_ATTEMPTS)
            .find_map(|_| {
                let seq = take_stage_seq();
                let candidate = self.path.with_extension(format!("{pid}.{seq}.sealed"));
                match native::open(&candidate, true) {
                    Ok((file, id)) => Some(Ok((candidate, file, id))),
                    Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
                        #[cfg(test)]
                        tests::STAGE_COLLISIONS.set(tests::STAGE_COLLISIONS.get() + 1);
                        None
                    }
                    Err(_) => Some(Err(Unavailable)),
                }
            })
            .ok_or(Unavailable)??;
        let result = (|| {
            stage
                .write_all(&bytes)
                .and_then(|_| stage.sync_all())
                .map_err(|_| Unavailable)?;
            drop(stage);
            #[cfg(test)]
            if self.fault == Some(Fault::BeforeRename) {
                return Err(Unavailable);
            }
            let published_res = publish_staged_file(&name, &self.path);
            // Invalidate in-process generation hints even on uncertain or failed
            // renames where the destination path may already have been replaced.
            let current_gen = SLOT_GENERATION.fetch_add(1, Ordering::AcqRel) + 1;
            published_res.map_err(|_| Unavailable)?;
            #[cfg(test)]
            if self.fault == Some(Fault::Disappear) {
                fs::remove_file(&self.path).map_err(|_| Unavailable)?;
            }
            #[cfg(test)]
            if self.fault == Some(Fault::Substitute) {
                let (mut other, _) = native::open(&name, true).map_err(|_| Unavailable)?;
                other.write_all(&bytes).map_err(|_| Unavailable)?;
                drop(other);
                publish_staged_file(&name, &self.path).map_err(|_| Unavailable)?;
            }
            let (published, found) = native::open(&self.path, false).map_err(|_| Unavailable)?;
            if identity != found {
                return Err(Unavailable);
            }
            #[cfg(test)]
            if self.fault == Some(Fault::BeforeFlush) {
                return Err(Unavailable);
            }
            let saved = read_bytes(&published)?;
            if saved != bytes {
                return Err(Unavailable);
            }
            #[cfg(test)]
            if self.fault == Some(Fault::RemoveAfterVerification) {
                drop(published);
                fs::remove_file(&self.path).map_err(|_| Unavailable)?;
            }
            Ok(Snapshot {
                attempt: self.attempt.clone(),
                revision: Some(spl_core::ca::sha256(&bytes)),
                record,
                generation: current_gen,
            })
        })();
        if result.is_err() {
            let _ = fs::remove_file(&name);
        }
        result
    }

    fn replace(&mut self, before: &Snapshot, next: Record) -> Result<Snapshot> {
        if !Arc::ptr_eq(&before.attempt, &self.attempt) {
            return Err(Unavailable);
        }
        self.attempt = Arc::new(());
        let _guard = pairing_writer(&self.path).map_err(|_| Unavailable)?;
        if self.read_revision_locked()? != before.revision {
            return Err(Unavailable);
        }
        self.publish(next)
    }

    pub(crate) fn revoke_revision(&mut self, expected: Digest) -> Result<()> {
        self.attempt = Arc::new(());
        let _guard = pairing_writer(&self.path).map_err(|_| Unavailable)?;
        if self.read_revision_locked()? != Some(expected) {
            return Err(Unavailable);
        }
        self.publish(Record::Vacant)?;
        Ok(())
    }

    pub(crate) fn stage(&mut self, before: Snapshot, direct: Direct) -> Result<Snapshot> {
        if !matches!(before.record, Record::Vacant) || !direct.valid() {
            return Err(Unavailable);
        }
        self.replace(
            &before,
            Record::Paired {
                direct: Box::new(direct),
                state: State::Unconfirmed,
                reset_sources: false,
            },
        )
    }
    pub(crate) fn apply(
        &mut self,
        mut before: Snapshot,
        expected: &Identity,
        action: Action,
    ) -> Result<Snapshot> {
        if before.identity() != Some(expected) {
            return Err(Unavailable);
        }
        let Record::Paired { direct, state, .. } =
            std::mem::replace(&mut before.record, Record::Vacant)
        else {
            return Err(Unavailable);
        };
        let next = match (state, action) {
            (State::Unconfirmed, Action::Approve) => Record::Paired {
                direct,
                state: State::Approved,
                reset_sources: false,
            },
            (State::Approved, Action::TrafficOk) => Record::Paired {
                direct,
                state: State::Confirmed,
                reset_sources: true,
            },
            (State::Unconfirmed, Action::Mismatch)
            | (State::Approved | State::Confirmed, Action::Revoked)
            | (State::Unconfirmed | State::Approved, Action::Abandon) => Record::Vacant,
            _ => return Err(Unavailable),
        };
        self.replace(&before, next)
    }

    // A process can stop after TrafficOk and before the first HTTP response.
    // Consume the pending source reset before constructing the live owner.
    // The callback only signals local workers. It must not wait or open a slot.
    pub(crate) fn finish_sources(
        &self,
        expected: Digest,
        reset: impl FnOnce(),
    ) -> Result<Snapshot> {
        let _guard = pairing_writer(&self.path).map_err(|_| Unavailable)?;
        let mut saved = self.read_locked()?;
        if saved.revision != Some(expected) {
            return Err(Unavailable);
        }
        let Record::Paired {
            state: State::Confirmed,
            reset_sources,
            ..
        } = &mut saved.record
        else {
            return Err(Unavailable);
        };
        if !*reset_sources {
            return Ok(saved);
        }
        reset();
        *reset_sources = false;
        self.publish(saved.record)
    }

    pub(crate) fn current(&self, before: &Snapshot) -> bool {
        Arc::ptr_eq(&before.attempt, &self.attempt)
            && self
                .revision_checked()
                .is_ok_and(|rev| rev == before.revision)
    }

    pub(crate) fn proof(&self, before: &Snapshot) -> Result<Proof> {
        if !self.current(before) {
            return Err(Unavailable);
        }
        before.proof()
    }

    #[cfg(test)]
    pub(crate) fn confirmed<'a>(&self, before: &'a Snapshot) -> Result<&'a Direct> {
        if !self.current(before) {
            return Err(Unavailable);
        }
        before.confirmed()
    }
}

struct CountingWriter(usize);

impl Write for CountingWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let next = self
            .0
            .checked_add(buf.len())
            .ok_or(io::ErrorKind::WriteZero)?;
        if next as u64 > LIMIT {
            return Err(io::ErrorKind::WriteZero.into());
        }
        self.0 = next;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn read_bytes(file: &File) -> Result<Vec<u8>> {
    let len = file.metadata().map_err(|_| Unavailable)?.len();
    if len > LIMIT {
        return Err(Unavailable);
    }
    let mut bytes = Vec::new();
    file.take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Unavailable)?;
    if bytes.len() as u64 != len {
        return Err(Unavailable);
    }
    Ok(bytes)
}

#[cfg(test)]
pub(crate) mod tests;
