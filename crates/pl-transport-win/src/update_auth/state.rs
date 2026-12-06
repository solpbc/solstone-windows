// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Durable, fail-closed monotone state for `solpbc-update-auth/1`.
//!
//! Layout under `<state_root>/update-auth/` (`0700` dirs, `0600` files on Unix):
//! - `update-auth.lock`: persistent advisory lock file (never unlinked).
//! - `state.json`: versioned state written via temp + `sync_all` + rename.
//! - `cache/trust.cbor`: last authenticated trust bundle (re-verified on load).
//! - `cache/<product>-<lane>-offer.cose`: last authenticated offer (re-verified).
//! - `staged/<FileName>.offer.cose`: authenticated offer bound to a staged package.
//!
//! Locking rule: `update-auth.lock` is held strictly for short read or
//! load-merge-write cycles, never across network I/O or helper subprocesses.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::profile::{
    authenticate_bundle_with_policy_bytes, check_policy_freshness, hex, is_symlink_or_reparse,
    kid_of, read_bounded_regular_file, refuse, sha256, unhex, Offer, Policy, Refusal, Root,
    MAX_BUNDLE_BYTES, MAX_OFFER_BYTES, PUBLIC_KEY_LEN, R,
};

pub const AUTH_DIR_NAME: &str = "update-auth";
pub const STATE_FILENAME: &str = "state.json";
pub const LOCK_FILENAME: &str = "update-auth.lock";
pub const CACHE_DIR_NAME: &str = "cache";
pub const STAGED_DIR_NAME: &str = "staged";
pub const STATE_SCHEMA_VERSION: u64 = 1;
const MAX_STATE_BYTES: usize = 512 * 1024;

#[cfg(windows)]
const WINDOWS_RENAME_RETRIES: usize = 3;
#[cfg(windows)]
const WINDOWS_RENAME_RETRY_MS: u64 = 50;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseFloor {
    pub coordinate: String,
    pub version: [u64; 3],
    pub revision: u64,
    pub journal_version: [u64; 3],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desktop_version: Option<[u64; 3]>,
    pub offer_sha256: String,
    pub offer_sequence: u64,
}

impl ReleaseFloor {
    #[must_use]
    pub fn key(&self) -> ([u64; 3], u64) {
        (self.version, self.revision)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaneState {
    pub highest_offer_sequence: u64,
    pub highest_offer_sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub highest_advisory_sequence: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub highest_advisory_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted_release: Option<ReleaseFloor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installed_release: Option<ReleaseFloor>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedState {
    pub v: u64,
    pub root_generation: u64,
    pub root_kid: String,
    pub root_public_key_hex: String,
    pub policy_generation: u64,
    pub policy_sha256: String,
    #[serde(default)]
    pub lanes: BTreeMap<String, LaneState>,
}

impl PersistedState {
    fn from_root(root: &Root) -> Self {
        Self {
            v: STATE_SCHEMA_VERSION,
            root_generation: root.generation,
            root_kid: hex(&root.kid),
            root_public_key_hex: hex(&root.public_key),
            policy_generation: 0,
            policy_sha256: String::new(),
            lanes: BTreeMap::new(),
        }
    }

    pub fn trusted_root(&self, pin: &Root) -> R<Root> {
        let pub_bytes = unhex(&self.root_public_key_hex).ok_or_else(|| Refusal {
            code: "pq-state-corrupt",
            detail: "persisted root public key is malformed".to_owned(),
        })?;
        let root = Root::new(self.root_generation, pub_bytes).map_err(|_| Refusal {
            code: "pq-state-corrupt",
            detail: "persisted root public key has invalid length or generation".to_owned(),
        })?;
        if hex(&root.kid) != self.root_kid {
            return refuse(
                "pq-state-corrupt",
                "persisted root kid does not match root public key",
            );
        }
        if root.generation == pin.generation && root.kid != pin.kid {
            return refuse(
                "pq-state-corrupt",
                "persisted generation-1 root does not match compiled root pin",
            );
        }
        if root.generation < pin.generation {
            return refuse(
                "pq-state-corrupt",
                "persisted root generation is below compiled root pin",
            );
        }
        Ok(root)
    }

    fn validate(&self, pin: &Root) -> R<()> {
        if self.v != STATE_SCHEMA_VERSION {
            return refuse("pq-state-corrupt", "unsupported update-auth state version");
        }
        let _ = self.trusted_root(pin)?;
        if self.policy_generation > 0 && !is_hex64(&self.policy_sha256) {
            return refuse("pq-state-corrupt", "persisted policy digest is malformed");
        }
        if self.policy_generation == 0 && !self.policy_sha256.is_empty() {
            return refuse(
                "pq-state-corrupt",
                "unexpected policy digest at generation 0",
            );
        }
        for lane in self.lanes.values() {
            if lane.highest_offer_sequence > 0 && !is_hex64(&lane.highest_offer_sha256) {
                return refuse("pq-state-corrupt", "persisted offer digest is malformed");
            }
            if lane.highest_offer_sequence == 0 && !lane.highest_offer_sha256.is_empty() {
                return refuse("pq-state-corrupt", "unexpected offer digest at sequence 0");
            }
            match (
                lane.highest_advisory_sequence,
                lane.highest_advisory_sha256.as_deref(),
            ) {
                (None, None) => {}
                (Some(seq), Some(digest)) if seq >= 1 && is_hex64(digest) => {}
                _ => {
                    return refuse(
                        "pq-state-corrupt",
                        "persisted advisory watermark is malformed",
                    );
                }
            }
        }
        Ok(())
    }

    #[must_use]
    pub fn lane_state(&self, product: &str, lane: &str) -> Option<&LaneState> {
        self.lanes.get(&lane_key(product, lane))
    }
}

/// Persisted state and cached trust bundle loaded under a single shared lock,
/// cryptographically authenticated from the root pin and matched against
/// `state.json` equality before evaluating expiry.
#[derive(Debug, Clone)]
pub struct AuthenticatedCachedTrust {
    pub state: PersistedState,
    pub root: Root,
    pub policy: Policy,
    pub policy_bytes: Vec<u8>,
}

#[must_use]
pub fn lane_key(product: &str, lane: &str) -> String {
    format!("{product}/{lane}")
}

#[must_use]
pub fn auth_dir(data_dir: &Path) -> PathBuf {
    data_dir.join(AUTH_DIR_NAME)
}

#[must_use]
pub fn state_path(data_dir: &Path) -> PathBuf {
    auth_dir(data_dir).join(STATE_FILENAME)
}

#[must_use]
pub fn cached_trust_path(data_dir: &Path) -> PathBuf {
    auth_dir(data_dir).join(CACHE_DIR_NAME).join("trust.cbor")
}

#[must_use]
pub fn cached_offer_path(data_dir: &Path, product: &str, lane: &str) -> PathBuf {
    auth_dir(data_dir)
        .join(CACHE_DIR_NAME)
        .join(format!("{product}-{lane}-offer.cose"))
}

#[must_use]
pub fn staged_dir(data_dir: &Path) -> PathBuf {
    auth_dir(data_dir).join(STAGED_DIR_NAME)
}

pub fn staged_offer_path(data_dir: &Path, file_name: &str) -> R<PathBuf> {
    observer_update::admission::check_plain_filename(file_name).map_err(|e| Refusal {
        code: "target-path",
        detail: e.to_owned(),
    })?;
    Ok(staged_dir(data_dir).join(format!("{file_name}.offer.cose")))
}

fn is_hex64(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode))
}

#[cfg(not(unix))]
fn set_mode(_path: &Path, _mode: u32) -> std::io::Result<()> {
    Ok(())
}

fn check_existing_dir_not_symlink(path: &Path) -> R<bool> {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            if is_symlink_or_reparse(&meta) || !meta.file_type().is_dir() {
                return refuse(
                    "pq-state-corrupt",
                    format!("{} is a symlink or not a directory", path.display()),
                );
            }
            Ok(true)
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(_) => refuse(
            "pq-state-corrupt",
            format!("cannot inspect {}", path.display()),
        ),
    }
}

