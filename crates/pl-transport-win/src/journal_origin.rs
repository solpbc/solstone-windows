// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Pairing-scoped persistent WebView2 profile and remembered loopback bridge port.
//!
//! Each confirmed pairing owns one named WebView2 profile (`journal-<32 lowercase hex>`)
//! inside the shared user data folder and remembers its last bound loopback port so
//! the journal window keeps a stable browser origin (`localStorage`, cache, cookies,
//! `IndexedDB`) across closes and restarts without mixing state into `Default`
//! (used by Settings and About) or across pairings.
//!
//! Sidecar writes share `owner_state_write_guard()` with `PairedState`. Credential
//! teardown calls [`forget_locked`] *after* `pairing.json` is atomically published so
//! failed re-pair saves leave the live incumbent's origin and port untouched.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[cfg(not(windows))]
use crate::credential::sync_published_path;
use crate::credential::{owner_state_write_guard, publish_staged_file, PairedState};
use crate::TransportError;

const SCHEMA_VERSION: u32 = 1;
const PROFILE_PREFIX: &str = "journal-";
const WEBVIEW2_PROFILE_DIR_PREFIX: &str = "WV2Profile_";
const PROFILE_HEX_LEN: usize = 32;
const REMOVING_SUFFIX: &str = ".removing";
#[cfg(windows)]
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;

fn default_schema() -> u32 {
    SCHEMA_VERSION
}

/// Active pairing's persisted journal-window origin parameters.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveOrigin {
    pub binding: String,
    pub instance_id: String,
    pub profile_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
}

/// Result returned to the journal window opener before starting the loopback bridge.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreparedOrigin {
    pub profile_name: String,
    pub preferred_port: Option<u16>,
}

/// Summary returned by [`sweep_pending_under`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SweepReport {
    pub removed: BTreeSet<String>,
    pub retained: BTreeSet<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Stored {
    #[serde(default = "default_schema")]
    schema: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    active: Option<ActiveOrigin>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pending_removals: BTreeSet<String>,
}

enum ReadOutcome {
    Missing,
    Corrupt,
    Valid(Stored),
}

/// Sidecar path next to `pairing.json`.
pub fn sidecar_path(state_path: &Path) -> PathBuf {
    state_path.with_extension("journal-origin.json")
}

fn staging_path(state_path: &Path) -> PathBuf {
    state_path.with_extension("journal-origin.tmp")
}

/// Strict validator for minted WebView2 profile folder names:
/// `journal-` followed by exactly 32 lowercase ASCII hex digits (40 chars total,
/// well under WebView2's 64-character cap, never `"Default"`, no separators or dots).
pub fn is_valid_profile_name(name: &str) -> bool {
    name.strip_prefix(PROFILE_PREFIX).is_some_and(|hex| {
        hex.len() == PROFILE_HEX_LEN
            && hex
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    })
}

fn parse_orphan_entry_name(file_name: &OsStr) -> Option<String> {
    let text = file_name.to_str()?;
    let without_removing = text.strip_suffix(REMOVING_SUFFIX).unwrap_or(text);
    let base = without_removing
        .strip_prefix(WEBVIEW2_PROFILE_DIR_PREFIX)
        .unwrap_or(without_removing);
    is_valid_profile_name(base).then(|| base.to_owned())
}

fn candidate_dir_names(profile_name: &str) -> [String; 2] {
    // Microsoft Edge WebView2 maps custom profile name `foo` to `EBWebView\WV2Profile_foo`.
    // Also sweep the bare name in case a runtime revision omits the prefix.
    [
        format!("{WEBVIEW2_PROFILE_DIR_PREFIX}{profile_name}"),
        profile_name.to_owned(),
    ]
}

fn mint_profile_name(avoid: &BTreeSet<String>) -> io::Result<String> {
    for _ in 0..8 {
        let id = crate::import_store::new_id()?;
        if id.len() < PROFILE_HEX_LEN {
            return Err(io::Error::other("short generated profile id"));
        }
        let candidate = format!("{PROFILE_PREFIX}{}", &id[..PROFILE_HEX_LEN]);
        if is_valid_profile_name(&candidate) && !avoid.contains(&candidate) {
            return Ok(candidate);
        }
    }
    Err(io::Error::other(
        "could not mint distinct journal profile name",
    ))
}

fn read_stored(state_path: &Path) -> io::Result<ReadOutcome> {
    let bytes = match fs::read(sidecar_path(state_path)) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(ReadOutcome::Missing),
        Err(error) => return Err(error),
    };
    let mut stored: Stored = match serde_json::from_slice(&bytes) {
        Ok(stored) => stored,
        Err(_) => return Ok(ReadOutcome::Corrupt),
    };
    if stored.schema != SCHEMA_VERSION {
        return Ok(ReadOutcome::Corrupt);
    }
    stored
        .pending_removals
        .retain(|name| is_valid_profile_name(name));
    if let Some(active) = stored.active.as_mut() {
        active.port = active.port.filter(|&port| port != 0);
        let valid_active = !active.binding.is_empty()
            && !active.instance_id.is_empty()
            && is_valid_profile_name(&active.profile_name)
            && !stored.pending_removals.contains(&active.profile_name);
        if !valid_active {
            stored.active = None;
        }
    }
    Ok(ReadOutcome::Valid(stored))
}

