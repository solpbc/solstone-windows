// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use super::*;
use crate::credential::keyed::slot::tests::{direct, profile};
use rustls::pki_types::PrivatePkcs8KeyDer;
use std::path::Path;
use std::time::Duration;

fn stage(root: &Path, data: Direct, outcome: Result<(), Failure>) -> Pending {
    let mut slot = Slot::at(root).unwrap();
    let vacant = slot.load().unwrap();
    let saved = slot.stage(vacant, data).unwrap();
    finish(slot, saved, outcome).unwrap()
}

fn reopen(root: &Path) -> Session {
    Session::reopen(Slot::at(root).unwrap()).unwrap().unwrap()
}

fn request() -> Request<'static> {
    Request {
        method: "GET",
        path: "/check",
        headers: &[],
        body: &[],
    }
}

fn deadline() -> Instant {
    Instant::now() + Duration::from_secs(2)
}

#[tokio::test]
async fn interrupted_enrollment_reopens_for_the_same_comparison_without_a_dial() {
    use spl_core::pairlink::v2::encode;
    let listener = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .await
        .unwrap();
    let port = listener.local_addr().unwrap().port();
    let route = Route::Direct {
        addresses: vec![Ipv4Addr::LOCALHOST],
        port,
    };
    for outcome in [Ok(()), Err(Failure::Unavailable), Err(Failure::Uncertain)] {
        let root = profile();
        let mut data = direct(7);
        data.port = port;
        let cid = data.identity.cid;
        let mark = mark_from_jid(&data.identity.jid).unwrap();
        let ack = outcome.is_ok();
        let pending = stage(root.path(), data, outcome);
        assert_eq!(pending.acknowledged, ack);
        assert!(matches!(
            pending.session.request(request(), deadline()).await,
            Err(Error::ApprovalRequired)
        ));
        let invite = encode(&route, [1; 16], &[2; 32]).unwrap();
        let link = parse(invite.expose()).unwrap();
        assert!(matches!(
            begin(Slot::at(root.path()).unwrap(), link, "device", deadline()).await,
            Err(Error::Occupied)
        ));
        let comparison = reopen(root.path()).compare().unwrap();
        assert_eq!(comparison.mark(), &mark);
        drop(comparison);
        let s = reopen(root.path());
        assert_eq!(s.cid(), cid);
        assert!(s.state() == State::Unconfirmed);
        s.compare().unwrap().mismatch().unwrap();
        assert!(Session::reopen(Slot::at(root.path()).unwrap())
            .unwrap()
            .is_none());
    }
    assert!(
        tokio::time::timeout(Duration::from_millis(20), listener.accept())
            .await
            .is_err()
    );
}

#[test]
fn stale_answer_or_commit_cannot_follow_a_replacement_with_the_same_mark() {
    let root = profile();
    let mut next = direct(3);
    let mark = mark_from_jid(&next.identity.jid).unwrap();
    let mut old = direct(2);
    old.ca = next.ca.clone();
    old.identity.jid = next.identity.jid.clone();
    let stale = stage(root.path(), old, Ok(())).session.compare().unwrap();
    assert_eq!(stale.mark(), &mark);
    let slot = Slot::at(root.path()).unwrap();
    let previous = slot.load().unwrap();
    reopen(root.path()).abandon().unwrap();
    next.local = false;
    let s = stage(root.path(), next, Ok(())).session;
    assert!(matches!(stale.approve(), Err(Error::Storage)));
    assert!(matches!(
        finish(slot, previous, Ok(())),
        Err(Error::Storage)
    ));
    assert!(reopen(root.path()).state() == State::Unconfirmed);
    let approved = s.compare().unwrap().approve().unwrap();
    assert!(approved.state() == State::Approved);
    reopen(root.path()).abandon().unwrap();
    assert!(Session::reopen(Slot::at(root.path()).unwrap())
        .unwrap()
        .is_none());
}

