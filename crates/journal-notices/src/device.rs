// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Local buffer and wire contract for Windows device-problem notification history.
//!
//! Lasting problems reported by the local observer model are kept here in a
//! bounded per-pairing book until accepted by the paired journal's
//! `POST /api/notifications/device` route, deleted by the journal (`410`),
//! or discarded when the pairing ends. The persisted document stores only a
//! hash of the pairing binding, never the raw binding.

use jiff::Timestamp;
use sha2::{Digest, Sha256};

use crate::keys::is_notice_id;

/// Maximum number of device events retained locally for one pairing.
pub const DEVICE_PENDING_CAP: usize = 16;

/// Bounded retry backoff schedule (seconds) after retryable POST failures.
pub const DEVICE_BACKOFF_SECS: [u64; 3] = [30, 60, 300];

const DOCUMENT_VERSION: u64 = 1;
/// 9999-12-31T23:59:59Z — keeps RFC 3339 timestamps strictly 4-digit years.
const MAX_RFC3339_EPOCH_SECS: i64 = 253_402_300_799;

/// Windows observer problem kinds accepted by `POST /api/notifications/device`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

    pub fn from_wire_kind(raw: &str) -> Option<Self> {
        match raw {
            "windows_permission" => Some(Self::WindowsPermission),
            "windows_stopped" => Some(Self::WindowsStopped),
            "windows_offline" => Some(Self::WindowsOffline),
            _ => None,
        }
    }
}

/// One locally recorded Windows device problem occurrence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceEvent {
    pub event_id: String,
    pub kind: DeviceEventKind,
    pub at: String,
    pub recovered_at: Option<String>,
    pub read: bool,
    pub pending_sync: bool,
    pub active: bool,
}

/// Exact payload snapshot taken before an async `POST /api/notifications/device`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DevicePostSnapshot {
    pub event_id: String,
    pub kind: DeviceEventKind,
    pub at: String,
    pub read: bool,
    pub recovered_at: Option<String>,
}

/// Disposition of a `POST /api/notifications/device` HTTP response.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DevicePostOutcome {
    Accepted { id: String },
    Deleted,
    OlderJournal,
    RetryLater,
}

/// Reason a persisted device-pending document could not be loaded for a binding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceLoadError {
    ForeignBinding,
    Corrupt,
}

