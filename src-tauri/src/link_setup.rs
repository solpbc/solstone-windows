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
        Ok(Some(result)) => publish(state, result),
        Ok(None) => (),
        Err(error) => publish(state, setup::failure(error, false)),
    }
    Ok(())
}
