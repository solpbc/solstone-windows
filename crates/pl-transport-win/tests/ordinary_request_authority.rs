// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Production-helper coverage for the ordinary-request authority registry.

mod support;

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use observer_pl::ingest::{FilePart, IngestStatus};
use pl_transport_win::client::ObserverClient;
use pl_transport_win::{transport_error_code, ClientSlot, TransportError};
use spl_core::frame::{Frame, FrameDecoder, FLAG_CLOSE, FLAG_DATA, FLAG_WINDOW, RECOMMENDED_CHUNK};
use spl_core::mux::{MuxError, INITIAL_WINDOW};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use tokio_rustls::TlsAcceptor;

use support::journal_fake::{direct_credential, read_framed_request, self_signed, server_config};

const DAY: &str = "20260914";
const POST_CONNECT_CAP: usize = 64 * 1024;

#[derive(Debug, Clone, Copy)]
enum DirectDropPoint {
    Before,
    Partial,
    Complete,
}

fn http_response_with_total(total: usize, prefix: &[u8], fill: u8) -> Vec<u8> {
    let mut body = prefix.to_vec();
    loop {
        let head = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
            body.len()
        );
        let desired_body_len = total
            .checked_sub(head.len())
            .expect("response cap accommodates HTTP response head");
        assert!(desired_body_len >= prefix.len());
        if desired_body_len == body.len() {
            let mut response = head.into_bytes();
            response.extend_from_slice(&body);
            return response;
        }
        body.truncate(prefix.len());
        body.resize(desired_body_len, fill);
    }
}

async fn write_response(
    tls: &mut tokio_rustls::server::TlsStream<tokio::net::TcpStream>,
    stream_id: u32,
    response: Vec<u8>,
) {
    // Stay below one entire receive window so the final assembled-cap chunk
    // cannot race the peer's WINDOW grant with TLS close notification.
    let chunks = response.chunks(RECOMMENDED_CHUNK / 4).collect::<Vec<_>>();
    let mut credit = INITIAL_WINDOW as i64;
    let mut decoder = FrameDecoder::new();
    let mut read_buf = [0u8; 4096];
    for (index, chunk) in chunks.iter().enumerate() {
        while credit < chunk.len() as i64 {
            let read = tls.read(&mut read_buf).await.unwrap();
            assert!(read > 0, "client closed before granting response credit");
            decoder.feed(&read_buf[..read]);
            for frame in decoder.drain().unwrap() {
                if frame.stream_id == stream_id
                    && frame.flags & FLAG_WINDOW != 0
                    && frame.payload.len() == 4
                {
                    credit += i64::from(u32::from_be_bytes(frame.payload[..4].try_into().unwrap()));
                }
            }
        }
        let flags = FLAG_DATA | ((index + 1 == chunks.len()) as u8 * FLAG_CLOSE);
        let frame = Frame::new(stream_id, flags, chunk.to_vec());
        tls.write_all(&frame.encode().unwrap()).await.unwrap();
        credit -= chunk.len() as i64;
    }
    tls.flush().await.unwrap();
    // The mux CLOSE is the response terminator. Keep TLS alive until the
    // production client closes so an exact-cap final DATA frame is not raced by
    // a TLS close notification from this test peer.
    let mut drain = [0u8; 1024];
    while tls.read(&mut drain).await.unwrap_or(0) != 0 {}
}

async fn serve_direct_once(
    listener: TcpListener,
    acceptor: TlsAcceptor,
    accepts: Arc<AtomicUsize>,
    response: Vec<u8>,
) -> Vec<u8> {
    let (tcp, _) = listener.accept().await.unwrap();
    accepts.fetch_add(1, Ordering::SeqCst);
    let mut tls = acceptor.accept(tcp).await.unwrap();
    let (stream_id, request) = read_framed_request(&mut tls).await;
    write_response(&mut tls, stream_id, response).await;
    request
}

async fn serve_direct_until_quiet(
    listener: TcpListener,
    acceptor: TlsAcceptor,
    accepts: Arc<AtomicUsize>,
    response: Vec<u8>,
) {
    while let Ok(Ok((tcp, _))) =
        tokio::time::timeout(Duration::from_secs(2), listener.accept()).await
    {
        accepts.fetch_add(1, Ordering::SeqCst);
        let mut tls = acceptor.accept(tcp).await.unwrap();
        let (stream_id, _) = read_framed_request(&mut tls).await;
        write_response(&mut tls, stream_id, response.clone()).await;
    }
}

async fn serve_direct_drop_then_response(
    listener: TcpListener,
    acceptor: TlsAcceptor,
    accepts: Arc<AtomicUsize>,
    drop_point: DirectDropPoint,
    response: Vec<u8>,
) -> Vec<Vec<u8>> {
    let (tcp, _) = listener.accept().await.unwrap();
    accepts.fetch_add(1, Ordering::SeqCst);
    match drop_point {
        DirectDropPoint::Before => drop(tcp),
        DirectDropPoint::Partial | DirectDropPoint::Complete => {
            let mut tls = acceptor.accept(tcp).await.unwrap();
            match drop_point {
                DirectDropPoint::Partial => {
                    let mut one_byte = [0u8; 1];
                    let _ = tls.read(&mut one_byte).await.unwrap();
                }
                DirectDropPoint::Complete => {
                    let _ = read_framed_request(&mut tls).await;
                }
                DirectDropPoint::Before => unreachable!(),
            }
        }
    }

    let (tcp, _) = listener.accept().await.unwrap();
    accepts.fetch_add(1, Ordering::SeqCst);
    let mut tls = acceptor.accept(tcp).await.unwrap();
    let (stream_id, request) = read_framed_request(&mut tls).await;
    write_response(&mut tls, stream_id, response).await;
    vec![request]
}

