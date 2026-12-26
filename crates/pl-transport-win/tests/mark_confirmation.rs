// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Integration tests for the journal-mark confirmation gate.

mod support;

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use observer_model::{
    LocalOffset, LocalOffsetError, LocalZone, PairingPhase, SyncSnapshot, MARK_REJECTED_DETAIL,
};
use observer_pl::ingest::FilePart;
use pl_transport_win::ack::JournalIdentity;
use pl_transport_win::answer::{
    answer_path, read_answer, settle_grandfather, write_answer, AnswerState,
};
use pl_transport_win::client::{ObserverClient, RouteError};
#[cfg(feature = "awaiting-hold")]
use pl_transport_win::coordinator::AwaitingHold;
use pl_transport_win::coordinator::UploadCoordinator;
use pl_transport_win::credential::{CasKey, PairedState};
use pl_transport_win::retirement::{reconcile_on_launch_with, ReconcileOutcome};
use pl_transport_win::sealed::{LocalSealedStore, SealedStore};
use pl_transport_win::service::{
    publish_pairing, run_uploader, BoundKind, PairingWrite, SyncConfig,
};
use pl_transport_win::session::{answer, PairingAction};
use pl_transport_win::slot::UploaderSlot;
use pl_transport_win::unknown_journals::mark_spec_for_jid;
use pl_transport_win::{CredentialAccess, JournalVersionController, DEFAULT_UPLOAD_INTERVAL_SECS};
use spl_core::frame::{Frame, FrameDecoder, FLAG_CLOSE, FLAG_DATA, FLAG_WINDOW, RECOMMENDED_CHUNK};
use spl_core::mux::INITIAL_WINDOW;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;

use support::journal_fake::{direct_credential, read_framed_request, self_signed, server_config};
use support::log_capture::CapturingSubscriber;

struct TempDir(tempfile::TempDir);

impl TempDir {
    fn new(name: &str) -> Self {
        Self(
            tempfile::Builder::new()
                .prefix(&format!("mark-confirmation-{name}-"))
                .tempdir()
                .unwrap(),
        )
    }

    fn path(&self) -> &Path {
        self.0.path()
    }
}

#[derive(Debug)]
struct UtcOffset;

impl LocalOffset for UtcOffset {
    fn local_zone(&self, _epoch_secs: u64) -> Result<LocalZone, LocalOffsetError> {
        Ok(LocalZone {
            utc_offset_seconds: 0,
            tz: None,
        })
    }
}

fn test_file_parts() -> Vec<FilePart> {
    vec![FilePart {
        filename: "screen.mp4".into(),
        content_type: "video/mp4".into(),
        bytes: b"video-frame-bytes".to_vec(),
    }]
}

async fn write_response(
    tls: &mut tokio_rustls::server::TlsStream<tokio::net::TcpStream>,
    stream_id: u32,
    response: Vec<u8>,
) {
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
    let mut drain = [0u8; 1024];
    while tls.read(&mut drain).await.unwrap_or(0) != 0 {}
}

/// Gated routes do not dial while awaiting confirmation.
/// Confirmed client dials.
/// With journal A confirmed, a second client B whose cell was bound while cache has A
/// leaves B's ingest refused / closed.
#[tokio::test]
async fn mark_confirmation_gated_routes_do_not_dial() {
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let acceptor = TlsAcceptor::from(Arc::new(server_config(cert, key)));
    let accepts = Arc::new(AtomicUsize::new(0));

    let accepts_clone = accepts.clone();
    let server_task = tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            accepts_clone.fetch_add(1, Ordering::SeqCst);
            let acceptor = acceptor.clone();
            tokio::spawn(async move {
                if let Ok(mut tls) = acceptor.accept(stream).await {
                    let (stream_id, _) = read_framed_request(&mut tls).await;
                    let resp = b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 15\r\n\r\n{\"status\":\"ok\"}"
                        .to_vec();
                    write_response(&mut tls, stream_id, resp).await;
                }
            });
        }
    });

    let cred_a = direct_credential(pin.clone(), port);
    let gate_a = Arc::new(AtomicBool::new(false));
    let client_a = ObserverClient::new(cred_a.clone(), gate_a.clone()).unwrap();

    // 1. Calling gated routes while gate is closed produces 0 dials and returns AwaitingConfirmation
    let res = client_a
        .ingest("000000_300", "20260930", test_file_parts(), None)
        .await;
    assert!(matches!(res, Err(RouteError::AwaitingConfirmation)));

    let res = client_a.list_segments("20260930").await;
    assert!(matches!(res, Err(RouteError::AwaitingConfirmation)));

    let res = client_a.ingest_manifest().await;
    assert!(matches!(res, Err(RouteError::AwaitingConfirmation)));

    let res = client_a.ingest_manifest_day("20260930").await;
    assert!(matches!(res, Err(RouteError::AwaitingConfirmation)));

    assert_eq!(accepts.load(Ordering::SeqCst), 0);

    // 2. Confirmed client dials
    gate_a.store(true, Ordering::SeqCst);
    let res = client_a
        .ingest("000000_300", "20260930", test_file_parts(), None)
        .await;
    assert!(res.is_ok());
    assert!(accepts.load(Ordering::SeqCst) > 0);

    // 3. With journal A confirmed in confirmation cache, binding client B with cert B
    // leaves client B's gate closed.
    let dir = TempDir::new("gated-cache");
    let state_path = dir.path().join("pairing.json");
    let digest_a = JournalIdentity::from_credential(&cred_a).client_cert_sha256;
    let confirmation = Arc::new(Mutex::new(digest_a));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let jv = Arc::new(JournalVersionController::new(dir.path().join("jv.json")));
    let cfg = SyncConfig {
        device_label: "test".into(),
        period_secs: 300,
        segments_root: dir.path().join("segments"),
        state_path,
        local_offset: Arc::new(UtcOffset),
        journal_version: jv,
        on_new_confirmation: Arc::new(|| {}),
        facts_fn: Arc::new(pl_transport_win::RawDeviceFacts::default),
        confirmation: confirmation.clone(),
        tombstone: Arc::new(Mutex::new(None)),
        liveness: Default::default(),
        transfer_activity: Default::default(),
        #[cfg(feature = "awaiting-hold")]
        awaiting_hold: None,
    };

    let cred_b = direct_credential(pin, port);
    let paired_b = PairedState {
        credential: Some(cred_b.clone()),
        ..Default::default()
    };
    let access_b = CredentialAccess::bind(&paired_b, &cfg, sync.clone(), None).unwrap();
    let client_b = access_b.client_slot().load();
    assert!(!client_b.gate_open());
    let res = client_b
        .ingest("000000_300", "20260930", test_file_parts(), None)
        .await;
    assert!(matches!(res, Err(RouteError::AwaitingConfirmation)));

    server_task.abort();
}

