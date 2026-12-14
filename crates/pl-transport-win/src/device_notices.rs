// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Pairing-scoped private storage for unsynced Windows device-problem notices.
//!
//! Each confirmed pairing owns at most one `notice-device-pending.json` file
//! next to `pairing.json`. All writes serialize under `owner_state_write_guard()`
//! and verify `pairing.json` still holds the exact active binding with no
//! retirement intent. Credential teardown calls [`forget_locked`] *after*
//! `pairing.json` has been atomically published or archived so failed re-pair
//! saves leave the live incumbent's unsynced history intact.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

#[cfg(not(windows))]
use crate::credential::sync_published_path;
use crate::credential::{owner_state_write_guard, publish_staged_file, PairedState};
use crate::TransportError;

/// Upper bound on `notice-device-pending.json` reads (64 KiB).
pub const MAX_STORE_BYTES: usize = 64 * 1024;

const STORE_FILE_NAME: &str = "notice-device-pending.json";
const STAGING_FILE_NAME: &str = "notice-device-pending.json.tmp";

/// Persisted device-notice book path next to `pairing.json`.
pub fn store_path(state_path: &Path) -> PathBuf {
    state_path.with_file_name(STORE_FILE_NAME)
}

fn staging_path(state_path: &Path) -> PathBuf {
    state_path.with_file_name(STAGING_FILE_NAME)
}

/// Generate a fresh 32 lowercase hex event ID backed by the OS CSPRNG.
pub fn new_event_id() -> io::Result<String> {
    let full = crate::import_store::new_id()?;
    if full.len() < 32 {
        return Err(io::Error::other("short generated device event id"));
    }
    let id = &full[..32];
    if !id
        .bytes()
        .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    {
        return Err(io::Error::other("malformed generated device event id"));
    }
    Ok(id.to_owned())
}

fn remove_file_if_exists(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn read_bounded(path: &Path) -> io::Result<Option<String>> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let mut bytes = Vec::new();
    file.take((MAX_STORE_BYTES + 1) as u64)
        .read_to_end(&mut bytes)?;
    if bytes.len() > MAX_STORE_BYTES {
        tracing::warn!(
            target: "notices",
            "ignoring oversized local device notice store"
        );
        return Ok(None);
    }
    match String::from_utf8(bytes) {
        Ok(text) => Ok(Some(text)),
        Err(_) => {
            tracing::warn!(
                target: "notices",
                "ignoring non-UTF-8 local device notice store"
            );
            Ok(None)
        }
    }
}

fn write_private_staged(staged: &Path, bytes: &[u8]) -> io::Result<()> {
    remove_file_if_exists(staged)?;
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(staged)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(())
}

fn pairing_matches_on_disk(state_path: &Path, binding: &str) -> Result<bool, TransportError> {
    if binding.is_empty() {
        return Ok(false);
    }
    let Some(state) = PairedState::read_setup_metadata(state_path)? else {
        return Ok(false);
    };
    if state.retirement_intent.is_some() {
        return Ok(false);
    }
    let Some(cred) = state.credential else {
        return Ok(false);
    };
    Ok(crate::ack::JournalIdentity::from_credential(&cred).client_cert_sha256 == binding)
}

/// Read the raw persisted JSON document bounded to [`MAX_STORE_BYTES`].
/// Returns `None` when absent, oversized, or unreadable.
pub fn read(state_path: &Path) -> Option<String> {
    let _guard = owner_state_write_guard();
    read_bounded(&store_path(state_path)).ok().flatten()
}

/// Atomically persist or clear the device-notice document for `binding`.
///
/// Returns `Ok(false)` without touching disk if `pairing.json` no longer holds
/// `binding` or carries a `retirement_intent`.
pub fn store(
    state_path: &Path,
    binding: &str,
    document: Option<&str>,
) -> Result<bool, TransportError> {
    let _guard = owner_state_write_guard();
    if !pairing_matches_on_disk(state_path, binding)? {
        return Ok(false);
    }
    let Some(document) = document else {
        forget_locked(state_path)?;
        return Ok(true);
    };
    if document.len() > MAX_STORE_BYTES {
        return Err(TransportError::Io(io::Error::new(
            io::ErrorKind::InvalidInput,
            "device notice store exceeds size cap",
        )));
    }
    let destination = store_path(state_path);
    let staged = staging_path(state_path);
    if let Some(parent) = destination.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    if let Err(error) = write_private_staged(&staged, document.as_bytes()) {
        let _ = fs::remove_file(&staged);
        return Err(error.into());
    }
    if let Err(error) = publish_staged_file(&staged, &destination) {
        let _ = fs::remove_file(&staged);
        return Err(TransportError::Io(io::Error::other(error.to_string())));
    }
    #[cfg(not(windows))]
    sync_published_path(&destination)?;
    Ok(true)
}

