// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! In-app updater driver (platform side).
//!
//! Owns the `velopack::UpdateManager` I/O plus an owned background-check timer,
//! and drives the pure honest reducer in `observer-update`. The split follows the
//! DAG rule: the pure tier decides *what the state is* and *which controls are
//! actionable*; this module performs the blocking Velopack calls off the UI
//! thread and feeds their results in as [`UpdateEvent`]s, then pushes the
//! recomputed honest snapshot to the webview over `update://changed`. Update
//! state is **earned from a real Velopack result, never optimistically pre-set** —
//! the same discipline as the capture engine's health.
//!
//! Cancellation: Velopack 1.2.0 exposes no cancel token for check/download, so we
//! deliberately do NOT surface a cancel control — an in-flight check/download
//! shows progress and runs to completion.
//!
//! Privacy (Article 8): our custom [`R2FeedSource`] performs bare, query-free
//! first-party GETs to the R2 origin: no app version, no app id, no staging id,
//! no redirects. Only canonical full packages are admitted, under mandatory dual
//! authentication (`solpbc-update-auth/1` ML-DSA-65 trust bundle and offer plus
//! distinct prehashed `ED` minisign with exact `package <FileName>` trusted
//! comment). Before spawning stock Velopack `Update.exe`, this module re-verifies
//! both the held `.nupkg` and `<root>\Update.exe` against the single `Squirrel.exe`
//! entry hashed directly from the open `.nupkg` handle, extracting the helper again
//! from that package when it does not match. Stock Velopack `Update.exe`
//! reopens the package path after the parent exits, which remains an explicit
//! post-exit same-user local boundary.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use observer_update::admission::{
    check_plain_filename, is_squirrel_helper_entry, owned_full_version,
    retain_admitted_pending_many, retire_asset, AuthenticatedPackage,
};
use observer_update::{
    classify_update_plan, format_update_plan, reduce, CheckInterval, CheckOutcome, CostDeferral,
    UpdateActivity, UpdateAssetDescriptor, UpdateEvent, UpdateNotice, UpdateOutcome, UpdateState,
    UpdateView,
};
use pl_transport_win::release_signature::{
    hash_single_squirrel_exe, path_matches_held, verify_extracted_helper,
};
use pl_transport_win::update_auth::{
    active_root_pin, current_now_unix, parse_semver_tuple, prune_staged_offers_except, read_state,
    record_installed_floor, remove_staged_offer, Root, LANE_RELEASE, PRODUCT_WINDOWS_X86_64,
};
use tauri::{AppHandle, Emitter};
use velopack::{UpdateCheck, UpdateInfo, UpdateManager, UpdateOptions, VelopackAsset};

use crate::update_feed::{
    admit_dual_cached_package, validate_and_derive_origin, DualAdmission, DualAdmittedPackage,
    R2FeedSource,
};

/// The privacy-clean R2 update feed — a plain static GET surface, no identifiers,
/// no analytics (Article 8). Channel `win` => the client GETs
/// `{FEED_URL}/releases.win.json`.
const FEED_URL: &str = "https://updates.solstone.app/solstone-windows";
const CHANNEL: &str = "win";
/// The updater event the webview subscribes to (honest snapshot push).
const UPDATE_EVENT: &str = "update://changed";
/// How often the timer wakes to evaluate whether a scheduled check is due. Cheap;
/// the real cadence is `prefs.interval`, gated on `last_checked_at`.
const TIMER_TICK: Duration = Duration::from_secs(60);

const RESTORE_PENDING_MSG: &str = "update deferred while interrupted setup restore is pending";

static AUTOMATIC_TRANSFER: AtomicBool = AtomicBool::new(false);

pub(crate) fn is_automatic_transfer() -> bool {
    AUTOMATIC_TRANSFER.load(Ordering::SeqCst)
}

struct AutomaticTransferGuard(bool);

impl AutomaticTransferGuard {
    fn new(automatic: bool) -> Self {
        if automatic {
            AUTOMATIC_TRANSFER.store(true, Ordering::SeqCst);
        }
        Self(automatic)
    }
}

impl Drop for AutomaticTransferGuard {
    fn drop(&mut self) {
        if self.0 {
            AUTOMATIC_TRANSFER.store(false, Ordering::SeqCst);
        }
    }
}

struct DualAuthContext<'a> {
    state_root: &'a Path,
    pin: &'a Root,
    now: u64,
    minisign_key_override: Option<&'a str>,
}

fn production_pin_and_now() -> Result<(Root, u64), String> {
    let pin = active_root_pin().map_err(|e| e.to_string())?;
    Ok((pin, current_now_unix()))
}

fn current_network_cost() -> observer_update::NetworkCost {
    let p = platform_win::connection_cost();
    observer_update::NetworkCost {
        kind: match p.kind {
            platform_win::PlatformConnectionCostKind::Unrestricted => {
                observer_update::NetworkCostKind::Unrestricted
            }
            platform_win::PlatformConnectionCostKind::Fixed => {
                observer_update::NetworkCostKind::Fixed
            }
            platform_win::PlatformConnectionCostKind::Variable => {
                observer_update::NetworkCostKind::Variable
            }
            platform_win::PlatformConnectionCostKind::Unknown => {
                observer_update::NetworkCostKind::Unknown
            }
        },
        roaming: p.roaming,
        background_restricted: p.background_restricted,
    }
}

/// The reducer state plus the live Velopack objects the pure tier can't hold.
struct Runtime {
    state: UpdateState,
    /// The live update object for the currently-available release (to download).
    available_info: Option<UpdateInfo>,
    /// The staged asset pending relaunch (to apply).
    staged_asset: Option<VelopackAsset>,
    /// Last automatic download failure timestamp (unix secs), for 900s retry backoff.
    last_automatic_failure_at: Option<u64>,
}

/// Keep the live state lock through persistence, so a stale snapshot cannot
/// land after a later owner edit. The writer seam also permits in-memory proof.
fn persist_runtime(
    runtime: &Mutex<Runtime>,
    write: impl FnOnce(&observer_update::UpdateDocument) -> Result<(), String>,
) -> Result<(), String> {
    let rt = runtime.lock().expect("update rt");
    write(&observer_update::UpdateDocument {
        prefs: rt.state.prefs,
        status: rt.state.status.clone(),
        daily_background: true,
        explicit_choices: Some(rt.state.explicit_choices),
    })
}

struct Inner {
    rt: Mutex<Runtime>,
    /// `None` when the app is not Velopack-installed (e.g. a dev tree) — surfaced
    /// honestly as the `Unavailable` display, never a fake "up to date".
    manager: Option<UpdateManager>,
    state_root: PathBuf,
    app: AppHandle,
    state_path: PathBuf,
    /// Serializes the one in-flight Velopack op (check/download) against the timer.
    busy: AtomicBool,
    /// The tray menu's update line, for the tray loop to wake on.
    notice: tokio::sync::watch::Sender<Option<UpdateNotice>>,
}

/// Cheaply-clonable handle shared by the IPC commands and the background timer.
#[derive(Clone)]
pub struct UpdateController {
    inner: Arc<Inner>,
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn non_empty(s: &str) -> Option<String> {
    let t = s.trim();
    if t.is_empty() {
        None
    } else {
        Some(t.to_string())
    }
}

/// Keep the manager-selected cache's staging id empty before any update check.
/// This includes portable and fallback caches. The source ignores the id on the wire.
fn neutralize_staging_id(packages_dir: &Path) -> std::io::Result<()> {
    let beta_id = packages_dir.join(".betaId");
    if let Some(dir) = beta_id.parent() {
        if let Err(e) = std::fs::create_dir_all(dir) {
            tracing::warn!(
                target: "update",
                step = "neutralize_staging_id_dir",
                error = %e,
                "updater staging id neutralization failed"
            );
            return Err(e);
        }
    }
    let reset = (|| -> std::io::Result<()> {
        match std::fs::remove_file(&beta_id) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        // Replace the directory entry without truncating a preexisting link target.
        std::fs::File::create_new(&beta_id)?;
        Ok(())
    })();
    if let Err(e) = reset {
        tracing::warn!(
            target: "update",
            step = "neutralize_staging_id_write",
            error = %e,
            "updater staging id neutralization failed"
        );
        return Err(e);
    }
    Ok(())
}

fn prepare_manager(manager: UpdateManager) -> Result<UpdateManager, velopack::Error> {
    neutralize_staging_id(&manager.get_packages_dir())?;
    Ok(manager)
}

/// Construct the Velopack `UpdateManager` over the given feed URL and state root.
/// `None` when the app is not Velopack-installed (e.g. a dev tree), surfaced
/// honestly as `Unavailable`.
fn build_manager_with_feed(feed_url: &str, state_root: &Path) -> Option<UpdateManager> {
    let opts = UpdateOptions {
        // Explicit so feed resolution is deterministic (`releases.win.json`),
        // even though the build's default channel is already `win`.
        ExplicitChannel: Some(CHANNEL.to_string()),
        MaximumDeltasBeforeFallback: -1,
        ..Default::default()
    };
    let source = R2FeedSource::new(feed_url, state_root.to_path_buf());
    match UpdateManager::new(source, Some(opts), None).and_then(prepare_manager) {
        Ok(m) => Some(m),
        Err(e) => {
            tracing::warn!(
                target: "update",
                step = "build_manager",
                error = %e,
                "updater unavailable"
            );
            None
        }
    }
}

fn build_manager(state_root: &Path) -> Option<UpdateManager> {
    build_manager_with_feed(FEED_URL, state_root)
}

fn force_full_package(info: &mut UpdateInfo) {
    info.BaseRelease = None;
    info.DeltasToTarget.clear();
}

/// Seed `installed_release` monotonically when the running version is a strict
/// 3-part `X.Y.Z` release. Defers without creating `update-auth/` when a kept
/// `update-auth` folder from an interrupted Setup-over-install is pending.
fn seed_installed_floor(
    manager: &UpdateManager,
    state_root: &Path,
    pin: &Root,
) -> Result<(), String> {
    if platform_win::setup_over::update_auth_restore_pending(state_root) {
        return Err(RESTORE_PENDING_MSG.to_string());
    }
    let current = manager.get_current_version_as_string();
    if let Some(tuple) = parse_semver_tuple(&current) {
        record_installed_floor(state_root, pin, PRODUCT_WINDOWS_X86_64, LANE_RELEASE, tuple)
            .map_err(|e| format!("failed to seed installed release floor: {e}"))?;
    } else {
        let _ = read_state(state_root, pin)
            .map_err(|e| format!("update-auth state validation failed: {e}"))?;
    }
    Ok(())
}

// Covers arbitration as well as transfer across GUI and headless processes.
// Velopack's nested download lock remains separate and keeps its usual role.
fn cache_operation_lock(manager: &UpdateManager) -> Result<velopack::lockfile::LockFile, String> {
    let directory = manager.get_packages_dir();
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    velopack::lockfile::LockFile::try_acquire_lock(directory.join(".solstone_update_lock"))
        .map_err(|error| format!("update cache is unavailable: {error}"))
}

fn retire_asset_and_offer(
    packages_dir: &Path,
    state_root: &Path,
    file_name: &str,
) -> Result<(), String> {
    let pkg_res = retire_asset(packages_dir, file_name);
    let offer_res = remove_staged_offer(state_root, file_name);
    pkg_res.map_err(|error| error.to_string())?;
    offer_res.map_err(|error| error.to_string())?;
    Ok(())
}

fn retain_pending_with_auth(
    manager: &UpdateManager,
    state_root: &Path,
    keep: &[&str],
) -> Result<(), String> {
    let installed = manager_installed_version(manager)
        .ok_or_else(|| "installed version is invalid".to_string())?;
    retain_admitted_pending_many(&manager.get_packages_dir(), keep, &installed)
        .map_err(|error| format!("pending update cleanup failed: {error}"))?;
    prune_staged_offers_except(state_root, keep)
        .map_err(|error| format!("staged offer cleanup failed: {error}"))?;
    Ok(())
}

struct DualCacheScan {
    selected: Option<DualAdmittedPackage>,
    deferred_expired: Vec<String>,
    rejected: bool,
    last_deferred_reason: Option<String>,
}

fn scan_dual_packages(
    dir: &Path,
    installed: &semver::Version,
    ctx: &DualAuthContext<'_>,
) -> DualCacheScan {
    let mut scan = DualCacheScan {
        selected: None,
        deferred_expired: Vec::new(),
        rejected: false,
        last_deferred_reason: None,
    };
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            scan.rejected = error.kind() != std::io::ErrorKind::NotFound;
            return scan;
        }
    };
    for entry in entries {
        let Ok(entry) = entry else {
            scan.rejected = true;
            continue;
        };
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !name.ends_with("-full.nupkg") || check_plain_filename(name).is_err() {
            continue;
        }
        // Setup and older clients can leave the installed package without a sidecar
        // or PQ offer. Leave canonical packages <= installed untouched.
        let Some(filename_version) = owned_full_version(name) else {
            continue;
        };
        if filename_version <= *installed {
            continue;
        }
        match admit_dual_cached_package(
            &path,
            ctx.state_root,
            ctx.pin,
            ctx.now,
            ctx.minisign_key_override,
            Some(installed),
            true,
        ) {
            DualAdmission::Admitted(pkg) => {
                if scan.selected.as_ref().is_none_or(|current| {
                    pkg.package.identity.version > current.package.identity.version
                }) {
                    scan.selected = Some(pkg);
                }
            }
            DualAdmission::DeferredExpired(reason) => {
                scan.deferred_expired.push(name.to_string());
                scan.last_deferred_reason = Some(reason);
            }
            DualAdmission::RetireInvalid(_) => {
                scan.rejected = true;
            }
        }
    }
    scan
}

fn keep_names_for_scan(scan: &DualCacheScan) -> Vec<String> {
    let mut keep = Vec::new();
    if let Some(ref sel) = scan.selected {
        keep.push(sel.file_name.clone());
        for deferred in &scan.deferred_expired {
            if owned_full_version(deferred).is_some_and(|v| v > sel.package.identity.version) {
                keep.push(deferred.clone());
            }
        }
    } else {
        keep.extend(scan.deferred_expired.iter().cloned());
    }
    keep
}

fn reconcile_cache_only(
    manager: &UpdateManager,
    ctx: &DualAuthContext<'_>,
) -> Option<DualCacheScan> {
    let _cache_guard = cache_operation_lock(manager).ok()?;
    let installed = manager_installed_version(manager)?;
    let scan = scan_dual_packages(&manager.get_packages_dir(), &installed, ctx);
    let keep = keep_names_for_scan(&scan);
    let keep_refs: Vec<&str> = keep.iter().map(String::as_str).collect();
    if let Err(error) = retain_pending_with_auth(manager, ctx.state_root, &keep_refs) {
        tracing::warn!(target: "update", %error, "pending cache cleanup failed");
    }
    Some(scan)
}

