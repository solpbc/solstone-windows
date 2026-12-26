// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Windows lifecycle adapter for the shared loopback journal bridge.

use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use observer_pl::{
    CAP_COOKIE_NAME, OBSERVER_HANDLE_HEADER, PROTOCOL_VERSION_HEADER, UPSTREAM_COOKIE_PREFIX,
};
use spl_core::bridge::{BridgeNames, RequestHead};
use spl_transport::client::CarrierOpenError;
use spl_transport::journal_bridge::{
    self as shared_bridge, BootstrapMode, BridgePolicy, BrowserAuthorizationError, CarrierOpener,
    JournalBridgeConfig, JournalBridgeStatus, LocalResponse,
};
use tokio::sync::broadcast;
use tokio::task::JoinHandle;

use crate::access::CredentialAccess;
use crate::client::ClientSlot;
use crate::pairing::map_shared_error;
use crate::{
    journal_version::JournalVersionController, post_connect::PostConnectController, TransportError,
};

/// The app and the WebView independently own the listener. A failed launch
/// or delayed destroy may outlive the app's handle. The last owner stops it.
struct Listener(Mutex<Option<shared_bridge::JournalBridgeHandle>>);

impl Drop for Listener {
    fn drop(&mut self) {
        if let Some(handle) = self
            .0
            .get_mut()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
        {
            handle.begin_shutdown();
        }
    }
}

pub struct JournalBridgeHandle {
    inner: Arc<Listener>,
    status_task: Option<JoinHandle<()>>,
    lifecycle: Arc<BridgeLifecycle>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Connection {
    Unknown,
    Available,
    Unavailable,
    Refused,
}

impl JournalBridgeHandle {
    pub fn hold_until_destroyed(&self) -> impl Send + Sync + 'static + use<> {
        self.inner.clone()
    }

    pub fn connection(&self) -> tokio::sync::watch::Receiver<Connection> {
        self.lifecycle.connection.subscribe()
    }

    pub fn port(&self) -> u16 {
        self.inner
            .0
            .lock()
            .expect("journal bridge handle lock")
            .as_ref()
            .expect("journal bridge handle is live")
            .port()
    }

    pub fn contacted(&self) -> bool {
        self.inner
            .0
            .lock()
            .expect("journal bridge handle lock")
            .as_ref()
            .expect("journal bridge handle is live")
            .contacted()
    }

    #[cfg(feature = "transport-tests")]
    pub fn bootstrap_url(&self) -> String {
        self.inner
            .0
            .lock()
            .expect("journal bridge handle lock")
            .as_ref()
            .expect("journal bridge handle is live")
            .bootstrap_url()
            .expect("static-capability test bridge enables capability authorization")
    }

    /// Issue a single-use bootstrap URL that redirects directly to `path`
    /// without first loading `/` (eliminating the cold-open `/` flash).
    pub fn issue_url_for_path(&self, path: &str) -> Result<String, BrowserAuthorizationError> {
        let authorizer = self
            .inner
            .0
            .lock()
            .expect("journal bridge handle lock")
            .as_ref()
            .expect("journal bridge handle is live")
            .browser_authorizer()
            .ok_or(BrowserAuthorizationError::InvalidPath)?;
        authorizer.issue_url_for_path(path)
    }

    pub fn begin_shutdown(mut self) {
        self.stop_status_task();
        // Listener::drop sends shutdown after the last window goes away.
    }

