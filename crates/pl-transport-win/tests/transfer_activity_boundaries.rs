// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

mod support;

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use observer_pl::ingest::{FilePart, IngestStatus};
use pl_transport_win::import_client::{
    ImportFile, ImportReply, ResumableUploadSession, UploadChunkReply,
};
use pl_transport_win::ObserverClient;
use serde_json::json;
use spl_core::frame::{Frame, FrameDecoder, FLAG_CLOSE, FLAG_DATA};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;

use support::journal_fake::{direct_credential, self_signed, server_config};

async fn spawn_scripted_peer(
    responses: Vec<(u16, String)>,
) -> (Vec<u8>, u16, tokio::task::JoinHandle<()>) {
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let task = tokio::spawn(async move {
        let cfg = Arc::new(server_config(cert, key));
        let mut remaining = responses.into_iter().peekable();
        while remaining.peek().is_some() {
            let Ok((tcp, _)) = listener.accept().await else {
                break;
            };
            let Ok(mut tls) = TlsAcceptor::from(cfg.clone()).accept(tcp).await else {
                break;
            };
            let mut decoder = FrameDecoder::new();
            let mut buffer = [0u8; 8192];
            while let Some((status, body)) = remaining.peek().cloned() {
                let mut stream_id = None;
                let mut closed = false;
                while !closed {
                    let Ok(n) = tls.read(&mut buffer).await else {
                        break;
                    };
                    if n == 0 {
                        break;
                    }
                    decoder.feed(&buffer[..n]);
                    let Ok(frames) = decoder.drain() else {
                        break;
                    };
                    for frame in frames {
                        if frame.flags & FLAG_DATA != 0 {
                            stream_id = Some(frame.stream_id);
                            let _ = tls
                                .write_all(
                                    &Frame::window(frame.stream_id, frame.payload.len() as u32)
                                        .encode()
                                        .unwrap(),
                                )
                                .await;
                            let _ = tls.flush().await;
                        }
                        if frame.flags & FLAG_CLOSE != 0 {
                            stream_id = Some(frame.stream_id);
                            closed = true;
                        }
                    }
                }
                let Some(sid) = stream_id else {
                    break;
                };
                remaining.next();
                let reason = match status {
                    200 => "OK",
                    400 => "Bad Request",
                    503 => "Service Unavailable",
                    _ => "Status",
                };
                let resp = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                );
                let _ = tls
                    .write_all(
                        &Frame::new(sid, FLAG_DATA | FLAG_CLOSE, resp.into_bytes())
                            .encode()
                            .unwrap(),
                    )
                    .await;
                let _ = tls.flush().await;
            }
        }
    });
    (pin, port, task)
}

fn new_client(pin: Vec<u8>, port: u16) -> (Arc<ObserverClient>, Arc<AtomicUsize>) {
    let wakes = Arc::new(AtomicUsize::new(0));
    let wakes_cb = wakes.clone();
    let client = Arc::new(
        ObserverClient::new(
            direct_credential(pin, port),
            Arc::new(AtomicBool::new(true)),
        )
        .unwrap(),
    );
    client.transfer_activity().set_on_change(Arc::new(move || {
        wakes_cb.fetch_add(1, Ordering::SeqCst);
    }));
    (client, wakes)
}

