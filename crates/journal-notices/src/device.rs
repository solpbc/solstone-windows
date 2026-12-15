// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Local buffer and wire contract for Windows device-problem notification history.
//!
//! Lasting problems reported by the local observer model are kept here in a
//! bounded per-pairing book until accepted by `POST /api/notifications/device`,
//! deleted (`410`), permanently rejected (`400`/`403`/`409`), or discarded when
//! the pairing ends. The persisted document stores only a hash of the pairing
//! binding, never the raw binding.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use solstone_notice_presentation::protocol::{valid_notice_id, DevicePostOutcome};

use crate::keys::binding_hash;

/// Maximum number of device events retained locally for one pairing.
pub const DEVICE_PENDING_CAP: usize = 16;

/// Bounded retry backoff schedule (seconds) after retryable POST failures.
pub const DEVICE_BACKOFF_SECS: [u64; 3] = [30, 60, 300];

const DOCUMENT_VERSION: u64 = 1;
/// 9999-12-31T23:59:59Z — keeps RFC 3339 timestamps strictly 4-digit years.
const MAX_RFC3339_EPOCH_SECS: i64 = 253_402_300_799;

/// Windows observer problem kinds accepted by `POST /api/notifications/device`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceEventKind {
    WindowsPermission,
    WindowsStopped,
    WindowsOffline,
}

impl DeviceEventKind {
    pub const fn wire_kind(self) -> &'static str {
        match self {
            Self::WindowsPermission => "windows_permission",
            Self::WindowsStopped => "windows_stopped",
            Self::WindowsOffline => "windows_offline",
        }
    }
}

/// One locally recorded Windows device problem occurrence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceEvent {
    pub event_id: String,
    pub kind: DeviceEventKind,
    pub at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovered_at: Option<String>,
    pub read: bool,
    pub pending_sync: bool,
    pub active: bool,
}

/// Exact payload snapshot taken before an async `POST /api/notifications/device`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DevicePostSnapshot {
    pub event_id: String,
    pub kind: DeviceEventKind,
    pub at: String,
    pub read: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recovered_at: Option<String>,
}

/// Reason a persisted device-pending document could not be loaded for a binding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceLoadError {
    ForeignBinding,
    Corrupt,
}

/// True when `id` is exactly 32 lowercase ASCII hexadecimal characters.
pub fn is_valid_event_id(id: &str) -> bool {
    valid_notice_id(id)
}

/// Format Unix epoch seconds as UTC RFC 3339 whole seconds (`YYYY-MM-DDTHH:MM:SSZ`).
pub fn format_rfc3339_utc_secs(epoch_secs: u64) -> String {
    let clamped = i64::try_from(epoch_secs)
        .unwrap_or(MAX_RFC3339_EPOCH_SECS)
        .clamp(0, MAX_RFC3339_EPOCH_SECS);
    Timestamp::from_second(clamped)
        .expect("clamped epoch second is a valid timestamp")
        .to_string()
}

/// Parse a strict `YYYY-MM-DDTHH:MM:SSZ` timestamp into Unix epoch seconds.
pub fn parse_rfc3339_utc_secs(value: &str) -> Option<u64> {
    if value.len() != 20 || !value.ends_with('Z') {
        return None;
    }
    let ts: Timestamp = value.parse().ok()?;
    if ts.subsec_nanosecond() != 0 || ts.as_second() < 0 {
        return None;
    }
    (ts.to_string() == value).then_some(ts.as_second() as u64)
}

/// Serialize the strict `POST /api/notifications/device` request JSON body.
/// Contains only `event_id`, `kind`, `at`, `read`, and optional `recovered_at`.
pub fn device_post_body(snapshot: &DevicePostSnapshot) -> Vec<u8> {
    serde_json::to_vec(snapshot).unwrap_or_else(|_| b"{}".to_vec())
}

