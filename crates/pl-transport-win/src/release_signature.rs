// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Package signature verification, production download, and sidecar validation.

use base64::Engine as _;
use std::fs::File;
use std::io::{Read, Seek, Write};
use std::path::Path;
use std::sync::mpsc::Sender;

use aws_lc_rs::digest;
use minisign::{PublicKey, PublicKeyBox, SignatureBox};

const PRODUCTION_PUBLIC_KEY: &str = include_str!("../../../packaging/keys/solstone-release.pub");

/// Active release minisign public key: the compiled production pin in default
/// and release builds, or the file named by `SOLSTONE_WINDOWS_MINISIGN_PIN`
/// strictly under debug-only `update-test-origin`.
pub fn active_release_public_key() -> Result<String, String> {
    #[cfg(feature = "update-test-origin")]
    if let Ok(raw) = std::env::var("SOLSTONE_WINDOWS_MINISIGN_PIN") {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            return std::fs::read_to_string(trimmed)
                .map_err(|e| format!("failed to read test release public key: {e}"));
        }
    }
    Ok(PRODUCTION_PUBLIC_KEY.to_string())
}

fn verify_package_trusted_comment(
    sidecar_text: &str,
    sig_box: &SignatureBox,
    file_name: &str,
) -> Result<(), String> {
    observer_update::admission::check_minisign_package_trusted_comment(sidecar_text, file_name)?;
    let comment = sig_box
        .trusted_comment()
        .map_err(|e| format!("invalid trusted comment: {e}"))?;
    let expected = observer_update::admission::expected_package_trusted_comment(file_name);
    if comment != expected {
        return Err(format!(
            "detached signature trusted comment must be exactly '{expected}'"
        ));
    }
    Ok(())
}

fn parse_signature(text: &str) -> Result<SignatureBox, String> {
    let mut lines = text.lines();
    let global = lines.nth(3).ok_or("missing comment signature")?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(global.trim())
        .map_err(|e| format!("invalid comment signature: {e}"))?;
    if bytes.len() != 64 || lines.next().is_some() {
        return Err("comment signature must contain exactly 64 bytes".to_string());
    }
    let signature =
        SignatureBox::from_string(text).map_err(|e| format!("invalid signature format: {e}"))?;
    if !signature.is_prehashed() {
        return Err("legacy Ed signature rejected: signature must be prehashed ED".to_string());
    }
    signature
        .trusted_comment()
        .map_err(|e| format!("invalid trusted comment: {e}"))?;
    Ok(signature)
}

/// Internal verification helper supporting key injection for unit tests.
fn verify_signature_with_key<R: Read + Seek>(
    key_text: &str,
    signature_text: &str,
    package: R,
) -> Result<(), String> {
    let pk = PublicKeyBox::from_string(key_text)
        .map_err(|e| format!("invalid public key box: {e}"))?
        .into_public_key()
        .map_err(|e| format!("invalid public key: {e}"))?;

    let sig_box = parse_signature(signature_text)?;

    minisign::verify(&pk, &sig_box, package, true, false, false)
        .map_err(|e| format!("signature verification failed: {e}"))
}

/// Verifies a package signature using the active release public key (without
/// pinning the package filename trusted comment, for low-level fixture tests).
pub fn verify_release_signature<R: Read + Seek>(
    signature_text: &str,
    package: R,
) -> Result<(), String> {
    let key_text = active_release_public_key()?;
    verify_signature_with_key(&key_text, signature_text, package)
}

/// Verifies a package signature against an explicit key AND enforces the exact
/// canonical trusted comment `package <file_name>`.
pub fn verify_package_signature_with_key<R: Read + Seek>(
    key_text: &str,
    file_name: &str,
    signature_text: &str,
    package: R,
) -> Result<(), String> {
    let pk = PublicKeyBox::from_string(key_text)
        .map_err(|e| format!("invalid public key box: {e}"))?
        .into_public_key()
        .map_err(|e| format!("invalid public key: {e}"))?;
    let sig_box = parse_signature(signature_text)?;
    verify_package_trusted_comment(signature_text, &sig_box, file_name)?;
    minisign::verify(&pk, &sig_box, package, true, false, false)
        .map_err(|e| format!("signature verification failed: {e}"))
}

/// Verifies a package signature using the active release public key AND enforces
/// the exact canonical trusted comment `package <file_name>`.
pub fn verify_package_signature<R: Read + Seek>(
    file_name: &str,
    signature_text: &str,
    package: R,
) -> Result<(), String> {
    let key_text = active_release_public_key()?;
    verify_package_signature_with_key(&key_text, file_name, signature_text, package)
}

/// Verifies a package signature with an explicit public key (test-only).
#[cfg(any(test, feature = "update-test-fixtures"))]
pub fn verify_release_signature_with_key<R: Read + Seek>(
    key_text: &str,
    signature_text: &str,
    package: R,
) -> Result<(), String> {
    verify_signature_with_key(key_text, signature_text, package)
}

/// Ephemeral minisign test key helper for signing packages in cross-crate debug tests.
#[cfg(any(test, all(feature = "update-test-fixtures", debug_assertions)))]
pub struct TestMinisignKey {
    pair: minisign::KeyPair,
    pub public_key_text: String,
}

#[cfg(any(test, all(feature = "update-test-fixtures", debug_assertions)))]
impl TestMinisignKey {
    pub fn generate() -> Self {
        let pair =
            minisign::KeyPair::generate_unencrypted_keypair().expect("ephemeral minisign keypair");
        let public_key_text = pair.pk.to_box().expect("public key box").to_string();
        Self {
            pair,
            public_key_text,
        }
    }

    pub fn sign_bytes(&self, bytes: &[u8], trusted_comment: &str) -> String {
        minisign::sign(
            Some(&self.pair.pk),
            &self.pair.sk,
            std::io::Cursor::new(bytes),
            Some(trusted_comment),
            None,
        )
        .expect("minisign sign")
        .to_string()
    }

    pub fn sign_package(&self, file_name: &str, bytes: &[u8]) -> String {
        let comment = observer_update::admission::expected_package_trusted_comment(file_name);
        self.sign_bytes(bytes, &comment)
    }
}

/// Production package verifier implementing observer-update's PackageVerifier trait.
pub struct ProductionReleaseVerifier;

impl observer_update::admission::PackageVerifier for ProductionReleaseVerifier {
    fn verify(
        &self,
        package: &mut (dyn observer_update::admission::ReadSeek + '_),
        sidecar_text: &str,
    ) -> Result<(), String> {
        verify_release_signature(sidecar_text, package)
    }
}

/// Package verifier binding prehashed `ED` verification to the exact canonical
/// trusted comment `package <file_name>`.
pub struct PackageNamedReleaseVerifier {
    pub file_name: String,
    key_override: Option<String>,
}

impl PackageNamedReleaseVerifier {
    pub fn new(file_name: impl Into<String>) -> Self {
        Self {
            file_name: file_name.into(),
            key_override: None,
        }
    }

