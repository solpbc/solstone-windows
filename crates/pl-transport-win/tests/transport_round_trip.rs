// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! End-to-end transport round-trip against a real in-process rustls peer.
//!
//! Stands up a tokio-rustls TLS server presenting a self-signed cert, then dials
//! it with the low-level carrier fixture path: real TCP, real TLS 1.3 handshake,
//! real CA-fingerprint pinning + leaf-signature verification, real spl framing,
//! real HTTP-over-PL. Nothing is mocked — only the journal application logic is
//! replaced by a fixed echo. Production ordinary-helper authority is covered in
//! `ordinary_request_authority.rs`; this file retains carrier fixtures for the
//! bridge and protocol seams.

mod support;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use observer_model::{LocalOffset, LocalOffsetError, LocalZone, SyncSnapshot};
use observer_pl::ingest::{FilePart, IngestStatus};
use observer_pl::PROTOCOL_VERSION_HEADER;
use pl_transport_win::client::ObserverClient;
use pl_transport_win::credential::{
    pairing_generation, CasKey, Credential, EndpointAddr, PairedState,
};
use pl_transport_win::service::{self, SyncConfig};
use pl_transport_win::{journal_bridge, CredentialAccess, TransportError};
use rcgen::{
    BasicConstraints, CertificateParams, CertificateSigningRequestParams, IsCa, KeyPair,
    KeyUsagePurpose, PKCS_ECDSA_P256_SHA256,
};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::ServerConfig;
use spl_core::frame::{
    Frame, FrameDecoder, FLAG_CLOSE, FLAG_DATA, FLAG_RESET, FLAG_WINDOW, RESET_CANCEL,
};
use spl_core::mux::INITIAL_WINDOW;
use spl_transport::connection::request_once;
use spl_transport::tls::pairing_config;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;
use tokio_rustls::TlsAcceptor;

use support::observer_contract::{
    fixture as authority_fixture, v3_read_capture_matches, v3_upload_capture_matches,
    vector as authority_vector,
};

fn self_signed() -> (CertificateDer<'static>, PrivateKeyDer<'static>) {
    let key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
    let params = CertificateParams::new(vec!["spl.local".to_string()]).unwrap();
    let cert = params.self_signed(&key).unwrap();
    let cert_der = CertificateDer::from(cert.der().to_vec());
    let key_der = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der()));
    (cert_der, key_der)
}

fn server_config(cert: CertificateDer<'static>, key: PrivateKeyDer<'static>) -> ServerConfig {
    ServerConfig::builder_with_provider(Arc::new({
        #[allow(deprecated)]
        {
            rustls::crypto::ring::default_provider()
        }
    }))
    .with_safe_default_protocol_versions()
    .unwrap()
    .with_no_client_auth()
    .with_single_cert(vec![cert], key)
    .unwrap()
}

fn observer_credential(pin: Vec<u8>, port: u16) -> Credential {
    let key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
    let params = CertificateParams::new(vec!["observer.test".to_string()]).unwrap();
    let cert = params.self_signed(&key).unwrap();
    Credential {
        client_key_pem: key.serialize_pem(),
        client_cert_pem: cert.pem(),
        ca_chain_pem: vec![cert.pem()],
        ca_fp_prefix: pin,
        instance_id: "test-instance".into(),
        home_label: "Home".into(),
        endpoints: vec![EndpointAddr {
            host: "127.0.0.1".into(),
            port,
        }],
        relay_origin: None,
        device_token: None,
        device_token_expires_at: None,
    }
}

fn observer_relay_credential(
    pin: Vec<u8>,
    port: u16,
    relay_origin: String,
    token: &str,
) -> Credential {
    let mut credential = observer_credential(pin, port);
    credential.relay_origin = Some(relay_origin);
    credential.device_token = Some(token.to_string());
    credential.device_token_expires_at = Some(200);
    credential
}

fn request_body(request: &[u8]) -> serde_json::Value {
    let request = String::from_utf8_lossy(request);
    let (_, body) = request.split_once("\r\n\r\n").unwrap();
    serde_json::from_str(body).unwrap()
}

fn pair_capture_matches(request: &[u8], nonce: &str, label: &str) -> bool {
    let text = String::from_utf8_lossy(request);
    let body = request_body(request);
    text.starts_with(&format!(
        "POST /app/network/pair?token={nonce} HTTP/1.1\r\n"
    )) && text.contains("Content-Type: application/json\r\n")
        && !text.contains("X-Solstone-Observer:")
        && !text.contains("Authorization:")
        && !text.contains("X-Solstone-Protocol-Version:")
        && body["device_label"] == label
        && body["csr"]
            .as_str()
            .is_some_and(|csr| csr.contains("BEGIN CERTIFICATE REQUEST"))
        && body.get("nonce").is_none()
        && body.get("sender_instance_id").is_none()
}

async fn read_framed_request(
    tls: &mut tokio_rustls::server::TlsStream<tokio::net::TcpStream>,
) -> (u32, Vec<u8>) {
    let mut decoder = FrameDecoder::new();
    let mut request = Vec::new();
    let mut stream_id = 1u32;
    let mut closed = false;
    let mut buf = [0u8; 4096];
    while !closed {
        let n = tls.read(&mut buf).await.unwrap();
        if n == 0 {
            break;
        }
        decoder.feed(&buf[..n]);
        for frame in decoder.drain().unwrap() {
            stream_id = frame.stream_id;
            if frame.flags & FLAG_DATA != 0 {
                request.extend_from_slice(&frame.payload);
            }
            if frame.flags & FLAG_CLOSE != 0 {
                closed = true;
            }
        }
    }
    (stream_id, request)
}

/// Accept one TLS connection, read the framed HTTP request, and frame back a
/// fixed `{"status":"ok"}` response on the same stream. Returns the request body
/// it received so the test can assert the wire bytes.
async fn serve_one_response(
    listener: TcpListener,
    acceptor: TlsAcceptor,
    status: &str,
    body: &'static [u8],
) -> Vec<u8> {
    serve_one_response_with_content_length(listener, acceptor, status, body, body.len()).await
}

async fn serve_one_response_with_content_length(
    listener: TcpListener,
    acceptor: TlsAcceptor,
    status: &str,
    body: &'static [u8],
    content_length: usize,
) -> Vec<u8> {
    serve_one_response_with_header(listener, acceptor, status, body, content_length, None).await
}

async fn serve_one_response_with_header(
    listener: TcpListener,
    acceptor: TlsAcceptor,
    status: &str,
    body: &'static [u8],
    content_length: usize,
    extra_header: Option<&str>,
) -> Vec<u8> {
    let (tcp, _) = listener.accept().await.unwrap();
    let mut tls = acceptor.accept(tcp).await.unwrap();

    let (stream_id, request) = read_framed_request(&mut tls).await;

    let extra_header = extra_header
        .map(|header| format!("{header}\r\n"))
        .unwrap_or_default();
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {content_length}\r\n{extra_header}\r\n{}",
        String::from_utf8_lossy(body)
    );
    let frame = Frame::new(stream_id, FLAG_DATA | FLAG_CLOSE, response.into_bytes());
    tls.write_all(&frame.encode().unwrap()).await.unwrap();
    tls.flush().await.unwrap();
    let _ = tls.shutdown().await;
    request
}

async fn serve_one(listener: TcpListener, acceptor: TlsAcceptor) -> Vec<u8> {
    serve_one_response(listener, acceptor, "200 OK", b"{\"status\":\"ok\"}").await
}

async fn serve_empty_segments(listener: TcpListener, acceptor: TlsAcceptor) -> Vec<u8> {
    serve_one_response(
        listener,
        acceptor,
        "200 OK",
        br#"{"items":[],"total":0,"protocol_version":3}"#,
    )
    .await
}

#[derive(Clone, Copy)]
enum PairCertificateMode {
    SubmittedCsr,
    UnrelatedKey,
}

async fn serve_one_pair_response(
    listener: Arc<TcpListener>,
    acceptor: TlsAcceptor,
    signing_cert: rcgen::Certificate,
    signing_key: KeyPair,
    mode: PairCertificateMode,
    expected_platform: Option<&'static str>,
) -> Vec<u8> {
    serve_pair_response_claiming(
        listener,
        acceptor,
        signing_cert,
        signing_key,
        mode,
        expected_platform,
        None,
    )
    .await
}

fn jid_of(cert: &rcgen::Certificate) -> String {
    let spki = spl_core::ca::extract_spki_der(cert.der()).unwrap();
    spl_core::relay_window::jid_from_spki(&spki).unwrap()
}

/// A door holding `ca` that presents a leaf it signed, and the link pin naming it.
fn journal_door(ca: &rcgen::Certificate, ca_key: &KeyPair) -> (TlsAcceptor, Vec<u8>) {
    let leaf_key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
    let leaf = CertificateParams::new(vec!["spl.local".to_string()])
        .unwrap()
        .signed_by(&leaf_key, ca, ca_key)
        .unwrap();
    let config = ServerConfig::builder_with_provider(Arc::new({
        #[allow(deprecated)]
        {
            rustls::crypto::ring::default_provider()
        }
    }))
    .with_safe_default_protocol_versions()
    .unwrap()
    .with_no_client_auth()
    .with_single_cert(
        vec![
            CertificateDer::from(leaf.der().to_vec()),
            CertificateDer::from(ca.der().to_vec()),
        ],
        PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(leaf_key.serialize_der())),
    )
    .unwrap();
    (
        TlsAcceptor::from(Arc::new(config)),
        spl_core::ca::sha256(ca.der())[..16].to_vec(),
    )
}

async fn serve_pair_response_claiming(
    listener: Arc<TcpListener>,
    acceptor: TlsAcceptor,
    signing_cert: rcgen::Certificate,
    signing_key: KeyPair,
    mode: PairCertificateMode,
    expected_platform: Option<&'static str>,
    claimed_id: Option<String>,
) -> Vec<u8> {
    let (tcp, _) = listener.accept().await.unwrap();
    let mut tls = acceptor.accept(tcp).await.unwrap();
    let (stream_id, request) = read_framed_request(&mut tls).await;
    let body_json = request_body(&request);
    let body_obj = body_json.as_object().unwrap();
    let mut keys: Vec<&String> = body_obj.keys().collect();
    keys.sort();
    match expected_platform {
        Some(platform) => {
            assert_eq!(keys, vec!["csr", "device_label", "platform"]);
            assert_eq!(body_obj["platform"], platform);
        }
        None => assert_eq!(keys, vec!["csr", "device_label"]),
    }

    let csr = body_obj.get("csr").unwrap().as_str().unwrap();
    let client_cert = match mode {
        PairCertificateMode::SubmittedCsr => CertificateSigningRequestParams::from_pem(csr)
            .unwrap()
            .signed_by(&signing_cert, &signing_key)
            .unwrap(),
        PairCertificateMode::UnrelatedKey => {
            let unrelated_key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
            CertificateParams::new(Vec::<String>::new())
                .unwrap()
                .signed_by(&unrelated_key, &signing_cert, &signing_key)
                .unwrap()
        }
    };
    // Upstream follow-up: v9 no longer projects pairing; use the committed local fixture.
    let fixture = authority_fixture("pair_response");
    let payload = &fixture["payload"];
    let response_body = serde_json::to_vec(&serde_json::json!({
        "client_cert": client_cert.pem(),
        "ca_chain": [signing_cert.pem()],
        "instance_id": claimed_id.unwrap_or_else(|| jid_of(&signing_cert)),
        "home_label": payload["home_label"],
        "fingerprint": format!("sha256:{}", spl_core::ca::sha256_hex(client_cert.der())),
        "home_attestation": payload["home_attestation"],
        "local_endpoints": payload["local_endpoints"],
    }))
    .unwrap();
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
        response_body.len(),
        String::from_utf8_lossy(&response_body)
    );
    let frame = Frame::new(stream_id, FLAG_DATA | FLAG_CLOSE, response.into_bytes());
    tls.write_all(&frame.encode().unwrap()).await.unwrap();
    tls.flush().await.unwrap();
    let _ = tls.shutdown().await;
    request
}

fn signing_ca() -> (rcgen::Certificate, KeyPair) {
    let mut params = CertificateParams::new(Vec::<String>::new()).unwrap();
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    params.key_usages.push(KeyUsagePurpose::DigitalSignature);
    params.key_usages.push(KeyUsagePurpose::KeyCertSign);
    let key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
    let cert = params.self_signed(&key).unwrap();
    (cert, key)
}

#[derive(Debug)]
struct TestOffset;

impl LocalOffset for TestOffset {
    fn local_zone(&self, _epoch_secs: u64) -> Result<LocalZone, LocalOffsetError> {
        Ok(LocalZone {
            utc_offset_seconds: 0,
            tz: None,
        })
    }
}

fn direct_pair_link(port: u16, ca_fp_prefix: &[u8]) -> String {
    let mut blob = vec![0x04, 0x01, 127, 0, 0, 1];
    blob.extend_from_slice(&port.to_be_bytes());
    blob.extend(0u8..16);
    blob.extend_from_slice(ca_fp_prefix);
    format!(
        "https://go.solstone.app/p#{}",
        spl_core::crockford::encode(&blob)
    )
}

fn service_config(state_path: PathBuf) -> SyncConfig {
    let jv_path = state_path.with_file_name("journal-version.json");
    SyncConfig {
        device_label: "service-pair-test".into(),
        period_secs: 300,
        segments_root: state_path.with_extension("segments"),
        state_path,
        local_offset: Arc::new(TestOffset),
        journal_version: Arc::new(pl_transport_win::JournalVersionController::new(jv_path)),
        on_new_confirmation: Arc::new(|| {}),
        facts_fn: Arc::new(pl_transport_win::RawDeviceFacts::default),
        confirmation: Arc::new(Mutex::new(String::new())),
        tombstone: Arc::new(Mutex::new(None)),
        liveness: Default::default(),
        transfer_activity: Default::default(),
        #[cfg(feature = "awaiting-hold")]
        awaiting_hold: None,
    }
}

async fn serve_drop_then_empty_segments(listener: TcpListener, acceptor: TlsAcceptor) -> Vec<u8> {
    let (tcp, _) = listener.accept().await.unwrap();
    drop(tcp);
    serve_empty_segments(listener, acceptor).await
}

#[derive(Clone, Copy)]
enum SseMode {
    Close,
    EofBeforeHead,
    EofAfterHeadAndPartialBody,
    Authority(&'static [u8]),
}

async fn write_response_frame(
    tls: &mut tokio_rustls::server::TlsStream<tokio::net::TcpStream>,
    stream_id: u32,
    flags: u8,
    payload: &[u8],
) {
    let frame = Frame::new(stream_id, flags, payload.to_vec());
    tls.write_all(&frame.encode().unwrap()).await.unwrap();
    tls.flush().await.unwrap();
}

async fn serve_sse_stream(listener: TcpListener, acceptor: TlsAcceptor, mode: SseMode) -> Vec<u8> {
    let (tcp, _) = listener.accept().await.unwrap();
    let mut tls = acceptor.accept(tcp).await.unwrap();
    let (stream_id, request) = read_framed_request(&mut tls).await;

    if matches!(mode, SseMode::EofBeforeHead) {
        return request;
    }

    write_response_frame(
        &mut tls,
        stream_id,
        FLAG_DATA,
        b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n",
    )
    .await;
    if matches!(mode, SseMode::EofAfterHeadAndPartialBody) {
        write_response_frame(&mut tls, stream_id, FLAG_DATA, b"data: partial").await;
        return request;
    }
    if let SseMode::Authority(body) = mode {
        write_response_frame(&mut tls, stream_id, FLAG_DATA, body).await;
        write_response_frame(&mut tls, stream_id, FLAG_CLOSE, b"").await;
        let _ = tls.shutdown().await;
        return request;
    }
    write_response_frame(&mut tls, stream_id, FLAG_DATA, b"data: 1\n\n").await;
    write_response_frame(&mut tls, stream_id, FLAG_DATA, b"data: 2\n\n").await;
    write_response_frame(&mut tls, stream_id, FLAG_CLOSE, b"").await;

    let _ = tls.shutdown().await;
    request
}

fn temp_state_path(name: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::Builder::new()
        .prefix(&format!("journal-bridge-test-{name}-"))
        .tempdir()
        .expect("create test-owned state directory");
    let path = dir.path().join("state.json");
    (dir, path)
}

fn paired_state(credential: Credential) -> PairedState {
    PairedState {
        credential: Some(credential),
        ..Default::default()
    }
}

fn capability_from(handle: &journal_bridge::JournalBridgeHandle) -> String {
    handle
        .bootstrap_url()
        .split_once("cap=")
        .map(|(_, cap)| cap.to_string())
        .unwrap()
}

fn test_jv_and_sync(
    state_path: &std::path::Path,
) -> (
    Arc<pl_transport_win::JournalVersionController>,
    Arc<Mutex<SyncSnapshot>>,
) {
    (
        Arc::new(pl_transport_win::JournalVersionController::new(
            state_path.with_file_name("journal-version.json"),
        )),
        Arc::new(Mutex::new(SyncSnapshot::default())),
    )
}

async fn start_test_bridge(
    paired: &PairedState,
    state_path: PathBuf,
    journal_version: Arc<pl_transport_win::JournalVersionController>,
    sync: Arc<Mutex<SyncSnapshot>>,
) -> journal_bridge::JournalBridgeHandle {
    let mut cfg = service_config(state_path);
    cfg.journal_version = journal_version;
    let binding = paired
        .credential
        .as_ref()
        .map(|credential| {
            pl_transport_win::ack::JournalIdentity::from_credential(credential).client_cert_sha256
        })
        .unwrap_or_default();
    *cfg.confirmation.lock().unwrap() = binding;
    let access = CredentialAccess::bind(paired, &cfg, sync, None).unwrap();
    journal_bridge::start(access).await.unwrap()
}

async fn start_bridge_with_response(
    status: &'static str,
    body: &'static [u8],
) -> (
    tempfile::TempDir,
    journal_bridge::JournalBridgeHandle,
    JoinHandle<Vec<u8>>,
) {
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let acceptor = TlsAcceptor::from(Arc::new(server_config(cert, key)));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let upstream_port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(serve_one_response(listener, acceptor, status, body));
    let paired = paired_state(observer_credential(pin, upstream_port));
    let (dir, state_path) = temp_state_path("response");
    let (jv, sync) = test_jv_and_sync(&state_path);
    let handle = start_test_bridge(&paired, state_path, jv, sync).await;
    (dir, handle, server)
}

async fn start_client_with_response(
    status: &'static str,
    body: &'static [u8],
) -> (ObserverClient, JoinHandle<Vec<u8>>) {
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let acceptor = TlsAcceptor::from(Arc::new(server_config(cert, key)));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(serve_one_response(listener, acceptor, status, body));
    let client = ObserverClient::new(
        observer_credential(pin, port),
        Arc::new(std::sync::atomic::AtomicBool::new(true)),
    )
    .unwrap();
    (client, server)
}

async fn start_bridge_with_response_content_length(
    status: &'static str,
    body: &'static [u8],
    content_length: usize,
) -> (
    tempfile::TempDir,
    journal_bridge::JournalBridgeHandle,
    JoinHandle<Vec<u8>>,
) {
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let acceptor = TlsAcceptor::from(Arc::new(server_config(cert, key)));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let upstream_port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(serve_one_response_with_content_length(
        listener,
        acceptor,
        status,
        body,
        content_length,
    ));
    let paired = paired_state(observer_credential(pin, upstream_port));
    let (dir, state_path) = temp_state_path("response-length");
    let (jv, sync) = test_jv_and_sync(&state_path);
    let handle = start_test_bridge(&paired, state_path, jv, sync).await;
    (dir, handle, server)
}

async fn start_bridge_with_sse(
    mode: SseMode,
) -> (
    tempfile::TempDir,
    journal_bridge::JournalBridgeHandle,
    JoinHandle<Vec<u8>>,
) {
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let acceptor = TlsAcceptor::from(Arc::new(server_config(cert, key)));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let upstream_port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(serve_sse_stream(listener, acceptor, mode));
    let paired = paired_state(observer_credential(pin, upstream_port));
    let (dir, state_path) = temp_state_path("sse");
    let (jv, sync) = test_jv_and_sync(&state_path);
    let handle = start_test_bridge(&paired, state_path, jv, sync).await;
    (dir, handle, server)
}

async fn start_bridge_with_counting_upstream() -> (
    tempfile::TempDir,
    journal_bridge::JournalBridgeHandle,
    Arc<AtomicUsize>,
    JoinHandle<()>,
) {
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let _acceptor = TlsAcceptor::from(Arc::new(server_config(cert, key)));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let upstream_port = listener.local_addr().unwrap().port();
    let accepts = Arc::new(AtomicUsize::new(0));
    let task = tokio::spawn({
        let accepts = accepts.clone();
        async move {
            loop {
                let Ok((tcp, _)) = listener.accept().await else {
                    break;
                };
                accepts.fetch_add(1, Ordering::SeqCst);
                drop(tcp);
            }
        }
    });
    let paired = paired_state(observer_credential(pin, upstream_port));
    let (dir, state_path) = temp_state_path("counting");
    let (jv, sync) = test_jv_and_sync(&state_path);
    let handle = start_test_bridge(&paired, state_path, jv, sync).await;
    (dir, handle, accepts, task)
}

struct PersistentRequest {
    carrier_index: usize,
    stream_id: u32,
    bytes: Vec<u8>,
}

enum PersistentWrite {
    Frame(Vec<u8>),
    CloseCarrier,
}

struct PersistentBridgeServer {
    accepts: Arc<AtomicUsize>,
    requests: mpsc::Receiver<PersistentRequest>,
    writes: mpsc::UnboundedSender<PersistentWrite>,
    task: JoinHandle<()>,
}

impl PersistentBridgeServer {
    async fn next_request(&mut self) -> PersistentRequest {
        tokio::time::timeout(std::time::Duration::from_secs(3), self.requests.recv())
            .await
            .expect("timed out waiting for upstream mux request")
            .expect("persistent upstream closed before request")
    }

