// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

mod support;

use std::path::PathBuf;
use std::sync::Arc;

use observer_model::{LocalOffset, LocalOffsetError, LocalZone, SyncSnapshot};
use pl_transport_win::credential::EndpointAddr;
use pl_transport_win::relay_pairing::pair_over_relay;
use pl_transport_win::service::{self, SyncConfig};
use pl_transport_win::{transport_error_code, TransportError};
use spl_core::pairlink::RelayPairLink;
use spl_transport::relay_token::{refresh_device_token, RefreshOutcome};

use support::observer_contract::fixture as authority_fixture;
use support::relay_pairing::{
    jid_for_ca, legacy_token, relay_form_link, relay_link, spawn_mock_relay, v2_token, HomeMode,
    MockState, CURRENT_TOKEN, PAIR_SECRET,
};

#[tokio::test]
async fn relay_pairing_full_ceremony_populates_credential() {
    let state = Arc::new(MockState::normal().with_same_tls_ca());
    let origin = spawn_mock_relay(state.clone()).await;
    let link = relay_link(origin.clone(), state.json_ca.spki_pin());

    let credential = pair_over_relay(&link, "win-test").await.unwrap();

    assert_eq!(credential.relay_origin.as_deref(), Some(origin.as_str()));
    assert_eq!(credential.instance_id, jid_for_ca(state.json_ca.as_ref()));
    assert_eq!(
        credential.device_token.as_deref(),
        Some(legacy_token(&jid_for_ca(&state.json_ca)).as_str())
    );
    assert_eq!(credential.device_token_expires_at, Some(4_102_444_800));
    assert!(credential.client_key_pem.contains("BEGIN PRIVATE KEY"));
    assert!(credential.client_cert_pem.contains("BEGIN CERTIFICATE"));
    assert_eq!(credential.ca_chain_pem.len(), 1);
    assert_eq!(credential.ca_fp_prefix, state.json_ca.cert_der_pin());
    assert_eq!(
        credential.endpoints,
        vec![EndpointAddr {
            host: "10.0.0.2".into(),
            port: 7657
        }]
    );

    let raw_body = state.raw_pair_request_body.lock().unwrap().clone().unwrap();
    let body_json: serde_json::Value = serde_json::from_slice(&raw_body).unwrap();
    let obj = body_json.as_object().unwrap();
    let mut keys: Vec<&String> = obj.keys().collect();
    keys.sort();
    assert_eq!(keys, vec!["csr", "device_label", "platform"]);
    assert_eq!(obj["platform"], "windows");
}

#[tokio::test]
async fn observer_contract_authority_relay_pairing_uses_real_ceremony() {
    // Upstream follow-up: v9 no longer projects pairing; use the committed local fixture.
    let fixture = authority_fixture("pair_request");
    let nonce = fixture["payload"]["nonce"].as_str().unwrap();
    let mut secret = [0u8; 8];
    for (index, byte) in secret.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&nonce[index * 2..index * 2 + 2], 16).unwrap();
    }
    let state = Arc::new(MockState::normal().with_same_tls_ca());
    *state.expected_pair_token.lock().unwrap() = nonce[..16].to_owned();
    let origin = spawn_mock_relay(state.clone()).await;
    let link = RelayPairLink {
        s: secret,
        ca_fp_spki: state.json_ca.spki_pin(),
        relay_origin: origin,
    };
    let device_label = fixture["payload"]["device_label"].as_str().unwrap();

    let credential = pair_over_relay(&link, device_label).await.unwrap();
    let captured = state.pair_request.lock().unwrap().clone().unwrap();
    assert_eq!(captured.device_label, device_label);
    assert!(captured.csr.contains("BEGIN CERTIFICATE REQUEST"));
    assert!(credential.client_cert_pem.contains("BEGIN CERTIFICATE"));
    assert_eq!(credential.home_label, "Home");
}

#[tokio::test]
async fn observer_contract_authority_pair_from_link_dispatches_relay_ceremony() {
    // Upstream follow-up: v9 no longer projects pairing; use the committed local fixture.
    let fixture = authority_fixture("pair_request");
    let nonce = fixture["payload"]["nonce"].as_str().unwrap();
    let mut secret = [0u8; 8];
    for (index, byte) in secret.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&nonce[index * 2..index * 2 + 2], 16).unwrap();
    }
    let state = Arc::new(MockState::normal().with_same_tls_ca());
    *state.expected_pair_token.lock().unwrap() = nonce[..16].to_owned();
    let origin = spawn_mock_relay(state.clone()).await;
    let link = relay_form_link(&origin, &secret, &state.json_ca.spki_pin());
    let device_label = fixture["payload"]["device_label"].as_str().unwrap();

    let credential = pl_transport_win::pairing::pair_from_link(&link, device_label)
        .await
        .unwrap();
    assert_eq!(
        state
            .pair_request
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .device_label,
        device_label
    );
    assert!(credential.client_cert_pem.contains("BEGIN CERTIFICATE"));
}

