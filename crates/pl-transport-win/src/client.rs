// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The observer client over established mTLS.
//!
//! Wraps a paired [`Credential`] and speaks the linked-device protocol-v3
//! endpoints. Those endpoints authenticate exclusively with the mTLS peer and
//! send only their protocol header.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::watch;

use crate::ack::JournalIdentity;
use crate::credential::{pairing_generation, CasKey, Credential, WindowsTokenTransaction};
use crate::ordinary_request::OrdinaryRequest;
use crate::pairing::{map_request_error, map_shared_error, windows_to_shared_credential};
use crate::{ObserverHandle, TransportError};
use observer_model::{LocalZone, TransferActivityWindow, TransportPath};
use observer_pl::ingest::{
    DayManifest, FilePart, FolderMeta, IngestManifest, IngestMultipart, IngestResponse,
    IngestStatus, SegmentsEnvelope,
};
use observer_pl::{OBSERVER_HANDLE_HEADER, OBSERVER_PROTOCOL_VERSION, PROTOCOL_VERSION_HEADER};
use serde::Deserialize;
use spl_core::http::HttpResponse;
use spl_transport::client::{RelayFence as SharedRelayFence, RelayPermit, TokenPublication};
use spl_transport::handshake::{HandshakeFailure, HandshakeStop, RefusalTracker};
use spl_transport::request::{RequestError, RequestOptions, RequestOutcome, SelectedPath};

/// Maximum allowed response bytes for post-connect metadata/access endpoints (64 KiB).
pub(crate) const MAX_POST_CONNECT_RESPONSE_BYTES: usize = 64 * 1024;
const POST_CONNECT_LAN_TIMEOUT: Duration = Duration::from_secs(5);

/// Process-local relay authority shared by every incarnation in one client slot.
///
/// A stale `Arc<ObserverClient>` can still be held by a request after a live
/// replacement. The incarnation check keeps that retired client from dialing
/// relay with credentials that no longer belong to the current slot.
pub(crate) struct RelayFence {
    disabled: AtomicBool,
    retired: AtomicBool,
    incarnation: AtomicU64,
    ineligible_incarnation: AtomicU64,
    publication: Arc<std::sync::Mutex<()>>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::credential::{EndpointAddr, PairedState, FS_FAIL_POINT};
    use rcgen::{CertificateParams, KeyPair, PKCS_ECDSA_P256_SHA256};
    use spl_transport::client::{TokenCommit, TokenCommitContext, TokenTransaction};
    use spl_transport::RelayError;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(0);

    fn relay_credential() -> Credential {
        let key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
        let params = CertificateParams::new(vec!["spl.local".to_string()]).unwrap();
        let cert = params.self_signed(&key).unwrap();
        Credential {
            client_key_pem: key.serialize_pem(),
            client_cert_pem: cert.pem(),
            ca_chain_pem: vec![cert.pem()],
            ca_fp_prefix: vec![0; 16],
            instance_id: "test".into(),
            home_label: "Home".into(),
            endpoints: vec![EndpointAddr {
                host: "127.0.0.1".into(),
                port: 9,
            }],
            relay_origin: Some("https://relay.example.com".into()),
            device_token: Some("old-token".into()),
            device_token_expires_at: Some(1_700_000_000),
        }
    }

    fn temp_pairing_path() -> PathBuf {
        let sequence = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "plw-client-test-{}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            sequence
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("pairing.json")
    }

