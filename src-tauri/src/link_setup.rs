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
    if phase == PairingPhase::Paired && matches!(offer, Offer::Paste(_)) {
        return Err("already_paired".into());
    }
    if !matches!(phase, PairingPhase::NotPaired | PairingPhase::Failed)
        || state.credential_access.lock().await.is_some()
    {
        return Err("busy".into());
    }
    if !platform_win::private_file::paths_equal_ignore_case(
        &cfg.state_path,
        &platform_win::local_data_root().join(pl_transport_win::credential::PAIRED_STATE_FILE_NAME),
    ) || !setup::can_start(&cfg.state_path)
    {
        return Err("storage_unavailable".into());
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
    let shown = state.sync.lock().unwrap().pairing.clone();
    if shown.binding != binding
        || shown.detail.as_deref() == Some("keyed_disconnect_failed")
        || state.credential_access.lock().await.is_some()
    {
        return Ok(());
    }
    let mut controller = state.link_setup.lock().await;
    let result = controller
        .answer(&shown, action, || publish(state, setup::checking()))
        .await;
    match result {
        Ok(Some(result)) if result.phase == PairingPhase::Paired => {
            admit(state, controller, result).await;
        }
        Ok(Some(result)) => {
            if result.detail.as_deref() == Some("keyed_ended") {
                reconcile_origin(state);
            }
            publish(state, result);
        }
        Ok(None) => (),
        Err(enrollment::Error::Storage) => publish(state, setup::unreadable()),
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
) -> Option<String> {
    let mut slot = state.uploader_slot.lock().await;
    let mut active = state.credential_access.lock().await;
    if active.is_some() {
        return None;
    }
    let cfg = state.sync_config.clone();
    let sync = state.sync.clone();
    let access = pl_transport_win::CredentialAccess::admitted(
        owner,
        &cfg,
        sync.clone(),
        std::sync::Arc::clone(&state.keyed_dirty),
        state.sync_wake.clone(),
    )
    .ok()?;
    let client = access.client_slot().load();
    let installed_binding = client.journal_identity().client_cert_sha256;
    pairing.binding = installed_binding.clone();
    pairing.setup_browser_ready = state
        .setup
        .lock()
        .is_ok_and(|s| s.projection().wizard == observer_model::setup::WizardStep::Connection);
    if !client.gate_open() {
        access.retire();
        return None;
    }
    *cfg.confirmation.lock().unwrap() = installed_binding.clone();
    *active = Some(access.clone());
    publish(state, std::mem::take(pairing));
    drop(active);
    let wake = slot.wake();
    slot.replace(move |cancel| async move {
        pl_transport_win::run_uploader(access, cfg, sync, cancel, wake).await;
    })
    .await;
    slot.kick();
    crate::obsidian::wake_sessions();
    Some(installed_binding)
}

pub fn reconcile_origin(state: &AppState) {
    if pl_transport_win::journal_origin::reconcile_keyed(&state.sync_config.state_path).is_err() {
        tracing::warn!(target: "window", "journal profile reconciliation deferred");
    }
}

// A retained Confirmed pairing installs its live Owner without network I/O so
// offline restarts reconnect automatically via the uploader once the journal
// is reachable. Approved and Unconfirmed records always wait for explicit setup
// actions.
pub async fn resume_confirmed(state: &AppState) -> Option<String> {
    let _journal = state.journal_open_lock.lock().await;
    if state.credential_access.lock().await.is_some() {
        return None;
    }
    let pairing = state.sync.lock().unwrap().pairing.clone();
    if pairing.detail.as_deref() != Some("keyed_connected") {
        return None;
    }
    let mut controller = state.link_setup.lock().await;
    let Ok(_claim) = claim(state) else {
        let mut retained = controller.defer_admission();
        retained.mark = pairing.mark;
        publish(state, retained);
        return None;
    };
    admit(state, controller, pairing).await
}

async fn admit(
    state: &AppState,
    mut controller: tokio::sync::MutexGuard<'_, setup::Setup>,
    mut pairing: PairingState,
) -> Option<String> {
    let owner = controller.take_owner(&pairing.binding, || {
        (state.sync_config.on_new_confirmation)()
    });
    drop(controller);
    if let Ok(Some(owner)) = owner {
        if let Some(binding) = install(state, owner, &mut pairing).await {
            return Some(binding);
        }
    }
    publish(state, setup::unreadable());
    None
}

pub async fn disconnect<S: crate::windows::JournalSurface>(
    surface: &S,
    state: &AppState,
    binding: &str,
) -> Result<(), String> {
    let _journal = state.journal_open_lock.lock().await;
    let _claim = claim(state)?;
    let mut pairing = state.sync.lock().unwrap().pairing.clone();
    if binding.is_empty()
        || pairing.binding != binding
        || !matches!(
            pairing.detail.as_deref(),
            Some("keyed_connected" | "keyed_retained" | "keyed_disconnect_failed")
        )
    {
        return Ok(());
    }
    let mut controller = state.link_setup.lock().await;
    if !controller.can_disconnect(binding) {
        return Ok(());
    }
    let mut slot = state.uploader_slot.lock().await;
    let mut active = state.credential_access.lock().await;
    if let Some(access) = active.as_ref() {
        let client = access.client_slot().load();
        if client.keyed_status().is_none()
            || client.journal_identity().client_cert_sha256 != binding
        {
            return Ok(());
        }
        access.retire();
    }
    let cleared = controller.disconnect(binding);
    drop(controller);
    active.take();
    drop(active);
    let removed = matches!(cleared, Ok(true));
    close_access(surface, state, &mut slot, removed).await;
    if removed {
        publish(state, PairingState::default());
    } else {
        // Retry removal only. A failed write must not reopen this access.
        pairing.phase = PairingPhase::Failed;
        pairing.detail = Some("keyed_disconnect_failed".into());
        pairing.setup_browser_ready = false;
        publish(state, pairing);
    }
    Ok(())
}

async fn close_access<S: crate::windows::JournalSurface>(
    surface: &S,
    state: &AppState,
    slot: &mut pl_transport_win::UploaderSlot,
    removed: bool,
) {
    slot.end_admission().await;
    state.export_manager.cancel_for_unpair();
    if removed {
        reconcile_origin(state);
    }
    surface.close_journal().await;
    crate::windows::drain_journal_bridges(state).await;
    surface.clear_notices_for_unpair().await;
    state.sync_config.confirmation.lock().unwrap().clear();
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
    close_access(surface, state, &mut slot, status == Status::Revoked).await;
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
