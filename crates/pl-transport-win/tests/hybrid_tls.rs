// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Hybrid post-quantum TLS 1.3 (`X25519MLKEM768`) + classical (`X25519`) fallback
//! verification for `pl-transport-win` pairing and operational mTLS paths.

use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use pl_transport_win::client::ObserverClient;
use pl_transport_win::credential::{Credential, EndpointAddr};
use rcgen::{
    BasicConstraints, CertificateParams, CertificateSigningRequestParams, ExtendedKeyUsagePurpose,
    IsCa, KeyPair, KeyUsagePurpose, PKCS_ECDSA_P256_SHA256,
};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName};
use rustls::server::WebPkiClientVerifier;
use rustls::{ClientConfig, NamedGroup, RootCertStore, ServerConfig};
use serde::{Deserialize, Serialize};
use spl_core::frame::{Frame, FrameDecoder, FLAG_CLOSE, FLAG_DATA, FLAG_OPEN};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;
use tokio_rustls::{TlsAcceptor, TlsConnector};

fn hybrid_server_provider() -> Arc<rustls::crypto::CryptoProvider> {
    let mut provider = rustls::crypto::aws_lc_rs::default_provider();
    // Order X25519 ahead of X25519MLKEM768 so hybrid selection proves the client's
    // own preference rather than server preference order.
    provider.kx_groups = vec![
        rustls::crypto::aws_lc_rs::kx_group::X25519,
        rustls::crypto::aws_lc_rs::kx_group::X25519MLKEM768,
    ];
    Arc::new(provider)
}

fn classical_x25519_provider() -> Arc<rustls::crypto::CryptoProvider> {
    let mut provider = rustls::crypto::aws_lc_rs::default_provider();
    provider.kx_groups = vec![rustls::crypto::aws_lc_rs::kx_group::X25519];
    Arc::new(provider)
}

struct IdentityPeer {
    credential: Credential,
    groups: Arc<Mutex<Vec<NamedGroup>>>,
    task: JoinHandle<()>,
}

impl IdentityPeer {
    async fn start(provider: Arc<rustls::crypto::CryptoProvider>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        let ca_key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
        let mut ca_params = CertificateParams::new(Vec::<String>::new()).unwrap();
        ca_params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        ca_params.key_usages = vec![
            KeyUsagePurpose::DigitalSignature,
            KeyUsagePurpose::KeyCertSign,
        ];
        let ca = ca_params.self_signed(&ca_key).unwrap();
        let ca_der = CertificateDer::from(ca.der().to_vec());

        let server_key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
        let mut server_params = CertificateParams::new(vec!["spl.local".to_string()]).unwrap();
        server_params
            .extended_key_usages
            .push(ExtendedKeyUsagePurpose::ServerAuth);
        let server = server_params.signed_by(&server_key, &ca, &ca_key).unwrap();

        let client_key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
        let mut client_params = CertificateParams::new(vec!["observer.test".to_string()]).unwrap();
        client_params
            .extended_key_usages
            .push(ExtendedKeyUsagePurpose::ClientAuth);
        let client = client_params.signed_by(&client_key, &ca, &ca_key).unwrap();

        let mut roots = RootCertStore::empty();
        roots.add(ca_der.clone()).unwrap();
        let verifier =
            WebPkiClientVerifier::builder_with_provider(Arc::new(roots), provider.clone())
                .build()
                .unwrap();
        let server_cfg = ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_client_cert_verifier(verifier)
            .with_single_cert(
                vec![CertificateDer::from(server.der().to_vec()), ca_der.clone()],
                PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(server_key.serialize_der())),
            )
            .unwrap();
        let acceptor = TlsAcceptor::from(Arc::new(server_cfg));

        let jid = spl_core::relay_window::jid_from_spki(
            &spl_core::ca::extract_spki_der(ca_der.as_ref()).unwrap(),
        )
        .unwrap();
        let credential = Credential {
            client_key_pem: client_key.serialize_pem(),
            client_cert_pem: client.pem(),
            ca_chain_pem: vec![ca.pem()],
            ca_fp_prefix: spl_core::ca::sha256(ca_der.as_ref())[..16].to_vec(),
            instance_id: jid.clone(),
            home_label: "Home".to_string(),
            endpoints: vec![EndpointAddr {
                host: "127.0.0.1".to_string(),
                port,
            }],
            relay_origin: None,
            device_token: None,
            device_token_expires_at: None,
        };

