// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Package signature verification, production download, and sidecar validation.

use base64::Engine as _;
#[cfg(test)]
use std::fs::File;
use std::io::{Read, Seek, Write};
use std::path::Path;
use std::sync::mpsc::Sender;

use minisign::{PublicKey, PublicKeyBox, SignatureBox};

const PRODUCTION_PUBLIC_KEY: &str = include_str!("../../../packaging/keys/solstone-release.pub");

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

/// Verifies a package signature using the embedded production release public key.
pub fn verify_release_signature<R: Read + Seek>(
    signature_text: &str,
    package: R,
) -> Result<(), String> {
    verify_signature_with_key(PRODUCTION_PUBLIC_KEY, signature_text, package)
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

    // 4. Reject non-ED algorithm before package GET
    let pk = PublicKeyBox::from_string(key_text)
        .map_err(|e| format!("invalid public key box: {e}"))?
        .into_public_key()
        .map_err(|e| format!("invalid public key: {e}"))?;

    let sig_box = parse_signature(&sidecar_text)?;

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

    if let Some(parent) = partial_file.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let reader = pkg_body.into_reader();
    stream_verify_and_promote(
        &pk,
        &sig_box,
        &sidecar_text,
        expected_version,
        partial_file,
        &sig_name,
        total_size,
        reader,
        progress_sender,
        automatic_cost,
    )?;

    // 8. Return sidecar text on success
    Ok(sidecar_text)
}