    fn save_credential(path: &std::path::Path, credential: &Credential) {
        PairedState {
            credential: Some(credential.clone()),
            access_mutation_generation: 0,
            retirement_intent: None,
            ..Default::default()
        }
        .save(path)
        .unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn separate_file_requests_share_the_pairings_refusal_bound() {
        use spl_transport::handshake::{REFUSAL_LIMIT, REFUSAL_SPACING};
        use spl_transport::journal_bridge::JournalBridgeStatus;
        let client =
            ObserverClient::new(relay_credential(), Arc::new(AtomicBool::new(true))).unwrap();
        for attempt in 1..=REFUSAL_LIMIT {
            let status = JournalBridgeStatus {
                listener_active: true,
                contacted: true,
                carrier_live: false,
                terminal_reason: None,
                last_failure: Some(HandshakeFailure::TlsRefused),
                refusals: 1,
                active_requests: 0,
            };
            let stop = client.note_streamed_attempt(&status, false);
            assert_eq!(stop.is_some(), attempt == REFUSAL_LIMIT);
            tokio::time::advance(REFUSAL_SPACING).await;
        }
        assert_eq!(
            client.refusal_stop(),
            Some(HandshakeStop::RefusalsExhausted)
        );
    }

    #[tokio::test]
    async fn discovery_publication_is_serialized_with_replacement_and_retirement() {
        let client = || {
            Arc::new(
                ObserverClient::new(relay_credential(), Arc::new(AtomicBool::new(true))).unwrap(),
            )
        };
        let first = client();
        let next = client();
        let slot = ClientSlot::new(first.clone());
        slot.publish_current(&first, || {
            assert!(slot.inner.try_write().is_err());
            Ok(())
        })
        .unwrap();
        slot.replace(next.clone());
        assert!(slot.publish_current(&first, || panic!("stale")).is_err());
        slot.publish_current(&next, || Ok(())).unwrap();
        slot.retire();
        assert!(slot.publish_current(&next, || panic!("retired")).is_err());
    }

    #[tokio::test]
    async fn a_late_revocation_reaches_the_replacement_and_survives_stale_status() {
        let credential = relay_credential();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pairing.json");
        save_credential(&path, &credential);
        let old = Arc::new(
            ObserverClient::new(credential.clone(), Arc::new(AtomicBool::new(true)))
                .unwrap()
                .with_state_path(path.clone()),
        );
        let slot = ClientSlot::new(old.clone());
        let mut changes = old.subscribe_source_advert();
        let active = slot
            .replace_from_incumbent(
                credential,
                old.current_cas_key().unwrap(),
                RelayEligibility::Preserve,
            )
            .unwrap();

        active.note_source_advert(SourceAdvert::Available(Some("r1".into())));
        assert!(changes.has_changed().unwrap());
        changes.borrow_and_update();
        active.note_source_advert(SourceAdvert::Available(Some("r1".into())));
        assert!(!changes.has_changed().unwrap());

        old.note_source_advert(SourceAdvert::Revoked);
        assert!(changes.has_changed().unwrap());
        assert_eq!(*changes.borrow_and_update(), Some(SourceAdvert::Revoked));
        active.note_source_advert(SourceAdvert::Available(Some("r2".into())));
        assert!(!changes.has_changed().unwrap());
        assert_eq!(active.source_advert(), Some(SourceAdvert::Revoked));
        assert!(matches!(
            active.shared_sources(Some(b"[]")).await,
            Err(TransportError::NotPaired)
        ));
        assert!(matches!(
            crate::shared_sources::read(&path, &active.journal_identity().client_cert_sha256),
            Some(crate::shared_sources::Cached::Revoked)
        ));
    }

    #[test]
    fn carrier_kind_maps_to_transport_path() {
        assert_eq!(
            map_selected_path(SelectedPath::Direct),
            TransportPath::Direct
        );
        assert_eq!(map_selected_path(SelectedPath::Relay), TransportPath::Relay);
    }

    #[test]
    fn relay_fault_is_transient_truth_table() {
        for error in [
            RelayError::HomeOffline,
            RelayError::Abnormal,
            RelayError::Overflow,
            RelayError::Stalled,
        ] {
            assert!(error.is_transient(), "{error:?} should retry");
        }
        for error in [
            RelayError::Unauthorized,
            RelayError::Unpaid,
            RelayError::UnknownInstance,
            RelayError::PairWindowClosed,
            RelayError::UpgradeRejected,
            RelayError::HomeListenConnection,
            RelayError::HomeRelayConfiguration,
            RelayError::HomeTunnelRejected(503),
        ] {
            assert!(!error.is_transient(), "{error:?} should stop");
        }
    }

    #[test]
    fn persist_token_reconciles_post_rename_uncertainty() {
        let credential = relay_credential();
        let path = temp_pairing_path();
        save_credential(&path, &credential);
        let initial_cas = CasKey {
            pairing_generation: pairing_generation(&credential.client_cert_pem),
            access_mutation_generation: 0,
        };
        let client = ObserverClient::new(credential, Arc::new(AtomicBool::new(true)))
            .unwrap()
            .with_state_path(path.clone())
            .with_cas_key(initial_cas);

        FS_FAIL_POINT.with(|fail_point| fail_point.set(2));
        let commit = client.token_transaction.commit(TokenCommitContext {
            token: "fresh-token",
            expires_at: 1_800_000_000,
            previous_token: "old-token",
            incarnation: 1,
        });
        FS_FAIL_POINT.with(|fail_point| fail_point.set(0));

        assert_eq!(commit, TokenCommit::Committed { generation: 1 });
        assert_eq!(
            client.current_cas_key(),
            Some(CasKey {
                access_mutation_generation: 1,
                ..initial_cas
            })
        );
        let persisted = PairedState::load(&path).unwrap();
        assert_eq!(persisted.access_mutation_generation, 1);
        assert_eq!(
            persisted.credential.unwrap().device_token.as_deref(),
            Some("fresh-token")
        );
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[cfg(feature = "transport-tests")]
    #[test]
    fn retired_refresh_waiting_for_publication_cannot_change_disk() {
        let credential = relay_credential();
        let path = temp_pairing_path();
        save_credential(&path, &credential);
        let client = Arc::new(
            ObserverClient::new(credential, Arc::new(AtomicBool::new(true)))
                .unwrap()
                .with_state_path(path.clone()),
        );
        let slot = ClientSlot::new(client.clone());
        let owner = slot.publication_owner();
        let owner_guard = owner.lock().unwrap();
        let transaction = client.token_transaction.clone();
        let fence = client.relay_fence.clone();
        let (started_tx, started_rx) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            started_tx.send(()).unwrap();
            let mut outcome = None;
            let mut publish = || {
                outcome = Some(transaction.commit(TokenCommitContext {
                    token: "stale-token",
                    expires_at: 1_900_000_000,
                    previous_token: "old-token",
                    incarnation: 1,
                }));
            };
            SharedRelayFence::with_publication(fence.as_ref(), &mut publish);
            outcome.unwrap()
        });
        started_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        slot.retire();
        drop(owner_guard);

        assert_eq!(worker.join().unwrap(), TokenCommit::Unchanged);
        let persisted = PairedState::load(&path).unwrap();
        assert_eq!(persisted.access_mutation_generation, 0);
        assert_eq!(
            persisted.credential.unwrap().device_token.as_deref(),
            Some("old-token")
        );
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[cfg(feature = "transport-tests")]
    #[tokio::test(flavor = "current_thread")]
    async fn cancelled_refresh_waiter_keeps_disk_token_and_live_cas_publication_owned() {
        let credential = relay_credential();
        let path = temp_pairing_path();
        save_credential(&path, &credential);
        let initial_cas = CasKey {
            pairing_generation: pairing_generation(&credential.client_cert_pem),
            access_mutation_generation: 0,
        };
        let client = Arc::new(
            ObserverClient::new(credential, Arc::new(AtomicBool::new(true)))
                .unwrap()
                .with_state_path(path.clone())
                .with_cas_key(initial_cas),
        );
        let slot = ClientSlot::new(client.clone());
        let owner = slot.publication_owner();
        let owner_guard = owner.lock().unwrap();
        let transaction = client.token_transaction.clone();
        let fence = client.relay_fence.clone();
        let (started_tx, started_rx) = std::sync::mpsc::channel();
        let waiter = tokio::task::spawn_blocking(move || {
            started_tx.send(()).unwrap();
            let mut outcome = None;
            let mut publish = || {
                outcome = Some(transaction.commit(TokenCommitContext {
                    token: "owned-token",
                    expires_at: 1_900_000_000,
                    previous_token: "old-token",
                    incarnation: 1,
                }));
            };
            SharedRelayFence::with_publication(fence.as_ref(), &mut publish);
            outcome.unwrap()
        });
        started_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        waiter.abort();
        drop(owner_guard);

        assert_eq!(
            tokio::time::timeout(Duration::from_secs(10), waiter)
                .await
                .expect("owned publication did not finish after its waiter was cancelled")
                .expect("owned publication task panicked"),
            TokenCommit::Committed { generation: 1 }
        );
        assert_eq!(
            client.current_cas_key(),
            Some(CasKey {
                access_mutation_generation: 1,
                ..initial_cas
            })
        );
        let persisted = PairedState::load(&path).unwrap();
        assert_eq!(persisted.access_mutation_generation, 1);
        assert_eq!(
            persisted.credential.unwrap().device_token.as_deref(),
            Some("owned-token")
        );
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn stale_token_transaction_cannot_fence_or_write_the_successor_incarnation() {
        let credential = relay_credential();
        let path = temp_pairing_path();
        save_credential(&path, &credential);
        let fence = Arc::new(RelayFence::new(true));
        let initial_cas = CasKey {
            pairing_generation: pairing_generation(&credential.client_cert_pem),
            access_mutation_generation: 0,
        };
        let cas_key = Arc::new(std::sync::Mutex::new(Some(initial_cas)));
        let transaction = WindowsTokenTransaction::new(
            Arc::new(std::sync::Mutex::new(Some(path.clone()))),
            cas_key.clone(),
            initial_cas.pairing_generation,
            fence.clone(),
            1,
        );

        assert_eq!(fence.advance_from(1, true), Some(2));
        assert_eq!(
            transaction.commit(TokenCommitContext {
                token: "stale-token",
                expires_at: 1_900_000_000,
                previous_token: "old-token",
                incarnation: 1,
            }),
            TokenCommit::Unchanged
        );
        assert_eq!(
            SharedRelayFence::permit(fence.as_ref(), 2),
            RelayPermit::Allow
        );
        assert_eq!(*cas_key.lock().unwrap(), Some(initial_cas));
        let persisted = PairedState::load(&path).unwrap();
        assert_eq!(persisted.access_mutation_generation, 0);
        assert_eq!(
            persisted.credential.unwrap().device_token.as_deref(),
            Some("old-token")
        );
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn relay_fence_permit_preserves_disable_retire_and_incarnation_precedence() {
        let retired = RelayFence::new(true);
        retired.mark_relay_ineligible(1);
        retired.retired.store(true, Ordering::Release);
        assert_eq!(SharedRelayFence::permit(&retired, 1), RelayPermit::Retired);

        let disabled = RelayFence::new(false);
        assert_eq!(
            SharedRelayFence::permit(&disabled, 1),
            RelayPermit::Disabled
        );

        let stale = RelayFence::new(true);
        assert_eq!(stale.advance_from(1, true), Some(2));
        assert_eq!(SharedRelayFence::permit(&stale, 1), RelayPermit::Retired);
        assert_eq!(SharedRelayFence::permit(&stale, 2), RelayPermit::Allow);

        stale.mark_relay_ineligible(2);
        assert_eq!(SharedRelayFence::permit(&stale, 2), RelayPermit::Disabled);
        stale.retired.store(true, Ordering::Release);
        assert_eq!(SharedRelayFence::permit(&stale, 2), RelayPermit::Retired);
    }

    #[test]
    fn replace_from_incumbent_preserve_vs_from_credential() {
        let cred = relay_credential();
        let client =
            Arc::new(ObserverClient::new(cred.clone(), Arc::new(AtomicBool::new(true))).unwrap());
        let original_tracker = client.transfer_activity().clone();
        let slot = ClientSlot::new(client);
        let cas = slot.load().current_cas_key().unwrap();

        // 1. Preserve on eligible incumbent stays eligible, advances, and preserves TransferActivityWindow.
        let replaced = slot
            .replace_from_incumbent(cred.clone(), cas, RelayEligibility::Preserve)
            .unwrap();
        assert!(Arc::ptr_eq(
            &original_tracker,
            &replaced.transfer_activity()
        ));
        assert!(slot.relay_fence.allows(2));
        assert!(replaced.relay_fence.allows(2));

        // 2. Mark ineligible on incarnation 2
        slot.relay_fence.mark_relay_ineligible(2);
        assert!(!slot.relay_fence.allows(2));

        // 3. Preserve keeps disabled / ineligible retargeted onto new incarnation 3
        let cas2 = slot.load().current_cas_key().unwrap();
        let replaced2 = slot
            .replace_from_incumbent(cred.clone(), cas2, RelayEligibility::Preserve)
            .unwrap();
        assert_eq!(slot.relay_fence.incarnation.load(Ordering::Acquire), 3);
        assert_eq!(
            slot.relay_fence
                .ineligible_incarnation
                .load(Ordering::Acquire),
            3
        );
        assert!(!slot.relay_fence.allows(3));
        assert!(!replaced2.relay_fence.allows(3));

        // 4. FromCredential advances past an old ineligible mark
        let mut with_token = cred.clone();
        with_token.relay_origin = Some("https://relay.example.com".into());
        with_token.device_token = Some("tok".into());
        with_token.device_token_expires_at = Some(100);
        let cas3 = slot.load().current_cas_key().unwrap();
        let replaced3 = slot
            .replace_from_incumbent(with_token, cas3, RelayEligibility::FromCredential)
            .unwrap();
        assert_eq!(slot.relay_fence.incarnation.load(Ordering::Acquire), 4);
        assert!(slot.relay_fence.allows(4));
        assert!(replaced3.relay_fence.allows(4));

        // 5. Disable relay: Preserve keeps it disabled
        slot.disable_relay(); // advances to 5, disabled = true
        assert!(!slot.relay_fence.allows(5));
        let cas4 = slot.load().current_cas_key().unwrap();
        let replaced4 = slot
            .replace_from_incumbent(cred.clone(), cas4, RelayEligibility::Preserve)
            .unwrap();
        assert_eq!(slot.relay_fence.incarnation.load(Ordering::Acquire), 6);
        assert!(!slot.relay_fence.allows(6));
        assert!(!replaced4.relay_fence.allows(6));
    }

    #[test]
    fn rebuild_from_honors_access_credential_endpoints() {
        let cred = relay_credential();
        let client =
            Arc::new(ObserverClient::new(cred.clone(), Arc::new(AtomicBool::new(true))).unwrap());
        let mut new_cred = cred.clone();
        new_cred.endpoints = vec![EndpointAddr {
            host: "10.10.10.10".into(),
            port: 8888,
        }];
        let rebuilt = ObserverClient::rebuild_from(
            &client,
            new_cred.clone(),
            CasKey {
                pairing_generation: [0; 32],
                access_mutation_generation: 1,
            },
            2,
        )
        .unwrap();
        assert_eq!(rebuilt.credential().endpoints, new_cred.endpoints);

        // Cloned from slot with only relay fields changed retains original endpoints
        let mut relay_only_change = rebuilt.credential().clone();
        relay_only_change.relay_origin = None;
        relay_only_change.device_token = None;
        let rebuilt2 = ObserverClient::rebuild_from(
            &rebuilt,
            relay_only_change,
            CasKey {
                pairing_generation: [0; 32],
                access_mutation_generation: 2,
            },
            3,
        )
        .unwrap();
        assert_eq!(rebuilt2.credential().endpoints, new_cred.endpoints);
    }

    #[cfg(feature = "transport-tests")]
    #[tokio::test]
    async fn rejected_transaction_stops_relay_only_requests_before_any_relay_dial() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let relay_port = listener.local_addr().unwrap().port();
        let mut credential = relay_credential();
        credential.endpoints.clear();
        credential.relay_origin = Some(format!("http://127.0.0.1:{relay_port}"));
        let path = temp_pairing_path();
        save_credential(&path, &credential);
        let client = ObserverClient::new(credential, Arc::new(AtomicBool::new(true)))
            .unwrap()
            .with_state_path(path.clone());

        FS_FAIL_POINT.with(|fail_point| fail_point.set(1));
        let commit = client.token_transaction.commit(TokenCommitContext {
            token: "fresh-token",
            expires_at: 1_900_000_000,
            previous_token: "old-token",
            incarnation: 1,
        });
        FS_FAIL_POINT.with(|fail_point| fail_point.set(0));
        assert_eq!(commit, TokenCommit::Unchanged);
        assert_eq!(
            SharedRelayFence::permit(client.relay_fence.as_ref(), 1),
            RelayPermit::Disabled
        );
        assert!(matches!(
            client.system_status().await,
            Err(TransportError::RelayDisabled)
        ));
        assert!(
            tokio::time::timeout(Duration::from_millis(100), listener.accept())
                .await
                .is_err(),
            "relay-only request dialed after publication rejection"
        );
        let persisted = PairedState::load(&path).unwrap();
        assert_eq!(persisted.access_mutation_generation, 0);
        assert_eq!(
            persisted.credential.unwrap().device_token.as_deref(),
            Some("old-token")
        );
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
}

impl RelayFence {
    pub(crate) fn new(enabled: bool) -> Self {
        Self {
            disabled: AtomicBool::new(!enabled),
            retired: AtomicBool::new(false),
            incarnation: AtomicU64::new(1),
            ineligible_incarnation: AtomicU64::new(0),
            publication: Arc::new(std::sync::Mutex::new(())),
        }
    }

    pub(crate) fn allows(&self, incarnation: u64) -> bool {
        !self.retired.load(Ordering::Acquire)
            && !self.disabled.load(Ordering::Acquire)
            && self.incarnation.load(Ordering::Acquire) == incarnation
            && self.ineligible_incarnation.load(Ordering::Acquire) != incarnation
    }

    fn advance_from(&self, expected: u64, enabled: bool) -> Option<u64> {
        let next = expected.wrapping_add(1);
        self.incarnation
            .compare_exchange(expected, next, Ordering::AcqRel, Ordering::Acquire)
            .ok()?;
        self.disabled.store(!enabled, Ordering::Release);
        Some(next)
    }

    pub(crate) fn disable(&self) {
        self.disabled.store(true, Ordering::Release);
        self.incarnation.fetch_add(1, Ordering::AcqRel);
    }

    /// Fence relay for the current client incarnation after a publication
    /// rejection without changing the lifecycle incarnation.
    pub(crate) fn mark_relay_ineligible(&self, incarnation: u64) {
        self.ineligible_incarnation
            .store(incarnation, Ordering::Release);
    }
}

impl SharedRelayFence for RelayFence {
    fn permit(&self, incarnation: u64) -> RelayPermit {
        if self.retired.load(Ordering::Acquire) {
            RelayPermit::Retired
        } else if self.disabled.load(Ordering::Acquire)
            || self.ineligible_incarnation.load(Ordering::Acquire) == incarnation
        {
            RelayPermit::Disabled
        } else if self.incarnation.load(Ordering::Acquire) != incarnation {
            RelayPermit::Retired
        } else {
            RelayPermit::Allow
        }
    }

    fn with_publication(&self, body: &mut dyn FnMut()) {
        let _guard = self.publication.lock().unwrap();
        body();
    }
}

/// Policy for relay eligibility across an incumbent client replacement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelayEligibility {
    FromCredential,
    Preserve,
}

/// A thread-safe container for the active `ObserverClient` allowing atomic live replacement.
#[derive(Clone)]
pub struct ClientSlot {
    inner: Arc<std::sync::RwLock<Arc<ObserverClient>>>,
    relay_fence: Arc<RelayFence>,
}

impl ClientSlot {
    pub fn new(initial: Arc<ObserverClient>) -> Self {
        Self {
            relay_fence: initial.relay_fence.clone(),
            inner: Arc::new(std::sync::RwLock::new(initial)),
        }
    }

    pub fn is_retired(&self) -> bool {
        self.relay_fence.retired.load(Ordering::Acquire)
    }

    /// Serialize lifecycle transitions with a shared durable token publication.
    pub fn publication_owner(&self) -> Arc<std::sync::Mutex<()>> {
        self.relay_fence.publication.clone()
    }

    pub fn load(&self) -> Arc<ObserverClient> {
        self.inner.read().unwrap().clone()
    }

    pub fn replace(&self, new_client: Arc<ObserverClient>) {
        let mut guard = self.inner.write().unwrap();
        #[cfg(all(feature = "spl2", any(windows, test)))]
        if matches!(guard.transport, Channel::Keyed(_)) {
            return;
        }
        *guard = new_client;
    }

    /// Rebuild the sole live client from its incumbent while retaining the
    /// observer seam, state path, pairing identity, and shared relay fence.
    pub fn replace_from_incumbent(
        &self,
        credential: Credential,
        cas_key: CasKey,
        eligibility: RelayEligibility,
    ) -> Result<Arc<ObserverClient>, TransportError> {
        if self.relay_fence.retired.load(Ordering::Acquire) {
            return Err(TransportError::NotPaired);
        }
        loop {
            let incumbent = self.load();
            let current = self.relay_fence.incarnation.load(Ordering::Acquire);
            let was_disabled = self.relay_fence.disabled.load(Ordering::Acquire);
            let was_ineligible = self
                .relay_fence
                .ineligible_incarnation
                .load(Ordering::Acquire);
            let incarnation = current.wrapping_add(1);
            let enabled = match eligibility {
                RelayEligibility::FromCredential => {
                    credential.relay_origin.is_some() && credential.device_token.is_some()
                }
                RelayEligibility::Preserve => !was_disabled,
            };
            let replacement =
                ObserverClient::rebuild_from(&incumbent, credential.clone(), cas_key, incarnation)?;
            if self.relay_fence.retired.load(Ordering::Acquire) {
                return Err(TransportError::NotPaired);
            }
            if self.relay_fence.advance_from(current, enabled) != Some(incarnation) {
                continue;
            }
            // The caller holds publication_owner, the same mutex that records
            // the ineligible mark; advance_from still bumps the incarnation,
            // and the mark is retargeted onto the new one.
            if matches!(eligibility, RelayEligibility::Preserve) && was_ineligible == current {
                self.relay_fence.mark_relay_ineligible(incarnation);
            }
            let replacement = Arc::new(replacement);
            self.replace(replacement.clone());
            return Ok(replacement);
        }
    }

    /// Make relay unavailable before any durable operation. LAN remains usable.
    /// Permanently retire this slot's relay incarnation.
    /// A final local rename must observe the same client as the preceding owner gesture.
    pub fn publish_current(
        &self,
        client: &Arc<ObserverClient>,
        publish: impl FnOnce() -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        let guard = self.inner.read().unwrap();
        if self.is_retired() || !Arc::ptr_eq(client, &guard) {
            return Err(std::io::Error::other("changed"));
        }
        publish()
    }

    pub fn retire(&self) {
        let _guard = self.inner.write().unwrap();
        #[cfg(all(feature = "spl2", any(windows, test)))]
        if let Channel::Keyed(conn) = &_guard.transport {
            conn.owner.retire();
        }
        self.relay_fence.retired.store(true, Ordering::Release);
        self.relay_fence.disable();
    }

    pub fn disable_relay(&self) {
        self.relay_fence.disable();
    }

    #[cfg(any(test, feature = "transport-tests"))]
    pub fn mark_current_relay_ineligible_for_test(&self) {
        let incarnation = self.relay_fence.incarnation.load(Ordering::Acquire);
        self.relay_fence.mark_relay_ineligible(incarnation);
    }

    #[cfg(test)]
    pub(crate) fn current_incarnation(&self) -> u64 {
        self.relay_fence.incarnation.load(Ordering::Acquire)
    }

    #[cfg(test)]
    pub(crate) fn is_current_incarnation(&self) -> bool {
        self.relay_fence
            .allows(self.relay_fence.incarnation.load(Ordering::Acquire))
    }

    pub fn proxy_headers(&self, upstream_headers: &[(String, String)]) -> Vec<(String, String)> {
        self.load().proxy_headers(upstream_headers)
    }

    /// Why this pairing stopped reaching the journal, if it has: the journal
    /// refused this device (access denied), or other refusals went on too long.
    pub fn refusal_stop(&self) -> Option<HandshakeStop> {
        self.load().refusal_stop()
    }

    pub fn journal_identity(&self) -> JournalIdentity {
        self.load().journal_identity()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum RouteError {
    #[error("awaiting mark confirmation")]
    AwaitingConfirmation,
    #[error(transparent)]
    Transport(#[from] TransportError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SendMetadata {
    pub path: TransportPath,
    pub attempts: u32,
}

/// Link identity returned by the local loopback journal endpoint.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LinkIdentity {
    #[serde(default)]
    pub committed: bool,
    #[serde(default)]
    pub instance_id: Option<String>,
    #[serde(default)]
    pub mark: Option<observer_model::MarkRenderSpec>,
}

pub fn parse_link_identity(bytes: &[u8]) -> Result<LinkIdentity, TransportError> {
    Ok(serde_json::from_slice(bytes)?)
}

/// Accept a committed identity whose mark is the derivation for the expected instance.
///
/// A missing mark returns before any mark derivation. The derivation runs only to compare.
pub fn accept_link_identity(
    identity: &LinkIdentity,
    expected_instance_id: &str,
) -> Result<observer_model::MarkRenderSpec, TransportError> {
    let Some(mark) = identity.mark.clone() else {
        return Err(TransportError::Pairing("link identity mark missing".into()));
    };
    if !identity.committed {
        return Err(TransportError::Pairing(
            "link identity not committed".into(),
        ));
    }
    if identity.instance_id.as_deref() != Some(expected_instance_id) {
        return Err(TransportError::Pairing(
            "link identity instance ID mismatch".into(),
        ));
    }
    let expected = crate::unknown_journals::mark_spec_for_jid(expected_instance_id)
        .ok_or_else(|| TransportError::Pairing("unknown journal mark".into()))?;
    if mark != expected {
        return Err(TransportError::Pairing(
            "link identity mark does not match".into(),
        ));
    }
    Ok(mark)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourceAdvert {
    Available(Option<String>),
    Unsupported,
    Revoked,
}

/// Capability probe result for `GET /app/experiences/api/social/status`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SocialJoinCapability {
    /// HTTP 200 with a JSON object body — paired journal supports social invites.
    Supported,
    /// HTTP 404 or 501 — paired journal needs an update to support sharing.
    NeedsUpdate,
    /// HTTP 302 — paired journal is still setting up or restoring.
    NotReady,
    /// Transport failure, timeout, non-JSON 200, or any other HTTP status.
    Unreachable,
}

/// Classify a `GET /app/experiences/api/social/status` probe response without
/// following redirects.
pub fn classify_social_status_response(
    result: Result<&HttpResponse, &TransportError>,
) -> SocialJoinCapability {
    match result {
        Ok(response) => match response.status {
            200 => {
                let is_json_object = serde_json::from_slice::<serde_json::Value>(&response.body)
                    .ok()
                    .is_some_and(|value| value.is_object());
                if is_json_object {
                    SocialJoinCapability::Supported
                } else {
                    SocialJoinCapability::Unreachable
                }
            }
            404 | 501 => SocialJoinCapability::NeedsUpdate,
            302 => SocialJoinCapability::NotReady,
            _ => SocialJoinCapability::Unreachable,
        },
        Err(_) => SocialJoinCapability::Unreachable,
    }
}

#[cfg(all(feature = "spl2", any(windows, test)))]
mod keyed;

enum Channel {
    Legacy(Box<spl_transport::TransportClient>),
    #[cfg(all(feature = "spl2", any(windows, test)))]
    Keyed(Box<keyed::Connection>),
}

/// An observer talking to its paired journal over framed-mTLS.
pub struct ObserverClient {
    source_advert: watch::Sender<Option<SourceAdvert>>,
    status_flight: std::sync::Mutex<std::sync::Weak<tokio::sync::OnceCell<HttpResponse>>>,
    credential: Credential,
    boundary_counter: AtomicU64,
    /// Optional persisted pairing state path for best-effort refreshed-token write-back.
    state_path: Arc<std::sync::Mutex<Option<PathBuf>>>,
    /// CAS key tracking the pairing and access mutation generation.
    pub(crate) cas_key: Arc<std::sync::Mutex<Option<CasKey>>>,
    /// Optional operation-scoped observation seam. `None` in the GUI.
    observer: ObserverHandle,
    relay_fence: Arc<RelayFence>,
    pub(crate) token_transaction: Arc<WindowsTokenTransaction>,
    transport: Channel,
    /// Relay-only operations share the publication transaction and lifecycle fence.
    relay_transport: Option<spl_transport::TransportClient>,
    /// Access/address GETs reserve time for relay after a bounded LAN leg.
    post_connect_lan_transports: Vec<spl_transport::TransportClient>,
    /// Handshake refusals for this pairing, kept across access rebuilds.
    refusals: Arc<std::sync::Mutex<RefusalTracker>>,
    gate: Arc<AtomicBool>,
    gate_notify: Arc<tokio::sync::Notify>,
    transfer_activity: Arc<TransferActivityWindow>,
}

fn lan_unreachable(error: &RequestError) -> bool {
    matches!(
        error,
        RequestError::Transport(
            spl_transport::TransportError::Io(_)
                | spl_transport::TransportError::Tls(_)
                | spl_transport::TransportError::UnknownJournal(_)
                | spl_transport::TransportError::NoEndpoint
        )
    )
}

impl ObserverClient {
    /// Build the Windows adapter around the shared transport client.
    pub fn new(credential: Credential, gate: Arc<AtomicBool>) -> Result<Self, TransportError> {
        let pairing_gen = pairing_generation(&credential.client_cert_pem);
        let relay_enabled = credential.relay_origin.is_some() && credential.device_token.is_some();
        Self::build(
            credential,
            Arc::new(std::sync::Mutex::new(None)),
            Arc::new(std::sync::Mutex::new(Some(CasKey {
                pairing_generation: pairing_gen,
                access_mutation_generation: 0,
            }))),
            None,
            Arc::new(RelayFence::new(relay_enabled)),
            1,
            Arc::new(std::sync::Mutex::new(RefusalTracker::new())),
            watch::channel(None).0,
            gate,
            Arc::new(tokio::sync::Notify::new()),
            Arc::new(TransferActivityWindow::new()),
        )
    }

    pub fn with_transfer_activity(mut self, window: Arc<TransferActivityWindow>) -> Self {
        self.transfer_activity = window;
        self
    }

    pub fn transfer_activity(&self) -> Arc<TransferActivityWindow> {
        Arc::clone(&self.transfer_activity)
    }

    pub fn open_gate(&self) {
        self.gate.store(true, Ordering::Release);
        self.gate_notify.notify_waiters();
    }

    pub(crate) fn gate_notify(&self) -> Arc<tokio::sync::Notify> {
        Arc::clone(&self.gate_notify)
    }

    pub fn gate_open(&self) -> bool {
        #[cfg(all(feature = "spl2", any(windows, test)))]
        if let Channel::Keyed(conn) = &self.transport {
            return conn.owner.is_active();
        }
        self.gate.load(Ordering::Acquire)
    }

    pub(crate) fn keyed_current(&self) -> bool {
        #[cfg(all(feature = "spl2", any(windows, test)))]
        if let Channel::Keyed(conn) = &self.transport {
            return conn.owner.is_current();
        }
        true
    }

    #[allow(clippy::too_many_arguments)]
    fn build(
        credential: Credential,
        state_path: Arc<std::sync::Mutex<Option<PathBuf>>>,
        cas_key: Arc<std::sync::Mutex<Option<CasKey>>>,
        observer: ObserverHandle,
        relay_fence: Arc<RelayFence>,
        incarnation: u64,
        refusals: Arc<std::sync::Mutex<RefusalTracker>>,
        source_advert: watch::Sender<Option<SourceAdvert>>,
        gate: Arc<AtomicBool>,
        gate_notify: Arc<tokio::sync::Notify>,
        transfer_activity: Arc<TransferActivityWindow>,
    ) -> Result<Self, TransportError> {
        let transaction = Arc::new(WindowsTokenTransaction::new(
            state_path.clone(),
            cas_key.clone(),
            pairing_generation(&credential.client_cert_pem),
            relay_fence.clone(),
            incarnation,
        ));
        let publication = TokenPublication {
            transaction: transaction.clone(),
            fence: Some(relay_fence.clone()),
            incarnation,
        };
        let shared_credential = windows_to_shared_credential(&credential);
        let relay_transport = if matches!(
            (shared_credential.relay_origin.as_deref(), shared_credential.device_token.as_deref()),
            (Some(origin), Some(token)) if !origin.is_empty() && !token.is_empty()
        ) {
            let mut relay_credential = shared_credential.clone();
            relay_credential.endpoints.clear();
            relay_credential.local_endpoints = None;
            Some(
                spl_transport::TransportClient::new_relay_only_with_publication(
                    relay_credential,
                    publication.clone(),
                )
                .map_err(map_shared_error)?,
            )
        } else {
            None
        };
        // Separate clients keep a refusal from an earlier address observable
        // before another address can spend the remaining LAN budget.
        let mut post_connect_lan_transports = Vec::new();
        if relay_transport.is_some() {
            for endpoint in &shared_credential.endpoints {
                let mut lan_credential = shared_credential.clone();
                lan_credential.endpoints = vec![endpoint.clone()];
                lan_credential.local_endpoints = None;
                lan_credential.relay_origin = None;
                lan_credential.device_token = None;
                lan_credential.device_token_expires_at = None;
                post_connect_lan_transports.push(
                    spl_transport::TransportClient::new_with_publication(
                        lan_credential,
                        publication.clone(),
                    )
                    .map_err(map_shared_error)?,
                );
            }
        }
        let transport = if !shared_credential.endpoints.is_empty() {
            spl_transport::TransportClient::new_with_publication(shared_credential, publication)
        } else if matches!(
            (
                shared_credential.relay_origin.as_deref(),
                shared_credential.device_token.as_deref()
            ),
            (Some(origin), Some(token)) if !origin.is_empty() && !token.is_empty()
        ) {
            spl_transport::TransportClient::new_relay_only_with_publication(
                shared_credential,
                publication,
            )
        } else {
            return Err(TransportError::NoEndpoint);
        }
        .map_err(map_shared_error)?;

        Ok(Self {
            source_advert,
            status_flight: Default::default(),
            credential,
            boundary_counter: AtomicU64::new(1),
            state_path,
            cas_key,
            observer,
            relay_fence,
            token_transaction: transaction,
            transport: Channel::Legacy(Box::new(transport)),
            relay_transport,
            post_connect_lan_transports,
            refusals,
            gate,
            gate_notify,
            transfer_activity,
        })
    }

    fn rebuild_from(
        incumbent: &ObserverClient,
        access_credential: Credential,
        cas_key: CasKey,
        incarnation: u64,
    ) -> Result<Self, TransportError> {
        if incumbent.transport_client().is_none() {
            return Err(TransportError::NoEndpoint);
        }
        // Access updates must not replace pairing material. This is also what
        // makes a held pre-replacement client unambiguously retired.
        let mut credential = incumbent.credential.clone();
        credential.endpoints = access_credential.endpoints;
        credential.relay_origin = access_credential.relay_origin;
        credential.device_token = access_credential.device_token;
        credential.device_token_expires_at = access_credential.device_token_expires_at;
        Self::build(
            credential,
            incumbent.state_path.clone(),
            Arc::new(std::sync::Mutex::new(Some(cas_key))),
            incumbent.observer.clone(),
            incumbent.relay_fence.clone(),
            incarnation,
            incumbent.refusals.clone(),
            incumbent.source_advert.clone(),
            incumbent.gate.clone(),
            incumbent.gate_notify.clone(),
            incumbent.transfer_activity.clone(),
        )
    }

    /// Why this pairing stopped reaching the journal, if it has.
    pub fn refusal_stop(&self) -> Option<HandshakeStop> {
        self.refusals.lock().unwrap().stop()
    }

    /// Feed one request's outcome to the pairing's refusal rule. Any answer from
    /// the journal proves it accepted this device; a local fence denial is not
    /// an attempt at all.
    fn note_attempt(&self, result: &Result<RequestOutcome, RequestError>) {
        let mut refusals = self.refusals.lock().unwrap();
        match result {
            Ok(_) => refusals.accepted(),
            Err(RequestError::Transport(error) | RequestError::ReplayUnsafe(error)) => {
                if refusals.failed(HandshakeFailure::classify(error)).is_some() {
                    drop(refusals);
                    self.note_source_advert(SourceAdvert::Revoked);
                }
            }
            Err(_) => {}
        }
    }

    pub(crate) fn note_streamed_attempt(
        &self,
        status: &spl_transport::journal_bridge::JournalBridgeStatus,
        answered: bool,
    ) -> Option<HandshakeStop> {
        let mut refusals = self.refusals.lock().unwrap();
        if let Some(failure) = status.last_failure {
            refusals.failed(failure);
        } else if answered {
            refusals.accepted();
        }
        let stop = refusals.stop();
        drop(refusals);
        if stop.is_some() {
            self.note_source_advert(SourceAdvert::Revoked);
        }
        stop
    }

    /// Access the underlying credential.
    pub fn credential(&self) -> &Credential {
        &self.credential
    }

    pub(crate) fn transport_client(&self) -> Option<&spl_transport::TransportClient> {
        match &self.transport {
            Channel::Legacy(client) => Some(client),
            #[cfg(all(feature = "spl2", any(windows, test)))]
            Channel::Keyed(_) => None,
        }
    }

    pub(crate) fn keyed_relay(&self) -> Option<bool> {
        match &self.transport {
            Channel::Legacy(_) => None,
            #[cfg(all(feature = "spl2", any(windows, test)))]
            Channel::Keyed(conn) => Some(conn.relay),
        }
    }

    pub(crate) async fn open_carrier(
        &self,
        observer: Option<&spl_transport::OperationObserver>,
    ) -> Result<spl_transport::DialedCarrier, spl_transport::CarrierOpenError> {
        match &self.transport {
            Channel::Legacy(client) => client.open_carrier(observer).await,
            #[cfg(all(feature = "spl2", any(windows, test)))]
            Channel::Keyed(conn) => {
                use spl_transport::journal_bridge::CarrierOpener;
                conn.owner
                    .dial_carrier()
                    .await
                    .map_err(spl_transport::CarrierOpenError::Transport)
            }
        }
    }

    pub(crate) fn operation_observer(&self) -> Option<&spl_transport::observe::OperationObserver> {
        self.observer.as_deref()
    }

    /// Attach the initial CAS key to this client instance.
    pub fn with_cas_key(self, cas_key: CasKey) -> Self {
        *self.cas_key.lock().unwrap() = Some(cas_key);
        self
    }

    /// Get the current CAS key known to this client.
    pub fn current_cas_key(&self) -> Option<CasKey> {
        *self.cas_key.lock().unwrap()
    }

    pub async fn get_clients_self(&self) -> Result<HttpResponse, TransportError> {
        self.post_connect_response(OrdinaryRequest::ClientsSelfGet, self.v3_headers(), &[])
            .await
    }

    /// List authorized journal devices for the replacement picker.
    pub async fn list_paired_devices(
        &self,
    ) -> Result<Vec<crate::device_metadata::PairedDevice>, TransportError> {
        let response = self
            .post_connect_response(OrdinaryRequest::ClientsListGet, self.v3_headers(), &[])
            .await?;
        if response.status != 200 {
            return Err(TransportError::Rejected {
                status: response.status,
                body: String::from_utf8_lossy(&response.body).into_owned(),
            });
        }
        crate::device_metadata::parse_paired_devices(&response.body)
            .map_err(|_| TransportError::CredentialMalformed)
    }

    pub async fn put_clients_self(&self, body: &[u8]) -> Result<HttpResponse, TransportError> {
        let mut headers = self.v3_headers();
        headers.push(("content-type".to_string(), "application/json".to_string()));
        self.post_connect_response(OrdinaryRequest::ClientsSelfPut, headers, body)
            .await
    }

    pub async fn get_relay_access(&self) -> Result<HttpResponse, TransportError> {
        self.post_connect_response(OrdinaryRequest::RelayAccessGet, self.v3_headers(), &[])
            .await
    }

    pub async fn get_local_endpoints(&self) -> Result<HttpResponse, TransportError> {
        self.post_connect_response(OrdinaryRequest::LocalEndpointsGet, self.v3_headers(), &[])
            .await
    }

    pub(crate) async fn get_local_endpoints_routed(
        &self,
    ) -> Result<(HttpResponse, TransportPath), TransportError> {
        let (response, meta) = self
            .post_connect_exchange(OrdinaryRequest::LocalEndpointsGet, self.v3_headers(), &[])
            .await?;
        Ok((response, meta.path))
    }

    pub async fn get_migration_state(&self) -> Result<HttpResponse, TransportError> {
        self.post_connect_response(OrdinaryRequest::MigrationStateGet, self.v3_headers(), &[])
            .await
    }

    pub async fn put_migration_decision(
        &self,
        body: &[u8],
    ) -> Result<HttpResponse, TransportError> {
        let mut headers = self.v3_headers();
        headers.push(("content-type".to_string(), "application/json".to_string()));
        self.post_connect_response(OrdinaryRequest::MigrationDecisionPut, headers, body)
            .await
    }

    /// Read the host About resource without attaching identity or query data.
    pub async fn system_about(&self) -> Result<HttpResponse, TransportError> {
        self.post_connect_response(OrdinaryRequest::SystemAboutGet, self.v3_headers(), &[])
            .await
    }

    /// Read the local loopback journal identity before gate confirmation.
    pub async fn get_link_identity(&self) -> Result<LinkIdentity, TransportError> {
        if self.credential.endpoints.is_empty() {
            return Err(TransportError::NoEndpoint);
        }
        for ep in &self.credential.endpoints {
            match ep.host.parse::<std::net::Ipv4Addr>() {
                Ok(ip) if ip.is_loopback() => {}
                _ => return Err(TransportError::NoEndpoint),
            }
        }

        let mut lan_credential = crate::pairing::windows_to_shared_credential(&self.credential);
        lan_credential.local_endpoints = None;
        lan_credential.relay_origin = None;
        lan_credential.device_token = None;
        lan_credential.device_token_expires_at = None;

        let publication = TokenPublication {
            transaction: self.token_transaction.clone(),
            fence: Some(self.relay_fence.clone()),
            incarnation: self.relay_fence.incarnation.load(Ordering::Acquire),
        };

        let direct_client =
            spl_transport::TransportClient::new_with_publication(lan_credential, publication)
                .map_err(map_shared_error)?;

        let spec = OrdinaryRequest::LinkIdentityGet.spec();
        let options = spl_transport::request::RequestOptions {
            response_cap: spec.response_cap,
            replay: spec.replay,
            observer: self.observer.as_deref(),
        };

        let outcome = direct_client
            .request(
                spec.method,
                spec.path_pattern,
                &self.v3_headers(),
                &[],
                options,
            )
            .await
            .map_err(map_request_error)?;

        if outcome.response.status != 200 {
            return Err(TransportError::Rejected {
                status: outcome.response.status,
                body: String::from_utf8_lossy(&outcome.response.body).into_owned(),
            });
        }

        parse_link_identity(&outcome.response.body)
    }

    /// Attach the persisted pairing state path for best-effort relay token refresh write-back.
    pub fn with_state_path(self, path: PathBuf) -> Self {
        self.token_transaction.set_state_path(path);
        self
    }

    /// Attach an operation-scoped shared observation seam.
    pub fn with_observer(mut self, observer: ObserverHandle) -> Self {
        self.observer = observer;
        self
    }

    pub fn home_label(&self) -> &str {
        &self.credential.home_label
    }

    pub fn journal_identity(&self) -> JournalIdentity {
        JournalIdentity::from_credential(&self.credential)
    }

    pub async fn retire_client(&self, client_id: &str) -> Result<(), TransportError> {
        let (response, _) = match self
            .ordinary_request(
                OrdinaryRequest::ClientsRetireDelete,
                Some(client_id),
                &self.v3_headers(),
                b"",
            )
            .await
        {
            Ok(res) => res,
            Err(RouteError::Transport(e)) => return Err(e),
            Err(RouteError::AwaitingConfirmation) => {
                return Err(TransportError::Io(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "awaiting mark confirmation",
                )));
            }
        };
        if response.status == 200 || response.status == 204 || response.status == 404 {
            Ok(())
        } else {
            Err(TransportError::Rejected {
                status: response.status,
                body: response.body_text(),
            })
        }
    }

    /// Upload one segment's files with the protocol-v3 envelope. `segment` is
    /// `HHMMSS_LEN`, `day` is `YYYYMMDD`. `zone` is the lookup that produced
    /// those keys; `None` leaves the envelope without a `meta` key.
    pub async fn ingest(
        &self,
        segment: &str,
        day: &str,
        files: Vec<FilePart>,
        zone: Option<&LocalZone>,
    ) -> Result<(IngestResponse, SendMetadata), RouteError> {
        self.ingest_capture(segment, day, files, zone, &[]).await
    }

    /// [`Self::ingest`] that also says where the segment's audio came from
    /// (`microphone`, `computer`), as its seal recorded it.
    pub async fn ingest_capture(
        &self,
        segment: &str,
        day: &str,
        files: Vec<FilePart>,
        zone: Option<&LocalZone>,
        audio_sources: &[String],
    ) -> Result<(IngestResponse, SendMetadata), RouteError> {
        let mut request = self
            .multipart(segment, day, files)?
            .with_audio_sources(audio_sources);
        if let Some(zone) = zone {
            request = request.with_zone(zone);
        }
        self.send_ingest(request).await
    }

    /// [`Self::ingest`] into a device sub-stream (`source`, e.g. `browser`);
    /// `None` is the primary capture stream.
    pub async fn ingest_source(
        &self,
        segment: &str,
        day: &str,
        files: Vec<FilePart>,
        zone: Option<&LocalZone>,
        source: Option<&str>,
    ) -> Result<(IngestResponse, SendMetadata), RouteError> {
        let mut request = self.multipart(segment, day, files)?;
        if let Some(zone) = zone {
            request = request.with_zone(zone);
        }
        if let Some(source) = source {
            request = request.with_source(source);
        }
        self.send_ingest(request).await
    }

    /// Upload one screenshot into the `screenshots` sub-stream. `day` and
    /// `segment` are the capture second in its own offset, which
    /// `captured_at` carries, so no zone is sent beside it.
    pub async fn ingest_screenshot(
        &self,
        segment: &str,
        day: &str,
        file: FilePart,
        captured_at: &str,
        taken_from: &str,
    ) -> Result<(IngestResponse, SendMetadata), RouteError> {
        let request = self
            .multipart(segment, day, vec![file])?
            .with_source("screenshots")
            .with_screenshot(captured_at, taken_from);
        self.send_ingest(request).await
    }

    /// Upload one five-minute watched-folder segment (activity JSONL plus any
    /// companion content parts) into the `folder` sub-stream.
    pub async fn ingest_folder(
        &self,
        segment: &str,
        day: &str,
        files: Vec<FilePart>,
        folder: FolderMeta,
    ) -> Result<(IngestResponse, SendMetadata), RouteError> {
        let request = self
            .multipart(segment, day, files)?
            .with_source("folder")
            .with_folder(folder);
        self.send_ingest(request).await
    }

    /// Upload one five-minute watched-folder segment and also return any raw
    /// `metadata_ack` JSON value without letting a malformed `metadata_ack`
    /// break an accepted `200` ingest response.
    pub async fn ingest_folder_with_ack(
        &self,
        segment: &str,
        day: &str,
        files: Vec<FilePart>,
        folder: FolderMeta,
    ) -> Result<(IngestResponse, Option<serde_json::Value>, SendMetadata), RouteError> {
        let request = self
            .multipart(segment, day, files)?
            .with_source("folder")
            .with_folder(folder);
        let (response, metadata) = self.send_ingest_raw(request).await?;
        let metadata_ack = serde_json::from_slice::<serde_json::Value>(&response.body)
            .ok()
            .and_then(|v| v.get("metadata_ack").cloned());
        let parsed = self.parse_ingest_response(response)?;
        Ok((parsed, metadata_ack, metadata))
    }

    /// Upload one selected collection photo (`library_photo.jpg` or
    /// `photo_original.<ext>`) into the `photos` sub-stream, returning the raw
    /// HTTP status and body so receipt and conflict handling stays lossless.
    pub async fn ingest_photo_raw(
        &self,
        segment: &str,
        day: &str,
        file: FilePart,
        meta_photo: serde_json::Value,
    ) -> Result<(HttpResponse, SendMetadata), RouteError> {
        let request = self
            .multipart(segment, day, vec![file])?
            .with_source("photos")
            .with_photo(meta_photo);
        self.send_ingest_raw(request).await
    }

    fn multipart(
        &self,
        segment: &str,
        day: &str,
        files: Vec<FilePart>,
    ) -> Result<IngestMultipart, RouteError> {
        let boundary = self.next_boundary();
        Ok(IngestMultipart::new(boundary, day, segment, files)
            .map_err(|error| TransportError::Ingest(error.to_string()))?)
    }

    async fn send_ingest_raw(
        &self,
        request: IngestMultipart,
    ) -> Result<(HttpResponse, SendMetadata), RouteError> {
        let body = request.serialize().map_err(TransportError::from)?;

        let mut headers = self.v3_headers();
        headers.push(("Content-Type".to_string(), request.content_type()));

        let _transfer_guard = self.transfer_activity.begin_transfer();
        let result = self
            .ordinary_request(OrdinaryRequest::IngestPost, None, &headers, &body)
            .await;
        if let Ok((ref response, _)) = result {
            let accepted_status = response.status == 200
                && serde_json::from_slice::<serde_json::Value>(&response.body)
                    .ok()
                    .and_then(|v| v.get("status")?.as_str().map(str::to_owned))
                    .is_some_and(|s| matches!(s.as_str(), "ok" | "duplicate" | "collision"));
            if accepted_status {
                self.transfer_activity
                    .record_transferred_bytes(body.len() as u64);
            }
        }
        result
    }

    async fn send_ingest(
        &self,
        request: IngestMultipart,
    ) -> Result<(IngestResponse, SendMetadata), RouteError> {
        let (response, metadata) = self.send_ingest_raw(request).await?;
        let parsed = self.parse_ingest_response(response)?;
        Ok((parsed, metadata))
    }

    /// Read the root manifest used by protocol-v3 custody proof.
    pub async fn ingest_manifest(&self) -> Result<(IngestManifest, SendMetadata), RouteError> {
        let headers = self.v3_headers();
        let (response, metadata) = self
            .ordinary_request(OrdinaryRequest::IngestManifestGet, None, &headers, b"")
            .await?;
        Ok((self.parse_v3_read(response)?, metadata))
    }

    /// Read one day manifest used by protocol-v3 custody proof.
    pub async fn ingest_manifest_day(
        &self,
        day: &str,
    ) -> Result<(DayManifest, SendMetadata), RouteError> {
        let headers = self.v3_headers();
        let (response, metadata) = self
            .ordinary_request(
                OrdinaryRequest::IngestManifestDayGet,
                Some(day),
                &headers,
                b"",
            )
            .await?;
        Ok((self.parse_v3_read(response)?, metadata))
    }

    /// Read the protocol-v3 segments envelope for one day.
    pub async fn list_segments(
        &self,
        day: &str,
    ) -> Result<(SegmentsEnvelope, SendMetadata), RouteError> {
        let headers = self.v3_headers();
        let (response, metadata) = self
            .ordinary_request(
                OrdinaryRequest::IngestSegmentsDayGet,
                Some(day),
                &headers,
                b"",
            )
            .await?;
        Ok((self.parse_v3_read(response)?, metadata))
    }

    pub fn source_advert(&self) -> Option<SourceAdvert> {
        self.source_advert.borrow().clone()
    }

    pub fn subscribe_source_advert(&self) -> watch::Receiver<Option<SourceAdvert>> {
        self.source_advert.subscribe()
    }

    fn note_source_advert(&self, advert: SourceAdvert) {
        if !self.gate_open() {
            return;
        }
        let revoked = advert == SourceAdvert::Revoked;
        let changed = self.source_advert.send_if_modified(|current| {
            if *current == Some(SourceAdvert::Revoked) || current.as_ref() == Some(&advert) {
                return false;
            }
            *current = Some(advert);
            true
        });
        if revoked && changed {
            let path = self.state_path.lock().unwrap().clone();
            if let Some(path) = path {
                if let Err(error) = crate::shared_sources::store(
                    &path,
                    &self.journal_identity().client_cert_sha256,
                    Some(crate::shared_sources::Cached::Revoked),
                ) {
                    tracing::warn!(%error, "could not clear revoked sources");
                }
            }
        }
    }

    /// Concurrent status readers share the in-flight read. After it finishes
    /// the next caller reads the journal again.
    async fn status_response(&self) -> Result<HttpResponse, TransportError> {
        let flight = {
            let mut slot = self.status_flight.lock().unwrap();
            slot.upgrade().unwrap_or_else(|| {
                let flight = Arc::new(tokio::sync::OnceCell::new());
                *slot = Arc::downgrade(&flight);
                flight
            })
        };
        let response = flight.get_or_try_init(|| async {
            let mut headers = self.v3_headers();
            headers.push(("Cache-Control".into(), "no-cache".into()));
            let response = self
                .post_connect_response(OrdinaryRequest::SystemStatusGet, headers, b"")
                .await?;
            let advert = match response.status {
                200 => serde_json::from_slice::<serde_json::Value>(&response.body)
                    .ok()
                    .filter(|v| v.is_object())
                    .map(|v| {
                        if capabilities_from_status(&v)
                            .iter()
                            .any(|c| c == "shared_sources")
                        {
                            SourceAdvert::Available(v["sources_rev"].as_str().map(str::to_owned))
                        } else {
                            SourceAdvert::Unsupported
                        }
                    }),
                404 => Some(SourceAdvert::Unsupported),
                _ => None,
            };
            if let Some(advert) = advert {
                self.note_source_advert(advert);
            }
            Ok::<_, TransportError>(response)
        });
        tokio::time::timeout(Duration::from_secs(5), response)
            .await
            .map_err(|_| {
                TransportError::Io(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "system_status request timed out",
                ))
            })?
            .cloned()
    }

    pub async fn status_document(&self) -> Result<serde_json::Value, TransportError> {
        let response = self.status_response().await?;
        if response.status != 200 {
            return Err(TransportError::Rejected {
                status: response.status,
                body: response.body_text(),
            });
        }
        Ok(serde_json::from_slice(&response.body)?)
    }

    pub async fn system_status(&self) -> Result<String, TransportError> {
        let parsed: SystemStatusResponse = serde_json::from_value(self.status_document().await?)?;
        let version = parsed.version.current;
        if version.trim().is_empty()
            || version.len() > 128
            || version
                .chars()
                .any(|c| c.is_control() || c == '\u{2028}' || c == '\u{2029}')
        {
            return Err(TransportError::Rejected {
                status: 200,
                body: "malformed version string".into(),
            });
        }
        Ok(version)
    }

    pub async fn system_capabilities(&self) -> Result<Vec<String>, TransportError> {
        Ok(capabilities_from_status(&self.status_document().await?))
    }

    pub async fn shared_sources(
        &self,
        declaration: Option<&[u8]>,
    ) -> Result<HttpResponse, TransportError> {
        if self.relay_fence.retired.load(Ordering::Acquire)
            || self.source_advert() == Some(SourceAdvert::Revoked)
        {
            return Err(TransportError::NotPaired);
        }
        let mut headers = self.v3_headers();
        let route = if declaration.is_some() {
            headers.push(("Content-Type".into(), "application/json".into()));
            OrdinaryRequest::SelfSourcesPut
        } else {
            OrdinaryRequest::KnownSourcesGet
        };
        self.post_connect_response(route, headers, declaration.unwrap_or_default())
            .await
    }

    /// The vaults this journal has from other devices. A journal without the
    /// route answers 404, which the caller reads as an empty list.
    pub async fn obsidian_vaults(&self) -> Result<HttpResponse, RouteError> {
        let headers = self.v3_headers();
        let (response, _) = self
            .ordinary_request(OrdinaryRequest::ObsidianVaultsGet, None, &headers, b"")
            .await?;
        Ok(response)
    }

    /// Facets available for optional folder assignment (`GET /app/devices/ingest/folder/facets`).
    pub async fn folder_facets(&self) -> Result<HttpResponse, RouteError> {
        let headers = self.v3_headers();
        let (response, _) = self
            .ordinary_request(OrdinaryRequest::FolderFacetsGet, None, &headers, b"")
            .await?;
        Ok(response)
    }

    /// Journal-published supported file types (`GET /app/devices/ingest/folder/supported`).
    pub async fn folder_supported(&self) -> Result<HttpResponse, RouteError> {
        let headers = self.v3_headers();
        let (response, _) = self
            .ordinary_request(OrdinaryRequest::FolderSupportedGet, None, &headers, b"")
            .await?;
        Ok(response)
    }

    /// Non-money backfill estimate (`POST /app/devices/ingest/folder/estimate`).
    pub async fn folder_estimate(&self, body: &[u8]) -> Result<HttpResponse, RouteError> {
        let mut headers = self.v3_headers();
        headers.push(("Content-Type".into(), "application/json".into()));
        let (response, _) = self
            .ordinary_request(OrdinaryRequest::FolderEstimatePost, None, &headers, body)
            .await?;
        Ok(response)
    }

    /// Start a shared folder-photo metadata scan (`POST /app/devices/ingest/folder/photos/scan/start`).
    /// Protocol-version header attached to the eight scoped
    /// `/app/devices/ingest/folder/photos/*` routes.
    pub const FOLDER_PHOTOS_HEADER_NAME: &'static str = "X-Solstone-Folder-Photos";
    /// Value for [`Self::FOLDER_PHOTOS_HEADER_NAME`].
    pub const FOLDER_PHOTOS_HEADER_VALUE: &'static str = "2";

    fn folder_photos_headers(&self) -> Vec<(String, String)> {
        let mut headers = self.v3_headers();
        headers.push((
            Self::FOLDER_PHOTOS_HEADER_NAME.into(),
            Self::FOLDER_PHOTOS_HEADER_VALUE.into(),
        ));
        headers
    }

    pub async fn folder_photos_scan_start(&self, body: &[u8]) -> Result<HttpResponse, RouteError> {
        let mut headers = self.folder_photos_headers();
        headers.push(("Content-Type".into(), "application/json".into()));
        let (response, _) = self
            .ordinary_request(
                OrdinaryRequest::FolderPhotosScanStartPost,
                None,
                &headers,
                body,
            )
            .await?;
        Ok(response)
    }

    /// Submit one folder-photo metadata scan batch (`POST /app/devices/ingest/folder/photos/scan/batch`).
    pub async fn folder_photos_scan_batch(&self, body: &[u8]) -> Result<HttpResponse, RouteError> {
        let mut headers = self.folder_photos_headers();
        headers.push(("Content-Type".into(), "application/json".into()));
        let (response, _) = self
            .ordinary_request(
                OrdinaryRequest::FolderPhotosScanBatchPost,
                None,
                &headers,
                body,
            )
            .await?;
        Ok(response)
    }

    /// Finish a folder-photo metadata scan (`POST /app/devices/ingest/folder/photos/scan/finish`).
    pub async fn folder_photos_scan_finish(&self, body: &[u8]) -> Result<HttpResponse, RouteError> {
        let mut headers = self.folder_photos_headers();
        headers.push(("Content-Type".into(), "application/json".into()));
        let (response, _) = self
            .ordinary_request(
                OrdinaryRequest::FolderPhotosScanFinishPost,
                None,
                &headers,
                body,
            )
            .await?;
        Ok(response)
    }

    /// Submit incremental folder-photo metadata changes (`POST /app/devices/ingest/folder/photos/scan/changes`).
    pub async fn folder_photos_scan_changes(
        &self,
        body: &[u8],
    ) -> Result<HttpResponse, RouteError> {
        let mut headers = self.folder_photos_headers();
        headers.push(("Content-Type".into(), "application/json".into()));
        let (response, _) = self
            .ordinary_request(
                OrdinaryRequest::FolderPhotosScanChangesPost,
                None,
                &headers,
                body,
            )
            .await?;
        Ok(response)
    }

    /// Report folder-photo access/attention status or hydrate collection identity (`POST /app/devices/ingest/folder/photos/status`).
    pub async fn folder_photos_status(&self, body: &[u8]) -> Result<HttpResponse, RouteError> {
        let mut headers = self.folder_photos_headers();
        headers.push(("Content-Type".into(), "application/json".into()));
        let (response, _) = self
            .ordinary_request(
                OrdinaryRequest::FolderPhotosStatusPost,
                None,
                &headers,
                body,
            )
            .await?;
        Ok(response)
    }

    /// Apply folder-photo configuration (`POST /app/devices/ingest/folder/photos/configure`).
    pub async fn folder_photos_configure(&self, body: &[u8]) -> Result<HttpResponse, RouteError> {
        let mut headers = self.folder_photos_headers();
        headers.push(("Content-Type".into(), "application/json".into()));
        let (response, _) = self
            .ordinary_request(
                OrdinaryRequest::FolderPhotosConfigurePost,
                None,
                &headers,
                body,
            )
            .await?;
        Ok(response)
    }

    /// Poll leased wanted photo items (`GET /app/devices/ingest/folder/photos/wanted?folder_id=...&limit=...`).
    pub async fn folder_photos_wanted(
        &self,
        folder_id: &str,
        limit: usize,
    ) -> Result<HttpResponse, RouteError> {
        let query = format!(
            "folder_id={}&limit={}",
            percent_encode_query_component(folder_id),
            limit.clamp(1, 100)
        );
        let headers = self.folder_photos_headers();
        let (response, _) = self
            .ordinary_request(
                OrdinaryRequest::FolderPhotosWantedGet,
                Some(&query),
                &headers,
                b"",
            )
            .await?;
        Ok(response)
    }

    /// Report a non-copy resolution for a leased wanted photo (`POST /app/devices/ingest/folder/photos/non-copy`).
    pub async fn folder_photos_non_copy(&self, body: &[u8]) -> Result<HttpResponse, RouteError> {
        let mut headers = self.folder_photos_headers();
        headers.push(("Content-Type".into(), "application/json".into()));
        let (response, _) = self
            .ordinary_request(
                OrdinaryRequest::FolderPhotosNonCopyPost,
                None,
                &headers,
                body,
            )
            .await?;
        Ok(response)
    }

    /// One liveness check: ask the journal for its status, bounded by the
    /// check timeout. Any answer proves the journal is reachable over this
    /// pairing; what it says does not matter here. Each check is one fresh dial.
    pub async fn check_journal(&self) -> Result<(), TransportError> {
        self.status_response().await.map(|_| ())
    }

    /// Probe whether the paired journal can open a social space invite
    /// (`GET /app/experiences/api/social/status`).
    ///
    /// Uses `Cache-Control: no-cache`, never follows redirects, enforces the
    /// bounded response cap, and bounds total wait time.
    pub async fn probe_social_status(&self) -> SocialJoinCapability {
        let mut headers = self.v3_headers();
        headers.push(("Cache-Control".into(), "no-cache".into()));
        let request = self.post_connect_response(OrdinaryRequest::SocialStatusGet, headers, b"");
        let result = match tokio::time::timeout(Duration::from_secs(10), request).await {
            Ok(result) => result,
            Err(_) => Err(TransportError::Io(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "social_status request timed out",
            ))),
        };
        classify_social_status_response(result.as_ref())
    }

    pub async fn sources_catalog(&self) -> crate::sources_catalog::SourcesCatalogReply {
        let headers = self.sources_catalog_headers(observer_model::i18n::locale());
        let request = self.post_connect_response(OrdinaryRequest::SourcesCatalogGet, headers, b"");
        let result = match tokio::time::timeout(Duration::from_secs(10), request).await {
            Ok(result) => result,
            Err(_) => Err(TransportError::Io(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "sources_catalog request timed out",
            ))),
        };
        crate::sources_catalog::classify_sources_catalog_response(result.as_ref())
    }