    fn send_http(&self, stream_id: u32, status: &str, body: &[u8]) {
        let response = format!(
            "HTTP/1.1 {status}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n{}",
            body.len(),
            String::from_utf8_lossy(body)
        );
        self.send_frame(stream_id, FLAG_DATA | FLAG_CLOSE, response.as_bytes());
    }

    fn send_sse_head(&self, stream_id: u32) {
        self.send_frame(
            stream_id,
            FLAG_DATA,
            b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n",
        );
    }

    fn send_body(&self, stream_id: u32, body: &[u8]) {
        self.send_frame(stream_id, FLAG_DATA, body);
    }

    fn close_stream(&self, stream_id: u32) {
        self.send_frame(stream_id, FLAG_CLOSE, b"");
    }

    fn reset_stream(&self, stream_id: u32) {
        self.send_frame(stream_id, FLAG_RESET, &[RESET_CANCEL]);
    }

    fn send_frame(&self, stream_id: u32, flags: u8, payload: &[u8]) {
        let frame = Frame::new(stream_id, flags, payload.to_vec())
            .encode()
            .unwrap();
        self.writes.send(PersistentWrite::Frame(frame)).unwrap();
    }

    fn close_current_carrier(&self) {
        self.writes.send(PersistentWrite::CloseCarrier).unwrap();
    }

    fn accepted_carriers(&self) -> usize {
        self.accepts.load(Ordering::SeqCst)
    }

    fn abort(self) {
        self.task.abort();
    }
}

async fn start_bridge_with_persistent_server() -> (
    tempfile::TempDir,
    journal_bridge::JournalBridgeHandle,
    PersistentBridgeServer,
) {
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let acceptor = TlsAcceptor::from(Arc::new(server_config(cert, key)));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let upstream_port = listener.local_addr().unwrap().port();
    let accepts = Arc::new(AtomicUsize::new(0));
    let (request_tx, request_rx) = mpsc::channel(16);
    let (write_tx, mut write_rx) = mpsc::unbounded_channel::<PersistentWrite>();
    let (carrier_tx, mut carrier_rx) = mpsc::channel::<(
        tokio_rustls::server::TlsStream<tokio::net::TcpStream>,
        [u8; 4096],
        usize,
    )>(4);
    let listener_task = tokio::spawn({
        let acceptor = acceptor.clone();
        async move {
            loop {
                let Ok((tcp, _)) = listener.accept().await else {
                    break;
                };
                let acceptor = acceptor.clone();
                let carrier_tx = carrier_tx.clone();
                tokio::spawn(async move {
                    let Ok(tls) = acceptor.accept(tcp).await else {
                        return;
                    };
                    let (mut read, mut write) = tokio::io::split(tls);
                    let mut buf = [0u8; 4096];
                    let Ok(n) = read.read(&mut buf).await else {
                        return;
                    };
                    let mut decoder = FrameDecoder::new();
                    decoder.feed(&buf[..n]);
                    if let Ok(Some(frame)) = decoder.next_frame() {
                        let is_meta = frame.payload.starts_with(b"GET /app/")
                            || frame.payload.starts_with(b"PUT /app/")
                            || frame.payload.starts_with(b"GET /api/system/status")
                            || frame.payload.starts_with(b"GET /api/system/about ");
                        if is_meta {
                            let resp = Frame::new(
                                frame.stream_id,
                                FLAG_DATA | FLAG_CLOSE,
                                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".to_vec(),
                            );
                            let _ = write.write_all(&resp.encode().unwrap()).await;
                            let _ = write.flush().await;
                            let _ = write.shutdown().await;
                            return;
                        }
                    }
                    let tls = read.unsplit(write);
                    let _ = carrier_tx.send((tls, buf, n)).await;
                });
            }
        }
    });
    let task = tokio::spawn({
        let accepts = accepts.clone();
        async move {
            while let Some((tls, initial_buf, initial_n)) = carrier_rx.recv().await {
                let carrier_index = accepts.fetch_add(1, Ordering::SeqCst) + 1;
                let (mut read, mut write) = tokio::io::split(tls);
                let mut decoder = FrameDecoder::new();
                let mut requests: HashMap<u32, Vec<u8>> = HashMap::new();
                decoder.feed(&initial_buf[..initial_n]);
                for frame in decoder.drain().unwrap() {
                    if let Some(pong) = frame.control_pong() {
                        let bytes = pong.encode().unwrap();
                        let _ = write.write_all(&bytes).await;
                        let _ = write.flush().await;
                        continue;
                    }
                    if frame.flags & FLAG_DATA != 0 {
                        requests
                            .entry(frame.stream_id)
                            .or_default()
                            .extend_from_slice(&frame.payload);
                    }
                    if frame.flags & FLAG_CLOSE != 0 {
                        let bytes = requests.remove(&frame.stream_id).unwrap_or_default();
                        let _ = request_tx
                            .send(PersistentRequest {
                                carrier_index,
                                stream_id: frame.stream_id,
                                bytes,
                            })
                            .await;
                    }
                }
                let mut buf = [0u8; 4096];
                loop {
                    tokio::select! {
                        read_result = read.read(&mut buf) => {
                            let Ok(n) = read_result else {
                                break;
                            };
                            if n == 0 {
                                break;
                            }
                            decoder.feed(&buf[..n]);
                            for frame in decoder.drain().unwrap() {
                                if let Some(pong) = frame.control_pong() {
                                    let bytes = pong.encode().unwrap();
                                    write.write_all(&bytes).await.unwrap();
                                    write.flush().await.unwrap();
                                    continue;
                                }
                                if frame.flags & FLAG_DATA != 0 {
                                    requests
                                        .entry(frame.stream_id)
                                        .or_default()
                                        .extend_from_slice(&frame.payload);
                                }
                                if frame.flags & FLAG_CLOSE != 0 {
                                    let bytes = requests.remove(&frame.stream_id).unwrap_or_default();
                                    request_tx
                                        .send(PersistentRequest {
                                            carrier_index,
                                            stream_id: frame.stream_id,
                                            bytes,
                                        })
                                        .await
                                        .unwrap();
                                }
                            }
                        }
                        write_command = write_rx.recv() => {
                            match write_command {
                                Some(PersistentWrite::Frame(bytes)) => {
                                    if write.write_all(&bytes).await.is_err() || write.flush().await.is_err() {
                                        break;
                                    }
                                }
                                Some(PersistentWrite::CloseCarrier) => {
                                    let _ = write.shutdown().await;
                                    break;
                                }
                                None => {
                                    listener_task.abort();
                                    return;
                                }
                            }
                        }
                    }
                }
            }
            listener_task.abort();
        }
    });
    let paired = paired_state(observer_credential(pin, upstream_port));
    let (dir, state_path) = temp_state_path("persistent");
    let (jv, sync) = test_jv_and_sync(&state_path);
    let handle = start_test_bridge(&paired, state_path, jv, sync).await;
    (
        dir,
        handle,
        PersistentBridgeServer {
            accepts,
            requests: request_rx,
            writes: write_tx,
            task,
        },
    )
}

async fn raw_bridge_request(
    port: u16,
    method: &str,
    target: &str,
    host: Option<String>,
    cookie: Option<String>,
    extra_headers: &[(&str, &str)],
    body: &[u8],
) -> Vec<u8> {
    let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .unwrap();
    let mut request = format!("{method} {target} HTTP/1.1\r\n");
    if let Some(host) = host {
        request.push_str("Host: ");
        request.push_str(&host);
        request.push_str("\r\n");
    }
    if let Some(cookie) = cookie {
        request.push_str("Cookie: ");
        request.push_str(&cookie);
        request.push_str("\r\n");
    }
    for (name, value) in extra_headers {
        request.push_str(name);
        request.push_str(": ");
        request.push_str(value);
        request.push_str("\r\n");
    }
    if !body.is_empty() {
        request.push_str("Content-Length: ");
        request.push_str(&body.len().to_string());
        request.push_str("\r\n");
    }
    request.push_str("\r\n");
    stream.write_all(request.as_bytes()).await.unwrap();
    if !body.is_empty() {
        stream.write_all(body).await.unwrap();
    }
    stream.flush().await.unwrap();
    let mut response = Vec::new();
    stream.read_to_end(&mut response).await.unwrap();
    response
}

fn loopback_host(port: u16) -> String {
    format!("127.0.0.1:{port}")
}

fn cap_cookie(cap: &str) -> String {
    format!("{}={cap}", observer_pl::CAP_COOKIE_NAME)
}

fn response_text(response: &[u8]) -> String {
    String::from_utf8_lossy(response).into_owned()
}

fn response_status(response: &[u8]) -> u16 {
    response_text(response)
        .lines()
        .next()
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap()
}

fn response_body(response: &[u8]) -> String {
    let text = response_text(response);
    text.split_once("\r\n\r\n")
        .map(|(_, body)| body.to_string())
        .unwrap()
}

fn response_head(response: &[u8]) -> String {
    let text = response_text(response);
    text.split_once("\r\n\r\n")
        .map(|(head, _)| head.to_ascii_lowercase())
        .unwrap()
}

#[derive(Clone)]
struct CapturingSubscriber {
    lines: Arc<Mutex<Vec<String>>>,
}

impl tracing::Subscriber for CapturingSubscriber {
    fn enabled(&self, metadata: &tracing::Metadata<'_>) -> bool {
        metadata.target() == "journal_bridge"
    }

    fn new_span(&self, _span: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }

    fn record(&self, _span: &tracing::span::Id, _values: &tracing::span::Record<'_>) {}

    fn record_follows_from(&self, _span: &tracing::span::Id, _follows: &tracing::span::Id) {}

    fn event(&self, event: &tracing::Event<'_>) {
        if !self.enabled(event.metadata()) {
            return;
        }
        let mut visitor = LogVisitor::default();
        event.record(&mut visitor);
        self.lines.lock().unwrap().push(visitor.line);
    }

    fn enter(&self, _span: &tracing::span::Id) {}

    fn exit(&self, _span: &tracing::span::Id) {}
}

#[derive(Default)]
struct LogVisitor {
    line: String,
}

impl LogVisitor {
    fn field(&mut self, name: &str, value: impl std::fmt::Display) {
        if !self.line.is_empty() {
            self.line.push(' ');
        }
        self.line.push_str(name);
        self.line.push('=');
        self.line.push_str(&value.to_string());
    }
}

impl tracing::field::Visit for LogVisitor {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        self.field(field.name(), format!("{value:?}"));
    }

    fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
        self.field(field.name(), value);
    }

    fn record_u64(&mut self, field: &tracing::field::Field, value: u64) {
        self.field(field.name(), value);
    }

    fn record_i64(&mut self, field: &tracing::field::Field, value: i64) {
        self.field(field.name(), value);
    }

    fn record_bool(&mut self, field: &tracing::field::Field, value: bool) {
        self.field(field.name(), value);
    }
}

async fn spawn_counting_relay() -> (String, Arc<AtomicUsize>, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let accepts = Arc::new(AtomicUsize::new(0));
    let task = tokio::spawn({
        let accepts = accepts.clone();
        async move {
            loop {
                let Ok((tcp, _)) = listener.accept().await else {
                    break;
                };
                accepts.fetch_add(1, Ordering::SeqCst);
                drop(tcp);
            }
        }
    });
    (origin, accepts, task)
}

#[tokio::test]
async fn round_trips_request_over_real_tls_and_framing() {
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let acceptor = TlsAcceptor::from(Arc::new(server_config(cert, key)));

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(serve_one(listener, acceptor));

    let config = Arc::new(pairing_config(&pin).unwrap());
    let request_body = b"{\"csr\":\"PEM\",\"device_label\":\"win\"}";
    let response = request_once(
        config,
        "127.0.0.1",
        port,
        "POST",
        "/app/network/pair?token=abc123",
        &[("Content-Type".to_string(), "application/json".to_string())],
        request_body,
    )
    .await
    .expect("request should succeed against the pinned peer");

    assert_eq!(response.status, 200);
    assert_eq!(response.body_text(), "{\"status\":\"ok\"}");

    // The server received exactly the HTTP request our transport framed.
    let received = server.await.unwrap();
    let received_text = String::from_utf8_lossy(&received);
    assert!(received_text.starts_with("POST /app/network/pair?token=abc123 HTTP/1.1\r\n"));
    assert!(received_text.contains("host: spl.local\r\n"));
    assert!(received_text.contains("Content-Type: application/json\r\n"));
    assert!(received_text.ends_with("{\"csr\":\"PEM\",\"device_label\":\"win\"}"));
}

#[tokio::test]
async fn observer_contract_authority_direct_pairing_uses_real_crypto_and_request_path() {
    // Upstream follow-up: v9 no longer projects pairing; use the committed local fixture.
    let request_fixture = authority_fixture("pair_request");
    let response_fixture = authority_fixture("pair_response");
    let (signing_cert, signing_key) = signing_ca();
    let expected_jid = jid_of(&signing_cert);

    let (acceptor, server_pin) = journal_door(&signing_cert, &signing_key);
    let listener = Arc::new(TcpListener::bind("127.0.0.1:0").await.unwrap());
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(serve_one_pair_response(
        listener,
        acceptor,
        signing_cert,
        signing_key,
        PairCertificateMode::SubmittedCsr,
        None,
    ));
    let nonce = request_fixture["payload"]["nonce"].as_str().unwrap();
    let label = request_fixture["payload"]["device_label"].as_str().unwrap();
    let endpoints = [spl_core::pairlink::Endpoint {
        host: "127.0.0.1".to_owned(),
        port,
    }];
    let empty_map = serde_json::Map::new();

    let credential =
        spl_transport::pairing::pair(&endpoints, nonce, &server_pin, label, &empty_map)
            .await
            .unwrap();
    assert_eq!(credential.instance_id, expected_jid);
    assert_eq!(
        credential.home_label,
        response_fixture["payload"]["home_label"]
    );
    assert!(credential.client_cert_pem.contains("BEGIN CERTIFICATE"));
    let credential_key = KeyPair::from_pem(&credential.client_key_pem).unwrap();
    let credential_leaf = spl_transport::tls::parse_certs(&credential.client_cert_pem)
        .unwrap()
        .remove(0);
    assert_eq!(
        credential_key.public_key_der(),
        spl_core::ca::extract_spki_der(credential_leaf.as_ref()).unwrap()
    );
    let request = server.await.unwrap();
    assert!(pair_capture_matches(&request, nonce, label));
    let mutated = String::from_utf8(request.clone()).unwrap().replacen(
        &format!("token={nonce}"),
        "token=wrong",
        1,
    );
    assert!(!pair_capture_matches(mutated.as_bytes(), nonce, label));
}

#[tokio::test]
async fn direct_pairing_key_mismatch_is_terminal_after_first_written_request() {
    let (signing_cert, signing_key) = signing_ca();

    let (acceptor, server_pin) = journal_door(&signing_cert, &signing_key);
    let first_listener = Arc::new(TcpListener::bind("127.0.0.1:0").await.unwrap());
    let first_port = first_listener.local_addr().unwrap().port();
    let first_server = tokio::spawn(serve_one_pair_response(
        first_listener,
        acceptor,
        signing_cert,
        signing_key,
        PairCertificateMode::UnrelatedKey,
        None,
    ));

    let later_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let later_port = later_listener.local_addr().unwrap().port();
    let later_accepts = Arc::new(AtomicUsize::new(0));
    let later_server = tokio::spawn({
        let later_accepts = later_accepts.clone();
        async move {
            if let Ok(Ok((tcp, _))) = tokio::time::timeout(
                std::time::Duration::from_millis(250),
                later_listener.accept(),
            )
            .await
            {
                later_accepts.fetch_add(1, Ordering::SeqCst);
                drop(tcp);
            }
        }
    });
    let endpoints = [
        spl_core::pairlink::Endpoint {
            host: "127.0.0.1".into(),
            port: first_port,
        },
        spl_core::pairlink::Endpoint {
            host: "127.0.0.1".into(),
            port: later_port,
        },
    ];
    let empty_map = serde_json::Map::new();

    let error = spl_transport::pairing::pair(
        &endpoints,
        "00112233445566778899aabbccddeeff",
        &server_pin,
        "win-test",
        &empty_map,
    )
    .await
    .unwrap_err();

    assert!(matches!(
        error,
        spl_transport::TransportError::Pairing(message)
            if message == "client certificate public key does not match generated key"
    ));
    let request = first_server.await.unwrap();
    assert!(String::from_utf8_lossy(&request)
        .starts_with("POST /app/network/pair?token=00112233445566778899aabbccddeeff HTTP/1.1"));
    later_server.await.unwrap();
    assert_eq!(later_accepts.load(Ordering::SeqCst), 0);
}

/// Runs the app's own pairing service, so the phase and detail the settings
/// window turns into its refusal line come from the real path. No window needed.
#[tokio::test]
async fn service_pair_refuses_a_peer_claiming_another_journals_id_and_pairs_a_genuine_one() {
    let (genuine_cert, genuine_key) = signing_ca();
    let genuine_jid = jid_of(&genuine_cert);

    // The forger's door holds its own CA and its link pins that CA, so the
    // handshake succeeds and the one request is written.
    let (forger_cert, forger_key) = signing_ca();
    let (acceptor, forger_pin) = journal_door(&forger_cert, &forger_key);
    let listener = Arc::new(TcpListener::bind("127.0.0.1:0").await.unwrap());
    let port = listener.local_addr().unwrap().port();
    let forger = tokio::spawn(serve_pair_response_claiming(
        listener,
        acceptor,
        forger_cert,
        forger_key,
        PairCertificateMode::SubmittedCsr,
        Some("windows"),
        Some(genuine_jid.clone()),
    ));
    let (_dir, state_path) = temp_state_path("service-pair-forged-id");
    let cfg = service_config(state_path.clone());
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));

    let error = match service::pair(&direct_pair_link(port, &forger_pin), &cfg, sync.clone()).await
    {
        Err(error) => error,
        Ok(_) => panic!("a forged id must not pair"),
    };

    assert!(matches!(error, TransportError::Pairing(_)), "{error:?}");
    forger.await.unwrap();
    {
        let snapshot = sync.lock().unwrap();
        assert_eq!(snapshot.pairing.phase, observer_model::PairingPhase::Failed);
        assert_eq!(snapshot.pairing.detail.as_deref(), Some("pairing"));
    }
    assert!(PairedState::load(&state_path)
        .map(|state| state.credential.is_none())
        .unwrap_or(true));

    let (acceptor, genuine_pin) = journal_door(&genuine_cert, &genuine_key);
    let listener = Arc::new(TcpListener::bind("127.0.0.1:0").await.unwrap());
    let port = listener.local_addr().unwrap().port();
    let genuine = tokio::spawn(serve_one_pair_response(
        listener,
        acceptor,
        genuine_cert,
        genuine_key,
        PairCertificateMode::SubmittedCsr,
        Some("windows"),
    ));

    let paired = service::pair(&direct_pair_link(port, &genuine_pin), &cfg, sync.clone())
        .await
        .expect("the journal it named pairs");

    assert_eq!(
        paired.credential.expect("credential").instance_id,
        genuine_jid
    );
    genuine.await.unwrap();
}

