// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Local Windows device-problem notification history bridge over
//! `journal_notices::DevicePendingBook` and `pl_transport_win::device_notices`.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use journal_notices::protocol::{classify_device_post, DevicePostOutcome};
use journal_notices::{
    binding_hash, device_post_body, DeviceEventKind, DeviceFlushPolicy, DeviceLoadError,
    DevicePendingBook, DevicePostSnapshot, DEVICE_PENDING_CAP,
};
use observer_model::{Notice, Problem};
use pl_transport_win::ObserverClient;
use tauri::Manager;

use super::{refresh_door_device_view, Hub, Input, PendingDeviceView};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct FlushSummary {
    /// True only when the journal answered `Synced` (200) or `Deleted` (410),
    /// proving it now speaks notification history v1 (never set on `PermanentDrop`).
    pub journal_accepted_v1: bool,
}

pub(crate) struct DeviceRuntime {
    state_path: PathBuf,
    started: Instant,
    book: Option<DevicePendingBook>,
    binding: String,
    connection: u64,
    policy: DeviceFlushPolicy,
}

impl DeviceRuntime {
    pub(crate) fn new(state_path: PathBuf) -> Self {
        Self {
            state_path,
            started: Instant::now(),
            book: None,
            binding: String::new(),
            connection: 0,
            policy: DeviceFlushPolicy::default(),
        }
    }

    pub(crate) fn now_secs(&self) -> u64 {
        self.started.elapsed().as_secs()
    }

    fn persist_current(&self) {
        let Some(book) = self.book.as_ref() else {
            return;
        };
        if self.binding.is_empty() {
            return;
        }
        let doc = (!book.is_empty()).then(|| book.to_json());
        if let Err(error) =
            pl_transport_win::device_notices::store(&self.state_path, &self.binding, doc.as_deref())
        {
            tracing::warn!(
                target: "notices",
                error = %error,
                "failed to persist local device notice book"
            );
        }
    }

    pub(crate) fn ensure_binding(&mut self, binding: &str, connection: Option<u64>) -> bool {
        if binding.is_empty() {
            let had_state = !self.binding.is_empty() || self.book.is_some();
            self.binding.clear();
            self.book = None;
            self.connection = 0;
            self.policy.sync_connection("", 0);
            return had_state;
        }
        if self.binding != binding {
            let mut book = match pl_transport_win::device_notices::read(&self.state_path) {
                Some(raw) => match DevicePendingBook::load(&raw, binding) {
                    Ok(loaded) => loaded,
                    Err(DeviceLoadError::ForeignBinding) => {
                        tracing::warn!(
                            target: "notices",
                            "discarding foreign local device notice book"
                        );
                        DevicePendingBook::new(binding)
                    }
                    Err(DeviceLoadError::Corrupt) => {
                        tracing::warn!(
                            target: "notices",
                            "ignoring corrupt local device notice book"
                        );
                        DevicePendingBook::new(binding)
                    }
                },
                None => DevicePendingBook::new(binding),
            };
            let pruned = book.on_startup();
            self.binding = binding.to_owned();
            self.book = Some(book);
            self.connection = connection.unwrap_or(0);
            self.policy
                .sync_connection(&binding_hash(binding), self.connection);
            if pruned {
                self.persist_current();
            }
            return true;
        }
        if let Some(conn) = connection {
            if conn != self.connection {
                self.connection = conn;
                self.policy.sync_connection(&binding_hash(binding), conn);
                return true;
            }
        }
        false
    }

    pub(crate) fn record_notice(
        &mut self,
        binding: &str,
        notice: Notice,
        epoch_secs: u64,
        new_id: impl FnOnce() -> std::io::Result<String>,
    ) -> bool {
        if binding.is_empty() {
            return false;
        }
        self.ensure_binding(binding, None);
        let Some(book) = self.book.as_mut() else {
            return false;
        };
        let mutated = match notice {
            Notice::Problem(problem) => {
                let kind = map_problem_kind(problem);
                match new_id() {
                    Ok(event_id) => book.record_problem(event_id, kind, epoch_secs),
                    Err(error) => {
                        tracing::warn!(
                            target: "notices",
                            error = %error,
                            "failed to generate device notice event id"
                        );
                        false
                    }
                }
            }
            Notice::Recovered(problem) => {
                book.record_recovery(map_problem_kind(problem), epoch_secs)
            }
        };
        if mutated {
            self.persist_current();
        }
        mutated
    }