    /// `GET /app/tiles/api/pins`, conditional on the revision status last
    /// gave. A `403` here only means tiles aren't available to this device
    /// now: it never touches the pairing.
    pub async fn tile_pins(&self, revision: Option<&str>) -> crate::tile_pins::PinsReply {
        let mut headers = self.v3_headers();
        headers.push(("Accept".into(), "application/json".into()));
        headers.push(("Cache-Control".into(), "no-cache".into()));
        if let Some(rev) = revision {
            headers.push(("If-None-Match".into(), format!("\"{rev}\"")));
        }
        let result = self
            .tile_request(OrdinaryRequest::TilePinsGet, None, headers, b"")
            .await;
        crate::tile_pins::classify_pins(result.as_ref())
    }

    /// One icon's bytes by CID, checked against its declared raster type, the
    /// card's caps and the CID itself. `None` for anything else.
    pub async fn tile_icon(&self, cid: &str, content_type: &str) -> Option<Vec<u8>> {
        if !crate::tile_pins::is_cid(cid) {
            return None;
        }
        let mut headers = self.v3_headers();
        headers.push(("Accept".into(), "application/octet-stream".into()));
        let response = self
            .tile_request(OrdinaryRequest::TileBlobGet, Some(cid), headers, b"")
            .await
            .ok()?;
        let ok = response.status == 200
            && crate::tile_pins::icon_bytes_ok(content_type, &response.body)
            && crate::tile_pins::icon_matches_cid(cid, &response.body);
        if response.status == 200 && !ok {
            tracing::debug!(cid, "tile icon refused");
        }
        ok.then_some(response.body)
    }