async fn serve_direct_drop_once(
    listener: TcpListener,
    acceptor: TlsAcceptor,
    accepts: Arc<AtomicUsize>,
    drop_point: DirectDropPoint,
) {
    let (tcp, _) = listener.accept().await.unwrap();
    accepts.fetch_add(1, Ordering::SeqCst);
    match drop_point {
        DirectDropPoint::Before => drop(tcp),
        DirectDropPoint::Partial | DirectDropPoint::Complete => {
            let mut tls = acceptor.accept(tcp).await.unwrap();
            match drop_point {
                DirectDropPoint::Partial => {
                    let mut one_byte = [0u8; 1];
                    let _ = tls.read(&mut one_byte).await.unwrap();
                }
                DirectDropPoint::Complete => {
                    let _ = read_framed_request(&mut tls).await;
                }
                DirectDropPoint::Before => unreachable!(),
            }
        }
    }
}

fn response_body(request: &[u8]) -> &'static [u8] {
    let request = String::from_utf8_lossy(request);
    if request.starts_with("GET /app/network/api/clients HTTP") {
        br#"{"clients":[{"cid":"sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","display_label":"device"}]}"#
    } else if request.starts_with("POST /app/devices/ingest ") {
        br#"{"status":"ok","segment":"120000_300"}"#
    } else if request.starts_with("GET /app/devices/ingest/manifest/") {
        br#"{"version":1,"day":"20260914","segments":{}}"#
    } else if request.starts_with("GET /app/devices/ingest/manifest ") {
        br#"{"days":{"20260914":{"segments":0}}}"#
    } else if request.starts_with("GET /app/devices/ingest/segments/") {
        br#"{"items":[],"total":0,"protocol_version":3}"#
    } else if request.starts_with("GET /app/devices/ingest/obsidian/vaults ") {
        br#"{"vaults":[]}"#
    } else if request.starts_with("GET /api/system/status ") {
        br#"{"version":{"current":"2026.9.14"}}"#
    } else if request.starts_with("GET /api/system/about ") {
        br#"{"protocol_version":1,"version":"2026.9.14","os":"ubuntu","os_version":"24.04","arch":"x86_64"}"#
    } else if request.starts_with("DELETE /app/network/api/clients/") {
        b""
    } else {
        br#"{}"#
    }
}

async fn serve_ordinary_routes(
    listener: TcpListener,
    acceptor: TlsAcceptor,
    accepts: Arc<AtomicUsize>,
    request_count: usize,
) -> Vec<Vec<u8>> {
    let mut requests = Vec::new();
    for _ in 0..request_count {
        let (tcp, _) = listener.accept().await.unwrap();
        accepts.fetch_add(1, Ordering::SeqCst);
        let mut tls = acceptor.accept(tcp).await.unwrap();
        let (stream_id, request) = read_framed_request(&mut tls).await;
        let body = response_body(&request);
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            body.len(),
            String::from_utf8_lossy(body)
        );
        let frame = Frame::new(stream_id, FLAG_DATA | FLAG_CLOSE, response.into_bytes());
        tls.write_all(&frame.encode().unwrap()).await.unwrap();
        tls.flush().await.unwrap();
        let _ = tls.shutdown().await;
        requests.push(request);
    }
    requests
}

async fn serve_one_system_status(
    listener: TcpListener,
    acceptor: TlsAcceptor,
    accepts: Arc<AtomicUsize>,
) {
    let (tcp, _) = listener.accept().await.unwrap();
    accepts.fetch_add(1, Ordering::SeqCst);
    let mut tls = acceptor.accept(tcp).await.unwrap();
    let (stream_id, request) = read_framed_request(&mut tls).await;
    assert!(String::from_utf8_lossy(&request).starts_with("GET /api/system/status HTTP/1.1"));
    let body = br#"{"version":{"current":"2026.9.14"}}"#;
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
        body.len(),
        String::from_utf8_lossy(body)
    );
    let frame = Frame::new(stream_id, FLAG_DATA | FLAG_CLOSE, response.into_bytes());
    tls.write_all(&frame.encode().unwrap()).await.unwrap();
    tls.flush().await.unwrap();
    let _ = tls.shutdown().await;
}

async fn ordinary_client() -> (ObserverClient, Arc<AtomicUsize>, JoinHandle<Vec<Vec<u8>>>) {
    ordinary_client_with_route_count(15).await
}

async fn ordinary_client_with_route_count(
    request_count: usize,
) -> (ObserverClient, Arc<AtomicUsize>, JoinHandle<Vec<Vec<u8>>>) {
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let accepts = Arc::new(AtomicUsize::new(0));
    let server = tokio::spawn(serve_ordinary_routes(
        listener,
        TlsAcceptor::from(Arc::new(server_config(cert, key))),
        accepts.clone(),
        request_count,
    ));
    (
        ObserverClient::new(
            direct_credential(pin, port),
            Arc::new(std::sync::atomic::AtomicBool::new(true)),
        )
        .unwrap(),
        accepts,
        server,
    )
}

fn relay_only_credential(pin: Vec<u8>, relay_port: u16) -> pl_transport_win::Credential {
    let mut credential = direct_credential(pin, 9);
    credential.endpoints.clear();
    credential.relay_origin = Some(format!("http://127.0.0.1:{relay_port}"));
    credential.device_token = Some("test-device-token".into());
    credential.device_token_expires_at = Some(1_900_000_000);
    credential
}

async fn assert_no_relay_tcp_dial(listener: &TcpListener) {
    assert!(
        tokio::time::timeout(Duration::from_millis(100), listener.accept())
            .await
            .is_err(),
        "fenced ordinary request reached the relay listener"
    );
}