    /// Shut down once the closed window has let go of the listener, so its port
    /// is free for the next one.
    pub async fn shutdown_after_window(mut self) {
        self.end_status_task().await;
        let _ = tokio::time::timeout(std::time::Duration::from_secs(2), async {
            while Arc::strong_count(&self.inner) > 1 {
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        })
        .await;
        self.shutdown_and_wait().await;
    }

    async fn end_status_task(&mut self) {
        self.lifecycle.retire();
        if let Some(task) = self.status_task.take() {
            task.abort();
            let _ = task.await;
        }
    }

    pub async fn shutdown_and_wait(mut self) {
        self.end_status_task().await;
        let Some(listener) = Arc::get_mut(&mut self.inner) else {
            tracing::warn!("journal listener retained until window destruction");
            return;
        };
        let handle = listener
            .0
            .get_mut()
            .expect("journal bridge handle lock")
            .take();
        if let Some(handle) = handle {
            let _ = handle.shutdown_and_wait().await;
        }
    }

    fn stop_status_task(&mut self) {
        self.lifecycle.retire();
        if let Some(task) = self.status_task.take() {
            task.abort();
        }
    }
}

impl Drop for JournalBridgeHandle {
    fn drop(&mut self) {
        self.stop_status_task();
    }
}

#[derive(Debug)]
pub enum BridgeStartError {
    AwaitingConfirmation,
    NotReady,
    Client(TransportError),
    Bind(std::io::Error),
}

impl From<shared_bridge::BridgeStartError> for BridgeStartError {
    fn from(error: shared_bridge::BridgeStartError) -> Self {
        match error {
            shared_bridge::BridgeStartError::Capability(error) => {
                Self::Client(map_shared_error(error))
            }
            shared_bridge::BridgeStartError::Bind(error) => Self::Bind(error),
        }
    }
}

#[cfg(feature = "transport-tests")]
pub async fn start(access: CredentialAccess) -> Result<JournalBridgeHandle, BridgeStartError> {
    start_observed_with_facts(access).await
}

pub async fn start_observed(
    access: CredentialAccess,
) -> Result<JournalBridgeHandle, BridgeStartError> {
    start_with_policy(access, default_policy()).await
}

const JOURNAL_ARCHIVE_EXPORT_PATH: &str = "/app/import/api/journal-archive/export";
const MEDIA_SERVE_PREFIX: &str = "/app/transcripts/api/serve_file/";

pub fn is_export_download_path(path: &str) -> bool {
    let Some(rest) = path.strip_prefix("/app/export/api/ready/") else {
        return false;
    };
    let Some(export_id) = rest.strip_suffix("/download") else {
        return false;
    };
    !export_id.is_empty()
        && export_id.len() <= 128
        && export_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

pub fn is_media_serve_path(path: &str) -> bool {
    let Some(rest) = path.strip_prefix(MEDIA_SERVE_PREFIX) else {
        return false;
    };
    !rest.is_empty() && !rest.split('/').any(|segment| matches!(segment, "." | ".."))
}

fn streams_journal_response(head: &RequestHead) -> bool {
    (head.method == "GET"
        && (matches!(head.path(), "/sse/events" | JOURNAL_ARCHIVE_EXPORT_PATH)
            || is_media_serve_path(head.path())))
        || (matches!(head.method.as_str(), "GET" | "HEAD") && is_export_download_path(head.path()))
}

fn default_policy() -> BridgePolicy {
    BridgePolicy {
        bootstrap_mode: BootstrapMode::OneTimeToken,
        max_request_body_bytes: usize::try_from(crate::streamed_request::REQUEST_BODY_LIMIT)
            .unwrap_or(usize::MAX),
        stream_response: Arc::new(streams_journal_response),
        ..BridgePolicy::default()
    }
}

#[cfg(feature = "transport-tests")]
fn static_capability_policy() -> BridgePolicy {
    BridgePolicy {
        bootstrap_mode: BootstrapMode::StaticCapability,
        ..default_policy()
    }
}

#[cfg(feature = "transport-tests")]
pub async fn start_observed_with_facts(
    access: CredentialAccess,
) -> Result<JournalBridgeHandle, BridgeStartError> {
    start_with_policy(access, static_capability_policy()).await
}

/// Renderer for an optional local HTML page served by the journal window bridge.
pub type LocalPageRenderer = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// Start a loopback journal bridge for the native WebView2 journal window:
/// uses single-use path-bound bootstrap tokens (`BootstrapMode::OneTimeToken`)
/// to avoid the cold-open `/` flash, streams SSE and journal archive export
/// downloads without buffering the full response in memory, and serves the
/// calm offline page at `/_solstone/offline` locally without hitting upstream.
pub async fn start_for_window(
    access: CredentialAccess,
    offline_html: Arc<dyn Fn(&str) -> String + Send + Sync>,
) -> Result<JournalBridgeHandle, BridgeStartError> {
    start_for_window_with_social_join(access, offline_html, Arc::new(|_| None)).await
}

/// Variant of [`start_for_window`] that also serves the local held social-invite
/// page at `/_solstone/social-join` without hitting upstream.
pub async fn start_for_window_with_social_join(
    access: CredentialAccess,
    offline_html: Arc<dyn Fn(&str) -> String + Send + Sync>,
    social_join_html: LocalPageRenderer,
) -> Result<JournalBridgeHandle, BridgeStartError> {
    start_for_window_with_preferred_port(access, offline_html, social_join_html, None).await
}

/// Start the journal window loopback bridge, attempting `preferred_port` first
/// (when `Some(port)` with `port != 0`) so the paired journal keeps a stable
/// browser origin across restarts. Any loopback bind failure falls back once to
/// an ephemeral OS-assigned port (`port: 0`); non-bind errors never retry.
pub async fn start_for_window_with_preferred_port(
    access: CredentialAccess,
    offline_html: Arc<dyn Fn(&str) -> String + Send + Sync>,
    social_join_html: LocalPageRenderer,
    preferred_port: Option<u16>,
) -> Result<JournalBridgeHandle, BridgeStartError> {
    let build_policy = |port: u16| {
        let offline_html = Arc::clone(&offline_html);
        let social_join_html = Arc::clone(&social_join_html);
        BridgePolicy {
            port,
            bootstrap_mode: BootstrapMode::OneTimeToken,
            local_response: Arc::new(move |head, _status| {
                if head.method != "GET" {
                    return None;
                }
                if head.path() == "/_solstone/authorized" {
                    // The bridge checks the cookie before dispatching local routes.
                    Some(LocalResponse {
                        status: 200,
                        content_type: "text/plain".into(),
                        body: Vec::new(),
                    })
                } else if head.path() == "/_solstone/offline" {
                    Some(LocalResponse {
                        status: 200,
                        content_type: "text/html; charset=utf-8".into(),
                        body: offline_html(&head.target).into_bytes(),
                    })
                } else if head.path() == "/_solstone/social-join" {
                    social_join_html(&head.target).map(|html| LocalResponse {
                        status: 200,
                        content_type: "text/html; charset=utf-8".into(),
                        body: html.into_bytes(),
                    })
                } else {
                    None
                }
            }),
            ..default_policy()
        }
    };
    if let Some(port) = preferred_port.filter(|&port| port != 0) {
        match start_with_policy(access.clone(), build_policy(port)).await {
            Ok(handle) => return Ok(handle),
            Err(BridgeStartError::Bind(error)) => {
                tracing::warn!(
                    target: "window",
                    preferred_port = port,
                    error = %error,
                    "preferred journal bridge port unavailable; falling back to ephemeral port"
                );
            }
            Err(error) => return Err(error),
        }
    }
    start_with_policy(access, build_policy(0)).await
}

async fn start_with_policy(
    access: CredentialAccess,
    policy: BridgePolicy,
) -> Result<JournalBridgeHandle, BridgeStartError> {
    let client_slot = access.client_slot();
    let client = client_slot.load();
    if !client.gate_open() {
        return Err(BridgeStartError::AwaitingConfirmation);
    }
    let endpoint_hosts = client
        .credential()
        .endpoints
        .iter()
        .map(|endpoint| endpoint.host.clone())
        .collect();
    let lifecycle = Arc::new(BridgeLifecycle::new(&access));
    let opener = Arc::new(WindowsCarrierOpener {
        client_slot,
        live: lifecycle.active.clone(),
    });
    let config = JournalBridgeConfig {
        opener,
        bridge_names: BridgeNames {
            capability_cookie_name: CAP_COOKIE_NAME.into(),
            upstream_cookie_prefix: UPSTREAM_COOKIE_PREFIX.into(),
            observer_header_name: OBSERVER_HANDLE_HEADER.to_ascii_lowercase(),
            protocol_version_header_name: PROTOCOL_VERSION_HEADER.to_ascii_lowercase(),
        },
        endpoint_hosts,
        policy,
    };
    let mut extensions = shared_bridge::BridgeExtensions::default();
    if matches!(config.policy.bootstrap_mode, BootstrapMode::OneTimeToken) {
        extensions.refusal_header_name = Some("X-SPL-Loopback-Refused".into());
    }
    let handle = shared_bridge::start_with_extensions(config, extensions)
        .await
        .map_err(BridgeStartError::from)?;
    let subscription = handle.subscribe_status();
    let inner = Arc::new(Listener(Mutex::new(Some(handle))));
    let task_lifecycle = lifecycle.clone();
    let task_inner = inner.clone();
    let status_task = tokio::spawn(async move {
        task_lifecycle.apply(subscription.initial());
        run_status_subscription(subscription, task_lifecycle, task_inner).await;
    });

    Ok(JournalBridgeHandle {
        inner,
        status_task: Some(status_task),
        lifecycle,
    })
}

struct WindowsCarrierOpener {
    live: Arc<AtomicBool>,
    client_slot: ClientSlot,
}

#[cfg(all(test, feature = "spl2"))]
pub(crate) fn check_proxy_headers_for_test(
    client: Arc<crate::ObserverClient>,
) -> Result<Vec<(String, String)>, spl_transport::TransportError> {
    WindowsCarrierOpener {
        live: Arc::new(AtomicBool::new(true)),
        client_slot: ClientSlot::new(client),
    }
    .proxy_headers(&[])
}

impl CarrierOpener for WindowsCarrierOpener {
    fn proxy_headers(
        &self,
        upstream_headers: &[(String, String)],
    ) -> Result<Vec<(String, String)>, spl_transport::TransportError> {
        let client = self.client_slot.load();
        if !self.live.load(Ordering::Acquire)
            || self.client_slot.is_retired()
            || (client.keyed_relay().is_some() && !client.keyed_current())
        {
            return Err(spl_transport::TransportError::NoEndpoint);
        }
        Ok(client.proxy_headers(upstream_headers))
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
        Box::pin(async move {
            if !self.live.load(Ordering::Acquire) || self.client_slot.is_retired() {
                return Err(spl_transport::TransportError::NoEndpoint);
            }
            let client = self.client_slot.load();
            client
                .open_carrier(client.operation_observer())
                .await
                .map_err(map_carrier_open_error)
        })
    }
}

fn map_carrier_open_error(error: CarrierOpenError) -> spl_transport::TransportError {
    match error {
        CarrierOpenError::RelayDisabled
        | CarrierOpenError::RelayRetired
        | CarrierOpenError::PublicationRejected
        | CarrierOpenError::PublicationIndeterminate => spl_transport::TransportError::NoEndpoint,
        CarrierOpenError::Transport(error) => error,
    }
}

struct BridgeLifecycle {
    connection: tokio::sync::watch::Sender<Connection>,
    active: Arc<AtomicBool>,
    carrier_live: AtomicBool,
    journal_version: Arc<JournalVersionController>,
    post_connect: Arc<PostConnectController>,
    journal_version_token: crate::JournalVersionSessionToken,
    post_connect_token: crate::PostConnectSessionToken,
    sync: Arc<Mutex<observer_model::SyncSnapshot>>,
    client_slot: ClientSlot,
    confirmation: Arc<Mutex<String>>,
    tombstone: Arc<Mutex<Option<String>>>,
}

impl BridgeLifecycle {
    fn new(access: &CredentialAccess) -> Self {
        Self {
            connection: tokio::sync::watch::channel(Connection::Unknown).0,
            active: Arc::new(AtomicBool::new(true)),
            carrier_live: AtomicBool::new(false),
            journal_version: access.journal_version(),
            post_connect: access.post_connect(),
            journal_version_token: access.journal_version_token(),
            post_connect_token: access.post_connect_token(),
            sync: access.sync(),
            client_slot: access.client_slot(),
            confirmation: access.confirmation(),
            tombstone: access.tombstone(),
        }
    }

    fn apply(&self, status: JournalBridgeStatus) {
        if !self.active.load(Ordering::Acquire) {
            return;
        }
        let next = if status.terminal_reason.is_some() {
            Connection::Refused
        } else if status.carrier_live {
            Connection::Available
        } else if status.last_failure.is_some() {
            Connection::Unavailable
        } else {
            Connection::Unknown
        };
        self.connection.send_if_modified(|current| {
            let changed = *current != next;
            *current = next;
            changed
        });
        if status.terminal_reason.is_some() {
            let client = self.client_slot.load();
            let binding = client.journal_identity().client_cert_sha256;
            let label = client.home_label().to_string();
            let mark = crate::service::journal_mark(&crate::answer::mark_jid(client.credential()));
            crate::service::publish_pairing(
                &self.sync,
                &self.confirmation,
                &self.tombstone,
                crate::service::PairingWrite::Bound {
                    binding,
                    label,
                    mark,
                    kind: crate::service::BoundKind::Failed {
                        detail: Some(crate::coordinator::PAIRING_REFUSED_DETAIL.to_string()),
                    },
                },
            );
        }
        if let Ok(mut snapshot) = self.sync.lock() {
            let client = self.client_slot.load();
            crate::unknown_journals::publish_unknown_journals(
                &mut snapshot,
                client.transport_client(),
                &crate::answer::mark_jid(client.credential()),
            );
        }
        let was_live = self
            .carrier_live
            .swap(status.carrier_live, Ordering::AcqRel);
        if was_live && !status.carrier_live {
            self.mark_disconnected();
        } else if !was_live && status.carrier_live {
            self.post_connect.note_connected(self.post_connect_token);
        }
    }

    fn mark_unknown(&self) {
        if !self.active.load(Ordering::Acquire) {
            return;
        }
        self.carrier_live.store(false, Ordering::Release);
        self.mark_disconnected();
    }

    fn retire(&self) {
        if self.active.swap(false, Ordering::AcqRel) {
            self.carrier_live.store(false, Ordering::Release);
        }
    }

    fn mark_disconnected(&self) {
        self.journal_version
            .mark_session_disconnected(self.journal_version_token, &self.sync);
        self.post_connect
            .mark_session_disconnected(self.post_connect_token);
    }
}

async fn run_status_subscription(
    mut subscription: shared_bridge::JournalBridgeStatusSubscription,
    lifecycle: Arc<BridgeLifecycle>,
    inner: Arc<Listener>,
) {
    loop {
        match subscription.recv().await {
            Ok(status) => lifecycle.apply(status),
            Err(broadcast::error::RecvError::Lagged(_)) => {
                lifecycle.mark_unknown();
                let snapshot = inner
                    .0
                    .lock()
                    .expect("journal bridge handle lock")
                    .as_ref()
                    .map(shared_bridge::JournalBridgeHandle::status);
                if let Some(snapshot) = snapshot {
                    lifecycle.apply(snapshot);
                }
            }
            Err(broadcast::error::RecvError::Closed) => break,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carrier_open_fences_collapse_only_at_the_bridge_opener_boundary() {
        for error in [
            CarrierOpenError::RelayDisabled,
            CarrierOpenError::RelayRetired,
            CarrierOpenError::PublicationRejected,
            CarrierOpenError::PublicationIndeterminate,
        ] {
            assert!(matches!(
                map_carrier_open_error(error),
                spl_transport::TransportError::NoEndpoint
            ));
        }
        assert!(matches!(
            map_carrier_open_error(CarrierOpenError::Transport(
                spl_transport::TransportError::TlsAccessDenied
            )),
            spl_transport::TransportError::TlsAccessDenied
        ));
    }

    #[test]
    fn streams_only_sse_and_exact_journal_archive_export_get() {
        let req = |method: &str, target: &str| RequestHead {
            method: method.into(),
            target: target.into(),
            headers: Vec::new(),
        };
        assert!(streams_journal_response(&req("GET", "/sse/events")));
        assert!(streams_journal_response(&req(
            "GET",
            "/app/import/api/journal-archive/export"
        )));
        assert!(streams_journal_response(&req(
            "GET",
            "/app/import/api/journal-archive/export?id=prepared"
        )));
        assert!(streams_journal_response(&req(
            "GET",
            "/app/export/api/ready/exp_20261126_abc-1/download"
        )));
        assert!(streams_journal_response(&req(
            "HEAD",
            "/app/export/api/ready/exp_20261126_abc-1/download"
        )));
        assert!(!streams_journal_response(&req(
            "POST",
            "/app/export/api/ready/exp_20261126_abc-1/download"
        )));
        assert!(!streams_journal_response(&req(
            "GET",
            "/app/export/api/ready/../download"
        )));
        assert!(!streams_journal_response(&req(
            "HEAD",
            "/app/import/api/journal-archive/export"
        )));
        assert!(!streams_journal_response(&req(
            "POST",
            "/app/import/api/journal-archive/export"
        )));
        assert!(!streams_journal_response(&req(
            "GET",
            "/app/import/api/journal-archive/export/extra"
        )));
        assert!(!streams_journal_response(&req(
            "GET",
            "/app/import/api/journal-archive/preview"
        )));
        assert!(streams_journal_response(&req(
            "GET",
            "/app/transcripts/api/serve_file/20261201/090000_300/audio.m4a"
        )));
        assert!(streams_journal_response(&req(
            "GET",
            "/app/transcripts/api/serve_file/20261201/090000_300/audio.m4a?download=1"
        )));
        for method in ["HEAD", "POST", "PUT", "DELETE"] {
            assert!(!streams_journal_response(&req(
                method,
                "/app/transcripts/api/serve_file/20261201/090000_300/audio.m4a"
            )));
        }
        for rejected in [
            "/app/transcripts/api/serve_file/",
            "/app/transcripts/api/serve_file/?download=1",
            "/app/transcripts/api/serve_file",
            "/app/transcripts/api/serve_file_other/a",
            "/app/transcripts/api/serve_file/../other",
            "/app/transcripts/api/serve_file/20261201/./a.m4a",
        ] {
            assert!(
                !streams_journal_response(&req("GET", rejected)),
                "expected non-streaming route: {rejected}"
            );
        }
        assert!(!streams_journal_response(&req("GET", "/")));
    }

    #[test]
    fn default_policy_uses_one_time_token_bootstrap_and_ephemeral_port() {
        let policy = default_policy();
        assert!(matches!(policy.bootstrap_mode, BootstrapMode::OneTimeToken));
        assert_eq!(policy.port, 0);
        #[cfg(target_pointer_width = "64")]
        {
            assert_eq!(
                policy.max_request_body_bytes,
                crate::streamed_request::REQUEST_BODY_LIMIT as usize
            );
            assert_eq!(policy.max_request_body_bytes, 4_296_015_872);
            #[cfg(feature = "transport-tests")]
            {
                let static_policy = static_capability_policy();
                assert_eq!(
                    static_policy.max_request_body_bytes,
                    crate::streamed_request::REQUEST_BODY_LIMIT as usize
                );
                assert_eq!(static_policy.max_request_body_bytes, 4_296_015_872);
            }
        }
    }

    #[tokio::test]
    async fn preferred_port_reuses_falls_back_when_busy_and_skips_retry_when_unconfirmed() {
        use std::sync::Mutex;

        let tmp = tempfile::TempDir::new().unwrap();
        let key = rcgen::KeyPair::generate().unwrap();
        let mut params = rcgen::CertificateParams::new(vec!["bridge-test.local".into()]).unwrap();
        params.distinguished_name = rcgen::DistinguishedName::new();
        let cert = params.self_signed(&key).unwrap();
        let cred = crate::credential::Credential {
            client_key_pem: key.serialize_pem(),
            client_cert_pem: cert.pem(),
            ca_chain_pem: vec![cert.pem()],
            ca_fp_prefix: vec![1, 2, 3, 4],
            instance_id: "inst-bridge".into(),
            home_label: "Home".into(),
            endpoints: vec![crate::credential::EndpointAddr {
                host: "127.0.0.1".into(),
                port: 8443,
            }],
            relay_origin: None,
            device_token: None,
            device_token_expires_at: None,
        };
        let binding = crate::ack::JournalIdentity::from_credential(&cred).client_cert_sha256;
        let paired = crate::credential::PairedState {
            credential: Some(cred),
            ..Default::default()
        };
        let state_path = tmp.path().join("pairing.json");
        paired.save(&state_path).unwrap();

        let confirmation = Arc::new(Mutex::new(String::new()));
        let cfg = crate::service::SyncConfig {
            device_label: "test".to_owned(),
            period_secs: 300,
            state_path: state_path.clone(),
            segments_root: tmp.path().join("segments"),
            local_offset: Arc::new(crate::integration::FixedOffset(0)),
            journal_version: Arc::new(crate::journal_version::JournalVersionController::new(
                tmp.path().join("jv.json"),
            )),
            on_new_confirmation: Arc::new(|| {}),
            facts_fn: Arc::new(|| crate::device_metadata::RawDeviceFacts {
                name: Some("test".into()),
                platform: Some("windows".into()),
                device_type: None,
                app_id: Some("test".into()),
                app_version: Some("0.1.0".into()),
            }),
            confirmation: confirmation.clone(),
            tombstone: Arc::new(Mutex::new(None)),
            liveness: Default::default(),
            transfer_activity: Default::default(),
            #[cfg(feature = "awaiting-hold")]
            awaiting_hold: None,
        };
        let sync = Arc::new(Mutex::new(observer_model::SyncSnapshot::default()));
        let unconfirmed_access = CredentialAccess::bind(&paired, &cfg, sync.clone(), None).unwrap();
        let offline: Arc<dyn Fn(&str) -> String + Send + Sync> = Arc::new(|_| String::new());
        let social: LocalPageRenderer = Arc::new(|_| None);

        // Non-bind error (AwaitingConfirmation) returns immediately without retrying.
        let unconfirmed = start_for_window_with_preferred_port(
            unconfirmed_access,
            offline.clone(),
            social.clone(),
            Some(54321),
        )
        .await;
        assert!(matches!(
            unconfirmed,
            Err(BridgeStartError::AwaitingConfirmation)
        ));

        // Confirm pairing and re-bind so the confirmation gate opens.
        *confirmation.lock().unwrap() = binding.clone();
        let access = CredentialAccess::bind(&paired, &cfg, sync, None).unwrap();

        // None and Some(0) bind ephemeral non-zero ports.
        let first = start_for_window_with_preferred_port(
            access.clone(),
            offline.clone(),
            social.clone(),
            None,
        )
        .await
        .expect("ephemeral start");
        let port = first.port();
        assert_ne!(port, 0);
        // Launch can fail after navigation and before a queued destroy runs.
        let window = first.hold_until_destroyed();
        first.shutdown_and_wait().await;
        assert!(std::net::TcpListener::bind(("127.0.0.1", port)).is_err());
        drop(window);
        tokio::time::timeout(std::time::Duration::from_secs(2), async {
            while std::net::TcpListener::bind(("127.0.0.1", port)).is_err() {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("listener released on destruction");

        let zero = start_for_window_with_preferred_port(
            access.clone(),
            offline.clone(),
            social.clone(),
            Some(0),
        )
        .await
        .expect("Some(0) start");
        let port = zero.port();
        assert_ne!(port, 0);
        // The window lets go a moment later. That is seen, not waited out.
        let window = zero.hold_until_destroyed();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            drop(window);
        });
        tokio::time::timeout(
            std::time::Duration::from_secs(1),
            zero.shutdown_after_window(),
        )
        .await
        .expect("shut down as soon as the window let go");
        assert!(std::net::TcpListener::bind(("127.0.0.1", port)).is_ok());

        // Reopen with preferred_port reuses the exact released port (unless another
        // process grabbed it, so hold a reservation first or bind right after drop).
        let probe = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let wanted = probe.local_addr().unwrap().port();
        drop(probe);
        let reused = start_for_window_with_preferred_port(
            access.clone(),
            offline.clone(),
            social.clone(),
            Some(wanted),
        )
        .await
        .expect("preferred port start");
        assert_eq!(reused.port(), wanted);
        reused.shutdown_and_wait().await;

        // Occupy `wanted` with a real listener -> falls back to a different non-zero port.
        let blocker = std::net::TcpListener::bind(("127.0.0.1", wanted)).unwrap();
        let fallback =
            start_for_window_with_preferred_port(access.clone(), offline, social, Some(wanted))
                .await
                .expect("fallback start");
        assert_ne!(fallback.port(), 0);
        assert_ne!(fallback.port(), wanted);
        let prepared =
            crate::journal_origin::prepare_for_open(&state_path, &binding, "inst-bridge")
                .unwrap()
                .unwrap();
        assert!(crate::journal_origin::record_port(
            &state_path,
            &binding,
            "inst-bridge",
            fallback.port(),
        )
        .unwrap());
        let reloaded =
            crate::journal_origin::prepare_for_open(&state_path, &binding, "inst-bridge")
                .unwrap()
                .unwrap();
        assert_eq!(reloaded.profile_name, prepared.profile_name);
        assert_eq!(reloaded.preferred_port, Some(fallback.port()));
        fallback.shutdown_and_wait().await;
        drop(blocker);
    }
}