#[tokio::test]
async fn relay_pairing_rejects_jid_mismatch_before_enroll() {
    let state = Arc::new(MockState::normal().with_same_tls_ca());
    *state.pair_instance_id.lock().unwrap() =
        Some("00000000-0000-8000-8000-000000000001".to_string());
    let origin = spawn_mock_relay(state.clone()).await;
    let link = relay_link(origin, state.json_ca.spki_pin());

    let err = pair_over_relay(&link, "win-test").await.unwrap_err();
    assert!(matches!(err, TransportError::Pairing(_)));
}

#[tokio::test]
async fn relay_pairing_rejects_anti_pin_theater_leaf() {
    let state = Arc::new(MockState::normal());
    let origin = spawn_mock_relay(state.clone()).await;
    let link = relay_link(origin, state.json_ca.spki_pin());

    let err = pair_over_relay(&link, "win-test").await.unwrap_err();
    assert!(matches!(err, TransportError::Pairing(_)));
}

#[tokio::test]
async fn relay_pairing_rejects_wrong_spki_before_enroll() {
    let state = Arc::new(MockState::normal().with_same_tls_ca());
    let origin = spawn_mock_relay(state.clone()).await;
    let link = relay_link(origin, vec![0u8; 16]);

    let err = pair_over_relay(&link, "win-test").await.unwrap_err();
    assert!(matches!(err, TransportError::Pairing(_)));
}

#[tokio::test]
async fn relay_pairing_inner_410_maps_to_http_410() {
    let mut state = MockState::normal().with_same_tls_ca();
    state.home_mode = HomeMode::InnerGone;
    let state = Arc::new(state);
    let origin = spawn_mock_relay(state.clone()).await;
    let link = relay_link(origin, state.json_ca.spki_pin());

    let err = pair_over_relay(&link, "win-test").await.unwrap_err();
    assert!(matches!(err, TransportError::Rejected { status: 410, .. }));
    assert_eq!(transport_error_code(&err), "http_410");
}

#[tokio::test]
async fn older_home_pairing_survives_unavailable_optional_enrollment() {
    for status in [None, Some(409), Some(401), Some(403), Some(404), Some(503)] {
        let mut setup = MockState::normal().with_same_tls_ca();
        if status.is_none() {
            setup.home_mode = HomeMode::MissingHomeAttestation;
        }
        let state = Arc::new(setup);
        *state.enroll_status.lock().unwrap() = status;
        let origin = spawn_mock_relay(state.clone()).await;
        let link = relay_link(origin, state.json_ca.spki_pin());
        let credential = Box::pin(pair_over_relay(&link, "win-test")).await.unwrap();
        assert!(credential.client_key_pem.contains("BEGIN PRIVATE KEY"));
        assert!(credential.client_cert_pem.contains("BEGIN CERTIFICATE"));
        assert!(!credential.endpoints.is_empty());
        assert!(credential.relay_origin.is_none());
        assert!(credential.device_token.is_none());
        assert!(credential.device_token_expires_at.is_none());
    }
}

#[tokio::test]
async fn forced_refresh_reconnect_statuses() {
    for status in [401, 403, 404] {
        let state = Arc::new(MockState::normal().with_same_tls_ca());
        *state.refresh_status.lock().unwrap() = Some(status);
        let origin = spawn_mock_relay(state).await;
        assert_eq!(
            refresh_device_token(&origin, CURRENT_TOKEN).await,
            RefreshOutcome::ReconnectNeeded
        );
    }
}

#[tokio::test]
async fn protected_remote_bootstrap_skips_enrollment_and_invalid_present_access_cannot_fallback() {
    use serde_json::json;
    use std::sync::atomic::Ordering;
    for invalid in [false, true] {
        let state = Arc::new(MockState::normal().with_same_tls_ca());
        let origin = spawn_mock_relay(state.clone()).await;
        let instance = jid_for_ca(&state.json_ca);
        let token = v2_token(&instance);
        let access = if invalid {
            serde_json::Value::Null
        } else {
            json!({"protocol_version":2,"status":"ready","relay_origin":origin,
                "instance_id":instance,"device_token":token,"expires_at":"2100-01-01T00:00:00Z"})
        };
        *state.pair_access.lock().unwrap() = Some(access);
        let link = relay_link(origin, state.json_ca.spki_pin());
        let result = pair_over_relay(&link, "win-test").await;
        if invalid {
            assert!(result.is_err());
        } else {
            assert_eq!(
                result.unwrap().device_token.as_deref(),
                Some(token.as_str())
            );
        }
        assert!(
            state.pair_request.lock().unwrap().is_some(),
            "ceremony actually ran"
        );
        assert_eq!(state.enroll_hits.load(Ordering::SeqCst), 0);
    }
}