/// Rebuilding access keeps the closed gate until opened.
#[tokio::test]
async fn mark_confirmation_rebuild_keeps_the_closed_gate() {
    let (cert, _key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let dir = TempDir::new("rebuild-gate");
    let state_path = dir.path().join("pairing.json");
    let confirmation = Arc::new(Mutex::new(String::new()));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let jv = Arc::new(JournalVersionController::new(dir.path().join("jv.json")));
    let cfg = SyncConfig {
        device_label: "test".into(),
        period_secs: 300,
        segments_root: dir.path().join("segments"),
        state_path,
        local_offset: Arc::new(UtcOffset),
        journal_version: jv,
        on_new_confirmation: Arc::new(|| {}),
        facts_fn: Arc::new(pl_transport_win::RawDeviceFacts::default),
        confirmation: confirmation.clone(),
        tombstone: Arc::new(Mutex::new(None)),
        liveness: Default::default(),
        transfer_activity: Default::default(),
        #[cfg(feature = "awaiting-hold")]
        awaiting_hold: None,
    };

    let cred = direct_credential(pin, 1);
    let paired = PairedState {
        credential: Some(cred.clone()),
        ..Default::default()
    };
    let access = CredentialAccess::bind(&paired, &cfg, sync.clone(), None).unwrap();
    assert!(!access.client_slot().load().gate_open());

    // Replace from incumbent
    let mut cred2 = cred.clone();
    cred2.home_label = "Home Rebuilt".into();
    let client_slot = access.client_slot();
    let client2 = client_slot
        .replace_from_incumbent(
            cred2,
            CasKey {
                pairing_generation: [0; 32],
                access_mutation_generation: 0,
            },
            pl_transport_win::client::RelayEligibility::FromCredential,
        )
        .unwrap();
    assert!(!client2.gate_open());

    let res = client2
        .ingest("000000_300", "20260930", test_file_parts(), None)
        .await;
    assert!(matches!(res, Err(RouteError::AwaitingConfirmation)));

    // Open gate
    client_slot.load().open_gate();
    assert!(client_slot.load().gate_open());
}

/// An awaiting tick does not count as a failure.
#[tokio::test(start_paused = true)]
async fn mark_confirmation_awaiting_tick_is_not_a_failure() {
    let (cert, _key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let dir = TempDir::new("awaiting-tick");
    let segments_dir = dir.path().join("segments");
    std::fs::create_dir_all(&segments_dir).unwrap();

    let state_path = dir.path().join("pairing.json");
    let confirmation = Arc::new(Mutex::new(String::new()));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let jv = Arc::new(JournalVersionController::new(dir.path().join("jv.json")));
    let cfg = SyncConfig {
        device_label: "test".into(),
        period_secs: 300,
        segments_root: segments_dir.clone(),
        state_path,
        local_offset: Arc::new(UtcOffset),
        journal_version: jv.clone(),
        on_new_confirmation: Arc::new(|| {}),
        facts_fn: Arc::new(pl_transport_win::RawDeviceFacts::default),
        confirmation: confirmation.clone(),
        tombstone: Arc::new(Mutex::new(None)),
        liveness: Default::default(),
        transfer_activity: Default::default(),
        #[cfg(feature = "awaiting-hold")]
        awaiting_hold: None,
    };

    let cred = direct_credential(pin, 1);
    let paired = PairedState {
        credential: Some(cred),
        ..Default::default()
    };
    let access = CredentialAccess::bind(&paired, &cfg, sync.clone(), None).unwrap();
    let client_slot = access.client_slot();
    let post_connect = access.post_connect();

    post_connect.trigger();

    let store: Box<dyn SealedStore> =
        Box::new(LocalSealedStore::new(&cfg.segments_root, cfg.period_secs));
    let coordinator = Arc::new(UploadCoordinator::new_with_slot(
        client_slot,
        store,
        sync.clone(),
        cfg.period_secs,
        cfg.local_offset.clone(),
        cfg.journal_version.clone(),
        Some(post_connect.clone()),
        access.journal_version_token(),
        Some(access.post_connect_token()),
        cfg.confirmation.clone(),
        cfg.tombstone.clone(),
    ));

    let (cancel_tx, cancel_rx) = tokio::sync::watch::channel(pl_transport_win::SlotExit::Run);
    let wake = Arc::new(tokio::sync::Notify::new());
    let coord = coordinator.clone();
    let uploader_task = tokio::spawn(async move { coord.run(cancel_rx, wake).await });

    for _ in 0..10 {
        tokio::task::yield_now().await;
    }

    let subscriber = CapturingSubscriber::for_target("pl_upload");
    subscriber.install();
    let _ = subscriber.take();

    let before_last_sync = sync.lock().unwrap().upload.last_successful_sync;
    let before_seg_count = coordinator.segment_bound_count();
    let before_day_count = coordinator.day_bound_count();
    let before_last_connected = post_connect.last_connected_epoch();

    tokio::time::advance(Duration::from_secs(DEFAULT_UPLOAD_INTERVAL_SECS + 1)).await;
    for _ in 0..10 {
        tokio::task::yield_now().await;
    }

    assert_eq!(
        sync.lock().unwrap().upload.last_successful_sync,
        before_last_sync
    );
    assert_eq!(coordinator.segment_bound_count(), before_seg_count);
    assert_eq!(coordinator.day_bound_count(), before_day_count);
    assert_eq!(post_connect.last_connected_epoch(), before_last_connected);

    let lines = subscriber.take();
    assert!(!lines.iter().any(|line| line.contains("upload event")));

    let _ = cancel_tx.send(pl_transport_win::SlotExit::Shutdown);
    let _ = uploader_task.await;
}

/// Kicking the slot wakes a 300s backoff immediately without advancing the clock.
#[tokio::test(start_paused = true)]
async fn mark_confirmation_kick_wakes_a_300s_backoff() {
    let (cert, _key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();

    // Use a closed port so every dial returns RouteError::Transport
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);

    let dir = TempDir::new("kick-backoff");
    let segments_dir = dir.path().join("segments");
    let seg_dir = segments_dir.join("1");
    std::fs::create_dir_all(&seg_dir).unwrap();
    std::fs::write(seg_dir.join("screen.mp4"), b"dummy-data").unwrap();

    let state_path = dir.path().join("pairing.json");
    let cred = direct_credential(pin, port);
    let binding = JournalIdentity::from_credential(&cred).client_cert_sha256;
    let confirmation = Arc::new(Mutex::new(binding.clone())); // Gate open
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let jv = Arc::new(JournalVersionController::new(dir.path().join("jv.json")));
    let cfg = SyncConfig {
        device_label: "test".into(),
        period_secs: 300,
        segments_root: segments_dir,
        state_path: state_path.clone(),
        local_offset: Arc::new(UtcOffset),
        journal_version: jv,
        on_new_confirmation: Arc::new(|| {}),
        facts_fn: Arc::new(pl_transport_win::RawDeviceFacts::default),
        confirmation: confirmation.clone(),
        tombstone: Arc::new(Mutex::new(None)),
        liveness: Default::default(),
        transfer_activity: Default::default(),
        #[cfg(feature = "awaiting-hold")]
        awaiting_hold: None,
    };

    let paired = PairedState {
        credential: Some(cred),
        ..Default::default()
    };
    paired.save(&state_path).unwrap();

    let slot = Arc::new(tokio::sync::Mutex::new(UploaderSlot::new()));
    let access = CredentialAccess::bind(&paired, &cfg, sync.clone(), None).unwrap();

    let wake = slot.lock().await.wake();
    let cfg_clone = cfg.clone();
    let sync_clone = sync.clone();
    slot.lock()
        .await
        .replace(move |rx| run_uploader(access, cfg_clone, sync_clone, rx, wake))
        .await;

    async fn wait_for_recent_errors(sync: &Arc<Mutex<SyncSnapshot>>, target: u32) {
        let start = std::time::Instant::now();
        while start.elapsed() < Duration::from_secs(5) {
            if u32::from(sync.lock().unwrap().upload.recent_error_count) >= target {
                return;
            }
            tokio::time::advance(Duration::from_millis(10)).await;
            tokio::task::yield_now().await;
        }
        let count = u32::from(sync.lock().unwrap().upload.recent_error_count);
        panic!(
            "tick timed out waiting for recent_error_count >= {}, current = {}",
            target, count
        );
    }

    // Drive kicks: 5->10->20->40->80->160->300 (total 7 kicks + 1 initial = 8 errors)
    for target in 1..=8 {
        slot.lock().await.kick();
        wait_for_recent_errors(&sync, target).await;
    }

    assert_eq!(sync.lock().unwrap().upload.recent_error_count, 8);
}

/// Waits for the test journal to receive the upload. A busy machine can take far longer than usual, so the limit is generous.
async fn wait_for_upload(upload_received: &AtomicBool) {
    tokio::time::timeout(Duration::from_secs(30), async {
        while !upload_received.load(Ordering::SeqCst) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("no upload arrived within 30 seconds of the confirmation");
}

/// Kicking under a paused clock wakes the loop and completes upload.
#[cfg(feature = "awaiting-hold")]
#[tokio::test]
async fn mark_confirmation_kick_under_a_paused_clock() {
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let acceptor = TlsAcceptor::from(Arc::new(server_config(cert, key)));
    let upload_received = Arc::new(AtomicBool::new(false));

    let upload_flag = upload_received.clone();
    let server_task = tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let acceptor = acceptor.clone();
            let upload_flag = upload_flag.clone();
            tokio::spawn(async move {
                if let Ok(mut tls) = acceptor.accept(stream).await {
                    let (stream_id, req) = read_framed_request(&mut tls).await;
                    let req_str = String::from_utf8_lossy(&req);
                    if req_str.contains("/app/devices/ingest") {
                        upload_flag.store(true, Ordering::SeqCst);
                    }
                    let resp = b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 38\r\n\r\n{\"status\":\"ok\",\"segment\":\"000000_300\"}"
                        .to_vec();
                    write_response(&mut tls, stream_id, resp).await;
                }
            });
        }
    });

    let dir = TempDir::new("paused-clock");
    let segments_dir = dir.path().join("segments");
    let day_dir = segments_dir.join("20260930");
    std::fs::create_dir_all(&day_dir).unwrap();
    std::fs::write(day_dir.join("000000_300.tar.gz"), b"dummy-data").unwrap();

    let state_path = dir.path().join("pairing.json");
    let confirmation = Arc::new(Mutex::new(String::new()));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let jv = Arc::new(JournalVersionController::new(dir.path().join("jv.json")));
    let entered = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Notify::new());
    let awaiting_hold = Some(AwaitingHold {
        entered: entered.clone(),
        release: release.clone(),
    });

    let cfg = SyncConfig {
        device_label: "test".into(),
        period_secs: 300,
        segments_root: segments_dir,
        state_path: state_path.clone(),
        local_offset: Arc::new(UtcOffset),
        journal_version: jv,
        on_new_confirmation: Arc::new(|| {}),
        facts_fn: Arc::new(pl_transport_win::RawDeviceFacts::default),
        confirmation: confirmation.clone(),
        tombstone: Arc::new(Mutex::new(None)),
        liveness: Default::default(),
        transfer_activity: Default::default(),
        awaiting_hold,
    };

    let cred = direct_credential(pin, port);
    let binding = JournalIdentity::from_credential(&cred).client_cert_sha256;
    let paired = PairedState {
        credential: Some(cred),
        ..Default::default()
    };
    paired.save(&state_path).unwrap();

    let slot = Arc::new(tokio::sync::Mutex::new(UploaderSlot::new()));
    let access = CredentialAccess::bind(&paired, &cfg, sync.clone(), None).unwrap();
    let access_mutex = Arc::new(tokio::sync::Mutex::new(Some(access.clone())));

    let wake = slot.lock().await.wake();
    let cfg_clone = cfg.clone();
    let sync_clone = sync.clone();
    slot.lock()
        .await
        .replace(move |rx| run_uploader(access, cfg_clone, sync_clone, rx, wake))
        .await;

    slot.lock().await.kick();

    // Wait until coordinator tick enters the awaiting hold
    tokio::time::timeout(Duration::from_secs(5), entered.notified())
        .await
        .expect("entered awaiting hold");

    // Confirm while awaiting
    answer(
        PairingAction::Confirm,
        &binding,
        &cfg,
        &sync,
        &access_mutex,
        &slot,
    )
    .await
    .expect("answer confirm");

    // Release the hold
    release.notify_one();

    wait_for_upload(&upload_received).await;

    server_task.abort();
}

/// Reject deletes the DER ID and cleans up state.
#[tokio::test]
async fn mark_confirmation_reject_deletes_the_der_id() {
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let acceptor = TlsAcceptor::from(Arc::new(server_config(cert, key)));
    let delete_received = Arc::new(Mutex::new(Vec::new()));
    let slot = Arc::new(tokio::sync::Mutex::new(UploaderSlot::new()));
    let lock_held_during_delete = Arc::new(AtomicBool::new(false));

    let cred = direct_credential(pin, port);
    let der_certs = spl_transport::tls::parse_certs(&cred.client_cert_pem).unwrap();
    let expected_client_id = format!("sha256:{}", spl_core::ca::sha256_hex(der_certs[0].as_ref()));

    let delete_rec = delete_received.clone();
    let slot_clone = slot.clone();
    let lock_held = lock_held_during_delete.clone();
    let expected_id = expected_client_id.clone();

    let server_task = tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let acceptor = acceptor.clone();
            let delete_rec = delete_rec.clone();
            let slot_clone = slot_clone.clone();
            let lock_held = lock_held.clone();
            let expected_id = expected_id.clone();
            tokio::spawn(async move {
                if let Ok(mut tls) = acceptor.accept(stream).await {
                    let (stream_id, req) = read_framed_request(&mut tls).await;
                    let req_str = String::from_utf8_lossy(&req);
                    if req_str.contains("/app/network/api/clients/") {
                        if slot_clone.try_lock().is_err() {
                            lock_held.store(true, Ordering::SeqCst);
                        }
                        delete_rec.lock().unwrap().push(req_str.to_string());
                        if req_str.contains(&expected_id) {
                            let resp = b"HTTP/1.1 204 No Content\r\n\r\n".to_vec();
                            write_response(&mut tls, stream_id, resp).await;
                        } else {
                            let resp = b"HTTP/1.1 404 Not Found\r\n\r\n".to_vec();
                            write_response(&mut tls, stream_id, resp).await;
                        }
                    }
                }
            });
        }
    });

    let dir = TempDir::new("reject-delete");
    let segments_dir = dir.path().join("segments");
    let day_dir = segments_dir.join("20260930");
    std::fs::create_dir_all(&day_dir).unwrap();
    std::fs::write(day_dir.join("000000_300.tar.gz"), b"dummy-data").unwrap();

    let state_path = dir.path().join("pairing.json");
    let confirmation = Arc::new(Mutex::new(String::new()));
    let tombstone = Arc::new(Mutex::new(None));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let jv = Arc::new(JournalVersionController::new(dir.path().join("jv.json")));
    let cfg = SyncConfig {
        device_label: "test".into(),
        period_secs: 300,
        segments_root: segments_dir.clone(),
        state_path: state_path.clone(),
        local_offset: Arc::new(UtcOffset),
        journal_version: jv,
        on_new_confirmation: Arc::new(|| {}),
        facts_fn: Arc::new(pl_transport_win::RawDeviceFacts::default),
        confirmation: confirmation.clone(),
        tombstone: tombstone.clone(),
        liveness: Default::default(),
        transfer_activity: Default::default(),
        #[cfg(feature = "awaiting-hold")]
        awaiting_hold: None,
    };

    let binding = JournalIdentity::from_credential(&cred).client_cert_sha256;
    let paired = PairedState {
        credential: Some(cred.clone()),
        ..Default::default()
    };
    paired.save(&state_path).unwrap();

    let access = CredentialAccess::bind(&paired, &cfg, sync.clone(), None).unwrap();
    let access_mutex = Arc::new(tokio::sync::Mutex::new(Some(access.clone())));

    let wake = slot.lock().await.wake();
    let cfg_clone = cfg.clone();
    let sync_clone = sync.clone();
    slot.lock()
        .await
        .replace(move |rx| run_uploader(access, cfg_clone, sync_clone, rx, wake))
        .await;

    // Set active pairing in snapshot
    {
        let mut snap = sync.lock().unwrap();
        snap.pairing.binding = binding.clone();
        snap.pairing.phase = PairingPhase::AwaitingConfirmation;
    }

    // Perform reject
    answer(
        PairingAction::Reject,
        &binding,
        &cfg,
        &sync,
        &access_mutex,
        &slot,
    )
    .await
    .expect("answer reject");

    assert!(lock_held_during_delete.load(Ordering::SeqCst));
    assert_eq!(delete_received.lock().unwrap().len(), 1);
    let delete_req = &delete_received.lock().unwrap()[0];
    assert!(delete_req.contains(&expected_client_id));

    // pairing.json is unpaired with no pending retirement, segments remain,
    // phase is NotPaired(MARK_REJECTED_DETAIL)
    let after = PairedState::load(&state_path).unwrap();
    assert!(!after.is_paired());
    assert!(after.retirement_intent.is_none());
    assert!(day_dir.join("000000_300.tar.gz").exists());
    {
        let snap = sync.lock().unwrap();
        assert_eq!(snap.pairing.phase, PairingPhase::NotPaired);
        assert_eq!(snap.pairing.detail.as_deref(), Some(MARK_REJECTED_DETAIL));
    }

    // A later Bound { Failed } leaves phase NotPaired with mark_rejected
    publish_pairing(
        &sync,
        &confirmation,
        &tombstone,
        PairingWrite::Bound {
            binding: binding.clone(),
            label: "Home".into(),
            mark: None,
            kind: BoundKind::Failed {
                detail: Some("late_error".into()),
            },
        },
    );
    {
        let snap = sync.lock().unwrap();
        assert_eq!(snap.pairing.phase, PairingPhase::NotPaired);
        assert_eq!(snap.pairing.detail.as_deref(), Some(MARK_REJECTED_DETAIL));
    }

    server_task.abort();
}

/// Cancel deletes pairing.json and sets phase NotPaired with pairing_cancelled.
#[tokio::test]
async fn mark_confirmation_cancel_cleans_up_state() {
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let acceptor = TlsAcceptor::from(Arc::new(server_config(cert, key)));
    let delete_received = Arc::new(Mutex::new(Vec::new()));
    let slot = Arc::new(tokio::sync::Mutex::new(UploaderSlot::new()));

    let cred = direct_credential(pin, port);
    let der_certs = spl_transport::tls::parse_certs(&cred.client_cert_pem).unwrap();
    let expected_client_id = format!("sha256:{}", spl_core::ca::sha256_hex(der_certs[0].as_ref()));

    let delete_rec = delete_received.clone();
    let expected_id = expected_client_id.clone();
    let server_task = tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let acceptor = acceptor.clone();
            let delete_rec = delete_rec.clone();
            let expected_id = expected_id.clone();
            tokio::spawn(async move {
                if let Ok(mut tls) = acceptor.accept(stream).await {
                    let (stream_id, req) = read_framed_request(&mut tls).await;
                    let req_str = String::from_utf8_lossy(&req);
                    if req_str.contains("/app/network/api/clients/") {
                        delete_rec.lock().unwrap().push(req_str.to_string());
                        if req_str.contains(&expected_id) {
                            let resp = b"HTTP/1.1 204 No Content\r\n\r\n".to_vec();
                            write_response(&mut tls, stream_id, resp).await;
                        } else {
                            let resp = b"HTTP/1.1 404 Not Found\r\n\r\n".to_vec();
                            write_response(&mut tls, stream_id, resp).await;
                        }
                    }
                }
            });
        }
    });

    let dir = TempDir::new("cancel-clean");
    let state_path = dir.path().join("pairing.json");
    let confirmation = Arc::new(Mutex::new(String::new()));
    let tombstone = Arc::new(Mutex::new(None));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let jv = Arc::new(JournalVersionController::new(dir.path().join("jv.json")));
    let cfg = SyncConfig {
        device_label: "test".into(),
        period_secs: 300,
        segments_root: dir.path().join("segments"),
        state_path: state_path.clone(),
        local_offset: Arc::new(UtcOffset),
        journal_version: jv,
        on_new_confirmation: Arc::new(|| {}),
        facts_fn: Arc::new(pl_transport_win::RawDeviceFacts::default),
        confirmation: confirmation.clone(),
        tombstone: tombstone.clone(),
        liveness: Default::default(),
        transfer_activity: Default::default(),
        #[cfg(feature = "awaiting-hold")]
        awaiting_hold: None,
    };

    let binding = JournalIdentity::from_credential(&cred).client_cert_sha256;
    let paired = PairedState {
        credential: Some(cred),
        ..Default::default()
    };
    paired.save(&state_path).unwrap();

    let access = CredentialAccess::bind(&paired, &cfg, sync.clone(), None).unwrap();
    let access_mutex = Arc::new(tokio::sync::Mutex::new(Some(access)));

    {
        let mut snap = sync.lock().unwrap();
        snap.pairing.binding = binding.clone();
        snap.pairing.phase = PairingPhase::AwaitingConfirmation;
    }

    answer(
        PairingAction::Cancel,
        &binding,
        &cfg,
        &sync,
        &access_mutex,
        &slot,
    )
    .await
    .expect("answer cancel");

    let after = PairedState::load(&state_path).unwrap();
    assert!(!after.is_paired());
    assert!(after.retirement_intent.is_none());
    {
        let snap = sync.lock().unwrap();
        assert_eq!(snap.pairing.phase, PairingPhase::NotPaired);
        assert_eq!(
            snap.pairing.detail.as_deref(),
            Some(observer_model::PAIRING_CANCELLED_DETAIL)
        );
    }

    server_task.abort();
}