        let groups = Arc::new(Mutex::new(Vec::new()));
        let task_groups = Arc::clone(&groups);
        let response_body = format!(r#"{{"instance_id":"{jid}","mark":null,"committed":true}}"#);
        let response_bytes = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            response_body.len(),
            response_body
        )
        .into_bytes();

        let task = tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    break;
                };
                let acceptor = acceptor.clone();
                let groups = Arc::clone(&task_groups);
                let resp = response_bytes.clone();
                tokio::spawn(async move {
                    let Ok(mut tls) = acceptor.accept(stream).await else {
                        return;
                    };
                    if let Some(g) = tls.get_ref().1.negotiated_key_exchange_group() {
                        groups.lock().unwrap().push(g.name());
                    }
                    let mut decoder = FrameDecoder::new();
                    let mut buf = [0u8; 16 * 1024];
                    while let Ok(n) = tls.read(&mut buf).await {
                        if n == 0 {
                            break;
                        }
                        decoder.feed(&buf[..n]);
                        let Ok(frames) = decoder.drain() else {
                            break;
                        };
                        for frame in frames {
                            if let Some(pong) = frame.control_pong() {
                                let _ = tls.write_all(&pong.encode().unwrap()).await;
                                continue;
                            }
                            if frame.flags & FLAG_DATA != 0 {
                                let _ = tls
                                    .write_all(
                                        &Frame::window(frame.stream_id, frame.payload.len() as u32)
                                            .encode()
                                            .unwrap(),
                                    )
                                    .await;
                            }
                            if frame.flags & FLAG_CLOSE != 0 {
                                let out = Frame::new(
                                    frame.stream_id,
                                    FLAG_DATA | FLAG_CLOSE,
                                    resp.clone(),
                                );
                                let _ = tls.write_all(&out.encode().unwrap()).await;
                                let _ = tls.flush().await;
                            }
                        }
                    }
                });
            }
        });

        Self {
            credential,
            groups,
            task,
        }
    }

    fn negotiated_groups(&self) -> Vec<NamedGroup> {
        self.groups.lock().unwrap().clone()
    }

    async fn shutdown(self) {
        self.task.abort();
        let _ = self.task.await;
    }
}

#[tokio::test]
async fn observer_client_mtls_prefers_hybrid_falls_back_classical_and_rejects_bad_pin() {
    let hybrid_peer = IdentityPeer::start(hybrid_server_provider()).await;
    let cred = hybrid_peer.credential.clone();

    let gate = Arc::new(AtomicBool::new(false));
    let client = ObserverClient::new(cred.clone(), gate).unwrap();
    let identity = client
        .get_link_identity()
        .await
        .expect("hybrid operational mTLS identity fetch must succeed");
    assert_eq!(
        identity.instance_id.as_deref(),
        Some(cred.instance_id.as_str())
    );
    assert_eq!(
        hybrid_peer.negotiated_groups(),
        vec![NamedGroup::X25519MLKEM768]
    );

    // Negative twin: classical-only X25519 client against the SAME hybrid-capable server
    // must negotiate X25519, proving the server genuinely offers both groups.
    let mut roots = RootCertStore::empty();
    for ca_pem in &cred.ca_chain_pem {
        for cert in spl_transport::tls::parse_certs(ca_pem).unwrap() {
            roots.add(cert).unwrap();
        }
    }
    let client_certs = spl_transport::tls::parse_certs(&cred.client_cert_pem).unwrap();
    let client_key = PrivateKeyDer::from_pem_slice(cred.client_key_pem.as_bytes()).unwrap();
    let classical_client_cfg = ClientConfig::builder_with_provider(classical_x25519_provider())
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(roots)
        .with_client_auth_cert(client_certs, client_key)
        .unwrap();
    let tcp = TcpStream::connect(("127.0.0.1", cred.endpoints[0].port))
        .await
        .unwrap();
    let tls = TlsConnector::from(Arc::new(classical_client_cfg))
        .connect(ServerName::try_from("spl.local").unwrap(), tcp)
        .await
        .expect("classical negative-twin client must complete handshake with hybrid peer");
    assert_eq!(
        tls.get_ref()
            .1
            .negotiated_key_exchange_group()
            .map(|g| g.name()),
        Some(NamedGroup::X25519)
    );
    drop(tls);

    // Negative security: wrong CA fingerprint pin must fail closed.
    let mut bad_cred = cred.clone();
    bad_cred.ca_fp_prefix[0] ^= 0xff;
    let bad_client = ObserverClient::new(bad_cred, Arc::new(AtomicBool::new(false))).unwrap();
    assert!(
        bad_client.get_link_identity().await.is_err(),
        "wrong CA fingerprint pin must fail closed"
    );
    hybrid_peer.shutdown().await;

    // Classical-only peer: production client must fall back cleanly to X25519.
    let classical_peer = IdentityPeer::start(classical_x25519_provider()).await;
    let classical_cred = classical_peer.credential.clone();
    let classical_client =
        ObserverClient::new(classical_cred.clone(), Arc::new(AtomicBool::new(false))).unwrap();
    let classical_id = classical_client
        .get_link_identity()
        .await
        .expect("classical fallback identity fetch must succeed");
    assert_eq!(
        classical_id.instance_id.as_deref(),
        Some(classical_cred.instance_id.as_str())
    );
    assert_eq!(classical_peer.negotiated_groups(), vec![NamedGroup::X25519]);
    classical_peer.shutdown().await;
}