#[tokio::test]
async fn ingest_capture_records_transfer_bytes_only_on_accepted_200_status() {
    let (pin, port, _task) = spawn_scripted_peer(vec![
        (200, "not-json".to_string()),
        (200, r#"{"status":"conflict"}"#.to_string()),
        (400, r#"{"error":"bad"}"#.to_string()),
        (503, r#"{"error":"busy"}"#.to_string()),
        (200, r#"{"status":"ok","segment":"1"}"#.to_string()),
    ])
    .await;
    let (client, wakes) = new_client(pin, port);
    let activity = client.transfer_activity();
    let part = || {
        vec![FilePart {
            filename: "screen.mp4".to_string(),
            bytes: b"media-bytes".to_vec(),
            content_type: "video/mp4".to_string(),
        }]
    };

    // Malformed 200, rejected 200 conflict, 400, and 503 must NOT activate the 15s byte window.
    for _ in 0..4 {
        let _ = client
            .ingest_capture("1", "20261214", part(), None, &[])
            .await;
        assert!(
            !activity.is_active(),
            "rejected/failed ingest must not leave transfer window active"
        );
    }

    // Nor has anything gone in.
    assert_eq!(activity.delivered_to(), None);

    // Accepted 200 status:"ok" activates the rolling window and wakes observers.
    let wakes_before = wakes.load(Ordering::SeqCst);
    let (resp, _) = client
        .ingest_capture("1", "20261214", part(), None, &[])
        .await
        .unwrap();
    assert_eq!(resp.status, IngestStatus::Ok);
    assert!(activity.is_active());
    assert!(wakes.load(Ordering::SeqCst) > wakes_before);
    assert_eq!(activity.delivered_to().as_deref(), Some("test-instance"));
}

#[tokio::test]
async fn a_takeout_copy_counts_only_when_the_journal_took_it_in() {
    let (pin, port, _task) = spawn_scripted_peer(vec![
        (200, r#"{"result":"left_out"}"#.to_string()),
        (200, r#"{"result":"suppressed"}"#.to_string()),
        (503, r#"{"result":"received"}"#.to_string()),
        (200, r#"{"result":"linked"}"#.to_string()),
    ])
    .await;
    let (client, _wakes) = new_client(pin, port);
    let activity = client.transfer_activity();
    let copy = json!({"version": 2, "action": {"op": "copy"}});

    for _ in 0..3 {
        client.takeout_photos_post(&copy).await.unwrap();
        assert_eq!(activity.delivered_to(), None);
    }
    client.takeout_photos_post(&copy).await.unwrap();
    assert_eq!(activity.delivered_to().as_deref(), Some("test-instance"));
}

#[tokio::test]
async fn save_import_file_records_transfer_bytes_only_on_accepted_reply() {
    let (pin, port, _task) = spawn_scripted_peer(vec![
        (
            400,
            r#"{"error":"refused","reason_code":"bad"}"#.to_string(),
        ),
        (503, r#"{"error":"busy"}"#.to_string()),
        (
            200,
            r#"{"status":"staged","path":"/imports/x/a.txt","timestamp":"20261214_120000"}"#
                .to_string(),
        ),
    ])
    .await;
    let (client, wakes) = new_client(pin, port);
    let activity = client.transfer_activity();
    let dir = tempfile::tempdir().unwrap();
    let file_path = dir.path().join("a.txt");
    std::fs::write(&file_path, b"hello import").unwrap();
    let file = || ImportFile {
        id: "item-1",
        name: "a.txt",
        content_type: "text/plain",
        path: &file_path,
        handoff: None,
        caption: None,
    };

    // 400 and 503 leave the rolling byte window inactive.
    let r400 = client.save_import_file(file()).await.unwrap();
    assert!(matches!(r400, ImportReply::Refused { .. }));
    assert!(!activity.is_active());

    let r503 = client.save_import_file(file()).await.unwrap();
    assert!(matches!(r503, ImportReply::Retry));
    assert!(!activity.is_active());

    // Accepted 200 staged activates transfer window and fires wake.
    let wakes_before = wakes.load(Ordering::SeqCst);
    let rok = client.save_import_file(file()).await.unwrap();
    assert!(matches!(rok, ImportReply::Saved(_)));
    assert!(activity.is_active());
    assert!(wakes.load(Ordering::SeqCst) > wakes_before);
}

#[tokio::test]
async fn put_chunk_records_transfer_bytes_only_on_accepted_chunk() {
    let upload_id = "01234567-89ab-4def-8123-456789abcdef";
    let (pin, port, _task) = spawn_scripted_peer(vec![
        (
            400,
            r#"{"error":"bad chunk","reason_code":"bad"}"#.to_string(),
        ),
        (503, r#"{"error":"busy"}"#.to_string()),
        (
            200,
            format!(
                r#"{{"upload_id":"{upload_id}","next_offset":8,"total_bytes":16,"complete":false}}"#
            ),
        ),
    ])
    .await;
    let (client, wakes) = new_client(pin, port);
    let activity = client.transfer_activity();

    let mut session = ResumableUploadSession::open(client.clone()).await.unwrap();
    let c400 = session.put_chunk(upload_id, 0, b"12345678").await.unwrap();
    assert!(matches!(c400, UploadChunkReply::Refused { .. }));
    assert!(!activity.is_active());

    let c503 = session.put_chunk(upload_id, 0, b"12345678").await.unwrap();
    assert!(matches!(c503, UploadChunkReply::Retry));
    assert!(!activity.is_active());

    let wakes_before = wakes.load(Ordering::SeqCst);
    let cok = session.put_chunk(upload_id, 0, b"12345678").await.unwrap();
    assert!(matches!(
        cok,
        UploadChunkReply::Accepted { next_offset: 8, .. }
    ));
    assert!(activity.is_active());
    assert!(wakes.load(Ordering::SeqCst) > wakes_before);
    session.close().await;
}

#[tokio::test]
async fn takeout_photos_post_records_transfer_bytes_only_on_2xx_copy() {
    let (pin, port, _task) = spawn_scripted_peer(vec![
        (200, r#"{"ok":true}"#.to_string()),
        (200, r#"{"ok":true}"#.to_string()),
        (400, r#"{"error":"bad"}"#.to_string()),
        (503, r#"{"error":"busy"}"#.to_string()),
        (200, r#"{"ok":true}"#.to_string()),
    ])
    .await;
    let (client, wakes) = new_client(pin, port);
    let activity = client.transfer_activity();

    // Non-copy actions never activate.
    for op in ["status", "seal"] {
        let (status, _) = client
            .takeout_photos_post(&json!({"version": 2, "action": {"op": op}}))
            .await
            .unwrap();
        assert_eq!(status, 200);
        assert!(!activity.is_active());
    }

    // Failed copy (400, 503) never activates.
    for expected in [400u16, 503u16] {
        let (status, _) = client
            .takeout_photos_post(&json!({"version": 2, "action": {"op": "copy"}}))
            .await
            .unwrap();
        assert_eq!(status, expected);
        assert!(!activity.is_active());
    }

    // Accepted 200 copy activates transfer window and wakes observers.
    let wakes_before = wakes.load(Ordering::SeqCst);
    let (status, _) = client
        .takeout_photos_post(&json!({"version": 2, "action": {"op": "copy"}}))
        .await
        .unwrap();
    assert_eq!(status, 200);
    assert!(activity.is_active());
    assert!(wakes.load(Ordering::SeqCst) > wakes_before);
    let _ = Duration::from_secs(0);
}