fn remove_file_if_exists(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn write_stored(state_path: &Path, stored: &Stored) -> io::Result<()> {
    let staged = staging_path(state_path);
    let destination = sidecar_path(state_path);
    if stored.active.is_none() && stored.pending_removals.is_empty() {
        remove_file_if_exists(&staged)?;
        remove_file_if_exists(&destination)?;
        return Ok(());
    }
    if let Some(parent) = destination.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let bytes = serde_json::to_vec(stored).map_err(io::Error::other)?;
    let write_result = (|| -> io::Result<()> {
        let mut file = File::create(&staged)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        Ok(())
    })();
    if let Err(error) = write_result {
        let _ = fs::remove_file(&staged);
        return Err(error);
    }
    if let Err(error) = publish_staged_file(&staged, &destination) {
        let _ = fs::remove_file(&staged);
        return Err(io::Error::other(error.to_string()));
    }
    #[cfg(not(windows))]
    sync_published_path(&destination)?;
    Ok(())
}

fn pairing_matches_on_disk(
    state_path: &Path,
    binding: &str,
    instance_id: &str,
) -> Result<bool, TransportError> {
    #[cfg(all(feature = "spl2", any(windows, test)))]
    if crate::credential::keyed::slot::has_prefix(state_path) {
        return crate::credential::keyed::slot::identity_locked(state_path)
            .map_err(|_| TransportError::CredentialMalformed)
            .map(|id| {
                id.is_some_and(|id| {
                    id.client_cert_sha256 == binding && id.instance_id == instance_id
                })
            });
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
    Ok(
        crate::ack::JournalIdentity::from_credential(&cred).client_cert_sha256 == binding
            && cred.instance_id == instance_id,
    )
}

/// Clear the active origin and enqueue its profile for deletion.
///
/// Caller MUST already hold `owner_state_write_guard()`. Called by `credential.rs`
/// only after `pairing.json` has been atomically published or archived so failed
/// saves preserve the live incumbent.
pub(crate) fn forget_locked(state_path: &Path) -> io::Result<()> {
    remove_file_if_exists(&staging_path(state_path))?;
    match read_stored(state_path)? {
        ReadOutcome::Missing => Ok(()),
        ReadOutcome::Corrupt => {
            tracing::warn!(
                target: "window",
                "corrupt journal origin sidecar removed during pairing transition"
            );
            remove_file_if_exists(&sidecar_path(state_path))
        }
        ReadOutcome::Valid(mut stored) => {
            if let Some(active) = stored.active.take() {
                if is_valid_profile_name(&active.profile_name) {
                    stored.pending_removals.insert(active.profile_name);
                }
                write_stored(state_path, &stored)
            } else if stored.pending_removals.is_empty() {
                remove_file_if_exists(&sidecar_path(state_path))
            } else {
                Ok(())
            }
        }
    }
}

/// Clear the active origin and enqueue its profile for deletion.
pub fn forget(state_path: &Path) -> io::Result<()> {
    let _guard = owner_state_write_guard();
    forget_locked(state_path)
}

/// Reconcile the sidecar against the settled pairing state on startup.
///
/// Pass `Some((binding, instance_id))` only when `pairing.json` holds a credential
/// with `retirement_intent.is_none()`. Pass `None` when cleanly unpaired or when a
/// retirement intent is present. Never call this when `pairing.json` failed to load.
pub fn reconcile_with_paired_state(
    state_path: &Path,
    active_pair: Option<(&str, &str)>,
) -> io::Result<()> {
    let _guard = owner_state_write_guard();
    reconcile_locked(state_path, active_pair)
}

#[cfg(all(feature = "spl2", any(windows, test)))]
pub fn reconcile_keyed(state_path: &Path) -> io::Result<()> {
    let _guard = owner_state_write_guard();
    let id = crate::credential::keyed::slot::identity_locked(state_path)
        .map_err(|_| io::Error::other("cannot inspect pairing"))?;
    reconcile_locked(
        state_path,
        id.as_ref()
            .map(|id| (id.client_cert_sha256.as_str(), id.instance_id.as_str())),
    )
}

fn reconcile_locked(state_path: &Path, active_pair: Option<(&str, &str)>) -> io::Result<()> {
    match read_stored(state_path)? {
        ReadOutcome::Missing => Ok(()),
        ReadOutcome::Corrupt => forget_locked(state_path),
        ReadOutcome::Valid(stored) => {
            if let Some(active) = stored.active.as_ref() {
                let matches = active_pair
                    == Some((active.binding.as_str(), active.instance_id.as_str()))
                    && is_valid_profile_name(&active.profile_name);
                if !matches {
                    return forget_locked(state_path);
                }
                Ok(())
            } else if stored.pending_removals.is_empty() {
                remove_file_if_exists(&sidecar_path(state_path))
            } else {
                Ok(())
            }
        }
    }
}

/// Ensure the active pairing has a persisted WebView2 profile name and return it
/// along with any remembered preferred loopback port.
///
/// Returns `Ok(None)` if `pairing.json` no longer matches `(binding, instance_id)`
/// or has an active `retirement_intent`.
pub fn prepare_for_open(
    state_path: &Path,
    binding: &str,
    instance_id: &str,
) -> Result<Option<PreparedOrigin>, TransportError> {
    let _guard = owner_state_write_guard();
    if !pairing_matches_on_disk(state_path, binding, instance_id)? {
        return Ok(None);
    }
    let mut pending_removals = BTreeSet::new();
    match read_stored(state_path)? {
        ReadOutcome::Missing => {}
        ReadOutcome::Corrupt => {
            tracing::warn!(
                target: "window",
                "replacing corrupt journal origin sidecar on open"
            );
        }
        ReadOutcome::Valid(stored) => {
            pending_removals = stored.pending_removals;
            if let Some(active) = stored.active {
                if active.binding == binding
                    && active.instance_id == instance_id
                    && is_valid_profile_name(&active.profile_name)
                    && !pending_removals.contains(&active.profile_name)
                {
                    return Ok(Some(PreparedOrigin {
                        profile_name: active.profile_name,
                        preferred_port: active.port.filter(|&port| port != 0),
                    }));
                }
                if is_valid_profile_name(&active.profile_name) {
                    pending_removals.insert(active.profile_name);
                }
            }
        }
    }
    let profile_name = mint_profile_name(&pending_removals)?;
    let stored = Stored {
        schema: SCHEMA_VERSION,
        active: Some(ActiveOrigin {
            binding: binding.to_owned(),
            instance_id: instance_id.to_owned(),
            profile_name: profile_name.clone(),
            port: None,
        }),
        pending_removals,
    };
    write_stored(state_path, &stored)?;
    Ok(Some(PreparedOrigin {
        profile_name,
        preferred_port: None,
    }))
}

/// Persist the bound loopback port for the active pairing if `pairing.json` and
/// the sidecar still refer to `(binding, instance_id)`.
pub fn record_port(
    state_path: &Path,
    binding: &str,
    instance_id: &str,
    port: u16,
) -> Result<bool, TransportError> {
    if port == 0 {
        return Ok(false);
    }
    let _guard = owner_state_write_guard();
    if !pairing_matches_on_disk(state_path, binding, instance_id)? {
        return Ok(false);
    }
    let ReadOutcome::Valid(mut stored) = read_stored(state_path)? else {
        return Ok(false);
    };
    let Some(active) = stored.active.as_mut() else {
        return Ok(false);
    };
    if active.binding != binding || active.instance_id != instance_id {
        return Ok(false);
    }
    if active.port == Some(port) {
        return Ok(true);
    }
    active.port = Some(port);
    write_stored(state_path, &stored)?;
    Ok(true)
}

/// Return whether `profile_name` is queued for deferred deletion.
pub fn is_pending_removal(state_path: &Path, profile_name: &str) -> bool {
    if !is_valid_profile_name(profile_name) {
        return false;
    }
    let _guard = owner_state_write_guard();
    matches!(
        read_stored(state_path),
        Ok(ReadOutcome::Valid(stored)) if stored.pending_removals.contains(profile_name)
    )
}

/// Return a snapshot of all valid profile names queued for deferred deletion.
pub fn pending_removals(state_path: &Path) -> BTreeSet<String> {
    let _guard = owner_state_write_guard();
    match read_stored(state_path) {
        Ok(ReadOutcome::Valid(stored)) => stored.pending_removals,
        _ => BTreeSet::new(),
    }
}

/// Decide whether closing a live journal window on `profile_name` should invoke
/// WebView2 profile deletion (`ICoreWebView2Profile8::Delete`).
///
/// Returns `true` when `profile_name` is explicitly in `pending_removals`, OR
/// when `pairing.json` is cleanly readable and the pairing is absent, retiring,
/// or no longer backed by `profile_name` (including after a corrupt sidecar was
/// removed during teardown). Never returns `true` for invalid names or `"Default"`,
/// or when `pairing.json` cannot be read unless already listed in `pending_removals`.
pub fn should_retire_live_profile(state_path: &Path, profile_name: &str) -> bool {
    if !is_valid_profile_name(profile_name) {
        return false;
    }
    let _guard = owner_state_write_guard();
    let stored = read_stored(state_path);
    if matches!(
        stored,
        Ok(ReadOutcome::Valid(ref s)) if s.pending_removals.contains(profile_name)
    ) {
        return true;
    }
    match PairedState::read_setup_metadata(state_path) {
        Err(_) => false,
        Ok(None) => true,
        Ok(Some(paired)) => {
            if paired.credential.is_none() || paired.retirement_intent.is_some() {
                return true;
            }
            match stored {
                Ok(ReadOutcome::Valid(s)) => !s
                    .active
                    .as_ref()
                    .is_some_and(|active| active.profile_name == profile_name),
                Ok(ReadOutcome::Missing | ReadOutcome::Corrupt) => true,
                Err(_) => false,
            }
        }
    }
}

/// Return the deduplicated WebView2 user data folder roots to sweep:
/// `WEBVIEW2_USER_DATA_FOLDER` (when set and non-empty) followed by `default_udf`
/// (which callers must source from Tauri's `app.path().app_local_data_dir()`).
pub fn effective_udf_roots(default_udf: &Path) -> Vec<PathBuf> {
    let env_override = std::env::var_os("WEBVIEW2_USER_DATA_FOLDER");
    effective_udf_roots_with_override(env_override.as_deref(), default_udf)
}

pub(crate) fn effective_udf_roots_with_override(
    override_env: Option<&OsStr>,
    default_udf: &Path,
) -> Vec<PathBuf> {
    let mut roots = Vec::with_capacity(2);
    if let Some(value) = override_env {
        if !value.is_empty() {
            roots.push(PathBuf::from(value));
        }
    }
    let duplicate = roots
        .iter()
        .any(|existing| paths_equal(existing, default_udf));
    if !duplicate && !default_udf.as_os_str().is_empty() {
        roots.push(default_udf.to_path_buf());
    }
    roots
}

fn paths_equal(a: &Path, b: &Path) -> bool {
    let trim = |path: &Path| -> String {
        let raw = path.to_string_lossy();
        let trimmed = raw.trim_end_matches(['/', '\\']);
        if trimmed.is_empty() {
            raw.into_owned()
        } else {
            trimmed.to_owned()
        }
    };
    let left = trim(a);
    let right = trim(b);
    #[cfg(windows)]
    {
        left.eq_ignore_ascii_case(&right)
    }
    #[cfg(not(windows))]
    {
        left == right
    }
}

trait FsOps {
    fn rename(&mut self, from: &Path, to: &Path) -> io::Result<()>;
    fn remove_dir_all(&mut self, path: &Path) -> io::Result<()>;
    fn remove_file(&mut self, path: &Path) -> io::Result<()>;
}

struct RealFsOps;

impl FsOps for RealFsOps {
    fn rename(&mut self, from: &Path, to: &Path) -> io::Result<()> {
        fs::rename(from, to)
    }
    fn remove_dir_all(&mut self, path: &Path) -> io::Result<()> {
        fs::remove_dir_all(path)
    }
    fn remove_file(&mut self, path: &Path) -> io::Result<()> {
        fs::remove_file(path)
    }
}

fn is_symlink_or_reparse(metadata: &fs::Metadata) -> bool {
    if metadata.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return true;
        }
    }
    false
}