#[derive(Serialize)]
struct DeviceBookWrite<'a> {
    v: u64,
    binding_hash: &'a str,
    events: &'a [DeviceEvent],
}

#[derive(Deserialize)]
struct DeviceBookRead {
    v: u64,
    binding_hash: String,
    events: Vec<serde_json::Value>,
}

/// Per-pairing bounded book of local Windows device problem occurrences.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DevicePendingBook {
    binding_hash: String,
    events: Vec<DeviceEvent>,
}

impl DevicePendingBook {
    pub fn new(binding: &str) -> Self {
        Self {
            binding_hash: binding_hash(binding),
            events: Vec::new(),
        }
    }

    pub fn binding_hash(&self) -> &str {
        &self.binding_hash
    }

    pub fn matches_binding(&self, binding: &str) -> bool {
        !binding.is_empty() && self.binding_hash == binding_hash(binding)
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    pub fn has_pending(&self) -> bool {
        self.events.iter().any(|event| event.pending_sync)
    }

    pub fn events(&self) -> &[DeviceEvent] {
        &self.events
    }

    /// Unsynced entries ordered newest first for local notification Settings.
    pub fn pending_newest_first(&self) -> Vec<&DeviceEvent> {
        self.events
            .iter()
            .rev()
            .filter(|event| event.pending_sync)
            .collect()
    }

    /// Clear stale `active` flags left by a previous process and prune entries
    /// that are neither active nor awaiting sync. Keeps all unsynced entries.
    pub fn on_startup(&mut self) -> bool {
        let before = self.events.clone();
        for event in &mut self.events {
            event.active = false;
        }
        self.events.retain(|event| event.pending_sync);
        self.events != before
    }

    /// Record a new lasting problem occurrence for this pairing.
    /// Clears `active` only on prior occurrences of the same `kind`, preserving
    /// overlapping active problems of other kinds, and prunes settled entries.
    pub fn record_problem(
        &mut self,
        event_id: String,
        kind: DeviceEventKind,
        at_epoch_secs: u64,
    ) -> bool {
        if !is_valid_event_id(&event_id)
            || self.events.iter().any(|event| event.event_id == event_id)
        {
            return false;
        }
        for event in &mut self.events {
            if event.kind == kind {
                event.active = false;
            }
        }
        self.events
            .retain(|event| event.pending_sync || event.active);
        self.events.push(DeviceEvent {
            event_id,
            kind,
            at: format_rfc3339_utc_secs(at_epoch_secs),
            recovered_at: None,
            read: false,
            pending_sync: true,
            active: true,
        });
        self.enforce_cap();
        true
    }

    /// Attach `recovered_at` (clamped `>= at`) to the active occurrence of
    /// `kind`, preserving its exact `event_id` and original `at`.
    pub fn record_recovery(&mut self, kind: DeviceEventKind, recovered_epoch_secs: u64) -> bool {
        let Some(event) = self
            .events
            .iter_mut()
            .rev()
            .find(|event| event.active && event.kind == kind)
        else {
            return false;
        };
        let at_secs = parse_rfc3339_utc_secs(&event.at).unwrap_or(0);
        let clamped = recovered_epoch_secs.max(at_secs);
        event.recovered_at = Some(format_rfc3339_utc_secs(clamped));
        event.active = false;
        event.pending_sync = true;
        true
    }

    /// Mark an unsynced event as explicitly viewed in local Settings.
    /// Strict no-op when absent, already synced, or already `read == true`.
    pub fn mark_read(&mut self, event_id: &str) -> bool {
        let Some(event) = self
            .events
            .iter_mut()
            .find(|event| event.event_id == event_id && event.pending_sync)
        else {
            return false;
        };
        if event.read {
            return false;
        }
        event.read = true;
        true
    }

    /// Oldest unsynced occurrence ready to send to `POST /api/notifications/device`.
    pub fn next_pending(&self) -> Option<DevicePostSnapshot> {
        self.events
            .iter()
            .find(|event| event.pending_sync)
            .map(|event| DevicePostSnapshot {
                event_id: event.event_id.clone(),
                kind: event.kind,
                at: event.at.clone(),
                read: event.read,
                recovered_at: event.recovered_at.clone(),
            })
    }

    /// Apply the outcome of sending `sent`. Returns `true` when book state changed.
    pub fn apply_post_result(
        &mut self,
        sent: &DevicePostSnapshot,
        outcome: DevicePostOutcome,
    ) -> bool {
        let Some(index) = self
            .events
            .iter()
            .position(|event| event.event_id == sent.event_id)
        else {
            return false;
        };
        match outcome {
            DevicePostOutcome::Synced { .. } => {
                // If recovery or a local read edit landed while the POST was in
                // flight, keep the entry queued so the newer state is published.
                let mutated_in_flight = self.events[index].recovered_at != sent.recovered_at
                    || self.events[index].read != sent.read;
                if mutated_in_flight {
                    let changed = !self.events[index].pending_sync;
                    self.events[index].pending_sync = true;
                    changed
                } else if self.events[index].active {
                    let changed = self.events[index].pending_sync;
                    self.events[index].pending_sync = false;
                    changed
                } else {
                    self.events.remove(index);
                    true
                }
            }
            DevicePostOutcome::Deleted | DevicePostOutcome::PermanentDrop => {
                self.events.remove(index);
                true
            }
            DevicePostOutcome::OlderJournal | DevicePostOutcome::Retry => false,
        }
    }

    fn enforce_cap(&mut self) {
        while self.events.len() > DEVICE_PENDING_CAP {
            if let Some(pos) = self.events.iter().position(|event| !event.pending_sync) {
                self.events.remove(pos);
            } else {
                self.events.remove(0);
            }
        }
    }

    /// Serialize to the private per-pairing JSON document.
    pub fn to_json(&self) -> String {
        let doc = DeviceBookWrite {
            v: DOCUMENT_VERSION,
            binding_hash: &self.binding_hash,
            events: &self.events,
        };
        serde_json::to_string(&doc).unwrap_or_else(|_| "{}".to_owned())
    }

    /// Parse a persisted JSON document for `expected_binding`, failing closed on
    /// corrupt JSON, wrong schema version, or foreign binding hash.
    pub fn load(document: &str, expected_binding: &str) -> Result<Self, DeviceLoadError> {
        if expected_binding.is_empty() {
            return Err(DeviceLoadError::ForeignBinding);
        }
        let doc: DeviceBookRead =
            serde_json::from_str(document).map_err(|_| DeviceLoadError::Corrupt)?;
        if doc.v != DOCUMENT_VERSION {
            return Err(DeviceLoadError::Corrupt);
        }
        let expected_hash = binding_hash(expected_binding);
        if doc.binding_hash != expected_hash {
            return Err(DeviceLoadError::ForeignBinding);
        }

        let mut events = Vec::with_capacity(doc.events.len().min(DEVICE_PENDING_CAP));
        for raw in doc.events {
            let event: DeviceEvent =
                serde_json::from_value(raw).map_err(|_| DeviceLoadError::Corrupt)?;
            if !is_valid_event_id(&event.event_id) {
                return Err(DeviceLoadError::Corrupt);
            }
            let at_secs = parse_rfc3339_utc_secs(&event.at).ok_or(DeviceLoadError::Corrupt)?;
            if let Some(rec) = &event.recovered_at {
                let rec_secs = parse_rfc3339_utc_secs(rec).ok_or(DeviceLoadError::Corrupt)?;
                if rec_secs < at_secs {
                    return Err(DeviceLoadError::Corrupt);
                }
            }
            if (!event.pending_sync && !event.active)
                || events
                    .iter()
                    .any(|existing: &DeviceEvent| existing.event_id == event.event_id)
            {
                continue;
            }
            events.push(event);
        }
        let mut book = Self {
            binding_hash: expected_hash,
            events,
        };
        book.enforce_cap();
        Ok(book)
    }
}

/// Deterministic retry backoff and older-journal hold for device-history flushes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeviceFlushPolicy {
    active_scope: Option<(String, u64)>,
    older_journal_for: Option<(String, u64)>,
    consecutive_failures: u32,
    retry_not_before_secs: Option<u64>,
}