#[tokio::test]
async fn refresh_negotiates_v2_rejects_null_and_downgrade_and_keeps_legacy_omission() {
    use serde_json::json;
    let state = Arc::new(MockState::normal().with_same_tls_ca());
    let origin = spawn_mock_relay(state.clone()).await;
    let legacy = legacy_token("home");
    let v2 = v2_token("home");
    *state.control_response.lock().unwrap() =
        Some(json!({"protocol_version":2,"device_token":v2,"expires_at":"2100-01-01T00:00:00Z"}));
    assert!(matches!(
        refresh_device_token(&origin, CURRENT_TOKEN).await,
        RefreshOutcome::Refreshed { .. }
    ));
    assert_eq!(
        state.control_request.lock().unwrap().as_ref().unwrap()["protocol_version"],
        2
    );
    *state.control_response.lock().unwrap() =
        Some(json!({"protocol_version":null,"device_token":legacy}));
    assert_eq!(
        refresh_device_token(&origin, &legacy).await,
        RefreshOutcome::TransientError
    );
    *state.control_response.lock().unwrap() = Some(json!({"device_token":legacy}));
    assert!(matches!(
        refresh_device_token(&origin, &legacy).await,
        RefreshOutcome::Refreshed { .. }
    ));
    assert_eq!(
        refresh_device_token(&origin, &v2).await,
        RefreshOutcome::TransientError
    );
}

#[tokio::test]
async fn actual_optional_enrollment_reports_only_possible_legacy_residue() {
    use pl_transport_win::relay_pairing::pair_over_relay_observed;
    use serde_json::json;
    use spl_transport::observe::OperationObserver;
    use std::sync::atomic::Ordering;
    // Missing attestation, protected bootstrap, rejection, legacy success, v2 success.
    for mode in 0..5 {
        let mut setup = MockState::normal().with_same_tls_ca();
        if mode == 0 {
            setup.home_mode = HomeMode::MissingHomeAttestation;
        }
        let state = Arc::new(setup);
        let origin = spawn_mock_relay(state.clone()).await;
        let instance = jid_for_ca(&state.json_ca);
        let token = v2_token(&instance);
        if mode == 1 {
            *state.pair_access.lock().unwrap() = Some(json!({"protocol_version":2,
                "status":"ready","relay_origin":origin,"instance_id":instance,
                "device_token":token,"expires_at":"2100-01-01T00:00:00Z"}));
        }
        if mode == 2 {
            *state.enroll_status.lock().unwrap() = Some(503);
        }
        if mode == 4 {
            *state.control_response.lock().unwrap() = Some(json!({"protocol_version":2,
                "device_token":token,"expires_at":"2100-01-01T00:00:00Z"}));
        }
        let observer = OperationObserver::new();
        let credential = pair_over_relay_observed(
            &relay_link(origin, state.json_ca.spki_pin()),
            "win-test",
            Some(observer.clone()),
        )
        .await
        .unwrap();
        assert!(credential.client_cert_pem.contains("BEGIN CERTIFICATE"));
        assert_eq!(
            state.enroll_hits.load(Ordering::SeqCst),
            usize::from(mode >= 2)
        );
        assert_eq!(
            observer.legacy_enrollment_possible(),
            mode == 2 || mode == 3
        );
        assert_eq!(credential.device_token.is_some(), mode == 1 || mode >= 3);
    }
}

