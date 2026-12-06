// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use observer_update::admission::{
    check_plain_filename, is_full_asset_type, open_regular_package, owned_full_version,
    parse_nuspec_identity, read_sidecar_bounded, AuthenticatedPackage,
};
use pl_transport_win::release_signature::{
    download_and_verify_release_entry_bound, hash_single_squirrel_exe, path_matches_held,
    update_https_tls_config, verify_package_signature, verify_package_signature_with_key,
};
use pl_transport_win::update_auth::{
    active_root_pin, authenticate_offer, check_offer_freshness, check_policy_freshness,
    commit_verified_offer, commit_verified_trust, current_now_unix, hex,
    load_authenticated_cached_trust, load_trusted_root, load_verified_cached_trust,
    offer_origin_path_for, read_cached_offer, read_staged_offer, remove_staged_offer,
    stream_open_file_sha256, validate_windows_desktop_offer, verify_bundle_with_policy_bytes,
    verify_offer, write_staged_offer, Offer, Root, Target, LANE_RELEASE, MAX_BUNDLE_BYTES,
    MAX_OFFER_BYTES, PRODUCT_WINDOWS_X86_64, TRUST_BUNDLE_PATH,
};
use velopack::bundle::Manifest;
use velopack::sources::UpdateSource;
use velopack::{Error, VelopackAsset, VelopackAssetFeed};

const MAX_FEED_BYTES: usize = 1024 * 1024;

/// Verified post-quantum offer captured at check time so a concurrent background
/// check advancing `cache/<product>-release-offer.cose` does not disrupt an
/// in-flight download of the checked asset.
#[derive(Clone, Debug)]
pub(crate) struct BoundOffer {
    pub offer_bytes: Vec<u8>,
    pub offer: Offer,
    pub target: Target,
    pub file_name: String,
}

/// Dual-authenticated cached full package with open read handle held stable
/// through helper extraction or spawn.
pub(crate) struct DualAdmittedPackage {
    pub package: AuthenticatedPackage,
    pub file_name: String,
    pub length: u64,
    pub sha256: [u8; 32],
    pub squirrel_sha256: [u8; 32],
}

/// Classification for a staged package newer than the running version.
pub(crate) enum DualAdmission {
    /// Authentic under current unexpired trust bundle + unrevoked unexpired offer
    /// + prehashed `ED` minisign (`package <FileName>`) + strict `.nuspec` + single `Squirrel.exe`.
    Admitted(DualAdmittedPackage),
    /// Cryptographically authentic and unrevoked (including matching `state.json`
    /// generations and digests), failing solely on `policy-expired` or `offer-expired`.
    /// Must NOT be applied, and MUST be retained on disk for zero-GET online renewal.
    DeferredExpired(String),
    /// Missing PQ offer, revoked/unknown signer, rollback/conflict, corrupt state,
    /// invalid minisign/trusted comment, tampered bytes, wrong scope, or invalid helper entry.
    /// Must be refused and retired when `version > running_version`.
    RetireInvalid(String),
}

enum OfferEval {
    Fresh(Offer),
    Expired(String),
    Mismatch,
}

#[allow(clippy::too_many_arguments)]
fn eval_offer_for_package(
    offer_bytes: &[u8],
    trust: &pl_transport_win::update_auth::AuthenticatedCachedTrust,
    policy_expired: Option<&str>,
    file_name: &str,
    filename_version: &semver::Version,
    actual_len: u64,
    actual_sha256: &[u8; 32],
    min_exclusive_version: Option<&semver::Version>,
    now: u64,
) -> Result<OfferEval, String> {
    let offer = authenticate_offer(
        offer_bytes,
        &trust.policy,
        PRODUCT_WINDOWS_X86_64,
        LANE_RELEASE,
    )
    .map_err(|e| e.to_string())?;
    let (target, expected_file) =
        validate_windows_desktop_offer(&offer).map_err(|e| e.to_string())?;
    if expected_file != file_name || offer.release.coordinate != filename_version.to_string() {
        return Ok(OfferEval::Mismatch);
    }
    if target.length != actual_len || target.sha256 != *actual_sha256 {
        return Err("target-mismatch: staged package bytes do not match offer target".to_string());
    }
    if let Some(installed) = min_exclusive_version {
        let installed_tuple = [installed.major, installed.minor, installed.patch];
        if offer.release.version <= installed_tuple {
            return Err(
                "downgrade-refused: staged package is not newer than running version".to_string(),
            );
        }
    }
    if let Some(lane) = trust.state.lane_state(PRODUCT_WINDOWS_X86_64, LANE_RELEASE) {
        if let Some(ref floor) = lane.installed_release {
            if offer.release.key() < floor.key() {
                return Err(
                    "downgrade-refused: staged package is older than persisted installed floor"
                        .to_string(),
                );
            }
        }
    }
    match check_offer_freshness(&offer, now) {
        Ok(()) => match policy_expired {
            Some(reason) => Ok(OfferEval::Expired(reason.to_string())),
            None => Ok(OfferEval::Fresh(offer)),
        },
        Err(refusal) if refusal.code == "offer-expired" => {
            Ok(OfferEval::Expired(refusal.to_string()))
        }
        Err(refusal) => Err(refusal.to_string()),
    }
}