impl DeviceFlushPolicy {
    /// Reset policy whenever switching pairings, reconnecting, or unpairing.
    pub fn sync_connection(&mut self, binding_hash: &str, connection: u64) {
        if binding_hash.is_empty() {
            *self = Self::default();
            return;
        }
        let unchanged = self
            .active_scope
            .as_ref()
            .is_some_and(|(hash, conn)| hash == binding_hash && *conn == connection);
        if !unchanged {
            self.active_scope = Some((binding_hash.to_owned(), connection));
            self.older_journal_for = None;
            self.consecutive_failures = 0;
            self.retry_not_before_secs = None;
        }
    }

    /// Clear older-journal hold and backoff (e.g. on reconnect or explicit retry).
    pub fn clear_hold_and_backoff(&mut self) {
        self.older_journal_for = None;
        self.consecutive_failures = 0;
        self.retry_not_before_secs = None;
    }

    pub fn is_older_journal(&self, binding_hash: &str, connection: u64) -> bool {
        self.older_journal_for
            .as_ref()
            .is_some_and(|(held_hash, held_conn)| {
                held_hash == binding_hash && *held_conn == connection
            })
    }

    pub fn can_flush(&self, binding_hash: &str, connection: u64, now_secs: u64) -> bool {
        if binding_hash.is_empty() || self.is_older_journal(binding_hash, connection) {
            return false;
        }
        self.retry_not_before_secs
            .is_none_or(|deadline| now_secs >= deadline)
    }

