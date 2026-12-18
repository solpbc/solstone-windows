// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The four operations.
//!
//! Every network step goes through a production entry point —
//! [`pairing::pair_from_link_observed`], [`ObserverClient`],
//! [`journal_bridge::start_observed`], [`UploadCoordinator`]. Nothing here
//! re-implements pairing, framing, retry, or credential handling, and nothing
//! here can turn a mock or a direct-LAN route into a passing relay result.

use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use observer_model::SyncSnapshot;
use observer_pl::civil;
use observer_pl::CAP_COOKIE_NAME;
use spl_core::ca;
use spl_core::pairlink::{self, ParsedPairLink};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::args::{Carrier, Command, OperationArgs};
use super::report::{Evidence, Failure, Phase, RemoteResidue, Residue};
use super::{
    carrier_path_failure, progress, runtime, shared_observer, Environment, FixedOffset,
    OperationBudget,
};
use crate::access::CredentialAccess;
use crate::client::ObserverClient;
use crate::coordinator::UploadCoordinator;
use crate::credential::PairedState;
use crate::journal_bridge;
use crate::pairing;
use crate::sealed::{SealedSegment, SealedStore};
use crate::service::SyncConfig;
use crate::RawDeviceFacts;
use crate::{ObserverHandle, RelayError, TransportError};
use spl_transport::observe::OperationObserver;

/// The result of one operation: how it failed (if it did) and what it earned.
pub type OpResult = (Option<Failure>, Evidence);

// The shipped binary's main thread reserves 1 MiB (measured as 0x100000, the
// MSVC default, with no /STACK override), and the full relay pairing path
// aborts at that size. Native MSVC debug measurements established 2 MiB as the
// smallest reservation proven sufficient. Reserve 4 MiB for 2x headroom; Windows
// reserves this range as virtual address space and commits pages lazily, so the
// headroom costs address space rather than 4 MiB of memory up front.
const OPERATION_WORKER_STACK_BYTES: usize = 4 * 1024 * 1024;

/// Run the operation on a dedicated worker because the shipped binary's main
/// thread cannot hold the relay pairing path. Worker panics resume into
/// `report_for`'s `catch_unwind`, the single producer of `internal_panic`; the
/// borrowed scope lets the worker take `&Command` and `&Environment`.
pub(crate) fn execute(
    command: &Command,
    environment: &Environment,
    observer: Arc<OperationObserver>,
) -> OpResult {
    std::thread::scope(|scope| {
        let worker = std::thread::Builder::new()
            .stack_size(OPERATION_WORKER_STACK_BYTES)
            .spawn_scoped(scope, move || execute_inner(command, environment, observer));
        match worker {
            Ok(worker) => match worker.join() {
                Ok(result) => result,
                Err(payload) => std::panic::resume_unwind(payload),
            },
            Err(_) => (
                Some(Failure::error(
                    Phase::Validate,
                    "operation_worker_unavailable",
                    "could not start the dedicated worker thread for this operation",
                )),
                Evidence::default(),
            ),
        }
    })
}

fn execute_inner(
    command: &Command,
    environment: &Environment,
    observer: Arc<OperationObserver>,
) -> OpResult {
    // Read the pair link before the runtime exists, so a blocking stdin read can
    // never stall a scheduler that is also driving the bridge's spawned tasks.
    let link = match command.args {
        OperationArgs::Pair { .. } => match read_link_from_stdin() {
            Ok(link) => Some(link),
            Err(failure) => return (Some(failure), Evidence::default()),
        },
        _ => None,
    };

    let runtime = match runtime() {
        Ok(runtime) => runtime,
        Err(_) => {
            return (
                Some(Failure::error(
                    Phase::Validate,
                    "runtime_unavailable",
                    "could not start the async runtime for this operation",
                )),
                Evidence::default(),
            )
        }
    };

    let handle = shared_observer(&observer);
    runtime.block_on(async move {
        match &command.args {
            OperationArgs::Pair { carrier, mark } => {
                pair(
                    command,
                    environment,
                    handle,
                    link.unwrap_or_default(),
                    *carrier,
                    mark.clone(),
                )
                .await
            }
            OperationArgs::Roundtrip { carrier } => {
                roundtrip(command, environment, handle, &observer, *carrier).await
            }
            OperationArgs::Fetch {
                journal_path,
                expected_bytes,
                expected_sha256,
                expected_status,
                carrier,
            } => {
                fetch(
                    command,
                    environment,
                    handle,
                    &observer,
                    journal_path,
                    *expected_bytes,
                    expected_sha256,
                    *expected_status,
                    *carrier,
                )
                .await
            }
            OperationArgs::Upload {
                payload,
                day,
                segment,
                carrier,
            } => {
                upload(
                    command,
                    environment,
                    handle,
                    &observer,
                    payload,
                    day,
                    segment,
                    *carrier,
                )
                .await
            }
        }
    })
}

// ── pair ─────────────────────────────────────────────────────────────────────

/// One relay-form link, read from stdin. The link is a secret: it is never
/// echoed, logged, or reflected into the envelope.
fn read_link_from_stdin() -> Result<String, Failure> {
    let mut raw = String::new();
    std::io::stdin().read_to_string(&mut raw).map_err(|_| {
        Failure::error(
            Phase::Validate,
            "stdin_unreadable",
            "could not read the pair link from stdin",
        )
    })?;
    let link = raw.trim().to_string();
    if link.is_empty() {
        return Err(Failure::error(
            Phase::Validate,
            "link_missing",
            "pair reads one relay-form pair link from stdin; nothing was supplied",
        ));
    }
    Ok(link)
}

/// An empty profile is the primary state path absent **and** its `.tmp` sibling
/// absent.
///
/// Anything else is partial: a file with `credential: null` is loadable state, a
/// malformed file is an error rather than an unpaired default, and a stray `.tmp`
/// is a half-written credential from an interrupted save. All three fail closed
/// before any network work happens.
fn empty_profile_failure(environment: &Environment) -> Option<Failure> {
    let primary = environment.state_path.exists();
    let temporary = environment.state_tmp_path().exists();
    if !primary && !temporary {
        return None;
    }
    Some(Failure::error(
        Phase::Precondition,
        if primary {
            "profile_not_empty"
        } else {
            "profile_partial"
        },
        "pair requires an empty profile: both the pairing state file and its .tmp sibling must be absent",
    ))
}

/// Remove any local credential material and verify it is gone.
///
/// `PairedState::load` reads only the primary path, so the `.tmp` sibling is not
/// loadable through the API — but it still holds credential bytes and would make
/// the next run's precondition fail, so both go.
fn clear_local_credential(environment: &Environment) -> bool {
    for path in [environment.state_path.clone(), environment.state_tmp_path()] {
        if path.exists() {
            let _ = std::fs::remove_file(&path);
        }
    }
    !environment.state_path.exists() && !environment.state_tmp_path().exists()
}

fn ceremony_residue(
    carrier: Carrier,
    observer: &ObserverHandle,
    journal: Residue,
) -> RemoteResidue {
    RemoteResidue {
        journal_pairing_identity: journal,
        relay_device_enrollment: if observer.as_ref().map_or(carrier == Carrier::Relay, |o| {
            o.legacy_enrollment_possible()
        }) {
            Residue::Possible
        } else {
            Residue::None
        },
    }
}

/// Map a pairing-phase transport error to carrier-accurate operator guidance
/// while letting [`Failure::transport`] apply global terminal overrides first.
fn pair_transport_guidance(carrier: Carrier, error: &TransportError) -> &'static str {
    match error {
        TransportError::Io(_) => match carrier {
            Carrier::Direct => {
                "could not reach the journal at any address in the pairing link; check that the journal is running and reachable over the network, then retry"
            }
            Carrier::Relay => {
                "could not reach the relay while pairing; check relay reachability and network connectivity, then retry"
            }
        },
        TransportError::Tls(_) => match carrier {
            Carrier::Direct => {
                "could not establish TLS with the journal; check that the journal is reachable and matches the link, then retry"
            }
            Carrier::Relay => {
                "could not connect to the relay over TLS; check relay reachability and network connectivity, then retry"
            }
        },
        TransportError::Relay(RelayError::UpgradeRejected) => {
            "the relay rejected the pairing connection; check that the journal is online and relay service is healthy, then retry"
        }
        TransportError::Relay(
            RelayError::Abnormal | RelayError::Overflow | RelayError::Stalled,
        ) => "the relay connection dropped during pairing; check relay reachability and retry",
        // In Phase::Pair this is emitted post-ceremony when neither local_endpoints
        // nor usable relay credentials came back after the one-shot link was spent.
        TransportError::NoEndpoint => {
            "the pairing ceremony finished without a usable journal route; check journal network or relay settings, then regenerate the link and retry"
        }
        TransportError::PairWindowClosed
        | TransportError::Relay(RelayError::PairWindowClosed)
        | TransportError::Rejected { status: 410, .. } => {
            "the pairing window is closed or expired; regenerate the link on the journal and retry"
        }
        TransportError::PairLink(_) => {
            "the pairing link is invalid; regenerate the link on the journal and retry"
        }
        _ => "the pairing ceremony failed; regenerate the link on the journal and retry",
    }
}

fn pair_transport_failure(carrier: Carrier, error: &TransportError) -> Failure {
    Failure::transport(Phase::Pair, error, pair_transport_guidance(carrier, error))
}