    /// `PUT /app/tiles/api/tiles/{id}/pin` with `{"pinned": false}`.
    pub async fn unpin_tile(&self, tile_id: &str) -> crate::tile_pins::UnpinReply {
        if !crate::tile_pins::is_tile_id(tile_id) {
            return crate::tile_pins::UnpinReply::Failed;
        }
        let mut headers = self.v3_headers();
        headers.push(("Content-Type".into(), "application/json".into()));
        let result = self
            .tile_request(
                OrdinaryRequest::TilePinPut,
                Some(tile_id),
                headers,
                br#"{"pinned":false}"#,
            )
            .await;
        crate::tile_pins::classify_unpin(result.as_ref())
    }

    async fn tile_request(
        &self,
        route: OrdinaryRequest,
        target: Option<&str>,
        headers: Vec<(String, String)>,
        body: &[u8],
    ) -> Result<HttpResponse, TransportError> {
        self.request_within(route, target, headers, body, Duration::from_secs(10))
            .await
    }

    /// The tile view's package descriptor, read fresh every open.
    pub async fn tile_package(&self, tile_id: &str) -> Result<HttpResponse, TransportError> {
        if !crate::tile_pins::is_tile_id(tile_id) {
            return Err(invalid_tile_target());
        }
        let mut headers = self.v3_headers();
        headers.push(("Accept".into(), "application/json".into()));
        headers.push(("Cache-Control".into(), "no-cache".into()));
        self.tile_request(OrdinaryRequest::TilePackageGet, Some(tile_id), headers, b"")
            .await
    }