/// Reject against an unreachable journal still completes the local retire:
/// the remote DELETE is best effort and never blocks pairing again.
#[tokio::test]
async fn mark_confirmation_reject_unreachable_journal_completes_local_retire() {
    let (cert, _key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener); // Closed port

    let dir = TempDir::new("reject-unreachable");
    let state_path = dir.path().join("pairing.json");
    let confirmation = Arc::new(Mutex::new(String::new()));
    let tombstone = Arc::new(Mutex::new(None));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let jv = Arc::new(JournalVersionController::new(dir.path().join("jv.json")));
    let cfg = SyncConfig {
        device_label: "test".into(),
        period_secs: 300,
        segments_root: dir.path().join("segments"),
        state_path: state_path.clone(),
        local_offset: Arc::new(UtcOffset),
        journal_version: jv,
        on_new_confirmation: Arc::new(|| {}),
        facts_fn: Arc::new(pl_transport_win::RawDeviceFacts::default),
        confirmation: confirmation.clone(),
        tombstone: tombstone.clone(),
        liveness: Default::default(),
        transfer_activity: Default::default(),
        #[cfg(feature = "awaiting-hold")]
        awaiting_hold: None,
    };

    let cred = direct_credential(pin, port);
    let binding = JournalIdentity::from_credential(&cred).client_cert_sha256;
    let paired = PairedState {
        credential: Some(cred),
        ..Default::default()
    };
    paired.save(&state_path).unwrap();

    let slot = Arc::new(tokio::sync::Mutex::new(UploaderSlot::new()));
    let access = CredentialAccess::bind(&paired, &cfg, sync.clone(), None).unwrap();
    let access_mutex = Arc::new(tokio::sync::Mutex::new(Some(access)));

    {
        let mut snap = sync.lock().unwrap();
        snap.pairing.binding = binding.clone();
        snap.pairing.phase = PairingPhase::AwaitingConfirmation;
    }

    let _ = answer(
        PairingAction::Reject,
        &binding,
        &cfg,
        &sync,
        &access_mutex,
        &slot,
    )
    .await;

    let after = PairedState::load(&state_path).unwrap();
    assert!(!after.is_paired());
    assert!(after.retirement_intent.is_none());
    {
        let snap = sync.lock().unwrap();
        assert_eq!(snap.pairing.phase, PairingPhase::NotPaired);
        assert_eq!(snap.pairing.detail.as_deref(), Some(MARK_REJECTED_DETAIL));
    }
}

/// Reject receiving a non-success HTTP status on the computed id still
/// completes the local retire.
#[tokio::test]
async fn mark_confirmation_reject_non_success_status_completes_local_retire() {
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let acceptor = TlsAcceptor::from(Arc::new(server_config(cert, key)));

    let cred = direct_credential(pin, port);
    let der_certs = spl_transport::tls::parse_certs(&cred.client_cert_pem).unwrap();
    let expected_client_id = format!("sha256:{}", spl_core::ca::sha256_hex(der_certs[0].as_ref()));

    let expected_id = expected_client_id.clone();
    let server_task = tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let acceptor = acceptor.clone();
            let expected_id = expected_id.clone();
            tokio::spawn(async move {
                if let Ok(mut tls) = acceptor.accept(stream).await {
                    let (stream_id, req) = read_framed_request(&mut tls).await;
                    let req_str = String::from_utf8_lossy(&req);
                    if req_str.contains("/app/network/api/clients/") {
                        if req_str.contains(&expected_id) {
                            let resp = b"HTTP/1.1 500 Internal Server Error\r\n\r\n".to_vec();
                            write_response(&mut tls, stream_id, resp).await;
                        } else {
                            let resp = b"HTTP/1.1 404 Not Found\r\n\r\n".to_vec();
                            write_response(&mut tls, stream_id, resp).await;
                        }
                    }
                }
            });
        }
    });

    let dir = TempDir::new("reject-500");
    let state_path = dir.path().join("pairing.json");
    let confirmation = Arc::new(Mutex::new(String::new()));
    let tombstone = Arc::new(Mutex::new(None));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let jv = Arc::new(JournalVersionController::new(dir.path().join("jv.json")));
    let cfg = SyncConfig {
        device_label: "test".into(),
        period_secs: 300,
        segments_root: dir.path().join("segments"),
        state_path: state_path.clone(),
        local_offset: Arc::new(UtcOffset),
        journal_version: jv,
        on_new_confirmation: Arc::new(|| {}),
        facts_fn: Arc::new(pl_transport_win::RawDeviceFacts::default),
        confirmation: confirmation.clone(),
        tombstone: tombstone.clone(),
        liveness: Default::default(),
        transfer_activity: Default::default(),
        #[cfg(feature = "awaiting-hold")]
        awaiting_hold: None,
    };

    let binding = JournalIdentity::from_credential(&cred).client_cert_sha256;
    let paired = PairedState {
        credential: Some(cred),
        ..Default::default()
    };
    paired.save(&state_path).unwrap();

    let slot = Arc::new(tokio::sync::Mutex::new(UploaderSlot::new()));
    let access = CredentialAccess::bind(&paired, &cfg, sync.clone(), None).unwrap();
    let access_mutex = Arc::new(tokio::sync::Mutex::new(Some(access)));

    {
        let mut snap = sync.lock().unwrap();
        snap.pairing.binding = binding.clone();
        snap.pairing.phase = PairingPhase::AwaitingConfirmation;
    }

    let _ = answer(
        PairingAction::Reject,
        &binding,
        &cfg,
        &sync,
        &access_mutex,
        &slot,
    )
    .await;

    let after = PairedState::load(&state_path).unwrap();
    assert!(!after.is_paired());
    assert!(after.retirement_intent.is_none());
    {
        let snap = sync.lock().unwrap();
        assert_eq!(snap.pairing.phase, PairingPhase::NotPaired);
        assert_eq!(snap.pairing.detail.as_deref(), Some(MARK_REJECTED_DETAIL));
    }

    server_task.abort();
}

/// A failed rejected-answer write sends no DELETE and leaves the durable
/// retirement pending with the pairing retained for relaunch.
#[tokio::test]
async fn mark_confirmation_reject_failed_answer_write_sends_no_delete_and_keeps_pending() {
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let acceptor = TlsAcceptor::from(Arc::new(server_config(cert, key)));
    let delete_received = Arc::new(Mutex::new(Vec::new()));

    let cred = direct_credential(pin, port);
    let der_certs = spl_transport::tls::parse_certs(&cred.client_cert_pem).unwrap();
    let expected_client_id = format!("sha256:{}", spl_core::ca::sha256_hex(der_certs[0].as_ref()));

    let delete_rec = delete_received.clone();
    let expected_id = expected_client_id.clone();
    let server_task = tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let acceptor = acceptor.clone();
            let delete_rec = delete_rec.clone();
            let expected_id = expected_id.clone();
            tokio::spawn(async move {
                if let Ok(mut tls) = acceptor.accept(stream).await {
                    let (stream_id, req) = read_framed_request(&mut tls).await;
                    let req_str = String::from_utf8_lossy(&req);
                    if req_str.contains("/app/network/api/clients/") {
                        delete_rec.lock().unwrap().push(req_str.to_string());
                        if req_str.contains(&expected_id) {
                            let resp = b"HTTP/1.1 204 No Content\r\n\r\n".to_vec();
                            write_response(&mut tls, stream_id, resp).await;
                        } else {
                            let resp = b"HTTP/1.1 404 Not Found\r\n\r\n".to_vec();
                            write_response(&mut tls, stream_id, resp).await;
                        }
                    }
                }
            });
        }
    });

    let dir = TempDir::new("reject-fail-write");
    let state_path = dir.path().join("pairing.json");
    let confirmation = Arc::new(Mutex::new(String::new()));
    let tombstone = Arc::new(Mutex::new(None));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let jv = Arc::new(JournalVersionController::new(dir.path().join("jv.json")));
    let cfg = SyncConfig {
        device_label: "test".into(),
        period_secs: 300,
        segments_root: dir.path().join("segments"),
        state_path: state_path.clone(),
        local_offset: Arc::new(UtcOffset),
        journal_version: jv,
        on_new_confirmation: Arc::new(|| {}),
        facts_fn: Arc::new(pl_transport_win::RawDeviceFacts::default),
        confirmation: confirmation.clone(),
        tombstone: tombstone.clone(),
        liveness: Default::default(),
        transfer_activity: Default::default(),
        #[cfg(feature = "awaiting-hold")]
        awaiting_hold: None,
    };

    let binding = JournalIdentity::from_credential(&cred).client_cert_sha256;
    let paired = PairedState {
        credential: Some(cred),
        ..Default::default()
    };
    paired.save(&state_path).unwrap();

    // Pre-create pairing-answer.json.tmp as a directory so write_answer fails
    std::fs::create_dir_all(dir.path().join("pairing-answer.json.tmp")).unwrap();

    let slot = Arc::new(tokio::sync::Mutex::new(UploaderSlot::new()));
    let access = CredentialAccess::bind(&paired, &cfg, sync.clone(), None).unwrap();
    let access_mutex = Arc::new(tokio::sync::Mutex::new(Some(access)));

    {
        let mut snap = sync.lock().unwrap();
        snap.pairing.binding = binding.clone();
        snap.pairing.phase = PairingPhase::AwaitingConfirmation;
    }

    let _ = answer(
        PairingAction::Reject,
        &binding,
        &cfg,
        &sync,
        &access_mutex,
        &slot,
    )
    .await;

    assert_eq!(delete_received.lock().unwrap().len(), 0);
    let after = PairedState::load(&state_path).unwrap();
    assert!(after.is_paired());
    assert!(after.retirement_intent.is_some());

    server_task.abort();
}

/// Stale answer changes nothing.
#[tokio::test]
async fn mark_confirmation_stale_answer_changes_nothing() {
    let (cert, _key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let dir = TempDir::new("stale-answer");
    let state_path = dir.path().join("pairing.json");
    let confirmation = Arc::new(Mutex::new(String::new()));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let jv = Arc::new(JournalVersionController::new(dir.path().join("jv.json")));
    let cfg = SyncConfig {
        device_label: "test".into(),
        period_secs: 300,
        segments_root: dir.path().join("segments"),
        state_path: state_path.clone(),
        local_offset: Arc::new(UtcOffset),
        journal_version: jv,
        on_new_confirmation: Arc::new(|| {}),
        facts_fn: Arc::new(pl_transport_win::RawDeviceFacts::default),
        confirmation: confirmation.clone(),
        tombstone: Arc::new(Mutex::new(None)),
        liveness: Default::default(),
        transfer_activity: Default::default(),
        #[cfg(feature = "awaiting-hold")]
        awaiting_hold: None,
    };

    let cred = direct_credential(pin, 1);
    let paired = PairedState {
        credential: Some(cred),
        ..Default::default()
    };
    paired.save(&state_path).unwrap();

    let slot = Arc::new(tokio::sync::Mutex::new(UploaderSlot::new()));
    let access = CredentialAccess::bind(&paired, &cfg, sync.clone(), None).unwrap();
    let access_mutex = Arc::new(tokio::sync::Mutex::new(Some(access)));

    // Modify sync snapshot binding to simulate a different active pairing
    {
        let mut snap = sync.lock().unwrap();
        snap.pairing.binding = "different-binding".to_string();
        snap.pairing.phase = PairingPhase::AwaitingConfirmation;
    }

    // Call answer with old binding
    answer(
        PairingAction::Reject,
        "old-binding",
        &cfg,
        &sync,
        &access_mutex,
        &slot,
    )
    .await
    .expect("answer stale");

    // Nothing touched: pairing.json still exists, snapshot unchanged
    assert!(state_path.exists());
    {
        let snap = sync.lock().unwrap();
        assert_eq!(snap.pairing.binding, "different-binding");
        assert_eq!(snap.pairing.phase, PairingPhase::AwaitingConfirmation);
    }
}

/// Fresh pairing publishes AwaitingConfirmation before bind.
#[tokio::test]
async fn mark_confirmation_pair_publishes_awaiting_before_bind() {
    let (cert, _key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let _dir = TempDir::new("pair-publish");
    let confirmation = Arc::new(Mutex::new(String::new()));
    let tombstone = Arc::new(Mutex::new(None));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));

    let cred = direct_credential(pin, 1);
    let binding = JournalIdentity::from_credential(&cred).client_cert_sha256;

    // Publish bound with empty confirmation
    publish_pairing(
        &sync,
        &confirmation,
        &tombstone,
        PairingWrite::Bound {
            binding: binding.clone(),
            label: "Home".into(),
            mark: None,
            kind: BoundKind::Paired {
                finish_connecting: false,
                setup_browser_ready: false,
            },
        },
    );

    {
        let snap = sync.lock().unwrap();
        assert_eq!(snap.pairing.phase, PairingPhase::AwaitingConfirmation);
    }

    // Confirm
    *confirmation.lock().unwrap() = binding.clone();
    publish_pairing(
        &sync,
        &confirmation,
        &tombstone,
        PairingWrite::Bound {
            binding: binding.clone(),
            label: "Home".into(),
            mark: None,
            kind: BoundKind::Paired {
                finish_connecting: false,
                setup_browser_ready: false,
            },
        },
    );

    {
        let snap = sync.lock().unwrap();
        assert_eq!(snap.pairing.phase, PairingPhase::Paired);
    }
}