fn temp_pairing_path(name: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::Builder::new()
        .prefix(&format!("plw-relay-pairing-{name}-"))
        .tempdir()
        .unwrap();
    let path = dir.path().join("pairing.json");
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

fn service_config(state_path: PathBuf) -> SyncConfig {
    let jv_path = state_path.with_file_name("journal-version.json");
    SyncConfig {
        device_label: "win-test".into(),
        period_secs: 300,
        segments_root: state_path.with_extension("segments"),
        state_path,
        local_offset: Arc::new(TestOffset),
        journal_version: Arc::new(pl_transport_win::JournalVersionController::new(jv_path)),
        on_new_confirmation: Arc::new(|| {}),
        facts_fn: Arc::new(pl_transport_win::RawDeviceFacts::default),
        confirmation: Arc::new(std::sync::Mutex::new(String::new())),
        tombstone: Arc::new(std::sync::Mutex::new(None)),
        liveness: Default::default(),
        transfer_activity: Default::default(),
        #[cfg(feature = "awaiting-hold")]
        awaiting_hold: None,
    }
}

#[tokio::test]
async fn non_https_06_rejected_before_dial_or_state_change_https_reaches_same_listener() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (_dir, state_path) = temp_pairing_path("relay-insecure");
    let cfg = service_config(state_path.clone());
    let sync = Arc::new(std::sync::Mutex::new(SyncSnapshot::default()));
    sync.lock().unwrap().pairing.binding = "previous".into();
    for scheme in ["http", "ws", "wss"] {
        let origin = format!("{scheme}://{addr}");
        let link = relay_form_link(&origin, &PAIR_SECRET, &[1; 16]);
        assert!(matches!(
            spl_core::pairlink::parse(&link),
            Ok(spl_core::pairlink::ParsedPairLink::Relay(_))
        ));
        let result = service::pair(&link, &cfg, sync.clone()).await;
        assert!(
            matches!(result, Err(TransportError::PairLink(message)) if message.contains("HTTPS"))
        );
        assert!(matches!(
            pair_over_relay(&relay_link(origin, vec![1; 16]), "win-test").await,
            Err(TransportError::PairLink(_))
        ));
        assert!(!state_path.exists());
        assert_eq!(sync.lock().unwrap().pairing.binding, "previous");
    }
    assert!(
        tokio::time::timeout(std::time::Duration::from_millis(50), listener.accept())
            .await
            .is_err()
    );
    let link = relay_form_link(&format!("https://{addr}"), &PAIR_SECRET, &[1; 16]);
    tokio::select! {
        result = service::pair(&link, &cfg, sync.clone()) => panic!("expected HTTPS dial, got {:?}", result.err()),
        accepted = listener.accept() => { accepted.unwrap(); }
        _ = tokio::time::sleep(std::time::Duration::from_secs(5)) => panic!("HTTPS never dialed"),
    }
}

#[tokio::test]
async fn relay_pairing_tcp_refusal_keeps_the_new_link_instruction() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("https://{}", listener.local_addr().unwrap());
    let link = relay_form_link(&origin, &PAIR_SECRET, &[1; 16]);
    let (_dir, state_path) = temp_pairing_path("relay-refused");
    let cfg = service_config(state_path.clone());
    let sync = Arc::new(std::sync::Mutex::new(SyncSnapshot::default()));
    drop(listener);
    let result = service::pair(&link, &cfg, sync.clone()).await;
    assert!(
        matches!(result, Err(TransportError::Io(e)) if e.kind() == std::io::ErrorKind::ConnectionRefused)
    );
    let snapshot = sync.lock().unwrap();
    assert_eq!(snapshot.pairing.phase, observer_model::PairingPhase::Failed);
    assert_eq!(snapshot.pairing.detail.as_deref(), Some("tls"));
    assert!(!state_path.exists());
}

#[tokio::test]
async fn relay_pairing_crossed_no_usable_route_returns_no_endpoint_and_persists_nothing() {
    let mut setup = MockState::normal().with_same_tls_ca();
    setup.home_mode = HomeMode::MissingHomeAttestation;
    *setup.omit_local_endpoints.lock().unwrap() = true;
    *setup.enroll_status.lock().unwrap() = Some(503);
    let state = Arc::new(setup);

    let origin = spawn_mock_relay(state.clone()).await;
    let link = relay_link(origin.clone(), state.json_ca.spki_pin());

    // 1. pair_over_relay / pair_from_link returns NoEndpoint
    let err = pair_over_relay(&link, "win-test").await.unwrap_err();
    assert!(matches!(err, TransportError::NoEndpoint));
    assert_eq!(transport_error_code(&err), "no_endpoint");

    // Also verify pair_from_link with an observer
    let obs = spl_transport::observe::OperationObserver::new();
    let link_str = relay_form_link(&origin, &PAIR_SECRET, &state.json_ca.spki_pin());
    let err2 = pl_transport_win::pairing::pair_from_link_observed(
        &link_str,
        "win-test",
        Some(obs.clone()),
    )
    .await
    .unwrap_err();
    assert!(matches!(err2, TransportError::NoEndpoint));
    assert!(obs.snapshot().dial_attempts > 0);

    // 2. Drive service::pair with temp state_path -> no credential persisted
    let (_dir, state_path) = temp_pairing_path("noroute");
    let cfg = service_config(state_path.clone());
    let sync = Arc::new(std::sync::Mutex::new(SyncSnapshot::default()));
    let pair_res = service::pair(&link_str, &cfg, sync.clone()).await;
    assert!(pair_res.is_err());
    assert!(
        !state_path.exists()
            || pl_transport_win::credential::PairedState::load(&state_path)
                .unwrap()
                .credential
                .is_none()
    );
    assert_ne!(
        sync.lock().unwrap().pairing.phase,
        observer_model::PairingPhase::Paired
    );
}
