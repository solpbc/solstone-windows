// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Sync orchestration: pair -> upload.
//!
//! This is the thin composition the binary drives. `pair` runs the one-shot
//! handshake from a pasted link and persists the credential; `run_uploader` spins
//! the upload coordinator for an already paired observer and runs until shutdown.
//! Both publish honest pairing/upload state into the shared [`SyncSnapshot`] so
//! the health dump reflects reality.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use observer_model::{LocalOffset, MarkRenderSpec, PairingPhase, PairingState, SyncSnapshot};
use tokio::sync::watch;
use tokio::task::{JoinError, JoinHandle};

use crate::access::CredentialAccess;
use crate::coordinator::UploadCoordinator;
use crate::credential::PairedState;
use crate::device_metadata::RawDeviceFacts;
use crate::journal_version::JournalVersionController;
use crate::sealed::{LocalSealedStore, SealedStore};
use crate::unknown_journals::mark_spec_for_jid;
use crate::{cancelled, pairing, transport_error_code, TransportError};

/// The paired journal's own mark, for the given instance id. Reuses the same
/// primitive the unknown-journal comparison uses for "your journal" — `None`
/// only for a placeholder/test instance id that isn't a real journal id.
pub(crate) fn journal_mark(instance_id: &str) -> Option<MarkRenderSpec> {
    mark_spec_for_jid(instance_id)
}