/// Launch finish precedes grandfather.
#[tokio::test]
async fn mark_confirmation_launch_finish_precedes_grandfather() {
    use base64::Engine as _;
    let (cert, _key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let dir = TempDir::new("launch-finish");
    let state_path = dir.path().join("pairing.json");
    let ans_path = answer_path(&state_path);
    let confirmation = Arc::new(Mutex::new(String::new()));

    let mut cred = direct_credential(pin, 1);
    // Its CA is readable and its id is that CA's, so only the grandfathering is at stake.
    cred.ca_chain_pem = vec![format!(
        "-----BEGIN CERTIFICATE-----\n{}\n-----END CERTIFICATE-----\n",
        base64::engine::general_purpose::STANDARD.encode(cert.as_ref())
    )];
    cred.instance_id = spl_core::relay_window::jid_from_spki(
        &spl_core::ca::extract_spki_der(cert.as_ref()).unwrap(),
    )
    .unwrap();
    let digest = JournalIdentity::from_credential(&cred).client_cert_sha256;
    let paired = PairedState {
        credential: Some(cred),
        ..Default::default()
    };
    paired.save(&state_path).unwrap();

    // 1. Answer file has rejected = digest: launch stages and completes the retirement
    let ans = AnswerState {
        confirmed: String::new(),
        rejected: digest.clone(),
    };
    write_answer(&ans_path, &ans).unwrap();

    let outcome = reconcile_on_launch_with(&state_path, |_, _| async { Ok(()) })
        .await
        .unwrap();
    assert_eq!(outcome, ReconcileOutcome::Completed);
    assert!(!PairedState::load(&state_path).unwrap().is_paired());
    let ans_after = read_answer(&ans_path).unwrap().unwrap();
    assert_eq!(ans_after.rejected, "");
    assert_eq!(ans_after.confirmed, "");

    // 2. Absent answer file + pairing.json becomes confirmed
    paired.save(&state_path).unwrap();
    let _ = std::fs::remove_file(&ans_path);
    settle_grandfather(&state_path, &confirmation).unwrap();
    let ans_after = read_answer(&ans_path).unwrap().unwrap();
    assert_eq!(ans_after.confirmed, digest);
    assert_eq!(*confirmation.lock().unwrap(), digest);

    // 3. Present answer file (empty confirmed) is not rewritten
    let ans_empty = AnswerState::default();
    write_answer(&ans_path, &ans_empty).unwrap();
    *confirmation.lock().unwrap() = String::new();
    settle_grandfather(&state_path, &confirmation).unwrap();
    let ans_after = read_answer(&ans_path).unwrap().unwrap();
    assert_eq!(ans_after.confirmed, "");
    assert_eq!(*confirmation.lock().unwrap(), "");
}

/// Pair mark gates the save in integration ops.
#[tokio::test]
async fn mark_confirmation_pair_mark_gates_the_save() {
    // 1. 0-connection validation failure when --mark is missing from pair args
    let parse_err = pl_transport_win::integration::args::parse(&[
        "--integration",
        "pair",
        "--deadline-secs",
        "20",
        "--carrier",
        "relay",
    ])
    .unwrap_err();
    assert_eq!(parse_err.reason, "arg_missing");
    assert_eq!(parse_err.operation, "pair");

    // 2. Setup mock relay and direct server with real mark
    let state = Arc::new(support::relay_pairing::MockState::normal().with_same_tls_ca());
    let jid = support::relay_pairing::jid_for_ca(&state.json_ca);
    let mark_spec = mark_spec_for_jid(&jid).expect("valid mark for jid");
    let (w0, w1) = (&mark_spec.words[0], &mark_spec.words[1]);

    let direct_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let direct_port = direct_listener.local_addr().unwrap().port();
    *state.local_endpoint_override.lock().unwrap() = Some(("127.0.0.1".into(), direct_port));

    let delete_paths = Arc::new(Mutex::new(Vec::<String>::new()));
    let delete_paths_clone = delete_paths.clone();
    let acceptor = TlsAcceptor::from(Arc::new(support::relay_pairing::leaf_config(
        state.json_ca.as_ref(),
    )));

    let direct_task = tokio::spawn(async move {
        while let Ok((stream, _)) = direct_listener.accept().await {
            let acceptor = acceptor.clone();
            let delete_paths = delete_paths_clone.clone();
            tokio::spawn(async move {
                if let Ok(mut tls) = acceptor.accept(stream).await {
                    loop {
                        let (stream_id, req) = read_framed_request(&mut tls).await;
                        if req.is_empty() {
                            break;
                        }
                        let req_str = String::from_utf8_lossy(&req);
                        if let Some(first_line) = req_str.lines().next() {
                            if first_line.starts_with("DELETE ") {
                                let path = first_line
                                    .split_whitespace()
                                    .nth(1)
                                    .unwrap_or("")
                                    .to_string();
                                delete_paths.lock().unwrap().push(path);
                                let body = br#"{"error":"not_found"}"#;
                                let resp = format!(
                                    "HTTP/1.1 404 Not Found\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                                    body.len(),
                                    String::from_utf8_lossy(body)
                                )
                                .into_bytes();
                                write_response(&mut tls, stream_id, resp).await;
                            } else if first_line.starts_with("POST /app/devices/ingest") {
                                let body = br#"{"status":"ok","segment":"000000_300"}"#;
                                let resp = format!(
                                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                                    body.len(),
                                    String::from_utf8_lossy(body)
                                )
                                .into_bytes();
                                write_response(&mut tls, stream_id, resp).await;
                            } else {
                                let body = br#"{"error":"not_found"}"#;
                                let resp = format!(
                                    "HTTP/1.1 404 Not Found\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                                    body.len(),
                                    String::from_utf8_lossy(body)
                                )
                                .into_bytes();
                                write_response(&mut tls, stream_id, resp).await;
                            }
                        }
                    }
                }
            });
        }
    });

    let relay_origin = support::relay_pairing::spawn_mock_relay(state.clone()).await;
    let link = support::relay_pairing::relay_form_link(
        &relay_origin,
        &support::relay_pairing::PAIR_SECRET,
        &state.json_ca.spki_pin(),
    );

    // The first pairing advertises an address whose TCP listener never completes
    // TLS, just as an unreachable advertised address can exhaust retirement.
    let stale_lan = TcpListener::bind("127.0.0.1:0").await.unwrap();
    *state.local_endpoint_override.lock().unwrap() =
        Some(("127.0.0.1".into(), stale_lan.local_addr().unwrap().port()));

    let dir = TempDir::new("pair-mark");
    let env = pl_transport_win::integration::Environment {
        state_path: dir.path().join("pairing.json"),
        segments_root: dir.path().join("segments"),
        device_label: "test-device".into(),
        app_version: "0.0.0".into(),
        period_secs: 300,
        executable: None,
        source_commit: None,
    };
    let pair_cmd = pl_transport_win::integration::args::Command {
        operation: pl_transport_win::integration::args::Operation::Pair,
        deadline: Duration::from_secs(20),
        max_dials: None,
        args: pl_transport_win::integration::args::OperationArgs::Pair {
            carrier: pl_transport_win::integration::args::Carrier::Relay,
            mark: ("wrong1".into(), "wrong2".into()),
        },
    };

    // 3. Mismatch run: supplied words do not match mark_spec_for_jid
    let (failure, evidence) = pl_transport_win::integration::ops::pair(
        &pair_cmd,
        &env,
        None,
        link.clone(),
        pl_transport_win::integration::args::Carrier::Relay,
        ("wrong1".into(), "wrong2".into()),
    )
    .await;

    let failure = failure.expect("mismatched mark must fail");
    assert!(
        matches!(&failure, pl_transport_win::integration::report::Failure::Assertion { reason, .. } if reason == "mark_mismatch")
    );
    assert!(!env.state_path.exists(), "pairing.json must be absent");
    assert!(
        !env.state_tmp_path().exists(),
        "pairing.json.tmp must be absent"
    );
    assert!(
        !answer_path(&env.state_path).exists(),
        "answer file must be unchanged"
    );
    assert_eq!(
        state.delete_paths.lock().unwrap().len(),
        1,
        "exactly one DELETE request"
    );
    assert!(
        delete_paths.lock().unwrap().is_empty(),
        "retirement used the direct path"
    );
    assert!(
        tokio::time::timeout(Duration::from_millis(100), stale_lan.accept())
            .await
            .is_err(),
        "retirement dialed stale LAN"
    );
    let delete_path = state.delete_paths.lock().unwrap()[0].clone();
    assert!(
        delete_path.starts_with("/app/network/api/clients/sha256:"),
        "DELETE path must be /app/network/api/clients/sha256:..., got {delete_path}"
    );
    assert_eq!(
        evidence.remote_residue.unwrap().journal_pairing_identity,
        pl_transport_win::integration::report::Residue::None,
        "journal_pairing_identity must be None on 404 delete"
    );

    *state.local_endpoint_override.lock().unwrap() = Some(("127.0.0.1".into(), direct_port));

    // 4. Match run: matching --mark (any case, middot allowed) writes confirmed and saves pairing.json
    let parsed_cmd = pl_transport_win::integration::args::parse(&[
        "--integration",
        "pair",
        "--deadline-secs",
        "20",
        "--carrier",
        "relay",
        "--mark",
        &format!("{} · {}", w0.to_uppercase(), w1.to_lowercase()),
    ])
    .unwrap();
    let mark = match parsed_cmd.args {
        pl_transport_win::integration::args::OperationArgs::Pair { mark, .. } => mark,
        _ => unreachable!(),
    };
    let (failure, evidence) = pl_transport_win::integration::ops::pair(
        &pair_cmd,
        &env,
        None,
        link.clone(),
        pl_transport_win::integration::args::Carrier::Relay,
        mark,
    )
    .await;

    assert!(failure.is_none(), "matching mark must succeed: {failure:?}");
    assert_eq!(evidence.state_written, Some(true));
    assert!(env.state_path.exists(), "pairing.json must exist");

    let ans_path = answer_path(&env.state_path);
    let ans_state = read_answer(&ans_path)
        .unwrap()
        .expect("answer state must exist");
    let paired = PairedState::load(&env.state_path).unwrap();
    let cred = paired.credential.as_ref().unwrap();
    let digest = JournalIdentity::from_credential(cred).client_cert_sha256;
    assert_eq!(ans_state.confirmed, digest);

    // 5. Client built by client_for can ingest (gate is open)
    let client =
        pl_transport_win::integration::ops::client_for(&env, &paired, None).expect("client_for");
    assert!(
        client.gate_open(),
        "gate must be open for confirmed pairing"
    );
    let (response, _) = client
        .ingest("000000_300", "20260930", test_file_parts(), None)
        .await
        .expect("ingest must succeed");
    assert_eq!(response.status, observer_pl::ingest::IngestStatus::Ok);

    direct_task.abort();
}

/// Metadata routes dial while awaiting confirmation.
#[tokio::test]
async fn mark_confirmation_metadata_routes_dial_while_awaiting() {
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let acceptor = TlsAcceptor::from(Arc::new(server_config(cert, key)));
    let system_status_count = Arc::new(AtomicUsize::new(0));
    let clients_self_count = Arc::new(AtomicUsize::new(0));
    let relay_access_count = Arc::new(AtomicUsize::new(0));
    let local_endpoints_count = Arc::new(AtomicUsize::new(0));

    let status_count = system_status_count.clone();
    let self_count = clients_self_count.clone();
    let relay_count = relay_access_count.clone();
    let endpoints_count = local_endpoints_count.clone();
    let server_task = tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let acceptor = acceptor.clone();
            let status_count = status_count.clone();
            let self_count = self_count.clone();
            let relay_count = relay_count.clone();
            let endpoints_count = endpoints_count.clone();
            tokio::spawn(async move {
                if let Ok(mut tls) = acceptor.accept(stream).await {
                    loop {
                        let (stream_id, req) = read_framed_request(&mut tls).await;
                        if req.is_empty() {
                            break;
                        }
                        let req_str = String::from_utf8_lossy(&req);
                        if req_str.starts_with("GET /api/system/status") {
                            status_count.fetch_add(1, Ordering::SeqCst);
                            let body = br#"{"version":{"current":"1.2.3"}}"#;
                            let resp = format!(
                                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                                body.len(),
                                String::from_utf8_lossy(body)
                            )
                            .into_bytes();
                            write_response(&mut tls, stream_id, resp).await;
                        } else if req_str.starts_with("GET /app/network/api/clients/self") {
                            self_count.fetch_add(1, Ordering::SeqCst);
                            let body = br#"{"status":"ok"}"#;
                            let resp = format!(
                                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                                body.len(),
                                String::from_utf8_lossy(body)
                            )
                            .into_bytes();
                            write_response(&mut tls, stream_id, resp).await;
                        } else if req_str.starts_with("GET /app/network/api/relay/access") {
                            relay_count.fetch_add(1, Ordering::SeqCst);
                            let body = br#"{"status":"ok"}"#;
                            let resp = format!(
                                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                                body.len(),
                                String::from_utf8_lossy(body)
                            )
                            .into_bytes();
                            write_response(&mut tls, stream_id, resp).await;
                        } else if req_str.starts_with("GET /app/network/local-endpoints") {
                            endpoints_count.fetch_add(1, Ordering::SeqCst);
                            let body = br#"{"v":2,"endpoints":[]}"#;
                            let resp = format!(
                                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                                body.len(),
                                String::from_utf8_lossy(body)
                            )
                            .into_bytes();
                            write_response(&mut tls, stream_id, resp).await;
                        }
                    }
                }
            });
        }
    });

    let cred = direct_credential(pin, port);
    let gate = Arc::new(AtomicBool::new(false)); // Awaiting confirmation
    let client = ObserverClient::new(cred, gate).unwrap();
    assert!(!client.gate_open());

    // 1. system_status dials while awaiting confirmation
    let version = client.system_status().await.expect("system status");
    assert_eq!(version, "1.2.3");
    assert_eq!(system_status_count.load(Ordering::SeqCst), 1);

    // 2. get_clients_self dials while awaiting confirmation
    let clients_self = client.get_clients_self().await.expect("get clients self");
    assert_eq!(clients_self.status, 200);
    assert_eq!(clients_self_count.load(Ordering::SeqCst), 1);

    // 3. get_relay_access dials while awaiting confirmation
    let relay_access = client.get_relay_access().await.expect("get relay access");
    assert_eq!(relay_access.status, 200);
    assert_eq!(relay_access_count.load(Ordering::SeqCst), 1);

    // 4. get_local_endpoints dials while awaiting confirmation
    let local_endpoints = client
        .get_local_endpoints()
        .await
        .expect("get local endpoints");
    assert_eq!(local_endpoints.status, 200);
    assert_eq!(local_endpoints_count.load(Ordering::SeqCst), 1);

    // Gate remains closed throughout
    assert!(!client.gate_open());

    server_task.abort();
}

