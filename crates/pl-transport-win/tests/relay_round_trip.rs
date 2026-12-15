// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! End-to-end SPL relay carrier tests over a real loopback WebSocket relay.
//!
//! The loopback relay intentionally uses `ws://127.0.0.1` rather than WSS, so it
//! does not exercise the production outer WebPKI leg. It is otherwise a dumb
//! opaque pump: WS binary frames are bridged to an in-memory byte stream whose
//! far side runs the same pinned inner TLS + PL framing server used by the LAN
//! round-trip tests.

mod support;

use std::collections::HashMap;
use std::future::Future;
use std::io;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use futures_util::{SinkExt, StreamExt};
use observer_model::{LocalOffset, LocalOffsetError, LocalZone, SyncSnapshot, TransportPath};
use observer_pl::ingest::{FilePart, IngestStatus};
use pl_transport_win::client::ObserverClient;
use pl_transport_win::credential::{pairing_generation, Credential, EndpointAddr, PairedState};
use pl_transport_win::journal_bridge;
use pl_transport_win::service::SyncConfig;
use pl_transport_win::test_completion::Outcome;
use pl_transport_win::{
    transport_error_code, CasKey, ClientSlot, CredentialAccess, PostConnectController,
    RawDeviceFacts, RelayError, RouteError, TransportError,
};
use rcgen::{CertificateParams, KeyPair, PKCS_ECDSA_P256_SHA256};
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::ClientConfig;
use serde_json::json;
use spl_core::bridge::BridgeNames;
use spl_core::frame::{
    Frame, FrameDecoder, FLAG_CLOSE, FLAG_DATA, FLAG_RESET, FLAG_WINDOW, RECOMMENDED_CHUNK,
};
use spl_core::http::{self, HttpResponse};
use spl_core::mux::{MuxError, INITIAL_WINDOW};
use spl_transport::journal_bridge::{
    self as shared_bridge, BridgePolicy, CarrierOpener, JournalBridgeConfig,
    JournalBridgeTerminalReason,
};
use spl_transport::relay::{dial_relay_ws, request_once_over_ws, request_once_relay};
use spl_transport::tls::pairing_config;
use spl_transport::{OperationObserver, OperationSnapshot, SelectedPath};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, DuplexStream};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;
use tokio_rustls::TlsAcceptor;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{accept_async, accept_hdr_async, WebSocketStream};

use support::journal_fake::{self_signed, server_config};
use support::log_capture::CapturingSubscriber;
use support::observer_contract::{
    fixture as authority_fixture, v3_read_capture_matches, v3_upload_capture_matches,
    vector as authority_vector,
};

const RELAY_TOKEN: &str = "test-device-token";
const INSTANCE_ID: &str = "12345678-1234-5678-1234-567812345678";
const CARRIER_READ_BUF_BYTES: usize = 64 * 1024;
const LARGE_WS_FRAME_BYTES: usize = 256 * 1024;
const LARGE_RESPONSE_BYTES: usize = 512 * 1024 + 137;
const OBSERVER_CLIENT_PRODUCTION_DIAL_ATTEMPTS: u64 = 6;

#[derive(Debug, Clone, PartialEq, Eq)]
struct RelayRequestArtifacts {
    request_bytes: Vec<u8>,
    head_boundary_found: bool,
    saw_request_close: bool,
    sent_terminal_response: bool,
    tcp_accepts: usize,
    ws_dials: usize,
    inner_requests: usize,
}

fn client_config(pin: &[u8]) -> Arc<ClientConfig> {
    Arc::new(pairing_config(pin).unwrap())
}

fn unused_outer_config() -> Arc<ClientConfig> {
    client_config(&[0xAA; 16])
}

fn epoch_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

fn base64url_no_pad(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    let mut index = 0;
    while index + 3 <= input.len() {
        let chunk = ((input[index] as u32) << 16)
            | ((input[index + 1] as u32) << 8)
            | input[index + 2] as u32;
        out.push(TABLE[((chunk >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((chunk >> 12) & 0x3F) as usize] as char);
        out.push(TABLE[((chunk >> 6) & 0x3F) as usize] as char);
        out.push(TABLE[(chunk & 0x3F) as usize] as char);
        index += 3;
    }
    match input.len() - index {
        1 => {
            let chunk = (input[index] as u32) << 16;
            out.push(TABLE[((chunk >> 18) & 0x3F) as usize] as char);
            out.push(TABLE[((chunk >> 12) & 0x3F) as usize] as char);
        }
        2 => {
            let chunk = ((input[index] as u32) << 16) | ((input[index + 1] as u32) << 8);
            out.push(TABLE[((chunk >> 18) & 0x3F) as usize] as char);
            out.push(TABLE[((chunk >> 12) & 0x3F) as usize] as char);
            out.push(TABLE[((chunk >> 6) & 0x3F) as usize] as char);
        }
        _ => {}
    }
    out
}

fn mint_jwt(iat: i64, exp: i64) -> String {
    let payload = json!({"iss":"relay.test","sub":"device:legacy","aud":"spl-relay",
        "scope":"session.dial","instance_id":INSTANCE_ID,"device_fp":format!("sha256:{}","a".repeat(64)),
        "iat":iat,"exp":exp,"jti":"legacy"}).to_string();
    format!(
        "{}.{}.sig",
        base64url_no_pad(b"{}"),
        base64url_no_pad(payload.as_bytes())
    )
}

fn observer_relay_credential(
    pin: Vec<u8>,
    lan_port: u16,
    relay_origin: String,
    token: String,
) -> Credential {
    let key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
    let params = CertificateParams::new(vec!["observer.test".to_string()]).unwrap();
    let cert = params.self_signed(&key).unwrap();
    let expires_at = spl_core::jwt::decode_unverified_claims(&token).map(|claims| claims.exp);
    Credential {
        client_key_pem: key.serialize_pem(),
        client_cert_pem: cert.pem(),
        ca_chain_pem: vec![cert.pem()],
        ca_fp_prefix: pin,
        instance_id: INSTANCE_ID.into(),
        home_label: "Home".into(),
        endpoints: vec![EndpointAddr {
            host: "127.0.0.1".into(),
            port: lan_port,
        }],
        relay_origin: Some(relay_origin),
        device_token: Some(token),
        device_token_expires_at: expires_at,
    }
}

fn observer_relay_only_credential(pin: Vec<u8>, relay_origin: String, token: String) -> Credential {
    let mut credential = observer_relay_credential(pin, 9, relay_origin, token);
    credential.endpoints.clear();
    credential
}

fn temp_pairing_path(name: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::Builder::new()
        .prefix(&format!("plw-{name}-"))
        .tempdir()
        .unwrap();
    let path = dir.path().join("state.json");
    (dir, path)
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

async fn start_test_bridge(
    paired: &PairedState,
    state_path: PathBuf,
    journal_version: Arc<pl_transport_win::JournalVersionController>,
    sync: Arc<Mutex<SyncSnapshot>>,
) -> journal_bridge::JournalBridgeHandle {
    paired.save(&state_path).unwrap();
    let binding = paired
        .credential
        .as_ref()
        .map(|c| pl_transport_win::ack::JournalIdentity::from_credential(c).client_cert_sha256)
        .unwrap_or_default();
    let cfg = SyncConfig {
        device_label: "relay-test".into(),
        period_secs: 300,
        segments_root: state_path.with_extension("segments"),
        state_path,
        local_offset: Arc::new(TestOffset),
        journal_version,
        on_new_confirmation: Arc::new(|| {}),
        facts_fn: Arc::new(pl_transport_win::RawDeviceFacts::default),
        confirmation: Arc::new(Mutex::new(binding)),
        tombstone: Arc::new(Mutex::new(None)),
        liveness: Default::default(),
        transfer_activity: Default::default(),
        #[cfg(feature = "awaiting-hold")]
        awaiting_hold: None,
    };
    let access = CredentialAccess::bind(paired, &cfg, sync, None).unwrap();
    journal_bridge::start(access).await.unwrap()
}

fn relay_client(credential: Credential) -> (tempfile::TempDir, ObserverClient) {
    let (dir, path) = temp_pairing_path("shared-relay-client");
    PairedState {
        credential: Some(credential.clone()),
        ..Default::default()
    }
    .save(&path)
    .unwrap();
    let client = ObserverClient::new(
        credential,
        Arc::new(std::sync::atomic::AtomicBool::new(true)),
    )
    .unwrap()
    .with_state_path(path);
    (dir, client)
}

async fn relay_probe(client: &ObserverClient) -> Result<(), TransportError> {
    client
        .ingest(
            "143000_300",
            "20260729",
            vec![FilePart {
                filename: "probe.bin".into(),
                content_type: "application/octet-stream".into(),
                bytes: vec![1],
            }],
            None,
        )
        .await
        .map(|_| ())
        .map_err(|e| match e {
            pl_transport_win::client::RouteError::Transport(t) => t,
            pl_transport_win::client::RouteError::AwaitingConfirmation => panic!("gate open"),
        })
}

fn relay_bridge_state(credential: Credential) -> PairedState {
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

fn loopback_host(port: u16) -> String {
    format!("127.0.0.1:{port}")
}

fn cap_cookie(cap: &str) -> String {
    format!("{}={cap}", observer_pl::CAP_COOKIE_NAME)
}

async fn raw_bridge_request(port: u16, target: &str, cap: &str) -> Vec<u8> {
    let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .unwrap();
    let request = format!(
        "GET {target} HTTP/1.1\r\nHost: {}\r\nCookie: {}\r\n\r\n",
        loopback_host(port),
        cap_cookie(cap)
    );
    stream.write_all(request.as_bytes()).await.unwrap();
    stream.flush().await.unwrap();
    let mut response = Vec::new();
    stream.read_to_end(&mut response).await.unwrap();
    response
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
    response_text(response)
        .split_once("\r\n\r\n")
        .map(|(_, body)| body.to_string())
        .unwrap()
}

async fn pump_ws(
    ws: WebSocketStream<TcpStream>,
    relay_side: DuplexStream,
    capture_first_inbound: Option<Arc<Mutex<Vec<u8>>>>,
) -> io::Result<()> {
    let (mut ws_sink, mut ws_stream) = ws.split();
    let (mut relay_read, mut relay_write) = tokio::io::split(relay_side);

    let to_inner = async move {
        while let Some(message) = ws_stream.next().await {
            match message.map_err(io::Error::other)? {
                Message::Binary(bytes) => {
                    if let Some(capture) = &capture_first_inbound {
                        let mut guard = capture.lock().unwrap();
                        if guard.is_empty() {
                            guard.extend_from_slice(&bytes);
                        }
                    }
                    relay_write.write_all(&bytes).await?;
                    relay_write.flush().await?;
                }
                Message::Close(_) => {
                    let _ = relay_write.shutdown().await;
                    return Ok(());
                }
                Message::Ping(_) | Message::Pong(_) => {}
                Message::Text(_) | Message::Frame(_) => {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "relay tunnel received non-binary message",
                    ));
                }
            }
        }
        Ok(())
    };

    let to_ws = async move {
        let mut buf = [0u8; 512];
        loop {
            let n = relay_read.read(&mut buf).await?;
            if n == 0 {
                let _ = ws_sink.close().await;
                return Ok(());
            }
            ws_sink
                .send(Message::Binary(buf[..n].to_vec().into()))
                .await
                .map_err(io::Error::other)?;
        }
    };

    tokio::select! {
        result = to_inner => result,
        result = to_ws => result,
    }
}

/// Pump one opaque relay stream until the inner server requests a terminal close.
///
/// The trigger and acknowledgement are both load-bearing: the inner server keeps
/// its TLS/duplex alive until the pump confirms that close 4402 was flushed. If it
/// dropped the duplex first, an EOF could win the race, map to `Abnormal`, and make
/// the client retry five times against this deliberately one-shot fixture.
async fn pump_ws_with_terminal_close(
    ws: WebSocketStream<TcpStream>,
    relay_side: DuplexStream,
    mut close_trigger: oneshot::Receiver<u16>,
    close_sent: oneshot::Sender<()>,
) -> io::Result<()> {
    let (mut ws_sink, mut ws_stream) = ws.split();
    let (mut relay_read, mut relay_write) = tokio::io::split(relay_side);

    let to_inner = async move {
        while let Some(message) = ws_stream.next().await {
            match message.map_err(|_| {
                io::Error::new(io::ErrorKind::BrokenPipe, "relay websocket receive failed")
            })? {
                Message::Binary(bytes) => {
                    relay_write.write_all(&bytes).await?;
                    relay_write.flush().await?;
                }
                Message::Close(_) => {
                    let _ = relay_write.shutdown().await;
                    return Ok(());
                }
                Message::Ping(_) | Message::Pong(_) => {}
                Message::Text(_) | Message::Frame(_) => {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "relay tunnel received non-binary message",
                    ));
                }
            }
        }
        Ok(())
    };

    let to_ws_or_close = async move {
        let mut buf = [0u8; 512];
        loop {
            tokio::select! {
                read = relay_read.read(&mut buf) => {
                    let n = read?;
                    if n == 0 {
                        let _ = ws_sink.close().await;
                        return Ok(());
                    }
                    ws_sink
                        .send(Message::Binary(buf[..n].to_vec().into()))
                        .await
                        .map_err(|_| {
                            io::Error::new(
                                io::ErrorKind::BrokenPipe,
                                "relay websocket send failed",
                            )
                        })?;
                }
                code = &mut close_trigger => {
                    let code = code.map_err(|_| {
                        io::Error::new(
                            io::ErrorKind::BrokenPipe,
                            "relay terminal-close trigger dropped",
                        )
                    })?;
                    ws_sink
                        .send(Message::Close(Some(CloseFrame {
                            code: CloseCode::from(code),
                            reason: "".into(),
                        })))
                        .await
                        .map_err(io::Error::other)?;
                    let _ = close_sent.send(());
                    return Ok(());
                }
            }
        }
    };

    tokio::select! {
        result = to_inner => result,
        result = to_ws_or_close => result,
    }
}

async fn pump_ws_large_response_frames(
    ws: WebSocketStream<TcpStream>,
    relay_side: DuplexStream,
    large_response_mode: Arc<AtomicBool>,
    sent_frame_sizes: Arc<Mutex<Vec<usize>>>,
) -> io::Result<()> {
    let (mut ws_sink, mut ws_stream) = ws.split();
    let (mut relay_read, mut relay_write) = tokio::io::split(relay_side);

    let to_inner = async move {
        while let Some(message) = ws_stream.next().await {
            match message.map_err(|_| {
                io::Error::new(io::ErrorKind::BrokenPipe, "relay websocket receive failed")
            })? {
                Message::Binary(bytes) => {
                    relay_write.write_all(&bytes).await?;
                    relay_write.flush().await?;
                }
                Message::Close(_) => {
                    let _ = relay_write.shutdown().await;
                    return Ok(());
                }
                Message::Ping(_) | Message::Pong(_) => {}
                Message::Text(_) | Message::Frame(_) => {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "relay tunnel received non-binary message",
                    ));
                }
            }
        }
        Ok(())
    };

    let to_ws = async move {
        let mut buf = vec![0u8; LARGE_WS_FRAME_BYTES];
        let mut pending = Vec::new();
        loop {
            let n = relay_read.read(&mut buf).await?;
            if n == 0 {
                if !pending.is_empty() {
                    let frame = std::mem::take(&mut pending);
                    sent_frame_sizes.lock().unwrap().push(frame.len());
                    ws_sink
                        .send(Message::Binary(frame.into()))
                        .await
                        .map_err(|_| {
                            io::Error::new(io::ErrorKind::BrokenPipe, "relay websocket send failed")
                        })?;
                }
                let _ = ws_sink.close().await;
                return Ok(());
            }

            if !large_response_mode.load(Ordering::SeqCst) {
                ws_sink
                    .send(Message::Binary(buf[..n].to_vec().into()))
                    .await
                    .map_err(|_| {
                        io::Error::new(io::ErrorKind::BrokenPipe, "relay websocket send failed")
                    })?;
                continue;
            }

            pending.extend_from_slice(&buf[..n]);
            if pending.len() >= LARGE_WS_FRAME_BYTES {
                let frame = std::mem::take(&mut pending);
                sent_frame_sizes.lock().unwrap().push(frame.len());
                ws_sink
                    .send(Message::Binary(frame.into()))
                    .await
                    .map_err(|_| {
                        io::Error::new(io::ErrorKind::BrokenPipe, "relay websocket send failed")
                    })?;
            }
        }
    };

    tokio::select! {
        result = to_inner => result,
        result = to_ws => result,
    }
}