    /// A package manifest's exact bytes by CID. The caller verifies the CID.
    pub async fn tile_manifest(&self, cid: &str) -> Result<HttpResponse, TransportError> {
        if !crate::tile_pins::is_cid(cid) {
            return Err(invalid_tile_target());
        }
        let mut headers = self.v3_headers();
        headers.push(("Accept".into(), "application/cbor".into()));
        self.request_within(
            OrdinaryRequest::TileManifestGet,
            Some(cid),
            headers,
            b"",
            Duration::from_secs(30),
        )
        .await
    }

    /// One package resource by CID, assembled or streamed by its declared
    /// size. The caller verifies the bytes against the CID.
    pub async fn tile_asset(
        self: &Arc<Self>,
        cid: &str,
        size: u64,
    ) -> Result<HttpResponse, TransportError> {
        if !crate::tile_pins::is_cid(cid) {
            return Err(invalid_tile_target());
        }
        match crate::tile_view::blob_fetch(size) {
            None => Err(invalid_tile_target()),
            Some(crate::tile_view::BlobFetch::Assembled) => {
                let mut headers = self.v3_headers();
                headers.push(("Accept".into(), "application/octet-stream".into()));
                self.request_within(
                    OrdinaryRequest::TileAssetGet,
                    Some(cid),
                    headers,
                    b"",
                    Duration::from_secs(60),
                )
                .await
            }
            Some(crate::tile_view::BlobFetch::Streamed) => {
                let path = OrdinaryRequest::TileAssetGet.path(None, Some(cid));
                let cap = usize::try_from(crate::tile_view::MAX_ASSET_BYTES)
                    .expect("asset bound fits usize");
                tokio::time::timeout(
                    Duration::from_secs(120),
                    crate::streamed_request::get(Arc::clone(self), &path, cap),
                )
                .await
                .unwrap_or_else(|_| {
                    Err(RouteError::Transport(TransportError::Io(
                        std::io::Error::new(std::io::ErrorKind::TimedOut, "request timed out"),
                    )))
                })
                .map_err(|error| match error {
                    RouteError::Transport(error) => error,
                    RouteError::AwaitingConfirmation => awaiting_confirmation(),
                })
            }
        }
    }