fn stage_full_package(
    manager: &UpdateManager,
    state_root: &Path,
    info: &UpdateInfo,
    progress: Option<mpsc::Sender<i16>>,
) -> Result<VelopackAsset, String> {
    let (pin, now) = production_pin_and_now()?;
    let ctx = DualAuthContext {
        state_root,
        pin: &pin,
        now,
        minisign_key_override: None,
    };
    stage_full_package_with_context(manager, info, progress, &ctx)
}

fn stage_full_package_with_context(
    manager: &UpdateManager,
    info: &UpdateInfo,
    progress: Option<mpsc::Sender<i16>>,
    ctx: &DualAuthContext<'_>,
) -> Result<VelopackAsset, String> {
    if platform_win::setup_over::update_auth_restore_pending(ctx.state_root) {
        return Err(RESTORE_PENDING_MSG.to_string());
    }
    let _cache_guard = cache_operation_lock(manager)?;
    let packages = manager.get_packages_dir();
    let dir = packages.as_path();
    let mut forced = info.clone();
    force_full_package(&mut forced);

    let target = forced.TargetFullRelease.clone();
    let file_name = &target.FileName;
    check_plain_filename(file_name).map_err(str::to_owned)?;
    if !observer_update::admission::is_full_asset_type(&target.Type) {
        return Err("the update feed did not name a full package".to_string());
    }
    let version = &target.Version;
    if *file_name != format!("Solstone-{version}-full.nupkg") {
        return Err("the update feed named a package outside this app's version namespace".into());
    }
    let Some(requested) = owned_full_version(file_name) else {
        return Err("the update feed version is not a strict 3-part release".to_string());
    };
    let installed = manager_installed_version(manager)
        .ok_or_else(|| "installed version is invalid".to_string())?;
    if requested <= installed {
        return Err("downgrade-refused: requested package is not newer than installed".to_string());
    }

    // The CLI and GUI share this boundary: an older feed offer never retires
    // a newer authenticated pending release.
    {
        let pending = scan_dual_packages(dir, &installed, ctx)
            .selected
            .map(into_admitted);
        if let Some(pending) = pending {
            if pending.package.identity.version >= requested {
                retain_pending_with_auth(
                    manager,
                    ctx.state_root,
                    &[pending.asset.FileName.as_str()],
                )?;
                return Ok(pending.asset);
            }
        }
    }
    let nupkg_path = dir.join(file_name);

    if nupkg_path.exists() {
        match admit_dual_cached_package(
            &nupkg_path,
            ctx.state_root,
            ctx.pin,
            ctx.now,
            ctx.minisign_key_override,
            Some(&installed),
            true,
        ) {
            DualAdmission::Admitted(admitted)
                if admitted.package.identity.version.to_string() == *version =>
            {
                retain_pending_with_auth(manager, ctx.state_root, &[file_name.as_str()])?;
                return Ok(target);
            }
            DualAdmission::DeferredExpired(reason) => {
                // Keep authentic expired package on disk for online renewal; refuse staging as Ready.
                return Err(format!(
                    "cached package for {file_name} authorization expired: {reason}"
                ));
            }
            DualAdmission::Admitted(_) | DualAdmission::RetireInvalid(_) => {
                retire_asset_and_offer(dir, ctx.state_root, file_name)
                    .map_err(|error| format!("rejected package cleanup failed: {error}"))?;
                return Err(format!(
                    "cached package for {file_name} was not admitted and was retired"
                ));
            }
        }
    }

    // Once a replacement begins, the prior pending package is retired before
    // any new full file can be promoted. A failed retirement blocks transfer.
    retain_pending_with_auth(manager, ctx.state_root, &[file_name.as_str()])?;
    if let Err(e) = manager.download_updates(&forced, progress) {
        retire_asset_and_offer(dir, ctx.state_root, file_name)
            .map_err(|error| format!("download failed: {e}; cleanup failed: {error}"))?;
        return Err(format!("download_updates failed: {e}"));
    }

    match admit_dual_cached_package(
        &nupkg_path,
        ctx.state_root,
        ctx.pin,
        ctx.now,
        ctx.minisign_key_override,
        Some(&installed),
        true,
    ) {
        DualAdmission::Admitted(admitted)
            if admitted.package.identity.version.to_string() == *version =>
        {
            retain_pending_with_auth(manager, ctx.state_root, &[file_name.as_str()])?;
            Ok(target)
        }
        DualAdmission::DeferredExpired(reason) => {
            retire_asset_and_offer(dir, ctx.state_root, file_name)
                .map_err(|error| format!("expired package cleanup failed: {error}"))?;
            Err(format!(
                "package authorization expired on re-admission: {reason}"
            ))
        }
        DualAdmission::Admitted(admitted) => {
            retire_asset_and_offer(dir, ctx.state_root, file_name)
                .map_err(|error| format!("refused package cleanup failed: {error}"))?;
            Err(format!(
                "package version {} did not match expected {version} on re-admission",
                admitted.package.identity.version
            ))
        }
        DualAdmission::RetireInvalid(reason) => {
            retire_asset_and_offer(dir, ctx.state_root, file_name)
                .map_err(|error| format!("refused package cleanup failed: {error}"))?;
            Err(format!("package refused on re-admission: {reason}"))
        }
    }
}

pub struct AdmittedPackage {
    pub asset: VelopackAsset,
    pub package: AuthenticatedPackage,
    pub squirrel_sha256: [u8; 32],
}

fn manager_installed_version(manager: &UpdateManager) -> Option<semver::Version> {
    let v = semver::Version::parse(&manager.get_current_version_as_string()).ok()?;
    if v.pre.is_empty() && v.build.is_empty() {
        Some(v)
    } else {
        None
    }
}

fn into_admitted(dual: DualAdmittedPackage) -> AdmittedPackage {
    let asset = VelopackAsset {
        PackageId: dual.package.identity.id.clone(),
        Version: dual.package.identity.version.to_string(),
        Type: "Full".to_string(),
        FileName: dual.file_name,
        Size: dual.length,
        SHA256: pl_transport_win::update_auth::hex(&dual.sha256).to_ascii_uppercase(),
        ..Default::default()
    };
    AdmittedPackage {
        asset,
        package: dual.package,
        squirrel_sha256: dual.squirrel_sha256,
    }
}

pub fn select_admitted(manager: &UpdateManager, state_root: &Path) -> Option<AdmittedPackage> {
    if platform_win::setup_over::update_auth_restore_pending(state_root) {
        return None;
    }
    let installed = manager_installed_version(manager)?;
    let (pin, now) = production_pin_and_now().ok()?;
    let ctx = DualAuthContext {
        state_root,
        pin: &pin,
        now,
        minisign_key_override: None,
    };
    scan_dual_packages(&manager.get_packages_dir(), &installed, &ctx)
        .selected
        .map(into_admitted)
}

#[derive(Debug)]
pub enum ApplyOutcome {
    NothingPending,
    Failed(String),
    Started,
}

fn package_still_held(admitted: &AdmittedPackage) -> bool {
    if !admitted
        .package
        .held
        .identity_still_at(&admitted.package.path)
    {
        return false;
    }
    path_matches_held(&admitted.package.path, &admitted.package.held.file)
}

/// Verify `Update.exe` against the helper digest of the authenticated package
/// and return its held handle. Velopack saves a downloaded package before it
/// replaces `Update.exe`, so an app stopped in between keeps the previous helper
/// next to a staged package; when the helper does not match, extract it again
/// from that package (held open by the caller, so it cannot be replaced) and
/// verify the result against the same digest.
fn verified_helper_for(
    update_exe_path: &Path,
    package_path: &Path,
    squirrel_sha256: &[u8; 32],
) -> Result<std::fs::File, String> {
    match verify_extracted_helper(update_exe_path, squirrel_sha256) {
        Ok(held) => return Ok(held),
        Err(reason) => tracing::warn!(
            target: "update",
            %reason,
            "update helper does not match the staged package; extracting it again"
        ),
    }
    velopack::bundle::load_bundle_from_file(package_path)
        .and_then(|bundle| {
            bundle.extract_zip_predicate_to_path(is_squirrel_helper_entry, update_exe_path)
        })
        .map_err(|error| format!("could not refresh the update helper: {error}"))?;
    verify_extracted_helper(update_exe_path, squirrel_sha256)
}

fn spawn_admitted(
    manager: &UpdateManager,
    mut admitted: AdmittedPackage,
    quiesce: impl FnOnce(),
    resume: impl FnOnce(),
) -> Result<(), String> {
    if admitted.package.path != manager.get_packages_dir().join(&admitted.asset.FileName) {
        return Err("admitted package differs from the installer's package path".to_string());
    }
    if !package_still_held(&admitted) {
        return Err("staged package changed before apply".to_string());
    }
    // Hash the single Squirrel.exe entry directly from the open dual-verified
    // package handle and verify the extracted Update.exe helper before spawn.
    let squirrel_sha256 = hash_single_squirrel_exe(&mut admitted.package.held.file)?;
    if squirrel_sha256 != admitted.squirrel_sha256 {
        return Err("staged package helper digest mismatch".to_string());
    }
    let update_exe_path = manager.get_update_path();
    let helper_guard =
        verified_helper_for(&update_exe_path, &admitted.package.path, &squirrel_sha256)?;

    quiesce();
    let result = if !package_still_held(&admitted) {
        Err("staged package changed during quiesce".to_string())
    } else if !path_matches_held(&update_exe_path, &helper_guard) {
        Err("extracted update helper changed during quiesce".to_string())
    } else {
        manager
            .wait_exit_then_apply_updates(&admitted.asset, false, true, Vec::<String>::new())
            .map_err(|e| format!("apply failed: {e}"))
    };
    // Both read handles live through helper spawn. Stock Velopack Update.exe
    // reopens the package path after this process exits (same-user local boundary).
    drop(helper_guard);
    drop(admitted);
    if result.is_err() {
        resume();
    }
    result
}

fn apply_from_cache(
    manager: &UpdateManager,
    ctx: &DualAuthContext<'_>,
    quiesce: impl FnOnce(),
    resume: impl FnOnce(),
) -> ApplyOutcome {
    if platform_win::setup_over::update_auth_restore_pending(ctx.state_root) {
        return ApplyOutcome::Failed(RESTORE_PENDING_MSG.to_string());
    }
    if let Err(error) = seed_installed_floor(manager, ctx.state_root, ctx.pin) {
        return ApplyOutcome::Failed(error);
    }
    let _cache_guard = match cache_operation_lock(manager) {
        Ok(guard) => guard,
        Err(error) => return ApplyOutcome::Failed(error),
    };
    let Some(installed) = manager_installed_version(manager) else {
        return ApplyOutcome::Failed("installed version is invalid".to_string());
    };
    let scan = scan_dual_packages(&manager.get_packages_dir(), &installed, ctx);
    let keep = keep_names_for_scan(&scan);
    let keep_refs: Vec<&str> = keep.iter().map(String::as_str).collect();
    if let Err(error) = retain_pending_with_auth(manager, ctx.state_root, &keep_refs) {
        return ApplyOutcome::Failed(error);
    }
    let Some(admitted) = scan.selected.map(into_admitted) else {
        return if let Some(reason) = scan.last_deferred_reason {
            ApplyOutcome::Failed(format!("cached update authorization expired: {reason}"))
        } else if scan.rejected {
            ApplyOutcome::Failed("cached update could not be authenticated".to_string())
        } else {
            ApplyOutcome::NothingPending
        };
    };
    match spawn_admitted(manager, admitted, quiesce, resume) {
        Ok(()) => ApplyOutcome::Started,
        Err(error) => ApplyOutcome::Failed(error),
    }
}

pub fn apply_verified_pending(feed_url: &str) -> ApplyOutcome {
    let state_root = platform_win::local_data_root();
    if platform_win::setup_over::update_auth_restore_pending(&state_root) {
        return ApplyOutcome::Failed(RESTORE_PENDING_MSG.to_string());
    }
    let (pin, now) = match production_pin_and_now() {
        Ok(pair) => pair,
        Err(error) => return ApplyOutcome::Failed(error),
    };
    let Some(manager) = build_manager_with_feed(feed_url, &state_root) else {
        return ApplyOutcome::Failed(
            "updater unavailable (not installed via Velopack?)".to_string(),
        );
    };
    let ctx = DualAuthContext {
        state_root: &state_root,
        pin: &pin,
        now,
        minisign_key_override: None,
    };
    apply_from_cache(
        &manager,
        &ctx,
        || {
            #[cfg(feature = "browser-host")]
            crate::browser::quiesce_before_apply();
        },
        || {
            #[cfg(feature = "browser-host")]
            crate::browser::resume_after_update();
        },
    )
}

pub fn startup_apply_verified() -> ApplyOutcome {
    let state_root = platform_win::local_data_root();
    if platform_win::setup_over::update_auth_restore_pending(&state_root) {
        tracing::warn!(
            target: "update",
            step = "startup_apply",
            "{RESTORE_PENDING_MSG}"
        );
        return ApplyOutcome::NothingPending;
    }
    apply_verified_pending(FEED_URL)
}

/// Extract `--update-feed <url>` from CLI args for `--check-update` and `--apply-update`.
/// Rejects missing, empty, equals-form (`--update-feed=...`), userinfo, query-string,
/// fragment, and non-http(s) URLs.
fn parse_update_feed_arg(args: &[String]) -> Result<Option<&str>, String> {
    let mut i = 0;
    while i < args.len() {
        if args[i].starts_with("--update-feed=") {
            return Err(
                "--update-feed does not accept '=' form; pass '--update-feed <url>' as separate arguments"
                    .to_string(),
            );
        }
        if args[i] == "--update-feed" {
            let Some(val) = args.get(i + 1) else {
                return Err("--update-feed requires a URL argument".to_string());
            };
            let trimmed = val.trim();
            if trimmed.is_empty() {
                return Err("--update-feed URL cannot be empty".to_string());
            }
            validate_and_derive_origin(trimmed)?;
            return Ok(Some(trimmed));
        }
        i += 1;
    }
    Ok(None)
}