/// Static identity + paths the sync layer needs.
#[derive(Clone)]
pub struct SyncConfig {
    /// CN to put on the pairing CSR.
    pub device_label: String,
    /// Segment rotation period (must match the capture engine's).
    pub period_secs: u64,
    /// Where the paired credential persists.
    pub state_path: PathBuf,
    /// The sealed-segments root the uploader drains.
    pub segments_root: PathBuf,
    /// Device-local UTC-offset provider used to derive journal segment keys.
    pub local_offset: Arc<dyn LocalOffset>,
    /// Journal version state owner.
    pub journal_version: Arc<JournalVersionController>,
    /// Device facts resampler for post-connect publication.
    pub facts_fn: Arc<dyn Fn() -> RawDeviceFacts + Send + Sync>,
    /// Called when the owner confirms a journal's mark for a pairing not
    /// confirmed before, so each source starts its first setup again for it.
    /// Never for a repeat confirmation or a relaunch. It must not block.
    pub on_new_confirmation: Arc<dyn Fn() + Send + Sync>,
    /// Process-local confirmation digest cache.
    pub confirmation: Arc<Mutex<String>>,
    /// Tombstone digest of the most recently rejected/cancelled pairing.
    pub tombstone: Arc<Mutex<Option<String>>>,
    /// Status-check cadence and wake signals, shared with the app.
    pub liveness: Arc<crate::Liveness>,
    /// Shared upload-activity window across all transport uploads for this app.
    pub transfer_activity: Arc<observer_model::TransferActivityWindow>,
    #[cfg(feature = "awaiting-hold")]
    pub awaiting_hold: Option<crate::coordinator::AwaitingHold>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BoundKind {
    Paired {
        finish_connecting: bool,
        setup_browser_ready: bool,
    },
    Failed {
        detail: Option<String>,
    },
}

// The mark spec is large. This value is moved once into publish_pairing and is not stored.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone)]
pub enum PairingWrite {
    BeginCeremony,
    Bound {
        binding: String,
        label: String,
        mark: Option<MarkRenderSpec>,
        kind: BoundKind,
    },
    NotPaired {
        detail: Option<String>,
    },
    Failed {
        detail: String,
    },
}

pub fn publish_pairing(
    sync: &Arc<Mutex<SyncSnapshot>>,
    confirmation: &Arc<Mutex<String>>,
    tombstone: &Arc<Mutex<Option<String>>>,
    write: PairingWrite,
) {
    if let Ok(mut snapshot) = sync.lock() {
        let mut tombstone_guard = tombstone.lock().unwrap();
        match write {
            PairingWrite::BeginCeremony => {
                snapshot.pairing = PairingState {
                    phase: PairingPhase::Pairing,
                    journal_label: None,
                    detail: None,
                    mark: None,
                    binding: String::new(),
                    finish_connecting: false,
                    setup_browser_ready: false,
                };
            }
            PairingWrite::NotPaired { detail } => {
                let prev_binding = std::mem::take(&mut snapshot.pairing.binding);
                if let Some(ref d) = detail {
                    if (d == observer_model::MARK_REJECTED_DETAIL
                        || d == observer_model::PAIRING_CANCELLED_DETAIL)
                        && !prev_binding.is_empty()
                    {
                        *tombstone_guard = Some(prev_binding);
                    }
                }
                snapshot.pairing = PairingState {
                    phase: PairingPhase::NotPaired,
                    journal_label: None,
                    detail,
                    mark: None,
                    binding: String::new(),
                    finish_connecting: false,
                    setup_browser_ready: false,
                };
            }
            PairingWrite::Failed { detail } => {
                snapshot.pairing = PairingState {
                    phase: PairingPhase::Failed,
                    journal_label: None,
                    detail: Some(detail),
                    mark: None,
                    binding: String::new(),
                    finish_connecting: false,
                    setup_browser_ready: false,
                };
            }
            PairingWrite::Bound {
                binding,
                label,
                mark,
                kind,
            } => {
                if tombstone_guard.as_deref() == Some(&binding) {
                    return;
                }

                let snapshot_binding = snapshot.pairing.binding.clone();
                if !snapshot_binding.is_empty() && snapshot_binding != binding {
                    return;
                }

                // An empty snapshot binding still publishes a bound failure for
                // the current pairing: paired, awaiting confirmation, or
                // unpaired while confirmation names this binding. A ceremony,
                // an already-failed attempt, and an unpaired snapshot that
                // does not name this binding are not that pairing.
                if matches!(kind, BoundKind::Failed { .. }) && snapshot_binding.is_empty() {
                    let confirmed_this = {
                        let confirmed = confirmation.lock().unwrap();
                        !confirmed.is_empty() && *confirmed == binding
                    };
                    let current = matches!(
                        snapshot.pairing.phase,
                        PairingPhase::Paired | PairingPhase::AwaitingConfirmation
                    ) || (snapshot.pairing.phase == PairingPhase::NotPaired
                        && confirmed_this);
                    if !current {
                        return;
                    }
                }

                let confirmed = confirmation.lock().unwrap();
                let matches_confirmed = !confirmed.is_empty() && *confirmed == binding;

                match kind {
                    BoundKind::Paired {
                        finish_connecting,
                        setup_browser_ready,
                    } => {
                        let phase = if matches_confirmed {
                            PairingPhase::Paired
                        } else {
                            PairingPhase::AwaitingConfirmation
                        };
                        snapshot.pairing = PairingState {
                            phase,
                            journal_label: Some(label),
                            detail: None,
                            mark,
                            binding,
                            finish_connecting,
                            setup_browser_ready,
                        };
                    }
                    BoundKind::Failed { detail } => {
                        snapshot.pairing = PairingState {
                            phase: PairingPhase::Failed,
                            journal_label: Some(label),
                            detail,
                            mark,
                            binding,
                            finish_connecting: false,
                            setup_browser_ready: false,
                        };
                    }
                }
            }
        }
    }
}

#[cfg(test)]
fn failed_pairing_state(error: &TransportError) -> PairingState {
    PairingState {
        phase: PairingPhase::Failed,
        detail: Some(transport_error_code(error)),
        ..Default::default()
    }
}

/// Pair from a pasted/scanned link, persist the credential, and update the sync
/// snapshot. Returns the persisted [`PairedState`].
pub async fn pair(
    link: &str,
    cfg: &SyncConfig,
    sync: Arc<Mutex<SyncSnapshot>>,
) -> Result<PairedState, TransportError> {
    pair_with_identity_pending(link, cfg, sync, false).await
}

/// Keep the ceremony pending until the caller finishes its authenticated
/// identity check. No intermediate comparison is published on that path.
pub(crate) async fn pair_with_identity_pending(
    link: &str,
    cfg: &SyncConfig,
    sync: Arc<Mutex<SyncSnapshot>>,
    hold_identity_pending: bool,
) -> Result<PairedState, TransportError> {
    pairing::check_relay_link(link)?;
    ensure_pairable(&cfg.state_path)?;
    // Only a pairing made from an unpaired profile carries the replacement
    // offer. An unreadable state file is overwritten as before.
    let fresh_pair = PairedState::load(&cfg.state_path).map_or(true, |paired| !paired.is_paired());
    publish_pairing(
        &sync,
        &cfg.confirmation,
        &cfg.tombstone,
        PairingWrite::BeginCeremony,
    );

    match pair_inner(link, cfg, fresh_pair).await {
        Ok((paired, journal_label, mark, binding)) => {
            cfg.journal_version.clear(&sync);
            if !hold_identity_pending {
                publish_pairing(
                    &sync,
                    &cfg.confirmation,
                    &cfg.tombstone,
                    PairingWrite::Bound {
                        binding,
                        label: journal_label,
                        mark,
                        kind: BoundKind::Paired {
                            finish_connecting: false,
                            setup_browser_ready: false,
                        },
                    },
                );
            }
            Ok(paired)
        }
        Err(e) => {
            publish_pairing(
                &sync,
                &cfg.confirmation,
                &cfg.tombstone,
                PairingWrite::Failed {
                    detail: pairing_failure_detail(link, &e),
                },
            );
            Err(e)
        }
    }
}

fn pairing_failure_detail(link: &str, error: &TransportError) -> String {
    // The relay now connects TCP before starting the WebSocket upgrade.
    // Keep the existing new-link instruction for a refused relay dial.
    if matches!(error, TransportError::Io(e) if e.kind() == std::io::ErrorKind::ConnectionRefused)
        && matches!(
            spl_core::pairlink::parse(link),
            Ok(spl_core::pairlink::ParsedPairLink::Relay(_))
        )
    {
        return "tls".to_owned();
    }
    transport_error_code(error)
}

/// A rejected pairing whose retirement has not finished still owns the slot;
/// relaunch finishes it. Anything else may be paired over, as before.
pub(crate) fn ensure_pairable(state_path: &std::path::Path) -> Result<(), TransportError> {
    if PairedState::load(state_path).is_ok_and(|paired| paired.retirement_intent.is_some()) {
        return Err(TransportError::Pairing(
            "a client retirement is still pending".to_owned(),
        ));
    }
    Ok(())
}

async fn pair_inner(
    link: &str,
    cfg: &SyncConfig,
    fresh_pair: bool,
) -> Result<(PairedState, String, Option<MarkRenderSpec>, String), TransportError> {
    let credential = pairing::pair_from_link(link, &cfg.device_label).await?;
    let journal_label = credential.home_label.clone();
    let mark = journal_mark(&crate::answer::mark_jid(&credential));
    let binding = crate::ack::JournalIdentity::from_credential(&credential).client_cert_sha256;
    if fresh_pair {
        crate::migration::record_fresh_pair_offer(&cfg.state_path, &credential)?;
    }
    let paired = PairedState {
        credential: Some(credential),
        setup_history_unavailable: PairedState::setup_handoff_history(&cfg.state_path).is_err(),
        ..Default::default()
    };
    paired.save(&cfg.state_path)?;
    Ok((paired, journal_label, mark, binding))
}

/// Run the upload coordinator for an already-paired observer until `cancel`
/// fires.
pub async fn run_uploader(
    access: CredentialAccess,
    cfg: SyncConfig,
    sync: Arc<Mutex<SyncSnapshot>>,
    cancel: watch::Receiver<crate::slot::SlotExit>,
    wake: Arc<tokio::sync::Notify>,
) {
    #[cfg(all(feature = "spl2", any(windows, test)))]
    let keyed = access.client_slot().load().keyed_status().is_some();
    let coordinator = match setup_uploader(access, cfg, sync.clone()).await {
        Ok(coordinator) => coordinator,
        Err(error) => {
            let code = transport_error_code(&error);
            mark_uploader_dead(&sync, "uploader_setup_failed");
            tracing::warn!(
                target: "sync",
                reason = code.as_str(),
                "uploader setup failed"
            );
            return;
        }
    };

    // A keyed slot must be able to join the actual coordinator on retirement.
    #[cfg(all(feature = "spl2", any(windows, test)))]
    if keyed {
        supervise_admitted(&sync, cancel.clone(), coordinator.run(cancel, wake)).await;
        return;
    }
    let coord_cancel = cancel.clone();
    let coordinator_task = tokio::spawn(async move { coordinator.run(coord_cancel, wake).await });
    await_coordinator(&sync, cancel, coordinator_task).await;
}

#[cfg(all(feature = "spl2", any(windows, test)))]
async fn supervise_admitted(
    sync: &Arc<Mutex<SyncSnapshot>>,
    cancel: watch::Receiver<crate::slot::SlotExit>,
    run: impl std::future::Future<Output = ()>,
) {
    use futures_util::FutureExt as _;
    let result = std::panic::AssertUnwindSafe(run).catch_unwind().await;
    if *cancel.borrow() == crate::slot::SlotExit::Run {
        let code = if result.is_err() {
            "uploader_panicked"
        } else {
            "uploader_stopped"
        };
        mark_uploader_dead(sync, code);
        warn_dead("coordinator", code);
    }
}

async fn setup_uploader(
    access: CredentialAccess,
    cfg: SyncConfig,
    sync: Arc<Mutex<SyncSnapshot>>,
) -> Result<UploadCoordinator, TransportError> {
    let client_slot = access.client_slot();
    let post_connect = access.post_connect();
    let client = client_slot.load();
    if client.transport_client().is_some() {
        let journal_label = client.home_label().to_string();
        let mark = journal_mark(&crate::answer::mark_jid(client.credential()));
        let binding = client.journal_identity().client_cert_sha256;

        let (finish_connecting, setup_browser_ready) = match PairedState::load(&cfg.state_path) {
            Ok(p) => {
                let act_match = p
                    .setup_activation
                    .as_ref()
                    .is_some_and(|act| act.binding == binding);
                let confirmed = cfg.confirmation.lock().unwrap();
                let confirmed_match = !confirmed.is_empty() && *confirmed == binding;
                drop(confirmed);
                let finish_connecting = act_match && !confirmed_match;
                let setup_browser_ready = act_match && confirmed_match && !p.setup_browser_opened;
                (finish_connecting, setup_browser_ready)
            }
            Err(_) => (false, false),
        };

        publish_pairing(
            &sync,
            &cfg.confirmation,
            &cfg.tombstone,
            PairingWrite::Bound {
                binding,
                label: journal_label,
                mark,
                kind: BoundKind::Paired {
                    finish_connecting,
                    setup_browser_ready,
                },
            },
        );
    } else if !client.gate_open() {
        return Err(TransportError::NoEndpoint);
    }
    post_connect.trigger();

    let store: Box<dyn SealedStore> =
        Box::new(LocalSealedStore::new(&cfg.segments_root, cfg.period_secs));
    let coordinator = UploadCoordinator::new_with_slot(
        client_slot,
        store,
        sync,
        cfg.period_secs,
        cfg.local_offset,
        cfg.journal_version,
        Some(post_connect),
        access.journal_version_token(),
        Some(access.post_connect_token()),
        cfg.confirmation.clone(),
        cfg.tombstone.clone(),
    )
    .with_liveness(cfg.liveness.clone());
    #[cfg(feature = "awaiting-hold")]
    let coordinator = coordinator.with_awaiting_hold(cfg.awaiting_hold);
    Ok(coordinator)
}

/// Count what waits on this computer while no journal is paired.
///
/// Before pairing no uploader runs, so its end-of-tick rescan never counts the
/// sealed segments waiting here. This counts them the same way, with nothing
/// held back or refused because no journal is involved yet, and reads the
/// store without tidying it. Once a pairing has begun the uploader owns these
/// counts, so a result that arrives after that is dropped. A failed scan keeps
/// the prior counts, as the uploader's rescan does.
pub fn publish_local_waiting(
    segments_root: &std::path::Path,
    period_secs: u64,
    sync: &Mutex<SyncSnapshot>,
) {
    let segments = match LocalSealedStore::new(segments_root, period_secs).waiting() {
        Ok(segments) => segments,
        Err(error) => {
            tracing::warn!(%error, "sealed segment scan failed; preserving prior waiting count");
            return;
        }
    };
    let (pending, sources) =
        crate::sealed::waiting_tally(segments.iter().filter(|seg| !seg.files.is_empty()));
    if let Ok(mut snapshot) = sync.lock() {
        if snapshot.pairing.phase != PairingPhase::NotPaired {
            return;
        }
        snapshot.upload.pending_segments = pending;
        snapshot.upload.refused_segments = 0;
        snapshot.upload.waiting_primary_sources = sources;
    }
}

/// Settle launch state, resume an existing pairing if present, and start the uploader.
pub async fn launch_resume(
    cfg: &SyncConfig,
    sync: &Arc<Mutex<SyncSnapshot>>,
    slot: &mut crate::slot::UploaderSlot,
) -> Option<CredentialAccess> {
    // Classify the saved credential before any owner that loads it. A typed
    // client-key refusal has already persisted its recovery evidence, so the
    // refused pairing is set aside and the profile publishes as unpaired for
    // fresh linking; queued segments and settings are untouched.
    match PairedState::load_detailed(&cfg.state_path) {
        Err(error @ TransportError::ClientKeyProtectionRefused) => {
            let write = match PairedState::set_aside_refused_client_key(&cfg.state_path) {
                Ok(_) => PairingWrite::NotPaired {
                    detail: Some(transport_error_code(&error)),
                },
                Err(error) => PairingWrite::Failed {
                    detail: transport_error_code(&error),
                },
            };
            publish_pairing(sync, &cfg.confirmation, &cfg.tombstone, write);
            return None;
        }
        Err(error @ TransportError::CredentialRecoveryRequired)
        | Err(error @ TransportError::CredentialMalformed) => {
            publish_pairing(
                sync,
                &cfg.confirmation,
                &cfg.tombstone,
                PairingWrite::Failed {
                    detail: transport_error_code(&error),
                },
            );
            return None;
        }
        Err(_) | Ok(_) => {}
    }
    if crate::answer::read_answer_or_reset(&crate::answer::answer_path(&cfg.state_path)).is_err() {
        publish_pairing(
            sync,
            &cfg.confirmation,
            &cfg.tombstone,
            PairingWrite::Failed {
                detail: "storage_unavailable".to_owned(),
            },
        );
        return None;
    }
    if let Ok(Some(metadata)) = PairedState::read_setup_metadata(&cfg.state_path) {
        if metadata.retirement_intent.is_some() {
            if let Err(error) =
                crate::journal_origin::reconcile_with_paired_state(&cfg.state_path, None)
            {
                tracing::warn!(
                    target: "window",
                    error = %error,
                    "journal origin retirement launch reconciliation failed"
                );
            }
            if let Err(error) =
                crate::device_notices::reconcile_with_paired_state(&cfg.state_path, None)
            {
                tracing::warn!(
                    target: "notices",
                    error = %error,
                    "device notice retirement launch reconciliation failed"
                );
            }
        }
    }
    if let Err(error) = crate::retirement::reconcile_on_launch(&cfg.state_path).await {
        publish_pairing(
            sync,
            &cfg.confirmation,
            &cfg.tombstone,
            PairingWrite::Failed {
                detail: transport_error_code(&error),
            },
        );
        return None;
    }

    let _ = crate::answer::settle_grandfather(&cfg.state_path, &cfg.confirmation);
    match PairedState::load(&cfg.state_path) {
        Ok(paired) if paired.is_paired() && paired.retirement_intent.is_none() => {
            if let Some(cred) = paired.credential.as_ref() {
                let binding = crate::ack::JournalIdentity::from_credential(cred).client_cert_sha256;
                if let Err(error) = crate::journal_origin::reconcile_with_paired_state(
                    &cfg.state_path,
                    Some((&binding, &cred.instance_id)),
                ) {
                    tracing::warn!(
                        target: "window",
                        error = %error,
                        "journal origin launch reconciliation failed"
                    );
                }
                if let Err(error) = crate::device_notices::reconcile_with_paired_state(
                    &cfg.state_path,
                    Some(&binding),
                ) {
                    tracing::warn!(
                        target: "notices",
                        error = %error,
                        "device notice launch reconciliation failed"
                    );
                }
            }
            let cfg_clone = cfg.clone();
            let sync_for_sync = sync.clone();
            match CredentialAccess::bind(&paired, cfg, sync.clone(), None) {
                Ok(access) => {
                    tracing::info!(
                        target: "sync",
                        source = "resume",
                        "uploader started"
                    );
                    let wake = slot.wake();
                    let access_clone = access.clone();
                    slot.replace(move |rx| async move {
                        run_uploader(access_clone, cfg_clone, sync_for_sync, rx, wake).await;
                    })
                    .await;
                    return Some(access);
                }
                Err(error) => {
                    let error = error.to_string();
                    tracing::warn!(
                        target: "sync",
                        error = %observer_log::redact_secret("pairing-load-error", &error),
                        "pairing state load failed"
                    );
                }
            }
        }
        Ok(_) => {
            if let Err(error) =
                crate::journal_origin::reconcile_with_paired_state(&cfg.state_path, None)
            {
                tracing::warn!(
                    target: "window",
                    error = %error,
                    "journal origin unpaired launch reconciliation failed"
                );
            }
            if let Err(error) =
                crate::device_notices::reconcile_with_paired_state(&cfg.state_path, None)
            {
                tracing::warn!(
                    target: "notices",
                    error = %error,
                    "device notice unpaired launch reconciliation failed"
                );
            }
        }
        Err(error) => {
            let error = error.to_string();
            tracing::warn!(
                target: "sync",
                error = %observer_log::redact_secret("pairing-load-error", &error),
                "pairing state load failed"
            );
        }
    }
    None
}

async fn await_coordinator(
    sync: &Arc<Mutex<SyncSnapshot>>,
    mut external_cancel: watch::Receiver<crate::slot::SlotExit>,
    mut coordinator_task: JoinHandle<()>,
) {
    tokio::select! {
        biased;
        _ = cancelled(&mut external_cancel) => {
            let _ = coordinator_task.await;
        }
        result = &mut coordinator_task => {
            let code = dead_code(&result);
            mark_uploader_dead(sync, code);
            warn_dead("coordinator", code);
        }
    }
}

fn dead_code(res: &Result<(), JoinError>) -> &'static str {
    match res {
        Err(error) if error.is_panic() => "uploader_panicked",
        _ => "uploader_stopped",
    }
}