    /// `POST /app/tiles/api/sessions/open {tile_id}`.
    pub async fn tile_session_open(&self, tile_id: &str) -> Result<HttpResponse, TransportError> {
        if !crate::tile_pins::is_tile_id(tile_id) {
            return Err(invalid_tile_target());
        }
        let mut headers = self.v3_headers();
        headers.push(("Content-Type".into(), "application/json".into()));
        let body = serde_json::to_vec(&serde_json::json!({ "tile_id": tile_id }))?;
        self.tile_request(OrdinaryRequest::TileSessionOpen, None, headers, &body)
            .await
    }

    /// One relayed tile request, byte for byte. Never cached.
    pub async fn tile_session_data(
        &self,
        session_id: &str,
        request: &[u8],
    ) -> Result<HttpResponse, TransportError> {
        if !is_tile_session_id(session_id) {
            return Err(invalid_tile_target());
        }
        let mut headers = self.v3_headers();
        headers.push(("Content-Type".into(), "application/json".into()));
        headers.push(("Cache-Control".into(), "no-store".into()));
        self.request_within(
            OrdinaryRequest::TileSessionData,
            Some(session_id),
            headers,
            request,
            Duration::from_secs(30),
        )
        .await
    }

    /// End a tile session. Best effort: the journal also expires idle ones.
    pub async fn tile_session_close(
        &self,
        session_id: &str,
    ) -> Result<HttpResponse, TransportError> {
        if !is_tile_session_id(session_id) {
            return Err(invalid_tile_target());
        }
        self.tile_request(
            OrdinaryRequest::TileSessionClose,
            Some(session_id),
            self.v3_headers(),
            b"",
        )
        .await
    }

    pub async fn glow_bundle(&self) -> Result<HttpResponse, TransportError> {
        let mut headers = self.v3_headers();
        headers.push(("Cache-Control".into(), "no-store".into()));
        self.request_within(
            OrdinaryRequest::GlowBundle,
            None,
            headers,
            &[],
            Duration::from_secs(30),
        )
        .await
    }

    pub async fn glow_send(
        &self,
        finish: bool,
        body: &[u8],
        session: Option<&str>,
    ) -> Result<HttpResponse, TransportError> {
        let mut headers = self.v3_headers();
        headers.push(("Content-Type".into(), "application/json".into()));
        let route = if finish {
            if let Some(id) = session {
                headers.push(("X-Solstone-Glow-Session".into(), id.into()));
            }
            OrdinaryRequest::GlowFinish
        } else {
            OrdinaryRequest::GlowPart
        };
        let _transfer_guard = self.transfer_activity.begin_transfer();
        let result = self
            .request_within(route, None, headers, body, Duration::from_secs(90))
            .await;
        if let Ok(ref response) = result {
            if response.is_success() {
                self.transfer_activity
                    .record_transferred_bytes(body.len() as u64);
            }
        }
        result
    }