#[tokio::test]
async fn service_pair_persists_credential_without_register_request() {
    let (signing_cert, signing_key) = signing_ca();
    let (acceptor, server_pin) = journal_door(&signing_cert, &signing_key);
    let listener = Arc::new(TcpListener::bind("127.0.0.1:0").await.unwrap());
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(serve_one_pair_response(
        listener.clone(),
        acceptor,
        signing_cert,
        signing_key,
        PairCertificateMode::SubmittedCsr,
        Some("windows"),
    ));
    let (_dir, state_path) = temp_state_path("service-pair");
    let cfg = service_config(state_path.clone());
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let link = direct_pair_link(port, &server_pin);

    let paired = service::pair(&link, &cfg, sync.clone())
        .await
        .expect("pair-only journal should persist a credential");

    assert!(paired.credential.is_some());
    assert!(PairedState::load(&state_path).unwrap().credential.is_some());
    assert_eq!(
        sync.lock().unwrap().pairing.phase,
        observer_model::PairingPhase::AwaitingConfirmation
    );

    let requests = [server.await.unwrap()];
    assert!(
        requests.iter().all(|request| {
            let text = String::from_utf8_lossy(request);
            !text.contains("/app/devices/register")
        }),
        "pair-only fixture received a register-shaped request"
    );
    assert!(pair_capture_matches(
        &requests[0],
        "000102030405060708090a0b0c0d0e0f",
        "service-pair-test"
    ));
    assert!(
        tokio::time::timeout(Duration::from_millis(100), listener.accept())
            .await
            .is_err(),
        "service::pair must not make a follow-up registration connection"
    );
}