#[tokio::test]
async fn mark_confirmation_integration_unconfirmed_operations_fail() {
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let acceptor = TlsAcceptor::from(Arc::new(server_config(cert, key)));
    let accepts = Arc::new(AtomicUsize::new(0));

    let accepts_clone = accepts.clone();
    let server_task = tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            accepts_clone.fetch_add(1, Ordering::SeqCst);
            let acceptor = acceptor.clone();
            tokio::spawn(async move {
                if let Ok(mut tls) = acceptor.accept(stream).await {
                    loop {
                        let (stream_id, req) = read_framed_request(&mut tls).await;
                        if req.is_empty() {
                            break;
                        }
                        let resp = b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 15\r\n\r\n{\"status\":\"ok\"}".to_vec();
                        write_response(&mut tls, stream_id, resp).await;
                    }
                }
            });
        }
    });

    let dir = TempDir::new("int-unconfirmed");
    let cred = direct_credential(pin, port);
    let paired = PairedState {
        credential: Some(cred),
        ..Default::default()
    };
    paired.save(&dir.path().join("pairing.json")).unwrap();

    let ans_empty = AnswerState::default();
    write_answer(&answer_path(&dir.path().join("pairing.json")), &ans_empty).unwrap();

    let env = pl_transport_win::integration::Environment {
        state_path: dir.path().join("pairing.json"),
        segments_root: dir.path().join("segments"),
        device_label: "test-device".into(),
        app_version: "0.0.0".into(),
        period_secs: 300,
        executable: None,
        source_commit: None,
    };

    // 1. roundtrip unconfirmed -> awaiting_confirmation
    let observer = Arc::new(spl_transport::observe::OperationObserver::default());
    let handle = Some(observer.clone());
    let roundtrip_cmd = pl_transport_win::integration::args::Command {
        operation: pl_transport_win::integration::args::Operation::Roundtrip,
        deadline: Duration::from_secs(5),
        max_dials: None,
        args: pl_transport_win::integration::args::OperationArgs::Roundtrip {
            carrier: pl_transport_win::integration::args::Carrier::Direct,
        },
    };
    let (failure, _) = pl_transport_win::integration::ops::roundtrip(
        &roundtrip_cmd,
        &env,
        handle.clone(),
        &observer,
        pl_transport_win::integration::args::Carrier::Direct,
    )
    .await;
    let failure = failure.expect("unconfirmed roundtrip must fail");
    assert!(
        matches!(&failure, pl_transport_win::integration::report::Failure::Error { reason, .. } if reason == "awaiting_confirmation"),
        "roundtrip must fail with awaiting_confirmation"
    );

    // 2. fetch unconfirmed -> awaiting_confirmation
    let fetch_cmd = pl_transport_win::integration::args::Command {
        operation: pl_transport_win::integration::args::Operation::Fetch,
        deadline: Duration::from_secs(5),
        max_dials: None,
        args: pl_transport_win::integration::args::OperationArgs::Fetch {
            journal_path: "/test".into(),
            expected_bytes: 15,
            expected_sha256: "dummy".into(),
            expected_status: 200,
            carrier: pl_transport_win::integration::args::Carrier::Direct,
        },
    };
    let (failure, _) = pl_transport_win::integration::ops::fetch(
        &fetch_cmd,
        &env,
        handle.clone(),
        &observer,
        "/test",
        15,
        "dummy",
        200,
        pl_transport_win::integration::args::Carrier::Direct,
    )
    .await;
    let failure = failure.expect("unconfirmed fetch must fail");
    assert!(
        matches!(&failure, pl_transport_win::integration::report::Failure::Error { reason, .. } if reason == "awaiting_confirmation"),
        "fetch must fail with awaiting_confirmation"
    );

    // 3. upload unconfirmed -> awaiting_confirmation
    let payload_path = dir.path().join("test_payload.txt");
    std::fs::write(&payload_path, b"test-payload-bytes").unwrap();
    let upload_cmd = pl_transport_win::integration::args::Command {
        operation: pl_transport_win::integration::args::Operation::Upload,
        deadline: Duration::from_secs(5),
        max_dials: None,
        args: pl_transport_win::integration::args::OperationArgs::Upload {
            payload: payload_path.clone(),
            day: "20260930".into(),
            segment: "000000_300".into(),
            carrier: pl_transport_win::integration::args::Carrier::Direct,
        },
    };
    let (failure, _) = pl_transport_win::integration::ops::upload(
        &upload_cmd,
        &env,
        handle,
        &observer,
        &payload_path,
        "20260930",
        "000000_300",
        pl_transport_win::integration::args::Carrier::Direct,
    )
    .await;
    let failure = failure.expect("unconfirmed upload must fail");
    assert!(
        matches!(&failure, pl_transport_win::integration::report::Failure::Error { reason, .. } if reason == "awaiting_confirmation"),
        "upload must fail with awaiting_confirmation"
    );

    assert_eq!(accepts.load(Ordering::SeqCst), 0);

    server_task.abort();
}

#[tokio::test]
async fn mark_confirmation_tombstone_and_re_pair() {
    let _dir = TempDir::new("tombstone");
    let confirmation = Arc::new(Mutex::new(String::new()));
    let tombstone = Arc::new(Mutex::new(None));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));

    let (cert_b, _key_b) = self_signed();
    let pin_b = spl_core::ca::sha256(cert_b.as_ref())[..16].to_vec();
    let cred_b = direct_credential(pin_b, 1);
    let digest_b = JournalIdentity::from_credential(&cred_b).client_cert_sha256;

    let (cert_c, _key_c) = self_signed();
    let pin_c = spl_core::ca::sha256(cert_c.as_ref())[..16].to_vec();
    let cred_c = direct_credential(pin_c, 2);
    let digest_c = JournalIdentity::from_credential(&cred_c).client_cert_sha256;

    // Set active binding B and reject -> records tombstone B
    {
        let mut snap = sync.lock().unwrap();
        snap.pairing.binding = digest_b.clone();
    }
    publish_pairing(
        &sync,
        &confirmation,
        &tombstone,
        PairingWrite::NotPaired {
            detail: Some(MARK_REJECTED_DETAIL.to_string()),
        },
    );
    assert_eq!(*tombstone.lock().unwrap(), Some(digest_b.clone()));

    // Bound { Paired, B } and Bound { Failed, B } leave phase NotPaired and detail mark_rejected
    publish_pairing(
        &sync,
        &confirmation,
        &tombstone,
        PairingWrite::Bound {
            binding: digest_b.clone(),
            label: "Home B".into(),
            mark: None,
            kind: BoundKind::Paired {
                finish_connecting: false,
                setup_browser_ready: false,
            },
        },
    );
    assert_eq!(*tombstone.lock().unwrap(), Some(digest_b.clone()));
    {
        let snap = sync.lock().unwrap();
        assert_eq!(snap.pairing.phase, PairingPhase::NotPaired);
        assert_eq!(snap.pairing.detail.as_deref(), Some(MARK_REJECTED_DETAIL));
    }

    publish_pairing(
        &sync,
        &confirmation,
        &tombstone,
        PairingWrite::Bound {
            binding: digest_b.clone(),
            label: "Home B".into(),
            mark: None,
            kind: BoundKind::Failed {
                detail: Some("failure".into()),
            },
        },
    );
    assert_eq!(*tombstone.lock().unwrap(), Some(digest_b.clone()));
    {
        let snap = sync.lock().unwrap();
        assert_eq!(snap.pairing.phase, PairingPhase::NotPaired);
        assert_eq!(snap.pairing.detail.as_deref(), Some(MARK_REJECTED_DETAIL));
    }

    // BeginCeremony sets phase Pairing and leaves tombstone as B
    publish_pairing(
        &sync,
        &confirmation,
        &tombstone,
        PairingWrite::BeginCeremony,
    );
    assert_eq!(*tombstone.lock().unwrap(), Some(digest_b.clone()));
    assert_eq!(sync.lock().unwrap().pairing.phase, PairingPhase::Pairing);

    // Bound { Paired, B } during that ceremony leaves phase Pairing
    publish_pairing(
        &sync,
        &confirmation,
        &tombstone,
        PairingWrite::Bound {
            binding: digest_b.clone(),
            label: "Home B".into(),
            mark: None,
            kind: BoundKind::Paired {
                finish_connecting: false,
                setup_browser_ready: false,
            },
        },
    );
    assert_eq!(*tombstone.lock().unwrap(), Some(digest_b.clone()));
    assert_eq!(sync.lock().unwrap().pairing.phase, PairingPhase::Pairing);

    // Bound { Paired, C } lands as AwaitingConfirmation
    publish_pairing(
        &sync,
        &confirmation,
        &tombstone,
        PairingWrite::Bound {
            binding: digest_c.clone(),
            label: "Home C".into(),
            mark: None,
            kind: BoundKind::Paired {
                finish_connecting: false,
                setup_browser_ready: false,
            },
        },
    );
    assert_eq!(
        sync.lock().unwrap().pairing.phase,
        PairingPhase::AwaitingConfirmation
    );

    // Non-empty matching Bound { Failed } publishes Failed phase with that detail and binding
    publish_pairing(
        &sync,
        &confirmation,
        &tombstone,
        PairingWrite::Bound {
            binding: digest_c.clone(),
            label: "Home C".into(),
            mark: None,
            kind: BoundKind::Failed {
                detail: Some("journal_refused".into()),
            },
        },
    );
    {
        let snap = sync.lock().unwrap();
        assert_eq!(snap.pairing.phase, PairingPhase::Failed);
        assert_eq!(snap.pairing.detail.as_deref(), Some("journal_refused"));
        assert_eq!(snap.pairing.binding, digest_c);
    }

    // With an empty snapshot binding, Bound { Failed } does not publish (phase and detail unchanged)
    {
        let mut snap = sync.lock().unwrap();
        snap.pairing.binding = String::new();
        snap.pairing.phase = PairingPhase::NotPaired;
        snap.pairing.detail = Some(MARK_REJECTED_DETAIL.into());
    }
    publish_pairing(
        &sync,
        &confirmation,
        &tombstone,
        PairingWrite::Bound {
            binding: digest_c.clone(),
            label: "Home C".into(),
            mark: None,
            kind: BoundKind::Failed {
                detail: Some("failed_detail".into()),
            },
        },
    );
    {
        let snap = sync.lock().unwrap();
        assert_eq!(snap.pairing.phase, PairingPhase::NotPaired);
        assert_eq!(snap.pairing.detail.as_deref(), Some(MARK_REJECTED_DETAIL));
        assert_eq!(snap.pairing.binding, "");
    }

    // Unbound PairingWrite::Failed { detail } still sets phase Failed and empty binding
    publish_pairing(
        &sync,
        &confirmation,
        &tombstone,
        PairingWrite::Failed {
            detail: "ceremony_failure".into(),
        },
    );
    {
        let snap = sync.lock().unwrap();
        assert_eq!(snap.pairing.phase, PairingPhase::Failed);
        assert_eq!(snap.pairing.detail.as_deref(), Some("ceremony_failure"));
        assert_eq!(snap.pairing.binding, "");
    }
}

/// Launch test: saved pairing, answer confirmed empty, launch_resume once.
/// Nothing is accepted by journal listener. Phase is AwaitingConfirmation.
/// Tray tooltip matches expected text. Confirm on same uploader uploads.
#[tokio::test]
async fn mark_confirmation_launch_resume_awaits_until_confirmed_then_uploads() {
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let acceptor = TlsAcceptor::from(Arc::new(server_config(cert, key)));
    let accepts = Arc::new(AtomicUsize::new(0));
    let upload_received = Arc::new(AtomicBool::new(false));

    let accepts_clone = accepts.clone();
    let upload_flag = upload_received.clone();
    let server_task = tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            accepts_clone.fetch_add(1, Ordering::SeqCst);
            let acceptor = acceptor.clone();
            let upload_flag = upload_flag.clone();
            tokio::spawn(async move {
                if let Ok(mut tls) = acceptor.accept(stream).await {
                    let (stream_id, req) = read_framed_request(&mut tls).await;
                    let req_str = String::from_utf8_lossy(&req);
                    if req_str.contains("/app/devices/ingest") {
                        upload_flag.store(true, Ordering::SeqCst);
                    }
                    let resp = b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 38\r\n\r\n{\"status\":\"ok\",\"segment\":\"000000_300\"}"
                        .to_vec();
                    write_response(&mut tls, stream_id, resp).await;
                }
            });
        }
    });

    let dir = TempDir::new("launch-resume-await");
    let segments_dir = dir.path().join("segments");
    let day_dir = segments_dir.join("20260930");
    std::fs::create_dir_all(&day_dir).unwrap();
    std::fs::write(day_dir.join("000000_300.tar.gz"), b"dummy-data").unwrap();

    let state_path = dir.path().join("pairing.json");
    let confirmation = Arc::new(Mutex::new(String::new()));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let jv = Arc::new(JournalVersionController::new(dir.path().join("jv.json")));
    let cfg = SyncConfig {
        device_label: "test".into(),
        period_secs: 300,
        segments_root: segments_dir,
        state_path: state_path.clone(),
        local_offset: Arc::new(UtcOffset),
        journal_version: jv,
        on_new_confirmation: Arc::new(|| {}),
        facts_fn: Arc::new(pl_transport_win::RawDeviceFacts::default),
        confirmation: confirmation.clone(),
        tombstone: Arc::new(Mutex::new(None)),
        liveness: Default::default(),
        transfer_activity: Default::default(),
        #[cfg(feature = "awaiting-hold")]
        awaiting_hold: None,
    };

    let cred = direct_credential(pin, port);
    let binding = JournalIdentity::from_credential(&cred).client_cert_sha256;
    let paired = PairedState {
        credential: Some(cred),
        ..Default::default()
    };
    paired.save(&state_path).unwrap();

    let ans_path = answer_path(&state_path);
    write_answer(&ans_path, &AnswerState::default()).unwrap();

    let mut slot = UploaderSlot::new();
    let access = pl_transport_win::service::launch_resume(&cfg, &sync, &mut slot).await;
    assert!(access.is_some());
    let access_mutex = Arc::new(tokio::sync::Mutex::new(access));
    let slot_mutex = Arc::new(tokio::sync::Mutex::new(slot));

    tokio::time::sleep(Duration::from_millis(100)).await;

    // No uploads before confirmation
    assert!(!upload_received.load(Ordering::SeqCst));

    let snapshot = sync.lock().unwrap().clone();
    assert_eq!(snapshot.pairing.phase, PairingPhase::AwaitingConfirmation);

    let tray = observer_model::classify_tray(
        observer_model::AppPhase::Observing,
        &snapshot,
        None,
        None,
        None,
        false,
    );
    assert_eq!(
        tray.1,
        "solstone · waiting for you to confirm your journal's mark"
    );

    // session::answer Confirm on same uploader uploads
    answer(
        PairingAction::Confirm,
        &binding,
        &cfg,
        &sync,
        &access_mutex,
        &slot_mutex,
    )
    .await
    .expect("answer confirm");

    wait_for_upload(&upload_received).await;

    server_task.abort();
}