#[derive(Deserialize)]
struct TestPairRequest {
    csr: String,
}

#[derive(Serialize)]
struct TestPairResponse {
    client_cert: String,
    ca_chain: Vec<String>,
    instance_id: String,
    home_label: String,
    fingerprint: String,
}

struct PairingPeer {
    link: String,
    bad_pin_link: String,
    groups: Arc<Mutex<Vec<NamedGroup>>>,
    task: JoinHandle<()>,
}

impl PairingPeer {
    async fn start(provider: Arc<rustls::crypto::CryptoProvider>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        let ca_key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
        let mut ca_params = CertificateParams::new(Vec::<String>::new()).unwrap();
        ca_params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        ca_params.key_usages = vec![
            KeyUsagePurpose::DigitalSignature,
            KeyUsagePurpose::KeyCertSign,
        ];
        let ca = ca_params.self_signed(&ca_key).unwrap();
        let ca_pem = ca.pem();
        let ca_der = CertificateDer::from(ca.der().to_vec());

        let server_key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
        let mut server_params = CertificateParams::new(vec!["spl.local".to_string()]).unwrap();
        server_params
            .extended_key_usages
            .push(ExtendedKeyUsagePurpose::ServerAuth);
        let server = server_params.signed_by(&server_key, &ca, &ca_key).unwrap();

        let server_cfg = ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(
                vec![CertificateDer::from(server.der().to_vec()), ca_der.clone()],
                PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(server_key.serialize_der())),
            )
            .unwrap();
        let acceptor = TlsAcceptor::from(Arc::new(server_cfg));

        let mut blob = vec![0x04, 0x01, 127, 0, 0, 1];
        blob.extend_from_slice(&port.to_be_bytes());
        blob.extend_from_slice(&[0x33; 16]);
        let ca_fp = spl_core::ca::sha256(ca_der.as_ref());
        blob.extend_from_slice(&ca_fp[..16]);
        let link = spl_core::crockford::encode(&blob);

        let mut bad_blob = blob;
        let last = bad_blob.len() - 1;
        bad_blob[last] ^= 0xff;
        let bad_pin_link = spl_core::crockford::encode(&bad_blob);

        let jid = spl_core::relay_window::jid_from_spki(
            &spl_core::ca::extract_spki_der(ca_der.as_ref()).unwrap(),
        )
        .unwrap();
        let groups = Arc::new(Mutex::new(Vec::new()));
        let task_groups = Arc::clone(&groups);
        let ca_arc = Arc::new(ca);
        let ca_key_arc = Arc::new(ca_key);