/// Headless check + stage of an update (`--check-update`) — readies an update
/// without the GUI: verifies the ML-DSA-65 trust bundle and offer, cross-checks
/// `releases.win.json`, and if a newer version is available either refreshes a
/// matching retained staged package with zero package GETs or downloads and
/// dual-verifies the full package. Apply it with `--apply-update`.
pub fn check_update_cli(args: &[String]) -> std::process::ExitCode {
    use std::process::ExitCode;
    let feed_override = match parse_update_feed_arg(args) {
        Ok(f) => f,
        Err(msg) => {
            eprintln!("--check-update: {msg}");
            return ExitCode::FAILURE;
        }
    };
    let state_root = platform_win::local_data_root();
    if platform_win::setup_over::update_auth_restore_pending(&state_root) {
        eprintln!("--check-update: {RESTORE_PENDING_MSG}");
        return ExitCode::FAILURE;
    }
    let (pin, now) = match production_pin_and_now() {
        Ok(pair) => pair,
        Err(msg) => {
            eprintln!("--check-update: {msg}");
            return ExitCode::FAILURE;
        }
    };
    let feed_url = feed_override.unwrap_or(FEED_URL);
    let Some(manager) = build_manager_with_feed(feed_url, &state_root) else {
        eprintln!("--check-update: updater unavailable (not installed via Velopack?)");
        return ExitCode::FAILURE;
    };
    if let Err(msg) = seed_installed_floor(&manager, &state_root, &pin) {
        eprintln!("--check-update: {msg}");
        return ExitCode::FAILURE;
    }
    let ctx = DualAuthContext {
        state_root: &state_root,
        pin: &pin,
        now,
        minisign_key_override: None,
    };
    match manager.check_for_updates() {
        Ok(UpdateCheck::UpdateAvailable(mut info)) => {
            force_full_package(&mut info);
            let base = info
                .BaseRelease
                .as_ref()
                .map(|a| UpdateAssetDescriptor::new(&a.FileName, a.Version.to_string(), &a.Type));
            let deltas = info
                .DeltasToTarget
                .iter()
                .map(|a| UpdateAssetDescriptor::new(&a.FileName, a.Version.to_string(), &a.Type))
                .collect();
            let target = UpdateAssetDescriptor::new(
                &info.TargetFullRelease.FileName,
                info.TargetFullRelease.Version.to_string(),
                &info.TargetFullRelease.Type,
            );
            let plan = classify_update_plan(base, deltas, target);
            println!("{}", format_update_plan(&plan));

            let v = info.TargetFullRelease.Version.clone();
            println!("--check-update: update available: {v}");
            match stage_full_package(&manager, &state_root, &info, None) {
                Ok(staged) => {
                    println!(
                        "--check-update: downloaded + staged {} (apply with --apply-update)",
                        staged.Version
                    );
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("--check-update: download failed: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Ok(UpdateCheck::NoUpdateAvailable) => {
            let _ = reconcile_cache_only(&manager, &ctx);
            println!("--check-update: up to date");
            ExitCode::SUCCESS
        }
        Ok(UpdateCheck::RemoteIsEmpty) => {
            let _ = reconcile_cache_only(&manager, &ctx);
            println!("--check-update: remote feed is empty");
            ExitCode::SUCCESS
        }
        Err(e) => {
            // Stage 1 may have persisted a newer revoking policy before Stage 2 failed.
            let _ = reconcile_cache_only(&manager, &ctx);
            eprintln!("--check-update: check failed: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Headless apply of an admitted staged update — the CLI analog of the in-app
/// relaunch-to-install (`--apply-update`). Applies the verified pending package via
/// Velopack (which relaunches the app), or exits nonzero when nothing is staged.
pub fn apply_pending_cli(args: &[String]) -> std::process::ExitCode {
    use std::process::ExitCode;
    let feed_override = match parse_update_feed_arg(args) {
        Ok(f) => f,
        Err(msg) => {
            eprintln!("--apply-update: {msg}");
            return ExitCode::FAILURE;
        }
    };
    let state_root = platform_win::local_data_root();
    if platform_win::setup_over::update_auth_restore_pending(&state_root) {
        eprintln!("--apply-update: {RESTORE_PENDING_MSG}");
        return ExitCode::FAILURE;
    }
    let feed_url = feed_override.unwrap_or(FEED_URL);
    match apply_verified_pending(feed_url) {
        ApplyOutcome::Started => ExitCode::SUCCESS,
        ApplyOutcome::NothingPending => {
            eprintln!("--apply-update: no staged update pending");
            ExitCode::FAILURE
        }
        ApplyOutcome::Failed(msg) => {
            eprintln!("--apply-update: {msg}");
            ExitCode::FAILURE
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ScheduledDownloadAction {
    Start,
    Defer(CostDeferral),
}

fn scheduled_download_action_with_cost(
    now: u64,
    state: &observer_update::UpdateState,
    in_flight: bool,
    have_unadmitted_target: bool,
    last_automatic_failure_at: Option<u64>,
    cost_fn: impl FnOnce() -> observer_update::NetworkCost,
) -> Option<ScheduledDownloadAction> {
    if !state.prefs.auto_download || !have_unadmitted_target || in_flight {
        return None;
    }
    let cost = cost_fn();
    let should_start = observer_update::automatic_download_should_start(
        now,
        state.prefs.auto_download,
        cost,
        in_flight,
        have_unadmitted_target,
        last_automatic_failure_at,
    );
    if should_start {
        Some(ScheduledDownloadAction::Start)
    } else if !observer_update::automatic_download_eligible(state.prefs.auto_download, cost) {
        // Asked again every tick: only a new reason is news.
        observer_update::cost_deferral(cost)
            .filter(|reason| observer_update::deferral_is_news(state, *reason))
            .map(ScheduledDownloadAction::Defer)
    } else {
        None
    }
}

/// Only a retained, authenticated selection can supply an install action.
/// An empty cache is normal when the owner hasn't downloaded the offer.
fn restore_pending(
    state: &mut UpdateState,
    scan: Option<DualCacheScan>,
    cleanup: Result<(), String>,
) -> Option<VelopackAsset> {
    if let Err(error) = cleanup {
        tracing::warn!(target: "update", %error, "pending cache cleanup failed");
        reduce(state, UpdateEvent::PendingMissing);
    } else if let Some(scan) = scan {
        if let Some(selected) = scan.selected {
            let asset = into_admitted(selected).asset;
            reduce(
                state,
                UpdateEvent::Downloaded {
                    version: asset.Version.clone(),
                },
            );
            return Some(asset);
        }
        if scan.rejected || !scan.deferred_expired.is_empty() || state.expects_package() {
            reduce(state, UpdateEvent::PendingMissing);
        }
    }
    None
}

impl UpdateController {
    /// Build the controller: construct the `UpdateManager` (`None` if the app is
    /// not Velopack-installed), load persisted prefs+status, and rehydrate any
    /// staged asset only from the dual-authenticated manager-selected cache.
    pub fn new(app: AppHandle, state_path: PathBuf, startup_apply_failed: bool) -> Self {
        let state_root = platform_win::local_data_root();
        let auth_restore_pending =
            platform_win::setup_over::update_auth_restore_pending(&state_root);
        let manager = build_manager(&state_root);

        let doc = match std::fs::read_to_string(&state_path) {
            Ok(text) => match observer_update::load_update_document(&text) {
                Ok(doc) => observer_update::open_update_document(doc),
                Err(_) => observer_update::fresh_update_document(),
            },
            Err(_) => observer_update::fresh_update_document(),
        };

        let mut state = UpdateState::from_document(doc, manager.is_some());

        let mut staged_asset = None;
        if auth_restore_pending {
            tracing::warn!(
                target: "update",
                step = "init",
                "{RESTORE_PENDING_MSG}"
            );
        } else if let Some(ref m) = manager {
            match production_pin_and_now() {
                Ok((pin, now)) => {
                    if let Err(error) = seed_installed_floor(m, &state_root, &pin) {
                        tracing::warn!(target: "update", %error, "installed floor seeding failed");
                        if matches!(
                            state.status.last_check_outcome,
                            Some(UpdateOutcome::Staged) | Some(UpdateOutcome::Found)
                        ) {
                            reduce(&mut state, UpdateEvent::PendingMissing);
                        }
                    } else if let Ok(_cache_guard) = cache_operation_lock(m).map_err(|error| {
                        tracing::warn!(target: "update", %error, "cache rehydration deferred");
                    }) {
                        let installed_opt = manager_installed_version(m);
                        if let Some(installed) = installed_opt.as_ref() {
                            state.reconcile_installed_version(installed);
                        }
                        let ctx = DualAuthContext {
                            state_root: &state_root,
                            pin: &pin,
                            now,
                            minisign_key_override: None,
                        };
                        let scan = installed_opt.as_ref().map(|installed| {
                            scan_dual_packages(&m.get_packages_dir(), installed, &ctx)
                        });
                        let keep = scan.as_ref().map(keep_names_for_scan).unwrap_or_default();
                        let keep_refs: Vec<&str> = keep.iter().map(String::as_str).collect();
                        let cleanup = retain_pending_with_auth(m, &state_root, &keep_refs);
                        staged_asset = restore_pending(&mut state, scan, cleanup);
                    }
                }
                Err(error) => {
                    tracing::warn!(target: "update", %error, "update root pin unavailable");
                }
            }
        }

        if startup_apply_failed {
            reduce(&mut state, UpdateEvent::InstallFailed);
        }
        let notice = tokio::sync::watch::Sender::new(state.notice());
        let inner = Arc::new(Inner {
            rt: Mutex::new(Runtime {
                state,
                available_info: None,
                staged_asset,
                last_automatic_failure_at: None,
            }),
            manager,
            state_root,
            app,
            state_path,
            busy: AtomicBool::new(false),
            notice,
        });
        let ctrl = Self { inner };
        ctrl.persist();
        ctrl
    }

    /// Reconcile in-memory `staged_asset` and on-disk cache against current
    /// persisted trust state (retiring revoked/invalid packages while retaining
    /// authentic expired packages for zero-GET online renewal).
    fn reconcile_staged_from_disk(&self, manager: &UpdateManager) {
        let Ok((pin, now)) = production_pin_and_now() else {
            let mut rt = self.inner.rt.lock().expect("update rt");
            rt.staged_asset = None;
            rt.state.staged = None;
            return;
        };
        let ctx = DualAuthContext {
            state_root: &self.inner.state_root,
            pin: &pin,
            now,
            minisign_key_override: None,
        };
        let Some(scan) = reconcile_cache_only(manager, &ctx) else {
            return;
        };
        let has_deferred = !scan.deferred_expired.is_empty();
        let next_staged = scan.selected.map(|dual| into_admitted(dual).asset);
        let mut rt = self.inner.rt.lock().expect("update rt");
        match next_staged {
            Some(asset) => {
                rt.state.staged = Some(observer_update::StagedUpdate {
                    version: asset.Version.clone(),
                });
                rt.staged_asset = Some(asset);
            }
            None => {
                let prev_ver = rt.staged_asset.take().map(|a| a.Version);
                rt.state.staged = None;
                if scan.rejected && !has_deferred {
                    if let Some(prev) = prev_ver {
                        if rt.state.status.available_version.as_deref() == Some(prev.as_str()) {
                            rt.state.status.available_version = None;
                        }
                    }
                }
            }
        }
    }

    /// Probe whether a retained on-disk `packages/<FileName>` matches the freshly
    /// verified offer (including a quiet-lane renewal after offline restart where
    /// in-memory `staged_asset` is `None`). Refreshes `staged/<FileName>.offer.cose`
    /// and returns `Some(asset)` with zero package GETs when authentic; retires
    /// the file if tampered/invalid.
    fn try_refresh_retained_target(
        &self,
        manager: &UpdateManager,
        target: &VelopackAsset,
    ) -> Option<VelopackAsset> {
        let _cache_guard = cache_operation_lock(manager).ok()?;
        let installed = manager_installed_version(manager)?;
        let (pin, now) = production_pin_and_now().ok()?;
        let file_name = target.FileName.as_str();
        if check_plain_filename(file_name).is_err() || owned_full_version(file_name).is_none() {
            return None;
        }
        let pkg_dir = manager.get_packages_dir();
        let pkg_path = pkg_dir.join(file_name);
        if !pkg_path.exists() {
            return None;
        }
        match admit_dual_cached_package(
            &pkg_path,
            &self.inner.state_root,
            &pin,
            now,
            None,
            Some(&installed),
            true,
        ) {
            DualAdmission::Admitted(dual)
                if dual.package.identity.version.to_string() == target.Version =>
            {
                if let Err(error) =
                    retain_pending_with_auth(manager, &self.inner.state_root, &[file_name])
                {
                    tracing::warn!(target: "update", %error, "pending cache cleanup failed during renewal");
                    return None;
                }
                Some(into_admitted(dual).asset)
            }
            DualAdmission::DeferredExpired(_) => None,
            DualAdmission::Admitted(_) | DualAdmission::RetireInvalid(_) => {
                if let Err(error) =
                    retire_asset_and_offer(&pkg_dir, &self.inner.state_root, file_name)
                {
                    tracing::warn!(target: "update", %error, "failed retiring stale retained package");
                }
                None
            }
        }
    }

    /// The current honest snapshot (for the initial render on Settings open).
    pub fn view(&self) -> UpdateView {
        let explicit_allowed = observer_update::explicit_download_allowed(current_network_cost());
        self.inner
            .rt
            .lock()
            .expect("update rt")
            .state
            .view(explicit_allowed)
    }

    fn emit(&self) {
        let view = self.view();
        self.inner.notice.send_if_modified(|shown| {
            let changed = *shown != view.notice;
            *shown = view.notice;
            changed
        });
        let _ = self.inner.app.emit(UPDATE_EVENT, &view);
    }

    /// The tray menu's update line; it changes whenever the snapshot's notice does.
    pub fn notice(&self) -> tokio::sync::watch::Receiver<Option<UpdateNotice>> {
        self.inner.notice.subscribe()
    }

    fn persist(&self) {
        persist_runtime(&self.inner.rt, |doc| {
            let text = serde_json::to_string_pretty(doc).map_err(|e| e.to_string())?;
            if let Some(dir) = self.inner.state_path.parent() {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            let temporary = self.inner.state_path.with_extension("json.tmp");
            match std::fs::remove_file(&temporary) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.to_string()),
            }
            let mut file = std::fs::File::create_new(&temporary).map_err(|e| e.to_string())?;
            std::io::Write::write_all(&mut file, text.as_bytes()).map_err(|e| e.to_string())?;
            file.sync_all().map_err(|e| e.to_string())?;
            drop(file);
            std::fs::rename(&temporary, &self.inner.state_path).map_err(|e| e.to_string())
        })
        .unwrap_or_else(|error| {
            tracing::warn!(target: "update", path = %self.inner.state_path.display(), %error, "persist failed");
        });
    }

    /// Reduce a durable-affecting event, persist, and push the snapshot.
    fn apply(&self, event: UpdateEvent) {
        {
            let mut rt = self.inner.rt.lock().expect("update rt");
            reduce(&mut rt.state, event);
        }
        self.persist();
        self.emit();
    }

    /// Reduce a transient event (activity/progress only) and push — no disk write.
    fn signal(&self, event: UpdateEvent) {
        {
            let mut rt = self.inner.rt.lock().expect("update rt");
            reduce(&mut rt.state, event);
        }
        self.emit();
    }
    fn try_begin(&self) -> bool {
        self.inner
            .busy
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
    }
    fn end(&self) {
        self.inner.busy.store(false, Ordering::SeqCst);
    }

    // ── Intents ──────────────────────────────────────────────────────────────

    /// Start a check (manual or scheduled). No-op when there is no manager, an
    /// interrupted Setup restore of `update-auth/` is still pending, or an op
    /// is already in flight.
    pub fn check(&self) {
        if platform_win::setup_over::update_auth_restore_pending(&self.inner.state_root) {
            tracing::warn!(target: "update", operation = "check", "{RESTORE_PENDING_MSG}");
            return;
        }
        let manager = match &self.inner.manager {
            Some(m) => m.clone(),
            None => return,
        };
        if !self.try_begin() {
            return;
        }
        self.signal(UpdateEvent::CheckStarted);

        let ctrl = self.clone();
        std::thread::spawn(move || {
            if let Ok((pin, _)) = production_pin_and_now() {
                if let Err(e) = seed_installed_floor(&manager, &ctrl.inner.state_root, &pin) {
                    tracing::warn!(target: "update", operation = "check", error = %e, "floor check failed");
                    ctrl.apply(UpdateEvent::CheckFailed { now: now_secs() });
                    ctrl.end();
                    return;
                }
            }
            match manager.check_for_updates() {
                Ok(UpdateCheck::UpdateAvailable(mut info)) => {
                    force_full_package(&mut info);
                    let version = info.TargetFullRelease.Version.clone();
                    let notes = non_empty(&info.TargetFullRelease.NotesMarkdown);

                    // Probe retained on-disk package even when in-memory staged_asset is None
                    // (e.g. after offline restart under DeferredExpired). Zero package GETs!
                    if let Some(refreshed) =
                        ctrl.try_refresh_retained_target(&manager, &info.TargetFullRelease)
                    {
                        {
                            let mut rt = ctrl.inner.rt.lock().expect("update rt");
                            rt.staged_asset = Some(refreshed);
                            rt.available_info = None;
                            rt.last_automatic_failure_at = None;
                            reduce(
                                &mut rt.state,
                                UpdateEvent::CheckResult {
                                    now: now_secs(),
                                    result: CheckOutcome::UpdateAvailable {
                                        version: version.clone(),
                                        notes,
                                    },
                                },
                            );
                            reduce(
                                &mut rt.state,
                                UpdateEvent::Downloaded {
                                    version: version.clone(),
                                },
                            );
                        }
                        tracing::info!(
                            target: "update",
                            operation = "check",
                            result = "retained_package_renewed",
                            version = %version,
                            "renewed staged package authorization without re-downloading"
                        );
                        ctrl.persist();
                        ctrl.emit();
                        ctrl.end();
                        return;
                    }

                    // Reconcile any other staged package under the freshly committed policy.
                    ctrl.reconcile_staged_from_disk(&manager);

                    let staged_ver = ctrl
                        .inner
                        .rt
                        .lock()
                        .expect("update rt")
                        .staged_asset
                        .as_ref()
                        .and_then(|a| semver::Version::parse(&a.Version).ok());
                    let feed_ver = semver::Version::parse(&version).ok();
                    let replaces = match feed_ver {
                        Some(ref fv) => {
                            observer_update::feed_replaces_pending(staged_ver.as_ref(), fv)
                        }
                        None => false,
                    };

                    if replaces {
                        let base = info.BaseRelease.as_ref().map(|a| {
                            UpdateAssetDescriptor::new(&a.FileName, a.Version.to_string(), &a.Type)
                        });
                        let deltas = info
                            .DeltasToTarget
                            .iter()
                            .map(|a| {
                                UpdateAssetDescriptor::new(
                                    &a.FileName,
                                    a.Version.to_string(),
                                    &a.Type,
                                )
                            })
                            .collect();
                        let target = UpdateAssetDescriptor::new(
                            &info.TargetFullRelease.FileName,
                            info.TargetFullRelease.Version.to_string(),
                            &info.TargetFullRelease.Type,
                        );
                        let plan = classify_update_plan(base, deltas, target);
                        ctrl.inner.rt.lock().expect("update rt").available_info = Some(*info);
                        tracing::info!(
                            target: "update",
                            operation = "check",
                            result = "available",
                            version = %version,
                            plan = %format_update_plan(&plan),
                            "update check result"
                        );
                        ctrl.apply(UpdateEvent::CheckResult {
                            now: now_secs(),
                            result: CheckOutcome::UpdateAvailable { version, notes },
                        });
                        ctrl.end();

                        ctrl.scheduled_or_post_check(true);
                    } else {
                        ctrl.inner.rt.lock().expect("update rt").available_info = None;
                        tracing::info!(
                            target: "update",
                            operation = "check",
                            result = "up_to_date_pending_preserved",
                            version = %version,
                            "feed version does not replace pending package"
                        );
                        ctrl.apply(UpdateEvent::CheckResult {
                            now: now_secs(),
                            result: CheckOutcome::UpToDate,
                        });
                        ctrl.end();
                    }
                }
                Ok(UpdateCheck::NoUpdateAvailable) => {
                    ctrl.reconcile_staged_from_disk(&manager);
                    ctrl.inner.rt.lock().expect("update rt").available_info = None;
                    tracing::info!(
                        target: "update",
                        operation = "check",
                        result = "up_to_date",
                        "update check result"
                    );
                    ctrl.apply(UpdateEvent::CheckResult {
                        now: now_secs(),
                        result: CheckOutcome::UpToDate,
                    });
                    ctrl.end();
                }
                Ok(UpdateCheck::RemoteIsEmpty) => {
                    ctrl.reconcile_staged_from_disk(&manager);
                    ctrl.inner.rt.lock().expect("update rt").available_info = None;
                    tracing::info!(
                        target: "update",
                        operation = "check",
                        result = "empty",
                        "update check result"
                    );
                    ctrl.apply(UpdateEvent::CheckResult {
                        now: now_secs(),
                        result: CheckOutcome::Empty,
                    });
                    ctrl.end();
                }
                Err(e) => {
                    tracing::warn!(
                        target: "update",
                        operation = "check",
                        error = %e,
                        "update check failed"
                    );
                    // Stage 1 may have committed a revoking policy before Stage 2 failed.
                    ctrl.reconcile_staged_from_disk(&manager);
                    ctrl.apply(UpdateEvent::CheckFailed { now: now_secs() });
                    ctrl.end();
                }
            }
        });
    }

    /// Download the currently-available update (always downloads the full asset
    /// and enforces dual admission before staging). Explicit user action.
    pub fn download(&self) {
        let cost = current_network_cost();
        if !observer_update::explicit_download_allowed(cost) {
            return;
        }
        self.download_internal(false);
    }

    fn download_automatic(&self) {
        let (auto_download, cost) = {
            let rt = self.inner.rt.lock().expect("update rt");
            (rt.state.prefs.auto_download, current_network_cost())
        };
        if !observer_update::automatic_download_eligible(auto_download, cost) {
            if let Some(reason) = observer_update::cost_deferral(cost) {
                tracing::info!(
                    target: "update",
                    operation = "download_automatic",
                    deferral = ?reason,
                    "automatic download deferred due to network cost"
                );
                self.signal(UpdateEvent::DownloadDeferred { reason });
            }
            return;
        }
        self.download_internal(true);
    }

    fn download_internal(&self, automatic: bool) {
        if platform_win::setup_over::update_auth_restore_pending(&self.inner.state_root) {
            tracing::warn!(target: "update", operation = "download", "{RESTORE_PENDING_MSG}");
            return;
        }
        let manager = match &self.inner.manager {
            Some(m) => m.clone(),
            None => return,
        };
        let info = {
            let rt = self.inner.rt.lock().expect("update rt");
            let Some(info) = &rt.available_info else {
                return;
            };
            if !self.try_begin() {
                return;
            }
            info.clone()
        };
        self.signal(UpdateEvent::DownloadStarted);

        let (tx, rx) = mpsc::channel::<i16>();
        // Progress drainer — transient emits only (no disk write per percent).
        let ctrl_p = self.clone();
        std::thread::spawn(move || {
            while let Ok(pct) = rx.recv() {
                if pct >= 0 {
                    ctrl_p.signal(UpdateEvent::DownloadProgress(pct.min(100) as u8));
                }
            }
        });
        // Downloader.
        let ctrl = self.clone();
        std::thread::spawn(move || {
            let transfer_guard = AutomaticTransferGuard::new(automatic);
            {
                let mut rt = ctrl.inner.rt.lock().expect("update rt");
                rt.staged_asset = None;
                rt.state.staged = None;
            }
            match stage_full_package(&manager, &ctrl.inner.state_root, &info, Some(tx)) {
                Ok(staged) => {
                    let version = staged.Version.clone();
                    {
                        let mut rt = ctrl.inner.rt.lock().expect("update rt");
                        rt.staged_asset = Some(staged);
                        rt.available_info = None;
                        rt.last_automatic_failure_at = None;
                    }
                    tracing::info!(
                        target: "update",
                        operation = "download",
                        result = "success",
                        version = %version,
                        "update download result"
                    );
                    ctrl.apply(UpdateEvent::Downloaded { version });
                }
                Err(e) => {
                    tracing::warn!(
                        target: "update",
                        operation = "download",
                        error = %e,
                        "update download failed"
                    );
                    // A retirement can fail part way through. Reconstruct only
                    // what remains dual-authenticated rather than retaining a stale label.
                    let pending = select_admitted(&manager, &ctrl.inner.state_root)
                        .map(|admitted| admitted.asset);
                    {
                        let mut rt = ctrl.inner.rt.lock().expect("update rt");
                        rt.state.staged =
                            pending.as_ref().map(|asset| observer_update::StagedUpdate {
                                version: asset.Version.clone(),
                            });
                        rt.staged_asset = pending;
                    }
                    if automatic {
                        if let Some(reason) = observer_update::cost_deferral(current_network_cost())
                        {
                            ctrl.inner
                                .rt
                                .lock()
                                .expect("update rt")
                                .last_automatic_failure_at = None;
                            ctrl.signal(UpdateEvent::DownloadDeferred { reason });
                            drop(transfer_guard);
                            ctrl.end();
                            return;
                        }
                        let now = now_secs();
                        ctrl.inner
                            .rt
                            .lock()
                            .expect("update rt")
                            .last_automatic_failure_at = Some(now);
                    }
                    ctrl.apply(UpdateEvent::DownloadFailed);
                }
            }
            drop(transfer_guard);
            ctrl.end();
        });
    }

    /// Apply the staged update and relaunch into it. Does not return on success.
    pub fn install(&self) {
        if !self.try_begin() {
            return;
        }
        if platform_win::setup_over::update_auth_restore_pending(&self.inner.state_root) {
            tracing::warn!(target: "update", operation = "install", "{RESTORE_PENDING_MSG}");
            self.apply(UpdateEvent::InstallFailed);
            self.end();
            return;
        }
        let manager = match &self.inner.manager {
            Some(m) => m.clone(),
            None => {
                self.end();
                return;
            }
        };

        let cache_guard = match cache_operation_lock(&manager) {
            Ok(guard) => guard,
            Err(error) => {
                tracing::warn!(target: "update", %error, "apply deferred");
                self.apply(UpdateEvent::InstallFailed);
                self.end();
                return;
            }
        };

        let (pin, now) = match production_pin_and_now() {
            Ok(pair) => pair,
            Err(error) => {
                tracing::warn!(target: "update", %error, "update root pin unavailable");
                self.apply(UpdateEvent::InstallFailed);
                self.end();
                return;
            }
        };
        let Some(installed) = manager_installed_version(&manager) else {
            self.apply(UpdateEvent::InstallFailed);
            self.end();
            return;
        };
        let ctx = DualAuthContext {
            state_root: &self.inner.state_root,
            pin: &pin,
            now,
            minisign_key_override: None,
        };
        let scan = scan_dual_packages(&manager.get_packages_dir(), &installed, &ctx);
        let keep = keep_names_for_scan(&scan);
        let keep_refs: Vec<&str> = keep.iter().map(String::as_str).collect();

        let admitted = match scan.selected.map(into_admitted) {
            Some(a) => a,
            None => {
                if let Err(error) =
                    retain_pending_with_auth(&manager, &self.inner.state_root, &keep_refs)
                {
                    tracing::warn!(target: "update", %error, "rejected cache cleanup failed");
                }
                self.inner.rt.lock().expect("update rt").staged_asset = None;
                self.apply(UpdateEvent::PendingMissing);
                self.end();
                return;
            }
        };

        if let Err(error) = retain_pending_with_auth(&manager, &self.inner.state_root, &keep_refs) {
            tracing::warn!(target: "update", %error, "pending cleanup blocked apply");
            self.apply(UpdateEvent::InstallFailed);
            self.end();
            return;
        }

        self.signal(UpdateEvent::InstallStarted);
        tracing::info!(
            target: "update",
            operation = "apply_restart",
            result = "install_started",
            version = %admitted.asset.Version,
            "update apply result"
        );

        let ctrl = self.clone();
        std::thread::spawn(move || {
            let _cache_guard = cache_guard;
            let result = spawn_admitted(
                &manager,
                admitted,
                || {
                    #[cfg(feature = "browser-host")]
                    crate::browser::quiesce_for_update();
                },
                || {
                    #[cfg(feature = "browser-host")]
                    crate::browser::resume_after_update();
                },
            );
            match result {
                Ok(()) => {
                    // The update waits for this to exit.
                    tauri::async_runtime::block_on(crate::app::shutdown_sources());
                    std::process::exit(0)
                }
                Err(error) => {
                    tracing::warn!(target: "update", operation = "apply_restart", error = %error, "update apply failed");
                    ctrl.apply(UpdateEvent::InstallFailed);
                    ctrl.end();
                }
            }
        });
    }

    pub fn dismiss(&self) {
        {
            let mut rt = self.inner.rt.lock().expect("update rt");
            if self.inner.busy.load(Ordering::SeqCst) {
                return;
            }
            rt.available_info = None;
            reduce(&mut rt.state, UpdateEvent::Dismissed);
        }
        self.emit();
    }

    pub fn set_auto_check(&self, on: bool) {
        self.inner
            .rt
            .lock()
            .expect("update rt")
            .state
            .set_auto_check(on);
        self.persist();
        self.emit();
        if on {
            self.scheduled_or_post_check(false);
        }
    }

    pub fn set_auto_download(&self, on: bool) {
        self.inner
            .rt
            .lock()
            .expect("update rt")
            .state
            .set_auto_download(on);
        self.persist();
        self.emit();
        if on {
            self.scheduled_or_post_check(true);
        }
    }

    pub fn set_interval(&self, interval: CheckInterval) {
        self.inner
            .rt
            .lock()
            .expect("update rt")
            .state
            .set_interval(interval);
        self.persist();
        self.emit();
    }

    fn scheduled_or_post_check(&self, allow_download: bool) {
        let (due, action) = {
            let rt = self.inner.rt.lock().expect("update rt");
            if !rt.state.config_valid {
                return;
            }
            let in_flight = self.inner.busy.load(Ordering::SeqCst)
                || !matches!(rt.state.activity, UpdateActivity::Idle);
            let now = now_secs();
            let due = observer_update::check_is_due(
                now,
                rt.state.status.last_checked_at,
                rt.state.prefs.interval,
                rt.state.prefs.auto_check,
                in_flight,
            );
            let action = if due || !allow_download {
                None
            } else {
                scheduled_download_action_with_cost(
                    now,
                    &rt.state,
                    in_flight,
                    rt.available_info.is_some(),
                    rt.last_automatic_failure_at,
                    current_network_cost,
                )
            };
            (due, action)
        };

        if due {
            self.check();
        } else if let Some(action) = action {
            match action {
                ScheduledDownloadAction::Start => self.download_automatic(),
                ScheduledDownloadAction::Defer(reason) => {
                    tracing::info!(
                        target: "update",
                        operation = "scheduled_or_post_check",
                        deferral = ?reason,
                        "automatic download deferred due to network cost"
                    );
                    self.signal(UpdateEvent::DownloadDeferred { reason });
                }
            }
        }
    }

    fn scheduled_tick(&self) {
        self.scheduled_or_post_check(true);
    }

    /// Spawn the background-check timer: wake every [`TIMER_TICK`], fire a
    /// scheduled check or automatic download when due.
    pub fn spawn_timer(&self) {
        let ctrl = self.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                tokio::time::sleep(TIMER_TICK).await;
                ctrl.scheduled_tick();
            }
        });
    }
}

#[cfg(test)]
mod boundary_tests {
    use super::*;
    use pl_transport_win::release_signature::TestMinisignKey;
    use pl_transport_win::update_auth::{
        cached_trust_path, commit_verified_offer, commit_verified_trust,
        expected_windows_target_path, hex, offer_origin_path_for, read_staged_offer, sha256, sign1,
        sign_offer, verify_bundle_with_policy_bytes, write_staged_offer, Bundle, Offer, Policy,
        PolicySigner, Release, Scope, SigningKey, Target, ARCH_X86_64, DAY, KIND_FULL_PACKAGE,
        TRUST_BUNDLE_PATH, TYP_POLICY,
    };
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::OnceLock;
    use std::time::Instant;
    use velopack::sources::UpdateSource;

    const TEST_NOW: u64 = 1_796_515_200;

    #[test]
    fn scheduled_download_skips_network_cost_probe_when_not_eligible() {
        let mut state = observer_update::UpdateState::default();
        state.prefs.auto_download = false;
        let probes = std::cell::Cell::new(0usize);
        let probe = |cost: observer_update::NetworkCost| {
            let probes = &probes;
            move || {
                probes.set(probes.get() + 1);
                cost
            }
        };

        let unrestricted = observer_update::NetworkCost {
            kind: observer_update::NetworkCostKind::Unrestricted,
            roaming: false,
            background_restricted: false,
        };

        // auto_download=false -> 0 probes.
        assert_eq!(
            scheduled_download_action_with_cost(
                TEST_NOW,
                &state,
                false,
                true,
                None,
                probe(unrestricted)
            ),
            None
        );
        assert_eq!(probes.get(), 0);

        // auto_download=true, no available target -> 0 probes.
        state.prefs.auto_download = true;
        assert_eq!(
            scheduled_download_action_with_cost(
                TEST_NOW,
                &state,
                false,
                false,
                None,
                probe(unrestricted)
            ),
            None
        );
        assert_eq!(probes.get(), 0);

        // auto_download=true, target available, in_flight=true -> 0 probes.
        assert_eq!(
            scheduled_download_action_with_cost(
                TEST_NOW,
                &state,
                true,
                true,
                None,
                probe(unrestricted)
            ),
            None
        );
        assert_eq!(probes.get(), 0);

        // All preconditions met, unrestricted network -> 1 probe, Start.
        assert_eq!(
            scheduled_download_action_with_cost(
                TEST_NOW,
                &state,
                false,
                true,
                None,
                probe(unrestricted)
            ),
            Some(ScheduledDownloadAction::Start)
        );
        assert_eq!(probes.get(), 1);

        // All preconditions met, metered network -> 1 more probe, Defer(Metered).
        let metered = observer_update::NetworkCost {
            kind: observer_update::NetworkCostKind::Fixed,
            roaming: false,
            background_restricted: false,
        };
        assert_eq!(
            scheduled_download_action_with_cost(
                TEST_NOW,
                &state,
                false,
                true,
                None,
                probe(metered)
            ),
            Some(ScheduledDownloadAction::Defer(CostDeferral::Metered))
        );
        assert_eq!(probes.get(), 2);
    }
    const NAME: &str = "Solstone-2.0.34-full.nupkg";

    fn crc32(data: &[u8]) -> u32 {
        let mut crc = 0xffff_ffffu32;
        for &byte in data {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xedb8_8320 & mask);
            }
        }
        !crc
    }

    /// Minimal valid STORE (uncompressed) ZIP writer so tests build real `.nupkg`
    /// archives carrying `.nuspec`, `lib/app/solstone-windows-app.exe`, and `tools/Squirrel.exe`.
    fn build_store_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut central = Vec::new();
        for (name, data) in entries {
            let name_bytes = name.as_bytes();
            let offset = out.len() as u32;
            let crc = crc32(data);
            let len = data.len() as u32;
            // Local file header
            out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
            out.extend_from_slice(&20u16.to_le_bytes()); // version needed
            out.extend_from_slice(&0u16.to_le_bytes()); // flags
            out.extend_from_slice(&0u16.to_le_bytes()); // method: store
            out.extend_from_slice(&0u16.to_le_bytes()); // time
            out.extend_from_slice(&0u16.to_le_bytes()); // date
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&len.to_le_bytes());
            out.extend_from_slice(&len.to_le_bytes());
            out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes()); // extra len
            out.extend_from_slice(name_bytes);
            out.extend_from_slice(data);
            // Central directory header
            central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes()); // version made by
            central.extend_from_slice(&20u16.to_le_bytes()); // version needed
            central.extend_from_slice(&0u16.to_le_bytes()); // flags
            central.extend_from_slice(&0u16.to_le_bytes()); // method: store
            central.extend_from_slice(&0u16.to_le_bytes()); // time
            central.extend_from_slice(&0u16.to_le_bytes()); // date
            central.extend_from_slice(&crc.to_le_bytes());
            central.extend_from_slice(&len.to_le_bytes());
            central.extend_from_slice(&len.to_le_bytes());
            central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes()); // extra len
            central.extend_from_slice(&0u16.to_le_bytes()); // comment len
            central.extend_from_slice(&0u16.to_le_bytes()); // disk number
            central.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
            central.extend_from_slice(&0u32.to_le_bytes()); // external attrs
            central.extend_from_slice(&offset.to_le_bytes());
            central.extend_from_slice(name_bytes);
        }
        let cd_offset = out.len() as u32;
        let cd_size = central.len() as u32;
        out.extend_from_slice(&central);
        // End of central directory
        out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_offset.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    fn make_nupkg(version: &str, helper_bytes: &[u8]) -> Vec<u8> {
        let nuspec = format!(
            r#"<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://schemas.microsoft.com/packaging/2010/07/nuspec.xsd">
<metadata>
<id>Solstone</id>
<version>{version}</version>
<channel>win</channel>
<os>win</os>
<rid>win-x64</rid>
<machineArchitecture>x64</machineArchitecture>
<mainExe>solstone-windows-app.exe</mainExe>
</metadata>
</package>"#
        );
        build_store_zip(&[
            ("Solstone.nuspec", nuspec.as_bytes()),
            ("lib/app/solstone-windows-app.exe", b"app-exe-payload"),
            ("tools/Squirrel.exe", helper_bytes),
        ])
    }

    struct TestAuthority {
        root: SigningKey,
        leaf1: SigningKey,
        leaf2: SigningKey,
        pin: Root,
        minisign: TestMinisignKey,
    }

    impl TestAuthority {
        fn new(seed: &str) -> Self {
            let root = SigningKey::from_label(&format!("{seed}-root"));
            let leaf1 = SigningKey::from_label(&format!("{seed}-leaf1"));
            let leaf2 = SigningKey::from_label(&format!("{seed}-leaf2"));
            let pin = Root::new(1, root.public_key.clone()).unwrap();
            let minisign = TestMinisignKey::generate();
            Self {
                root,
                leaf1,
                leaf2,
                pin,
                minisign,
            }
        }

        fn trust_bundle(
            &self,
            generation: u64,
            signers: &[&SigningKey],
            revoked: &[&SigningKey],
            issued: u64,
            ttl: u64,
        ) -> Vec<u8> {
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
                root_generation: 1,
                root_kid: self.root.kid,
                generation,
                issued,
                expires: issued + ttl,
                signers: pol_signers,
                revoked: rev_kids,
            };
            let policy_bytes = sign1(&self.root, TYP_POLICY, &policy.to_payload()).unwrap();
            Bundle {
                policy: policy_bytes,
                transitions: Vec::new(),
            }
            .encode()
        }

        #[allow(clippy::too_many_arguments)]
        fn sign_offer_for(
            &self,
            leaf: &SigningKey,
            policy_gen: u64,
            seq: u64,
            version: [u64; 3],
            issued: u64,
            ttl: u64,
            pkg_bytes: &[u8],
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
                    length: pkg_bytes.len() as u64,
                    sha256: sha256(pkg_bytes),
                }],
                release,
                advisories: Vec::new(),
            };
            let bytes = sign_offer(leaf, &offer).unwrap();
            (bytes, offer)
        }

        fn commit_trust_and_offer(
            &self,
            state_root: &Path,
            trust_bytes: &[u8],
            offer_bytes: &[u8],
            offer: &Offer,
            now: u64,
        ) {
            let (vr, vp, vp_bytes) =
                verify_bundle_with_policy_bytes(trust_bytes, &self.pin, now).unwrap();
            commit_verified_trust(state_root, &self.pin, trust_bytes, &vr, &vp, &vp_bytes).unwrap();
            commit_verified_offer(
                state_root,
                &self.pin,
                LANE_RELEASE,
                &vp,
                &vp_bytes,
                offer_bytes,
                offer,
            )
            .unwrap();
        }

        fn stage_pair(&self, root: &Path, file_name: &str, pkg_bytes: &[u8], offer_bytes: &[u8]) {
            let packages = root.join("packages");
            std::fs::create_dir_all(&packages).unwrap();
            std::fs::write(packages.join(file_name), pkg_bytes).unwrap();
            let sig = self.minisign.sign_package(file_name, pkg_bytes);
            std::fs::write(packages.join(format!("{file_name}.minisig")), sig).unwrap();
            write_staged_offer(root, file_name, offer_bytes).unwrap();
        }

        fn ctx<'a>(&'a self, state_root: &'a Path, now: u64) -> DualAuthContext<'a> {
            DualAuthContext {
                state_root,
                pin: &self.pin,
                now,
                minisign_key_override: Some(&self.minisign.public_key_text),
            }
        }
    }

    fn update_info_for(version: &str, file_name: &str, pkg: &[u8]) -> UpdateInfo {
        UpdateInfo {
            TargetFullRelease: VelopackAsset {
                PackageId: "Solstone".to_string(),
                Version: version.to_string(),
                Type: "Full".to_string(),
                FileName: file_name.to_string(),
                Size: pkg.len() as u64,
                SHA256: hex(&sha256(pkg)).to_ascii_uppercase(),
                ..Default::default()
            },
            BaseRelease: None,
            DeltasToTarget: Vec::new(),
            IsDowngrade: false,
        }
    }

    fn server(
        requests: usize,
        reply: impl Fn(&str) -> Vec<u8> + Send + 'static,
    ) -> (String, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let worker = std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(10);
            for _ in 0..requests {
                let mut stream = loop {
                    match listener.accept() {
                        Ok((stream, _)) => break stream,
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            assert!(
                                Instant::now() < deadline,
                                "expected HTTP request did not arrive"
                            );
                            std::thread::sleep(Duration::from_millis(10));
                        }
                        Err(error) => panic!("HTTP fixture failed: {error}"),
                    }
                };
                stream.set_nonblocking(false).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut request = [0u8; 4096];
                let count = stream.read(&mut request).unwrap();
                let request = String::from_utf8_lossy(&request[..count]);
                stream.write_all(&reply(&request)).unwrap();
            }
        });
        (base, worker)
    }

    fn http_ok(body: &[u8]) -> Vec<u8> {
        let mut reply = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )
        .into_bytes();
        reply.extend_from_slice(body);
        reply
    }

    fn recorder() -> &'static Path {
        static RECORDER: OnceLock<PathBuf> = OnceLock::new();
        RECORDER.get_or_init(|| {
            let root = tempfile::tempdir().unwrap().keep();
            let source = root.join("recorder.rs");
            std::fs::write(
                &source,
                r#"fn main() {
                let destination = std::env::current_exe().unwrap().with_extension("argv");
                std::fs::write(destination, std::env::args().skip(1).collect::<Vec<_>>().join("\n")).unwrap();
            }"#,
            )
            .unwrap();
            let executable = root.join("recorder.exe");
            assert!(std::process::Command::new("rustc")
                .args(["--edition=2021"])
                .arg(source)
                .arg("-o")
                .arg(&executable)
                .status()
                .unwrap()
                .success());
            executable
        })
    }

    fn manager_with_source_version(
        root: &Path,
        source: impl UpdateSource + 'static,
        helper_bytes: &[u8],
        version: &str,
    ) -> UpdateManager {
        let packages = root.join("packages");
        let current = root.join("current");
        std::fs::create_dir_all(&packages).unwrap();
        std::fs::create_dir_all(&current).unwrap();
        let helper = root.join("Update.exe");
        std::fs::write(&helper, helper_bytes).unwrap();
        let manifest = current.join("sq.version");
        std::fs::write(
            &manifest,
            format!("<package><metadata><id>Solstone</id><version>{version}</version><channel>win</channel><mainExe>solstone-windows-app.exe</mainExe></metadata></package>"),
        )
        .unwrap();
        UpdateManager::new(
            source,
            Some(UpdateOptions {
                ExplicitChannel: Some("win".to_string()),
                MaximumDeltasBeforeFallback: -1,
                ..Default::default()
            }),
            Some(velopack::locator::VelopackLocatorConfig {
                RootAppDir: root.to_path_buf(),
                UpdateExePath: helper,
                PackagesDir: packages,
                ManifestPath: manifest,
                CurrentBinaryDir: current,
                IsPortable: true,
            }),
        )
        .unwrap()
    }

    fn fixture_manager(
        root: &Path,
        base: &str,
        auth: &TestAuthority,
        helper_bytes: &[u8],
        version: &str,
        now: u64,
    ) -> UpdateManager {
        let source = R2FeedSource::fixture(
            base.to_string(),
            root.to_path_buf(),
            auth.minisign.public_key_text.clone(),
            auth.pin.clone(),
            now,
        );
        manager_with_source_version(root, source, helper_bytes, version)
    }

    fn reopen(text: &str) -> UpdateState {
        let doc = observer_update::load_update_document(text).unwrap();
        UpdateState::from_document(observer_update::open_update_document(doc), true)
    }

    fn save(state: &UpdateState) -> String {
        let rt = Mutex::new(Runtime {
            state: state.clone(),
            available_info: None,
            staged_asset: None,
            last_automatic_failure_at: None,
        });
        let mut saved = String::new();
        persist_runtime(&rt, |doc| {
            saved = serde_json::to_string(doc).unwrap();
            Ok(())
        })
        .unwrap();
        saved
    }

    fn empty_scan() -> DualCacheScan {
        DualCacheScan {
            selected: None,
            deferred_expired: Vec::new(),
            rejected: false,
            last_deferred_reason: None,
        }
    }

    #[test]
    fn old_results_survive_two_restarts_without_inventing_a_check_or_package() {
        use observer_update::{Recovery, UpdateDisplay};
        // Both 2.0.84 and 2.0.85 wrote this shape. Neither can tell a
        // dismissed failure from a successful "up_to_date" check.
        for (outcome, version, failed, display, recovery) in [
            ("found", Some("2.0.85"), false, UpdateDisplay::Quiet, None),
            ("up_to_date", None, false, UpdateDisplay::Quiet, None),
            (
                "failed",
                None,
                false,
                UpdateDisplay::Failed,
                Some(Recovery::Check),
            ),
            (
                "failed",
                Some("2.0.86"),
                true,
                UpdateDisplay::FailedWithAvailable,
                Some(Recovery::Check),
            ),
            (
                "staged",
                Some("2.0.86"),
                false,
                UpdateDisplay::Failed,
                Some(Recovery::Install),
            ),
            (
                "found",
                Some("2.0.85"),
                true,
                UpdateDisplay::Failed,
                Some(Recovery::Install),
            ),
        ] {
            let mut text = serde_json::json!({
                "prefs":{"auto_check":false,"interval":"week","auto_download":false},
                "status":{"last_checked_at":123,"last_check_outcome":outcome,
                    "available_version":version,"failed_with_available":failed},
                "daily_background":true,
                "explicit_choices":{"auto_check":false,"interval":"week","auto_download":false}
            })
            .to_string();
            for _ in 0..2 {
                let mut s = reopen(&text);
                s.reconcile_installed_version(&semver::Version::parse("2.0.84").unwrap());
                assert!(restore_pending(&mut s, Some(empty_scan()), Ok(())).is_none());
                let v = s.view(true);
                assert_eq!((v.display, v.recovery), (display, recovery));
                assert_eq!(v.actions.can_dismiss, recovery.is_some());
                assert_eq!(v.actions.can_retry, recovery == Some(Recovery::Check));
                assert!(
                    !v.actions.can_download && !v.actions.can_install && v.actions.can_check_now
                );
                assert_eq!(v.last_checked_at, Some(123));
                assert_eq!(v.available_version.as_deref(), version);
                assert!(!v.prefs.auto_check && !v.prefs.auto_download);
                let saved = s.status.clone();
                if recovery.is_some() {
                    reduce(&mut s, UpdateEvent::Dismissed);
                    assert_eq!(s.view(true).display, UpdateDisplay::Quiet);
                    assert_eq!(s.notice(), None);
                }
                text = save(&s);
                assert_eq!(reopen(&text).status, saved);
            }
        }
    }

    #[test]
    fn startup_package_errors_override_quiet_history() {
        for (rejected, expired, cleanup) in [
            (true, false, Ok(())),
            (false, true, Ok(())),
            (false, false, Err("cleanup".to_owned())),
        ] {
            let mut s = reopen(r#"{"status":{"last_check_outcome":"up_to_date"}}"#);
            let mut scan = empty_scan();
            scan.rejected = rejected;
            if expired {
                scan.deferred_expired.push(NAME.to_owned());
            }
            assert!(restore_pending(&mut s, Some(scan), cleanup).is_none());
            assert_eq!(s.notice(), Some(UpdateNotice::InstallFailed));
            assert!(!s.view(true).actions.can_install);
        }
    }

    #[test]
    fn persistence_holds_live_state_through_write_and_keeps_later_owner_edit() {
        let runtime = Arc::new(Mutex::new(Runtime {
            state: UpdateState::new(),
            available_info: None,
            staged_asset: None,
            last_automatic_failure_at: None,
        }));
        let (ready_tx, ready_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let writer_runtime = runtime.clone();
        let writer = std::thread::spawn(move || {
            persist_runtime(&writer_runtime, |_| {
                ready_tx.send(()).unwrap();
                release_rx.recv().unwrap();
                Ok(())
            })
        });
        ready_rx.recv().unwrap();
        assert!(matches!(
            runtime.try_lock(),
            Err(std::sync::TryLockError::WouldBlock)
        ));
        release_tx.send(()).unwrap();
        writer.join().unwrap().unwrap();
        runtime.lock().unwrap().state.set_auto_download(false);
        let mut saved = String::new();
        persist_runtime(&runtime, |doc| {
            saved = serde_json::to_string(doc).unwrap();
            Ok(())
        })
        .unwrap();
        let reopened = observer_update::open_update_document(
            observer_update::load_update_document(&saved).unwrap(),
        );
        assert!(!reopened.prefs.auto_download);
        assert_eq!(
            reopened.explicit_choices.unwrap().auto_download,
            Some(false)
        );
    }

    #[test]
    fn failed_retirement_blocks_transfer_and_helper_extraction() {
        #[derive(Clone)]
        struct NoDownload(Arc<std::sync::atomic::AtomicUsize>);
        impl UpdateSource for NoDownload {
            fn get_release_feed(
                &self,
                _: &str,
                _: &velopack::bundle::Manifest,
                _: &str,
            ) -> Result<velopack::VelopackAssetFeed, velopack::Error> {
                unreachable!()
            }
            fn download_release_entry(
                &self,
                _: &VelopackAsset,
                _: &Path,
                _: Option<mpsc::Sender<i16>>,
            ) -> Result<(), velopack::Error> {
                self.0.fetch_add(1, Ordering::SeqCst);
                Err(velopack::Error::Other("unexpected transfer".into()))
            }
        }
        let auth = TestAuthority::new("retire-block");
        let pkg = make_nupkg("2.0.35", b"incumbent helper");
        let root = tempfile::tempdir().unwrap();
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let manager = manager_with_source_version(
            root.path(),
            NoDownload(calls.clone()),
            b"incumbent helper",
            "2.0.33",
        );
        let old = root.path().join("packages").join(NAME);
        std::fs::create_dir(&old).unwrap();
        let next = update_info_for("2.0.35", "Solstone-2.0.35-full.nupkg", &pkg);
        let error = stage_full_package_with_context(
            &manager,
            &next,
            None,
            &auth.ctx(root.path(), TEST_NOW),
        )
        .unwrap_err();
        assert!(error.contains("cleanup failed"));
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        assert!(old.is_dir());
        assert_eq!(
            std::fs::read(root.path().join("Update.exe")).unwrap(),
            b"incumbent helper"
        );
    }

    #[test]
    fn shared_staging_keeps_a_newer_authenticated_pending_release() {
        let auth = TestAuthority::new("keep-newer");
        let pkg = make_nupkg("2.0.34", b"incumbent helper");
        let trust = auth.trust_bundle(1, &[&auth.leaf1], &[], TEST_NOW, 30 * DAY);
        let (offer_bytes, offer) =
            auth.sign_offer_for(&auth.leaf1, 1, 1, [2, 0, 34], TEST_NOW, 10 * DAY, &pkg);
        let root = tempfile::tempdir().unwrap();
        let manager = fixture_manager(
            root.path(),
            "http://127.0.0.1:9",
            &auth,
            b"incumbent helper",
            "2.0.32",
            TEST_NOW,
        );
        auth.commit_trust_and_offer(root.path(), &trust, &offer_bytes, &offer, TEST_NOW);
        auth.stage_pair(root.path(), NAME, &pkg, &offer_bytes);

        let older_pkg = make_nupkg("2.0.33", b"incumbent helper");
        let older_offer = update_info_for("2.0.33", "Solstone-2.0.33-full.nupkg", &older_pkg);
        let staged = stage_full_package_with_context(
            &manager,
            &older_offer,
            None,
            &auth.ctx(root.path(), TEST_NOW),
        )
        .unwrap();
        assert_eq!(staged.Version, "2.0.34");
        assert_eq!(
            std::fs::read(root.path().join("packages").join(NAME)).unwrap(),
            pkg
        );
        assert!(!root
            .path()
            .join("packages")
            .join(&older_offer.TargetFullRelease.FileName)
            .exists());
    }

    #[test]
    fn manager_check_ignores_delta_and_refuses_downgrade_without_committing_watermark() {
        let auth = TestAuthority::new("check-delta-down");
        let pkg35 = make_nupkg("2.0.35", b"helper");
        let trust = auth.trust_bundle(1, &[&auth.leaf1], &[], TEST_NOW, 30 * DAY);
        let (offer35, _) =
            auth.sign_offer_for(&auth.leaf1, 1, 10, [2, 0, 35], TEST_NOW, 10 * DAY, &pkg35);
        let asset =
            update_info_for("2.0.35", "Solstone-2.0.35-full.nupkg", &pkg35).TargetFullRelease;
        let mut delta = asset.clone();
        delta.Type = "Delta".to_string();
        delta.FileName = "Solstone-2.0.35-delta.nupkg".to_string();
        let feed_body = serde_json::to_vec(&serde_json::json!({"Assets": [asset, delta]})).unwrap();
        let offer_path = offer_origin_path_for(PRODUCT_WINDOWS_X86_64, LANE_RELEASE);

        let (t1, o1, f1, op1) = (
            trust.clone(),
            offer35.clone(),
            feed_body.clone(),
            offer_path.clone(),
        );
        let (base, worker) = server(3, move |req| {
            let line = req.lines().next().unwrap_or("");
            if line.contains(TRUST_BUNDLE_PATH) {
                http_ok(&t1)
            } else if line.contains(&op1) {
                http_ok(&o1)
            } else {
                http_ok(&f1)
            }
        });
        let root = tempfile::tempdir().unwrap();
        let manager = fixture_manager(root.path(), &base, &auth, b"helper", "2.0.33", TEST_NOW);
        let UpdateCheck::UpdateAvailable(info) = manager.check_for_updates().unwrap() else {
            panic!("new full release expected");
        };
        assert!(info.BaseRelease.is_none());
        assert!(info.DeltasToTarget.is_empty());
        worker.join().unwrap();

        // Fresh install at 2.0.40 seeing valid 2.0.35 offer returns downgrade-refused
        // AND does not record sequence 10 or accepted_release in state.json.
        let (base2, worker2) = server(2, move |req| {
            let line = req.lines().next().unwrap_or("");
            if line.contains(TRUST_BUNDLE_PATH) {
                http_ok(&trust)
            } else {
                http_ok(&offer35)
            }
        });
        let root2 = tempfile::tempdir().unwrap();
        let mgr2 = fixture_manager(root2.path(), &base2, &auth, b"helper", "2.0.40", TEST_NOW);
        let err = match mgr2.check_for_updates() {
            Ok(_) => panic!("expected downgrade-refused error"),
            Err(err) => err.to_string(),
        };
        assert!(err.contains("downgrade-refused"), "got {err}");
        worker2.join().unwrap();
        let st = read_state(root2.path(), &auth.pin).unwrap().unwrap();
        assert_eq!(st.policy_generation, 1);
        assert!(st
            .lane_state(PRODUCT_WINDOWS_X86_64, LANE_RELEASE)
            .is_none());
    }

    #[test]
    fn startup_and_cli_apply_enforce_dual_auth_helper_hash_and_retire_pre_bridge_only_above_installed(
    ) {
        let auth = TestAuthority::new("apply-dual");
        let rec_bytes = std::fs::read(recorder()).unwrap();
        let pkg = make_nupkg("2.0.34", &rec_bytes);
        let trust = auth.trust_bundle(1, &[&auth.leaf1], &[], TEST_NOW, 30 * DAY);
        let (offer_bytes, offer) =
            auth.sign_offer_for(&auth.leaf1, 1, 1, [2, 0, 34], TEST_NOW, 10 * DAY, &pkg);

        let root = tempfile::tempdir().unwrap();
        let manager = fixture_manager(
            root.path(),
            "http://127.0.0.1:9",
            &auth,
            &rec_bytes,
            "2.0.33",
            TEST_NOW,
        );
        let packages = root.path().join("packages");
        let installed_pkg = packages.join("Solstone-2.0.33-full.nupkg");
        std::fs::write(&installed_pkg, b"retained installed cache").unwrap();

        // Pre-bridge staged package (> installed) with valid minisign but no PQ offer -> retired.
        let pre_bridge = packages.join("Solstone-2.0.99-full.nupkg");
        let pre_pkg = make_nupkg("2.0.99", &rec_bytes);
        std::fs::write(&pre_bridge, &pre_pkg).unwrap();
        std::fs::write(
            packages.join("Solstone-2.0.99-full.nupkg.minisig"),
            auth.minisign
                .sign_package("Solstone-2.0.99-full.nupkg", &pre_pkg),
        )
        .unwrap();
        let quiesced = std::cell::Cell::new(0);
        assert!(matches!(
            apply_from_cache(
                &manager,
                &auth.ctx(root.path(), TEST_NOW),
                || quiesced.set(quiesced.get() + 1),
                || {}
            ),
            ApplyOutcome::Failed(_)
        ));
        assert_eq!(quiesced.get(), 0);
        assert!(
            !pre_bridge.exists(),
            "pre-bridge staged > installed must retire"
        );
        assert!(
            installed_pkg.exists(),
            "installed <= running must remain untouched"
        );

        // A tampered Update.exe is never spawned: it is replaced with the
        // verified package's helper before quiesce, and only then spawned.
        auth.commit_trust_and_offer(root.path(), &trust, &offer_bytes, &offer, TEST_NOW);
        auth.stage_pair(root.path(), NAME, &pkg, &offer_bytes);
        let mut tampered_helper = rec_bytes.clone();
        tampered_helper[0] ^= 0xff;
        std::fs::write(root.path().join("Update.exe"), &tampered_helper).unwrap();
        assert!(matches!(
            apply_from_cache(
                &manager,
                &auth.ctx(root.path(), TEST_NOW),
                || quiesced.set(quiesced.get() + 1),
                || {}
            ),
            ApplyOutcome::Started
        ));
        assert_eq!(quiesced.get(), 1);
        assert_eq!(
            std::fs::read(root.path().join("Update.exe")).unwrap(),
            rec_bytes
        );
    }

    #[test]
    fn deferred_expired_survives_offline_restart_and_renews_with_zero_package_gets() {
        let auth = TestAuthority::new("expired-renew");
        let pkg = make_nupkg("2.0.34", b"helper");
        let trust = auth.trust_bundle(1, &[&auth.leaf1], &[], TEST_NOW, 90 * DAY);
        let (offer1_bytes, offer1) =
            auth.sign_offer_for(&auth.leaf1, 1, 1, [2, 0, 34], TEST_NOW, 10 * DAY, &pkg);
        let root = tempfile::tempdir().unwrap();
        let later = TEST_NOW + 11 * DAY;

        auth.commit_trust_and_offer(root.path(), &trust, &offer1_bytes, &offer1, TEST_NOW);
        auth.stage_pair(root.path(), NAME, &pkg, &offer1_bytes);

        let mgr_offline = fixture_manager(
            root.path(),
            "http://127.0.0.1:9",
            &auth,
            b"helper",
            "2.0.33",
            later,
        );
        let outcome = apply_from_cache(&mgr_offline, &auth.ctx(root.path(), later), || {}, || {});
        assert!(matches!(outcome, ApplyOutcome::Failed(ref m) if m.contains("expired")));
        // Retained intact for online renewal!
        assert!(root.path().join("packages").join(NAME).exists());
        assert!(root
            .path()
            .join("packages")
            .join(format!("{NAME}.minisig"))
            .exists());
        assert!(read_staged_offer(root.path(), NAME).unwrap().is_some());

        // Online check brings renewed offer seq 2 for the exact same bytes.
        let (offer2_bytes, _) =
            auth.sign_offer_for(&auth.leaf1, 1, 2, [2, 0, 34], later, 10 * DAY, &pkg);
        let asset = update_info_for("2.0.34", NAME, &pkg).TargetFullRelease;
        let feed_body = serde_json::to_vec(&serde_json::json!({"Assets": [asset]})).unwrap();
        let offer_path = offer_origin_path_for(PRODUCT_WINDOWS_X86_64, LANE_RELEASE);
        let pkg_gets = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let pkg_gets_c = pkg_gets.clone();
        let (t1, o2, f1, op1) = (trust, offer2_bytes.clone(), feed_body, offer_path);
        let (base, worker) = server(3, move |req| {
            let line = req.lines().next().unwrap_or("");
            if line.contains(".nupkg") {
                pkg_gets_c.fetch_add(1, Ordering::SeqCst);
            }
            if line.contains(TRUST_BUNDLE_PATH) {
                http_ok(&t1)
            } else if line.contains(&op1) {
                http_ok(&o2)
            } else {
                http_ok(&f1)
            }
        });
        let mgr_online = fixture_manager(root.path(), &base, &auth, b"helper", "2.0.33", later);
        let UpdateCheck::UpdateAvailable(info) = mgr_online.check_for_updates().unwrap() else {
            panic!("expected update available");
        };
        let staged = stage_full_package_with_context(
            &mgr_online,
            &info,
            None,
            &auth.ctx(root.path(), later),
        )
        .unwrap();
        worker.join().unwrap();
        assert_eq!(staged.Version, "2.0.34");
        assert_eq!(
            pkg_gets.load(Ordering::SeqCst),
            0,
            "renewal must make 0 .nupkg GETs"
        );
        assert_eq!(
            read_staged_offer(root.path(), NAME).unwrap().unwrap(),
            offer2_bytes
        );
    }

    /// Velopack saves a downloaded package before it replaces `Update.exe`, so an
    /// app stopped in between leaves an authenticated staged package next to the
    /// previous helper (extraction is temp-then-rename), or in principle a missing
    /// or short one. Apply must put the package's own helper back and start,
    /// rather than refuse on every later attempt.
    #[test]
    fn apply_repairs_a_helper_left_by_an_interrupted_extraction() {
        let auth = TestAuthority::new("helper-repair");
        let rec_bytes = std::fs::read(recorder()).unwrap();
        let pkg = make_nupkg("2.0.34", &rec_bytes);
        let trust = auth.trust_bundle(1, &[&auth.leaf1], &[], TEST_NOW, 30 * DAY);
        let (offer_bytes, offer) =
            auth.sign_offer_for(&auth.leaf1, 1, 1, [2, 0, 34], TEST_NOW, 10 * DAY, &pkg);
        for helper_state in ["previous", "missing", "truncated"] {
            let root = tempfile::tempdir().unwrap();
            let manager = fixture_manager(
                root.path(),
                "http://127.0.0.1:9",
                &auth,
                b"previous helper",
                "2.0.33",
                TEST_NOW,
            );
            auth.commit_trust_and_offer(root.path(), &trust, &offer_bytes, &offer, TEST_NOW);
            auth.stage_pair(root.path(), NAME, &pkg, &offer_bytes);
            let helper = root.path().join("Update.exe");
            match helper_state {
                "previous" => std::fs::write(
                    root.path().join(".Update.exe.tmp.1.1.0"),
                    &rec_bytes[..rec_bytes.len() / 2],
                )
                .unwrap(),
                "missing" => std::fs::remove_file(&helper).unwrap(),
                _ => std::fs::write(&helper, &rec_bytes[..rec_bytes.len() / 2]).unwrap(),
            }
            let quiesced = std::cell::Cell::new(0);

            assert!(
                matches!(
                    apply_from_cache(
                        &manager,
                        &auth.ctx(root.path(), TEST_NOW),
                        || quiesced.set(quiesced.get() + 1),
                        || {}
                    ),
                    ApplyOutcome::Started
                ),
                "{helper_state} helper: apply must repair it and start"
            );
            assert_eq!(quiesced.get(), 1, "{helper_state}");
            assert_eq!(
                std::fs::read(&helper).ok().as_deref(),
                Some(rec_bytes.as_slice()),
                "{helper_state} helper: Update.exe must be the package's helper"
            );
        }
    }

    #[test]
    fn apply_repairs_the_helper_from_the_newest_pending_package() {
        let auth = TestAuthority::new("helper-newest");
        let rec_bytes = std::fs::read(recorder()).unwrap();
        let mut older_helper = rec_bytes.clone();
        older_helper[0] ^= 0xff;
        let older = make_nupkg("2.0.34", &older_helper);
        let newer_name = "Solstone-2.0.35-full.nupkg";
        let newer = make_nupkg("2.0.35", &rec_bytes);
        let trust = auth.trust_bundle(1, &[&auth.leaf1], &[], TEST_NOW, 30 * DAY);
        let (older_offer_bytes, _) =
            auth.sign_offer_for(&auth.leaf1, 1, 1, [2, 0, 34], TEST_NOW, 10 * DAY, &older);
        let (newer_offer_bytes, newer_offer) =
            auth.sign_offer_for(&auth.leaf1, 1, 2, [2, 0, 35], TEST_NOW, 10 * DAY, &newer);
        let root = tempfile::tempdir().unwrap();
        let manager = fixture_manager(
            root.path(),
            "http://127.0.0.1:9",
            &auth,
            &older_helper,
            "2.0.33",
            TEST_NOW,
        );
        auth.commit_trust_and_offer(
            root.path(),
            &trust,
            &newer_offer_bytes,
            &newer_offer,
            TEST_NOW,
        );
        auth.stage_pair(root.path(), NAME, &older, &older_offer_bytes);
        auth.stage_pair(root.path(), newer_name, &newer, &newer_offer_bytes);

        assert!(matches!(
            apply_from_cache(&manager, &auth.ctx(root.path(), TEST_NOW), || {}, || {}),
            ApplyOutcome::Started
        ));
        assert_eq!(
            std::fs::read(root.path().join("Update.exe")).unwrap(),
            rec_bytes
        );
    }

    #[test]
    fn apply_leaves_a_matching_helper_untouched() {
        let auth = TestAuthority::new("helper-intact");
        let rec_bytes = std::fs::read(recorder()).unwrap();
        let pkg = make_nupkg("2.0.34", &rec_bytes);
        let trust = auth.trust_bundle(1, &[&auth.leaf1], &[], TEST_NOW, 30 * DAY);
        let (offer_bytes, offer) =
            auth.sign_offer_for(&auth.leaf1, 1, 1, [2, 0, 34], TEST_NOW, 10 * DAY, &pkg);
        let root = tempfile::tempdir().unwrap();
        let manager = fixture_manager(
            root.path(),
            "http://127.0.0.1:9",
            &auth,
            &rec_bytes,
            "2.0.33",
            TEST_NOW,
        );
        auth.commit_trust_and_offer(root.path(), &trust, &offer_bytes, &offer, TEST_NOW);
        auth.stage_pair(root.path(), NAME, &pkg, &offer_bytes);
        let helper = root.path().join("Update.exe");
        let marker = UNIX_EPOCH + Duration::from_secs(1_600_000_000);
        std::fs::OpenOptions::new()
            .write(true)
            .open(&helper)
            .unwrap()
            .set_modified(marker)
            .unwrap();

        assert!(matches!(
            apply_from_cache(&manager, &auth.ctx(root.path(), TEST_NOW), || {}, || {}),
            ApplyOutcome::Started
        ));
        assert_eq!(
            std::fs::metadata(&helper).unwrap().modified().unwrap(),
            marker,
            "a matching helper is not rewritten"
        );
    }

    #[test]
    fn apply_refuses_when_the_helper_cannot_be_repaired_and_keeps_the_package() {
        let auth = TestAuthority::new("helper-blocked");
        let rec_bytes = std::fs::read(recorder()).unwrap();
        let pkg = make_nupkg("2.0.34", &rec_bytes);
        let trust = auth.trust_bundle(1, &[&auth.leaf1], &[], TEST_NOW, 30 * DAY);
        let (offer_bytes, offer) =
            auth.sign_offer_for(&auth.leaf1, 1, 1, [2, 0, 34], TEST_NOW, 10 * DAY, &pkg);
        let root = tempfile::tempdir().unwrap();
        let manager = fixture_manager(
            root.path(),
            "http://127.0.0.1:9",
            &auth,
            b"previous helper",
            "2.0.33",
            TEST_NOW,
        );
        auth.commit_trust_and_offer(root.path(), &trust, &offer_bytes, &offer, TEST_NOW);
        auth.stage_pair(root.path(), NAME, &pkg, &offer_bytes);
        let helper = root.path().join("Update.exe");
        std::fs::remove_file(&helper).unwrap();
        std::fs::create_dir(&helper).unwrap();
        let quiesced = std::cell::Cell::new(0);
        let ctx = auth.ctx(root.path(), TEST_NOW);

        assert!(matches!(
            apply_from_cache(&manager, &ctx, || quiesced.set(quiesced.get() + 1), || {}),
            ApplyOutcome::Failed(_)
        ));
        assert_eq!(quiesced.get(), 0);
        assert!(helper.is_dir());
        assert!(!root.path().join("Update.argv").exists());
        assert!(root.path().join("packages").join(NAME).exists());
        assert!(read_staged_offer(root.path(), NAME).unwrap().is_some());

        // Once the path is free again, the next apply repairs and starts.
        std::fs::remove_dir(&helper).unwrap();
        assert!(matches!(
            apply_from_cache(&manager, &ctx, || quiesced.set(quiesced.get() + 1), || {}),
            ApplyOutcome::Started
        ));
        assert_eq!(std::fs::read(&helper).unwrap(), rec_bytes);
    }

    #[test]
    fn helper_repair_is_verified_against_the_admitted_digest() {
        let root = tempfile::tempdir().unwrap();
        let package = root.path().join(NAME);
        std::fs::write(&package, make_nupkg("2.0.34", b"package helper")).unwrap();
        let update_exe = root.path().join("Update.exe");
        std::fs::write(&update_exe, b"previous helper").unwrap();

        // Extracted bytes that differ from the admitted digest are never handed back.
        assert!(verified_helper_for(&update_exe, &package, &sha256(b"admitted helper")).is_err());
        assert!(verified_helper_for(&update_exe, &package, &sha256(b"package helper")).is_ok());
    }

    #[test]
    fn apply_refuses_tampered_package_bytes_without_touching_the_helper() {
        let auth = TestAuthority::new("helper-tamper");
        let rec_bytes = std::fs::read(recorder()).unwrap();
        let pkg = make_nupkg("2.0.34", &rec_bytes);
        let trust = auth.trust_bundle(1, &[&auth.leaf1], &[], TEST_NOW, 30 * DAY);
        let (offer_bytes, offer) =
            auth.sign_offer_for(&auth.leaf1, 1, 1, [2, 0, 34], TEST_NOW, 10 * DAY, &pkg);
        let mut other_helper = rec_bytes.clone();
        other_helper[0] ^= 0xff;
        let tampered = make_nupkg("2.0.34", &other_helper);
        let root = tempfile::tempdir().unwrap();
        let manager = fixture_manager(
            root.path(),
            "http://127.0.0.1:9",
            &auth,
            b"previous helper",
            "2.0.33",
            TEST_NOW,
        );
        auth.commit_trust_and_offer(root.path(), &trust, &offer_bytes, &offer, TEST_NOW);
        auth.stage_pair(root.path(), NAME, &pkg, &offer_bytes);
        // Same name and signature files, different bytes.
        std::fs::write(root.path().join("packages").join(NAME), &tampered).unwrap();
        let quiesced = std::cell::Cell::new(0);

        assert!(matches!(
            apply_from_cache(
                &manager,
                &auth.ctx(root.path(), TEST_NOW),
                || quiesced.set(quiesced.get() + 1),
                || {}
            ),
            ApplyOutcome::Failed(_)
        ));
        assert_eq!(quiesced.get(), 0);
        assert_eq!(
            std::fs::read(root.path().join("Update.exe")).unwrap(),
            b"previous helper"
        );
        assert!(!root.path().join("Update.argv").exists());
        assert!(!root.path().join("packages").join(NAME).exists());
    }

    #[test]
    fn interrupted_setup_restore_orders_before_apply_and_defers_when_update_auth_pending() {
        let auth = TestAuthority::new("kept-restore");
        let pkg = make_nupkg("2.0.34", b"helper");
        let g1_trust = auth.trust_bundle(1, &[&auth.leaf1], &[], TEST_NOW, 30 * DAY);
        let g2_trust = auth.trust_bundle(2, &[&auth.leaf2], &[&auth.leaf1], TEST_NOW, 30 * DAY);
        let (offer_leaf1, o1) =
            auth.sign_offer_for(&auth.leaf1, 1, 1, [2, 0, 34], TEST_NOW, 10 * DAY, &pkg);

        let parent = tempfile::tempdir().unwrap();
        let root = parent.path().join("Solstone");
        std::fs::create_dir_all(&root).unwrap();

        // Populate a kept folder carrying gen-2 trust (revoking leaf-1).
        let kept_new = parent.path().join("Solstone.kept.bbbbbbbbbbbbbbb2");
        let kept_old = parent.path().join("Solstone.kept.aaaaaaaaaaaaaaa1");
        std::fs::create_dir_all(&kept_old).unwrap();
        auth.commit_trust_and_offer(&kept_old, &g1_trust, &offer_leaf1, &o1, TEST_NOW);
        std::thread::sleep(Duration::from_millis(60));
        std::fs::create_dir_all(&kept_new).unwrap();
        let (vr2, vp2, vp2_bytes) =
            verify_bundle_with_policy_bytes(&g2_trust, &auth.pin, TEST_NOW).unwrap();
        commit_verified_trust(&kept_new, &auth.pin, &g2_trust, &vr2, &vp2, &vp2_bytes).unwrap();
        // Also ensure kept_new directory mtime is strictly newer.
        let marker = kept_new.join("m.tmp");
        std::fs::write(&marker, b"1").unwrap();
        std::fs::remove_file(&marker).unwrap();

        // While update-auth is still inside kept folder, apply_from_cache MUST defer
        // without creating Solstone/update-auth/.
        let manager = fixture_manager(
            &root,
            "http://127.0.0.1:9",
            &auth,
            b"helper",
            "2.0.33",
            TEST_NOW,
        );
        let deferred = apply_from_cache(&manager, &auth.ctx(&root, TEST_NOW), || {}, || {});
        assert!(
            matches!(deferred, ApplyOutcome::Failed(ref m) if m.contains("restore is pending"))
        );
        assert!(
            !root.join("update-auth").exists(),
            "update-auth must not be created while kept restore is pending"
        );

        // Once finish_interrupted_restore runs (newest-first), gen-2 wins over gen-1
        // and refuses a staged leaf-1 package as signer-revoked!
        let restored = platform_win::setup_over::finish_interrupted_restore(&root);
        assert!(restored.failed.is_empty());
        assert!(!platform_win::setup_over::update_auth_restore_pending(
            &root
        ));
        assert_eq!(
            read_state(&root, &auth.pin)
                .unwrap()
                .unwrap()
                .policy_generation,
            2
        );
        auth.stage_pair(&root, NAME, &pkg, &offer_leaf1);
        let refused = apply_from_cache(&manager, &auth.ctx(&root, TEST_NOW), || {}, || {});
        assert!(matches!(refused, ApplyOutcome::Failed(_)));
        assert!(!root.join("packages").join(NAME).exists());

        // Cached-bundle rollback back to gen-1 under gen-2 state fails closed.
        std::fs::write(cached_trust_path(&root), &g1_trust).unwrap();
        auth.stage_pair(&root, NAME, &pkg, &offer_leaf1);
        let rollback = apply_from_cache(&manager, &auth.ctx(&root, TEST_NOW), || {}, || {});
        assert!(matches!(rollback, ApplyOutcome::Failed(_)));
        std::fs::write(cached_trust_path(&root), &g2_trust).unwrap();

        // Unrelated kept folder containing only segments/ does NOT stall updater.
        let kept_seg = parent.path().join("Solstone.kept.ccccccccccccccc3");
        std::fs::create_dir_all(kept_seg.join("segments")).unwrap();
        std::fs::write(kept_seg.join("segments/seg.mp4"), b"data").unwrap();
        assert!(!platform_win::setup_over::update_auth_restore_pending(
            &root
        ));
        let clean = apply_from_cache(&manager, &auth.ctx(&root, TEST_NOW), || {}, || {});
        assert!(matches!(clean, ApplyOutcome::NothingPending));
    }

    #[test]
    fn staging_rejects_traversal_before_cleanup_and_authenticates_the_cache_shortcut() {
        let auth = TestAuthority::new("traversal");
        let pkg = make_nupkg("2.0.34", b"incumbent helper");
        let trust = auth.trust_bundle(1, &[&auth.leaf1], &[], TEST_NOW, 30 * DAY);
        let (offer_bytes, offer) =
            auth.sign_offer_for(&auth.leaf1, 1, 1, [2, 0, 34], TEST_NOW, 10 * DAY, &pkg);
        let root = tempfile::tempdir().unwrap();
        let manager = fixture_manager(
            root.path(),
            "http://127.0.0.1:9",
            &auth,
            b"incumbent helper",
            "2.0.33",
            TEST_NOW,
        );
        auth.commit_trust_and_offer(root.path(), &trust, &offer_bytes, &offer, TEST_NOW);
        let packages = root.path().join("packages");
        let sentinel = root.path().join("pairing.json");
        std::fs::write(&sentinel, b"keep pairing").unwrap();
        let ctx = auth.ctx(root.path(), TEST_NOW);
        for name in ["../pairing.json", r"..\pairing.json"] {
            let mut info = update_info_for("2.0.34", NAME, &pkg);
            info.TargetFullRelease.FileName = name.to_string();
            assert!(stage_full_package_with_context(&manager, &info, None, &ctx).is_err());
            assert_eq!(std::fs::read(&sentinel).unwrap(), b"keep pairing");
        }
        std::fs::write(packages.join(NAME), &pkg).unwrap();
        let info = update_info_for("2.0.34", NAME, &pkg);
        assert!(stage_full_package_with_context(&manager, &info, None, &ctx).is_err());
        assert!(!packages.join(NAME).exists());
        assert!(read_staged_offer(root.path(), NAME).unwrap().is_none());
        auth.stage_pair(root.path(), NAME, &pkg, &offer_bytes);
        assert!(stage_full_package_with_context(&manager, &info, None, &ctx).is_ok());
    }

    #[test]
    fn occupied_staging_id_refuses_manager_preparation() {
        let auth = TestAuthority::new("occupied-beta");
        let root = tempfile::tempdir().unwrap();
        let manager = fixture_manager(
            root.path(),
            "http://127.0.0.1:9",
            &auth,
            b"incumbent helper",
            "2.0.33",
            TEST_NOW,
        );
        let occupied = manager.get_packages_dir().join(".betaId");
        std::fs::create_dir(&occupied).unwrap();
        assert!(prepare_manager(manager.clone()).is_err());
        assert!(occupied.is_dir());
        std::fs::remove_dir(occupied).unwrap();
        assert!(prepare_manager(manager).is_ok());
    }

    #[test]
    fn helper_spawn_failure_resumes_and_retains_the_authenticated_pair() {
        let auth = TestAuthority::new("spawn-fail");
        let helper = b"not a valid executable image";
        let pkg = make_nupkg("2.0.34", helper);
        let trust = auth.trust_bundle(1, &[&auth.leaf1], &[], TEST_NOW, 30 * DAY);
        let (offer_bytes, offer) =
            auth.sign_offer_for(&auth.leaf1, 1, 1, [2, 0, 34], TEST_NOW, 10 * DAY, &pkg);
        let root = tempfile::tempdir().unwrap();
        let manager = fixture_manager(
            root.path(),
            "http://127.0.0.1:9",
            &auth,
            helper,
            "2.0.33",
            TEST_NOW,
        );
        auth.commit_trust_and_offer(root.path(), &trust, &offer_bytes, &offer, TEST_NOW);
        auth.stage_pair(root.path(), NAME, &pkg, &offer_bytes);
        let quiesced = std::cell::Cell::new(false);
        let resumed = std::cell::Cell::new(false);
        assert!(matches!(
            apply_from_cache(
                &manager,
                &auth.ctx(root.path(), TEST_NOW),
                || quiesced.set(true),
                || resumed.set(true)
            ),
            ApplyOutcome::Failed(_)
        ));
        assert!(quiesced.get() && resumed.get());
        assert!(root.path().join("packages").join(NAME).exists());
        assert!(read_staged_offer(root.path(), NAME).unwrap().is_some());
    }

    #[test]
    fn manager_reauthenticates_after_download_before_helper_extraction() {
        struct AfterDownload {
            source: R2FeedSource,
            orig_sha256: String,
            corrupt: bool,
            reauth_called: std::sync::Arc<std::sync::atomic::AtomicBool>,
        }
        impl UpdateSource for AfterDownload {
            fn get_release_feed(
                &self,
                channel: &str,
                app: &velopack::bundle::Manifest,
                staged: &str,
            ) -> Result<velopack::VelopackAssetFeed, velopack::Error> {
                self.source.get_release_feed(channel, app, staged)
            }
            fn download_release_entry(
                &self,
                asset: &VelopackAsset,
                path: &Path,
                progress: Option<mpsc::Sender<i16>>,
            ) -> Result<(), velopack::Error> {
                let mut dl_asset = asset.clone();
                dl_asset.SHA256 = self.orig_sha256.clone();
                self.source
                    .download_release_entry(&dl_asset, path, progress)?;
                if self.corrupt {
                    let mut bytes = std::fs::read(path)?;
                    bytes[10] ^= 1;
                    std::fs::write(path, bytes)?;
                }
                Ok(())
            }
            fn open_admitted_release_entry(
                &self,
                asset: &VelopackAsset,
                path: &Path,
            ) -> Result<Option<std::fs::File>, velopack::Error> {
                self.reauth_called
                    .store(true, std::sync::atomic::Ordering::SeqCst);
                let guard = self.source.open_admitted_release_entry(asset, path)?;
                #[cfg(windows)]
                assert!(
                    std::fs::OpenOptions::new().write(true).open(path).is_err(),
                    "admitted file must deny concurrent writes through extraction"
                );
                Ok(guard)
            }
        }
        let auth = TestAuthority::new("reauth-dl");
        let new_helper = b"extracted-helper-2.0.34";
        let pkg = make_nupkg("2.0.34", new_helper);
        let sig = auth.minisign.sign_package(NAME, &pkg);
        let trust = auth.trust_bundle(1, &[&auth.leaf1], &[], TEST_NOW, 30 * DAY);
        let (offer_bytes, offer) =
            auth.sign_offer_for(&auth.leaf1, 1, 1, [2, 0, 34], TEST_NOW, 10 * DAY, &pkg);
        let orig_sha256 = hex(&sha256(&pkg)).to_ascii_uppercase();

        for corrupt in [false, true] {
            let root = tempfile::tempdir().unwrap();
            auth.commit_trust_and_offer(root.path(), &trust, &offer_bytes, &offer, TEST_NOW);
            let (pkg_c, sig_c) = (pkg.clone(), sig.clone());
            let (base, worker) = server(2, move |req| {
                if req.lines().next().unwrap_or("").contains(".minisig ") {
                    http_ok(sig_c.as_bytes())
                } else {
                    http_ok(&pkg_c)
                }
            });
            let reauth_called = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let source = AfterDownload {
                source: R2FeedSource::fixture(
                    base,
                    root.path().to_path_buf(),
                    auth.minisign.public_key_text.clone(),
                    auth.pin.clone(),
                    TEST_NOW,
                ),
                orig_sha256: orig_sha256.clone(),
                corrupt,
                reauth_called: reauth_called.clone(),
            };
            let manager =
                manager_with_source_version(root.path(), source, b"incumbent helper", "2.0.33");
            let mut info = update_info_for("2.0.34", NAME, &pkg);
            if corrupt {
                let mut mutated = pkg.clone();
                mutated[10] ^= 1;
                info.TargetFullRelease.SHA256 = hex(&sha256(&mutated)).to_ascii_uppercase();
            }
            assert_eq!(manager.download_updates(&info, None).is_err(), corrupt);
            assert!(
                reauth_called.load(std::sync::atomic::Ordering::SeqCst),
                "open_admitted_release_entry must run before helper extraction (corrupt={corrupt})"
            );
            if corrupt {
                assert_eq!(
                    std::fs::read(root.path().join("Update.exe")).unwrap(),
                    b"incumbent helper"
                );
            } else {
                #[cfg(windows)]
                assert_eq!(
                    std::fs::read(root.path().join("Update.exe")).unwrap(),
                    new_helper
                );
            }
            worker.join().unwrap();
        }
    }

    #[test]
    fn first_launch_updater_preparation_still_opens_setup_with_nothing_on() {
        let auth = TestAuthority::new("first-launch");
        let root = tempfile::tempdir().unwrap();
        let manager = prepare_manager(fixture_manager(
            root.path(),
            "http://127.0.0.1:9",
            &auth,
            b"incumbent helper",
            "2.0.33",
            TEST_NOW,
        ))
        .unwrap();
        let staging_id = root.path().join("packages").join(".betaId");
        assert_eq!(manager.get_packages_dir().join(".betaId"), staging_id);
        assert_eq!(std::fs::read(&staging_id).unwrap(), b"");
        assert!(matches!(
            apply_from_cache(&manager, &auth.ctx(root.path(), TEST_NOW), || {}, || {}),
            ApplyOutcome::NothingPending
        ));

        let observer_model::LoadOutcome::Fresh(setup) =
            observer_model::load_or_classify(root.path())
        else {
            panic!("a first launch must ask for consent, not resume as a prior install");
        };
        assert_eq!(setup.wizard, observer_model::WizardStep::Mic);
        assert!(
            !(setup.mic || setup.system_audio || setup.screen || setup.desktop_activity_enabled())
        );
        assert_eq!(setup, observer_model::SetupConfig::fresh());
    }

    #[test]
    fn feed_redirect_never_contacts_the_destination() {
        let destination = TcpListener::bind("127.0.0.1:0").unwrap();
        destination.set_nonblocking(true).unwrap();
        let url = format!("http://{}/trap", destination.local_addr().unwrap());
        let worker = std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(3);
            while Instant::now() < deadline {
                match destination.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.write_all(
                            b"HTTP/1.1 200 OK\r\nContent-Length: 13\r\nConnection: close\r\n\r\n{\"Assets\":[]}",
                        );
                        return true;
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(10))
                    }
                    Err(error) => panic!("redirect trap failed: {error}"),
                }
            }
            false
        });
        let (base, origin) = server(1, move |request| {
            assert!(request.starts_with(&format!("GET {TRUST_BUNDLE_PATH} ")));
            format!(
                "HTTP/1.1 302 Found\r\nLocation: {url}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            )
            .into_bytes()
        });
        let root = tempfile::tempdir().unwrap();
        assert!(R2FeedSource::new(base, root.path())
            .get_release_feed("win", &Default::default(), "")
            .is_err());
        origin.join().unwrap();
        assert!(!worker.join().unwrap());
    }
}