/// A stored pairing naming an id its own CA doesn't derive is held on launch,
/// with an answer on file that would otherwise let it send, and the mark it asks
/// about is the CA's. Yes then sends. Runs the app's service, with no window.
#[tokio::test]
async fn stored_id_that_is_not_its_cas_is_held_on_launch_and_asked_with_the_cas_mark() {
    use base64::Engine as _;
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let ca_jid = spl_core::relay_window::jid_from_spki(
        &spl_core::ca::extract_spki_der(cert.as_ref()).unwrap(),
    )
    .unwrap();
    let ca_pem = format!(
        "-----BEGIN CERTIFICATE-----\n{}\n-----END CERTIFICATE-----\n",
        base64::engine::general_purpose::STANDARD.encode(cert.as_ref())
    );
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let acceptor = TlsAcceptor::from(Arc::new(server_config(cert, key)));
    let upload_received = Arc::new(AtomicBool::new(false));
    let upload_flag = upload_received.clone();
    let server_task = tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let acceptor = acceptor.clone();
            let upload_flag = upload_flag.clone();
            tokio::spawn(async move {
                if let Ok(mut tls) = acceptor.accept(stream).await {
                    let (stream_id, req) = read_framed_request(&mut tls).await;
                    if String::from_utf8_lossy(&req).contains("/app/devices/ingest") {
                        upload_flag.store(true, Ordering::SeqCst);
                    }
                    let resp = b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n{}"
                        .to_vec();
                    write_response(&mut tls, stream_id, resp).await;
                }
            });
        }
    });

    let dir = TempDir::new("stored-id-held");
    let segments_dir = dir.path().join("segments");
    let day_dir = segments_dir.join("20260930");
    std::fs::create_dir_all(&day_dir).unwrap();
    std::fs::write(day_dir.join("000000_300.tar.gz"), b"dummy-data").unwrap();
    let state_path = dir.path().join("pairing.json");
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let cfg = SyncConfig {
        device_label: "test".into(),
        period_secs: 300,
        segments_root: segments_dir,
        state_path: state_path.clone(),
        local_offset: Arc::new(UtcOffset),
        journal_version: Arc::new(JournalVersionController::new(dir.path().join("jv.json"))),
        on_new_confirmation: Arc::new(|| {}),
        facts_fn: Arc::new(pl_transport_win::RawDeviceFacts::default),
        confirmation: Arc::new(Mutex::new(String::new())),
        tombstone: Arc::new(Mutex::new(None)),
        liveness: Default::default(),
        transfer_activity: Default::default(),
        #[cfg(feature = "awaiting-hold")]
        awaiting_hold: None,
    };

    let mut cred = direct_credential(pin, port);
    cred.ca_chain_pem = vec![ca_pem];
    cred.instance_id = "f30ed159-ef46-8e9c-913f-e49f0fe7d201".into();
    assert_ne!(cred.instance_id, ca_jid);
    let binding = JournalIdentity::from_credential(&cred).client_cert_sha256;
    PairedState {
        credential: Some(cred),
        ..Default::default()
    }
    .save(&state_path)
    .unwrap();
    write_answer(
        &answer_path(&state_path),
        &AnswerState {
            confirmed: binding.clone(),
            rejected: String::new(),
        },
    )
    .unwrap();

    let mut slot = UploaderSlot::new();
    let access = pl_transport_win::service::launch_resume(&cfg, &sync, &mut slot).await;
    assert!(access.is_some());
    let access_mutex = Arc::new(tokio::sync::Mutex::new(access));
    let slot_mutex = Arc::new(tokio::sync::Mutex::new(slot));
    tokio::time::sleep(Duration::from_millis(100)).await;

    assert!(!upload_received.load(Ordering::SeqCst));
    {
        let snapshot = sync.lock().unwrap();
        assert_eq!(snapshot.pairing.phase, PairingPhase::AwaitingConfirmation);
        assert_eq!(snapshot.pairing.mark, mark_spec_for_jid(&ca_jid));
    }
    assert!(read_answer(&answer_path(&state_path))
        .unwrap()
        .unwrap()
        .confirmed
        .is_empty());

    answer(
        PairingAction::Confirm,
        &binding,
        &cfg,
        &sync,
        &access_mutex,
        &slot_mutex,
    )
    .await
    .expect("answer confirm");
    wait_for_upload(&upload_received).await;
    assert_eq!(
        PairedState::load(&state_path)
            .unwrap()
            .credential
            .unwrap()
            .instance_id,
        ca_jid
    );
    server_task.abort();
}