        let task = tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    break;
                };
                let acceptor = acceptor.clone();
                let groups = Arc::clone(&task_groups);
                let ca = Arc::clone(&ca_arc);
                let ca_key = Arc::clone(&ca_key_arc);
                let ca_pem = ca_pem.clone();
                let jid = jid.clone();
                tokio::spawn(async move {
                    let Ok(mut tls) = acceptor.accept(stream).await else {
                        return;
                    };
                    if let Some(g) = tls.get_ref().1.negotiated_key_exchange_group() {
                        groups.lock().unwrap().push(g.name());
                    }
                    let mut decoder = FrameDecoder::new();
                    let mut requests: HashMap<u32, Vec<u8>> = HashMap::new();
                    let mut buf = [0u8; 16 * 1024];
                    while let Ok(n) = tls.read(&mut buf).await {
                        if n == 0 {
                            break;
                        }
                        decoder.feed(&buf[..n]);
                        let Ok(frames) = decoder.drain() else {
                            break;
                        };
                        for frame in frames {
                            if let Some(pong) = frame.control_pong() {
                                let _ = tls.write_all(&pong.encode().unwrap()).await;
                                continue;
                            }
                            if frame.flags & FLAG_OPEN != 0 {
                                requests.entry(frame.stream_id).or_default();
                            }
                            if frame.flags & FLAG_DATA != 0 {
                                requests
                                    .entry(frame.stream_id)
                                    .or_default()
                                    .extend_from_slice(&frame.payload);
                                let _ = tls
                                    .write_all(
                                        &Frame::window(frame.stream_id, frame.payload.len() as u32)
                                            .encode()
                                            .unwrap(),
                                    )
                                    .await;
                            }
                            if frame.flags & FLAG_CLOSE != 0 {
                                let raw = requests.remove(&frame.stream_id).unwrap_or_default();
                                if let Some(split) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                                    let body = &raw[split + 4..];
                                    if let Ok(req) = serde_json::from_slice::<TestPairRequest>(body)
                                    {
                                        let csr =
                                            CertificateSigningRequestParams::from_pem(&req.csr)
                                                .unwrap();
                                        let cert = csr.signed_by(&ca, &ca_key).unwrap();
                                        let cert_der = cert.der().to_vec();
                                        let resp_body = serde_json::to_vec(&TestPairResponse {
                                            client_cert: cert.pem(),
                                            ca_chain: vec![ca_pem.clone()],
                                            instance_id: jid.clone(),
                                            home_label: "Home".to_string(),
                                            fingerprint: format!(
                                                "sha256:{}",
                                                spl_core::ca::sha256_hex(&cert_der)
                                            ),
                                        })
                                        .unwrap();
                                        let mut resp = format!(
                                            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
                                            resp_body.len()
                                        )
                                        .into_bytes();
                                        resp.extend_from_slice(&resp_body);
                                        let out = Frame::new(
                                            frame.stream_id,
                                            FLAG_DATA | FLAG_CLOSE,
                                            resp,
                                        );
                                        let _ = tls.write_all(&out.encode().unwrap()).await;
                                        let _ = tls.flush().await;
                                    }
                                }
                            }
                        }
                    }
                });
            }
        });

        Self {
            link,
            bad_pin_link,
            groups,
            task,
        }
    }

    fn negotiated_groups(&self) -> Vec<NamedGroup> {
        self.groups.lock().unwrap().clone()
    }

    async fn shutdown(self) {
        self.task.abort();
        let _ = self.task.await;
    }
}

#[tokio::test]
async fn direct_pairing_prefers_hybrid_falls_back_classical_and_rejects_bad_pin() {
    let hybrid_peer = PairingPeer::start(hybrid_server_provider()).await;
    let cred = pl_transport_win::pairing::pair_from_link(&hybrid_peer.link, "windows-hybrid-test")
        .await
        .expect("hybrid pairing must succeed");
    assert!(!cred.client_cert_pem.is_empty());
    assert_eq!(
        hybrid_peer.negotiated_groups(),
        vec![NamedGroup::X25519MLKEM768]
    );
    assert!(
        pl_transport_win::pairing::pair_from_link(
            &hybrid_peer.bad_pin_link,
            "windows-bad-pin-test"
        )
        .await
        .is_err(),
        "wrong CA pin during pairing must fail closed"
    );
    hybrid_peer.shutdown().await;

    let classical_peer = PairingPeer::start(classical_x25519_provider()).await;
    let classical_cred =
        pl_transport_win::pairing::pair_from_link(&classical_peer.link, "windows-classical-test")
            .await
            .expect("classical fallback pairing must succeed");
    assert!(!classical_cred.client_cert_pem.is_empty());
    assert_eq!(classical_peer.negotiated_groups(), vec![NamedGroup::X25519]);
    classical_peer.shutdown().await;
}