/// SHA-256 hex digest of a pairing binding, used on disk instead of the raw binding.
pub fn binding_hash(binding: &str) -> String {
    let digest = Sha256::digest(binding.as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// True when `id` is exactly 32 lowercase ASCII hexadecimal characters.
pub fn is_valid_event_id(id: &str) -> bool {
    is_notice_id(id)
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
    let mut map = serde_json::Map::with_capacity(5);
    map.insert(
        "event_id".to_owned(),
        serde_json::Value::String(snapshot.event_id.clone()),
    );
    map.insert(
        "kind".to_owned(),
        serde_json::Value::String(snapshot.kind.wire_kind().to_owned()),
    );
    map.insert(
        "at".to_owned(),
        serde_json::Value::String(snapshot.at.clone()),
    );
    map.insert("read".to_owned(), serde_json::Value::Bool(snapshot.read));
    if let Some(recovered_at) = &snapshot.recovered_at {
        map.insert(
            "recovered_at".to_owned(),
            serde_json::Value::String(recovered_at.clone()),
        );
    }
    serde_json::to_vec(&serde_json::Value::Object(map)).unwrap_or_else(|_| b"{}".to_vec())
}

/// Classify a `POST /api/notifications/device` HTTP response.
pub fn classify_device_post(status: u16, body: &[u8]) -> DevicePostOutcome {
    match status {
        200 => {
            let id = serde_json::from_slice::<serde_json::Value>(body)
                .ok()
                .and_then(|value| value.as_object()?.get("id")?.as_str().map(str::to_owned))
                .filter(|id| is_valid_event_id(id));
            match id {
                Some(id) => DevicePostOutcome::Accepted { id },
                None => DevicePostOutcome::RetryLater,
            }
        }
        410 => DevicePostOutcome::Deleted,
        404 | 405 => DevicePostOutcome::OlderJournal,
        _ => DevicePostOutcome::RetryLater,
    }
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
    /// Clears `active` on any prior occurrence and prunes settled entries.
    pub fn record_problem(
        &mut self,
        event_id: String,
        kind: DeviceEventKind,
        at_epoch_secs: u64,
    ) -> bool {
        if !is_valid_event_id(&event_id) {
            return false;
        }
        if self.events.iter().any(|event| event.event_id == event_id) {
            return false;
        }
        for event in &mut self.events {
            event.active = false;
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
            DevicePostOutcome::Accepted { .. } => {
                if self.events[index].recovered_at != sent.recovered_at {
                    // Recovery landed while the initial problem POST was in flight.
                    // Keep it queued so the recovery timestamp is published next.
                    let changed = !self.events[index].pending_sync;
                    self.events[index].pending_sync = true;
                    changed
                } else if self.events[index].active {
                    // Keep the active unrecovered occurrence until it recovers or
                    // is superseded, so recovery reuses its exact event_id and at.
                    let changed = self.events[index].pending_sync;
                    self.events[index].pending_sync = false;
                    changed
                } else {
                    self.events.remove(index);
                    true
                }
            }
            DevicePostOutcome::Deleted => {
                self.events.remove(index);
                true
            }
            DevicePostOutcome::OlderJournal | DevicePostOutcome::RetryLater => false,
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
        let items: Vec<serde_json::Value> = self
            .events
            .iter()
            .map(|event| {
                let mut map = serde_json::Map::with_capacity(7);
                map.insert(
                    "event_id".to_owned(),
                    serde_json::Value::String(event.event_id.clone()),
                );
                map.insert(
                    "kind".to_owned(),
                    serde_json::Value::String(event.kind.wire_kind().to_owned()),
                );
                map.insert("at".to_owned(), serde_json::Value::String(event.at.clone()));
                if let Some(recovered_at) = &event.recovered_at {
                    map.insert(
                        "recovered_at".to_owned(),
                        serde_json::Value::String(recovered_at.clone()),
                    );
                }
                map.insert("read".to_owned(), serde_json::Value::Bool(event.read));
                map.insert(
                    "pending_sync".to_owned(),
                    serde_json::Value::Bool(event.pending_sync),
                );
                map.insert("active".to_owned(), serde_json::Value::Bool(event.active));
                serde_json::Value::Object(map)
            })
            .collect();
        let mut root = serde_json::Map::with_capacity(3);
        root.insert(
            "v".to_owned(),
            serde_json::Value::Number(DOCUMENT_VERSION.into()),
        );
        root.insert(
            "binding_hash".to_owned(),
            serde_json::Value::String(self.binding_hash.clone()),
        );
        root.insert("events".to_owned(), serde_json::Value::Array(items));
        serde_json::to_string(&serde_json::Value::Object(root)).unwrap_or_else(|_| "{}".to_owned())
    }

    /// Parse a persisted JSON document for `expected_binding`, failing closed on
    /// corrupt JSON, wrong schema version, or foreign binding hash.
    pub fn load(document: &str, expected_binding: &str) -> Result<Self, DeviceLoadError> {
        if expected_binding.is_empty() {
            return Err(DeviceLoadError::ForeignBinding);
        }
        let value: serde_json::Value =
            serde_json::from_str(document).map_err(|_| DeviceLoadError::Corrupt)?;
        let obj = value.as_object().ok_or(DeviceLoadError::Corrupt)?;
        if obj.get("v").and_then(serde_json::Value::as_u64) != Some(DOCUMENT_VERSION) {
            return Err(DeviceLoadError::Corrupt);
        }
        let stored_hash = obj
            .get("binding_hash")
            .and_then(serde_json::Value::as_str)
            .ok_or(DeviceLoadError::Corrupt)?;
        let expected_hash = binding_hash(expected_binding);
        if stored_hash != expected_hash {
            return Err(DeviceLoadError::ForeignBinding);
        }
        let raw_events = obj
            .get("events")
            .and_then(serde_json::Value::as_array)
            .ok_or(DeviceLoadError::Corrupt)?;

        let mut events = Vec::with_capacity(raw_events.len().min(DEVICE_PENDING_CAP));
        for entry in raw_events {
            let item = entry.as_object().ok_or(DeviceLoadError::Corrupt)?;
            let event_id = item
                .get("event_id")
                .and_then(serde_json::Value::as_str)
                .filter(|id| is_valid_event_id(id))
                .ok_or(DeviceLoadError::Corrupt)?;
            let kind = item
                .get("kind")
                .and_then(serde_json::Value::as_str)
                .and_then(DeviceEventKind::from_wire_kind)
                .ok_or(DeviceLoadError::Corrupt)?;
            let at = item
                .get("at")
                .and_then(serde_json::Value::as_str)
                .ok_or(DeviceLoadError::Corrupt)?;
            let at_secs = parse_rfc3339_utc_secs(at).ok_or(DeviceLoadError::Corrupt)?;
            let recovered_at = match item.get("recovered_at") {
                None | Some(serde_json::Value::Null) => None,
                Some(serde_json::Value::String(raw)) => {
                    let rec_secs = parse_rfc3339_utc_secs(raw).ok_or(DeviceLoadError::Corrupt)?;
                    if rec_secs < at_secs {
                        return Err(DeviceLoadError::Corrupt);
                    }
                    Some(raw.clone())
                }
                Some(_) => return Err(DeviceLoadError::Corrupt),
            };
            let read = item
                .get("read")
                .and_then(serde_json::Value::as_bool)
                .ok_or(DeviceLoadError::Corrupt)?;
            let pending_sync = item
                .get("pending_sync")
                .and_then(serde_json::Value::as_bool)
                .ok_or(DeviceLoadError::Corrupt)?;
            let active = item
                .get("active")
                .and_then(serde_json::Value::as_bool)
                .ok_or(DeviceLoadError::Corrupt)?;

            if (!pending_sync && !active)
                || events
                    .iter()
                    .any(|existing: &DeviceEvent| existing.event_id == event_id)
            {
                continue;
            }
            events.push(DeviceEvent {
                event_id: event_id.to_owned(),
                kind,
                at: at.to_owned(),
                recovered_at,
                read,
                pending_sync,
                active,
            });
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
    fn kinds_and_strict_wire_body_omit_recovered_at_when_absent_and_forbid_extra_fields() {
        for (kind, wire) in [
            (DeviceEventKind::WindowsPermission, "windows_permission"),
            (DeviceEventKind::WindowsStopped, "windows_stopped"),
            (DeviceEventKind::WindowsOffline, "windows_offline"),
        ] {
            assert_eq!(kind.wire_kind(), wire);
            assert_eq!(DeviceEventKind::from_wire_kind(wire), Some(kind));
        }
        assert_eq!(DeviceEventKind::from_wire_kind("unknown"), None);

        let active_body = device_post_body(&DevicePostSnapshot {
            event_id: ID_A.to_owned(),
            kind: DeviceEventKind::WindowsPermission,
            at: "2026-12-13T18:30:05Z".to_owned(),
            read: false,
            recovered_at: None,
        });
        let parsed: serde_json::Value = serde_json::from_slice(&active_body).unwrap();
        let obj = parsed.as_object().unwrap();
        assert_eq!(obj.len(), 4);
        assert_eq!(obj["event_id"], ID_A);
        assert_eq!(obj["kind"], "windows_permission");
        assert_eq!(obj["at"], "2026-12-13T18:30:05Z");
        assert_eq!(obj["read"], false);
        assert!(!obj.contains_key("recovered_at"));

        let recovered_body = device_post_body(&DevicePostSnapshot {
            event_id: ID_A.to_owned(),
            kind: DeviceEventKind::WindowsOffline,
            at: "2026-12-13T18:30:05Z".to_owned(),
            read: true,
            recovered_at: Some("2026-12-13T19:05:00Z".to_owned()),
        });
        let parsed: serde_json::Value = serde_json::from_slice(&recovered_body).unwrap();
        let obj = parsed.as_object().unwrap();
        assert_eq!(obj.len(), 5);
        assert_eq!(obj["recovered_at"], "2026-12-13T19:05:00Z");
        assert_eq!(obj["read"], true);
    }

    #[test]
    fn rfc3339_utc_formatting_handles_epoch_leap_days_and_clamping() {
        assert_eq!(format_rfc3339_utc_secs(0), "1970-01-01T00:00:00Z");
        // 2024-02-29T23:59:59Z
        assert_eq!(
            format_rfc3339_utc_secs(1_709_251_199),
            "2024-02-29T23:59:59Z"
        );
        // 2024-03-01T00:00:00Z
        assert_eq!(
            format_rfc3339_utc_secs(1_709_251_200),
            "2024-03-01T00:00:00Z"
        );
        // 2000-02-29T12:34:56Z (400-year leap year)
        let y2k_leap = parse_rfc3339_utc_secs("2000-02-29T12:34:56Z").unwrap();
        assert_eq!(format_rfc3339_utc_secs(y2k_leap), "2000-02-29T12:34:56Z");
        assert_eq!(parse_rfc3339_utc_secs("2100-02-29T00:00:00Z"), None);
        assert_eq!(parse_rfc3339_utc_secs("2026-12-13T12:00:00.5Z"), None);

        // Recovery timestamp earlier than `at` (clock step back) is clamped to `at`.
        let mut book = DevicePendingBook::new("binding-a");
        assert!(book.record_problem(
            ID_A.to_owned(),
            DeviceEventKind::WindowsOffline,
            1_709_251_200
        ));
        assert!(book.record_recovery(DeviceEventKind::WindowsOffline, 1_709_251_100));
        let snap = book.next_pending().unwrap();
        assert_eq!(snap.at, "2024-03-01T00:00:00Z");
        assert_eq!(snap.recovered_at.as_deref(), Some("2024-03-01T00:00:00Z"));
    }

    #[test]
    fn recovery_before_first_sync_coalesces_into_one_combined_post() {
        let mut book = DevicePendingBook::new("binding-a");
        assert!(book.record_problem(
            ID_A.to_owned(),
            DeviceEventKind::WindowsOffline,
            1_700_000_000
        ));
        assert!(book.record_recovery(DeviceEventKind::WindowsOffline, 1_700_001_800));
        let snap = book.next_pending().unwrap();
        assert_eq!(snap.event_id, ID_A);
        assert_eq!(snap.at, format_rfc3339_utc_secs(1_700_000_000));
        assert_eq!(
            snap.recovered_at.as_deref(),
            Some(format_rfc3339_utc_secs(1_700_001_800).as_str())
        );
        assert!(book.apply_post_result(
            &snap,
            DevicePostOutcome::Accepted {
                id: ID_A.to_owned()
            }
        ));
        assert!(book.is_empty());
        assert!(book.next_pending().is_none());
    }

    #[test]
    fn recovery_after_first_sync_reuses_event_id_and_original_at() {
        let mut book = DevicePendingBook::new("binding-a");
        assert!(book.record_problem(
            ID_A.to_owned(),
            DeviceEventKind::WindowsStopped,
            1_700_000_000
        ));
        let first = book.next_pending().unwrap();
        assert!(first.recovered_at.is_none());
        assert!(book.apply_post_result(
            &first,
            DevicePostOutcome::Accepted {
                id: ID_A.to_owned()
            }
        ));
        assert!(!book.has_pending());
        assert_eq!(book.events().len(), 1);

        assert!(book.record_recovery(DeviceEventKind::WindowsStopped, 1_700_000_600));
        let second = book.next_pending().unwrap();
        assert_eq!(second.event_id, ID_A);
        assert_eq!(second.at, first.at);
        assert_eq!(
            second.recovered_at.as_deref(),
            Some(format_rfc3339_utc_secs(1_700_000_600).as_str())
        );
        assert!(book.apply_post_result(
            &second,
            DevicePostOutcome::Accepted {
                id: ID_A.to_owned()
            }
        ));
        assert!(book.is_empty());
    }

    #[test]
    fn mid_flight_recovery_keeps_pending_sync_for_follow_up_post() {
        let mut book = DevicePendingBook::new("binding-a");
        assert!(book.record_problem(
            ID_A.to_owned(),
            DeviceEventKind::WindowsPermission,
            1_700_000_000
        ));
        let in_flight = book.next_pending().unwrap();
        assert!(book.record_recovery(DeviceEventKind::WindowsPermission, 1_700_000_030));
        // Initial unrecovered POST now returns 200 OK.
        let _ = book.apply_post_result(
            &in_flight,
            DevicePostOutcome::Accepted {
                id: ID_A.to_owned(),
            },
        );
        let follow_up = book.next_pending().expect("recovery must remain queued");
        assert_eq!(follow_up.event_id, ID_A);
        assert_eq!(follow_up.at, in_flight.at);
        assert_eq!(
            follow_up.recovered_at.as_deref(),
            Some(format_rfc3339_utc_secs(1_700_000_030).as_str())
        );
        assert!(book.apply_post_result(
            &follow_up,
            DevicePostOutcome::Accepted {
                id: ID_A.to_owned(),
            }
        ));
        assert!(book.is_empty());
    }

    #[test]
    fn new_problem_clears_active_on_prior_entries_so_later_recovery_binds_only_to_latest() {
        let mut book = DevicePendingBook::new("binding-a");
        assert!(book.record_problem(
            ID_A.to_owned(),
            DeviceEventKind::WindowsPermission,
            1_700_000_000
        ));
        assert!(book.record_problem(
            ID_B.to_owned(),
            DeviceEventKind::WindowsPermission,
            1_700_000_050
        ));
        assert!(book.record_recovery(DeviceEventKind::WindowsPermission, 1_700_000_100));
        assert_eq!(book.events()[0].event_id, ID_A);
        assert!(book.events()[0].recovered_at.is_none());
        assert_eq!(book.events()[1].event_id, ID_B);
        assert!(book.events()[1].recovered_at.is_some());
    }

    #[test]
    fn explicit_mark_read_is_idempotent_and_persists_before_publication() {
        let mut book = DevicePendingBook::new("binding-a");
        assert!(book.record_problem(
            ID_A.to_owned(),
            DeviceEventKind::WindowsOffline,
            1_700_000_000
        ));
        assert!(!book.next_pending().unwrap().read);
        assert!(book.mark_read(ID_A));
        assert!(!book.mark_read(ID_A), "second mark_read must be a no-op");
        assert!(!book.mark_read(ID_B), "unknown event_id must be a no-op");
        assert!(book.next_pending().unwrap().read);
    }

    #[test]
    fn post_status_classification_covers_200_410_404_405_3xx_and_malformed_bodies() {
        assert_eq!(
            classify_device_post(200, format!(r#"{{"id":"{ID_A}"}}"#).as_bytes()),
            DevicePostOutcome::Accepted {
                id: ID_A.to_owned()
            }
        );
        for bad_200 in [
            b"".as_slice(),
            b"{}".as_slice(),
            b"[]".as_slice(),
            br#"{"id":"not-hex"}"#.as_slice(),
            br#"{"id":"0123456789ABCDEF0123456789ABCDEF"}"#.as_slice(),
            b"not json".as_slice(),
        ] {
            assert_eq!(
                classify_device_post(200, bad_200),
                DevicePostOutcome::RetryLater
            );
        }
        assert_eq!(classify_device_post(410, b""), DevicePostOutcome::Deleted);
        assert_eq!(
            classify_device_post(404, b""),
            DevicePostOutcome::OlderJournal
        );
        assert_eq!(
            classify_device_post(405, b""),
            DevicePostOutcome::OlderJournal
        );
        for retryable in [301, 302, 307, 400, 401, 403, 422, 423, 429, 500, 502, 503] {
            assert_eq!(
                classify_device_post(retryable, b""),
                DevicePostOutcome::RetryLater,
                "status {retryable}"
            );
        }
    }

    #[test]
    fn gone_410_removes_entry_from_both_pending_and_active() {
        let mut book = DevicePendingBook::new("binding-a");
        assert!(book.record_problem(
            ID_A.to_owned(),
            DeviceEventKind::WindowsStopped,
            1_700_000_000
        ));
        let snap = book.next_pending().unwrap();
        assert!(book.apply_post_result(&snap, DevicePostOutcome::Deleted));
        assert!(book.is_empty());
        assert!(!book.record_recovery(DeviceEventKind::WindowsStopped, 1_700_000_200));
    }

    #[test]
    fn serialization_hashes_binding_rejects_foreign_or_corrupt_and_prunes_stale_active_on_startup()
    {
        let raw_binding = "raw-secret-pairing-binding-value";
        let mut book = DevicePendingBook::new(raw_binding);
        assert!(book.record_problem(
            ID_A.to_owned(),
            DeviceEventKind::WindowsStopped,
            1_700_000_000
        ));
        let snap = book.next_pending().unwrap();
        assert!(book.apply_post_result(
            &snap,
            DevicePostOutcome::Accepted {
                id: ID_A.to_owned()
            }
        ));
        assert!(book.record_problem(
            ID_B.to_owned(),
            DeviceEventKind::WindowsOffline,
            1_700_000_100
        ));

        let json = book.to_json();
        assert!(!json.contains(raw_binding));
        assert!(!json.contains("client_cert_sha256"));

        assert_eq!(
            DevicePendingBook::load(&json, "other-binding"),
            Err(DeviceLoadError::ForeignBinding)
        );
        for corrupt in [
            "",
            "{",
            r#"{"v":2}"#,
            r#"{"v":1,"binding_hash":"bad","events":[]}"#,
        ] {
            assert!(DevicePendingBook::load(corrupt, raw_binding).is_err());
        }

        let mut loaded = DevicePendingBook::load(&json, raw_binding).unwrap();
        assert!(loaded.on_startup());
        // Already-synced active entry ID_A was pruned on startup; unsynced ID_B survived.
        assert_eq!(loaded.events().len(), 1);
        assert_eq!(loaded.events()[0].event_id, ID_B);
        assert!(loaded.events()[0].pending_sync);
        assert!(!loaded.events()[0].active);
    }

    #[test]
    fn bounded_cap_evicts_oldest_non_pending_first_then_oldest_pending() {
        let mut book = DevicePendingBook::new("binding-a");
        for index in 0..20u32 {
            let id = format!("{index:032x}");
            assert!(book.record_problem(
                id,
                DeviceEventKind::WindowsOffline,
                1_700_000_000 + u64::from(index)
            ));
        }
        assert_eq!(book.events().len(), DEVICE_PENDING_CAP);
        assert_eq!(book.events()[0].event_id, format!("{:032x}", 4u32));
        assert_eq!(
            book.pending_newest_first()[0].event_id,
            format!("{:032x}", 19u32)
        );
    }

    #[test]
    fn flush_policy_holds_older_journal_until_reconnect_or_retry_and_caps_backoff() {
        let mut policy = DeviceFlushPolicy::default();
        let bhash = binding_hash("binding-a");
        assert!(policy.can_flush(&bhash, 1, 100));

        policy.record_older_journal(&bhash, 1);
        assert!(policy.is_older_journal(&bhash, 1));
        assert!(!policy.can_flush(&bhash, 1, 500));
        assert_eq!(policy.next_delay_secs(&bhash, 1, 500), None);

        // Same connection stays held; new connection clears the hold.
        policy.sync_connection(&bhash, 1);
        assert!(!policy.can_flush(&bhash, 1, 500));
        policy.sync_connection(&bhash, 2);
        assert!(!policy.is_older_journal(&bhash, 2));
        assert!(policy.can_flush(&bhash, 2, 500));

        // Explicit retry clears an active hold on the same connection.
        policy.record_older_journal(&bhash, 2);
        policy.clear_hold_and_backoff();
        assert!(policy.can_flush(&bhash, 2, 500));

        // Backoff steps 30 -> 60 -> 300 -> 300.
        assert_eq!(policy.record_retryable_failure(1000), 30);
        assert!(!policy.can_flush(&bhash, 2, 1029));
        assert_eq!(policy.next_delay_secs(&bhash, 2, 1010), Some(20));
        assert!(policy.can_flush(&bhash, 2, 1030));
        assert_eq!(policy.record_retryable_failure(1030), 60);
        assert_eq!(policy.record_retryable_failure(1090), 300);
        assert_eq!(policy.record_retryable_failure(1390), 300);
        // Reconnecting (connection increment) clears active retry backoff immediately.
        policy.sync_connection(&bhash, 3);
        assert!(policy.can_flush(&bhash, 3, 1390));
        assert_eq!(policy.next_delay_secs(&bhash, 3, 1390), None);
        assert_eq!(policy.record_retryable_failure(1390), 30);

        // Switching bindings clears active retry backoff immediately.
        let bhash_b = binding_hash("binding-b");
        policy.sync_connection(&bhash_b, 3);
        assert!(policy.can_flush(&bhash_b, 3, 1390));
        assert_eq!(policy.next_delay_secs(&bhash_b, 3, 1390), None);

        policy.record_success();
        assert!(policy.can_flush(&bhash_b, 3, 1390));
        assert_eq!(policy.next_delay_secs(&bhash_b, 3, 1390), None);
    }
}
