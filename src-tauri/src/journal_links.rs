// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Scheme ingress notices. Target bytes never enter diagnostics.

use observer_model::i18n::message;
pub fn show_failure() {
    platform_win::notice::show(
        &message("windows.ui.couldntopenyourjournal", &[]),
        &message("windows.ui.tryopeningthelinkagain", &[]),
    );
}

pub(crate) fn needs_journal(pairing: &observer_model::PairingState) -> bool {
    pairing.phase == observer_model::PairingPhase::NotPaired
        && pairing.detail.is_none()
        && !pairing.finish_connecting
        && !pairing.setup_browser_ready
}

fn explain_waiting_link(state: &crate::app::AppState) {
    if state.sync.lock().is_ok_and(|s| needs_journal(&s.pairing)) {
        std::thread::spawn(|| {
            platform_win::notice::show(
                &message("windows.ui.connectyourjournal", &[]),
                &message("windows.local.link", &[]),
            )
        });
    }
}

pub async fn open(app: tauri::AppHandle, explicit: bool) {
    use tauri::Manager;
    let state = app.state::<crate::app::AppState>();
    let root = state
        .sync_config
        .state_path
        .parent()
        .expect("per-user state root");
    match pl_transport_win::journal_target::take_invalid_notice(root) {
        Ok(true) => {
            std::thread::spawn(|| {
                platform_win::notice::show(
                    &message("windows.ui.thisjournallinkisntvalid", &[]),
                    &message("windows.ui.copythefulllinkfromyourchatandopenitagain", &[]),
                )
            });
        }
        Ok(false) => {
            crate::control::open_journal_from_control(&state, &app, Some(&app)).await;
            // A stored target also resumes at launch. Only the click warrants a notice.
            if explicit {
                explain_waiting_link(&state);
            }
        }
        Err(error) => {
            tracing::warn!(target: "window", error = ?error.kind(), "journal link handoff unavailable");
            std::thread::spawn(show_failure);
        }
    }
}

pub async fn open_social_join(app: tauri::AppHandle) {
    use tauri::Manager;
    let state = app.state::<crate::app::AppState>();
    crate::control::open_social_join_from_control(&state, &app, Some(&app)).await;
    explain_waiting_link(&state);
}

#[cfg(test)]
mod tests {
    use super::needs_journal;
    use observer_model::{PairingPhase, PairingState};

    #[test]
    fn link_notice_leaves_existing_connections_and_recovery_alone() {
        let mut pairing = PairingState::default();
        assert!(needs_journal(&pairing));
        pairing.detail = Some("mark_rejected".into());
        assert!(!needs_journal(&pairing));
        pairing.detail = None;
        pairing.setup_browser_ready = true;
        assert!(!needs_journal(&pairing));
        pairing.setup_browser_ready = false;
        pairing.phase = PairingPhase::AwaitingConfirmation;
        assert!(!needs_journal(&pairing));
        pairing.phase = PairingPhase::Paired;
        assert!(!needs_journal(&pairing));
    }
}