/// Evaluate dual admission (prehashed `ED` minisign with exact `package <FileName>`
/// trusted comment + strict `.nuspec` + unique `Squirrel.exe` + ML-DSA-65 trust &
/// offer authentication) over a single held regular-file descriptor.
pub(crate) fn admit_dual_cached_package(
    path: &Path,
    state_root: &Path,
    pin: &Root,
    now: u64,
    minisign_key_override: Option<&str>,
    min_exclusive_version: Option<&semver::Version>,
    upgrade_staged_offer: bool,
) -> DualAdmission {
    let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
        return DualAdmission::RetireInvalid("package path has no UTF-8 filename".to_string());
    };
    if let Err(err) = check_plain_filename(file_name) {
        return DualAdmission::RetireInvalid(err.to_string());
    }
    let Some(filename_version) = owned_full_version(file_name) else {
        return DualAdmission::RetireInvalid(
            "package filename is not a canonical 3-part full release".to_string(),
        );
    };
    if let Some(installed) = min_exclusive_version {
        if filename_version <= *installed {
            return DualAdmission::RetireInvalid(
                "downgrade-refused: package is not newer than running version".to_string(),
            );
        }
    }

    let mut held = match open_regular_package(path) {
        Ok(h) => h,
        Err(err) => return DualAdmission::RetireInvalid(err),
    };
    if !held.identity_still_at(path) || !path_matches_held(path, &held.file) {
        return DualAdmission::RetireInvalid("package file changed identity on open".to_string());
    }

    let sidecar_path = path.with_file_name(format!("{file_name}.minisig"));
    let mut sidecar = match open_regular_package(&sidecar_path) {
        Ok(s) => s,
        Err(err) => {
            return DualAdmission::RetireInvalid(format!(
                "missing or invalid minisig sidecar: {err}"
            ))
        }
    };
    let sidecar_text = match read_sidecar_bounded(&mut sidecar.file) {
        Ok(text) => text,
        Err(err) => return DualAdmission::RetireInvalid(err),
    };
    drop(sidecar);

    let minisign_res = match minisign_key_override {
        Some(key) => {
            verify_package_signature_with_key(key, file_name, &sidecar_text, &mut held.file)
        }
        None => verify_package_signature(file_name, &sidecar_text, &mut held.file),
    };
    if let Err(err) = minisign_res {
        return DualAdmission::RetireInvalid(err);
    }

    let identity = match parse_nuspec_identity(&mut held.file) {
        Ok(id) => id,
        Err(err) => return DualAdmission::RetireInvalid(err),
    };
    if !identity.version.pre.is_empty()
        || !identity.version.build.is_empty()
        || identity.version != filename_version
    {
        return DualAdmission::RetireInvalid(
            "package manifest version does not match canonical filename version".to_string(),
        );
    }

    let squirrel_sha256 = match hash_single_squirrel_exe(&mut held.file) {
        Ok(digest) => digest,
        Err(err) => return DualAdmission::RetireInvalid(err),
    };

    let (actual_len, actual_sha256) = match stream_open_file_sha256(&mut held.file, None) {
        Ok(pair) => pair,
        Err(err) => return DualAdmission::RetireInvalid(err.to_string()),
    };

    // Single shared-lock load checking state.json equality BEFORE expiry.
    let trust = match load_authenticated_cached_trust(state_root, pin) {
        Ok(t) => t,
        Err(refusal) => return DualAdmission::RetireInvalid(refusal.to_string()),
    };
    let policy_expired = match check_policy_freshness(&trust.policy, now) {
        Ok(()) => None,
        Err(refusal) if refusal.code == "policy-expired" => Some(refusal.to_string()),
        Err(refusal) => return DualAdmission::RetireInvalid(refusal.to_string()),
    };

    let mut expired_reason: Option<String> = None;
    let mut last_error: Option<String> = None;

    // 1. Prefer cache/<product>-release-offer.cose when it matches this exact package
    //    (covers quiet-lane renewal at identical coordinate/bytes).
    match read_cached_offer(state_root, PRODUCT_WINDOWS_X86_64, LANE_RELEASE) {
        Ok(Some(cached_bytes)) => {
            match eval_offer_for_package(
                &cached_bytes,
                &trust,
                policy_expired.as_deref(),
                file_name,
                &filename_version,
                actual_len,
                &actual_sha256,
                min_exclusive_version,
                now,
            ) {
                Ok(OfferEval::Fresh(_offer)) => {
                    if upgrade_staged_offer {
                        let needs_write = match read_staged_offer(state_root, file_name) {
                            Ok(Some(existing)) => existing != cached_bytes,
                            _ => true,
                        };
                        if needs_write {
                            if let Err(err) =
                                write_staged_offer(state_root, file_name, &cached_bytes)
                            {
                                return DualAdmission::RetireInvalid(err.to_string());
                            }
                        }
                    }
                    if !held.identity_still_at(path) || !path_matches_held(path, &held.file) {
                        return DualAdmission::RetireInvalid(
                            "package file changed identity during verification".to_string(),
                        );
                    }
                    return DualAdmission::Admitted(DualAdmittedPackage {
                        package: AuthenticatedPackage {
                            path: path.to_path_buf(),
                            identity,
                            held,
                        },
                        file_name: file_name.to_string(),
                        length: actual_len,
                        sha256: actual_sha256,
                        squirrel_sha256,
                    });
                }
                Ok(OfferEval::Expired(reason)) => {
                    expired_reason = Some(reason);
                }
                Ok(OfferEval::Mismatch) => {}
                Err(err) => {
                    last_error = Some(err);
                }
            }
        }
        Ok(None) => {}
        Err(refusal) => {
            last_error = Some(refusal.to_string());
        }
    }

    // 2. Fall back to per-package bound staged/<FileName>.offer.cose.
    match read_staged_offer(state_root, file_name) {
        Ok(Some(staged_bytes)) => {
            match eval_offer_for_package(
                &staged_bytes,
                &trust,
                policy_expired.as_deref(),
                file_name,
                &filename_version,
                actual_len,
                &actual_sha256,
                min_exclusive_version,
                now,
            ) {
                Ok(OfferEval::Fresh(_offer)) => {
                    if !held.identity_still_at(path) || !path_matches_held(path, &held.file) {
                        return DualAdmission::RetireInvalid(
                            "package file changed identity during verification".to_string(),
                        );
                    }
                    return DualAdmission::Admitted(DualAdmittedPackage {
                        package: AuthenticatedPackage {
                            path: path.to_path_buf(),
                            identity,
                            held,
                        },
                        file_name: file_name.to_string(),
                        length: actual_len,
                        sha256: actual_sha256,
                        squirrel_sha256,
                    });
                }
                Ok(OfferEval::Expired(reason)) => {
                    return DualAdmission::DeferredExpired(reason);
                }
                Ok(OfferEval::Mismatch) => {
                    return DualAdmission::RetireInvalid(
                        "staged offer does not match package coordinate".to_string(),
                    );
                }
                Err(err) => {
                    if let Some(reason) = expired_reason {
                        return DualAdmission::DeferredExpired(reason);
                    }
                    return DualAdmission::RetireInvalid(err);
                }
            }
        }
        Ok(None) => {}
        Err(refusal) => {
            return DualAdmission::RetireInvalid(refusal.to_string());
        }
    }

    if let Some(reason) = expired_reason {
        return DualAdmission::DeferredExpired(reason);
    }
    DualAdmission::RetireInvalid(
        last_error.unwrap_or_else(|| {
            "pq-missing: staged package lacks an authenticated offer".to_string()
        }),
    )
}