fn candidate_containers(root: &Path) -> [PathBuf; 2] {
    [root.join("EBWebView"), root.to_path_buf()]
}

fn scan_orphan_profile_names(udf_roots: &[PathBuf]) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for root in udf_roots {
        for container in candidate_containers(root) {
            let Ok(entries) = fs::read_dir(&container) else {
                continue;
            };
            for entry in entries.flatten() {
                if let Some(name) = parse_orphan_entry_name(&entry.file_name()) {
                    found.insert(name);
                }
            }
        }
    }
    found
}

fn path_is_absent(path: &Path) -> bool {
    matches!(
        fs::symlink_metadata(path),
        Err(error) if error.kind() == io::ErrorKind::NotFound
    )
}

fn remove_profile_in_container(container: &Path, name: &str, ops: &mut dyn FsOps) -> bool {
    let dir = container.join(name);
    let removing = container.join(format!("{name}{REMOVING_SUFFIX}"));

    // Finish any previously interrupted `.removing` directory first.
    match fs::symlink_metadata(&removing) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => {
            tracing::warn!(
                target: "window",
                error = %error,
                "could not inspect staged journal profile removal"
            );
            return false;
        }
        Ok(metadata) => {
            if is_symlink_or_reparse(&metadata) {
                tracing::warn!(
                    target: "window",
                    "refusing to delete symlink or reparse point in staged journal profile"
                );
                return false;
            }
            let result = if metadata.is_dir() {
                ops.remove_dir_all(&removing)
            } else {
                ops.remove_file(&removing)
            };
            if let Err(error) = result {
                tracing::warn!(
                    target: "window",
                    error = %error,
                    "deferred removal of staged journal profile still busy"
                );
                return false;
            }
        }
    }

    match fs::symlink_metadata(&dir) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => {
            tracing::warn!(
                target: "window",
                error = %error,
                "could not inspect retired journal profile directory"
            );
            return false;
        }
        Ok(metadata) => {
            if is_symlink_or_reparse(&metadata) {
                tracing::warn!(
                    target: "window",
                    "refusing to delete symlink or reparse point for retired journal profile"
                );
                return false;
            }
            if metadata.is_dir() {
                // On NTFS, renaming a directory fails atomically if any file handle
                // inside it is held open, avoiding partial deletion while the shared
                // WebView2 browser process is alive.
                if let Err(error) = ops.rename(&dir, &removing) {
                    tracing::info!(
                        target: "window",
                        error = %error,
                        "retired journal profile directory is locked; keeping queued for retry"
                    );
                    return false;
                }
                if let Err(error) = ops.remove_dir_all(&removing) {
                    tracing::warn!(
                        target: "window",
                        error = %error,
                        "failed to remove staged journal profile directory; keeping queued"
                    );
                    return false;
                }
            } else if let Err(error) = ops.remove_file(&dir) {
                tracing::warn!(
                    target: "window",
                    error = %error,
                    "failed to remove retired journal profile entry; keeping queued"
                );
                return false;
            }
        }
    }

    path_is_absent(&dir) && path_is_absent(&removing)
}