#[tokio::test]
async fn abandon_during_a_failed_leg_stops_before_the_next_address() {
    use tokio::net::TcpListener;
    let first = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let port = first.local_addr().unwrap().port();
    let second_ip = Ipv4Addr::new(127, 0, 0, 2);
    let second = TcpListener::bind((second_ip, port)).await.unwrap();
    let root = profile();
    let mut data = direct(2);
    data.addresses.push(second_ip);
    data.port = port;
    let approved = stage(root.path(), data, Ok(()))
        .session
        .compare()
        .unwrap()
        .approve()
        .unwrap();
    let retire = async {
        let (leg, _) = first.accept().await.unwrap();
        reopen(root.path()).abandon().unwrap();
        drop(leg);
    };
    let (result, ()) = tokio::time::timeout(Duration::from_secs(5), async {
        tokio::join!(approved.request(request(), deadline()), retire)
    })
    .await
    .unwrap();
    assert!(matches!(result, Err(Error::Storage)));
    assert!(
        tokio::time::timeout(Duration::from_millis(30), second.accept())
            .await
            .is_err()
    );
    assert!(Session::reopen(Slot::at(root.path()).unwrap())
        .unwrap()
        .is_none());
}

pub(super) mod persistent;

mod first_request {
    use super::*;
    use spl_core::{
        frame::{Frame, FrameDecoder, FLAG_CLOSE, FLAG_DATA, FLAG_OPEN},
        proof::{Auth, Lookup, Refusal, Verified},
    };
    use std::sync::Arc;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };
    use tokio_rustls::{server::TlsStream, TlsAcceptor};

    pub(super) async fn receive(listener: &TcpListener) -> (TlsStream<TcpStream>, Auth) {
        let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P384_SHA384).unwrap();
        let cert = rcgen::CertificateParams::default()
            .self_signed(&key)
            .unwrap();
        let mut config = rustls::ServerConfig::builder_with_provider(Arc::new(
            rustls::crypto::aws_lc_rs::default_provider(),
        ))
        .with_protocol_versions(&[&rustls::version::TLS13])
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(
            vec![cert.der().clone()],
            PrivatePkcs8KeyDer::from(key.serialize_der()).into(),
        )
        .unwrap();
        config.send_tls13_tickets = 0;
        config.alpn_protocols = vec![b"solstone-spl/2".to_vec()];
        let mut tls = TlsAcceptor::from(Arc::new(config))
            .accept(listener.accept().await.unwrap().0)
            .await
            .unwrap();
        let binding = tls
            .get_ref()
            .1
            .export_keying_material([0; 32], b"EXPORTER-Channel-Binding", Some(&[]))
            .unwrap();
        let mut wire = [0; 51];
        tls.read_exact(&mut wire).await.unwrap();
        (tls, Auth::decode(&wire, binding).unwrap())
    }

    #[derive(Clone, Copy)]
    enum Response {
        WriterBusy,
        Forbidden,
        Disconnected,
    }

    async fn serve(listener: &TcpListener, root: &Path, outcome: Response, start: &[u8]) {
        let (mut tls, auth) = receive(listener).await;
        let Ok(Verified::Live(live)) = auth.verify(Lookup::Live {
            id: [2; 16],
            dev: &[2; 32],
            mig: &[0; 32],
        }) else {
            panic!()
        };
        let _writer = matches!(outcome, Response::WriterBusy).then(|| {
            let path = root
                .join(crate::credential::PAIRED_STATE_FILE_NAME)
                .with_extension("writer.lock");
            let file = std::fs::File::options()
                .read(true)
                .write(true)
                .open(path)
                .unwrap();
            file.try_lock().unwrap();
            file
        });
        tls.write_all(&live.authorized()).await.unwrap();
        tls.flush().await.unwrap();
        let mut buf = [0; 1024];
        if matches!(outcome, Response::WriterBusy) {
            match tls.read(&mut buf).await {
                Ok(0) => (),
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::UnexpectedEof | std::io::ErrorKind::ConnectionReset
                    ) => {}
                other => panic!("expected close before application data, got {other:?}"),
            }
            return;
        }
        let mut decoder = FrameDecoder::new();
        let mut opened = None;
        let id = 'request: loop {
            let n = tls.read(&mut buf).await.unwrap();
            assert!(n > 0);
            decoder.feed(&buf[..n]);
            for frame in decoder.drain().unwrap() {
                if frame.flags & FLAG_OPEN != 0 {
                    assert!(opened.replace(frame.stream_id).is_none());
                    assert!(frame.payload.starts_with(start));
                    assert!(reopen(root).state() == State::Confirmed);
                }
                if frame.flags & FLAG_CLOSE != 0 {
                    break 'request opened.unwrap();
                }
            }
        };
        if matches!(outcome, Response::Forbidden) {
            for (flags, payload) in [
                (
                    FLAG_DATA,
                    b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n".as_slice(),
                ),
                (FLAG_CLOSE, &[]),
            ] {
                tls.write_all(&Frame::new(id, flags, payload.to_vec()).encode().unwrap())
                    .await
                    .unwrap();
            }
            tls.flush().await.unwrap();
        }
    }

    #[tokio::test]
    async fn retries_unknown_but_never_replays_after_entering_admission() {
        for outcome in [
            Response::WriterBusy,
            Response::Forbidden,
            Response::Disconnected,
        ] {
            let root = profile();
            let first = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
            let mut data = direct(2);
            data.port = first.local_addr().unwrap().port();
            let second_ip = Ipv4Addr::new(127, 0, 0, 2);
            let last_ip = Ipv4Addr::new(127, 0, 0, 3);
            let second = TcpListener::bind((second_ip, data.port)).await.unwrap();
            let last = TcpListener::bind((last_ip, data.port)).await.unwrap();
            data.addresses.extend([second_ip, last_ip]);
            let approved = stage(root.path(), data, Ok(()))
                .session
                .compare()
                .unwrap()
                .approve()
                .unwrap();
            let respond = async {
                let (mut tls, _) = receive(&first).await;
                tls.write_all(&Refusal::Unknown.encode([1; 32]))
                    .await
                    .unwrap();
                tls.flush().await.unwrap();
                drop(tls);
                serve(&second, root.path(), outcome, b"GET /check HTTP/1.1").await;
            };
            let (result, ()) = tokio::time::timeout(Duration::from_secs(10), async {
                tokio::join!(
                    approved.request(request(), Instant::now() + Duration::from_secs(8)),
                    respond
                )
            })
            .await
            .unwrap();
            let state = reopen(root.path()).state();
            match outcome {
                Response::WriterBusy => {
                    assert!(matches!(result, Err(Error::Storage)));
                    assert!(state == State::Approved);
                }
                Response::Forbidden => {
                    assert!(result.is_ok_and(|reply| reply.status == 403));
                    assert!(state == State::Confirmed);
                }
                Response::Disconnected => {
                    assert!(matches!(result, Err(Error::Uncertain)));
                    assert!(state == State::Confirmed);
                }
            }
            assert!(
                tokio::time::timeout(Duration::from_millis(30), last.accept())
                    .await
                    .is_err()
            );
        }
    }
    #[tokio::test]
    async fn setup_requires_a_current_presentation_and_a_current_slot() {
        use setup::*;
        let mut ui = Setup::default();
        let root = profile();
        let slot = || Slot::at(root.path()).unwrap();
        let path = root.path().join(crate::credential::PAIRED_STATE_FILE_NAME);
        assert!(can_start(&path));
        let mut local = direct(2);
        local.local = true;
        let a = ui.staged(stage(root.path(), local, Ok(()))).unwrap();
        assert!(owns_profile(&path) && !can_start(&path));
        assert_eq!(a.detail.as_deref(), Some("keyed_local"));
        assert!(a.mark.is_some());
        let b = ui
            .respond(slot(), &a.binding, "recompute", || panic!())
            .await
            .unwrap()
            .unwrap();
        assert_ne!(a.binding, b.binding);
        for (binding, action) in [
            (&a.binding, "confirm"),
            (&b.binding, "abandon"),
            (&b.binding, "cancel"),
        ] {
            assert!(ui
                .respond(slot(), binding, action, || panic!())
                .await
                .unwrap()
                .is_none());
        }
        let mut reopened = Setup::default();
        let read = slot();
        let c = reopened
            .present(&read, read.load().unwrap(), false)
            .unwrap();
        assert!(reopened
            .respond(slot(), &b.binding, "confirm", || panic!())
            .await
            .unwrap()
            .is_none());
        let rejected = reopened
            .respond(slot(), &c.binding, "reject", || panic!())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(rejected.detail.as_deref(), Some("keyed_mismatch"));
        assert!(owns_profile(&path) && can_start(&path));
        assert!(crate::handoff::read_active_progress(root.path())
            .unwrap()
            .is_none());
        let _other = stage(root.path(), direct(3), Ok(()));
        assert!(ui
            .respond(slot(), &b.binding, "confirm", || panic!())
            .await
            .unwrap()
            .is_none());
        assert!(reopen(root.path()).state() == State::Unconfirmed);
    }

    #[tokio::test]
    async fn setup_shows_connected_only_for_fresh_admission() {
        tokio::time::timeout(Duration::from_secs(15), check_admission())
            .await
            .unwrap();
    }

    async fn check_admission() {
        use setup::*;
        let root = profile();
        let slot = || Slot::at(root.path()).unwrap();
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let mut data = direct(2);
        data.port = listener.local_addr().unwrap().port();
        let mut ui = Setup::default();
        let a = ui.staged(stage(root.path(), data, Ok(()))).unwrap();
        let disconnect = || async { drop(listener.accept().await.unwrap()) };
        let (answer, ()) = tokio::join!(
            ui.respond(slot(), &a.binding, "confirm", || {
                assert!(reopen(root.path()).state() == State::Approved);
            }),
            disconnect()
        );
        let b = answer.unwrap().unwrap();
        assert_eq!(b.detail.as_deref(), Some("keyed_unfinished"));
        assert!(ui.take_owner(&b.binding, || {}).unwrap().is_none());
        let (answer, ()) = tokio::join!(
            ui.respond(slot(), &b.binding, "retry", || {}),
            serve(
                &listener,
                root.path(),
                Response::Forbidden,
                b"GET /app/link/local-endpoints HTTP/1.1"
            )
        );
        let paired = answer.unwrap().unwrap();
        assert_eq!(paired.detail.as_deref(), Some("keyed_connected"));
        assert!(ui.take_owner(&b.binding, || {}).unwrap().is_none());
        let owner = ui.take_owner(&paired.binding, || {}).unwrap().unwrap();
        assert!(owner.is_current());
        assert!(ui.take_owner(&paired.binding, || {}).unwrap().is_none());
        owner.retire();
        let read = slot();
        let c = ui.present(&read, read.load().unwrap(), false).unwrap();
        assert_eq!(c.detail.as_deref(), Some("keyed_retained"));
        assert!(ui.take_owner(&c.binding, || {}).unwrap().is_none());
        assert!(ui
            .respond(slot(), &c.binding, "abandon", || panic!())
            .await
            .unwrap()
            .is_none());
        let paired = ui
            .respond(slot(), &c.binding, "retry", || panic!("unexpected dial"))
            .await
            .unwrap()
            .unwrap();
        let owner = ui
            .take_owner(&paired.binding, || panic!("duplicate source reset"))
            .unwrap()
            .unwrap();
        assert!(owner.is_current());
    }

    #[tokio::test]
    async fn begin_and_request_split_deadline_past_stalled_first_candidate() {
        use spl_core::pairlink::v2::encode;

        // 1. begin(): first listener accepts and stalls; second must be reached.
        let root = profile();
        let first = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let port = first.local_addr().unwrap().port();
        let second_ip = Ipv4Addr::new(127, 0, 0, 2);
        let second = TcpListener::bind((second_ip, port)).await.unwrap();
        let route = Route::Direct {
            addresses: vec![Ipv4Addr::LOCALHOST, second_ip],
            port,
        };
        let invite = encode(&route, [1; 16], &[2; 32]).unwrap();
        let link = parse(invite.expose()).unwrap();
        let (begin_res, reached_second) = tokio::time::timeout(Duration::from_secs(6), async {
            tokio::join!(
                begin(
                    Slot::at(root.path()).unwrap(),
                    link,
                    "device",
                    Instant::now() + Duration::from_secs(2),
                ),
                async {
                    let _stalled = first.accept().await.unwrap();
                    second.accept().await.is_ok()
                }
            )
        })
        .await
        .unwrap();
        assert!(reached_second, "begin must reach candidate 2 after stall");
        assert!(matches!(begin_res, Err(Error::Unavailable)));

        // 2. Session::request(): first listener stalls; second answers 403 and succeeds.
        let root = profile();
        let first = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let mut data = direct(2);
        data.port = first.local_addr().unwrap().port();
        let second = TcpListener::bind((second_ip, data.port)).await.unwrap();
        data.addresses.push(second_ip);
        let approved = stage(root.path(), data, Ok(()))
            .session
            .compare()
            .unwrap()
            .approve()
            .unwrap();
        let (req_res, ()) = tokio::time::timeout(Duration::from_secs(8), async {
            tokio::join!(
                approved.request(request(), Instant::now() + Duration::from_secs(3)),
                async {
                    let _stalled = first.accept().await.unwrap();
                    serve(
                        &second,
                        root.path(),
                        Response::Forbidden,
                        b"GET /check HTTP/1.1",
                    )
                    .await;
                }
            )
        })
        .await
        .unwrap();
        assert_eq!(req_res.unwrap().status, 403);
    }

    fn relay_bundle_bytes(jid: &str, origin: &str, jti: &str, exp: u64) -> Vec<u8> {
        use base64::{engine::general_purpose::URL_SAFE_NO_PAD as enc, Engine};
        let header = serde_json::json!({"alg":"EdDSA","typ":"JWT","kid":jti});
        let claims = serde_json::json!({
            "ver": 2,
            "scope": "session.dial",
            "iss": "relay.example",
            "sub": format!("instance:{jid}"),
            "instance_id": jid,
            "aud": "spl-relay",
            "iat": 1,
            "exp": exp,
            "jti": jti,
        });
        let token = format!(
            "{}.{}.{}",
            enc.encode(header.to_string()),
            enc.encode(claims.to_string()),
            enc.encode([0u8; 64])
        );
        let mut bundle = vec![2];
        for value in [origin, &token] {
            bundle.extend((value.len() as u16).to_be_bytes());
            bundle.extend(value.as_bytes());
        }
        bundle.extend(exp.to_be_bytes());
        bundle
    }

    #[test]
    fn stager_reuses_preencoded_relay_bundle_and_rejects_mismatches() {
        use spl_core::{generation::Parents, pairlink::v2::Access};
        let csr = spl_transport::credential::generate_p256_csr("device").unwrap();
        let origin = "https://relay.example";
        let relay_route = Route::Relay(origin.to_owned());
        let direct_route = Route::Direct {
            addresses: vec![Ipv4Addr::LOCALHOST],
            port: 64321,
        };
        let sample = direct(7);
        let wire_passed = relay_bundle_bytes(
            &sample.identity.jid,
            origin,
            "11111111-1111-7000-8000-000000000001",
            4_000_000_000,
        );
        let wire_other = relay_bundle_bytes(
            &sample.identity.jid,
            origin,
            "22222222-2222-7000-8000-000000000002",
            4_000_000_120,
        );
        assert_ne!(wire_passed, wire_other);

        let make_unconfirmed = |with_relay: bool| keyed::Unconfirmed {
            jid: sample.identity.jid.clone(),
            id: sample.identity.handle,
            ca: sample.ca.clone(),
            leaf: sample.leaf.clone(),
            parents: Parents {
                dev: sample.device,
                mig: [9u8; 32],
            },
            relay: with_relay.then(|| {
                Access::decode(&wire_other, &relay_route, &sample.identity.jid, 0).unwrap()
            }),
        };

        // 1. Mismatched (route, relay_bundle) combinations reject without writing and yield Unavailable.
        for (route, wire, with_relay, local) in [
            (&relay_route, None, true, false),
            (&relay_route, Some(wire_passed.as_slice()), false, false),
            (&relay_route, Some(wire_passed.as_slice()), true, true),
            (&direct_route, Some(wire_passed.as_slice()), false, false),
        ] {
            let root = profile();
            let mut slot = Slot::at(root.path()).unwrap();
            let empty = slot.load().unwrap();
            let mut stager = Stager::new(&mut slot, empty, local);
            assert!(!stager.stage(make_unconfirmed(with_relay), route, &csr, wire));
            assert_eq!(stager.finish().err(), Some(Error::Unavailable));
            assert!(slot.load().unwrap().revision().is_none());
        }

        // 2. Valid Route::Relay reuses the exact passed wire slice (not record.relay / wire_other).
        let root = profile();
        let mut slot = Slot::at(root.path()).unwrap();
        let empty = slot.load().unwrap();
        let mut stager = Stager::new(&mut slot, empty, false);
        assert!(stager.stage(
            make_unconfirmed(true),
            &relay_route,
            &csr,
            Some(&wire_passed),
        ));
        let staged = stager.finish().unwrap();
        let id = staged.identity().unwrap().clone();
        let _ = slot.apply(staged, &id, Action::Approve).unwrap();
        let loaded = slot.load().unwrap();
        let hosted = loaded.proof().unwrap().hosted.expect("hosted route");
        assert_eq!(hosted.origin, origin);
        assert_eq!(hosted.bundle, wire_passed);
        assert_ne!(hosted.bundle, wire_other);

        // 3. Valid Route::Direct stages cleanly and clears local/hosted properly.
        let root = profile();
        let mut slot = Slot::at(root.path()).unwrap();
        let empty = slot.load().unwrap();
        let mut stager = Stager::new(&mut slot, empty, true);
        assert!(stager.stage(make_unconfirmed(false), &direct_route, &csr, None));
        let staged = stager.finish().unwrap();
        assert!(staged.is_local());
        assert_eq!(staged.state(), Some(State::Unconfirmed));
    }

    #[test]
    fn parse_pasted_invitation_accepts_expected_envelopes_and_keeps_draft_spl1_only() {
        use spl_core::pairlink::v2::encode;
        let route = Route::Direct {
            addresses: vec![Ipv4Addr::LOCALHOST],
            port: 5015,
        };
        let frag = encode(&route, [3; 16], &[4; 32]).unwrap();
        let f = frag.expose();
        for good in [
            format!("https://go.solstone.app/p#{f}"),
            format!("HTTPS://GO.SOLSTONE.APP/p#{f}"),
            format!("solstone://pair#{f}"),
            format!("solstone://pair/#{f}"),
            format!("  SoLsToNe://PaIr/#{f}  "),
            f.to_owned(),
        ] {
            assert!(
                parse_pasted_invitation(&good).is_some(),
                "expected acceptance for {good}"
            );
        }
        for bad in [
            format!("solstone://pair#https://go.solstone.app/p#{f}"),
            format!("https://go.solstone.app/p#https://go.solstone.app/p#{f}"),
            format!("https://evil.example/p#{f}"),
            format!("http://go.solstone.app/p#{f}"),
            format!("https://go.solstone.app/p/#{f}"),
            format!("https://go.solstone.app/p?q=1#{f}"),
            format!("https://user@go.solstone.app/p#{f}"),
            format!("https://go.solstone.app:443/p#{f}"),
            format!("solstone://pair:8080#{f}"),
            format!("solstone://pair?q=1#{f}"),
            format!("#{f}"),
        ] {
            assert!(
                parse_pasted_invitation(&bad).is_none(),
                "expected rejection for {bad}"
            );
        }
        assert!(setup::desktop_invitation(&format!("solstone://pair#{f}")));
        assert!(!setup::desktop_invitation(&format!("solstone://other#{f}")));
        assert!(!setup::desktop_invitation(f));
        // Draft normalizer remains SPL/1-only so SPL/2 link secrets are never persisted as drafts.
        assert_eq!(
            crate::pairing::normalize_desktop_link(&format!("solstone://pair#{f}")),
            None
        );
    }

    #[tokio::test]
    async fn request_observed_reports_storage_when_slot_changes_mid_dial() {
        let root = profile();
        let first = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let port = first.local_addr().unwrap().port();
        let second_ip = Ipv4Addr::new(127, 0, 0, 2);
        let second = TcpListener::bind((second_ip, port)).await.unwrap();
        let mut data = direct(5);
        data.port = port;
        data.addresses.push(second_ip);
        let approved = stage(root.path(), data, Ok(()))
            .session
            .compare()
            .unwrap()
            .approve()
            .unwrap();
        let (res, second_hit) = tokio::time::timeout(Duration::from_secs(6), async {
            tokio::join!(
                approved.request(request(), Instant::now() + Duration::from_secs(4)),
                async {
                    let conn = first.accept().await.unwrap();
                    // Abandon the slot while candidate 1 is stuck in TLS handshake, then drop conn.
                    reopen(root.path()).abandon().unwrap();
                    drop(conn);
                    tokio::time::timeout(Duration::from_millis(200), second.accept())
                        .await
                        .is_ok()
                }
            )
        })
        .await
        .unwrap();
        assert_eq!(res.err(), Some(Error::Storage));
        assert!(!second_hit, "must not dial candidate 2 after slot change");
    }

    #[tokio::test]
    async fn setup_resume_in_admits_only_confirmed_without_network() {
        use observer_model::{PairingPhase, PairingState, SyncSnapshot};
        use std::sync::{atomic::AtomicBool, Arc, Mutex};
        use tokio::sync::Notify;

        // 1. Absent file -> Ok(None).
        let root = profile();
        let mut ui = setup::Setup::default();
        assert!(ui
            .resume_in(Slot::at(root.path()).unwrap())
            .unwrap()
            .is_none());

        // 2. Vacant keyed slot -> PairingState::default().
        let rejected = stage(root.path(), direct(1), Ok(()))
            .session
            .compare()
            .unwrap()
            .mismatch();
        assert!(rejected.is_ok());
        assert_eq!(
            ui.resume_in(Slot::at(root.path()).unwrap()).unwrap(),
            Some(PairingState::default())
        );

        // 3. Unconfirmed (both pasted and local) -> held, never admitted.
        for (seed, local, expected_detail) in
            [(2, false, "keyed_compare"), (3, true, "keyed_local")]
        {
            let root = profile();
            let mut data = direct(seed);
            data.local = local;
            let _ = stage(root.path(), data, Ok(()));
            let mut ui = setup::Setup::default();
            let resumed = ui
                .resume_in(Slot::at(root.path()).unwrap())
                .unwrap()
                .unwrap();
            assert_eq!(resumed.phase, PairingPhase::AwaitingConfirmation);
            assert_eq!(resumed.detail.as_deref(), Some(expected_detail));
            assert!(ui.take_owner(&resumed.binding, || {}).unwrap().is_none());
        }

        // 4. Approved -> keyed_unfinished, never admitted.
        let root = profile();
        let _ = stage(root.path(), direct(4), Ok(()))
            .session
            .compare()
            .unwrap()
            .approve()
            .unwrap();
        let mut ui = setup::Setup::default();
        let resumed = ui
            .resume_in(Slot::at(root.path()).unwrap())
            .unwrap()
            .unwrap();
        assert_eq!(resumed.phase, PairingPhase::AwaitingConfirmation);
        assert_eq!(resumed.detail.as_deref(), Some("keyed_unfinished"));
        assert!(ui.take_owner(&resumed.binding, || {}).unwrap().is_none());

        // 5. Confirmed (with pending reset_sources) -> admitted once, resets once, installs offline.
        let root = profile();
        let approved = stage(root.path(), direct(5), Ok(()))
            .session
            .compare()
            .unwrap()
            .approve()
            .unwrap();
        let mut slot = approved.slot;
        let _ = slot
            .apply(approved.snapshot, &approved.identity, Action::TrafficOk)
            .unwrap();
        drop(slot);

        let mut ui = setup::Setup::default();
        let resumed = ui
            .resume_in(Slot::at(root.path()).unwrap())
            .unwrap()
            .unwrap();
        assert_eq!(resumed.phase, PairingPhase::Paired);
        assert_eq!(resumed.detail.as_deref(), Some("keyed_connected"));
        let mut resets = 0usize;
        let owner = ui
            .take_owner(&resumed.binding, || resets += 1)
            .unwrap()
            .expect("confirmed resume must yield owner once");
        assert_eq!(resets, 1);
        assert!(ui
            .take_owner(&resumed.binding, || resets += 1)
            .unwrap()
            .is_none());
        let cfg = crate::service::tests::test_sync_config(root.path());
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let access = crate::CredentialAccess::admitted(
            owner,
            &cfg,
            sync,
            Arc::new(AtomicBool::new(false)),
            Arc::new(Notify::new()),
        )
        .unwrap();
        assert!(access.client_slot().load().gate_open());
        access.retire();

        // 6. Second resume after reset_sources was cleared does not reset again.
        let mut ui2 = setup::Setup::default();
        let resumed2 = ui2
            .resume_in(Slot::at(root.path()).unwrap())
            .unwrap()
            .unwrap();
        let owner2 = ui2
            .take_owner(&resumed2.binding, || resets += 1)
            .unwrap()
            .unwrap();
        assert_eq!(resets, 1);
        owner2.retire();
    }
}