async fn accept_relay_stream(
    listener: TcpListener,
    capture_first_inbound: Option<Arc<Mutex<Vec<u8>>>>,
    duplex_capacity: usize,
) -> DuplexStream {
    let (tcp, _) = listener.accept().await.unwrap();
    let ws = accept_async(tcp).await.unwrap();
    let (relay_side, server_side) = tokio::io::duplex(duplex_capacity);
    tokio::spawn(async move {
        let _ = pump_ws(ws, relay_side, capture_first_inbound).await;
    });
    server_side
}

async fn accept_counted_relay_stream(
    listener: TcpListener,
    duplex_capacity: usize,
) -> (DuplexStream, usize, usize) {
    let (tcp, _) = listener.accept().await.unwrap();
    let tcp_accepts = 1;
    let ws = accept_async(tcp).await.unwrap();
    let ws_dials = 1;
    let (relay_side, server_side) = tokio::io::duplex(duplex_capacity);
    tokio::spawn(async move {
        let _ = pump_ws(ws, relay_side, None).await;
    });
    (server_side, tcp_accepts, ws_dials)
}

async fn accept_relay_stream_large_response_frames(
    listener: TcpListener,
    large_response_mode: Arc<AtomicBool>,
    sent_frame_sizes: Arc<Mutex<Vec<usize>>>,
) -> DuplexStream {
    let (tcp, _) = listener.accept().await.unwrap();
    let ws = accept_async(tcp).await.unwrap();
    let (relay_side, server_side) = tokio::io::duplex(LARGE_RESPONSE_BYTES);
    tokio::spawn(async move {
        let _ =
            pump_ws_large_response_frames(ws, relay_side, large_response_mode, sent_frame_sizes)
                .await;
    });
    server_side
}

async fn serve_stream_response<S>(
    stream: S,
    acceptor: TlsAcceptor,
    status: &'static str,
    body: &'static [u8],
) -> Vec<u8>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    serve_stream_response_observed(stream, acceptor, status, body, None)
        .await
        .unwrap()
}

async fn serve_stream_response_observed<S>(
    stream: S,
    acceptor: TlsAcceptor,
    status: &'static str,
    body: &'static [u8],
    diagnostics: Option<(&Mutex<Vec<String>>, usize)>,
) -> io::Result<Vec<u8>>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let note = |phase: &str| {
        if let Some((events, id)) = diagnostics {
            events
                .lock()
                .unwrap()
                .push(format!("connection={id} inner {phase}"));
        }
    };
    note("TLS handshake");
    let mut tls = acceptor.accept(stream).await?;
    note("request read");

    let mut decoder = FrameDecoder::new();
    let mut request = Vec::new();
    let mut stream_id = 1u32;
    let mut closed = false;
    let mut buf = [0u8; 4096];
    while !closed {
        let n = tls.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        decoder.feed(&buf[..n]);
        for frame in decoder.drain().map_err(io::Error::other)? {
            stream_id = frame.stream_id;
            if frame.flags & FLAG_DATA != 0 {
                request.extend_from_slice(&frame.payload);
            }
            if frame.flags & FLAG_CLOSE != 0 {
                closed = true;
            }
        }
    }

    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
        body.len(),
        String::from_utf8_lossy(body)
    );
    let frame = Frame::new(stream_id, FLAG_DATA | FLAG_CLOSE, response.into_bytes());
    note("response write");
    tls.write_all(&frame.encode().map_err(io::Error::other)?)
        .await?;
    note("response flush");
    tls.flush().await?;
    note("TLS shutdown");
    tls.shutdown().await?;
    Ok(request)
}

async fn serve_stream_large_response<S>(
    stream: S,
    acceptor: TlsAcceptor,
    body: Vec<u8>,
    large_response_mode: Arc<AtomicBool>,
) -> Vec<u8>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let mut tls = acceptor.accept(stream).await.unwrap();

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

    let mut response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\n\r\n",
        body.len()
    )
    .into_bytes();
    response.extend_from_slice(&body);
    let frame = Frame::new(stream_id, FLAG_DATA | FLAG_CLOSE, response);
    large_response_mode.store(true, Ordering::SeqCst);
    tls.write_all(&frame.encode().unwrap()).await.unwrap();
    tls.flush().await.unwrap();
    let _ = tls.shutdown().await;
    request
}

async fn serve_stream_with_flow_control<S>(
    stream: S,
    acceptor: TlsAcceptor,
) -> RelayRequestArtifacts
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let mut tls = acceptor.accept(stream).await.unwrap();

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
                    let reset = Frame::new(stream_id, FLAG_RESET, vec![0x03]);
                    tls.write_all(&reset.encode().unwrap()).await.unwrap();
                    tls.flush().await.unwrap();
                    return RelayRequestArtifacts {
                        head_boundary_found: request_head_len(&request).is_some(),
                        request_bytes: request,
                        saw_request_close: closed,
                        sent_terminal_response: false,
                        tcp_accepts: 0,
                        ws_dials: 0,
                        inner_requests: 1,
                    };
                }
                recv_credit -= len;
                unacked += len;
                request.extend_from_slice(&frame.payload);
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

    let body = b"{\"status\":\"ok\"}";
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
        body.len(),
        String::from_utf8_lossy(body)
    );
    let frame = Frame::new(stream_id, FLAG_DATA | FLAG_CLOSE, response.into_bytes());
    tls.write_all(&frame.encode().unwrap()).await.unwrap();
    tls.flush().await.unwrap();
    let sent_terminal_response = true;
    let _ = tls.shutdown().await;
    RelayRequestArtifacts {
        head_boundary_found: request_head_len(&request).is_some(),
        request_bytes: request,
        saw_request_close: closed,
        sent_terminal_response,
        tcp_accepts: 0,
        ws_dials: 0,
        inner_requests: 1,
    }
}

async fn spawn_response_relay(
    acceptor: TlsAcceptor,
    status: &'static str,
    body: &'static [u8],
    capture_first_inbound: Option<Arc<Mutex<Vec<u8>>>>,
    duplex_capacity: usize,
) -> (String, JoinHandle<Vec<u8>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let task = tokio::spawn(async move {
        let stream = accept_relay_stream(listener, capture_first_inbound, duplex_capacity).await;
        serve_stream_response(stream, acceptor, status, body).await
    });
    (origin, task)
}

async fn spawn_flow_relay(acceptor: TlsAcceptor) -> (String, JoinHandle<RelayRequestArtifacts>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let task = tokio::spawn(async move {
        let (stream, tcp_accepts, ws_dials) = accept_counted_relay_stream(listener, 1024).await;
        let mut artifacts = serve_stream_with_flow_control(stream, acceptor).await;
        artifacts.tcp_accepts = tcp_accepts;
        artifacts.ws_dials = ws_dials;
        artifacts
    });
    (origin, task)
}

async fn serve_stream_until_terminal_close<S>(
    stream: S,
    acceptor: TlsAcceptor,
    close_trigger: oneshot::Sender<u16>,
    close_sent: oneshot::Receiver<()>,
) -> RelayRequestArtifacts
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let mut tls = acceptor.accept(stream).await.unwrap();
    let mut decoder = FrameDecoder::new();
    let mut request = Vec::new();
    let mut saw_request_close = false;
    let mut buf = [0u8; 16 * 1024];

    while request.len() < INITIAL_WINDOW && !saw_request_close {
        let n = tls.read(&mut buf).await.unwrap();
        if n == 0 {
            break;
        }
        decoder.feed(&buf[..n]);
        for frame in decoder.drain().unwrap() {
            if frame.flags & FLAG_DATA != 0 {
                request.extend_from_slice(&frame.payload);
            }
            if frame.flags & FLAG_CLOSE != 0 {
                saw_request_close = true;
            }
        }
    }

    let head_len = request_head_len(&request);
    assert_eq!(
        request.len(),
        INITIAL_WINDOW,
        "client must consume exactly its initial send window before interruption"
    );
    assert!(
        head_len.is_some_and(|len| request.len() > len),
        "fixture must receive at least one request-body byte before interruption"
    );
    assert!(
        !saw_request_close,
        "fixture must interrupt before the request CLOSE"
    );

    close_trigger.send(4402).unwrap();
    close_sent
        .await
        .expect("relay pump must flush close 4402 before inner TLS drops");

    RelayRequestArtifacts {
        request_bytes: request,
        head_boundary_found: head_len.is_some(),
        saw_request_close,
        sent_terminal_response: false,
        tcp_accepts: 0,
        ws_dials: 0,
        inner_requests: 1,
    }
}

async fn spawn_interrupted_flow_relay(
    acceptor: TlsAcceptor,
) -> (String, JoinHandle<RelayRequestArtifacts>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let task = tokio::spawn(async move {
        let (tcp, _) = listener.accept().await.unwrap();
        let tcp_accepts = 1;
        let ws = accept_async(tcp).await.unwrap();
        let ws_dials = 1;
        let (relay_side, server_side) = tokio::io::duplex(1024);
        let (close_trigger_tx, close_trigger_rx) = oneshot::channel();
        let (close_sent_tx, close_sent_rx) = oneshot::channel();
        let pump = tokio::spawn(async move {
            pump_ws_with_terminal_close(ws, relay_side, close_trigger_rx, close_sent_tx).await
        });

        let mut artifacts = serve_stream_until_terminal_close(
            server_side,
            acceptor,
            close_trigger_tx,
            close_sent_rx,
        )
        .await;
        artifacts.tcp_accepts = tcp_accepts;
        artifacts.ws_dials = ws_dials;
        pump.await.unwrap().unwrap();
        artifacts
    });
    (origin, task)
}

async fn spawn_large_response_relay(
    acceptor: TlsAcceptor,
    body: Vec<u8>,
) -> (String, JoinHandle<Vec<u8>>, Arc<Mutex<Vec<usize>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let large_response_mode = Arc::new(AtomicBool::new(false));
    let sent_frame_sizes = Arc::new(Mutex::new(Vec::new()));
    let task = tokio::spawn({
        let large_response_mode = large_response_mode.clone();
        let sent_frame_sizes = sent_frame_sizes.clone();
        async move {
            let stream = accept_relay_stream_large_response_frames(
                listener,
                large_response_mode.clone(),
                sent_frame_sizes,
            )
            .await;
            serve_stream_large_response(stream, acceptor, body, large_response_mode).await
        }
    });
    (origin, task, sent_frame_sizes)
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
struct RecordedJournalRequest {
    method: String,
    path: String,
    body: Vec<u8>,
}

fn parse_raw_http_request(bytes: &[u8]) -> (String, String, HashMap<String, String>, Vec<u8>) {
    let text = String::from_utf8_lossy(bytes);
    let (head, body_str) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let body = body_str.as_bytes().to_vec();
    let mut lines = head.lines();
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

type JournalReply = (u16, Vec<(String, String)>, Vec<u8>);

async fn serve_framed_requests<S, F, R>(
    stream: S,
    acceptor: TlsAcceptor,
    handler: Arc<F>,
    requests: Arc<Mutex<Vec<RecordedJournalRequest>>>,
) where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    F: Fn(&str, &str, &HashMap<String, String>, &[u8]) -> R + Send + Sync + 'static,
    R: Into<Option<JournalReply>>,
{
    let Ok(mut tls) = acceptor.accept(stream).await else {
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

                let Some((status, resp_headers, resp_body)) =
                    handler(&method, &path, &headers, &body).into()
                else {
                    return;
                };
                let response_bytes = format_http_response(status, &resp_headers, &resp_body);
                let resp_frame = Frame::new(stream_id, FLAG_DATA | FLAG_CLOSE, response_bytes);
                if let Ok(encoded) = resp_frame.encode() {
                    if tls.write_all(&encoded).await.is_err() {
                        return;
                    }
                    if tls.flush().await.is_err() {
                        return;
                    }
                }
            }
        }
    }
    let _ = tls.shutdown().await;
}

struct PathRoutedRelay {
    origin: String,
    requests: Arc<Mutex<Vec<RecordedJournalRequest>>>,
    task: JoinHandle<()>,
}

impl PathRoutedRelay {
    fn abort(&self) {
        self.task.abort();
    }
}

async fn spawn_path_routed_relay<F, R>(acceptor: TlsAcceptor, handler: F) -> PathRoutedRelay
where
    F: Fn(&str, &str, &HashMap<String, String>, &[u8]) -> R + Send + Sync + 'static,
    R: Into<Option<JournalReply>>,
{
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let requests = Arc::new(Mutex::new(Vec::new()));
    let handler = Arc::new(handler);

    let requests_clone = requests.clone();
    let task = tokio::spawn(async move {
        loop {
            let Ok((tcp, _)) = listener.accept().await else {
                break;
            };
            let ws = match accept_async(tcp).await {
                Ok(ws) => ws,
                Err(_) => continue,
            };
            let (relay_side, server_side) = tokio::io::duplex(64 * 1024);
            tokio::spawn(async move {
                let _ = pump_ws(ws, relay_side, None).await;
            });
            let acceptor = acceptor.clone();
            let handler = handler.clone();
            let requests = requests_clone.clone();

            tokio::spawn(async move {
                serve_framed_requests(server_side, acceptor, handler, requests).await;
            });
        }
    });

    PathRoutedRelay {
        origin,
        requests,
        task,
    }
}

#[allow(dead_code)]
struct ScriptedJournalServer {
    port: u16,
    pin: Vec<u8>,
    requests: Arc<Mutex<Vec<RecordedJournalRequest>>>,
    task: JoinHandle<()>,
}