    pub(crate) fn mark_read(&mut self, binding: &str, event_id: &str) -> bool {
        if binding.is_empty() {
            return false;
        }
        self.ensure_binding(binding, None);
        let Some(book) = self.book.as_mut() else {
            return false;
        };
        if !book.mark_read(event_id) {
            return false;
        }
        self.persist_current();
        true
    }

    pub(crate) fn clear_retry_hold(&mut self, binding: &str) -> bool {
        if binding.is_empty() {
            self.policy.clear_hold_and_backoff();
            return false;
        }
        self.ensure_binding(binding, None);
        let was_older = self
            .policy
            .is_older_journal(&binding_hash(binding), self.connection);
        self.policy.clear_hold_and_backoff();
        was_older
            || self
                .book
                .as_ref()
                .is_some_and(DevicePendingBook::has_pending)
    }

    pub(crate) fn projection(&mut self, binding: &str) -> (Vec<PendingDeviceView>, bool) {
        if binding.is_empty() {
            self.ensure_binding("", None);
            return (Vec::new(), false);
        }
        self.ensure_binding(binding, None);
        let pending = self
            .book
            .as_ref()
            .map(|book| {
                book.pending_newest_first()
                    .into_iter()
                    .map(|event| PendingDeviceView {
                        event_id: event.event_id.clone(),
                        kind: event.kind.wire_kind().to_owned(),
                        at: event.at.clone(),
                        recovered_at: event.recovered_at.clone(),
                        read: event.read,
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let older = !pending.is_empty()
            && self
                .policy
                .is_older_journal(&binding_hash(binding), self.connection);
        (pending, older)
    }

    pub(crate) fn next_flushable(
        &mut self,
        binding: &str,
        connection: u64,
        now_secs: u64,
    ) -> Option<DevicePostSnapshot> {
        if binding.is_empty() {
            return None;
        }
        self.ensure_binding(binding, Some(connection));
        if !self
            .policy
            .can_flush(&binding_hash(binding), connection, now_secs)
        {
            return None;
        }
        self.book.as_ref()?.next_pending()
    }

    pub(crate) fn next_retry_delay(
        &mut self,
        binding: &str,
        connection: u64,
        now_secs: u64,
    ) -> Option<Duration> {
        if binding.is_empty() {
            return None;
        }
        self.ensure_binding(binding, Some(connection));
        if !self
            .book
            .as_ref()
            .is_some_and(DevicePendingBook::has_pending)
        {
            return None;
        }
        let bhash = binding_hash(binding);
        if self.policy.can_flush(&bhash, connection, now_secs) {
            return None;
        }
        self.policy
            .next_delay_secs(&bhash, connection, now_secs)
            .map(|secs| Duration::from_secs(secs.max(1)))
    }

    pub(crate) fn finish_post(
        &mut self,
        binding: &str,
        connection: u64,
        sent: &DevicePostSnapshot,
        outcome: DevicePostOutcome,
        now_secs: u64,
    ) -> bool {
        if binding.is_empty() || self.binding != binding {
            return false;
        }
        let bhash = binding_hash(binding);
        let was_older = self.policy.is_older_journal(&bhash, self.connection);
        if self.connection == connection {
            match &outcome {
                DevicePostOutcome::Synced { .. } | DevicePostOutcome::Deleted => {
                    self.policy.record_success();
                }
                DevicePostOutcome::PermanentDrop => {}
                DevicePostOutcome::OlderJournal => {
                    self.policy.record_older_journal(&bhash, connection);
                }
                DevicePostOutcome::Retry => {
                    self.policy.record_retryable_failure(now_secs);
                }
            }
        }
        let book_changed = self
            .book
            .as_mut()
            .is_some_and(|book| book.apply_post_result(sent, outcome));
        if book_changed {
            self.persist_current();
        }
        let is_older = self.policy.is_older_journal(&bhash, self.connection);
        book_changed || was_older != is_older
    }
}

fn map_problem_kind(problem: Problem) -> DeviceEventKind {
    match problem {
        Problem::NeedsPermission(_) => DeviceEventKind::WindowsPermission,
        Problem::Stopped => DeviceEventKind::WindowsStopped,
        Problem::Offline => DeviceEventKind::WindowsOffline,
    }
}

pub(crate) fn current_epoch_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}

pub(crate) fn has_ready_device_work(app: &tauri::AppHandle, input: &Input) -> bool {
    let Some(hub) = app.try_state::<Hub>() else {
        return false;
    };
    hub.device
        .lock()
        .ok()
        .and_then(|mut runtime| {
            let now = runtime.now_secs();
            runtime.next_flushable(&input.binding, input.connection, now)
        })
        .is_some()
}

pub(crate) fn next_device_retry_delay(app: &tauri::AppHandle, input: &Input) -> Option<Duration> {
    let hub = app.try_state::<Hub>()?;
    let mut runtime = hub.device.lock().ok()?;
    let now = runtime.now_secs();
    runtime.next_retry_delay(&input.binding, input.connection, now)
}

pub(crate) async fn flush_device_runtime<F, Fut>(
    runtime_lock: &Mutex<DeviceRuntime>,
    binding: &str,
    connection: u64,
    still_bound: impl Fn() -> bool,
    mut send: F,
    mut on_change: impl FnMut(),
) -> FlushSummary
where
    F: FnMut(Vec<u8>) -> Fut,
    Fut: std::future::Future<Output = DevicePostOutcome>,
{
    let mut summary = FlushSummary::default();
    for _ in 0..(DEVICE_PENDING_CAP * 2) {
        if !still_bound() {
            return summary;
        }
        let snapshot = {
            let Ok(mut runtime) = runtime_lock.lock() else {
                return summary;
            };
            let now = runtime.now_secs();
            runtime.next_flushable(binding, connection, now)
        };
        let Some(snapshot) = snapshot else {
            return summary;
        };
        let body = device_post_body(&snapshot);
        let outcome = send(body).await;
        if !still_bound() {
            return summary;
        }
        if matches!(
            outcome,
            DevicePostOutcome::Synced { .. } | DevicePostOutcome::Deleted
        ) {
            summary.journal_accepted_v1 = true;
        }
        let stop_draining = matches!(
            outcome,
            DevicePostOutcome::OlderJournal | DevicePostOutcome::Retry
        );
        let changed = {
            let Ok(mut runtime) = runtime_lock.lock() else {
                return summary;
            };
            let now = runtime.now_secs();
            runtime.finish_post(binding, connection, &snapshot, outcome, now)
        };
        if changed {
            on_change();
        }
        if stop_draining {
            return summary;
        }
    }
    summary
}

pub(crate) async fn flush_device_pending(
    app: &tauri::AppHandle,
    client: &ObserverClient,
    input: &Input,
    still_bound: impl Fn() -> bool,
) -> FlushSummary {
    let Some(hub) = app.try_state::<Hub>() else {
        return FlushSummary::default();
    };
    flush_device_runtime(
        &hub.device,
        &input.binding,
        input.connection,
        still_bound,
        |body| async move {
            match client.notices_device(&body).await {
                Ok(response) => classify_device_post(Some(response.status), Some(&response.body)),
                Err(_) => DevicePostOutcome::Retry,
            }
        },
        || refresh_door_device_view(app, &input.binding),
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn save_test_pairing(state_path: &Path, cert_pem: &str) -> String {
        let cred = pl_transport_win::Credential {
            client_key_pem: "TEST-KEY".to_owned(),
            client_cert_pem: cert_pem.to_owned(),
            ca_chain_pem: vec!["TEST-CA".to_owned()],
            ca_fp_prefix: vec![7; 16],
            instance_id: "inst-test".to_owned(),
            home_label: "pc".to_owned(),
            endpoints: Vec::new(),
            relay_origin: None,
            device_token: None,
            device_token_expires_at: None,
        };
        let binding =
            pl_transport_win::ack::JournalIdentity::from_credential(&cred).client_cert_sha256;
        pl_transport_win::PairedState {
            credential: Some(cred),
            ..Default::default()
        }
        .save(state_path)
        .unwrap();
        binding
    }

    #[tokio::test]
    async fn permanent_drop_drains_past_rejected_entry_without_marking_journal_v1() {
        let dir = tempfile::tempdir().unwrap();
        let state_path = dir.path().join("pairing.json");
        let binding = save_test_pairing(&state_path, "CERT-A");

        let rt = Mutex::new(DeviceRuntime::new(state_path.clone()));
        assert!(rt.lock().unwrap().record_notice(
            &binding,
            Notice::Problem(Problem::Offline),
            1_700_000_000,
            || Ok("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_owned()),
        ));
        assert!(rt.lock().unwrap().record_notice(
            &binding,
            Notice::Problem(Problem::Stopped),
            1_700_000_010,
            || Ok("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".to_owned()),
        ));

        // First event returns 400 (PermanentDrop); second returns 409 (PermanentDrop).
        // Both drain in the same pass, and journal_accepted_v1 stays false.
        let mut sent = Vec::new();
        let summary = flush_device_runtime(
            &rt,
            &binding,
            1,
            || true,
            |body| {
                let id = serde_json::from_slice::<serde_json::Value>(&body).unwrap()["event_id"]
                    .as_str()
                    .unwrap()
                    .to_owned();
                let status = if sent.is_empty() { 400 } else { 409 };
                sent.push(id);
                async move { classify_device_post(Some(status), Some(b"{}")) }
            },
            || {},
        )
        .await;
        assert_eq!(
            sent,
            vec![
                "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
            ]
        );
        assert!(!summary.journal_accepted_v1);
        assert!(rt.lock().unwrap().projection(&binding).0.is_empty());

        // Negative twin: 200 Synced sets journal_accepted_v1 = true (unparking older-journal holds).
        assert!(rt.lock().unwrap().record_notice(
            &binding,
            Notice::Problem(Problem::Offline),
            1_700_000_020,
            || Ok("cccccccccccccccccccccccccccccccc".to_owned()),
        ));
        let summary = flush_device_runtime(
            &rt,
            &binding,
            1,
            || true,
            |_| async {
                DevicePostOutcome::Synced {
                    id: "cccccccccccccccccccccccccccccccc".to_owned(),
                }
            },
            || {},
        )
        .await;
        assert!(summary.journal_accepted_v1);
    }

    #[tokio::test]
    async fn older_journal_holds_same_connection_and_pair_switch_refuses_cross_pairing_flush() {
        let dir = tempfile::tempdir().unwrap();
        let state_path = dir.path().join("pairing.json");
        let binding_a = save_test_pairing(&state_path, "CERT-A");

        let rt = Mutex::new(DeviceRuntime::new(state_path.clone()));
        assert!(rt.lock().unwrap().record_notice(
            &binding_a,
            Notice::Problem(Problem::Offline),
            1_700_000_000,
            || Ok("dddddddddddddddddddddddddddddddd".to_owned()),
        ));

        for status in [404u16, 405u16] {
            rt.lock().unwrap().clear_retry_hold(&binding_a);
            let mut attempts = 0usize;
            let summary = flush_device_runtime(
                &rt,
                &binding_a,
                1,
                || true,
                |_| {
                    attempts += 1;
                    async move { classify_device_post(Some(status), Some(b"")) }
                },
                || {},
            )
            .await;
            assert_eq!(attempts, 1);
            assert!(!summary.journal_accepted_v1);
            assert!(rt.lock().unwrap().projection(&binding_a).1);
        }

        // Re-pair to binding B clears A's store and refuses late finish_post for A.
        let binding_b = save_test_pairing(&state_path, "CERT-B");
        assert!(pl_transport_win::device_notices::read(&state_path).is_none());
        let snap = DevicePostSnapshot {
            event_id: "dddddddddddddddddddddddddddddddd".to_owned(),
            kind: DeviceEventKind::WindowsOffline,
            at: "2023-11-14T22:13:20Z".to_owned(),
            read: false,
            recovered_at: None,
        };
        assert!(!rt.lock().unwrap().finish_post(
            &binding_a,
            1,
            &snap,
            DevicePostOutcome::OlderJournal,
            10,
        ));
        assert!(rt.lock().unwrap().projection(&binding_b).0.is_empty());
    }
}