    #[cfg(any(test, feature = "update-test-fixtures"))]
    pub fn with_key(file_name: impl Into<String>, key_text: impl Into<String>) -> Self {
        Self {
            file_name: file_name.into(),
            key_override: Some(key_text.into()),
        }
    }
}

impl observer_update::admission::PackageVerifier for PackageNamedReleaseVerifier {
    fn verify(
        &self,
        package: &mut (dyn observer_update::admission::ReadSeek + '_),
        sidecar_text: &str,
    ) -> Result<(), String> {
        match self.key_override.as_deref() {
            Some(key) => {
                verify_package_signature_with_key(key, &self.file_name, sidecar_text, package)
            }
            None => verify_package_signature(&self.file_name, sidecar_text, package),
        }
    }
}

/// Test package verifier wrapping an arbitrary public key.
#[cfg(any(test, feature = "update-test-fixtures"))]
pub struct KeyedTestReleaseVerifier<'a>(pub &'a str);

#[cfg(any(test, feature = "update-test-fixtures"))]
impl<'a> observer_update::admission::PackageVerifier for KeyedTestReleaseVerifier<'a> {
    fn verify(
        &self,
        package: &mut (dyn observer_update::admission::ReadSeek + '_),
        sidecar_text: &str,
    ) -> Result<(), String> {
        verify_release_signature_with_key(self.0, sidecar_text, package)
    }
}

/// Shared TLS configuration for HTTPS update requests: explicit `aws-lc-rs`
/// crypto provider (which prefers hybrid `X25519MLKEM768` under
/// `prefer-post-quantum` with classical fallback) over bundled WebPKI roots.
pub fn update_https_tls_config() -> ureq::tls::TlsConfig {
    update_https_tls_config_for_roots(ureq::tls::RootCerts::WebPki)
}

fn update_https_tls_config_for_roots(roots: ureq::tls::RootCerts) -> ureq::tls::TlsConfig {
    ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::Rustls)
        .root_certs(roots)
        .unversioned_rustls_crypto_provider(std::sync::Arc::new(
            rustls::crypto::aws_lc_rs::default_provider(),
        ))
        .build()
}

/// Test-only HTTPS update TLS config anchored to explicit root certificates,
/// exercising the same `aws-lc-rs` provider as production.
#[cfg(any(test, feature = "update-test-fixtures"))]
pub fn update_https_tls_config_with_roots(
    roots: Vec<ureq::tls::Certificate<'static>>,
) -> ureq::tls::TlsConfig {
    update_https_tls_config_for_roots(ureq::tls::RootCerts::new_with_certs(&roots))
}

/// Production package download, streaming signature verification, and nuspec admission.
#[allow(clippy::too_many_arguments)]
fn download_and_verify_entry_impl(
    key_text: &str,
    feed_base: &str,
    asset_type: &str,
    file_name: &str,
    expected_version: &str,
    expected_len: Option<u64>,
    expected_sha256: Option<[u8; 32]>,
    require_single_squirrel: bool,
    partial_file: &Path,
    progress_sender: Option<Sender<i16>>,
    automatic_cost: Option<&mut dyn FnMut() -> observer_update::NetworkCost>,
    tls_config: ureq::tls::TlsConfig,
) -> Result<String, String> {
    // 1. Non-full type -> Err before network
    if !observer_update::admission::is_full_asset_type(asset_type) {
        return Err(format!(
            "asset type '{asset_type}' is not a Full release package"
        ));
    }

    // 2. Plain-name and same-origin query-free URLs
    observer_update::admission::check_plain_filename(file_name)?;
    let pkg_url = observer_update::admission::sibling_url(feed_base, file_name)?;
    let sig_name = format!("{file_name}.minisig");
    let sig_url = observer_update::admission::sibling_url(feed_base, &sig_name)?;

    // 3. GET sidecar with no-redirect ureq agent. No pooling: each GET opens a
    // fresh connection, so a kept-alive socket the server or a middlebox closed
    // between the two GETs can never fail the package GET.
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .max_redirects(0)
        .max_idle_connections(0)
        .tls_config(tls_config)
        .build()
        .into();

    let sig_req = agent.get(&sig_url);
    let sig_res = sig_req
        .call()
        .map_err(|e| format!("failed to GET sidecar signature from {sig_url}: {e}"))?;

    let sig_status = sig_res.status();
    if !sig_status.is_success() {
        return Err(format!("sidecar GET returned HTTP status {sig_status}"));
    }

    let (_head, body) = sig_res.into_parts();
    let mut sig_reader = body.into_reader();
    let sidecar_text = observer_update::admission::read_sidecar_bounded(&mut sig_reader)
        .map_err(|e| format!("sidecar read failed: {e}"))?;

    // 4. Reject non-ED algorithm and non-canonical trusted comment before package GET
    let pk = PublicKeyBox::from_string(key_text)
        .map_err(|e| format!("invalid public key box: {e}"))?
        .into_public_key()
        .map_err(|e| format!("invalid public key: {e}"))?;

    let sig_box = parse_signature(&sidecar_text)?;
    verify_package_trusted_comment(&sidecar_text, &sig_box, file_name)?;

    // 5. GET package with same no-redirect agent and stream body through verify + file tee
    let pkg_req = agent.get(&pkg_url);
    let pkg_res = match pkg_req.call() {
        Ok(res) => res,
        Err(e) => {
            let _ = std::fs::remove_file(partial_file);
            return Err(format!("failed to GET package from {pkg_url}: {e}"));
        }
    };

    let pkg_status = pkg_res.status();
    if !pkg_status.is_success() {
        let _ = std::fs::remove_file(partial_file);
        return Err(format!("package GET returned HTTP status {pkg_status}"));
    }

    let (pkg_head, pkg_body) = pkg_res.into_parts();
    let total_size = pkg_head
        .headers
        .get("Content-Length")
        .and_then(|s| s.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok());

    if let (Some(content_len), Some(exp_len)) = (total_size, expected_len) {
        if content_len != exp_len {
            let _ = std::fs::remove_file(partial_file);
            return Err(format!(
                "package Content-Length {content_len} does not match authorized length {exp_len}"
            ));
        }
    }

    if let Some(parent) = partial_file.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let reader = pkg_body.into_reader();
    stream_verify_and_promote(
        &pk,
        &sig_box,
        &sidecar_text,
        expected_version,
        expected_len,
        expected_sha256,
        require_single_squirrel,
        partial_file,
        &sig_name,
        expected_len.or(total_size),
        reader,
        progress_sender,
        automatic_cost,
    )?;

    // 8. Return sidecar text on success
    Ok(sidecar_text)
}

/// Body read, streaming signature verification, digest/length enforcement,
/// Nuspec check, optional single-`Squirrel.exe` check, and atomic promotion.
#[allow(clippy::too_many_arguments)]
fn stream_verify_and_promote(
    pk: &PublicKey,
    sig_box: &SignatureBox,
    sidecar_text: &str,
    expected_version: &str,
    expected_len: Option<u64>,
    expected_sha256: Option<[u8; 32]>,
    require_single_squirrel: bool,
    partial_file: &Path,
    sig_name: &str,
    total_size: Option<u64>,
    mut reader: impl std::io::Read,
    progress_sender: Option<Sender<i16>>,
    mut automatic_cost: Option<&mut dyn FnMut() -> observer_update::NetworkCost>,
) -> Result<(), String> {
    if let Some(parent) = partial_file.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let sidecar_final = partial_file
        .parent()
        .ok_or("partial package has no parent")?
        .join(sig_name);
    let sidecar_partial = sidecar_final.with_file_name(format!("{sig_name}.partial"));

    let result = (|| -> Result<(), String> {
        if let Some(ref mut probe) = automatic_cost {
            if !observer_update::automatic_download_eligible(true, probe()) {
                return Err("automatic download ineligible before stream".to_string());
            }
        }

        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(partial_file)
            .map_err(|e| format!("partial package create failed: {e}"))?;
        let mut sha_ctx = digest::Context::new(&digest::SHA256);
        let mut downloaded = 0u64;
        let mut buffer = [0u8; 65536];
        loop {
            if let Some(ref mut probe) = automatic_cost {
                if !observer_update::automatic_download_eligible(true, probe()) {
                    return Err("automatic download became ineligible during stream".to_string());
                }
            }
            let size = reader
                .read(&mut buffer)
                .map_err(|e| format!("package read failed: {e}"))?;
            if size == 0 {
                break;
            }
            downloaded = downloaded
                .checked_add(size as u64)
                .ok_or_else(|| "package stream length overflow".to_string())?;
            if let Some(limit) = expected_len {
                if downloaded > limit {
                    return Err(format!(
                        "package stream exceeded authorized length of {limit} bytes"
                    ));
                }
            }
            file.write_all(&buffer[..size])
                .map_err(|e| format!("package write failed: {e}"))?;
            sha_ctx.update(&buffer[..size]);
            if let Some(ref mut probe) = automatic_cost {
                if !observer_update::automatic_download_eligible(true, probe()) {
                    return Err("automatic download became ineligible after write".to_string());
                }
            }
            if let (Some(total), Some(sender)) = (total_size.filter(|v| *v > 0), &progress_sender) {
                let percent = (u128::from(downloaded) * 100 / u128::from(total)).min(100) as i16;
                let _ = sender.send(percent);
            }
        }
        if let Some(limit) = expected_len {
            if downloaded != limit {
                return Err(format!(
                    "package length {downloaded} does not match authorized length {limit}"
                ));
            }
        }
        let stream_sha: [u8; 32] = sha_ctx
            .finish()
            .as_ref()
            .try_into()
            .expect("sha256 is 32 bytes");
        if let Some(want_sha) = expected_sha256 {
            if stream_sha != want_sha {
                return Err("package SHA-256 does not match authorized offer digest".to_string());
            }
        }
        file.sync_all()
            .map_err(|e| format!("package sync failed: {e}"))?;
        drop(file);

        if let Some(ref mut probe) = automatic_cost {
            if !observer_update::automatic_download_eligible(true, probe()) {
                return Err("automatic download became ineligible before verification".to_string());
            }
        }

        let mut package = observer_update::admission::open_regular_package(partial_file)?;
        if expected_len.is_some() || expected_sha256.is_some() {
            let (reopened_len, reopened_sha) =
                crate::update_auth::profile::stream_open_file_sha256(
                    &mut package.file,
                    expected_len,
                )
                .map_err(|e| format!("reopened package hash check failed: {e}"))?;
            if let Some(limit) = expected_len {
                if reopened_len != limit {
                    return Err(format!(
                        "reopened package length {reopened_len} does not match authorized length {limit}"
                    ));
                }
            }
            if let Some(want_sha) = expected_sha256 {
                if reopened_sha != want_sha {
                    return Err(
                        "reopened package SHA-256 does not match authorized offer digest"
                            .to_string(),
                    );
                }
            }
        }
        minisign::verify(pk, sig_box, &mut package.file, true, false, false)
            .map_err(|e| format!("package signature verification failed: {e}"))?;
        observer_update::admission::verify_nuspec(&mut package.file, expected_version)?;
        if require_single_squirrel {
            let _ = hash_single_squirrel_exe(&mut package.file)?;
        }
        drop(package);

        let mut sidecar = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&sidecar_partial)
            .map_err(|e| format!("sidecar create failed: {e}"))?;
        sidecar
            .write_all(sidecar_text.as_bytes())
            .map_err(|e| format!("sidecar write failed: {e}"))?;
        sidecar
            .sync_all()
            .map_err(|e| format!("sidecar sync failed: {e}"))?;
        drop(sidecar);

        if let Some(ref mut probe) = automatic_cost {
            if !observer_update::automatic_download_eligible(true, probe()) {
                return Err("automatic download became ineligible before promotion".to_string());
            }
        }

        std::fs::rename(&sidecar_partial, &sidecar_final)
            .map_err(|e| format!("sidecar promotion failed: {e}"))?;
        Ok(())
    })();