#[tokio::test]
async fn all_nine_production_helpers_use_the_shared_ordinary_request_authority() {
    let (client, accepts, server) = ordinary_client_with_route_count(11).await;

    client.list_paired_devices().await.unwrap();
    client.get_clients_self().await.unwrap();
    client
        .put_clients_self(br#"{"label":"desk"}"#)
        .await
        .unwrap();
    client.get_relay_access().await.unwrap();
    let (ingest, _) = client
        .ingest(
            "120000_300",
            DAY,
            vec![FilePart {
                filename: "proof.bin".into(),
                content_type: "application/octet-stream".into(),
                bytes: vec![1, 2, 3],
            }],
            None,
        )
        .await
        .unwrap();
    assert_eq!(ingest.status, IngestStatus::Ok);
    client.ingest_manifest().await.unwrap();
    client.ingest_manifest_day(DAY).await.unwrap();
    client.list_segments(DAY).await.unwrap();
    assert_eq!(client.system_status().await.unwrap(), "2026.9.14");
    assert_eq!(client.system_about().await.unwrap().status, 200);
    client
        .retire_client("sha256:0123456789abcdef")
        .await
        .unwrap();

    let requests = server.await.unwrap();
    assert_eq!(accepts.load(Ordering::SeqCst), 11);
    assert_eq!(requests.len(), 11);
    for request in &requests {
        let request = String::from_utf8_lossy(request);
        assert_eq!(request.matches("X-Solstone-Protocol-Version: 3").count(), 1);
        assert!(!request.contains("Authorization:"));
        assert!(!request.contains("X-Solstone-Observer:"));
    }
}

#[tokio::test]
async fn all_fifteen_production_helpers_use_the_shared_ordinary_request_authority() {
    let (client, accepts, server) = ordinary_client().await;

    client.list_paired_devices().await.unwrap();
    client.get_clients_self().await.unwrap();
    client
        .put_clients_self(br#"{"label":"desk"}"#)
        .await
        .unwrap();
    client.get_relay_access().await.unwrap();
    let (ingest, _) = client
        .ingest(
            "120000_300",
            DAY,
            vec![FilePart {
                filename: "proof.bin".into(),
                content_type: "application/octet-stream".into(),
                bytes: vec![1, 2, 3],
            }],
            None,
        )
        .await
        .unwrap();
    assert_eq!(ingest.status, IngestStatus::Ok);
    client.ingest_manifest().await.unwrap();
    client.ingest_manifest_day(DAY).await.unwrap();
    client.list_segments(DAY).await.unwrap();
    assert_eq!(client.system_status().await.unwrap(), "2026.9.14");
    assert_eq!(client.system_about().await.unwrap().status, 200);
    client
        .retire_client("sha256:0123456789abcdef")
        .await
        .unwrap();
    client.get_migration_state().await.unwrap();
    client.put_migration_decision(b"{}").await.unwrap();
    client.get_local_endpoints().await.unwrap();
    let vaults = client.obsidian_vaults().await.unwrap();
    assert_eq!(vaults.status, 200);

    let requests = server.await.unwrap();
    assert_eq!(accepts.load(Ordering::SeqCst), 15);
    let targets: Vec<_> = requests
        .iter()
        .map(|request| {
            String::from_utf8_lossy(request)
                .lines()
                .next()
                .unwrap()
                .to_string()
        })
        .collect();
    assert_eq!(
        targets,
        [
            "GET /app/network/api/clients HTTP/1.1",
            "GET /app/network/api/clients/self HTTP/1.1",
            "PUT /app/network/api/clients/self HTTP/1.1",
            "GET /app/network/api/relay/access HTTP/1.1",
            "POST /app/devices/ingest HTTP/1.1",
            "GET /app/devices/ingest/manifest HTTP/1.1",
            "GET /app/devices/ingest/manifest/20260914 HTTP/1.1",
            "GET /app/devices/ingest/segments/20260914 HTTP/1.1",
            "GET /api/system/status HTTP/1.1",
            "GET /api/system/about HTTP/1.1",
            "DELETE /app/network/api/clients/sha256:0123456789abcdef HTTP/1.1",
            "GET /app/network/api/clients/self/migration HTTP/1.1",
            "PUT /app/network/api/clients/self/migration HTTP/1.1",
            "GET /app/network/local-endpoints HTTP/1.1",
            "GET /app/devices/ingest/obsidian/vaults HTTP/1.1",
        ]
    );
    for request in &requests {
        let request = String::from_utf8_lossy(request);
        assert_eq!(request.matches("X-Solstone-Protocol-Version: 3").count(), 1);
        assert!(!request.contains("Authorization:"));
        assert!(!request.contains("X-Solstone-Observer:"));
    }
    assert!(String::from_utf8_lossy(&requests[2]).contains("content-type: application/json"));
    assert!(String::from_utf8_lossy(&requests[4]).contains("Content-Type: multipart/form-data"));
    assert!(String::from_utf8_lossy(&requests[8]).contains("Cache-Control: no-cache"));
}

#[tokio::test]
async fn relay_fencing_does_not_block_a_reachable_direct_ordinary_request() {
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let accepts = Arc::new(AtomicUsize::new(0));
    let server = tokio::spawn(serve_one_system_status(
        listener,
        TlsAcceptor::from(Arc::new(server_config(cert, key))),
        accepts.clone(),
    ));
    let client = Arc::new(
        ObserverClient::new(
            direct_credential(pin, port),
            Arc::new(std::sync::atomic::AtomicBool::new(true)),
        )
        .unwrap(),
    );
    let slot = ClientSlot::new(client);

    slot.disable_relay();
    assert_eq!(slot.load().system_status().await.unwrap(), "2026.9.14");
    server.await.unwrap();
    assert_eq!(accepts.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn direct_replay_safe_helpers_retry_before_and_during_request_writes() {
    for drop_point in [DirectDropPoint::Before, DirectDropPoint::Partial] {
        let (cert, key) = self_signed();
        let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let accepts = Arc::new(AtomicUsize::new(0));
        let server = tokio::spawn(serve_direct_drop_then_response(
            listener,
            TlsAcceptor::from(Arc::new(server_config(cert, key))),
            accepts.clone(),
            drop_point,
            http_response_with_total(256, br#"{"items":[],"total":0,"protocol_version":3}"#, b' '),
        ));
        let client = ObserverClient::new(
            direct_credential(pin, port),
            Arc::new(std::sync::atomic::AtomicBool::new(true)),
        )
        .unwrap();

        client.list_segments(DAY).await.unwrap();
        server.await.unwrap();
        assert!(
            accepts.load(Ordering::SeqCst) > 1,
            "ReplaySafe list_segments did not retry after {drop_point:?}"
        );
    }
}

#[tokio::test]
async fn direct_forbid_after_write_never_retries_partial_or_complete_put() {
    for drop_point in [DirectDropPoint::Partial, DirectDropPoint::Complete] {
        let (cert, key) = self_signed();
        let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let accepts = Arc::new(AtomicUsize::new(0));
        let server = tokio::spawn(serve_direct_drop_once(
            listener,
            TlsAcceptor::from(Arc::new(server_config(cert, key))),
            accepts.clone(),
            drop_point,
        ));
        let client = ObserverClient::new(
            direct_credential(pin, port),
            Arc::new(std::sync::atomic::AtomicBool::new(true)),
        )
        .unwrap();

        let transport_error = client
            .put_clients_self(br#"{"label":"desk"}"#)
            .await
            .unwrap_err();
        assert!(matches!(transport_error, TransportError::ReplayUnsafe));
        assert_eq!(transport_error_code(&transport_error), "replay_unsafe");
        server.await.unwrap();
        assert_eq!(
            accepts.load(Ordering::SeqCst),
            1,
            "ForbidAfterWrite PUT retried after a write"
        );
    }
}

#[tokio::test]
async fn direct_shared_request_caps_use_exact_assembled_wire_lengths() {
    for (total, prefix, fill, manifest) in [
        (POST_CONNECT_CAP, b"x".as_slice(), b'x', false),
        (
            spl_core::mux::MAX_ASSEMBLED_BYTES,
            br#"{"days":{}}"#.as_slice(),
            b' ',
            true,
        ),
    ] {
        for over_cap in [false, true] {
            let (cert, key) = self_signed();
            let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let port = listener.local_addr().unwrap().port();
            let accepts = Arc::new(AtomicUsize::new(0));
            let response = http_response_with_total(total + usize::from(over_cap), prefix, fill);
            let acceptor = TlsAcceptor::from(Arc::new(server_config(cert, key)));
            let server: JoinHandle<()> = if over_cap {
                tokio::spawn(serve_direct_until_quiet(
                    listener,
                    acceptor,
                    accepts.clone(),
                    response,
                ))
            } else {
                let server_accepts = accepts.clone();
                tokio::spawn(async move {
                    let _ = serve_direct_once(listener, acceptor, server_accepts, response).await;
                })
            };
            let client = ObserverClient::new(
                direct_credential(pin, port),
                Arc::new(std::sync::atomic::AtomicBool::new(true)),
            )
            .unwrap();

            let result = if manifest {
                client.ingest_manifest().await.map(|_| ())
            } else {
                client
                    .get_clients_self()
                    .await
                    .map(|_| ())
                    .map_err(pl_transport_win::client::RouteError::Transport)
            };
            server.await.unwrap();
            if over_cap {
                assert!(matches!(
                    result,
                    Err(pl_transport_win::client::RouteError::Transport(
                        TransportError::Mux(MuxError::CapExceeded)
                    ))
                ));
            } else {
                assert!(
                    result.is_ok(),
                    "exact assembled cap {total} (manifest={manifest}) failed: {result:?}"
                );
            }
            assert_eq!(accepts.load(Ordering::SeqCst), 1);
        }
    }
}

#[tokio::test]
async fn stale_slot_incarnation_blocks_old_relay_only_helper_without_a_relay_dial() {
    let (relay_cert, _) = self_signed();
    let relay_pin = spl_core::ca::sha256(relay_cert.as_ref())[..16].to_vec();
    let relay_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let credential = relay_only_credential(relay_pin, relay_listener.local_addr().unwrap().port());
    let old = Arc::new(
        ObserverClient::new(
            credential.clone(),
            Arc::new(std::sync::atomic::AtomicBool::new(true)),
        )
        .unwrap(),
    );
    let slot = ClientSlot::new(old.clone());
    let cas = old.current_cas_key().unwrap();
    slot.replace_from_incumbent(
        credential,
        cas,
        pl_transport_win::client::RelayEligibility::FromCredential,
    )
    .unwrap();

    assert!(matches!(
        old.system_status().await,
        Err(TransportError::RelayRetired)
    ));
    assert!(matches!(
        old.retire_client("sha256:0123456789abcdef").await,
        Err(TransportError::RelayRetired)
    ));
    assert_no_relay_tcp_dial(&relay_listener).await;

    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let accepts = Arc::new(AtomicUsize::new(0));
    let server = tokio::spawn(serve_one_system_status(
        listener,
        TlsAcceptor::from(Arc::new(server_config(cert, key))),
        accepts.clone(),
    ));
    let direct = ObserverClient::new(
        direct_credential(pin, port),
        Arc::new(std::sync::atomic::AtomicBool::new(true)),
    )
    .unwrap();
    assert_eq!(direct.system_status().await.unwrap(), "2026.9.14");
    server.await.unwrap();
    assert_eq!(accepts.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn retired_slot_blocks_relay_only_helper_without_a_relay_dial() {
    let (relay_cert, _) = self_signed();
    let relay_pin = spl_core::ca::sha256(relay_cert.as_ref())[..16].to_vec();
    let relay_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let credential = relay_only_credential(relay_pin, relay_listener.local_addr().unwrap().port());
    let client = Arc::new(
        ObserverClient::new(
            credential,
            Arc::new(std::sync::atomic::AtomicBool::new(true)),
        )
        .unwrap(),
    );
    let slot = ClientSlot::new(client.clone());
    slot.retire();

    assert!(matches!(
        client.system_status().await,
        Err(TransportError::RelayRetired)
    ));
    assert!(matches!(
        client.retire_client("sha256:0123456789abcdef").await,
        Err(TransportError::RelayRetired)
    ));
    assert_no_relay_tcp_dial(&relay_listener).await;

    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let accepts = Arc::new(AtomicUsize::new(0));
    let server = tokio::spawn(serve_one_system_status(
        listener,
        TlsAcceptor::from(Arc::new(server_config(cert, key))),
        accepts.clone(),
    ));
    let direct = ObserverClient::new(
        direct_credential(pin, port),
        Arc::new(std::sync::atomic::AtomicBool::new(true)),
    )
    .unwrap();
    assert_eq!(direct.system_status().await.unwrap(), "2026.9.14");
    server.await.unwrap();
    assert_eq!(accepts.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn link_identity_against_local_loopback_peer_with_gate_closed_and_committed_true() {
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let accepts = Arc::new(AtomicUsize::new(0));
    let response_body = br#"{"instance_id":"journal-test-instance","committed":true}"#;
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
        response_body.len()
    )
    .into_bytes();
    let mut full_response = response;
    full_response.extend_from_slice(response_body);

    let server = tokio::spawn(serve_direct_once(
        listener,
        TlsAcceptor::from(Arc::new(server_config(cert, key))),
        accepts.clone(),
        full_response,
    ));

    let gate = Arc::new(AtomicBool::new(false));
    let client = ObserverClient::new(direct_credential(pin, port), gate.clone()).unwrap();

    let identity = client.get_link_identity().await.unwrap();
    assert_eq!(
        identity.instance_id.as_deref(),
        Some("journal-test-instance")
    );
    assert!(identity.mark.is_none());
    assert!(identity.committed);
    assert!(!gate.load(Ordering::Acquire), "gate must remain closed");

    let request = server.await.unwrap();
    assert_eq!(accepts.load(Ordering::SeqCst), 1);
    let first_line = String::from_utf8_lossy(&request)
        .lines()
        .next()
        .unwrap()
        .to_string();
    assert_eq!(first_line, "GET /app/link/api/identity HTTP/1.1");
}

#[tokio::test]
async fn link_identity_refuses_non_loopback_endpoint_without_dial_and_keeps_gate_closed() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let (cert, _) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();

    let mut cred = direct_credential(pin, port);
    cred.endpoints[0].host = "192.0.2.1".to_string();

    let gate = Arc::new(AtomicBool::new(false));
    let client = ObserverClient::new(cred, gate.clone()).unwrap();

    let err = client.get_link_identity().await.unwrap_err();
    assert!(matches!(err, TransportError::NoEndpoint));
    assert!(!gate.load(Ordering::Acquire), "gate must remain closed");

    tokio::time::sleep(Duration::from_millis(50)).await;
}

#[tokio::test]
async fn social_status_probe_classifies_responses_without_following_redirects() {
    use pl_transport_win::SocialJoinCapability;

    let cases = [
        (
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 16\r\n\r\n{\"enabled\":true}",
            SocialJoinCapability::Supported,
        ),
        (
            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 13\r\n\r\n<html></html>",
            SocialJoinCapability::Unreachable,
        ),
        (
            "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n",
            SocialJoinCapability::NeedsUpdate,
        ),
        (
            "HTTP/1.1 501 Not Implemented\r\nContent-Length: 0\r\n\r\n",
            SocialJoinCapability::NeedsUpdate,
        ),
        (
            "HTTP/1.1 302 Found\r\nLocation: /init\r\nContent-Length: 0\r\n\r\n",
            SocialJoinCapability::NotReady,
        ),
        (
            "HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\n\r\n",
            SocialJoinCapability::Unreachable,
        ),
    ];

    for (raw_response, expected) in cases {
        let (cert, key) = self_signed();
        let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let accepts = Arc::new(AtomicUsize::new(0));
        let server = tokio::spawn(serve_direct_once(
            listener,
            TlsAcceptor::from(Arc::new(server_config(cert, key))),
            accepts.clone(),
            raw_response.as_bytes().to_vec(),
        ));
        let client = ObserverClient::new(
            direct_credential(pin, port),
            Arc::new(AtomicBool::new(true)),
        )
        .unwrap();

        let outcome = client.probe_social_status().await;
        assert_eq!(outcome, expected, "response: {raw_response}");

        let request = server.await.unwrap();
        assert_eq!(accepts.load(Ordering::SeqCst), 1);
        let req_text = String::from_utf8_lossy(&request);
        assert!(req_text.starts_with("GET /app/experiences/api/social/status HTTP/1.1"));
        assert!(req_text.contains("Cache-Control: no-cache"));
        assert_eq!(
            req_text.matches("X-Solstone-Protocol-Version: 3").count(),
            1
        );
        assert!(!req_text.contains("Authorization:"));
    }

    // Closed gate refuses without dialing and classifies as Unreachable.
    let (cert, _) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let client = ObserverClient::new(
        direct_credential(pin, port),
        Arc::new(AtomicBool::new(false)),
    )
    .unwrap();
    assert_eq!(
        client.probe_social_status().await,
        SocialJoinCapability::Unreachable
    );
    assert!(
        tokio::time::timeout(Duration::from_millis(50), listener.accept())
            .await
            .is_err(),
        "gated social status probe must not dial while gate is closed"
    );
}

#[tokio::test]
async fn sources_catalog_fetches_v1_catalog_over_framed_tls_and_handles_404_403_and_closed_gate() {
    use pl_transport_win::client::SourceAdvert;
    use pl_transport_win::sources_catalog::SourcesCatalogReply;

    let body = r#"{"version":1,"waiting":{"repairs_count":0,"staged_reviews":[{"id":"20261204_120000","source":"day_one","display_name":"Day One","file_name":"DayOne.zip","days":12,"thoughts":34,"href":"/app/import/20261204_120000"}],"active_uploads_count":0},"syncs":[{"slug":"email","name":"email","description":"Gmail and IMAP","icon":"mail","status":"available","status_label":"connect","href":"/app/sources/email","synonyms":["gmail"]}],"categories":[{"slug":"popular","label":"popular"}],"importers":[{"slug":"old_blogs","name":"old blogs","description":"Blog exports","icon":"rss","scope_label":"blog export","categories":["blogs"],"synonyms":["blog"],"family":["WordPress"],"popular":false,"heavy_desktop":false,"has_guide":true,"accept":".xml,.zip","href":"/app/import/#guide/old_blogs"}],"devices":[],"devices_unavailable":false,"device_sources":[{"slug":"location","name":"location","description":"Places","icon":"map-pin","platforms":["ios","android"],"scope_label":"iphone and android","synonyms":["places"],"active_on":[]}]}"#;
    let ok_response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );

    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let accepts = Arc::new(AtomicUsize::new(0));
    let server = tokio::spawn(serve_direct_once(
        listener,
        TlsAcceptor::from(Arc::new(server_config(cert, key))),
        accepts.clone(),
        ok_response.into_bytes(),
    ));
    let client = ObserverClient::new(
        direct_credential(pin, port),
        Arc::new(AtomicBool::new(true)),
    )
    .unwrap();

    let SourcesCatalogReply::Ok(catalog) = client.sources_catalog().await else {
        panic!("expected Ok catalog");
    };
    assert_eq!(catalog.version, 1);
    assert_eq!(catalog.categories[0].slug, "popular");
    assert_eq!(catalog.importers[0].family, vec!["WordPress"]);
    assert_eq!(catalog.waiting.staged_reviews[0].id, "20261204_120000");

    let request = server.await.unwrap();
    assert_eq!(accepts.load(Ordering::SeqCst), 1);
    let req_text = String::from_utf8_lossy(&request);
    assert!(req_text.starts_with("GET /app/sources/api/catalog HTTP/1.1"));
    assert!(req_text.contains("Accept: application/json"));
    assert!(req_text.contains("Cache-Control: no-cache"));
    assert_eq!(
        req_text.matches("X-Solstone-Protocol-Version: 3").count(),
        1
    );
    assert!(!req_text.contains("Authorization:"));
    assert!(!req_text.contains("X-Solstone-Observer:"));

    // 404 classifies as Unsupported without revoking source adverts.
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let accepts = Arc::new(AtomicUsize::new(0));
    let server = tokio::spawn(serve_direct_once(
        listener,
        TlsAcceptor::from(Arc::new(server_config(cert, key))),
        accepts.clone(),
        b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".to_vec(),
    ));
    let client = ObserverClient::new(
        direct_credential(pin, port),
        Arc::new(AtomicBool::new(true)),
    )
    .unwrap();
    assert_eq!(
        client.sources_catalog().await,
        SourcesCatalogReply::Unsupported
    );
    server.await.unwrap();
    assert_ne!(client.source_advert(), Some(SourceAdvert::Revoked));

    // 403 classifies as Refused and latches SourceAdvert::Revoked.
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let accepts = Arc::new(AtomicUsize::new(0));
    let server = tokio::spawn(serve_direct_once(
        listener,
        TlsAcceptor::from(Arc::new(server_config(cert, key))),
        accepts.clone(),
        b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n".to_vec(),
    ));
    let client = ObserverClient::new(
        direct_credential(pin, port),
        Arc::new(AtomicBool::new(true)),
    )
    .unwrap();
    assert_eq!(client.sources_catalog().await, SourcesCatalogReply::Refused);
    server.await.unwrap();
    assert_eq!(client.source_advert(), Some(SourceAdvert::Revoked));

    // Closed gate refuses without dialing.
    let (cert, _) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let client = ObserverClient::new(
        direct_credential(pin, port),
        Arc::new(AtomicBool::new(false)),
    )
    .unwrap();
    assert_eq!(client.sources_catalog().await, SourcesCatalogReply::Offline);
    assert!(
        tokio::time::timeout(Duration::from_millis(50), listener.accept())
            .await
            .is_err(),
        "gated sources_catalog must not dial while gate is closed"
    );
}

async fn tile_icon_once(body: &[u8], cid: &str) -> (Option<Vec<u8>>, String) {
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let accepts = Arc::new(AtomicUsize::new(0));
    let mut raw = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\n\r\n",
        body.len()
    )
    .into_bytes();
    raw.extend_from_slice(body);
    let server = tokio::spawn(serve_direct_once(
        listener,
        TlsAcceptor::from(Arc::new(server_config(cert, key))),
        accepts.clone(),
        raw,
    ));
    let client = ObserverClient::new(
        direct_credential(pin, port),
        Arc::new(AtomicBool::new(true)),
    )
    .unwrap();
    let reply = client.tile_icon(cid, "image/png").await;
    let request = server.await.unwrap();
    (reply, String::from_utf8_lossy(&request).into_owned())
}

/// The raw CID (`b` + base32 of `01 55 12 20` and the SHA-256) of `bytes`.
fn raw_cid(bytes: &[u8]) -> String {
    let digest = spl_core::ca::sha256(bytes);
    let mut raw = vec![0x01, 0x55, 0x12, 0x20];
    raw.extend_from_slice(&digest);
    const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyz234567";
    let mut out = String::from("b");
    let (mut buffer, mut bits) = (0u32, 0u32);
    for byte in raw {
        buffer = (buffer << 8) | u32::from(byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(ALPHABET[((buffer >> bits) & 31) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(ALPHABET[((buffer << (5 - bits)) & 31) as usize] as char);
    }
    out
}

fn png_header(w: u32, h: u32) -> Vec<u8> {
    let mut b = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];
    b.extend_from_slice(b"IHDR");
    b.extend_from_slice(&w.to_be_bytes());
    b.extend_from_slice(&h.to_be_bytes());
    b.extend_from_slice(&[8, 6, 0, 0, 0]);
    b
}

#[tokio::test]
async fn a_tile_icon_is_kept_only_when_its_bytes_are_the_cid() {
    let honest = png_header(64, 64);
    let cid = raw_cid(&honest);
    let (reply, request) = tile_icon_once(&honest, &cid).await;
    assert_eq!(reply.as_deref(), Some(honest.as_slice()));
    assert!(request.starts_with(&format!("GET /app/tiles/api/blobs/{cid} HTTP/1.1")));

    // Another drawable icon, served under the first one's CID.
    let (reply, _) = tile_icon_once(&png_header(65, 64), &cid).await;
    assert_eq!(reply, None);
}

async fn tile_pins_once(
    raw: &[u8],
    revision: Option<&str>,
) -> (
    pl_transport_win::tile_pins::PinsReply,
    String,
    ObserverClient,
) {
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let accepts = Arc::new(AtomicUsize::new(0));
    let server = tokio::spawn(serve_direct_once(
        listener,
        TlsAcceptor::from(Arc::new(server_config(cert, key))),
        accepts.clone(),
        raw.to_vec(),
    ));
    let client = ObserverClient::new(
        direct_credential(pin, port),
        Arc::new(AtomicBool::new(true)),
    )
    .unwrap();
    let reply = client.tile_pins(revision).await;
    let request = server.await.unwrap();
    assert_eq!(accepts.load(Ordering::SeqCst), 1);
    (
        reply,
        String::from_utf8_lossy(&request).into_owned(),
        client,
    )
}

#[tokio::test]
async fn tile_pins_read_conditionally_and_a_403_leaves_the_pairing_alone() {
    use pl_transport_win::client::SourceAdvert;
    use pl_transport_win::tile_pins::PinsReply;

    let body = r#"{"pins_rev":"r2","items":[{"tile_id":"tl_0123456789abcdef01234567","manifest_cid":"bafkreie2grvv6epokcwlxyj3dexqf2hkhuwxop2pg4p7koagzmg3frn4xi","name":"a made up tile","origin":{"kind":"owner_file"},"pinned_at_ms":1,"has_pending_update":false,"has_wasm_asset":false}]}"#;
    let ok = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nETag: \"r2\"\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    let (reply, request, _) = tile_pins_once(ok.as_bytes(), Some("r1")).await;
    let PinsReply::Replace(snapshot) = reply else {
        panic!("expected a replaced list");
    };
    assert_eq!(snapshot.pins_rev, "r2");
    assert_eq!(snapshot.items.len(), 1);
    assert!(request.starts_with("GET /app/tiles/api/pins HTTP/1.1"));
    assert!(request.contains("If-None-Match: \"r1\""));
    assert_eq!(request.matches("X-Solstone-Protocol-Version: 3").count(), 1);

    let (reply, request, _) = tile_pins_once(
        b"HTTP/1.1 304 Not Modified\r\nETag: \"r2\"\r\nContent-Length: 0\r\n\r\n",
        Some("r2"),
    )
    .await;
    assert_eq!(reply, PinsReply::NotModified);
    assert!(request.contains("If-None-Match: \"r2\""));

    let (reply, _, client) =
        tile_pins_once(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n", None).await;
    assert_eq!(reply, PinsReply::Unavailable);
    assert_ne!(client.source_advert(), Some(SourceAdvert::Revoked));
    assert!(client.refusal_stop().is_none());

    let corrupt =
        r#"{"error":"registry unreadable","reason_code":"registry_corrupt","detail":"x"}"#;
    let raw = format!(
        "HTTP/1.1 503 Service Unavailable\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{corrupt}",
        corrupt.len()
    );
    let (reply, _, _) = tile_pins_once(raw.as_bytes(), Some("r2")).await;
    assert_eq!(reply, PinsReply::Corrupt);

    let (reply, _, _) =
        tile_pins_once(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n", None).await;
    assert_eq!(reply, PinsReply::Off);

    // Closed gate refuses without dialing.
    let (cert, _) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let client = ObserverClient::new(
        direct_credential(pin, port),
        Arc::new(AtomicBool::new(false)),
    )
    .unwrap();
    assert_eq!(client.tile_pins(None).await, PinsReply::Failed);
    assert!(
        tokio::time::timeout(Duration::from_millis(50), listener.accept())
            .await
            .is_err(),
        "gated tile pins must not dial while the gate is closed"
    );
}

#[tokio::test]
async fn takeout_has_one_paired_post_and_a_bounded_selection_response() {
    for status in [200, 307, 503] {
        let (cert, key) = self_signed();
        let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let accepts = Arc::new(AtomicUsize::new(0));
        let body = serde_json::json!({"pending":(0..20000).collect::<Vec<_>>()}).to_string();
        let response = format!(
            "HTTP/1.1 {status} Result\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        let server = tokio::spawn(serve_direct_once(
            listener,
            TlsAcceptor::from(Arc::new(server_config(cert, key))),
            accepts.clone(),
            response.into_bytes(),
        ));
        let gate = Arc::new(AtomicBool::new(false));
        let client = ObserverClient::new(direct_credential(pin, port), gate.clone()).unwrap();
        let message = serde_json::json!({"version":1,"action":{"op":"seal"}});
        assert!(client.takeout_photos_post(&message).await.is_err());
        assert_eq!(accepts.load(Ordering::SeqCst), 0);
        gate.store(true, Ordering::SeqCst);
        let (code, bytes) = client.takeout_photos_post(&message).await.unwrap();
        assert_eq!(code, status);
        assert_eq!(bytes, body.as_bytes());
        let request = server.await.unwrap();
        let raw = String::from_utf8_lossy(&request);
        assert!(raw.starts_with("POST /app/devices/takeout-photos HTTP/1.1"));
        assert_eq!(raw.matches("X-Solstone-Protocol-Version: 3").count(), 1);
        assert!(raw.contains("Content-Type: application/json"));
        assert_eq!(accepts.load(Ordering::SeqCst), 1);
    }
}

#[tokio::test]
async fn notification_queries_reach_the_peer_escaped_once() {
    let (client, _, server) = ordinary_client_with_route_count(2).await;
    client.notices_changes("a&b", 10, 25).await.unwrap();
    client.notices_list(20, Some("a&b")).await.unwrap();
    let requests = server.await.unwrap();
    assert!(requests[0].starts_with(
        b"GET /api/notifications/changes?generation=a%26b&since=10&wait=25 HTTP/1.1\r\n"
    ));
    assert!(requests[1].starts_with(b"GET /api/notifications?limit=20&cursor=a%26b HTTP/1.1\r\n"));
}

#[tokio::test]
async fn notices_device_post_is_gated_sends_exact_body_handles_statuses_and_never_follows_redirects(
) {
    use pl_transport_win::client::SourceAdvert;
    use pl_transport_win::RouteError;

    let payload = br#"{"event_id":"0123456789abcdef0123456789abcdef","kind":"windows_offline","at":"2026-12-13T18:00:00Z","read":false}"#;

    // Closed gate refuses without dialing.
    let (cert, _key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let gated_client = ObserverClient::new(
        direct_credential(pin, port),
        Arc::new(AtomicBool::new(false)),
    )
    .unwrap();
    assert!(matches!(
        gated_client.notices_device(payload).await,
        Err(RouteError::AwaitingConfirmation)
    ));
    assert!(
        tokio::time::timeout(Duration::from_millis(50), listener.accept())
            .await
            .is_err(),
        "gated notices_device must not dial while gate_open() is false"
    );

    // 200, 403 (does not revoke pairing), 404, 405, 410 all return verbatim over the paired route.
    for (status, reason, body) in [
        (200u16, "OK", r#"{"id":"0123456789abcdef0123456789abcdef"}"#),
        (403, "Forbidden", r#"{"error":"disabled"}"#),
        (404, "Not Found", ""),
        (405, "Method Not Allowed", ""),
        (410, "Gone", ""),
    ] {
        let (cert, key) = self_signed();
        let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let accepts = Arc::new(AtomicUsize::new(0));
        let response = format!(
            "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        let server = tokio::spawn(serve_direct_once(
            listener,
            TlsAcceptor::from(Arc::new(server_config(cert, key))),
            accepts.clone(),
            response.into_bytes(),
        ));
        let client = ObserverClient::new(
            direct_credential(pin, port),
            Arc::new(AtomicBool::new(true)),
        )
        .unwrap();
        let resp = client.notices_device(payload).await.unwrap();
        assert_eq!(resp.status, status);
        assert_eq!(resp.body, body.as_bytes());
        assert_ne!(client.source_advert(), Some(SourceAdvert::Revoked));
        assert!(client.refusal_stop().is_none());
        let request = server.await.unwrap();
        let raw = String::from_utf8_lossy(&request);
        assert!(raw.starts_with("POST /api/notifications/device HTTP/1.1\r\n"));
        assert_eq!(raw.matches("X-Solstone-Protocol-Version: 3").count(), 1);
        assert!(raw.contains("Content-Type: application/json\r\n"));
        assert!(raw.contains("Accept: application/json\r\n"));
        let (_, req_body) = raw
            .split_once("\r\n\r\n")
            .expect("HTTP head/body separator");
        assert_eq!(req_body.as_bytes(), payload);
        assert_eq!(accepts.load(Ordering::SeqCst), 1);
    }

    // 302 with Location pointing to a second listener must never follow the redirect.
    let (cert_a, key_a) = self_signed();
    let pin_a = spl_core::ca::sha256(cert_a.as_ref())[..16].to_vec();
    let listener_a = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port_a = listener_a.local_addr().unwrap().port();
    let listener_b = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port_b = listener_b.local_addr().unwrap().port();
    let accepts_a = Arc::new(AtomicUsize::new(0));
    let redirect = format!(
        "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:{port_b}/api/notifications/device\r\nContent-Length: 0\r\n\r\n"
    );
    let server_a = tokio::spawn(serve_direct_once(
        listener_a,
        TlsAcceptor::from(Arc::new(server_config(cert_a, key_a))),
        accepts_a.clone(),
        redirect.into_bytes(),
    ));
    let client = ObserverClient::new(
        direct_credential(pin_a, port_a),
        Arc::new(AtomicBool::new(true)),
    )
    .unwrap();
    let resp = client.notices_device(payload).await.unwrap();
    assert_eq!(resp.status, 302);
    let _ = server_a.await.unwrap();
    assert_eq!(accepts_a.load(Ordering::SeqCst), 1);
    assert!(
        tokio::time::timeout(Duration::from_millis(80), listener_b.accept())
            .await
            .is_err(),
        "302 Location target must receive 0 connections"
    );
}