/// Stored chains that can't show what a dial pins are held on launch and show no
/// mark from their id: nothing kept, a chain leading with the owner's real public
/// CA while the pin names the forger's, and a copy of the owner's key under someone
/// else's signature. Going on from there is remembered.
#[tokio::test]
async fn stored_pairing_with_no_readable_ca_is_held_on_launch_with_no_mark() {
    use rcgen::{CertificateParams, KeyPair, PKCS_ECDSA_P256_SHA256};
    let owner_jid = "f30ed159-ef46-8e9c-913f-e49f0fe7d201";
    let owner_key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
    let owner_ca = CertificateParams::new(Vec::<String>::new())
        .unwrap()
        .self_signed(&owner_key)
        .unwrap();
    let signer_key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
    let signer = CertificateParams::new(Vec::<String>::new())
        .unwrap()
        .self_signed(&signer_key)
        .unwrap();
    let copied = CertificateParams::new(Vec::<String>::new())
        .unwrap()
        .signed_by(&owner_key, &signer, &signer_key)
        .unwrap();

    let (cert, _key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let forger = direct_credential(pin, 9);
    let mut empty_chain = forger.clone();
    empty_chain.ca_chain_pem = Vec::new();
    let mut owner_at_head = forger.clone();
    owner_at_head.ca_chain_pem.insert(0, owner_ca.pem());
    let mut copied_key = forger.clone();
    copied_key.ca_chain_pem = vec![copied.pem()];
    copied_key.ca_fp_prefix = spl_core::ca::sha256(copied.der())[..16].to_vec();

    for (name, mut stored) in [
        ("empty", empty_chain),
        ("owner-at-head", owner_at_head),
        ("copied-key", copied_key),
    ] {
        stored.instance_id = owner_jid.into();
        let dir = TempDir::new(&format!("stored-no-ca-{name}"));
        let state_path = dir.path().join("pairing.json");
        let binding = JournalIdentity::from_credential(&stored).client_cert_sha256;
        PairedState {
            credential: Some(stored),
            ..Default::default()
        }
        .save(&state_path)
        .unwrap();
        write_answer(
            &answer_path(&state_path),
            &AnswerState {
                confirmed: binding.clone(),
                rejected: String::new(),
            },
        )
        .unwrap();
        let cache = Arc::new(Mutex::new(String::new()));

        settle_grandfather(&state_path, &cache).unwrap();

        assert_eq!(*cache.lock().unwrap(), "", "{name}");
        assert_eq!(
            read_answer(&answer_path(&state_path))
                .unwrap()
                .unwrap()
                .confirmed,
            "",
            "{name}"
        );
    }
}

/// 1. Absent answer, invalid pairing.json, ceremony fails -> empty answer on disk, replace with pre-gate cred A -> launch_resume leaves AwaitingConfirmation (not grandfathered).
#[tokio::test]
async fn session_pair_invalid_pairing_json_creates_empty_answer_file_and_leaves_unconfirmed_on_resume(
) {
    let dir = TempDir::new("pair-invalid-json");
    let state_path = dir.path().join("pairing.json");
    let ans_path = answer_path(&state_path);
    std::fs::write(&state_path, b"invalid json content").unwrap();

    let confirmation = Arc::new(Mutex::new(String::new()));
    let tombstone = Arc::new(Mutex::new(None));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let jv = Arc::new(JournalVersionController::new(dir.path().join("jv.json")));
    let cfg = SyncConfig {
        device_label: "test".into(),
        period_secs: 300,
        segments_root: dir.path().join("segments"),
        state_path: state_path.clone(),
        local_offset: Arc::new(UtcOffset),
        journal_version: jv,
        on_new_confirmation: Arc::new(|| {}),
        facts_fn: Arc::new(pl_transport_win::RawDeviceFacts::default),
        confirmation: confirmation.clone(),
        tombstone: tombstone.clone(),
        liveness: Default::default(),
        transfer_activity: Default::default(),
        #[cfg(feature = "awaiting-hold")]
        awaiting_hold: None,
    };

    let slot = Arc::new(tokio::sync::Mutex::new(UploaderSlot::new()));
    let access = Arc::new(tokio::sync::Mutex::new(None));

    let bad_link = "https://go.solstone.app/p#invalid".to_string();
    let res = pl_transport_win::session::pair(
        &bad_link,
        &cfg,
        sync.clone(),
        &slot,
        &access,
        &std::sync::atomic::AtomicBool::new(false),
        || async {},
        || async {},
    )
    .await;
    assert!(res.is_err());

    if cfg!(feature = "spl2") {
        // Unclassified bytes may belong to a sealed profile. Neither the
        // answer cache nor an explicit legacy repair may change this profile.
        assert!(!ans_path.exists());
        assert_eq!(std::fs::read(&state_path).unwrap(), b"invalid json content");
        return;
    }

    let ans = read_answer(&ans_path)
        .unwrap()
        .expect("answer file must exist");
    assert_eq!(ans.confirmed, "");
    assert_eq!(ans.rejected, "");
    assert_eq!(std::fs::read(&state_path).unwrap(), b"invalid json content");

    let (cert, _key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let cred_a = direct_credential(pin, 1);
    let paired_a = PairedState {
        credential: Some(cred_a),
        // This fixture models the explicit ordinary repair's unknown-history fence.
        setup_history_unavailable: true,
        ..Default::default()
    };
    paired_a.save(&state_path).unwrap();
    assert!(PairedState::setup_handoff_history(&state_path).is_err());

    let mut uploader_slot = UploaderSlot::new();
    let resumed_access =
        pl_transport_win::service::launch_resume(&cfg, &sync, &mut uploader_slot).await;
    assert!(resumed_access.is_some());
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(
        sync.lock().unwrap().pairing.phase,
        PairingPhase::AwaitingConfirmation
    );
    assert_eq!(*confirmation.lock().unwrap(), "");
}

/// 2. Same unreadable pairing.json, answer file absent, and pairing-answer.json.tmp pre-created as directory -> returns Err, pairing.json unchanged.
#[tokio::test]
async fn session_pair_answer_tmp_is_dir_returns_error_and_leaves_pairing_json_unchanged() {
    let dir = TempDir::new("pair-ans-tmp-dir");
    let state_path = dir.path().join("pairing.json");
    std::fs::write(&state_path, b"invalid json content").unwrap();

    std::fs::create_dir_all(dir.path().join("pairing-answer.json.tmp")).unwrap();

    let confirmation = Arc::new(Mutex::new(String::new()));
    let tombstone = Arc::new(Mutex::new(None));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let jv = Arc::new(JournalVersionController::new(dir.path().join("jv.json")));
    let cfg = SyncConfig {
        device_label: "test".into(),
        period_secs: 300,
        segments_root: dir.path().join("segments"),
        state_path: state_path.clone(),
        local_offset: Arc::new(UtcOffset),
        journal_version: jv,
        on_new_confirmation: Arc::new(|| {}),
        facts_fn: Arc::new(pl_transport_win::RawDeviceFacts::default),
        confirmation: confirmation.clone(),
        tombstone: tombstone.clone(),
        liveness: Default::default(),
        transfer_activity: Default::default(),
        #[cfg(feature = "awaiting-hold")]
        awaiting_hold: None,
    };

    let slot = Arc::new(tokio::sync::Mutex::new(UploaderSlot::new()));
    let access = Arc::new(tokio::sync::Mutex::new(None));

    let bad_link = "https://go.solstone.app/p#invalid".to_string();
    let res = pl_transport_win::session::pair(
        &bad_link,
        &cfg,
        sync.clone(),
        &slot,
        &access,
        &std::sync::atomic::AtomicBool::new(false),
        || async {},
        || async {},
    )
    .await;
    assert!(res.is_err());
    assert_eq!(std::fs::read(&state_path).unwrap(), b"invalid json content");
}

/// 3. Absent answer file, unreadable pairing.json, then pair that returns Ok -> empty answer file exists before saved B is loaded -> launch_resume leaves B AwaitingConfirmation.
#[tokio::test]
async fn session_pair_success_creates_empty_answer_before_saving_credential_and_leaves_awaiting_on_resume(
) {
    let dir = TempDir::new("pair-ok-empty-ans");
    let state_path = dir.path().join("pairing.json");
    let ans_path = answer_path(&state_path);
    std::fs::write(&state_path, b"invalid json content").unwrap();

    let mock_state = Arc::new(support::relay_pairing::MockState::normal().with_same_tls_ca());
    let origin = support::relay_pairing::spawn_mock_relay(mock_state.clone()).await;
    let link = support::relay_pairing::relay_form_link(
        &origin,
        &support::relay_pairing::PAIR_SECRET,
        &mock_state.json_ca.spki_pin(),
    );

    let confirmation = Arc::new(Mutex::new(String::new()));
    let tombstone = Arc::new(Mutex::new(None));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let jv = Arc::new(JournalVersionController::new(dir.path().join("jv.json")));
    let cfg = SyncConfig {
        device_label: "test".into(),
        period_secs: 300,
        segments_root: dir.path().join("segments"),
        state_path: state_path.clone(),
        local_offset: Arc::new(UtcOffset),
        journal_version: jv,
        on_new_confirmation: Arc::new(|| {}),
        facts_fn: Arc::new(pl_transport_win::RawDeviceFacts::default),
        confirmation: confirmation.clone(),
        tombstone: tombstone.clone(),
        liveness: Default::default(),
        transfer_activity: Default::default(),
        #[cfg(feature = "awaiting-hold")]
        awaiting_hold: None,
    };

    let slot = Arc::new(tokio::sync::Mutex::new(UploaderSlot::new()));
    let access = Arc::new(tokio::sync::Mutex::new(None));

    let res = pl_transport_win::session::pair(
        &link,
        &cfg,
        sync.clone(),
        &slot,
        &access,
        &std::sync::atomic::AtomicBool::new(false),
        || async {},
        || async {},
    )
    .await;
    if cfg!(feature = "spl2") {
        assert!(matches!(
            res,
            Err(pl_transport_win::TransportError::CredentialMalformed)
        ));
        assert_eq!(
            mock_state
                .enroll_hits
                .load(std::sync::atomic::Ordering::SeqCst),
            0
        );
        assert!(!ans_path.exists());
        assert_eq!(std::fs::read(&state_path).unwrap(), b"invalid json content");
        assert!(access.lock().await.is_none());
        return;
    }
    assert!(res.is_ok());

    let ans = read_answer(&ans_path)
        .unwrap()
        .expect("answer file must exist");
    assert_eq!(ans.confirmed, "");

    let paired = PairedState::load(&state_path).unwrap();
    assert!(paired.credential.is_some());

    let mut uploader_slot = UploaderSlot::new();
    let resumed_access =
        pl_transport_win::service::launch_resume(&cfg, &sync, &mut uploader_slot).await;
    assert!(resumed_access.is_some());
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(
        sync.lock().unwrap().pairing.phase,
        PairingPhase::AwaitingConfirmation
    );
    assert_eq!(*confirmation.lock().unwrap(), "");
}

/// A failed re-pair keeps the live incumbent, its display, and its sending gate.
#[tokio::test]
async fn session_pair_failed_repair_over_confirmed_leaves_answer_bytes_and_sends_for_incumbent() {
    assert_failed_repair_preserves_incumbent(true).await;
}

#[tokio::test]
async fn session_pair_failed_repair_over_awaiting_keeps_the_mark_gate_closed() {
    assert_failed_repair_preserves_incumbent(false).await;
}

async fn assert_failed_repair_preserves_incumbent(confirmed: bool) {
    let dir = TempDir::new("pair-failed-repair");
    let state_path = dir.path().join("pairing.json");
    let ans_path = answer_path(&state_path);

    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let acceptor = TlsAcceptor::from(Arc::new(server_config(cert, key)));
    let cred_a = direct_credential(pin, port);
    let digest_a = JournalIdentity::from_credential(&cred_a).client_cert_sha256;
    let paired_a = PairedState {
        credential: Some(cred_a),
        ..Default::default()
    };
    paired_a.save(&state_path).unwrap();

    let ans = AnswerState {
        confirmed: if confirmed {
            digest_a.clone()
        } else {
            String::new()
        },
        rejected: String::new(),
    };
    write_answer(&ans_path, &ans).unwrap();
    let ans_bytes_before = std::fs::read(&ans_path).unwrap();

    let pairing_bytes_before = std::fs::read(&state_path).unwrap();
    let confirmation = Arc::new(Mutex::new(ans.confirmed.clone()));
    let tombstone = Arc::new(Mutex::new(None));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let jv = Arc::new(JournalVersionController::new(dir.path().join("jv.json")));
    let cfg = SyncConfig {
        device_label: "test".into(),
        period_secs: 300,
        segments_root: dir.path().join("segments"),
        state_path: state_path.clone(),
        local_offset: Arc::new(UtcOffset),
        journal_version: jv,
        on_new_confirmation: Arc::new(|| {}),
        facts_fn: Arc::new(pl_transport_win::RawDeviceFacts::default),
        confirmation: confirmation.clone(),
        tombstone: tombstone.clone(),
        liveness: Default::default(),
        transfer_activity: Default::default(),
        #[cfg(feature = "awaiting-hold")]
        awaiting_hold: None,
    };

    let slot = Arc::new(tokio::sync::Mutex::new(UploaderSlot::new()));
    let incumbent = CredentialAccess::bind(&paired_a, &cfg, sync.clone(), None).unwrap();
    let client = incumbent.client_slot().load();
    publish_pairing(
        &sync,
        &confirmation,
        &tombstone,
        PairingWrite::Bound {
            binding: digest_a.clone(),
            label: client.home_label().to_string(),
            mark: mark_spec_for_jid(&client.credential().instance_id),
            kind: BoundKind::Paired {
                finish_connecting: false,
                setup_browser_ready: false,
            },
        },
    );
    let pairing_before = sync.lock().unwrap().pairing.clone();
    let access = Arc::new(tokio::sync::Mutex::new(Some(incumbent)));

    let bad_link = "https://go.solstone.app/p#invalid".to_string();
    let res = pl_transport_win::session::pair(
        &bad_link,
        &cfg,
        sync.clone(),
        &slot,
        &access,
        &std::sync::atomic::AtomicBool::new(false),
        || async {},
        || async {},
    )
    .await;
    assert!(res.is_err());
    assert_eq!(sync.lock().unwrap().pairing, pairing_before);
    assert_eq!(std::fs::read(&state_path).unwrap(), pairing_bytes_before);
    assert!(Arc::ptr_eq(
        &client,
        &access.lock().await.as_ref().unwrap().client_slot().load()
    ));
    assert_eq!(client.gate_open(), confirmed);

    let ans_bytes_after = std::fs::read(&ans_path).unwrap();
    assert_eq!(ans_bytes_before, ans_bytes_after);

    if confirmed {
        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let mut tls = acceptor.accept(stream).await.unwrap();
            let (stream_id, request) = read_framed_request(&mut tls).await;
            assert!(request
                .windows(b"video-frame-bytes".len())
                .any(|w| w == b"video-frame-bytes"));
            let response = b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 15\r\n\r\n{\"status\":\"ok\"}".to_vec();
            write_response(&mut tls, stream_id, response).await;
        });
        client
            .ingest("000000_300", "20260930", test_file_parts(), None)
            .await
            .unwrap();
        server.await.unwrap();
    } else {
        let result = client
            .ingest("000000_300", "20260930", test_file_parts(), None)
            .await;
        assert!(matches!(result, Err(RouteError::AwaitingConfirmation)));
        assert!(futures_util::FutureExt::now_or_never(listener.accept()).is_none());
    }
}

/// 5. Unreadable answer file -> session::pair does not rewrite it; launch treats
/// it as unknown: the bytes are set aside as evidence, the pairing is held for
/// the mark, and the owner can answer it again.
#[tokio::test]
async fn session_pair_unreadable_answer_file_is_set_aside_and_held_for_the_mark() {
    let dir = TempDir::new("pair-unreadable-ans");
    let state_path = dir.path().join("pairing.json");
    let ans_path = answer_path(&state_path);

    let (cert, _key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let cred = direct_credential(pin, 1);
    let binding = JournalIdentity::from_credential(&cred).client_cert_sha256;
    let paired = PairedState {
        credential: Some(cred),
        ..Default::default()
    };
    paired.save(&state_path).unwrap();

    let unreadable_bytes = b"not valid json {{{";
    std::fs::write(&ans_path, unreadable_bytes).unwrap();

    let confirmation = Arc::new(Mutex::new(String::new()));
    let tombstone = Arc::new(Mutex::new(None));
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let jv = Arc::new(JournalVersionController::new(dir.path().join("jv.json")));
    let cfg = SyncConfig {
        device_label: "test".into(),
        period_secs: 300,
        segments_root: dir.path().join("segments"),
        state_path: state_path.clone(),
        local_offset: Arc::new(UtcOffset),
        journal_version: jv,
        on_new_confirmation: Arc::new(|| {}),
        facts_fn: Arc::new(pl_transport_win::RawDeviceFacts::default),
        confirmation: confirmation.clone(),
        tombstone: tombstone.clone(),
        liveness: Default::default(),
        transfer_activity: Default::default(),
        #[cfg(feature = "awaiting-hold")]
        awaiting_hold: None,
    };

    let slot = Arc::new(tokio::sync::Mutex::new(UploaderSlot::new()));
    let access = Arc::new(tokio::sync::Mutex::new(None));

    let bad_link = "https://go.solstone.app/p#invalid".to_string();
    let res = pl_transport_win::session::pair(
        &bad_link,
        &cfg,
        sync.clone(),
        &slot,
        &access,
        &std::sync::atomic::AtomicBool::new(false),
        || async {},
        || async {},
    )
    .await;
    assert!(res.is_err());

    assert_eq!(std::fs::read(&ans_path).unwrap(), unreadable_bytes);

    let resumed_access = {
        let mut uploader_slot = slot.lock().await;
        pl_transport_win::service::launch_resume(&cfg, &sync, &mut uploader_slot).await
    };
    assert!(resumed_access.is_some());
    tokio::time::sleep(Duration::from_millis(50)).await;
    {
        let snap = sync.lock().unwrap();
        assert_eq!(snap.pairing.phase, PairingPhase::AwaitingConfirmation);
        assert_eq!(snap.pairing.binding, binding);
    }
    assert!(confirmation.lock().unwrap().is_empty());
    assert_eq!(
        read_answer(&ans_path).unwrap(),
        Some(AnswerState::default())
    );
    let evidence: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("pairing-answer-unreadable-"))
        })
        .collect();
    assert_eq!(evidence.len(), 1);
    assert_eq!(std::fs::read(&evidence[0]).unwrap(), unreadable_bytes);

    *access.lock().await = resumed_access;
    answer(
        PairingAction::Confirm,
        &binding,
        &cfg,
        &sync,
        &access,
        &slot,
    )
    .await
    .expect("the owner can answer the mark again");
    assert_eq!(read_answer(&ans_path).unwrap().unwrap().confirmed, binding);
    assert_eq!(sync.lock().unwrap().pairing.phase, PairingPhase::Paired);
    slot.lock().await.stop().await;
}

#[tokio::test]
async fn native_finish_restores_missing_access_and_refuses_a_changed_saved_generation() {
    for (change_during_identity, existing_access) in [(false, false), (false, true), (true, false)]
    {
        let dir = TempDir::new(if change_during_identity {
            "finish-stale"
        } else {
            "finish-recover"
        });
        let (cert, key) = self_signed();
        let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let acceptor = TlsAcceptor::from(Arc::new(server_config(cert, key)));
        let jid = "f30ed159-ef46-8e9c-913f-e49f0fe7d201";
        let mark = mark_spec_for_jid(jid).unwrap();
        let body = serde_json::to_vec(
            &serde_json::json!({"committed":true,"instance_id":jid,"mark":mark}),
        )
        .unwrap();
        let (requested, request_seen) = tokio::sync::oneshot::channel();
        let (release, released) = tokio::sync::oneshot::channel();
        let server = tokio::spawn(async move {
            let (tcp, _) = listener.accept().await.unwrap();
            let mut tls = acceptor.accept(tcp).await.unwrap();
            let (stream_id, request) = read_framed_request(&mut tls).await;
            assert!(String::from_utf8_lossy(&request)
                .starts_with(&format!("GET {} ", observer_contract::IDENTITY_PATH)));
            requested.send(()).unwrap();
            released.await.unwrap();
            let mut response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
                body.len()
            )
            .into_bytes();
            response.extend(body);
            write_response(&mut tls, stream_id, response).await;
        });
        let mut credential = direct_credential(pin, port);
        credential.instance_id = jid.into();
        // A real post-connect refresh can persist LAN endpoints while the gate is closed.
        credential
            .endpoints
            .push(pl_transport_win::credential::EndpointAddr {
                host: "192.168.1.24".into(),
                port,
            });
        let binding = JournalIdentity::from_credential(&credential).client_cert_sha256;
        let paired = PairedState {
            credential: Some(credential.clone()),
            setup_activation: Some(pl_transport_win::credential::SetupActivation {
                handoff_id: "11111111-1111-4111-8111-111111111111".into(),
                binding: binding.clone(),
            }),
            ..Default::default()
        };
        let cfg = SyncConfig {
            device_label: "native-finish".into(),
            period_secs: 300,
            state_path: dir.path().join("pairing.json"),
            segments_root: dir.path().join("segments"),
            local_offset: Arc::new(UtcOffset),
            journal_version: Arc::new(JournalVersionController::new(
                dir.path().join("journal-version.json"),
            )),
            on_new_confirmation: Arc::new(|| {}),
            facts_fn: Arc::new(pl_transport_win::RawDeviceFacts::default),
            confirmation: Arc::new(Mutex::new(String::new())),
            tombstone: Arc::new(Mutex::new(None)),
            liveness: Default::default(),
            transfer_activity: Default::default(),
            #[cfg(feature = "awaiting-hold")]
            awaiting_hold: None,
        };
        paired.save(&cfg.state_path).unwrap();
        write_answer(&answer_path(&cfg.state_path), &AnswerState::default()).unwrap();
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        // A cancelled replacement can leave matching access with no uploader.
        let incumbent = existing_access
            .then(|| CredentialAccess::bind(&paired, &cfg, sync.clone(), None).unwrap());
        let access = tokio::sync::Mutex::new(incumbent);
        let slot = tokio::sync::Mutex::new(UploaderSlot::new());
        let admission = AtomicBool::new(false);
        let finish = pl_transport_win::session::finish_connecting(
            &binding,
            &cfg,
            sync.clone(),
            &slot,
            &access,
            &admission,
        );
        let intervene = async {
            request_seen.await.unwrap();
            if change_during_identity {
                PairedState::mutate(
                    &cfg.state_path,
                    CasKey {
                        pairing_generation: pl_transport_win::credential::pairing_generation(
                            &credential.client_cert_pem,
                        ),
                        access_mutation_generation: 0,
                    },
                    |_| Ok(()),
                )
                .unwrap();
            }
            release.send(()).unwrap();
        };
        let (result, _) = tokio::time::timeout(Duration::from_secs(5), async {
            tokio::join!(finish, intervene)
        })
        .await
        .expect("native finish deadline");
        if change_during_identity {
            assert!(result.is_err());
            assert!(access.lock().await.is_none());
            assert!(read_answer(&answer_path(&cfg.state_path))
                .unwrap()
                .unwrap()
                .confirmed
                .is_empty());
            assert!(!slot.lock().await.has_live_task_for_test());
        } else {
            result.unwrap();
            let live = access.lock().await.clone().unwrap().client_slot().load();
            assert_eq!(live.journal_identity().client_cert_sha256, binding);
            assert!(live.gate_open());
            assert!(slot.lock().await.has_live_task_for_test());
            assert_eq!(sync.lock().unwrap().pairing.phase, PairingPhase::Paired);
            assert!(sync.lock().unwrap().pairing.setup_browser_ready);
            assert_eq!(
                read_answer(&answer_path(&cfg.state_path))
                    .unwrap()
                    .unwrap()
                    .confirmed,
                binding
            );
        }
        slot.lock().await.stop().await;
        if let Some(access) = access.lock().await.take() {
            access.retire();
        }
        tokio::time::timeout(Duration::from_secs(5), server)
            .await
            .unwrap()
            .unwrap();
        assert!(!admission.load(Ordering::Acquire));
    }
}