fn warn_dead(which: &'static str, code: &'static str) {
    tracing::warn!(
        target: "sync",
        task = which,
        reason = code,
        "uploader task exited"
    );
}

fn mark_uploader_dead(sync: &Arc<Mutex<SyncSnapshot>>, code: &'static str) {
    if let Ok(mut snap) = sync.lock() {
        snap.upload.last_error = Some(code.to_string());
        snap.upload.record_failure(code);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn unpaired_health_counts_the_sealed_segments_waiting_on_this_computer() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("segments");
        let write = |seg: &str, name: &str| {
            std::fs::create_dir_all(root.join(seg)).unwrap();
            std::fs::write(root.join(seg).join(name), b"x").unwrap();
        };
        // Held screen segment, as the welcome's "start remembering" leaves it.
        write("5992637", "display_1_screen.mp4");
        write(
            "5992637",
            "182500_300_0000000000000000_desktop_activity.jsonl",
        );
        write("5992637", observer_model::LEN_FILE_NAME);
        write("5992636", observer_model::AUDIO_FILE_NAME);
        // Not waiting: the open segment, an empty sealed dir, one already delivered.
        write("5992638.incomplete", "display_1_screen.mp4.partial");
        std::fs::create_dir_all(root.join("5992634")).unwrap();
        write("5992635", "display_1_screen.mp4");
        write("5992635", crate::sealed::UPLOADED_MARKER);
        // An uploader's half-written receipt is not this reader's to tidy.
        write("5992636", crate::sealed::UPLOADED_TMP_MARKER);

        let sync = Mutex::new(SyncSnapshot::default());
        sync.lock().unwrap().upload.refused_segments = 3;
        publish_local_waiting(&root, 300, &sync);

        let snap = sync.lock().unwrap().clone();
        assert_eq!(snap.upload.pending_segments, 2);
        assert_eq!(snap.upload.refused_segments, 0);
        assert_eq!(snap.upload.waiting_primary_sources, vec!["audio", "screen"]);
        assert_eq!(snap.total_waiting(), 2);
        assert!(root
            .join("5992636")
            .join(crate::sealed::UPLOADED_TMP_MARKER)
            .exists());

        // Once a pairing has begun, the uploader's counts stand.
        let paired = Mutex::new(SyncSnapshot::default());
        paired.lock().unwrap().pairing.phase = PairingPhase::Pairing;
        paired.lock().unwrap().upload.pending_segments = 9_999;
        publish_local_waiting(&root, 300, &paired);
        assert_eq!(paired.lock().unwrap().upload.pending_segments, 9_999);

        // A missing store reads as nothing waiting.
        let empty = Mutex::new(SyncSnapshot::default());
        empty.lock().unwrap().upload.pending_segments = 4;
        publish_local_waiting(&dir.path().join("absent"), 300, &empty);
        assert_eq!(empty.lock().unwrap().upload.pending_segments, 0);
    }

    #[test]
    fn failed_pairing_state_redacts_detail() {
        let error = TransportError::Rejected {
            status: 403,
            body: "SECRET https://10.0.0.5/y?token=abc C:\\Users\\me\\seg.mp4 sha256:abc".into(),
        };

        let state = failed_pairing_state(&error);

        assert_eq!(state.phase, PairingPhase::Failed);
        assert_eq!(state.detail.as_deref(), Some("http_403"));
        let detail = state.detail.unwrap();
        assert!(!detail.contains("SECRET"));
        assert!(!detail.contains("token"));
        assert!(!detail.contains("Users"));
        assert!(!detail.contains("https://"));
        assert!(!detail.contains("sha256"));
        assert!(!detail.contains("10.0.0.5"));
    }

    #[test]
    fn journal_mark_is_some_for_a_real_instance_id_and_none_for_a_placeholder() {
        let real_jid = "f30ed159-ef46-8e9c-913f-e49f0fe7d201";
        assert!(journal_mark(real_jid).is_some());
        assert!(journal_mark("test").is_none());
    }

    #[cfg(feature = "spl2")]
    #[tokio::test]
    async fn admitted_coordinator_reports_failure_before_shutdown() {
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let (_tx, rx) = watch::channel(crate::slot::SlotExit::Run);
        supervise_admitted(&sync, rx.clone(), async { panic!("failed") }).await;
        assert_eq!(
            sync.lock().unwrap().upload.last_error.as_deref(),
            Some("uploader_panicked")
        );
        supervise_admitted(&sync, rx, async {}).await;
        assert_eq!(
            sync.lock().unwrap().upload.last_error.as_deref(),
            Some("uploader_stopped")
        );
    }

    #[tokio::test]
    async fn await_coordinator_marks_panicked_task_dead() {
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let (_external_tx, external_rx) = watch::channel(crate::slot::SlotExit::Run);

        let coordinator_task = tokio::spawn(async {
            panic!("boom");
        });
        await_coordinator(&sync, external_rx, coordinator_task).await;

        let snapshot = sync.lock().unwrap().clone();
        assert_eq!(
            snapshot.upload.last_error.as_deref(),
            Some("uploader_panicked")
        );
        assert_eq!(snapshot.upload.recent_error_count, 1);
        let last_error = snapshot.upload.last_error.unwrap();
        assert_eq!(last_error, "uploader_panicked");
        assert!(!last_error.contains("SECRET"));
        assert!(!last_error.contains("token"));
        assert!(!last_error.contains("Users"));
    }

    #[tokio::test]
    async fn await_coordinator_marks_clean_early_exit_as_stopped() {
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let (_external_tx, external_rx) = watch::channel(crate::slot::SlotExit::Run);

        let coordinator_task = tokio::spawn(async {});
        await_coordinator(&sync, external_rx, coordinator_task).await;

        let snapshot = sync.lock().unwrap().clone();
        assert_eq!(
            snapshot.upload.last_error.as_deref(),
            Some("uploader_stopped")
        );
        assert_eq!(snapshot.upload.recent_error_count, 1);
    }

    #[tokio::test]
    async fn await_coordinator_does_not_mark_external_cancellation_dead() {
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let (external_tx, external_rx) = watch::channel(crate::slot::SlotExit::Run);
        let mut task_cancel = external_rx.clone();
        let coordinator_task = tokio::spawn(async move {
            crate::cancelled(&mut task_cancel).await;
        });

        external_tx.send(crate::slot::SlotExit::Shutdown).unwrap();
        await_coordinator(&sync, external_rx, coordinator_task).await;

        let snapshot = sync.lock().unwrap().clone();
        assert_eq!(snapshot.upload.last_error, None);
        assert_eq!(snapshot.upload.recent_error_count, 0);
    }

    #[test]
    fn mark_confirmation_publish_pairing_transitions() {
        use observer_model::PairingPhase;

        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let confirmation = Arc::new(Mutex::new(String::new()));
        let tombstone = Arc::new(Mutex::new(None));

        // 1. BeginCeremony
        publish_pairing(
            &sync,
            &confirmation,
            &tombstone,
            PairingWrite::BeginCeremony,
        );
        let s = sync.lock().unwrap().clone();
        assert_eq!(s.pairing.phase, PairingPhase::Pairing);
        assert_eq!(s.pairing.binding, "");
        assert_eq!(s.pairing.journal_label, None);
        assert_eq!(s.pairing.mark, None);

        // 2. Bound when unconfirmed -> AwaitingConfirmation
        let binding =
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".to_string();
        publish_pairing(
            &sync,
            &confirmation,
            &tombstone,
            PairingWrite::Bound {
                binding: binding.clone(),
                label: "journal-1".to_string(),
                mark: None,
                kind: BoundKind::Paired {
                    finish_connecting: false,
                    setup_browser_ready: false,
                },
            },
        );
        let s = sync.lock().unwrap().clone();
        assert_eq!(s.pairing.phase, PairingPhase::AwaitingConfirmation);
        assert_eq!(s.pairing.binding, binding);
        assert_eq!(s.pairing.journal_label.as_deref(), Some("journal-1"));

        // 3. Bound when confirmed -> Paired
        *confirmation.lock().unwrap() = binding.clone();
        publish_pairing(
            &sync,
            &confirmation,
            &tombstone,
            PairingWrite::Bound {
                binding: binding.clone(),
                label: "journal-1".to_string(),
                mark: None,
                kind: BoundKind::Paired {
                    finish_connecting: false,
                    setup_browser_ready: false,
                },
            },
        );
        let s = sync.lock().unwrap().clone();
        assert_eq!(s.pairing.phase, PairingPhase::Paired);
        assert_eq!(s.pairing.binding, binding);

        // 4. Mismatched binding write dropped
        publish_pairing(
            &sync,
            &confirmation,
            &tombstone,
            PairingWrite::Bound {
                binding: "other_binding".to_string(),
                label: "other-journal".to_string(),
                mark: None,
                kind: BoundKind::Paired {
                    finish_connecting: false,
                    setup_browser_ready: false,
                },
            },
        );
        let s = sync.lock().unwrap().clone();
        assert_eq!(s.pairing.phase, PairingPhase::Paired);
        assert_eq!(s.pairing.binding, binding);
        assert_eq!(s.pairing.journal_label.as_deref(), Some("journal-1"));

        // 5. NotPaired with mark_rejected sets tombstone
        publish_pairing(
            &sync,
            &confirmation,
            &tombstone,
            PairingWrite::NotPaired {
                detail: Some(observer_model::MARK_REJECTED_DETAIL.to_string()),
            },
        );
        let s = sync.lock().unwrap().clone();
        assert_eq!(s.pairing.phase, PairingPhase::NotPaired);
        assert_eq!(s.pairing.binding, "");
        assert_eq!(
            s.pairing.detail.as_deref(),
            Some(observer_model::MARK_REJECTED_DETAIL)
        );
        assert_eq!(tombstone.lock().unwrap().as_deref(), Some(binding.as_str()));

        // 6. Bound matching tombstone is dropped
        publish_pairing(
            &sync,
            &confirmation,
            &tombstone,
            PairingWrite::Bound {
                binding: binding.clone(),
                label: "journal-1".to_string(),
                mark: None,
                kind: BoundKind::Paired {
                    finish_connecting: false,
                    setup_browser_ready: false,
                },
            },
        );
        let s = sync.lock().unwrap().clone();
        assert_eq!(s.pairing.phase, PairingPhase::NotPaired);
        assert_eq!(s.pairing.binding, "");

        // 7. Ceremony failure sets Failed phase
        publish_pairing(
            &sync,
            &confirmation,
            &tombstone,
            PairingWrite::Failed {
                detail: "pair_link".to_string(),
            },
        );
        let s = sync.lock().unwrap().clone();
        assert_eq!(s.pairing.phase, PairingPhase::Failed);
        assert_eq!(s.pairing.detail.as_deref(), Some("pair_link"));
        assert_eq!(s.pairing.binding, "");
    }

    #[derive(Debug)]
    struct FixedOffset(i64);

    impl observer_model::LocalOffset for FixedOffset {
        fn local_zone(
            &self,
            _epoch_secs: u64,
        ) -> Result<observer_model::LocalZone, observer_model::LocalOffsetError> {
            Ok(observer_model::LocalZone {
                tz: Some("UTC".to_string()),
                utc_offset_seconds: self.0,
            })
        }
    }

    pub(crate) fn test_sync_config(dir: &std::path::Path) -> SyncConfig {
        SyncConfig {
            device_label: "test".to_string(),
            period_secs: 300,
            state_path: dir.join("pairing.json"),
            segments_root: dir.join("segments"),
            local_offset: Arc::new(FixedOffset(0)),
            journal_version: Arc::new(JournalVersionController::new(dir.join("jv.json"))),
            on_new_confirmation: Arc::new(|| {}),
            facts_fn: Arc::new(|| RawDeviceFacts {
                name: Some("test".into()),
                platform: Some("windows".into()),
                device_type: None,
                app_id: Some("test".into()),
                app_version: Some("0.1.0".into()),
            }),
            confirmation: Arc::new(Mutex::new(String::new())),
            tombstone: Arc::new(Mutex::new(None)),
            liveness: Default::default(),
            transfer_activity: Default::default(),
            #[cfg(feature = "awaiting-hold")]
            awaiting_hold: None,
        }
    }

    fn fixture_credential(key: &str, cert: &str) -> crate::credential::Credential {
        crate::credential::Credential {
            client_key_pem: key.into(),
            client_cert_pem: cert.into(),
            ca_chain_pem: vec!["CA".into()],
            ca_fp_prefix: vec![1, 2, 3, 4],
            instance_id: "f30ed159-ef46-8e9c-913f-e49f0fe7d201".into(),
            home_label: "Home".into(),
            endpoints: vec![crate::credential::EndpointAddr {
                host: "10.0.0.5".into(),
                port: 7657,
            }],
            relay_origin: None,
            device_token: None,
            device_token_expires_at: None,
        }
    }

    #[tokio::test]
    async fn launch_refused_client_key_becomes_unpaired_with_evidence_and_fresh_pairing_allowed() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("segments").join("12")).unwrap();
        std::fs::write(
            dir.path().join("segments").join("12").join("screen.mp4"),
            b"held",
        )
        .unwrap();
        let cfg = test_sync_config(dir.path());
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        PairedState {
            credential: Some(fixture_credential("OLD-KEY", "OLD-CERT")),
            ..Default::default()
        }
        .save(&cfg.state_path)
        .unwrap();
        let protected = std::fs::read(&cfg.state_path).unwrap();

        crate::credential::REFUSE_UNPROTECT.with(|flag| flag.set(true));
        let mut slot = crate::slot::UploaderSlot::new();
        let access = launch_resume(&cfg, &sync, &mut slot).await;
        crate::credential::REFUSE_UNPROTECT.with(|flag| flag.set(false));

        assert!(access.is_none());
        let snapshot = sync.lock().unwrap().clone();
        assert_eq!(snapshot.pairing.phase, PairingPhase::NotPaired);
        assert_eq!(
            snapshot.pairing.detail.as_deref(),
            Some("client_key_protection_refused")
        );
        assert!(!cfg.state_path.exists());
        assert_eq!(
            std::fs::read(crate::credential::refused_pairing_path(&cfg.state_path)).unwrap(),
            protected
        );
        assert!(crate::credential::key_recovery_evidence_path(&cfg.state_path).is_file());
        assert_eq!(
            std::fs::read(dir.path().join("segments").join("12").join("screen.mp4")).unwrap(),
            b"held"
        );

        // Fresh linking proceeds through the real unpaired-only commit.
        ensure_pairable(&cfg.state_path).unwrap();
        PairedState {
            credential: Some(fixture_credential("NEW-KEY", "NEW-CERT")),
            ..Default::default()
        }
        .save(&cfg.state_path)
        .unwrap();
        let fresh = PairedState::load(&cfg.state_path).unwrap();
        assert_eq!(
            fresh
                .credential
                .as_ref()
                .map(|c| c.client_cert_pem.as_str()),
            Some("NEW-CERT")
        );
        assert!(crate::credential::key_recovery_evidence_path(&cfg.state_path).is_file());
        assert_eq!(
            std::fs::read(crate::credential::refused_pairing_path(&cfg.state_path)).unwrap(),
            protected
        );
    }

    #[tokio::test]
    async fn service_pair_bad_link_publishes_failed_phase_with_pair_link_detail() {
        let dir = tempfile::tempdir().unwrap();
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let cfg = SyncConfig {
            device_label: "test".to_string(),
            period_secs: 300,
            state_path: dir.path().join("pairing.json"),
            segments_root: dir.path().join("segments"),
            local_offset: Arc::new(FixedOffset(0)),
            journal_version: Arc::new(JournalVersionController::new(dir.path().join("jv.json"))),
            on_new_confirmation: Arc::new(|| {}),
            facts_fn: Arc::new(|| RawDeviceFacts {
                name: Some("test".into()),
                platform: Some("windows".into()),
                device_type: None,
                app_id: Some("test".into()),
                app_version: Some("0.1.0".into()),
            }),
            confirmation: Arc::new(Mutex::new(String::new())),
            tombstone: Arc::new(Mutex::new(None)),
            liveness: Default::default(),
            transfer_activity: Default::default(),
            #[cfg(feature = "awaiting-hold")]
            awaiting_hold: None,
        };

        let result = pair("invalid-link", &cfg, sync.clone()).await;
        assert!(result.is_err());
        let s = sync.lock().unwrap().clone();
        assert_eq!(s.pairing.phase, PairingPhase::Failed);
        assert_eq!(s.pairing.detail.as_deref(), Some("pair_link"));
    }

    #[cfg(feature = "transport-tests")]
    #[tokio::test]
    async fn service_pair_unreachable_journal_publishes_failed_phase_with_error_code() {
        let dir = tempfile::tempdir().unwrap();
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let cfg = SyncConfig {
            device_label: "test".to_string(),
            period_secs: 300,
            state_path: dir.path().join("pairing.json"),
            segments_root: dir.path().join("segments"),
            local_offset: Arc::new(FixedOffset(0)),
            journal_version: Arc::new(JournalVersionController::new(dir.path().join("jv.json"))),
            on_new_confirmation: Arc::new(|| {}),
            facts_fn: Arc::new(|| RawDeviceFacts {
                name: Some("test".into()),
                platform: Some("windows".into()),
                device_type: None,
                app_id: Some("test".into()),
                app_version: Some("0.1.0".into()),
            }),
            confirmation: Arc::new(Mutex::new(String::new())),
            tombstone: Arc::new(Mutex::new(None)),
            liveness: Default::default(),
            transfer_activity: Default::default(),
            #[cfg(feature = "awaiting-hold")]
            awaiting_hold: None,
        };

        let unreachable_link = "solstone:pair?v=1&relay=127.0.0.1:9&cert=0000000000000000000000000000000000000000000000000000000000000000";
        let result = pair(unreachable_link, &cfg, sync.clone()).await;
        assert!(result.is_err());
        let err = result.unwrap_err();
        let expected_code = transport_error_code(&err);
        let s = sync.lock().unwrap().clone();
        assert_eq!(s.pairing.phase, PairingPhase::Failed);
        assert_eq!(s.pairing.detail.as_deref(), Some(expected_code.as_str()));
    }

    #[tokio::test]
    async fn legacy_setup_browser_opened_field_drives_setup_browser_ready_derivation() {
        let dir = tempfile::tempdir().unwrap();
        let state_path = dir.path().join("pairing.json");
        let generated = rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).unwrap();
        let credential = crate::credential::Credential {
            client_key_pem: generated.key_pair.serialize_pem(),
            client_cert_pem: generated.cert.pem(),
            ca_chain_pem: vec![generated.cert.pem()],
            ca_fp_prefix: spl_core::ca::sha256(generated.cert.der())[..16].to_vec(),
            instance_id: "f30ed159-ef46-8e9c-913f-e49f0fe7d201".into(),
            home_label: "journal".into(),
            endpoints: vec![crate::credential::EndpointAddr {
                host: "127.0.0.1".into(),
                port: 1,
            }],
            relay_origin: None,
            device_token: None,
            device_token_expires_at: None,
        };
        let binding = crate::ack::JournalIdentity::from_credential(&credential).client_cert_sha256;
        let base = PairedState {
            credential: Some(credential),
            setup_activation: Some(crate::credential::SetupActivation {
                handoff_id: "11111111-1111-4111-8111-111111111111".into(),
                binding: binding.clone(),
            }),
            ..Default::default()
        };
        base.save(&state_path).unwrap();
        let raw = std::fs::read_to_string(&state_path).unwrap();

        let run_case = |json_value: serde_json::Value| {
            let state_path = state_path.clone();
            let dir_path = dir.path().to_path_buf();
            let binding = binding.clone();
            async move {
                std::fs::write(&state_path, serde_json::to_vec(&json_value).unwrap()).unwrap();
                let loaded = PairedState::load(&state_path).unwrap();
                let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
                let cfg = SyncConfig {
                    device_label: "test".to_string(),
                    period_secs: 300,
                    state_path,
                    segments_root: dir_path.join("segments"),
                    local_offset: Arc::new(FixedOffset(0)),
                    journal_version: Arc::new(JournalVersionController::new(
                        dir_path.join("jv.json"),
                    )),
                    on_new_confirmation: Arc::new(|| {}),
                    facts_fn: Arc::new(|| RawDeviceFacts {
                        name: Some("test".into()),
                        platform: Some("windows".into()),
                        device_type: None,
                        app_id: Some("test".into()),
                        app_version: Some("0.1.0".into()),
                    }),
                    confirmation: Arc::new(Mutex::new(binding)),
                    tombstone: Arc::new(Mutex::new(None)),
                    liveness: Default::default(),
                    transfer_activity: Default::default(),
                    #[cfg(feature = "awaiting-hold")]
                    awaiting_hold: None,
                };
                let access = CredentialAccess::bind(&loaded, &cfg, sync.clone(), None).unwrap();
                let _ = setup_uploader(access, cfg, sync.clone()).await.unwrap();
                let ready = sync.lock().unwrap().pairing.setup_browser_ready;
                (loaded.setup_browser_opened, ready)
            }
        };

        let mut opened_true: serde_json::Value = serde_json::from_str(&raw).unwrap();
        opened_true
            .as_object_mut()
            .unwrap()
            .insert("setup_browser_opened".into(), serde_json::Value::Bool(true));
        assert_eq!(run_case(opened_true).await, (true, false));

        let mut field_omitted: serde_json::Value = serde_json::from_str(&raw).unwrap();
        field_omitted
            .as_object_mut()
            .unwrap()
            .remove("setup_browser_opened");
        assert_eq!(run_case(field_omitted).await, (false, true));
    }

    #[tokio::test]
    async fn launch_resume_spares_journal_origin_on_malformed_state_and_clears_on_unpaired() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = test_sync_config(dir.path());
        let cred = fixture_credential("KEY", "CERT-MALFORMED");
        let binding = crate::ack::JournalIdentity::from_credential(&cred).client_cert_sha256;
        let instance_id = cred.instance_id.clone();
        PairedState {
            credential: Some(cred),
            ..Default::default()
        }
        .save(&cfg.state_path)
        .unwrap();
        let origin =
            crate::journal_origin::prepare_for_open(&cfg.state_path, &binding, &instance_id)
                .unwrap()
                .unwrap();
        assert!(
            crate::journal_origin::record_port(&cfg.state_path, &binding, &instance_id, 49123)
                .unwrap()
        );
        let sidecar_before =
            std::fs::read(crate::journal_origin::sidecar_path(&cfg.state_path)).unwrap();
        let device_doc = serde_json::json!({
            "v": 1,
            "binding_hash": spl_core::ca::sha256_hex(binding.as_bytes()),
            "events": []
        })
        .to_string();
        assert!(
            crate::device_notices::store(&cfg.state_path, &binding, Some(&device_doc)).unwrap()
        );

        // Malformed pairing.json must not wipe either sidecar.
        std::fs::write(&cfg.state_path, b"{not json").unwrap();
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let mut slot = crate::slot::UploaderSlot::default();
        assert!(launch_resume(&cfg, &sync, &mut slot).await.is_none());
        assert_eq!(
            std::fs::read(crate::journal_origin::sidecar_path(&cfg.state_path)).unwrap(),
            sidecar_before
        );
        assert_eq!(
            crate::device_notices::read(&cfg.state_path).as_deref(),
            Some(device_doc.as_str())
        );

        // External deletion of pairing.json queues the orphaned profile and removes device notices.
        std::fs::remove_file(&cfg.state_path).unwrap();
        assert!(launch_resume(&cfg, &sync, &mut slot).await.is_none());
        assert!(crate::journal_origin::is_pending_removal(
            &cfg.state_path,
            &origin.profile_name
        ));
        assert!(crate::device_notices::read(&cfg.state_path).is_none());

        // A pairing carrying an active retirement_intent clears journal origin when
        // launch reconciliation finishes or sees the pending retirement.
        let cred_ret = fixture_credential("KEY", "CERT-RETIRING");
        let bind_ret = crate::ack::JournalIdentity::from_credential(&cred_ret).client_cert_sha256;
        let inst_ret = cred_ret.instance_id.clone();
        PairedState {
            credential: Some(cred_ret.clone()),
            ..Default::default()
        }
        .save(&cfg.state_path)
        .unwrap();
        let origin_ret =
            crate::journal_origin::prepare_for_open(&cfg.state_path, &bind_ret, &inst_ret)
                .unwrap()
                .unwrap();
        let ret_device_doc = serde_json::json!({
            "v": 1,
            "binding_hash": spl_core::ca::sha256_hex(bind_ret.as_bytes()),
            "events": []
        })
        .to_string();
        assert!(
            crate::device_notices::store(&cfg.state_path, &bind_ret, Some(&ret_device_doc))
                .unwrap()
        );
        let owner_gen = crate::credential::pairing_generation(&cred_ret.client_cert_pem);
        let raw_ret = PairedState {
            credential: Some(cred_ret.clone()),
            retirement_intent: Some(crate::credential::RetirementIntent {
                schema: 1,
                operation_id: "33333333-3333-4333-8333-333333333333".into(),
                phase: crate::credential::RetirementPhase::Succeeded,
                owner_generation: owner_gen,
                access_mutation_generation: 0,
                client_id: "cid-ret".into(),
                credential: cred_ret,
            }),
            ..Default::default()
        };
        // Write raw JSON directly to bypass save_inner and exercise launch_resume itself.
        std::fs::write(&cfg.state_path, serde_json::to_vec(&raw_ret).unwrap()).unwrap();
        assert!(launch_resume(&cfg, &sync, &mut slot).await.is_none());
        assert!(crate::journal_origin::is_pending_removal(
            &cfg.state_path,
            &origin_ret.profile_name
        ));
        assert!(crate::device_notices::read(&cfg.state_path).is_none());
    }
}