fn sync_dir_path(dir: &Path) -> R<()> {
    #[cfg(unix)]
    {
        File::open(dir)
            .and_then(|d| d.sync_all())
            .map_err(|_| Refusal {
                code: "pq-state-io",
                detail: format!("cannot sync directory {}", dir.display()),
            })?;
    }
    #[cfg(not(unix))]
    {
        let _ = dir;
    }
    Ok(())
}

fn ensure_private_dir(path: &Path) -> R<()> {
    if !check_existing_dir_not_symlink(path)? {
        fs::create_dir_all(path).map_err(|_| Refusal {
            code: "pq-state-io",
            detail: format!("cannot create {}", path.display()),
        })?;
        check_existing_dir_not_symlink(path)?;
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                sync_dir_path(parent)?;
            }
        }
    }
    set_mode(path, 0o700).map_err(|_| Refusal {
        code: "pq-state-io",
        detail: format!("cannot set permissions on {}", path.display()),
    })?;
    Ok(())
}

fn check_regular_if_exists(path: &Path) -> R<bool> {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            if is_symlink_or_reparse(&meta) || !meta.file_type().is_file() {
                return refuse(
                    "pq-state-corrupt",
                    format!("{} is a symlink or not a regular file", path.display()),
                );
            }
            Ok(true)
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(_) => refuse(
            "pq-state-corrupt",
            format!("cannot inspect {}", path.display()),
        ),
    }
}

fn open_lock_file_for_write(data_dir: &Path) -> R<File> {
    if !check_existing_dir_not_symlink(data_dir)? {
        fs::create_dir_all(data_dir).map_err(|_| Refusal {
            code: "pq-state-io",
            detail: format!("cannot create {}", data_dir.display()),
        })?;
        check_existing_dir_not_symlink(data_dir)?;
    }
    let dir = auth_dir(data_dir);
    ensure_private_dir(&dir)?;
    let lock_path = dir.join(LOCK_FILENAME);
    let _ = check_regular_if_exists(&lock_path)?;
    let mut opts = OpenOptions::new();
    opts.read(true).write(true).create(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        opts.custom_flags(super::profile::FILE_FLAG_OPEN_REPARSE_POINT);
    }
    let file = opts.open(&lock_path).map_err(|_| Refusal {
        code: "pq-state-io",
        detail: "cannot open update-auth lock file".to_owned(),
    })?;
    let opened = file.metadata().map_err(|_| Refusal {
        code: "pq-state-corrupt",
        detail: "cannot inspect opened update-auth lock file".to_owned(),
    })?;
    if is_symlink_or_reparse(&opened) || !opened.is_file() {
        return refuse("pq-state-corrupt", "update-auth lock file is not regular");
    }
    let _ = set_mode(&lock_path, 0o600);
    // Persistent advisory lock file: intentionally never unlinked on release.
    file.lock().map_err(|_| Refusal {
        code: "pq-state-io",
        detail: "cannot lock update-auth state".to_owned(),
    })?;
    Ok(file)
}

fn open_lock_file_for_read(dir: &Path) -> R<Option<File>> {
    let lock_path = dir.join(LOCK_FILENAME);
    if !check_regular_if_exists(&lock_path)? {
        return Ok(None);
    }
    let mut opts = OpenOptions::new();
    opts.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        opts.custom_flags(super::profile::FILE_FLAG_OPEN_REPARSE_POINT);
    }
    let file = opts.open(&lock_path).map_err(|_| Refusal {
        code: "pq-state-corrupt",
        detail: "cannot open update-auth lock file".to_owned(),
    })?;
    let opened = file.metadata().map_err(|_| Refusal {
        code: "pq-state-corrupt",
        detail: "cannot inspect opened update-auth lock file".to_owned(),
    })?;
    if is_symlink_or_reparse(&opened) || !opened.is_file() {
        return refuse("pq-state-corrupt", "update-auth lock file is not regular");
    }
    file.lock_shared().map_err(|_| Refusal {
        code: "pq-state-io",
        detail: "cannot acquire shared update-auth lock".to_owned(),
    })?;
    Ok(Some(file))
}

fn read_state_unlocked(data_dir: &Path, pin: &Root) -> R<Option<PersistedState>> {
    let path = state_path(data_dir);
    if !check_regular_if_exists(&path)? {
        return Ok(None);
    }
    let bytes =
        read_bounded_regular_file(&path, MAX_STATE_BYTES, "state.json").map_err(|_| Refusal {
            code: "pq-state-corrupt",
            detail: "cannot read state.json".to_owned(),
        })?;
    let state: PersistedState = serde_json::from_slice(&bytes).map_err(|_| Refusal {
        code: "pq-state-corrupt",
        detail: "state.json is malformed".to_owned(),
    })?;
    state.validate(pin)?;
    Ok(Some(state))
}