/// Validate an HTTP(S) feed base URL and derive its canonical bare origin
/// (`scheme://host[:port]`). Rejects non-http(s) schemes, missing hosts,
/// embedded userinfo, query strings, and fragments.
pub(crate) fn validate_and_derive_origin(feed_base: &str) -> Result<String, String> {
    if feed_base.contains('?') {
        return Err("update feed URL must not contain a query string".to_string());
    }
    if feed_base.contains('#') {
        return Err("update feed URL must not contain a fragment".to_string());
    }
    let parsed = url::Url::parse(feed_base).map_err(|e| format!("invalid update feed URL: {e}"))?;
    let scheme = parsed.scheme();
    if scheme != "http" && scheme != "https" {
        return Err(format!("unsupported update feed scheme: {scheme}"));
    }
    if parsed.host_str().is_none_or(|h| h.is_empty()) {
        return Err("update feed URL must contain a host".to_string());
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("update feed URL must not contain userinfo".to_string());
    }
    if parsed.query().is_some() {
        return Err("update feed URL must not contain a query string".to_string());
    }
    if parsed.fragment().is_some() {
        return Err("update feed URL must not contain a fragment".to_string());
    }
    Ok(parsed.origin().ascii_serialization())
}

fn manifest_url(base: &str, channel: &str) -> String {
    format!("{}/releases.{}.json", base.trim_end_matches('/'), channel)
}

fn parse_feed(json: &str) -> Result<VelopackAssetFeed, Error> {
    serde_json::from_str(json).map_err(Error::from)
}

fn fetch_bounded_bytes(
    agent: &ureq::Agent,
    url: &str,
    max_bytes: usize,
    what: &str,
) -> Result<Vec<u8>, Error> {
    let response = agent
        .get(url)
        .call()
        .map_err(|e| Error::Other(format!("failed to GET {what}: {e}")))?;
    if !response.status().is_success() {
        return Err(Error::Other(format!(
            "{what} GET returned HTTP status {}",
            response.status()
        )));
    }
    let (head, body) = response.into_parts();
    if let Some(content_len) = head
        .headers
        .get("Content-Length")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok())
    {
        if content_len > max_bytes as u64 {
            return Err(Error::Other(format!(
                "{what} exceeds maximum allowed size of {max_bytes} bytes"
            )));
        }
    }
    let mut out = Vec::new();
    body.into_reader()
        .take(max_bytes as u64 + 1)
        .read_to_end(&mut out)
        .map_err(|e| Error::Other(format!("failed to read {what}: {e}")))?;
    if out.len() > max_bytes {
        return Err(Error::Other(format!(
            "{what} exceeds maximum allowed size of {max_bytes} bytes"
        )));
    }
    Ok(out)
}

fn select_matching_full_asset(
    raw_feed: VelopackAssetFeed,
    offer: &Offer,
    target: &Target,
    expected_file: &str,
) -> Result<VelopackAsset, Error> {
    let expected_sha_hex = hex(&target.sha256);
    let mut matched_full: Option<VelopackAsset> = None;
    for asset in raw_feed.Assets {
        // Ignore Delta entries; only Full entries are evaluated or admitted.
        if !is_full_asset_type(&asset.Type) {
            continue;
        }
        let parsed = semver::Version::parse(&asset.Version).map_err(|e| {
            Error::Other(format!(
                "feed-invalid: Full asset version '{}' is not valid semver: {e}",
                asset.Version
            ))
        })?;
        let numeric = [parsed.major, parsed.minor, parsed.patch];
        let canonical = format!("{}.{}.{}", parsed.major, parsed.minor, parsed.patch);
        let is_strict_3part =
            parsed.pre.is_empty() && parsed.build.is_empty() && asset.Version == canonical;
        if !is_strict_3part {
            if numeric >= offer.release.version {
                return Err(Error::Other(format!(
                    "feed-invalid: Full asset version '{}' is not a strict 3-part release",
                    asset.Version
                )));
            }
            continue;
        }
        if numeric > offer.release.version {
            return Err(Error::Other(format!(
                "feed-offer-mismatch: feed Full version {} exceeds offered version {}",
                asset.Version, offer.release.coordinate
            )));
        }
        if numeric == offer.release.version {
            if matched_full.is_some() {
                return Err(Error::Other(format!(
                    "feed-invalid: duplicate Full asset for version {}",
                    offer.release.coordinate
                )));
            }
            if asset.PackageId != "Solstone" {
                return Err(Error::Other(format!(
                    "feed-offer-mismatch: unexpected PackageId '{}'",
                    asset.PackageId
                )));
            }
            if asset.FileName != expected_file {
                return Err(Error::Other(format!(
                    "feed-offer-mismatch: feed FileName '{}' does not match '{expected_file}'",
                    asset.FileName
                )));
            }
            if asset.Size != target.length {
                return Err(Error::Other(format!(
                    "feed-offer-mismatch: feed Size {} does not match offer length {}",
                    asset.Size, target.length
                )));
            }
            if asset.SHA256.is_empty() || !asset.SHA256.eq_ignore_ascii_case(&expected_sha_hex) {
                return Err(Error::Other(
                    "feed-offer-mismatch: feed SHA256 does not match offer digest".to_string(),
                ));
            }
            matched_full = Some(asset);
        }
    }
    matched_full.ok_or_else(|| {
        Error::Other(format!(
            "feed-offer-mismatch: feed contains no Full asset for offered version {}",
            offer.release.coordinate
        ))
    })
}

/// A custom Velopack update source for the static R2 feed enforcing bare GETs
/// (no query string, no client identifiers, no redirects — Article 8) and
/// mandatory dual authentication (`solpbc-update-auth/1` ML-DSA-65 trust bundle
/// and offer plus distinct prehashed `ED` minisign with canonical
/// `package <FileName>` trusted comment). Only canonical full packages are admitted.
#[derive(Clone)]
pub struct R2FeedSource {
    base: String,
    state_root: PathBuf,
    bound_offer: Arc<Mutex<Option<BoundOffer>>>,
    #[cfg(test)]
    test_key: Option<String>,
    #[cfg(test)]
    test_root_pin: Option<Root>,
    #[cfg(test)]
    test_now_unix: Option<u64>,
    #[cfg(test)]
    test_tls_config: Option<ureq::tls::TlsConfig>,
}

impl R2FeedSource {
    pub fn new(base: impl Into<String>, state_root: impl Into<PathBuf>) -> Self {
        Self {
            base: base.into(),
            state_root: state_root.into(),
            bound_offer: Arc::new(Mutex::new(None)),
            #[cfg(test)]
            test_key: None,
            #[cfg(test)]
            test_root_pin: None,
            #[cfg(test)]
            test_now_unix: None,
            #[cfg(test)]
            test_tls_config: None,
        }
    }

    #[cfg(test)]
    pub(crate) fn last_bound_offer(&self) -> Option<BoundOffer> {
        self.bound_offer.lock().expect("bound offer lock").clone()
    }

    #[cfg(test)]
    pub(crate) fn fixture(
        base: String,
        state_root: PathBuf,
        key: String,
        root_pin: Root,
        now_unix: u64,
    ) -> Self {
        Self {
            base,
            state_root,
            bound_offer: Arc::new(Mutex::new(None)),
            test_key: Some(key),
            test_root_pin: Some(root_pin),
            test_now_unix: Some(now_unix),
            test_tls_config: None,
        }
    }

