// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use std::path::Path;
use std::sync::mpsc::Sender;

use velopack::bundle::Manifest;
use velopack::sources::UpdateSource;
use velopack::{Error, VelopackAsset, VelopackAssetFeed};

/// A custom Velopack update source for the static R2 feed. Unlike Velopack's
/// `HttpSource`, the manifest GET carries NO query string — no app version, no app
/// id, no staging id (Article 8). Only full packages are admitted. The source
/// verifies and persists their signatures before Velopack can extract a helper
/// or retire a previously staged package. Feed and asset GETs refuse redirects.
#[derive(Clone)]
pub struct R2FeedSource {
    base: String,
    #[cfg(test)]
    test_key: Option<&'static str>,
    #[cfg(test)]
    test_tls_config: Option<ureq::tls::TlsConfig>,
}

impl R2FeedSource {
    pub fn new(base: impl Into<String>) -> Self {
        Self {
            base: base.into(),
            #[cfg(test)]
            test_key: None,
            #[cfg(test)]
            test_tls_config: None,
        }
    }
    #[cfg(test)]
    pub(crate) fn fixture(base: String, key: &'static str) -> Self {
        Self {
            base,
            test_key: Some(key),
            test_tls_config: None,
        }
    }
    #[cfg(test)]
    pub(crate) fn with_test_tls_config(mut self, tls_config: ureq::tls::TlsConfig) -> Self {
        self.test_tls_config = Some(tls_config);
        self
    }
}

fn manifest_url(base: &str, channel: &str) -> String {
    format!("{}/releases.{}.json", base.trim_end_matches('/'), channel)
}

fn parse_feed(json: &str) -> Result<VelopackAssetFeed, Error> {
    serde_json::from_str(json).map_err(Error::from)
}

#[cfg(test)]
fn resolve_asset_url(base: &str, file_name: &str) -> Result<String, Error> {
    observer_update::admission::check_plain_filename(file_name)
        .map_err(|e| Error::Other(e.to_string()))?;
    observer_update::admission::sibling_url(base, file_name).map_err(Error::Other)
}

impl UpdateSource for R2FeedSource {
    fn open_admitted_release_entry(
        &self,
        asset: &VelopackAsset,
        local_file: &Path,
    ) -> Result<Option<std::fs::File>, Error> {
        use observer_update::admission::{admit_cached_package, PackageVerifier};
        use pl_transport_win::release_signature::ProductionReleaseVerifier;
        fn admit(
            asset: &VelopackAsset,
            path: &Path,
            verifier: &impl PackageVerifier,
        ) -> Result<Option<std::fs::File>, Error> {
            let package = admit_cached_package(path, verifier)
                .map_err(|_| Error::Other("final package authentication failed".into()))?;
            if !asset.Type.eq_ignore_ascii_case("Full")
                || package.identity.version.to_string() != asset.Version
                || package.held.file.metadata()?.len() != asset.Size
            {
                return Err(Error::Other("final package identity mismatch".into()));
            }
            Ok(Some(package.held.file))
        }
        #[cfg(test)]
        if let Some(key) = self.test_key {
            return admit(
                asset,
                local_file,
                &pl_transport_win::release_signature::KeyedTestReleaseVerifier(key),
            );
        }
        admit(asset, local_file, &ProductionReleaseVerifier)
    }

    fn get_release_feed(
        &self,
        channel: &str,
        _app: &Manifest,
        _staged_user_id: &str,
    ) -> Result<VelopackAssetFeed, Error> {
        let url = manifest_url(&self.base, channel);
        #[cfg(test)]
        let tls_config = self
            .test_tls_config
            .clone()
            .unwrap_or_else(pl_transport_win::release_signature::update_https_tls_config);
        #[cfg(not(test))]
        let tls_config = pl_transport_win::release_signature::update_https_tls_config();
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .max_redirects(0)
            .tls_config(tls_config)
            .build()
            .into();
        let response = agent
            .get(&url)
            .call()
            .map_err(|e| Error::Other(e.to_string()))?;
        if !response.status().is_success() {
            return Err(Error::Other(format!(
                "feed GET returned HTTP status {}",
                response.status()
            )));
        }
        let json = response
            .into_body()
            .read_to_string()
            .map_err(|e| Error::Other(e.to_string()))?;
        parse_feed(&json)
    }