#[cfg(windows)]
fn is_transient_rename_error(err: &std::io::Error) -> bool {
    if err.kind() == std::io::ErrorKind::PermissionDenied {
        return true;
    }
    matches!(err.raw_os_error(), Some(5 | 32 | 33))
}

fn rename_atomic(tmp: &Path, dest: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        for attempt in 0..=WINDOWS_RENAME_RETRIES {
            match fs::rename(tmp, dest) {
                Ok(()) => return Ok(()),
                Err(err) if attempt < WINDOWS_RENAME_RETRIES && is_transient_rename_error(&err) => {
                    std::thread::sleep(std::time::Duration::from_millis(WINDOWS_RENAME_RETRY_MS));
                }
                Err(err) => return Err(err),
            }
        }
        unreachable!()
    }
    #[cfg(not(windows))]
    {
        fs::rename(tmp, dest)
    }
}

fn write_private_atomic(dest: &Path, bytes: &[u8]) -> R<()> {
    let parent = dest.parent().ok_or_else(|| Refusal {
        code: "pq-state-io",
        detail: "destination has no parent directory".to_owned(),
    })?;
    ensure_private_dir(parent)?;
    let _ = check_regular_if_exists(dest)?;
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let base = dest.file_name().and_then(|n| n.to_str()).unwrap_or("state");
    let pid = std::process::id();
    let mut attempt: u32 = 0;
    let (mut file, tmp) = loop {
        let candidate = parent.join(format!(".{base}.tmp.{pid}.{nanos}.{attempt}"));
        let mut opts = OpenOptions::new();
        opts.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            opts.custom_flags(super::profile::FILE_FLAG_OPEN_REPARSE_POINT);
        }
        match opts.open(&candidate) {
            Ok(f) => break (f, candidate),
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists && attempt < 32 => {
                attempt += 1;
            }
            Err(_) => {
                return refuse(
                    "pq-state-io",
                    format!("cannot create temporary file beside {}", dest.display()),
                );
            }
        }
    };
    let write_res = (|| -> std::io::Result<()> {
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(())
    })();
    drop(file);
    if write_res.is_err() {
        let _ = fs::remove_file(&tmp);
        return refuse(
            "pq-state-io",
            format!("cannot write temporary file for {}", dest.display()),
        );
    }
    let _ = set_mode(&tmp, 0o600);
    if rename_atomic(&tmp, dest).is_err() {
        let _ = fs::remove_file(&tmp);
        return refuse(
            "pq-state-io",
            format!("cannot atomically replace {}", dest.display()),
        );
    }
    sync_dir_path(parent)?;
    Ok(())
}

/// Read persisted state under a short shared lock without creating directories
/// when `update-auth/` does not exist yet. Fails closed on corrupt/symlinked state.
pub fn read_state(data_dir: &Path, pin: &Root) -> R<Option<PersistedState>> {
    if !check_existing_dir_not_symlink(data_dir)? {
        return Ok(None);
    }
    let dir = auth_dir(data_dir);
    if !check_existing_dir_not_symlink(&dir)? {
        return Ok(None);
    }
    let _guard = open_lock_file_for_read(&dir)?;
    read_state_unlocked(data_dir, pin)
}

/// Return the active trusted root (persisted rotated root if present, else `pin`).
pub fn load_trusted_root(data_dir: &Path, pin: &Root) -> R<Root> {
    match read_state(data_dir, pin)? {
        Some(state) => state.trusted_root(pin),
        None => Ok(pin.clone()),
    }
}

/// Under a single shared `update-auth.lock`, read both `state.json` and
/// `cache/trust.cbor`, authenticate the bundle from `pin` without evaluating
/// expiry, and assert exact equality with `state.json` (`root_generation`,
/// `root_kid`, `policy_generation`, `policy_sha256`).
///
/// Checking state equality before expiry ensures that an expired gen-1 bundle
/// swapped under gen-2 `state.json` returns `policy-rollback` rather than
/// `policy-expired`, and allows callers to evaluate revoked signers even after
/// the active policy has expired.
pub fn load_authenticated_cached_trust(data_dir: &Path, pin: &Root) -> R<AuthenticatedCachedTrust> {
    if !check_existing_dir_not_symlink(data_dir)? {
        return refuse("pq-missing", "no persisted update-auth trust state");
    }
    let dir = auth_dir(data_dir);
    if !check_existing_dir_not_symlink(&dir)? {
        return refuse("pq-missing", "no persisted update-auth trust state");
    }
    let _guard = open_lock_file_for_read(&dir)?;
    let Some(state) = read_state_unlocked(data_dir, pin)? else {
        return refuse("pq-missing", "no persisted update-auth state.json");
    };
    if state.policy_generation == 0 || state.policy_sha256.is_empty() {
        return refuse("pq-missing", "no committed update policy in state.json");
    }
    let cache_path = cached_trust_path(data_dir);
    if !check_regular_if_exists(&cache_path)? {
        return refuse("pq-state-corrupt", "cached trust bundle is missing");
    }
    let bundle_bytes =
        read_bounded_regular_file(&cache_path, MAX_BUNDLE_BYTES, "cached trust bundle")?;
    let (root, policy, policy_bytes) = authenticate_bundle_with_policy_bytes(&bundle_bytes, pin)?;
    if root.generation < state.root_generation {
        return refuse(
            "policy-root",
            "cached trust bundle regresses persisted root generation",
        );
    }
    if root.generation > state.root_generation {
        return refuse(
            "policy-conflict",
            "cached trust bundle root generation disagrees with state.json",
        );
    }
    if hex(&root.kid) != state.root_kid {
        return refuse(
            "policy-root",
            "cached trust bundle root kid disagrees with state.json",
        );
    }
    if policy.generation < state.policy_generation {
        return refuse(
            "policy-rollback",
            "cached trust bundle policy generation is lower than persisted state",
        );
    }
    if policy.generation > state.policy_generation {
        return refuse(
            "policy-conflict",
            "cached trust bundle policy generation exceeds persisted state",
        );
    }
    if hex(&sha256(&policy_bytes)) != state.policy_sha256 {
        return refuse(
            "policy-conflict",
            "cached trust bundle policy digest disagrees with persisted state",
        );
    }
    Ok(AuthenticatedCachedTrust {
        state,
        root,
        policy,
        policy_bytes,
    })
}