/// Remove the device-notice store and any leftover staging file.
///
/// Caller MUST already hold `owner_state_write_guard()`. Called by `credential.rs`
/// only after `pairing.json` has been atomically published or archived so failed
/// saves preserve the live incumbent.
pub(crate) fn forget_locked(state_path: &Path) -> io::Result<()> {
    remove_file_if_exists(&staging_path(state_path))?;
    remove_file_if_exists(&store_path(state_path))
}

/// Remove the device-notice store and any leftover staging file.
pub fn forget(state_path: &Path) -> io::Result<()> {
    let _guard = owner_state_write_guard();
    forget_locked(state_path)
}

/// Reconcile the device-notice store against the settled pairing state on startup.
///
/// Pass `Some(binding)` only when `pairing.json` holds a credential with
/// `retirement_intent.is_none()`. Pass `None` when cleanly unpaired or when a
/// retirement intent is present. Never call this when `pairing.json` failed to load.
pub fn reconcile_with_paired_state(
    state_path: &Path,
    active_binding: Option<&str>,
) -> io::Result<()> {
    let _guard = owner_state_write_guard();
    let Some(binding) = active_binding.filter(|binding| !binding.is_empty()) else {
        return forget_locked(state_path);
    };
    let path = store_path(state_path);
    if !path.exists() {
        return remove_file_if_exists(&staging_path(state_path));
    }
    let Some(raw) = read_bounded(&path)? else {
        return forget_locked(state_path);
    };
    let expected_hash = spl_core::ca::sha256_hex(binding.as_bytes());
    let matches = serde_json::from_str::<serde_json::Value>(&raw)
        .ok()
        .and_then(|value| {
            let obj = value.as_object()?;
            let version_ok = obj.get("v").and_then(serde_json::Value::as_u64) == Some(1);
            let hash_ok = obj.get("binding_hash").and_then(serde_json::Value::as_str)
                == Some(expected_hash.as_str());
            let events_ok = obj
                .get("events")
                .and_then(serde_json::Value::as_array)
                .is_some();
            Some(version_ok && hash_ok && events_ok)
        })
        .unwrap_or(false);
    if !matches {
        forget_locked(state_path)
    } else {
        remove_file_if_exists(&staging_path(state_path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_event_id_produces_distinct_32_lowercase_hex_values() {
        let a = new_event_id().unwrap();
        let b = new_event_id().unwrap();
        assert_eq!(a.len(), 32);
        assert_eq!(b.len(), 32);
        assert_ne!(a, b);
        assert!(a
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')));
    }

    #[test]
    fn oversized_and_corrupt_files_fail_closed_on_read_and_reconcile() {
        let dir = tempfile::tempdir().unwrap();
        let state_path = dir.path().join("pairing.json");
        let pending = store_path(&state_path);
        fs::write(&pending, vec![b'x'; MAX_STORE_BYTES + 16]).unwrap();
        assert_eq!(read(&state_path), None);

        reconcile_with_paired_state(&state_path, Some("binding-a")).unwrap();
        assert!(!pending.exists());

        fs::write(&pending, b"{truncated").unwrap();
        reconcile_with_paired_state(&state_path, Some("binding-a")).unwrap();
        assert!(!pending.exists());

        let foreign = serde_json::json!({
            "v": 1,
            "binding_hash": spl_core::ca::sha256_hex(b"binding-other"),
            "events": []
        })
        .to_string();
        fs::write(&pending, foreign).unwrap();
        reconcile_with_paired_state(&state_path, Some("binding-a")).unwrap();
        assert!(!pending.exists());

        let matching = serde_json::json!({
            "v": 1,
            "binding_hash": spl_core::ca::sha256_hex(b"binding-a"),
            "events": []
        })
        .to_string();
        fs::write(&pending, &matching).unwrap();
        reconcile_with_paired_state(&state_path, Some("binding-a")).unwrap();
        assert_eq!(read(&state_path).as_deref(), Some(matching.as_str()));

        reconcile_with_paired_state(&state_path, None).unwrap();
        assert!(!pending.exists());
    }
}
