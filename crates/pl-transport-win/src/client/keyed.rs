// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! A private, listenerless bridge for ordinary app requests. File and browser
//! bridges share this same owner and its retirement boundary.
use super::*;
use crate::enrollment::traffic::Owner;
use spl_core::{bridge::BridgeNames, http};
use spl_transport::journal_bridge::{
    start_authenticated, AuthenticatedBridgeConfig, AuthenticatedBridgeHandle,
};

pub(super) struct Connection {
    pub owner: Arc<Owner>,
    bridge: AuthenticatedBridgeHandle,
    pub relay: bool,
}

impl Connection {
    pub async fn request(
        &self,
        method: &str,
        path: &str,
        headers: &[(String, String)],
        body: &[u8],
        cap: usize,
    ) -> Result<(HttpResponse, SendMetadata), RouteError> {
        if !self.owner.is_active() {
            return Err(TransportError::NoEndpoint.into());
        }
        let head = http::build_request_head(method, path, headers, body.len());
        let (local, bridge) = tokio::io::duplex(64 * 1024);
        let response = tokio::time::timeout(Duration::from_secs(90), async {
            self.bridge
                .authenticated_connections()
                .serve(bridge)
                .await
                .map_err(|_| TransportError::NoEndpoint)?;
            crate::streamed_request::exchange(local, &head, body, body.len() as u64, cap).await
        })
        .await
        .map_err(|_| TransportError::NoEndpoint)??;
        // A local bridge failure can produce HTTP 502 even before admission.
        // Never count it as journal contact or a delivery receipt.
        if response.status == 502 || !self.owner.is_current() {
            return Err(TransportError::NoEndpoint.into());
        }
        let path = if self.relay {
            TransportPath::Relay
        } else {
            TransportPath::Direct
        };
        Ok((response, SendMetadata { path, attempts: 0 }))
    }
}

impl ObserverClient {
    pub fn keyed_status(&self) -> Option<crate::enrollment::traffic::Status> {
        match &self.transport {
            Channel::Legacy(_) => None,
            Channel::Keyed(conn) => Some(conn.owner.status()),
        }
    }

    pub(crate) fn from_admission(owner: Owner) -> Result<Self, TransportError> {
        let (credential, relay) = owner.public_identity().ok_or(TransportError::NoEndpoint)?;
        let owner = Arc::new(owner);
        let names = BridgeNames {
            capability_cookie_name: observer_pl::CAP_COOKIE_NAME.into(),
            upstream_cookie_prefix: observer_pl::UPSTREAM_COOKIE_PREFIX.into(),
            observer_header_name: OBSERVER_HANDLE_HEADER.to_ascii_lowercase(),
            protocol_version_header_name: PROTOCOL_VERSION_HEADER.to_ascii_lowercase(),
        };
        let mut config = AuthenticatedBridgeConfig::new(owner.clone(), names);
        config.max_request_body_bytes = crate::streamed_request::REQUEST_BODY_LIMIT as usize;
        config.stream_response = Arc::new(|_| true);
        let bridge = start_authenticated(config);
        let state_path = Arc::new(std::sync::Mutex::new(None));
        let cas_key = Arc::new(std::sync::Mutex::new(None));
        let relay_fence = Arc::new(RelayFence::new(false));
        // No legacy path, CAS key, token or publication permission.
        let token_transaction = Arc::new(WindowsTokenTransaction::new(
            state_path.clone(),
            cas_key.clone(),
            pairing_generation(&credential.client_cert_pem),
            relay_fence.clone(),
            1,
        ));
        Ok(Self {
            source_advert: watch::channel(None).0,
            status_flight: Default::default(),
            credential,
            boundary_counter: AtomicU64::new(1),
            state_path,
            cas_key,
            observer: None,
            relay_fence,
            token_transaction,
            transport: Channel::Keyed(Box::new(Connection {
                owner,
                bridge,
                relay,
            })),
            relay_transport: None,
            post_connect_lan_transports: Vec::new(),
            refusals: Arc::new(std::sync::Mutex::new(RefusalTracker::new())),
            gate: Arc::new(AtomicBool::new(true)),
            gate_notify: Arc::new(tokio::sync::Notify::new()),
            transfer_activity: Arc::new(TransferActivityWindow::new()),
        })
    }
}
