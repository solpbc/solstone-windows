// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use super::{first_request::receive, *};
use crate::enrollment::traffic::{Owner, Status};
use observer_pl::{
    CAP_COOKIE_NAME, OBSERVER_HANDLE_HEADER, OBSERVER_PROTOCOL_VERSION, PROTOCOL_VERSION_HEADER,
    UPSTREAM_COOKIE_PREFIX,
};
use spl_core::{
    bridge::BridgeNames,
    frame::{Frame, FrameDecoder, FLAG_CLOSE, FLAG_DATA, FLAG_OPEN},
    proof::{Auth, Lookup, Tombstone, Verified},
};
use spl_transport::journal_bridge::{
    start_authenticated, AuthenticatedBridgeConfig, AuthenticatedConnections, CarrierOpener,
};
use std::sync::Arc;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    time::timeout,
};
use tokio_rustls::server::TlsStream;

const LIMIT: Duration = Duration::from_secs(15);
type Peer = TlsStream<TcpStream>;

fn confirmed(root: &Path, data: Direct) -> (Slot, Snapshot) {
    let Session {
        mut slot,
        snapshot,
        identity,
        ..
    } = stage(root, data, Ok(()))
        .session
        .compare()
        .unwrap()
        .approve()
        .unwrap();
    let saved = slot.apply(snapshot, &identity, Action::TrafficOk).unwrap();
    (slot, saved)
}
pub(in crate::enrollment) async fn fixture() -> (tempfile::TempDir, TcpListener, Arc<Owner>) {
    let root = profile();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let mut data = direct(2);
    data.port = listener.local_addr().unwrap().port();
    let (slot, saved) = confirmed(root.path(), data);
    let owner = Arc::new(Owner::new(&slot, &saved).unwrap());
    (root, listener, owner)
}
fn replace(root: &Path) {
    let mut slot = Slot::at(root).unwrap();
    let before = slot.load().unwrap();
    let record = slot.confirmed(&before).unwrap();
    let mut data = direct(3);
    data.ca.clone_from(&record.ca);
    data.identity.jid.clone_from(&record.identity.jid);
    let old = record.identity.clone();
    let empty = slot.apply(before, &old, Action::Revoked).unwrap();
    slot.stage(empty, data).unwrap();
}
fn accept(auth: Auth) -> Vec<u8> {
    let Ok(Verified::Live(live)) = auth.verify(Lookup::Live {
        id: [2; 16],
        dev: &[2; 32],
        mig: &[0; 32],
    }) else {
        panic!()
    };
    live.authorized().to_vec()
}
async fn live(listener: &TcpListener) -> Peer {
    let (mut peer, auth) = receive(listener).await;
    peer.write_all(&accept(auth)).await.unwrap();
    peer.flush().await.unwrap();
    peer
}
async fn revoked(listener: &TcpListener, before: impl FnOnce()) {
    let (mut peer, auth) = receive(listener).await;
    let tomb = Tombstone::derive(&[2; 32], &[0; 32]).unwrap();
    let Ok(Verified::Revoked(frame)) = auth.verify(Lookup::Retired([2; 16], &tomb)) else {
        panic!()
    };
    before();
    peer.write_all(&frame).await.unwrap();
    peer.flush().await.unwrap();
}
async fn closed(mut peer: Peer) {
    let mut buf = [0; 4096];
    let mut decoder = FrameDecoder::new();
    while let Ok(n) = peer.read(&mut buf).await {
        if n == 0 {
            break;
        }
        decoder.feed(&buf[..n]);
        for frame in decoder.drain().unwrap() {
            assert_eq!(frame.flags & FLAG_OPEN, 0);
        }
    }
}
async fn request(conn: &AuthenticatedConnections) -> Vec<u8> {
    let (mut client, server) = tokio::io::duplex(65536);
    conn.serve(server).await.unwrap();
    client
        .write_all(b"GET /check HTTP/1.1\r\nContent-Length: 0\r\n\r\n")
        .await
        .unwrap();
    let mut bytes = Vec::new();
    client.read_to_end(&mut bytes).await.unwrap();
    bytes
}
async fn exchanges(listener: &TcpListener, count: usize) -> Peer {
    let mut peer = live(listener).await;
    let mut buf = [0; 4096];
    let mut decoder = FrameDecoder::new();
    let mut ids = Vec::new();
    while ids.len() < count {
        let n = peer.read(&mut buf).await.unwrap();
        assert_ne!(n, 0);
        decoder.feed(&buf[..n]);
        for frame in decoder.drain().unwrap() {
            if frame.flags & FLAG_OPEN == 0 {
                continue;
            }
            assert!(!ids.contains(&frame.stream_id));
            ids.push(frame.stream_id);
            assert!(frame.payload.starts_with(b"GET /check HTTP/1.1"));
            let headers = String::from_utf8(frame.payload)
                .unwrap()
                .to_ascii_lowercase();
            assert!(headers.contains(&format!(
                "{}: {}",
                PROTOCOL_VERSION_HEADER.to_ascii_lowercase(),
                OBSERVER_PROTOCOL_VERSION
            )));
            let data = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok".to_vec();
            for (flags, payload) in [(FLAG_DATA, data), (FLAG_CLOSE, vec![])] {
                peer.write_all(
                    &Frame::new(frame.stream_id, flags, payload)
                        .encode()
                        .unwrap(),
                )
                .await
                .unwrap();
            }
            peer.flush().await.unwrap();
        }
    }
    peer
}