impl ScriptedJournalServer {
    fn abort(&self) {
        self.task.abort();
    }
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
                serve_framed_requests(tcp, acceptor, handler, requests).await;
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

async fn wait_for_post_connect(controller: &PostConnectController) {
    tokio::time::timeout(
        // The access lane runs relay access and then the address refresh, each under its own deadline.
        pl_transport_win::post_connect::DEFAULT_POST_CONNECT_DEADLINE * 2 + Duration::from_secs(5),
        async {
            let mut attempt = controller.await_started_attempt().await;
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

fn tls_pair_with_pin() -> (Vec<u8>, TlsAcceptor) {
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let acceptor = TlsAcceptor::from(Arc::new(server_config(cert, key)));
    (pin, acceptor)
}

fn tls_pair() -> (Arc<ClientConfig>, TlsAcceptor) {
    let (pin, acceptor) = tls_pair_with_pin();
    (client_config(&pin), acceptor)
}

fn assert_relay_error<T>(result: Result<T, spl_transport::TransportError>, expected: RelayError) {
    match result {
        Err(spl_transport::TransportError::Relay(actual)) => {
            let expected = match expected {
                RelayError::HomeOffline => spl_transport::RelayError::HomeOffline,
                RelayError::Unauthorized => spl_transport::RelayError::Unauthorized,
                RelayError::Unpaid => spl_transport::RelayError::Unpaid,
                RelayError::UnknownInstance => spl_transport::RelayError::UnknownInstance,
                RelayError::PairWindowClosed => spl_transport::RelayError::PairWindowClosed,
                RelayError::Overflow => spl_transport::RelayError::Overflow,
                RelayError::Abnormal => spl_transport::RelayError::Abnormal,
                RelayError::UpgradeRejected => spl_transport::RelayError::UpgradeRejected,
                RelayError::Stalled => spl_transport::RelayError::Stalled,
            };
            assert_eq!(actual, expected);
        }
        Err(other) => panic!("expected relay error {expected:?}, got {other:?}"),
        Ok(_) => panic!("expected relay error {expected:?}, got success"),
    }
}

#[derive(Clone, Copy)]
enum CombinedWsMode {
    AcceptAny,
    FreshOnly,
    AlwaysUnauthorized,
    Close(u16),
    UpgradeReject(u16),
    OversizeResponse,
    DropBeforeRequest,
    DropPartialRequest,
    DropCompleteRequest,
    ResponseAssembledBytes(usize),
}

fn body_for_assembled_response(total: usize) -> Vec<u8> {
    let mut body = Vec::new();
    loop {
        let head = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
            body.len()
        );
        let desired_body_len = total
            .checked_sub(head.len())
            .expect("assembled cap accommodates HTTP response head");
        if desired_body_len == body.len() {
            return body;
        }
        body.resize(desired_body_len, b'x');
    }
}

// A flushed close is not yet consumed by the peer. Keep reading in-flight
// frames until the peer closes; dropping unread input can reset TCP on Windows
// and discard the close code before the client classifies the rejection.
async fn drain_fixture_close(ws: &mut WebSocketStream<TcpStream>) -> io::Result<()> {
    tokio::time::timeout(Duration::from_secs(1), async {
        while let Some(message) = ws.next().await {
            if let Message::Close(_) = message.map_err(io::Error::other)? {
                ws.flush().await.map_err(io::Error::other)?;
                break;
            }
        }
        Ok(())
    })
    .await
    .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "fixture close handshake timed out"))?
}

struct CombinedRelayState {
    acceptor: TlsAcceptor,
    mode: CombinedWsMode,
    fresh_token: String,
    tcp_accepts: AtomicUsize,
    ws_dials: AtomicUsize,
    refreshes: AtomicUsize,
    auth_headers: Mutex<Vec<String>>,
    inner_requests: Mutex<Vec<Vec<u8>>>,
    diagnostics: Mutex<Vec<String>>,
    stale_dial_barrier: Mutex<Option<Arc<tokio::sync::Barrier>>>,
    await_stale_client_frame: AtomicBool,
}

struct CombinedRelay {
    origin: String,
    state: Arc<CombinedRelayState>,
    task: JoinHandle<()>,
}

impl CombinedRelay {
    fn abort(&self) {
        self.task.abort();
    }
}

async fn spawn_combined_relay(
    acceptor: TlsAcceptor,
    mode: CombinedWsMode,
    fresh_token: String,
) -> CombinedRelay {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let state = Arc::new(CombinedRelayState {
        acceptor,
        mode,
        fresh_token,
        tcp_accepts: AtomicUsize::new(0),
        ws_dials: AtomicUsize::new(0),
        refreshes: AtomicUsize::new(0),
        auth_headers: Mutex::new(Vec::new()),
        inner_requests: Mutex::new(Vec::new()),
        diagnostics: Mutex::new(Vec::new()),
        stale_dial_barrier: Mutex::new(None),
        await_stale_client_frame: AtomicBool::new(false),
    });
    let task = tokio::spawn({
        let state = state.clone();
        async move {
            loop {
                let Ok((tcp, _)) = listener.accept().await else {
                    break;
                };
                let id = state.tcp_accepts.fetch_add(1, Ordering::SeqCst) + 1;
                let state = state.clone();
                tokio::spawn(async move {
                    let result = handle_combined_connection(tcp, state.clone(), id).await;
                    state
                        .diagnostics
                        .lock()
                        .unwrap()
                        .push(format!("connection={id} handler: {result:?}"));
                });
            }
        }
    });
    CombinedRelay {
        origin,
        state,
        task,
    }
}

async fn handle_combined_connection(
    tcp: TcpStream,
    state: Arc<CombinedRelayState>,
    id: usize,
) -> io::Result<()> {
    let mut peek = [0u8; 512];
    let n = tcp.peek(&mut peek).await?;
    state
        .diagnostics
        .lock()
        .unwrap()
        .push(format!("connection={id} accepted prefix length={n}"));
    if String::from_utf8_lossy(&peek[..n]).starts_with("GET ") {
        handle_combined_ws(tcp, state, id).await
    } else {
        handle_combined_http(tcp, state, id).await
    }
}

#[allow(clippy::result_large_err)]
async fn handle_combined_ws(
    tcp: TcpStream,
    state: Arc<CombinedRelayState>,
    id: usize,
) -> io::Result<()> {
    let seen_auth = Arc::new(Mutex::new(String::new()));
    let seen_auth_for_cb = seen_auth.clone();
    let state_for_cb = state.clone();
    let mode = state.mode;
    let result = accept_hdr_async(tcp, move |request: &Request, response: Response| {
        state_for_cb.ws_dials.fetch_add(1, Ordering::SeqCst);
        let path_ok = request.uri().path() == "/session/dial"
            && request
                .uri()
                .query()
                .map(|query| query.contains(INSTANCE_ID))
                .unwrap_or(false);
        let auth = request
            .headers()
            .get("authorization")
            .and_then(|value| value.to_str().ok())
            .unwrap_or("")
            .to_string();
        state_for_cb.diagnostics.lock().unwrap().push(format!(
            "connection={id} upgrade {}",
            if auth == format!("Bearer {}", state_for_cb.fresh_token) {
                "fresh"
            } else {
                "old"
            }
        ));
        *seen_auth_for_cb.lock().unwrap() = auth.clone();
        state_for_cb.auth_headers.lock().unwrap().push(auth);
        if !path_ok {
            let response: ErrorResponse = tokio_tungstenite::tungstenite::http::Response::builder()
                .status(400)
                .body(Some("bad path".to_string()))
                .unwrap();
            return Err(response);
        }
        if let CombinedWsMode::UpgradeReject(status) = mode {
            let response: ErrorResponse = tokio_tungstenite::tungstenite::http::Response::builder()
                .status(status)
                .body(Some("rejected".to_string()))
                .unwrap();
            return Err(response);
        }
        Ok(response)
    })
    .await;

    let mut ws = match result {
        Ok(ws) => ws,
        Err(error) => {
            state
                .diagnostics
                .lock()
                .unwrap()
                .push(format!("connection={id} upgrade error: {error:?}"));
            return Ok(());
        }
    };
    match mode {
        CombinedWsMode::AcceptAny
        | CombinedWsMode::OversizeResponse
        | CombinedWsMode::DropBeforeRequest
        | CombinedWsMode::DropPartialRequest
        | CombinedWsMode::DropCompleteRequest
        | CombinedWsMode::ResponseAssembledBytes(_) => {}
        CombinedWsMode::FreshOnly => {
            let expected = format!("Bearer {}", state.fresh_token);
            if *seen_auth.lock().unwrap() != expected {
                if state.await_stale_client_frame.load(Ordering::SeqCst) {
                    let mut byte = [0u8; 1];
                    let n = ws.get_ref().peek(&mut byte).await?;
                    assert_eq!(n, 1);
                    state.diagnostics.lock().unwrap().push(format!(
                        "connection={id} stale client frame pending before rejection"
                    ));
                }
                let barrier = state.stale_dial_barrier.lock().unwrap().clone();
                if let Some(barrier) = barrier {
                    if barrier.wait().await.is_leader() {
                        *state.stale_dial_barrier.lock().unwrap() = None;
                    }
                }
                ws.send(Message::Close(Some(CloseFrame {
                    code: CloseCode::from(4401),
                    reason: "".into(),
                })))
                .await
                .map_err(io::Error::other)?;
                state.diagnostics.lock().unwrap().push(format!(
                    "connection={id} unauthorized close flushed; drain peer"
                ));
                return drain_fixture_close(&mut ws).await;
            }
        }
        CombinedWsMode::AlwaysUnauthorized => {
            ws.send(Message::Close(Some(CloseFrame {
                code: CloseCode::from(4401),
                reason: "".into(),
            })))
            .await
            .map_err(io::Error::other)?;
            return drain_fixture_close(&mut ws).await;
        }
        CombinedWsMode::Close(code) => {
            ws.send(Message::Close(Some(CloseFrame {
                code: CloseCode::from(code),
                reason: "".into(),
            })))
            .await
            .map_err(io::Error::other)?;
            return drain_fixture_close(&mut ws).await;
        }
        CombinedWsMode::UpgradeReject(_) => return Ok(()),
    }

    if state.ws_dials.load(Ordering::SeqCst) == 1 {
        match mode {
            CombinedWsMode::DropBeforeRequest => return Ok(()),
            CombinedWsMode::DropPartialRequest | CombinedWsMode::DropCompleteRequest => {
                let (relay_side, server_side) = tokio::io::duplex(4096);
                tokio::spawn(async move {
                    let _ = pump_ws(ws, relay_side, None).await;
                });
                drop_stream_after_request(
                    server_side,
                    state.acceptor.clone(),
                    matches!(mode, CombinedWsMode::DropPartialRequest),
                )
                .await;
                return Ok(());
            }
            _ => {}
        }
    }

    let (relay_side, server_side) = tokio::io::duplex(4096);
    tokio::spawn({
        let state = state.clone();
        async move {
            let result = pump_ws(ws, relay_side, None).await;
            state
                .diagnostics
                .lock()
                .unwrap()
                .push(format!("connection={id} pump: {result:?}"));
        }
    });
    let body = match mode {
        CombinedWsMode::OversizeResponse => {
            Box::leak(vec![b'x'; 64 * 1024 + 1].into_boxed_slice()) as &'static [u8]
        }
        CombinedWsMode::ResponseAssembledBytes(total) => {
            Box::leak(body_for_assembled_response(total).into_boxed_slice()) as &'static [u8]
        }
        _ => b"{\"status\":\"ok\"}",
    };
    let request = serve_stream_response_observed(
        server_side,
        state.acceptor.clone(),
        "200 OK",
        body,
        Some((&state.diagnostics, id)),
    )
    .await?;
    state.diagnostics.lock().unwrap().push(format!(
        "connection={id} inner response flushed and shutdown"
    ));
    state.inner_requests.lock().unwrap().push(request);
    Ok(())
}

async fn drop_stream_after_request<S>(stream: S, acceptor: TlsAcceptor, partial: bool)
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let mut tls = acceptor.accept(stream).await.unwrap();
    if partial {
        let mut one_byte = [0u8; 1];
        let _ = tls.read(&mut one_byte).await.unwrap();
        return;
    }

    let mut decoder = FrameDecoder::new();
    let mut closed = false;
    let mut buf = [0u8; 4096];
    while !closed {
        let read = tls.read(&mut buf).await.unwrap();
        if read == 0 {
            return;
        }
        decoder.feed(&buf[..read]);
        for frame in decoder.drain().unwrap() {
            closed |= frame.flags & FLAG_CLOSE != 0;
        }
    }
}

async fn handle_combined_http(
    mut tcp: TcpStream,
    state: Arc<CombinedRelayState>,
    id: usize,
) -> io::Result<()> {
    let raw = read_http_request(&mut tcp).await?;
    let text = String::from_utf8_lossy(&raw);
    let path = text
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .unwrap_or("/");
    if path == "/token/refresh" {
        state
            .diagnostics
            .lock()
            .unwrap()
            .push(format!("connection={id} refresh request"));
        state.refreshes.fetch_add(1, Ordering::SeqCst);
        write_json(
            &mut tcp,
            200,
            json!({
                "device_token": state.fresh_token,
            }),
        )
        .await?;
    } else {
        write_json(&mut tcp, 404, json!({"error":"not_found"})).await?;
    }
    let _ = tcp.shutdown().await;
    Ok(())
}

async fn read_http_request<S>(stream: &mut S) -> io::Result<Vec<u8>>
where
    S: AsyncRead + Unpin,
{
    let mut raw = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        let n = stream.read(&mut buf).await?;
        if n == 0 {
            return Ok(raw);
        }
        raw.extend_from_slice(&buf[..n]);
        if request_complete(&raw) {
            return Ok(raw);
        }
    }
}

fn request_head_len(raw: &[u8]) -> Option<usize> {
    raw.windows(4)
        .position(|window| window == b"\r\n\r\n")
        .map(|position| position + 4)
}

fn request_complete(raw: &[u8]) -> bool {
    let Some(head_len) = request_head_len(raw) else {
        return false;
    };
    let head = String::from_utf8_lossy(&raw[..head_len - 4]);
    let len = head
        .lines()
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("content-length")
                .then(|| value.trim().parse::<usize>().ok())
                .flatten()
        })
        .unwrap_or(0);
    raw.len() >= head_len + len
}

async fn write_json<S>(stream: &mut S, status: u16, body: serde_json::Value) -> io::Result<()>
where
    S: AsyncWrite + Unpin,
{
    let body = body.to_string();
    let reason = if status == 200 { "OK" } else { "ERR" };
    let response = format!(
        "HTTP/1.1 {status} {reason}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(response.as_bytes()).await?;
    stream.flush().await
}

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty()
        && haystack
            .windows(needle.len())
            .any(|window| window == needle)
}

fn deterministic_bytes(len: usize) -> Vec<u8> {
    (0..len)
        .map(|i| ((i.wrapping_mul(31) + (i / 7)) % 251) as u8)
        .collect()
}

fn rebuild_captured_request(raw: &[u8]) -> Vec<u8> {
    let head_len = request_head_len(raw).expect("captured request must contain an HTTP head");
    let head = std::str::from_utf8(&raw[..head_len - 4]).unwrap();
    let mut lines = head.split("\r\n");
    let request_line = lines.next().unwrap();
    let mut request_parts = request_line.split_whitespace();
    let method = request_parts.next().unwrap();
    let path = request_parts.next().unwrap();
    assert_eq!(request_parts.next(), Some("HTTP/1.1"));
    assert_eq!(request_parts.next(), None);
    let headers = lines
        .map(|line| {
            let (name, value) = line.split_once(':').unwrap();
            (name.to_string(), value.trim_start().to_string())
        })
        .collect::<Vec<_>>();
    http::build_request(method, path, &headers, &raw[head_len..])
}

fn full_request_len_from_captured_head(raw: &[u8]) -> usize {
    let head_len = request_head_len(raw).expect("captured request must contain an HTTP head");
    let head = std::str::from_utf8(&raw[..head_len - 4]).unwrap();
    let content_length = head
        .split("\r\n")
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("content-length")
                .then(|| value.trim().parse::<usize>().unwrap())
        })
        .expect("captured request must contain content-length");
    head_len + content_length
}

#[derive(Debug, PartialEq, Eq)]
struct CompleteClientOutcome {
    status: IngestStatus,
    path: TransportPath,
    attempts: u32,
}

#[derive(Debug, PartialEq, Eq)]
enum InterruptedClientOutcome {
    Transport(String),
}

fn production_ingest_files() -> Vec<FilePart> {
    vec![FilePart {
        filename: "display_1_screen.mp4".into(),
        content_type: "video/mp4".into(),
        bytes: deterministic_bytes(INITIAL_WINDOW + RECOMMENDED_CHUNK + 17),
    }]
}

async fn relay_client_with_response(
    status: &'static str,
    body: &'static [u8],
) -> (ObserverClient, JoinHandle<Vec<u8>>) {
    let (pin, acceptor) = tls_pair_with_pin();
    let (origin, server) = spawn_response_relay(acceptor, status, body, None, 4096).await;
    let token = mint_jwt(epoch_secs(), epoch_secs() + 10_000);
    let client = ObserverClient::new(
        observer_relay_only_credential(pin, origin, token),
        Arc::new(std::sync::atomic::AtomicBool::new(true)),
    )
    .unwrap();
    (client, server)
}

async fn run_complete_observer_ingest(
    observer: Option<Arc<OperationObserver>>,
    token: String,
) -> (RelayRequestArtifacts, CompleteClientOutcome) {
    let (pin, acceptor) = tls_pair_with_pin();
    let (origin, server) = spawn_flow_relay(acceptor).await;
    let (_dir, client) = relay_client(observer_relay_credential(pin, 9, origin, token));
    let client = client.with_observer(observer);
    let (response, metadata) = client
        .ingest("143000_300", "20260729", production_ingest_files(), None)
        .await
        .unwrap();
    let artifacts = server.await.unwrap();
    (
        artifacts,
        CompleteClientOutcome {
            status: response.status,
            path: metadata.path,
            attempts: metadata.attempts,
        },
    )
}