/// Same as [`load_authenticated_cached_trust`], plus wall-clock policy freshness.
pub fn load_verified_cached_trust(
    data_dir: &Path,
    pin: &Root,
    now: u64,
) -> R<AuthenticatedCachedTrust> {
    let trust = load_authenticated_cached_trust(data_dir, pin)?;
    check_policy_freshness(&trust.policy, now)?;
    Ok(trust)
}

fn mutate_state<T>(
    data_dir: &Path,
    pin: &Root,
    f: impl FnOnce(&mut PersistedState) -> R<T>,
) -> R<T> {
    let _lock = open_lock_file_for_write(data_dir)?;
    let mut state = match read_state_unlocked(data_dir, pin)? {
        Some(existing) => existing,
        None => PersistedState::from_root(pin),
    };
    let out = f(&mut state)?;
    state.validate(pin)?;
    let encoded = serde_json::to_vec_pretty(&state).map_err(|_| Refusal {
        code: "pq-state-io",
        detail: "cannot serialize update-auth state".to_owned(),
    })?;
    write_private_atomic(&state_path(data_dir), &encoded)?;
    Ok(out)
}

/// Advance `installed_release` monotonically to at least `(version, 0)` under
/// exclusive `update-auth.lock`. Fails closed on corrupt or symlinked state.
pub fn record_installed_floor(
    data_dir: &Path,
    pin: &Root,
    product: &str,
    lane: &str,
    version: [u64; 3],
) -> R<()> {
    let _lock = open_lock_file_for_write(data_dir)?;
    let existed = state_path(data_dir).exists();
    let mut state = match read_state_unlocked(data_dir, pin)? {
        Some(existing) => existing,
        None => PersistedState::from_root(pin),
    };
    let key = lane_key(product, lane);
    let already_at_or_above = state
        .lanes
        .get(&key)
        .and_then(|entry| entry.installed_release.as_ref())
        .is_some_and(|prev| prev.key() >= (version, 0));
    if existed && already_at_or_above {
        return Ok(());
    }
    let entry = state.lanes.entry(key).or_default();
    if entry
        .installed_release
        .as_ref()
        .is_none_or(|prev| (version, 0) > prev.key())
    {
        entry.installed_release = Some(ReleaseFloor {
            coordinate: format!("{}.{}.{}", version[0], version[1], version[2]),
            version,
            revision: 0,
            journal_version: version,
            desktop_version: Some(version),
            offer_sha256: String::new(),
            offer_sequence: 0,
        });
    }
    state.validate(pin)?;
    let encoded = serde_json::to_vec_pretty(&state).map_err(|_| Refusal {
        code: "pq-state-io",
        detail: "cannot serialize update-auth state".to_owned(),
    })?;
    write_private_atomic(&state_path(data_dir), &encoded)
}

/// Stage 1 watermark commit: once `trust.cbor` verifies cryptographically,
/// persist any root transition or policy generation advance immediately so
/// revocations cannot be rolled back by aborting a later fetch/check.
pub fn commit_verified_trust(
    data_dir: &Path,
    pin: &Root,
    trust_bytes: &[u8],
    verified_root: &Root,
    verified_policy: &Policy,
    policy_bytes: &[u8],
) -> R<PathBuf> {
    let policy_digest = hex(&sha256(policy_bytes));
    let cache_path = cached_trust_path(data_dir);
    mutate_state(data_dir, pin, |state| {
        if verified_root.generation < state.root_generation {
            return refuse("policy-root", "trust bundle regresses root generation");
        }
        if verified_root.generation == state.root_generation
            && hex(&verified_root.kid) != state.root_kid
        {
            return refuse(
                "policy-root",
                "trust bundle root key disagrees with persisted root at same generation",
            );
        }
        if verified_policy.generation < state.policy_generation {
            return refuse(
                "policy-rollback",
                "policy generation is lower than the persisted generation",
            );
        }
        if verified_policy.generation == state.policy_generation
            && state.policy_generation > 0
            && state.policy_sha256 != policy_digest
        {
            return refuse(
                "policy-conflict",
                "policy bytes differ from the previously accepted policy at the same generation",
            );
        }
        let cache_dir = auth_dir(data_dir).join(CACHE_DIR_NAME);
        ensure_private_dir(&cache_dir)?;
        write_private_atomic(&cache_path, trust_bytes)?;
        if verified_root.generation > state.root_generation {
            if verified_root.public_key.len() != PUBLIC_KEY_LEN
                || kid_of(&verified_root.public_key) != verified_root.kid
            {
                return refuse("policy-root", "verified root key is invalid");
            }
            state.root_generation = verified_root.generation;
            state.root_kid = hex(&verified_root.kid);
            state.root_public_key_hex = hex(&verified_root.public_key);
        }
        if verified_policy.generation > state.policy_generation {
            state.policy_generation = verified_policy.generation;
            state.policy_sha256 = policy_digest;
        }
        Ok(())
    })?;
    Ok(cache_path)
}

/// Check that a candidate release does not regress against a recorded floor.
pub fn check_floor_forward(
    existing: &ReleaseFloor,
    candidate_key: ([u64; 3], u64),
    candidate_desktop: Option<[u64; 3]>,
) -> R<()> {
    if candidate_key < existing.key() {
        return refuse(
            "downgrade-refused",
            "candidate release is older than the accepted floor",
        );
    }
    if let Some(prev_desktop) = existing.desktop_version {
        match candidate_desktop {
            Some(cand_desktop) if cand_desktop < prev_desktop => {
                return refuse(
                    "downgrade-refused",
                    "candidate app version is older than the accepted floor",
                );
            }
            None => {
                return refuse(
                    "downgrade-refused",
                    "candidate omits app version below the accepted floor",
                );
            }
            _ => {}
        }
    }
    Ok(())
}