pub async fn pair(
    command: &Command,
    environment: &Environment,
    observer: ObserverHandle,
    link: String,
    carrier: Carrier,
    mark: (String, String),
) -> OpResult {
    let mut evidence = Evidence {
        state_written: Some(false),
        remote_residue: Some(RemoteResidue::default()),
        ..Default::default()
    };

    if let Some(failure) = empty_profile_failure(environment) {
        return (Some(failure), evidence);
    }

    // The authoritative parser decides the link form; never a hand-decode of
    // byte 0, which would skip tag, length, origin, and address-policy validation.
    let observed_carrier = match pairlink::parse(&link) {
        Ok(ParsedPairLink::Relay(relay)) if pairing::require_https(&relay.relay_origin).is_err() => {
            return (
                Some(Failure::error(
                    Phase::Validate,
                    "insecure_relay",
                    "this link uses a relay address without HTTPS. get a new pairing link from your journal.",
                )),
                evidence,
            )
        }
        Ok(ParsedPairLink::Relay(_)) => Carrier::Relay,
        Ok(ParsedPairLink::Direct(_)) => Carrier::Direct,
        Err(_) => {
            return (
                Some(Failure::error(
                    Phase::Validate,
                    "pair_link",
                    "the supplied pair link did not parse",
                )),
                evidence,
            )
        }
    };
    if observed_carrier != carrier {
        return (
            Some(Failure::assertion(
                Phase::Validate,
                "carrier_mismatch",
                "the pair link did not use the required carrier form",
            )),
            evidence,
        );
    }

    progress("pairing over the production ceremony");
    let budget = OperationBudget::start(command.deadline);
    let ceremony = budget
        .run(
            Phase::Pair,
            pairing::pair_from_link_observed(&link, &environment.device_label, observer.clone()),
        )
        .await;

    // From here on the ceremony may have touched the relay and the journal, so any
    // failure owes both a local cleanup and an honest statement of remote residue.
    let credential = match ceremony {
        Err(deadline) => {
            // `Possible` covers both mid-ceremony timeout and never-polled
            // exhaustion: uncertainty is safer than `None`, which could hide
            // remote residue.
            evidence.remote_residue = Some(ceremony_residue(carrier, &observer, Residue::Possible));
            evidence.local_residue_cleared = Some(clear_local_credential(environment));
            return (Some(deadline), evidence);
        }
        Ok(Err(error)) => {
            evidence.remote_residue = Some(ceremony_residue(carrier, &observer, Residue::Possible));
            evidence.local_residue_cleared = Some(clear_local_credential(environment));
            return (Some(pair_transport_failure(carrier, &error)), evidence);
        }
        Ok(Ok(credential)) => credential,
    };

    let expected_mark = crate::unknown_journals::mark_spec_for_jid(&credential.instance_id);
    let matches_mark = match &expected_mark {
        Some(spec) => {
            spec.words[0].eq_ignore_ascii_case(&mark.0)
                && spec.words[1].eq_ignore_ascii_case(&mark.1)
        }
        None => false,
    };

    if !matches_mark {
        let mut delete_success = false;
        if let Ok(der_certs) = spl_transport::tls::parse_certs(&credential.client_cert_pem) {
            if let Some(der) = der_certs.first() {
                let client_id = format!("sha256:{}", spl_core::ca::sha256_hex(der.as_ref()));
                if let Ok(client) = ObserverClient::new(
                    credential.clone(),
                    std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
                ) {
                    if let Ok(Ok(())) = tokio::time::timeout(
                        std::time::Duration::from_secs(5),
                        client.retire_client(&client_id),
                    )
                    .await
                    {
                        delete_success = true;
                    }
                }
            }
        }
        let residue_journal = if delete_success {
            Residue::None
        } else {
            Residue::Present
        };
        evidence.remote_residue = Some(ceremony_residue(carrier, &observer, residue_journal));
        evidence.local_residue_cleared = Some(clear_local_credential(environment));
        return (
            Some(Failure::assertion(
                Phase::Validate,
                "mark_mismatch",
                "the supplied mark did not match the journal's mark",
            )),
            evidence,
        );
    }

    // Journal identity issuance succeeded. Enrollment is optional, and even a
    // legacy token cannot prove whether an older relay retained a device row.
    let residue = ceremony_residue(carrier, &observer, Residue::Present);
    evidence.remote_residue = Some(residue);

    let ans_path = crate::answer::answer_path(&environment.state_path);
    let prior_ans_bytes = std::fs::read(&ans_path).ok();
    let mut ans_state = crate::answer::read_answer(&ans_path)
        .ok()
        .flatten()
        .unwrap_or_default();
    let digest = crate::ack::JournalIdentity::from_credential(&credential).client_cert_sha256;
    ans_state.confirmed = digest;

    if let Err(e) = crate::answer::write_answer(&ans_path, &ans_state) {
        evidence.local_residue_cleared = Some(clear_local_credential(environment));
        let terr = TransportError::from(e);
        return (
            Some(Failure::transport(
                Phase::Persist,
                &terr,
                "the answer state could not be written to the profile",
            )),
            evidence,
        );
    }

    let paired = PairedState {
        credential: Some(credential),
        ..Default::default()
    };
    if let Some(deadline) = budget.checkpoint(Phase::Persist) {
        match prior_ans_bytes {
            Some(bytes) => {
                let _ = std::fs::write(&ans_path, bytes);
            }
            None => {
                let _ = std::fs::remove_file(&ans_path);
            }
        }
        evidence.local_residue_cleared = Some(clear_local_credential(environment));
        return (Some(deadline), evidence);
    }
    if let Err(error) = paired.save(&environment.state_path) {
        match prior_ans_bytes {
            Some(bytes) => {
                let _ = std::fs::write(&ans_path, bytes);
            }
            None => {
                let _ = std::fs::remove_file(&ans_path);
            }
        }
        evidence.local_residue_cleared = Some(clear_local_credential(environment));
        return (
            Some(Failure::transport(
                Phase::Persist,
                &error,
                "the paired state could not be written to the profile",
            )),
            evidence,
        );
    }
    evidence.state_written = Some(true);
    (None, evidence)
}

// ── shared ───────────────────────────────────────────────────────────────────

fn load_credential(environment: &Environment) -> Result<PairedState, Failure> {
    let paired = PairedState::load(&environment.state_path).map_err(|_| {
        Failure::error(
            Phase::Precondition,
            "pairing_state_unavailable",
            "the profile's pairing state could not be read",
        )
    })?;
    if !paired.is_paired() {
        return Err(Failure::error(
            Phase::Precondition,
            "paired_credential_missing",
            "this operation needs a paired credential; run --integration pair first",
        ));
    }
    Ok(paired)
}

pub fn client_for(
    environment: &Environment,
    paired: &PairedState,
    observer: ObserverHandle,
) -> Result<ObserverClient, Failure> {
    let credential = paired.credential.clone().ok_or_else(|| {
        Failure::error(
            Phase::Precondition,
            "paired_credential_missing",
            "this operation needs a paired credential",
        )
    })?;
    let ans_path = crate::answer::answer_path(&environment.state_path);
    let digest = crate::ack::JournalIdentity::from_credential(&credential).client_cert_sha256;
    let confirmed_matches = match crate::answer::read_answer(&ans_path) {
        Ok(Some(ans)) => ans.confirmed == digest,
        _ => false,
    };
    ObserverClient::new(
        credential,
        std::sync::Arc::new(std::sync::atomic::AtomicBool::new(confirmed_matches)),
    )
    .map(|client| {
        client
            .with_state_path(environment.state_path.clone())
            .with_observer(observer)
    })
    .map_err(|error| {
        Failure::transport(
            Phase::Precondition,
            &error,
            "the stored credential could not be loaded into a client",
        )
    })
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

// ── roundtrip ────────────────────────────────────────────────────────────────

pub async fn roundtrip(
    command: &Command,
    environment: &Environment,
    observer: ObserverHandle,
    counts_source: &Arc<OperationObserver>,
    carrier: Carrier,
) -> OpResult {
    let mut evidence = Evidence {
        segments_listed: Some(false),
        ..Default::default()
    };

    let paired = match load_credential(environment) {
        Ok(paired) => paired,
        Err(failure) => return (Some(failure), evidence),
    };
    let client = match client_for(environment, &paired, observer) {
        Ok(client) => client,
        Err(failure) => return (Some(failure), evidence),
    };

    let budget = OperationBudget::start(command.deadline);
    // The day is named explicitly rather than inferred from a device timezone;
    // the request only has to be authenticated and answered.
    let day = civil::day_string_local(now_secs(), 0);
    progress("listing the journal's segments for the day");
    match budget
        .run(Phase::ListSegments, client.list_segments(&day))
        .await
    {
        Err(deadline) => return (Some(deadline), evidence),
        Ok(Err(error)) => {
            let failure = match &error {
                crate::client::RouteError::Transport(e) => Failure::transport(
                    Phase::ListSegments,
                    e,
                    "the authenticated segment-list request did not complete",
                ),
                crate::client::RouteError::AwaitingConfirmation => Failure::error(
                    Phase::ListSegments,
                    "awaiting_confirmation",
                    "the operation is awaiting mark confirmation",
                ),
            };
            return (Some(failure), evidence);
        }
        Ok(Ok((listed, _))) => {
            evidence.segments_listed = Some(true);
            evidence.segment_count = Some(listed.items.len() as u64);
        }
    }

    let counts = super::report::DialCounts::from(counts_source.snapshot());
    // The single post-await boundary for roundtrip, fetch, and upload sits
    // immediately before relay-path finalization. Assertions drawn from earned
    // data keep precedence; the budget gates the sole remaining route to PASS.
    // Both failures are FAIL, so this ordering can never fabricate a pass.
    if let Some(deadline) = budget.checkpoint(Phase::Assert) {
        return (Some(deadline), evidence);
    }
    (carrier_path_failure(carrier, counts), evidence)
}

// ── fetch ────────────────────────────────────────────────────────────────────

/// Cap on buffered loopback response bytes, derived from what the caller says to
/// expect so a runaway peer cannot grow memory without bound.
fn response_limit(expected_bytes: u64) -> usize {
    const HEAD_SLACK: u64 = 64 * 1024;
    usize::try_from(expected_bytes.saturating_add(HEAD_SLACK).saturating_mul(2))
        .unwrap_or(usize::MAX)
}

/// One HTTP/1.1 GET over the loopback bridge listener.
///
/// The request is built by `spl_core::http` and the response parsed by it too
/// — the same codec the journal leg uses, so this adds no second HTTP stack. The
/// host is explicit because `bridge::authorize` rejects anything but
/// `127.0.0.1:<port>`.
async fn loopback_get(
    port: u16,
    target: &str,
    cookie: Option<&str>,
    limit: usize,
) -> Result<spl_core::http::HttpResponse, TransportError> {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).await?;
    let mut headers = Vec::new();
    if let Some(cookie) = cookie {
        headers.push((
            "cookie".to_string(),
            format!("{}={}", CAP_COOKIE_NAME, cookie),
        ));
    }
    let request = spl_core::http::build_request_with_host(
        "GET",
        target,
        &format!("127.0.0.1:{port}"),
        &headers,
        b"",
    );
    stream.write_all(&request).await?;
    stream.flush().await?;

    let mut buffer = Vec::new();
    let mut chunk = vec![0u8; 64 * 1024];
    loop {
        if let Ok(response) = spl_core::http::parse_response(&buffer) {
            return Ok(response);
        }
        if buffer.len() > limit {
            return Err(TransportError::Mux(spl_core::mux::MuxError::CapExceeded));
        }
        let read = stream.read(&mut chunk).await?;
        if read == 0 {
            // Final attempt on what arrived before the peer closed.
            return spl_core::http::parse_response(&buffer).map_err(TransportError::Http);
        }
        buffer.extend_from_slice(&chunk[..read]);
    }
}