#[tokio::test]
async fn protocol_v3_list_segments_is_strict_and_mtls_only() {
    let day = "20260729";
    let (client, server) =
        start_client_with_response("200 OK", br#"{"items":[],"total":0,"protocol_version":3}"#)
            .await;
    let (response, _) = client.list_segments(day).await.unwrap();
    assert_eq!(response.protocol_version, 3);
    let request = String::from_utf8(server.await.unwrap()).unwrap();
    assert!(request.starts_with(&format!(
        "GET /app/devices/ingest/segments/{day} HTTP/1.1\r\n"
    )));
    assert!(request.contains(&format!("{PROTOCOL_VERSION_HEADER}: 3\r\n")));
    assert!(!request.contains("Authorization:"));
    assert!(!request.contains("X-Solstone-Observer:"));
}

#[tokio::test]
async fn protocol_v3_manifest_reads_do_not_require_an_observer_handle() {
    let day = "20260730";
    let (client, root_server) =
        start_client_with_response("200 OK", br#"{"days":{"20260730":{"segments":1}}}"#).await;
    let (manifest, _) = client.ingest_manifest().await.unwrap();
    assert_eq!(manifest.days[day].segments, 1);
    let root_request = String::from_utf8(root_server.await.unwrap()).unwrap();
    assert!(root_request.starts_with("GET /app/devices/ingest/manifest HTTP/1.1\r\n"));
    assert!(!root_request.contains("Authorization:"));

    let (client, day_server) =
        start_client_with_response("200 OK", br#"{"version":1,"day":"20260730","segments":{}}"#)
            .await;
    let (day_manifest, _) = client.ingest_manifest_day(day).await.unwrap();
    assert_eq!(day_manifest.day, day);
    let day_request = String::from_utf8(day_server.await.unwrap()).unwrap();
    assert!(day_request.starts_with(&format!(
        "GET /app/devices/ingest/manifest/{day} HTTP/1.1\r\n"
    )));
    assert!(!day_request.contains("X-Solstone-Observer:"));
}

#[tokio::test]
async fn protocol_v3_ingest_captures_envelope_and_conflict_status() {
    let day = "20260729";
    let segment = "080000_600";
    let filenames = ["screen-unique.mp4", "audio-unique.flac"];
    let files = filenames
        .iter()
        .map(|filename| FilePart {
            filename: (*filename).into(),
            content_type: "application/octet-stream".into(),
            bytes: filename.as_bytes().to_vec(),
        })
        .collect();
    let (client, server) =
        start_client_with_response("200 OK", br#"{"status":"ok","segment":"080000_600"}"#).await;
    let (response, _) = client.ingest(segment, day, files, None).await.unwrap();
    assert_eq!(response.status, IngestStatus::Ok);
    let request = server.await.unwrap();
    assert!(v3_upload_capture_matches(
        &request, day, segment, &filenames
    ));

    let (client, server) =
        start_client_with_response("409 Conflict", br#"{"status":"conflict"}"#).await;
    let (response, _) = client
        .ingest(
            segment,
            day,
            vec![FilePart {
                filename: "conflict.wav".into(),
                content_type: "audio/wav".into(),
                bytes: vec![9],
            }],
            None,
        )
        .await
        .unwrap();
    assert_eq!(response.status, IngestStatus::Conflict);
    let request = String::from_utf8(server.await.unwrap()).unwrap();
    assert!(!request.contains("Authorization:"));
}

#[tokio::test]
async fn observer_contract_authority_direct_v3_operations_have_identical_mtls_only_policy() {
    let day = "20260820";
    let segment = "080000_600";
    let filenames = ["screen.mp4", "audio.flac"];

    let (client, server) =
        start_client_with_response("200 OK", br#"{"status":"ok","segment":"080000_600"}"#).await;
    client
        .ingest(
            segment,
            day,
            filenames
                .iter()
                .map(|filename| FilePart {
                    filename: (*filename).to_owned(),
                    content_type: "application/octet-stream".to_owned(),
                    bytes: filename.as_bytes().to_vec(),
                })
                .collect(),
            None,
        )
        .await
        .unwrap();
    let upload = server.await.unwrap();
    assert!(v3_upload_capture_matches(&upload, day, segment, &filenames));
    let without_protocol_header = String::from_utf8(upload.clone()).unwrap().replacen(
        "X-Solstone-Protocol-Version: 3\r\n",
        "",
        1,
    );
    assert!(
        !v3_upload_capture_matches(without_protocol_header.as_bytes(), day, segment, &filenames),
        "removing the v3 protocol header must invalidate the v3 upload assertion"
    );
    for (from, to) in [
        (
            "X-Solstone-Protocol-Version: 3",
            "X-Solstone-Protocol-Version: 2",
        ),
        (
            "\"submitted\":\"screen.mp4\"",
            "\"submitted\":\"wrong.mp4\"",
        ),
        ("name=\"files\"", "name=\"segment\""),
        ("name=\"files\"", "name=\"day\""),
        ("name=\"files\"", "name=\"platform\""),
    ] {
        let mutated = String::from_utf8(upload.clone())
            .unwrap()
            .replacen(from, to, 1);
        assert!(
            !v3_upload_capture_matches(mutated.as_bytes(), day, segment, &filenames),
            "mutation must invalidate the v3 upload assertion: {from}"
        );
    }

    let (client, server) =
        start_client_with_response("200 OK", br#"{"days":{"20260820":{"segments":1}}}"#).await;
    client.ingest_manifest().await.unwrap();
    assert!(v3_read_capture_matches(
        &server.await.unwrap(),
        "GET",
        "/app/devices/ingest/manifest"
    ));

    let (client, server) =
        start_client_with_response("200 OK", br#"{"version":1,"day":"20260820","segments":{}}"#)
            .await;
    client.ingest_manifest_day(day).await.unwrap();
    assert!(v3_read_capture_matches(
        &server.await.unwrap(),
        "GET",
        "/app/devices/ingest/manifest/20260820"
    ));

    let (client, server) =
        start_client_with_response("200 OK", br#"{"items":[],"total":0,"protocol_version":3}"#)
            .await;
    client.list_segments(day).await.unwrap();
    assert!(v3_read_capture_matches(
        &server.await.unwrap(),
        "GET",
        "/app/devices/ingest/segments/20260820"
    ));
}

#[tokio::test]
async fn observer_contract_authority_direct_status_vectors_use_documented_http_mapping() {
    // Only the upload-status vectors carry an HTTP status mapping for the
    // ingest POST; listing-collision and refusal vectors are covered by the
    // typed-decoder conformance tests.
    let mut exercised = 0;
    for vector_id in xtask::observer_contract::VECTOR_IDS {
        let vector = authority_vector(vector_id);
        if vector["decision"]["kind"] != "ingest_status" {
            continue;
        }
        exercised += 1;
        let fixture = authority_fixture(vector["fixture_id"].as_str().unwrap());
        let status = vector["decision"]["http_status"].as_u64().unwrap();
        let reason = match status {
            200 => "OK",
            409 => "Conflict",
            500 => "Internal Server Error",
            _ => unreachable!("pinned status"),
        };
        let body: &'static [u8] = Box::leak(
            serde_json::to_vec(&fixture["payload"])
                .unwrap()
                .into_boxed_slice(),
        );
        let (client, server) = start_client_with_response(
            Box::leak(format!("{status} {reason}").into_boxed_str()),
            body,
        )
        .await;
        let (response, _) = client
            .ingest(
                "080000_600",
                "20260820",
                vec![FilePart {
                    filename: "status.wav".into(),
                    content_type: "audio/wav".into(),
                    bytes: vec![1],
                }],
                None,
            )
            .await
            .expect("documented status response parses");
        assert_eq!(
            response.status.is_accepted(),
            vector["decision"]["accepted"].as_bool().unwrap(),
            "{vector_id}"
        );
        let request = server.await.unwrap();
        assert!(v3_upload_capture_matches(
            &request,
            "20260820",
            "080000_600",
            &["status.wav"]
        ));
    }
    assert_eq!(exercised, 5);
}

#[tokio::test]
async fn observer_contract_authority_direct_v3_reads_fail_closed_on_non_success() {
    for status in [403, 500] {
        let text: &'static str = Box::leak(format!("{status} Rejected").into_boxed_str());
        let (client, server) = start_client_with_response(text, br#"{}"#).await;
        assert!(matches!(
            client.ingest_manifest().await,
            Err(pl_transport_win::RouteError::Transport(TransportError::Rejected { status: actual, .. })) if actual == status
        ));
        assert!(v3_read_capture_matches(
            &server.await.unwrap(),
            "GET",
            "/app/devices/ingest/manifest"
        ));

        let (client, server) = start_client_with_response(text, br#"{}"#).await;
        assert!(matches!(
            client.ingest_manifest_day("20260820").await,
            Err(pl_transport_win::RouteError::Transport(TransportError::Rejected { status: actual, .. })) if actual == status
        ));
        assert!(v3_read_capture_matches(
            &server.await.unwrap(),
            "GET",
            "/app/devices/ingest/manifest/20260820"
        ));

        let (client, server) = start_client_with_response(text, br#"{}"#).await;
        assert!(matches!(
            client.list_segments("20260820").await,
            Err(pl_transport_win::RouteError::Transport(TransportError::Rejected { status: actual, .. })) if actual == status
        ));
        assert!(v3_read_capture_matches(
            &server.await.unwrap(),
            "GET",
            "/app/devices/ingest/segments/20260820"
        ));
    }
}

#[tokio::test]
async fn journal_bridge_bootstrap_sets_cookie_and_rejects_wrong_cap() {
    let (_dir, handle, _accepts, upstream) = start_bridge_with_counting_upstream().await;
    let port = handle.port();
    let cap = capability_from(&handle);

    let ok = raw_bridge_request(
        port,
        "GET",
        &format!("{}?cap={cap}", spl_core::bridge::BOOTSTRAP_ROUTE),
        Some(loopback_host(port)),
        None,
        &[],
        b"",
    )
    .await;
    let ok_text = response_text(&ok);
    assert_eq!(response_status(&ok), 302);
    assert!(ok_text.contains(&format!(
        "Set-Cookie: {}={cap}; Path=/; HttpOnly; SameSite=Strict",
        observer_pl::CAP_COOKIE_NAME
    )));
    assert!(ok_text.contains("Location: /\r\n"));

    let bad = raw_bridge_request(
        port,
        "GET",
        &format!("{}?cap=wrong", spl_core::bridge::BOOTSTRAP_ROUTE),
        Some(loopback_host(port)),
        None,
        &[],
        b"",
    )
    .await;
    assert_eq!(response_status(&bad), 403);
    assert!(!response_text(&bad).contains("Set-Cookie:"));

    let wrong_method = raw_bridge_request(
        port,
        "POST",
        &format!("{}?cap={cap}", spl_core::bridge::BOOTSTRAP_ROUTE),
        Some(loopback_host(port)),
        None,
        &[],
        b"",
    )
    .await;
    assert_eq!(response_status(&wrong_method), 405);
    assert!(!response_text(&wrong_method).contains("Set-Cookie:"));

    let with_authorization = raw_bridge_request(
        port,
        "GET",
        &format!("{}?cap={cap}", spl_core::bridge::BOOTSTRAP_ROUTE),
        Some(loopback_host(port)),
        None,
        &[("Authorization", "Bearer caller")],
        b"",
    )
    .await;
    assert_eq!(response_status(&with_authorization), 302);
    assert!(response_text(&with_authorization).contains("Set-Cookie:"));

    handle.shutdown_and_wait().await;
    upstream.abort();
}

#[tokio::test]
async fn journal_bridge_authority_rejects_before_upstream() {
    let (_dir, handle, accepts, upstream) = start_bridge_with_counting_upstream().await;
    let port = handle.port();
    let cap = capability_from(&handle);

    let cases = [
        (
            "GET",
            "/journal",
            Some(loopback_host(port)),
            None,
            vec![],
            403,
        ),
        (
            "GET",
            "/journal",
            Some(loopback_host(port)),
            Some(cap_cookie("wrong")),
            vec![],
            403,
        ),
        (
            "GET",
            "/journal",
            Some(loopback_host(port + 1)),
            Some(cap_cookie(&cap)),
            vec![],
            403,
        ),
    ];

    for (method, target, host, cookie, headers, expected) in cases {
        let response = raw_bridge_request(port, method, target, host, cookie, &headers, b"").await;
        assert_eq!(response_status(&response), expected);
    }

    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    assert_eq!(accepts.load(Ordering::SeqCst), 0);
    handle.shutdown_and_wait().await;
    upstream.abort();
}

#[tokio::test]
async fn journal_bridge_buffered_pass_through_adds_v3_headers_and_strips_local_headers() {
    let (_dir, handle, upstream) = start_bridge_with_response("200 OK", b"bridge ok").await;
    let port = handle.port();
    let cap = capability_from(&handle);

    let response = raw_bridge_request(
        port,
        "GET",
        "/journal",
        Some(loopback_host(port)),
        Some(cap_cookie(&cap)),
        &[("Accept", "text/html")],
        b"",
    )
    .await;

    assert_eq!(response_status(&response), 200);
    assert_eq!(response_body(&response), "bridge ok");
    let head = response_head(&response);
    assert!(head.contains("content-length: 9"));
    assert!(head.contains("connection: close"));

    let request = upstream.await.unwrap();
    let request = String::from_utf8_lossy(&request);
    assert!(request.contains("X-Solstone-Protocol-Version: 3\r\n"));
    assert!(!request.contains("X-Solstone-Observer:"));
    assert!(!request.contains("Authorization:"));
    assert!(!request.contains("X-Solstone-Protocol-Version: 2"));
    assert!(request.contains("accept: text/html\r\n"));
    let lower = request.to_ascii_lowercase();
    assert!(!lower.contains(observer_pl::CAP_COOKIE_NAME));
    assert!(!lower.contains("cookie:"));
    assert!(!lower.contains("host: 127.0.0.1"));
    assert!(!lower.contains("x-solstone-locale:"));

    handle.shutdown_and_wait().await;
}

#[tokio::test]
async fn journal_bridge_forwards_caller_locale_header_without_duplicating() {
    let (_dir, handle, upstream) = start_bridge_with_response("200 OK", b"bridge ok").await;
    let port = handle.port();
    let cap = capability_from(&handle);

    let response = raw_bridge_request(
        port,
        "GET",
        "/journal",
        Some(loopback_host(port)),
        Some(cap_cookie(&cap)),
        &[("Accept", "text/html"), ("X-Solstone-Locale", "te")],
        b"",
    )
    .await;

    assert_eq!(response_status(&response), 200);
    let request = upstream.await.unwrap();
    let request = String::from_utf8_lossy(&request);
    let locale_lines: Vec<&str> = request
        .lines()
        .filter(|line| line.to_ascii_lowercase().starts_with("x-solstone-locale:"))
        .collect();
    assert_eq!(locale_lines, vec!["x-solstone-locale: te"]);

    handle.shutdown_and_wait().await;
}

#[tokio::test]
async fn journal_bridge_head_preserves_upstream_content_length_without_body() {
    let (_dir, handle, upstream) =
        start_bridge_with_response_content_length("200 OK", b"", 42).await;
    let port = handle.port();
    let cap = capability_from(&handle);

    let response = raw_bridge_request(
        port,
        "HEAD",
        "/journal",
        Some(loopback_host(port)),
        Some(cap_cookie(&cap)),
        &[],
        b"",
    )
    .await;

    assert_eq!(response_status(&response), 200);
    assert_eq!(response_body(&response), "");
    let head = response_head(&response);
    assert!(head.contains("content-length: 42"));
    assert!(head.contains("connection: close"));

    let request = upstream.await.unwrap();
    let request = String::from_utf8_lossy(&request);
    assert!(request.starts_with("HEAD /journal HTTP/1.1\r\n"));
    handle.shutdown_and_wait().await;
}

#[tokio::test]
async fn journal_bridge_forwards_journal_401_without_masking() {
    let (_dir, handle, upstream) = start_bridge_with_response("401 Unauthorized", b"auth").await;
    let port = handle.port();
    let cap = capability_from(&handle);

    let response = raw_bridge_request(
        port,
        "GET",
        "/journal",
        Some(loopback_host(port)),
        Some(cap_cookie(&cap)),
        &[],
        b"",
    )
    .await;

    assert_eq!(response_status(&response), 401);
    assert_eq!(response_body(&response), "auth");
    let _ = upstream.await.unwrap();
    handle.shutdown_and_wait().await;
}

#[tokio::test]
async fn journal_bridge_sse_streams_without_local_framing_headers() {
    let (_dir, handle, upstream) = start_bridge_with_sse(SseMode::Close).await;
    let port = handle.port();
    let cap = capability_from(&handle);

    let response = raw_bridge_request(
        port,
        "GET",
        "/sse/events",
        Some(loopback_host(port)),
        Some(cap_cookie(&cap)),
        &[],
        b"",
    )
    .await;

    assert_eq!(response_status(&response), 200);
    let head = response_head(&response);
    assert!(head.contains("content-type: text/event-stream"));
    assert!(head.contains("connection: close"));
    assert!(!head.contains("content-length"));
    assert!(!head.contains("transfer-encoding"));
    let body = response_body(&response);
    assert!(body.contains("data: 1\n\n"));
    assert!(body.contains("data: 2\n\n"));

    let _ = upstream.await.unwrap();
    handle.shutdown_and_wait().await;
}

#[tokio::test]
async fn journal_bridge_sse_fail_before_head_returns_502() {
    let (_dir, handle, upstream) = start_bridge_with_sse(SseMode::EofBeforeHead).await;
    let port = handle.port();
    let cap = capability_from(&handle);

    let response = raw_bridge_request(
        port,
        "GET",
        "/sse/events",
        Some(loopback_host(port)),
        Some(cap_cookie(&cap)),
        &[],
        b"",
    )
    .await;

    assert_eq!(response_status(&response), 502);
    assert!(!response_text(&response).starts_with("HTTP/1.1 200"));
    let _ = upstream.await.unwrap();
    handle.shutdown_and_wait().await;
}

#[tokio::test]
async fn journal_bridge_sse_fail_after_head_does_not_emit_502() {
    let (_dir, handle, upstream) = start_bridge_with_sse(SseMode::EofAfterHeadAndPartialBody).await;
    let port = handle.port();
    let cap = capability_from(&handle);

    let response = raw_bridge_request(
        port,
        "GET",
        "/sse/events",
        Some(loopback_host(port)),
        Some(cap_cookie(&cap)),
        &[],
        b"",
    )
    .await;

    let text = response_text(&response);
    assert_eq!(text.matches("HTTP/1.1").count(), 1);
    assert!(text.starts_with("HTTP/1.1 200"));
    assert!(response_body(&response).contains("data: partial"));
    assert!(!text.contains("502"));
    assert!(!text.contains("journal unreachable"));
    let _ = upstream.await.unwrap();
    handle.shutdown_and_wait().await;
}

#[tokio::test]
async fn observer_contract_authority_root_sse_preserves_data_and_heartbeat_bytes() {
    // Upstream follow-up: v9 no longer projects callosum; use the committed local fixture.
    let fixture = authority_fixture("root_sse");
    for payload in [
        fixture["payload"]["default"].clone(),
        fixture["payload"]["unknown"].clone(),
        fixture["payload"]["heartbeat"].clone(),
    ] {
        let expected = if payload.is_string() {
            payload.as_str().unwrap().as_bytes().to_vec()
        } else {
            format!("data: {}\n\n", serde_json::to_string(&payload).unwrap()).into_bytes()
        };
        let expected: &'static [u8] = Box::leak(expected.into_boxed_slice());
        let (_dir, handle, upstream) = start_bridge_with_sse(SseMode::Authority(expected)).await;
        let port = handle.port();
        let cap = capability_from(&handle);
        let response = raw_bridge_request(
            port,
            "GET",
            "/sse/events",
            Some(loopback_host(port)),
            Some(cap_cookie(&cap)),
            &[],
            b"",
        )
        .await;

        assert_eq!(response_status(&response), 200);
        assert_eq!(response_body(&response).as_bytes(), expected);
        let head = response_head(&response);
        assert!(head.contains("content-type: text/event-stream"));
        assert!(!head.contains("content-length"));
        assert!(!head.contains("transfer-encoding"));
        let request = upstream.await.unwrap();
        assert!(String::from_utf8_lossy(&request)
            .starts_with(&format!("{} {} HTTP/1.1\r\n", "GET", "/sse/events")));
        handle.shutdown_and_wait().await;
    }
}

#[tokio::test]
async fn journal_bridge_reuses_one_carrier_for_sequential_requests() {
    let (_dir, handle, mut server) = start_bridge_with_persistent_server().await;
    let port = handle.port();
    let cap = capability_from(&handle);

    let first_cap = cap.clone();
    let first = tokio::spawn(async move {
        raw_bridge_request(
            port,
            "GET",
            "/first",
            Some(loopback_host(port)),
            Some(cap_cookie(&first_cap)),
            &[],
            b"",
        )
        .await
    });
    let first_request = server.next_request().await;
    assert!(String::from_utf8_lossy(&first_request.bytes).starts_with("GET /first HTTP/1.1\r\n"));
    server.send_http(first_request.stream_id, "200 OK", b"first");
    let first_response = first.await.unwrap();
    assert_eq!(response_status(&first_response), 200);
    assert_eq!(response_body(&first_response), "first");

    let second_cap = cap.clone();
    let second = tokio::spawn(async move {
        raw_bridge_request(
            port,
            "GET",
            "/second",
            Some(loopback_host(port)),
            Some(cap_cookie(&second_cap)),
            &[],
            b"",
        )
        .await
    });
    let second_request = server.next_request().await;
    assert!(String::from_utf8_lossy(&second_request.bytes).starts_with("GET /second HTTP/1.1\r\n"));
    server.send_http(second_request.stream_id, "200 OK", b"second");
    let second_response = second.await.unwrap();
    assert_eq!(response_status(&second_response), 200);
    assert_eq!(response_body(&second_response), "second");

    assert_eq!(server.accepted_carriers(), 1);
    handle.shutdown_and_wait().await;
    server.abort();
}

#[tokio::test]
async fn journal_bridge_first_load_concurrent_requests_coalesce_one_carrier() {
    let (_dir, handle, mut server) = start_bridge_with_persistent_server().await;
    let port = handle.port();
    let cap = capability_from(&handle);

    let first_cap = cap.clone();
    let first = tokio::spawn(async move {
        raw_bridge_request(
            port,
            "GET",
            "/first-load-a",
            Some(loopback_host(port)),
            Some(cap_cookie(&first_cap)),
            &[],
            b"",
        )
        .await
    });
    let second_cap = cap.clone();
    let second = tokio::spawn(async move {
        raw_bridge_request(
            port,
            "GET",
            "/first-load-b",
            Some(loopback_host(port)),
            Some(cap_cookie(&second_cap)),
            &[],
            b"",
        )
        .await
    });

    let req_a = server.next_request().await;
    let req_b = server.next_request().await;
    assert_eq!(req_a.carrier_index, 1);
    assert_eq!(req_b.carrier_index, 1);
    let mut stream_ids = [req_a.stream_id, req_b.stream_id];
    stream_ids.sort();
    assert_eq!(stream_ids, [1, 3]);
    server.send_http(req_a.stream_id, "200 OK", b"a");
    server.send_http(req_b.stream_id, "200 OK", b"b");

    assert_eq!(response_status(&first.await.unwrap()), 200);
    assert_eq!(response_status(&second.await.unwrap()), 200);
    assert_eq!(server.accepted_carriers(), 1);

    handle.shutdown_and_wait().await;
    server.abort();
}

#[tokio::test]
async fn journal_bridge_two_handles_use_separate_caps_and_carriers() {
    let (_dir1, handle1, mut server1) = start_bridge_with_persistent_server().await;
    let (_dir2, handle2, mut server2) = start_bridge_with_persistent_server().await;
    let port1 = handle1.port();
    let port2 = handle2.port();
    let cap1 = capability_from(&handle1);
    let cap2 = capability_from(&handle2);
    assert_ne!(cap1, cap2);

    let cap1_for_request = cap1.clone();
    let one = tokio::spawn(async move {
        raw_bridge_request(
            port1,
            "GET",
            "/one",
            Some(loopback_host(port1)),
            Some(cap_cookie(&cap1_for_request)),
            &[],
            b"",
        )
        .await
    });
    let cap2_for_request = cap2.clone();
    let two = tokio::spawn(async move {
        raw_bridge_request(
            port2,
            "GET",
            "/two",
            Some(loopback_host(port2)),
            Some(cap_cookie(&cap2_for_request)),
            &[],
            b"",
        )
        .await
    });

    let req1 = server1.next_request().await;
    let req2 = server2.next_request().await;
    assert!(String::from_utf8_lossy(&req1.bytes).starts_with("GET /one HTTP/1.1\r\n"));
    assert!(String::from_utf8_lossy(&req2.bytes).starts_with("GET /two HTTP/1.1\r\n"));
    server1.send_http(req1.stream_id, "200 OK", b"one");
    server2.send_http(req2.stream_id, "200 OK", b"two");

    assert_eq!(response_body(&one.await.unwrap()), "one");
    assert_eq!(response_body(&two.await.unwrap()), "two");
    assert_eq!(server1.accepted_carriers(), 1);
    assert_eq!(server2.accepted_carriers(), 1);

    handle1.shutdown_and_wait().await;
    handle2.shutdown_and_wait().await;
    server1.abort();
    server2.abort();
}

#[tokio::test]
async fn journal_bridge_interleaves_streams_to_correct_clients_on_one_carrier() {
    let (_dir, handle, mut server) = start_bridge_with_persistent_server().await;
    let port = handle.port();
    let cap = capability_from(&handle);

    let first_cap = cap.clone();
    let first = tokio::spawn(async move {
        raw_bridge_request(
            port,
            "GET",
            "/first",
            Some(loopback_host(port)),
            Some(cap_cookie(&first_cap)),
            &[],
            b"",
        )
        .await
    });
    let second_cap = cap.clone();
    let second = tokio::spawn(async move {
        raw_bridge_request(
            port,
            "GET",
            "/second",
            Some(loopback_host(port)),
            Some(cap_cookie(&second_cap)),
            &[],
            b"",
        )
        .await
    });

    let req_a = server.next_request().await;
    let req_b = server.next_request().await;
    let text_a = String::from_utf8_lossy(&req_a.bytes);
    let (first_req, second_req) = if text_a.starts_with("GET /first ") {
        (req_a, req_b)
    } else {
        (req_b, req_a)
    };
    assert!(String::from_utf8_lossy(&first_req.bytes).starts_with("GET /first HTTP/1.1\r\n"));
    assert!(String::from_utf8_lossy(&second_req.bytes).starts_with("GET /second HTTP/1.1\r\n"));

    server.send_http(second_req.stream_id, "200 OK", b"second");
    server.send_http(first_req.stream_id, "200 OK", b"first");

    let first_response = first.await.unwrap();
    let second_response = second.await.unwrap();
    assert_eq!(response_body(&first_response), "first");
    assert_eq!(response_body(&second_response), "second");
    assert_eq!(server.accepted_carriers(), 1);

    handle.shutdown_and_wait().await;
    server.abort();
}

#[tokio::test]
async fn journal_bridge_reset_isolates_one_stream_on_shared_carrier() {
    let (_dir, handle, mut server) = start_bridge_with_persistent_server().await;
    let port = handle.port();
    let cap = capability_from(&handle);

    let reset_cap = cap.clone();
    let reset_client = tokio::spawn(async move {
        raw_bridge_request(
            port,
            "GET",
            "/reset-me",
            Some(loopback_host(port)),
            Some(cap_cookie(&reset_cap)),
            &[],
            b"",
        )
        .await
    });
    let ok_cap = cap.clone();
    let ok_client = tokio::spawn(async move {
        raw_bridge_request(
            port,
            "GET",
            "/still-ok",
            Some(loopback_host(port)),
            Some(cap_cookie(&ok_cap)),
            &[],
            b"",
        )
        .await
    });

    let req_a = server.next_request().await;
    let req_b = server.next_request().await;
    let text_a = String::from_utf8_lossy(&req_a.bytes);
    let (reset_req, ok_req) = if text_a.starts_with("GET /reset-me ") {
        (req_a, req_b)
    } else {
        (req_b, req_a)
    };
    assert!(String::from_utf8_lossy(&reset_req.bytes).starts_with("GET /reset-me HTTP/1.1\r\n"));
    assert!(String::from_utf8_lossy(&ok_req.bytes).starts_with("GET /still-ok HTTP/1.1\r\n"));

    server.reset_stream(reset_req.stream_id);
    server.send_http(ok_req.stream_id, "200 OK", b"survived");

    let reset_response = reset_client.await.unwrap();
    let ok_response = ok_client.await.unwrap();
    assert_eq!(response_status(&reset_response), 502);
    assert_eq!(response_status(&ok_response), 200);
    assert_eq!(response_body(&ok_response), "survived");
    assert_eq!(server.accepted_carriers(), 1);

    handle.shutdown_and_wait().await;
    server.abort();
}

#[tokio::test]
async fn journal_bridge_sse_does_not_block_second_get_on_same_carrier() {
    let (_dir, handle, mut server) = start_bridge_with_persistent_server().await;
    let port = handle.port();
    let cap = capability_from(&handle);

    let sse_cap = cap.clone();
    let sse = tokio::spawn(async move {
        raw_bridge_request(
            port,
            "GET",
            "/sse/events",
            Some(loopback_host(port)),
            Some(cap_cookie(&sse_cap)),
            &[],
            b"",
        )
        .await
    });
    let sse_request = server.next_request().await;
    assert!(String::from_utf8_lossy(&sse_request.bytes).starts_with("GET /sse/events HTTP/1.1\r\n"));
    server.send_sse_head(sse_request.stream_id);
    server.send_body(sse_request.stream_id, b"data: 1\n\n");

    let get_cap = cap.clone();
    let get = tokio::spawn(async move {
        raw_bridge_request(
            port,
            "GET",
            "/journal",
            Some(loopback_host(port)),
            Some(cap_cookie(&get_cap)),
            &[],
            b"",
        )
        .await
    });
    let get_request = server.next_request().await;
    assert!(String::from_utf8_lossy(&get_request.bytes).starts_with("GET /journal HTTP/1.1\r\n"));
    server.send_http(get_request.stream_id, "200 OK", b"ok while sse open");

    let get_response = tokio::time::timeout(std::time::Duration::from_millis(500), get)
        .await
        .expect("second GET should not wait for SSE to close")
        .unwrap();
    assert_eq!(response_status(&get_response), 200);
    assert_eq!(response_body(&get_response), "ok while sse open");

    server.send_body(sse_request.stream_id, b"data: 2\n\n");
    server.close_stream(sse_request.stream_id);
    let sse_response = tokio::time::timeout(std::time::Duration::from_secs(1), sse)
        .await
        .expect("SSE should close after upstream close")
        .unwrap();
    assert_eq!(response_status(&sse_response), 200);
    let sse_body = response_body(&sse_response);
    assert!(sse_body.contains("data: 1\n\n"));
    assert!(sse_body.contains("data: 2\n\n"));
    assert_eq!(server.accepted_carriers(), 1);

    handle.shutdown_and_wait().await;
    server.abort();
}

#[tokio::test]
async fn journal_bridge_shutdown_closes_active_carrier_and_streams() {
    let (_dir, handle, mut server) = start_bridge_with_persistent_server().await;
    let port = handle.port();
    let cap = capability_from(&handle);

    let mut local = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .unwrap();
    let request = format!(
        "GET /sse/events HTTP/1.1\r\nHost: {}\r\nCookie: {}\r\n\r\n",
        loopback_host(port),
        cap_cookie(&cap)
    );
    local.write_all(request.as_bytes()).await.unwrap();
    local.flush().await.unwrap();

    let sse_request = server.next_request().await;
    server.send_sse_head(sse_request.stream_id);
    server.send_body(sse_request.stream_id, b"data: one\n\n");

    let mut sse_response = Vec::new();
    let mut buf = [0u8; 256];
    while !response_text(&sse_response).contains("data: one\n\n") {
        let n = tokio::time::timeout(std::time::Duration::from_secs(1), local.read(&mut buf))
            .await
            .expect("SSE bytes should arrive before shutdown")
            .unwrap();
        assert!(n > 0, "SSE closed before first body item");
        sse_response.extend_from_slice(&buf[..n]);
    }

    handle.shutdown_and_wait().await;
    let mut tail = Vec::new();
    tokio::time::timeout(
        std::time::Duration::from_secs(1),
        local.read_to_end(&mut tail),
    )
    .await
    .expect("shutdown should close active SSE")
    .unwrap();
    sse_response.extend_from_slice(&tail);
    assert_eq!(response_status(&sse_response), 200);
    assert!(response_body(&sse_response).contains("data: one\n\n"));
    assert!(tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .is_err());
    server.abort();
}

#[tokio::test]
async fn journal_bridge_carrier_death_redials_without_replaying_failed_stream() {
    let (_dir, handle, mut server) = start_bridge_with_persistent_server().await;
    let port = handle.port();
    let cap = capability_from(&handle);

    let ok_cap = cap.clone();
    let ok = tokio::spawn(async move {
        raw_bridge_request(
            port,
            "GET",
            "/ok",
            Some(loopback_host(port)),
            Some(cap_cookie(&ok_cap)),
            &[],
            b"",
        )
        .await
    });
    let ok_request = server.next_request().await;
    assert_eq!(ok_request.carrier_index, 1);
    assert!(
        String::from_utf8_lossy(&ok_request.bytes).starts_with("GET /ok HTTP/1.1\r\n"),
        "got: {:?}",
        String::from_utf8_lossy(&ok_request.bytes)
    );
    server.send_http(ok_request.stream_id, "200 OK", b"ok");
    assert_eq!(response_body(&ok.await.unwrap()), "ok");

    let dying_cap = cap.clone();
    let dying = tokio::spawn(async move {
        raw_bridge_request(
            port,
            "GET",
            "/dies",
            Some(loopback_host(port)),
            Some(cap_cookie(&dying_cap)),
            &[],
            b"",
        )
        .await
    });
    let dying_request = server.next_request().await;
    assert_eq!(dying_request.carrier_index, 1);
    assert!(String::from_utf8_lossy(&dying_request.bytes).starts_with("GET /dies HTTP/1.1\r\n"));
    server.close_current_carrier();
    let dying_response = tokio::time::timeout(std::time::Duration::from_secs(1), dying)
        .await
        .expect("dead carrier should fail in-flight local request")
        .unwrap();
    assert_eq!(response_status(&dying_response), 502);

    let after_cap = cap.clone();
    let after = tokio::spawn(async move {
        raw_bridge_request(
            port,
            "GET",
            "/after",
            Some(loopback_host(port)),
            Some(cap_cookie(&after_cap)),
            &[],
            b"",
        )
        .await
    });
    let after_request = server.next_request().await;
    assert_eq!(after_request.carrier_index, 2);
    assert!(
        String::from_utf8_lossy(&after_request.bytes).starts_with("GET /after HTTP/1.1\r\n"),
        "after_request: {:?}",
        String::from_utf8_lossy(&after_request.bytes)
    );
    assert!(
        !String::from_utf8_lossy(&after_request.bytes).starts_with("GET /dies HTTP/1.1\r\n"),
        "failed in-flight request must not be replayed on the new carrier"
    );
    server.send_http(after_request.stream_id, "200 OK", b"after");
    assert_eq!(response_body(&after.await.unwrap()), "after");
    assert_eq!(server.accepted_carriers(), 2);

    handle.shutdown_and_wait().await;
    server.abort();
}

#[tokio::test]
async fn journal_bridge_binds_loopback_and_serves_on_reported_port() {
    let (_dir, handle, _accepts, upstream) = start_bridge_with_counting_upstream().await;
    let port = handle.port();
    let cap = capability_from(&handle);

    let response = raw_bridge_request(
        port,
        "GET",
        &format!("{}?cap={cap}", spl_core::bridge::BOOTSTRAP_ROUTE),
        Some(loopback_host(port)),
        None,
        &[],
        b"",
    )
    .await;

    assert_eq!(response_status(&response), 302);
    handle.shutdown_and_wait().await;
    upstream.abort();
}

#[tokio::test]
async fn journal_bridge_shutdown_frees_port() {
    let (_dir, handle, _accepts, upstream) = start_bridge_with_counting_upstream().await;
    let port = handle.port();

    handle.shutdown_and_wait().await;
    assert!(tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .is_err());
    upstream.abort();
}

#[tokio::test]
async fn journal_bridge_logs_redacted_failure_categories_only() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let closed_port = listener.local_addr().unwrap().port();
    drop(listener);
    let paired = paired_state(observer_credential(vec![0; 16], closed_port));
    let lines = Arc::new(Mutex::new(Vec::<String>::new()));
    let subscriber = CapturingSubscriber {
        lines: lines.clone(),
    };
    tracing::dispatcher::set_global_default(tracing::Dispatch::new(subscriber))
        .expect("install journal bridge log capture subscriber");
    let (_dir, state_path) = temp_state_path("redaction");
    let (jv, sync) = test_jv_and_sync(&state_path);
    let handle = start_test_bridge(&paired, state_path, jv, sync).await;
    let port = handle.port();
    let cap = capability_from(&handle);

    let _ = raw_bridge_request(
        port,
        "GET",
        "/secret/path?token=owner-secret",
        Some(loopback_host(port)),
        Some(cap_cookie("wrong-capability")),
        &[],
        b"body-secret",
    )
    .await;
    let _ = raw_bridge_request(
        port,
        "GET",
        "/journal?query=owner-secret",
        Some(loopback_host(port)),
        Some(cap_cookie(&cap)),
        &[],
        b"",
    )
    .await;

    handle.shutdown_and_wait().await;
    let logs = lines.lock().unwrap().join("\n");
    assert!(logs.contains("category=local_capability_reject"));
    assert!(logs.contains("reason=bad_capability"));
    assert!(logs.contains("category=upstream_unreachable"));
    assert!(logs.contains("code=io"));
    assert!(!logs.contains(&cap));
    assert!(!logs.contains("wrong-capability"));
    assert!(!logs.contains(observer_pl::CAP_COOKIE_NAME));
    assert!(!logs.contains("/secret/path"));
    assert!(!logs.contains("owner-secret"));
    assert!(!logs.contains("body-secret"));
}

/// A flow-control-enforcing peer, byte-identical in policy to the journal's
/// `convey/secure_listener/mux.py`: it advertises a 1 MiB recv window, **RESETs**
/// the stream if a DATA frame would overrun the un-granted window, and grants a
/// `WINDOW` frame once 50% is consumed. A client that blasted the whole body
/// up front (the old non-windowed path) would overrun and get RESET here; only a
/// correctly-paced [`WindowedUpload`] completes. Returns the assembled request.
async fn serve_one_with_flow_control(listener: TcpListener, acceptor: TlsAcceptor) -> Vec<u8> {
    let (tcp, _) = listener.accept().await.unwrap();
    let mut tls = acceptor.accept(tcp).await.unwrap();

    let mut decoder = FrameDecoder::new();
    let mut request = Vec::new();
    let mut stream_id = 1u32;
    let mut closed = false;
    let mut recv_credit: i64 = INITIAL_WINDOW as i64;
    let mut unacked: i64 = 0;
    let mut buf = [0u8; 16 * 1024];
    while !closed {
        let n = tls.read(&mut buf).await.unwrap();
        if n == 0 {
            break;
        }
        decoder.feed(&buf[..n]);
        for frame in decoder.drain().unwrap() {
            stream_id = frame.stream_id;
            if frame.flags & FLAG_DATA != 0 {
                let len = frame.payload.len() as i64;
                if len > recv_credit {
                    // Window overrun — exactly what the journal refuses. Prove the
                    // client never does this by RESETing if it ever happens.
                    let reset = Frame::new(stream_id, FLAG_RESET, vec![0x03]); // protocol error
                    tls.write_all(&reset.encode().unwrap()).await.unwrap();
                    tls.flush().await.unwrap();
                    return request; // request stays short → test assertion fails loudly
                }
                recv_credit -= len;
                unacked += len;
                request.extend_from_slice(&frame.payload);
                // Replenish at 50% consumed, granting back exactly what we drained.
                if unacked >= (INITIAL_WINDOW as i64) / 2 {
                    let grant = unacked as u32;
                    recv_credit += unacked;
                    unacked = 0;
                    let window = Frame::new(stream_id, FLAG_WINDOW, grant.to_be_bytes().to_vec());
                    tls.write_all(&window.encode().unwrap()).await.unwrap();
                    tls.flush().await.unwrap();
                }
            }
            if frame.flags & FLAG_CLOSE != 0 {
                closed = true;
            }
        }
    }

    let body = b"{\"status\":\"accepted\"}";
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
        body.len(),
        String::from_utf8_lossy(body)
    );
    let frame = Frame::new(stream_id, FLAG_DATA | FLAG_CLOSE, response.into_bytes());
    tls.write_all(&frame.encode().unwrap()).await.unwrap();
    tls.flush().await.unwrap();
    let _ = tls.shutdown().await;
    request
}

#[tokio::test]
async fn streams_multi_mib_body_under_window_flow_control() {
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let acceptor = TlsAcceptor::from(Arc::new(server_config(cert, key)));

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(serve_one_with_flow_control(listener, acceptor));

    // ~2.5 MiB body — well past the 1 MiB initial window, so the upload only
    // completes if the client paces to WINDOW grants (an encoded screen segment
    // is ~37.5 MB; this is the same path at test scale).
    let big_body = vec![0x7Cu8; INITIAL_WINDOW * 2 + INITIAL_WINDOW / 2 + 123];
    let config = Arc::new(pairing_config(&pin).unwrap());
    let response = request_once(
        config,
        "127.0.0.1",
        port,
        "POST",
        "/app/devices/ingest",
        &[(
            "Content-Type".to_string(),
            "application/octet-stream".to_string(),
        )],
        &big_body,
    )
    .await
    .expect("a >1 MiB body must stream to completion under flow control");

    assert_eq!(response.status, 200);
    assert_eq!(response.body_text(), "{\"status\":\"accepted\"}");

    // The server received the entire framed request, body intact and in order.
    let received = server.await.unwrap();
    assert!(
        received.len() > INITIAL_WINDOW * 2,
        "server should have received the whole multi-MiB request, got {} bytes",
        received.len()
    );
    let received_text = String::from_utf8_lossy(&received[..received.len().min(256)]);
    assert!(received_text.starts_with("POST /app/devices/ingest HTTP/1.1\r\n"));
    assert!(received.ends_with(&big_body));
}

#[tokio::test]
async fn wrong_pin_fails_the_handshake() {
    let (cert, key) = self_signed();
    let acceptor = TlsAcceptor::from(Arc::new(server_config(cert, key)));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    // Server task may error when the client aborts the handshake; ignore it.
    let _server = tokio::spawn(async move {
        if let Ok((tcp, _)) = listener.accept().await {
            let _ = acceptor.accept(tcp).await;
        }
    });

    // Pin a fingerprint that does not match the server cert.
    let wrong_pin = vec![0xFFu8; 16];
    let config = Arc::new(pairing_config(&wrong_pin).unwrap());
    let result = request_once(config, "127.0.0.1", port, "GET", "/healthz", &[], b"").await;
    assert!(result.is_err(), "a wrong CA-fp pin must fail the handshake");
}

#[tokio::test]
async fn reachable_lan_success_never_dials_relay() {
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let acceptor = TlsAcceptor::from(Arc::new(server_config(cert, key)));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(serve_empty_segments(listener, acceptor));
    let (origin, relay_accepts, relay_task) = spawn_counting_relay().await;
    let client = ObserverClient::new(
        observer_relay_credential(pin, port, origin, "old-token"),
        Arc::new(std::sync::atomic::AtomicBool::new(true)),
    )
    .unwrap();

    client.list_segments("20260729").await.unwrap();

    let _ = server.await.unwrap();
    assert_eq!(relay_accepts.load(Ordering::SeqCst), 0);
    relay_task.abort();
}

#[tokio::test]
async fn reachable_lan_rejection_never_dials_relay() {
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let acceptor = TlsAcceptor::from(Arc::new(server_config(cert, key)));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(serve_one_response(
        listener,
        acceptor,
        "503 Service Unavailable",
        b"{\"error\":\"busy\"}",
    ));
    let (origin, relay_accepts, relay_task) = spawn_counting_relay().await;
    let client = ObserverClient::new(
        observer_relay_credential(pin, port, origin, "old-token"),
        Arc::new(std::sync::atomic::AtomicBool::new(true)),
    )
    .unwrap();

    let err = client.list_segments("20260729").await.unwrap_err();

    assert!(matches!(
        err,
        pl_transport_win::client::RouteError::Transport(TransportError::Rejected {
            status: 503,
            ..
        })
    ));
    let _ = server.await.unwrap();
    assert_eq!(relay_accepts.load(Ordering::SeqCst), 0);
    relay_task.abort();
}

#[tokio::test]
async fn lan_only_no_endpoint_still_returns_no_endpoint() {
    let mut credential = observer_credential(vec![0; 16], 7657);
    credential.endpoints.clear();
    assert!(matches!(
        ObserverClient::new(
            credential,
            Arc::new(std::sync::atomic::AtomicBool::new(true))
        ),
        Err(TransportError::NoEndpoint)
    ));
}

#[tokio::test]
async fn transient_lan_fault_then_success_absorbed_before_relay() {
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let acceptor = TlsAcceptor::from(Arc::new(server_config(cert, key)));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(serve_drop_then_empty_segments(listener, acceptor));
    let (origin, relay_accepts, relay_task) = spawn_counting_relay().await;
    let client = ObserverClient::new(
        observer_relay_credential(pin, port, origin, "old-token"),
        Arc::new(std::sync::atomic::AtomicBool::new(true)),
    )
    .unwrap();

    client.list_segments("20260729").await.unwrap();

    let _ = server.await.unwrap();
    assert_eq!(relay_accepts.load(Ordering::SeqCst), 0);
    relay_task.abort();
}

struct ScriptedJournalServer {
    port: u16,
    pin: Vec<u8>,
    requests: Arc<Mutex<Vec<RecordedJournalRequest>>>,
    task: JoinHandle<()>,
}

#[derive(Debug, Clone)]
struct RecordedJournalRequest {
    method: String,
    path: String,
    body: Vec<u8>,
}

impl ScriptedJournalServer {
    fn abort(self) {
        self.task.abort();
    }
}

fn assert_journal_requests(
    server: &ScriptedJournalServer,
    method: &str,
    path: &str,
    minimum: usize,
) {
    let observed = server
        .requests
        .lock()
        .unwrap()
        .iter()
        .filter(|request| request.method == method && request.path == path)
        .count();
    assert!(
        observed >= minimum,
        "expected {minimum} completed {method} {path} requests, observed {observed}"
    );
}

fn parse_raw_http_request(bytes: &[u8]) -> (String, String, HashMap<String, String>, Vec<u8>) {
    let header_end = bytes
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .unwrap_or(bytes.len());
    let head_str = String::from_utf8_lossy(&bytes[..header_end]);
    let body = if header_end + 4 <= bytes.len() {
        bytes[header_end + 4..].to_vec()
    } else {
        Vec::new()
    };
    let mut lines = head_str.lines();
    let req_line = lines.next().unwrap_or("");
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("").to_string();
    let mut headers = HashMap::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    (method, path, headers, body)
}

fn format_http_response(status_code: u16, headers: &[(String, String)], body: &[u8]) -> Vec<u8> {
    let reason = match status_code {
        200 => "OK",
        302 => "Found",
        404 => "Not Found",
        409 => "Conflict",
        500 => "Internal Server Error",
        503 => "Service Unavailable",
        _ => "Status",
    };
    let mut out = format!(
        "HTTP/1.1 {status_code} {reason}\r\nContent-Length: {}\r\n",
        body.len()
    );
    let mut has_ct = false;
    for (k, v) in headers {
        if k.eq_ignore_ascii_case("content-type") {
            has_ct = true;
        }
        out.push_str(&format!("{k}: {v}\r\n"));
    }
    if !has_ct {
        out.push_str("Content-Type: application/json\r\n");
    }
    out.push_str("\r\n");
    let mut resp_bytes = out.into_bytes();
    resp_bytes.extend_from_slice(body);
    resp_bytes
}

async fn spawn_scripted_journal_server<F>(handler: F) -> ScriptedJournalServer
where
    F: Fn(&str, &str, &HashMap<String, String>, &[u8]) -> (u16, Vec<(String, String)>, Vec<u8>)
        + Send
        + Sync
        + 'static,
{
    let (cert, key) = self_signed();
    spawn_scripted_journal_server_with_cert(cert, key, handler).await
}

async fn spawn_scripted_journal_server_with_cert<F>(
    cert: CertificateDer<'static>,
    key: PrivateKeyDer<'static>,
    handler: F,
) -> ScriptedJournalServer
where
    F: Fn(&str, &str, &HashMap<String, String>, &[u8]) -> (u16, Vec<(String, String)>, Vec<u8>)
        + Send
        + Sync
        + 'static,
{
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let acceptor = TlsAcceptor::from(Arc::new(server_config(cert, key)));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let requests = Arc::new(Mutex::new(Vec::new()));
    let handler = Arc::new(handler);

    let requests_clone = requests.clone();
    let task = tokio::spawn(async move {
        loop {
            let Ok((tcp, _)) = listener.accept().await else {
                break;
            };
            let acceptor = acceptor.clone();
            let handler = handler.clone();
            let requests = requests_clone.clone();

            tokio::spawn(async move {
                let Ok(mut tls) = acceptor.accept(tcp).await else {
                    return;
                };
                let mut decoder = FrameDecoder::new();
                let mut stream_buffers: HashMap<u32, Vec<u8>> = HashMap::new();
                let mut buf = [0u8; 4096];

                loop {
                    let n = match tls.read(&mut buf).await {
                        Ok(0) => break,
                        Ok(n) => n,
                        Err(_) => break,
                    };
                    decoder.feed(&buf[..n]);

                    let Ok(frames) = decoder.drain() else {
                        break;
                    };

                    for frame in frames {
                        let stream_id = frame.stream_id;
                        if frame.flags & FLAG_DATA != 0 {
                            stream_buffers
                                .entry(stream_id)
                                .or_default()
                                .extend_from_slice(&frame.payload);
                        }
                        if frame.flags & FLAG_CLOSE != 0 {
                            let req_bytes = stream_buffers.remove(&stream_id).unwrap_or_default();
                            let (method, path, headers, body) = parse_raw_http_request(&req_bytes);
                            requests.lock().unwrap().push(RecordedJournalRequest {
                                method: method.clone(),
                                path: path.clone(),
                                body: body.clone(),
                            });

                            let (status, resp_headers, resp_body) =
                                handler(&method, &path, &headers, &body);
                            let resp_bytes =
                                format_http_response(status, &resp_headers, &resp_body);

                            let chunk_size = 16384;
                            let total_chunks = resp_bytes.len().div_ceil(chunk_size);
                            if total_chunks == 0 {
                                let resp_frame =
                                    Frame::new(stream_id, FLAG_DATA | FLAG_CLOSE, Vec::new());
                                if let Ok(encoded) = resp_frame.encode() {
                                    let _ = tls.write_all(&encoded).await;
                                    let _ = tls.flush().await;
                                }
                            } else {
                                for (i, chunk) in resp_bytes.chunks(chunk_size).enumerate() {
                                    let is_last = i + 1 == total_chunks;
                                    let flags = if is_last {
                                        FLAG_DATA | FLAG_CLOSE
                                    } else {
                                        FLAG_DATA
                                    };
                                    let resp_frame = Frame::new(stream_id, flags, chunk.to_vec());
                                    if let Ok(encoded) = resp_frame.encode() {
                                        if tls.write_all(&encoded).await.is_err() {
                                            break;
                                        }
                                    }
                                }
                                let _ = tls.flush().await;
                            }
                        }
                    }
                }
            });
        }
    });

    ScriptedJournalServer {
        port,
        pin,
        requests,
        task,
    }
}

fn epoch_to_rfc3339(ts: i64) -> String {
    let sec = (ts % 60) as u32;
    let rem = ts / 60;
    let min = (rem % 60) as u32;
    let rem = rem / 60;
    let hour = (rem % 24) as u32;
    let mut days = rem / 24;

    let mut year = 1970i32;
    loop {
        let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
        let days_in_year = if leap { 366 } else { 365 };
        if days < days_in_year {
            break;
        }
        days -= days_in_year;
        year += 1;
    }
    let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
    let month_days = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    let mut month = 1usize;
    for (m, &md) in month_days.iter().enumerate() {
        if days < md {
            month = m + 1;
            break;
        }
        days -= md;
    }
    let day = (days + 1) as u32;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{min:02}:{sec:02}Z")
}

fn mint_test_jwt_v2(instance_id: &str, exp: i64) -> String {
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use base64::Engine as _;
    let header = URL_SAFE_NO_PAD.encode(b"{\"alg\":\"none\",\"typ\":\"JWT\"}");
    let claims = serde_json::json!({
        "iss": "https://relay.test.solstone.app",
        "sub": format!("instance:{instance_id}"),
        "aud": "spl-relay",
        "scope": "session.dial",
        "ver": 2,
        "instance_id": instance_id,
        "iat": exp - 3600,
        "exp": exp,
        "jti": "jti-test-123"
    });
    let payload = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&claims).unwrap());
    format!("{header}.{payload}.testsig")
}

// The outer bound protects this full execution. Expiry is inconclusive, never
// transport success; the controller retains its unchanged production deadline.
async fn wait_for_post_connect(controller: &pl_transport_win::PostConnectController) {
    use pl_transport_win::test_completion::Outcome;
    tokio::time::timeout(
        // The access lane runs relay access and then the address refresh, each under its own deadline.
        pl_transport_win::post_connect::DEFAULT_POST_CONNECT_DEADLINE * 2 + Duration::from_secs(5),
        async {
            let mut attempt = controller.await_started_attempt().await;
            // The production controller admits one common follow-up, never a third pass.
            for _ in 0..2 {
                let token = attempt.token;
                assert_eq!(
                    attempt.wait().await,
                    (Outcome::Processed, Outcome::Processed),
                    "post-connect processing failed or was cancelled for {token:?}"
                );
                attempt = controller.capture_attempt().expect("retained pass receipt");
                if attempt.token == token {
                    return;
                }
            }
            panic!("post-connect burst did not quiesce after its admitted follow-up");
        },
    )
    .await
    .expect("inconclusive full execution: post-connect completion not received");
}

#[tokio::test]
async fn test_adapter_metadata_get_put_on_first_send() {
    let gets = Arc::new(AtomicUsize::new(0));
    let replies = gets.clone();
    let server = spawn_scripted_journal_server(move |method, path, _, _| match (method, path) {
        ("GET", "/app/network/api/clients/self") => {
            let body = serde_json::json!({
                "protocol_version": 1,
                "revision": replies.fetch_add(1, Ordering::SeqCst),
                "reported": null,
                "owner_label": "Alice's Studio",
                "display_label": "Studio PC",
                "updated_at": "2026-09-07T12:00:00Z",
                "journal": {
                    "name": "Alice's Journal",
                    "version": "1.0.0"
                }
            });
            (200, vec![], serde_json::to_vec(&body).unwrap())
        }
        ("PUT", "/app/network/api/clients/self") => {
            let body = serde_json::json!({
                "protocol_version": 1,
                "revision": 1,
                "reported": null,
                "owner_label": null,
                "display_label": "Device",
                "updated_at": null,
                "journal": {"name":null,"version":"1.0.0"}
            });
            (200, vec![], serde_json::to_vec(&body).unwrap())
        }
        _ => (404, vec![], b"{\"error\":\"not found\"}".to_vec()),
    })
    .await;

    let cred = observer_credential(server.pin.clone(), server.port);
    let (_dir, state_path) = temp_state_path("meta-first-send");
    let paired = paired_state(cred.clone());
    paired.save(&state_path).unwrap();

    let client = ObserverClient::new(
        cred.clone(),
        Arc::new(std::sync::atomic::AtomicBool::new(true)),
    )
    .unwrap();
    let slot = pl_transport_win::client::ClientSlot::new(Arc::new(client));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let samples = Arc::new(AtomicUsize::new(0));
    let reads = samples.clone();
    let facts = Arc::new(move || {
        reads.fetch_add(1, Ordering::SeqCst);
        let name = match gets.load(Ordering::SeqCst) {
            1 => "Studio PC",
            2 => "Renamed PC",
            _ => "Before reply",
        };
        pl_transport_win::device_metadata::RawDeviceFacts {
            name: Some(name.into()),
            platform: Some("windows".into()),
            device_type: None,
            app_id: Some("app.solstone.windows".into()),
            app_version: Some("2.0.0".into()),
        }
    });

    let controller = Arc::new(pl_transport_win::post_connect::PostConnectController::new(
        slot,
        Some(state_path.clone()),
        None,
        sync,
        facts,
    ));

    controller.begin_session(&cred);
    controller.trigger();

    let first = controller.capture_attempt().unwrap().token;
    // On this single-threaded runtime the first jobs cannot run until we yield.
    controller.trigger();
    controller.trigger();
    wait_for_post_connect(&controller).await;
    assert_ne!(controller.capture_attempt().unwrap().token, first);
    assert_eq!(
        controller
            .last_published_metadata()
            .unwrap()
            .name
            .as_deref(),
        Some("Renamed PC")
    );

    let requests = server.requests.lock().unwrap().clone();
    let count_gets = |path: &str| {
        requests
            .iter()
            .filter(|r| r.method == "GET" && r.path == path)
            .count()
    };
    assert_eq!(count_gets("/app/network/api/clients/self"), 2);
    assert_eq!(count_gets("/app/network/api/relay/access"), 2);
    let puts: Vec<serde_json::Value> = requests
        .iter()
        .filter(|r| r.method == "PUT" && r.path == "/app/network/api/clients/self")
        .map(|r| serde_json::from_slice(&r.body).unwrap())
        .collect();
    assert_eq!(puts.len(), 2);
    assert_eq!(puts[1]["expected_revision"], 1);
    assert_eq!(puts[1]["reported"]["name"], "Renamed PC");
    let put_json = &puts[0];
    assert_eq!(put_json["protocol_version"], 1);
    assert_eq!(put_json["expected_revision"], 0);
    assert_eq!(put_json["reported"]["name"], "Studio PC");
    assert_eq!(put_json["reported"]["platform"], "windows");
    assert!(put_json["reported"]["device_type"].is_null());
    assert_eq!(put_json["reported"]["app_id"], "app.solstone.windows");
    assert_eq!(put_json["reported"]["app_version"], "2.0.0");
    assert!(put_json.get("owner_label").is_none());
    assert!(put_json.get("display_label").is_none());
    assert!(put_json.get("journal").is_none());

    assert_eq!(samples.load(Ordering::SeqCst), 2, "one sample per GET");
    server.abort();
}

#[tokio::test]
async fn test_adapter_metadata_keeps_prior_publication_when_relay_is_retired() {
    let server = spawn_scripted_journal_server(|method, path, _, _| match (method, path) {
        ("GET", "/app/network/api/clients/self") => {
            let body = serde_json::json!({
                "protocol_version": 1,
                "revision": 0,
                "reported": null,
                "owner_label": "Owner",
                "display_label": "Device",
                "updated_at": null,
                "journal": { "name": "Journal", "version": "1.0.0" }
            });
            (200, vec![], serde_json::to_vec(&body).unwrap())
        }
        ("PUT", "/app/network/api/clients/self") => {
            let body = serde_json::json!({
                "protocol_version": 1,
                "revision": 1,
                "reported": null,
                "owner_label": null,
                "display_label": "Device",
                "updated_at": null,
                "journal": { "name": null, "version": "1.0.0" }
            });
            (200, vec![], serde_json::to_vec(&body).unwrap())
        }
        _ => (404, vec![], b"{}".to_vec()),
    })
    .await;
    let mut credential = observer_credential(server.pin.clone(), server.port);
    let expiry = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
        + 3_600;
    credential.relay_origin = Some("http://127.0.0.1:1".into());
    credential.device_token = Some(mint_test_jwt_v2(&credential.instance_id, expiry));
    credential.device_token_expires_at = Some(expiry);
    let (_dir, state_path) = temp_state_path("metadata-retired-preserves-prior");
    paired_state(credential.clone()).save(&state_path).unwrap();
    let slot = pl_transport_win::client::ClientSlot::new(Arc::new(
        ObserverClient::new(
            credential.clone(),
            Arc::new(std::sync::atomic::AtomicBool::new(true)),
        )
        .unwrap(),
    ));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let facts = Arc::new(|| pl_transport_win::device_metadata::RawDeviceFacts {
        name: Some("Device".into()),
        platform: Some("windows".into()),
        device_type: None,
        app_id: Some("app.solstone.windows".into()),
        app_version: Some("2.0.0".into()),
    });
    let controller = Arc::new(pl_transport_win::post_connect::PostConnectController::new(
        slot.clone(),
        Some(state_path.clone()),
        None,
        sync,
        facts,
    ));
    let session = controller.begin_session(&credential);
    controller.trigger();
    wait_for_post_connect(&controller).await;
    assert!(controller.last_published_metadata().is_some());
    let published = controller.last_published_metadata();

    // The follow-up uses the same production controller, but its direct peer is
    // gone and its lifecycle fence prevents a relay fallback.
    server.abort();
    slot.retire();
    controller.mark_session_disconnected(session);
    controller.note_connected(session);
    let error = slot.load().get_clients_self().await.unwrap_err();
    assert!(
        matches!(error, TransportError::RelayRetired),
        "retired fence yielded {error:?}"
    );
    let attempt = controller
        .capture_attempt()
        .expect("retired follow-up pass");
    let (metadata, access) = tokio::time::timeout(Duration::from_secs(20), attempt.wait())
        .await
        .expect("inconclusive retired-pass execution");
    assert_ne!(
        metadata,
        pl_transport_win::test_completion::Outcome::Processed
    );
    assert_ne!(
        access,
        pl_transport_win::test_completion::Outcome::Processed
    );
    assert_eq!(controller.last_published_metadata(), published);
}

#[tokio::test]
async fn test_adapter_metadata_version_fallback_preserves_journal_name() {
    let server = spawn_scripted_journal_server(|method, path, _, _| match (method, path) {
        ("GET", "/app/network/api/clients/self") => (404, vec![], b"{}".to_vec()),
        ("GET", "/api/system/status") => {
            let body = serde_json::json!({ "version": { "current": "9.9.9" } });
            (200, vec![], serde_json::to_vec(&body).unwrap())
        }
        ("PUT", "/app/network/api/clients/self") => {
            let body = serde_json::json!({
                "protocol_version": 1,
                "revision": 1,
                "reported": null,
                "owner_label": null,
                "display_label": "Device",
                "updated_at": null,
                "journal": { "name": "Home Journal", "version": "9.9.9" }
            });
            (200, vec![], serde_json::to_vec(&body).unwrap())
        }
        _ => (404, vec![], b"{\"error\":\"not found\"}".to_vec()),
    })
    .await;

    let cred = observer_credential(server.pin.clone(), server.port);
    let (_dir, state_path) = temp_state_path("metadata-version-fallback");
    let paired = paired_state(cred.clone());
    paired.save(&state_path).unwrap();
    let jv_path = state_path.with_file_name("journal-version.json");
    let journal_version = Arc::new(pl_transport_win::JournalVersionController::new(
        jv_path.clone(),
    ));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let mut cfg = service_config(state_path.clone());
    cfg.journal_version = journal_version.clone();
    let access = CredentialAccess::bind(&paired, &cfg, sync.clone(), None).unwrap();
    journal_version.publish_journal_metadata(
        Some("Home Journal"),
        Some("1.0.0"),
        journal_version.current_token(),
        &sync,
    );
    let controller = access.post_connect();
    controller.trigger();

    wait_for_post_connect(&controller).await;
    assert_journal_requests(&server, "GET", "/api/system/status", 1);
    let persisted = std::fs::read_to_string(&jv_path).unwrap_or_default();
    assert!(
        persisted.contains("\"version\": \"9.9.9\"")
            && persisted.contains("\"journal_name\": \"Home Journal\"")
    );

    server.abort();
}

#[tokio::test]
async fn test_adapter_malformed_put_keeps_validated_get_journal_cache() {
    let server = spawn_scripted_journal_server(|method, path, _, _| match (method, path) {
        ("GET", "/app/network/api/clients/self") => {
            let body = serde_json::json!({
                "protocol_version": 1,
                "revision": 0,
                "reported": null,
                "owner_label": null,
                "display_label": "Device",
                "updated_at": null,
                "journal": { "name": "Home Journal", "version": "1.0.0" }
            });
            (200, vec![], serde_json::to_vec(&body).unwrap())
        }
        ("PUT", "/app/network/api/clients/self") => (
            200,
            vec![],
            b"{\"protocol_version\":1,\"revision\":1}".to_vec(),
        ),
        _ => (404, vec![], b"{\"error\":\"not found\"}".to_vec()),
    })
    .await;

    let cred = observer_credential(server.pin.clone(), server.port);
    let (_dir, state_path) = temp_state_path("metadata-malformed-put");
    let paired = paired_state(cred.clone());
    paired.save(&state_path).unwrap();
    let jv_path = state_path.with_file_name("journal-version.json");
    let journal_version = Arc::new(pl_transport_win::JournalVersionController::new(
        jv_path.clone(),
    ));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let mut cfg = service_config(state_path.clone());
    cfg.journal_version = journal_version;
    let access = CredentialAccess::bind(&paired, &cfg, sync, None).unwrap();
    let controller = access.post_connect();
    controller.trigger();

    wait_for_post_connect(&controller).await;
    assert_journal_requests(&server, "PUT", "/app/network/api/clients/self", 1);
    let persisted = std::fs::read_to_string(&jv_path).unwrap_or_default();
    assert!(
        persisted.contains("\"version\": \"1.0.0\"")
            && persisted.contains("\"journal_name\": \"Home Journal\"")
    );
    assert!(controller.last_published_metadata().is_none());

    server.abort();
}

#[tokio::test]
async fn test_adapter_clients_self_404_no_put() {
    let server = spawn_scripted_journal_server(|method, path, _, _| match (method, path) {
        ("GET", "/app/network/api/clients/self") => {
            (404, vec![], b"{\"error\":\"not found\"}".to_vec())
        }
        ("PUT", "/app/network/api/clients/self") => (
            200,
            vec![],
            b"{\"protocol_version\":1,\"revision\":1}".to_vec(),
        ),
        _ => (404, vec![], b"{\"error\":\"not found\"}".to_vec()),
    })
    .await;

    let cred = observer_credential(server.pin.clone(), server.port);
    let (_dir, state_path) = temp_state_path("meta-404");
    let paired = paired_state(cred.clone());
    paired.save(&state_path).unwrap();

    let client = ObserverClient::new(
        cred.clone(),
        Arc::new(std::sync::atomic::AtomicBool::new(true)),
    )
    .unwrap();
    let slot = pl_transport_win::client::ClientSlot::new(Arc::new(client));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let facts = Arc::new(|| pl_transport_win::device_metadata::RawDeviceFacts {
        name: Some("Test PC".into()),
        platform: Some("windows".into()),
        device_type: None,
        app_id: Some("app.solstone.windows".into()),
        app_version: Some("2.0.0".into()),
    });

    let controller = Arc::new(pl_transport_win::post_connect::PostConnectController::new(
        slot,
        Some(state_path.clone()),
        None,
        sync,
        facts,
    ));

    controller.begin_session(&cred);
    controller.trigger();

    wait_for_post_connect(&controller).await;
    assert_journal_requests(&server, "GET", "/app/network/api/clients/self", 1);

    let requests = server.requests.lock().unwrap().clone();
    let gets = requests
        .iter()
        .filter(|r| r.method == "GET" && r.path == "/app/network/api/clients/self")
        .count();
    let puts = requests
        .iter()
        .filter(|r| r.method == "PUT" && r.path == "/app/network/api/clients/self")
        .count();

    assert_eq!(gets, 1);
    assert_eq!(puts, 0, "no PUT should be sent when GET returns 404");
    assert!(controller.last_published_metadata().is_none());

    server.abort();
}

#[tokio::test]
async fn test_adapter_3xx_redirect_on_get_clients_self_and_get_relay_access() {
    let server = spawn_scripted_journal_server(|method, path, _, _| match (method, path) {
        ("GET", "/app/network/api/clients/self") => (
            302,
            vec![(
                "location".into(),
                "http://192.168.1.99:9999/off-channel".into(),
            )],
            b"".to_vec(),
        ),
        ("GET", "/app/network/api/relay/access") => (
            302,
            vec![(
                "location".into(),
                "http://192.168.1.99:9999/off-channel".into(),
            )],
            b"".to_vec(),
        ),
        _ => (404, vec![], b"{\"error\":\"not found\"}".to_vec()),
    })
    .await;

    let cred = observer_credential(server.pin.clone(), server.port);
    let client =
        ObserverClient::new(cred, Arc::new(std::sync::atomic::AtomicBool::new(true))).unwrap();

    let meta_res = client.get_clients_self().await.unwrap();
    assert_eq!(meta_res.status, 302);

    let relay_res = client.get_relay_access().await.unwrap();
    assert_eq!(relay_res.status, 302);

    let requests = server.requests.lock().unwrap().clone();
    assert_eq!(
        requests.len(),
        2,
        "exactly two requests sent, no redirect followed"
    );
    assert_eq!(requests[0].path, "/app/network/api/clients/self");
    assert_eq!(requests[1].path, "/app/network/api/relay/access");

    server.abort();
}

#[tokio::test]
async fn test_adapter_metadata_409_conflict_retry() {
    check_metadata_conflict(false).await;
    check_metadata_conflict(true).await;
}

async fn check_metadata_conflict(repeat_conflict: bool) {
    let put_attempts = Arc::new(AtomicUsize::new(0));
    let get_attempts = Arc::new(AtomicUsize::new(0));
    let pa = put_attempts.clone();
    let ga = get_attempts.clone();

    let server = spawn_scripted_journal_server(move |method, path, _, _| match (method, path) {
        ("GET", "/app/network/api/clients/self") => {
            let g = ga.fetch_add(1, Ordering::SeqCst);
            let rev = if g == 0 { 5 } else { 6 };
            let body = serde_json::json!({
                "protocol_version": 1,
                "revision": rev,
                "reported": null,
                "owner_label": "Owner",
                "display_label": "Display",
                "updated_at": "2026-09-07T12:00:00Z",
                "journal": { "name": "J", "version": "1.0.0" }
            });
            (200, vec![], serde_json::to_vec(&body).unwrap())
        }
        ("PUT", "/app/network/api/clients/self") => {
            let p = pa.fetch_add(1, Ordering::SeqCst);
            if p == 0 || repeat_conflict {
                (409, vec![], b"{\"error\":\"conflict\"}".to_vec())
            } else {
                let body = serde_json::json!({
                    "protocol_version": 1,
                    "revision": 7,
                    "reported": null,
                    "owner_label": null,
                    "display_label": "Device",
                    "updated_at": null,
                    "journal": {"name":null,"version":"1.0.0"}
                });
                (200, vec![], serde_json::to_vec(&body).unwrap())
            }
        }
        _ => (404, vec![], b"{\"error\":\"not found\"}".to_vec()),
    })
    .await;

    let cred = observer_credential(server.pin.clone(), server.port);
    let (_dir, state_path) = temp_state_path("meta-409");
    let paired = paired_state(cred.clone());
    paired.save(&state_path).unwrap();

    let client = ObserverClient::new(
        cred.clone(),
        Arc::new(std::sync::atomic::AtomicBool::new(true)),
    )
    .unwrap();
    let slot = pl_transport_win::client::ClientSlot::new(Arc::new(client));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let facts = Arc::new(move || pl_transport_win::device_metadata::RawDeviceFacts {
        name: Some(format!("PC {}", get_attempts.load(Ordering::SeqCst))),
        platform: Some("windows".into()),
        device_type: None,
        app_id: Some("app.solstone.windows".into()),
        app_version: Some("2.0.0".into()),
    });

    let controller = Arc::new(pl_transport_win::post_connect::PostConnectController::new(
        slot,
        Some(state_path.clone()),
        None,
        sync,
        facts,
    ));

    controller.begin_session(&cred);
    controller.trigger();

    wait_for_post_connect(&controller).await;
    assert_eq!(
        controller.last_published_metadata().is_some(),
        !repeat_conflict
    );

    let requests = server.requests.lock().unwrap().clone();
    assert_eq!(
        requests
            .iter()
            .filter(|r| r.method == "GET" && r.path == "/app/network/api/clients/self")
            .count(),
        2
    );
    let puts: Vec<_> = requests
        .iter()
        .filter(|r| r.method == "PUT" && r.path == "/app/network/api/clients/self")
        .collect();
    assert_eq!(
        puts.len(),
        2,
        "exactly two PUTs (one initial + one 409 retry)"
    );

    let first_put: serde_json::Value = serde_json::from_slice(&puts[0].body).unwrap();
    assert_eq!(first_put["expected_revision"], 5);
    assert_eq!(first_put["reported"]["name"], "PC 1");

    let second_put: serde_json::Value = serde_json::from_slice(&puts[1].body).unwrap();
    assert_eq!(second_put["expected_revision"], 6);
    assert_eq!(second_put["reported"]["name"], "PC 2");

    server.abort();
}

#[tokio::test]
async fn test_adapter_corrupt_json_get_no_put() {
    let server = spawn_scripted_journal_server(|method, path, _, _| match (method, path) {
        ("GET", "/app/network/api/clients/self") => {
            (200, vec![], b"{\"not\": \"metadata\"}".to_vec())
        }
        ("PUT", "/app/network/api/clients/self") => (
            200,
            vec![],
            b"{\"protocol_version\":1,\"revision\":1}".to_vec(),
        ),
        _ => (404, vec![], b"{\"error\":\"not found\"}".to_vec()),
    })
    .await;

    let cred = observer_credential(server.pin.clone(), server.port);
    let (_dir, state_path) = temp_state_path("meta-corrupt-json");
    let paired = paired_state(cred.clone());
    paired.save(&state_path).unwrap();

    let client = ObserverClient::new(
        cred.clone(),
        Arc::new(std::sync::atomic::AtomicBool::new(true)),
    )
    .unwrap();
    let slot = pl_transport_win::client::ClientSlot::new(Arc::new(client));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let facts = Arc::new(|| pl_transport_win::device_metadata::RawDeviceFacts {
        name: Some("Test PC".into()),
        platform: Some("windows".into()),
        device_type: None,
        app_id: Some("app.solstone.windows".into()),
        app_version: Some("2.0.0".into()),
    });

    let controller = Arc::new(pl_transport_win::post_connect::PostConnectController::new(
        slot,
        Some(state_path.clone()),
        None,
        sync,
        facts,
    ));

    controller.begin_session(&cred);
    controller.trigger();

    wait_for_post_connect(&controller).await;
    assert_journal_requests(&server, "GET", "/app/network/api/clients/self", 1);

    let requests = server.requests.lock().unwrap().clone();
    let gets = requests
        .iter()
        .filter(|r| r.method == "GET" && r.path == "/app/network/api/clients/self")
        .count();
    let puts = requests
        .iter()
        .filter(|r| r.method == "PUT" && r.path == "/app/network/api/clients/self")
        .count();

    assert_eq!(gets, 1);
    assert_eq!(
        puts, 0,
        "no PUT should be sent when GET response is corrupt JSON"
    );
    assert!(controller.last_published_metadata().is_none());

    server.abort();
}

#[tokio::test]
async fn test_adapter_oversize_response_body_rejected() {
    let server = spawn_scripted_journal_server(|method, path, _, _| match (method, path) {
        ("GET", "/app/network/api/clients/self") => {
            let oversize_body = vec![b'x'; 65 * 1024 + 1];
            (200, vec![], oversize_body)
        }
        _ => (404, vec![], b"{\"error\":\"not found\"}".to_vec()),
    })
    .await;

    let cred = observer_credential(server.pin.clone(), server.port);
    let client =
        ObserverClient::new(cred, Arc::new(std::sync::atomic::AtomicBool::new(true))).unwrap();

    let err = client.get_clients_self().await.unwrap_err();
    assert!(matches!(
        err,
        TransportError::Mux(spl_core::mux::MuxError::CapExceeded)
    ));

    server.abort();
}

#[tokio::test]
async fn test_adapter_relay_access_ready() {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let valid_jwt = mint_test_jwt_v2("inst-test-123", now + 3600);
    let valid_jwt_clone = valid_jwt.clone();

    let server = spawn_scripted_journal_server(move |method, path, _, _| match (method, path) {
        ("GET", "/app/network/api/relay/access") => {
            let body = serde_json::json!({
                "status": "ready",
                "protocol_version": 2,
                "relay_origin": "https://relay.test.solstone.app",
                "instance_id": "inst-test-123",
                "device_token": valid_jwt_clone,
                "expires_at": epoch_to_rfc3339(now + 3600)
            });
            (200, vec![], serde_json::to_vec(&body).unwrap())
        }
        _ => (404, vec![], b"{\"error\":\"not found\"}".to_vec()),
    })
    .await;

    let mut cred = observer_credential(server.pin.clone(), server.port);
    cred.instance_id = "inst-test-123".into();
    cred.relay_origin = None;
    cred.device_token = None;
    cred.device_token_expires_at = None;

    let (_dir, state_path) = temp_state_path("relay-ready");
    let paired = paired_state(cred.clone());
    paired.save(&state_path).unwrap();

    let client = ObserverClient::new(
        cred.clone(),
        Arc::new(std::sync::atomic::AtomicBool::new(true)),
    )
    .unwrap()
    .with_state_path(state_path.clone());
    let slot = pl_transport_win::client::ClientSlot::new(Arc::new(client));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let facts = Arc::new(pl_transport_win::device_metadata::RawDeviceFacts::default);

    let controller = Arc::new(pl_transport_win::post_connect::PostConnectController::new(
        slot.clone(),
        Some(state_path.clone()),
        None,
        sync,
        facts,
    ));

    controller.begin_session(&cred);
    controller.trigger();

    wait_for_post_connect(&controller).await;
    assert!(slot.load().credential().relay_origin.is_some());

    let loaded = PairedState::load(&state_path).unwrap();
    assert_eq!(loaded.access_mutation_generation, 1);
    let disk_cred = loaded.credential.unwrap();
    assert_eq!(
        disk_cred.relay_origin.as_deref(),
        Some("https://relay.test.solstone.app")
    );
    assert_eq!(disk_cred.device_token.as_deref(), Some(valid_jwt.as_str()));

    let active_cred = slot.load().credential().clone();
    assert_eq!(
        active_cred.relay_origin.as_deref(),
        Some("https://relay.test.solstone.app")
    );
    assert_eq!(
        active_cred.device_token.as_deref(),
        Some(valid_jwt.as_str())
    );

    let endpoints_requests = server
        .requests
        .lock()
        .unwrap()
        .iter()
        .filter(|r| r.method == "GET" && r.path == "/app/network/local-endpoints")
        .count();
    assert_eq!(endpoints_requests, 0);

    server.abort();
}

#[tokio::test]
async fn test_adapter_relay_access_404_503_and_not_configured() {
    let mode = Arc::new(AtomicUsize::new(0)); // 0 = 404, 1 = 503, 2 = not_configured
    let mode_clone = mode.clone();

    let server = spawn_scripted_journal_server(move |method, path, _, _| match (method, path) {
        ("GET", "/app/network/api/relay/access") => match mode_clone.load(Ordering::SeqCst) {
            0 => (404, vec![], b"{\"error\":\"not found\"}".to_vec()),
            1 => (503, vec![], b"{\"error\":\"unavailable\"}".to_vec()),
            _ => {
                let body = serde_json::json!({
                    "status": "not_configured",
                    "protocol_version": 2
                });
                (200, vec![], serde_json::to_vec(&body).unwrap())
            }
        },
        _ => (404, vec![], b"{\"error\":\"not found\"}".to_vec()),
    })
    .await;

    let mut cred = observer_credential(server.pin.clone(), server.port);
    cred.instance_id = "inst-test-123".into();
    cred.relay_origin = Some("https://relay.cached.app".into());
    cred.device_token = Some("cached-token".into());
    cred.device_token_expires_at = Some(1800000000);

    let (_dir, state_path) = temp_state_path("relay-not-config");
    let paired = paired_state(cred.clone());
    paired.save(&state_path).unwrap();

    let client = ObserverClient::new(
        cred.clone(),
        Arc::new(std::sync::atomic::AtomicBool::new(true)),
    )
    .unwrap()
    .with_state_path(state_path.clone());
    let slot = pl_transport_win::client::ClientSlot::new(Arc::new(client));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let facts = Arc::new(pl_transport_win::device_metadata::RawDeviceFacts::default);

    let controller = Arc::new(pl_transport_win::post_connect::PostConnectController::new(
        slot.clone(),
        Some(state_path.clone()),
        None,
        sync,
        facts,
    ));

    let session = controller.begin_session(&cred);

    // 1. 404 response preserves cached credentials
    mode.store(0, Ordering::SeqCst);
    controller.trigger();
    wait_for_post_connect(&controller).await;
    assert_journal_requests(&server, "GET", "/app/network/api/relay/access", 1);
    assert_eq!(
        slot.load().credential().relay_origin.as_deref(),
        Some("https://relay.cached.app")
    );
    assert_eq!(
        PairedState::load(&state_path)
            .unwrap()
            .credential
            .unwrap()
            .relay_origin
            .as_deref(),
        Some("https://relay.cached.app")
    );

    // 2. A new connection epoch starts the next bounded burst. Its 503
    // response preserves cached credentials.
    mode.store(1, Ordering::SeqCst);
    controller.mark_session_disconnected(session);
    controller.note_connected(session);
    wait_for_post_connect(&controller).await;
    assert_journal_requests(&server, "GET", "/app/network/api/relay/access", 2);
    assert_eq!(
        slot.load().credential().relay_origin.as_deref(),
        Some("https://relay.cached.app")
    );
    assert_eq!(
        PairedState::load(&state_path)
            .unwrap()
            .credential
            .unwrap()
            .relay_origin
            .as_deref(),
        Some("https://relay.cached.app")
    );

    // 3. The next successful dial has another epoch and may start its one
    // bounded burst; not_configured clears cached credentials in live slot and on disk.
    mode.store(2, Ordering::SeqCst);
    controller.mark_session_disconnected(session);
    controller.note_connected(session);
    wait_for_post_connect(&controller).await;
    let disk_cleared = PairedState::load(&state_path)
        .ok()
        .and_then(|state| state.credential)
        .is_some_and(|credential| {
            credential.relay_origin.is_none() && credential.device_token.is_none()
        });
    assert!(slot.load().credential().relay_origin.is_none() && disk_cleared);

    assert!(slot.load().credential().relay_origin.is_none());
    assert!(slot.load().credential().device_token.is_none());
    assert!(PairedState::load(&state_path)
        .unwrap()
        .credential
        .unwrap()
        .relay_origin
        .is_none());
    assert!(PairedState::load(&state_path)
        .unwrap()
        .credential
        .unwrap()
        .device_token
        .is_none());

    server.abort();
}

#[tokio::test]
async fn test_adapter_unchanged_snapshot_no_second_put() {
    let put_count = Arc::new(AtomicUsize::new(0));
    let pc = put_count.clone();

    let server = spawn_scripted_journal_server(move |method, path, _, _| match (method, path) {
        ("GET", "/app/network/api/clients/self") => {
            let count = pc.load(Ordering::SeqCst);
            let reported = if count == 0 {
                serde_json::Value::Null
            } else {
                serde_json::json!({
                    "name": "Studio PC",
                    "platform": "windows",
                    "device_type": null,
                    "app_id": "app.solstone.windows",
                    "app_version": "2.0.0"
                })
            };
            let body = serde_json::json!({
                "protocol_version": 1,
                "revision": count as u64,
                "reported": reported,
                "owner_label": "Owner",
                "display_label": "Display",
                "updated_at": "2026-09-07T12:00:00Z",
                "journal": { "name": "J", "version": "1.0.0" }
            });
            (200, vec![], serde_json::to_vec(&body).unwrap())
        }
        ("PUT", "/app/network/api/clients/self") => {
            let prev = pc.fetch_add(1, Ordering::SeqCst);
            let body = serde_json::json!({
                "protocol_version": 1,
                "revision": (prev + 1) as u64,
                "reported": null,
                "owner_label": null,
                "display_label": "Device",
                "updated_at": null,
                "journal": {"name":null,"version":"1.0.0"}
            });
            (200, vec![], serde_json::to_vec(&body).unwrap())
        }
        _ => (404, vec![], b"{\"error\":\"not found\"}".to_vec()),
    })
    .await;

    let cred = observer_credential(server.pin.clone(), server.port);
    let (_dir, state_path) = temp_state_path("meta-unchanged-noop");
    let paired = paired_state(cred.clone());
    paired.save(&state_path).unwrap();

    let client = ObserverClient::new(
        cred.clone(),
        Arc::new(std::sync::atomic::AtomicBool::new(true)),
    )
    .unwrap();
    let slot = pl_transport_win::client::ClientSlot::new(Arc::new(client));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let facts = Arc::new(|| pl_transport_win::device_metadata::RawDeviceFacts {
        name: Some("Studio PC".into()),
        platform: Some("windows".into()),
        device_type: None,
        app_id: Some("app.solstone.windows".into()),
        app_version: Some("2.0.0".into()),
    });

    let controller = Arc::new(pl_transport_win::post_connect::PostConnectController::new(
        slot,
        Some(state_path.clone()),
        None,
        sync,
        facts,
    ));

    controller.begin_session(&cred);

    // 1st trigger sends PUT
    controller.trigger();
    wait_for_post_connect(&controller).await;
    assert!(controller.last_published_metadata().is_some());

    assert_eq!(put_count.load(Ordering::SeqCst), 1);

    // 2nd trigger with unchanged facts issues GET, sees match, does NOT send 2nd PUT
    controller.trigger();
    wait_for_post_connect(&controller).await;
    assert_journal_requests(&server, "GET", "/app/network/api/clients/self", 2);

    assert_eq!(
        put_count.load(Ordering::SeqCst),
        1,
        "unchanged facts must not issue a second PUT"
    );

    server.abort();
}

#[tokio::test]
async fn test_adapter_service_and_carrier_share_post_connect_authority() {
    let mode = Arc::new(AtomicUsize::new(0));
    let mode_for_server = mode.clone();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let token = mint_test_jwt_v2("inst-test-123", now + 3600);
    let token_for_server = token.clone();

    let server = spawn_scripted_journal_server(move |method, path, _, _| match (method, path) {
        ("GET", "/app/network/api/clients/self") => (
            200,
            vec![],
            b"{\"protocol_version\":1,\"revision\":0,\"reported\":null,\"owner_label\":null,\"display_label\":null,\"updated_at\":null,\"journal\":null}".to_vec(),
        ),
        ("PUT", "/app/network/api/clients/self") => (
            200,
            vec![],
            b"{\"protocol_version\":1,\"revision\":1,\"reported\":null,\"owner_label\":null,\"display_label\":null,\"updated_at\":null,\"journal\":null}".to_vec(),
        ),
        ("GET", "/app/network/api/relay/access") => {
            let body = if mode_for_server.load(Ordering::SeqCst) == 0 {
                serde_json::json!({
                    "status": "ready",
                    "protocol_version": 2,
                    "relay_origin": "https://relay.test.solstone.app",
                    "instance_id": "inst-test-123",
                    "device_token": token_for_server.clone(),
                    "expires_at": epoch_to_rfc3339(now + 3600),
                })
            } else {
                serde_json::json!({ "status": "not_configured", "protocol_version": 2 })
            };
            (200, vec![], serde_json::to_vec(&body).unwrap())
        }
        _ => (404, vec![], b"{\"error\":\"not found\"}".to_vec()),
    })
    .await;

    let mut cred = observer_credential(server.pin.clone(), server.port);
    cred.instance_id = "inst-test-123".into();
    let (_dir, state_path) = temp_state_path("shared-post-connect-authority");
    let paired = paired_state(cred.clone());
    paired.save(&state_path).unwrap();

    let (jv, sync) = test_jv_and_sync(&state_path);
    let mut cfg = service_config(state_path.clone());
    cfg.journal_version = jv;
    let binding = pl_transport_win::ack::JournalIdentity::from_credential(&cred).client_cert_sha256;
    *cfg.confirmation.lock().unwrap() = binding;
    let observer = spl_transport::observe::OperationObserver::new();
    let access =
        CredentialAccess::bind(&paired, &cfg, sync.clone(), Some(observer.clone())).unwrap();
    let (cancel_tx, cancel_rx) = watch::channel(pl_transport_win::slot::SlotExit::Run);
    let wake = Arc::new(tokio::sync::Notify::new());
    let uploader = tokio::spawn(service::run_uploader(
        access.clone(),
        cfg.clone(),
        sync.clone(),
        cancel_rx,
        wake,
    ));
    let handle = journal_bridge::start_observed_with_facts(access.clone())
        .await
        .unwrap();

    wait_for_post_connect(&access.post_connect()).await;
    assert_journal_requests(&server, "GET", "/app/network/api/relay/access", 1);
    let slot = access.client_slot();
    assert!(slot.load().credential().device_token.as_deref() == Some(token.as_str()));
    assert_eq!(
        PairedState::load(&state_path)
            .unwrap()
            .credential
            .unwrap()
            .device_token
            .as_deref(),
        Some(token.as_str())
    );

    let cap = capability_from(&handle);
    let counts_before_bridge = observer.snapshot();
    let _ = raw_bridge_request(
        handle.port(),
        "GET",
        "/app/status",
        Some(loopback_host(handle.port())),
        Some(cap_cookie(&cap)),
        &[],
        b"",
    )
    .await;

    wait_for_post_connect(&access.post_connect()).await;
    assert_journal_requests(&server, "GET", "/app/status", 1);
    assert!(
        observer.snapshot().direct_successes > counts_before_bridge.direct_successes,
        "the bridge must use the observer retained across the ready replacement"
    );

    mode.store(1, Ordering::SeqCst);
    access.post_connect().trigger();
    wait_for_post_connect(&access.post_connect()).await;
    assert_journal_requests(&server, "GET", "/app/network/api/relay/access", 2);
    assert!(slot.load().credential().relay_origin.is_none());

    // The same replacement authority now refuses relay credentials while its
    // LAN adapter continues serving requests with the attached observer.
    assert!(slot.load().credential().device_token.is_none());
    let lan_counts = observer.snapshot();
    slot.load().get_clients_self().await.unwrap();
    assert!(observer.snapshot().direct_successes > lan_counts.direct_successes);
    assert!(PairedState::load(&state_path)
        .unwrap()
        .credential
        .unwrap()
        .relay_origin
        .is_none());

    handle.shutdown_and_wait().await;
    let _ = cancel_tx.send(pl_transport_win::slot::SlotExit::Shutdown);
    tokio::time::timeout(Duration::from_secs(3), uploader)
        .await
        .expect("uploader should stop")
        .unwrap();
    server.abort();
}

#[tokio::test]
async fn test_adapter_local_endpoints_refresh_direct_and_relay() {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let token = mint_test_jwt_v2("inst-test-123", now + 3600);
    let token_for_server = token.clone();

    let server = spawn_scripted_journal_server(move |method, path, _, _| match (method, path) {
        ("GET", "/app/network/api/clients/self") => (
            200,
            vec![],
            b"{\"protocol_version\":1,\"revision\":0,\"reported\":null,\"owner_label\":null,\"display_label\":null,\"updated_at\":null,\"journal\":null}".to_vec(),
        ),
        ("PUT", "/app/network/api/clients/self") => (
            200,
            vec![],
            b"{\"protocol_version\":1,\"revision\":1,\"reported\":null,\"owner_label\":null,\"display_label\":null,\"updated_at\":null,\"journal\":null}".to_vec(),
        ),
        ("GET", "/app/network/api/relay/access") => {
            let body = serde_json::json!({
                "status": "ready",
                "protocol_version": 2,
                "relay_origin": "https://relay.test.solstone.app",
                "instance_id": "inst-test-123",
                "device_token": token_for_server.clone(),
                "expires_at": epoch_to_rfc3339(now + 3600),
            });
            (200, vec![], serde_json::to_vec(&body).unwrap())
        }
        ("GET", "/app/network/local-endpoints") => {
            let body = serde_json::json!({
                "v": 2,
                "endpoints": [
                    { "ip": "192.168.1.50", "port": 7657 },
                    { "ip": "192.168.1.51", "port": 7657 }
                ]
            });
            (200, vec![], serde_json::to_vec(&body).unwrap())
        }
        _ => (404, vec![], b"{\"error\":\"not found\"}".to_vec()),
    })
    .await;

    // 1. Direct delivery: persists refreshed list + up to 2 stored entries, and bumps generation by 2 when relay ready and addresses change
    let mut cred = observer_credential(server.pin.clone(), server.port);
    cred.instance_id = "inst-test-123".into();
    cred.endpoints = vec![
        EndpointAddr {
            host: "127.0.0.1".into(),
            port: server.port,
        },
        EndpointAddr {
            host: "10.0.0.1".into(),
            port: 7657,
        },
    ];
    let (_dir, state_path) = temp_state_path("refresh-direct");
    let paired = paired_state(cred.clone());
    paired.save(&state_path).unwrap();

    let client = ObserverClient::new(
        cred.clone(),
        Arc::new(std::sync::atomic::AtomicBool::new(true)),
    )
    .unwrap()
    .with_state_path(state_path.clone());
    let slot = pl_transport_win::client::ClientSlot::new(Arc::new(client));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let facts = Arc::new(pl_transport_win::device_metadata::RawDeviceFacts::default);

    let controller = Arc::new(pl_transport_win::post_connect::PostConnectController::new(
        slot.clone(),
        Some(state_path.clone()),
        None,
        sync,
        facts,
    ));

    controller.begin_session(&cred);
    controller.trigger();
    wait_for_post_connect(&controller).await;

    assert_journal_requests(&server, "GET", "/app/network/local-endpoints", 1);
    assert_journal_requests(&server, "GET", "/app/network/api/relay/access", 1);

    let saved = PairedState::load(&state_path).unwrap();
    assert_eq!(saved.access_mutation_generation, 2);
    let saved_endpoints = &saved.credential.as_ref().unwrap().endpoints;
    // Persists refreshed list (2 entries) + up to 2 stored entries (127.0.0.1 and 10.0.0.1) = 4 total
    assert_eq!(saved_endpoints.len(), 4);
    assert_eq!(saved_endpoints[0].host, "192.168.1.50");
    assert_eq!(saved_endpoints[1].host, "192.168.1.51");
    assert_eq!(saved_endpoints[2].host, "127.0.0.1");
    assert_eq!(saved_endpoints[3].host, "10.0.0.1");

    let slot_cred = slot.load().credential().clone();
    assert_eq!(slot_cred.device_token.as_deref(), Some(token.as_str()));
    assert_eq!(slot_cred.endpoints, *saved_endpoints);

    server.abort();
}

#[tokio::test]
async fn test_adapter_local_endpoints_refresh_two_refresh_persistence() {
    let (cert, key) = self_signed();
    let (cert2, key2) = (cert.clone(), key.clone_key());

    let server2_port = Arc::new(std::sync::atomic::AtomicU16::new(0));
    let s2_port_for_s1 = server2_port.clone();
    let s2_port_for_s2 = server2_port.clone();

    let handler_s1 = move |method: &str, path: &str, _: &HashMap<String, String>, _: &[u8]| {
        match (method, path) {
        ("GET", "/app/network/api/clients/self") => (
            200,
            vec![],
            b"{\"protocol_version\":1,\"revision\":0,\"reported\":null,\"owner_label\":null,\"display_label\":\"pc\",\"updated_at\":null,\"journal\":{\"node_id\":\"j1\",\"display_name\":\"J\",\"state_version\":1}}".to_vec(),
        ),
        ("PUT", "/app/network/api/clients/self") => (
            200,
            vec![],
            b"{\"protocol_version\":1,\"revision\":1,\"reported\":null,\"owner_label\":null,\"display_label\":\"pc\",\"updated_at\":null,\"journal\":{\"node_id\":\"j1\",\"display_name\":\"J\",\"state_version\":1}}".to_vec(),
        ),
        ("GET", "/app/network/api/relay/access") => (404, vec![], b"{}".to_vec()),
        ("GET", "/app/network/local-endpoints") => (
            200,
            vec![],
            serde_json::to_vec(&serde_json::json!({
                "v": 2,
                "endpoints": [
                    { "ip": "127.0.0.1", "port": s2_port_for_s1.load(Ordering::SeqCst) }
                ]
            }))
            .unwrap(),
        ),
        _ => (404, vec![], b"{\"error\":\"not found\"}".to_vec()),
    }
    };

    let handler_s2 = move |method: &str, path: &str, _: &HashMap<String, String>, _: &[u8]| {
        match (method, path) {
        ("GET", "/app/network/api/clients/self") => (
            200,
            vec![],
            b"{\"protocol_version\":1,\"revision\":0,\"reported\":null,\"owner_label\":null,\"display_label\":\"pc\",\"updated_at\":null,\"journal\":{\"node_id\":\"j1\",\"display_name\":\"J\",\"state_version\":1}}".to_vec(),
        ),
        ("PUT", "/app/network/api/clients/self") => (
            200,
            vec![],
            b"{\"protocol_version\":1,\"revision\":1,\"reported\":null,\"owner_label\":null,\"display_label\":\"pc\",\"updated_at\":null,\"journal\":{\"node_id\":\"j1\",\"display_name\":\"J\",\"state_version\":1}}".to_vec(),
        ),
        ("GET", "/app/network/api/relay/access") => (404, vec![], b"{}".to_vec()),
        ("GET", "/app/network/local-endpoints") => (
            200,
            vec![],
            serde_json::to_vec(&serde_json::json!({
                "v": 2,
                "endpoints": [
                    { "ip": "127.0.0.1", "port": s2_port_for_s2.load(Ordering::SeqCst) }
                ]
            }))
            .unwrap(),
        ),
        _ => (404, vec![], b"{\"error\":\"not found\"}".to_vec()),
    }
    };

    let server1 = spawn_scripted_journal_server_with_cert(cert, key, handler_s1).await;
    let server2 = spawn_scripted_journal_server_with_cert(cert2, key2, handler_s2).await;
    server2_port.store(server2.port, Ordering::SeqCst);

    // Stored first pass: [127.0.0.1:<server1>, 255.255.255.255:9, 224.0.0.1:9]
    let mut cred = observer_credential(server1.pin.clone(), server1.port);
    cred.instance_id = "inst-test-two-refresh".into();
    cred.endpoints = vec![
        EndpointAddr {
            host: "127.0.0.1".into(),
            port: server1.port,
        },
        EndpointAddr {
            host: "255.255.255.255".into(),
            port: 9,
        },
        EndpointAddr {
            host: "224.0.0.1".into(),
            port: 9,
        },
    ];
    let (_dir, state_path) = temp_state_path("refresh-two-pass");
    let paired = paired_state(cred.clone());
    paired.save(&state_path).unwrap();

    let cas = CasKey {
        pairing_generation: pairing_generation(&cred.client_cert_pem),
        access_mutation_generation: 0,
    };
    let client = ObserverClient::new(
        cred.clone(),
        Arc::new(std::sync::atomic::AtomicBool::new(true)),
    )
    .unwrap()
    .with_state_path(state_path.clone())
    .with_cas_key(cas);
    let slot = pl_transport_win::client::ClientSlot::new(Arc::new(client));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let facts = Arc::new(pl_transport_win::device_metadata::RawDeviceFacts::default);

    let controller = Arc::new(pl_transport_win::post_connect::PostConnectController::new(
        slot.clone(),
        Some(state_path.clone()),
        None,
        sync,
        facts,
    ));

    let session = controller.begin_session(&cred);
    controller.trigger();
    wait_for_post_connect(&controller).await;

    let saved = PairedState::load(&state_path).unwrap();
    assert_eq!(saved.access_mutation_generation, 1);
    let endpoints1 = saved.credential.unwrap().endpoints;
    assert_eq!(endpoints1.len(), 3);
    assert_eq!(
        endpoints1[0],
        EndpointAddr {
            host: "127.0.0.1".into(),
            port: server2.port
        }
    );
    assert_eq!(
        endpoints1[1],
        EndpointAddr {
            host: "127.0.0.1".into(),
            port: server1.port
        }
    );
    assert_eq!(
        endpoints1[2],
        EndpointAddr {
            host: "255.255.255.255".into(),
            port: 9
        }
    );

    let client_before_second = slot.load();
    // Second pass dials server2, writes nothing, Arc::ptr_eq, generation stays 1
    controller.mark_session_disconnected(session);
    controller.note_connected(session);
    wait_for_post_connect(&controller).await;

    let saved2 = PairedState::load(&state_path).unwrap();
    assert_eq!(saved2.access_mutation_generation, 1);
    assert!(Arc::ptr_eq(&slot.load(), &client_before_second));

    server1.abort();
    server2.abort();
}

#[tokio::test(start_paused = true)]
async fn test_adapter_local_endpoints_refresh_paused_time_and_relay_delivery() {
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let acceptor = TlsAcceptor::from(Arc::new(server_config(cert, key)));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();

    let relay_hanging = Arc::new(tokio::sync::Notify::new());
    let relay_hanging_clone = relay_hanging.clone();
    let requests = Arc::new(Mutex::new(Vec::new()));
    let requests_clone = requests.clone();
    let clients_self_flushed = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let clients_self_flushed_clone = clients_self_flushed.clone();

    let server_task = tokio::spawn(async move {
        loop {
            let Ok((tcp, _)) = listener.accept().await else {
                break;
            };
            let acceptor = acceptor.clone();
            let relay_hanging = relay_hanging_clone.clone();
            let requests = requests_clone.clone();
            let clients_self_flushed = clients_self_flushed_clone.clone();

            tokio::spawn(async move {
                let Ok(mut tls) = acceptor.accept(tcp).await else {
                    return;
                };
                let mut decoder = FrameDecoder::new();
                let mut stream_buffers: HashMap<u32, Vec<u8>> = HashMap::new();
                let mut buf = [0u8; 4096];

                loop {
                    let n = match tls.read(&mut buf).await {
                        Ok(0) => break,
                        Ok(n) => n,
                        Err(_) => break,
                    };
                    decoder.feed(&buf[..n]);
                    let Ok(frames) = decoder.drain() else {
                        break;
                    };
                    for frame in frames {
                        let stream_id = frame.stream_id;
                        if frame.flags & FLAG_DATA != 0 {
                            stream_buffers
                                .entry(stream_id)
                                .or_default()
                                .extend_from_slice(&frame.payload);
                        }
                        if frame.flags & FLAG_CLOSE != 0 {
                            let req_bytes = stream_buffers.remove(&stream_id).unwrap_or_default();
                            let (method, path, _headers, body) = parse_raw_http_request(&req_bytes);
                            requests.lock().unwrap().push(RecordedJournalRequest {
                                method: method.clone(),
                                path: path.clone(),
                                body: body.clone(),
                            });

                            if method == "GET" && path == "/app/network/api/relay/access" {
                                // Hang relay-access: record it, signal notify, and do not respond
                                relay_hanging.notify_waiters();
                                continue;
                            }

                            let (status, resp_headers, resp_body) =
                                match (method.as_str(), path.as_str()) {
                                    ("GET", "/app/network/api/clients/self") => {
                                        (404, vec![], b"{\"error\":\"not found\"}".to_vec())
                                    }
                                    ("GET", "/app/network/local-endpoints") => (
                                        200,
                                        vec![],
                                        serde_json::to_vec(&serde_json::json!({
                                            "v": 2,
                                            "endpoints": [
                                                { "ip": "192.168.1.100", "port": 7657 }
                                            ]
                                        }))
                                        .unwrap(),
                                    ),
                                    _ => (404, vec![], b"{\"error\":\"not found\"}".to_vec()),
                                };
                            let resp_bytes =
                                format_http_response(status, &resp_headers, &resp_body);
                            let frame = Frame::new(stream_id, FLAG_DATA | FLAG_CLOSE, resp_bytes);
                            if let Ok(encoded) = frame.encode() {
                                if tls.write_all(&encoded).await.is_err() {
                                    break;
                                }
                                let _ = tls.flush().await;
                                if method == "GET" && path == "/app/network/api/clients/self" {
                                    clients_self_flushed.store(true, Ordering::SeqCst);
                                }
                            }
                        }
                    }
                }
            });
        }
    });

    let mut cred = observer_credential(pin, port);
    cred.instance_id = "inst-test-paused".into();
    cred.endpoints = vec![
        EndpointAddr {
            host: "127.0.0.1".into(),
            port,
        },
        EndpointAddr {
            host: "192.0.2.1".into(),
            port: 7657,
        },
    ];
    let (_dir, state_path) = temp_state_path("refresh-paused");
    let paired = paired_state(cred.clone());
    paired.save(&state_path).unwrap();

    let cas = CasKey {
        pairing_generation: pairing_generation(&cred.client_cert_pem),
        access_mutation_generation: 0,
    };
    let client = ObserverClient::new(
        cred.clone(),
        Arc::new(std::sync::atomic::AtomicBool::new(true)),
    )
    .unwrap()
    .with_state_path(state_path.clone())
    .with_cas_key(cas);
    let slot = pl_transport_win::client::ClientSlot::new(Arc::new(client));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let facts = Arc::new(pl_transport_win::device_metadata::RawDeviceFacts::default);

    let controller = Arc::new(pl_transport_win::post_connect::PostConnectController::new(
        slot.clone(),
        Some(state_path.clone()),
        None,
        sync,
        facts,
    ));

    controller.begin_session(&cred);
    controller.trigger();
    let attempt = controller.await_started_attempt().await;

    // Yield until relay-access is hanging and clients/self response is flushed
    let start_instant = std::time::Instant::now();
    loop {
        let has_hanging_relay = requests
            .lock()
            .unwrap()
            .iter()
            .any(|r| r.path == "/app/network/api/relay/access");
        let has_flushed_self = clients_self_flushed.load(Ordering::SeqCst);
        if has_hanging_relay && has_flushed_self {
            break;
        }
        if start_instant.elapsed() > Duration::from_secs(5) {
            panic!(
                "timed out waiting for relay access hanging and metadata answered: {:?}",
                requests.lock().unwrap()
            );
        }
        tokio::task::yield_now().await;
    }

    // Yield for another 300ms of wall clock so client reads 404 and execute_metadata_job returns
    let drain_start = std::time::Instant::now();
    while drain_start.elapsed() < Duration::from_millis(300) {
        tokio::task::yield_now().await;
    }

    // Advance by 15s (relay access timeout)
    tokio::time::advance(Duration::from_secs(15)).await;

    // Yield for another 300ms of wall clock so client reads local-endpoints response and commits
    let drain_start2 = std::time::Instant::now();
    while drain_start2.elapsed() < Duration::from_millis(300) {
        tokio::task::yield_now().await;
    }

    // Wait on attempt
    use pl_transport_win::test_completion::Outcome;
    let outcomes = attempt.wait().await;
    assert_eq!(outcomes.0, Outcome::Processed);
    assert_eq!(outcomes.1, Outcome::TimedOut);

    let ep_count = requests
        .lock()
        .unwrap()
        .iter()
        .filter(|r| r.path == "/app/network/local-endpoints")
        .count();
    assert_eq!(ep_count, 1);

    let saved = PairedState::load(&state_path).unwrap();
    let endpoints = saved.credential.unwrap().endpoints;
    assert_eq!(endpoints.len(), 3);
    assert_eq!(endpoints[0].host, "192.168.1.100");
    assert_eq!(endpoints[1].host, "127.0.0.1");
    assert_eq!(endpoints[2].host, "192.0.2.1");

    server_task.abort();
}

#[tokio::test]
async fn test_adapter_local_endpoints_refresh_non_write_peers() {
    let mode = Arc::new(AtomicUsize::new(0));
    let mode_clone = mode.clone();
    let local_port = Arc::new(std::sync::atomic::AtomicU16::new(0));
    let local_port_clone = local_port.clone();

    let server = spawn_scripted_journal_server(move |method, path, _, _| match (method, path) {
        ("GET", "/app/network/api/clients/self") => (
            200,
            vec![],
            b"{\"protocol_version\":1,\"revision\":0,\"reported\":null,\"owner_label\":null,\"display_label\":\"pc\",\"updated_at\":null,\"journal\":{\"node_id\":\"j1\",\"display_name\":\"J\",\"state_version\":1}}".to_vec(),
        ),
        ("PUT", "/app/network/api/clients/self") => (
            200,
            vec![],
            b"{\"protocol_version\":1,\"revision\":1,\"reported\":null,\"owner_label\":null,\"display_label\":\"pc\",\"updated_at\":null,\"journal\":{\"node_id\":\"j1\",\"display_name\":\"J\",\"state_version\":1}}".to_vec(),
        ),
        ("GET", "/app/network/api/relay/access") => (404, vec![], b"{}".to_vec()),
        ("GET", "/app/network/local-endpoints") => match mode_clone.load(Ordering::SeqCst) {
            0 => (500, vec![("content-type".to_string(), "text/plain".to_string())], b"internal error".to_vec()),
            1 => (302, vec![("location".to_string(), "http://127.0.0.1:1234/redirect".to_string())], vec![]),
            2 => (404, vec![], b"not found".to_vec()),
            3 => (200, vec![("content-type".to_string(), "text/plain".to_string())], b"not json".to_vec()),
            4 => (200, vec![], serde_json::to_vec(&serde_json::json!({ "v": 1, "endpoints": [] })).unwrap()),
            5 => (200, vec![], serde_json::to_vec(&serde_json::json!({ "endpoints": [] })).unwrap()),
            _ => (
                200,
                vec![],
                serde_json::to_vec(&serde_json::json!({
                    "v": 2,
                    "endpoints": [
                        { "ip": "127.0.0.1", "port": local_port_clone.load(Ordering::SeqCst) },
                        { "ip": "192.0.2.1", "port": 7657 }
                    ]
                }))
                .unwrap(),
            ),
        },
        _ => (404, vec![], b"{\"error\":\"not found\"}".to_vec()),
    })
    .await;
    local_port.store(server.port, Ordering::SeqCst);

    let mut cred = observer_credential(server.pin.clone(), server.port);
    cred.instance_id = "inst-test-non-write".into();
    cred.endpoints = vec![
        EndpointAddr {
            host: "127.0.0.1".into(),
            port: server.port,
        },
        EndpointAddr {
            host: "192.0.2.1".into(),
            port: 7657,
        },
    ];
    let (_dir, state_path) = temp_state_path("refresh-non-write");
    let paired = paired_state(cred.clone());
    paired.save(&state_path).unwrap();

    let cas = CasKey {
        pairing_generation: pairing_generation(&cred.client_cert_pem),
        access_mutation_generation: 0,
    };
    let client = ObserverClient::new(
        cred.clone(),
        Arc::new(std::sync::atomic::AtomicBool::new(true)),
    )
    .unwrap()
    .with_state_path(state_path.clone())
    .with_cas_key(cas);
    let slot = pl_transport_win::client::ClientSlot::new(Arc::new(client));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let facts = Arc::new(pl_transport_win::device_metadata::RawDeviceFacts::default);

    let controller = Arc::new(pl_transport_win::post_connect::PostConnectController::new(
        slot.clone(),
        Some(state_path.clone()),
        None,
        sync,
        facts,
    ));

    let session = controller.begin_session(&cred);
    let initial_bytes = std::fs::read(&state_path).unwrap();

    for m in 0..=6 {
        mode.store(m, Ordering::SeqCst);
        let client_before = slot.load();
        if m == 0 {
            controller.trigger();
        } else {
            controller.mark_session_disconnected(session);
            controller.note_connected(session);
        }
        wait_for_post_connect(&controller).await;

        let current_bytes = std::fs::read(&state_path).unwrap();
        assert_eq!(current_bytes, initial_bytes);
        assert_eq!(
            PairedState::load(&state_path)
                .unwrap()
                .access_mutation_generation,
            0
        );
        assert!(Arc::ptr_eq(&slot.load(), &client_before));
    }

    let redirected = server
        .requests
        .lock()
        .unwrap()
        .iter()
        .any(|r| r.path.contains("redirect"));
    assert!(!redirected, "client must not follow Location redirect");

    server.abort();
}

#[tokio::test]
async fn test_adapter_local_endpoints_refresh_direct_merge() {
    let server = spawn_scripted_journal_server(|method, path, _, _| match (method, path) {
        ("GET", "/app/network/api/clients/self") => (
            200,
            vec![],
            b"{\"protocol_version\":1,\"revision\":0,\"reported\":null,\"owner_label\":null,\"display_label\":\"pc\",\"updated_at\":null,\"journal\":{\"node_id\":\"j1\",\"display_name\":\"J\",\"state_version\":1}}".to_vec(),
        ),
        ("PUT", "/app/network/api/clients/self") => (
            200,
            vec![],
            b"{\"protocol_version\":1,\"revision\":1,\"reported\":null,\"owner_label\":null,\"display_label\":\"pc\",\"updated_at\":null,\"journal\":{\"node_id\":\"j1\",\"display_name\":\"J\",\"state_version\":1}}".to_vec(),
        ),
        ("GET", "/app/network/api/relay/access") => (404, vec![], b"{}".to_vec()),
        ("GET", "/app/network/local-endpoints") => (
            200,
            vec![],
            serde_json::to_vec(&serde_json::json!({
                "v": 2,
                "endpoints": [
                    { "ip": "192.168.1.200", "port": 7657 }
                ]
            }))
            .unwrap(),
        ),
        _ => (404, vec![], b"{\"error\":\"not found\"}".to_vec()),
    })
    .await;

    let mut cred = observer_credential(server.pin.clone(), server.port);
    cred.instance_id = "inst-test-direct-merge".into();
    cred.endpoints = vec![
        EndpointAddr {
            host: "127.0.0.1".into(),
            port: server.port,
        },
        EndpointAddr {
            host: "192.0.2.1".into(),
            port: 7657,
        },
    ];
    let (_dir, state_path) = temp_state_path("refresh-direct-merge");
    let paired = paired_state(cred.clone());
    paired.save(&state_path).unwrap();

    let cas = CasKey {
        pairing_generation: pairing_generation(&cred.client_cert_pem),
        access_mutation_generation: 0,
    };
    let client = ObserverClient::new(
        cred.clone(),
        Arc::new(std::sync::atomic::AtomicBool::new(true)),
    )
    .unwrap()
    .with_state_path(state_path.clone())
    .with_cas_key(cas);
    let slot = pl_transport_win::client::ClientSlot::new(Arc::new(client));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let facts = Arc::new(pl_transport_win::device_metadata::RawDeviceFacts::default);

    let controller = Arc::new(pl_transport_win::post_connect::PostConnectController::new(
        slot.clone(),
        Some(state_path.clone()),
        None,
        sync,
        facts,
    ));

    controller.begin_session(&cred);
    controller.trigger();
    wait_for_post_connect(&controller).await;

    let saved = PairedState::load(&state_path).unwrap();
    assert_eq!(saved.access_mutation_generation, 1);
    let endpoints = saved.credential.unwrap().endpoints;
    assert_eq!(endpoints.len(), 3);
    assert_eq!(endpoints[0].host, "192.168.1.200");
    assert_eq!(endpoints[1].host, "127.0.0.1");
    assert_eq!(endpoints[2].host, "192.0.2.1");

    server.abort();
}

#[tokio::test]
async fn test_adapter_local_endpoints_refresh_live_pickup() {
    let (cert, key) = self_signed();
    let (cert_b, key_b) = (cert.clone(), key.clone_key());

    let server_b = spawn_scripted_journal_server_with_cert(cert_b, key_b, |method, path, _, _| match (method, path) {
        ("GET", "/app/network/api/clients/self") => (
            200,
            vec![],
            b"{\"protocol_version\":1,\"revision\":0,\"reported\":null,\"owner_label\":null,\"display_label\":\"pc\",\"updated_at\":null,\"journal\":{\"node_id\":\"j1\",\"display_name\":\"J\",\"state_version\":1}}".to_vec(),
        ),
        ("PUT", "/app/network/api/clients/self") => (
            200,
            vec![],
            b"{\"protocol_version\":1,\"revision\":1,\"reported\":null,\"owner_label\":null,\"display_label\":\"pc\",\"updated_at\":null,\"journal\":{\"node_id\":\"j1\",\"display_name\":\"J\",\"state_version\":1}}".to_vec(),
        ),
        ("GET", "/app/network/api/relay/access") => (404, vec![], b"{}".to_vec()),
        ("GET", "/app/network/local-endpoints") => (
            200,
            vec![],
            serde_json::to_vec(&serde_json::json!({ "v": 2, "endpoints": [] })).unwrap(),
        ),
        _ => (404, vec![], b"{\"error\":\"not found\"}".to_vec()),
    })
    .await;

    let port_b = server_b.port;
    let server_a = spawn_scripted_journal_server_with_cert(cert, key, move |method, path, _, _| match (method, path) {
        ("GET", "/app/network/api/clients/self") => (
            200,
            vec![],
            b"{\"protocol_version\":1,\"revision\":0,\"reported\":null,\"owner_label\":null,\"display_label\":\"pc\",\"updated_at\":null,\"journal\":{\"node_id\":\"j1\",\"display_name\":\"J\",\"state_version\":1}}".to_vec(),
        ),
        ("PUT", "/app/network/api/clients/self") => (
            200,
            vec![],
            b"{\"protocol_version\":1,\"revision\":1,\"reported\":null,\"owner_label\":null,\"display_label\":\"pc\",\"updated_at\":null,\"journal\":{\"node_id\":\"j1\",\"display_name\":\"J\",\"state_version\":1}}".to_vec(),
        ),
        ("GET", "/app/network/api/relay/access") => (404, vec![], b"{}".to_vec()),
        ("GET", "/app/network/local-endpoints") => (
            200,
            vec![],
            serde_json::to_vec(&serde_json::json!({
                "v": 2,
                "endpoints": [
                    { "ip": "127.0.0.1", "port": port_b }
                ]
            }))
            .unwrap(),
        ),
        _ => (404, vec![], b"{\"error\":\"not found\"}".to_vec()),
    })
    .await;

    let mut cred = observer_credential(server_a.pin.clone(), server_a.port);
    cred.instance_id = "inst-test-live-pickup".into();
    cred.endpoints = vec![
        EndpointAddr {
            host: "127.0.0.1".into(),
            port: server_a.port,
        },
        EndpointAddr {
            host: "192.0.2.1".into(),
            port: 7657,
        },
    ];
    let (_dir, state_path) = temp_state_path("refresh-live-pickup");
    let paired = paired_state(cred.clone());
    paired.save(&state_path).unwrap();

    let cas = CasKey {
        pairing_generation: pairing_generation(&cred.client_cert_pem),
        access_mutation_generation: 0,
    };
    let client = ObserverClient::new(
        cred.clone(),
        Arc::new(std::sync::atomic::AtomicBool::new(true)),
    )
    .unwrap()
    .with_state_path(state_path.clone())
    .with_cas_key(cas);
    let slot = pl_transport_win::client::ClientSlot::new(Arc::new(client));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let facts = Arc::new(pl_transport_win::device_metadata::RawDeviceFacts::default);

    let controller = Arc::new(pl_transport_win::post_connect::PostConnectController::new(
        slot.clone(),
        Some(state_path.clone()),
        None,
        sync,
        facts,
    ));

    controller.begin_session(&cred);
    controller.trigger();
    wait_for_post_connect(&controller).await;

    let saved = PairedState::load(&state_path).unwrap();
    assert_eq!(saved.access_mutation_generation, 1);
    let endpoints = saved.credential.unwrap().endpoints;
    assert_eq!(endpoints[0].port, port_b);

    let a_count_before = server_a.requests.lock().unwrap().len();
    let b_count_before = server_b.requests.lock().unwrap().len();

    // Next request is accepted by B while A is still up; A does not accept that follow-up
    slot.load().get_clients_self().await.unwrap();

    assert!(server_b.requests.lock().unwrap().len() > b_count_before);
    assert_eq!(server_a.requests.lock().unwrap().len(), a_count_before);

    server_a.abort();
    server_b.abort();
}