fn check_persisted_policy_matches(
    state: &PersistedState,
    verified_policy_generation: u64,
    verified_policy_digest: &str,
) -> R<()> {
    if state.policy_generation == 0 || state.policy_sha256.is_empty() {
        return refuse(
            "policy-stale",
            "persisted trust state has no committed policy matching this verification",
        );
    }
    if state.policy_generation != verified_policy_generation {
        return refuse(
            "policy-stale",
            format!(
                "persisted policy generation {} changed from verifying generation {} before commit",
                state.policy_generation, verified_policy_generation
            ),
        );
    }
    if state.policy_sha256 != verified_policy_digest {
        return refuse(
            "policy-conflict",
            "persisted policy digest conflicts with verifying policy at the same generation",
        );
    }
    Ok(())
}

fn max_opt_version(a: Option<[u64; 3]>, b: Option<[u64; 3]>) -> Option<[u64; 3]> {
    match (a, b) {
        (Some(x), Some(y)) => Some(x.max(y)),
        (Some(x), None) => Some(x),
        (None, Some(y)) => Some(y),
        (None, None) => None,
    }
}

/// Stage 2 watermark commit: called only AFTER `offer.cose`, feed cross-check,
/// and running-version forward-only checks all succeed. Returns `policy-stale`
/// if a concurrent refresh advanced the persisted policy generation so the caller
/// can retry from Stage 1.
#[allow(clippy::too_many_arguments)]
pub fn commit_verified_offer(
    data_dir: &Path,
    pin: &Root,
    lane: &str,
    verified_policy: &Policy,
    verified_policy_bytes: &[u8],
    offer_bytes: &[u8],
    offer: &Offer,
) -> R<PathBuf> {
    let policy_digest = hex(&sha256(verified_policy_bytes));
    let offer_digest = hex(&sha256(offer_bytes));
    let desktop_version = Some(offer.release.version);
    let cache_path = cached_offer_path(data_dir, &offer.product, lane);
    mutate_state(data_dir, pin, |state| {
        check_persisted_policy_matches(state, verified_policy.generation, &policy_digest)?;
        let entry = state
            .lanes
            .entry(lane_key(&offer.product, lane))
            .or_default();
        if offer.sequence < entry.highest_offer_sequence {
            return refuse(
                "offer-rollback",
                "offer sequence is lower than the persisted sequence",
            );
        }
        if offer.sequence == entry.highest_offer_sequence
            && entry.highest_offer_sequence > 0
            && entry.highest_offer_sha256 != offer_digest
        {
            return refuse(
                "offer-conflict",
                "offer bytes differ from the previously accepted offer at the same sequence",
            );
        }
        if let Some(ref accepted) = entry.accepted_release {
            check_floor_forward(accepted, offer.release.key(), desktop_version)?;
        }
        if let Some(ref installed) = entry.installed_release {
            check_floor_forward(installed, offer.release.key(), desktop_version)?;
        }
        let cache_dir = auth_dir(data_dir).join(CACHE_DIR_NAME);
        ensure_private_dir(&cache_dir)?;
        write_private_atomic(&cache_path, offer_bytes)?;
        if offer.sequence > entry.highest_offer_sequence {
            entry.highest_offer_sequence = offer.sequence;
            entry.highest_offer_sha256 = offer_digest.clone();
        }
        let new_floor = ReleaseFloor {
            coordinate: offer.release.coordinate.clone(),
            version: offer.release.version,
            revision: offer.release.revision,
            journal_version: offer.release.version,
            desktop_version: max_opt_version(
                entry
                    .accepted_release
                    .as_ref()
                    .and_then(|f| f.desktop_version),
                desktop_version,
            ),
            offer_sha256: offer_digest,
            offer_sequence: offer.sequence,
        };
        let replace_accepted = entry.accepted_release.as_ref().is_none_or(|prev| {
            new_floor.key() > prev.key()
                || new_floor.offer_sequence >= prev.offer_sequence
                || new_floor.desktop_version > prev.desktop_version
        });
        if replace_accepted {
            entry.accepted_release = Some(new_floor);
        }
        Ok(())
    })?;
    Ok(cache_path)
}

/// Read cached latest offer bytes under a short shared lock without creating directories.
pub fn read_cached_offer(data_dir: &Path, product: &str, lane: &str) -> R<Option<Vec<u8>>> {
    if !check_existing_dir_not_symlink(data_dir)? {
        return Ok(None);
    }
    let dir = auth_dir(data_dir);
    if !check_existing_dir_not_symlink(&dir)? {
        return Ok(None);
    }
    let _guard = open_lock_file_for_read(&dir)?;
    let path = cached_offer_path(data_dir, product, lane);
    if !check_regular_if_exists(&path)? {
        return Ok(None);
    }
    read_bounded_regular_file(&path, MAX_OFFER_BYTES, "cached offer").map(Some)
}

/// Persist the authenticated offer bound to a staged package atomically under
/// exclusive `update-auth.lock`.
pub fn write_staged_offer(data_dir: &Path, file_name: &str, offer_bytes: &[u8]) -> R<PathBuf> {
    if offer_bytes.len() > MAX_OFFER_BYTES {
        return refuse(
            "too-large",
            format!("staged offer exceeds limit of {MAX_OFFER_BYTES} bytes"),
        );
    }
    let dest = staged_offer_path(data_dir, file_name)?;
    let _lock = open_lock_file_for_write(data_dir)?;
    write_private_atomic(&dest, offer_bytes)?;
    Ok(dest)
}

/// Read a staged package's bound offer bytes under a short shared lock without
/// creating directories.
pub fn read_staged_offer(data_dir: &Path, file_name: &str) -> R<Option<Vec<u8>>> {
    let path = staged_offer_path(data_dir, file_name)?;
    if !check_existing_dir_not_symlink(data_dir)? {
        return Ok(None);
    }
    let dir = auth_dir(data_dir);
    if !check_existing_dir_not_symlink(&dir)? {
        return Ok(None);
    }
    let _guard = open_lock_file_for_read(&dir)?;
    if !check_regular_if_exists(&path)? {
        return Ok(None);
    }
    read_bounded_regular_file(&path, MAX_OFFER_BYTES, "staged offer").map(Some)
}