    fn download_release_entry(
        &self,
        asset: &VelopackAsset,
        local_file: &Path,
        progress_sender: Option<Sender<i16>>,
    ) -> Result<(), Error> {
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
        if let Some(key) = self.test_key {
            return pl_transport_win::release_signature::download_and_verify_release_entry_with_key(
                key,
                &self.base,
                &asset.Type,
                &asset.FileName,
                &asset.Version,
                local_file,
                progress_sender,
                automatic_cost,
            )
            .map(|_| ())
            .map_err(Error::Other);
        }
        pl_transport_win::release_signature::download_and_verify_release_entry(
            &self.base,
            &asset.Type,
            &asset.FileName,
            &asset.Version,
            local_file,
            progress_sender,
            automatic_cost,
        )
        .map_err(Error::Other)?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use url::Url;

    use super::*;

    const BASE: &str = "https://updates.solstone.app/solstone-windows";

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

        const FEED_JSON: &str = r#"{"Assets":[{"Version":"2.0.99","Type":"Full","FileName":"Solstone-2.0.99-full.nupkg"}]}"#;

        fn spawn_feed_https(
            provider: Arc<rustls::crypto::CryptoProvider>,
            status_line: &'static str,
            extra_header: &'static str,
            body: &'static str,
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
                if let Ok((tcp, _)) = listener.accept() {
                    let conn = ServerConnection::new(Arc::clone(&server_cfg)).unwrap();
                    let mut tls = StreamOwned::new(conn, tcp);
                    let mut line = String::new();
                    let mut reader = BufReader::new(&mut tls);
                    if reader.read_line(&mut line).is_ok() && !line.is_empty() {
                        if let Some(p) = line.split_whitespace().nth(1) {
                            paths_c.lock().unwrap().push(p.to_string());
                        }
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
                        let resp = format!(
                            "HTTP/1.1 {status_line}\r\n{extra_header}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                            body.len()
                        );
                        let _ = tls.write_all(resp.as_bytes());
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

        // 1. Hybrid-capable server (X25519 ordered before X25519MLKEM768)
        let mut hybrid_provider = rustls::crypto::aws_lc_rs::default_provider();
        hybrid_provider.kx_groups = vec![
            rustls::crypto::aws_lc_rs::kx_group::X25519,
            rustls::crypto::aws_lc_rs::kx_group::X25519MLKEM768,
        ];
        let (base, ca, groups, paths, server) =
            spawn_feed_https(Arc::new(hybrid_provider), "200 OK", "", FEED_JSON);
        let source = R2FeedSource::new(base).with_test_tls_config(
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
        assert_eq!(*groups.lock().unwrap(), vec![NamedGroup::X25519MLKEM768]);
        assert_eq!(
            *paths.lock().unwrap(),
            vec!["/solstone-windows/releases.win.json".to_string()]
        );

        // 2. Classical-only server (X25519)
        let mut classical_provider = rustls::crypto::aws_lc_rs::default_provider();
        classical_provider.kx_groups = vec![rustls::crypto::aws_lc_rs::kx_group::X25519];
        let (base, ca, groups, _paths, server) =
            spawn_feed_https(Arc::new(classical_provider), "200 OK", "", FEED_JSON);
        let source = R2FeedSource::new(base).with_test_tls_config(
            pl_transport_win::release_signature::update_https_tls_config_with_roots(vec![
                ureq::tls::Certificate::from_der(&ca).to_owned(),
            ]),
        );
        let feed = source
            .get_release_feed("win", &app, "ignored-user-id")
            .expect("classical HTTPS feed fetch must succeed");
        server.join().unwrap();
        assert_eq!(feed.Assets.len(), 1);
        assert_eq!(*groups.lock().unwrap(), vec![NamedGroup::X25519]);

        // 3. HTTPS 302 redirect must still be refused
        let (base, ca, _groups, _paths, server) = spawn_feed_https(
            Arc::new(rustls::crypto::aws_lc_rs::default_provider()),
            "302 Found",
            "Location: https://evil.example/releases.win.json\r\n",
            "",
        );
        let source = R2FeedSource::new(base).with_test_tls_config(
            pl_transport_win::release_signature::update_https_tls_config_with_roots(vec![
                ureq::tls::Certificate::from_der(&ca).to_owned(),
            ]),
        );
        let res = source.get_release_feed("win", &app, "ignored-user-id");
        server.join().unwrap();
        assert!(res.is_err(), "HTTPS 302 redirect must be refused");
    }
}