    /// Remaining seconds until the next backoff retry, or `None` when not waiting.
    pub fn next_delay_secs(
        &self,
        binding_hash: &str,
        connection: u64,
        now_secs: u64,
    ) -> Option<u64> {
        if binding_hash.is_empty() || self.is_older_journal(binding_hash, connection) {
            return None;
        }
        let deadline = self.retry_not_before_secs?;
        Some(deadline.saturating_sub(now_secs))
    }

    pub fn record_success(&mut self) {
        self.older_journal_for = None;
        self.consecutive_failures = 0;
        self.retry_not_before_secs = None;
    }

    pub fn record_older_journal(&mut self, binding_hash: &str, connection: u64) {
        self.active_scope = Some((binding_hash.to_owned(), connection));
        self.older_journal_for = Some((binding_hash.to_owned(), connection));
        self.consecutive_failures = 0;
        self.retry_not_before_secs = None;
    }

    pub fn record_retryable_failure(&mut self, now_secs: u64) -> u64 {
        let index = (self.consecutive_failures as usize).min(DEVICE_BACKOFF_SECS.len() - 1);
        let delay = DEVICE_BACKOFF_SECS[index];
        self.consecutive_failures = self.consecutive_failures.saturating_add(1);
        self.retry_not_before_secs = Some(now_secs.saturating_add(delay));
        delay
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID_A: &str = "0123456789abcdef0123456789abcdef";
    const ID_B: &str = "fedcba9876543210fedcba9876543210";

    #[test]
    fn strict_wire_body_omits_absent_recovered_at_and_roundtrips_json() {
        let active_body = device_post_body(&DevicePostSnapshot {
            event_id: ID_A.to_owned(),
            kind: DeviceEventKind::WindowsPermission,
            at: "2026-12-13T10:00:00Z".to_owned(),
            read: false,
            recovered_at: None,
        });
        let parsed: serde_json::Value = serde_json::from_slice(&active_body).unwrap();
        let obj = parsed.as_object().unwrap();
        assert_eq!(obj.len(), 4);
        assert_eq!(obj["kind"], "windows_permission");
        assert!(!obj.contains_key("recovered_at"));

        let mut book = DevicePendingBook::new("binding-a");
        assert!(book.record_problem(
            ID_A.to_owned(),
            DeviceEventKind::WindowsStopped,
            1_700_000_000
        ));
        assert!(book.mark_read(ID_A));
        let json = book.to_json();
        assert!(!json.contains("binding-a"));
        assert_eq!(DevicePendingBook::load(&json, "binding-a"), Ok(book));
        assert_eq!(
            DevicePendingBook::load(&json, "binding-b"),
            Err(DeviceLoadError::ForeignBinding)
        );
        assert_eq!(
            DevicePendingBook::load(r#"{"v":2,"binding_hash":"x","events":[]}"#, "binding-a"),
            Err(DeviceLoadError::Corrupt)
        );
        // Timestamp parser rejects fractional seconds and invalid leap days, and load rejects recovered_at < at.
        assert_eq!(parse_rfc3339_utc_secs("2026-12-13T10:00:00.5Z"), None);
        assert_eq!(parse_rfc3339_utc_secs("2025-02-29T00:00:00Z"), None);
        assert!(parse_rfc3339_utc_secs("2024-02-29T00:00:00Z").is_some());
        let bad_recovery = serde_json::json!({
            "v": 1,
            "binding_hash": binding_hash("binding-a"),
            "events": [{
                "event_id": ID_A,
                "kind": "windows_offline",
                "at": "2026-12-13T10:00:10Z",
                "recovered_at": "2026-12-13T10:00:00Z",
                "read": false,
                "pending_sync": true,
                "active": false
            }]
        })
        .to_string();
        assert_eq!(
            DevicePendingBook::load(&bad_recovery, "binding-a"),
            Err(DeviceLoadError::Corrupt)
        );
    }

    #[test]
    fn overlapping_distinct_kinds_keep_independent_active_recovery() {
        let mut book = DevicePendingBook::new("binding-a");
        assert!(book.record_problem(ID_A.to_owned(), DeviceEventKind::WindowsOffline, 100));
        assert!(book.record_problem(ID_B.to_owned(), DeviceEventKind::WindowsPermission, 110));

        // Recording a newer problem of the SAME kind supersedes only that kind's active flag.
        let id_c = "11111111111111111111111111111111";
        assert!(book.record_problem(id_c.to_owned(), DeviceEventKind::WindowsOffline, 115));
        assert!(!book.events()[0].active);
        assert!(book.events()[1].active);
        assert!(book.events()[2].active);

        // Distinct kinds still recover independently.
        assert!(book.record_recovery(DeviceEventKind::WindowsOffline, 120));
        assert!(book.record_recovery(DeviceEventKind::WindowsPermission, 130));
        assert_eq!(book.events()[0].recovered_at, None);
        assert_eq!(
            book.events()[2].recovered_at.as_deref(),
            Some("1970-01-01T00:02:00Z")
        );
        assert_eq!(
            book.events()[1].recovered_at.as_deref(),
            Some("1970-01-01T00:02:10Z")
        );

        // Deleted (410) removes an active event; on_startup prunes synced active entries.
        let mut book2 = DevicePendingBook::new("binding-a");
        assert!(book2.record_problem(ID_A.to_owned(), DeviceEventKind::WindowsOffline, 100));
        let snap = book2.next_pending().unwrap();
        assert!(book2.apply_post_result(&snap, DevicePostOutcome::Deleted));
        assert!(book2.is_empty());

        assert!(book2.record_problem(ID_B.to_owned(), DeviceEventKind::WindowsStopped, 200));
        let snap_b = book2.next_pending().unwrap();
        assert!(book2.apply_post_result(
            &snap_b,
            DevicePostOutcome::Synced {
                id: ID_B.to_owned(),
            }
        ));
        assert_eq!(book2.events().len(), 1);
        assert!(book2.on_startup());
        assert!(book2.is_empty());
    }

    #[test]
    fn synced_preserves_in_flight_read_and_recovery_edits_and_permanent_drop_advances() {
        let mut book = DevicePendingBook::new("binding-a");
        assert!(book.record_problem(ID_A.to_owned(), DeviceEventKind::WindowsOffline, 100));
        assert!(book.record_problem(ID_B.to_owned(), DeviceEventKind::WindowsStopped, 110));

        // 200 OK while local mark_read flipped read=true keeps pending_sync=true.
        let sent_a = book.next_pending().unwrap();
        assert_eq!(sent_a.event_id, ID_A);
        assert!(!sent_a.read);
        assert!(book.mark_read(ID_A));
        book.apply_post_result(
            &sent_a,
            DevicePostOutcome::Synced {
                id: ID_A.to_owned(),
            },
        );
        let a_after = book.events().iter().find(|e| e.event_id == ID_A).unwrap();
        assert!(a_after.read);
        assert!(a_after.pending_sync);

        // Sending updated read=true settles the active event (kept for recovery).
        let sent_a2 = book.next_pending().unwrap();
        assert!(sent_a2.read);
        assert!(book.apply_post_result(
            &sent_a2,
            DevicePostOutcome::Synced {
                id: ID_A.to_owned(),
            },
        ));
        assert!(!book.events()[0].pending_sync);

        // PermanentDrop removes rejected B without head-of-line blocking.
        let sent_b = book.next_pending().unwrap();
        assert_eq!(sent_b.event_id, ID_B);
        assert!(book.apply_post_result(&sent_b, DevicePostOutcome::PermanentDrop));
        assert!(book.next_pending().is_none());
        assert_eq!(book.events().len(), 1);

        // Recovery after active Synced reuses original event_id and clamps >= at.
        assert!(book.record_recovery(DeviceEventKind::WindowsOffline, 50));
        let sent_rec = book.next_pending().unwrap();
        assert_eq!(sent_rec.event_id, ID_A);
        assert_eq!(sent_rec.recovered_at.as_deref(), Some(sent_rec.at.as_str()));
        assert!(book.apply_post_result(
            &sent_rec,
            DevicePostOutcome::Synced {
                id: ID_A.to_owned(),
            },
        ));
        assert!(book.is_empty());
    }

    #[test]
    fn cap_eviction_and_flush_policy_backoff_and_reconnect_hold_clearing() {
        let mut book = DevicePendingBook::new("binding-a");
        for i in 0..(DEVICE_PENDING_CAP + 3) {
            let id = format!("{i:032x}");
            assert!(book.record_problem(id, DeviceEventKind::WindowsStopped, 100 + i as u64));
        }
        assert_eq!(book.events().len(), DEVICE_PENDING_CAP);
        assert_eq!(book.events()[0].event_id, format!("{:032x}", 3));

        let hash = binding_hash("binding-a");
        let mut policy = DeviceFlushPolicy::default();
        policy.sync_connection(&hash, 1);
        assert_eq!(policy.record_retryable_failure(100), 30);
        assert!(!policy.can_flush(&hash, 1, 129));
        assert!(policy.can_flush(&hash, 1, 130));
        assert_eq!(policy.record_retryable_failure(130), 60);
        assert_eq!(policy.record_retryable_failure(190), 300);
        assert_eq!(policy.record_retryable_failure(490), 300);

        policy.record_older_journal(&hash, 1);
        assert!(policy.is_older_journal(&hash, 1));
        assert!(!policy.can_flush(&hash, 1, 10_000));

        // Reconnect clears older-journal hold and backoff.
        policy.sync_connection(&hash, 2);
        assert!(!policy.is_older_journal(&hash, 2));
        assert!(policy.can_flush(&hash, 2, 10_000));
    }
}