    #[cfg(test)]
    pub(crate) fn with_test_tls_config(mut self, tls_config: ureq::tls::TlsConfig) -> Self {
        self.test_tls_config = Some(tls_config);
        self
    }

    fn root_pin(&self) -> Result<Root, Error> {
        #[cfg(test)]
        if let Some(ref pin) = self.test_root_pin {
            return Ok(pin.clone());
        }
        active_root_pin().map_err(|e| Error::Other(e.to_string()))
    }

    fn now_unix(&self) -> u64 {
        #[cfg(test)]
        if let Some(now) = self.test_now_unix {
            return now;
        }
        current_now_unix()
    }

    fn tls_config(&self) -> ureq::tls::TlsConfig {
        #[cfg(test)]
        if let Some(ref cfg) = self.test_tls_config {
            return cfg.clone();
        }
        update_https_tls_config()
    }

    fn minisign_key_override(&self) -> Option<&str> {
        #[cfg(test)]
        {
            self.test_key.as_deref()
        }
        #[cfg(not(test))]
        {
            None
        }
    }

    fn resolve_bound_offer_for_asset(
        &self,
        asset: &VelopackAsset,
        pin: &Root,
        now: u64,
    ) -> Result<BoundOffer, Error> {
        let trust = load_verified_cached_trust(&self.state_root, pin, now)
            .map_err(|e| Error::Other(e.to_string()))?;

        let verify_bytes = |offer_bytes: Vec<u8>| -> Result<BoundOffer, Error> {
            let offer = verify_offer(
                &offer_bytes,
                &trust.policy,
                PRODUCT_WINDOWS_X86_64,
                LANE_RELEASE,
                now,
            )
            .map_err(|e| Error::Other(e.to_string()))?;
            let (target, file_name) =
                validate_windows_desktop_offer(&offer).map_err(|e| Error::Other(e.to_string()))?;
            if file_name != asset.FileName || offer.release.coordinate != asset.Version {
                return Err(Error::Other(
                    "bound offer does not match requested release asset".to_string(),
                ));
            }
            if asset.Size != target.length {
                return Err(Error::Other(
                    "asset Size does not match authorized offer length".to_string(),
                ));
            }
            if !asset.SHA256.is_empty() && !asset.SHA256.eq_ignore_ascii_case(&hex(&target.sha256))
            {
                return Err(Error::Other(
                    "asset SHA256 does not match authorized offer digest".to_string(),
                ));
            }
            Ok(BoundOffer {
                offer_bytes,
                target: target.clone(),
                offer,
                file_name,
            })
        };

        if let Some(bound) = self.bound_offer.lock().expect("bound offer lock").clone() {
            if bound.file_name == asset.FileName && bound.offer.release.coordinate == asset.Version
            {
                return verify_bytes(bound.offer_bytes);
            }
        }
        let cached = read_cached_offer(&self.state_root, PRODUCT_WINDOWS_X86_64, LANE_RELEASE)
            .map_err(|e| Error::Other(e.to_string()))?
            .ok_or_else(|| {
                Error::Other("pq-missing: no verified offer bound for download".to_string())
            })?;
        verify_bytes(cached)
    }
}

#[cfg(test)]
fn resolve_asset_url(base: &str, file_name: &str) -> Result<String, Error> {
    check_plain_filename(file_name).map_err(|e| Error::Other(e.to_string()))?;
    observer_update::admission::sibling_url(base, file_name).map_err(Error::Other)
}

impl UpdateSource for R2FeedSource {
    fn open_admitted_release_entry(
        &self,
        asset: &VelopackAsset,
        local_file: &Path,
    ) -> Result<Option<std::fs::File>, Error> {
        if platform_win::setup_over::update_auth_restore_pending(&self.state_root) {
            return Err(Error::Other(
                "update deferred while interrupted setup restore is pending".into(),
            ));
        }
        if !is_full_asset_type(&asset.Type) {
            return Err(Error::Other("final package asset type is not Full".into()));
        }
        let pin = self.root_pin()?;
        let now = self.now_unix();
        let admitted = match admit_dual_cached_package(
            local_file,
            &self.state_root,
            &pin,
            now,
            self.minisign_key_override(),
            None,
            true,
        ) {
            DualAdmission::Admitted(pkg) => pkg,
            DualAdmission::DeferredExpired(reason) | DualAdmission::RetireInvalid(reason) => {
                return Err(Error::Other(format!(
                    "final package authentication failed: {reason}"
                )));
            }
        };
        if admitted.file_name != asset.FileName
            || admitted.package.identity.version.to_string() != asset.Version
            || admitted.length != asset.Size
            || (!asset.SHA256.is_empty()
                && !asset.SHA256.eq_ignore_ascii_case(&hex(&admitted.sha256)))
        {
            return Err(Error::Other("final package identity mismatch".into()));
        }
        if !admitted.package.held.identity_still_at(local_file)
            || !path_matches_held(local_file, &admitted.package.held.file)
        {
            return Err(Error::Other("final package path identity mismatch".into()));
        }
        #[cfg(windows)]
        if !pl_transport_win::release_signature::windows_path_matches_held(
            local_file,
            &admitted.package.held.file,
        ) {
            return Err(Error::Other(
                "final package Windows file identity mismatch".into(),
            ));
        }
        Ok(Some(admitted.package.held.file))
    }