/// The capability the bridge handed back, read from its bootstrap `Set-Cookie`.
fn capability_from_bootstrap(response: &spl_core::http::HttpResponse) -> Option<String> {
    response
        .headers
        .iter()
        .filter(|(name, _)| name == "set-cookie")
        .find_map(|(_, value)| {
            value.split(';').find_map(|part| {
                let (name, cookie) = part.trim().split_once('=')?;
                (name == CAP_COOKIE_NAME).then(|| cookie.to_string())
            })
        })
}

#[allow(clippy::too_many_arguments)]
pub async fn fetch(
    command: &Command,
    environment: &Environment,
    observer: ObserverHandle,
    counts_source: &Arc<OperationObserver>,
    journal_path: &str,
    expected_bytes: u64,
    expected_sha256: &str,
    expected_status: u16,
    carrier: Carrier,
) -> OpResult {
    let mut evidence = Evidence {
        bridge_contacted: Some(false),
        ..Default::default()
    };

    let paired = match load_credential(environment) {
        Ok(paired) => paired,
        Err(failure) => return (Some(failure), evidence),
    };

    let budget = OperationBudget::start(command.deadline);
    progress("starting the production journal bridge");
    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let jv_path = environment
        .state_path
        .with_file_name("journal-version.json");
    let jv = Arc::new(crate::journal_version::JournalVersionController::new(
        jv_path,
    ));
    let binding = paired
        .credential
        .as_ref()
        .map(|c| crate::ack::JournalIdentity::from_credential(c).client_cert_sha256)
        .unwrap_or_default();
    let ans_path = crate::answer::answer_path(&environment.state_path);
    let confirmed = match crate::answer::read_answer(&ans_path) {
        Ok(Some(ans)) if ans.confirmed == binding => binding,
        _ => String::new(),
    };
    let cfg = SyncConfig {
        device_label: environment.device_label.clone(),
        period_secs: environment.period_secs,
        state_path: environment.state_path.clone(),
        segments_root: environment.segments_root.clone(),
        local_offset: Arc::new(FixedOffset(0)),
        journal_version: jv,
        on_new_confirmation: Arc::new(|| {}),
        facts_fn: Arc::new(RawDeviceFacts::default),
        confirmation: Arc::new(Mutex::new(confirmed)),
        tombstone: Arc::new(Mutex::new(None)),
        liveness: Default::default(),
        transfer_activity: Default::default(),
        #[cfg(feature = "awaiting-hold")]
        awaiting_hold: None,
    };
    let access = match CredentialAccess::bind(&paired, &cfg, sync.clone(), observer) {
        Ok(access) => access,
        Err(error) => {
            return (
                Some(Failure::transport(
                    Phase::BridgeStart,
                    &error,
                    "the journal bridge could not bind stored credentials",
                )),
                evidence,
            );
        }
    };
    let handle = match budget
        .run(Phase::BridgeStart, journal_bridge::start_observed(access))
        .await
    {
        Err(deadline) => return (Some(deadline), evidence),
        Ok(Ok(handle)) => handle,
        Ok(Err(error)) => {
            let failure = match error {
                journal_bridge::BridgeStartError::Client(error) => Failure::transport(
                    Phase::BridgeStart,
                    &error,
                    "the journal bridge could not build its client from the stored credential",
                ),
                journal_bridge::BridgeStartError::Bind(_) => Failure::error(
                    Phase::BridgeStart,
                    "bridge_bind_failed",
                    "the journal bridge could not bind its loopback listener",
                ),
                journal_bridge::BridgeStartError::NotReady => Failure::error(
                    Phase::BridgeStart,
                    "not_paired",
                    "the profile has no credential for the bridge",
                ),
                journal_bridge::BridgeStartError::AwaitingConfirmation => Failure::error(
                    Phase::BridgeStart,
                    "awaiting_confirmation",
                    "the journal bridge is awaiting mark confirmation",
                ),
            };
            return (Some(failure), evidence);
        }
    };

    let outcome = fetch_through_bridge(
        &budget,
        &handle,
        journal_path,
        expected_bytes,
        expected_sha256,
        expected_status,
        &mut evidence,
    )
    .await;

    evidence.bridge_contacted = Some(handle.contacted());
    // At zero remainder `run` drops the unpolled future, which drops its
    // oneshot sender. The accept loop's shutdown arm resolves on sender closure,
    // and the current-thread runtime is dropped at execute_inner's tail, so no
    // special begin_shutdown branch is needed.
    let _ = budget.run(Phase::Assert, handle.shutdown_and_wait()).await;

    if let Some(failure) = outcome {
        return (Some(failure), evidence);
    }

    let counts = super::report::DialCounts::from(counts_source.snapshot());
    if let Some(deadline) = budget.checkpoint(Phase::Assert) {
        return (Some(deadline), evidence);
    }
    (carrier_path_failure(carrier, counts), evidence)
}

fn one_time_bootstrap_target(
    issued: Result<String, spl_transport::journal_bridge::BrowserAuthorizationError>,
) -> Result<String, Failure> {
    let url = issued.map_err(|_| {
        Failure::error(
            Phase::BridgeStart,
            "bootstrap_url_unavailable",
            "the journal bridge could not issue a one-time bootstrap address",
        )
    })?;
    url.split_once("://")
        .filter(|(scheme, _)| !scheme.is_empty())
        .and_then(|(_, rest)| rest.split_once('/'))
        .filter(|(authority, path)| !authority.is_empty() && !path.is_empty())
        .map(|(_, path)| format!("/{path}"))
        .ok_or_else(|| {
            Failure::error(
                Phase::BridgeStart,
                "bootstrap_url_unavailable",
                "the journal bridge issued a malformed bootstrap address",
            )
        })
}

async fn fetch_through_bridge(
    budget: &OperationBudget,
    handle: &journal_bridge::JournalBridgeHandle,
    journal_path: &str,
    expected_bytes: u64,
    expected_sha256: &str,
    expected_status: u16,
    evidence: &mut Evidence,
) -> Option<Failure> {
    let port = handle.port();
    let limit = response_limit(expected_bytes);

    // Bootstrap first with a single-use token, and take the capability from
    // the cookie the bridge sets rather than assuming one.
    let bootstrap_target = match one_time_bootstrap_target(handle.issue_url_for_path("/")) {
        Ok(target) => target,
        Err(failure) => return Some(failure),
    };

    progress("bootstrapping the bridge capability");
    let bootstrap = match budget
        .run(
            Phase::BridgeStart,
            loopback_get(port, &bootstrap_target, None, limit),
        )
        .await
    {
        Err(deadline) => return Some(deadline),
        Ok(Err(error)) => {
            return Some(Failure::transport(
                Phase::BridgeStart,
                &error,
                "the bridge bootstrap request failed",
            ))
        }
        Ok(Ok(response)) => response,
    };

    let capability = match capability_from_bootstrap(&bootstrap) {
        Some(capability) => capability,
        None => {
            return Some(Failure::error(
                Phase::BridgeStart,
                "capability_missing",
                "the bridge bootstrap response carried no capability cookie",
            ))
        }
    };

    progress("retrieving the journal path through the bridge");
    let response = match budget
        .run(
            Phase::BridgeFetch,
            loopback_get(port, journal_path, Some(&capability), limit),
        )
        .await
    {
        Err(deadline) => return Some(deadline),
        Ok(Err(error)) => {
            return Some(Failure::transport(
                Phase::BridgeFetch,
                &error,
                "the bridged journal request failed",
            ))
        }
        Ok(Ok(response)) => response,
    };

    let bytes = response.body.len() as u64;
    let digest = ca::sha256_hex(&response.body);
    evidence.http_status = Some(response.status);
    evidence.response_bytes = Some(bytes);
    evidence.response_sha256 = Some(digest.clone());

    fetch_expectation_failure(
        response.status,
        bytes,
        &digest,
        expected_status,
        expected_bytes,
        expected_sha256,
    )
}