    async fn request_within(
        &self,
        route: OrdinaryRequest,
        target: Option<&str>,
        headers: Vec<(String, String)>,
        body: &[u8],
        within: Duration,
    ) -> Result<HttpResponse, TransportError> {
        let request = async {
            match self.ordinary_request(route, target, &headers, body).await {
                Ok((response, _)) => Ok(response),
                Err(RouteError::Transport(e)) => Err(e),
                Err(RouteError::AwaitingConfirmation) => Err(awaiting_confirmation()),
            }
        };
        tokio::time::timeout(within, request)
            .await
            .unwrap_or_else(|_| {
                Err(TransportError::Io(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "tiles request timed out",
                )))
            })
    }

    fn sources_catalog_headers(&self, locale: &str) -> Vec<(String, String)> {
        let mut headers = self.v3_headers();
        headers.push(("Accept".into(), "application/json".into()));
        headers.push(("Cache-Control".into(), "no-cache".into()));
        append_locale_header(&mut headers, locale);
        headers
    }

    pub(crate) fn v3_headers(&self) -> Vec<(String, String)> {
        v3_headers()
    }

    async fn post_connect_exchange(
        &self,
        route: OrdinaryRequest,
        headers: Vec<(String, String)>,
        body: &[u8],
    ) -> Result<(HttpResponse, SendMetadata), TransportError> {
        let (response, meta) = match self.ordinary_request(route, None, &headers, body).await {
            Ok(res) => res,
            Err(RouteError::Transport(e)) => return Err(e),
            Err(RouteError::AwaitingConfirmation) => {
                return Err(TransportError::Io(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "awaiting mark confirmation",
                )));
            }
        };
        let limit = route.spec().response_cap;
        if response.body.len() > limit {
            return Err(TransportError::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("response body exceeds {limit} byte limit"),
            )));
        }
        Ok((response, meta))
    }

    async fn post_connect_response(
        &self,
        route: OrdinaryRequest,
        headers: Vec<(String, String)>,
        body: &[u8],
    ) -> Result<HttpResponse, TransportError> {
        let (response, _) = self.post_connect_exchange(route, headers, body).await?;
        Ok(response)
    }

    async fn bounded_post_connect_read(
        &self,
        route: OrdinaryRequest,
        headers: &[(String, String)],
        options: RequestOptions<'_>,
    ) -> Result<RequestOutcome, RequestError> {
        let spec = route.spec();
        let path = route.path(None, None);
        let Some(relay) = self
            .relay_transport
            .as_ref()
            .filter(|_| !self.post_connect_lan_transports.is_empty())
        else {
            return self
                .transport_client()
                .ok_or(spl_transport::TransportError::NoEndpoint)?
                .request(spec.method, &path, headers, &[], options)
                .await;
        };
        // Both routes are read-only. Writes keep the shared transport's
        // ForbidAfterWrite policy and are never cancelled for fallback.
        let lan_observer = spl_transport::OperationObserver::new_unshared();
        let lan_options = RequestOptions {
            observer: Some(&lan_observer),
            ..options.clone()
        };
        let endpoint_budget = POST_CONNECT_LAN_TIMEOUT
            / u32::try_from(self.post_connect_lan_transports.len()).unwrap_or(u32::MAX);
        let timeout_error = || {
            RequestError::Transport(spl_transport::TransportError::Io(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "post-connect LAN read timed out",
            )))
        };
        let result = tokio::time::timeout(POST_CONNECT_LAN_TIMEOUT, async {
            let mut last_error = RequestError::Transport(spl_transport::TransportError::NoEndpoint);
            for lan in &self.post_connect_lan_transports {
                // Give every saved address a turn inside the shared LAN budget.
                let result = tokio::time::timeout(
                    endpoint_budget,
                    lan.request(spec.method, &path, headers, &[], lan_options.clone()),
                )
                .await
                .unwrap_or_else(|_| Err(timeout_error()));
                match result {
                    Err(error) if lan_unreachable(&error) => last_error = error,
                    other => return other,
                }
            }
            Err(last_error)
        })
        .await
        .unwrap_or_else(|_| Err(timeout_error()));
        let snapshot = lan_observer.snapshot();
        if let Some(observer) = options.observer {
            for _ in 0..snapshot.dial_attempts {
                observer.record_dial_attempt();
            }
            for _ in 0..snapshot.direct_successes {
                observer.record_direct_success();
            }
            observer.record_request_bytes(snapshot.request_bytes_sent);
            if snapshot.close_completed {
                observer.record_close_completed();
            }
            if let Some(path) = snapshot.selected_path {
                observer.record_selected_path(path);
            }
        }
        match result {
            Err(error) if lan_unreachable(&error) => relay
                .request(spec.method, &path, headers, &[], options)
                .await
                .map(|mut outcome| {
                    outcome.attempts = outcome
                        .attempts
                        .saturating_add(u32::try_from(snapshot.dial_attempts).unwrap_or(u32::MAX));
                    outcome
                }),
            Ok(mut outcome) => {
                outcome.attempts = u32::try_from(snapshot.dial_attempts).unwrap_or(u32::MAX);
                Ok(outcome)
            }
            // A certificate refusal, response cap or other terminal
            // error remains terminal; relay is not a way around it.
            other => other,
        }
    }

    pub(crate) fn notices_changes_query(generation: &str, since: u64, wait_secs: u64) -> String {
        let wait_secs = wait_secs.min(25);
        format!(
            "generation={}&since={}&wait={wait_secs}",
            percent_encode_query_component(generation),
            percent_encode_query_component(&since.to_string()),
        )
    }

    pub async fn notices_ready(&self) -> Result<HttpResponse, RouteError> {
        let headers = self.v3_headers();
        let (response, _) = self
            .ordinary_request(OrdinaryRequest::NoticesReadyGet, None, &headers, b"")
            .await?;
        Ok(response)
    }

    pub async fn notices_list(
        &self,
        limit: u64,
        cursor: Option<&str>,
    ) -> Result<HttpResponse, RouteError> {
        let limit = limit.clamp(1, 50);
        let mut query = format!("limit={limit}");
        if let Some(cursor) = cursor {
            query.push_str("&cursor=");
            query.push_str(&percent_encode_query_component(cursor));
        }
        let headers = self.v3_headers();
        let (response, _) = self
            .ordinary_request(OrdinaryRequest::NoticesListGet, Some(&query), &headers, b"")
            .await?;
        Ok(response)
    }

    pub async fn notices_item(&self, id: &str) -> Result<HttpResponse, RouteError> {
        let headers = self.v3_headers();
        let (response, _) = self
            .ordinary_request(OrdinaryRequest::NoticesItemGet, Some(id), &headers, b"")
            .await?;
        Ok(response)
    }

    pub async fn notices_changes(
        &self,
        generation: &str,
        since: u64,
        wait_secs: u64,
    ) -> Result<HttpResponse, RouteError> {
        let query = Self::notices_changes_query(generation, since, wait_secs);
        let headers = self.v3_headers();
        let (response, _) = self
            .ordinary_request(
                OrdinaryRequest::NoticesChangesGet,
                Some(&query),
                &headers,
                b"",
            )
            .await?;
        Ok(response)
    }

    pub async fn notices_device(&self, body: &[u8]) -> Result<HttpResponse, RouteError> {
        let mut headers = self.v3_headers();
        headers.push(("Content-Type".into(), "application/json".into()));
        headers.push(("Accept".into(), "application/json".into()));
        let (response, _) = self
            .ordinary_request(OrdinaryRequest::NoticesDevicePost, None, &headers, body)
            .await?;
        Ok(response)
    }

    pub(crate) fn ordinary_request_path(route: OrdinaryRequest, target: Option<&str>) -> String {
        match route {
            OrdinaryRequest::IngestManifestDayGet | OrdinaryRequest::IngestSegmentsDayGet => {
                route.path(target, None)
            }
            OrdinaryRequest::ClientsRetireDelete
            | OrdinaryRequest::ImportStatusGet
            | OrdinaryRequest::ImportUploadAbortDelete
            | OrdinaryRequest::FolderPhotosWantedGet
            | OrdinaryRequest::TileBlobGet
            | OrdinaryRequest::TilePinPut
            | OrdinaryRequest::TilePackageGet
            | OrdinaryRequest::TileManifestGet
            | OrdinaryRequest::TileAssetGet
            | OrdinaryRequest::TileSessionData
            | OrdinaryRequest::TileSessionClose
            | OrdinaryRequest::NoticesItemGet
            | OrdinaryRequest::NoticesListGet
            | OrdinaryRequest::NoticesChangesGet => route.path(None, target),
            _ => route.path(None, None),
        }
    }

    pub(crate) async fn ordinary_request(
        &self,
        route: OrdinaryRequest,
        target: Option<&str>,
        headers: &[(String, String)],
        body: &[u8],
    ) -> Result<(HttpResponse, SendMetadata), RouteError> {
        debug_assert_eq!(OrdinaryRequest::ALL.len(), 54);
        let spec = route.spec();
        if spec.gated && !self.gate_open() {
            return Err(RouteError::AwaitingConfirmation);
        }
        let path = Self::ordinary_request_path(route, target);
        let observer = self.observer.clone();
        // A stopped pairing does not dial: the journal refused this device, or
        // other refusals went on too long. Re-pairing builds a new client.
        if let Some(stop) = self.refusal_stop() {
            return Err(RouteError::Transport(map_shared_error(stop.error())));
        }
        #[cfg(all(feature = "spl2", any(windows, test)))]
        if let Channel::Keyed(conn) = &self.transport {
            if matches!(
                route,
                OrdinaryRequest::RelayAccessGet | OrdinaryRequest::LocalEndpointsGet
            ) {
                return Err(TransportError::NoEndpoint.into());
            }
            return conn
                .request(spec.method, &path, headers, body, spec.response_cap)
                .await;
        }
        let legacy = self.transport_client().ok_or(TransportError::NoEndpoint)?;
        let transport = if matches!(route, OrdinaryRequest::ClientsRetireDelete) {
            self.relay_transport.as_ref().unwrap_or(legacy)
        } else {
            legacy
        };
        let options = RequestOptions {
            response_cap: spec.response_cap,
            replay: spec.replay,
            observer: observer.as_deref(),
        };
        let result = if matches!(
            route,
            OrdinaryRequest::RelayAccessGet
                | OrdinaryRequest::LocalEndpointsGet
                | OrdinaryRequest::SocialStatusGet
                | OrdinaryRequest::SourcesCatalogGet
        ) {
            self.bounded_post_connect_read(route, headers, options)
                .await
        } else {
            transport
                .request(spec.method, &path, headers, body, options)
                .await
        };
        self.note_attempt(&result);
        let RequestOutcome {
            response,
            path: selected_path,
            attempts,
        } = result.map_err(|e| RouteError::Transport(map_request_error(e)))?;
        // A refusal from a pairing-scoped registry or status read retires
        // this pairing's registry immediately, even if another read is in flight.
        if response.status == 403 && forbidden_revokes_pairing(route) {
            self.note_source_advert(SourceAdvert::Revoked);
        }
        let path = map_selected_path(selected_path);
        Ok((
            HttpResponse {
                status: response.status,
                headers: response.headers,
                body: response.body,
            },
            SendMetadata { path, attempts },
        ))
    }

    fn parse_v3_read<T: serde::de::DeserializeOwned>(
        &self,
        response: HttpResponse,
    ) -> Result<T, TransportError> {
        if !response.is_success() {
            return Err(TransportError::Rejected {
                status: response.status,
                body: response.body_text(),
            });
        }
        Ok(serde_json::from_slice(&response.body)?)
    }

    fn parse_ingest_response(
        &self,
        response: HttpResponse,
    ) -> Result<IngestResponse, TransportError> {
        // The v3 status vocabulary is parsed only on its documented response
        // statuses: accepted variants on 200, conflict on 409, and failed on
        // 500. Every other HTTP status remains an attributable server rejection.
        if !matches!(response.status, 200 | 409 | 500) {
            return Err(TransportError::Rejected {
                status: response.status,
                body: response.body_text(),
            });
        }
        let status = response.status;
        let body_text = response.body_text();
        let parsed: IngestResponse = match serde_json::from_slice(&response.body) {
            Ok(p) => p,
            Err(_) => {
                return Err(TransportError::Rejected {
                    status,
                    body: body_text,
                });
            }
        };
        let expected_status = match parsed.status {
            IngestStatus::Ok | IngestStatus::Duplicate | IngestStatus::Collision => 200,
            IngestStatus::Conflict => 409,
            IngestStatus::Failed => 500,
        };
        if status != expected_status {
            return Err(TransportError::Rejected {
                status,
                body: format!("ingest status does not match HTTP status {status}"),
            });
        }
        Ok(parsed)
    }

    pub(crate) fn proxy_headers(
        &self,
        browser_headers: &[(String, String)],
    ) -> Vec<(String, String)> {
        bridge_headers(self.v3_headers(), browser_headers)
    }

    fn next_boundary(&self) -> String {
        let n = self.boundary_counter.fetch_add(1, Ordering::Relaxed);
        format!("----solstonewindowsboundary{n}")
    }
}

fn map_selected_path(selected_path: SelectedPath) -> TransportPath {
    match selected_path {
        SelectedPath::Direct => TransportPath::Direct,
        SelectedPath::Relay => TransportPath::Relay,
    }
}