async fn run_interrupted_observer_ingest(
    observer: Option<Arc<OperationObserver>>,
    token: String,
) -> (RelayRequestArtifacts, InterruptedClientOutcome) {
    let (pin, acceptor) = tls_pair_with_pin();
    let (origin, server) = spawn_interrupted_flow_relay(acceptor).await;
    let (_dir, client) = relay_client(observer_relay_credential(pin, 9, origin, token));
    let client = client.with_observer(observer);
    let error = client
        .ingest("143000_300", "20260729", production_ingest_files(), None)
        .await
        .unwrap_err();
    let outcome = match &error {
        RouteError::Transport(err) => {
            assert!(
                matches!(err, TransportError::Io(e) if e.kind() == io::ErrorKind::ConnectionRefused)
            );
            InterruptedClientOutcome::Transport(transport_error_code(err))
        }
        RouteError::AwaitingConfirmation => panic!("unexpected AwaitingConfirmation"),
    };
    let artifacts = server.await.unwrap();
    (artifacts, outcome)
}

#[allow(clippy::result_large_err)]
fn reject_upgrade(status: u16) -> impl Fn(&Request, Response) -> Result<Response, ErrorResponse> {
    move |_request: &Request, _response: Response| {
        let response: ErrorResponse = tokio_tungstenite::tungstenite::http::Response::builder()
            .status(status)
            .body(Some("rejected".to_string()))
            .unwrap();
        Err(response)
    }
}

#[tokio::test]
async fn relay_round_trips_small_body() {
    let (config, acceptor) = tls_pair();
    let (origin, server) =
        spawn_response_relay(acceptor, "200 OK", b"{\"status\":\"ok\"}", None, 4096).await;

    let response = request_once_relay(
        config,
        &origin,
        "inst-small",
        RELAY_TOKEN,
        "POST",
        "/transport/small",
        &[("Content-Type".to_string(), "application/json".to_string())],
        b"{\"device\":\"win\"}",
    )
    .await
    .expect("relay request should round-trip");

    assert_eq!(response.status, 200);
    assert_eq!(response.body_text(), "{\"status\":\"ok\"}");
    let received = server.await.unwrap();
    let received_text = String::from_utf8_lossy(&received);
    assert!(received_text.starts_with("POST /transport/small HTTP/1.1\r\n"));
    assert!(received_text.ends_with("{\"device\":\"win\"}"));
}