/// Compare what came back against every expectation the caller set.
///
/// Pure, so each way the operation turns red is testable without a live bridge.
/// Nothing passes by omission: status, size, and digest are all checked, and the
/// observed values are already recorded in the evidence before this runs.
pub(crate) fn fetch_expectation_failure(
    status: u16,
    bytes: u64,
    digest: &str,
    expected_status: u16,
    expected_bytes: u64,
    expected_sha256: &str,
) -> Option<Failure> {
    if status != expected_status {
        return Some(Failure::assertion(
            Phase::Assert,
            "status_mismatch",
            "the bridged response status did not match --expected-status",
        ));
    }
    if bytes != expected_bytes {
        return Some(Failure::assertion(
            Phase::Assert,
            "size_mismatch",
            "the bridged response byte count did not match --expected-bytes",
        ));
    }
    if digest != expected_sha256 {
        return Some(Failure::assertion(
            Phase::Assert,
            "digest_mismatch",
            "the bridged response SHA-256 did not match --expected-sha256",
        ));
    }
    None
}

// ── upload ───────────────────────────────────────────────────────────────────

/// A one-segment, in-memory [`SealedStore`].
///
/// This is a production seam, not a bypass: the coordinator still hashes the
/// file, builds the multipart ingest, reconciles against `list_segments`, and
/// proves journal custody. Using it avoids fabricating a decimal segment
/// directory purely to make `index * period` land on the caller's instant.
struct SingleSegmentStore {
    segment: SealedSegment,
    file_name: String,
    bytes: Vec<u8>,
    consumed: AtomicBool,
}

impl SealedStore for SingleSegmentStore {
    fn scan(&self) -> std::io::Result<Vec<SealedSegment>> {
        if self.consumed.load(Ordering::SeqCst) {
            return Ok(Vec::new());
        }
        Ok(vec![self.segment.clone()])
    }