    if result.is_err() {
        let _ = std::fs::remove_file(partial_file);
        let _ = std::fs::remove_file(&sidecar_partial);
    }
    result
}

/// Production package download entry point (enforces exact `package <file_name>` trusted comment).
#[allow(clippy::too_many_arguments)]
pub fn download_and_verify_release_entry(
    feed_base: &str,
    asset_type: &str,
    file_name: &str,
    expected_version: &str,
    partial_file: &Path,
    progress_sender: Option<Sender<i16>>,
    automatic_cost: Option<&mut dyn FnMut() -> observer_update::NetworkCost>,
) -> Result<String, String> {
    let key_text = active_release_public_key()?;
    download_and_verify_entry_impl(
        &key_text,
        feed_base,
        asset_type,
        file_name,
        expected_version,
        None,
        None,
        false,
        partial_file,
        progress_sender,
        automatic_cost,
        update_https_tls_config(),
    )
}

/// Dual-authenticated production package download bound to an exact offer target
/// length, SHA-256 digest, canonical `package <file_name>` trusted comment,
/// strict `.nuspec`, and unique `Squirrel.exe` helper entry.
#[allow(clippy::too_many_arguments)]
pub fn download_and_verify_release_entry_bound(
    feed_base: &str,
    asset_type: &str,
    file_name: &str,
    expected_version: &str,
    expected_len: u64,
    expected_sha256: [u8; 32],
    partial_file: &Path,
    progress_sender: Option<Sender<i16>>,
    automatic_cost: Option<&mut dyn FnMut() -> observer_update::NetworkCost>,
) -> Result<String, String> {
    let key_text = active_release_public_key()?;
    download_and_verify_entry_impl(
        &key_text,
        feed_base,
        asset_type,
        file_name,
        expected_version,
        Some(expected_len),
        Some(expected_sha256),
        true,
        partial_file,
        progress_sender,
        automatic_cost,
        update_https_tls_config(),
    )
}

/// Test-only bound package download entry point with explicit minisign key and TLS config.
#[cfg(any(test, feature = "update-test-fixtures"))]
#[allow(clippy::too_many_arguments)]
pub fn download_and_verify_release_entry_bound_with_key(
    key_text: &str,
    feed_base: &str,
    asset_type: &str,
    file_name: &str,
    expected_version: &str,
    expected_len: u64,
    expected_sha256: [u8; 32],
    partial_file: &Path,
    progress_sender: Option<Sender<i16>>,
    automatic_cost: Option<&mut dyn FnMut() -> observer_update::NetworkCost>,
    tls_config: Option<ureq::tls::TlsConfig>,
) -> Result<String, String> {
    download_and_verify_entry_impl(
        key_text,
        feed_base,
        asset_type,
        file_name,
        expected_version,
        Some(expected_len),
        Some(expected_sha256),
        true,
        partial_file,
        progress_sender,
        automatic_cost,
        tls_config.unwrap_or_else(update_https_tls_config),
    )
}

/// Test-only package download entry point with key injection.
#[cfg(any(test, feature = "update-test-fixtures"))]
#[allow(clippy::too_many_arguments)]
pub fn download_and_verify_release_entry_with_key(
    key_text: &str,
    feed_base: &str,
    asset_type: &str,
    file_name: &str,
    expected_version: &str,
    partial_file: &Path,
    progress_sender: Option<Sender<i16>>,
    automatic_cost: Option<&mut dyn FnMut() -> observer_update::NetworkCost>,
) -> Result<String, String> {
    download_and_verify_entry_impl(
        key_text,
        feed_base,
        asset_type,
        file_name,
        expected_version,
        None,
        None,
        false,
        partial_file,
        progress_sender,
        automatic_cost,
        update_https_tls_config(),
    )
}

struct DigestSink(digest::Context);

impl Write for DigestSink {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.update(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Compute the SHA-256 of the single path-segment `Squirrel.exe` entry inside an
/// open verified `.nupkg` handle and rewind the handle to offset 0.
pub fn hash_single_squirrel_exe(package: &mut File) -> Result<[u8; 32], String> {
    let mut sink = DigestSink(digest::Context::new(&digest::SHA256));
    observer_update::admission::stream_single_squirrel_exe(package, &mut sink)?;
    sink.0
        .finish()
        .as_ref()
        .try_into()
        .map_err(|_| "sha256 digest length mismatch".to_string())
}

/// Verify an extracted `<root>\Update.exe` helper against `expected_sha256`,
/// refusing missing paths, symlinks, and Windows reparse points, and return the
/// held read-only handle (`FILE_SHARE_READ` on Windows) so callers keep it open
/// through helper spawn.
pub fn verify_extracted_helper(
    update_exe: &Path,
    expected_sha256: &[u8; 32],
) -> Result<File, String> {
    let mut held = observer_update::admission::open_regular_package(update_exe)
        .map_err(|e| format!("extracted update helper unavailable: {e}"))?;
    let (_, actual_sha256) = crate::update_auth::profile::stream_open_file_sha256(
        &mut held.file,
        Some(observer_update::admission::MAX_SQUIRREL_EXE_BYTES),
    )
    .map_err(|e| format!("failed to hash extracted update helper: {e}"))?;
    if actual_sha256 != *expected_sha256 {
        return Err("extracted update helper SHA-256 does not match verified package".to_string());
    }
    if !path_matches_held(update_exe, &held.file) {
        return Err("extracted update helper changed identity before spawn".to_string());
    }
    Ok(held.file)
}

/// Checks that `path` still resolves (without traversing symlinks or reparse points)
/// to the same regular file identity as `held`.
pub fn path_matches_held(path: &Path, held: &File) -> bool {
    #[cfg(windows)]
    {
        windows_path_matches_held(path, held)
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let Ok(sym) = std::fs::symlink_metadata(path) else {
            return false;
        };
        if sym.file_type().is_symlink() || !sym.file_type().is_file() {
            return false;
        }
        let Ok(held_meta) = held.metadata() else {
            return false;
        };
        sym.dev() == held_meta.dev() && sym.ino() == held_meta.ino()
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (path, held);
        false
    }
}

/// Returns the Windows volume serial number and 64-bit file index for an open file.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn windows_file_id(file: &std::fs::File) -> Result<(u32, u64), String> {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Storage::FileSystem::{
        GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
    };