/// Best-effort deletion of retired and orphaned `journal-<32hex>` profile folders.
///
/// Scans containers *before* locking so any profile created by a concurrent
/// [`prepare_for_open`] (which writes `active.profile_name` before WebView2 touches
/// disk) is observed as active and spared. Performs all filesystem mutations outside
/// `owner_state_write_guard()`, isolates failures per entry, and only drops a name
/// from `pending_removals` once all candidate paths are confirmed absent.
pub fn sweep_pending_under(
    state_path: &Path,
    udf_roots: &[PathBuf],
    live_profiles: &BTreeSet<String>,
) -> SweepReport {
    let mut ops = RealFsOps;
    sweep_pending_under_with(state_path, udf_roots, live_profiles, &mut ops, || {})
}

fn sweep_pending_under_with(
    state_path: &Path,
    udf_roots: &[PathBuf],
    live_profiles: &BTreeSet<String>,
    ops: &mut dyn FsOps,
    after_scan: impl FnOnce(),
) -> SweepReport {
    if udf_roots.is_empty() {
        return SweepReport::default();
    }
    let scanned_orphans = scan_orphan_profile_names(udf_roots);
    after_scan();

    let (targets, pairing_readable) = {
        let _guard = owner_state_write_guard();
        let pairing_readable = PairedState::read_setup_metadata(state_path).is_ok();
        let stored = match read_stored(state_path) {
            Ok(ReadOutcome::Valid(stored)) => Some(stored),
            _ => None,
        };
        let active_name = stored
            .as_ref()
            .and_then(|s| s.active.as_ref())
            .map(|a| a.profile_name.as_str());
        let mut targets = BTreeSet::new();
        if let Some(ref s) = stored {
            for name in &s.pending_removals {
                if is_valid_profile_name(name) && active_name != Some(name.as_str()) {
                    targets.insert(name.clone());
                }
            }
        }
        if pairing_readable {
            for name in scanned_orphans {
                if active_name != Some(name.as_str()) {
                    targets.insert(name);
                }
            }
        }
        for live in live_profiles {
            targets.remove(live);
        }
        (targets, pairing_readable)
    };

    if targets.is_empty() {
        return SweepReport::default();
    }

    let mut report = SweepReport::default();
    for name in targets {
        if !is_valid_profile_name(&name) || live_profiles.contains(&name) {
            continue;
        }
        let mut all_absent = true;
        let dir_names = candidate_dir_names(&name);
        for root in udf_roots {
            for container in candidate_containers(root) {
                for dir_name in &dir_names {
                    if !remove_profile_in_container(&container, dir_name, ops) {
                        all_absent = false;
                    }
                }
            }
        }
        if all_absent {
            report.removed.insert(name);
        } else {
            report.retained.insert(name);
        }
    }

    let _guard = owner_state_write_guard();
    let mut stored = match read_stored(state_path) {
        Ok(ReadOutcome::Valid(stored)) => stored,
        Ok(ReadOutcome::Missing) => {
            if report.retained.is_empty() || !pairing_readable {
                return report;
            }
            Stored {
                schema: SCHEMA_VERSION,
                active: None,
                pending_removals: BTreeSet::new(),
            }
        }
        Ok(ReadOutcome::Corrupt) | Err(_) => return report,
    };

    let active_name = stored
        .active
        .as_ref()
        .map(|active| active.profile_name.clone());
    let mut changed = false;
    for removed in &report.removed {
        if stored.pending_removals.remove(removed) {
            changed = true;
        }
    }
    if pairing_readable {
        for retained in &report.retained {
            if active_name.as_deref() != Some(retained.as_str())
                && is_valid_profile_name(retained)
                && stored.pending_removals.insert(retained.clone())
            {
                changed = true;
            }
        }
    }
    if changed {
        if let Err(error) = write_stored(state_path, &stored) {
            tracing::warn!(
                target: "window",
                error = %error,
                "failed to persist updated journal origin pending removals"
            );
        }
    }

    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ack::JournalIdentity;
    use crate::credential::{
        pairing_generation, CasKey, Credential, EndpointAddr, PairedState, RetirementIntent,
        RetirementPhase, SetupActivation, FS_FAIL_POINT,
    };
    use tempfile::TempDir;

    fn make_credential(instance_id: &str, seed_label: &str) -> Credential {
        let key = rcgen::KeyPair::generate().expect("keypair");
        let mut params = rcgen::CertificateParams::new(vec![format!("{seed_label}.local")])
            .expect("cert params");
        params.distinguished_name = rcgen::DistinguishedName::new();
        let cert = params.self_signed(&key).expect("self signed");
        Credential {
            client_key_pem: key.serialize_pem(),
            client_cert_pem: cert.pem(),
            ca_chain_pem: vec![cert.pem()],
            ca_fp_prefix: vec![1, 2, 3, 4],
            instance_id: instance_id.to_owned(),
            home_label: format!("Home-{seed_label}"),
            endpoints: vec![EndpointAddr {
                host: "127.0.0.1".into(),
                port: 8443,
            }],
            relay_origin: None,
            device_token: None,
            device_token_expires_at: None,
        }
    }

    fn save_paired(state_path: &Path, cred: Credential) -> (String, String) {
        let binding = JournalIdentity::from_credential(&cred).client_cert_sha256;
        let instance_id = cred.instance_id.clone();
        PairedState {
            credential: Some(cred),
            ..Default::default()
        }
        .save(state_path)
        .expect("save paired state");
        (binding, instance_id)
    }

    fn create_profile_dir(udf: &Path, name: &str) -> PathBuf {
        let dir = udf
            .join("EBWebView")
            .join(format!("{WEBVIEW2_PROFILE_DIR_PREFIX}{name}"));
        fs::create_dir_all(&dir).expect("create profile dir");
        fs::write(dir.join("Local Storage.dat"), b"payload").expect("write profile file");
        dir
    }

    #[test]
    fn profile_name_validation_accepts_only_canonical_journal_hex_names() {
        assert!(is_valid_profile_name(
            "journal-0123456789abcdef0123456789abcdef"
        ));
        for bad in [
            "Default",
            "default",
            "",
            "journal-",
            "journal-0123456789abcdef",
            "journal-0123456789abcdef0123456789abcde00",
            "journal-0123456789ABCDEF0123456789ABCDEF",
            "journal-0123456789abcdef0123456789abcdeg",
            "../journal-0123456789abcdef0123456789abcdef",
            "journal-0123456789abcdef0123456789abcdef.",
            "journal-0123456789abcdef0123456789abcdef ",
            "journal-0123456789abcdef0123456789abcdef/sub",
            "journal-0123456789abcdef0123456789abcdef\\sub",
        ] {
            assert!(!is_valid_profile_name(bad), "should reject {bad:?}");
        }
    }

    #[test]
    fn effective_udf_roots_deduplicates_and_ignores_empty_override() {
        let default = PathBuf::from("/tmp/app.solstone.windows");
        assert_eq!(
            effective_udf_roots_with_override(None, &default),
            vec![default.clone()]
        );
        assert_eq!(
            effective_udf_roots_with_override(Some(OsStr::new("")), &default),
            vec![default.clone()]
        );
        assert_eq!(
            effective_udf_roots_with_override(
                Some(OsStr::new("/tmp/app.solstone.windows/")),
                &default
            ),
            vec![PathBuf::from("/tmp/app.solstone.windows/")]
        );
        let custom = PathBuf::from("/tmp/harness-udf");
        assert_eq!(
            effective_udf_roots_with_override(Some(custom.as_os_str()), &default),
            vec![custom, default]
        );
    }

    #[test]
    fn origin_and_port_persist_across_restarts_and_ordinary_mutations() {
        let tmp = TempDir::new().unwrap();
        let state_path = tmp.path().join("pairing.json");
        let cred = make_credential("inst-a", "a");
        let owner_gen = pairing_generation(&cred.client_cert_pem);
        let binding = JournalIdentity::from_credential(&cred).client_cert_sha256;
        let handoff = "11111111-1111-4111-8111-111111111111".to_owned();
        PairedState {
            credential: Some(cred),
            setup_activation: Some(SetupActivation {
                handoff_id: handoff.clone(),
                binding: binding.clone(),
            }),
            ..Default::default()
        }
        .save(&state_path)
        .unwrap();

        let first = prepare_for_open(&state_path, &binding, "inst-a")
            .unwrap()
            .expect("prepared");
        assert!(is_valid_profile_name(&first.profile_name));
        assert_eq!(first.preferred_port, None);
        assert!(record_port(&state_path, &binding, "inst-a", 49152).unwrap());

        // Ordinary mutations preserve active profile and port.
        let cas = CasKey {
            pairing_generation: owner_gen,
            access_mutation_generation: 0,
        };
        PairedState::mutate(&state_path, cas, |credential| {
            credential.relay_origin = Some("https://relay.example".into());
            Ok(())
        })
        .unwrap();
        PairedState::mark_setup_browser_opened(&state_path, &binding).unwrap();
        PairedState::retire_setup_handoff(&state_path, "22222222-2222-4222-8222-222222222222")
            .unwrap();

        let second = prepare_for_open(&state_path, &binding, "inst-a")
            .unwrap()
            .expect("still active");
        assert_eq!(second.profile_name, first.profile_name);
        assert_eq!(second.preferred_port, Some(49152));
        assert!(pending_removals(&state_path).is_empty());
        assert!(!should_retire_live_profile(
            &state_path,
            &first.profile_name
        ));
    }

    #[test]
    fn failed_pre_rename_save_preserves_live_incumbent_origin() {
        let tmp = TempDir::new().unwrap();
        let state_path = tmp.path().join("pairing.json");
        let (binding_a, inst_a) = save_paired(&state_path, make_credential("inst-a", "a"));
        let origin_a = prepare_for_open(&state_path, &binding_a, &inst_a)
            .unwrap()
            .unwrap();
        assert!(record_port(&state_path, &binding_a, &inst_a, 50123).unwrap());

        FS_FAIL_POINT.with(|f| f.set(1));
        let save_err = PairedState {
            credential: Some(make_credential("inst-b", "b")),
            ..Default::default()
        }
        .save(&state_path);
        FS_FAIL_POINT.with(|f| f.set(0));
        assert!(save_err.is_err());

        let after = prepare_for_open(&state_path, &binding_a, &inst_a)
            .unwrap()
            .unwrap();
        assert_eq!(after.profile_name, origin_a.profile_name);
        assert_eq!(after.preferred_port, Some(50123));
        assert!(pending_removals(&state_path).is_empty());
    }

    #[test]
    fn every_teardown_and_repair_transition_clears_port_and_queues_old_profile() {
        let tmp = TempDir::new().unwrap();
        let state_path = tmp.path().join("pairing.json");

        // 1. Direct re-pair with new credential to different instance_id.
        let (b1, i1) = save_paired(&state_path, make_credential("inst-1", "1"));
        let p1 = prepare_for_open(&state_path, &b1, &i1).unwrap().unwrap();
        assert!(record_port(&state_path, &b1, &i1, 41001).unwrap());

        let (b2, i2) = save_paired(&state_path, make_credential("inst-2", "2"));
        assert!(is_pending_removal(&state_path, &p1.profile_name));
        let p2 = prepare_for_open(&state_path, &b2, &i2).unwrap().unwrap();
        assert_ne!(p2.profile_name, p1.profile_name);
        assert_eq!(p2.preferred_port, None);
        assert!(record_port(&state_path, &b2, &i2, 41002).unwrap());

        // 2. Direct re-pair with new credential to the SAME instance_id.
        let (b3, i3) = save_paired(&state_path, make_credential("inst-2", "3"));
        assert_ne!(b3, b2);
        assert!(is_pending_removal(&state_path, &p2.profile_name));
        let p3 = prepare_for_open(&state_path, &b3, &i3).unwrap().unwrap();
        assert_ne!(p3.profile_name, p2.profile_name);
        assert_eq!(p3.preferred_port, None);
        assert!(record_port(&state_path, &b3, &i3, 41003).unwrap());

        // 3. Identity rewrite keeping the SAME client_cert_pem (!same_instance).
        let mut rewritten = PairedState::load(&state_path).unwrap();
        rewritten.credential.as_mut().unwrap().instance_id = "inst-2-rewritten".into();
        rewritten.save(&state_path).unwrap();
        assert!(is_pending_removal(&state_path, &p3.profile_name));
        let p4 = prepare_for_open(&state_path, &b3, "inst-2-rewritten")
            .unwrap()
            .unwrap();
        assert_ne!(p4.profile_name, p3.profile_name);
        assert_eq!(p4.preferred_port, None);
        assert!(record_port(&state_path, &b3, "inst-2-rewritten", 41004).unwrap());

        // 4. Rejection intent (retirement_intent.is_some()) while credential still present.
        let mut retiring = PairedState::load(&state_path).unwrap();
        let cred_clone = retiring.credential.clone().unwrap();
        let owner_generation = pairing_generation(&cred_clone.client_cert_pem);
        retiring.retirement_intent = Some(RetirementIntent {
            schema: 1,
            operation_id: "op-1".into(),
            phase: RetirementPhase::Prepared,
            owner_generation,
            access_mutation_generation: retiring.access_mutation_generation,
            client_id: "cid-3".into(),
            credential: cred_clone,
        });
        retiring.save(&state_path).unwrap();
        assert!(is_pending_removal(&state_path, &p4.profile_name));
        assert!(prepare_for_open(&state_path, &b3, "inst-2-rewritten")
            .unwrap()
            .is_none());

        // 5. Unpair (Some -> None).
        let (b5, i5) = save_paired(&state_path, make_credential("inst-5", "5"));
        let p5 = prepare_for_open(&state_path, &b5, &i5).unwrap().unwrap();
        assert!(record_port(&state_path, &b5, &i5, 41005).unwrap());
        PairedState::default().save(&state_path).unwrap();
        assert!(is_pending_removal(&state_path, &p5.profile_name));
        assert!(prepare_for_open(&state_path, &b5, &i5).unwrap().is_none());

        // 6. Orphaned sidecar on fresh save (previous.is_none()).
        let (b6, i6) = save_paired(&state_path, make_credential("inst-6", "6"));
        let p6 = prepare_for_open(&state_path, &b6, &i6).unwrap().unwrap();
        fs::remove_file(&state_path).unwrap();
        let _ = save_paired(&state_path, make_credential("inst-7", "7"));
        assert!(is_pending_removal(&state_path, &p6.profile_name));

        // All prior profiles stayed accumulated in pending_removals without loss.
        let pending = pending_removals(&state_path);
        for old in [p1, p2, p3, p4, p5, p6] {
            assert!(pending.contains(&old.profile_name));
        }
    }

    #[test]
    fn reconcile_external_swap_and_corrupt_sidecar_behave_safely() {
        let tmp = TempDir::new().unwrap();
        let state_path = tmp.path().join("pairing.json");
        let (b1, i1) = save_paired(&state_path, make_credential("inst-a", "a"));
        let p1 = prepare_for_open(&state_path, &b1, &i1).unwrap().unwrap();
        assert!(record_port(&state_path, &b1, &i1, 52000).unwrap());

        // External pairing.json swap bypassing save_inner: prepare_for_open detects mismatch.
        let cred_b = make_credential("inst-b", "b");
        let b2 = JournalIdentity::from_credential(&cred_b).client_cert_sha256;
        let other_path = tmp.path().join("other.json");
        PairedState {
            credential: Some(cred_b),
            ..Default::default()
        }
        .save(&other_path)
        .unwrap();
        fs::rename(&other_path, &state_path).unwrap();

        let p2 = prepare_for_open(&state_path, &b2, "inst-b")
            .unwrap()
            .unwrap();
        assert_ne!(p2.profile_name, p1.profile_name);
        assert_eq!(p2.preferred_port, None);
        assert!(is_pending_removal(&state_path, &p1.profile_name));

        // reconcile_with_paired_state(None) clears p2 and preserves p1.
        reconcile_with_paired_state(&state_path, None).unwrap();
        assert!(is_pending_removal(&state_path, &p1.profile_name));
        assert!(is_pending_removal(&state_path, &p2.profile_name));

        // Corrupt sidecar does not brick PairedState::save, and should_retire_live_profile
        // still returns true while pairing.json is cleanly readable.
        fs::write(sidecar_path(&state_path), b"{not valid json").unwrap();
        assert!(should_retire_live_profile(&state_path, &p2.profile_name));
        assert!(!should_retire_live_profile(&state_path, "Default"));
        let _ = save_paired(&state_path, make_credential("inst-c", "c"));
        assert!(!sidecar_path(&state_path).exists());
        assert!(should_retire_live_profile(&state_path, &p2.profile_name));

        // Malformed pairing.json keeps should_retire_live_profile false unless explicitly pending.
        fs::write(&state_path, b"{corrupt pairing").unwrap();
        assert!(!should_retire_live_profile(&state_path, &p2.profile_name));
    }

    struct FailingRenameOps {
        blocked: String,
    }

    impl FsOps for FailingRenameOps {
        fn rename(&mut self, from: &Path, to: &Path) -> io::Result<()> {
            let blocked_prefixed = format!("{WEBVIEW2_PROFILE_DIR_PREFIX}{}", self.blocked);
            if matches!(
                from.file_name().and_then(OsStr::to_str),
                Some(name) if name == self.blocked || name == blocked_prefixed
            ) {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "simulated open handle",
                ));
            }
            fs::rename(from, to)
        }
        fn remove_dir_all(&mut self, path: &Path) -> io::Result<()> {
            fs::remove_dir_all(path)
        }
        fn remove_file(&mut self, path: &Path) -> io::Result<()> {
            fs::remove_file(path)
        }
    }

    #[test]
    fn sweep_isolates_locked_entries_preserves_concurrent_forgets_and_spares_default_and_live() {
        let tmp = TempDir::new().unwrap();
        let state_path = tmp.path().join("pairing.json");
        let udf = tmp.path().join("app.solstone.windows");

        // Create Default profile and sibling file that must never be touched.
        let default_dir = udf.join("EBWebView").join("Default");
        fs::create_dir_all(&default_dir).unwrap();
        fs::write(default_dir.join("Preferences"), b"settings").unwrap();
        fs::write(udf.join("EBWebView").join("Local State"), b"state").unwrap();

        let (b1, i1) = save_paired(&state_path, make_credential("inst-1", "1"));
        let p1 = prepare_for_open(&state_path, &b1, &i1).unwrap().unwrap();
        let dir1 = create_profile_dir(&udf, &p1.profile_name);

        let (b2, i2) = save_paired(&state_path, make_credential("inst-2", "2"));
        let p2 = prepare_for_open(&state_path, &b2, &i2).unwrap().unwrap();
        let dir2 = create_profile_dir(&udf, &p2.profile_name);

        let (b3, i3) = save_paired(&state_path, make_credential("inst-3", "3"));
        let p3 = prepare_for_open(&state_path, &b3, &i3).unwrap().unwrap();
        let dir3 = create_profile_dir(&udf, &p3.profile_name);

        // Also create a leftover `.removing` dir for p2 (WV2Profile_-prefixed) and a bare-name twin.
        let leftover = udf.join("EBWebView").join(format!(
            "{WEBVIEW2_PROFILE_DIR_PREFIX}{}.removing",
            p2.profile_name
        ));
        fs::create_dir_all(&leftover).unwrap();
        fs::write(leftover.join("stale"), b"1").unwrap();
        let bare_twin = udf.join("EBWebView").join(&p2.profile_name);
        fs::create_dir_all(&bare_twin).unwrap();
        fs::write(bare_twin.join("bare"), b"1").unwrap();

        // Unpair so p1, p2, p3 are all pending; mark p3 as still live in-process.
        PairedState::default().save(&state_path).unwrap();
        let mut live = BTreeSet::new();
        live.insert(p3.profile_name.clone());

        // Block rename on p1 only: p1 stays intact (no partial delete), p2 and its
        // `.removing` twin are removed, p3 is spared because it is live.
        let mut ops = FailingRenameOps {
            blocked: p1.profile_name.clone(),
        };
        let roots = vec![udf.clone()];
        let first = sweep_pending_under_with(&state_path, &roots, &live, &mut ops, || {});
        assert!(first.retained.contains(&p1.profile_name));
        assert!(first.removed.contains(&p2.profile_name));
        assert!(dir1.join("Local Storage.dat").exists());
        assert!(!dir2.exists());
        assert!(!leftover.exists());
        assert!(!bare_twin.exists());
        assert!(dir3.exists());
        assert!(is_pending_removal(&state_path, &p1.profile_name));
        assert!(!is_pending_removal(&state_path, &p2.profile_name));
        assert!(is_pending_removal(&state_path, &p3.profile_name));

        // Re-pair and forget p4 concurrently while sweeping p1 to verify concurrent forget survives.
        let (b4, i4) = save_paired(&state_path, make_credential("inst-4", "4"));
        let p4 = prepare_for_open(&state_path, &b4, &i4).unwrap().unwrap();
        let dir4 = create_profile_dir(&udf, &p4.profile_name);
        live.clear();

        struct ConcurrentForgetOps<'a> {
            state_path: &'a Path,
            triggered: bool,
        }
        impl FsOps for ConcurrentForgetOps<'_> {
            fn rename(&mut self, from: &Path, to: &Path) -> io::Result<()> {
                if !self.triggered {
                    self.triggered = true;
                    forget(self.state_path).unwrap();
                }
                fs::rename(from, to)
            }
            fn remove_dir_all(&mut self, path: &Path) -> io::Result<()> {
                fs::remove_dir_all(path)
            }
            fn remove_file(&mut self, path: &Path) -> io::Result<()> {
                fs::remove_file(path)
            }
        }
        let mut concurrent = ConcurrentForgetOps {
            state_path: &state_path,
            triggered: false,
        };
        let second = sweep_pending_under_with(&state_path, &roots, &live, &mut concurrent, || {});
        assert!(second.removed.contains(&p1.profile_name));
        assert!(second.removed.contains(&p3.profile_name));
        assert!(!dir1.exists());
        assert!(!dir3.exists());
        assert!(is_pending_removal(&state_path, &p4.profile_name));
        assert!(dir4.exists());

        // Final sweep removes p4 and deletes the empty sidecar file.
        let third = sweep_pending_under(&state_path, &roots, &live);
        assert!(third.removed.contains(&p4.profile_name));
        assert!(!dir4.exists());
        assert!(!sidecar_path(&state_path).exists());

        // Default profile and Local State remain untouched.
        assert_eq!(
            fs::read(default_dir.join("Preferences")).unwrap(),
            b"settings"
        );
        assert_eq!(
            fs::read(udf.join("EBWebView").join("Local State")).unwrap(),
            b"state"
        );
    }

    #[test]
    fn orphan_scan_spares_concurrently_activated_profile_and_malformed_pairing() {
        let tmp = TempDir::new().unwrap();
        let state_path = tmp.path().join("pairing.json");
        let udf = tmp.path().join("app.solstone.windows");
        let roots = vec![udf.clone()];
        let live = BTreeSet::new();

        let orphan = "journal-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let orphan_dir = create_profile_dir(&udf, orphan);

        // Malformed pairing.json spares orphan directories.
        fs::write(&state_path, b"{broken").unwrap();
        let skipped = sweep_pending_under(&state_path, &roots, &live);
        assert!(skipped.removed.is_empty());
        assert!(orphan_dir.exists());

        // If `after_scan` activates the same profile name before lock acquisition,
        // monotonicity spares it.
        fs::remove_file(&state_path).unwrap();
        let (binding, inst) = save_paired(&state_path, make_credential("inst-m", "m"));
        let mut ops = RealFsOps;
        let raced = sweep_pending_under_with(&state_path, &roots, &live, &mut ops, || {
            let stored = Stored {
                schema: SCHEMA_VERSION,
                active: Some(ActiveOrigin {
                    binding: binding.clone(),
                    instance_id: inst.clone(),
                    profile_name: orphan.to_owned(),
                    port: None,
                }),
                pending_removals: BTreeSet::new(),
            };
            write_stored(&state_path, &stored).unwrap();
        });
        assert!(raced.removed.is_empty());
        assert!(orphan_dir.exists());

        // Once unpaired (cleanly readable), the orphan is removed.
        PairedState::default().save(&state_path).unwrap();
        let cleaned = sweep_pending_under(&state_path, &roots, &live);
        assert!(cleaned.removed.contains(orphan));
        assert!(!orphan_dir.exists());
    }

    #[cfg(unix)]
    #[test]
    fn sweep_refuses_symlinks_without_touching_target() {
        let tmp = TempDir::new().unwrap();
        let state_path = tmp.path().join("pairing.json");
        let udf = tmp.path().join("app.solstone.windows");
        let outside = tmp.path().join("outside-secret");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("keep.txt"), b"important").unwrap();

        let link_name = "journal-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        let eb = udf.join("EBWebView");
        fs::create_dir_all(&eb).unwrap();
        std::os::unix::fs::symlink(
            &outside,
            eb.join(format!("{WEBVIEW2_PROFILE_DIR_PREFIX}{link_name}")),
        )
        .unwrap();

        let unlocked_name = "journal-cccccccccccccccccccccccccccccccc";
        let unlocked_dir = create_profile_dir(&udf, unlocked_name);

        let report = sweep_pending_under(&state_path, &[udf], &BTreeSet::new());
        assert!(report.retained.contains(link_name));
        assert!(report.removed.contains(unlocked_name));
        assert!(!unlocked_dir.exists());
        assert_eq!(fs::read(outside.join("keep.txt")).unwrap(), b"important");
    }

    #[cfg(windows)]
    #[test]
    fn sweep_retries_after_real_windows_exclusive_file_lock_releases() {
        use std::os::windows::fs::OpenOptionsExt;

        let tmp = TempDir::new().unwrap();
        let state_path = tmp.path().join("pairing.json");
        let udf = tmp.path().join("app.solstone.windows");
        let (b1, i1) = save_paired(&state_path, make_credential("inst-win", "win"));
        let p1 = prepare_for_open(&state_path, &b1, &i1).unwrap().unwrap();
        let dir1 = create_profile_dir(&udf, &p1.profile_name);
        let locked_file = dir1.join("LOCK");
        let handle = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .share_mode(0)
            .open(&locked_file)
            .expect("open exclusive file");

        PairedState::default().save(&state_path).unwrap();
        let roots = vec![udf];
        let live = BTreeSet::new();

        // While the file handle is open, NTFS rename fails atomically with no partial delete.
        let blocked = sweep_pending_under(&state_path, &roots, &live);
        assert!(blocked.retained.contains(&p1.profile_name));
        assert!(dir1.join("Local Storage.dat").exists());
        assert!(is_pending_removal(&state_path, &p1.profile_name));

        drop(handle);
        let cleared = sweep_pending_under(&state_path, &roots, &live);
        assert!(cleared.removed.contains(&p1.profile_name));
        assert!(!dir1.exists());
        assert!(!sidecar_path(&state_path).exists());
    }
}