/// Remove `staged/<file_name>.offer.cose` when present without creating directories.
pub fn remove_staged_offer(data_dir: &Path, file_name: &str) -> R<()> {
    let path = staged_offer_path(data_dir, file_name)?;
    if !check_existing_dir_not_symlink(data_dir)? {
        return Ok(());
    }
    let dir = auth_dir(data_dir);
    if !check_existing_dir_not_symlink(&dir)? {
        return Ok(());
    }
    let sdir = staged_dir(data_dir);
    if !check_existing_dir_not_symlink(&sdir)? {
        return Ok(());
    }
    let _lock = open_lock_file_for_write(data_dir)?;
    match fs::remove_file(&path) {
        Ok(()) => {
            sync_dir_path(&sdir)?;
            Ok(())
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => refuse(
            "pq-state-io",
            format!("cannot remove staged offer {}", path.display()),
        ),
    }
}

/// Remove every `*.offer.cose` file in `update-auth/staged/` except those matching
/// package filenames in `keep_file_names`. Does not create directories when absent.
pub fn prune_staged_offers_except(data_dir: &Path, keep_file_names: &[&str]) -> R<()> {
    let mut keep_set = BTreeSet::new();
    for name in keep_file_names {
        observer_update::admission::check_plain_filename(name).map_err(|e| Refusal {
            code: "target-path",
            detail: e.to_owned(),
        })?;
        keep_set.insert(format!("{name}.offer.cose"));
    }
    if !check_existing_dir_not_symlink(data_dir)? {
        return Ok(());
    }
    let dir = auth_dir(data_dir);
    if !check_existing_dir_not_symlink(&dir)? {
        return Ok(());
    }
    let sdir = staged_dir(data_dir);
    if !check_existing_dir_not_symlink(&sdir)? {
        return Ok(());
    }
    let _lock = open_lock_file_for_write(data_dir)?;
    let entries = fs::read_dir(&sdir).map_err(|_| Refusal {
        code: "pq-state-io",
        detail: "cannot list staged update-auth offers".to_owned(),
    })?;
    let mut removed_any = false;
    for entry in entries {
        let entry = entry.map_err(|_| Refusal {
            code: "pq-state-io",
            detail: "cannot read staged update-auth entry".to_owned(),
        })?;
        let file_name = entry.file_name();
        let Some(name_str) = file_name.to_str() else {
            continue;
        };
        if !name_str.ends_with(".offer.cose") || keep_set.contains(name_str) {
            continue;
        }
        let path = entry.path();
        match fs::remove_file(&path) {
            Ok(()) => removed_any = true,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => {
                return refuse(
                    "pq-state-io",
                    format!("cannot remove orphaned staged offer {}", path.display()),
                );
            }
        }
    }
    if removed_any {
        sync_dir_path(&sdir)?;
    }
    Ok(())
}

/// Parse canonical `X.Y.Z` (no leading zeros, no prerelease/build) into `[u64; 3]`.
#[must_use]
pub fn parse_semver_tuple(s: &str) -> Option<[u64; 3]> {
    let mut parts = s.split('.');
    let parse_one = |p: &str| -> Option<u64> {
        if p.is_empty() || p.len() > 20 || !p.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        if p != "0" && p.starts_with('0') {
            return None;
        }
        p.parse::<u64>().ok()
    };
    let a = parse_one(parts.next()?)?;
    let b = parse_one(parts.next()?)?;
    let c = parse_one(parts.next()?)?;
    if parts.next().is_some() {
        return None;
    }
    Some([a, b, c])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::update_auth::profile::{
        authenticate_offer, expected_windows_target_path, sign1, sign_offer, sign_transition,
        verify_bundle_with_policy_bytes, verify_offer, Bundle, PolicySigner, Release, Scope,
        SigningKey, Target, Transition, ARCH_X86_64, DAY, KIND_FULL_PACKAGE, LANE_RELEASE,
        PRODUCT_WINDOWS_X86_64, TYP_POLICY,
    };

    #[allow(clippy::too_many_arguments)]
    fn make_bundle(
        root: &SigningKey,
        root_gen: u64,
        signers: &[&SigningKey],
        revoked: &[&SigningKey],
        transitions: Vec<Vec<u8>>,
        policy_gen: u64,
        issued: u64,
        ttl: u64,
    ) -> (Vec<u8>, Vec<u8>) {
        let mut pol_signers: Vec<PolicySigner> = signers
            .iter()
            .map(|k| PolicySigner {
                kid: k.kid,
                public_key: k.public_key.clone(),
                role: "release".to_owned(),
                scopes: vec![Scope {
                    product: PRODUCT_WINDOWS_X86_64.to_owned(),
                    lanes: vec![LANE_RELEASE.to_owned()],
                    arches: vec![ARCH_X86_64.to_owned()],
                }],
            })
            .collect();
        pol_signers.sort_by_key(|s| s.kid);
        let mut rev_kids: Vec<[u8; 32]> = revoked.iter().map(|k| k.kid).collect();
        rev_kids.sort();
        let policy = Policy {
            root_generation: root_gen,
            root_kid: root.kid,
            generation: policy_gen,
            issued,
            expires: issued + ttl,
            signers: pol_signers,
            revoked: rev_kids,
        };
        let policy_bytes = sign1(root, TYP_POLICY, &policy.to_payload()).unwrap();
        let bundle_bytes = Bundle {
            policy: policy_bytes.clone(),
            transitions,
        }
        .encode();
        (bundle_bytes, policy_bytes)
    }

    fn make_offer(
        leaf: &SigningKey,
        policy_gen: u64,
        seq: u64,
        version: [u64; 3],
        issued: u64,
        ttl: u64,
        payload: &[u8],
    ) -> (Vec<u8>, Offer) {
        let release = Release::new(version, 0);
        let offer = Offer {
            product: PRODUCT_WINDOWS_X86_64.to_owned(),
            lane: LANE_RELEASE.to_owned(),
            policy_generation: policy_gen,
            sequence: seq,
            issued,
            expires: issued + ttl,
            targets: vec![Target {
                path: expected_windows_target_path(&release.coordinate),
                kind: KIND_FULL_PACKAGE.to_owned(),
                arch: ARCH_X86_64.to_owned(),
                length: payload.len() as u64,
                sha256: sha256(payload),
            }],
            release,
            advisories: Vec::new(),
        };
        let bytes = sign_offer(leaf, &offer).unwrap();
        (bytes, offer)
    }

    #[test]
    fn trust_before_offer_persists_revocation_and_rejects_expired_and_unexpired_rollback_bundles() {
        let dir = tempfile::tempdir().unwrap();
        let root = SigningKey::from_label("state-root");
        let leaf1 = SigningKey::from_label("state-leaf1");
        let leaf2 = SigningKey::from_label("state-leaf2");
        let pin = Root::new(1, root.public_key.clone()).unwrap();

        let now = 1_000_000;
        let (b1_unexp, _) = make_bundle(&root, 1, &[&leaf1], &[], vec![], 1, now, 30 * DAY);
        let (b1_exp, _) = make_bundle(&root, 1, &[&leaf1], &[], vec![], 1, now - 10 * DAY, DAY);
        let (b2_rev, _) = make_bundle(&root, 1, &[&leaf2], &[&leaf1], vec![], 2, now, 30 * DAY);

        // Commit gen-1 and leaf-1 offer.
        let (r1, p1, p1_bytes) = verify_bundle_with_policy_bytes(&b1_unexp, &pin, now).unwrap();
        commit_verified_trust(dir.path(), &pin, &b1_unexp, &r1, &p1, &p1_bytes).unwrap();
        let (o1_bytes, o1) = make_offer(&leaf1, 1, 10, [2, 0, 70], now, 10 * DAY, b"pkg70");
        verify_offer(&o1_bytes, &p1, PRODUCT_WINDOWS_X86_64, LANE_RELEASE, now).unwrap();
        commit_verified_offer(
            dir.path(),
            &pin,
            LANE_RELEASE,
            &p1,
            &p1_bytes,
            &o1_bytes,
            &o1,
        )
        .unwrap();

        // Stage 1 commits gen-2 revoking leaf-1 BEFORE offer verification fails.
        let (r2, p2, p2_bytes) = verify_bundle_with_policy_bytes(&b2_rev, &pin, now).unwrap();
        commit_verified_trust(dir.path(), &pin, &b2_rev, &r2, &p2, &p2_bytes).unwrap();
        assert_eq!(
            verify_offer(&o1_bytes, &p2, PRODUCT_WINDOWS_X86_64, LANE_RELEASE, now)
                .unwrap_err()
                .code,
            "signer-revoked"
        );
        // Gen-2 stayed persisted.
        let saved = read_state(dir.path(), &pin).unwrap().unwrap();
        assert_eq!(saved.policy_generation, 2);

        // Even after gen-2 expires, authenticate_offer still reports signer-revoked!
        let expired_now = now + 31 * DAY;
        let auth_trust = load_authenticated_cached_trust(dir.path(), &pin).unwrap();
        assert_eq!(
            check_policy_freshness(&auth_trust.policy, expired_now)
                .unwrap_err()
                .code,
            "policy-expired"
        );
        assert_eq!(
            authenticate_offer(
                &o1_bytes,
                &auth_trust.policy,
                PRODUCT_WINDOWS_X86_64,
                LANE_RELEASE
            )
            .unwrap_err()
            .code,
            "signer-revoked"
        );

        // Swapping cache/trust.cbor back to unexpired gen-1 returns policy-rollback.
        fs::write(cached_trust_path(dir.path()), &b1_unexp).unwrap();
        assert_eq!(
            load_verified_cached_trust(dir.path(), &pin, now)
                .unwrap_err()
                .code,
            "policy-rollback"
        );

        // Swapping cache/trust.cbor back to EXPIRED gen-1 ALSO returns policy-rollback (not policy-expired)!
        fs::write(cached_trust_path(dir.path()), &b1_exp).unwrap();
        assert_eq!(
            load_authenticated_cached_trust(dir.path(), &pin)
                .unwrap_err()
                .code,
            "policy-rollback"
        );
        assert_eq!(
            load_verified_cached_trust(dir.path(), &pin, now)
                .unwrap_err()
                .code,
            "policy-rollback"
        );

        // Same-generation differing-bytes cache/trust.cbor returns policy-conflict.
        let (b2_alt, _) = make_bundle(&root, 1, &[&leaf2], &[&leaf1], vec![], 2, now + 1, 30 * DAY);
        fs::write(cached_trust_path(dir.path()), &b2_alt).unwrap();
        assert_eq!(
            load_verified_cached_trust(dir.path(), &pin, now + 1)
                .unwrap_err()
                .code,
            "policy-conflict"
        );
    }

    #[test]
    fn forward_only_rollback_conflict_stale_policy_and_root_transition() {
        let dir = tempfile::tempdir().unwrap();
        let r1 = SigningKey::from_label("fw-r1");
        let r2 = SigningKey::from_label("fw-r2");
        let leaf = SigningKey::from_label("fw-leaf");
        let pin = Root::new(1, r1.public_key.clone()).unwrap();
        let now = 2_000_000;

        // Seed installed floor at 2.0.70; older seed does not regress it.
        record_installed_floor(
            dir.path(),
            &pin,
            PRODUCT_WINDOWS_X86_64,
            LANE_RELEASE,
            [2, 0, 70],
        )
        .unwrap();
        record_installed_floor(
            dir.path(),
            &pin,
            PRODUCT_WINDOWS_X86_64,
            LANE_RELEASE,
            [2, 0, 69],
        )
        .unwrap();
        let st = read_state(dir.path(), &pin).unwrap().unwrap();
        assert_eq!(
            st.lane_state(PRODUCT_WINDOWS_X86_64, LANE_RELEASE)
                .unwrap()
                .installed_release
                .as_ref()
                .unwrap()
                .version,
            [2, 0, 70]
        );

        let (b1, _) = make_bundle(&r1, 1, &[&leaf], &[], vec![], 1, now, 30 * DAY);
        let (vr1, p1, p1_bytes) = verify_bundle_with_policy_bytes(&b1, &pin, now).unwrap();
        commit_verified_trust(dir.path(), &pin, &b1, &vr1, &p1, &p1_bytes).unwrap();

        // Offer below installed floor refused without recording sequence/accepted.
        let (o_down, down) = make_offer(&leaf, 1, 5, [2, 0, 69], now, 10 * DAY, b"old");
        assert_eq!(
            commit_verified_offer(
                dir.path(),
                &pin,
                LANE_RELEASE,
                &p1,
                &p1_bytes,
                &o_down,
                &down
            )
            .unwrap_err()
            .code,
            "downgrade-refused"
        );
        let st_after = read_state(dir.path(), &pin).unwrap().unwrap();
        let lane = st_after
            .lane_state(PRODUCT_WINDOWS_X86_64, LANE_RELEASE)
            .unwrap();
        assert_eq!(lane.highest_offer_sequence, 0);
        assert!(lane.accepted_release.is_none());

        // Accept 2.0.71 at seq 10.
        let (o1, off1) = make_offer(&leaf, 1, 10, [2, 0, 71], now, 10 * DAY, b"pkg71");
        commit_verified_offer(dir.path(), &pin, LANE_RELEASE, &p1, &p1_bytes, &o1, &off1).unwrap();

        // Identical bytes at seq 10 succeed idempotently.
        commit_verified_offer(dir.path(), &pin, LANE_RELEASE, &p1, &p1_bytes, &o1, &off1).unwrap();

        // Different bytes at seq 10 -> offer-conflict.
        let (o1_alt, off1_alt) = make_offer(&leaf, 1, 10, [2, 0, 71], now + 1, 10 * DAY, b"pkg71");
        assert_eq!(
            commit_verified_offer(
                dir.path(),
                &pin,
                LANE_RELEASE,
                &p1,
                &p1_bytes,
                &o1_alt,
                &off1_alt
            )
            .unwrap_err()
            .code,
            "offer-conflict"
        );

        // Lower sequence -> offer-rollback.
        let (o_low, off_low) = make_offer(&leaf, 1, 9, [2, 0, 72], now, 10 * DAY, b"pkg72");
        assert_eq!(
            commit_verified_offer(
                dir.path(),
                &pin,
                LANE_RELEASE,
                &p1,
                &p1_bytes,
                &o_low,
                &off_low
            )
            .unwrap_err()
            .code,
            "offer-rollback"
        );

        // Higher sequence for older version -> downgrade-refused.
        let (o_reg, off_reg) = make_offer(&leaf, 1, 11, [2, 0, 70], now, 10 * DAY, b"pkg70");
        assert_eq!(
            commit_verified_offer(
                dir.path(),
                &pin,
                LANE_RELEASE,
                &p1,
                &p1_bytes,
                &o_reg,
                &off_reg
            )
            .unwrap_err()
            .code,
            "downgrade-refused"
        );

        // Quiet renewal: higher sequence for SAME version succeeds.
        let (o_ren, off_ren) = make_offer(&leaf, 1, 12, [2, 0, 71], now + DAY, 10 * DAY, b"pkg71");
        commit_verified_offer(
            dir.path(),
            &pin,
            LANE_RELEASE,
            &p1,
            &p1_bytes,
            &o_ren,
            &off_ren,
        )
        .unwrap();

        // Policy conflict at gen 1 and policy rollback after root transition to gen 2.
        let (b1_alt, _) = make_bundle(&r1, 1, &[&leaf], &[], vec![], 1, now + 5, 30 * DAY);
        let (vr1a, p1a, p1a_bytes) =
            verify_bundle_with_policy_bytes(&b1_alt, &pin, now + 5).unwrap();
        assert_eq!(
            commit_verified_trust(dir.path(), &pin, &b1_alt, &vr1a, &p1a, &p1a_bytes)
                .unwrap_err()
                .code,
            "policy-conflict"
        );

        let t12 = sign_transition(
            &r1,
            &r2,
            &Transition {
                from_generation: 1,
                to_generation: 2,
                from_kid: r1.kid,
                to_kid: r2.kid,
                to_public_key: r2.public_key.clone(),
                issued: now,
            },
        )
        .unwrap();
        let (b2, _) = make_bundle(&r2, 2, &[&leaf], &[], vec![t12], 2, now, 30 * DAY);
        let cur_root = load_trusted_root(dir.path(), &pin).unwrap();
        let (vr2, p2, p2_bytes) = verify_bundle_with_policy_bytes(&b2, &cur_root, now).unwrap();
        commit_verified_trust(dir.path(), &pin, &b2, &vr2, &p2, &p2_bytes).unwrap();
        assert_eq!(load_trusted_root(dir.path(), &pin).unwrap().generation, 2);

        // Stale policy commit returns policy-stale so callers retry from Stage 1.
        let (o_next, off_next) = make_offer(&leaf, 1, 13, [2, 0, 72], now, 10 * DAY, b"pkg72");
        assert_eq!(
            commit_verified_offer(
                dir.path(),
                &pin,
                LANE_RELEASE,
                &p1,
                &p1_bytes,
                &o_next,
                &off_next
            )
            .unwrap_err()
            .code,
            "policy-stale"
        );

        // Re-commit under gen-2 policy succeeds.
        commit_verified_offer(
            dir.path(),
            &pin,
            LANE_RELEASE,
            &p2,
            &p2_bytes,
            &o_next,
            &off_next,
        )
        .unwrap();

        // Staged offer write / read / prune / remove.
        let keep = "Solstone-2.0.72-full.nupkg";
        let old = "Solstone-2.0.71-full.nupkg";
        write_staged_offer(dir.path(), old, &o1).unwrap();
        write_staged_offer(dir.path(), keep, &o_next).unwrap();
        assert_eq!(
            read_staged_offer(dir.path(), keep).unwrap().unwrap(),
            o_next
        );
        prune_staged_offers_except(dir.path(), &[keep]).unwrap();
        assert!(read_staged_offer(dir.path(), old).unwrap().is_none());
        assert!(read_staged_offer(dir.path(), keep).unwrap().is_some());
        remove_staged_offer(dir.path(), keep).unwrap();
        assert!(read_staged_offer(dir.path(), keep).unwrap().is_none());
    }

    #[test]
    fn parse_semver_tuple_rejects_leading_zeros_and_prereleases() {
        assert_eq!(parse_semver_tuple("2.0.69"), Some([2, 0, 69]));
        assert_eq!(parse_semver_tuple("0.0.0"), Some([0, 0, 0]));
        assert_eq!(parse_semver_tuple("02.0.69"), None);
        assert_eq!(parse_semver_tuple("2.0.69-rc1"), None);
        assert_eq!(parse_semver_tuple("2.0.69+1"), None);
        assert_eq!(parse_semver_tuple("2.0"), None);
    }
}