fn bridge(owner: Arc<Owner>) -> spl_transport::journal_bridge::AuthenticatedBridgeHandle {
    start_authenticated(AuthenticatedBridgeConfig::new(
        owner,
        BridgeNames {
            capability_cookie_name: CAP_COOKIE_NAME.into(),
            upstream_cookie_prefix: UPSTREAM_COOKIE_PREFIX.into(),
            observer_header_name: OBSERVER_HANDLE_HEADER.to_ascii_lowercase(),
            protocol_version_header_name: PROTOCOL_VERSION_HEADER.to_ascii_lowercase(),
        },
    ))
}

#[tokio::test]
async fn live_bridge_reuses_one_proof_and_fences_replacement_on_cached_stream() {
    timeout(LIMIT, async {
        let (root, listener, owner) = fixture().await;
        let headers = owner
            .proxy_headers(&[
                ("Authorization".into(), "untrusted".into()),
                (OBSERVER_HANDLE_HEADER.into(), "untrusted".into()),
                (PROTOCOL_VERSION_HEADER.into(), "untrusted".into()),
                ("X-Solstone-Locale".into(), "fr".into()),
            ])
            .unwrap();
        assert_eq!(
            headers,
            [
                (
                    PROTOCOL_VERSION_HEADER.into(),
                    OBSERVER_PROTOCOL_VERSION.to_string()
                ),
                ("X-Solstone-Locale".into(), "fr".into())
            ]
        );
        let bridge = bridge(owner.clone());
        let conn = bridge.authenticated_connections();
        let (peer, ()) = tokio::join!(exchanges(&listener, 2), async {
            for _ in 0..2 {
                assert!(request(&conn).await.ends_with(b"ok"));
            }
        });
        let opening = tokio::spawn({
            let owner = owner.clone();
            async move { owner.dial_carrier().await }
        });
        let (pending, _) = receive(&listener).await;
        replace(root.path());
        assert!(!request(&conn).await.ends_with(b"ok"));
        assert!(opening.await.unwrap().is_err());
        assert_eq!(owner.status(), Status::Storage);
        tokio::join!(closed(peer), closed(pending));
        assert!(reopen(root.path()).state() == State::Unconfirmed);
        bridge.shutdown_and_wait().await;
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn admission_rechecks_the_record_after_auth_without_a_cached_request() {
    timeout(LIMIT, async {
        let (root, listener, owner) = fixture().await;
        let (first, sibling) = tokio::join!(owner.dial_carrier(), live(&listener));
        let _leg = first.unwrap();
        let (second, peer) = tokio::join!(owner.dial_carrier(), async {
            let (mut peer, auth) = receive(&listener).await;
            replace(root.path());
            peer.write_all(&accept(auth)).await.unwrap();
            peer.flush().await.unwrap();
            peer
        });
        assert!(second.is_err());
        assert_eq!(owner.status(), Status::Storage);
        tokio::join!(closed(sibling), closed(peer));
        assert!(reopen(root.path()).state() == State::Unconfirmed);
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn verified_revocation_closes_every_leg_before_retiring_only_the_same_record() {
    timeout(LIMIT, async {
        for changed in [false, true] {
            let (root, listener, owner) = fixture().await;
            let (first, a) = tokio::join!(owner.dial_carrier(), live(&listener));
            let (second, b) = tokio::join!(owner.dial_carrier(), live(&listener));
            let _legs = (first.unwrap(), second.unwrap());
            let (refused, ()) = tokio::join!(
                owner.dial_carrier(),
                revoked(&listener, || {
                    if changed {
                        replace(root.path())
                    }
                })
            );
            assert!(refused.is_err());
            assert!(owner.dial_carrier().await.is_err());
            tokio::join!(closed(a), closed(b));
            if changed {
                assert_eq!(owner.status(), Status::Storage);
                assert!(reopen(root.path()).state() == State::Unconfirmed);
            } else {
                assert_eq!(owner.status(), Status::Revoked);
                assert!(Slot::at(root.path())
                    .unwrap()
                    .load()
                    .unwrap()
                    .identity()
                    .is_none());
            }
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn lost_post_response_is_not_replayed_and_next_call_reconnects() {
    timeout(LIMIT, async {
        let (_root, listener, owner) = fixture().await;
        let bridge = bridge(owner.clone());
        let conn = bridge.authenticated_connections();
        let (mut client, server) = tokio::io::duplex(65536);
        conn.serve(server).await.unwrap();
        client
            .write_all(b"POST /once HTTP/1.1\r\nContent-Length: 4\r\n\r\nonce")
            .await
            .unwrap();
        let mut peer = live(&listener).await;
        let mut decoder = FrameDecoder::new();
        let mut buf = [0; 1024];
        let mut body = Vec::new();
        let mut opened = false;
        while body.len() < 4 {
            let n = peer.read(&mut buf).await.unwrap();
            assert_ne!(n, 0);
            decoder.feed(&buf[..n]);
            for frame in decoder.drain().unwrap() {
                if frame.flags & FLAG_OPEN != 0 {
                    assert!(!opened && frame.payload.starts_with(b"POST /once HTTP/1.1"));
                    opened = true;
                } else if frame.flags & FLAG_DATA != 0 {
                    body.extend(frame.payload);
                }
            }
        }
        assert!(opened && body == b"once");
        drop(peer);
        let mut response = Vec::new();
        tokio::select! {
            _=listener.accept()=>panic!("unexpected replay"),
            result=client.read_to_end(&mut response)=>{result.unwrap();}
        }
        assert!(!response.starts_with(b"HTTP/1.1 200"));
        let (_peer, reply) = tokio::join!(exchanges(&listener, 1), request(&conn));
        assert!(reply.ends_with(b"ok"));
        assert_eq!(owner.status(), Status::Active);
        bridge.shutdown_and_wait().await;
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn stalled_first_candidate_leaves_time_for_an_independent_proof() {
    timeout(LIMIT, async {
        let root = profile();
        let first = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let mut data = direct(2);
        data.port = first.local_addr().unwrap().port();
        let next = Ipv4Addr::new(127, 0, 0, 2);
        let last = TcpListener::bind((next, data.port)).await.unwrap();
        data.addresses.push(next);
        let (slot, saved) = confirmed(root.path(), data);
        let owner = Owner::new(&slot, &saved).unwrap();
        let dial = owner.dial_carrier();
        let (result, (_held, _last)) = tokio::join!(dial, async {
            let held = first.accept().await.unwrap();
            (held, live(&last).await)
        });
        assert!(result.is_ok() && owner.is_current());
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn busy_revocation_fences_without_reporting_a_successful_removal() {
    timeout(LIMIT, async {
        let (root, listener, owner) = fixture().await;
        let mut held = None;
        let (result, ()) = tokio::join!(
            owner.dial_carrier(),
            revoked(&listener, || {
                let file = std::fs::File::options()
                    .read(true)
                    .write(true)
                    .open(
                        root.path()
                            .join(crate::credential::PAIRED_STATE_FILE_NAME)
                            .with_extension("writer.lock"),
                    )
                    .unwrap();
                file.try_lock().unwrap();
                held = Some(file);
            })
        );
        drop(held);
        assert!(result.is_err());
        assert_eq!(owner.status(), Status::Storage);
        assert!(owner.dial_carrier().await.is_err());
        assert!(reopen(root.path()).state() == State::Confirmed);
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn superseded_or_repainted_admission_cannot_yield_an_owner() {
    let root = profile();
    let (slot, saved) = confirmed(root.path(), direct(2));
    let mut setup = setup::Setup::default();
    let previous = setup.present(&slot, saved, true).unwrap();
    setup.present(&slot, slot.load().unwrap(), false).unwrap();
    assert!(setup
        .take_owner(&previous.binding, || {})
        .unwrap()
        .is_none());
    let stale = setup.present(&slot, slot.load().unwrap(), true).unwrap();
    replace(root.path());
    assert!(matches!(
        setup.take_owner(&stale.binding, || {}),
        Err(Error::Storage)
    ));
    assert!(setup.take_owner(&stale.binding, || {}).unwrap().is_none());
}

async fn app_reply(peer: &mut Peer, response: &[u8]) {
    let mut buf = [0; 4096];
    let mut decoder = FrameDecoder::new();
    loop {
        let n = peer.read(&mut buf).await.unwrap();
        assert_ne!(n, 0);
        decoder.feed(&buf[..n]);
        for frame in decoder.drain().unwrap() {
            if frame.flags & FLAG_OPEN == 0 {
                continue;
            }
            let headers = std::str::from_utf8(&frame.payload)
                .unwrap()
                .to_ascii_lowercase();
            assert!(headers.starts_with("get /app/network/api/clients/self http/1.1"));
            assert_eq!(headers.matches("x-solstone-protocol-version: 3").count(), 1);
            if response.is_empty() {
                return;
            }
            for (flags, payload) in [(FLAG_DATA, response.to_vec()), (FLAG_CLOSE, vec![])] {
                peer.write_all(
                    &Frame::new(frame.stream_id, flags, payload)
                        .encode()
                        .unwrap(),
                )
                .await
                .unwrap();
            }
            peer.flush().await.unwrap();
            return;
        }
    }
}

#[tokio::test]
async fn ordinary_traffic_reuses_after_403_and_lost_response_is_not_contact() {
    timeout(LIMIT, async {
        let (root, listener, owner) = fixture().await;
        let client =
            crate::ObserverClient::from_admission(Arc::into_inner(owner).unwrap()).unwrap();
        assert!(client.credential().client_key_pem.is_empty());
        assert!(client.credential().endpoints.is_empty());
        assert!(client.transport_client().is_none());
        assert!(client.get_relay_access().await.is_err());
        assert!(client.get_local_endpoints().await.is_err());
        tokio::join!(
            async {
                let mut peer = live(&listener).await;
                app_reply(
                    &mut peer,
                    b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n",
                )
                .await;
                app_reply(&mut peer, b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok").await;
                app_reply(&mut peer, b"").await;
            },
            async {
                assert_eq!(client.get_clients_self().await.unwrap().status, 403);
                assert_eq!(client.get_clients_self().await.unwrap().body, b"ok");
                assert!(client.get_clients_self().await.is_err());
            }
        );
        assert!(client.gate_open());
        let (result, ()) = tokio::join!(client.get_clients_self(), revoked(&listener, || {}));
        assert!(result.is_err());
        assert!(!client.gate_open());
        assert!(Slot::at(root.path())
            .unwrap()
            .load()
            .unwrap()
            .identity()
            .is_none());
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn interrupted_first_confirmation_resets_once_then_reopens_the_same_profile() {
    use crate::{
        credential::{self, ActivePairingState},
        device_notices, journal_origin,
    };
    let root = profile();
    let path = root.path().join(credential::PAIRED_STATE_FILE_NAME);
    let (slot, saved) = confirmed(root.path(), direct(2));
    let initial = saved.revision().unwrap();
    // Crash between TrafficOk and the app handoff, then fresh admission.
    drop((slot, saved));
    let reopen = || Slot::at(root.path()).unwrap();
    let mut resets = 0;
    let mut ui = setup::Setup::default();
    let slot = reopen();
    let p = ui.present(&slot, slot.load().unwrap(), true).unwrap();
    let owner = ui.take_owner(&p.binding, || resets += 1).unwrap().unwrap();
    assert!(owner.is_current());
    let next = reopen().load().unwrap().revision().unwrap();
    assert_ne!(initial, next);
    assert!(reopen().finish_sources(initial, || panic!()).is_err());
    let (view, _) = owner.public_identity().unwrap();
    let id = crate::ack::JournalIdentity::from_credential(&view);
    let binding = &id.client_cert_sha256;
    assert!(
        matches!(credential::read_active_pairing_state(&path),Ok(ActivePairingState::Paired(found)) if &found == binding)
    );
    let pending = serde_json::json!({"v":1,"binding_hash":spl_core::ca::sha256_hex(binding.as_bytes()),"events":[{"id":"pending"}]}).to_string();
    assert!(device_notices::store(&path, binding, Some(&pending)).unwrap());
    let origin = journal_origin::prepare_for_open(&path, binding, &id.instance_id)
        .unwrap()
        .unwrap();
    assert!(journal_origin::record_port(&path, binding, &id.instance_id, 21000).unwrap());
    owner.retire();
    let slot = reopen();
    let p = ui.present(&slot, slot.load().unwrap(), true).unwrap();
    let owner = ui.take_owner(&p.binding, || resets += 1).unwrap().unwrap();
    assert!(owner.is_current());
    assert_eq!(resets, 1);
    assert_eq!(reopen().load().unwrap().revision(), Some(next));
    journal_origin::reconcile_keyed(&path).unwrap();
    device_notices::reconcile_with_paired_state(&path, Some(binding)).unwrap();
    assert_eq!(device_notices::read(&path).as_ref(), Some(&pending));
    let reused = journal_origin::prepare_for_open(&path, binding, &id.instance_id)
        .unwrap()
        .unwrap();
    assert_eq!(reused.profile_name, origin.profile_name);
    assert_eq!(reused.preferred_port, Some(21000));

    replace(root.path());
    assert!(!owner.is_current());
    assert!(!device_notices::store(&path, binding, None).unwrap());
    assert!(!journal_origin::record_port(&path, binding, &id.instance_id, 21001).unwrap());
    journal_origin::reconcile_keyed(&path).unwrap();
    assert!(journal_origin::is_pending_removal(
        &path,
        &origin.profile_name
    ));
}

#[tokio::test]
async fn hot_path_checks_avoid_unseals_and_sibling_openers_fence_replacement() {
    use crate::credential::keyed::slot::{
        generation,
        tests::{READS, UNSEALS},
    };
    let (root, listener, owner) = fixture().await;
    let client =
        Arc::new(crate::ObserverClient::from_admission(Arc::into_inner(owner).unwrap()).unwrap());

    let r0 = READS.get();
    let u0 = UNSEALS.get();
    for _ in 0..50 {
        assert!(client.gate_open());
    }
    assert_eq!(READS.get(), r0, "gate_open must not read disk");
    assert_eq!(UNSEALS.get(), u0, "gate_open must not unseal");

    // Verify owner.dial_carrier runs load/check off this single-threaded worker.
    let (leg, _peer) = tokio::join!(client.open_carrier(None), live(&listener));
    assert!(leg.is_ok());
    assert_eq!(READS.get(), r0, "dial must offload reads to spawn_blocking");
    assert_eq!(
        UNSEALS.get(),
        u0,
        "dial must offload unseals to spawn_blocking"
    );

    // Owner::proxy_headers itself and all three sibling CarrierOpener impls
    // stay active before replacement and reject with 0 unseals after an
    // in-process Slot::publish.
    {
        let (owner_root, _owner_listener, direct_owner) = fixture().await;
        let g_before = direct_owner.seen_generation();
        let u_before = UNSEALS.get();
        let r_before = READS.get();
        for _ in 0..100 {
            assert!(direct_owner.proxy_headers(&[]).is_ok());
        }
        let g_after = generation();
        assert_eq!(UNSEALS.get(), u_before);
        assert!(READS.get() - r_before <= (g_after - g_before) as usize);

        replace(owner_root.path());
        let u_fence = UNSEALS.get();
        assert!(direct_owner.proxy_headers(&[]).is_err());
        assert_eq!(UNSEALS.get(), u_fence, "fencing must not unseal");
        assert_eq!(direct_owner.status(), Status::Storage);
    }

    for opener in [
        crate::journal_bridge::check_proxy_headers_for_test,
        crate::export_download::check_proxy_headers_for_test,
        crate::streamed_request::check_proxy_headers_for_test,
    ] {
        let (case_root, _case_listener, case_owner) = fixture().await;
        let g_before = case_owner.seen_generation();
        let case_client = Arc::new(
            crate::ObserverClient::from_admission(Arc::into_inner(case_owner).unwrap()).unwrap(),
        );
        let u_before = UNSEALS.get();
        let r_before = READS.get();
        for _ in 0..100 {
            assert!(opener(Arc::clone(&case_client)).is_ok());
        }
        let g_after = generation();
        assert_eq!(UNSEALS.get(), u_before);
        assert!(READS.get() - r_before <= (g_after - g_before) as usize);

        replace(case_root.path());
        let u_fence = UNSEALS.get();
        assert!(opener(Arc::clone(&case_client)).is_err());
        assert_eq!(UNSEALS.get(), u_fence, "fencing must not unseal");
        assert_eq!(case_client.keyed_status(), Some(Status::Storage));
    }

    // public_identity is cached (0 reads/unseals) and returns None after retire.
    let (_r2, _l2, owner2) = fixture().await;
    let r2 = READS.get();
    let u2 = UNSEALS.get();
    assert!(owner2.public_identity().is_some());
    assert_eq!(READS.get(), r2);
    assert_eq!(UNSEALS.get(), u2);
    owner2.retire();
    assert!(owner2.public_identity().is_none());
    drop(root);
}

#[tokio::test]
async fn transient_writer_lock_contention_keeps_owner_active_and_stops_candidate_loop() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let lock_writer = |root: &Path| {
        let file = std::fs::File::options()
            .read(true)
            .write(true)
            .open(
                root.join(crate::credential::PAIRED_STATE_FILE_NAME)
                    .with_extension("writer.lock"),
            )
            .unwrap();
        file.try_lock().unwrap();
        file
    };

    timeout(LIMIT, async {
        let root = profile();
        let first = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let mut data = direct(2);
        data.port = first.local_addr().unwrap().port();
        let second_ip = Ipv4Addr::new(127, 0, 0, 2);
        let second = TcpListener::bind((second_ip, data.port)).await.unwrap();
        data.addresses.push(second_ip);
        let (slot, saved) = confirmed(root.path(), data);
        let mut owner = Owner::new(&slot, &saved).unwrap();
        let dirty = Arc::new(AtomicBool::new(false));
        let wake = Arc::new(tokio::sync::Notify::new());
        owner.notify_changes(Arc::clone(&dirty), wake);

        // 1. Contention before load_proof leaves owner Active and clean.
        let held = lock_writer(root.path());
        assert!(owner.dial_carrier().await.is_err());
        drop(held);
        assert_eq!(owner.status(), Status::Active);
        assert!(!dirty.load(Ordering::Acquire));

        // 2. Contention during confirm stops without dialing candidate 2.
        let mut held_confirm = None;
        let (res, _peer) = tokio::join!(owner.dial_carrier(), async {
            let (mut peer, auth) = receive(&first).await;
            held_confirm = Some(lock_writer(root.path()));
            peer.write_all(&accept(auth)).await.unwrap();
            peer.flush().await.unwrap();
            peer
        });
        drop(held_confirm);
        assert!(res.is_err());
        assert_eq!(owner.status(), Status::Active);
        assert!(!dirty.load(Ordering::Acquire));
        assert!(
            timeout(Duration::from_millis(100), second.accept())
                .await
                .is_err(),
            "busy confirm must not dial candidate 2"
        );

        // 3. Once the lock is released, the next dial succeeds.
        let (ok, _peer) = tokio::join!(owner.dial_carrier(), live(&first));
        assert!(ok.is_ok());
        assert_eq!(owner.status(), Status::Active);
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn another_process_mutation_fences_live_owner_on_next_stream() {
    const CHILD_ROOT: &str = "SOLSTONE_TEST_WATCH_ROOT";
    const CHILD_MODE: &str = "SOLSTONE_TEST_WATCH_MODE";
    if let (Some(root), Some(mode)) = (std::env::var_os(CHILD_ROOT), std::env::var(CHILD_MODE).ok())
    {
        use std::io::Write as _;
        let root = std::path::PathBuf::from(root);
        assert!(root.join("watch-test").is_file());
        let pairing = root.join(crate::credential::PAIRED_STATE_FILE_NAME);
        match mode.as_str() {
            "replace" => replace(&root),
            "delete" => std::fs::remove_file(&pairing).unwrap(),
            "same_len_overwrite" => {
                let mut bytes = std::fs::read(&pairing).unwrap();
                let last = bytes.last_mut().unwrap();
                *last ^= 0xff;
                let mut file = std::fs::File::options().write(true).open(&pairing).unwrap();
                file.write_all(&bytes).unwrap();
                file.flush().unwrap();
                #[cfg(unix)]
                file.set_modified(std::time::UNIX_EPOCH + Duration::from_secs(1_700_000_000))
                    .unwrap();
                drop(file);
            }
            "refused_sidecar" => {
                std::fs::write(crate::credential::refused_pairing_path(&pairing), b"{}").unwrap();
            }
            "recovery_sidecar" => {
                std::fs::write(
                    crate::credential::key_recovery_evidence_path(&pairing),
                    b"rec",
                )
                .unwrap();
            }
            #[cfg(windows)]
            "same_bytes_default_acl" => {
                let bytes = std::fs::read(&pairing).unwrap();
                let sibling = root.join("pairing.default-acl.tmp");
                std::fs::write(&sibling, &bytes).unwrap();
                std::fs::rename(&sibling, &pairing).unwrap();
            }
            #[cfg(windows)]
            "same_bytes_hard_link" => {
                let alias = root.join("pairing.alias");
                std::fs::hard_link(&pairing, &alias).unwrap();
            }
            other => panic!("unexpected mode: {other}"),
        }
        return;
    }

    use crate::credential::keyed::slot::tests::{READS, UNSEALS};
    let modes: &[&str] = &[
        "replace",
        "delete",
        "same_len_overwrite",
        "refused_sidecar",
        "recovery_sidecar",
        #[cfg(windows)]
        "same_bytes_default_acl",
        #[cfg(windows)]
        "same_bytes_hard_link",
    ];

    for &mode in modes {
        let (root, listener, owner) = fixture().await;
        std::fs::write(root.path().join("watch-test"), []).unwrap();
        let handle = bridge(Arc::clone(&owner));
        let conns = handle.authenticated_connections();
        // Establish one live cached mux carrier before external mutation.
        let (peer, ()) = timeout(LIMIT, async {
            tokio::join!(exchanges(&listener, 1), async {
                assert!(
                    request(&conns).await.ends_with(b"ok"),
                    "mode={mode}: initial stream must succeed"
                );
            })
        })
        .await
        .unwrap();
        assert!(
            owner.proxy_headers(&[]).is_ok(),
            "mode={mode}: pre-mutation proxy_headers must succeed"
        );

        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "enrollment::tests::persistent::another_process_mutation_fences_live_owner_on_next_stream",
            ])
            .env(CHILD_ROOT, root.path())
            .env(CHILD_MODE, mode)
            .status()
            .unwrap();
        assert!(status.success(), "mode={mode}: child process must succeed");

        let r0 = READS.get();
        let u0 = UNSEALS.get();
        assert!(
            owner.proxy_headers(&[]).is_err(),
            "mode={mode}: post-mutation proxy_headers must fail"
        );
        assert_eq!(
            owner.status(),
            Status::Storage,
            "mode={mode}: owner must transition to Storage"
        );
        assert!(
            READS.get() > r0,
            "mode={mode}: proxy_headers must re-read disk after external mutation"
        );
        assert_eq!(UNSEALS.get(), u0, "mode={mode}: fencing must not unseal");

        // Cached bridge rejects subsequent stream and retires the live peer carrier.
        assert!(
            !timeout(LIMIT, request(&conns))
                .await
                .unwrap()
                .ends_with(b"ok"),
            "mode={mode}: cached carrier must not serve ok after fencing"
        );
        timeout(LIMIT, closed(peer)).await.unwrap();
        handle.shutdown_and_wait().await;
    }
}

#[tokio::test]
async fn failed_watch_falls_back_to_revision_check_and_fences_replacement() {
    use crate::credential::keyed::slot::tests::{READS, UNSEALS};
    let (root, _listener, owner) = fixture().await;
    assert!(owner.proxy_headers(&[]).is_ok());
    owner.force_watch_failed();
    // Remove pairing.json directly without calling Slot::publish (no SLOT_GENERATION bump).
    std::fs::remove_file(root.path().join(crate::credential::PAIRED_STATE_FILE_NAME)).unwrap();
    let r0 = READS.get();
    let u0 = UNSEALS.get();
    assert!(owner.proxy_headers(&[]).is_err());
    assert_eq!(owner.status(), Status::Storage);
    assert!(READS.get() > r0);
    assert_eq!(UNSEALS.get(), u0);
}

#[test]
fn owner_new_rejects_slot_changed_after_snapshot_load() {
    let root = profile();
    let (slot, saved) = confirmed(root.path(), direct(6));
    replace(root.path());
    assert_eq!(Owner::new(&slot, &saved).err(), Some(Error::Storage));
}

#[tokio::test]
async fn resumed_owner_stays_active_offline_connects_and_revokes() {
    let root = profile();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let mut data = direct(2);
    data.port = listener.local_addr().unwrap().port();
    drop(confirmed(root.path(), data));

    let resume_owner = || {
        let mut ui = setup::Setup::default();
        let pairing = ui
            .resume_in(Slot::at(root.path()).unwrap())
            .unwrap()
            .unwrap();
        ui.take_owner(&pairing.binding, || {}).unwrap().unwrap()
    };

    timeout(LIMIT, async {
        let owner = resume_owner();
        // Offline / dropped connection keeps owner Active for later automatic retry.
        let (offline_res, ()) = tokio::join!(owner.dial_carrier(), async {
            drop(listener.accept().await.unwrap());
        });
        assert!(offline_res.is_err());
        assert_eq!(owner.status(), Status::Active);

        // Once reachable, the same resumed owner proves AUTH and connects.
        let (online_res, _peer) = tokio::join!(owner.dial_carrier(), live(&listener));
        assert!(online_res.is_ok());
        assert_eq!(owner.status(), Status::Active);
        owner.retire();

        // A verified revocation on a subsequent dial writes vacancy and reports Revoked.
        let owner2 = resume_owner();
        let (revoked_res, ()) = tokio::join!(owner2.dial_carrier(), revoked(&listener, || {}));
        assert!(revoked_res.is_err());
        assert_eq!(owner2.status(), Status::Revoked);
        assert!(Slot::at(root.path())
            .unwrap()
            .load()
            .unwrap()
            .identity()
            .is_none());
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn verified_revocation_survives_restart_until_repair_but_local_disconnect_stays_unpaired() {
    let (root, listener, owner) = fixture().await;
    let path = root.path().join(crate::credential::PAIRED_STATE_FILE_NAME);
    let slot = || Slot::at(root.path()).unwrap();
    let (result, ()) = timeout(LIMIT, async {
        tokio::join!(owner.dial_carrier(), revoked(&listener, || {}))
    })
    .await
    .unwrap();
    assert!(result.is_err());
    assert_eq!(owner.status(), Status::Revoked);
    drop(owner);

    let mut restarted = setup::Setup::default();
    let ended = restarted.resume_in(slot()).unwrap().unwrap();
    assert_eq!(ended.phase, observer_model::PairingPhase::NotPaired);
    assert_eq!(ended.detail.as_deref(), Some("keyed_ended"));
    assert!(ended.binding.is_empty() && ended.mark.is_none());
    assert!(restarted
        .take_owner(&ended.binding, || panic!())
        .unwrap()
        .is_none());
    assert!(setup::can_start(&path));
    assert!(crate::credential::PairedState::metadata_for_pair(&path)
        .unwrap()
        .is_none());

    drop(confirmed(root.path(), direct(3)));
    let admitted = restarted.resume_in(slot()).unwrap().unwrap();
    assert_eq!(admitted.detail.as_deref(), Some("keyed_connected"));
    let retained = restarted.defer_admission();
    assert!(restarted.disconnect_in(slot(), &retained.binding).unwrap());
    assert_eq!(
        setup::Setup::default().resume_in(slot()).unwrap(),
        Some(observer_model::PairingState::default())
    );
}

#[tokio::test]
async fn offline_admission_recovers_and_disconnect_only_clears_the_displayed_pairing() {
    use crate::enrollment::setup::Setup;
    let root = profile();
    let slot = || Slot::at(root.path()).unwrap();
    let lock = || {
        let lock = std::fs::File::options()
            .read(true)
            .write(true)
            .open(
                root.path()
                    .join(crate::credential::PAIRED_STATE_FILE_NAME)
                    .with_extension("writer.lock"),
            )
            .unwrap();
        lock.try_lock().unwrap();
        lock
    };
    let first = direct(2);
    let mut second = direct(3);
    second.ca.clone_from(&first.ca);
    second.identity.jid.clone_from(&first.identity.jid);
    drop(confirmed(root.path(), first));
    let mut ui = Setup::default();
    let guard = lock();
    assert!(ui.resume_in(slot()).is_err());
    drop(guard);
    let admitted = ui.resume_in(slot()).unwrap().unwrap();
    let guard = lock();
    assert!(ui.take_owner(&admitted.binding, || panic!()).is_err());
    drop(guard);
    assert!(ui
        .take_owner(&admitted.binding, || panic!())
        .unwrap()
        .is_none());
    ui.resume_in(slot()).unwrap().unwrap();
    let retained = ui.defer_admission();
    let answer = ui
        .respond(slot(), &retained.binding, "retry", || {
            panic!("unexpected dial")
        })
        .await
        .unwrap()
        .unwrap();
    let mut resets = 0;
    let owner = ui
        .take_owner(&answer.binding, || resets += 1)
        .unwrap()
        .unwrap();
    assert_eq!(resets, 1);
    assert!(ui
        .take_owner(&answer.binding, || panic!())
        .unwrap()
        .is_none());
    let binding = crate::ack::JournalIdentity::from_credential(&owner.public_identity().unwrap().0)
        .client_cert_sha256;
    assert!(!ui.disconnect_in(slot(), &retained.binding).unwrap());
    assert!(owner.is_current());
    owner.retire();
    let guard = lock();
    assert!(ui.disconnect_in(slot(), &binding).is_err());
    drop(guard);
    assert!(slot().load().unwrap().confirmed().is_ok());
    assert!(ui.disconnect_in(slot(), &binding).unwrap());
    assert!(slot().load().unwrap().identity().is_none());

    drop(confirmed(root.path(), second));
    ui.resume_in(slot()).unwrap().unwrap();
    let retained = ui.defer_admission();
    assert!(!ui.disconnect_in(slot(), &binding).unwrap());
    assert!(slot().load().unwrap().confirmed().is_ok());
    assert!(ui.disconnect_in(slot(), &retained.binding).unwrap());
    assert!(slot().load().unwrap().identity().is_none());
}

#[tokio::test]
async fn missing_handoff_retry_rereads_confirmed_but_never_creates_or_repairs_a_slot() {
    let root = profile();
    let slot = || Slot::at(root.path()).unwrap();
    let path = root.path().join(crate::credential::PAIRED_STATE_FILE_NAME);
    let mut ui = setup::Setup::default();
    drop(confirmed(root.path(), direct(2)));
    assert!(ui
        .take_owner("keyed-missing", || panic!())
        .unwrap()
        .is_none());
    let unavailable = setup::unreadable();
    let original = std::fs::read(&path).unwrap();
    let admission = ui
        .answer_in(slot(), &unavailable, "retry", || panic!("unexpected dial"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(original, std::fs::read(&path).unwrap());
    let owner = ui.take_owner(&admission.binding, || {}).unwrap().unwrap();
    assert!(owner.is_current());
    owner.retire();

    std::fs::remove_file(&path).unwrap();
    assert!(ui
        .answer_in(slot(), &unavailable, "retry", || panic!())
        .await
        .unwrap()
        .is_none());
    assert!(!path.exists());
    std::fs::write(&path, b"damaged").unwrap();
    assert!(ui
        .answer_in(slot(), &unavailable, "retry", || panic!())
        .await
        .is_err());
    assert!(ui
        .take_owner(&admission.binding, || panic!())
        .unwrap()
        .is_none());
    assert_eq!(std::fs::read(&path).unwrap(), b"damaged");
}

#[test]
fn disconnect_retries_verified_vacancy_after_rename_then_can_pair_again() {
    let root = profile();
    let slot = || Slot::at(root.path()).unwrap();
    let mut ui = setup::Setup::default();
    drop(confirmed(root.path(), direct(2)));
    ui.resume_in(slot()).unwrap().unwrap();
    let binding = ui.defer_admission().binding;
    let mut fault = slot();
    fault.fail_after_rename();
    assert!(ui.disconnect_in(fault, &binding).is_err());
    let vacancy = slot().load().unwrap();
    assert!(vacancy.revision().is_some() && vacancy.identity().is_none());
    assert!(ui.disconnect_in(slot(), &binding).unwrap());
    assert_eq!(slot().load().unwrap().revision(), vacancy.revision());
    drop(confirmed(root.path(), direct(3)));
    let new = ui.resume_in(slot()).unwrap().unwrap();
    assert_ne!(new.binding, binding);
    assert!(ui
        .take_owner(&new.binding, || {})
        .unwrap()
        .unwrap()
        .is_current());
}

#[test]
fn disconnect_refuses_replacement_missing_and_unreadable_slots() {
    let root = profile();
    let slot = || Slot::at(root.path()).unwrap();
    let path = root.path().join(crate::credential::PAIRED_STATE_FILE_NAME);
    let mut ui = setup::Setup::default();
    drop(confirmed(root.path(), direct(2)));
    ui.resume_in(slot()).unwrap().unwrap();
    let binding = ui.defer_admission().binding;
    replace(root.path());
    let replacement = std::fs::read(&path).unwrap();
    assert!(ui.disconnect_in(slot(), &binding).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), replacement);
    std::fs::remove_file(&path).unwrap();
    assert!(ui.disconnect_in(slot(), &binding).is_err());
    assert!(!path.exists());
    std::fs::write(&path, b"damaged").unwrap();
    assert!(ui.disconnect_in(slot(), &binding).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"damaged");
}