const LOCALE_HEADER: &str = "X-Solstone-Locale";

pub(crate) fn v3_headers() -> Vec<(String, String)> {
    vec![(
        PROTOCOL_VERSION_HEADER.to_string(),
        OBSERVER_PROTOCOL_VERSION.to_string(),
    )]
}

pub(crate) fn bridge_headers(
    mut headers: Vec<(String, String)>,
    browser_headers: &[(String, String)],
) -> Vec<(String, String)> {
    headers.extend(
        browser_headers
            .iter()
            .filter(|(name, _)| !is_observer_auth_header(name))
            .cloned(),
    );
    append_locale_header(&mut headers, observer_model::i18n::locale());
    headers
}

fn is_observer_auth_header(name: &str) -> bool {
    name.eq_ignore_ascii_case("authorization")
        || name.eq_ignore_ascii_case(OBSERVER_HANDLE_HEADER)
        || name.eq_ignore_ascii_case(PROTOCOL_VERSION_HEADER)
}

fn non_english_locale(tag: &str) -> Option<&str> {
    if tag.is_empty() || tag.eq_ignore_ascii_case("en-US") || tag.eq_ignore_ascii_case("en") {
        None
    } else {
        Some(tag)
    }
}

fn append_locale_header(headers: &mut Vec<(String, String)>, locale: &str) {
    let Some(tag) = non_english_locale(locale) else {
        return;
    };
    if !headers
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case(LOCALE_HEADER))
    {
        headers.push((LOCALE_HEADER.to_string(), tag.to_string()));
    }
}

fn invalid_tile_target() -> TransportError {
    TransportError::Io(std::io::Error::new(
        std::io::ErrorKind::InvalidInput,
        "invalid tiles target",
    ))
}

fn awaiting_confirmation() -> TransportError {
    TransportError::Io(std::io::Error::new(
        std::io::ErrorKind::PermissionDenied,
        "awaiting mark confirmation",
    ))
}

fn is_tile_session_id(id: &str) -> bool {
    (1..=128).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

/// Which routes read a `403` as this pairing being refused. The tiles routes
/// never do: the journal refuses them to a pairing peer, and that only means
/// tiles aren't available to this device now.
fn forbidden_revokes_pairing(route: OrdinaryRequest) -> bool {
    matches!(
        route,
        OrdinaryRequest::SelfSourcesPut
            | OrdinaryRequest::KnownSourcesGet
            | OrdinaryRequest::SystemStatusGet
            | OrdinaryRequest::ClientsSelfGet
            | OrdinaryRequest::SourcesCatalogGet
            | OrdinaryRequest::FolderPhotosScanStartPost
            | OrdinaryRequest::FolderPhotosScanBatchPost
            | OrdinaryRequest::FolderPhotosScanFinishPost
            | OrdinaryRequest::FolderPhotosScanChangesPost
            | OrdinaryRequest::FolderPhotosStatusPost
            | OrdinaryRequest::FolderPhotosConfigurePost
            | OrdinaryRequest::FolderPhotosWantedGet
            | OrdinaryRequest::FolderPhotosNonCopyPost
    )
}

fn percent_encode_query_component(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for byte in raw.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn capabilities_from_status(status: &serde_json::Value) -> Vec<String> {
    status
        .get("capabilities")
        .and_then(serde_json::Value::as_array)
        .map(|values| {
            values
                .iter()
                .filter_map(|value| value.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

#[derive(serde::Deserialize)]
struct SystemStatusResponse {
    version: SystemStatusVersion,
}

#[derive(serde::Deserialize)]
struct SystemStatusVersion {
    current: String,
}

#[cfg(test)]
mod notice_path_tests {
    use super::ObserverClient;
    use crate::ordinary_request::OrdinaryRequest;

    #[test]
    fn item_and_changes_paths_are_what_the_transport_receives() {
        let id = "0123456789abcdef0123456789abcdef";
        let item = ObserverClient::ordinary_request_path(OrdinaryRequest::NoticesItemGet, Some(id));
        assert_eq!(item, format!("/api/notifications/{id}"));
        assert!(!item.contains("<id>"));
        let query = ObserverClient::notices_changes_query("a&b", 10, 25);
        assert_eq!(query, "generation=a%26b&since=10&wait=25");
        assert_eq!(
            ObserverClient::ordinary_request_path(OrdinaryRequest::NoticesChangesGet, Some(&query)),
            "/api/notifications/changes?generation=a%26b&since=10&wait=25"
        );
        assert_eq!(
            ObserverClient::ordinary_request_path(OrdinaryRequest::NoticesReadyGet, None),
            "/app/notifications/ready.json"
        );
        assert_eq!(
            ObserverClient::ordinary_request_path(OrdinaryRequest::NoticesDevicePost, None),
            "/api/notifications/device"
        );
        assert!(!super::forbidden_revokes_pairing(
            OrdinaryRequest::NoticesDevicePost
        ));
    }
}

#[cfg(test)]
mod link_identity_tests {
    use super::{accept_link_identity, parse_link_identity, LinkIdentity};

    const JID: &str = "f30ed159-ef46-8e9c-913f-e49f0fe7d201";

    #[test]
    fn missing_null_malformed_wrong_neutral_and_one_match() {
        let mark = crate::unknown_journals::mark_spec_for_jid(JID).expect("valid journal id");

        let missing = parse_link_identity(
            br#"{"committed":true,"instance_id":"f30ed159-ef46-8e9c-913f-e49f0fe7d201"}"#,
        )
        .unwrap();
        assert!(missing.mark.is_none());
        assert!(accept_link_identity(&missing, JID).is_err());

        let null_mark = parse_link_identity(
            br#"{"committed":true,"instance_id":"f30ed159-ef46-8e9c-913f-e49f0fe7d201","mark":null}"#,
        )
        .unwrap();
        assert!(null_mark.mark.is_none());
        assert!(accept_link_identity(&null_mark, JID).is_err());

        assert!(parse_link_identity(
            br#"{"committed":true,"instance_id":"f30ed159-ef46-8e9c-913f-e49f0fe7d201","mark":{"icon1":"bad"}}"#
        )
        .is_err());

        let mut wrong = mark.clone();
        wrong.words = ["no".into(), "match".into()];
        assert!(accept_link_identity(
            &LinkIdentity {
                committed: true,
                instance_id: Some(JID.to_string()),
                mark: Some(wrong),
            },
            JID,
        )
        .is_err());

        let neutral =
            parse_link_identity(br#"{"committed":false,"instance_id":null,"mark":null}"#).unwrap();
        assert!(!neutral.committed);
        assert!(neutral.instance_id.is_none());
        assert!(accept_link_identity(&neutral, JID).is_err());

        assert!(accept_link_identity(
            &LinkIdentity {
                committed: true,
                instance_id: Some("other".into()),
                mark: Some(mark.clone()),
            },
            JID,
        )
        .is_err());

        assert_eq!(
            accept_link_identity(
                &LinkIdentity {
                    committed: true,
                    instance_id: Some(JID.to_string()),
                    mark: Some(mark.clone()),
                },
                JID,
            )
            .unwrap(),
            mark
        );
    }

    #[test]
    fn social_status_response_classification_table() {
        use super::{classify_social_status_response, SocialJoinCapability};
        use crate::TransportError;
        use spl_core::http::HttpResponse;

        let resp = |status: u16, body: &[u8]| HttpResponse {
            status,
            headers: Vec::new(),
            body: body.to_vec(),
        };

        assert_eq!(
            classify_social_status_response(Ok(&resp(200, br#"{"enabled":true}"#))),
            SocialJoinCapability::Supported
        );
        assert_eq!(
            classify_social_status_response(Ok(&resp(200, b"{}"))),
            SocialJoinCapability::Supported
        );
        for non_json in [
            b"".as_slice(),
            b"<html>fallback</html>".as_slice(),
            b"[]".as_slice(),
            b"true".as_slice(),
            b"not json".as_slice(),
        ] {
            assert_eq!(
                classify_social_status_response(Ok(&resp(200, non_json))),
                SocialJoinCapability::Unreachable
            );
        }
        assert_eq!(
            classify_social_status_response(Ok(&resp(404, b"not found"))),
            SocialJoinCapability::NeedsUpdate
        );
        assert_eq!(
            classify_social_status_response(Ok(&resp(501, b"not implemented"))),
            SocialJoinCapability::NeedsUpdate
        );
        assert_eq!(
            classify_social_status_response(Ok(&resp(302, b""))),
            SocialJoinCapability::NotReady
        );
        for other in [301, 307, 400, 401, 403, 500, 502, 503] {
            assert_eq!(
                classify_social_status_response(Ok(&resp(other, b""))),
                SocialJoinCapability::Unreachable,
                "status {other}"
            );
        }
        for err in [
            TransportError::NoEndpoint,
            TransportError::Tls("refused".into()),
            TransportError::Io(std::io::Error::new(std::io::ErrorKind::TimedOut, "timeout")),
        ] {
            assert_eq!(
                classify_social_status_response(Err(&err)),
                SocialJoinCapability::Unreachable
            );
        }
    }

    #[test]
    fn append_locale_header_forwards_non_english_without_duplicating() {
        use super::{append_locale_header, LOCALE_HEADER};

        for english_or_empty in ["en-US", "en", "EN-us", "EN", ""] {
            let mut headers = vec![("Accept".to_string(), "text/html".to_string())];
            append_locale_header(&mut headers, english_or_empty);
            assert_eq!(
                headers,
                vec![("Accept".to_string(), "text/html".to_string())],
                "expected no locale header for {english_or_empty:?}"
            );
        }

        for locale in ["te", "es-419", "en-XA", "ar"] {
            let mut headers = vec![("Accept".to_string(), "text/html".to_string())];
            append_locale_header(&mut headers, locale);
            assert_eq!(
                headers,
                vec![
                    ("Accept".to_string(), "text/html".to_string()),
                    (LOCALE_HEADER.to_string(), locale.to_string()),
                ],
                "expected locale header for {locale:?}"
            );
        }

        for (existing_name, existing_value) in [
            ("X-Solstone-Locale", "fr"),
            ("x-solstone-locale", "en"),
            ("X-SOLSTONE-LOCALE", "en-US"),
        ] {
            let mut headers = vec![
                ("Accept".to_string(), "application/json".to_string()),
                (existing_name.to_string(), existing_value.to_string()),
            ];
            append_locale_header(&mut headers, "te");
            assert_eq!(
                headers,
                vec![
                    ("Accept".to_string(), "application/json".to_string()),
                    (existing_name.to_string(), existing_value.to_string()),
                ],
                "expected existing {existing_name}={existing_value} preserved without duplication"
            );
        }
    }

    #[test]
    fn sources_catalog_headers_include_json_accept_cache_control_and_non_english_locale() {
        use super::{append_locale_header, LOCALE_HEADER};
        use observer_pl::{OBSERVER_PROTOCOL_VERSION, PROTOCOL_VERSION_HEADER};

        let build = |locale: &str| {
            let mut headers = vec![
                (
                    PROTOCOL_VERSION_HEADER.to_string(),
                    OBSERVER_PROTOCOL_VERSION.to_string(),
                ),
                ("Accept".to_string(), "application/json".to_string()),
                ("Cache-Control".to_string(), "no-cache".to_string()),
            ];
            append_locale_header(&mut headers, locale);
            headers
        };

        let en = build("en-US");
        assert!(!en
            .iter()
            .any(|(name, _)| name.eq_ignore_ascii_case(LOCALE_HEADER)));
        assert!(en
            .iter()
            .any(|(name, value)| name == "Accept" && value == "application/json"));
        assert!(en
            .iter()
            .any(|(name, value)| name == "Cache-Control" && value == "no-cache"));

        let es = build("es-419");
        assert!(es
            .iter()
            .any(|(name, value)| name == LOCALE_HEADER && value == "es-419"));
    }
}

#[cfg(test)]
mod tile_route_tests {
    use super::forbidden_revokes_pairing;
    use crate::ordinary_request::OrdinaryRequest;

    #[test]
    fn a_tiles_403_never_revokes_the_pairing() {
        for route in [
            OrdinaryRequest::TilePinsGet,
            OrdinaryRequest::TileBlobGet,
            OrdinaryRequest::TilePinPut,
            OrdinaryRequest::TilePackageGet,
            OrdinaryRequest::TileManifestGet,
            OrdinaryRequest::TileAssetGet,
            OrdinaryRequest::TileSessionOpen,
            OrdinaryRequest::TileSessionData,
            OrdinaryRequest::TileSessionClose,
        ] {
            assert!(!forbidden_revokes_pairing(route), "{route:?}");
        }
        // The registry and status reads keep their existing refusal.
        assert!(forbidden_revokes_pairing(OrdinaryRequest::SystemStatusGet));
        assert!(forbidden_revokes_pairing(
            OrdinaryRequest::SourcesCatalogGet
        ));
    }
}