    fn get_release_feed(
        &self,
        channel: &str,
        app: &Manifest,
        _staged_user_id: &str,
    ) -> Result<VelopackAssetFeed, Error> {
        *self.bound_offer.lock().expect("bound offer lock") = None;

        if platform_win::setup_over::update_auth_restore_pending(&self.state_root) {
            return Err(Error::Other(
                "update deferred while interrupted setup restore is pending".into(),
            ));
        }
        let origin = validate_and_derive_origin(&self.base).map_err(Error::Other)?;
        check_plain_filename(channel).map_err(|e| Error::Other(e.to_string()))?;
        if !app.version.pre.is_empty() || !app.version.build.is_empty() {
            return Err(Error::Other(
                "running application version is not a strict 3-part release".into(),
            ));
        }
        let running_version = [app.version.major, app.version.minor, app.version.patch];
        let pin = self.root_pin()?;
        let now = self.now_unix();

        let agent: ureq::Agent = ureq::Agent::config_builder()
            .max_redirects(0)
            .max_idle_connections(0)
            .tls_config(self.tls_config())
            .build()
            .into();

        let trust_url = format!("{origin}{TRUST_BUNDLE_PATH}");
        let offer_url = format!(
            "{origin}{}",
            offer_origin_path_for(PRODUCT_WINDOWS_X86_64, LANE_RELEASE)
        );
        let feed_url = manifest_url(&self.base, channel);

        // At most one retry on concurrent policy-stale between Stage 1 and Stage 2.
        for attempt in 0..2 {
            // Stage 1: fetch, verify, and durably commit trust.cbor BEFORE fetching offer.cose.
            let trust_bytes =
                fetch_bounded_bytes(&agent, &trust_url, MAX_BUNDLE_BYTES, "trust bundle")?;
            let trusted_root = load_trusted_root(&self.state_root, &pin)
                .map_err(|e| Error::Other(e.to_string()))?;
            let (verified_root, verified_policy, policy_bytes) =
                verify_bundle_with_policy_bytes(&trust_bytes, &trusted_root, now)
                    .map_err(|e| Error::Other(e.to_string()))?;
            commit_verified_trust(
                &self.state_root,
                &pin,
                &trust_bytes,
                &verified_root,
                &verified_policy,
                &policy_bytes,
            )
            .map_err(|e| Error::Other(e.to_string()))?;

            // Stage 2: fetch & verify offer.cose, cross-check releases.<channel>.json, then commit.
            let offer_bytes =
                fetch_bounded_bytes(&agent, &offer_url, MAX_OFFER_BYTES, "update offer")?;
            let offer = verify_offer(
                &offer_bytes,
                &verified_policy,
                PRODUCT_WINDOWS_X86_64,
                LANE_RELEASE,
                now,
            )
            .map_err(|e| Error::Other(e.to_string()))?;
            let (target, expected_file) =
                validate_windows_desktop_offer(&offer).map_err(|e| Error::Other(e.to_string()))?;

            if offer.release.version < running_version {
                return Err(Error::Other(format!(
                    "downgrade-refused: offered version {} is older than running version {}.{}.{}",
                    offer.release.coordinate,
                    running_version[0],
                    running_version[1],
                    running_version[2]
                )));
            }

            let feed_bytes =
                fetch_bounded_bytes(&agent, &feed_url, MAX_FEED_BYTES, "release feed")?;
            let feed_json = String::from_utf8(feed_bytes)
                .map_err(|e| Error::Other(format!("release feed is not valid UTF-8: {e}")))?;
            let raw_feed = parse_feed(&feed_json)?;
            let verified_full =
                select_matching_full_asset(raw_feed, &offer, target, &expected_file)?;

            match commit_verified_offer(
                &self.state_root,
                &pin,
                LANE_RELEASE,
                &verified_policy,
                &policy_bytes,
                &offer_bytes,
                &offer,
            ) {
                Ok(_) => {
                    *self.bound_offer.lock().expect("bound offer lock") = Some(BoundOffer {
                        offer_bytes,
                        target: target.clone(),
                        offer,
                        file_name: expected_file,
                    });
                    return Ok(VelopackAssetFeed {
                        Assets: vec![verified_full],
                    });
                }
                Err(refusal) if refusal.code == "policy-stale" && attempt == 0 => {
                    continue;
                }
                Err(refusal) => {
                    return Err(Error::Other(refusal.to_string()));
                }
            }
        }
        Err(Error::Other(
            "policy-stale: trust policy advanced repeatedly during update check".into(),
        ))
    }

