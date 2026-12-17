// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use crate::app::AppState;
use observer_model::{PairingPhase, PairingState};
use pl_transport_win::{
    enrollment::{self, setup},
    handoff,
};
use tokio::time::{Duration, Instant};

pub enum Offer<'a> {
    Paste(&'a str),
    Local(&'a str),
}

fn publish(state: &AppState, pairing: PairingState) {
    state.sync.lock().unwrap().pairing = pairing;
    state.sync_wake.notify_one();
}

fn claim(state: &AppState) -> Result<handoff::PairingAdmission<'_>, String> {
    let root = state
        .sync_config
        .state_path
        .parent()
        .ok_or("storage_unavailable")?;
    handoff::claim_pairing_admission(root, &state.pairing_admission, || Ok(()))
        .map(|(guard, ())| guard)
        .map_err(|_| "busy".to_owned())
}

pub async fn start(state: &AppState, offer: Offer<'_>) -> Result<(), String> {
    let _journal = state.journal_open_lock.lock().await;
    let _claim = claim(state)?;
    let cfg = &state.sync_config;
    let phase = state.sync.lock().unwrap().pairing.phase;
    if !matches!(phase, PairingPhase::NotPaired | PairingPhase::Failed)
        || cfg.state_path
            != platform_win::local_data_root()
                .join(pl_transport_win::credential::PAIRED_STATE_FILE_NAME)
        || !setup::can_start(&cfg.state_path)
        || state.credential_access.lock().await.is_some()
    {
        return Err("busy".into());
    }
    let mut controller = state.link_setup.lock().await;
    let local = matches!(offer, Offer::Local(_));
    let deadline = Instant::now() + Duration::from_secs(30);
    publish(
        state,
        PairingState {
            phase: PairingPhase::Pairing,
            ..Default::default()
        },
    );
    let pending = match offer {
        Offer::Paste(link) => enrollment::enroll(link, &cfg.device_label, deadline).await,
        Offer::Local(jid) => enrollment::enroll_local(jid, &cfg.device_label, deadline).await,
    };
    match pending.and_then(|p| controller.staged(p)) {
        Ok(held) => {
            publish(state, held);
            Ok(())
        }
        Err(error) => {
            publish(state, setup::failure(error, local));
            Err("pairing".into())
        }
    }
}

pub async fn answer(state: &AppState, binding: &str, action: &str) -> Result<(), String> {
    let _journal = state.journal_open_lock.lock().await;
    let _claim = claim(state)?;
    if state.sync.lock().unwrap().pairing.binding != binding {
        return Ok(());
    }
    let mut controller = state.link_setup.lock().await;
    match controller
        .answer(binding, action, || publish(state, setup::checking()))
        .await
    {
        Ok(Some(mut result)) if result.phase == PairingPhase::Paired => {
            let owner = controller
                .take_owner(&result.binding, || {
                    (state.sync_config.on_new_confirmation)()
                })
                .ok()
                .flatten();
            drop(controller);
            if let Some(owner) = owner {
                if install(state, owner, &mut result).await {
                    return Ok(());
                }
            }
            publish(state, setup::failure(enrollment::Error::Storage, false));
        }
        Ok(Some(result)) => {
            if result.detail.as_deref() == Some("keyed_ended") {
                reconcile_origin(state);
            }
            publish(state, result);
        }
        Ok(None) => (),
        Err(error) => publish(state, setup::failure(error, false)),
    }
    Ok(())
}

// Called under journal-open and pairing admission. The presentation reference
// is consumed. Existing delivery and view consumers use the certificate digest.
async fn install(
    state: &AppState,
    owner: enrollment::traffic::Owner,
    pairing: &mut PairingState,
) -> bool {
    let mut slot = state.uploader_slot.lock().await;
    let mut active = state.credential_access.lock().await;
    if active.is_some() {
        return false;
    }
    let cfg = state.sync_config.clone();
    let sync = state.sync.clone();
    let Ok(access) = pl_transport_win::CredentialAccess::admitted(
        owner,
        &cfg,
        sync.clone(),
        std::sync::Arc::clone(&state.keyed_dirty),
        state.sync_wake.clone(),
    ) else {
        return false;
    };
    let client = access.client_slot().load();
    pairing.binding = client.journal_identity().client_cert_sha256;
    pairing.setup_browser_ready = state
        .setup
        .lock()
        .is_ok_and(|s| s.projection().wizard == observer_model::setup::WizardStep::Connection);
    if !client.gate_open() {
        access.retire();
        return false;
    }
    *cfg.confirmation.lock().unwrap() = pairing.binding.clone();
    *active = Some(access.clone());
    publish(state, std::mem::take(pairing));
    drop(active);
    let wake = slot.wake();
    slot.replace(move |cancel| async move {
        pl_transport_win::run_uploader(access, cfg, sync, cancel, wake).await;
    })
    .await;
    slot.kick();
    true
}

pub fn reconcile_origin(state: &AppState) {
    if pl_transport_win::journal_origin::reconcile_keyed(&state.sync_config.state_path).is_err() {
        tracing::warn!(target: "window", "journal profile reconciliation deferred");
    }
}

// A retained Confirmed pairing may reconnect without asking again. Approved
// and Unconfirmed records always wait for their explicit setup action.
pub async fn resume_confirmed(state: &AppState) {
    let pairing = state.sync.lock().unwrap().pairing.clone();
    if pairing.detail.as_deref() == Some("keyed_retained") {
        let _ = answer(state, &pairing.binding, "retry").await;
    }
}

pub async fn settle<S: crate::windows::JournalSurface>(surface: &S, state: &AppState) {
    use enrollment::traffic::Status;
    if !state
        .keyed_dirty
        .swap(false, std::sync::atomic::Ordering::AcqRel)
    {
        return;
    }
    let terminal = |access: &pl_transport_win::CredentialAccess| {
        access
            .client_slot()
            .load()
            .keyed_status()
            .filter(|s| *s != Status::Active)
    };
    if state
        .credential_access
        .lock()
        .await
        .as_ref()
        .and_then(terminal)
        .is_none()
    {
        return;
    }
    let _journal = state.journal_open_lock.lock().await;
    let mut slot = state.uploader_slot.lock().await;
    let mut active = state.credential_access.lock().await;
    let Some(status) = active.as_ref().and_then(terminal) else {
        return;
    };
    let access = active.take().unwrap();
    access.retire();
    drop(active);
    slot.end_admission().await;
    state.export_manager.cancel_for_unpair();
    if status == Status::Revoked {
        reconcile_origin(state);
    }
    surface.close_journal();
    crate::windows::drain_journal_bridges(state).await;
    surface.clear_notices_for_unpair().await;
    state.sync_config.confirmation.lock().unwrap().clear();
    let result = if status == Status::Revoked {
        PairingState {
            detail: Some("keyed_ended".into()),
            ..Default::default()
        }
    } else {
        setup::failure(enrollment::Error::Storage, false)
    };
    publish(state, result);
}

pub async fn has_owner(state: &AppState) -> bool {
    state
        .credential_access
        .lock()
        .await
        .as_ref()
        .is_some_and(|access| access.client_slot().load().keyed_status().is_some())
}