#[tokio::test]
async fn observer_contract_authority_relay_v3_operations_have_identical_mtls_only_policy() {
    let day = "20260820";
    let segment = "080000_600";
    let filenames = ["screen.mp4", "audio.flac"];
    let (client, server) =
        relay_client_with_response("200 OK", br#"{"status":"ok","segment":"080000_600"}"#).await;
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

    let (client, server) =
        relay_client_with_response("200 OK", br#"{"days":{"20260820":{"segments":1}}}"#).await;
    client.ingest_manifest().await.unwrap();
    assert!(v3_read_capture_matches(
        &server.await.unwrap(),
        "GET",
        "/app/devices/ingest/manifest"
    ));

    let (client, server) =
        relay_client_with_response("200 OK", br#"{"version":1,"day":"20260820","segments":{}}"#)
            .await;
    client.ingest_manifest_day(day).await.unwrap();
    assert!(v3_read_capture_matches(
        &server.await.unwrap(),
        "GET",
        "/app/devices/ingest/manifest/20260820"
    ));

    let (client, server) =
        relay_client_with_response("200 OK", br#"{"items":[],"total":0,"protocol_version":3}"#)
            .await;
    client.list_segments(day).await.unwrap();
    assert!(v3_read_capture_matches(
        &server.await.unwrap(),
        "GET",
        "/app/devices/ingest/segments/20260820"
    ));
}

#[tokio::test]
async fn observer_contract_authority_relay_status_vectors_use_documented_http_mapping() {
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
        let (client, server) = relay_client_with_response(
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
        assert!(v3_upload_capture_matches(
            &server.await.unwrap(),
            "20260820",
            "080000_600",
            &["status.wav"]
        ));
    }
    assert_eq!(exercised, 5);
}

#[tokio::test]
async fn observer_contract_authority_relay_v3_reads_fail_closed_on_non_success() {
    for status in [403, 500] {
        let text: &'static str = Box::leak(format!("{status} Rejected").into_boxed_str());
        let (client, server) = relay_client_with_response(text, br#"{}"#).await;
        assert!(matches!(
            client.ingest_manifest().await,
            Err(RouteError::Transport(TransportError::Rejected { status: actual, .. })) if actual == status
        ));
        assert!(v3_read_capture_matches(
            &server.await.unwrap(),
            "GET",
            "/app/devices/ingest/manifest"
        ));

        let (client, server) = relay_client_with_response(text, br#"{}"#).await;
        assert!(matches!(
            client.ingest_manifest_day("20260820").await,
            Err(RouteError::Transport(TransportError::Rejected { status: actual, .. })) if actual == status
        ));
        assert!(v3_read_capture_matches(
            &server.await.unwrap(),
            "GET",
            "/app/devices/ingest/manifest/20260820"
        ));

        let (client, server) = relay_client_with_response(text, br#"{}"#).await;
        assert!(matches!(
            client.list_segments("20260820").await,
            Err(RouteError::Transport(TransportError::Rejected { status: actual, .. })) if actual == status
        ));
        assert!(v3_read_capture_matches(
            &server.await.unwrap(),
            "GET",
            "/app/devices/ingest/segments/20260820"
        ));
    }
}

#[tokio::test]
async fn relay_streams_multi_mib_body_under_flow_control() {
    let (config, acceptor) = tls_pair();
    let (origin, server) = spawn_flow_relay(acceptor).await;
    let big_body = vec![0x7Cu8; INITIAL_WINDOW * 2 + INITIAL_WINDOW / 2 + 123];

    let response = request_once_relay(
        config,
        &origin,
        "inst-flow",
        RELAY_TOKEN,
        "POST",
        "/app/devices/ingest",
        &[(
            "Content-Type".to_string(),
            "application/octet-stream".to_string(),
        )],
        &big_body,
    )
    .await
    .expect("relay must preserve the windowed upload over partial byte reads");

    assert_eq!(response.status, 200);
    assert_eq!(response.body_text(), "{\"status\":\"ok\"}");
    let artifacts = server.await.unwrap();
    let received = artifacts.request_bytes;
    assert!(
        received.len() > INITIAL_WINDOW * 2,
        "server should receive the whole multi-MiB request, got {} bytes",
        received.len()
    );
    assert!(received.ends_with(&big_body));
}

#[tokio::test]
async fn relay_reassembles_large_response_across_partial_frames() {
    let (config, acceptor) = tls_pair();
    let expected_body = deterministic_bytes(LARGE_RESPONSE_BYTES);
    let (origin, server, sent_frame_sizes) =
        spawn_large_response_relay(acceptor, expected_body.clone()).await;

    let response = request_once_relay(
        config,
        &origin,
        "inst-large-response",
        RELAY_TOKEN,
        "GET",
        "/large-response",
        &[],
        b"",
    )
    .await
    .expect("large relay response should round-trip");

    assert_eq!(response.status, 200);
    assert_eq!(response.body, expected_body);
    assert!(
        sent_frame_sizes
            .lock()
            .unwrap()
            .iter()
            .any(|size| *size > CARRIER_READ_BUF_BYTES),
        "test must deliver at least one inbound WS frame larger than the carrier read buffer"
    );
    let received = server.await.unwrap();
    let received_text = String::from_utf8_lossy(&received);
    assert!(received_text.starts_with("GET /large-response HTTP/1.1\r\n"));
}

#[tokio::test]
async fn relay_is_blind_to_inner_http_and_tokens() {
    let (config, acceptor) = tls_pair();
    let captured = Arc::new(Mutex::new(Vec::new()));
    let instance_id = "instance-blind";
    let token = "blind-token-secret";
    let (origin, server) = spawn_response_relay(
        acceptor,
        "200 OK",
        b"{\"status\":\"ok\"}",
        Some(captured.clone()),
        4096,
    )
    .await;

    let response = request_once_relay(
        config,
        &origin,
        instance_id,
        token,
        "POST",
        "/transport/blind",
        &[("X-Private-Probe".to_string(), "private-value".to_string())],
        b"{\"device\":\"win\"}",
    )
    .await
    .expect("relay request should round-trip");
    assert_eq!(response.status, 200);
    let _ = server.await.unwrap();

    let captured = captured.lock().unwrap().clone();
    assert!(captured.len() > 6, "expected a captured TLS record");
    assert_eq!(
        captured[0], 0x16,
        "first WS binary payload is a TLS handshake record"
    );
    assert_eq!(
        captured[5], 0x01,
        "first TLS handshake message is ClientHello"
    );
    assert!(!contains_bytes(&captured, b"POST"));
    assert!(!contains_bytes(&captured, token.as_bytes()));
    assert!(!contains_bytes(&captured, b"X-Private-Probe"));
    assert!(!contains_bytes(&captured, instance_id.as_bytes()));
}

#[tokio::test]
async fn relay_wrong_inner_pin_stays_tls_error() {
    let (cert, key) = self_signed();
    let acceptor = TlsAcceptor::from(Arc::new(server_config(cert, key)));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let _server = tokio::spawn(async move {
        let stream = accept_relay_stream(listener, None, 4096).await;
        let _ = acceptor.accept(stream).await;
    });

    let wrong_pin = vec![0xFFu8; 16];
    let result = request_once_relay(
        client_config(&wrong_pin),
        &origin,
        "inst-wrong-pin",
        RELAY_TOKEN,
        "GET",
        "/healthz",
        &[],
        b"",
    )
    .await;

    match result {
        Err(spl_transport::TransportError::Tls(_)) => {}
        Err(spl_transport::TransportError::Relay(err)) => {
            panic!("wrong pin must not map to relay error: {err:?}")
        }
        Err(other) => panic!("wrong pin should surface as TLS, got {other:?}"),
        Ok(response) => panic!("wrong pin unexpectedly succeeded: {response:?}"),
    }
}

#[tokio::test]
async fn relay_upgrade_reject_maps_http_statuses() {
    for (status, expected) in [
        (503, RelayError::HomeOffline),
        (402, RelayError::Unpaid),
        (401, RelayError::Unauthorized),
        (404, RelayError::UnknownInstance),
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!(
            "ws://{}/session/dial?instance=inst",
            listener.local_addr().unwrap()
        );
        let server = tokio::spawn(async move {
            let (tcp, _) = listener.accept().await.unwrap();
            let _ = accept_hdr_async(tcp, reject_upgrade(status)).await;
        });

        let result = dial_relay_ws(&url, RELAY_TOKEN, unused_outer_config()).await;
        assert_relay_error(result, expected);
        server.await.unwrap();
    }
}

#[tokio::test]
async fn relay_post_upgrade_close_maps_codes() {
    for (code, expected) in [
        (4401, RelayError::Unauthorized),
        (4402, RelayError::Unpaid),
        (1009, RelayError::Overflow),
        (1012, RelayError::Abnormal),
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!(
            "ws://{}/session/dial?instance=inst",
            listener.local_addr().unwrap()
        );
        let server = tokio::spawn(async move {
            let (tcp, _) = listener.accept().await.unwrap();
            let mut ws = accept_async(tcp).await.unwrap();
            ws.send(Message::Close(Some(CloseFrame {
                code: CloseCode::from(code),
                reason: "".into(),
            })))
            .await
            .unwrap();
            let drained = drain_fixture_close(&mut ws).await;
            eprintln!("relay close {code}: {drained:?}");
        });

        let ws = dial_relay_ws(&url, RELAY_TOKEN, unused_outer_config())
            .await
            .unwrap();
        let result = request_once_over_ws(
            ws,
            client_config(&[0xAA; 16]),
            Duration::from_secs(5),
            "GET",
            "/healthz",
            &[],
            b"",
        )
        .await;
        assert_relay_error(result, expected);
        server.await.unwrap();
    }
}

#[tokio::test]
async fn relay_abnormal_drop_maps_to_abnormal() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!(
        "ws://{}/session/dial?instance=inst",
        listener.local_addr().unwrap()
    );
    let server = tokio::spawn(async move {
        let (tcp, _) = listener.accept().await.unwrap();
        let ws = accept_async(tcp).await.unwrap();
        drop(ws);
    });

    let ws = dial_relay_ws(&url, RELAY_TOKEN, unused_outer_config())
        .await
        .unwrap();
    let result = request_once_over_ws(
        ws,
        client_config(&[0xAA; 16]),
        Duration::from_secs(5),
        "GET",
        "/healthz",
        &[],
        b"",
    )
    .await;

    assert_relay_error(result, RelayError::Abnormal);
    server.await.unwrap();
}

#[tokio::test]
async fn relay_inner_handshake_stall_maps_to_stalled() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!(
        "ws://{}/session/dial?instance=inst",
        listener.local_addr().unwrap()
    );
    let server = tokio::spawn(async move {
        let (tcp, _) = listener.accept().await.unwrap();
        let mut ws = accept_async(tcp).await.unwrap();
        let _ = ws.next().await;
        tokio::time::sleep(Duration::from_secs(5)).await;
    });

    let ws = dial_relay_ws(&url, RELAY_TOKEN, unused_outer_config())
        .await
        .unwrap();
    let result = request_once_over_ws(
        ws,
        client_config(&[0xAA; 16]),
        Duration::from_millis(200),
        "GET",
        "/healthz",
        &[],
        b"",
    )
    .await;

    assert_relay_error(result, RelayError::Stalled);
    server.abort();
}

#[tokio::test]
async fn relay_inner_app_503_returns_http_response_not_home_offline() {
    let (config, acceptor) = tls_pair();
    let (origin, server) = spawn_response_relay(
        acceptor,
        "503 Service Unavailable",
        b"{\"error\":\"busy\"}",
        None,
        4096,
    )
    .await;

    let response: HttpResponse = request_once_relay(
        config,
        &origin,
        "inst-inner-503",
        RELAY_TOKEN,
        "GET",
        "/app/devices/ingest",
        &[],
        b"",
    )
    .await
    .expect("inner app 503 stays an HTTP response inside the tunnel");

    assert_eq!(response.status, 503);
    assert!(!response.is_success());
    assert_eq!(response.body_text(), "{\"error\":\"busy\"}");
    let _ = server.await.unwrap();
}

#[tokio::test]
async fn relay_fallbacks_after_lan_unreachable() {
    let (pin, acceptor) = tls_pair_with_pin();
    let now = epoch_secs();
    let token = mint_jwt(now, now + 10_000);
    let relay = spawn_combined_relay(acceptor, CombinedWsMode::AcceptAny, token.clone()).await;
    let (_dir, client) = relay_client(observer_relay_credential(
        pin,
        9,
        relay.origin.clone(),
        token,
    ));

    relay_probe(&client).await.unwrap();

    let requests = relay.state.inner_requests.lock().unwrap();
    assert_eq!(requests.len(), 1);
    let request_text = String::from_utf8_lossy(&requests[0]);
    assert!(request_text.starts_with("POST /app/devices/ingest HTTP/1.1\r\n"));
    relay.abort();
}

/// The operation observer reports the exact production ingest request without
/// changing anything visible to the relay fixture.
#[tokio::test]
async fn relay_observer_is_inert_and_reports_every_byte_of_a_complete_production_ingest() {
    let token = mint_jwt(epoch_secs(), epoch_secs() + 10_000);
    let observed = OperationObserver::new();
    let unattached = OperationObserver::new();

    let (observed_artifacts, observed_outcome) =
        run_complete_observer_ingest(Some(observed.clone()), token.clone()).await;
    let (unobserved_artifacts, unobserved_outcome) =
        run_complete_observer_ingest(None, token).await;

    assert_eq!(observed_artifacts, unobserved_artifacts);
    assert_eq!(observed_outcome, unobserved_outcome);
    assert_eq!(observed_outcome.status, IngestStatus::Ok);
    assert_eq!(observed_outcome.path, TransportPath::Relay);
    assert_eq!(
        u64::from(observed_outcome.attempts),
        OBSERVER_CLIENT_PRODUCTION_DIAL_ATTEMPTS
    );

    assert!(observed_artifacts.head_boundary_found);
    assert!(observed_artifacts.saw_request_close);
    assert!(observed_artifacts.sent_terminal_response);
    assert_eq!(observed_artifacts.tcp_accepts, 1);
    assert_eq!(observed_artifacts.ws_dials, 1);
    assert_eq!(observed_artifacts.inner_requests, 1);

    let rebuilt = rebuild_captured_request(&observed_artifacts.request_bytes);
    assert_eq!(rebuilt, observed_artifacts.request_bytes);
    assert_eq!(observed_artifacts.request_bytes.len(), rebuilt.len());

    let counts = observed.snapshot();
    assert_eq!(
        counts.dial_attempts,
        OBSERVER_CLIENT_PRODUCTION_DIAL_ATTEMPTS
    );
    assert_eq!(counts.request_bytes_sent, rebuilt.len() as u64);
    assert!(counts.close_completed);
    assert_eq!(counts.direct_successes, 0);
    assert_eq!(counts.relay_successes, 1);
    assert_eq!(
        unattached.snapshot(),
        OperationSnapshot {
            dial_attempts: 0,
            direct_successes: 0,
            relay_successes: 0,
            request_bytes_sent: 0,
            close_completed: false,
            selected_path: None,
            enrollment_events: 0,
            legacy_enrollment_possible: false,
        }
    );
}

/// The one-shot relay sends 4402 mid-ingest and accepts one WebSocket.
/// A later dial hits the closed TCP listener before a WebSocket upgrade.
/// Compare the resulting refusal and partial progress with and without observation.
#[tokio::test]
async fn relay_observer_is_inert_and_reports_progress_for_the_only_one_attempt_close_4402() {
    let token = mint_jwt(epoch_secs(), epoch_secs() + 10_000);
    let observed = OperationObserver::new();
    let unattached = OperationObserver::new();

    let (observed_artifacts, observed_outcome) =
        run_interrupted_observer_ingest(Some(observed.clone()), token.clone()).await;
    let (unobserved_artifacts, unobserved_outcome) =
        run_interrupted_observer_ingest(None, token).await;

    assert_eq!(observed_artifacts, unobserved_artifacts);
    assert_eq!(observed_outcome, unobserved_outcome);
    assert_eq!(
        observed_outcome,
        InterruptedClientOutcome::Transport("io".to_string())
    );

    assert!(observed_artifacts.head_boundary_found);
    assert!(!observed_artifacts.saw_request_close);
    assert!(!observed_artifacts.sent_terminal_response);
    assert_eq!(observed_artifacts.tcp_accepts, 1);
    assert_eq!(
        observed_artifacts.ws_dials, 1,
        "the fixture's WS dial count is the authoritative relay-attempt count"
    );
    assert_eq!(observed_artifacts.inner_requests, 1);

    let encoded_head_len = request_head_len(&observed_artifacts.request_bytes).unwrap();
    let full_http_request_len =
        full_request_len_from_captured_head(&observed_artifacts.request_bytes);
    let counts = observed.snapshot();
    assert_eq!(
        counts.dial_attempts,
        OBSERVER_CLIENT_PRODUCTION_DIAL_ATTEMPTS + 1
    );

    assert!(
        encoded_head_len < counts.request_bytes_sent as usize,
        "at least one request-body byte must be reported before interruption"
    );
    assert!(
        (counts.request_bytes_sent as usize) < full_http_request_len,
        "the interrupted request must not report the unsent tail"
    );
    assert!(!counts.close_completed);
    assert_eq!(
        counts.request_bytes_sent as usize,
        observed_artifacts.request_bytes.len()
    );
    assert_eq!(
        observed_artifacts.request_bytes.len(),
        INITIAL_WINDOW,
        "the no-WINDOW fixture deterministically exhausts only the initial credit"
    );
    assert!(
        counts.request_bytes_sent >= RECOMMENDED_CHUNK as u64,
        "the first full 64 KiB request DATA frame must be visible"
    );
    assert_eq!(counts.direct_successes, 0);
    assert_eq!(counts.relay_successes, 0);
    assert_eq!(
        unattached.snapshot(),
        OperationSnapshot {
            dial_attempts: 0,
            direct_successes: 0,
            relay_successes: 0,
            request_bytes_sent: 0,
            close_completed: false,
            selected_path: None,
            enrollment_events: 0,
            legacy_enrollment_possible: false,
        }
    );
}

#[tokio::test]
async fn relay_only_credential_can_be_disabled_without_retaining_an_old_adapter() {
    let (pin, _acceptor) = tls_pair_with_pin();
    let mut credential =
        observer_relay_credential(pin, 7657, "http://127.0.0.1:1".into(), mint_jwt(100, 200));
    credential.endpoints.clear();
    let client = Arc::new(
        ObserverClient::new(
            credential.clone(),
            Arc::new(std::sync::atomic::AtomicBool::new(true)),
        )
        .unwrap(),
    );
    let slot = pl_transport_win::client::ClientSlot::new(client);
    let cas = slot.load().current_cas_key().unwrap();
    slot.disable_relay();
    credential.relay_origin = None;
    credential.device_token = None;
    credential.device_token_expires_at = None;
    assert!(matches!(
        slot.replace_from_incumbent(
            credential,
            cas,
            pl_transport_win::client::RelayEligibility::FromCredential,
        ),
        Err(TransportError::NoEndpoint)
    ));
    assert!(matches!(
        slot.load().ingest_manifest().await,
        Err(RouteError::Transport(TransportError::RelayDisabled))
    ));
}

#[tokio::test]
async fn relay_only_credential_constructs_and_reaches_relay() {
    let (pin, acceptor) = tls_pair_with_pin();
    let now = epoch_secs();
    let relay = spawn_combined_relay(
        acceptor,
        CombinedWsMode::AcceptAny,
        mint_jwt(now, now + 10_000),
    )
    .await;
    let mut credential =
        observer_relay_credential(pin, 9, relay.origin.clone(), mint_jwt(now, now + 10_000));
    credential.endpoints.clear();

    let (_dir, client) = relay_client(credential);
    relay_probe(&client).await.unwrap();
    assert_eq!(relay.state.ws_dials.load(Ordering::SeqCst), 1);
    relay.abort();
}

#[tokio::test]
async fn relay_replay_safe_helper_retries_before_and_during_request_writes() {
    for mode in [
        CombinedWsMode::DropBeforeRequest,
        CombinedWsMode::DropPartialRequest,
    ] {
        let (pin, acceptor) = tls_pair_with_pin();
        let now = epoch_secs();
        let token = mint_jwt(now, now + 10_000);
        let relay = spawn_combined_relay(acceptor, mode, token.clone()).await;
        let mut credential = observer_relay_credential(pin, 9, relay.origin.clone(), token);
        credential.endpoints.clear();
        let (_dir, client) = relay_client(credential);

        relay_probe(&client).await.unwrap();
        assert!(
            relay.state.ws_dials.load(Ordering::SeqCst) > 1,
            "ReplaySafe ingest did not retry through relay"
        );
        relay.abort();
    }
}

#[tokio::test]
async fn relay_forbid_after_write_put_never_retries_partial_or_complete_request() {
    for mode in [
        CombinedWsMode::DropPartialRequest,
        CombinedWsMode::DropCompleteRequest,
    ] {
        let (pin, acceptor) = tls_pair_with_pin();
        let now = epoch_secs();
        let token = mint_jwt(now, now + 10_000);
        let relay = spawn_combined_relay(acceptor, mode, token.clone()).await;
        let mut credential = observer_relay_credential(pin, 9, relay.origin.clone(), token);
        credential.endpoints.clear();
        let (_dir, client) = relay_client(credential);

        let error = client
            .put_clients_self(br#"{"label":"relay"}"#)
            .await
            .unwrap_err();
        assert!(matches!(error, TransportError::ReplayUnsafe));
        assert_eq!(transport_error_code(&error), "replay_unsafe");
        assert_eq!(
            relay.state.ws_dials.load(Ordering::SeqCst),
            1,
            "ForbidAfterWrite PUT retried through relay"
        );
        relay.abort();
    }
}

#[tokio::test]
async fn relay_get_clients_self_accepts_exact_assembled_cap_and_rejects_cap_plus_one() {
    for (assembled_len, expects_success) in [(64 * 1024, true), (64 * 1024 + 1, false)] {
        let (pin, acceptor) = tls_pair_with_pin();
        let now = epoch_secs();
        let token = mint_jwt(now, now + 10_000);
        let relay = spawn_combined_relay(
            acceptor,
            CombinedWsMode::ResponseAssembledBytes(assembled_len),
            token.clone(),
        )
        .await;
        let mut credential = observer_relay_credential(pin, 9, relay.origin.clone(), token);
        credential.endpoints.clear();
        let (_dir, client) = relay_client(credential);

        let result = client.get_clients_self().await;
        if expects_success {
            assert!(
                result.is_ok(),
                "exact assembled cap was rejected: {result:?}"
            );
        } else {
            assert!(matches!(
                result,
                Err(TransportError::Mux(MuxError::CapExceeded))
            ));
        }
        assert!(
            relay.state.ws_dials.load(Ordering::SeqCst) > 0,
            "relay-only production helper did not physically dial the relay"
        );
        relay.abort();
    }
}

#[tokio::test]
async fn shared_observer_aggregates_direct_then_relay_production_helpers() {
    let observer = OperationObserver::new();

    let (direct_pin, direct_acceptor) = tls_pair_with_pin();
    let direct_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let direct_port = direct_listener.local_addr().unwrap().port();
    let direct_dials = Arc::new(AtomicUsize::new(0));
    let direct_server = tokio::spawn({
        let direct_dials = direct_dials.clone();
        async move {
            let (tcp, _) = direct_listener.accept().await.unwrap();
            direct_dials.fetch_add(1, Ordering::SeqCst);
            serve_stream_response(
                tcp,
                direct_acceptor,
                "200 OK",
                br#"{"items":[],"total":0,"protocol_version":3}"#,
            )
            .await
        }
    });
    let now = epoch_secs();
    let mut direct_credential = observer_relay_credential(
        direct_pin,
        direct_port,
        "http://127.0.0.1:1".into(),
        mint_jwt(now, now + 10_000),
    );
    direct_credential.relay_origin = None;
    direct_credential.device_token = None;
    direct_credential.device_token_expires_at = None;
    let (_direct_dir, direct_client) = relay_client(direct_credential);
    let direct_client = direct_client.with_observer(Some(observer.clone()));
    direct_client.list_segments("20260729").await.unwrap();
    let _ = direct_server.await.unwrap();

    let (relay_pin, relay_acceptor) = tls_pair_with_pin();
    let token = mint_jwt(now, now + 10_000);
    let relay =
        spawn_combined_relay(relay_acceptor, CombinedWsMode::AcceptAny, token.clone()).await;
    let mut relay_credential = observer_relay_credential(relay_pin, 9, relay.origin.clone(), token);
    relay_credential.endpoints.clear();
    let (_relay_dir, relay_observer_client) = relay_client(relay_credential);
    let relay_observer_client = relay_observer_client.with_observer(Some(observer.clone()));
    relay_probe(&relay_observer_client).await.unwrap();

    let snapshot = observer.snapshot();
    let physical_dials = direct_dials.load(Ordering::SeqCst) as u64
        + relay.state.ws_dials.load(Ordering::SeqCst) as u64;
    assert_eq!(snapshot.direct_successes, 1);
    assert_eq!(snapshot.relay_successes, 1);
    assert_eq!(snapshot.dial_attempts, physical_dials);
    assert_eq!(snapshot.selected_path, Some(SelectedPath::Relay));

    let failed_observer = OperationObserver::new();
    let (failure_pin, failure_acceptor) = tls_pair_with_pin();
    let failure_token = mint_jwt(now, now + 10_000);
    let failing_relay = spawn_combined_relay(
        failure_acceptor,
        CombinedWsMode::DropCompleteRequest,
        failure_token.clone(),
    )
    .await;
    let mut failing_credential =
        observer_relay_credential(failure_pin, 9, failing_relay.origin.clone(), failure_token);
    failing_credential.endpoints.clear();
    let (_failing_dir, failing_client) = relay_client(failing_credential);
    let failing_client = failing_client.with_observer(Some(failed_observer.clone()));
    assert!(matches!(
        failing_client
            .put_clients_self(br#"{"label":"failed"}"#)
            .await,
        Err(TransportError::ReplayUnsafe)
    ));
    assert_eq!(failed_observer.snapshot().selected_path, None);
    failing_relay.abort();
    relay.abort();
}

#[tokio::test]
async fn relay_proactive_refresh_before_first_dial() {
    let (pin, acceptor) = tls_pair_with_pin();
    let now = epoch_secs();
    let old_token = mint_jwt(100, 200);
    let fresh_token = mint_jwt(now, now + 10_000);
    let relay =
        spawn_combined_relay(acceptor, CombinedWsMode::FreshOnly, fresh_token.clone()).await;
    let (_dir, client) = relay_client(observer_relay_only_credential(
        pin,
        relay.origin.clone(),
        old_token.clone(),
    ));

    relay_probe(&client).await.unwrap();

    assert_eq!(relay.state.refreshes.load(Ordering::SeqCst), 1);
    assert_eq!(relay.state.ws_dials.load(Ordering::SeqCst), 1);
    assert_eq!(
        relay.state.auth_headers.lock().unwrap().as_slice(),
        [format!("Bearer {fresh_token}")]
    );
    relay.abort();
}

#[tokio::test]
async fn relay_unauthorized_refreshes_and_redials_once() {
    let (pin, acceptor) = tls_pair_with_pin();
    let now = epoch_secs();
    let old_token = mint_jwt(now, now + 10_000);
    let fresh_token = mint_jwt(now, now + 20_000);
    let relay =
        spawn_combined_relay(acceptor, CombinedWsMode::FreshOnly, fresh_token.clone()).await;
    let (_dir, client) = relay_client(observer_relay_only_credential(
        pin,
        relay.origin.clone(),
        old_token,
    ));

    relay_probe(&client).await.unwrap();

    assert_eq!(relay.state.ws_dials.load(Ordering::SeqCst), 2);
    assert_eq!(relay.state.refreshes.load(Ordering::SeqCst), 1);
    assert_eq!(
        relay.state.auth_headers.lock().unwrap().last().cloned(),
        Some(format!("Bearer {fresh_token}"))
    );
    relay.abort();
}

#[tokio::test]
async fn relay_bridge_carrier_refreshes_on_4401_then_succeeds() {
    let (pin, acceptor) = tls_pair_with_pin();
    let now = epoch_secs();
    let old_token = mint_jwt(now, now + 10_000);
    let fresh_token = mint_jwt(now, now + 20_000);
    let relay =
        spawn_combined_relay(acceptor, CombinedWsMode::FreshOnly, fresh_token.clone()).await;
    let credential = observer_relay_credential(pin, 9, relay.origin.clone(), old_token);
    let paired = relay_bridge_state(credential);
    let (_dir, state_path) = temp_pairing_path("bridge-refresh");
    let jv_1 = Arc::new(pl_transport_win::JournalVersionController::new(
        state_path.with_file_name("journal-version.json"),
    ));
    let sync_1 = Arc::new(std::sync::Mutex::new(
        observer_model::SyncSnapshot::default(),
    ));
    let handle = start_test_bridge(&paired, state_path, jv_1, sync_1).await;
    let cap = capability_from(&handle);

    let response = raw_bridge_request(handle.port(), "/journal", &cap).await;

    assert_eq!(response_status(&response), 200);
    assert_eq!(response_body(&response), "{\"status\":\"ok\"}");
    assert_eq!(relay.state.ws_dials.load(Ordering::SeqCst), 2);
    assert_eq!(relay.state.refreshes.load(Ordering::SeqCst), 1);
    assert_eq!(
        relay.state.auth_headers.lock().unwrap().last().cloned(),
        Some(format!("Bearer {fresh_token}"))
    );
    {
        let requests = relay.state.inner_requests.lock().unwrap();
        assert_eq!(requests.len(), 1);
        assert!(String::from_utf8_lossy(&requests[0]).starts_with("GET /journal HTTP/1.1\r\n"));
    }

    handle.shutdown_and_wait().await;
    relay.abort();
}

#[tokio::test]
async fn relay_bridge_initial_dial_failure_returns_502_and_next_request_redials() {
    let (pin, acceptor) = tls_pair_with_pin();
    let now = epoch_secs();
    let old_token = mint_jwt(now, now + 10_000);
    let fresh_token = mint_jwt(now, now + 20_000);
    let relay = spawn_combined_relay(
        acceptor,
        CombinedWsMode::AlwaysUnauthorized,
        fresh_token.clone(),
    )
    .await;
    let subscriber = CapturingSubscriber::for_target("journal_bridge");
    let _ = tracing::dispatcher::set_global_default(tracing::Dispatch::new(subscriber.clone()));
    let credential = observer_relay_credential(pin, 9, relay.origin.clone(), old_token.clone());
    let paired = relay_bridge_state(credential);
    let (_dir, state_path) = temp_pairing_path("bridge-relay-fail");
    let jv_2 = Arc::new(pl_transport_win::JournalVersionController::new(
        state_path.with_file_name("journal-version.json"),
    ));
    let sync_2 = Arc::new(std::sync::Mutex::new(
        observer_model::SyncSnapshot::default(),
    ));
    let handle = start_test_bridge(&paired, state_path, jv_2, sync_2).await;
    let cap = capability_from(&handle);

    let first = raw_bridge_request(handle.port(), "/fail", &cap).await;
    assert_eq!(response_status(&first), 502);
    let first_dials = relay.state.ws_dials.load(Ordering::SeqCst);
    assert!(first_dials >= 2);

    let second = raw_bridge_request(handle.port(), "/fail-again", &cap).await;
    assert_eq!(response_status(&second), 502);
    assert!(
        relay.state.ws_dials.load(Ordering::SeqCst) > first_dials,
        "failed relay carrier must not be cached as live"
    );

    handle.shutdown_and_wait().await;
    let logs = subscriber.joined();
    assert!(logs.contains("category=upstream_unreachable"));
    assert!(logs.contains("code=relay_unauthorized"));
    assert!(!logs.contains(&old_token));
    assert!(!logs.contains(&fresh_token));
    assert!(!logs.contains(&relay.origin));
    relay.abort();
}

// Multi-stream-over-relay does not get a separate live harness here: LAN and
// relay both feed the shared transport bridge. The duplex and persistent-TLS
// tests cover shared-stream behavior; these relay tests cover its dial and
// refresh branch.

#[tokio::test]
async fn relay_unauthorized_persists_after_refresh_is_terminal_no_storm() {
    let (pin, acceptor) = tls_pair_with_pin();
    let now = epoch_secs();
    let old_token = mint_jwt(now, now + 10_000);
    let fresh_token = mint_jwt(now, now + 20_000);
    let relay =
        spawn_combined_relay(acceptor, CombinedWsMode::AlwaysUnauthorized, fresh_token).await;
    let (_dir, client) = relay_client(observer_relay_only_credential(
        pin,
        relay.origin.clone(),
        old_token,
    ));

    let err = relay_probe(&client).await.unwrap_err();

    assert!(matches!(
        err,
        TransportError::Relay(RelayError::Unauthorized)
    ));
    assert_eq!(relay.state.ws_dials.load(Ordering::SeqCst), 2);
    assert_eq!(relay.state.refreshes.load(Ordering::SeqCst), 1);
    relay.abort();
}

#[tokio::test]
async fn relay_refresh_persists_token_for_restart() {
    let (pin, acceptor) = tls_pair_with_pin();
    let now = epoch_secs();
    let old_token = mint_jwt(now, now + 10_000);
    let fresh_token = mint_jwt(now, now + 20_000);
    let relay =
        spawn_combined_relay(acceptor, CombinedWsMode::FreshOnly, fresh_token.clone()).await;
    let credential = observer_relay_only_credential(pin, relay.origin.clone(), old_token);
    let (_dir, path) = temp_pairing_path("refresh");
    PairedState {
        credential: Some(credential.clone()),
        ..Default::default()
    }
    .save(&path)
    .unwrap();
    let client = ObserverClient::new(
        credential,
        Arc::new(std::sync::atomic::AtomicBool::new(true)),
    )
    .unwrap()
    .with_state_path(path.clone());

    relay_probe(&client).await.unwrap();

    let loaded = PairedState::load(&path).unwrap();
    let loaded_credential = loaded.credential.unwrap();
    assert_eq!(
        loaded_credential.device_token.as_deref(),
        Some(fresh_token.as_str())
    );
    assert_eq!(
        loaded_credential.device_token_expires_at,
        Some(now + 20_000)
    );
    relay.abort();
}

#[tokio::test]
async fn cancelled_shared_refresh_still_latches_windows_publication_before_next_relay_request() {
    let (pin, acceptor) = tls_pair_with_pin();
    let now = epoch_secs();
    let old_token = mint_jwt(now, now + 10_000);
    let fresh_token = mint_jwt(now, now + 20_000);
    let relay = spawn_combined_relay(acceptor, CombinedWsMode::FreshOnly, fresh_token).await;
    let mut credential = observer_relay_credential(pin, 9, relay.origin.clone(), old_token.clone());
    credential.endpoints.clear();
    let (_dir, path) = temp_pairing_path("cancelled-windows-publication");
    PairedState {
        credential: Some(credential.clone()),
        ..Default::default()
    }
    .save(&path)
    .unwrap();

    // The live client is bound to the original pairing generation. The durable
    // state now represents a competing pairing, so the shared owned publication
    // task must receive WindowsTokenTransaction::Unchanged.
    let mut competing = PairedState::load(&path).unwrap();
    competing.credential.as_mut().unwrap().client_cert_pem = "competing-cert".into();
    competing.save(&path).unwrap();
    let client = Arc::new(
        ObserverClient::new(
            credential,
            Arc::new(std::sync::atomic::AtomicBool::new(true)),
        )
        .unwrap()
        .with_state_path(path.clone()),
    );
    let slot = ClientSlot::new(client.clone());
    let publication_owner = slot.publication_owner();
    let (locked_tx, locked_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    let publication_blocker = std::thread::spawn(move || {
        let _owner = publication_owner.lock().unwrap();
        locked_tx.send(()).unwrap();
        release_rx.recv().unwrap();
    });
    locked_rx.recv_timeout(Duration::from_secs(1)).unwrap();
    let first = tokio::spawn({
        let client = client.clone();
        async move { relay_probe(&client).await }
    });

    tokio::time::timeout(Duration::from_secs(3), async {
        while relay.state.refreshes.load(Ordering::SeqCst) == 0 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("shared refresh did not start");
    tokio::time::sleep(Duration::from_millis(25)).await;
    first.abort();
    let _ = first.await;
    release_tx.send(()).unwrap();
    publication_blocker.join().unwrap();

    // Shared refresh owns the blocking transaction after the request future is
    // gone. Give it a bounded chance to classify the durable mismatch before
    // releasing a second ordinary request.
    tokio::time::sleep(Duration::from_millis(100)).await;
    let dials_before_second = relay.state.ws_dials.load(Ordering::SeqCst);
    assert!(matches!(
        relay_probe(&client).await,
        Err(TransportError::RelayDisabled)
    ));
    assert_eq!(
        relay.state.ws_dials.load(Ordering::SeqCst),
        dials_before_second,
        "the latched relay-only request made a physical relay dial"
    );
    let persisted = PairedState::load(&path).unwrap();
    assert_eq!(persisted.access_mutation_generation, 0);
    assert_eq!(
        persisted.credential.unwrap().device_token.as_deref(),
        Some(old_token.as_str())
    );
    relay.abort();
}

#[tokio::test]
async fn concurrent_relay_only_request_after_publication_latch_makes_no_relay_dial() {
    let (pin, acceptor) = tls_pair_with_pin();
    let now = epoch_secs();
    let old_token = mint_jwt(now, now + 10_000);
    let fresh_token = mint_jwt(now, now + 20_000);
    let relay = spawn_combined_relay(acceptor, CombinedWsMode::FreshOnly, fresh_token).await;
    let mut credential = observer_relay_credential(pin, 9, relay.origin.clone(), old_token.clone());
    credential.endpoints.clear();
    let (_dir, path) = temp_pairing_path("concurrent-windows-publication");
    PairedState {
        credential: Some(credential.clone()),
        ..Default::default()
    }
    .save(&path)
    .unwrap();

    let mut competing = PairedState::load(&path).unwrap();
    competing.credential.as_mut().unwrap().client_cert_pem = "competing-cert".into();
    competing.save(&path).unwrap();
    let client = Arc::new(
        ObserverClient::new(
            credential,
            Arc::new(std::sync::atomic::AtomicBool::new(true)),
        )
        .unwrap()
        .with_state_path(path.clone()),
    );
    let slot = ClientSlot::new(client.clone());
    let publication_owner = slot.publication_owner();
    let (locked_tx, locked_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    let publication_blocker = std::thread::spawn(move || {
        let _owner = publication_owner.lock().unwrap();
        locked_tx.send(()).unwrap();
        release_rx.recv().unwrap();
    });
    locked_rx.recv_timeout(Duration::from_secs(1)).unwrap();

    let (classified_tx, classified_rx) = oneshot::channel();
    let (return_tx, return_rx) = oneshot::channel();
    let first = tokio::spawn({
        let client = client.clone();
        async move {
            let result = relay_probe(&client).await;
            classified_tx.send(()).unwrap();
            return_rx.await.unwrap();
            result
        }
    });
    tokio::time::timeout(Duration::from_secs(3), async {
        while relay.state.refreshes.load(Ordering::SeqCst) == 0 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("shared refresh did not start");
    release_tx.send(()).unwrap();
    publication_blocker.join().unwrap();
    tokio::time::timeout(Duration::from_secs(3), classified_rx)
        .await
        .expect("first request did not classify publication")
        .unwrap();
    assert!(
        !first.is_finished(),
        "the first caller observed its result before the second operation was released"
    );

    let dials_before_second = relay.state.ws_dials.load(Ordering::SeqCst);
    assert!(matches!(
        relay_probe(&client).await,
        Err(TransportError::RelayDisabled)
    ));
    assert_eq!(
        relay.state.ws_dials.load(Ordering::SeqCst),
        dials_before_second,
        "second relay-only operation dialed after publication was rejected"
    );

    let (direct_pin, direct_acceptor) = tls_pair_with_pin();
    let direct_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let direct_port = direct_listener.local_addr().unwrap().port();
    let direct_dials = Arc::new(AtomicUsize::new(0));
    let direct_server = tokio::spawn({
        let direct_dials = direct_dials.clone();
        async move {
            let (tcp, _) = direct_listener.accept().await.unwrap();
            direct_dials.fetch_add(1, Ordering::SeqCst);
            serve_stream_response(
                tcp,
                direct_acceptor,
                "200 OK",
                br#"{"items":[],"total":0,"protocol_version":3}"#,
            )
            .await
        }
    });
    let mut direct_credential = observer_relay_credential(
        direct_pin,
        direct_port,
        "http://127.0.0.1:1".into(),
        old_token.clone(),
    );
    direct_credential.relay_origin = None;
    direct_credential.device_token = None;
    direct_credential.device_token_expires_at = None;
    let (_direct_dir, direct_client) = relay_client(direct_credential);
    direct_client.list_segments("20260729").await.unwrap();
    let _ = direct_server.await.unwrap();
    assert_eq!(direct_dials.load(Ordering::SeqCst), 1);

    return_tx.send(()).unwrap();
    assert!(matches!(
        first.await.unwrap(),
        Err(TransportError::RelayPublicationRejected)
    ));
    let persisted = PairedState::load(&path).unwrap();
    assert_eq!(persisted.access_mutation_generation, 0);
    assert_eq!(
        persisted.credential.unwrap().device_token.as_deref(),
        Some(old_token.as_str())
    );
    relay.abort();
}

// Exercises an in-flight TLS-shaped frame without an inner TLS server: the
// close must survive even when the relay has not consumed the client's bytes.
#[tokio::test]
async fn relay_fixture_close_reaches_client_with_inflight_data() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("ws://{}", listener.local_addr().unwrap());
    let (close_sent_tx, close_sent_rx) = oneshot::channel();
    let server = tokio::spawn(async move {
        let (tcp, _) = listener.accept().await.unwrap();
        let mut ws = accept_async(tcp).await.unwrap();
        // Peek without consuming: dropping this socket still has unread input.
        let mut byte = [0u8; 1];
        let n = ws.get_ref().peek(&mut byte).await.unwrap();
        assert_eq!(n, 1);
        ws.send(Message::Close(Some(CloseFrame {
            code: CloseCode::from(4401),
            reason: "".into(),
        })))
        .await
        .unwrap();
        close_sent_tx.send(()).unwrap();
        drain_fixture_close(&mut ws).await.unwrap();
    });
    let (mut client, _) = tokio_tungstenite::connect_async(origin).await.unwrap();
    client
        .send(Message::Binary(vec![0x16; 8192].into()))
        .await
        .unwrap();
    close_sent_rx.await.unwrap();
    let received = client.next().await;
    eprintln!("fixture unauthorized close with unread client frame: {received:?}");
    assert!(matches!(received, Some(Ok(Message::Close(Some(ref frame))))
        if u16::from(frame.code) == 4401));
    client.flush().await.unwrap();
    server.await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn relay_refresh_single_flight_across_concurrent_sends() {
    let (pin, acceptor) = tls_pair_with_pin();
    let now = epoch_secs();
    let old_token = mint_jwt(now, now + 10_000);
    let fresh_token = mint_jwt(now, now + 20_000);
    let relay =
        spawn_combined_relay(acceptor, CombinedWsMode::FreshOnly, fresh_token.clone()).await;
    // Reject only after all concurrent callers have dialed with the stale
    // generation, so a fast first refresh cannot make this check uncontended.
    *relay.state.stale_dial_barrier.lock().unwrap() = Some(Arc::new(tokio::sync::Barrier::new(3)));
    relay
        .state
        .await_stale_client_frame
        .store(true, Ordering::SeqCst);
    let observer = OperationObserver::new();
    let (_dir, raw_client) = relay_client(observer_relay_only_credential(
        pin,
        relay.origin.clone(),
        old_token.clone(),
    ));
    let client = Arc::new(raw_client.with_observer(Some(observer.clone())));

    let mut tasks = Vec::new();
    for _ in 0..3 {
        let client = client.clone();
        tasks.push(tokio::spawn(async move { relay_probe(&client).await }));
    }
    let mut results = Vec::new();
    for task in tasks {
        results.push(task.await.unwrap());
    }
    eprintln!(
        "relay diagnostic: results={results:?} progress={:?} refreshes={} inner_requests={} events={:?}",
        observer.snapshot(),
        relay.state.refreshes.load(Ordering::SeqCst),
        relay.state.inner_requests.lock().unwrap().len(),
        relay.state.diagnostics.lock().unwrap()
    );
    for result in results {
        result.unwrap();
    }

    assert_eq!(
        relay
            .state
            .auth_headers
            .lock()
            .unwrap()
            .iter()
            .filter(|auth| *auth == &format!("Bearer {old_token}"))
            .count(),
        3,
        "all three callers must exercise the stale token generation",
    );
    assert_eq!(relay.state.refreshes.load(Ordering::SeqCst), 1);
    assert_eq!(
        relay
            .state
            .auth_headers
            .lock()
            .unwrap()
            .iter()
            .filter(|auth| *auth == &format!("Bearer {fresh_token}"))
            .count(),
        3
    );
    relay.abort();
}

#[tokio::test]
async fn relay_unpaid_is_terminal_bounded() {
    let (pin, acceptor) = tls_pair_with_pin();
    let now = epoch_secs();
    let token = mint_jwt(now, now + 10_000);
    let relay = spawn_combined_relay(acceptor, CombinedWsMode::Close(4402), token.clone()).await;
    let (_dir, client) = relay_client(observer_relay_only_credential(
        pin,
        relay.origin.clone(),
        token,
    ));

    let err = relay_probe(&client).await.unwrap_err();

    assert!(matches!(err, TransportError::Relay(RelayError::Unpaid)));
    assert_eq!(relay.state.ws_dials.load(Ordering::SeqCst), 1);
    assert_eq!(relay.state.refreshes.load(Ordering::SeqCst), 0);
    relay.abort();
}

#[tokio::test]
async fn relay_reasons_map_verbatim_and_redacted() {
    for (mode, expected) in [
        (CombinedWsMode::Close(4402), "relay_unpaid"),
        (CombinedWsMode::UpgradeReject(503), "relay_home_offline"),
    ] {
        let (pin, acceptor) = tls_pair_with_pin();
        let now = epoch_secs();
        let token = mint_jwt(now, now + 10_000);
        let relay = spawn_combined_relay(acceptor, mode, token.clone()).await;
        let (_dir, client) = relay_client(observer_relay_only_credential(
            pin,
            relay.origin.clone(),
            token.clone(),
        ));

        let err = relay_probe(&client).await.unwrap_err();
        let code = transport_error_code(&err);

        assert_eq!(code, expected);
        assert!(!code.contains(&token));
        assert!(!code.contains(&relay.origin));
        assert!(!code.contains("https://"));
        assert!(!code.contains(INSTANCE_ID));
        relay.abort();
    }
}

#[tokio::test]
async fn test_relay_adapter_get_clients_self_and_get_relay_access() {
    let (pin, acceptor) = tls_pair_with_pin();
    let now = epoch_secs();
    let token = mint_jwt(now, now + 10_000);
    let relay = spawn_combined_relay(acceptor, CombinedWsMode::AcceptAny, token.clone()).await;
    let (_dir, client) = relay_client(observer_relay_only_credential(
        pin,
        relay.origin.clone(),
        token.clone(),
    ));

    let res = client.get_clients_self().await.unwrap();
    assert_eq!(res.status, 200);

    let res2 = client.get_relay_access().await.unwrap();
    assert_eq!(res2.status, 200);

    relay.abort();
}

#[tokio::test]
async fn relay_adapter_stops_post_connect_response_at_64_kib() {
    let (pin, acceptor) = tls_pair_with_pin();
    let now = epoch_secs();
    let token = mint_jwt(now, now + 10_000);
    let relay =
        spawn_combined_relay(acceptor, CombinedWsMode::OversizeResponse, token.clone()).await;
    let (_dir, client) = relay_client(observer_relay_only_credential(
        pin,
        relay.origin.clone(),
        token,
    ));

    let err = client.get_clients_self().await.unwrap_err();
    assert!(matches!(
        err,
        TransportError::Mux(spl_core::mux::MuxError::CapExceeded)
    ));
    relay.abort();
}

#[derive(Clone, Copy)]
enum BridgeDialFailure {
    NoEndpoint,
    TlsAccessDenied,
}

struct FailingBridgeOpener {
    failure: BridgeDialFailure,
    dials: AtomicUsize,
}

impl CarrierOpener for FailingBridgeOpener {
    fn proxy_headers(
        &self,
        upstream_headers: &[(String, String)],
    ) -> Result<Vec<(String, String)>, spl_transport::TransportError> {
        Ok(upstream_headers.to_vec())
    }

    fn dial_carrier(
        &self,
    ) -> Pin<
        Box<
            dyn Future<Output = Result<spl_transport::DialedCarrier, spl_transport::TransportError>>
                + Send
                + '_,
        >,
    > {
        self.dials.fetch_add(1, Ordering::SeqCst);
        let failure = self.failure;
        Box::pin(async move {
            Err(match failure {
                BridgeDialFailure::NoEndpoint => spl_transport::TransportError::NoEndpoint,
                BridgeDialFailure::TlsAccessDenied => {
                    spl_transport::TransportError::TlsAccessDenied
                }
            })
        })
    }
}

async fn start_failing_shared_bridge(
    opener: Arc<FailingBridgeOpener>,
) -> shared_bridge::JournalBridgeHandle {
    shared_bridge::start(JournalBridgeConfig {
        opener,
        bridge_names: BridgeNames {
            capability_cookie_name: observer_pl::CAP_COOKIE_NAME.into(),
            upstream_cookie_prefix: observer_pl::UPSTREAM_COOKIE_PREFIX.into(),
            observer_header_name: observer_pl::OBSERVER_HANDLE_HEADER.to_ascii_lowercase(),
            protocol_version_header_name: observer_pl::PROTOCOL_VERSION_HEADER.to_ascii_lowercase(),
        },
        endpoint_hosts: Vec::new(),
        policy: BridgePolicy::default(),
    })
    .await
    .expect("shared bridge start")
}

async fn failing_bridge_request(handle: &shared_bridge::JournalBridgeHandle) -> Vec<u8> {
    let cookie = handle
        .capability_cookie()
        .expect("capability gate is enabled");
    let cookie_pair = cookie.split(';').next().expect("capability cookie pair");
    let mut stream = TcpStream::connect(("127.0.0.1", handle.port()))
        .await
        .expect("bridge connect");
    let request = format!(
        "GET / HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nCookie: {cookie_pair}\r\n\r\n",
        handle.port(),
    );
    stream
        .write_all(request.as_bytes())
        .await
        .expect("bridge write");
    stream.flush().await.expect("bridge flush");
    let mut response = Vec::new();
    stream
        .read_to_end(&mut response)
        .await
        .expect("bridge response");
    response
}

#[tokio::test]
async fn disabled_or_retired_bridge_open_maps_to_no_endpoint_without_terminal_latch() {
    for fence in [
        "disabled",
        "retired",
        "publication_rejected",
        "publication_indeterminate",
    ] {
        let opener = Arc::new(FailingBridgeOpener {
            failure: BridgeDialFailure::NoEndpoint,
            dials: AtomicUsize::new(0),
        });
        let handle = start_failing_shared_bridge(opener.clone()).await;
        let response = failing_bridge_request(&handle).await;

        assert_eq!(response_status(&response), 502, "{fence}");
        assert_eq!(handle.status().terminal_reason, None, "{fence}");
        assert_eq!(
            opener.dials.load(Ordering::SeqCst),
            1,
            "{fence} must stop at the bridge opener without a relay retry"
        );
        handle.shutdown_and_wait().await;
    }
}

#[tokio::test]
async fn tls_access_denied_latches_and_prevents_follow_on_dial() {
    let opener = Arc::new(FailingBridgeOpener {
        failure: BridgeDialFailure::TlsAccessDenied,
        dials: AtomicUsize::new(0),
    });
    let handle = start_failing_shared_bridge(opener.clone()).await;

    assert_eq!(response_status(&failing_bridge_request(&handle).await), 502);
    assert_eq!(response_status(&failing_bridge_request(&handle).await), 502);
    assert_eq!(
        handle.status().terminal_reason,
        Some(JournalBridgeTerminalReason::TlsAccessDenied)
    );
    assert_eq!(
        opener.dials.load(Ordering::SeqCst),
        1,
        "the terminal TLS latch must prevent a follow-on carrier dial"
    );
    handle.shutdown_and_wait().await;
}

#[tokio::test]
async fn stalled_lan_access_and_address_reads_reach_relay_within_post_connect_deadline() {
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let stalled = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let stalled_port = stalled.local_addr().unwrap().port();
    let lan_accepted = Arc::new(AtomicUsize::new(0));
    let accepted = lan_accepted.clone();
    let stall_task = tokio::spawn(async move {
        let mut sockets = Vec::new();
        loop {
            let (tcp, _) = stalled.accept().await.unwrap();
            sockets.push(tcp); // Accept TCP, but never answer the inner TLS handshake.
            accepted.fetch_add(1, Ordering::SeqCst);
        }
    });
    let relay = spawn_path_routed_relay(
        TlsAcceptor::from(Arc::new(server_config(cert, key))),
        |_, path, _, _| match path {
            "/app/network/api/relay/access" => (200, vec![], b"{}".to_vec()),
            "/app/network/local-endpoints" => (
                200,
                vec![],
                br#"{"v":2,"endpoints":[{"ip":"192.168.20.30","port":7658}]}"#.to_vec(),
            ),
            _ => panic!("unexpected request {path}"),
        },
    )
    .await;
    let now = epoch_secs();
    let credential = observer_relay_credential(
        pin,
        stalled_port,
        relay.origin.clone(),
        mint_jwt(now, now + 10_000),
    );
    let client = ObserverClient::new(credential.clone(), Arc::new(AtomicBool::new(true))).unwrap();
    let observer = OperationObserver::new();
    let client = client.with_observer(Some(observer.clone()));
    tokio::time::timeout(
        pl_transport_win::post_connect::DEFAULT_POST_CONNECT_DEADLINE,
        async {
            assert_eq!(client.get_relay_access().await.unwrap().status, 200);
            let endpoints = client.get_local_endpoints().await.unwrap();
            assert_eq!(endpoints.status, 200);
            assert_eq!(
                serde_json::from_slice::<serde_json::Value>(&endpoints.body).unwrap()["endpoints"]
                    [0]["ip"],
                "192.168.20.30"
            );
        },
    )
    .await
    .expect("stalled LAN spent the entire post-connect deadline before relay fallback");
    assert_eq!(relay.requests.lock().unwrap().len(), 2);
    assert_eq!(lan_accepted.load(Ordering::SeqCst), 2);
    assert_eq!(observer.snapshot().selected_path, Some(SelectedPath::Relay));
    assert_eq!(observer.dial_attempts(), 4);
    // Exercise the real post-connect writer as well as the HTTP exchanges.
    // A non-loopback unusable address avoids the same-computer refresh exemption.
    let mut credential = credential;
    credential.endpoints.push(EndpointAddr {
        host: "255.255.255.255".into(),
        port: 9,
    });
    let (_dir, state_path) = temp_pairing_path("stalled-lan-address-refresh");
    PairedState {
        credential: Some(credential.clone()),
        ..Default::default()
    }
    .save(&state_path)
    .unwrap();
    let cas = CasKey {
        pairing_generation: pairing_generation(&credential.client_cert_pem),
        access_mutation_generation: 0,
    };
    let client = ObserverClient::new(credential.clone(), Arc::new(AtomicBool::new(true)))
        .unwrap()
        .with_state_path(state_path.clone())
        .with_cas_key(cas);
    let slot = ClientSlot::new(Arc::new(client));
    let controller = Arc::new(PostConnectController::new(
        slot.clone(),
        Some(state_path.clone()),
        None,
        Arc::new(Mutex::new(SyncSnapshot::default())),
        Arc::new(RawDeviceFacts::default),
    ));
    controller.begin_session(&credential);
    controller.trigger();
    let (_, access) = tokio::time::timeout(
        pl_transport_win::post_connect::DEFAULT_POST_CONNECT_DEADLINE + Duration::from_secs(1),
        async { controller.await_started_attempt().await.wait().await },
    )
    .await
    .expect("post-connect failed to finish access and address refresh by its deadline");
    assert_eq!(access, Outcome::Processed);
    let saved = PairedState::load(&state_path).unwrap();
    assert_eq!(saved.access_mutation_generation, 1);
    let saved = saved.credential.unwrap();
    assert_eq!(
        saved.endpoints,
        vec![EndpointAddr {
            host: "192.168.20.30".into(),
            port: 7658,
        }]
    );
    assert_eq!(slot.load().credential().endpoints, saved.endpoints);
    assert_eq!(saved.device_token, credential.device_token);
    assert_eq!(saved.relay_origin, credential.relay_origin);
    stall_task.abort();
    relay.abort();
}

#[tokio::test]
async fn responsive_lan_access_and_address_reads_win_before_relay() {
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let lan = spawn_scripted_journal_server_with_cert(cert, key, |_, _, _, _| {
        (200, vec![], b"{}".to_vec())
    })
    .await;
    let relay_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let relay_origin = format!(
        "http://127.0.0.1:{}",
        relay_listener.local_addr().unwrap().port()
    );
    let now = epoch_secs();
    let stalled = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut credential =
        observer_relay_credential(pin, lan.port, relay_origin, mint_jwt(now, now + 10_000));
    credential.endpoints.insert(
        0,
        EndpointAddr {
            host: "127.0.0.1".into(),
            port: stalled.local_addr().unwrap().port(),
        },
    );
    let client = ObserverClient::new(credential, Arc::new(AtomicBool::new(true))).unwrap();
    assert_eq!(client.get_relay_access().await.unwrap().status, 200);
    assert_eq!(client.get_local_endpoints().await.unwrap().status, 200);
    assert_eq!(lan.requests.lock().unwrap().len(), 2);
    assert!(
        tokio::time::timeout(Duration::from_millis(100), relay_listener.accept())
            .await
            .is_err()
    );
    lan.abort();
}

#[tokio::test]
async fn refused_lan_access_and_address_reads_never_try_another_address_or_relay() {
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let refused = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let refused_port = refused.local_addr().unwrap().port();
    let acceptor = TlsAcceptor::from(Arc::new(support::journal_fake::refusing_server_config(
        cert,
        key,
        rustls::CertificateError::ApplicationVerificationFailure,
    )));
    let refused_task = tokio::spawn(async move {
        let (tcp, _) = refused.accept().await.unwrap();
        assert!(acceptor.accept(tcp).await.is_err());
    });
    let stalled = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let relay = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let now = epoch_secs();
    let mut credential = observer_relay_credential(
        pin,
        refused_port,
        format!("http://127.0.0.1:{}", relay.local_addr().unwrap().port()),
        mint_jwt(now, now + 10_000),
    );
    credential.endpoints.push(EndpointAddr {
        host: "127.0.0.1".into(),
        port: stalled.local_addr().unwrap().port(),
    });
    let client = ObserverClient::new(credential, Arc::new(AtomicBool::new(true))).unwrap();
    for result in [
        client.get_relay_access().await,
        client.get_local_endpoints().await,
    ] {
        assert!(
            matches!(result, Err(TransportError::Tls(message)) if message == "tls access denied")
        );
    }
    assert!(
        tokio::time::timeout(Duration::from_millis(100), stalled.accept())
            .await
            .is_err()
    );
    assert!(
        tokio::time::timeout(Duration::from_millis(100), relay.accept())
            .await
            .is_err()
    );
    refused_task.await.unwrap();
}

#[tokio::test]
async fn test_adapter_local_endpoints_refresh_relay_only_and_lan_pickup() {
    let (cert, key) = self_signed();
    let (lan_cert, lan_key) = (cert.clone(), key.clone_key());
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let acceptor = TlsAcceptor::from(Arc::new(server_config(cert, key)));

    let lan_server = spawn_scripted_journal_server_with_cert(
        lan_cert,
        lan_key,
        |method, path, _, _| match (method, path) {
            ("GET", "/app/network/api/clients/self") => (
                200,
                vec![],
                b"{\"protocol_version\":1,\"revision\":0,\"reported\":null,\"owner_label\":null,\"display_label\":\"pc\",\"updated_at\":null,\"journal\":{\"node_id\":\"j1\",\"display_name\":\"J\",\"state_version\":1}}".to_vec(),
            ),
            _ => (200, vec![], b"{}".to_vec()),
        },
    )
    .await;
    let lan_port = lan_server.port;

    let relay_pass = Arc::new(AtomicUsize::new(0));
    let relay_pass_for_relay = relay_pass.clone();
    let relay = spawn_path_routed_relay(acceptor, move |method, path, _, _| match (method, path) {
        ("GET", "/app/network/api/clients/self") => (404, vec![], b"{}".to_vec()),
        ("GET", "/app/network/api/relay/access") => (404, vec![], b"{}".to_vec()),
        ("PUT", "/app/about/migration-decision") => (200, vec![], b"{}".to_vec()),
        ("GET", "/app/network/local-endpoints") => {
            if relay_pass_for_relay.load(Ordering::SeqCst) == 0 {
                let body = serde_json::json!({
                    "v": 2,
                    "endpoints": [
                        { "ip": "127.0.0.1", "port": lan_port }
                    ]
                });
                (200, vec![], serde_json::to_vec(&body).unwrap())
            } else {
                let body = serde_json::json!({
                    "v": 2,
                    "endpoints": []
                });
                (200, vec![], serde_json::to_vec(&body).unwrap())
            }
        }
        _ => (404, vec![], b"{\"error\":\"not found\"}".to_vec()),
    })
    .await;

    let now = epoch_secs();
    let token = mint_jwt(now, now + 10_000);
    let mut cred = observer_relay_credential(pin.clone(), 9, relay.origin.clone(), token.clone());
    cred.endpoints.clear();
    let (_dir, state_path) = temp_pairing_path("relay-only-lan-pickup");
    let paired = PairedState {
        credential: Some(cred.clone()),
        ..Default::default()
    };
    paired.save(&state_path).unwrap();

    let cas = CasKey {
        pairing_generation: pairing_generation(&cred.client_cert_pem),
        access_mutation_generation: 0,
    };
    let client = ObserverClient::new(cred.clone(), Arc::new(AtomicBool::new(true)))
        .unwrap()
        .with_state_path(state_path.clone())
        .with_cas_key(cas);
    let slot = ClientSlot::new(Arc::new(client));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let facts = Arc::new(RawDeviceFacts::default);

    let controller = Arc::new(PostConnectController::new(
        slot.clone(),
        Some(state_path.clone()),
        None,
        sync,
        facts,
    ));

    let session = controller.begin_session(&cred);
    controller.trigger();
    wait_for_post_connect(&controller).await;

    // Exactly one local-endpoints request
    let le_reqs = relay
        .requests
        .lock()
        .unwrap()
        .iter()
        .filter(|r| r.path == "/app/network/local-endpoints")
        .count();
    assert_eq!(le_reqs, 1);

    // Disk matches the list and keeps relay fields
    let saved = PairedState::load(&state_path).unwrap();
    assert_eq!(saved.access_mutation_generation, 1);
    let saved_cred = saved.credential.unwrap();
    assert_eq!(
        saved_cred.endpoints,
        vec![EndpointAddr {
            host: "127.0.0.1".into(),
            port: lan_port
        }]
    );
    assert_eq!(
        saved_cred.relay_origin.as_deref(),
        Some(relay.origin.as_str())
    );
    assert_eq!(saved_cred.device_token.as_deref(), Some(token.as_str()));

    // The next `get_clients_self` is accepted by that LAN listener
    let get_resp = slot.load().get_clients_self().await;
    assert!(get_resp.is_ok());
    let lan_clients_self_reqs = lan_server
        .requests
        .lock()
        .unwrap()
        .iter()
        .filter(|r| r.path == "/app/network/api/clients/self")
        .count();
    assert_eq!(lan_clients_self_reqs, 1);

    // A list of `[]` does not write (`Arc::ptr_eq`)
    relay_pass.store(1, Ordering::SeqCst);
    let client_before = slot.load();
    controller.mark_session_disconnected(session);
    controller.note_connected(session);
    wait_for_post_connect(&controller).await;

    let client_after = slot.load();
    assert!(Arc::ptr_eq(&client_before, &client_after));
    let saved2 = PairedState::load(&state_path).unwrap();
    assert_eq!(saved2.access_mutation_generation, 1);
    assert_eq!(saved2.credential.unwrap().endpoints, saved_cred.endpoints);

    lan_server.abort();
    relay.abort();
}

#[tokio::test]
async fn test_adapter_local_endpoints_refresh_relay_removal() {
    let unbound_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let unbound_port = unbound_listener.local_addr().unwrap().port();
    drop(unbound_listener);

    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let acceptor = TlsAcceptor::from(Arc::new(server_config(cert, key)));

    let relay = spawn_path_routed_relay(acceptor, move |method, path, _, _| match (method, path) {
        ("GET", "/app/network/api/clients/self") => (404, vec![], b"{}".to_vec()),
        ("GET", "/app/network/api/relay/access") => (404, vec![], b"{}".to_vec()),
        ("PUT", "/app/about/migration-decision") => (200, vec![], b"{}".to_vec()),
        ("GET", "/app/network/local-endpoints") => (
            200,
            vec![],
            serde_json::to_vec(&serde_json::json!({
                "v": 2,
                "endpoints": [
                    { "ip": "255.255.255.255", "port": 9 }
                ]
            }))
            .unwrap(),
        ),
        ("GET", "/app/devices/ingest/manifest") => (200, vec![], b"{\"days\":{}}".to_vec()),
        _ => (404, vec![], b"{\"error\":\"not found\"}".to_vec()),
    })
    .await;

    let now = epoch_secs();
    let token = mint_jwt(now, now + 10_000);
    let mut cred =
        observer_relay_credential(pin.clone(), unbound_port, relay.origin.clone(), token);
    cred.endpoints = vec![
        EndpointAddr {
            host: "127.0.0.1".into(),
            port: unbound_port,
        },
        EndpointAddr {
            host: "255.255.255.255".into(),
            port: 9,
        },
    ];
    let (_dir, state_path) = temp_pairing_path("relay-removal");
    let paired = PairedState {
        credential: Some(cred.clone()),
        ..Default::default()
    };
    paired.save(&state_path).unwrap();

    let cas = CasKey {
        pairing_generation: pairing_generation(&cred.client_cert_pem),
        access_mutation_generation: 0,
    };
    let client = ObserverClient::new(cred.clone(), Arc::new(AtomicBool::new(true)))
        .unwrap()
        .with_state_path(state_path.clone())
        .with_cas_key(cas);
    let slot = ClientSlot::new(Arc::new(client));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let facts = Arc::new(RawDeviceFacts::default);

    let controller = Arc::new(PostConnectController::new(
        slot.clone(),
        Some(state_path.clone()),
        None,
        sync,
        facts,
    ));

    let _session = controller.begin_session(&cred);
    controller.trigger();
    // Address replacement can retire the client held by the independent
    // metadata lane. Wait for the address lane this test exercises, then prove
    // metadata works through the current client rather than its retired peer.
    let (_, access) = tokio::time::timeout(
        pl_transport_win::post_connect::DEFAULT_POST_CONNECT_DEADLINE * 2 + Duration::from_secs(5),
        async { controller.await_started_attempt().await.wait().await },
    )
    .await
    .expect("address-removal pass did not complete");
    assert_eq!(access, Outcome::Processed);
    assert_eq!(slot.load().get_clients_self().await.unwrap().status, 404);

    // List does not include that loopback
    let saved = PairedState::load(&state_path).unwrap();
    let endpoints = saved.credential.unwrap().endpoints;
    assert!(!endpoints
        .iter()
        .any(|ep| ep.host == "127.0.0.1" && ep.port == unbound_port));

    // Bind it after the commit
    let listener = TcpListener::bind(("127.0.0.1", unbound_port))
        .await
        .unwrap();
    let lan_accepts = Arc::new(AtomicUsize::new(0));
    let lan_accepts_clone = lan_accepts.clone();
    let lan_task = tokio::spawn(async move {
        while let Ok((_, _)) = listener.accept().await {
            lan_accepts_clone.fetch_add(1, Ordering::SeqCst);
        }
    });

    // Later request accepts 0 times there
    slot.load().open_gate();
    let _ = slot.load().ingest_manifest().await;
    assert_eq!(lan_accepts.load(Ordering::SeqCst), 0);

    lan_task.abort();
    relay.abort();
}

#[tokio::test]
async fn test_adapter_local_endpoints_refresh_relay_eligibility() {
    for mode in ["disabled", "ineligible", "eligible"] {
        let (cert, key) = self_signed();
        let (work_cert, work_key) = (cert.clone(), key.clone_key());
        let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
        let acceptor = TlsAcceptor::from(Arc::new(server_config(cert, key)));

        let working_server = spawn_scripted_journal_server_with_cert(
            work_cert,
            work_key,
            |method, path, _, _| match (method, path) {
                ("GET", "/app/network/api/clients/self") => (404, vec![], b"{}".to_vec()),
                ("GET", "/app/network/api/relay/access") => (404, vec![], b"{}".to_vec()),
                ("PUT", "/app/about/migration-decision") => (200, vec![], b"{}".to_vec()),
                ("GET", "/app/network/local-endpoints") => (
                    200,
                    vec![],
                    serde_json::to_vec(&serde_json::json!({
                        "v": 2,
                        "endpoints": [
                            { "ip": "255.255.255.255", "port": 1 }
                        ]
                    }))
                    .unwrap(),
                ),
                _ => (404, vec![], b"{\"error\":\"not found\"}".to_vec()),
            },
        )
        .await;

        let relay = spawn_path_routed_relay(acceptor, |method, path, _, _| match (method, path) {
            ("GET", "/app/devices/ingest/manifest") => (200, vec![], b"{\"days\":{}}".to_vec()),
            _ => (404, vec![], b"{\"error\":\"not found\"}".to_vec()),
        })
        .await;

        let now = epoch_secs();
        let token = mint_jwt(now, now + 10_000);
        let mut cred = observer_relay_credential(
            pin.clone(),
            working_server.port,
            relay.origin.clone(),
            token,
        );
        cred.endpoints = vec![
            EndpointAddr {
                host: "255.255.255.255".into(),
                port: 9,
            },
            EndpointAddr {
                host: "224.0.0.1".into(),
                port: 9,
            },
            EndpointAddr {
                host: "127.0.0.1".into(),
                port: working_server.port,
            },
        ];
        let (_dir, state_path) = temp_pairing_path(&format!("relay-eligibility-{mode}"));
        let paired = PairedState {
            credential: Some(cred.clone()),
            ..Default::default()
        };
        paired.save(&state_path).unwrap();

        let cas = CasKey {
            pairing_generation: pairing_generation(&cred.client_cert_pem),
            access_mutation_generation: 0,
        };
        let client = ObserverClient::new(cred.clone(), Arc::new(AtomicBool::new(true)))
            .unwrap()
            .with_state_path(state_path.clone())
            .with_cas_key(cas);
        let slot = ClientSlot::new(Arc::new(client));
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let facts = Arc::new(RawDeviceFacts::default);

        let controller = Arc::new(PostConnectController::new(
            slot.clone(),
            Some(state_path.clone()),
            None,
            sync,
            facts,
        ));

        match mode {
            "disabled" => {
                slot.disable_relay();
            }
            "ineligible" => {
                slot.mark_current_relay_ineligible_for_test();
            }
            _ => {}
        }

        let _session = controller.begin_session(&cred);
        controller.trigger();
        wait_for_post_connect(&controller).await;

        let current = slot.load();
        current.open_gate();

        match mode {
            "disabled" | "ineligible" => {
                let res = current.ingest_manifest().await;
                assert!(res.is_err(), "{mode} case must fail ingest_manifest");
                let relay_count = relay.requests.lock().unwrap().len();
                assert_eq!(relay_count, 0, "{mode} case: relay must accept 0");
            }
            "eligible" => {
                let res = current.ingest_manifest().await;
                assert!(res.is_ok(), "eligible case must succeed ingest_manifest");
                let (_manifest, meta) = res.unwrap();
                assert_eq!(meta.path, TransportPath::Relay);
                let manifest_reqs = relay
                    .requests
                    .lock()
                    .unwrap()
                    .iter()
                    .filter(|r| r.path == "/app/devices/ingest/manifest")
                    .count();
                assert_eq!(manifest_reqs, 1);
            }
            _ => unreachable!(),
        }

        working_server.abort();
        relay.abort();
    }
}

#[tokio::test]
async fn interrupted_put_resumes_from_authenticated_offset_on_a_fresh_relay_session() {
    use pl_transport_win::import_client::{
        sha256_hex, ResumableUploadSession, UploadChunkReply, UploadStatusReply,
    };
    use pl_transport_win::import_store::ResumableUploadState;

    const ID: &str = "bba9cad9-bab4-4dd5-a675-9bceb5530dd4";
    const DATA: &[u8] = b"0123456789abcdef";
    for first_put_committed in [true, false] {
        let (cert, key) = self_signed();
        let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
        let durable = Arc::new(Mutex::new(Vec::<u8>::new()));
        let bytes = durable.clone();
        let calls = AtomicUsize::new(0);
        let relay = spawn_path_routed_relay(
            TlsAcceptor::from(Arc::new(server_config(cert, key))),
            move |method, path, headers, body| {
                let mut bytes = bytes.lock().unwrap();
                let route = format!("/app/import/api/uploads/{ID}");
                if method == "GET" {
                    assert_eq!(path, route);
                    let status = json!({
                        "status": "open",
                        "client_item_id": "stable",
                        "upload_id": ID,
                        "total_bytes": DATA.len(),
                        "next_offset": bytes.len(),
                        "chunk_bytes": 8
                    });
                    return Some((200, vec![], status.to_string().into_bytes()));
                }
                assert_eq!(method, "PUT");
                assert_eq!(path, format!("{route}?offset={}", bytes.len()));
                assert_eq!(headers["x-chunk-sha256"], sha256_hex(body));
                let first = calls.fetch_add(1, Ordering::SeqCst) == 0;
                if !first || first_put_committed {
                    bytes.extend_from_slice(body);
                }
                if first {
                    // Drop the carrier before an acknowledgement can reach the client.
                    return None;
                }
                let ack = json!({
                    "upload_id": ID,
                    "next_offset": bytes.len(),
                    "total_bytes": DATA.len(),
                    "complete": bytes.len() == DATA.len()
                });
                Some((200, vec![], ack.to_string().into_bytes()))
            },
        )
        .await;
        let now = epoch_secs();
        let mut credential =
            observer_relay_credential(pin, 1, relay.origin.clone(), mint_jwt(now, now + 3600));
        credential.endpoints.clear();
        let new_client = || {
            Arc::new(
                ObserverClient::new(credential.clone(), Arc::new(AtomicBool::new(true))).unwrap(),
            )
        };
        let state = ResumableUploadState {
            journal: INSTANCE_ID.into(),
            upload_id: ID.into(),
            next_offset: 0,
            total_bytes: DATA.len() as u64,
            chunk_bytes: 8,
            unanswered_bytes: None,
        };
        let checkpoint = serde_json::to_vec(&state).unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(15), async {
            let mut interrupted = ResumableUploadSession::open(new_client()).await.unwrap();
            assert!(matches!(
                interrupted.put_chunk(ID, 0, &DATA[..8]).await,
                Ok(UploadChunkReply::Retry) | Err(_)
            ));
            interrupted.close().await;
            let mut resume = ResumableUploadSession::open(new_client()).await.unwrap();
            let mut state: ResumableUploadState = serde_json::from_slice(&checkpoint).unwrap();
            let UploadStatusReply::Open {
                upload_id,
                next_offset,
                total_bytes,
                chunk_bytes,
                ..
            } = resume.get_status(ID, "stable").await.unwrap()
            else {
                panic!("expected durable cursor")
            };
            assert!(state.reconcile(&upload_id, next_offset, total_bytes, chunk_bytes));
            assert_eq!(state.next_offset, if first_put_committed { 8 } else { 0 });
            while state.next_offset < state.total_bytes {
                let start = state.next_offset;
                let end = start + state.chunk_bytes;
                let UploadChunkReply::Accepted { next_offset, .. } = resume
                    .put_chunk(ID, start, &DATA[start as usize..end as usize])
                    .await
                    .unwrap()
                else {
                    panic!("expected chunk accepted")
                };
                assert_eq!(next_offset, end);
                state.next_offset = next_offset;
            }
            resume.close().await;
        })
        .await
        .expect("relay did not resume after its first connection dropped");
        assert_eq!(durable.lock().unwrap().as_slice(), DATA);
        relay.abort();
    }
}