#[tokio::test]
async fn native_saved_activation_without_answer_resumes_held_for_finish() {
    let dir = TempDir::new("native-no-grandfather");
    let (cert, _) = self_signed();
    let mut credential = direct_credential(spl_core::ca::sha256(cert.as_ref())[..16].to_vec(), 1);
    credential.instance_id = "f30ed159-ef46-8e9c-913f-e49f0fe7d201".into();
    let binding = JournalIdentity::from_credential(&credential).client_cert_sha256;
    let paired = PairedState {
        credential: Some(credential),
        setup_activation: Some(pl_transport_win::credential::SetupActivation {
            handoff_id: "11111111-1111-4111-8111-111111111111".into(),
            binding: binding.clone(),
        }),
        ..Default::default()
    };
    let cfg = SyncConfig {
        device_label: "native-restart".into(),
        period_secs: 300,
        state_path: dir.path().join("pairing.json"),
        segments_root: dir.path().join("segments"),
        local_offset: Arc::new(UtcOffset),
        journal_version: Arc::new(JournalVersionController::new(
            dir.path().join("journal-version.json"),
        )),
        on_new_confirmation: Arc::new(|| {}),
        facts_fn: Arc::new(pl_transport_win::RawDeviceFacts::default),
        confirmation: Arc::new(Mutex::new(String::new())),
        tombstone: Arc::new(Mutex::new(None)),
        liveness: Default::default(),
        transfer_activity: Default::default(),
        #[cfg(feature = "awaiting-hold")]
        awaiting_hold: None,
    };
    paired.save(&cfg.state_path).unwrap();
    assert!(!answer_path(&cfg.state_path).exists());
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let mut slot = UploaderSlot::new();
    let access = pl_transport_win::service::launch_resume(&cfg, &sync, &mut slot)
        .await
        .unwrap();
    assert!(!access.client_slot().load().gate_open());
    assert!(cfg.confirmation.lock().unwrap().is_empty());
    assert!(read_answer(&answer_path(&cfg.state_path))
        .unwrap()
        .unwrap()
        .confirmed
        .is_empty());
    tokio::time::timeout(Duration::from_secs(5), async {
        while sync.lock().unwrap().pairing.phase != PairingPhase::AwaitingConfirmation {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert!(sync.lock().unwrap().pairing.finish_connecting);
    assert!(!sync.lock().unwrap().pairing.setup_browser_ready);
    slot.stop().await;
    access.retire();
}

/// Gate-open notification survives `ClientSlot::replace_from_incumbent` and
/// wakes both `upload_loop` and `check_loop` with zero permit stealing.
#[tokio::test]
async fn gate_open_after_client_slot_rebuild_wakes_both_upload_and_check_loops() {
    let (cert, key) = self_signed();
    let pin = spl_core::ca::sha256(cert.as_ref())[..16].to_vec();
    let acceptor = TlsAcceptor::from(Arc::new(server_config(cert, key)));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();

    let ingest_hits = Arc::new(AtomicUsize::new(0));
    let status_hits = Arc::new(AtomicUsize::new(0));
    let ingest_hits_srv = Arc::clone(&ingest_hits);
    let status_hits_srv = Arc::clone(&status_hits);

    let server = tokio::spawn(async move {
        while let Ok((tcp, _)) = listener.accept().await {
            let acceptor = acceptor.clone();
            let ingest_hits = Arc::clone(&ingest_hits_srv);
            let status_hits = Arc::clone(&status_hits_srv);
            tokio::spawn(async move {
                let Ok(mut tls) = acceptor.accept(tcp).await else {
                    return;
                };
                let (stream_id, raw_req) = read_framed_request(&mut tls).await;
                let req_head = String::from_utf8_lossy(&raw_req);
                if req_head.contains("/ingest") {
                    ingest_hits.fetch_add(1, Ordering::SeqCst);
                    // Drop without answering so upload_loop does not call note_heard()
                    // and suppress check_loop's immediate check.
                } else if req_head.contains("/status") {
                    status_hits.fetch_add(1, Ordering::SeqCst);
                    let body = b"{\"status\":\"ok\",\"version\":\"2.0.0\"}";
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
                        body.len()
                    );
                    let mut raw = resp.into_bytes();
                    raw.extend_from_slice(body);
                    write_response(&mut tls, stream_id, raw).await;
                }
            });
        }
    });

    let dir = TempDir::new("gate-rebuild");
    let seg_root = dir.path().join("segments");
    let seg_dir = seg_root.join("5666667");
    std::fs::create_dir_all(&seg_dir).unwrap();
    std::fs::write(seg_dir.join("audio.flac"), b"gate-wake-bytes").unwrap();

    let cred = direct_credential(pin, port);
    let gate = Arc::new(AtomicBool::new(false));
    let client = Arc::new(ObserverClient::new(cred.clone(), Arc::clone(&gate)).unwrap());
    let cas = client.current_cas_key().unwrap();
    let slot = pl_transport_win::client::ClientSlot::new(client);
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let liveness = Arc::new(pl_transport_win::Liveness::default());
    liveness.set_cadence(15);
    let jv = Arc::new(JournalVersionController::new(dir.path().join("jv.json")));
    let jv_token = jv.begin_session(&cred, &sync);
    let coord = Arc::new(
        UploadCoordinator::new_with_slot(
            slot.clone(),
            Box::new(LocalSealedStore::new(&seg_root, 300)),
            Arc::clone(&sync),
            300,
            Arc::new(UtcOffset),
            jv,
            None,
            jv_token,
            None,
            Arc::new(Mutex::new(String::new())),
            Arc::new(Mutex::new(None)),
        )
        .with_liveness(liveness),
    );
    let (cancel_tx, cancel_rx) = tokio::sync::watch::channel(pl_transport_win::SlotExit::Run);
    let wake = Arc::new(tokio::sync::Notify::new());
    let task = tokio::spawn({
        let coord = Arc::clone(&coord);
        let wake = Arc::clone(&wake);
        async move { coord.run(cancel_rx, wake).await }
    });

    // Wait past CHECK_INITIAL_DELAY (1 s) while !gate_open so check_loop parks on gate_notify.
    tokio::time::sleep(Duration::from_millis(1200)).await;
    assert_eq!(ingest_hits.load(Ordering::SeqCst), 0);
    assert_eq!(status_hits.load(Ordering::SeqCst), 0);

    // Replace the client via ClientSlot::replace_from_incumbent while check_loop is parked,
    // then open the gate on the replacement client + wake upload_loop.
    assert!(slot
        .replace_from_incumbent(
            cred,
            cas,
            pl_transport_win::client::RelayEligibility::Preserve,
        )
        .is_ok());
    slot.load().open_gate();
    wake.notify_one();

    tokio::time::timeout(Duration::from_secs(5), async {
        while ingest_hits.load(Ordering::SeqCst) == 0 || status_hits.load(Ordering::SeqCst) == 0 {
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .expect("both upload_loop (ingest) and check_loop (/status) must wake promptly after rebuild + open_gate");

    let _ = cancel_tx.send(pl_transport_win::SlotExit::Shutdown);
    task.await.unwrap();
    server.abort();
}

/// While upload_loop is parked in 300 s idle sleep on an empty store, a CA-pin
/// mismatch observed by check_loop populates `SyncSnapshot.unknown_journals` immediately
/// without waking `upload_loop`.
#[tokio::test]
async fn idle_check_loop_publishes_unknown_journals_while_upload_loop_parked() {
    struct CountingSealedStore {
        inner: LocalSealedStore,
        scans: Arc<AtomicUsize>,
    }

    impl SealedStore for CountingSealedStore {
        fn scan(&self) -> std::io::Result<Vec<pl_transport_win::sealed::SealedSegment>> {
            self.scans.fetch_add(1, Ordering::SeqCst);
            self.inner.scan()
        }
        fn confirmed(&self) -> std::io::Result<Vec<pl_transport_win::sealed::SealedSegment>> {
            self.scans.fetch_add(1, Ordering::SeqCst);
            self.inner.confirmed()
        }
        fn scan_all(
            &self,
        ) -> std::io::Result<(
            Vec<pl_transport_win::sealed::SealedSegment>,
            Vec<pl_transport_win::sealed::SealedSegment>,
        )> {
            self.scans.fetch_add(1, Ordering::SeqCst);
            self.inner.scan_all()
        }
        fn read_file(&self, index: u64, name: &str) -> std::io::Result<Vec<u8>> {
            self.inner.read_file(index, name)
        }
        fn remove(&self, index: u64) -> std::io::Result<()> {
            self.inner.remove(index)
        }
        fn quarantine(&self, index: u64, refused_by: &str) -> std::io::Result<()> {
            self.inner.quarantine(index, refused_by)
        }
        fn release_refused(&self, journal: &str) -> std::io::Result<u64> {
            self.inner.release_refused(journal)
        }
        fn mark_confirmed(&self, index: u64) -> std::io::Result<()> {
            self.inner.mark_confirmed(index)
        }
        fn list_entries(
            &self,
            index: u64,
        ) -> std::io::Result<Vec<pl_transport_win::sealed::DirEntryFact>> {
            self.inner.list_entries(index)
        }
        fn remove_entry(&self, index: u64, name: &str) -> std::io::Result<()> {
            self.inner.remove_entry(index, name)
        }
        fn remove_dir(&self, index: u64) -> std::io::Result<()> {
            self.inner.remove_dir(index)
        }
        fn read_ack(
            &self,
            index: u64,
        ) -> std::io::Result<Option<pl_transport_win::ack::UploadAck>> {
            self.inner.read_ack(index)
        }
        fn write_ack(
            &self,
            index: u64,
            ack: &pl_transport_win::ack::UploadAck,
        ) -> std::io::Result<()> {
            self.inner.write_ack(index, ack)
        }
        fn modified(&self, index: u64, name: &str) -> std::io::Result<std::time::SystemTime> {
            self.inner.modified(index, name)
        }
        fn quarantined_media_dirs(&self) -> std::io::Result<u64> {
            self.inner.quarantined_media_dirs()
        }
    }

    let expected_key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).unwrap();
    let expected_params = rcgen::CertificateParams::new(vec!["spl.local".to_string()]).unwrap();
    let expected_cert = expected_params.self_signed(&expected_key).unwrap();
    let expected_pin = spl_core::ca::sha256(expected_cert.der().as_ref())[..16].to_vec();
    let (wrong_cert, wrong_key) = self_signed();
    let acceptor = TlsAcceptor::from(Arc::new(server_config(wrong_cert, wrong_key)));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();

    let server = tokio::spawn(async move {
        while let Ok((tcp, _)) = listener.accept().await {
            let acceptor = acceptor.clone();
            tokio::spawn(async move {
                let _ = acceptor.accept(tcp).await;
            });
        }
    });

    let dir = TempDir::new("idle-unknown-journals");
    let seg_root = dir.path().join("segments");
    std::fs::create_dir_all(&seg_root).unwrap();

    let mut cred = direct_credential(expected_pin, port);
    cred.ca_chain_pem = vec![expected_cert.pem()];
    let gate = Arc::new(AtomicBool::new(true));
    let client = Arc::new(ObserverClient::new(cred.clone(), gate).unwrap());
    let slot = pl_transport_win::client::ClientSlot::new(client);
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let liveness = Arc::new(pl_transport_win::Liveness::default());
    liveness.set_cadence(15);
    let jv = Arc::new(JournalVersionController::new(dir.path().join("jv.json")));
    let jv_token = jv.begin_session(&cred, &sync);
    let scans = Arc::new(AtomicUsize::new(0));
    let store = CountingSealedStore {
        inner: LocalSealedStore::new(&seg_root, 300),
        scans: Arc::clone(&scans),
    };
    let coord = Arc::new(
        UploadCoordinator::new_with_slot(
            slot,
            Box::new(store),
            Arc::clone(&sync),
            300,
            Arc::new(UtcOffset),
            jv,
            None,
            jv_token,
            None,
            Arc::new(Mutex::new(String::new())),
            Arc::new(Mutex::new(None)),
        )
        .with_liveness(liveness),
    );
    let (cancel_tx, cancel_rx) = tokio::sync::watch::channel(pl_transport_win::SlotExit::Run);
    let wake = Arc::new(tokio::sync::Notify::new());
    let task = tokio::spawn({
        let coord = Arc::clone(&coord);
        let wake = Arc::clone(&wake);
        async move { coord.run(cancel_rx, wake).await }
    });

    // Force Tick 1 immediately on the empty store so upload_loop parks in 300 s idle sleep.
    tokio::task::yield_now().await;
    wake.notify_one();
    tokio::time::timeout(Duration::from_secs(2), async {
        while scans.load(Ordering::SeqCst) == 0 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    let scans_after_t1 = scans.load(Ordering::SeqCst);

    // check_loop dials at t ~ 1 s and must publish the mismatched journal into unknown_journals
    // without waking upload_loop.
    tokio::time::timeout(Duration::from_secs(4), async {
        loop {
            if !sync.lock().unwrap().unknown_journals.is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("check_loop must publish unknown_journals while upload_loop is parked");
    assert_eq!(
        scans.load(Ordering::SeqCst),
        scans_after_t1,
        "upload_loop must stay parked while check_loop publishes unknown_journals"
    );

    let _ = cancel_tx.send(pl_transport_win::SlotExit::Shutdown);
    task.await.unwrap();
    server.abort();
}