/// Body read, streaming signature verification, Nuspec check, and atomic promotion.
#[allow(clippy::too_many_arguments)]
fn stream_verify_and_promote(
    pk: &PublicKey,
    sig_box: &SignatureBox,
    sidecar_text: &str,
    expected_version: &str,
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
            file.write_all(&buffer[..size])
                .map_err(|e| format!("package write failed: {e}"))?;
            downloaded += size as u64;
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
        file.sync_all()
            .map_err(|e| format!("package sync failed: {e}"))?;
        drop(file);

        if let Some(ref mut probe) = automatic_cost {
            if !observer_update::automatic_download_eligible(true, probe()) {
                return Err("automatic download became ineligible before verification".to_string());
            }
        }

        let mut package = observer_update::admission::open_regular_package(partial_file)?;
        minisign::verify(pk, sig_box, &mut package.file, true, false, false)
            .map_err(|e| format!("package signature verification failed: {e}"))?;
        observer_update::admission::verify_nuspec(&mut package.file, expected_version)?;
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

/// Production package download entry point used by R2FeedSource.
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
    download_and_verify_entry_impl(
        PRODUCTION_PUBLIC_KEY,
        feed_base,
        asset_type,
        file_name,
        expected_version,
        partial_file,
        progress_sender,
        automatic_cost,
        update_https_tls_config(),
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
        partial_file,
        progress_sender,
        automatic_cost,
        update_https_tls_config(),
    )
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

/// Checks that a path exists as a regular file and has the identical volume serial number
/// and 64-bit file index as the held open file descriptor.
#[cfg(windows)]
pub fn windows_path_matches_held(path: &std::path::Path, held: &std::fs::File) -> bool {
    let Ok(sym_meta) = std::fs::symlink_metadata(path) else {
        return false;
    };
    if !sym_meta.file_type().is_file() {
        return false;
    }
    let Ok(fresh_file) = std::fs::File::open(path) else {
        return false;
    };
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
    #[test]
    fn existing_partial_links_never_truncate_their_targets() {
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
            let (base, worker) = run_multi_test_server(2, |_, path| {
                (
                    200,
                    vec![],
                    if path.ends_with(".minisig") {
                        FIXTURE_SIG.as_bytes().to_vec()
                    } else {
                        FIXTURE_NUPKG.to_vec()
                    },
                )
            });
            assert!(download_and_verify_release_entry_with_key(
                FIXTURE_PUB,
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
        let dir = tempfile::tempdir().unwrap();
        let victim = dir.path().join("Update.exe");
        std::fs::write(&victim, b"incumbent helper").unwrap();
        let partial = dir.path().join("package.partial");
        std::os::unix::fs::symlink(&victim, &partial).unwrap();
        let (base, worker) = run_multi_test_server(2, |_, path| {
            (
                200,
                vec![],
                if path.ends_with(".minisig") {
                    FIXTURE_SIG.as_bytes().to_vec()
                } else {
                    FIXTURE_NUPKG.to_vec()
                },
            )
        });
        assert!(download_and_verify_release_entry_with_key(
            FIXTURE_PUB,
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

        // Sign fixture nupkg with a different key
        let other_keypair = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
        let other_sig = minisign::sign(
            Some(&other_keypair.pk),
            &other_keypair.sk,
            Cursor::new(FIXTURE_NUPKG),
            Some("trusted"),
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
                    FIXTURE_SIG.as_bytes().to_vec()
                } else {
                    FIXTURE_NUPKG.to_vec()
                };
                let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", body.len());
                stream.write_all(head.as_bytes()).unwrap();
                stream.write_all(&body).unwrap();
                // A second request on this kept-alive socket is dropped unanswered.
                let _ = stream.read(&mut req_buf);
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
        assert_eq!(res.unwrap(), FIXTURE_SIG);
        server.join().unwrap();
    }

    #[cfg(feature = "transport-tests")]
    #[test]
    fn test_download_valid_signed_package_succeeds_on_localhost() {
        let temp_dir = tempfile::tempdir().unwrap();
        let partial = temp_dir.path().join("test.partial");

        let (base_url, server) = run_multi_test_server(2, |_method, path| {
            if path.ends_with(".minisig") {
                (200, vec![], FIXTURE_SIG.as_bytes().to_vec())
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
        assert!(res.is_ok());
        assert_eq!(res.unwrap(), FIXTURE_SIG);
        server.join().unwrap();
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

        fn spawn_https_server(
            provider: Arc<rustls::crypto::CryptoProvider>,
            max_requests: usize,
        ) -> (
            String,
            Vec<u8>,
            Arc<Mutex<Vec<NamedGroup>>>,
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
                        FIXTURE_SIG.as_bytes()
                    } else {
                        FIXTURE_NUPKG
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
        let (hybrid_base, hybrid_ca, hybrid_groups, hybrid_server) =
            spawn_https_server(Arc::new(hybrid_provider), 2);
        let hybrid_dir = tempfile::tempdir().unwrap();
        let hybrid_partial = hybrid_dir.path().join("Solstone-2.0.34-full.partial");
        let hybrid_res = download_and_verify_entry_impl(
            FIXTURE_PUB,
            &hybrid_base,
            "Full",
            "Solstone-2.0.34-full.nupkg",
            "2.0.34",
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
            FIXTURE_SIG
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
        let (classical_base, classical_ca, classical_groups, classical_server) =
            spawn_https_server(Arc::new(classical_provider), 2);
        let classical_dir = tempfile::tempdir().unwrap();
        let classical_partial = classical_dir.path().join("Solstone-2.0.34-full.partial");
        let classical_res = download_and_verify_entry_impl(
            FIXTURE_PUB,
            &classical_base,
            "Full",
            "Solstone-2.0.34-full.nupkg",
            "2.0.34",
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
            FIXTURE_SIG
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
        let (untrusted_base, _untrusted_ca, _groups, untrusted_server) =
            spawn_https_server(Arc::new(rustls::crypto::aws_lc_rs::default_provider()), 1);
        let untrusted_dir = tempfile::tempdir().unwrap();
        let untrusted_partial = untrusted_dir.path().join("Solstone-2.0.34-full.partial");
        let untrusted_res = download_and_verify_entry_impl(
            FIXTURE_PUB,
            &untrusted_base,
            "Full",
            "Solstone-2.0.34-full.nupkg",
            "2.0.34",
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
}
