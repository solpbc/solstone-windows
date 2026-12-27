// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Health snapshot + the `--dump-state` / `/healthz` JSON.
//!
//! All three honest-state transports render the same
//! [`HealthDump`](observer_model::HealthDump) through `observer-health`, so they
//! can never disagree. `--dump-state` runs headless (no GUI runtime), which is
//! why this lives outside the Tauri app graph.
//!
//! The running app serves `/healthz` over a per-user, per-session Windows named
//! pipe (`\\.\pipe\solstone-windows-health-<SID>-<session>`), with an
//! owner-only DACL, `reject_remote_clients(true)`, and a session-id check on
//! every accepted client: health stays local to the owner's active session.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use observer_contract::HEALTH_PIPE_PREFIX;
use observer_health::{
    decide_dump, fetch_health_from_stream, to_pretty_json, DumpChoice, HealthQuery,
};
use observer_model::{classify_presence, AppPhase, HealthDump, Presence};
use platform_win::browser_pipe::{
    client_is_current_session, connect_sync, session_pipe_name, PipeListener, PipeScope,
};

const MAX_CONCURRENT_HEALTH_CONNECTIONS: usize = 16;
const ACCEPT_RETRY_DELAY: Duration = Duration::from_millis(100);

pub(crate) enum ListenerSlot {
    Health,
    Control,
}

pub(crate) fn record_listener_fault(
    health: &Arc<Mutex<HealthDump>>,
    slot: ListenerSlot,
    message: String,
) {
    let Ok(mut dump) = health.lock() else {
        return;
    };
    match slot {
        ListenerSlot::Health => dump.listener_faults.health = Some(message),
        ListenerSlot::Control => dump.listener_faults.control = Some(message),
    }
}

/// Honest snapshot for a process that is not currently running.
pub fn not_running_snapshot() -> HealthDump {
    let setup = observer_model::setup::read_setup_read_only(&platform_win::local_data_root());
    HealthDump {
        app_state: AppPhase::Idle,
        sources: vec![],
        frame_rate: None,
        segment_dir: None,
        segment_seconds_remaining: None,
        engine_ready: false,
        version: env!("CARGO_PKG_VERSION").to_string(),
        sync: observer_model::SyncSnapshot::default(),
        screen_encoder: None,
        exclusions: None,
        storage: None,
        pause: None,
        views: Default::default(),
        pump_degraded: false,
        listener_faults: observer_model::ListenerFaults::default(),
        setup,
        pause_save_error: None,
        screenshots_state: None,
    }
}

#[derive(Debug)]
pub enum DumpStateError {
    Unavailable { presence: Presence },
    Serialize(serde_json::Error),
}

impl std::fmt::Display for DumpStateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unavailable { presence } => {
                let label = match presence {
                    Presence::Present => "present",
                    Presence::Unknown => "unknown",
                    Presence::Absent => "absent",
                };
                write!(f, "health endpoint unavailable (presence: {label})")
            }
            Self::Serialize(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for DumpStateError {}

/// Serve `/healthz` over the per-user, per-session named pipe listener.
///
/// Transient accept errors log, sleep briefly, and retry without tearing down
/// the listener. Clients outside the app's Windows logon session (e.g. Session 0
/// SSH processes) are closed immediately without writing a byte.
pub async fn serve_pipe(mut listener: PipeListener, dump: Arc<Mutex<HealthDump>>) {
    let slots = Arc::new(tokio::sync::Semaphore::new(
        MAX_CONCURRENT_HEALTH_CONNECTIONS,
    ));
    loop {
        let stream = match listener.accept().await {
            Ok(stream) => stream,
            Err(error) => {
                tracing::warn!(target: "health", error = %error, "health pipe accept failed");
                tokio::time::sleep(ACCEPT_RETRY_DELAY).await;
                continue;
            }
        };
        if !client_is_current_session(&stream) {
            tracing::warn!(target: "health", "refused health client from another logon session");
            continue;
        }
        let Ok(permit) = Arc::clone(&slots).try_acquire_owned() else {
            tracing::warn!(target: "health", "health connection limit reached");
            continue;
        };
        let dump = Arc::clone(&dump);
        tokio::spawn(async move {
            let _permit = permit;
            if let Err(error) = capture_engine::handle_health_stream(stream, &dump).await {
                tracing::warn!(target: "health", error = %error, "health connection failed");
            }
        });
    }
}

/// Render the current snapshot as the canonical `--dump-state` / `/healthz` JSON.
pub fn dump_state_json() -> Result<String, DumpStateError> {
    let (mutex, population) =
        platform_win::probe_app_presence("Solstone", "solstone-windows-app.exe");
    let presence = classify_presence(mutex, population);
    let query = match session_pipe_name(HEALTH_PIPE_PREFIX)
        .and_then(|name| connect_sync(&name, PipeScope::UserSession, Duration::from_millis(500)))
    {
        Ok(Some(mut stream)) => {
            stream.set_io_timeout(Some(Duration::from_secs(2)));
            fetch_health_from_stream(stream)
        }
        Ok(None) | Err(_) => HealthQuery::Unavailable,
    };
    match decide_dump(query, presence) {
        DumpChoice::Live(dump) => to_pretty_json(&dump).map_err(DumpStateError::Serialize),
        DumpChoice::NotRunning => {
            to_pretty_json(&not_running_snapshot()).map_err(DumpStateError::Serialize)
        }
        DumpChoice::Failed => Err(DumpStateError::Unavailable { presence }),
    }
}