    let handle = HANDLE(file.as_raw_handle());
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: GetFileInformationByHandle is called with a valid file handle and pointer to out struct.
    unsafe {
        GetFileInformationByHandle(handle, &mut info)
            .map_err(|e| format!("GetFileInformationByHandle failed: {e}"))?;
    }
    let index = ((info.nFileIndexHigh as u64) << 32) | (info.nFileIndexLow as u64);
    Ok((info.dwVolumeSerialNumber, index))
}

/// Checks that a path exists as a non-reparse regular file and has the identical
/// volume serial number and 64-bit file index as the held open file descriptor.
#[cfg(windows)]
pub fn windows_path_matches_held(path: &std::path::Path, held: &std::fs::File) -> bool {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    const FILE_SHARE_READ: u32 = 1;

    let Ok(sym_meta) = std::fs::symlink_metadata(path) else {
        return false;
    };
    if sym_meta.file_type().is_symlink()
        || !sym_meta.file_type().is_file()
        || (sym_meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0
    {
        return false;
    }
    let Ok(fresh_file) = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
    else {
        return false;
    };
    let Ok(fresh_meta) = fresh_file.metadata() else {
        return false;
    };
    if fresh_meta.file_type().is_symlink()
        || !fresh_meta.file_type().is_file()
        || (fresh_meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0
    {
        return false;
    }
    let Ok(held_id) = windows_file_id(held) else {
        return false;
    };
    let Ok(fresh_id) = windows_file_id(&fresh_file) else {
        return false;
    };
    held_id == fresh_id
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, SeekFrom};
    #[cfg(feature = "transport-tests")]
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering};

    const FIXTURE_PUB: &str = include_str!("../tests/fixtures/update/fixture-pub.pub");
    const FIXTURE_NUPKG: &[u8] =
        include_bytes!("../tests/fixtures/update/fixture-2.0.34-full.nupkg");
    const FIXTURE_SIG: &str =
        include_str!("../tests/fixtures/update/fixture-2.0.34-full.nupkg.minisig");

    fn make_test_nupkg(id: &str, version: &str) -> Vec<u8> {
        let mut buf = Cursor::new(Vec::new());
        let mut zip = zip::ZipWriter::new(&mut buf);
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("Solstone.nuspec", options).unwrap();
        let nuspec = format!(
            r#"<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://schemas.microsoft.com/packaging/2010/07/nuspec.xsd">
<metadata>
<id>{id}</id>
<version>{version}</version>
<channel>win</channel>
<os>win</os>
<rid>win-x64</rid>
<machineArchitecture>x64</machineArchitecture>
<mainExe>solstone-windows-app.exe</mainExe>
</metadata>
</package>"#
        );
        zip.write_all(nuspec.as_bytes()).unwrap();
        zip.start_file("lib/net45/solstone-windows-app.exe", options)
            .unwrap();
        zip.write_all(b"exe payload").unwrap();
        zip.finish().unwrap();
        buf.into_inner()
    }

    #[test]
    fn malformed_comment_signature_refuses_without_panicking() {
        for global in [
            "",
            "AA==",
            &base64::engine::general_purpose::STANDARD.encode([0u8; 65]),
        ] {
            let mut lines: Vec<_> = FIXTURE_SIG.lines().collect();
            lines[3] = global;
            let signature = lines.join("\n") + "\n";
            let result = std::panic::catch_unwind(|| {
                verify_release_signature_with_key(
                    FIXTURE_PUB,
                    &signature,
                    Cursor::new(FIXTURE_NUPKG),
                )
            });
            assert!(result
                .expect("malformed signatures must not panic")
                .is_err());
        }
    }

    #[test]
    fn test_ephemeral_key_signing_and_admission() {
        let keypair = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
        let pub_text = keypair.pk.to_box().unwrap().to_string();

        let nupkg_bytes = make_test_nupkg("Solstone", "2.0.34");
        let sig_box = minisign::sign(
            Some(&keypair.pk),
            &keypair.sk,
            Cursor::new(&nupkg_bytes),
            Some("trusted comment"),
            None,
        )
        .unwrap();
        let sig_text = sig_box.to_string();

        // Positive case: admits
        let mut reader = Cursor::new(&nupkg_bytes);
        assert!(verify_release_signature_with_key(&pub_text, &sig_text, &mut reader).is_ok());

        let verifier = KeyedTestReleaseVerifier(&pub_text);
        let admission = observer_update::admission::admit_package_reader(
            &mut Cursor::new(&nupkg_bytes),
            Some(&sig_text),
            "2.0.34",
            &verifier,
        );
        assert_eq!(admission, observer_update::admission::Admission::Ready);

        // Missing signature -> NotReady
        let not_ready = observer_update::admission::admit_package_reader(
            &mut Cursor::new(&nupkg_bytes),
            None,
            "2.0.34",
            &verifier,
        );
        assert_eq!(not_ready, observer_update::admission::Admission::NotReady);

        // Malformed signature -> Refuse
        let malformed = observer_update::admission::admit_package_reader(
            &mut Cursor::new(&nupkg_bytes),
            Some("not a minisign signature"),
            "2.0.34",
            &verifier,
        );
        assert_eq!(malformed, observer_update::admission::Admission::Refuse);

        // Another key -> Refuse
        let other_keypair = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
        let other_pub = other_keypair.pk.to_box().unwrap().to_string();
        let other_verifier = KeyedTestReleaseVerifier(&other_pub);
        let wrong_key = observer_update::admission::admit_package_reader(
            &mut Cursor::new(&nupkg_bytes),
            Some(&sig_text),
            "2.0.34",
            &other_verifier,
        );
        assert_eq!(wrong_key, observer_update::admission::Admission::Refuse);

        // One flipped package byte -> Refuse
        let mut tampered_bytes = nupkg_bytes.clone();
        tampered_bytes[20] ^= 0xff;
        let tampered = observer_update::admission::admit_package_reader(
            &mut Cursor::new(&tampered_bytes),
            Some(&sig_text),
            "2.0.34",
            &verifier,
        );
        assert_eq!(tampered, observer_update::admission::Admission::Refuse);

        // Signed but wrong id -> Refuse
        let wrong_id_bytes = make_test_nupkg("DifferentApp", "2.0.34");
        let wrong_id_sig = minisign::sign(
            Some(&keypair.pk),
            &keypair.sk,
            Cursor::new(&wrong_id_bytes),
            Some("trusted"),
            None,
        )
        .unwrap()
        .to_string();
        let wrong_id_admission = observer_update::admission::admit_package_reader(
            &mut Cursor::new(&wrong_id_bytes),
            Some(&wrong_id_sig),
            "2.0.34",
            &verifier,
        );
        assert_eq!(
            wrong_id_admission,
            observer_update::admission::Admission::Refuse
        );

        // Signed but wrong version -> Refuse
        let wrong_ver_bytes = make_test_nupkg("Solstone", "2.0.35");
        let wrong_ver_sig = minisign::sign(
            Some(&keypair.pk),
            &keypair.sk,
            Cursor::new(&wrong_ver_bytes),
            Some("trusted"),
            None,
        )
        .unwrap()
        .to_string();
        let wrong_ver_admission = observer_update::admission::admit_package_reader(
            &mut Cursor::new(&wrong_ver_bytes),
            Some(&wrong_ver_sig),
            "2.0.34", // Expecting 2.0.34
            &verifier,
        );
        assert_eq!(
            wrong_ver_admission,
            observer_update::admission::Admission::Refuse
        );
    }

    struct CountingReader<R> {
        inner: R,
        read_bytes: AtomicUsize,
    }

    impl<R: Read> Read for CountingReader<R> {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let n = self.inner.read(buf)?;
            self.read_bytes.fetch_add(n, Ordering::SeqCst);
            Ok(n)
        }
    }

    impl<R: Seek> Seek for CountingReader<R> {
        fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
            self.inner.seek(pos)
        }
    }

    #[test]
    fn test_committed_stock_minisign_fixture_and_legacy_ed() {
        let mut reader = Cursor::new(FIXTURE_NUPKG);
        assert!(verify_release_signature_with_key(FIXTURE_PUB, FIXTURE_SIG, &mut reader).is_ok());

        let verifier = KeyedTestReleaseVerifier(FIXTURE_PUB);
        let admission = observer_update::admission::admit_package_reader(
            &mut Cursor::new(FIXTURE_NUPKG),
            Some(FIXTURE_SIG),
            "2.0.34",
            &verifier,
        );
        assert_eq!(admission, observer_update::admission::Admission::Ready);

        // Structurally valid legacy Ed box (sig_alg starts with Ed)
        // In base64, Ed begins with 'R' 'W' or similar, whereas ED begins with 'R' 'U'
        // Construct a signature line whose first decoded bytes are "Ed"
        let mut ed_sig_bytes = Vec::new();
        ed_sig_bytes.extend_from_slice(b"Ed");
        ed_sig_bytes.extend_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]); // keynum
        ed_sig_bytes.extend_from_slice(&[0u8; 64]); // signature

        use base64::prelude::*;
        let ed_b64 = BASE64_STANDARD.encode(&ed_sig_bytes);
        let dummy_global = BASE64_STANDARD.encode([0u8; 64]);
        let legacy_ed_sig = format!(
            "untrusted comment: legacy sig\n{ed_b64}\ntrusted comment: test\n{dummy_global}\n"
        );

        let mut counting_reader = CountingReader {
            inner: Cursor::new(FIXTURE_NUPKG),
            read_bytes: AtomicUsize::new(0),
        };

        let res =
            verify_release_signature_with_key(FIXTURE_PUB, &legacy_ed_sig, &mut counting_reader);
        assert!(res.is_err());
        assert!(res.unwrap_err().contains("legacy Ed signature rejected"));
        // Assert package reader was never read
        assert_eq!(counting_reader.read_bytes.load(Ordering::SeqCst), 0);
    }

    // Simple scripted single-connection HTTP server for 127.0.0.1 tests
    #[cfg(feature = "transport-tests")]
    fn run_single_test_server<F>(handler: F) -> (String, std::thread::JoinHandle<()>)
    where
        F: Fn(&str, &str) -> (u16, Vec<(&'static str, String)>, Vec<u8>) + Send + 'static,
    {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut req_buf = [0u8; 4096];
            let n = stream.read(&mut req_buf).unwrap();
            let req_str = String::from_utf8_lossy(&req_buf[..n]);
            let first_line = req_str.lines().next().unwrap_or("");
            let parts: Vec<&str> = first_line.split_whitespace().collect();
            if parts.len() >= 2 {
                let (status, headers, body) = handler(parts[0], parts[1]);
                let status_text = match status {
                    200 => "OK",
                    302 => "Found",
                    404 => "Not Found",
                    _ => "Response",
                };
                let mut resp = format!(
                    "HTTP/1.1 {status} {status_text}\r\nContent-Length: {}\r\n",
                    body.len()
                );
                for (h, v) in headers {
                    resp.push_str(&format!("{h}: {v}\r\n"));
                }
                resp.push_str("\r\n");
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.write_all(&body);
            }
        });
        (format!("http://127.0.0.1:{port}"), handle)
    }

    #[cfg(feature = "transport-tests")]
    fn run_multi_test_server<F>(count: usize, handler: F) -> (String, std::thread::JoinHandle<()>)
    where
        F: Fn(&str, &str) -> (u16, Vec<(&'static str, String)>, Vec<u8>) + Send + Sync + 'static,
    {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handler = std::sync::Arc::new(handler);
        let handle = std::thread::spawn(move || {
            for _ in 0..count {
                let Ok((mut stream, _)) = listener.accept() else {
                    break;
                };
                let mut req_buf = [0u8; 4096];
                let Ok(n) = stream.read(&mut req_buf) else {
                    break;
                };
                if n == 0 {
                    continue;
                }
                let req_str = String::from_utf8_lossy(&req_buf[..n]);
                let first_line = req_str.lines().next().unwrap_or("");
                let parts: Vec<&str> = first_line.split_whitespace().collect();
                if parts.len() >= 2 {
                    let (status, headers, body) = handler(parts[0], parts[1]);
                    let status_text = match status {
                        200 => "OK",
                        302 => "Found",
                        404 => "Not Found",
                        _ => "Response",
                    };
                    let mut resp = format!("HTTP/1.1 {status} {status_text}\r\nConnection: close\r\nContent-Length: {}\r\n", body.len());
                    for (h, v) in headers {
                        resp.push_str(&format!("{h}: {v}\r\n"));
                    }
                    resp.push_str("\r\n");
                    let _ = stream.write_all(resp.as_bytes());
                    let _ = stream.write_all(&body);
                }
            }
        });
        (format!("http://127.0.0.1:{port}"), handle)
    }

    #[cfg(feature = "transport-tests")]
    fn signed_canonical_fixture() -> (String, Vec<u8>, String) {
        let key = TestMinisignKey::generate();
        let pkg = FIXTURE_NUPKG.to_vec();
        let sig = key.sign_package("Solstone-2.0.34-full.nupkg", &pkg);
        (key.public_key_text, pkg, sig)
    }

    #[cfg(feature = "transport-tests")]
    #[test]
    fn existing_partial_links_never_truncate_their_targets() {
        let (pub_key, pkg, sig) = signed_canonical_fixture();
        for sidecar in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let victim = dir.path().join("Update.exe");
            std::fs::write(&victim, b"incumbent helper").unwrap();
            let partial = dir.path().join("package.partial");
            let target = if sidecar {
                dir.path()
                    .join("Solstone-2.0.34-full.nupkg.minisig.partial")
            } else {
                partial.clone()
            };
            std::fs::hard_link(&victim, &target).unwrap();
            let sig_bytes = sig.as_bytes().to_vec();
            let pkg_bytes = pkg.clone();
            let (base, worker) = run_multi_test_server(2, move |_, path| {
                (
                    200,
                    vec![],
                    if path.ends_with(".minisig") {
                        sig_bytes.clone()
                    } else {
                        pkg_bytes.clone()
                    },
                )
            });
            assert!(download_and_verify_release_entry_with_key(
                &pub_key,
                &base,
                "Full",
                "Solstone-2.0.34-full.nupkg",
                "2.0.34",
                &partial,
                None,
                None,
            )
            .is_err());
            worker.join().unwrap();
            assert_eq!(std::fs::read(&victim).unwrap(), b"incumbent helper");
            assert!(!target.exists());
        }
    }

    #[cfg(all(unix, feature = "transport-tests"))]
    #[test]
    fn existing_partial_symlink_never_truncates_its_target() {
        let (pub_key, pkg, sig) = signed_canonical_fixture();
        let dir = tempfile::tempdir().unwrap();
        let victim = dir.path().join("Update.exe");
        std::fs::write(&victim, b"incumbent helper").unwrap();
        let partial = dir.path().join("package.partial");
        std::os::unix::fs::symlink(&victim, &partial).unwrap();
        let sig_bytes = sig.into_bytes();
        let (base, worker) = run_multi_test_server(2, move |_, path| {
            (
                200,
                vec![],
                if path.ends_with(".minisig") {
                    sig_bytes.clone()
                } else {
                    pkg.clone()
                },
            )
        });
        assert!(download_and_verify_release_entry_with_key(
            &pub_key,
            &base,
            "Full",
            "Solstone-2.0.34-full.nupkg",
            "2.0.34",
            &partial,
            None,
            None,
        )
        .is_err());
        worker.join().unwrap();
        assert_eq!(std::fs::read(victim).unwrap(), b"incumbent helper");
    }

    #[cfg(feature = "transport-tests")]
    #[test]
    fn test_production_download_delta_type_refuses_before_socket() {
        let temp_dir = tempfile::tempdir().unwrap();
        let partial = temp_dir.path().join("test.partial");

        // Delta type rejected before network
        let res = download_and_verify_release_entry_with_key(
            FIXTURE_PUB,
            "http://127.0.0.1:9999",
            "Delta",
            "Solstone-2.0.34-1.2.2-delta.nupkg",
            "2.0.34",
            &partial,
            None,
            None,
        );
        assert!(res.is_err());
        assert!(res.unwrap_err().contains("not a Full release package"));
    }

    #[cfg(feature = "transport-tests")]
    #[test]
    fn test_redirect_refusal_on_localhost() {
        let temp_dir = tempfile::tempdir().unwrap();
        let partial = temp_dir.path().join("test.partial");

        let (base_url, server) = run_single_test_server(|_method, _path| {
            (
                302,
                vec![("Location", "http://127.0.0.1/redirected".to_string())],
                b"".to_vec(),
            )
        });

        let res = download_and_verify_release_entry_with_key(
            FIXTURE_PUB,
            &base_url,
            "Full",
            "Solstone-2.0.34-full.nupkg",
            "2.0.34",
            &partial,
            None,
            None,
        );
        assert!(res.is_err());
        server.join().unwrap();
    }

    #[cfg(feature = "transport-tests")]
    #[test]
    fn test_oversize_sidecar_refused_before_package_get() {
        let temp_dir = tempfile::tempdir().unwrap();
        let partial = temp_dir.path().join("test.partial");

        let oversize_bytes = vec![b'x'; 4097];
        let (base_url, server) = run_single_test_server(move |_method, path| {
            if path.ends_with(".minisig") {
                (200, vec![], oversize_bytes.clone())
            } else {
                panic!("package route should not be requested when sidecar is oversize");
            }
        });

        let res = download_and_verify_release_entry_with_key(
            FIXTURE_PUB,
            &base_url,
            "Full",
            "Solstone-2.0.34-full.nupkg",
            "2.0.34",
            &partial,
            None,
            None,
        );
        assert!(res.is_err());
        server.join().unwrap();
    }

    #[test]
    fn test_existing_final_file_admission() {
        let temp_dir = tempfile::tempdir().unwrap();
        let final_file = temp_dir.path().join("Solstone-2.0.34-full.nupkg");
        let sig_file = temp_dir.path().join("Solstone-2.0.34-full.nupkg.minisig");

        // Unsigned cache -> NotReady (no sig file)
        std::fs::write(&final_file, FIXTURE_NUPKG).unwrap();
        let verifier = KeyedTestReleaseVerifier(FIXTURE_PUB);

        let mut f = File::open(&final_file).unwrap();
        let admission =
            observer_update::admission::admit_package_reader(&mut f, None, "2.0.34", &verifier);
        assert_eq!(admission, observer_update::admission::Admission::NotReady);

        // Valid pair is Ready
        std::fs::write(&sig_file, FIXTURE_SIG).unwrap();
        let mut f2 = File::open(&final_file).unwrap();
        let admission2 = observer_update::admission::admit_package_reader(
            &mut f2,
            Some(FIXTURE_SIG),
            "2.0.34",
            &verifier,
        );
        assert_eq!(admission2, observer_update::admission::Admission::Ready);
    }

    #[cfg(feature = "transport-tests")]
    #[test]
    fn test_download_unsigned_package_refuses_on_localhost() {
        let temp_dir = tempfile::tempdir().unwrap();
        let partial = temp_dir.path().join("test.partial");

        // 404 for sidecar
        let (base_url, server) = run_multi_test_server(1, |_method, path| {
            if path.ends_with(".minisig") {
                (404, vec![], b"Not found".to_vec())
            } else {
                (200, vec![], FIXTURE_NUPKG.to_vec())
            }
        });

        let res = download_and_verify_release_entry_with_key(
            FIXTURE_PUB,
            &base_url,
            "Full",
            "Solstone-2.0.34-full.nupkg",
            "2.0.34",
            &partial,
            None,
            None,
        );
        assert!(res.is_err());
        server.join().unwrap();
    }

    #[cfg(feature = "transport-tests")]
    #[test]
    fn test_download_wrong_key_package_refuses_on_localhost() {
        let temp_dir = tempfile::tempdir().unwrap();
        let partial = temp_dir.path().join("test.partial");

        // Sign fixture nupkg with a different key and canonical trusted comment
        let other_keypair = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
        let other_sig = minisign::sign(
            Some(&other_keypair.pk),
            &other_keypair.sk,
            Cursor::new(FIXTURE_NUPKG),
            Some("package Solstone-2.0.34-full.nupkg"),
            None,
        )
        .unwrap()
        .to_string();

        let other_sig_bytes = other_sig.into_bytes();
        let (base_url, server) = run_multi_test_server(2, move |_method, path| {
            if path.ends_with(".minisig") {
                (200, vec![], other_sig_bytes.clone())
            } else {
                (200, vec![], FIXTURE_NUPKG.to_vec())
            }
        });

        let res = download_and_verify_release_entry_with_key(
            FIXTURE_PUB,
            &base_url,
            "Full",
            "Solstone-2.0.34-full.nupkg",
            "2.0.34",
            &partial,
            None,
            None,
        );
        assert!(res.is_err());
        server.join().unwrap();
    }

    /// A server that keeps the signature connection alive, then drops it without
    /// a response byte when a second request arrives on it: the stale-connection
    /// race. The package GET must open its own connection.
    #[cfg(feature = "transport-tests")]
    #[test]
    fn package_get_does_not_reuse_the_signature_connection() {
        let (pub_key, pkg, sig) = signed_canonical_fixture();
        let sig_expected = sig.clone();
        let temp_dir = tempfile::tempdir().unwrap();
        let partial = temp_dir.path().join("test.partial");
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base_url = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let server = std::thread::spawn(move || {
            for _ in 0..2 {
                let (mut stream, _) = listener.accept().unwrap();
                let mut req_buf = [0u8; 4096];
                let n = stream.read(&mut req_buf).unwrap();
                let req = String::from_utf8_lossy(&req_buf[..n]);
                let path = req.split_whitespace().nth(1).unwrap_or("").to_string();
                let body = if path.ends_with(".minisig") {
                    sig.as_bytes().to_vec()
                } else {
                    pkg.clone()
                };
                let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", body.len());
                stream.write_all(head.as_bytes()).unwrap();
                stream.write_all(&body).unwrap();
                // A second request on this kept-alive socket is dropped unanswered.
                let _ = stream.read(&mut req_buf);
            }
        });

        let res = download_and_verify_release_entry_with_key(
            &pub_key,
            &base_url,
            "Full",
            "Solstone-2.0.34-full.nupkg",
            "2.0.34",
            &partial,
            None,
            None,
        );
        assert_eq!(res.unwrap(), sig_expected);
        server.join().unwrap();
    }

    #[cfg(feature = "transport-tests")]
    #[test]
    fn test_download_valid_signed_package_succeeds_on_localhost() {
        let (pub_key, pkg, sig) = signed_canonical_fixture();
        let sig_expected = sig.clone();
        let temp_dir = tempfile::tempdir().unwrap();
        let partial = temp_dir.path().join("test.partial");

        let (base_url, server) = run_multi_test_server(2, move |_method, path| {
            if path.ends_with(".minisig") {
                (200, vec![], sig.as_bytes().to_vec())
            } else {
                (200, vec![], pkg.clone())
            }
        });

        let res = download_and_verify_release_entry_with_key(
            &pub_key,
            &base_url,
            "Full",
            "Solstone-2.0.34-full.nupkg",
            "2.0.34",
            &partial,
            None,
            None,
        );
        assert!(res.is_ok());
        assert_eq!(res.unwrap(), sig_expected);
        server.join().unwrap();
    }

    #[cfg(feature = "transport-tests")]
    #[test]
    fn test_download_rejects_non_canonical_trusted_comment_before_package_get() {
        let key = TestMinisignKey::generate();
        for bad_comment in ["trusted comment", "package Solstone-2.0.99-full.nupkg"] {
            let bad_sig = key.sign_bytes(FIXTURE_NUPKG, bad_comment).into_bytes();
            let temp_dir = tempfile::tempdir().unwrap();
            let partial = temp_dir.path().join("test.partial");
            let (base_url, server) = run_single_test_server(move |_method, path| {
                assert!(
                    path.ends_with(".minisig"),
                    "package GET must not run after non-canonical trusted comment"
                );
                (200, vec![], bad_sig.clone())
            });
            let res = download_and_verify_release_entry_with_key(
                &key.public_key_text,
                &base_url,
                "Full",
                "Solstone-2.0.34-full.nupkg",
                "2.0.34",
                &partial,
                None,
                None,
            );
            assert!(res.is_err());
            server.join().unwrap();
        }
    }

    #[test]
    fn stream_loop_probe_flips_cost_after_first_bytes() {
        use observer_update::{NetworkCost, NetworkCostKind};

        let temp_dir = tempfile::tempdir().unwrap();
        let partial = temp_dir.path().join("Solstone-2.0.34-full.partial");
        let sig_name = "Solstone-2.0.34-full.nupkg.minisig";
        let sidecar_final = temp_dir.path().join(sig_name);
        let sidecar_partial = temp_dir.path().join(format!("{sig_name}.partial"));

        let pk = PublicKeyBox::from_string(FIXTURE_PUB)
            .unwrap()
            .into_public_key()
            .unwrap();
        let sig_box = parse_signature(FIXTURE_SIG).unwrap();

        // Injected reader that yields 100 bytes on first read, then the rest
        struct ChunkedReader<'a> {
            data: &'a [u8],
            offset: usize,
        }
        impl<'a> std::io::Read for ChunkedReader<'a> {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                if self.offset >= self.data.len() {
                    return Ok(0);
                }
                let chunk_size = (self.data.len() - self.offset).min(100).min(buf.len());
                buf[..chunk_size]
                    .copy_from_slice(&self.data[self.offset..self.offset + chunk_size]);
                self.offset += chunk_size;
                Ok(chunk_size)
            }
        }

        // 1. Automatic call: probe returns Unrestricted on first two checks, flips to Fixed/ineligible after write
        let mut calls = 0;
        let mut probe = || {
            calls += 1;
            if calls <= 2 {
                NetworkCost {
                    kind: NetworkCostKind::Unrestricted,
                    roaming: false,
                    background_restricted: false,
                }
            } else {
                NetworkCost {
                    kind: NetworkCostKind::Fixed,
                    roaming: false,
                    background_restricted: false,
                }
            }
        };

        let reader = ChunkedReader {
            data: FIXTURE_NUPKG,
            offset: 0,
        };
        let res = stream_verify_and_promote(
            &pk,
            &sig_box,
            FIXTURE_SIG,
            "2.0.34",
            None,
            None,
            false,
            &partial,
            sig_name,
            Some(FIXTURE_NUPKG.len() as u64),
            reader,
            None,
            Some(&mut probe),
        );
        assert_eq!(
            res.as_ref().map_err(|s| s.as_str()),
            Err("automatic download became ineligible after write"),
            "automatic stream must stop on post-write cost flip"
        );
        assert!(!partial.exists(), "partial must be removed on failure");
        assert!(
            !sidecar_partial.exists(),
            "sidecar partial must be removed on failure"
        );
        assert!(!sidecar_final.exists(), "sidecar must not be promoted");

        // create_new on that partial path succeeds
        let f = std::fs::File::create_new(&partial);
        assert!(f.is_ok(), "create_new on partial path must succeed");
        drop(f);
        let _ = std::fs::remove_file(&partial);

        // 2. Explicit call with the exact same cost flip completes
        let reader2 = ChunkedReader {
            data: FIXTURE_NUPKG,
            offset: 0,
        };
        let res_explicit = stream_verify_and_promote(
            &pk,
            &sig_box,
            FIXTURE_SIG,
            "2.0.34",
            None,
            None,
            false,
            &partial,
            sig_name,
            Some(FIXTURE_NUPKG.len() as u64),
            reader2,
            None,
            None,
        );
        assert!(
            res_explicit.is_ok(),
            "explicit call must complete without probe"
        );
        assert!(
            sidecar_final.exists(),
            "sidecar must be promoted on explicit success"
        );
        assert!(!sidecar_partial.exists());
    }

    #[cfg(feature = "transport-tests")]
    #[test]
    fn test_download_and_verify_https_hybrid_classical_and_untrusted_cert() {
        use rcgen::{
            BasicConstraints, CertificateParams, ExtendedKeyUsagePurpose, IsCa, KeyPair,
            KeyUsagePurpose, PKCS_ECDSA_P256_SHA256,
        };
        use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
        use rustls::{NamedGroup, ServerConfig, ServerConnection, StreamOwned};
        use std::io::{BufRead, BufReader, Write as _};
        use std::net::TcpListener;
        use std::sync::{Arc, Mutex};

        let (pub_key, pkg, sig) = signed_canonical_fixture();
        let sig_expected = sig.clone();

        type HttpsServerHandle = (
            String,
            Vec<u8>,
            Arc<Mutex<Vec<NamedGroup>>>,
            std::thread::JoinHandle<()>,
        );

        fn spawn_https_server(
            provider: Arc<rustls::crypto::CryptoProvider>,
            max_requests: usize,
            sig_bytes: Vec<u8>,
            pkg_bytes: Vec<u8>,
        ) -> HttpsServerHandle {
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
            let groups_clone = Arc::clone(&groups);
            let handle = std::thread::spawn(move || {
                for _ in 0..max_requests {
                    let Ok((tcp, _)) = listener.accept() else {
                        break;
                    };
                    let conn = ServerConnection::new(Arc::clone(&server_cfg)).unwrap();
                    let mut tls = StreamOwned::new(conn, tcp);
                    let mut line = String::new();
                    let mut reader = BufReader::new(&mut tls);
                    if reader.read_line(&mut line).is_err() || line.is_empty() {
                        continue;
                    }
                    let path = line.split_whitespace().nth(1).unwrap_or("/").to_string();
                    loop {
                        let mut hdr = String::new();
                        if reader.read_line(&mut hdr).is_err() || hdr.trim().is_empty() {
                            break;
                        }
                    }
                    let tls = reader.into_inner();
                    if let Some(group) = tls.conn.negotiated_key_exchange_group() {
                        groups_clone.lock().unwrap().push(group.name());
                    }
                    let body: &[u8] = if path.ends_with(".minisig") {
                        &sig_bytes
                    } else {
                        &pkg_bytes
                    };
                    let resp_head = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = tls.write_all(resp_head.as_bytes());
                    let _ = tls.write_all(body);
                    let _ = tls.flush();
                }
            });
            (format!("https://localhost:{port}"), ca_der, groups, handle)
        }

        // 1. Hybrid-capable server ordering X25519 ahead of X25519MLKEM768: both
        //    .minisig and .nupkg GETs must negotiate X25519MLKEM768.
        let mut hybrid_provider = rustls::crypto::aws_lc_rs::default_provider();
        hybrid_provider.kx_groups = vec![
            rustls::crypto::aws_lc_rs::kx_group::X25519,
            rustls::crypto::aws_lc_rs::kx_group::X25519MLKEM768,
        ];
        let (hybrid_base, hybrid_ca, hybrid_groups, hybrid_server) = spawn_https_server(
            Arc::new(hybrid_provider),
            2,
            sig.as_bytes().to_vec(),
            pkg.clone(),
        );
        let hybrid_dir = tempfile::tempdir().unwrap();
        let hybrid_partial = hybrid_dir.path().join("Solstone-2.0.34-full.partial");
        let hybrid_res = download_and_verify_entry_impl(
            &pub_key,
            &hybrid_base,
            "Full",
            "Solstone-2.0.34-full.nupkg",
            "2.0.34",
            None,
            None,
            false,
            &hybrid_partial,
            None,
            None,
            update_https_tls_config_with_roots(vec![
                ureq::tls::Certificate::from_der(&hybrid_ca).to_owned()
            ]),
        );
        hybrid_server.join().unwrap();
        assert_eq!(
            hybrid_res.expect("hybrid HTTPS download must succeed"),
            sig_expected
        );
        assert_eq!(
            *hybrid_groups.lock().unwrap(),
            vec![NamedGroup::X25519MLKEM768, NamedGroup::X25519MLKEM768]
        );
        assert!(hybrid_dir
            .path()
            .join("Solstone-2.0.34-full.nupkg.minisig")
            .exists());

        // 2. Classical-only server (X25519): both GETs fall back cleanly to X25519.
        let mut classical_provider = rustls::crypto::aws_lc_rs::default_provider();
        classical_provider.kx_groups = vec![rustls::crypto::aws_lc_rs::kx_group::X25519];
        let (classical_base, classical_ca, classical_groups, classical_server) = spawn_https_server(
            Arc::new(classical_provider),
            2,
            sig.as_bytes().to_vec(),
            pkg.clone(),
        );
        let classical_dir = tempfile::tempdir().unwrap();
        let classical_partial = classical_dir.path().join("Solstone-2.0.34-full.partial");
        let classical_res = download_and_verify_entry_impl(
            &pub_key,
            &classical_base,
            "Full",
            "Solstone-2.0.34-full.nupkg",
            "2.0.34",
            None,
            None,
            false,
            &classical_partial,
            None,
            None,
            update_https_tls_config_with_roots(vec![ureq::tls::Certificate::from_der(
                &classical_ca,
            )
            .to_owned()]),
        );
        classical_server.join().unwrap();
        assert_eq!(
            classical_res.expect("classical HTTPS download must succeed"),
            sig_expected
        );
        assert_eq!(
            *classical_groups.lock().unwrap(),
            vec![NamedGroup::X25519, NamedGroup::X25519]
        );
        assert!(classical_dir
            .path()
            .join("Solstone-2.0.34-full.nupkg.minisig")
            .exists());

        // 3. Untrusted server cert: must fail closed and leave no partial or promoted files.
        let (untrusted_base, _untrusted_ca, _groups, untrusted_server) = spawn_https_server(
            Arc::new(rustls::crypto::aws_lc_rs::default_provider()),
            1,
            sig.into_bytes(),
            pkg,
        );
        let untrusted_dir = tempfile::tempdir().unwrap();
        let untrusted_partial = untrusted_dir.path().join("Solstone-2.0.34-full.partial");
        let untrusted_res = download_and_verify_entry_impl(
            &pub_key,
            &untrusted_base,
            "Full",
            "Solstone-2.0.34-full.nupkg",
            "2.0.34",
            None,
            None,
            false,
            &untrusted_partial,
            None,
            None,
            update_https_tls_config_with_roots(vec![
                ureq::tls::Certificate::from_der(&hybrid_ca).to_owned()
            ]),
        );
        untrusted_server.join().unwrap();
        assert!(
            untrusted_res.is_err(),
            "untrusted HTTPS server cert must be rejected"
        );
        assert!(!untrusted_partial.exists());
        assert!(!untrusted_dir
            .path()
            .join("Solstone-2.0.34-full.nupkg.minisig")
            .exists());
    }

    #[test]
    fn stream_aborts_immediately_on_first_chunk_crossing_expected_len() {
        struct InfiniteChunkReader {
            reads: std::sync::Arc<AtomicUsize>,
        }
        impl Read for InfiniteChunkReader {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                self.reads.fetch_add(1, Ordering::SeqCst);
                let n = 64.min(buf.len());
                buf[..n].fill(b'A');
                Ok(n)
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let partial = dir.path().join("Solstone-2.0.34-full.partial");
        let pk = PublicKeyBox::from_string(FIXTURE_PUB)
            .unwrap()
            .into_public_key()
            .unwrap();
        let sig_box = parse_signature(FIXTURE_SIG).unwrap();
        let reads = std::sync::Arc::new(AtomicUsize::new(0));
        let err = stream_verify_and_promote(
            &pk,
            &sig_box,
            FIXTURE_SIG,
            "2.0.34",
            Some(100),
            Some([0u8; 32]),
            false,
            &partial,
            "Solstone-2.0.34-full.nupkg.minisig",
            None,
            InfiniteChunkReader {
                reads: reads.clone(),
            },
            None,
            None,
        )
        .unwrap_err();
        assert!(err.contains("exceeded authorized length"), "got {err}");
        // Read #1 yields 64 bytes (<= 100), read #2 yields 64 bytes (128 > 100 -> immediate abort).
        assert_eq!(reads.load(Ordering::SeqCst), 2);
        assert!(!partial.exists());
    }

    #[test]
    fn verify_package_signature_enforces_exact_trusted_comment() {
        let key = TestMinisignKey::generate();
        let name = "Solstone-2.0.34-full.nupkg";
        let good = key.sign_package(name, FIXTURE_NUPKG);
        assert!(verify_package_signature_with_key(
            &key.public_key_text,
            name,
            &good,
            Cursor::new(FIXTURE_NUPKG)
        )
        .is_ok());
        for bad_comment in ["trusted comment", "package Solstone-2.0.35-full.nupkg", ""] {
            let bad = key.sign_bytes(FIXTURE_NUPKG, bad_comment);
            assert!(verify_package_signature_with_key(
                &key.public_key_text,
                name,
                &bad,
                Cursor::new(FIXTURE_NUPKG)
            )
            .is_err());
        }
    }

    #[test]
    fn hash_single_squirrel_exe_and_verify_extracted_helper() {
        let dir = tempfile::tempdir().unwrap();
        let pkg_path = dir.path().join("Solstone-2.0.34-full.nupkg");
        let helper_bytes = b"squirrel-helper-binary-v1";
        {
            let mut buf = Cursor::new(Vec::new());
            let mut zw = zip::ZipWriter::new(&mut buf);
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("tools/Squirrel.exe", opts).unwrap();
            zw.write_all(helper_bytes).unwrap();
            zw.finish().unwrap();
            std::fs::write(&pkg_path, buf.into_inner()).unwrap();
        }
        let mut pkg_file = File::open(&pkg_path).unwrap();
        let expected_sha = hash_single_squirrel_exe(&mut pkg_file).unwrap();
        assert_eq!(expected_sha, crate::update_auth::sha256(helper_bytes));
        let update_exe = dir.path().join("Update.exe");
        // Missing helper refused.
        assert!(verify_extracted_helper(&update_exe, &expected_sha).is_err());

        // Matching helper accepted.
        std::fs::write(&update_exe, helper_bytes).unwrap();
        let held = verify_extracted_helper(&update_exe, &expected_sha).unwrap();
        assert!(path_matches_held(&update_exe, &held));
        drop(held);

        // 1-byte tamper refused.
        let mut bad = helper_bytes.to_vec();
        bad[0] ^= 0x01;
        std::fs::write(&update_exe, &bad).unwrap();
        assert!(verify_extracted_helper(&update_exe, &expected_sha).is_err());

        // Symlink helper refused on Unix.
        #[cfg(unix)]
        {
            let real = dir.path().join("real.exe");
            std::fs::write(&real, helper_bytes).unwrap();
            std::fs::remove_file(&update_exe).unwrap();
            std::os::unix::fs::symlink(&real, &update_exe).unwrap();
            assert!(verify_extracted_helper(&update_exe, &expected_sha).is_err());
        }
    }
}