    fn download_release_entry(
        &self,
        asset: &VelopackAsset,
        local_file: &Path,
        progress_sender: Option<Sender<i16>>,
    ) -> Result<(), Error> {
        if platform_win::setup_over::update_auth_restore_pending(&self.state_root) {
            return Err(Error::Other(
                "update deferred while interrupted setup restore is pending".into(),
            ));
        }
        validate_and_derive_origin(&self.base).map_err(Error::Other)?;
        check_plain_filename(&asset.FileName).map_err(|e| Error::Other(e.to_string()))?;
        let pin = self.root_pin()?;
        let now = self.now_unix();
        let bound = self.resolve_bound_offer_for_asset(asset, &pin, now)?;

        println!(
            "{}",
            observer_update::format_downloading_asset(&asset.FileName, &asset.Type)
        );
        let is_auto = crate::update::is_automatic_transfer();
        let mut probe = || {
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
        };
        let automatic_cost: Option<&mut dyn FnMut() -> observer_update::NetworkCost> =
            if is_auto { Some(&mut probe) } else { None };

        #[cfg(test)]
        if let Some(ref key) = self.test_key {
            pl_transport_win::release_signature::download_and_verify_release_entry_bound_with_key(
                key,
                &self.base,
                &asset.Type,
                &asset.FileName,
                &asset.Version,
                bound.target.length,
                bound.target.sha256,
                local_file,
                progress_sender,
                automatic_cost,
                self.test_tls_config.clone(),
            )
            .map_err(Error::Other)?;
        } else {
            download_and_verify_release_entry_bound(
                &self.base,
                &asset.Type,
                &asset.FileName,
                &asset.Version,
                bound.target.length,
                bound.target.sha256,
                local_file,
                progress_sender,
                automatic_cost,
            )
            .map_err(Error::Other)?;
        }
        #[cfg(not(test))]
        download_and_verify_release_entry_bound(
            &self.base,
            &asset.Type,
            &asset.FileName,
            &asset.Version,
            bound.target.length,
            bound.target.sha256,
            local_file,
            progress_sender,
            automatic_cost,
        )
        .map_err(Error::Other)?;

        // Re-verify the bound offer against current persisted trust so a policy
        // revocation committed mid-download aborts before staging/promotion.
        let post_check = (|| -> Result<(), String> {
            let trust = load_verified_cached_trust(&self.state_root, &pin, now)
                .map_err(|e| e.to_string())?;
            let _ = verify_offer(
                &bound.offer_bytes,
                &trust.policy,
                PRODUCT_WINDOWS_X86_64,
                LANE_RELEASE,
                now,
            )
            .map_err(|e| e.to_string())?;
            write_staged_offer(&self.state_root, &asset.FileName, &bound.offer_bytes)
                .map_err(|e| e.to_string())?;
            Ok(())
        })();
        if let Err(err) = post_check {
            let _ = std::fs::remove_file(local_file);
            if let Some(parent) = local_file.parent() {
                let _ = std::fs::remove_file(parent.join(format!("{}.minisig", asset.FileName)));
            }
            let _ = remove_staged_offer(&self.state_root, &asset.FileName);
            return Err(Error::Other(err));
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use pl_transport_win::update_auth::{
        expected_windows_target_path, sha256, sign1, sign_offer, Bundle, Policy, PolicySigner,
        Release, Scope, SigningKey, ARCH_X86_64, DAY, KIND_FULL_PACKAGE, TYP_POLICY,
    };
    use url::Url;

    use super::*;

    const BASE: &str = "https://updates.solstone.app/solstone-windows";

    fn signed_feed_fixture(
        version: [u64; 3],
        payload: &[u8],
        now: u64,
    ) -> (Root, Vec<u8>, Vec<u8>, Vec<u8>) {
        let root = SigningKey::from_label("feed-test-root");
        let leaf = SigningKey::from_label("feed-test-leaf");
        let pin = Root::new(1, root.public_key.clone()).unwrap();
        let policy = Policy {
            root_generation: 1,
            root_kid: root.kid,
            generation: 1,
            issued: now,
            expires: now + 30 * DAY,
            signers: vec![PolicySigner {
                kid: leaf.kid,
                public_key: leaf.public_key.clone(),
                role: "release".to_owned(),
                scopes: vec![Scope {
                    product: PRODUCT_WINDOWS_X86_64.to_owned(),
                    lanes: vec![LANE_RELEASE.to_owned()],
                    arches: vec![ARCH_X86_64.to_owned()],
                }],
            }],
            revoked: Vec::new(),
        };
        let policy_bytes = sign1(&root, TYP_POLICY, &policy.to_payload()).unwrap();
        let trust_bytes = Bundle {
            policy: policy_bytes,
            transitions: Vec::new(),
        }
        .encode();
        let release = Release::new(version, 0);
        let file_name = format!("Solstone-{}-full.nupkg", release.coordinate);
        let digest = sha256(payload);
        let offer = Offer {
            product: PRODUCT_WINDOWS_X86_64.to_owned(),
            lane: LANE_RELEASE.to_owned(),
            policy_generation: 1,
            sequence: 1,
            issued: now,
            expires: now + 10 * DAY,
            targets: vec![Target {
                path: expected_windows_target_path(&release.coordinate),
                kind: KIND_FULL_PACKAGE.to_owned(),
                arch: ARCH_X86_64.to_owned(),
                length: payload.len() as u64,
                sha256: digest,
            }],
            release: release.clone(),
            advisories: Vec::new(),
        };
        let offer_bytes = sign_offer(&leaf, &offer).unwrap();
        let feed_json = serde_json::to_vec(&serde_json::json!({
            "Assets": [{
                "PackageId": "Solstone",
                "Version": release.coordinate,
                "Type": "Full",
                "FileName": file_name,
                "Size": payload.len() as u64,
                "SHA256": hex(&digest).to_ascii_uppercase(),
            }]
        }))
        .unwrap();
        (pin, trust_bytes, offer_bytes, feed_json)
    }

    #[test]
    fn manifest_url_for_win_has_no_query() {
        let raw = manifest_url(BASE, "win");
        let parsed = Url::parse(&raw).unwrap();

        assert_eq!(parsed.path(), "/solstone-windows/releases.win.json");
        assert!(parsed.query().is_none());
        assert!(!raw.contains('?'));
        assert!(!raw.contains("localVersion"));
        assert!(!raw.contains("stagingId"));
        assert!(!raw.contains("id="));
    }

    #[test]
    fn validate_and_derive_origin_rejects_userinfo_query_fragment_and_non_http() {
        assert_eq!(
            validate_and_derive_origin(BASE).unwrap(),
            "https://updates.solstone.app"
        );
        assert_eq!(
            validate_and_derive_origin("http://127.0.0.1:8080/solstone-windows").unwrap(),
            "http://127.0.0.1:8080"
        );
        assert_eq!(
            validate_and_derive_origin("http://[::1]:8080/solstone-windows").unwrap(),
            "http://[::1]:8080"
        );
        for bad in [
            "ftp://updates.solstone.app/solstone-windows",
            "file:///tmp/feed",
            "https://user@updates.solstone.app/solstone-windows",
            "https://user:pass@updates.solstone.app/solstone-windows",
            "https://updates.solstone.app/solstone-windows?a=1",
            "https://updates.solstone.app/solstone-windows?",
            "https://updates.solstone.app/solstone-windows#frag",
            "https://updates.solstone.app/solstone-windows#",
            "not a url",
        ] {
            assert!(
                validate_and_derive_origin(bad).is_err(),
                "expected rejection for {bad}"
            );
        }
    }

    #[test]
    fn manifest_url_honors_channel_arg() {
        assert_eq!(
            manifest_url(BASE, "beta"),
            "https://updates.solstone.app/solstone-windows/releases.beta.json"
        );
    }

    #[test]
    fn parse_feed_accepts_no_update_feed() {
        let feed = parse_feed(r#"{"Assets":[]}"#).unwrap();

        assert_eq!(feed.Assets.len(), 0);
    }

    #[test]
    fn parse_feed_accepts_available_full_asset() {
        let feed = parse_feed(
            r#"{"Assets":[{"Version":"1.2.3","Type":"Full","FileName":"Solstone-1.2.3-full.nupkg"}]}"#,
        )
        .unwrap();

        assert_eq!(feed.Assets.len(), 1);
        assert_eq!(feed.Assets[0].Type, "Full");
        assert_eq!(feed.Assets[0].FileName, "Solstone-1.2.3-full.nupkg");
    }

    #[test]
    fn parse_feed_preserves_delta_assets() {
        let feed = parse_feed(
            r#"{"Assets":[{"Version":"1.2.3","Type":"Full","FileName":"Solstone-1.2.3-full.nupkg"},{"Version":"1.2.3","Type":"Delta","FileName":"Solstone-1.2.3-1.2.2-delta.nupkg"}]}"#,
        )
        .unwrap();

        assert_eq!(feed.Assets.len(), 2);
        assert!(feed.Assets.iter().any(|asset| asset.Type == "Delta"));
    }

    #[test]
    fn parse_feed_rejects_malformed_json() {
        assert!(parse_feed("{ not json").is_err());
    }

    #[test]
    fn select_matching_full_asset_rejects_duplicates_higher_prerelease_empty_sha_and_higher_full() {
        let payload = b"canonical-package";
        let digest = sha256(payload);
        let offer = Offer {
            product: PRODUCT_WINDOWS_X86_64.to_owned(),
            lane: LANE_RELEASE.to_owned(),
            policy_generation: 1,
            sequence: 1,
            issued: 1000,
            expires: 2000,
            release: Release::new([2, 0, 99], 0),
            targets: vec![Target {
                path: expected_windows_target_path("2.0.99"),
                kind: KIND_FULL_PACKAGE.to_owned(),
                arch: ARCH_X86_64.to_owned(),
                length: payload.len() as u64,
                sha256: digest,
            }],
            advisories: Vec::new(),
        };
        let target = &offer.targets[0];
        let good = VelopackAsset {
            PackageId: "Solstone".into(),
            Version: "2.0.99".into(),
            Type: "Full".into(),
            FileName: "Solstone-2.0.99-full.nupkg".into(),
            Size: payload.len() as u64,
            SHA256: hex(&digest).to_ascii_uppercase(),
            ..Default::default()
        };
        let older = VelopackAsset {
            PackageId: "Solstone".into(),
            Version: "2.0.98".into(),
            Type: "Full".into(),
            FileName: "Solstone-2.0.98-full.nupkg".into(),
            Size: 5,
            SHA256: "AA".into(),
            ..Default::default()
        };
        let delta = VelopackAsset {
            PackageId: "Solstone".into(),
            Version: "2.0.99".into(),
            Type: "Delta".into(),
            FileName: "Solstone-2.0.99-delta.nupkg".into(),
            Size: 5,
            SHA256: "BB".into(),
            ..Default::default()
        };
        // Valid: returns singleton matching asset while ignoring Delta and older Full.
        let picked = select_matching_full_asset(
            VelopackAssetFeed {
                Assets: vec![older.clone(), good.clone(), delta],
            },
            &offer,
            target,
            "Solstone-2.0.99-full.nupkg",
        )
        .unwrap();
        assert_eq!(picked.Version, "2.0.99");

        // Duplicate Full at offered version refused.
        assert!(select_matching_full_asset(
            VelopackAssetFeed {
                Assets: vec![good.clone(), good.clone()],
            },
            &offer,
            target,
            "Solstone-2.0.99-full.nupkg",
        )
        .is_err());

        // Prerelease Full with numeric tuple >= offer refused.
        let mut pre = good.clone();
        pre.Version = "2.0.99-rc1".into();
        assert!(select_matching_full_asset(
            VelopackAssetFeed {
                Assets: vec![good.clone(), pre],
            },
            &offer,
            target,
            "Solstone-2.0.99-full.nupkg",
        )
        .is_err());

        // Higher Full refused.
        let mut higher = good.clone();
        higher.Version = "2.0.100".into();
        assert!(select_matching_full_asset(
            VelopackAssetFeed {
                Assets: vec![good.clone(), higher],
            },
            &offer,
            target,
            "Solstone-2.0.99-full.nupkg",
        )
        .is_err());

        // Empty SHA256 refused.
        let mut no_sha = good;
        no_sha.SHA256.clear();
        assert!(select_matching_full_asset(
            VelopackAssetFeed {
                Assets: vec![no_sha],
            },
            &offer,
            target,
            "Solstone-2.0.99-full.nupkg",
        )
        .is_err());
    }

    #[test]
    fn resolve_asset_url_accepts_full_nupkg() {
        let raw = resolve_asset_url(BASE, "Solstone-1.2.3-full.nupkg").unwrap();
        let parsed = Url::parse(&raw).unwrap();

        assert_eq!(parsed.scheme(), "https");
        assert_eq!(parsed.host_str(), Some("updates.solstone.app"));
        assert_eq!(parsed.path(), "/solstone-windows/Solstone-1.2.3-full.nupkg");
    }

    #[test]
    fn resolve_asset_url_accepts_delta_nupkg() {
        let raw = resolve_asset_url(BASE, "Solstone-1.2.3-1.2.2-delta.nupkg").unwrap();
        let parsed = Url::parse(&raw).unwrap();

        assert_eq!(
            parsed.path(),
            "/solstone-windows/Solstone-1.2.3-1.2.2-delta.nupkg"
        );
    }

    #[test]
    fn resolve_asset_url_rejects_percent_encoded_filename() {
        assert!(resolve_asset_url(BASE, "Solstone%20App-1.2.3-full.nupkg").is_err());
    }

    #[test]
    fn resolve_asset_url_rejects_absolute_cross_origin() {
        assert!(resolve_asset_url(BASE, "https://evil.example/x.nupkg").is_err());
    }

    #[test]
    fn resolve_asset_url_rejects_protocol_relative_cross_origin() {
        assert!(resolve_asset_url(BASE, "//evil.example/x.nupkg").is_err());
    }

    #[test]
    fn resolve_asset_url_rejects_path_escape() {
        assert!(resolve_asset_url(BASE, "/other/x.nupkg").is_err());
        assert!(resolve_asset_url(BASE, "../../../etc/passwd").is_err());
    }

    #[test]
    fn get_release_feed_https_hybrid_classical_and_redirect_refusal() {
        use rcgen::{
            BasicConstraints, CertificateParams, ExtendedKeyUsagePurpose, IsCa, KeyPair,
            KeyUsagePurpose, PKCS_ECDSA_P256_SHA256,
        };
        use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
        use rustls::{NamedGroup, ServerConfig, ServerConnection, StreamOwned};
        use std::io::{BufRead, BufReader, Write as _};
        use std::net::TcpListener;
        use std::sync::{Arc, Mutex};

        let now = 1_796_515_200;
        let (pin, trust_bytes, offer_bytes, feed_json) =
            signed_feed_fixture([2, 0, 99], b"package-bytes-2.0.99", now);

        fn spawn_feed_https(
            provider: Arc<rustls::crypto::CryptoProvider>,
            max_requests: usize,
            responder: impl Fn(&str) -> (&'static str, &'static str, Vec<u8>) + Send + 'static,
        ) -> (
            String,
            Vec<u8>,
            Arc<Mutex<Vec<NamedGroup>>>,
            Arc<Mutex<Vec<String>>>,
            std::thread::JoinHandle<()>,
        ) {
            let ca_key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
            let mut ca_params = CertificateParams::new(Vec::<String>::new()).unwrap();
            ca_params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
            ca_params.key_usages = vec![
                KeyUsagePurpose::DigitalSignature,
                KeyUsagePurpose::KeyCertSign,
            ];
            let ca = ca_params.self_signed(&ca_key).unwrap();
            let ca_der = ca.der().to_vec();

            let leaf_key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
            let mut leaf_params = CertificateParams::new(vec!["localhost".to_string()]).unwrap();
            leaf_params
                .extended_key_usages
                .push(ExtendedKeyUsagePurpose::ServerAuth);
            let leaf = leaf_params.signed_by(&leaf_key, &ca, &ca_key).unwrap();

            let server_cfg = Arc::new(
                ServerConfig::builder_with_provider(provider)
                    .with_safe_default_protocol_versions()
                    .unwrap()
                    .with_no_client_auth()
                    .with_single_cert(
                        vec![
                            CertificateDer::from(leaf.der().to_vec()),
                            CertificateDer::from(ca_der.clone()),
                        ],
                        PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(leaf_key.serialize_der())),
                    )
                    .unwrap(),
            );
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let port = listener.local_addr().unwrap().port();
            let groups = Arc::new(Mutex::new(Vec::new()));
            let paths = Arc::new(Mutex::new(Vec::new()));
            let groups_c = Arc::clone(&groups);
            let paths_c = Arc::clone(&paths);
            let handle = std::thread::spawn(move || {
                for _ in 0..max_requests {
                    let Ok((tcp, _)) = listener.accept() else {
                        break;
                    };
                    let conn = ServerConnection::new(Arc::clone(&server_cfg)).unwrap();
                    let mut tls = StreamOwned::new(conn, tcp);
                    let mut line = String::new();
                    let mut reader = BufReader::new(&mut tls);
                    if reader.read_line(&mut line).is_ok() && !line.is_empty() {
                        let req_path = line.split_whitespace().nth(1).unwrap_or("/").to_string();
                        paths_c.lock().unwrap().push(req_path.clone());
                        loop {
                            let mut hdr = String::new();
                            if reader.read_line(&mut hdr).is_err() || hdr.trim().is_empty() {
                                break;
                            }
                        }
                        let tls = reader.into_inner();
                        if let Some(group) = tls.conn.negotiated_key_exchange_group() {
                            groups_c.lock().unwrap().push(group.name());
                        }
                        let (status_line, extra_header, body) = responder(&req_path);
                        let resp_head = format!(
                            "HTTP/1.1 {status_line}\r\n{extra_header}Content-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len()
                        );
                        let _ = tls.write_all(resp_head.as_bytes());
                        let _ = tls.write_all(&body);
                        let _ = tls.flush();
                    }
                }
            });
            (
                format!("https://localhost:{port}/solstone-windows"),
                ca_der,
                groups,
                paths,
                handle,
            )
        }

        let app = Manifest::default();
        let offer_path = offer_origin_path_for(PRODUCT_WINDOWS_X86_64, LANE_RELEASE);

        // 1. Hybrid-capable server (X25519 ordered before X25519MLKEM768)
        let mut hybrid_provider = rustls::crypto::aws_lc_rs::default_provider();
        hybrid_provider.kx_groups = vec![
            rustls::crypto::aws_lc_rs::kx_group::X25519,
            rustls::crypto::aws_lc_rs::kx_group::X25519MLKEM768,
        ];
        let (t1, o1, f1, op1) = (
            trust_bytes.clone(),
            offer_bytes.clone(),
            feed_json.clone(),
            offer_path.clone(),
        );
        let (base, ca, groups, paths, server) =
            spawn_feed_https(Arc::new(hybrid_provider), 3, move |path| {
                if path == TRUST_BUNDLE_PATH {
                    ("200 OK", "", t1.clone())
                } else if path == op1 {
                    ("200 OK", "", o1.clone())
                } else if path == "/solstone-windows/releases.win.json" {
                    ("200 OK", "", f1.clone())
                } else {
                    ("404 Not Found", "", Vec::new())
                }
            });
        let state_hybrid = tempfile::tempdir().unwrap();
        let source = R2FeedSource::fixture(
            base,
            state_hybrid.path().to_path_buf(),
            String::new(),
            pin.clone(),
            now,
        )
        .with_test_tls_config(
            pl_transport_win::release_signature::update_https_tls_config_with_roots(vec![
                ureq::tls::Certificate::from_der(&ca).to_owned(),
            ]),
        );
        let feed = source
            .get_release_feed("win", &app, "ignored-user-id")
            .expect("hybrid HTTPS feed fetch must succeed");
        server.join().unwrap();
        assert_eq!(feed.Assets.len(), 1);
        assert_eq!(feed.Assets[0].Version, "2.0.99");
        assert!(source.last_bound_offer().is_some());
        assert_eq!(
            *groups.lock().unwrap(),
            vec![
                NamedGroup::X25519MLKEM768,
                NamedGroup::X25519MLKEM768,
                NamedGroup::X25519MLKEM768,
            ]
        );
        assert_eq!(
            *paths.lock().unwrap(),
            vec![
                TRUST_BUNDLE_PATH.to_string(),
                offer_path.clone(),
                "/solstone-windows/releases.win.json".to_string(),
            ]
        );

        // 2. Classical-only server (X25519)
        let mut classical_provider = rustls::crypto::aws_lc_rs::default_provider();
        classical_provider.kx_groups = vec![rustls::crypto::aws_lc_rs::kx_group::X25519];
        let op2 = offer_path.clone();
        let (base, ca, groups, _paths, server) =
            spawn_feed_https(Arc::new(classical_provider), 3, move |path| {
                if path == TRUST_BUNDLE_PATH {
                    ("200 OK", "", trust_bytes.clone())
                } else if path == op2 {
                    ("200 OK", "", offer_bytes.clone())
                } else if path == "/solstone-windows/releases.win.json" {
                    ("200 OK", "", feed_json.clone())
                } else {
                    ("404 Not Found", "", Vec::new())
                }
            });
        let state_classical = tempfile::tempdir().unwrap();
        let source = R2FeedSource::fixture(
            base,
            state_classical.path().to_path_buf(),
            String::new(),
            pin.clone(),
            now,
        )
        .with_test_tls_config(
            pl_transport_win::release_signature::update_https_tls_config_with_roots(vec![
                ureq::tls::Certificate::from_der(&ca).to_owned(),
            ]),
        );
        let feed = source
            .get_release_feed("win", &app, "ignored-user-id")
            .expect("classical HTTPS feed fetch must succeed");
        server.join().unwrap();
        assert_eq!(feed.Assets.len(), 1);
        assert_eq!(
            *groups.lock().unwrap(),
            vec![NamedGroup::X25519, NamedGroup::X25519, NamedGroup::X25519]
        );

        // 3. HTTPS 302 redirect must still be refused
        let (base, ca, _groups, _paths, server) = spawn_feed_https(
            Arc::new(rustls::crypto::aws_lc_rs::default_provider()),
            1,
            |_path| {
                (
                    "302 Found",
                    "Location: https://evil.example/trust.cbor\r\n",
                    Vec::new(),
                )
            },
        );
        let state_redir = tempfile::tempdir().unwrap();
        let source = R2FeedSource::fixture(
            base,
            state_redir.path().to_path_buf(),
            String::new(),
            pin,
            now,
        )
        .with_test_tls_config(
            pl_transport_win::release_signature::update_https_tls_config_with_roots(vec![
                ureq::tls::Certificate::from_der(&ca).to_owned(),
            ]),
        );
        let res = source.get_release_feed("win", &app, "ignored-user-id");
        server.join().unwrap();
        assert!(res.is_err(), "HTTPS 302 redirect must be refused");
    }
}