    fn read_file(&self, index: u64, name: &str) -> std::io::Result<Vec<u8>> {
        if index == self.segment.index && name == self.file_name {
            return Ok(self.bytes.clone());
        }
        Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "no such segment file",
        ))
    }

    fn remove(&self, _index: u64) -> std::io::Result<()> {
        self.consumed.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn quarantine(&self, _index: u64, _refused_by: &str) -> std::io::Result<()> {
        self.consumed.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn release_refused(&self, _journal: &str) -> std::io::Result<u64> {
        Ok(0)
    }

    fn mark_confirmed(&self, _index: u64) -> std::io::Result<()> {
        self.consumed.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn confirmed(&self) -> std::io::Result<Vec<SealedSegment>> {
        Ok(Vec::new())
    }

    fn list_entries(&self, index: u64) -> std::io::Result<Vec<crate::sealed::DirEntryFact>> {
        if !self.consumed.load(Ordering::SeqCst) && index == self.segment.index {
            Ok(vec![crate::sealed::DirEntryFact {
                name: self.file_name.clone(),
                is_file: true,
                size_bytes: self.bytes.len() as u64,
            }])
        } else {
            Ok(Vec::new())
        }
    }

    fn remove_entry(&self, _index: u64, _name: &str) -> std::io::Result<()> {
        self.consumed.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn remove_dir(&self, _index: u64) -> std::io::Result<()> {
        self.consumed.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn read_ack(&self, _index: u64) -> std::io::Result<Option<crate::ack::UploadAck>> {
        Ok(None)
    }

    fn write_ack(&self, _index: u64, _ack: &crate::ack::UploadAck) -> std::io::Result<()> {
        self.consumed.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn modified(&self, _index: u64, _name: &str) -> std::io::Result<std::time::SystemTime> {
        Ok(std::time::SystemTime::UNIX_EPOCH)
    }

    fn quarantined_media_dirs(&self) -> std::io::Result<u64> {
        Ok(0)
    }
}

/// Turn the caller's `YYYYMMDD` + `HHMMSS_LEN` into a boundary instant, then let
/// production re-derive both strings from it and require an exact match.
///
/// The identity is *earned*, not injected: a value production would not itself
/// produce can never appear in the result.
pub(crate) fn earned_boundary(day: &str, segment: &str, offset: i64) -> Option<(u64, u64)> {
    let year = day.get(0..4)?.parse::<i64>().ok()?;
    let month = day.get(4..6)?.parse::<u32>().ok()?;
    let date = day.get(6..8)?.parse::<u32>().ok()?;
    let (time, len) = segment.split_once('_')?;
    let hour = time.get(0..2)?.parse::<u32>().ok()?;
    let minute = time.get(2..4)?.parse::<u32>().ok()?;
    let second = time.get(4..6)?.parse::<u32>().ok()?;
    let len_secs = len.parse::<u64>().ok()?;

    let boundary = civil::epoch_from_local_parts(year, month, date, hour, minute, second, offset)?;
    if civil::day_string_local(boundary, offset) != day
        || civil::segment_key_string_local(boundary, offset, len_secs) != segment
    {
        return None;
    }
    Some((boundary, len_secs))
}

#[allow(clippy::too_many_arguments)]
pub async fn upload(
    command: &Command,
    environment: &Environment,
    observer: ObserverHandle,
    counts_source: &Arc<OperationObserver>,
    payload: &Path,
    day: &str,
    segment: &str,
    carrier: Carrier,
) -> OpResult {
    let mut evidence = Evidence {
        day: Some(day.to_string()),
        segment: Some(segment.to_string()),
        confirmed: Some(false),
        requested_carrier: Some(carrier.as_str()),
        ..Default::default()
    };

    let paired = match load_credential(environment) {
        Ok(paired) => paired,
        Err(failure) => return (Some(failure), evidence),
    };

    let file_name = match payload.file_name().and_then(|name| name.to_str()) {
        Some(name) if !name.is_empty() => name.to_string(),
        _ => {
            return (
                Some(Failure::error(
                    Phase::Precondition,
                    "payload_name_invalid",
                    "--payload must name a file",
                )),
                evidence,
            )
        }
    };
    let bytes = match std::fs::read(payload) {
        Ok(bytes) if !bytes.is_empty() => bytes,
        Ok(_) => {
            return (
                Some(Failure::error(
                    Phase::Precondition,
                    "payload_empty",
                    "--payload is empty; there would be nothing to upload",
                )),
                evidence,
            )
        }
        Err(_) => {
            return (
                Some(Failure::error(
                    Phase::Precondition,
                    "payload_unreadable",
                    "--payload could not be read",
                )),
                evidence,
            )
        }
    };
    evidence.payload_sha256 = Some(ca::sha256_hex(&bytes));

    // Fixed, caller-scoped offset: the same --day/--segment must mean the same
    // instant on every machine.
    let offset = 0;
    let Some((boundary, len_secs)) = earned_boundary(day, segment, offset) else {
        return (
            Some(Failure::error(
                Phase::Precondition,
                "segment_not_representable",
                "--day and --segment do not round-trip through the journal key derivation; the named instant is not representable",
            )),
            evidence,
        );
    };

    let client = match client_for(environment, &paired, observer) {
        Ok(client) => client,
        Err(failure) => return (Some(failure), evidence),
    };

    let store = SingleSegmentStore {
        segment: SealedSegment {
            index: boundary / environment.period_secs.max(1),
            boundary_epoch_secs: boundary,
            len_secs: Some(len_secs),
            audio_sources: Vec::new(),
            files: vec![file_name.clone()],
        },
        file_name,
        bytes,
        consumed: AtomicBool::new(false),
    };

    let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
    let jv_path = environment
        .state_path
        .with_file_name("journal-version.json");
    let jv = Arc::new(crate::journal_version::JournalVersionController::new(
        jv_path,
    ));
    let coordinator = UploadCoordinator::new(
        Arc::new(client),
        Box::new(store),
        sync.clone(),
        environment.period_secs.max(1),
        Arc::new(FixedOffset(offset)),
        jv,
    );

    progress("uploading through the production coordinator");
    let budget = OperationBudget::start(command.deadline);
    let ticked = budget
        .run(Phase::Ingest, coordinator.tick_with_witness())
        .await;

    // Progress evidence is read whether or not the tick succeeded: a bounded
    // interruption must be visible as bytes sent without a completed close.
    let counts = super::report::DialCounts::from(counts_source.snapshot());
    evidence.bytes_sent_before_close = Some(counts.request_bytes_sent);
    evidence.close_completed = Some(counts.close_completed);
    let confirmed = match ticked {
        Err(deadline) => return (Some(deadline), evidence),
        Ok(Err(error)) => {
            let failure = match &error {
                crate::client::RouteError::Transport(e) => Failure::transport(
                    Phase::Ingest,
                    e,
                    "the production uploader could not deliver the segment",
                ),
                crate::client::RouteError::AwaitingConfirmation => Failure::error(
                    Phase::Ingest,
                    "awaiting_confirmation",
                    "the operation is awaiting mark confirmation",
                ),
            };
            return (Some(failure), evidence);
        }
        Ok(Ok(confirmed)) => confirmed,
    };

    if let Err(failure) = record_custody_witness(&mut evidence, &confirmed) {
        return (Some(failure), evidence);
    }

    if let Some(deadline) = budget.checkpoint(Phase::Assert) {
        return (Some(deadline), evidence);
    }
    (carrier_path_failure(carrier, counts), evidence)
}

/// Populate pass-shaped upload evidence only after a complete coordinator
/// witness exists. The coordinator's type makes an unproven server segment key
/// unavailable here.
fn record_custody_witness(
    evidence: &mut Evidence,
    confirmed: &[crate::coordinator::ConfirmedUpload],
) -> Result<(), Failure> {
    let [confirmed] = confirmed else {
        return Err(Failure::assertion(
            Phase::Reconcile,
            "custody_not_proven",
            "the journal accepted the segment but custody of every submitted file was not proven by the segment listing",
        ));
    };
    let [file] = confirmed.files.as_slice() else {
        return Err(Failure::assertion(
            Phase::Reconcile,
            "custody_file_witness_missing",
            "the custody witness did not contain the submitted file",
        ));
    };
    evidence.confirmed = Some(true);
    evidence.server_segment = Some(confirmed.server_segment.clone());
    evidence.observed_carrier = Some(confirmed.metadata.path.as_str());
    evidence.server_submitted_name = Some(file.submitted.clone());
    evidence.server_sha256 = Some(file.sha256.clone());
    evidence.server_size = Some(file.size);
    evidence.server_disposition = file.disposition.clone();
    evidence.server_custody_status = file.listing_status;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[cfg(feature = "transport-tests")]
    use rcgen::{CertificateParams, KeyPair, PKCS_ECDSA_P256_SHA256};
    #[cfg(feature = "transport-tests")]
    use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
    #[cfg(feature = "transport-tests")]
    use spl_core::frame::{Frame, FrameDecoder, FLAG_CLOSE, FLAG_DATA};
    #[cfg(feature = "transport-tests")]
    use tokio::net::TcpListener;
    #[cfg(feature = "transport-tests")]
    use tokio_rustls::TlsAcceptor;

    // Previous-model disclaimer: Retained under the 12.2.0 receipt model.
    #[cfg(feature = "transport-tests")]
    #[test]
    fn upload_without_a_custody_witness_has_no_pass_shaped_terminal_outcome() {
        let root = temp_root("upload-unconfirmed");
        let environment = environment(root.path());
        let payload = root.path().join("payload.bin");
        std::fs::write(&payload, b"unconfirmed payload").unwrap();
        let (server_config, pin) = roundtrip_server_config();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            runtime.block_on(async move {
                let listener = TcpListener::from_std(listener).unwrap();
                let acceptor = TlsAcceptor::from(Arc::new(server_config));
                for body in [
                    r#"{"status":"ok","segment":"143000_300"}"#,
                    r#"{"items":[],"total":0,"protocol_version":3}"#,
                ] {
                    let (tcp, _) = listener.accept().await.unwrap();
                    let mut tls = acceptor.accept(tcp).await.unwrap();
                    let stream_id = read_closed_stream_id(&mut tls)
                        .await
                        .expect("the production uploader closes each request");
                    let response = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
                        body.len()
                    );
                    let frame =
                        Frame::new(stream_id, FLAG_DATA | FLAG_CLOSE, response.into_bytes());
                    tls.write_all(&frame.encode().unwrap()).await.unwrap();
                    tls.flush().await.unwrap();
                    let _ = tls.shutdown().await;
                }
            });
        });
        let paired = PairedState {
            credential: Some(roundtrip_credential(pin, port)),
            ..Default::default()
        };
        paired.save(&environment.state_path).unwrap();
        let credential = paired.credential.as_ref().unwrap();
        crate::answer::note_unverified_pairing(
            &environment.state_path,
            credential,
            &crate::ack::JournalIdentity::from_credential(credential).client_cert_sha256,
        )
        .unwrap();
        let cache = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
        crate::answer::settle_grandfather(&environment.state_path, &cache).unwrap();

        let argv = vec![
            "--integration".to_string(),
            "upload".to_string(),
            "--deadline-secs".to_string(),
            "5".to_string(),
            "--payload".to_string(),
            payload.display().to_string(),
            "--day".to_string(),
            "20260617".to_string(),
            "--segment".to_string(),
            "143000_300".to_string(),
            "--carrier".to_string(),
            "direct".to_string(),
        ];
        let selection = super::super::selected(&argv).expect("the upload mode is selected");
        let outcome = super::super::report_for(selection, &environment);
        let json = outcome.json();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        server.join().unwrap();

        assert_eq!(
            outcome.exit_code,
            super::super::report::EXIT_ASSERTION_FAILED
        );
        assert_eq!(value["verdict"], "FAIL");
        assert_eq!(value["reason"], "custody_not_proven");
        assert_eq!(value["evidence"]["confirmed"], false);
        for field in [
            "observed_carrier",
            "server_segment",
            "server_submitted_name",
            "server_sha256",
            "server_size",
            "server_disposition",
            "server_custody_status",
        ] {
            assert!(
                value["evidence"][field].is_null(),
                "unproven upload must not emit pass-shaped {field} evidence"
            );
        }
    }

    fn environment(root: &Path) -> Environment {
        Environment {
            state_path: root.join("pairing.json"),
            segments_root: root.join("segments"),
            device_label: "box".into(),
            app_version: "1.0.0".into(),
            period_secs: 300,
            executable: None,
            source_commit: None,
        }
    }

    fn temp_root(tag: &str) -> tempfile::TempDir {
        tempfile::Builder::new()
            .prefix(&format!("plw-integration-{tag}-"))
            .tempdir()
            .unwrap()
    }

    // Deliberate build-unit-local overlap with tests/support/journal_fake.rs:
    // in-crate tests cannot import an integration-test module, and this fixture
    // needs only two requests decoded through FLAG_CLOSE.
    #[cfg(feature = "transport-tests")]
    fn roundtrip_server_config() -> (rustls::ServerConfig, Vec<u8>) {
        let key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
        let params = CertificateParams::new(vec!["spl.local".to_string()]).unwrap();
        let cert = params.self_signed(&key).unwrap();
        let cert_der = CertificateDer::from(cert.der().to_vec());
        let pin = ca::sha256(cert_der.as_ref())[..16].to_vec();
        let key_der = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der()));
        let config = rustls::ServerConfig::builder_with_provider(Arc::new({
            #[allow(deprecated)]
            {
                rustls::crypto::ring::default_provider()
            }
        }))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![cert_der], key_der)
        .unwrap();
        (config, pin)
    }

    #[cfg(feature = "transport-tests")]
    fn roundtrip_credential(pin: Vec<u8>, port: u16) -> crate::credential::Credential {
        let key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
        let params = CertificateParams::new(vec!["observer.test".to_string()]).unwrap();
        let cert = params.self_signed(&key).unwrap();
        crate::credential::Credential {
            client_key_pem: key.serialize_pem(),
            client_cert_pem: cert.pem(),
            ca_chain_pem: vec![cert.pem()],
            ca_fp_prefix: pin,
            instance_id: "test-instance".into(),
            home_label: "Home".into(),
            endpoints: vec![crate::credential::EndpointAddr {
                host: "127.0.0.1".into(),
                port,
            }],
            relay_origin: None,
            device_token: None,
            device_token_expires_at: None,
        }
    }

    #[cfg(feature = "transport-tests")]
    async fn read_closed_stream_id(
        tls: &mut tokio_rustls::server::TlsStream<TcpStream>,
    ) -> Option<u32> {
        let mut decoder = FrameDecoder::new();
        let mut buf = [0u8; 4096];
        loop {
            let read = tls.read(&mut buf).await.ok()?;
            if read == 0 {
                return None;
            }
            decoder.feed(&buf[..read]);
            for frame in decoder.drain().ok()? {
                if frame.flags & FLAG_CLOSE != 0 {
                    return Some(frame.stream_id);
                }
            }
        }
    }

    #[cfg(feature = "transport-tests")]
    async fn advance_past_roundtrip_budget() {
        tokio::time::advance(Duration::from_secs(8)).await;
        tokio::task::yield_now().await;
    }

    #[cfg(feature = "transport-tests")]
    async fn fault_past_roundtrip_budget(faulted: &AtomicBool) {
        faulted.store(true, Ordering::SeqCst);
        advance_past_roundtrip_budget().await;
    }

    #[cfg(feature = "transport-tests")]
    async fn serve_delayed_roundtrip(
        listener: TcpListener,
        acceptor: TlsAcceptor,
        faulted: Arc<AtomicBool>,
    ) {
        // This fake owns the test's only clock movement, so every exit must
        // advance past the operation budget or production can wait forever on
        // a timer that automatic paused-time advancement cannot drive.
        let Ok((tcp, _)) = listener.accept().await else {
            fault_past_roundtrip_budget(&faulted).await;
            return;
        };
        let Ok(mut tls) = acceptor.accept(tcp).await else {
            fault_past_roundtrip_budget(&faulted).await;
            return;
        };
        let Some(stream_id) = read_closed_stream_id(&mut tls).await else {
            fault_past_roundtrip_budget(&faulted).await;
            return;
        };
        // Let the one list-segments request consume its complete operation
        // budget. The response remains unconditional and tolerates a peer that
        // has already gone away after the deadline resolves.
        advance_past_roundtrip_budget().await;
        let body = br#"{"items":[],"total":0,"protocol_version":3}"#;
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            body.len(),
            String::from_utf8_lossy(body)
        );
        let frame = Frame::new(stream_id, FLAG_DATA | FLAG_CLOSE, response.into_bytes());
        if let Ok(encoded) = frame.encode() {
            let _ = tls.write_all(&encoded).await;
            let _ = tls.flush().await;
        }
        let _ = tls.shutdown().await;
    }

    #[cfg(feature = "transport-tests")]
    #[tokio::test(start_paused = true)]
    async fn roundtrip_budget_bounds_the_segment_list_request() {
        let root = temp_root("roundtrip-budget");
        let environment = environment(root.path());
        let (server_config, pin) = roundtrip_server_config();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let paired = PairedState {
            credential: Some(roundtrip_credential(pin, port)),
            ..Default::default()
        };
        paired.save(&environment.state_path).unwrap();
        let credential = paired.credential.as_ref().unwrap();
        crate::answer::note_unverified_pairing(
            &environment.state_path,
            credential,
            &crate::ack::JournalIdentity::from_credential(credential).client_cert_sha256,
        )
        .unwrap();
        let cache = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
        crate::answer::settle_grandfather(&environment.state_path, &cache).unwrap();
        let fixture_faulted = Arc::new(AtomicBool::new(false));

        // Tokio cannot auto-advance paused time while a blocking task is
        // running. Holding one for the whole test makes every clock movement
        // explicit and prevents readiness windows from being skipped. Await
        // its started signal before the operation so no auto-advance window
        // remains before the budget is established.
        let (started_tx, started_rx) = tokio::sync::oneshot::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
        let inhibitor = tokio::task::spawn_blocking(move || {
            let _ = started_tx.send(());
            let _ = release_rx.recv();
        });
        started_rx.await.unwrap();
        let server = tokio::spawn(serve_delayed_roundtrip(
            listener,
            TlsAcceptor::from(Arc::new(server_config)),
            fixture_faulted.clone(),
        ));

        let command = Command {
            operation: super::super::args::Operation::Roundtrip,
            deadline: Duration::from_secs(8),
            max_dials: None,
            args: OperationArgs::Roundtrip {
                carrier: Carrier::Direct,
            },
        };
        let counts_source = OperationObserver::new();
        let started = tokio::time::Instant::now();
        let (failure, _evidence) = roundtrip(
            &command,
            &environment,
            Some(counts_source.clone()),
            &counts_source,
            Carrier::Direct,
        )
        .await;
        let elapsed = started.elapsed();

        drop(release_tx);
        inhibitor.await.unwrap();
        server.abort();
        let _ = server.await;

        assert!(
            !fixture_faulted.load(Ordering::SeqCst),
            "the fake journal hit a socket fault"
        );
        let failure = failure.expect("the shared budget must expire");
        assert!(
            matches!(
                failure,
                Failure::Deadline {
                    phase: Phase::ListSegments
                }
            ),
            "expected list_segments deadline, got {failure:?}; virtual elapsed {elapsed:?}"
        );
        assert_eq!(elapsed, Duration::from_secs(8));
    }

    #[test]
    fn an_absent_profile_is_empty() {
        let root = temp_root("empty");
        assert!(empty_profile_failure(&environment(root.path())).is_none());
    }

    #[test]
    fn a_present_state_file_is_not_empty_even_with_a_null_credential() {
        let root = temp_root("null-cred");
        let environment = environment(root.path());
        std::fs::write(&environment.state_path, br#"{"credential":null}"#).unwrap();
        let failure = empty_profile_failure(&environment).unwrap();
        assert_eq!(failure.exit_code(), super::super::report::EXIT_ERROR);
    }

    #[test]
    fn a_stray_tmp_sibling_alone_is_partial_and_fails_closed() {
        let root = temp_root("stray-tmp");
        let environment = environment(root.path());
        std::fs::write(environment.state_tmp_path(), b"{}").unwrap();
        assert!(empty_profile_failure(&environment).is_some());
    }

    #[test]
    fn clearing_removes_both_files_and_reports_absence() {
        let root = temp_root("clear");
        let environment = environment(root.path());
        std::fs::write(&environment.state_path, b"{}").unwrap();
        std::fs::write(environment.state_tmp_path(), b"{}").unwrap();

        assert!(clear_local_credential(&environment));
        assert!(!environment.state_path.exists());
        assert!(!environment.state_tmp_path().exists());
        // No credential is loadable through the production API afterwards.
        assert!(!PairedState::load(&environment.state_path)
            .unwrap()
            .is_paired());
    }

    #[test]
    fn clearing_an_already_empty_profile_is_a_no_op_that_still_reports_true() {
        let root = temp_root("clear-empty");
        assert!(clear_local_credential(&environment(root.path())));
    }

    #[test]
    fn a_caller_named_segment_must_round_trip_through_production_derivation() {
        let (boundary, len) = earned_boundary("20260617", "143000_300", 0).unwrap();
        assert_eq!(civil::day_string_local(boundary, 0), "20260617");
        assert_eq!(
            civil::segment_key_string_local(boundary, 0, len),
            "143000_300"
        );
        assert_eq!(len, 300);
    }

    #[test]
    fn an_unrepresentable_caller_name_is_refused_rather_than_injected() {
        for (day, segment) in [
            ("20260231", "143000_300"), // no such date
            ("20261317", "143000_300"), // no such month
            ("20260617", "253000_300"), // no such hour
            ("20260617", "146000_300"), // no such minute
            ("19690101", "000000_300"), // before the epoch
        ] {
            assert!(
                earned_boundary(day, segment, 0).is_none(),
                "{day} {segment} must not be representable"
            );
        }
    }

    #[test]
    fn the_synthetic_store_serves_exactly_one_segment_then_nothing() {
        let store = SingleSegmentStore {
            segment: SealedSegment {
                index: 4,
                boundary_epoch_secs: 1_200,
                len_secs: Some(300),
                audio_sources: Vec::new(),
                files: vec!["screen.mp4".to_string()],
            },
            file_name: "screen.mp4".to_string(),
            bytes: b"MP4".to_vec(),
            consumed: AtomicBool::new(false),
        };

        assert_eq!(store.scan().unwrap().len(), 1);
        assert_eq!(store.read_file(4, "screen.mp4").unwrap(), b"MP4");
        assert!(store.read_file(4, "other.bin").is_err());
        assert!(store.read_file(5, "screen.mp4").is_err());
        assert!(store.confirmed().unwrap().is_empty());

        store.mark_confirmed(4).unwrap();
        assert!(
            store.scan().unwrap().is_empty(),
            "a consumed segment is never offered again"
        );
    }

    #[test]
    fn response_limit_bounds_a_runaway_peer() {
        assert!(response_limit(1) > 1);
        assert_eq!(response_limit(u64::MAX), usize::MAX);
    }

    /// A syntactically valid `0x06` relay link whose relay origin is unreachable,
    /// so the ceremony genuinely starts and genuinely fails.
    fn unreachable_relay_link() -> String {
        // [version][8-byte secret][spki tag][16-byte spki][origin len][origin]
        relay_link_with_origin("https://127.0.0.1:1")
    }

    fn relay_link_with_origin(origin: &str) -> String {
        let mut blob = vec![0x06u8];
        blob.extend_from_slice(&[0xA1; 8]);
        blob.push(0x01);
        blob.extend_from_slice(&[0xB2; 16]);
        blob.push(u8::try_from(origin.len()).unwrap());
        blob.extend_from_slice(origin.as_bytes());
        format!(
            "https://go.solstone.app/p#{}",
            spl_core::crockford::encode(&blob)
        )
    }

    /// A well-formed `0x05` multi-direct IPv4 link.
    ///
    /// Layout: `[version][addr type][candidate count][port][4 bytes per
    /// candidate][16-byte nonce][16-byte CA fp]`. The address must be inside the
    /// protocol's allowed direct ranges or the parser refuses it before form ever
    /// comes up.
    fn valid_direct_link() -> String {
        let mut blob = vec![0x05u8, 0x01, 0x01];
        blob.extend_from_slice(&7657u16.to_be_bytes());
        blob.extend_from_slice(&[192, 168, 1, 10]);
        blob.extend_from_slice(&[0xC3; 16]);
        blob.extend_from_slice(&[0xD4; 16]);
        format!(
            "https://go.solstone.app/p#{}",
            spl_core::crockford::encode(&blob)
        )
    }

    fn pair_command(deadline_secs: u64) -> Command {
        Command {
            operation: super::super::args::Operation::Pair,
            deadline: Duration::from_secs(deadline_secs),
            max_dials: None,
            args: OperationArgs::Pair {
                carrier: Carrier::Relay,
                mark: ("word1".to_string(), "word2".to_string()),
            },
        }
    }

    #[test]
    fn the_test_relay_link_really_is_relay_form() {
        assert!(matches!(
            pairlink::parse(&unreachable_relay_link()).unwrap(),
            ParsedPairLink::Relay(_)
        ));
    }

    #[test]
    fn direct_pairing_never_claims_relay_enrollment_residue() {
        let possible = ceremony_residue(Carrier::Direct, &None, Residue::Possible);
        assert_eq!(possible.journal_pairing_identity, Residue::Possible);
        assert_eq!(possible.relay_device_enrollment, Residue::None);

        let present = ceremony_residue(Carrier::Direct, &None, Residue::Present);
        assert_eq!(present.journal_pairing_identity, Residue::Present);
        assert_eq!(present.relay_device_enrollment, Residue::None);
    }

    #[test]
    fn relay_residue_tracks_enrollment_observation_independently_of_pairing() {
        let observer = OperationObserver::new();
        let handle = Some(observer.clone());
        let report = || ceremony_residue(Carrier::Relay, &handle, Residue::Present);
        assert_eq!(report().relay_device_enrollment, Residue::None);
        observer.record_legacy_enrollment_possible();
        assert_eq!(report().relay_device_enrollment, Residue::Possible);
        assert_eq!(report().journal_pairing_identity, Residue::Present);
        observer.clear_legacy_enrollment_possible();
        assert_eq!(report().relay_device_enrollment, Residue::None);
    }

    #[test]
    fn a_failed_pair_leaves_no_loadable_credential_and_names_remote_residue() {
        let root = temp_root("failed-pair");
        let environment = environment(root.path());
        let link = unreachable_relay_link();

        let runtime = super::super::runtime().unwrap();
        let (failure, evidence) = runtime.block_on(pair(
            &pair_command(20),
            &environment,
            Some(OperationObserver::new()),
            link.clone(),
            Carrier::Relay,
            ("word1".to_string(), "word2".to_string()),
        ));

        let failure = failure.expect("an unreachable relay cannot pair");
        assert_eq!(failure.phase(), Phase::Pair);

        // Nothing loadable, and nothing left behind on disk either.
        assert!(!environment.state_path.exists());
        assert!(!environment.state_tmp_path().exists());
        assert!(!PairedState::load(&environment.state_path)
            .unwrap()
            .is_paired());
        assert_eq!(evidence.local_residue_cleared, Some(true));
        assert_eq!(evidence.state_written, Some(false));

        // The ceremony began, so remote residue is honestly "possible" rather
        // than a fabricated "none".
        let residue = evidence.remote_residue.expect("residue is reported");
        assert_eq!(residue.journal_pairing_identity, Residue::Possible);
        assert_eq!(residue.relay_device_enrollment, Residue::None);
    }

    #[test]
    fn a_failed_pair_never_reflects_the_link_into_its_result() {
        let root = temp_root("pair-redaction");
        let environment = environment(root.path());
        let link = unreachable_relay_link();
        let fragment = link.rsplit('#').next().unwrap().to_string();

        let runtime = super::super::runtime().unwrap();
        let (failure, evidence) = runtime.block_on(pair(
            &pair_command(20),
            &environment,
            Some(OperationObserver::new()),
            link.clone(),
            Carrier::Relay,
            ("word1".to_string(), "word2".to_string()),
        ));

        let rendered = format!("{failure:?}{evidence:?}");
        assert!(!rendered.contains(&link));
        assert!(!rendered.contains(&fragment));
        assert!(!rendered.contains("127.0.0.1"));
    }

    #[test]
    fn non_https_06_refused_at_validation_with_no_dials_or_pairing_changes() {
        let root = temp_root("pair-non-https");
        let environment = environment(root.path());
        let runtime = super::super::runtime().unwrap();
        let observer = OperationObserver::new();
        let (failure, evidence) = runtime.block_on(pair(
            &pair_command(20),
            &environment,
            Some(observer.clone()),
            relay_link_with_origin("http://127.0.0.1:1"),
            Carrier::Relay,
            ("word1".to_string(), "word2".to_string()),
        ));
        assert_eq!(failure.unwrap().phase(), Phase::Validate);
        assert_eq!(observer.snapshot().dial_attempts, 0);
        assert_eq!(evidence.state_written, Some(false));
        assert!(!environment.state_path.exists());
    }

    #[test]
    fn a_pair_link_carrier_mismatch_is_refused_before_any_network_work() {
        let root = temp_root("pair-carrier-mismatch");
        let environment = environment(root.path());

        let link = valid_direct_link();
        // The link really is a well-formed direct link, so this exercises the
        // explicit carrier assertion and not an incidental parse failure.
        assert!(matches!(
            pairlink::parse(&link).unwrap(),
            ParsedPairLink::Direct(_)
        ));

        let runtime = super::super::runtime().unwrap();
        let observer = OperationObserver::new();
        let (failure, _) = runtime.block_on(pair(
            &pair_command(20),
            &environment,
            Some(observer.clone()),
            link,
            Carrier::Relay,
            ("word1".to_string(), "word2".to_string()),
        ));

        let failure = failure.expect("a direct link cannot satisfy relay");
        assert_eq!(failure.phase(), Phase::Validate);
        assert!(
            matches!(&failure, Failure::Assertion { reason, .. } if reason == "carrier_mismatch"),
            "expected the carrier mismatch refusal, got {failure:?}"
        );
        assert_eq!(
            observer.snapshot().dial_attempts,
            0,
            "refusal must precede every dial"
        );
    }

    #[test]
    fn an_unparseable_link_is_refused_with_the_sanitizer_s_own_token() {
        let root = temp_root("bad-link");
        let environment = environment(root.path());
        let runtime = super::super::runtime().unwrap();

        for link in [
            "not-a-link".to_string(),
            "https://go.solstone.app/p#!!!!".to_string(),
            // Valid crockford, unsupported version byte.
            format!(
                "https://go.solstone.app/p#{}",
                spl_core::crockford::encode(&[0x09u8; 40])
            ),
        ] {
            let observer = OperationObserver::new();
            let (failure, _) = runtime.block_on(pair(
                &pair_command(20),
                &environment,
                Some(observer.clone()),
                link.clone(),
                Carrier::Relay,
                ("word1".to_string(), "word2".to_string()),
            ));
            let failure = failure.expect("an unparseable link cannot pair");
            assert_eq!(failure.phase(), Phase::Validate);
            assert!(
                matches!(&failure, Failure::Error { reason, .. } if reason == "pair_link"),
                "expected the pair_link token for {link:?}, got {failure:?}"
            );
            assert_eq!(observer.snapshot().dial_attempts, 0);
            // The rejected link is never reflected back.
            assert!(!format!("{failure:?}").contains(&link));
        }
    }

    #[test]
    fn pair_refuses_a_non_empty_profile_before_dialing() {
        let root = temp_root("pair-nonempty");
        let environment = environment(root.path());
        std::fs::write(&environment.state_path, br#"{"credential":null}"#).unwrap();

        let runtime = super::super::runtime().unwrap();
        let observer = OperationObserver::new();
        let (failure, _) = runtime.block_on(pair(
            &pair_command(20),
            &environment,
            Some(observer.clone()),
            unreachable_relay_link(),
            Carrier::Relay,
            ("word1".to_string(), "word2".to_string()),
        ));

        let failure = failure.expect("a non-empty profile fails closed");
        assert_eq!(failure.phase(), Phase::Precondition);
        assert_eq!(observer.snapshot().dial_attempts, 0);
        // The precondition must not delete the operator's existing profile.
        assert!(environment.state_path.exists());
    }

    #[test]
    fn every_fetch_expectation_can_turn_the_operation_red() {
        let digest = "a".repeat(64);
        assert!(fetch_expectation_failure(200, 10, &digest, 200, 10, &digest).is_none());

        let status = fetch_expectation_failure(404, 10, &digest, 200, 10, &digest).unwrap();
        assert!(
            matches!(&status, Failure::Assertion { reason, .. } if reason == "status_mismatch")
        );

        let size = fetch_expectation_failure(200, 9, &digest, 200, 10, &digest).unwrap();
        assert!(matches!(&size, Failure::Assertion { reason, .. } if reason == "size_mismatch"));

        let other = "b".repeat(64);
        let sha = fetch_expectation_failure(200, 10, &other, 200, 10, &digest).unwrap();
        assert!(matches!(&sha, Failure::Assertion { reason, .. } if reason == "digest_mismatch"));

        // Every mismatch is an assertion failure, never a dependency error.
        for failure in [status, size, sha] {
            assert_eq!(
                failure.exit_code(),
                super::super::report::EXIT_ASSERTION_FAILED
            );
        }
    }

    #[test]
    fn capability_is_read_from_the_bootstrap_cookie() {
        let response = spl_core::http::HttpResponse {
            status: 200,
            headers: vec![(
                "set-cookie".to_string(),
                format!("{}=abc123; Path=/; HttpOnly", CAP_COOKIE_NAME),
            )],
            body: Vec::new(),
        };
        assert_eq!(
            capability_from_bootstrap(&response),
            Some("abc123".to_string())
        );

        let without = spl_core::http::HttpResponse {
            status: 200,
            headers: vec![("set-cookie".to_string(), "sid=journal".to_string())],
            body: Vec::new(),
        };
        assert_eq!(capability_from_bootstrap(&without), None);
    }

    fn failure_guidance(failure: &Failure) -> &str {
        match failure {
            Failure::Error { guidance, .. } | Failure::Assertion { guidance, .. } => guidance,
            Failure::Deadline { .. } => panic!("expected error failure, got deadline"),
        }
    }

    #[test]
    fn pair_transport_guidance_distinguishes_carriers_reachability_and_post_ceremony_faults() {
        let generic_direct = failure_guidance(&pair_transport_failure(
            Carrier::Direct,
            &TransportError::Pairing("protocol mismatch".into()),
        ))
        .to_owned();
        let generic_relay = failure_guidance(&pair_transport_failure(
            Carrier::Relay,
            &TransportError::Pairing("protocol mismatch".into()),
        ))
        .to_owned();
        assert_eq!(generic_direct, generic_relay);

        let io_direct = failure_guidance(&pair_transport_failure(
            Carrier::Direct,
            &TransportError::Io(std::io::Error::new(
                std::io::ErrorKind::ConnectionRefused,
                "refused",
            )),
        ))
        .to_owned();
        let io_relay = failure_guidance(&pair_transport_failure(
            Carrier::Relay,
            &TransportError::Io(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "timed out",
            )),
        ))
        .to_owned();
        let tls_direct = failure_guidance(&pair_transport_failure(
            Carrier::Direct,
            &TransportError::Tls("10.0.0.5:7657 handshake failed".into()),
        ))
        .to_owned();
        let tls_relay = failure_guidance(&pair_transport_failure(
            Carrier::Relay,
            &TransportError::Tls("relay ws upgrade: 127.0.0.1 refused".into()),
        ))
        .to_owned();
        let upgrade_rejected = failure_guidance(&pair_transport_failure(
            Carrier::Relay,
            &TransportError::Relay(RelayError::UpgradeRejected),
        ))
        .to_owned();
        let relay_drop = failure_guidance(&pair_transport_failure(
            Carrier::Relay,
            &TransportError::Relay(RelayError::Abnormal),
        ))
        .to_owned();
        let no_endpoint = failure_guidance(&pair_transport_failure(
            Carrier::Relay,
            &TransportError::NoEndpoint,
        ))
        .to_owned();
        let window_closed = failure_guidance(&pair_transport_failure(
            Carrier::Direct,
            &TransportError::PairWindowClosed,
        ))
        .to_owned();
        let relay_window_closed = failure_guidance(&pair_transport_failure(
            Carrier::Relay,
            &TransportError::Relay(RelayError::PairWindowClosed),
        ))
        .to_owned();
        let http_410_closed = failure_guidance(&pair_transport_failure(
            Carrier::Direct,
            &TransportError::Rejected {
                status: 410,
                body: "SECRET".into(),
            },
        ))
        .to_owned();
        let bad_link = failure_guidance(&pair_transport_failure(
            Carrier::Direct,
            &TransportError::PairLink("token=secret".into()),
        ))
        .to_owned();

        // Reachability, TLS, relay-upgrade, relay-drop, post-ceremony missing route,
        // closed-window, and bad-link classes stay distinct from the generic fallback.
        for distinct in [
            &io_direct,
            &io_relay,
            &tls_direct,
            &tls_relay,
            &upgrade_rejected,
            &relay_drop,
            &no_endpoint,
            &window_closed,
            &bad_link,
        ] {
            assert_ne!(distinct, &generic_direct);
        }
        // Carrier separation: direct vs relay must not emit identical copy for Io or Tls.
        assert_ne!(io_direct, io_relay);
        assert_ne!(tls_direct, tls_relay);
        // Post-ceremony NoEndpoint must never collapse into pre-contact Io.
        assert_ne!(no_endpoint, io_direct);
        assert_ne!(no_endpoint, io_relay);
        // All three closed-window representations map to the same class.
        assert_eq!(window_closed, relay_window_closed);
        assert_eq!(window_closed, http_410_closed);
        assert_ne!(window_closed, bad_link);
        // Transient relay drops stay grouped together and distinct from upgrade rejection.
        assert_eq!(
            relay_drop,
            failure_guidance(&pair_transport_failure(
                Carrier::Relay,
                &TransportError::Relay(RelayError::Overflow),
            ))
        );
        assert_eq!(
            relay_drop,
            failure_guidance(&pair_transport_failure(
                Carrier::Relay,
                &TransportError::Relay(RelayError::Stalled),
            ))
        );
        assert_ne!(relay_drop, upgrade_rejected);
    }

    #[test]
    fn pair_transport_failure_preserves_global_overrides_bounds_and_redaction() {
        let global_cases = [
            TransportError::ReplayUnsafe,
            TransportError::RelayDisabled,
            TransportError::RelayRetired,
            TransportError::RelayPublicationRejected,
            TransportError::RelayPublicationIndeterminate,
        ];
        for error in &global_cases {
            let direct = pair_transport_failure(Carrier::Direct, error);
            let relay = pair_transport_failure(Carrier::Relay, error);
            let direct_fallback = Failure::transport(Phase::Pair, error, "unused");
            assert_eq!(
                failure_guidance(&direct),
                failure_guidance(&direct_fallback)
            );
            assert_eq!(failure_guidance(&relay), failure_guidance(&direct_fallback));
        }

        let all_cases = [
            TransportError::Io(std::io::Error::other("C:\\Users\\secret\\pairing.json")),
            TransportError::Tls("10.0.0.5:7657 SECRET".into()),
            TransportError::NoEndpoint,
            TransportError::PairWindowClosed,
            TransportError::PairLink("https://go.solstone.app/p#TOKEN".into()),
            TransportError::Pairing("SECRET".into()),
            TransportError::Rejected {
                status: 410,
                body: "token=abc".into(),
            },
            TransportError::Rejected {
                status: 500,
                body: "SECRET".into(),
            },
            TransportError::Relay(RelayError::UpgradeRejected),
            TransportError::Relay(RelayError::PairWindowClosed),
            TransportError::Relay(RelayError::Abnormal),
            TransportError::Relay(RelayError::Overflow),
            TransportError::Relay(RelayError::Stalled),
            TransportError::Relay(RelayError::Unpaid),
            TransportError::ReplayUnsafe,
            TransportError::RelayDisabled,
            TransportError::RelayRetired,
            TransportError::RelayPublicationRejected,
            TransportError::RelayPublicationIndeterminate,
        ];
        for carrier in [Carrier::Direct, Carrier::Relay] {
            for error in &all_cases {
                let failure = pair_transport_failure(carrier, error);
                let guidance = failure_guidance(&failure);
                assert!(!guidance.is_empty());
                assert!(!guidance.contains('\n') && !guidance.contains('\r'));
                assert!(
                    guidance.chars().count() <= 240,
                    "guidance too long: {guidance}"
                );
                for secret in ["SECRET", "TOKEN", "token=", "Users", "10.0.0.5", "https://"] {
                    assert!(!guidance.contains(secret), "{secret} leaked in {guidance}");
                }
            }
        }
    }

    #[test]
    fn one_time_bootstrap_target_extracts_token_path_and_refuses_errors() {
        let target = one_time_bootstrap_target(Ok(
            "http://127.0.0.1:41234/_bridge/bootstrap?token=abc123".to_string(),
        ))
        .expect("valid one-time token URL extracts target");
        assert_eq!(target, "/_bridge/bootstrap?token=abc123");
        assert!(!target.contains("cap="));

        let err_failure = one_time_bootstrap_target(Err(
            spl_transport::journal_bridge::BrowserAuthorizationError::InvalidPath,
        ))
        .expect_err("authorization error must fail closed");
        assert_eq!(err_failure.phase(), Phase::BridgeStart);
        assert!(
            matches!(&err_failure, Failure::Error { reason, .. } if reason == "bootstrap_url_unavailable"),
            "unexpected failure: {err_failure:?}"
        );

        for bad in [
            "",
            "no-scheme",
            "http://127.0.0.1:41234",
            "http://127.0.0.1:41234/",
            "://127.0.0.1:41234/_bridge/bootstrap?token=abc",
            "http:///_bridge/bootstrap?token=abc",
        ] {
            let failure = one_time_bootstrap_target(Ok(bad.to_string()))
                .expect_err("malformed bootstrap URL must not fall back to bare bootstrap route");
            assert_eq!(failure.phase(), Phase::BridgeStart, "url={bad:?}");
            assert!(
                matches!(&failure, Failure::Error { reason, .. } if reason == "bootstrap_url_unavailable"),
                "url={bad:?}, failure={failure:?}"
            );
        }
    }

    #[cfg(feature = "transport-tests")]
    #[test]
    fn pair_end_to_end_unreachable_direct_and_relay_use_carrier_guidance() {
        let direct_root = temp_root("pair-unreachable-direct");
        let relay_root = temp_root("pair-unreachable-relay");
        let runtime = super::super::runtime().unwrap();
        let generic = failure_guidance(&pair_transport_failure(
            Carrier::Direct,
            &TransportError::Pairing("generic".into()),
        ))
        .to_owned();

        // Direct link pointing at an unbound loopback port.
        let direct_env = environment(direct_root.path());
        let direct_link = {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let port = listener.local_addr().unwrap().port();
            drop(listener);
            let mut blob = Vec::with_capacity(40);
            blob.push(0x04);
            blob.push(0x01);
            blob.extend_from_slice(&[127, 0, 0, 1]);
            blob.extend_from_slice(&port.to_be_bytes());
            blob.extend_from_slice(&[0xB2; 16]);
            blob.extend_from_slice(&[0xD4; 16]);
            format!(
                "https://go.solstone.app/p#{}",
                spl_core::crockford::encode(&blob)
            )
        };
        let (direct_failure, _) = runtime.block_on(pair(
            &pair_command(20),
            &direct_env,
            Some(OperationObserver::new()),
            direct_link,
            Carrier::Direct,
            ("word1".to_string(), "word2".to_string()),
        ));
        let direct_failure = direct_failure.expect("unbound loopback direct link must fail");
        assert_eq!(direct_failure.phase(), Phase::Pair);
        let direct_guidance = failure_guidance(&direct_failure).to_owned();
        assert_ne!(direct_guidance, generic);
        assert_eq!(
            direct_guidance,
            pair_transport_guidance(
                Carrier::Direct,
                &TransportError::Io(std::io::Error::new(
                    std::io::ErrorKind::ConnectionRefused,
                    "refused",
                )),
            )
        );
        // Relay link pointing at an unbound loopback port.
        let relay_env = environment(relay_root.path());
        let (relay_failure, _) = runtime.block_on(pair(
            &pair_command(20),
            &relay_env,
            Some(OperationObserver::new()),
            unreachable_relay_link(),
            Carrier::Relay,
            ("word1".to_string(), "word2".to_string()),
        ));
        let relay_failure = relay_failure.expect("unbound loopback relay link must fail");
        assert_eq!(relay_failure.phase(), Phase::Pair);
        let relay_guidance = failure_guidance(&relay_failure).to_owned();
        assert_ne!(relay_guidance, generic);
        assert_ne!(relay_guidance, direct_guidance);
    }
}
