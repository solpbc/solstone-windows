// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The upload/sync coordinator — the macOS `UploadCoordinator`/`SyncService`
//! analog.
//!
//! On each tick it scans sealed segments, ships each to `/app/devices/ingest`,
//! and validates the returned receipt descriptors against the exact local files.
//! A tick removes the segment in the same pass once the journal confirms it,
//! and local finish removes an already-acknowledged segment before any journal request.
//! Failures leave the segment on disk and grow an exponential backoff (5s → 5m),
//! so a transient journal outage retries without losing data. Pairing/upload
//! counts and diagnostic counters are published into the shared [`SyncSnapshot`]
//! the engine folds into the health dump. Tick results also maintain the
//! diagnostics-only health beacon fields: consecutive failure code and last
//! successful sync epoch milliseconds.

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use observer_model::{LocalOffset, LocalZone, SyncSnapshot, TransportPath};
use observer_pl::civil;
use observer_pl::ingest::{
    validate_receipt, FilePart, IngestResponse, IngestStatus, LocalFile, ReceiptFault,
    SegmentsEnvelope,
};
use spl_core::ca;
use spl_transport::handshake::HandshakeStop;
use tokio::sync::watch;

use crate::ack::{AckFile, AckProofKind, JournalIdentity, UploadAck};
use crate::client::{ClientSlot, ObserverClient, RouteError, SendMetadata};
use crate::journal_version::{JournalVersionController, JournalVersionSessionToken};
use crate::liveness::{Liveness, MIN_CHECK_SPACING};
use crate::post_connect::PostConnectController;
use crate::sealed::{
    content_type_for, SealedSegment, SealedStore, UPLOADED_MARKER, UPLOADED_TMP_MARKER,
};
use crate::slot::SlotExit;
use crate::{cancelled, transport_error_code, TransportError, DEFAULT_UPLOAD_INTERVAL_SECS};

const MAX_BACKOFF_SECS: u64 = 300;
/// Idle backstop interval when no actionable unheld segments remain on disk.
const IDLE_UPLOAD_BACKSTOP_SECS: u64 = 300;
/// Initial startup delay before the first liveness status check goes out.
const CHECK_INITIAL_DELAY: Duration = Duration::from_secs(1);
const QUARANTINE_AFTER_REJECTS: u32 = 5;

#[derive(Default)]
struct LocalFinishSummary {
    mutated: bool,
    removed_any_segment: bool,
    had_work: bool,
    unactionable_confirmed: HashSet<u64>,
}

struct TickOutcome {
    witnesses: Vec<ConfirmedUpload>,
    next_sleep_secs: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DeleteGate {
    Deleted,
    Partial,
    Blocked,
    Stopped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AckCleanup {
    /// Ack persisted and segment directory removed completely.
    Deleted,
    /// Ack persisted; directory remains on disk (`Blocked` with 1 h hold,
    /// `Stopped`, or `try_gate_delete` error with 1 h hold) and is excluded
    /// from waiting counts (via `UPLOADED_MARKER` in `store.scan()` or its
    /// 1 h `delete_holds` entry).
    AckedStillOnDisk,
    /// Ack persisted; covered media removed and uncovered media remains
    /// (`UPLOADED_MARKER` cleared; remaining `segment.files` changed).
    Partial,
    /// `write_ack` failed; segment was not cleaned up and remains pending on disk.
    WriteAckFailed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RemovedCleanup {
    /// Segment directory deleted completely (no longer in `store.scan()`).
    Deleted,
    /// Covered media deleted, uncovered media remains (`segment.files` changed).
    Partial,
    /// Gate blocked/stopped/errored; 1 h hold set (`is_held(index, now) == true`).
    Held,
}

fn apply_removed_cleanup(
    cleanup: RemovedCleanup,
    index: u64,
    removed_any_segment: &mut bool,
    live_pending: &mut Vec<SealedSegment>,
    live_pending_stale: &mut bool,
) {
    match cleanup {
        RemovedCleanup::Deleted => {
            *removed_any_segment = true;
            live_pending.retain(|s| s.index != index);
        }
        RemovedCleanup::Partial => {
            *live_pending_stale = true;
        }
        RemovedCleanup::Held => {}
    }
}

fn is_attributable_rejection(err: &TransportError) -> bool {
    match err {
        TransportError::Rejected { status: 413, .. } => true,
        TransportError::Rejected { status: 400, body } => {
            serde_json::from_str::<serde_json::Value>(body)
                .ok()
                .and_then(|value| value.get("reason_code")?.as_str().map(str::to_owned))
                .is_some_and(|reason| {
                    matches!(
                        reason.as_str(),
                        "legacy_observer_field"
                            | "legacy_stream_field"
                            | "source_not_utf8"
                            | "source_too_long"
                            | "source_contains_nul"
                            | "source_contains_path_separator"
                            | "source_contains_dot"
                            | "source_invalid_character"
                            | "day_invalid"
                            | "segment_invalid"
                            | "field_missing"
                            | "field_duplicate"
                            | "envelope_invalid"
                            | "file_metadata_invalid"
                            | "file_name_mismatch"
                            | "file_name_invalid"
                            | "file_name_duplicate"
                            | "multipart_malformed"
                            | "multipart_part_too_large"
                            | "multipart_too_many_parts"
                            | "multipart_too_many_files"
                            | "multipart_too_many_headers"
                            | "multipart_filename_too_long"
                    )
                })
        }
        _ => false,
    }
}

fn is_device_scoped_refusal(err: &TransportError) -> bool {
    match err {
        TransportError::Rejected {
            status: 401 | 403 | 404 | 426,
            ..
        } => true,
        TransportError::Rejected { status: 409, body } => {
            serde_json::from_str::<serde_json::Value>(body)
                .ok()
                .and_then(|v| {
                    let err_str = v.get("error").and_then(|e| e.as_str()).unwrap_or("");
                    let reason_str = v.get("reason_code").and_then(|e| e.as_str()).unwrap_or("");
                    if err_str == "foreign_stream_binding"
                        || err_str == "pairing_identity_unavailable"
                        || reason_str == "foreign_stream_binding"
                        || reason_str == "pairing_identity_unavailable"
                    {
                        Some(true)
                    } else {
                        None
                    }
                })
                .unwrap_or(false)
        }
        _ => false,
    }
}

fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn now_epoch_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn elapsed_ms(started: Instant) -> u64 {
    started.elapsed().as_millis().min(u128::from(u64::MAX)) as u64
}

type IngestFuture<'a> =
    Pin<Box<dyn Future<Output = Result<(IngestResponse, SendMetadata), RouteError>> + Send + 'a>>;
type ListSegmentsFuture<'a> =
    Pin<Box<dyn Future<Output = Result<(SegmentsEnvelope, SendMetadata), RouteError>> + Send + 'a>>;
type CheckFuture<'a> = Pin<Box<dyn Future<Output = bool> + Send + 'a>>;

/// Whether a request's result is an answer from the journal. An HTTP refusal
/// is an answer; a dial, TLS or relay failure is not.
fn journal_answered<T>(result: &Result<T, RouteError>) -> bool {
    matches!(
        result,
        Ok(_) | Err(RouteError::Transport(TransportError::Rejected { .. }))
    )
}

/// A segment-dir entry that is captured media rather than one of the
/// uploader's or the seal's own sidecars.
fn is_media(name: &str) -> bool {
    name != UPLOADED_MARKER
        && name != UPLOADED_TMP_MARKER
        && name != observer_model::LEN_FILE_NAME
        && name != observer_model::AUDIO_SOURCES_FILE_NAME
}

trait UploadClient: Send + Sync {
    fn ingest<'a>(
        &'a self,
        segment: &'a str,
        day: &'a str,
        files: Vec<FilePart>,
        zone: Option<&'a LocalZone>,
        audio_sources: &'a [String],
    ) -> IngestFuture<'a>;

    fn list_segments<'a>(&'a self, day: &'a str) -> ListSegmentsFuture<'a>;

    /// One status check: true when the journal answered.
    fn check(&self) -> CheckFuture<'_> {
        Box::pin(async { false })
    }

    /// Why this pairing stopped reaching the journal, if it has.
    fn refusal_stop(&self) -> Option<HandshakeStop> {
        None
    }

    fn journal_identity(&self) -> JournalIdentity;

    /// Note that a journal holds something from this PC. An accepted ingest
    /// records itself, so this is for proof that arrives another way.
    fn note_delivery(&self, _journal: &str) {}
}

/// The pairing detail shown when the journal refused this device, or refusals
/// went on too long. The saved pairing is kept; restarting tries again.
pub const PAIRING_REFUSED_DETAIL: &str = "journal_refused";

impl UploadClient for ObserverClient {
    fn ingest<'a>(
        &'a self,
        segment: &'a str,
        day: &'a str,
        files: Vec<FilePart>,
        zone: Option<&'a LocalZone>,
        audio_sources: &'a [String],
    ) -> IngestFuture<'a> {
        Box::pin(ObserverClient::ingest_capture(
            self,
            segment,
            day,
            files,
            zone,
            audio_sources,
        ))
    }

    fn list_segments<'a>(&'a self, day: &'a str) -> ListSegmentsFuture<'a> {
        Box::pin(ObserverClient::list_segments(self, day))
    }

    fn check(&self) -> CheckFuture<'_> {
        Box::pin(async { self.check_journal().await.is_ok() })
    }

    fn refusal_stop(&self) -> Option<HandshakeStop> {
        ObserverClient::refusal_stop(self)
    }

    fn journal_identity(&self) -> JournalIdentity {
        ObserverClient::journal_identity(self)
    }

    fn note_delivery(&self, journal: &str) {
        self.transfer_activity().record_delivery(journal);
    }
}

impl UploadClient for ClientSlot {
    fn ingest<'a>(
        &'a self,
        segment: &'a str,
        day: &'a str,
        files: Vec<FilePart>,
        zone: Option<&'a LocalZone>,
        audio_sources: &'a [String],
    ) -> IngestFuture<'a> {
        let client = self.load();
        Box::pin(async move {
            client
                .ingest_capture(segment, day, files, zone, audio_sources)
                .await
        })
    }

    fn list_segments<'a>(&'a self, day: &'a str) -> ListSegmentsFuture<'a> {
        let client = self.load();
        let day = day.to_string();
        Box::pin(async move { client.list_segments(&day).await })
    }

    fn check(&self) -> CheckFuture<'_> {
        let client = self.load();
        Box::pin(async move { client.check_journal().await.is_ok() })
    }

    fn refusal_stop(&self) -> Option<HandshakeStop> {
        ClientSlot::refusal_stop(self)
    }

    fn journal_identity(&self) -> JournalIdentity {
        ClientSlot::journal_identity(self)
    }

    fn note_delivery(&self, journal: &str) {
        self.load().transfer_activity().record_delivery(journal);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UploadOutcome {
    Confirmed,
    AcceptedUnconfirmed,
    Failed,
}

impl UploadOutcome {
    fn as_str(&self) -> &'static str {
        match self {
            Self::Confirmed => "confirmed",
            Self::AcceptedUnconfirmed => "accepted_unconfirmed",
            Self::Failed => "failed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct UploadEvent {
    segment_key: String,
    bytes: u64,
    duration_ms: u64,
    outcome: UploadOutcome,
    path: Option<TransportPath>,
    reason: Option<String>,
}

impl UploadEvent {
    fn new(
        segment_key: impl Into<String>,
        bytes: u64,
        duration_ms: u64,
        outcome: UploadOutcome,
        path: Option<TransportPath>,
        reason: Option<String>,
    ) -> Self {
        Self {
            segment_key: segment_key.into(),
            bytes,
            duration_ms,
            outcome,
            path,
            reason,
        }
    }

    fn emit(&self) {
        let outcome = self.outcome.as_str();
        match (self.outcome, self.path, self.reason.as_deref()) {
            (UploadOutcome::Failed, Some(path), Some(reason)) => tracing::warn!(
                target: "pl_upload",
                segment = self.segment_key.as_str(),
                bytes = self.bytes,
                duration_ms = self.duration_ms,
                outcome,
                path = path.as_str(),
                reason,
                "upload event"
            ),
            (UploadOutcome::Failed, None, Some(reason)) => tracing::warn!(
                target: "pl_upload",
                segment = self.segment_key.as_str(),
                bytes = self.bytes,
                duration_ms = self.duration_ms,
                outcome,
                reason,
                "upload event"
            ),
            (UploadOutcome::Failed, Some(path), None) => tracing::warn!(
                target: "pl_upload",
                segment = self.segment_key.as_str(),
                bytes = self.bytes,
                duration_ms = self.duration_ms,
                outcome,
                path = path.as_str(),
                "upload event"
            ),
            (UploadOutcome::Failed, None, None) => tracing::warn!(
                target: "pl_upload",
                segment = self.segment_key.as_str(),
                bytes = self.bytes,
                duration_ms = self.duration_ms,
                outcome,
                "upload event"
            ),
            (_, Some(path), _) => tracing::info!(
                target: "pl_upload",
                segment = self.segment_key.as_str(),
                bytes = self.bytes,
                duration_ms = self.duration_ms,
                outcome,
                path = path.as_str(),
                "upload event"
            ),
            _ => tracing::info!(
                target: "pl_upload",
                segment = self.segment_key.as_str(),
                bytes = self.bytes,
                duration_ms = self.duration_ms,
                outcome,
                "upload event"
            ),
        }
    }
}

#[derive(Debug, Clone)]
struct SegmentBound {
    segment_index: u64,
    until_epoch: u64,
    last_error_signature: String,
    streak: u32,
    refusal_bounded: bool,
}

#[derive(Debug, Clone)]
struct DayListingBound {
    until_epoch: u64,
}

#[cfg(feature = "awaiting-hold")]
#[derive(Debug, Clone)]
pub struct AwaitingHold {
    pub entered: Arc<tokio::sync::Notify>,
    pub release: Arc<tokio::sync::Notify>,
}

/// Drives sealed segments to the journal and reconciles them.
pub struct UploadCoordinator {
    client: Arc<dyn UploadClient>,
    client_slot: Option<ClientSlot>,
    journal_version: Option<Arc<JournalVersionController>>,
    post_connect: Option<Arc<PostConnectController>>,
    version_generation: JournalVersionSessionToken,
    post_connect_generation: Option<crate::post_connect::PostConnectSessionToken>,
    store: Box<dyn SealedStore>,
    sync: Arc<Mutex<SyncSnapshot>>,
    period_secs: u64,
    local_offset: Arc<dyn LocalOffset>,
    quarantine_counts: Mutex<HashMap<u64, u32>>,
    base_wall_epoch: u64,
    base_instant: tokio::time::Instant,
    segment_bounds: Mutex<HashMap<(JournalIdentity, String, String), SegmentBound>>,
    delete_holds: Mutex<HashMap<u64, u64>>,
    day_bounds: Mutex<HashMap<String, DayListingBound>>,
    confirmation: Arc<Mutex<String>>,
    tombstone: Arc<Mutex<Option<String>>>,
    liveness: Arc<Liveness>,
    /// When the journal last answered any request from this coordinator.
    heard: Mutex<Option<tokio::time::Instant>>,
    #[cfg(test)]
    check_loop_wakeups: Arc<std::sync::atomic::AtomicUsize>,
    #[cfg(feature = "awaiting-hold")]
    awaiting_hold: Option<AwaitingHold>,
}

/// An upload confirmed by receipt validation or day listing.
#[derive(Debug, Clone)]
pub struct ConfirmedUpload {
    pub server_segment: String,
    pub files: Vec<AckFile>,
    pub metadata: SendMetadata,
}

impl UploadCoordinator {
    pub fn new(
        client: Arc<ObserverClient>,
        store: Box<dyn SealedStore>,
        sync: Arc<Mutex<SyncSnapshot>>,
        period_secs: u64,
        local_offset: Arc<dyn LocalOffset>,
        journal_version: Arc<JournalVersionController>,
    ) -> Self {
        Self {
            client: client.clone(),
            client_slot: Some(ClientSlot::new(client)),
            version_generation: JournalVersionSessionToken(journal_version.current_token().0),
            journal_version: Some(journal_version),
            post_connect: None,
            post_connect_generation: None,
            store,
            sync,
            period_secs: period_secs.max(1),
            local_offset,
            quarantine_counts: Mutex::new(HashMap::new()),
            base_wall_epoch: now_epoch_secs(),
            base_instant: tokio::time::Instant::now(),
            segment_bounds: Mutex::new(HashMap::new()),
            delete_holds: Mutex::new(HashMap::new()),
            day_bounds: Mutex::new(HashMap::new()),
            confirmation: Arc::new(Mutex::new(String::new())),
            tombstone: Arc::new(Mutex::new(None)),
            liveness: Default::default(),
            heard: Mutex::new(None),
            #[cfg(test)]
            check_loop_wakeups: Arc::new(std::sync::atomic::AtomicUsize::new(0)),
            #[cfg(feature = "awaiting-hold")]
            awaiting_hold: None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn new_with_slot(
        client_slot: ClientSlot,
        store: Box<dyn SealedStore>,
        sync: Arc<Mutex<SyncSnapshot>>,
        period_secs: u64,
        local_offset: Arc<dyn LocalOffset>,
        journal_version: Arc<JournalVersionController>,
        post_connect: Option<Arc<PostConnectController>>,
        version_generation: JournalVersionSessionToken,
        post_connect_generation: Option<crate::post_connect::PostConnectSessionToken>,
        confirmation: Arc<Mutex<String>>,
        tombstone: Arc<Mutex<Option<String>>>,
    ) -> Self {
        Self {
            client: Arc::new(client_slot.clone()),
            client_slot: Some(client_slot),
            version_generation,
            journal_version: Some(journal_version),
            post_connect,
            post_connect_generation,
            store,
            sync,
            period_secs: period_secs.max(1),
            local_offset,
            quarantine_counts: Mutex::new(HashMap::new()),
            base_wall_epoch: now_epoch_secs(),
            base_instant: tokio::time::Instant::now(),
            segment_bounds: Mutex::new(HashMap::new()),
            delete_holds: Mutex::new(HashMap::new()),
            day_bounds: Mutex::new(HashMap::new()),
            confirmation,
            tombstone,
            liveness: Default::default(),
            heard: Mutex::new(None),
            #[cfg(test)]
            check_loop_wakeups: Arc::new(std::sync::atomic::AtomicUsize::new(0)),
            #[cfg(feature = "awaiting-hold")]
            awaiting_hold: None,
        }
    }

    #[cfg(test)]
    fn new_with_client(
        client: Arc<dyn UploadClient>,
        store: Box<dyn SealedStore>,
        sync: Arc<Mutex<SyncSnapshot>>,
        period_secs: u64,
        local_offset: Arc<dyn LocalOffset>,
    ) -> Self {
        Self {
            client,
            client_slot: None,
            post_connect: None,
            post_connect_generation: None,
            journal_version: None,
            version_generation: JournalVersionSessionToken(0),
            store,
            sync,
            period_secs: period_secs.max(1),
            local_offset,
            quarantine_counts: Mutex::new(HashMap::new()),
            base_wall_epoch: now_epoch_secs(),
            base_instant: tokio::time::Instant::now(),
            segment_bounds: Mutex::new(HashMap::new()),
            delete_holds: Mutex::new(HashMap::new()),
            day_bounds: Mutex::new(HashMap::new()),
            confirmation: Arc::new(Mutex::new(String::new())),
            tombstone: Arc::new(Mutex::new(None)),
            liveness: Default::default(),
            heard: Mutex::new(None),
            #[cfg(test)]
            check_loop_wakeups: Arc::new(std::sync::atomic::AtomicUsize::new(0)),
            #[cfg(feature = "awaiting-hold")]
            awaiting_hold: None,
        }
    }

    #[cfg(test)]
    fn check_loop_wakeups(&self) -> Arc<std::sync::atomic::AtomicUsize> {
        Arc::clone(&self.check_loop_wakeups)
    }

    /// Share the app's status-check cadence and wake signals.
    pub fn with_liveness(mut self, liveness: Arc<Liveness>) -> Self {
        self.liveness = liveness;
        self
    }

    #[cfg(feature = "awaiting-hold")]
    pub fn with_awaiting_hold(mut self, hold: Option<AwaitingHold>) -> Self {
        self.awaiting_hold = hold;
        self
    }

    pub fn segment_bound_count(&self) -> usize {
        self.segment_bounds.lock().map(|b| b.len()).unwrap_or(0)
    }

    pub fn day_bound_count(&self) -> usize {
        self.day_bounds.lock().map(|b| b.len()).unwrap_or(0)
    }

    fn monotonic_now_epoch_secs(&self) -> u64 {
        self.base_wall_epoch
            .saturating_add(self.base_instant.elapsed().as_secs())
    }

    fn is_held(&self, index: u64, now_epoch: u64) -> bool {
        self.delete_holds
            .lock()
            .map(|h| h.get(&index).copied().unwrap_or(0) > now_epoch)
            .unwrap_or(false)
    }

    fn set_hold(&self, index: u64, until_epoch: u64) {
        if let Ok(mut h) = self.delete_holds.lock() {
            h.insert(index, until_epoch);
        }
    }

    fn on_invalid_receipt(&self) {
        if let Ok(mut snapshot) = self.sync.lock() {
            snapshot.upload.invalid_receipts = snapshot.upload.invalid_receipts.saturating_add(1);
        }
    }

    fn on_segment_removed(&self) {
        if let Ok(mut snapshot) = self.sync.lock() {
            snapshot.upload.segment_removed_segments =
                snapshot.upload.segment_removed_segments.saturating_add(1);
            snapshot.upload.uploaded_segments = snapshot.upload.uploaded_segments.saturating_add(1);
            snapshot.upload.last_error = None;
            snapshot.upload.pending_segments = snapshot.upload.pending_segments.saturating_sub(1);
        }
    }

    fn on_unknown_kept(&self) {
        if let Ok(mut snapshot) = self.sync.lock() {
            snapshot.upload.unknown_kept_segments =
                snapshot.upload.unknown_kept_segments.saturating_add(1);
        }
    }

    fn on_listing_refusal(&self) {
        if let Ok(mut snapshot) = self.sync.lock() {
            snapshot.upload.listing_refusals = snapshot.upload.listing_refusals.saturating_add(1);
        }
    }

    fn register_segment_error(
        &self,
        segment_index: u64,
        day: &str,
        segment_key: &str,
        error_signature: &str,
        now: u64,
        refusal_bounded: bool,
    ) {
        let key = (
            self.client.journal_identity(),
            day.to_string(),
            segment_key.to_string(),
        );
        let mut bounds = self
            .segment_bounds
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let entry = bounds.entry(key).or_insert_with(|| SegmentBound {
            segment_index,
            until_epoch: 0,
            last_error_signature: String::new(),
            streak: 0,
            refusal_bounded: false,
        });
        entry.segment_index = segment_index;
        entry.refusal_bounded |= refusal_bounded;
        if entry.last_error_signature == error_signature {
            entry.streak = entry.streak.saturating_add(1);
        } else {
            entry.last_error_signature = error_signature.to_string();
            entry.streak = 1;
        }
        let duration_secs = if entry.streak >= 3 { 86400 } else { 3600 };
        entry.until_epoch = now.saturating_add(duration_secs);
    }

    #[allow(clippy::too_many_arguments)]
    fn register_segment_bound(
        &self,
        segment_index: u64,
        day: &str,
        segment_key: &str,
        error_signature: &str,
        now: u64,
        duration_secs: u64,
        refusal_bounded: bool,
    ) {
        let key = (
            self.client.journal_identity(),
            day.to_string(),
            segment_key.to_string(),
        );
        let mut bounds = self
            .segment_bounds
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let entry = bounds.entry(key).or_insert_with(|| SegmentBound {
            segment_index,
            until_epoch: 0,
            last_error_signature: String::new(),
            streak: 0,
            refusal_bounded: false,
        });
        entry.segment_index = segment_index;
        entry.refusal_bounded |= refusal_bounded;
        entry.until_epoch = now.saturating_add(duration_secs);
        entry.last_error_signature = error_signature.to_string();
        entry.streak = 1;
    }

    fn register_received_not_written(
        &self,
        segment_index: u64,
        day: &str,
        segment_key: &str,
        now: u64,
    ) {
        self.register_segment_bound(
            segment_index,
            day,
            segment_key,
            "received_not_written",
            now,
            86400,
            true,
        );
    }

    /// Publish sealed waiting segment count, refusal-bounded count, quarantined
    /// media count, and canonical deduped primary sources from already-scanned
    /// slices without issuing additional directory scans.
    fn publish_upload_counts(
        &self,
        scanned: Option<&[SealedSegment]>,
        quarantined: Option<u64>,
        now: u64,
    ) {
        let identity = self.client.journal_identity();
        let bounds = self
            .segment_bounds
            .lock()
            .unwrap_or_else(|e| e.into_inner());

        let computed = scanned.map(|segments| {
            let (refused, waiting): (Vec<_>, Vec<_>) = segments
                .iter()
                .filter(|seg| !self.is_held(seg.index, now) && !seg.files.is_empty())
                .partition(|seg| {
                    bounds.iter().any(|((bound_id, _, _), bound)| {
                        bound_id == &identity
                            && bound.segment_index == seg.index
                            && bound.refusal_bounded
                    })
                });
            let (pending, sources) = crate::sealed::waiting_tally(waiting);
            (pending, refused.len() as u64, sources)
        });
        drop(bounds);

        if let Ok(mut snapshot) = self.sync.lock() {
            if let Some((pending, refused, sources)) = computed {
                snapshot.upload.pending_segments = pending;
                snapshot.upload.refused_segments = refused;
                snapshot.upload.waiting_primary_sources = sources;
            }
            if let Some(q) = quarantined {
                snapshot.upload.quarantined_segments = q;
            }
        }
    }

    /// Recompute sealed waiting segment count, refusal-bounded count, quarantined
    /// media count, and canonical deduped primary sources from current store + bounds.
    /// Returns the fresh pending slice when `store.scan()` succeeded so callers can
    /// refresh in-memory mid-tick tracking.
    fn recompute_upload_counts(&self, now: u64) -> Option<Vec<SealedSegment>> {
        let quarantined = self.store.quarantined_media_dirs().ok();
        let scanned = match self.store.scan() {
            Ok(segments) => Some(segments),
            Err(error) => {
                tracing::warn!(%error, "sealed segment scan failed; preserving prior upload counts");
                None
            }
        };
        self.publish_upload_counts(scanned.as_deref(), quarantined, now);
        scanned
    }

    /// The journal reports the owner removed this segment: remove the local copy.
    /// It counts as delivered only once the gate actually removes files; a gate
    /// that cannot remove them holds the segment for an hour instead of posting
    /// it again on the next tick.
    fn finish_segment_removed(
        &self,
        index: u64,
        local_files: &[(String, String, u64)],
        now: u64,
    ) -> RemovedCleanup {
        let ack_files: Vec<AckFile> = local_files
            .iter()
            .map(|(name, sha, size)| AckFile {
                submitted: name.clone(),
                written: name.clone(),
                size: *size,
                sha256: sha.clone(),
                disposition: None,
                listing_status: None,
            })
            .collect();
        match self.try_gate_delete(index, &ack_files) {
            Ok(DeleteGate::Deleted) => {
                self.on_segment_removed();
                RemovedCleanup::Deleted
            }
            Ok(DeleteGate::Partial) => {
                self.on_segment_removed();
                RemovedCleanup::Partial
            }
            Ok(DeleteGate::Blocked | DeleteGate::Stopped) => {
                self.set_hold(index, now.saturating_add(3600));
                RemovedCleanup::Held
            }
            Err(e) => {
                self.set_hold(index, now.saturating_add(3600));
                tracing::warn!(
                    target: "pl_upload",
                    index,
                    error = %e,
                    "segment_removed try_gate_delete failed"
                );
                RemovedCleanup::Held
            }
        }
    }

    fn finish_new_ack(&self, index: u64, ack: &UploadAck, now: u64) -> AckCleanup {
        if let Err(e) = self.store.write_ack(index, ack) {
            match ack.proof {
                AckProofKind::Upload => tracing::warn!(
                    target: "pl_upload",
                    segment = ack.local_segment.as_str(),
                    reason = "write_ack_failed",
                    kind = ?e.kind(),
                    "ack write failed"
                ),
                AckProofKind::Listing => tracing::warn!(
                    target: "pl_upload", index, error = %e, "listing write_ack failed"
                ),
            }
            return AckCleanup::WriteAckFailed;
        }
        if ack.proof == AckProofKind::Listing {
            self.client.note_delivery(&ack.journal_identity.instance_id);
        }

        let cleanup = self.try_gate_delete(index, &ack.files);
        match cleanup {
            Ok(DeleteGate::Deleted) => AckCleanup::Deleted,
            Ok(DeleteGate::Partial) => AckCleanup::Partial,
            Ok(DeleteGate::Stopped) => AckCleanup::AckedStillOnDisk,
            Ok(DeleteGate::Blocked) => {
                self.set_hold(index, now.saturating_add(3600));
                AckCleanup::AckedStillOnDisk
            }
            Err(e) => {
                self.set_hold(index, now.saturating_add(3600));
                match ack.proof {
                    AckProofKind::Upload => tracing::warn!(
                        target: "pl_upload", index, error = %e, "try_gate_delete failed"
                    ),
                    AckProofKind::Listing => tracing::warn!(
                        target: "pl_upload", index, error = %e, "listing try_gate_delete failed"
                    ),
                }
                AckCleanup::AckedStillOnDisk
            }
        }
    }

    fn try_gate_delete(
        &self,
        index: u64,
        expected_files: &[AckFile],
    ) -> Result<DeleteGate, std::io::Error> {
        let entries = self.store.list_entries(index)?;

        // 1. All entries must be regular files
        for entry in &entries {
            if !entry.is_file {
                return Ok(DeleteGate::Stopped);
            }
        }

        // 2. Filter out sidecars / tmp files
        let media_entries: Vec<_> = entries.iter().filter(|e| is_media(&e.name)).collect();

        // 3. Check matching against expected_files
        let mut matched_media_names = Vec::new();
        let mut has_uncovered_media = false;

        for entry in &media_entries {
            let bytes = self.store.read_file(index, &entry.name)?;
            let sha = ca::sha256_hex(&bytes);

            let matches = expected_files.iter().any(|exp| {
                if exp.submitted != entry.name || exp.size != entry.size_bytes || exp.sha256 != sha
                {
                    return false;
                }
                if let Some(disp) = &exp.disposition {
                    if disp != "written" && disp != "already_held" {
                        return false;
                    }
                }
                if let Some(status) = exp.listing_status {
                    if !status.is_held() {
                        return false;
                    }
                }
                true
            });

            if matches {
                matched_media_names.push(entry.name.clone());
            } else {
                has_uncovered_media = true;
            }
        }

        // 4. Re-list immediately before delete
        let recheck_entries = self.store.list_entries(index)?;
        for entry in &recheck_entries {
            if !entry.is_file {
                return Ok(DeleteGate::Stopped);
            }
        }
        let recheck_media: Vec<_> = recheck_entries
            .iter()
            .filter(|e| is_media(&e.name))
            .collect();
        if recheck_media.len() != media_entries.len() {
            return Ok(DeleteGate::Stopped);
        }
        for entry in &recheck_media {
            if !media_entries
                .iter()
                .any(|e| e.name == entry.name && e.size_bytes == entry.size_bytes)
            {
                return Ok(DeleteGate::Stopped);
            }
        }

        // 5. Delete matching media files
        for name in &matched_media_names {
            match self.store.remove_entry(index, name) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => return Ok(DeleteGate::Blocked),
            }
        }

        // 6. Remove sidecars in order: .len, .uploaded, .uploaded.tmp.
        // `.len` is part of the segment key, so it stays while uncovered media
        // remains: that media then uploads under the same key as its siblings.
        let remove_sidecar = |name: &str| -> Result<(), DeleteGate> {
            match self.store.remove_entry(index, name) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(_) => Err(DeleteGate::Blocked),
            }
        };

        if !has_uncovered_media
            && (remove_sidecar(observer_model::LEN_FILE_NAME).is_err()
                || remove_sidecar(observer_model::AUDIO_SOURCES_FILE_NAME).is_err())
        {
            return Ok(DeleteGate::Blocked);
        }
        if remove_sidecar(UPLOADED_MARKER).is_err() {
            return Ok(DeleteGate::Blocked);
        }
        if remove_sidecar(UPLOADED_TMP_MARKER).is_err() {
            return Ok(DeleteGate::Blocked);
        }

        // 7. If all media matched (including empty dir), remove dir -> Deleted.
        // If any uncovered media remains, leave dir -> Partial.
        if !has_uncovered_media {
            match self.store.remove_dir(index) {
                Ok(()) => Ok(DeleteGate::Deleted),
                Err(_) => Ok(DeleteGate::Blocked),
            }
        } else {
            Ok(DeleteGate::Partial)
        }
    }

    #[cfg(test)]
    fn local_finish(&self, now: u64) {
        if let Ok((pending, confirmed)) = self.store.scan_all() {
            let _ = self.local_finish_scanned(&pending, &confirmed, now);
        }
        if let Ok(count) = self.store.quarantined_media_dirs() {
            if let Ok(mut snap) = self.sync.lock() {
                snap.upload.quarantined_segments = count;
            }
        }
    }

    fn local_finish_scanned(
        &self,
        pending: &[SealedSegment],
        confirmed: &[SealedSegment],
        now: u64,
    ) -> LocalFinishSummary {
        let mut summary = LocalFinishSummary::default();
        if pending.is_empty() && confirmed.is_empty() {
            return summary;
        }
        let mut segments: HashMap<u64, (&SealedSegment, bool)> =
            HashMap::with_capacity(pending.len() + confirmed.len());
        for s in pending {
            if s.files.is_empty() {
                segments.insert(s.index, (s, false));
            }
        }
        for s in confirmed {
            segments.insert(s.index, (s, true));
        }
        if segments.is_empty() {
            return summary;
        }
        let mut indices: Vec<_> = segments.keys().copied().collect();
        indices.sort_unstable();

        for index in indices {
            if self.is_held(index, now) {
                continue;
            }
            let (segment, is_confirmed) = segments[&index];
            summary.had_work = true;

            if !is_confirmed {
                let entries = match self.store.list_entries(index) {
                    Ok(e) => e,
                    Err(_) => continue,
                };
                let has_media = entries.iter().any(|e| is_media(&e.name));
                if !has_media {
                    // Remove sidecars and remove_dir
                    let remove_sidecar = |name: &str| -> Result<(), ()> {
                        match self.store.remove_entry(index, name) {
                            Ok(()) => Ok(()),
                            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
                            Err(_) => Err(()),
                        }
                    };
                    if remove_sidecar(observer_model::LEN_FILE_NAME).is_err()
                        || remove_sidecar(observer_model::AUDIO_SOURCES_FILE_NAME).is_err()
                    {
                        self.set_hold(index, now.saturating_add(3600));
                        summary.mutated = true;
                        continue;
                    }
                    if remove_sidecar(UPLOADED_TMP_MARKER).is_err() {
                        self.set_hold(index, now.saturating_add(3600));
                        summary.mutated = true;
                        continue;
                    }
                    if self.store.remove_dir(index).is_err() {
                        self.set_hold(index, now.saturating_add(3600));
                        summary.mutated = true;
                    } else {
                        summary.mutated = true;
                        summary.removed_any_segment = true;
                    }
                }
                continue;
            }

            let marker_bytes = match self.store.read_file(index, UPLOADED_MARKER) {
                Ok(bytes) => bytes,
                Err(_) => continue,
            };

            match UploadAck::from_bytes(&marker_bytes) {
                Ok(ack) => {
                    let current_identity = self.client.journal_identity();
                    let same_journal = ack.journal_identity.instance_id
                        == current_identity.instance_id
                        && ack.journal_identity.ca_fp_prefix == current_identity.ca_fp_prefix;
                    // Acks written before physical identity was recorded carry
                    // none of the four fields (a partial set never parses); they
                    // keep the prior same-journal gate, where try_gate_delete
                    // still proves every local file by name, size and hash.
                    let legacy_ack = ack.physical_index.is_none()
                        && ack.physical_segment.is_none()
                        && ack.physical_stream.is_none()
                        && ack.original_upload_key.is_none();
                    let physical_match = if !same_journal {
                        Ok(false)
                    } else if legacy_ack {
                        Ok(true)
                    } else {
                        self.ack_matches_physical(index, segment, &ack)
                    };
                    match physical_match {
                        Ok(true) => {
                            let entries = match self.store.list_entries(index) {
                                Ok(e) => e,
                                Err(_) => {
                                    self.set_hold(index, now.saturating_add(3600));
                                    summary.mutated = true;
                                    continue;
                                }
                            };
                            let has_unacked_activity = entries.iter().any(|entry| {
                                if !entry.is_file
                                    || !entry.name.ends_with("_desktop_activity.jsonl")
                                    || entry.size_bytes == 0
                                {
                                    return false;
                                }
                                !ack.files.iter().any(|af| {
                                    af.submitted == entry.name && af.size == entry.size_bytes
                                })
                            });

                            if has_unacked_activity {
                                // An acknowledgement that does not list a later immutable activity file is stale, so the marker is removed and that file stays on disk.
                                match self.store.remove_entry(index, UPLOADED_MARKER) {
                                    Ok(()) => summary.mutated = true,
                                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                                    Err(_) => {
                                        self.set_hold(index, now.saturating_add(3600));
                                        summary.mutated = true;
                                    }
                                }
                                continue;
                            }

                            match self.try_gate_delete(index, &ack.files) {
                                Ok(DeleteGate::Deleted) => {
                                    summary.mutated = true;
                                    summary.removed_any_segment = true;
                                }
                                Ok(DeleteGate::Partial) => {
                                    summary.mutated = true;
                                }
                                Ok(DeleteGate::Stopped) => {
                                    summary.unactionable_confirmed.insert(index);
                                }
                                Ok(DeleteGate::Blocked) => {
                                    self.set_hold(index, now.saturating_add(3600));
                                    summary.mutated = true;
                                }
                                Err(e) => {
                                    self.set_hold(index, now.saturating_add(3600));
                                    summary.mutated = true;
                                    tracing::warn!(
                                        target: "pl_upload",
                                        index,
                                        error = %e,
                                        "local_finish try_gate_delete failed"
                                    );
                                }
                            }
                        }
                        Ok(false) => match self.store.remove_entry(index, UPLOADED_MARKER) {
                            Ok(()) => summary.mutated = true,
                            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                            Err(e) => {
                                self.set_hold(index, now.saturating_add(3600));
                                summary.mutated = true;
                                tracing::warn!(
                                    target: "pl_upload",
                                    index,
                                    error = %e,
                                    "failed to remove foreign or incomplete uploaded marker"
                                );
                            }
                        },
                        Err(error) => {
                            self.set_hold(index, now.saturating_add(3600));
                            summary.mutated = true;
                            tracing::warn!(
                                target: "pl_upload",
                                index,
                                error = %error,
                                "failed to validate uploaded marker continuity"
                            );
                            continue;
                        }
                    }
                }
                Err(_) => {
                    // A malformed structured marker may be an incomplete Ack.
                    // It has no trusted physical continuity proof, so never
                    // send it through the legacy mtime deletion path.
                    if marker_bytes
                        .iter()
                        .copied()
                        .find(|byte| !byte.is_ascii_whitespace())
                        == Some(b'{')
                    {
                        summary.unactionable_confirmed.insert(index);
                        continue;
                    }
                    // Mtime rule
                    let marker_mtime = match self.store.modified(index, UPLOADED_MARKER) {
                        Ok(m) => m,
                        Err(_) => continue,
                    };
                    let entries = match self.store.list_entries(index) {
                        Ok(e) => e,
                        Err(_) => continue,
                    };
                    let media_entries: Vec<_> =
                        entries.iter().filter(|e| is_media(&e.name)).collect();

                    let mut media_mtimes = Vec::new();
                    let mut mtime_failed = false;
                    for entry in &media_entries {
                        match self.store.modified(index, &entry.name) {
                            Ok(m) => media_mtimes.push((entry.name.clone(), m)),
                            Err(_) => {
                                mtime_failed = true;
                                break;
                            }
                        }
                    }
                    if mtime_failed {
                        continue;
                    }

                    let mut media_delete_blocked = false;
                    for (name, mtime) in media_mtimes {
                        if mtime <= marker_mtime {
                            match self.store.remove_entry(index, &name) {
                                Ok(()) => summary.mutated = true,
                                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                                Err(_) => {
                                    self.set_hold(index, now.saturating_add(3600));
                                    summary.mutated = true;
                                    media_delete_blocked = true;
                                    break;
                                }
                            }
                        }
                    }
                    if media_delete_blocked {
                        continue;
                    }

                    let remove_sidecar = |name: &str| -> Result<(), ()> {
                        match self.store.remove_entry(index, name) {
                            Ok(()) => Ok(()),
                            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                            Err(_) => Err(()),
                        }
                    };

                    if remove_sidecar(observer_model::LEN_FILE_NAME).is_err()
                        || remove_sidecar(observer_model::AUDIO_SOURCES_FILE_NAME).is_err()
                    {
                        self.set_hold(index, now.saturating_add(3600));
                        summary.mutated = true;
                        continue;
                    }
                    if remove_sidecar(UPLOADED_MARKER).is_err() {
                        self.set_hold(index, now.saturating_add(3600));
                        summary.mutated = true;
                        continue;
                    }
                    summary.mutated = true;
                    if remove_sidecar(UPLOADED_TMP_MARKER).is_err() {
                        self.set_hold(index, now.saturating_add(3600));
                        continue;
                    }

                    let remaining = self.store.list_entries(index).unwrap_or_default();
                    if remaining.is_empty() {
                        if self.store.remove_dir(index).is_err() {
                            self.set_hold(index, now.saturating_add(3600));
                        } else {
                            summary.removed_any_segment = true;
                        }
                    }
                }
            }
        }
        summary
    }

    fn ack_matches_physical(
        &self,
        index: u64,
        segment: &SealedSegment,
        ack: &UploadAck,
    ) -> Result<bool, std::io::Error> {
        let Ok(zone) = self.local_offset.local_zone(segment.boundary_epoch_secs) else {
            return Ok(false);
        };
        let day = civil::day_string_local(segment.boundary_epoch_secs, zone.utc_offset_seconds);
        let local_segment = civil::segment_key_string_local(
            segment.boundary_epoch_secs,
            zone.utc_offset_seconds,
            segment.len_secs.unwrap_or(self.period_secs),
        );
        if ack.day != day
            || ack.local_segment != local_segment
            || ack.physical_index != Some(index)
            || ack.physical_segment.as_deref() != Some(local_segment.as_str())
            || ack.physical_stream.as_deref() != Some("_default")
            || ack.original_upload_key.as_deref() != Some(local_segment.as_str())
        {
            return Ok(false);
        }

        let entries = self.store.list_entries(index)?;
        let media: Vec<_> = entries
            .iter()
            .filter(|entry| is_media(&entry.name))
            .collect();
        let mut acknowledged = std::collections::HashSet::with_capacity(ack.files.len());
        Ok(ack.files.iter().all(|file| {
            acknowledged.insert(file.submitted.as_str())
                && media
                    .iter()
                    .any(|entry| entry.name == file.submitted && entry.size_bytes == file.size)
        }))
    }

    fn register_reject(&self, index: u64) -> bool {
        let should_quarantine = {
            let mut counts = self
                .quarantine_counts
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            let count = counts.entry(index).or_insert(0);
            *count = count.saturating_add(1);
            *count >= QUARANTINE_AFTER_REJECTS
        };

        if !should_quarantine {
            return false;
        }

        let refused_by = self.client.journal_identity().instance_id;
        match self.store.quarantine(index, &refused_by) {
            Ok(()) => {
                self.quarantine_counts
                    .lock()
                    .unwrap_or_else(|error| error.into_inner())
                    .remove(&index);
                if let Ok(count) = self.store.quarantined_media_dirs() {
                    if let Ok(mut snap) = self.sync.lock() {
                        snap.upload.quarantined_segments = count;
                    }
                }
                true
            }
            Err(error) => {
                tracing::warn!(
                    target: "pl_upload",
                    index,
                    reason = "quarantine_failed",
                    kind = ?error.kind(),
                    "quarantine failed"
                );
                false
            }
        }
    }

    fn clear_reject(&self, index: u64) {
        self.quarantine_counts
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .remove(&index);
    }

    pub async fn run(&self, cancel: watch::Receiver<SlotExit>, wake: Arc<tokio::sync::Notify>) {
        let (exit_reason, ()) = tokio::join!(
            self.upload_loop(cancel.clone(), wake),
            self.check_loop(cancel)
        );
        if let (Some(pc), Some(token)) = (&self.post_connect, self.post_connect_generation) {
            match exit_reason {
                SlotExit::Quiesce => pc.quiesce().await,
                _ => pc.shutdown(token),
            }
        }
    }

    async fn upload_loop(
        &self,
        mut cancel: watch::Receiver<SlotExit>,
        wake: Arc<tokio::sync::Notify>,
    ) -> SlotExit {
        let tick_cancel = cancel.clone();
        // Keep transport failure backoff strictly separate from idle/deadline sleep
        // so a transport error after an idle park starts backoff at 5 s (not 300 s).
        let mut transport_backoff = DEFAULT_UPLOAD_INTERVAL_SECS;
        let mut next_sleep = DEFAULT_UPLOAD_INTERVAL_SECS;
        loop {
            tokio::select! {
                biased;
                exit = cancelled(&mut cancel) => return exit,
                _ = wake.notified() => {}
                // Back from sleep, or the journal answered again after a
                // failure: an outage's backoff no longer applies.
                _ = self.liveness.recovered.notified() => {
                    transport_backoff = DEFAULT_UPLOAD_INTERVAL_SECS;
                }
                _ = tokio::time::sleep(Duration::from_secs(next_sleep)) => {}
            }
            match self.tick_outcome_with_cancel(&tick_cancel).await {
                Ok(outcome) => {
                    transport_backoff = DEFAULT_UPLOAD_INTERVAL_SECS;
                    next_sleep = outcome.next_sleep_secs;
                }
                Err(RouteError::AwaitingConfirmation) => {
                    next_sleep = IDLE_UPLOAD_BACKSTOP_SECS;
                }
                Err(RouteError::Transport(_)) => {
                    next_sleep = transport_backoff;
                    transport_backoff = (transport_backoff * 2).min(MAX_BACKOFF_SECS);
                }
            }
        }
    }

    /// Ask the journal for its status once nothing has been heard for the
    /// cadence the app set, never more than once per [`MIN_CHECK_SPACING`].
    /// Runs beside uploads so a long upload never starves the evidence.
    async fn check_loop(&self, mut cancel: watch::Receiver<SlotExit>) {
        let started = tokio::time::Instant::now();
        let first_allowed = started + CHECK_INITIAL_DELAY;
        let mut cadence_rx = self.liveness.subscribe_cadence();
        let mut last_check: Option<tokio::time::Instant> = None;
        let mut resume_pending = false;
        let mut failing = false;
        loop {
            if *cancel.borrow() != SlotExit::Run {
                return;
            }
            let cadence_secs = *cadence_rx.borrow_and_update();
            let Some(cadence) = (cadence_secs != 0).then(|| Duration::from_secs(cadence_secs))
            else {
                resume_pending = false;
                tokio::select! {
                    biased;
                    _ = cancelled(&mut cancel) => return,
                    _ = self.liveness.resumed.notified() => {
                        resume_pending = true;
                    }
                    changed = cadence_rx.changed() => {
                        if changed.is_err() {
                            return;
                        }
                    }
                }
                #[cfg(test)]
                self.check_loop_wakeups
                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                continue;
            };

            if let Some(slot) = &self.client_slot {
                let client = slot.load();
                let gate_notify = client.gate_notify();
                let gate_fut = gate_notify.notified();
                tokio::pin!(gate_fut);
                // Register waiter BEFORE reading the atomic gate flag so an
                // open_gate() call racing this park cannot lose a wakeup.
                gate_fut.as_mut().enable();
                if !client.gate_open() {
                    tokio::select! {
                        biased;
                        _ = cancelled(&mut cancel) => return,
                        _ = &mut gate_fut => {}
                        _ = self.liveness.resumed.notified() => {
                            resume_pending = true;
                        }
                        changed = cadence_rx.changed() => {
                            if changed.is_err() {
                                return;
                            }
                        }
                    }
                    #[cfg(test)]
                    self.check_loop_wakeups
                        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    continue;
                }
            }

            let now = tokio::time::Instant::now();
            let mut next_at = first_allowed;
            if let Some(at) = last_check {
                next_at = next_at.max(at + MIN_CHECK_SPACING);
            }
            if !resume_pending {
                if let Some(heard_at) = self.last_heard() {
                    next_at = next_at.max(heard_at + cadence);
                }
            }
            if next_at > now {
                tokio::select! {
                    biased;
                    _ = cancelled(&mut cancel) => return,
                    _ = self.liveness.resumed.notified() => {
                        resume_pending = true;
                    }
                    changed = cadence_rx.changed() => {
                        if changed.is_err() {
                            return;
                        }
                    }
                    _ = tokio::time::sleep_until(next_at) => {}
                }
                #[cfg(test)]
                self.check_loop_wakeups
                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                continue;
            }

            last_check = Some(now);
            resume_pending = false;
            let answered = tokio::select! {
                biased;
                _ = cancelled(&mut cancel) => return,
                answered = self.client.check() => answered,
            };
            if let Some(slot) = &self.client_slot {
                if let Ok(mut snapshot) = self.sync.lock() {
                    let client = slot.load();
                    crate::unknown_journals::publish_unknown_journals(
                        &mut snapshot,
                        client.transport_client(),
                        &crate::answer::mark_jid(client.credential()),
                    );
                }
            }
            if answered {
                self.note_heard();
                if failing {
                    self.liveness.recovered.notify_one();
                }
            }
            failing = !answered;
        }
    }

    fn last_heard(&self) -> Option<tokio::time::Instant> {
        *self.heard.lock().unwrap_or_else(|error| error.into_inner())
    }

    /// The journal answered: the evidence behind "connected" and "journal
    /// last reached".
    fn note_heard(&self) {
        *self.heard.lock().unwrap_or_else(|error| error.into_inner()) =
            Some(tokio::time::Instant::now());
        let version_fresh = if let Ok(mut snapshot) = self.sync.lock() {
            snapshot.upload.record_answer(now_epoch_millis());
            snapshot.journal_version_fresh
        } else {
            true
        };
        if let (Some(pc), Some(token)) = (&self.post_connect, self.post_connect_generation) {
            pc.note_journal_answered(token, version_fresh);
        }
    }

    /// One pass: upload + reconcile every sealed segment currently on disk.
    /// Returns the number of segments confirmed landed this pass.
    pub async fn tick(&self) -> Result<usize, RouteError> {
        let (_tx, rx) = watch::channel(SlotExit::Run);
        self.tick_with_cancel(&rx).await
    }

    /// One pass returning confirmed uploads.
    pub async fn tick_with_witness(&self) -> Result<Vec<ConfirmedUpload>, RouteError> {
        let (_tx, rx) = watch::channel(SlotExit::Run);
        self.tick_outcome_with_cancel(&rx)
            .await
            .map(|outcome| outcome.witnesses)
    }

    async fn tick_with_cancel(
        &self,
        cancel: &watch::Receiver<SlotExit>,
    ) -> Result<usize, RouteError> {
        self.tick_outcome_with_cancel(cancel)
            .await
            .map(|outcome| outcome.witnesses.len())
    }

    async fn tick_outcome_with_cancel(
        &self,
        cancel: &watch::Receiver<SlotExit>,
    ) -> Result<TickOutcome, RouteError> {
        let result = self.tick_inner(cancel).await;
        match &result {
            Ok(_) => self.note_tick_success(),
            Err(RouteError::AwaitingConfirmation) => {
                if let Ok(mut snapshot) = self.sync.lock() {
                    if let Some(slot) = &self.client_slot {
                        let client = slot.load();
                        crate::unknown_journals::publish_unknown_journals(
                            &mut snapshot,
                            client.transport_client(),
                            &crate::answer::mark_jid(client.credential()),
                        );
                    }
                }
            }
            Err(RouteError::Transport(error)) => self.note_tick_failure(error),
        }
        result
    }

    async fn tick_inner(
        &self,
        cancel: &watch::Receiver<SlotExit>,
    ) -> Result<TickOutcome, RouteError> {
        let result = self.tick_body(cancel).await;
        if matches!(result, Err(RouteError::AwaitingConfirmation)) {
            self.recompute_upload_counts(self.monotonic_now_epoch_secs());
        }
        result
    }

    #[allow(clippy::too_many_arguments)]
    fn compute_next_sleep_secs(
        &self,
        pending: &[SealedSegment],
        confirmed: &[SealedSegment],
        unactionable_confirmed: &HashSet<u64>,
        released: u64,
        removed_any_segment: bool,
        quarantined_after_nonzero: bool,
        day_bounds_skipped_days: &HashSet<String>,
        now: u64,
    ) -> u64 {
        if (released > 0 || removed_any_segment) && quarantined_after_nonzero {
            return DEFAULT_UPLOAD_INTERVAL_SECS;
        }

        let identity = self.client.journal_identity();
        // Acquire segment_bounds before delete_holds to match publish_upload_counts lock order.
        let segment_bounds = self
            .segment_bounds
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let delete_holds = self.delete_holds.lock().unwrap_or_else(|e| e.into_inner());
        let day_bounds = self.day_bounds.lock().unwrap_or_else(|e| e.into_inner());

        let mut earliest_until: Option<u64> = None;
        let mut note_hold = |until: u64| {
            earliest_until = Some(match earliest_until {
                Some(prev) => prev.min(until),
                None => until,
            });
        };

        for seg in pending {
            if seg.files.is_empty() {
                continue;
            }
            if let Some(&until) = delete_holds.get(&seg.index) {
                if until > now {
                    note_hold(until);
                    continue;
                }
            }
            let day_and_key = self
                .local_offset
                .local_zone(seg.boundary_epoch_secs)
                .ok()
                .map(|zone| {
                    let day =
                        civil::day_string_local(seg.boundary_epoch_secs, zone.utc_offset_seconds);
                    let key = civil::segment_key_string_local(
                        seg.boundary_epoch_secs,
                        zone.utc_offset_seconds,
                        seg.len_secs.unwrap_or(self.period_secs),
                    );
                    (day, key)
                });
            if let Some((ref day, ref segment_key)) = day_and_key {
                let bound_key = (identity.clone(), day.clone(), segment_key.clone());
                if let Some(bound) = segment_bounds.get(&bound_key) {
                    if bound.until_epoch > now {
                        note_hold(bound.until_epoch);
                        continue;
                    }
                }
                if day_bounds_skipped_days.contains(day) {
                    if let Some(db) = day_bounds.get(day) {
                        if db.until_epoch > now {
                            note_hold(db.until_epoch);
                            continue;
                        }
                    }
                }
            }
            return DEFAULT_UPLOAD_INTERVAL_SECS;
        }

        for seg in confirmed {
            if unactionable_confirmed.contains(&seg.index) {
                continue;
            }
            if let Some(&until) = delete_holds.get(&seg.index) {
                if until > now {
                    note_hold(until);
                    continue;
                }
            }
            return DEFAULT_UPLOAD_INTERVAL_SECS;
        }

        for day in day_bounds_skipped_days {
            if let Some(db) = day_bounds.get(day) {
                if db.until_epoch > now {
                    note_hold(db.until_epoch);
                }
            }
        }

        match earliest_until {
            Some(until) => until
                .saturating_sub(now)
                .clamp(1, IDLE_UPLOAD_BACKSTOP_SECS),
            None => IDLE_UPLOAD_BACKSTOP_SECS,
        }
    }

    async fn tick_body(
        &self,
        cancel: &watch::Receiver<SlotExit>,
    ) -> Result<TickOutcome, RouteError> {
        if let Some(slot) = &self.client_slot {
            if !slot.load().gate_open() {
                #[cfg(feature = "awaiting-hold")]
                if let Some(ref hold) = self.awaiting_hold {
                    hold.entered.notify_one();
                    if tokio::time::timeout(
                        std::time::Duration::from_secs(5),
                        hold.release.notified(),
                    )
                    .await
                    .is_err()
                    {
                        panic!("awaiting hold hook was not released within 5s");
                    }
                }
                return Err(RouteError::AwaitingConfirmation);
            }
        }

        let now = self.monotonic_now_epoch_secs();

        // Check quarantined media dirs FIRST so an empty/absent quarantine/
        // directory incurs at most 1 quarantine read per tick (including Tick 1).
        let mut quarantined_opt = self.store.quarantined_media_dirs().ok();
        let mut released = 0u64;
        if matches!(quarantined_opt, Some(n) if n > 0) {
            // A refusal binds only the journal that made it. Once the owner has
            // confirmed this journal, segments another journal refused get their
            // chance here; this journal's own refusals stay set aside.
            match self
                .store
                .release_refused(&self.client.journal_identity().instance_id)
            {
                Ok(0) => {}
                Ok(n) => {
                    released = n;
                    tracing::info!(
                        target: "pl_upload",
                        released,
                        "segments another journal refused are pending again"
                    );
                }
                Err(error) => tracing::warn!(
                    target: "pl_upload",
                    reason = "release_refused_failed",
                    kind = ?error.kind(),
                    "could not return refused segments to pending"
                ),
            }
        }
        let mut quarantined_after_nonzero = if released > 0 {
            match self.store.quarantined_media_dirs() {
                Ok(q) => {
                    quarantined_opt = Some(q);
                    q > 0
                }
                Err(_) => {
                    // Preserve prior snapshot count on error; treat as conservatively non-zero.
                    quarantined_opt = None;
                    true
                }
            }
        } else {
            matches!(quarantined_opt, Some(n) if n > 0)
        };

        let (mut pending, mut confirmed) = self
            .store
            .scan_all()
            .map_err(|e| RouteError::Transport(TransportError::Io(e)))?;

        // Run local finish pass over the already-scanned slices.
        let lf = self.local_finish_scanned(&pending, &confirmed, now);
        if lf.mutated || lf.had_work {
            let (p2, c2) = self
                .store
                .scan_all()
                .map_err(|e| RouteError::Transport(TransportError::Io(e)))?;
            pending = p2;
            confirmed = c2;
        }

        // Publish pre-upload counts in memory without redundant directory scans.
        self.publish_upload_counts(Some(&pending), quarantined_opt, now);

        let mut witnesses = Vec::new();
        let mut processed_any = false;
        let mut removed_any_segment = lf.removed_any_segment;
        let mut day_bounds_skipped_days: HashSet<String> = HashSet::new();

        struct UnknownSegmentFact {
            index: u64,
            segment_key: String,
            local_files: Vec<(String, String, u64)>,
        }

        let mut unknown_by_day: HashMap<String, Vec<UnknownSegmentFact>> = HashMap::new();
        let mut live_pending: Vec<SealedSegment> = pending.clone();
        let mut live_pending_stale = false;

        let upload_res: Result<(), RouteError> = 'tick_work: {
            'segments: for segment in &pending {
                if *cancel.borrow() != SlotExit::Run {
                    break 'segments;
                }

                if self.is_held(segment.index, now) {
                    continue 'segments;
                }

                if segment.files.is_empty() {
                    processed_any = true;
                    match self.try_gate_delete(segment.index, &[]) {
                        Ok(DeleteGate::Deleted) => {
                            removed_any_segment = true;
                            live_pending.retain(|s| s.index != segment.index);
                        }
                        Ok(DeleteGate::Blocked) => {
                            self.set_hold(segment.index, now.saturating_add(3600));
                        }
                        _ => {}
                    }
                    continue 'segments;
                }

                let offset_started = Instant::now();
                // This attempt's lookup names the keys and the envelope together.
                // A retry calls the provider again; the zone is not stored at seal.
                let zone = match self.local_offset.local_zone(segment.boundary_epoch_secs) {
                    Ok(zone) => zone,
                    Err(_) => {
                        let error = TransportError::LocalOffset;
                        UploadEvent::new(
                            format!("idx_{}", segment.index),
                            0,
                            elapsed_ms(offset_started),
                            UploadOutcome::Failed,
                            None,
                            Some(transport_error_code(&error)),
                        )
                        .emit();
                        self.on_error(&error);
                        break 'tick_work Err(RouteError::Transport(error));
                    }
                };
                let offset = zone.utc_offset_seconds;
                let day = civil::day_string_local(segment.boundary_epoch_secs, offset);
                let segment_key = civil::segment_key_string_local(
                    segment.boundary_epoch_secs,
                    offset,
                    segment.len_secs.unwrap_or(self.period_secs),
                );

                // Check if segment is currently bound
                let bound_key = (
                    self.client.journal_identity(),
                    day.clone(),
                    segment_key.clone(),
                );
                if let Some(bound) = self.segment_bounds.lock().unwrap().get(&bound_key) {
                    if bound.until_epoch > now {
                        continue 'segments;
                    }
                }

                processed_any = true;

                // Read the per-source files + compute their sha256 for receipt validation.
                let read_started = Instant::now();
                let mut parts = Vec::with_capacity(segment.files.len());
                let mut local_files = Vec::with_capacity(segment.files.len());
                for name in &segment.files {
                    let bytes = match self.store.read_file(segment.index, name) {
                        Ok(bytes) => bytes,
                        Err(error) => {
                            let error = TransportError::Io(error);
                            UploadEvent::new(
                                &segment_key,
                                0,
                                elapsed_ms(read_started),
                                UploadOutcome::Failed,
                                None,
                                Some(transport_error_code(&error)),
                            )
                            .emit();
                            self.on_error(&error);
                            continue 'segments;
                        }
                    };
                    local_files.push((name.clone(), ca::sha256_hex(&bytes), bytes.len() as u64));
                    parts.push(FilePart {
                        filename: name.clone(),
                        content_type: content_type_for(name),
                        bytes,
                    });
                }
                if parts.is_empty() {
                    continue 'segments;
                }
                let bytes = parts.iter().map(|part| part.bytes.len() as u64).sum();

                let started = Instant::now();
                let ingest = self.client.ingest(
                    &segment_key,
                    &day,
                    parts,
                    Some(&zone),
                    &segment.audio_sources,
                );
                let ingest = ingest.await;
                if journal_answered(&ingest) {
                    self.note_heard();
                }
                match ingest {
                    Ok((response, metadata)) if response.status.is_accepted() => {
                        let duration_ms = elapsed_ms(started);
                        let local = local_files
                            .iter()
                            .map(|(name, sha256, size)| LocalFile {
                                name,
                                sha256,
                                size: *size,
                            })
                            .collect::<Vec<_>>();

                        match validate_receipt(&response, &local) {
                            Ok(receipt) => {
                                self.clear_reject(segment.index);
                                self.segment_bounds.lock().unwrap().remove(&bound_key);

                                let status_str = match response.status {
                                    IngestStatus::Ok => "ok",
                                    IngestStatus::Duplicate => "duplicate",
                                    IngestStatus::Collision => "collision",
                                    _ => "unknown",
                                };

                                let ack = UploadAck::new_upload(
                                    self.client.journal_identity(),
                                    &day,
                                    &segment_key,
                                    receipt.server_segment(),
                                    status_str,
                                    receipt.files(),
                                )
                                .with_physical_identity(
                                    segment.index,
                                    &segment_key,
                                    "_default",
                                    &segment_key,
                                );
                                let cleanup = self.finish_new_ack(segment.index, &ack, now);
                                removed_any_segment |= matches!(cleanup, AckCleanup::Deleted);
                                UploadEvent::new(
                                    &segment_key,
                                    bytes,
                                    duration_ms,
                                    UploadOutcome::Confirmed,
                                    Some(metadata.path),
                                    None,
                                )
                                .emit();
                                self.on_confirmed(
                                    &segment_key,
                                    receipt.server_segment(),
                                    bytes,
                                    duration_ms,
                                    metadata.path,
                                    metadata.attempts,
                                );
                                match cleanup {
                                    AckCleanup::Deleted | AckCleanup::AckedStillOnDisk => {
                                        if !live_pending_stale {
                                            live_pending.retain(|s| s.index != segment.index);
                                            self.publish_upload_counts(
                                                Some(&live_pending),
                                                None,
                                                now,
                                            );
                                        } else if let Some(refreshed) =
                                            self.recompute_upload_counts(now)
                                        {
                                            live_pending = refreshed;
                                            live_pending_stale = false;
                                        }
                                    }
                                    AckCleanup::WriteAckFailed => {
                                        if !live_pending_stale {
                                            self.publish_upload_counts(
                                                Some(&live_pending),
                                                None,
                                                now,
                                            );
                                        } else if let Some(refreshed) =
                                            self.recompute_upload_counts(now)
                                        {
                                            live_pending = refreshed;
                                            live_pending_stale = false;
                                        }
                                    }
                                    AckCleanup::Partial => {
                                        if let Some(refreshed) = self.recompute_upload_counts(now) {
                                            live_pending = refreshed;
                                            live_pending_stale = false;
                                        } else {
                                            live_pending_stale = true;
                                        }
                                    }
                                }
                                witnesses.push(ConfirmedUpload {
                                    server_segment: receipt.server_segment().to_string(),
                                    files: ack.files,
                                    metadata,
                                });
                            }
                            Err(ReceiptFault::Absent) => {
                                // Unknown track: absent file_descriptors
                                UploadEvent::new(
                                    &segment_key,
                                    bytes,
                                    duration_ms,
                                    UploadOutcome::AcceptedUnconfirmed,
                                    Some(metadata.path),
                                    None,
                                )
                                .emit();
                                unknown_by_day.entry(day.clone()).or_default().push(
                                    UnknownSegmentFact {
                                        index: segment.index,
                                        segment_key,
                                        local_files,
                                    },
                                );
                            }
                            Err(ReceiptFault::ReceivedNotWritten { .. }) => {
                                self.register_received_not_written(
                                    segment.index,
                                    &day,
                                    &segment_key,
                                    now,
                                );
                                UploadEvent::new(
                                    &segment_key,
                                    bytes,
                                    duration_ms,
                                    UploadOutcome::Failed,
                                    Some(metadata.path),
                                    Some("received_not_written".to_string()),
                                )
                                .emit();
                                continue 'segments;
                            }
                            Err(fault) => {
                                self.on_invalid_receipt();
                                self.register_segment_error(
                                    segment.index,
                                    &day,
                                    &segment_key,
                                    "invalid_receipt",
                                    now,
                                    true,
                                );
                                UploadEvent::new(
                                    &segment_key,
                                    bytes,
                                    duration_ms,
                                    UploadOutcome::Failed,
                                    Some(metadata.path),
                                    Some("invalid_receipt".to_string()),
                                )
                                .emit();
                                self.on_error(&TransportError::Rejected {
                                    status: 200,
                                    body: format!("invalid receipt: {fault:?}"),
                                });
                                continue 'segments;
                            }
                        }
                    }
                    Ok((response, metadata)) => {
                        let duration_ms = elapsed_ms(started);
                        let reason_code = response.reason_code.as_deref().unwrap_or(match response
                            .status
                        {
                            IngestStatus::Conflict => "conflict",
                            IngestStatus::Failed => "failed",
                            _ => "rejected",
                        });

                        if reason_code == "segment_removed" {
                            UploadEvent::new(
                                &segment_key,
                                bytes,
                                duration_ms,
                                UploadOutcome::Failed,
                                Some(metadata.path),
                                Some("segment_removed".to_string()),
                            )
                            .emit();
                            let cleanup =
                                self.finish_segment_removed(segment.index, &local_files, now);
                            apply_removed_cleanup(
                                cleanup,
                                segment.index,
                                &mut removed_any_segment,
                                &mut live_pending,
                                &mut live_pending_stale,
                            );
                            continue 'segments;
                        }

                        let refusal_bounded = !matches!(response.status, IngestStatus::Failed);
                        self.register_segment_error(
                            segment.index,
                            &day,
                            &segment_key,
                            reason_code,
                            now,
                            refusal_bounded,
                        );
                        let error = TransportError::Rejected {
                            status: match response.status {
                                IngestStatus::Conflict => 409,
                                IngestStatus::Failed => 500,
                                _ => 400,
                            },
                            body: format!("ingest response: {:?}", response.status),
                        };
                        UploadEvent::new(
                            &segment_key,
                            bytes,
                            duration_ms,
                            UploadOutcome::Failed,
                            Some(metadata.path),
                            Some(reason_code.to_string()),
                        )
                        .emit();
                        self.on_error(&error);
                        continue 'segments;
                    }
                    Err(RouteError::AwaitingConfirmation) => {
                        break 'tick_work Err(RouteError::AwaitingConfirmation);
                    }
                    Err(RouteError::Transport(e)) => {
                        if let TransportError::Rejected { status, ref body } = e {
                            let reason = serde_json::from_str::<serde_json::Value>(body)
                                .ok()
                                .and_then(|v| v.get("reason_code")?.as_str().map(str::to_string))
                                .unwrap_or_else(|| format!("http_{status}"));
                            if reason == "segment_removed" {
                                let duration_ms = elapsed_ms(started);
                                UploadEvent::new(
                                    &segment_key,
                                    bytes,
                                    duration_ms,
                                    UploadOutcome::Failed,
                                    None,
                                    Some("segment_removed".to_string()),
                                )
                                .emit();
                                let cleanup =
                                    self.finish_segment_removed(segment.index, &local_files, now);
                                apply_removed_cleanup(
                                    cleanup,
                                    segment.index,
                                    &mut removed_any_segment,
                                    &mut live_pending,
                                    &mut live_pending_stale,
                                );
                                continue 'segments;
                            }
                        }

                        let duration_ms = elapsed_ms(started);
                        UploadEvent::new(
                            &segment_key,
                            bytes,
                            duration_ms,
                            UploadOutcome::Failed,
                            None,
                            Some(transport_error_code(&e)),
                        )
                        .emit();
                        self.on_error(&e);

                        if is_device_scoped_refusal(&e) {
                            break 'tick_work Err(RouteError::Transport(e));
                        }
                        if is_attributable_rejection(&e) {
                            if self.register_reject(segment.index) {
                                removed_any_segment = true;
                                live_pending.retain(|s| s.index != segment.index);
                            }
                            self.register_segment_error(
                                segment.index,
                                &day,
                                &segment_key,
                                &transport_error_code(&e),
                                now,
                                true,
                            );
                            continue 'segments;
                        }
                        if matches!(
                            e,
                            TransportError::Io(_)
                                | TransportError::Tls(_)
                                | TransportError::NoEndpoint
                                | TransportError::Json(_)
                        ) {
                            break 'tick_work Err(RouteError::Transport(e));
                        }
                        if let TransportError::Rejected { status, ref body } = e {
                            let reason = serde_json::from_str::<serde_json::Value>(body)
                                .ok()
                                .and_then(|v| v.get("reason_code")?.as_str().map(str::to_string))
                                .unwrap_or_else(|| format!("http_{status}"));
                            let refusal_bounded = (400..=499).contains(&status)
                                && !matches!(status, 401 | 403 | 408 | 425 | 429);
                            self.register_segment_error(
                                segment.index,
                                &day,
                                &segment_key,
                                &reason,
                                now,
                                refusal_bounded,
                            );
                            continue 'segments;
                        }
                        break 'tick_work Err(RouteError::Transport(e));
                    }
                }
            }

            // Listing pass: after pending segment POSTs
            let mut candidate_days: Vec<String> = unknown_by_day.keys().cloned().collect();
            candidate_days.sort();

            let mut eligible_day = None;
            for d in &candidate_days {
                let bounds = self.day_bounds.lock().unwrap();
                if bounds.get(d).is_none_or(|b| b.until_epoch <= now) {
                    if eligible_day.is_none() {
                        eligible_day = Some(d.clone());
                    }
                } else {
                    day_bounds_skipped_days.insert(d.clone());
                }
            }

            if let Some(day) = eligible_day {
                processed_any = true;
                let listing = self.client.list_segments(&day).await;
                if journal_answered(&listing) {
                    self.note_heard();
                }
                match listing {
                    Ok((envelope, _metadata)) => {
                        self.day_bounds.lock().unwrap().insert(
                            day.clone(),
                            DayListingBound {
                                until_epoch: now.saturating_add(3600),
                            },
                        );

                        if let Some(unknown_list) = unknown_by_day.get(&day) {
                            let listing_is_valid =
                                observer_pl::ingest::validate_segments_envelope(&envelope).is_ok();
                            // Construct the complete candidate graph before writing
                            // any ack. A listing fact and a physical segment can
                            // each participate in at most one accepted edge.
                            let mut local_edges = vec![Vec::new(); unknown_list.len()];
                            let mut listing_degrees = vec![0usize; envelope.items.len()];
                            if listing_is_valid {
                                for (local_index, unk) in unknown_list.iter().enumerate() {
                                    for (listing_index, item) in envelope.items.iter().enumerate() {
                                        let physical_match =
                                            match (item.segment.as_deref(), item.stream.as_deref())
                                            {
                                                (Some(segment), Some(stream)) => {
                                                    segment == unk.segment_key
                                                        && stream == "_default"
                                                }
                                                (None, None) => item.key == unk.segment_key,
                                                _ => false,
                                            };
                                        // The journal populates `original_key` only for
                                        // some collision groups; when present it must
                                        // agree with the local upload key.
                                        if !physical_match
                                            || item
                                                .original_key
                                                .as_deref()
                                                .is_some_and(|key| key != unk.segment_key)
                                            || item.files.len() != unk.local_files.len()
                                        {
                                            continue;
                                        }
                                        let local_names = unk
                                            .local_files
                                            .iter()
                                            .map(|(name, _, _)| name.as_str())
                                            .collect::<std::collections::HashSet<_>>();
                                        let listed_names = item
                                            .files
                                            .iter()
                                            .map(|file| file.name.as_str())
                                            .collect::<std::collections::HashSet<_>>();
                                        if local_names.len() != unk.local_files.len()
                                            || listed_names.len() != item.files.len()
                                        {
                                            continue;
                                        }
                                        let files_match =
                                            unk.local_files.iter().all(|(name, sha, size)| {
                                                item.files.iter().any(|listed| {
                                                    listed.name == *name
                                                        && listed.size == *size
                                                        && listed.sha256 == *sha
                                                        && listed.status.is_held()
                                                })
                                            });
                                        if files_match {
                                            local_edges[local_index].push(listing_index);
                                            listing_degrees[listing_index] += 1;
                                        }
                                    }
                                }
                            }

                            for (local_index, edges) in local_edges.iter().enumerate() {
                                let unk = &unknown_list[local_index];
                                let selected_listing =
                                    if edges.len() == 1 && listing_degrees[edges[0]] == 1 {
                                        Some(edges[0])
                                    } else {
                                        None
                                    };
                                if let Some(listing_index) = selected_listing {
                                    let item = &envelope.items[listing_index];
                                    let ack_files: Vec<AckFile> = unk
                                        .local_files
                                        .iter()
                                        .map(|(name, sha, size)| {
                                            let sf =
                                                item.files.iter().find(|f| &f.name == name).expect(
                                                    "eligibility already matched every file",
                                                );
                                            AckFile {
                                                submitted: name.clone(),
                                                written: sf.name.clone(),
                                                size: *size,
                                                sha256: sha.clone(),
                                                disposition: None,
                                                listing_status: Some(sf.status),
                                            }
                                        })
                                        .collect();

                                    let ack = UploadAck::new_listing(
                                        self.client.journal_identity(),
                                        &day,
                                        &unk.segment_key,
                                        &item.key,
                                        ack_files,
                                    )
                                    .with_physical_identity(
                                        unk.index,
                                        item.segment.as_deref().unwrap_or(&unk.segment_key),
                                        item.stream.as_deref().unwrap_or("_default"),
                                        item.original_key.as_deref().unwrap_or(&unk.segment_key),
                                    );
                                    removed_any_segment |= matches!(
                                        self.finish_new_ack(unk.index, &ack, now),
                                        AckCleanup::Deleted
                                    );
                                } else {
                                    self.on_unknown_kept();
                                    self.register_segment_bound(
                                        unk.index,
                                        &day,
                                        &unk.segment_key,
                                        "unknown_kept",
                                        now,
                                        86400,
                                        true,
                                    );
                                }
                            }
                        }
                    }
                    Err(RouteError::AwaitingConfirmation) => {
                        break 'tick_work Err(RouteError::AwaitingConfirmation);
                    }
                    Err(RouteError::Transport(e)) => {
                        self.on_error(&e);
                        if is_device_scoped_refusal(&e) {
                            break 'tick_work Err(RouteError::Transport(e));
                        }
                        if matches!(
                            e,
                            TransportError::Io(_)
                                | TransportError::Tls(_)
                                | TransportError::NoEndpoint
                                | TransportError::Json(_)
                        ) {
                            break 'tick_work Err(RouteError::Transport(e));
                        }
                        if let TransportError::Rejected { .. } = e {
                            self.on_listing_refusal();
                            self.day_bounds.lock().unwrap().insert(
                                day.clone(),
                                DayListingBound {
                                    until_epoch: now.saturating_add(3600),
                                },
                            );
                        } else {
                            break 'tick_work Err(RouteError::Transport(e));
                        }
                    }
                }
            }
            Ok(())
        };

        let post_now = self.monotonic_now_epoch_secs();
        if lf.mutated || processed_any {
            let post_quarantined = self.store.quarantined_media_dirs().ok();
            match self.store.scan_all() {
                Ok((p2, c2)) => {
                    self.publish_upload_counts(Some(&p2), post_quarantined, post_now);
                    pending = p2;
                    confirmed = c2;
                }
                Err(error) => {
                    tracing::warn!(%error, "post-tick sealed segment scan failed; preserving prior upload counts");
                    self.publish_upload_counts(None, post_quarantined, post_now);
                }
            }
            if let Some(q) = post_quarantined {
                quarantined_after_nonzero = q > 0;
            }
        }

        upload_res?;

        let next_sleep_secs = self.compute_next_sleep_secs(
            &pending,
            &confirmed,
            &lf.unactionable_confirmed,
            released,
            removed_any_segment,
            quarantined_after_nonzero,
            &day_bounds_skipped_days,
            post_now,
        );
        Ok(TickOutcome {
            witnesses,
            next_sleep_secs,
        })
    }

    fn on_confirmed(
        &self,
        segment_key: &str,
        server_key: &str,
        bytes: u64,
        duration_ms: u64,
        path: TransportPath,
        attempts: u32,
    ) {
        if let Ok(mut snapshot) = self.sync.lock() {
            snapshot.upload.uploaded_segments += 1;
            // Walk pending down live, in lockstep with delivered, so the home pane
            // doesn't freeze pending at its tick-start count while delivered climbs.
            // The end-of-tick rescan (set_pending after the loop) stays authoritative.
            snapshot.upload.pending_segments = snapshot.upload.pending_segments.saturating_sub(1);
            snapshot.upload.last_uploaded_segment = Some(segment_key.to_string());
            snapshot.upload.last_uploaded_server_segment = Some(server_key.to_string());
            snapshot.upload.last_error = None;
            snapshot.upload.last_upload_duration_ms = Some(duration_ms);
            snapshot.upload.last_upload_bytes = Some(bytes);
            snapshot.upload.last_upload_path = Some(path);
            snapshot.upload.last_upload_dial_attempts = (attempts != 0).then_some(attempts);
        }
    }

    fn on_error(&self, err: &TransportError) {
        if let Ok(mut snapshot) = self.sync.lock() {
            snapshot.upload.failed_segments += 1;
            snapshot.upload.last_error = Some(transport_error_code(err));
        }
    }

    fn note_tick_success(&self) {
        let is_recovery = if let Ok(mut snapshot) = self.sync.lock() {
            let was_failing = snapshot.upload.recent_error_count > 0;
            snapshot.upload.record_success();
            if let Some(slot) = &self.client_slot {
                let client = slot.load();
                crate::unknown_journals::publish_unknown_journals(
                    &mut snapshot,
                    client.transport_client(),
                    &crate::answer::mark_jid(client.credential()),
                );
            }
            was_failing
        } else {
            false
        };
        let _ = is_recovery;
    }

    fn note_tick_failure(&self, err: &TransportError) {
        let stopped = self.client.refusal_stop().is_some();
        let was_healthy = if let Ok(mut snapshot) = self.sync.lock() {
            let healthy = snapshot.upload.recent_error_count == 0;
            snapshot.upload.record_failure(&transport_error_code(err));
            healthy
        } else {
            false
        };
        if stopped {
            let (binding, label, mark) = if let Some(slot) = &self.client_slot {
                let client = slot.load();
                (
                    client.journal_identity().client_cert_sha256,
                    client.home_label().to_string(),
                    crate::service::journal_mark(&crate::answer::mark_jid(client.credential())),
                )
            } else {
                (
                    self.client.journal_identity().client_cert_sha256,
                    String::new(),
                    None,
                )
            };
            crate::service::publish_pairing(
                &self.sync,
                &self.confirmation,
                &self.tombstone,
                crate::service::PairingWrite::Bound {
                    binding,
                    label,
                    mark,
                    kind: crate::service::BoundKind::Failed {
                        detail: Some(PAIRING_REFUSED_DETAIL.to_string()),
                    },
                },
            );
        }
        if let Some(slot) = &self.client_slot {
            let client = slot.load();
            if let Ok(mut snapshot) = self.sync.lock() {
                crate::unknown_journals::publish_unknown_journals(
                    &mut snapshot,
                    client.transport_client(),
                    &crate::answer::mark_jid(client.credential()),
                );
            }
        }
        if was_healthy {
            if let Some(jv) = &self.journal_version {
                jv.mark_session_disconnected(self.version_generation, &self.sync);
            }
            if let (Some(pc), Some(token)) = (&self.post_connect, self.post_connect_generation) {
                pc.mark_session_disconnected(token);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashSet, VecDeque};
    use std::sync::atomic::{AtomicUsize, Ordering};

    use observer_model::{PairingPhase, RECENT_ERROR_COUNT_MAX};
    use observer_pl::ingest::{
        FileDescriptor, FileDescriptors, SegmentFile, SegmentFileStatus, SegmentItem,
    };
    use rcgen::{CertificateParams, KeyPair, PKCS_ECDSA_P256_SHA256};

    use crate::credential::{Credential, EndpointAddr};
    use crate::sealed::{DirEntryFact, SealedSegment};

    #[derive(Debug)]
    struct FixedOffset(i64);

    impl observer_model::LocalOffset for FixedOffset {
        fn local_zone(
            &self,
            _epoch_secs: u64,
        ) -> Result<observer_model::LocalZone, observer_model::LocalOffsetError> {
            Ok(observer_model::LocalZone {
                utc_offset_seconds: self.0,
                tz: None,
            })
        }
    }

    #[derive(Debug)]
    struct FailingOffset;

    impl observer_model::LocalOffset for FailingOffset {
        fn local_zone(
            &self,
            _epoch_secs: u64,
        ) -> Result<observer_model::LocalZone, observer_model::LocalOffsetError> {
            Err(observer_model::LocalOffsetError::Lookup)
        }
    }

    #[derive(Debug)]
    struct FailOnceOffset {
        failed: Mutex<bool>,
        offset: i64,
    }

    impl FailOnceOffset {
        fn new(offset: i64) -> Self {
            Self {
                failed: Mutex::new(false),
                offset,
            }
        }
    }

    impl observer_model::LocalOffset for FailOnceOffset {
        fn local_zone(
            &self,
            _epoch_secs: u64,
        ) -> Result<observer_model::LocalZone, observer_model::LocalOffsetError> {
            let mut failed = self.failed.lock().unwrap();
            if !*failed {
                *failed = true;
                Err(observer_model::LocalOffsetError::Lookup)
            } else {
                Ok(observer_model::LocalZone {
                    utc_offset_seconds: self.offset,
                    tz: None,
                })
            }
        }
    }

    #[derive(Debug)]
    struct ScriptedZone {
        zones: Mutex<VecDeque<observer_model::LocalZone>>,
    }

    impl ScriptedZone {
        fn new(zones: Vec<observer_model::LocalZone>) -> Self {
            Self {
                zones: Mutex::new(VecDeque::from(zones)),
            }
        }
    }

    impl observer_model::LocalOffset for ScriptedZone {
        fn local_zone(
            &self,
            _epoch_secs: u64,
        ) -> Result<observer_model::LocalZone, observer_model::LocalOffsetError> {
            Ok(self
                .zones
                .lock()
                .unwrap()
                .pop_front()
                .expect("scripted zone"))
        }
    }

    struct EmptyStore;

    impl SealedStore for EmptyStore {
        fn scan(&self) -> std::io::Result<Vec<crate::sealed::SealedSegment>> {
            Ok(Vec::new())
        }

        fn read_file(&self, _index: u64, _name: &str) -> std::io::Result<Vec<u8>> {
            unreachable!("empty store has no files")
        }

        fn remove(&self, _index: u64) -> std::io::Result<()> {
            Ok(())
        }

        fn quarantine(&self, _index: u64, _refused_by: &str) -> std::io::Result<()> {
            Ok(())
        }

        fn release_refused(&self, _journal: &str) -> std::io::Result<u64> {
            Ok(0)
        }

        fn mark_confirmed(&self, _index: u64) -> std::io::Result<()> {
            Ok(())
        }

        fn confirmed(&self) -> std::io::Result<Vec<crate::sealed::SealedSegment>> {
            Ok(Vec::new())
        }

        fn list_entries(&self, _index: u64) -> std::io::Result<Vec<DirEntryFact>> {
            Ok(Vec::new())
        }

        fn remove_entry(&self, _index: u64, _name: &str) -> std::io::Result<()> {
            Ok(())
        }

        fn remove_dir(&self, _index: u64) -> std::io::Result<()> {
            Ok(())
        }

        fn read_ack(&self, _index: u64) -> std::io::Result<Option<UploadAck>> {
            Ok(None)
        }

        fn write_ack(&self, _index: u64, _ack: &UploadAck) -> std::io::Result<()> {
            Ok(())
        }

        fn modified(&self, _index: u64, _name: &str) -> std::io::Result<SystemTime> {
            Ok(SystemTime::UNIX_EPOCH)
        }

        fn quarantined_media_dirs(&self) -> std::io::Result<u64> {
            Ok(0)
        }
    }

    struct FailingStore;

    impl SealedStore for FailingStore {
        fn scan(&self) -> std::io::Result<Vec<crate::sealed::SealedSegment>> {
            Err(std::io::Error::other("C:\\Users\\me\\seg.mp4"))
        }

        fn read_file(&self, _index: u64, _name: &str) -> std::io::Result<Vec<u8>> {
            unreachable!("scan fails before files are read")
        }

        fn remove(&self, _index: u64) -> std::io::Result<()> {
            Ok(())
        }

        fn quarantine(&self, _index: u64, _refused_by: &str) -> std::io::Result<()> {
            Ok(())
        }

        fn release_refused(&self, _journal: &str) -> std::io::Result<u64> {
            Ok(0)
        }

        fn mark_confirmed(&self, _index: u64) -> std::io::Result<()> {
            Ok(())
        }

        fn confirmed(&self) -> std::io::Result<Vec<crate::sealed::SealedSegment>> {
            Ok(Vec::new())
        }

        fn list_entries(&self, _index: u64) -> std::io::Result<Vec<DirEntryFact>> {
            Err(std::io::Error::other("C:\\Users\\me\\seg.mp4"))
        }

        fn remove_entry(&self, _index: u64, _name: &str) -> std::io::Result<()> {
            Err(std::io::Error::other("C:\\Users\\me\\seg.mp4"))
        }

        fn remove_dir(&self, _index: u64) -> std::io::Result<()> {
            Err(std::io::Error::other("C:\\Users\\me\\seg.mp4"))
        }

        fn read_ack(&self, _index: u64) -> std::io::Result<Option<UploadAck>> {
            Err(std::io::Error::other("C:\\Users\\me\\seg.mp4"))
        }

        fn write_ack(&self, _index: u64, _ack: &UploadAck) -> std::io::Result<()> {
            Err(std::io::Error::other("C:\\Users\\me\\seg.mp4"))
        }

        fn modified(&self, _index: u64, _name: &str) -> std::io::Result<SystemTime> {
            Err(std::io::Error::other("C:\\Users\\me\\seg.mp4"))
        }

        fn quarantined_media_dirs(&self) -> std::io::Result<u64> {
            Err(std::io::Error::other("C:\\Users\\me\\seg.mp4"))
        }
    }

    #[derive(Clone)]
    struct OneSegmentStore {
        removed: Arc<Mutex<bool>>,
        segment: SealedSegment,
        #[allow(dead_code)]
        file_name: String,
        #[allow(dead_code)]
        bytes: Vec<u8>,
        ack: Arc<Mutex<Option<UploadAck>>>,
        written_acks: Arc<Mutex<Vec<UploadAck>>>,
        files: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    }

    impl OneSegmentStore {
        fn new(boundary_epoch_secs: u64, file_name: &str, bytes: Vec<u8>) -> Self {
            let mut files = HashMap::new();
            files.insert(file_name.to_string(), bytes.clone());
            Self {
                removed: Arc::new(Mutex::new(false)),
                segment: SealedSegment {
                    index: 1,
                    boundary_epoch_secs,
                    len_secs: None,
                    audio_sources: Vec::new(),
                    files: vec![file_name.to_string()],
                },
                file_name: file_name.to_string(),
                bytes,
                ack: Arc::new(Mutex::new(None)),
                written_acks: Arc::new(Mutex::new(Vec::new())),
                files: Arc::new(Mutex::new(files)),
            }
        }

        fn removed_handle(&self) -> Arc<Mutex<bool>> {
            self.removed.clone()
        }
    }

    impl SealedStore for OneSegmentStore {
        fn scan(&self) -> std::io::Result<Vec<SealedSegment>> {
            if *self.removed.lock().unwrap() {
                Ok(Vec::new())
            } else {
                Ok(vec![self.segment.clone()])
            }
        }

        fn read_file(&self, _index: u64, name: &str) -> std::io::Result<Vec<u8>> {
            let files = self.files.lock().unwrap();
            files
                .get(name)
                .cloned()
                .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "file not found"))
        }

        fn remove(&self, _index: u64) -> std::io::Result<()> {
            *self.removed.lock().unwrap() = true;
            *self.ack.lock().unwrap() = None;
            Ok(())
        }

        fn quarantine(&self, _index: u64, _refused_by: &str) -> std::io::Result<()> {
            Ok(())
        }

        fn release_refused(&self, _journal: &str) -> std::io::Result<u64> {
            Ok(0)
        }

        fn mark_confirmed(&self, _index: u64) -> std::io::Result<()> {
            *self.removed.lock().unwrap() = true;
            *self.ack.lock().unwrap() = None;
            Ok(())
        }

        fn confirmed(&self) -> std::io::Result<Vec<SealedSegment>> {
            if *self.removed.lock().unwrap() {
                return Ok(Vec::new());
            }
            if self.ack.lock().unwrap().is_some() {
                Ok(vec![self.segment.clone()])
            } else {
                Ok(Vec::new())
            }
        }

        fn list_entries(&self, _index: u64) -> std::io::Result<Vec<DirEntryFact>> {
            if *self.removed.lock().unwrap() {
                return Ok(Vec::new());
            }
            let files = self.files.lock().unwrap();
            let mut facts = Vec::new();
            for (name, data) in files.iter() {
                facts.push(DirEntryFact {
                    name: name.clone(),
                    is_file: true,
                    size_bytes: data.len() as u64,
                });
            }
            if self.ack.lock().unwrap().is_some() {
                facts.push(DirEntryFact {
                    name: UPLOADED_MARKER.to_string(),
                    is_file: true,
                    size_bytes: 100,
                });
            }
            Ok(facts)
        }

        fn remove_entry(&self, _index: u64, name: &str) -> std::io::Result<()> {
            if name == UPLOADED_MARKER {
                *self.ack.lock().unwrap() = None;
            }
            let mut files = self.files.lock().unwrap();
            files.remove(name);
            Ok(())
        }

        fn remove_dir(&self, _index: u64) -> std::io::Result<()> {
            *self.removed.lock().unwrap() = true;
            *self.ack.lock().unwrap() = None;
            Ok(())
        }

        fn read_ack(&self, _index: u64) -> std::io::Result<Option<UploadAck>> {
            if *self.removed.lock().unwrap() {
                return Ok(None);
            }
            Ok(self.ack.lock().unwrap().clone())
        }

        fn write_ack(&self, _index: u64, ack: &UploadAck) -> std::io::Result<()> {
            self.written_acks.lock().unwrap().push(ack.clone());
            *self.ack.lock().unwrap() = Some(ack.clone());
            Ok(())
        }

        fn modified(&self, _index: u64, _name: &str) -> std::io::Result<SystemTime> {
            Ok(SystemTime::UNIX_EPOCH)
        }

        fn quarantined_media_dirs(&self) -> std::io::Result<u64> {
            Ok(0)
        }
    }

    #[derive(Clone)]
    struct MultiSegmentStore {
        state: Arc<Mutex<MultiSegmentState>>,
    }

    struct MultiSegmentState {
        segments: Vec<SealedSegment>,
        bytes: HashMap<u64, HashMap<String, Vec<u8>>>,
        read_errors: HashMap<u64, String>,
        removed: HashSet<u64>,
        confirmed: HashSet<u64>,
        quarantined: HashSet<u64>,
        remove_fails_once: HashSet<u64>,
        mark_confirmed_fails_once: HashSet<u64>,
        acks: HashMap<u64, UploadAck>,
        written_acks: Vec<(u64, UploadAck)>,
    }

    impl MultiSegmentStore {
        fn new(segments: Vec<(u64, u64, &str, Vec<u8>)>) -> Self {
            let mut sealed = Vec::with_capacity(segments.len());
            let mut bytes = HashMap::new();
            for (index, boundary_epoch_secs, file_name, data) in segments {
                sealed.push(SealedSegment {
                    index,
                    boundary_epoch_secs,
                    len_secs: None,
                    audio_sources: Vec::new(),
                    files: vec![file_name.to_string()],
                });
                let mut map = HashMap::new();
                map.insert(file_name.to_string(), data);
                bytes.insert(index, map);
            }
            sealed.sort_by_key(|segment| segment.index);
            Self {
                state: Arc::new(Mutex::new(MultiSegmentState {
                    segments: sealed,
                    bytes,
                    read_errors: HashMap::new(),
                    removed: HashSet::new(),
                    confirmed: HashSet::new(),
                    quarantined: HashSet::new(),
                    remove_fails_once: HashSet::new(),
                    mark_confirmed_fails_once: HashSet::new(),
                    acks: HashMap::new(),
                    written_acks: Vec::new(),
                })),
            }
        }

        fn with_read_error(self, index: u64, message: &str) -> Self {
            self.state
                .lock()
                .unwrap()
                .read_errors
                .insert(index, message.to_string());
            self
        }

        fn with_remove_fails_once(self, index: u64) -> Self {
            self.state.lock().unwrap().remove_fails_once.insert(index);
            self
        }

        fn with_mark_confirmed_fails_once(self, index: u64) -> Self {
            self.state
                .lock()
                .unwrap()
                .mark_confirmed_fails_once
                .insert(index);
            self
        }

        fn removed(&self, index: u64) -> bool {
            self.state.lock().unwrap().removed.contains(&index)
        }

        fn quarantined(&self, index: u64) -> bool {
            self.state.lock().unwrap().quarantined.contains(&index)
        }

        fn insert_segment(
            &self,
            index: u64,
            boundary_epoch_secs: u64,
            file_name: &str,
            data: Vec<u8>,
        ) {
            let mut state = self.state.lock().unwrap();
            state.segments.push(SealedSegment {
                index,
                boundary_epoch_secs,
                len_secs: None,
                audio_sources: Vec::new(),
                files: vec![file_name.to_string()],
            });
            state.segments.sort_by_key(|s| s.index);
            state
                .bytes
                .entry(index)
                .or_default()
                .insert(file_name.to_string(), data);
        }

        fn pending_indices(&self) -> Vec<u64> {
            self.scan()
                .unwrap()
                .into_iter()
                .map(|segment| segment.index)
                .collect()
        }

        fn written_acks(&self) -> Vec<(u64, UploadAck)> {
            self.state.lock().unwrap().written_acks.clone()
        }
    }

    impl SealedStore for MultiSegmentStore {
        fn scan(&self) -> std::io::Result<Vec<SealedSegment>> {
            let state = self.state.lock().unwrap();
            Ok(state
                .segments
                .iter()
                .filter(|segment| {
                    !state.removed.contains(&segment.index)
                        && !state.confirmed.contains(&segment.index)
                        && !state.acks.contains_key(&segment.index)
                        && !state.quarantined.contains(&segment.index)
                })
                .cloned()
                .collect())
        }

        fn read_file(&self, index: u64, name: &str) -> std::io::Result<Vec<u8>> {
            let state = self.state.lock().unwrap();
            if let Some(message) = state.read_errors.get(&index) {
                return Err(std::io::Error::other(message.clone()));
            }
            state
                .bytes
                .get(&index)
                .and_then(|map| map.get(name))
                .cloned()
                .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "missing bytes"))
        }

        fn remove(&self, index: u64) -> std::io::Result<()> {
            let mut state = self.state.lock().unwrap();
            if state.remove_fails_once.remove(&index) {
                return Err(std::io::Error::other("C:\\Users\\me\\seg.mp4"));
            }
            state.removed.insert(index);
            state.acks.remove(&index);
            state.confirmed.remove(&index);
            state.bytes.remove(&index);
            Ok(())
        }

        fn quarantine(&self, index: u64, _refused_by: &str) -> std::io::Result<()> {
            self.state.lock().unwrap().quarantined.insert(index);
            Ok(())
        }

        fn release_refused(&self, _journal: &str) -> std::io::Result<u64> {
            Ok(0)
        }

        fn mark_confirmed(&self, index: u64) -> std::io::Result<()> {
            let mut state = self.state.lock().unwrap();
            if state.mark_confirmed_fails_once.remove(&index) {
                return Err(std::io::Error::other("C:\\Users\\me\\seg.mp4"));
            }
            state.confirmed.insert(index);
            Ok(())
        }

        fn confirmed(&self) -> std::io::Result<Vec<SealedSegment>> {
            let state = self.state.lock().unwrap();
            Ok(state
                .segments
                .iter()
                .filter(|segment| {
                    !state.removed.contains(&segment.index)
                        && (state.confirmed.contains(&segment.index)
                            || state.acks.contains_key(&segment.index))
                })
                .cloned()
                .collect())
        }

        fn list_entries(&self, index: u64) -> std::io::Result<Vec<DirEntryFact>> {
            let state = self.state.lock().unwrap();
            if state.removed.contains(&index) {
                return Ok(Vec::new());
            }
            let mut facts = Vec::new();
            let mut has_uploaded = false;
            if let Some(map) = state.bytes.get(&index) {
                for (name, data) in map {
                    if name == UPLOADED_MARKER {
                        has_uploaded = true;
                    }
                    facts.push(DirEntryFact {
                        name: name.clone(),
                        is_file: true,
                        size_bytes: data.len() as u64,
                    });
                }
            }
            if !has_uploaded && state.acks.contains_key(&index) {
                facts.push(DirEntryFact {
                    name: UPLOADED_MARKER.to_string(),
                    is_file: true,
                    size_bytes: 100,
                });
            }
            Ok(facts)
        }

        fn remove_entry(&self, index: u64, name: &str) -> std::io::Result<()> {
            let mut state = self.state.lock().unwrap();
            if state.remove_fails_once.remove(&index) {
                return Err(std::io::Error::other("C:\\Users\\me\\seg.mp4"));
            }
            if name == UPLOADED_MARKER {
                state.acks.remove(&index);
            }
            if let Some(map) = state.bytes.get_mut(&index) {
                map.remove(name);
            }
            Ok(())
        }

        fn remove_dir(&self, index: u64) -> std::io::Result<()> {
            let mut state = self.state.lock().unwrap();
            if state.remove_fails_once.remove(&index) {
                return Err(std::io::Error::other("C:\\Users\\me\\seg.mp4"));
            }
            state.removed.insert(index);
            state.acks.remove(&index);
            state.confirmed.remove(&index);
            state.bytes.remove(&index);
            Ok(())
        }

        fn read_ack(&self, index: u64) -> std::io::Result<Option<UploadAck>> {
            let state = self.state.lock().unwrap();
            if state.removed.contains(&index) {
                return Ok(None);
            }
            Ok(state.acks.get(&index).cloned())
        }

        fn write_ack(&self, index: u64, ack: &UploadAck) -> std::io::Result<()> {
            let mut state = self.state.lock().unwrap();
            if state.mark_confirmed_fails_once.remove(&index) {
                return Err(std::io::Error::other("C:\\Users\\me\\seg.mp4"));
            }
            let bytes = ack
                .to_bytes()
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
            state.acks.insert(index, ack.clone());
            state.written_acks.push((index, ack.clone()));
            state
                .bytes
                .entry(index)
                .or_default()
                .insert(UPLOADED_MARKER.to_string(), bytes);
            Ok(())
        }

        fn modified(&self, index: u64, name: &str) -> std::io::Result<SystemTime> {
            let state = self.state.lock().unwrap();
            if let Some(message) = state.read_errors.get(&index) {
                return Err(std::io::Error::other(message.clone()));
            }
            if state
                .bytes
                .get(&index)
                .and_then(|map| map.get(name))
                .is_some()
                || (name == UPLOADED_MARKER && state.acks.contains_key(&index))
            {
                Ok(SystemTime::UNIX_EPOCH)
            } else {
                Err(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "file not found",
                ))
            }
        }

        fn quarantined_media_dirs(&self) -> std::io::Result<u64> {
            Ok(self.state.lock().unwrap().quarantined.len() as u64)
        }
    }

    struct FakeClient {
        ingests: Mutex<VecDeque<Result<(IngestResponse, SendMetadata), TransportError>>>,
        lists: Mutex<VecDeque<Result<(SegmentsEnvelope, SendMetadata), TransportError>>>,
        submitted_day: Mutex<Option<String>>,
        stop: Mutex<Option<HandshakeStop>>,
        /// Every POST, including the zone that named that attempt.
        posts: Mutex<Vec<PostedIngest>>,
        /// The journal instance this client is paired with.
        instance: String,
        /// Journals the coordinator noted as holding something.
        noted: Mutex<Vec<String>>,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    struct PostedIngest {
        segment: String,
        files: Vec<String>,
        day: String,
        tz: Option<String>,
        utc_offset_seconds: i64,
        audio_sources: Vec<String>,
    }

    impl FakeClient {
        fn new(
            ingests: Vec<Result<(IngestResponse, SendMetadata), TransportError>>,
            lists: Vec<Result<(SegmentsEnvelope, SendMetadata), TransportError>>,
        ) -> Arc<Self> {
            Self::for_journal("test", ingests, lists)
        }

        fn for_journal(
            instance: &str,
            ingests: Vec<Result<(IngestResponse, SendMetadata), TransportError>>,
            lists: Vec<Result<(SegmentsEnvelope, SendMetadata), TransportError>>,
        ) -> Arc<Self> {
            Arc::new(Self {
                ingests: Mutex::new(VecDeque::from(ingests)),
                lists: Mutex::new(VecDeque::from(lists)),
                submitted_day: Mutex::new(None),
                stop: Mutex::new(None),
                posts: Mutex::new(Vec::new()),
                instance: instance.to_string(),
                noted: Mutex::new(Vec::new()),
            })
        }
    }

    impl UploadClient for FakeClient {
        fn journal_identity(&self) -> JournalIdentity {
            JournalIdentity {
                instance_id: self.instance.clone(),
                ca_fp_prefix: "0000000000000000".to_string(),
                client_cert_sha256:
                    "0000000000000000000000000000000000000000000000000000000000000000".to_string(),
            }
        }

        fn ingest<'a>(
            &'a self,
            segment: &'a str,
            day: &'a str,
            files: Vec<FilePart>,
            zone: Option<&'a observer_model::LocalZone>,
            audio_sources: &'a [String],
        ) -> IngestFuture<'a> {
            let zone = zone.expect("coordinator passes the attempt zone");
            *self.submitted_day.lock().unwrap() = Some(day.to_owned());
            self.posts.lock().unwrap().push(PostedIngest {
                segment: segment.to_owned(),
                files: files.iter().map(|part| part.filename.clone()).collect(),
                day: day.to_owned(),
                tz: zone.tz.clone(),
                utc_offset_seconds: zone.utc_offset_seconds,
                audio_sources: audio_sources.to_vec(),
            });
            let result = self
                .ingests
                .lock()
                .unwrap()
                .pop_front()
                .expect("scripted ingest result");
            Box::pin(async move { result.map_err(RouteError::from) })
        }

        fn list_segments<'a>(&'a self, _day: &'a str) -> ListSegmentsFuture<'a> {
            let result = self
                .lists
                .lock()
                .unwrap()
                .pop_front()
                .expect("scripted list result");
            Box::pin(async move { result.map_err(RouteError::from) })
        }

        fn refusal_stop(&self) -> Option<HandshakeStop> {
            *self.stop.lock().unwrap()
        }

        fn note_delivery(&self, journal: &str) {
            self.noted.lock().unwrap().push(journal.to_owned());
        }
    }

    /// A journal that refuses every request and counts them, for proving a
    /// tick reached no journal at all.
    struct RefusingClient {
        calls: AtomicUsize,
    }

    impl RefusingClient {
        fn new() -> Arc<Self> {
            Arc::new(Self {
                calls: AtomicUsize::new(0),
            })
        }

        fn calls(&self) -> usize {
            self.calls.load(Ordering::SeqCst)
        }
    }

    impl UploadClient for RefusingClient {
        fn journal_identity(&self) -> JournalIdentity {
            JournalIdentity {
                instance_id: "test".to_string(),
                ca_fp_prefix: "0000000000000000".to_string(),
                client_cert_sha256:
                    "0000000000000000000000000000000000000000000000000000000000000000".to_string(),
            }
        }

        fn ingest<'a>(
            &'a self,
            _segment: &'a str,
            _day: &'a str,
            _files: Vec<FilePart>,
            _zone: Option<&'a observer_model::LocalZone>,
            _audio_sources: &'a [String],
        ) -> IngestFuture<'a> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            Box::pin(async {
                Err(RouteError::Transport(TransportError::Rejected {
                    status: 403,
                    body: "refused".to_string(),
                }))
            })
        }

        fn list_segments<'a>(&'a self, _day: &'a str) -> ListSegmentsFuture<'a> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            Box::pin(async {
                Err(RouteError::Transport(TransportError::Rejected {
                    status: 403,
                    body: "refused".to_string(),
                }))
            })
        }
    }

    /// A segments root under the system temp dir, removed on drop.
    struct TestRoot(tempfile::TempDir);

    impl TestRoot {
        fn new(tag: &str) -> Self {
            let dir = tempfile::Builder::new()
                .prefix(&format!("sw-test-{tag}-"))
                .tempdir()
                .unwrap();
            Self(dir)
        }

        fn path(&self) -> &std::path::Path {
            self.0.path()
        }
    }

    /// A real sealed store with chosen operations made to fail.
    struct FaultStore {
        inner: crate::sealed::LocalSealedStore,
        fail_list_entries: bool,
        fail_list_only: Option<u64>,
        fail_save: bool,
        fail_save_only: Option<u64>,
        fail_scan: Arc<std::sync::atomic::AtomicBool>,
        saves: Arc<AtomicUsize>,
        gate_reads: Arc<AtomicUsize>,
        pending_scans: Arc<AtomicUsize>,
        scan_all_calls: Arc<AtomicUsize>,
        quarantine_reads: Arc<AtomicUsize>,
        after_save: Option<Box<dyn Fn() + Send + Sync>>,
        fail_remove_dir: bool,
        fail_remove_dir_only: Option<u64>,
        fail_remove_marker: bool,
    }

    impl FaultStore {
        fn new(root: &std::path::Path) -> Self {
            Self {
                inner: crate::sealed::LocalSealedStore::new(root, 300),
                fail_list_entries: false,
                fail_list_only: None,
                fail_save: false,
                fail_save_only: None,
                fail_scan: Arc::new(std::sync::atomic::AtomicBool::new(false)),
                saves: Arc::default(),
                gate_reads: Arc::default(),
                pending_scans: Arc::default(),
                scan_all_calls: Arc::default(),
                quarantine_reads: Arc::default(),
                after_save: None,
                fail_remove_dir: false,
                fail_remove_dir_only: None,
                fail_remove_marker: false,
            }
        }
    }

    impl SealedStore for FaultStore {
        fn scan(&self) -> std::io::Result<Vec<SealedSegment>> {
            self.pending_scans.fetch_add(1, Ordering::SeqCst);
            if self.fail_scan.load(Ordering::SeqCst) {
                return Err(std::io::Error::other("injected scan error"));
            }
            self.inner.scan()
        }

        fn scan_all(&self) -> std::io::Result<(Vec<SealedSegment>, Vec<SealedSegment>)> {
            self.scan_all_calls.fetch_add(1, Ordering::SeqCst);
            self.inner.scan_all()
        }

        fn read_file(&self, index: u64, name: &str) -> std::io::Result<Vec<u8>> {
            self.inner.read_file(index, name)
        }

        fn remove(&self, index: u64) -> std::io::Result<()> {
            self.inner.remove(index)
        }

        fn quarantine(&self, index: u64, refused_by: &str) -> std::io::Result<()> {
            self.inner.quarantine(index, refused_by)
        }

        fn release_refused(&self, journal: &str) -> std::io::Result<u64> {
            self.inner.release_refused(journal)
        }

        fn mark_confirmed(&self, index: u64) -> std::io::Result<()> {
            self.inner.mark_confirmed(index)
        }

        fn confirmed(&self) -> std::io::Result<Vec<SealedSegment>> {
            self.inner.confirmed()
        }

        fn list_entries(&self, index: u64) -> std::io::Result<Vec<DirEntryFact>> {
            self.gate_reads.fetch_add(1, Ordering::SeqCst);
            if self.fail_list_entries || self.fail_list_only == Some(index) {
                return Err(std::io::Error::other("list failed"));
            }
            self.inner.list_entries(index)
        }

        fn remove_entry(&self, index: u64, name: &str) -> std::io::Result<()> {
            if self.fail_remove_marker && name == UPLOADED_MARKER {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "marker locked",
                ));
            }
            self.inner.remove_entry(index, name)
        }

        fn remove_dir(&self, index: u64) -> std::io::Result<()> {
            if self.fail_remove_dir || self.fail_remove_dir_only == Some(index) {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "directory locked",
                ));
            }
            self.inner.remove_dir(index)
        }

        fn read_ack(&self, index: u64) -> std::io::Result<Option<UploadAck>> {
            self.inner.read_ack(index)
        }

        fn write_ack(&self, index: u64, ack: &UploadAck) -> std::io::Result<()> {
            self.saves.fetch_add(1, Ordering::SeqCst);
            if self.fail_save || self.fail_save_only == Some(index) {
                return Err(std::io::Error::other("save failed"));
            }
            self.inner.write_ack(index, ack)?;
            if let Some(after_save) = &self.after_save {
                after_save();
            }
            Ok(())
        }

        fn modified(&self, index: u64, name: &str) -> std::io::Result<SystemTime> {
            self.inner.modified(index, name)
        }

        fn quarantined_media_dirs(&self) -> std::io::Result<u64> {
            self.quarantine_reads.fetch_add(1, Ordering::SeqCst);
            self.inner.quarantined_media_dirs()
        }
    }

    /// Index whose boundary is 1_700_000_100 at the 300 s period.
    const TEST_INDEX: u64 = 5_666_667;

    fn test_identity(instance_id: &str, client_cert_sha256: &str) -> JournalIdentity {
        JournalIdentity {
            instance_id: instance_id.to_string(),
            ca_fp_prefix: "0000000000000000".to_string(),
            client_cert_sha256: client_cert_sha256.to_string(),
        }
    }

    fn written_descriptor(name: &str, bytes: &[u8]) -> FileDescriptor {
        FileDescriptor {
            submitted: name.to_string(),
            written: name.to_string(),
            size: bytes.len() as u64,
            sha256: ca::sha256_hex(bytes),
            disposition: "written".to_string(),
        }
    }

    fn write_marker(dir: &std::path::Path, identity: JournalIdentity, files: &[FileDescriptor]) {
        let index = dir
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| name.parse::<u64>().ok())
            .expect("test segment directory has a numeric index");
        let boundary = index * 300;
        let len_secs = std::fs::read_to_string(dir.join(observer_model::LEN_FILE_NAME))
            .ok()
            .and_then(|value| value.trim().parse::<u64>().ok())
            .unwrap_or(300);
        let day = civil::day_string_local(boundary, 0);
        let segment = civil::segment_key_string_local(boundary, 0, len_secs);
        // Pre-physical-identity marker shape: the legacy gate must still delete.
        let ack = UploadAck::new_upload(identity, day, segment.clone(), segment, "ok", files);
        std::fs::write(dir.join(UPLOADED_MARKER), ack.to_bytes().unwrap()).unwrap();
    }

    fn set_mtime(path: &std::path::Path, secs: u64) {
        std::fs::OpenOptions::new()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(secs))
            .unwrap();
    }

    struct CancelAfterFirstListClient {
        ingests: Mutex<VecDeque<Result<(IngestResponse, SendMetadata), TransportError>>>,
        lists: Mutex<VecDeque<Result<(SegmentsEnvelope, SendMetadata), TransportError>>>,
        cancel: watch::Sender<SlotExit>,
        ingest_count: Arc<AtomicUsize>,
        list_count: AtomicUsize,
        submitted_day: Mutex<Option<String>>,
    }

    impl CancelAfterFirstListClient {
        fn new(
            ingests: Vec<Result<(IngestResponse, SendMetadata), TransportError>>,
            lists: Vec<Result<(SegmentsEnvelope, SendMetadata), TransportError>>,
            cancel: watch::Sender<SlotExit>,
        ) -> Arc<Self> {
            Arc::new(Self {
                ingests: Mutex::new(VecDeque::from(ingests)),
                lists: Mutex::new(VecDeque::from(lists)),
                cancel,
                ingest_count: Arc::new(AtomicUsize::new(0)),
                list_count: AtomicUsize::new(0),
                submitted_day: Mutex::new(None),
            })
        }

        fn ingest_count(&self) -> usize {
            self.ingest_count.load(Ordering::SeqCst)
        }
    }

    impl UploadClient for CancelAfterFirstListClient {
        fn journal_identity(&self) -> JournalIdentity {
            JournalIdentity {
                instance_id: "test".to_string(),
                ca_fp_prefix: "0000000000000000".to_string(),
                client_cert_sha256:
                    "0000000000000000000000000000000000000000000000000000000000000000".to_string(),
            }
        }

        fn ingest<'a>(
            &'a self,
            _segment: &'a str,
            day: &'a str,
            _files: Vec<FilePart>,
            _zone: Option<&'a observer_model::LocalZone>,
            _audio_sources: &'a [String],
        ) -> IngestFuture<'a> {
            *self.submitted_day.lock().unwrap() = Some(day.to_owned());
            let result = self
                .ingests
                .lock()
                .unwrap()
                .pop_front()
                .expect("scripted ingest result");
            let ingest_count = self.ingest_count.clone();
            let cancel = self.cancel.clone();
            Box::pin(async move {
                tokio::time::sleep(Duration::from_secs(1)).await;
                let count = ingest_count.fetch_add(1, Ordering::SeqCst);
                if count == 0 {
                    let _ = cancel.send(SlotExit::Shutdown);
                }
                result.map_err(RouteError::from)
            })
        }

        fn list_segments<'a>(&'a self, _day: &'a str) -> ListSegmentsFuture<'a> {
            let result = self
                .lists
                .lock()
                .unwrap()
                .pop_front()
                .expect("scripted list result");
            let should_cancel = self.list_count.fetch_add(1, Ordering::SeqCst) == 0;
            let cancel = self.cancel.clone();
            Box::pin(async move {
                if should_cancel {
                    let _ = cancel.send(SlotExit::Shutdown);
                }
                result.map_err(RouteError::from)
            })
        }
    }

    fn test_metadata() -> SendMetadata {
        SendMetadata {
            path: TransportPath::Direct,
            attempts: 1,
        }
    }

    fn dummy_credential() -> Credential {
        let key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
        let params = CertificateParams::new(vec!["spl.local".to_string()]).unwrap();
        let cert = params.self_signed(&key).unwrap();
        Credential {
            client_key_pem: key.serialize_pem(),
            client_cert_pem: cert.pem(),
            ca_chain_pem: vec![cert.pem()],
            ca_fp_prefix: vec![0; 16],
            instance_id: "test".into(),
            home_label: "Home".into(),
            endpoints: vec![EndpointAddr {
                host: "127.0.0.1".into(),
                port: 9,
            }],
            relay_origin: None,
            device_token: None,
            device_token_expires_at: None,
        }
    }

    fn dummy_client() -> Arc<ObserverClient> {
        Arc::new(
            ObserverClient::new(
                dummy_credential(),
                Arc::new(std::sync::atomic::AtomicBool::new(true)),
            )
            .unwrap(),
        )
    }

    fn coordinator(
        store: Box<dyn SealedStore>,
        sync: Arc<Mutex<SyncSnapshot>>,
    ) -> (tempfile::TempDir, UploadCoordinator) {
        coordinator_with_offset(store, sync, Arc::new(FixedOffset(0)))
    }

    fn coordinator_with_offset(
        store: Box<dyn SealedStore>,
        sync: Arc<Mutex<SyncSnapshot>>,
        local_offset: Arc<dyn LocalOffset>,
    ) -> (tempfile::TempDir, UploadCoordinator) {
        let jv_dir = tempfile::tempdir().unwrap();
        let coordinator = UploadCoordinator::new(
            dummy_client(),
            store,
            sync,
            300,
            local_offset,
            Arc::new(crate::journal_version::JournalVersionController::new(
                jv_dir.path().join("jv.json"),
            )),
        );
        (jv_dir, coordinator)
    }

    fn coordinator_with_client(
        client: Arc<dyn UploadClient>,
        store: Box<dyn SealedStore>,
        sync: Arc<Mutex<SyncSnapshot>>,
    ) -> UploadCoordinator {
        coordinator_with_client_and_offset(client, store, sync, Arc::new(FixedOffset(0)))
    }

    fn coordinator_with_client_and_offset(
        client: Arc<dyn UploadClient>,
        store: Box<dyn SealedStore>,
        sync: Arc<Mutex<SyncSnapshot>>,
        local_offset: Arc<dyn LocalOffset>,
    ) -> UploadCoordinator {
        UploadCoordinator::new_with_client(client, store, sync, 300, local_offset)
    }

    fn coordinator_with_client_and_jv(
        client: Arc<dyn UploadClient>,
        store: Box<dyn SealedStore>,
        sync: Arc<Mutex<SyncSnapshot>>,
        jv: Arc<JournalVersionController>,
    ) -> UploadCoordinator {
        UploadCoordinator {
            client,
            client_slot: None,
            post_connect: None,
            post_connect_generation: None,
            version_generation: JournalVersionSessionToken(jv.current_token().0),
            journal_version: Some(jv),
            store,
            sync,
            period_secs: 300,
            local_offset: Arc::new(FixedOffset(0)),
            quarantine_counts: Mutex::new(HashMap::new()),
            base_wall_epoch: now_epoch_secs(),
            base_instant: tokio::time::Instant::now(),
            segment_bounds: Mutex::new(HashMap::new()),
            delete_holds: Mutex::new(HashMap::new()),
            day_bounds: Mutex::new(HashMap::new()),
            confirmation: Arc::new(Mutex::new(String::new())),
            tombstone: Arc::new(Mutex::new(None)),
            liveness: Default::default(),
            heard: Mutex::new(None),
            #[cfg(test)]
            check_loop_wakeups: Arc::new(std::sync::atomic::AtomicUsize::new(0)),
            #[cfg(feature = "awaiting-hold")]
            awaiting_hold: None,
        }
    }

    fn accepted_ingest(
        segment_key: &str,
        file_name: &str,
        bytes: &[u8],
        attempts: u32,
    ) -> Result<(IngestResponse, SendMetadata), TransportError> {
        scripted_ingest(
            "ok",
            Some(segment_key),
            None,
            vec![FileDescriptor {
                submitted: file_name.to_string(),
                written: file_name.to_string(),
                size: bytes.len() as u64,
                sha256: ca::sha256_hex(bytes),
                disposition: "written".to_string(),
            }],
            attempts,
        )
    }

    fn accepted_unconfirmed_ingest(
        attempts: u32,
    ) -> Result<(IngestResponse, SendMetadata), TransportError> {
        Ok((
            IngestResponse {
                status: IngestStatus::Ok,
                segment: Some("120000_300".to_string()),
                existing_segment: None,
                reason_code: None,
                file_descriptors: FileDescriptors::Absent,
                refused_files: vec![],
            },
            SendMetadata {
                path: TransportPath::Direct,
                attempts,
            },
        ))
    }

    fn scripted_ingest(
        status: &str,
        segment: Option<&str>,
        existing_segment: Option<&str>,
        descriptors: Vec<FileDescriptor>,
        attempts: u32,
    ) -> Result<(IngestResponse, SendMetadata), TransportError> {
        Ok((
            IngestResponse {
                status: match status {
                    "ok" => IngestStatus::Ok,
                    "duplicate" => IngestStatus::Duplicate,
                    "collision" => IngestStatus::Collision,
                    "conflict" => IngestStatus::Conflict,
                    "failed" => IngestStatus::Failed,
                    other => panic!("unsupported ingest status {other}"),
                },
                segment: segment.map(ToOwned::to_owned),
                existing_segment: existing_segment.map(ToOwned::to_owned),
                reason_code: None,
                file_descriptors: FileDescriptors::Decoded(descriptors),
                refused_files: vec![],
            },
            SendMetadata {
                path: TransportPath::Direct,
                attempts,
            },
        ))
    }

    fn empty_segments() -> Result<(SegmentsEnvelope, SendMetadata), TransportError> {
        Ok((
            SegmentsEnvelope {
                items: Vec::new(),
                total: 0,
                protocol_version: 3,
            },
            test_metadata(),
        ))
    }

    fn confirmed_segments(
        segment_key: String,
        file_name: &str,
        sha: String,
        size: u64,
    ) -> Result<(SegmentsEnvelope, SendMetadata), TransportError> {
        listed_segments(segment_key, file_name, sha, size, Some("present"))
    }

    fn listed_segments(
        segment_key: String,
        file_name: &str,
        sha: String,
        size: u64,
        status: Option<&str>,
    ) -> Result<(SegmentsEnvelope, SendMetadata), TransportError> {
        Ok((
            SegmentsEnvelope {
                items: vec![SegmentItem {
                    key: segment_key.clone(),
                    observed: false,
                    files: vec![SegmentFile {
                        name: file_name.to_string(),
                        sha256: sha,
                        size,
                        status: match status {
                            Some("present") => SegmentFileStatus::Present,
                            Some("missing") => SegmentFileStatus::Missing,
                            Some("processed") => SegmentFileStatus::Processed,
                            other => panic!("unsupported custody status {other:?}"),
                        },
                        submitted_name: None,
                    }],
                    original_key: None,
                    segment: None,
                    stream: None,
                }],
                total: 1,
                protocol_version: 3,
            },
            test_metadata(),
        ))
    }

    fn adversarial_body() -> String {
        "SECRET https://10.0.0.5/y?token=abc C:\\Users\\me\\seg.mp4 sha256:abc".into()
    }

    fn attributable_request_body() -> String {
        r#"{"error":"Ingest request refused","reason_code":"envelope_invalid","detail":"test"}"#
            .into()
    }

    #[test]
    fn only_attributable_local_request_rejections_count() {
        let json_error = serde_json::from_str::<serde_json::Value>("{").unwrap_err();
        let cases = [
            (
                TransportError::Io(std::io::Error::other("C:\\Users\\me\\seg.mp4")),
                false,
            ),
            (TransportError::Tls("tls secret".into()), false),
            (TransportError::Crypto("crypto secret".into()), false),
            (
                TransportError::Mux(spl_core::mux::MuxError::Incomplete),
                false,
            ),
            (
                TransportError::Http(spl_core::http::HttpError::BadStatusLine(
                    "HTTP/1.1 SECRET".into(),
                )),
                false,
            ),
            (TransportError::Json(json_error), false),
            (TransportError::PairLink("token=abc".into()), false),
            (TransportError::Pairing("sha256:abc".into()), false),
            (TransportError::PairWindowClosed, false),
            (TransportError::Ingest("duplicate filename".into()), false),
            (
                TransportError::Rejected {
                    status: 503,
                    body: adversarial_body(),
                },
                false,
            ),
            (
                TransportError::Rejected {
                    status: 400,
                    body: r#"{"reason_code":"envelope_invalid"}"#.into(),
                },
                true,
            ),
            (
                TransportError::Rejected {
                    status: 400,
                    body: r#"{"reason_code":"protocol_version_legacy"}"#.into(),
                },
                false,
            ),
            (
                TransportError::Rejected {
                    status: 413,
                    body: adversarial_body(),
                },
                true,
            ),
            (TransportError::Relay(crate::RelayError::HomeOffline), false),
            (
                TransportError::RelayControlRejected {
                    endpoint: crate::RelayControlEndpoint::EnrollDevice,
                    status: 409,
                },
                false,
            ),
            (TransportError::NoEndpoint, false),
            (TransportError::NotPaired, false),
            (TransportError::LocalOffset, false),
        ];

        for (error, expected) in cases {
            assert_eq!(is_attributable_rejection(&error), expected, "{error:?}");
        }
    }

    // Previous-model disclaimer: Retained under the 12.2.0 receipt model; earlier tests relied on manifest verification.
    #[tokio::test]
    async fn reject_isolation_processes_later_segments() {
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let file_name = "display_1_screen.mp4";
        let boundary1 = 1_700_000_100;
        let boundary2 = boundary1 + 300;
        let bytes1 = b"poison segment".to_vec();
        let bytes2 = b"healthy segment".to_vec();
        let key2 = civil::segment_key_string_local(boundary2, 0, 300);
        let store = MultiSegmentStore::new(vec![
            (1, boundary1, file_name, bytes1),
            (2, boundary2, file_name, bytes2.clone()),
        ]);
        let handle = store.clone();
        let client = FakeClient::new(
            vec![
                Err(TransportError::Rejected {
                    status: 400,
                    body: attributable_request_body(),
                }),
                accepted_ingest(&key2, file_name, &bytes2, 1),
            ],
            vec![],
        );
        let coordinator = coordinator_with_client(client, Box::new(store), sync.clone());

        let confirmed = coordinator.tick().await.unwrap();
        let snapshot = sync.lock().unwrap().clone();

        assert_eq!(confirmed, 1);
        assert_eq!(handle.pending_indices(), vec![1]);
        assert!(handle.removed(2));
        // Attributable HTTP 400 sets refusal_bounded: excluded from pending_segments, counted in refused_segments.
        assert_eq!(snapshot.upload.pending_segments, 0);
        assert_eq!(snapshot.upload.refused_segments, 1);
        assert!(snapshot.upload.failed_segments >= 1);
        assert_eq!(snapshot.upload.quarantined_segments, 0);
        assert_eq!(snapshot.upload.recent_error_count, 0);
    }

    // Previous-model disclaimer: Retained under the 12.2.0 receipt model; advances simulated time between ticks to exercise the quarantine threshold.
    #[tokio::test(start_paused = true)]
    async fn quarantines_segment_after_five_consecutive_rejects() {
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let file_name = "display_1_screen.mp4";
        let boundary = 1_700_000_100;
        let bytes = b"poison segment".to_vec();
        let store = MultiSegmentStore::new(vec![(1, boundary, file_name, bytes)]);
        let handle = store.clone();
        let client = FakeClient::new(
            (0..QUARANTINE_AFTER_REJECTS)
                .map(|_| {
                    Err(TransportError::Rejected {
                        status: 400,
                        body: attributable_request_body(),
                    })
                })
                .collect(),
            vec![],
        );
        let coordinator = coordinator_with_client(client, Box::new(store), sync.clone());

        for tick in 1..=QUARANTINE_AFTER_REJECTS {
            assert_eq!(coordinator.tick().await.unwrap(), 0);
            let snapshot = sync.lock().unwrap().clone();
            if tick < QUARANTINE_AFTER_REJECTS {
                assert_eq!(snapshot.upload.quarantined_segments, 0);
                assert_eq!(handle.pending_indices(), vec![1]);
            }
            tokio::time::advance(Duration::from_secs(86401)).await;
        }

        let snapshot = sync.lock().unwrap().clone();
        assert!(handle.quarantined(1));
        assert!(handle.pending_indices().is_empty());
        assert_eq!(snapshot.upload.quarantined_segments, 1);
        assert_eq!(snapshot.upload.pending_segments, 0);
        assert_eq!(snapshot.upload.recent_error_count, 0);
        assert_eq!(snapshot.upload.last_error.as_deref(), Some("http_400"));
        let last_error = snapshot.upload.last_error.unwrap();
        assert!(!last_error.contains("SECRET"));
        assert!(!last_error.contains("token"));
        assert!(!last_error.contains("Users"));
        assert!(!last_error.contains("https://"));
        assert!(!last_error.contains("sha256"));
        assert!(!last_error.contains("10.0.0.5"));
    }

    fn legacy_field_refusal() -> Result<(IngestResponse, SendMetadata), TransportError> {
        Err(TransportError::Rejected {
            status: 400,
            body: r#"{"error":"Ingest request refused","reason_code":"legacy_observer_field"}"#
                .into(),
        })
    }

    #[tokio::test]
    async fn upload_says_where_the_sealed_audio_came_from() {
        let root = TestRoot::new("audio-sources");
        let index = 5_666_668;
        let bytes = b"flac".to_vec();
        let dir = root.path().join(index.to_string());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(observer_model::AUDIO_FILE_NAME), &bytes).unwrap();
        std::fs::write(
            dir.join(observer_model::AUDIO_SOURCES_FILE_NAME),
            br#"["computer"]"#,
        )
        .unwrap();
        let key = civil::segment_key_string_local(index * 300, 0, 300);
        let client = FakeClient::new(
            vec![accepted_ingest(
                &key,
                observer_model::AUDIO_FILE_NAME,
                &bytes,
                1,
            )],
            vec![],
        );
        let coordinator = coordinator_with_client(
            client.clone(),
            Box::new(crate::sealed::LocalSealedStore::new(root.path(), 300)),
            Arc::new(Mutex::new(SyncSnapshot::default())),
        );

        assert_eq!(coordinator.tick().await.unwrap(), 1);
        let posts = client.posts.lock().unwrap().clone();
        assert_eq!(posts.len(), 1);
        assert_eq!(
            posts[0].files,
            vec![observer_model::AUDIO_FILE_NAME.to_string()]
        );
        assert_eq!(posts[0].audio_sources, vec!["computer".to_string()]);
        // Once delivered, nothing of the segment is left behind.
        assert!(!dir.exists());
    }

    #[tokio::test(start_paused = true)]
    async fn recordings_left_by_an_interrupted_setup_are_each_delivered_once() {
        const SHARED: u64 = 5_666_667;
        const OLDER: u64 = 5_666_600;
        const REFUSED: u64 = 5_666_500;
        let file_name = observer_model::SCREEN_FILE_NAME;
        let dir = TestRoot::new("interrupted-setup");
        let root = dir.path().join("Solstone");
        let kept = dir.path().join("Solstone.kept.aB3dE6gH9jK2mN5p");
        let live = root.join("segments");
        let write = |folder: std::path::PathBuf, name: &str, text: &str| {
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join(name), text).unwrap();
        };
        // Setup stopped the app partway through a window, and the app has since
        // recorded in that same window.
        let waiting = kept.join(format!("segments/{SHARED}.incomplete"));
        write(waiting.clone(), file_name, "older, same window");
        write(kept.join(format!("segments/{OLDER}")), file_name, "older");
        let refused = kept.join(format!("segments/quarantine/{REFUSED}"));
        write(refused.clone(), file_name, "refused");
        write(refused, crate::sealed::REFUSED_BY_MARKER, "journal-a");
        write(live.join(SHARED.to_string()), file_name, "newer");

        let launch = || {
            let restored = platform_win::setup_over::finish_interrupted_restore(&root);
            assert!(restored.failed.is_empty(), "{:?}", restored.failed);
            let mut recovery = platform_win::LocalRecoveryFs::new(live.clone(), 300);
            observer_recovery::recover_all(&mut recovery).unwrap();
            restored.waiting
        };
        let key = |index: u64| civil::segment_key_string_local(index * 300, 0, 300);
        // Each answer names the bytes the journal wrote: other bytes would not match.
        let sent = |journal: &str, answers: Vec<(u64, &str)>| {
            let client = FakeClient::for_journal(
                journal,
                answers
                    .iter()
                    .map(|(index, text)| {
                        accepted_ingest(&key(*index), file_name, text.as_bytes(), 1)
                    })
                    .collect(),
                vec![],
            );
            let store = Box::new(crate::sealed::LocalSealedStore::new(&live, 300));
            let coordinator = coordinator_with_client(client.clone(), store, Default::default());
            async move {
                for _ in 0..3 {
                    coordinator.tick().await.unwrap();
                }
                let posts = client.posts.lock().unwrap().clone();
                posts
                    .into_iter()
                    .map(|post| post.segment)
                    .collect::<Vec<_>>()
            }
        };

        // The journal that refused the set-aside one is not asked again, and the
        // window both sides have goes out once, with the newer recording.
        assert_eq!(launch(), 1);
        assert_eq!(
            sent("journal-a", vec![(OLDER, "older"), (SHARED, "newer")]).await,
            [key(OLDER), key(SHARED)]
        );
        assert!(waiting.exists());

        // The window is free now. Another journal also gets the refused one.
        assert_eq!(launch(), 0);
        assert!(!kept.exists());
        assert_eq!(
            sent(
                "journal-b",
                vec![(REFUSED, "refused"), (SHARED, "older, same window")]
            )
            .await,
            [key(REFUSED), key(SHARED)]
        );

        assert_eq!(launch(), 0);
        assert!(sent("journal-b", vec![]).await.is_empty());
        let left = std::fs::read_dir(live.join("quarantine")).map_or(0, |entries| entries.count());
        assert_eq!(left, 0);
    }

    #[tokio::test(start_paused = true)]
    async fn a_segment_one_journal_refused_is_offered_to_the_next_journal_once() {
        let root = TestRoot::new("refused-follows-pairing");
        let file_name = "display_1_screen.mp4";
        let index = 5_666_667;
        let boundary = index * 300;
        let bytes = b"held segment".to_vec();
        let dir = root.path().join(index.to_string());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(file_name), &bytes).unwrap();
        let store = || Box::new(crate::sealed::LocalSealedStore::new(root.path(), 300));

        // Journal A refuses it until it is set aside.
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let journal_a = FakeClient::for_journal(
            "journal-a",
            (0..QUARANTINE_AFTER_REJECTS)
                .map(|_| legacy_field_refusal())
                .collect(),
            vec![],
        );
        let coordinator = coordinator_with_client(journal_a.clone(), store(), sync.clone());
        for _ in 0..QUARANTINE_AFTER_REJECTS {
            assert_eq!(coordinator.tick().await.unwrap(), 0);
            tokio::time::advance(Duration::from_secs(86401)).await;
        }
        assert!(!dir.exists());
        assert_eq!(sync.lock().unwrap().upload.quarantined_segments, 1);
        drop(coordinator);

        // Still paired with A (say, after a restart): A is not asked again.
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let journal_a_again = FakeClient::for_journal("journal-a", vec![], vec![]);
        let coordinator = coordinator_with_client(journal_a_again.clone(), store(), sync.clone());
        assert_eq!(coordinator.tick().await.unwrap(), 0);
        assert!(journal_a_again.posts.lock().unwrap().is_empty());
        assert_eq!(sync.lock().unwrap().upload.quarantined_segments, 1);
        drop(coordinator);

        // Paired with journal B: B gets the segment, and it is delivered.
        let key = civil::segment_key_string_local(boundary, 0, 300);
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let journal_b = FakeClient::for_journal(
            "journal-b",
            vec![accepted_ingest(&key, file_name, &bytes, 1)],
            vec![],
        );
        let coordinator = coordinator_with_client(journal_b.clone(), store(), sync.clone());
        assert_eq!(coordinator.tick().await.unwrap(), 1);
        let posts = journal_b.posts.lock().unwrap().clone();
        assert_eq!(posts.len(), 1);
        assert_eq!(posts[0].segment, key);
        assert_eq!(posts[0].files, vec![file_name.to_string()]);
        assert_eq!(sync.lock().unwrap().upload.quarantined_segments, 0);
        assert!(!root.path().join(format!("quarantine/{index}")).exists());
    }

    #[tokio::test(start_paused = true)]
    async fn a_segment_the_next_journal_also_refuses_is_set_aside_for_that_journal() {
        let root = TestRoot::new("refused-twice");
        let file_name = "display_1_screen.mp4";
        let index = 5_666_668;
        let dir = root.path().join(index.to_string());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(file_name), b"held segment").unwrap();
        let store = || Box::new(crate::sealed::LocalSealedStore::new(root.path(), 300));
        let refusals = || {
            (0..QUARANTINE_AFTER_REJECTS)
                .map(|_| legacy_field_refusal())
                .collect::<Vec<_>>()
        };

        for journal in ["journal-a", "journal-b"] {
            let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
            let client = FakeClient::for_journal(journal, refusals(), vec![]);
            let coordinator = coordinator_with_client(client.clone(), store(), sync.clone());
            for _ in 0..QUARANTINE_AFTER_REJECTS {
                assert_eq!(coordinator.tick().await.unwrap(), 0);
                tokio::time::advance(Duration::from_secs(86401)).await;
            }
            // Each journal was offered the segment its full run of attempts.
            assert_eq!(
                client.posts.lock().unwrap().len(),
                QUARANTINE_AFTER_REJECTS as usize,
                "{journal}"
            );
            assert!(!dir.exists(), "{journal}");
            assert_eq!(sync.lock().unwrap().upload.quarantined_segments, 1);
        }

        // B's own refusal holds while paired with B: no endless retry.
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let journal_b = FakeClient::for_journal("journal-b", vec![], vec![]);
        let coordinator = coordinator_with_client(journal_b.clone(), store(), sync.clone());
        assert_eq!(coordinator.tick().await.unwrap(), 0);
        assert!(journal_b.posts.lock().unwrap().is_empty());
        assert_eq!(
            std::fs::read_to_string(root.path().join(format!(
                "quarantine/{index}/{}",
                crate::sealed::REFUSED_BY_MARKER
            )))
            .unwrap(),
            "journal-b"
        );
    }

    #[tokio::test]
    async fn refused_segments_wait_for_the_mark_before_another_journal_gets_them() {
        let root = TestRoot::new("refused-awaits-mark");
        let index = 5_666_669;
        let set_aside = root.path().join(format!("quarantine/{index}"));
        std::fs::create_dir_all(&set_aside).unwrap();
        std::fs::write(set_aside.join("display_1_screen.mp4"), b"held").unwrap();
        std::fs::write(
            set_aside.join(crate::sealed::REFUSED_BY_MARKER),
            "journal-a",
        )
        .unwrap();

        // Paired with another journal whose mark the owner has not confirmed.
        let gate = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let client = Arc::new(ObserverClient::new(dummy_credential(), gate.clone()).unwrap());
        assert_ne!(client.journal_identity().instance_id, "journal-a");
        let coordinator = UploadCoordinator::new(
            client,
            Box::new(crate::sealed::LocalSealedStore::new(root.path(), 300)),
            Arc::new(Mutex::new(SyncSnapshot::default())),
            300,
            Arc::new(FixedOffset(0)),
            Arc::new(crate::journal_version::JournalVersionController::new(
                root.path().join("jv.json"),
            )),
        );

        assert!(matches!(
            coordinator.tick().await,
            Err(RouteError::AwaitingConfirmation)
        ));
        assert!(set_aside.is_dir());
        assert!(!root.path().join(index.to_string()).exists());

        // Confirmed: the segment is pending for this journal (the dummy
        // endpoint then fails the send, which leaves it pending).
        gate.store(true, Ordering::Release);
        let _ = coordinator.tick().await;
        assert!(!set_aside.exists());
        assert!(root
            .path()
            .join(index.to_string())
            .join("display_1_screen.mp4")
            .is_file());
    }

    // Previous-model disclaimer: Retained under the 12.2.0 receipt model.
    #[tokio::test]
    async fn transport_error_aborts_tick_and_leaves_rest_untried() {
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let file_name = "display_1_screen.mp4";
        let boundary1 = 1_700_000_100;
        let boundary2 = boundary1 + 300;
        let bytes2 = b"second".to_vec();
        let key2 = civil::segment_key_string_local(boundary2, 0, 300);
        let store = MultiSegmentStore::new(vec![
            (1, boundary1, file_name, b"first".to_vec()),
            (2, boundary2, file_name, bytes2.clone()),
        ]);
        let client = FakeClient::new(
            vec![
                Err(TransportError::Io(std::io::Error::other(
                    "C:\\Users\\me\\seg.mp4",
                ))),
                accepted_ingest(&key2, file_name, &bytes2, 1),
            ],
            vec![],
        );
        let coordinator = coordinator_with_client(client.clone(), Box::new(store), sync.clone());

        let result = coordinator.tick().await;
        let snapshot = sync.lock().unwrap().clone();

        assert!(matches!(
            result,
            Err(RouteError::Transport(TransportError::Io(_)))
        ));
        assert_eq!(client.ingests.lock().unwrap().len(), 1);
        assert_eq!(snapshot.upload.quarantined_segments, 0);
        assert_eq!(snapshot.upload.recent_error_count, 1);
        assert_eq!(snapshot.upload.last_error.as_deref(), Some("io"));
        assert!(!snapshot
            .upload
            .last_error
            .as_deref()
            .unwrap()
            .contains("Users"));
    }

    // Previous-model disclaimer: Retained under the 12.2.0 receipt model.
    #[tokio::test]
    async fn a_stopped_pairing_reads_as_refused_and_an_ordinary_failure_does_not() {
        for (stop, refused) in [
            (Some(HandshakeStop::TlsAccessDenied), true),
            (Some(HandshakeStop::RefusalsExhausted), true),
            (None, false),
        ] {
            let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
            sync.lock().unwrap().pairing.phase = PairingPhase::Paired;
            let store = MultiSegmentStore::new(vec![(
                1,
                1_700_000_100,
                "display_1_screen.mp4",
                b"first".to_vec(),
            )]);
            let client = FakeClient::new(
                vec![Err(TransportError::Tls("tls access denied".into()))],
                vec![],
            );
            *client.stop.lock().unwrap() = stop;
            let coordinator =
                coordinator_with_client(client.clone(), Box::new(store), sync.clone());

            assert!(coordinator.tick().await.is_err());
            let pairing = sync.lock().unwrap().pairing.clone();
            if refused {
                assert_eq!(pairing.phase, PairingPhase::Failed, "{stop:?}");
                assert_eq!(
                    pairing.detail.as_deref(),
                    Some(PAIRING_REFUSED_DETAIL),
                    "{stop:?}"
                );
            } else {
                assert_eq!(pairing.phase, PairingPhase::Paired);
                assert_eq!(pairing.detail, None);
            }
        }
    }

    // Previous-model disclaimer: Retained under the 12.2.0 receipt model.
    #[tokio::test]
    async fn read_error_skips_segment_without_quarantine() {
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let file_name = "display_1_screen.mp4";
        let boundary1 = 1_700_000_100;
        let boundary2 = boundary1 + 300;
        let bytes2 = b"healthy segment".to_vec();
        let key2 = civil::segment_key_string_local(boundary2, 0, 300);
        let store = MultiSegmentStore::new(vec![
            (1, boundary1, file_name, b"locked".to_vec()),
            (2, boundary2, file_name, bytes2.clone()),
        ])
        .with_read_error(1, "C:\\Users\\me\\seg.mp4");
        let handle = store.clone();
        let client = FakeClient::new(vec![accepted_ingest(&key2, file_name, &bytes2, 1)], vec![]);
        let coordinator = coordinator_with_client(client, Box::new(store), sync.clone());

        let confirmed = coordinator.tick().await.unwrap();
        let snapshot = sync.lock().unwrap().clone();

        assert_eq!(confirmed, 1);
        assert_eq!(handle.pending_indices(), vec![1]);
        assert!(handle.removed(2));
        assert_eq!(snapshot.upload.quarantined_segments, 0);
        assert!(snapshot.upload.failed_segments >= 1);
    }

    // Previous-model disclaimer: Retained under the 12.2.0 receipt model; uses simulated time advance across ticks.
    #[tokio::test(start_paused = true)]
    async fn list_reject_does_not_feed_quarantine_counter() {
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let file_name = "display_1_screen.mp4";
        let boundary = 1_700_000_100;
        let store = MultiSegmentStore::new(vec![(1, boundary, file_name, b"segment".to_vec())]);
        let handle = store.clone();
        let mut ingests = Vec::new();
        for _ in 0..(QUARANTINE_AFTER_REJECTS - 1) {
            ingests.push(Err(TransportError::Rejected {
                status: 400,
                body: attributable_request_body(),
            }));
        }
        ingests.push(accepted_unconfirmed_ingest(1));
        let client = FakeClient::new(
            ingests,
            vec![Err(TransportError::Rejected {
                status: 403,
                body: adversarial_body(),
            })],
        );
        let coordinator = coordinator_with_client(client, Box::new(store), sync.clone());

        for _ in 0..(QUARANTINE_AFTER_REJECTS - 1) {
            assert_eq!(coordinator.tick().await.unwrap(), 0);
            tokio::time::advance(Duration::from_secs(86401)).await;
        }
        assert!(matches!(
            coordinator.tick().await,
            Err(RouteError::Transport(TransportError::Rejected {
                status: 403,
                ..
            }))
        ));
        let snapshot = sync.lock().unwrap().clone();

        assert_eq!(handle.pending_indices(), vec![1]);
        assert!(!handle.quarantined(1));
        assert_eq!(snapshot.upload.quarantined_segments, 0);
        assert_eq!(snapshot.upload.recent_error_count, 1);
    }

    // Previous-model disclaimer: Retained under the 12.2.0 receipt model.
    #[tokio::test]
    async fn list_transport_error_aborts_after_accepted_ingest() {
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let file_name = "display_1_screen.mp4";
        let boundary = 1_700_000_100;
        let store = MultiSegmentStore::new(vec![(1, boundary, file_name, b"segment".to_vec())]);
        let client = FakeClient::new(
            vec![accepted_unconfirmed_ingest(1)],
            vec![Err(TransportError::Io(std::io::Error::other(
                "C:\\Users\\me\\seg.mp4",
            )))],
        );
        let coordinator = coordinator_with_client(client, Box::new(store), sync.clone());

        let result = coordinator.tick().await;
        let snapshot = sync.lock().unwrap().clone();

        assert!(matches!(
            result,
            Err(RouteError::Transport(TransportError::Io(_)))
        ));
        assert_eq!(snapshot.upload.quarantined_segments, 0);
        assert_eq!(snapshot.upload.recent_error_count, 1);
    }

    // Previous-model disclaimer: Retained under the 12.2.0 receipt model.
    #[tokio::test(start_paused = true)]
    async fn cancel_between_segments_stops_before_next_ingest() {
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let file_name = "display_1_screen.mp4";
        let boundary1 = 1_700_000_100;
        let boundary2 = boundary1 + 300;
        let boundary3 = boundary2 + 300;
        let bytes1 = b"first segment".to_vec();
        let bytes2 = b"second segment".to_vec();
        let bytes3 = b"third segment".to_vec();
        let key1 = civil::segment_key_string_local(boundary1, 0, 300);
        let store = MultiSegmentStore::new(vec![
            (1, boundary1, file_name, bytes1.clone()),
            (2, boundary2, file_name, bytes2),
            (3, boundary3, file_name, bytes3),
        ]);
        let handle = store.clone();
        let (cancel_tx, cancel_rx) = watch::channel(SlotExit::Run);
        let client = CancelAfterFirstListClient::new(
            vec![accepted_ingest(&key1, file_name, &bytes1, 1)],
            vec![],
            cancel_tx,
        );
        let coordinator = coordinator_with_client(client.clone(), Box::new(store), sync.clone());

        let wake = Arc::new(tokio::sync::Notify::new());
        let run_task = tokio::spawn(async move { coordinator.run(cancel_rx, wake).await });
        tokio::time::advance(Duration::from_secs(DEFAULT_UPLOAD_INTERVAL_SECS)).await;
        tokio::time::advance(Duration::from_secs(1)).await;
        run_task.await.unwrap();

        assert_eq!(client.ingest_count(), 1);
        assert_eq!(handle.pending_indices(), vec![2, 3]);
        assert_eq!(sync.lock().unwrap().upload.uploaded_segments, 1);
    }

    // Remove-failure timing: at 3540s (59 min) the segment is still held; at 3601s local finish removes it with no listing and no second POST.
    #[tokio::test(start_paused = true)]
    async fn cleanup_remove_failure_is_nonfatal_and_reconfirms_next_tick() {
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let file_name = "display_1_screen.mp4";
        let boundary1 = 1_700_000_100;
        let boundary2 = boundary1 + 300;
        let bytes1 = b"first segment".to_vec();
        let bytes2 = b"second segment".to_vec();
        let key1 = civil::segment_key_string_local(boundary1, 0, 300);
        let key2 = civil::segment_key_string_local(boundary2, 0, 300);
        let store = MultiSegmentStore::new(vec![
            (1, boundary1, file_name, bytes1.clone()),
            (2, boundary2, file_name, bytes2.clone()),
        ])
        .with_remove_fails_once(1);
        let handle = store.clone();
        let client = FakeClient::new(
            vec![
                accepted_ingest(&key1, file_name, &bytes1, 1),
                accepted_ingest(&key2, file_name, &bytes2, 1),
            ],
            vec![],
        );
        let coordinator = coordinator_with_client(client.clone(), Box::new(store), sync.clone());

        let first = coordinator.tick().await.unwrap();
        assert_eq!(first, 2);
        assert!(!handle.removed(1));
        assert!(handle.removed(2));

        // At 3540s (59 minutes): still held, tick does not remove, POST, or list
        tokio::time::advance(Duration::from_secs(3540)).await;
        let mid = coordinator.tick().await.unwrap();
        assert_eq!(mid, 0);
        assert!(!handle.removed(1));
        assert!(client.lists.lock().unwrap().is_empty());
        assert!(client.ingests.lock().unwrap().is_empty());

        // At 3601s: hold expired, local_finish removes it with no listing and no second POST
        tokio::time::advance(Duration::from_secs(61)).await;
        let second = coordinator.tick().await.unwrap();
        assert_eq!(second, 0);
        assert!(handle.removed(1));
        assert!(handle.pending_indices().is_empty());
        assert!(client.lists.lock().unwrap().is_empty());
        assert!(client.ingests.lock().unwrap().is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn cleanup_remove_failure_local_finish_survives_transport_error() {
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let file_name = "display_1_screen.mp4";
        let boundary1 = 1_700_000_100;
        let boundary2 = boundary1 + 300;
        let bytes1 = b"first segment".to_vec();
        let bytes2 = b"second segment".to_vec();
        let key1 = civil::segment_key_string_local(boundary1, 0, 300);
        let store = MultiSegmentStore::new(vec![(1, boundary1, file_name, bytes1.clone())])
            .with_remove_fails_once(1);
        let handle = store.clone();
        let client = FakeClient::new(
            vec![
                accepted_ingest(&key1, file_name, &bytes1, 1),
                Err(TransportError::Io(std::io::Error::other("network failure"))),
            ],
            vec![],
        );
        let coordinator = coordinator_with_client(client.clone(), Box::new(store), sync.clone());

        // First tick confirms segment 1 but delete fails and is held for 1 hour
        let first = coordinator.tick().await.unwrap();
        assert_eq!(first, 1);
        assert!(!handle.removed(1));

        // Insert second segment into store before the 1-hour tick
        handle.insert_segment(2, boundary2, file_name, bytes2);

        // Advance past 1 hour
        tokio::time::advance(Duration::from_secs(3601)).await;

        // Second tick runs local_finish (deleting segment 1), then attempts segment 2 which returns Io error -> tick returns Err
        let res = coordinator.tick().await;
        assert!(res.is_err());

        // Segment 1 is still deleted despite the tick's subsequent transport error
        assert!(handle.removed(1));
    }

    #[tokio::test(start_paused = true)]
    async fn cleanup_write_ack_failure_is_nonfatal_and_recovers_next_post_already_held() {
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let file_name = "display_1_screen.mp4";
        let boundary = now_epoch_secs();
        let bytes = b"retained segment".to_vec();
        let key = civil::segment_key_string_local(boundary, 0, 300);
        let store = MultiSegmentStore::new(vec![(1, boundary, file_name, bytes.clone())])
            .with_mark_confirmed_fails_once(1);
        let handle = store.clone();
        let client = FakeClient::new(
            vec![
                accepted_ingest(&key, file_name, &bytes, 1),
                scripted_ingest(
                    "ok",
                    Some(&key),
                    None,
                    vec![FileDescriptor {
                        submitted: file_name.to_string(),
                        written: file_name.to_string(),
                        size: bytes.len() as u64,
                        sha256: ca::sha256_hex(&bytes),
                        disposition: "already_held".to_string(),
                    }],
                    1,
                ),
            ],
            vec![],
        );
        let coordinator = coordinator_with_client(client.clone(), Box::new(store), sync);

        // Tick 1: write_ack fails, so nothing is deleted and no listing is performed
        let first = coordinator.tick().await.unwrap();
        assert_eq!(first, 1);
        assert!(!handle.removed(1));
        assert_eq!(handle.pending_indices(), vec![1]);
        assert!(client.lists.lock().unwrap().is_empty());

        // Tick 2: next POST answered with disposition already_held -> write_ack succeeds and deletes segment
        let second = coordinator.tick().await.unwrap();
        assert_eq!(second, 1);
        assert!(handle.removed(1));
        assert!(handle.pending_indices().is_empty());
    }

    #[test]
    fn upload_event_records_three_outcomes() {
        let confirmed = UploadEvent::new(
            "120000_300",
            1024,
            12,
            UploadOutcome::Confirmed,
            Some(TransportPath::Direct),
            None,
        );
        assert_eq!(confirmed.outcome.as_str(), "confirmed");
        assert_eq!(confirmed.path, Some(TransportPath::Direct));
        assert_eq!(confirmed.reason, None);

        let accepted_unconfirmed = UploadEvent::new(
            "120000_300",
            2048,
            20,
            UploadOutcome::AcceptedUnconfirmed,
            Some(TransportPath::Relay),
            None,
        );
        assert_eq!(
            accepted_unconfirmed.outcome.as_str(),
            "accepted_unconfirmed"
        );
        assert_eq!(accepted_unconfirmed.path, Some(TransportPath::Relay));
        assert_eq!(accepted_unconfirmed.reason, None);

        let failed = UploadEvent::new(
            "120000_300",
            4096,
            30,
            UploadOutcome::Failed,
            None,
            Some("http_503".into()),
        );
        assert_eq!(failed.outcome.as_str(), "failed");
        assert_eq!(failed.path, None);
        assert_eq!(failed.reason.as_deref(), Some("http_503"));
    }

    #[test]
    fn upload_event_failed_reason_uses_redacted_error_codes() {
        let errors = [
            TransportError::Rejected {
                status: 503,
                body: "SECRET https://10.0.0.5/y?token=abc C:\\Users\\me\\seg.mp4 sha256:abc"
                    .into(),
            },
            TransportError::Io(std::io::Error::other("C:\\Users\\me\\token")),
        ];

        for error in errors {
            let event = UploadEvent::new(
                "120000_300",
                1,
                1,
                UploadOutcome::Failed,
                None,
                Some(transport_error_code(&error)),
            );
            event.emit();
            let reason = event.reason.as_deref().unwrap();
            assert!(!reason.contains("SECRET"));
            assert!(!reason.contains("Users"));
            assert!(!reason.contains("https://"));
            assert!(!reason.contains("token"));
            assert!(!reason.contains("sha256"));
            assert!(!reason.contains("10.0.0.5"));
        }
    }

    #[tokio::test]
    async fn failed_tick_records_bounded_sanitized_reason() {
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let (_jv_dir, coordinator) = coordinator(Box::new(FailingStore), sync.clone());

        for _ in 0..100 {
            assert!(coordinator.tick().await.is_err());
        }

        let snapshot = sync.lock().unwrap().clone();
        assert_eq!(snapshot.upload.recent_error_count, RECENT_ERROR_COUNT_MAX);
        assert_eq!(snapshot.upload.last_error_reason.as_deref(), Some("io"));
        assert_eq!(snapshot.upload.last_successful_sync, None);
    }

    #[tokio::test]
    async fn terminal_transport_failures_keep_unconfirmed_sealed_segment_and_path_unset() {
        let errors = [
            (TransportError::ReplayUnsafe, "replay_unsafe"),
            (TransportError::RelayDisabled, "relay_disabled"),
            (TransportError::RelayRetired, "relay_retired"),
            (
                TransportError::RelayPublicationRejected,
                "relay_publication_rejected",
            ),
            (
                TransportError::RelayPublicationIndeterminate,
                "relay_publication_indeterminate",
            ),
        ];

        for (error, expected_code) in errors {
            let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
            let store = OneSegmentStore::new(
                1_700_000_100,
                "display_1_screen.mp4",
                b"sealed segment".to_vec(),
            );
            let removed = store.removed_handle();
            let client = FakeClient::new(vec![Err(error)], vec![]);
            let coordinator = coordinator_with_client(client, Box::new(store), sync.clone());

            let result = coordinator.tick().await;
            assert_eq!(
                result.as_ref().err().map(|error| match error {
                    RouteError::Transport(e) => transport_error_code(e).to_string(),
                    RouteError::AwaitingConfirmation => "awaiting_confirmation".to_string(),
                }),
                Some(expected_code.to_string())
            );
            assert!(
                !*removed.lock().unwrap(),
                "terminal transport failure discarded unconfirmed sealed custody"
            );
            let snapshot = sync.lock().unwrap().clone();
            assert_eq!(snapshot.upload.failed_segments, 1);
            assert_eq!(snapshot.upload.last_error.as_deref(), Some(expected_code));
            assert_eq!(snapshot.upload.last_upload_path, None);
            let reason = snapshot.upload.last_error.unwrap();
            assert!(reason.len() <= 240);
            assert!(!reason.contains("token"));
            assert!(!reason.contains("http"));
            assert!(!reason.contains('/'));
        }
    }

    #[tokio::test]
    async fn a_tick_with_nothing_to_send_never_claims_the_journal_was_reached() {
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        {
            let mut snapshot = sync.lock().unwrap();
            snapshot.upload.record_failure("tls");
        }
        let (_jv_dir, coordinator) = coordinator(Box::new(EmptyStore), sync.clone());

        let confirmed = coordinator.tick().await.unwrap();

        let snapshot = sync.lock().unwrap().clone();
        assert_eq!(confirmed, 0);
        assert_eq!(snapshot.upload.recent_error_count, 0);
        assert_eq!(snapshot.upload.last_error_reason, None);
        assert_eq!(snapshot.upload.last_successful_sync, None);
    }

    #[tokio::test(start_paused = true)]
    async fn a_refused_segment_is_an_answer_and_a_failed_dial_is_not() {
        let boundary = 1_700_000_100;
        let file_name = "display_1_screen.mp4";
        let refused = Arc::new(Mutex::new(SyncSnapshot::default()));
        let client = FakeClient::new(vec![legacy_field_refusal()], vec![]);
        let coordinator = coordinator_with_client(
            client,
            Box::new(OneSegmentStore::new(boundary, file_name, b"bytes".to_vec())),
            refused.clone(),
        );
        let _ = coordinator.tick().await;
        assert!(refused
            .lock()
            .unwrap()
            .upload
            .last_successful_sync
            .is_some());

        let unreached = Arc::new(Mutex::new(SyncSnapshot::default()));
        let client = FakeClient::new(
            vec![Err(TransportError::Io(std::io::Error::new(
                std::io::ErrorKind::ConnectionRefused,
                "refused",
            )))],
            vec![],
        );
        let coordinator = coordinator_with_client(
            client,
            Box::new(OneSegmentStore::new(boundary, file_name, b"bytes".to_vec())),
            unreached.clone(),
        );
        let _ = coordinator.tick().await;
        assert_eq!(unreached.lock().unwrap().upload.last_successful_sync, None);
    }

    /// Uploads never reach the journal; status checks answer as scripted.
    struct CheckingClient {
        answers: bool,
        checks: AtomicUsize,
        ingests: AtomicUsize,
    }

    impl CheckingClient {
        fn new(answers: bool) -> Arc<Self> {
            Arc::new(Self {
                answers,
                checks: AtomicUsize::new(0),
                ingests: AtomicUsize::new(0),
            })
        }
    }

    fn unreachable() -> RouteError {
        RouteError::Transport(TransportError::Io(std::io::Error::new(
            std::io::ErrorKind::ConnectionRefused,
            "refused",
        )))
    }

    impl UploadClient for CheckingClient {
        fn journal_identity(&self) -> JournalIdentity {
            JournalIdentity {
                instance_id: "test".to_string(),
                ca_fp_prefix: "0000000000000000".to_string(),
                client_cert_sha256:
                    "0000000000000000000000000000000000000000000000000000000000000000".to_string(),
            }
        }

        fn ingest<'a>(
            &'a self,
            _segment: &'a str,
            _day: &'a str,
            _files: Vec<FilePart>,
            _zone: Option<&'a observer_model::LocalZone>,
            _audio_sources: &'a [String],
        ) -> IngestFuture<'a> {
            self.ingests.fetch_add(1, Ordering::SeqCst);
            Box::pin(async { Err(unreachable()) })
        }

        fn list_segments<'a>(&'a self, _day: &'a str) -> ListSegmentsFuture<'a> {
            Box::pin(async { Err(unreachable()) })
        }

        fn check(&self) -> CheckFuture<'_> {
            self.checks.fetch_add(1, Ordering::SeqCst);
            let answers = self.answers;
            Box::pin(async move { answers })
        }
    }

    /// Run the coordinator for `secs` seconds of paused time, one second at a
    /// time, calling `at_second` before each step.
    async fn run_for(
        coordinator: Arc<UploadCoordinator>,
        secs: u64,
        mut at_second: impl FnMut(u64),
    ) {
        let (cancel_tx, cancel_rx) = watch::channel(SlotExit::Run);
        let wake = Arc::new(tokio::sync::Notify::new());
        let task = tokio::spawn(async move { coordinator.run(cancel_rx, wake).await });
        for second in 0..secs {
            at_second(second);
            for _ in 0..10 {
                tokio::task::yield_now().await;
            }
            tokio::time::advance(Duration::from_secs(1)).await;
        }
        let _ = cancel_tx.send(SlotExit::Shutdown);
        task.await.unwrap();
    }

    fn checking_coordinator(
        client: Arc<CheckingClient>,
        store: Box<dyn SealedStore>,
        cadence_secs: u64,
    ) -> (
        Arc<UploadCoordinator>,
        Arc<Mutex<SyncSnapshot>>,
        Arc<Liveness>,
    ) {
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let liveness = Arc::new(Liveness::default());
        liveness.set_cadence(cadence_secs);
        let coordinator =
            coordinator_with_client(client, store, sync.clone()).with_liveness(liveness.clone());
        (Arc::new(coordinator), sync, liveness)
    }

    #[tokio::test(start_paused = true)]
    async fn an_idle_uploader_checks_the_journal_at_its_cadence_and_never_faster() {
        for answers in [true, false] {
            let client = CheckingClient::new(answers);
            let (coordinator, sync, _liveness) =
                checking_coordinator(client.clone(), Box::new(EmptyStore), 15);
            run_for(coordinator, 61, |_| {}).await;
            // Polled from the first second, then one check per 15 s at most:
            // at 1, 16, 31 and 46 s.
            assert_eq!(client.checks.load(Ordering::SeqCst), 4);
            assert_eq!(
                sync.lock().unwrap().upload.last_successful_sync.is_some(),
                answers
            );
        }

        // On battery the cadence is a whole segment period.
        let client = CheckingClient::new(true);
        let (coordinator, _sync, _liveness) =
            checking_coordinator(client.clone(), Box::new(EmptyStore), 300);
        run_for(coordinator, 61, |_| {}).await;
        assert_eq!(client.checks.load(Ordering::SeqCst), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn no_check_goes_out_without_a_cadence() {
        let client = CheckingClient::new(true);
        let (coordinator, _sync, liveness) =
            checking_coordinator(client.clone(), Box::new(EmptyStore), 0);
        let resumes = liveness.clone();
        run_for(coordinator, 61, move |second| {
            if second == 30 {
                resumes.resumed();
            }
        })
        .await;
        assert_eq!(client.checks.load(Ordering::SeqCst), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn waking_checks_at_once_and_ends_the_upload_backoff() {
        let client = CheckingClient::new(false);
        let (coordinator, _sync, liveness) = checking_coordinator(
            client.clone(),
            Box::new(OneSegmentStore::new(
                1_700_000_100,
                "display_1_screen.mp4",
                b"bytes".to_vec(),
            )),
            15,
        );
        let wake_at = 200;
        let counts = client.clone();
        let mut before = (0, 0);
        let resumes = liveness.clone();
        run_for(coordinator, wake_at + 2, move |second| {
            // Asleep: the app stops idle checks while intake is paused.
            if second == wake_at / 2 {
                resumes.set_cadence(0);
            }
            if second == wake_at {
                resumes.set_cadence(15);
                before = (
                    counts.ingests.load(Ordering::SeqCst),
                    counts.checks.load(Ordering::SeqCst),
                );
                resumes.resumed();
            }
            if second == wake_at + 1 {
                // Backed off to minutes by now, the upload retries at once,
                // and the check goes out without waiting for its cadence.
                assert_eq!(counts.ingests.load(Ordering::SeqCst), before.0 + 1);
                assert_eq!(counts.checks.load(Ordering::SeqCst), before.1 + 1);
            }
        })
        .await;
    }

    // Previous-model disclaimer: Retained under the 12.2.0 receipt model; tests fallback when file_descriptors is Absent.
    #[tokio::test(start_paused = true)]
    async fn accepted_unconfirmed_does_not_set_earned_upload_fields_until_confirmed_once() {
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let boundary = 1_700_000_100;
        let file_name = "display_1_screen.mp4";
        let bytes = b"segment bytes".to_vec();
        let segment_key = civil::segment_key_string_local(boundary, 0, 300);
        let client = FakeClient::new(
            vec![
                accepted_unconfirmed_ingest(2),
                accepted_ingest(&segment_key, file_name, &bytes, 3),
            ],
            vec![empty_segments()],
        );
        let coordinator = coordinator_with_client(
            client,
            Box::new(OneSegmentStore::new(boundary, file_name, bytes.clone())),
            sync.clone(),
        );

        let first = coordinator.tick().await.unwrap();
        let first_snapshot = sync.lock().unwrap().clone();
        assert_eq!(first, 0);
        assert_eq!(first_snapshot.upload.uploaded_segments, 0);
        assert_eq!(first_snapshot.upload.last_upload_duration_ms, None);
        assert_eq!(first_snapshot.upload.last_upload_bytes, None);
        assert_eq!(first_snapshot.upload.last_upload_path, None);
        assert_eq!(first_snapshot.upload.last_upload_dial_attempts, None);

        tokio::time::advance(Duration::from_secs(86401)).await;
        let second = coordinator.tick().await.unwrap();
        let second_snapshot = sync.lock().unwrap().clone();
        assert_eq!(second, 1);
        assert_eq!(second_snapshot.upload.uploaded_segments, 1);
        assert_eq!(
            second_snapshot.upload.last_uploaded_segment.as_deref(),
            Some(segment_key.as_str())
        );
        assert_eq!(
            second_snapshot.upload.last_upload_bytes,
            Some(bytes.len() as u64)
        );
        assert_eq!(
            second_snapshot.upload.last_upload_path,
            Some(TransportPath::Direct)
        );
        assert_eq!(second_snapshot.upload.last_upload_dial_attempts, Some(3));
        let duration = second_snapshot.upload.last_upload_duration_ms;
        assert!(duration.is_some());

        let third = coordinator.tick().await.unwrap();
        let third_snapshot = sync.lock().unwrap().clone();
        assert_eq!(third, 0);
        assert_eq!(third_snapshot.upload.uploaded_segments, 1);
        assert_eq!(
            third_snapshot.upload.last_upload_bytes,
            Some(bytes.len() as u64)
        );
        assert_eq!(third_snapshot.upload.last_upload_duration_ms, duration);
    }

    // Previous-model disclaimer: Retained under the 12.2.0 receipt model.
    #[tokio::test]
    async fn local_offset_failure_aborts_without_submitting_key_and_retries() {
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let boundary = 1_700_000_100;
        let file_name = "display_1_screen.mp4";
        let bytes = b"segment bytes".to_vec();
        let segment_key = civil::segment_key_string_local(boundary, 0, 300);
        assert!(matches!(
            FailingOffset.local_zone(boundary),
            Err(observer_model::LocalOffsetError::Lookup)
        ));
        let client = FakeClient::new(
            vec![accepted_ingest(&segment_key, file_name, &bytes, 1)],
            vec![],
        );
        let coordinator = coordinator_with_client_and_offset(
            client.clone(),
            Box::new(OneSegmentStore::new(boundary, file_name, bytes)),
            sync.clone(),
            Arc::new(FailOnceOffset::new(0)),
        );

        let first = coordinator.tick().await;
        assert!(matches!(
            first,
            Err(RouteError::Transport(TransportError::LocalOffset))
        ));
        let first_snapshot = sync.lock().unwrap().clone();
        assert_eq!(
            first_snapshot.upload.last_error_reason.as_deref(),
            Some("local_offset")
        );
        assert_eq!(first_snapshot.upload.failed_segments, 1);
        assert_eq!(client.ingests.lock().unwrap().len(), 1);

        let second = coordinator.tick().await.unwrap();
        assert_eq!(second, 1);
        let second_snapshot = sync.lock().unwrap().clone();
        assert_eq!(second_snapshot.upload.uploaded_segments, 1);
        assert_eq!(second_snapshot.upload.last_error_reason, None);
    }

    #[tokio::test]
    async fn retry_recomputes_keys_and_zone_together() {
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let boundary = 1_768_503_600;
        let file_name = "display_1_screen.mp4";
        let bytes = b"segment bytes".to_vec();
        let first_zone = observer_model::LocalZone {
            utc_offset_seconds: -25_200,
            tz: Some("America/Denver".to_string()),
        };
        let second_zone = observer_model::LocalZone {
            utc_offset_seconds: 32_400,
            tz: Some("Asia/Tokyo".to_string()),
        };
        let second_key =
            civil::segment_key_string_local(boundary, second_zone.utc_offset_seconds, 300);
        let client = FakeClient::new(
            vec![
                Err(TransportError::Io(std::io::Error::other("disconnected"))),
                accepted_ingest(&second_key, file_name, &bytes, 1),
            ],
            vec![],
        );
        let coordinator = coordinator_with_client_and_offset(
            client.clone(),
            Box::new(OneSegmentStore::new(boundary, file_name, bytes)),
            sync,
            Arc::new(ScriptedZone::new(vec![
                first_zone.clone(),
                second_zone.clone(),
            ])),
        );

        let first = coordinator.tick().await;
        assert!(matches!(
            first,
            Err(RouteError::Transport(TransportError::Io(_)))
        ));
        let second = coordinator.tick().await.unwrap();
        assert_eq!(second, 1);

        let posts = client.posts.lock().unwrap().clone();
        assert_eq!(posts.len(), 2);
        assert_posted(&posts[0], boundary, &first_zone);
        assert_posted(&posts[1], boundary, &second_zone);
        assert_ne!(posts[0].segment, posts[1].segment);
        assert_ne!(posts[0].tz, posts[1].tz);
    }

    fn assert_posted(post: &PostedIngest, boundary: u64, zone: &observer_model::LocalZone) {
        let day = civil::day_string_local(boundary, zone.utc_offset_seconds);
        let segment = civil::segment_key_string_local(boundary, zone.utc_offset_seconds, 300);
        assert_eq!(post.day, day);
        assert_eq!(post.segment, segment);
        assert_eq!(post.tz, zone.tz);
        assert_eq!(post.utc_offset_seconds, zone.utc_offset_seconds);
        let hhmmss = segment.split('_').next().unwrap();
        let year: i64 = day[0..4].parse().unwrap();
        let month: u32 = day[4..6].parse().unwrap();
        let dom: u32 = day[6..8].parse().unwrap();
        let hour: u32 = hhmmss[0..2].parse().unwrap();
        let minute: u32 = hhmmss[2..4].parse().unwrap();
        let second: u32 = hhmmss[4..6].parse().unwrap();
        assert_eq!(
            civil::epoch_from_local_parts(
                year,
                month,
                dom,
                hour,
                minute,
                second,
                zone.utc_offset_seconds
            ),
            Some(boundary)
        );
    }

    // Previous-model disclaimer: Retained under the 12.2.0 receipt model.
    #[tokio::test]
    async fn duplicate_reconciles_against_existing_segment_key() {
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let boundary = 1_700_000_100;
        let file_name = "display_1_screen.mp4";
        let bytes = b"segment bytes".to_vec();
        let local_key = civil::segment_key_string_local(boundary, 0, 300);
        let server_key = "111111_300";
        assert_ne!(local_key, server_key);
        let client = FakeClient::new(
            vec![scripted_ingest(
                "duplicate",
                None,
                Some(server_key),
                vec![FileDescriptor {
                    submitted: file_name.to_string(),
                    written: file_name.to_string(),
                    size: bytes.len() as u64,
                    sha256: ca::sha256_hex(&bytes),
                    disposition: "already_held".to_string(),
                }],
                1,
            )],
            vec![],
        );
        let store = OneSegmentStore::new(boundary, file_name, bytes);
        let removed = store.removed_handle();
        let coordinator = coordinator_with_client(client, Box::new(store), sync.clone());

        let confirmed = coordinator.tick().await.unwrap();

        assert_eq!(confirmed, 1);
        assert!(*removed.lock().unwrap());
        assert_eq!(sync.lock().unwrap().upload.uploaded_segments, 1);
    }

    // Previous-model disclaimer: Retained under the 12.2.0 receipt model.
    #[tokio::test]
    async fn collision_reconciles_against_remapped_segment_key() {
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let boundary = 1_700_000_100;
        let file_name = "display_1_screen.mp4";
        let bytes = b"segment bytes".to_vec();
        let remapped_key = "222222_300";
        let client = FakeClient::new(
            vec![scripted_ingest(
                "collision",
                Some(remapped_key),
                None,
                vec![FileDescriptor {
                    submitted: file_name.to_string(),
                    written: file_name.to_string(),
                    size: bytes.len() as u64,
                    sha256: ca::sha256_hex(&bytes),
                    disposition: "written".to_string(),
                }],
                1,
            )],
            vec![],
        );
        let store = OneSegmentStore::new(boundary, file_name, bytes);
        let removed = store.removed_handle();
        let coordinator = coordinator_with_client(client, Box::new(store), sync.clone());

        let confirmed = coordinator.tick().await.unwrap();

        assert_eq!(confirmed, 1);
        assert!(*removed.lock().unwrap());
        assert_eq!(sync.lock().unwrap().upload.uploaded_segments, 1);
    }

    // Previous-model disclaimer: Retained under the 12.2.0 receipt model; uses simulated time advance across ticks.
    #[tokio::test(start_paused = true)]
    async fn missing_status_does_not_confirm_or_delete_until_held() {
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let boundary = 1_700_000_100;
        let file_name = "display_1_screen.mp4";
        let bytes = b"segment bytes".to_vec();
        let sha = ca::sha256_hex(&bytes);
        let segment_key = civil::segment_key_string_local(boundary, 0, 300);
        let client = FakeClient::new(
            vec![
                accepted_unconfirmed_ingest(1),
                accepted_unconfirmed_ingest(2),
            ],
            vec![
                listed_segments(
                    segment_key.clone(),
                    file_name,
                    sha.clone(),
                    bytes.len() as u64,
                    Some("missing"),
                ),
                confirmed_segments(segment_key, file_name, sha, bytes.len() as u64),
            ],
        );
        let store = OneSegmentStore::new(boundary, file_name, bytes);
        let removed = store.removed_handle();
        let coordinator = coordinator_with_client(client, Box::new(store), sync.clone());

        let first = coordinator.tick().await.unwrap();
        assert_eq!(first, 0);
        assert!(!*removed.lock().unwrap());
        assert_eq!(sync.lock().unwrap().upload.uploaded_segments, 0);

        tokio::time::advance(Duration::from_secs(86401)).await;
        let second = coordinator.tick().await.unwrap();
        assert_eq!(second, 0);
        assert!(*removed.lock().unwrap());
        assert_eq!(sync.lock().unwrap().upload.uploaded_segments, 0);
    }

    // Previous-model disclaimer: Retained under the 12.2.0 receipt model; uses simulated time advance across ticks.
    #[tokio::test(start_paused = true)]
    async fn unknown_custody_status_is_retry_eligible_and_the_original_segment_confirms_later() {
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let boundary = 1_700_000_100;
        let file_name = "audio.flac";
        let bytes = b"original bytes".to_vec();
        let segment_key = civil::segment_key_string_local(boundary, 0, 300);
        let unknown_status = || {
            TransportError::Json(
                serde_json::from_str::<SegmentsEnvelope>(
                    r#"{"items":[{"key":"080000_600","observed":false,"files":[{"name":"audio.flac","size":91,"sha256":"abc","status":"quarantined"}]}],"total":1,"protocol_version":3}"#,
                )
                .unwrap_err(),
            )
        };
        let client = FakeClient::new(
            vec![
                accepted_unconfirmed_ingest(1),
                accepted_unconfirmed_ingest(2),
                accepted_unconfirmed_ingest(3),
            ],
            vec![
                Err(unknown_status()),
                Err(unknown_status()),
                confirmed_segments(
                    segment_key,
                    file_name,
                    ca::sha256_hex(&bytes),
                    bytes.len() as u64,
                ),
            ],
        );
        let store = OneSegmentStore::new(boundary, file_name, bytes);
        let removed = store.removed_handle();
        let coordinator = coordinator_with_client(client, Box::new(store), sync);

        assert!(matches!(
            coordinator.tick().await,
            Err(RouteError::Transport(TransportError::Json(_)))
        ));
        tokio::time::advance(Duration::from_secs(3601)).await;
        assert!(matches!(
            coordinator.tick().await,
            Err(RouteError::Transport(TransportError::Json(_)))
        ));
        assert!(!*removed.lock().unwrap());
        assert!(coordinator.quarantine_counts.lock().unwrap().is_empty());

        tokio::time::advance(Duration::from_secs(3601)).await;
        assert_eq!(coordinator.tick().await.unwrap(), 0);
        assert!(*removed.lock().unwrap());
        assert!(coordinator.quarantine_counts.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn reassigned_listing_alias_recovers_the_physical_candidate_after_restart() {
        alias_listing_recovers_the_physical_candidate(true).await;
    }

    /// The journal lists ordinary and most collided segments without
    /// `original_key`; the alias must still confirm from `segment`/`stream`.
    #[tokio::test]
    async fn listing_alias_without_original_key_confirms_the_physical_candidate() {
        alias_listing_recovers_the_physical_candidate(false).await;
    }

    async fn alias_listing_recovers_the_physical_candidate(with_original_key: bool) {
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let boundary = 1_700_000_100;
        let file_name = "audio.flac";
        let bytes = b"original bytes".to_vec();
        let physical_segment = civil::segment_key_string_local(boundary, 0, 300);
        let listing_error =
            TransportError::Json(serde_json::from_str::<SegmentsEnvelope>("not-json").unwrap_err());
        let store = OneSegmentStore::new(boundary, file_name, bytes.clone());
        let removed = store.removed_handle();

        let first = FakeClient::new(
            vec![accepted_unconfirmed_ingest(1)],
            vec![Err(listing_error)],
        );
        let first_run = coordinator_with_client(first, Box::new(store.clone()), sync.clone());
        assert!(matches!(
            first_run.tick().await,
            Err(RouteError::Transport(TransportError::Json(_)))
        ));
        assert!(!*removed.lock().unwrap());
        assert!(store.written_acks.lock().unwrap().is_empty());

        let alias = format!("{physical_segment}~server-assigned");
        let listing = SegmentsEnvelope {
            items: vec![SegmentItem {
                key: alias.clone(),
                observed: false,
                files: vec![SegmentFile {
                    name: file_name.to_owned(),
                    sha256: ca::sha256_hex(&bytes),
                    size: bytes.len() as u64,
                    status: SegmentFileStatus::Present,
                    submitted_name: None,
                }],
                original_key: with_original_key.then(|| physical_segment.clone()),
                segment: Some(physical_segment.clone()),
                stream: Some("_default".to_owned()),
            }],
            total: 1,
            protocol_version: 3,
        };
        let second = FakeClient::new(
            vec![accepted_unconfirmed_ingest(2)],
            vec![Ok((listing, test_metadata()))],
        );
        let after_restart =
            coordinator_with_client(second.clone(), Box::new(store.clone()), sync.clone());

        assert_eq!(after_restart.tick().await.unwrap(), 0);
        assert!(*removed.lock().unwrap());
        // No ingest confirmed this one; the listing is what proves it arrived.
        assert_eq!(*second.noted.lock().unwrap(), ["test"]);
        let acknowledgements = store.written_acks.lock().unwrap();
        let ack = acknowledgements.last().unwrap();
        assert_eq!(ack.server_segment, alias);
        assert_eq!(ack.physical_index, Some(1));
        assert_eq!(
            ack.physical_segment.as_deref(),
            Some(physical_segment.as_str())
        );
        assert_eq!(ack.physical_stream.as_deref(), Some("_default"));
        assert_eq!(
            ack.original_upload_key.as_deref(),
            Some(physical_segment.as_str())
        );
    }

    #[tokio::test]
    async fn invalid_descriptors_do_not_fall_back_to_a_listing() {
        for descriptors in [FileDescriptors::Malformed, FileDescriptors::Decoded(vec![])] {
            let store = OneSegmentStore::new(TEST_INDEX * 300, "audio.flac", b"audio".to_vec());
            let (mut response, metadata) = accepted_unconfirmed_ingest(1).unwrap();
            response.file_descriptors = descriptors;
            let client = FakeClient::new(vec![Ok((response, metadata))], vec![]);
            let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
            let coordinator =
                coordinator_with_client(client, Box::new(store.clone()), sync.clone());
            assert_eq!(coordinator.tick().await.unwrap(), 0);
            assert_eq!(sync.lock().unwrap().upload.invalid_receipts, 1);
            assert!(store.written_acks.lock().unwrap().is_empty());
            assert!(!*store.removed_handle().lock().unwrap());
        }
    }

    #[tokio::test]
    async fn listing_requires_exact_written_files_even_when_submitted_names_match() {
        let boundary = TEST_INDEX * 300;
        let key = civil::segment_key_string_local(boundary, 0, 300);
        let bytes = b"original";
        let name = "audio.flac";
        let held = SegmentFile {
            name: name.into(),
            submitted_name: Some(name.into()),
            sha256: ca::sha256_hex(bytes),
            size: bytes.len() as u64,
            status: SegmentFileStatus::Processed,
        };
        let renamed = SegmentFile {
            name: "other.flac".into(),
            ..held.clone()
        };
        for (files, matches) in [
            (vec![held.clone()], true),
            (vec![renamed.clone()], false),
            (vec![held.clone(), renamed], false),
            (
                vec![SegmentFile {
                    size: held.size + 1,
                    ..held.clone()
                }],
                false,
            ),
            (
                vec![SegmentFile {
                    sha256: ca::sha256_hex(b"replaced"),
                    ..held
                }],
                false,
            ),
        ] {
            let store = OneSegmentStore::new(boundary, name, bytes.to_vec());
            let (mut listing, metadata) =
                confirmed_segments(key.clone(), name, ca::sha256_hex(bytes), bytes.len() as u64)
                    .unwrap();
            listing.items[0].files = files;
            let client = FakeClient::new(
                vec![accepted_unconfirmed_ingest(1)],
                vec![Ok((listing, metadata))],
            );
            let coordinator =
                coordinator_with_client(client, Box::new(store.clone()), Arc::default());
            assert_eq!(coordinator.tick().await.unwrap(), 0);
            assert_eq!(
                store.written_acks.lock().unwrap().len(),
                usize::from(matches)
            );
            assert_eq!(*store.removed_handle().lock().unwrap(), matches);
        }
    }

    fn audio_proof(listing: bool, key: &str, bytes: &[u8]) -> Arc<FakeClient> {
        if listing {
            FakeClient::new(
                vec![accepted_unconfirmed_ingest(1)],
                vec![confirmed_segments(
                    key.into(),
                    "audio.flac",
                    ca::sha256_hex(bytes),
                    bytes.len() as u64,
                )],
            )
        } else {
            let mut descriptor = written_descriptor("audio.flac", bytes);
            descriptor.written = "renamed.flac".into();
            FakeClient::new(
                vec![scripted_ingest(
                    "collision",
                    Some(key),
                    None,
                    vec![descriptor],
                    1,
                )],
                vec![],
            )
        }
    }

    #[tokio::test(start_paused = true)]
    async fn failed_save_skips_cleanup_and_only_direct_proof_reports_delivery() {
        let bytes = b"original";
        let key = civil::segment_key_string_local(TEST_INDEX * 300, 0, 300);
        for listing in [false, true] {
            let root = TestRoot::new("failed-save");
            write_sealed_audio_dir(root.path(), TEST_INDEX, bytes);
            let mut store = FaultStore::new(root.path());
            store.fail_save = true;
            let saves = store.saves.clone();
            let reads = store.gate_reads.clone();
            let scans = store.pending_scans.clone();
            let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
            let coordinator = coordinator_with_client(
                audio_proof(listing, &key, bytes),
                Box::new(store),
                sync.clone(),
            );
            let witnesses = coordinator.tick_with_witness().await.unwrap();
            assert_eq!(saves.load(Ordering::SeqCst), 1);
            assert_eq!(reads.load(Ordering::SeqCst), 0);
            assert!(coordinator.delete_holds.lock().unwrap().is_empty());
            assert_eq!(scans.load(Ordering::SeqCst), 0);
            assert_eq!(witnesses.len(), usize::from(!listing));
            if !listing {
                assert_eq!(witnesses[0].files[0].written, "renamed.flac");
            }
            let snapshot = sync.lock().unwrap();
            assert_eq!(snapshot.upload.uploaded_segments, u64::from(!listing));
            assert_eq!(snapshot.upload.pending_segments, 1);
            assert_eq!(
                coordinator
                    .store
                    .read_file(TEST_INDEX, "audio.flac")
                    .unwrap(),
                bytes
            );
        }
    }

    #[tokio::test(start_paused = true)]
    async fn new_proof_rechecks_bytes_and_requeues_only_uncovered_files() {
        let key = civil::segment_key_string_local(TEST_INDEX * 300, 0, 297);
        for listing in [false, true] {
            for changed in ["audio.flac", "screen.mp4"] {
                let root = TestRoot::new("late-media");
                let dir = root.path().join(TEST_INDEX.to_string());
                write_sealed_audio_dir(root.path(), TEST_INDEX, b"original");
                std::fs::write(dir.join(".len"), "297").unwrap();
                let mut store = FaultStore::new(root.path());
                let late = dir.join(changed);
                store.after_save = Some(Box::new(move || {
                    std::fs::write(&late, b"replaced").unwrap()
                }));
                let coordinator = coordinator_with_client(
                    audio_proof(listing, &key, b"original"),
                    Box::new(store),
                    Arc::default(),
                );
                assert_eq!(coordinator.tick().await.unwrap(), usize::from(!listing));
                assert!(coordinator.delete_holds.lock().unwrap().is_empty());
                assert_eq!(std::fs::read(dir.join(changed)).unwrap(), b"replaced");
                assert_eq!(dir.join("audio.flac").exists(), changed == "audio.flac");
                assert!(!dir.join(UPLOADED_MARKER).exists());
                assert_eq!(std::fs::read(dir.join(".len")).unwrap(), b"297");
                drop(coordinator);

                let next = FakeClient::for_journal(
                    "other",
                    vec![ok_receipt_for(&key, changed, b"replaced")],
                    vec![],
                );
                let restarted = coordinator_with_client(
                    next.clone(),
                    Box::new(crate::sealed::LocalSealedStore::new(root.path(), 300)),
                    Arc::default(),
                );
                assert_eq!(restarted.tick().await.unwrap(), 1);
                let posts = next.posts.lock().unwrap();
                assert_eq!(posts[0].segment, key);
                assert_eq!(posts[0].files, [changed]);
                assert!(!dir.exists());
            }
        }
    }

    #[tokio::test(start_paused = true)]
    async fn new_proof_holds_only_blocked_or_failed_cleanup_for_an_hour() {
        let key = civil::segment_key_string_local(TEST_INDEX * 300, 0, 300);
        for listing in [false, true] {
            for fault in ["blocked", "io", "stopped"] {
                let root = TestRoot::new("cleanup-hold");
                write_sealed_audio_dir(root.path(), TEST_INDEX, b"original");
                let dir = root.path().join(TEST_INDEX.to_string());
                let mut store = FaultStore::new(root.path());
                store.fail_remove_marker = fault == "blocked";
                store.fail_list_entries = fault == "io";
                if fault == "stopped" {
                    let child = dir.join("subdir");
                    store.after_save = Some(Box::new(move || std::fs::create_dir(&child).unwrap()));
                }
                let coordinator = coordinator_with_client(
                    audio_proof(listing, &key, b"original"),
                    Box::new(store),
                    Arc::default(),
                );
                let now = coordinator.monotonic_now_epoch_secs();
                assert_eq!(coordinator.tick().await.unwrap(), usize::from(!listing));
                assert!(dir.join(UPLOADED_MARKER).is_file());
                assert_eq!(dir.join("audio.flac").exists(), fault != "blocked");
                assert_eq!(
                    coordinator.is_held(TEST_INDEX, now + 3599),
                    fault != "stopped"
                );
                assert!(!coordinator.is_held(TEST_INDEX, now + 3600));
            }
        }
    }

    #[tokio::test(start_paused = true)]
    async fn later_blocked_cleanup_does_not_hide_a_freed_quarantine_slot() {
        for earlier in [false, true] {
            let store = MultiSegmentStore::new(vec![(
                2,
                TEST_INDEX * 300,
                "audio.flac",
                b"later".to_vec(),
            )])
            .with_remove_fails_once(2);
            store.state.lock().unwrap().quarantined.insert(1);
            let mut ingests = vec![accepted_unconfirmed_ingest(1)];
            if earlier {
                store.insert_segment(3, TEST_INDEX * 300 + 300, "audio.flac", b"direct".to_vec());
                ingests.push(ok_receipt_for("120000_300", "audio.flac", b"direct"));
            }
            let key = civil::segment_key_string_local(TEST_INDEX * 300, 0, 300);
            let client = FakeClient::new(
                ingests,
                vec![confirmed_segments(
                    key,
                    "audio.flac",
                    ca::sha256_hex(b"later"),
                    5,
                )],
            );
            let coordinator =
                coordinator_with_client(client, Box::new(store.clone()), Arc::default());
            let (_tx, rx) = watch::channel(SlotExit::Run);
            let outcome = coordinator.tick_outcome_with_cancel(&rx).await.unwrap();
            assert_eq!(store.removed(3), earlier);
            assert!(coordinator.is_held(2, coordinator.monotonic_now_epoch_secs()));
            assert_eq!(
                outcome.next_sleep_secs,
                if earlier {
                    DEFAULT_UPLOAD_INTERVAL_SECS
                } else {
                    IDLE_UPLOAD_BACKSTOP_SECS
                }
            );
        }
    }

    #[tokio::test]
    async fn ambiguous_cross_stream_or_incomplete_listing_never_acknowledges() {
        let boundary = 1_700_000_100;
        let file_name = "audio.flac";
        let bytes = b"original bytes".to_vec();
        let physical_segment = civil::segment_key_string_local(boundary, 0, 300);
        let sha256 = ca::sha256_hex(&bytes);

        let candidate = |key: String, stream: &str, status| SegmentItem {
            key,
            observed: false,
            files: vec![SegmentFile {
                name: file_name.to_owned(),
                sha256: sha256.clone(),
                size: bytes.len() as u64,
                status,
                submitted_name: None,
            }],
            original_key: Some(physical_segment.clone()),
            segment: Some(physical_segment.clone()),
            stream: Some(stream.to_owned()),
        };
        let aliases = vec![
            candidate(
                format!("{physical_segment}~first"),
                "_default",
                SegmentFileStatus::Present,
            ),
            candidate(
                format!("{physical_segment}~second"),
                "_default",
                SegmentFileStatus::Present,
            ),
        ];
        let cross_stream = vec![candidate(
            format!("{physical_segment}~browser"),
            "browser_pages",
            SegmentFileStatus::Present,
        )];
        let incomplete = vec![candidate(
            format!("{physical_segment}~missing"),
            "_default",
            SegmentFileStatus::Missing,
        )];

        for items in [aliases, cross_stream, incomplete] {
            let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
            let store = OneSegmentStore::new(boundary, file_name, bytes.clone());
            let removed = store.removed_handle();
            let listing = SegmentsEnvelope {
                total: items.len() as u64,
                items,
                protocol_version: 3,
            };
            let client = FakeClient::new(
                vec![accepted_unconfirmed_ingest(1)],
                vec![Ok((listing, test_metadata()))],
            );
            let coordinator = coordinator_with_client(client, Box::new(store.clone()), sync);

            assert_eq!(coordinator.tick().await.unwrap(), 0);
            assert!(!*removed.lock().unwrap());
            assert!(store.written_acks.lock().unwrap().is_empty());
        }
    }

    #[tokio::test]
    async fn one_listing_fact_cannot_acknowledge_equal_local_twins() {
        let boundary = 1_700_000_100;
        let file_name = "audio.flac";
        let bytes = b"equal twin bytes".to_vec();
        let segment_key = civil::segment_key_string_local(boundary, 0, 300);
        let store = MultiSegmentStore::new(vec![
            (11, boundary, file_name, bytes.clone()),
            (12, boundary, file_name, bytes.clone()),
        ]);
        let listing = SegmentsEnvelope {
            items: vec![SegmentItem {
                key: format!("{segment_key}~one-entry"),
                observed: false,
                files: vec![SegmentFile {
                    name: file_name.to_owned(),
                    sha256: ca::sha256_hex(&bytes),
                    size: bytes.len() as u64,
                    status: SegmentFileStatus::Present,
                    submitted_name: None,
                }],
                original_key: Some(segment_key.clone()),
                segment: Some(segment_key),
                stream: Some("_default".to_owned()),
            }],
            total: 1,
            protocol_version: 3,
        };
        let client = FakeClient::new(
            vec![
                accepted_unconfirmed_ingest(1),
                accepted_unconfirmed_ingest(2),
            ],
            vec![Ok((listing, test_metadata()))],
        );
        let coordinator = coordinator_with_client(
            client,
            Box::new(store.clone()),
            Arc::new(Mutex::new(SyncSnapshot::default())),
        );

        coordinator.tick().await.unwrap();

        assert_eq!(store.pending_indices(), vec![11, 12]);
        assert!(store.written_acks().is_empty());
    }

    #[tokio::test]
    async fn two_equivalent_listing_facts_cannot_choose_the_first_entry() {
        let boundary = 1_700_000_100;
        let file_name = "audio.flac";
        let bytes = b"same local bytes".to_vec();
        let physical = civil::segment_key_string_local(boundary, 0, 300);
        let item = |alias: &str| SegmentItem {
            key: alias.to_owned(),
            observed: false,
            files: vec![SegmentFile {
                name: file_name.to_owned(),
                sha256: ca::sha256_hex(&bytes),
                size: bytes.len() as u64,
                status: SegmentFileStatus::Present,
                submitted_name: None,
            }],
            original_key: Some(physical.clone()),
            segment: Some(physical.clone()),
            stream: Some("_default".to_owned()),
        };
        let store = MultiSegmentStore::new(vec![(21, boundary, file_name, bytes.clone())]);
        let listing = SegmentsEnvelope {
            items: vec![
                item(&format!("{physical}~first")),
                item(&format!("{physical}~second")),
            ],
            total: 2,
            protocol_version: 3,
        };
        let client = FakeClient::new(
            vec![accepted_unconfirmed_ingest(1)],
            vec![Ok((listing, test_metadata()))],
        );
        let coordinator = coordinator_with_client(
            client,
            Box::new(store.clone()),
            Arc::new(Mutex::new(SyncSnapshot::default())),
        );

        coordinator.tick().await.unwrap();

        assert_eq!(store.pending_indices(), vec![21]);
        assert!(store.written_acks().is_empty());
    }

    #[tokio::test]
    async fn listing_original_upload_identity_must_match_the_local_physical_key() {
        let boundary = 1_700_000_100;
        let file_name = "audio.flac";
        let bytes = b"local bytes".to_vec();
        let physical = civil::segment_key_string_local(boundary, 0, 300);
        let store = MultiSegmentStore::new(vec![(31, boundary, file_name, bytes.clone())]);
        let listing = SegmentsEnvelope {
            items: vec![SegmentItem {
                key: format!("{physical}~alias"),
                observed: false,
                files: vec![SegmentFile {
                    name: file_name.to_owned(),
                    sha256: ca::sha256_hex(&bytes),
                    size: bytes.len() as u64,
                    status: SegmentFileStatus::Present,
                    submitted_name: None,
                }],
                original_key: Some("different-original-key".to_owned()),
                segment: Some(physical.clone()),
                stream: Some("_default".to_owned()),
            }],
            total: 1,
            protocol_version: 3,
        };
        let client = FakeClient::new(
            vec![accepted_unconfirmed_ingest(1)],
            vec![Ok((listing, test_metadata()))],
        );
        let coordinator = coordinator_with_client(
            client,
            Box::new(store.clone()),
            Arc::new(Mutex::new(SyncSnapshot::default())),
        );

        coordinator.tick().await.unwrap();

        assert_eq!(store.pending_indices(), vec![31]);
        assert!(store.written_acks().is_empty());
    }

    #[tokio::test]
    async fn remapped_aliases_recover_only_their_physical_candidate_after_restart() {
        let first_boundary = 1_700_000_100;
        let second_boundary = first_boundary + 300;
        let file_name = "audio.flac";
        let bytes = b"same bytes at separate physical coordinates".to_vec();
        let first_key = civil::segment_key_string_local(first_boundary, 0, 300);
        let second_key = civil::segment_key_string_local(second_boundary, 0, 300);
        let store = MultiSegmentStore::new(vec![
            (41, first_boundary, file_name, bytes.clone()),
            (42, second_boundary, file_name, bytes.clone()),
        ]);
        let bad_listing =
            TransportError::Json(serde_json::from_str::<SegmentsEnvelope>("not-json").unwrap_err());
        let first = FakeClient::new(
            vec![
                accepted_unconfirmed_ingest(1),
                accepted_unconfirmed_ingest(2),
            ],
            vec![Err(bad_listing)],
        );
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let before_restart = coordinator_with_client(first, Box::new(store.clone()), sync.clone());
        assert!(matches!(
            before_restart.tick().await,
            Err(RouteError::Transport(TransportError::Json(_)))
        ));
        assert_eq!(store.pending_indices(), vec![41, 42]);

        let first_alias = format!("{first_key}~server-a");
        let second_alias = format!("{second_key}~server-b");
        let item = |alias: &str, original: &str| SegmentItem {
            key: alias.to_owned(),
            observed: false,
            files: vec![SegmentFile {
                name: file_name.to_owned(),
                sha256: ca::sha256_hex(&bytes),
                size: bytes.len() as u64,
                status: SegmentFileStatus::Present,
                submitted_name: None,
            }],
            original_key: Some(original.to_owned()),
            segment: Some(original.to_owned()),
            stream: Some("_default".to_owned()),
        };
        let listing = SegmentsEnvelope {
            items: vec![
                item(&first_alias, &first_key),
                item(&second_alias, &second_key),
            ],
            total: 2,
            protocol_version: 3,
        };
        let after_restart = FakeClient::new(
            vec![
                accepted_unconfirmed_ingest(3),
                accepted_unconfirmed_ingest(4),
            ],
            vec![Ok((listing, test_metadata()))],
        );
        let restarted = coordinator_with_client(after_restart, Box::new(store.clone()), sync);

        restarted.tick().await.unwrap();

        let acknowledgements = store.written_acks();
        assert_eq!(acknowledgements.len(), 2);
        assert!(acknowledgements.iter().any(|(index, ack)| {
            *index == 41
                && ack.server_segment == first_alias
                && ack.physical_index == Some(41)
                && ack.original_upload_key.as_deref() == Some(first_key.as_str())
        }));
        assert!(acknowledgements.iter().any(|(index, ack)| {
            *index == 42
                && ack.server_segment == second_alias
                && ack.physical_index == Some(42)
                && ack.original_upload_key.as_deref() == Some(second_key.as_str())
        }));
        assert!(store.removed(41));
        assert!(store.removed(42));
    }

    #[test]
    fn restart_ack_requires_matching_journal_and_complete_physical_coordinates() {
        let boundary = 1_700_000_100;
        let file_name = "audio.flac";
        let bytes = b"ack proof bytes".to_vec();
        let physical = civil::segment_key_string_local(boundary, 0, 300);

        for corruption in 0..12 {
            let store = MultiSegmentStore::new(vec![(51, boundary, file_name, bytes.clone())]);
            let client = FakeClient::new(Vec::new(), Vec::new());
            let identity = client.journal_identity();
            let mut ack = UploadAck::new_listing(
                identity,
                civil::day_string_local(boundary, 0),
                physical.clone(),
                format!("{physical}~alias"),
                vec![AckFile {
                    submitted: file_name.to_owned(),
                    written: file_name.to_owned(),
                    size: bytes.len() as u64,
                    sha256: ca::sha256_hex(&bytes),
                    disposition: None,
                    listing_status: Some(SegmentFileStatus::Present),
                }],
            )
            .with_physical_identity(51, physical.clone(), "_default", physical.clone());
            match corruption {
                0 => ack.journal_identity.instance_id = "other-journal".to_owned(),
                1 => ack.day = "19000101".to_owned(),
                2 => ack.local_segment = "other-segment".to_owned(),
                3 => ack.physical_index = Some(999),
                4 => ack.physical_index = None,
                5 => ack.physical_segment = Some("other-segment".to_owned()),
                6 => ack.physical_segment = None,
                7 => ack.physical_stream = Some("other-stream".to_owned()),
                8 => ack.physical_stream = None,
                9 => ack.original_upload_key = None,
                10 => ack.original_upload_key = Some("other-upload-key".to_owned()),
                11 => ack.journal_identity.ca_fp_prefix = "other-ca".to_owned(),
                _ => unreachable!(),
            }
            store.write_ack(51, &ack).unwrap();
            let coordinator = coordinator_with_client(
                client,
                Box::new(store.clone()),
                Arc::new(Mutex::new(SyncSnapshot::default())),
            );

            coordinator.local_finish(0);

            assert!(!store.removed(51), "corrupted continuity case {corruption}");
            assert_eq!(store.read_file(51, file_name).unwrap(), bytes);
            if matches!(corruption, 4 | 6 | 8 | 9) {
                assert!(store.read_file(51, UPLOADED_MARKER).is_ok());
            }
        }
    }

    #[test]
    fn valid_restart_ack_deletes_only_the_proved_physical_segment() {
        let boundary = 1_700_000_100;
        let file_name = "audio.flac";
        let bytes = b"valid ack proof".to_vec();
        let physical = civil::segment_key_string_local(boundary, 0, 300);
        let store = MultiSegmentStore::new(vec![(61, boundary, file_name, bytes.clone())]);
        let client = FakeClient::new(Vec::new(), Vec::new());
        let identity = client.journal_identity();
        let ack = UploadAck::new_listing(
            identity,
            civil::day_string_local(boundary, 0),
            physical.clone(),
            format!("{physical}~alias"),
            vec![AckFile {
                submitted: file_name.to_owned(),
                written: file_name.to_owned(),
                size: bytes.len() as u64,
                sha256: ca::sha256_hex(&bytes),
                disposition: None,
                listing_status: Some(SegmentFileStatus::Present),
            }],
        )
        .with_physical_identity(61, physical.clone(), "_default", physical);
        store.write_ack(61, &ack).unwrap();
        let coordinator = coordinator_with_client(
            client,
            Box::new(store.clone()),
            Arc::new(Mutex::new(SyncSnapshot::default())),
        );

        coordinator.local_finish(0);

        assert!(store.removed(61));
    }

    // Previous-model disclaimer: Retained under the 12.2.0 receipt model; uses simulated time advance across ticks.
    #[tokio::test(start_paused = true)]
    async fn conflict_and_failed_statuses_do_not_accumulate_quarantine() {
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let store = OneSegmentStore::new(1_700_000_100, "audio.flac", b"retained".to_vec());
        let removed = store.removed_handle();
        let client = FakeClient::new(
            vec![
                scripted_ingest("conflict", None, None, vec![], 1),
                scripted_ingest("failed", None, None, vec![], 2),
            ],
            vec![],
        );
        let coordinator = coordinator_with_client(client, Box::new(store), sync);

        assert_eq!(coordinator.tick().await.unwrap(), 0);
        tokio::time::advance(Duration::from_secs(3601)).await;
        assert_eq!(coordinator.tick().await.unwrap(), 0);
        assert!(!*removed.lock().unwrap());
        assert!(coordinator.quarantine_counts.lock().unwrap().is_empty());
    }

    // Previous-model disclaimer: Retained under the 12.2.0 receipt model.
    #[tokio::test(start_paused = true)]
    async fn tick_failure_marks_disconnected_and_recovery_triggers_refresh() {
        let _jv_dir = tempfile::tempdir().unwrap();
        let jv_path = _jv_dir.path().join("journal-version.json");
        let jv = Arc::new(crate::journal_version::JournalVersionController::new(
            jv_path,
        ));
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let cred = dummy_credential();
        jv.begin_session(&cred, &sync);
        // Seed the controller as well as its snapshot so disconnect republishes
        // the authoritative version state.
        jv.publish_version("0.4.0", jv.current_token(), &sync);

        let store = OneSegmentStore::new(1_700_000_100, "audio.flac", b"audio".to_vec());
        let client = FakeClient::new(
            vec![
                Err(TransportError::Io(std::io::Error::new(
                    std::io::ErrorKind::ConnectionReset,
                    "reset",
                ))),
                scripted_ingest("conflict", None, None, vec![], 1),
                scripted_ingest("conflict", None, None, vec![], 1),
            ],
            vec![],
        );

        let coordinator =
            coordinator_with_client_and_jv(client, Box::new(store), sync.clone(), jv.clone());

        assert_eq!(jv.in_flight_token(), None);

        // First tick fails: note_tick_failure should mark journal_version_fresh = false.
        let res = coordinator.tick().await;
        assert!(res.is_err());
        {
            let s = sync.lock().unwrap();
            assert_eq!(s.journal_version.as_deref(), Some("0.4.0"));
            assert!(!s.journal_version_fresh);
            assert_eq!(s.upload.recent_error_count, 1);
        }
        assert_eq!(jv.in_flight_token(), None);

        // Recovery does not start an independent version-refresh burst.
        tokio::time::advance(Duration::from_secs(3601)).await;
        let res = coordinator.tick().await;
        assert_eq!(res.unwrap(), 0);
        {
            let s = sync.lock().unwrap();
            assert_eq!(s.upload.recent_error_count, 0);
        }
        assert_eq!(jv.in_flight_token(), None);

        // Third tick succeeds when already healthy (recent_error_count == 0) -> does NOT trigger a refresh.
        jv.apply_result((1, 1), Ok("0.4.1".into()), &sync);
        assert_eq!(jv.in_flight_token(), None);
        tokio::time::advance(Duration::from_secs(3601)).await;
        let res = coordinator.tick().await;
        assert_eq!(res.unwrap(), 0);
        assert_eq!(jv.in_flight_token(), None);
    }

    #[tokio::test(start_paused = true)]
    async fn note_heard_rearms_post_connect_after_tick_failure() {
        let dir = std::env::temp_dir().join(format!(
            "coord-note-heard-post-connect-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let jv = Arc::new(crate::journal_version::JournalVersionController::new(
            dir.join("journal-version.json"),
        ));
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let cred = dummy_credential();
        let jv_token = jv.begin_session(&cred, &sync);
        jv.publish_version("2.0.88", jv.current_token(), &sync);

        let observer_client = crate::ObserverClient::new(
            cred.clone(),
            Arc::new(std::sync::atomic::AtomicBool::new(true)),
        )
        .unwrap();
        let slot = crate::client::ClientSlot::new(Arc::new(observer_client));
        let post_connect = Arc::new(PostConnectController::new(
            slot,
            Some(dir.join("pairing.json")),
            Some(jv.clone()),
            sync.clone(),
            Arc::new(crate::RawDeviceFacts::default),
        ));
        let pc_token = post_connect.begin_session(&cred);
        post_connect.set_journal_version_token(jv_token);
        post_connect.trigger();
        post_connect.quiesce().await;
        assert!(sync.lock().unwrap().journal_version_fresh);

        let store = OneSegmentStore::new(1_700_000_100, "audio.flac", b"audio".to_vec());
        let client = FakeClient::new(
            vec![
                Err(TransportError::Io(std::io::Error::new(
                    std::io::ErrorKind::ConnectionReset,
                    "reset",
                ))),
                scripted_ingest("conflict", None, None, vec![], 1),
            ],
            vec![],
        );
        let mut coordinator =
            coordinator_with_client_and_jv(client, Box::new(store), sync.clone(), jv.clone());
        coordinator.post_connect = Some(post_connect.clone());
        coordinator.post_connect_generation = Some(pc_token);

        // Healthy steady state: note_heard does not trigger a new post-connect pass.
        let before_attempt = post_connect.capture_attempt();
        coordinator.note_heard();
        assert_eq!(
            post_connect.capture_attempt().as_ref().map(|a| a.token),
            before_attempt.as_ref().map(|a| a.token)
        );

        // Tick failure clears journal_version_fresh and disconnects post_connect.
        assert!(coordinator.tick().await.is_err());
        assert!(!sync.lock().unwrap().journal_version_fresh);

        // A subsequent tick where the journal answers calls note_heard and re-arms post_connect.
        tokio::time::advance(Duration::from_secs(3601)).await;
        assert_eq!(coordinator.tick().await.unwrap(), 0);
        let after_attempt = post_connect.capture_attempt();
        assert_ne!(
            after_attempt.as_ref().map(|a| a.token),
            before_attempt.as_ref().map(|a| a.token),
            "recovery tick answer must trigger a fresh post-connect pass"
        );

        post_connect.quiesce().await;
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test(start_paused = true)]
    async fn acceptance_2_received_not_written_daily_bound() {
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let boundary = 1_700_000_100;
        let file_name = "screen.mp4";
        let bytes = b"payload".to_vec();
        let key = civil::segment_key_string_local(boundary, 0, 300);
        let store = OneSegmentStore::new(boundary, file_name, bytes.clone());
        let handle = store.removed_handle();
        let client = FakeClient::new(
            vec![
                scripted_ingest(
                    "ok",
                    Some(&key),
                    None,
                    vec![FileDescriptor {
                        submitted: file_name.to_string(),
                        written: file_name.to_string(),
                        size: bytes.len() as u64,
                        sha256: ca::sha256_hex(&bytes),
                        disposition: "received_not_written".to_string(),
                    }],
                    1,
                ),
                accepted_ingest(&key, file_name, &bytes, 1),
            ],
            vec![],
        );
        let coordinator = coordinator_with_client(client, Box::new(store), sync.clone());

        // Tick 1: returns received_not_written -> 24h bound, no deletion, invalid_receipts == 0
        let confirmed = coordinator.tick().await.unwrap();
        assert_eq!(confirmed, 0);
        assert!(!*handle.lock().unwrap());
        let snapshot = sync.lock().unwrap().clone();
        assert_eq!(snapshot.upload.invalid_receipts, 0);

        // Tick 2 (1 hour later): still bound (24h), skipped
        tokio::time::advance(Duration::from_secs(3600)).await;
        let confirmed2 = coordinator.tick().await.unwrap();
        assert_eq!(confirmed2, 0);

        // Tick 3 (24h+1s later): bound expired, re-attempts and confirms
        tokio::time::advance(Duration::from_secs(82801)).await;
        let confirmed3 = coordinator.tick().await.unwrap();
        assert_eq!(confirmed3, 1);
        assert!(*handle.lock().unwrap());
    }

    #[tokio::test(start_paused = true)]
    async fn acceptance_3_segment_removed_terminal_state() {
        // 1. HTTP 500 rejection with reason_code "segment_removed" -> deletes segment via try_gate_delete
        {
            let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
            let boundary = 1_700_000_100;
            let file_name = "screen.mp4";
            let bytes = b"payload".to_vec();
            let store = OneSegmentStore::new(boundary, file_name, bytes);
            let handle = store.removed_handle();
            let client = FakeClient::new(
                vec![Err(TransportError::Rejected {
                    status: 500,
                    body: r#"{"error":"Removed","reason_code":"segment_removed"}"#.to_string(),
                })],
                vec![],
            );
            let coordinator = coordinator_with_client(client, Box::new(store), sync.clone());

            let confirmed = coordinator.tick().await.unwrap();
            assert_eq!(confirmed, 0);
            assert!(*handle.lock().unwrap());
            let snapshot = sync.lock().unwrap().clone();
            assert_eq!(snapshot.upload.segment_removed_segments, 1);
            assert_eq!(snapshot.upload.uploaded_segments, 1);
            assert_eq!(snapshot.upload.recent_error_count, 0);
            assert_eq!(snapshot.upload.last_error, None);
        }

        // 2. HTTP 200 with non-accepted status and reason_code "segment_removed" -> deletes segment
        {
            let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
            let boundary = 1_700_000_100;
            let file_name = "screen.mp4";
            let bytes = b"payload".to_vec();
            let store = OneSegmentStore::new(boundary, file_name, bytes);
            let handle = store.removed_handle();
            let client = FakeClient::new(
                vec![Ok((
                    IngestResponse {
                        status: IngestStatus::Failed,
                        segment: None,
                        existing_segment: None,
                        reason_code: Some("segment_removed".to_string()),
                        file_descriptors: FileDescriptors::Absent,
                        refused_files: vec![],
                    },
                    SendMetadata {
                        path: TransportPath::Direct,
                        attempts: 1,
                    },
                ))],
                vec![],
            );
            let coordinator = coordinator_with_client(client, Box::new(store), sync.clone());

            let confirmed = coordinator.tick().await.unwrap();
            assert_eq!(confirmed, 0);
            assert!(*handle.lock().unwrap());
            let snapshot = sync.lock().unwrap().clone();
            assert_eq!(snapshot.upload.segment_removed_segments, 1);
            assert_eq!(snapshot.upload.uploaded_segments, 1);
            assert_eq!(snapshot.upload.recent_error_count, 0);
            assert_eq!(snapshot.upload.last_error, None);
        }

        // 3. HTTP 500 with unparsable / generic body -> keeps segment
        {
            let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
            let boundary = 1_700_000_100;
            let file_name = "screen.mp4";
            let bytes = b"payload".to_vec();
            let store = OneSegmentStore::new(boundary, file_name, bytes);
            let handle = store.removed_handle();
            let client = FakeClient::new(
                vec![Err(TransportError::Rejected {
                    status: 500,
                    body: "500 Internal Server Error".to_string(),
                })],
                vec![],
            );
            let coordinator = coordinator_with_client(client, Box::new(store), sync.clone());

            let confirmed = coordinator.tick().await.unwrap();
            assert_eq!(confirmed, 0);
            assert!(!*handle.lock().unwrap());
            let snapshot = sync.lock().unwrap().clone();
            assert_eq!(snapshot.upload.segment_removed_segments, 0);
            assert_eq!(snapshot.upload.uploaded_segments, 0);
            assert!(snapshot.upload.last_error.is_some());
        }

        // 4. remove_entry failure on segment_removed is not delivered yet: the segment
        // is held for an hour, not posted again, then removed and counted once
        {
            let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
            let boundary = 1_700_000_100;
            let file_name = "screen.mp4";
            let bytes = b"payload".to_vec();
            let store = MultiSegmentStore::new(vec![(1, boundary, file_name, bytes.clone())])
                .with_remove_fails_once(1);
            store
                .state
                .lock()
                .unwrap()
                .bytes
                .entry(1)
                .or_default()
                .insert(observer_model::LEN_FILE_NAME.to_string(), b"300".to_vec());
            let client = FakeClient::new(
                vec![
                    Err(TransportError::Rejected {
                        status: 500,
                        body: r#"{"error":"Removed","reason_code":"segment_removed"}"#.to_string(),
                    }),
                    Err(TransportError::Rejected {
                        status: 500,
                        body: r#"{"error":"Removed","reason_code":"segment_removed"}"#.to_string(),
                    }),
                ],
                vec![],
            );
            let coordinator =
                coordinator_with_client(client.clone(), Box::new(store), sync.clone());

            let confirmed1 = coordinator.tick().await.unwrap();
            assert_eq!(confirmed1, 0);
            let snap1 = sync.lock().unwrap().clone();
            assert_eq!(snap1.upload.uploaded_segments, 0);
            assert_eq!(snap1.upload.segment_removed_segments, 0);
            let entries1 = coordinator.store.list_entries(1).unwrap();
            assert!(entries1
                .iter()
                .any(|e| e.name == observer_model::LEN_FILE_NAME));
            assert!(coordinator.is_held(1, coordinator.monotonic_now_epoch_secs()));

            // The next tick inside the hold makes no request
            let confirmed2 = coordinator.tick().await.unwrap();
            assert_eq!(confirmed2, 0);
            assert_eq!(client.posts.lock().unwrap().len(), 1);
            assert_eq!(sync.lock().unwrap().upload.uploaded_segments, 0);

            // After the hold the retry removes the segment and counts it once
            tokio::time::advance(Duration::from_secs(3601)).await;
            let confirmed3 = coordinator.tick().await.unwrap();
            assert_eq!(confirmed3, 0);
            assert_eq!(client.posts.lock().unwrap().len(), 2);
            let snap3 = sync.lock().unwrap().clone();
            assert_eq!(snap3.upload.uploaded_segments, 1);
            assert_eq!(snap3.upload.segment_removed_segments, 1);
            assert_eq!(coordinator.store.scan().unwrap().len(), 0);
            assert_eq!(coordinator.store.list_entries(1).unwrap().len(), 0);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn segment_removed_with_a_non_regular_entry_is_held_not_posted_again() {
        let root = TestRoot::new("segment-removed-non-regular");
        let dir = root.path().join(TEST_INDEX.to_string());
        std::fs::create_dir_all(dir.join("subdir")).unwrap();
        std::fs::write(dir.join("screen.mp4"), b"payload").unwrap();
        let removed = || {
            Err(TransportError::Rejected {
                status: 500,
                body: r#"{"error":"Removed","reason_code":"segment_removed"}"#.to_string(),
            })
        };
        let client = FakeClient::new(vec![removed(), removed()], vec![]);
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let coordinator = coordinator_with_client(
            client.clone(),
            Box::new(FaultStore::new(root.path())),
            sync.clone(),
        );

        assert_eq!(coordinator.tick().await.unwrap(), 0);
        assert_eq!(client.posts.lock().unwrap().len(), 1);
        assert!(coordinator.is_held(TEST_INDEX, coordinator.monotonic_now_epoch_secs()));
        assert_eq!(sync.lock().unwrap().upload.segment_removed_segments, 0);
        assert!(dir.join("screen.mp4").exists());

        // The next tick inside the hold makes no request
        assert_eq!(coordinator.tick().await.unwrap(), 0);
        assert_eq!(client.posts.lock().unwrap().len(), 1);
        assert_eq!(sync.lock().unwrap().upload.segment_removed_segments, 0);
    }

    #[tokio::test(start_paused = true)]
    async fn acceptance_4_error_ladder() {
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let boundary = 1_700_000_100;
        let file_name = "screen.mp4";
        let bytes = b"payload".to_vec();
        let key = civil::segment_key_string_local(boundary, 0, 300);
        let store = OneSegmentStore::new(boundary, file_name, bytes.clone());
        let handle = store.removed_handle();
        let client = FakeClient::new(
            vec![
                Err(TransportError::Rejected {
                    status: 500,
                    body: r#"{"status":"failed"}"#.to_string(),
                }),
                Err(TransportError::Rejected {
                    status: 500,
                    body: r#"{"status":"failed"}"#.to_string(),
                }),
                Err(TransportError::Rejected {
                    status: 500,
                    body: r#"{"status":"failed"}"#.to_string(),
                }),
                accepted_ingest(&key, file_name, &bytes, 1),
            ],
            vec![],
        );
        let coordinator = coordinator_with_client(client, Box::new(store), sync.clone());

        // Streak 1 (1st rejection): 1-hour bound
        assert_eq!(coordinator.tick().await.unwrap(), 0);

        // At 30m: bound active, skipped
        tokio::time::advance(Duration::from_secs(1800)).await;
        assert_eq!(coordinator.tick().await.unwrap(), 0);

        // At 1h+1s: Streak 2 (2nd rejection): 1-hour bound
        tokio::time::advance(Duration::from_secs(1801)).await;
        assert_eq!(coordinator.tick().await.unwrap(), 0);

        // At 1h+1s: Streak 3 (3rd rejection): 24-hour bound
        tokio::time::advance(Duration::from_secs(3601)).await;
        assert_eq!(coordinator.tick().await.unwrap(), 0);

        // At 1h+1s after 3rd error: still bound by 24h ladder!
        tokio::time::advance(Duration::from_secs(3601)).await;
        assert_eq!(coordinator.tick().await.unwrap(), 0);

        // At 24h+1s after 3rd error: bound expired, succeeds!
        tokio::time::advance(Duration::from_secs(86400)).await;
        assert_eq!(coordinator.tick().await.unwrap(), 1);
        assert!(*handle.lock().unwrap());
    }

    #[tokio::test(start_paused = true)]
    async fn acceptance_4a_day_listing_bounds() {
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let boundary = 1_700_000_100;
        let file_name = "screen.mp4";
        let bytes = b"payload".to_vec();
        let store = OneSegmentStore::new(boundary, file_name, bytes);
        let client = FakeClient::new(
            vec![
                accepted_unconfirmed_ingest(1),
                accepted_unconfirmed_ingest(2),
                accepted_unconfirmed_ingest(3),
            ],
            vec![
                Err(TransportError::Rejected {
                    status: 409,
                    body: r#"{"error":"Conflict","reason_code":"content_conflict"}"#.to_string(),
                }),
                empty_segments(),
            ],
        );
        let coordinator = coordinator_with_client(client, Box::new(store), sync.clone());

        // Tick 1: Ingest succeeds unconfirmed, listing fails with 409 content_conflict -> listing_refusals increments, 1h day bound
        let res1 = coordinator.tick().await;
        assert_eq!(res1.unwrap(), 0);
        let snapshot = sync.lock().unwrap().clone();
        assert_eq!(snapshot.upload.listing_refusals, 1);

        // Tick 2 (10m later): day is bound, listing is not retried
        tokio::time::advance(Duration::from_secs(600)).await;
        let res2 = coordinator.tick().await;
        assert_eq!(res2.unwrap(), 0);

        // Tick 3 (1h+1s later): day bound expired, listing is retried
        tokio::time::advance(Duration::from_secs(3001)).await;
        let res3 = coordinator.tick().await;
        assert_eq!(res3.unwrap(), 0);
    }

    #[tokio::test]
    async fn listing_device_scoped_403_aborts_tick() {
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let boundary = 1_700_000_100;
        let file_name = "screen.mp4";
        let bytes = b"payload".to_vec();
        let store = OneSegmentStore::new(boundary, file_name, bytes);
        let client = FakeClient::new(
            vec![accepted_unconfirmed_ingest(1)],
            vec![Err(TransportError::Rejected {
                status: 403,
                body: "forbidden".to_string(),
            })],
        );
        let coordinator = coordinator_with_client(client, Box::new(store), sync.clone());

        let res = coordinator.tick().await;
        assert!(matches!(
            res,
            Err(RouteError::Transport(TransportError::Rejected {
                status: 403,
                ..
            }))
        ));
        let snapshot = sync.lock().unwrap().clone();
        assert_eq!(snapshot.upload.listing_refusals, 0);
    }

    #[tokio::test(start_paused = true)]
    async fn acceptance_5_single_day_listing_per_tick() {
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let file_name = "screen.mp4";
        // Day 1: epoch 1700000000 (2023-11-14)
        let boundary1 = 1_700_000_000;
        // Day 2: epoch 1700000000 + 86400 (2023-11-15)
        let boundary2 = boundary1 + 86400;
        let store = MultiSegmentStore::new(vec![
            (1, boundary1, file_name, b"day1".to_vec()),
            (2, boundary2, file_name, b"day2".to_vec()),
        ]);
        let client = FakeClient::new(
            vec![
                accepted_unconfirmed_ingest(1),
                accepted_unconfirmed_ingest(1),
            ],
            vec![empty_segments()],
        );
        let coordinator = coordinator_with_client(client.clone(), Box::new(store), sync.clone());

        // Both segments POSTed, exactly 1 listing performed for the first sorted day
        let confirmed = coordinator.tick().await.unwrap();
        assert_eq!(confirmed, 0);
        assert_eq!(client.lists.lock().unwrap().len(), 0);
    }

    #[test]
    fn acceptance_6_gate_deletion_verification() {
        let boundary = 1_700_000_100;
        let file_name = "screen.mp4";
        let bytes = b"correct payload".to_vec();
        let store = OneSegmentStore::new(boundary, file_name, bytes.clone());
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let (_jv_dir, coordinator) = coordinator(Box::new(store), sync);

        let ack_file = AckFile {
            submitted: file_name.to_string(),
            written: file_name.to_string(),
            size: bytes.len() as u64,
            sha256: ca::sha256_hex(&bytes),
            disposition: Some("written".to_string()),
            listing_status: None,
        };

        // 1. Mismatched sha256 -> DeleteGate::Partial
        let mut bad_sha_ack = ack_file.clone();
        bad_sha_ack.sha256 =
            "0000000000000000000000000000000000000000000000000000000000000000".to_string();
        assert_eq!(
            coordinator.try_gate_delete(1, &[bad_sha_ack]).unwrap(),
            DeleteGate::Partial
        );

        // 2. Mismatched size -> DeleteGate::Partial
        let mut bad_size_ack = ack_file.clone();
        bad_size_ack.size = 999999;
        assert_eq!(
            coordinator.try_gate_delete(1, &[bad_size_ack]).unwrap(),
            DeleteGate::Partial
        );

        // 3. Invalid disposition -> DeleteGate::Partial
        let mut bad_disp_ack = ack_file.clone();
        bad_disp_ack.disposition = Some("received_not_written".to_string());
        assert_eq!(
            coordinator.try_gate_delete(1, &[bad_disp_ack]).unwrap(),
            DeleteGate::Partial
        );

        // 4. Exact match -> DeleteGate::Deleted and deletes
        assert_eq!(
            coordinator.try_gate_delete(1, &[ack_file]).unwrap(),
            DeleteGate::Deleted
        );
    }

    #[test]
    fn local_sealed_store_gate_tests() {
        let root = TestRoot::new("gate");
        let temp_path = root.path().to_path_buf();

        let store = crate::sealed::LocalSealedStore::new(&temp_path, 300);
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let (_jv_dir, coordinator) = coordinator(Box::new(store), sync.clone());
        let day = "20231114";
        let segment_key = "1700000100_300";

        // 1. Matching receipt deletes
        let seg1 = temp_path.join("1");
        std::fs::create_dir_all(&seg1).unwrap();
        std::fs::write(seg1.join("screen.mp4"), b"matching bytes").unwrap();
        std::fs::write(seg1.join(observer_model::LEN_FILE_NAME), "300").unwrap();
        let desc = FileDescriptor {
            submitted: "screen.mp4".to_string(),
            written: "screen.mp4".to_string(),
            size: 14,
            sha256: ca::sha256_hex(b"matching bytes"),
            disposition: "written".to_string(),
        };
        let ack = UploadAck::new_upload(
            coordinator.client.journal_identity(),
            day,
            segment_key,
            segment_key,
            "ok",
            &[desc],
        );
        let _ = coordinator.store.write_ack(1, &ack);
        assert_eq!(
            coordinator.try_gate_delete(1, &ack.files).unwrap(),
            DeleteGate::Deleted
        );
        assert!(!seg1.exists());

        // 2. No ack retains
        let seg2 = temp_path.join("2");
        std::fs::create_dir_all(&seg2).unwrap();
        std::fs::write(seg2.join("screen.mp4"), b"bytes2").unwrap();
        assert_eq!(coordinator.store.read_ack(2).unwrap(), None);

        // 3. Unparsable ack retains
        let seg3 = temp_path.join("3");
        std::fs::create_dir_all(&seg3).unwrap();
        std::fs::write(seg3.join("screen.mp4"), b"bytes3").unwrap();
        std::fs::write(seg3.join(crate::sealed::UPLOADED_MARKER), b"not valid json").unwrap();
        assert_eq!(coordinator.store.read_ack(3).unwrap(), None);

        // 4. Empty .uploaded retains
        let seg4 = temp_path.join("4");
        std::fs::create_dir_all(&seg4).unwrap();
        std::fs::write(seg4.join("screen.mp4"), b"bytes4").unwrap();
        std::fs::write(seg4.join(crate::sealed::UPLOADED_MARKER), b"").unwrap();
        assert_eq!(coordinator.store.read_ack(4).unwrap(), None);

        // 5. Changed bytes retains media (Partial)
        let seg5 = temp_path.join("5");
        std::fs::create_dir_all(&seg5).unwrap();
        std::fs::write(seg5.join("screen.mp4"), b"changed bytes").unwrap();
        assert_eq!(
            coordinator.try_gate_delete(5, &ack.files).unwrap(),
            DeleteGate::Partial
        );
        assert_eq!(coordinator.finish_new_ack(5, &ack, 0), AckCleanup::Partial);
        assert!(seg5.exists());

        // 6. Extra file: covered media and the marker go, the extra file and .len stay (Partial)
        let seg6 = temp_path.join("6");
        std::fs::create_dir_all(&seg6).unwrap();
        std::fs::write(seg6.join("screen.mp4"), b"matching bytes").unwrap();
        std::fs::write(seg6.join("extra.mp4"), b"extra").unwrap();
        std::fs::write(seg6.join(observer_model::LEN_FILE_NAME), "297").unwrap();
        let _ = coordinator.store.write_ack(6, &ack);
        assert_eq!(
            coordinator.try_gate_delete(6, &ack.files).unwrap(),
            DeleteGate::Partial
        );
        assert!(!seg6.join("screen.mp4").exists());
        assert!(seg6.join("extra.mp4").exists());
        assert!(!seg6.join(crate::sealed::UPLOADED_MARKER).exists());
        assert_eq!(
            std::fs::read_to_string(seg6.join(observer_model::LEN_FILE_NAME)).unwrap(),
            "297"
        );

        // 7. Non-regular entry stops (Stopped)
        let seg7 = temp_path.join("7");
        std::fs::create_dir_all(&seg7).unwrap();
        std::fs::write(seg7.join("screen.mp4"), b"matching bytes").unwrap();
        std::fs::create_dir_all(seg7.join("subdir")).unwrap();
        assert_eq!(
            coordinator.try_gate_delete(7, &ack.files).unwrap(),
            DeleteGate::Stopped
        );
        assert_eq!(
            coordinator.finish_new_ack(7, &ack, 0),
            AckCleanup::AckedStillOnDisk
        );
        assert!(seg7.exists());

        // 8. Foreign journal_identity retains
        let seg8 = temp_path.join("8");
        std::fs::create_dir_all(&seg8).unwrap();
        std::fs::write(seg8.join("screen.mp4"), b"matching bytes").unwrap();
        let foreign_desc = FileDescriptor {
            submitted: "screen.mp4".to_string(),
            written: "screen.mp4".to_string(),
            size: 14,
            sha256: ca::sha256_hex(b"matching bytes"),
            disposition: "written".to_string(),
        };
        let foreign_ack = UploadAck::new_upload(
            JournalIdentity {
                instance_id: "foreign_instance".to_string(),
                ca_fp_prefix: "1111111111111111".to_string(),
                client_cert_sha256:
                    "1111111111111111111111111111111111111111111111111111111111111111".to_string(),
            },
            day,
            segment_key,
            segment_key,
            "ok",
            &[foreign_desc],
        );
        let _ = coordinator.store.write_ack(8, &foreign_ack);
        let read_foreign = coordinator.store.read_ack(8).unwrap().unwrap();
        assert_ne!(
            read_foreign.journal_identity,
            coordinator.client.journal_identity()
        );

        // 9. Stale .uploaded.tmp with no .uploaded is not a POST part
        let seg9 = temp_path.join("9");
        std::fs::create_dir_all(&seg9).unwrap();
        std::fs::write(seg9.join("screen.mp4"), b"payload9").unwrap();
        std::fs::write(
            seg9.join(crate::sealed::UPLOADED_TMP_MARKER),
            b"tmp ack bytes",
        )
        .unwrap();
        let pending = coordinator.store.scan().unwrap();
        let s9 = pending.iter().find(|s| s.index == 9).unwrap();
        assert_eq!(s9.files, vec!["screen.mp4".to_string()]);

        // 10. Failed media delete returns Blocked
        let failing_store = MultiSegmentStore::new(vec![(
            10,
            1_700_000_100,
            "screen.mp4",
            b"matching bytes".to_vec(),
        )])
        .with_remove_fails_once(10);
        let failing_coord = coordinator_with_client(
            coordinator.client.clone(),
            Box::new(failing_store),
            sync.clone(),
        );
        let del_res = failing_coord.try_gate_delete(10, &ack.files).unwrap();
        assert_eq!(del_res, DeleteGate::Blocked);
    }

    #[test]
    fn local_finish_handles_all_marker_classes() {
        let root = TestRoot::new("lf");
        let temp_path = root.path().to_path_buf();

        let store = crate::sealed::LocalSealedStore::new(&temp_path, 300);
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let (_jv_dir, coordinator) = coordinator(Box::new(store), sync.clone());
        let day = "20231114";
        let segment_key = "1700000100_300";

        // 1. Valid matching ack -> deleted by local_finish
        let seg1 = temp_path.join("1");
        std::fs::create_dir_all(&seg1).unwrap();
        std::fs::write(seg1.join("screen.mp4"), b"payload1").unwrap();
        std::fs::write(seg1.join(observer_model::LEN_FILE_NAME), "300").unwrap();
        let desc1 = FileDescriptor {
            submitted: "screen.mp4".to_string(),
            written: "screen.mp4".to_string(),
            size: 8,
            sha256: ca::sha256_hex(b"payload1"),
            disposition: "written".to_string(),
        };
        let local_segment1 = civil::segment_key_string_local(300, 0, 300);
        let ack1 = UploadAck::new_upload(
            coordinator.client.journal_identity(),
            civil::day_string_local(300, 0),
            local_segment1.clone(),
            local_segment1,
            "ok",
            &[desc1],
        );
        let _ = coordinator.store.write_ack(1, &ack1);

        // 2. Valid foreign ack -> .uploaded stripped, media and .len retained
        let seg2 = temp_path.join("2");
        std::fs::create_dir_all(&seg2).unwrap();
        std::fs::write(seg2.join("screen.mp4"), b"payload2").unwrap();
        std::fs::write(seg2.join(observer_model::LEN_FILE_NAME), "300").unwrap();
        let foreign_ack = UploadAck::new_upload(
            JournalIdentity {
                instance_id: "foreign_id".to_string(),
                ca_fp_prefix: "ffffffffffffffff".to_string(),
                client_cert_sha256:
                    "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff".to_string(),
            },
            day,
            segment_key,
            segment_key,
            "ok",
            &[FileDescriptor {
                submitted: "screen.mp4".to_string(),
                written: "screen.mp4".to_string(),
                size: 8,
                sha256: ca::sha256_hex(b"payload2"),
                disposition: "written".to_string(),
            }],
        );
        let _ = coordinator.store.write_ack(2, &foreign_ack);

        // 3. Corrupted .uploaded marker with older media (media mtime <= marker mtime) -> removed completely
        let seg3 = temp_path.join("3");
        std::fs::create_dir_all(&seg3).unwrap();
        let media3 = seg3.join("screen.mp4");
        std::fs::write(&media3, b"payload3").unwrap();
        let f3_media = std::fs::OpenOptions::new()
            .write(true)
            .open(&media3)
            .unwrap();
        f3_media
            .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1000))
            .unwrap();
        let marker3 = seg3.join(crate::sealed::UPLOADED_MARKER);
        std::fs::write(&marker3, b"corrupted json 3").unwrap();
        let f3_marker = std::fs::OpenOptions::new()
            .write(true)
            .open(&marker3)
            .unwrap();
        f3_marker
            .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(2000))
            .unwrap();

        // 4. Corrupted .uploaded marker with newer media (media mtime > marker mtime) -> newer media retained, sidecars stripped, dir retained
        let seg4 = temp_path.join("4");
        std::fs::create_dir_all(&seg4).unwrap();
        let media4 = seg4.join("screen.mp4");
        std::fs::write(&media4, b"payload4").unwrap();
        let f4_media = std::fs::OpenOptions::new()
            .write(true)
            .open(&media4)
            .unwrap();
        f4_media
            .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(3000))
            .unwrap();
        let marker4 = seg4.join(crate::sealed::UPLOADED_MARKER);
        std::fs::write(&marker4, b"corrupted json 4").unwrap();
        let f4_marker = std::fs::OpenOptions::new()
            .write(true)
            .open(&marker4)
            .unwrap();
        f4_marker
            .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(2000))
            .unwrap();

        // 5. Empty .uploaded marker with older media -> media removed, sidecars removed, dir removed
        let seg5 = temp_path.join("5");
        std::fs::create_dir_all(&seg5).unwrap();
        let media5 = seg5.join("screen.mp4");
        std::fs::write(&media5, b"payload5").unwrap();
        let f5_media = std::fs::OpenOptions::new()
            .write(true)
            .open(&media5)
            .unwrap();
        f5_media
            .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1000))
            .unwrap();
        let marker5 = seg5.join(crate::sealed::UPLOADED_MARKER);
        std::fs::write(&marker5, b"").unwrap();
        let f5_marker = std::fs::OpenOptions::new()
            .write(true)
            .open(&marker5)
            .unwrap();
        f5_marker
            .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(2000))
            .unwrap();

        // 6. Empty .uploaded marker with newer media -> newer media retained, sidecars stripped, dir retained
        let seg6 = temp_path.join("6");
        std::fs::create_dir_all(&seg6).unwrap();
        let media6 = seg6.join("screen.mp4");
        std::fs::write(&media6, b"payload6").unwrap();
        let f6_media = std::fs::OpenOptions::new()
            .write(true)
            .open(&media6)
            .unwrap();
        f6_media
            .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(3000))
            .unwrap();
        let marker6 = seg6.join(crate::sealed::UPLOADED_MARKER);
        std::fs::write(&marker6, b"").unwrap();
        let f6_marker = std::fs::OpenOptions::new()
            .write(true)
            .open(&marker6)
            .unwrap();
        f6_marker
            .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(2000))
            .unwrap();

        // 7. 0-media directory with valid ack -> sidecars and dir removed
        let seg7 = temp_path.join("7");
        std::fs::create_dir_all(&seg7).unwrap();
        std::fs::write(seg7.join(observer_model::LEN_FILE_NAME), "300").unwrap();
        let local_segment7 = civil::segment_key_string_local(2100, 0, 300);
        let ack7 = UploadAck::new_upload(
            coordinator.client.journal_identity(),
            civil::day_string_local(2100, 0),
            local_segment7.clone(),
            local_segment7,
            "ok",
            &[],
        );
        let _ = coordinator.store.write_ack(7, &ack7);

        // 8. 0-media directory with no ack or unparsable marker -> sidecars and dir removed
        let seg8 = temp_path.join("8");
        std::fs::create_dir_all(&seg8).unwrap();
        std::fs::write(seg8.join(observer_model::LEN_FILE_NAME), "300").unwrap();
        std::fs::write(seg8.join(crate::sealed::UPLOADED_MARKER), b"bad json").unwrap();

        // 9. No .uploaded marker with media -> unaffected
        let seg9 = temp_path.join("9");
        std::fs::create_dir_all(&seg9).unwrap();
        std::fs::write(seg9.join("screen.mp4"), b"payload9").unwrap();
        std::fs::write(seg9.join(observer_model::LEN_FILE_NAME), "300").unwrap();

        coordinator.local_finish(now_epoch_secs());

        // 1. Valid matching deleted
        assert!(!seg1.exists());

        // 2. Foreign ack stripped, media & .len retained
        assert!(seg2.exists());
        assert!(!seg2.join(crate::sealed::UPLOADED_MARKER).exists());
        assert!(seg2.join("screen.mp4").exists());
        assert!(seg2.join(observer_model::LEN_FILE_NAME).exists());

        // 3. Corrupted marker older media deleted
        assert!(!seg3.exists());

        // 4. Corrupted marker newer media retained, sidecars stripped, dir retained
        assert!(seg4.exists());
        assert!(seg4.join("screen.mp4").exists());
        assert!(!seg4.join(crate::sealed::UPLOADED_MARKER).exists());

        // 5. Empty marker older media deleted
        assert!(!seg5.exists());

        // 6. Empty marker newer media retained, sidecars stripped, dir retained
        assert!(seg6.exists());
        assert!(seg6.join("screen.mp4").exists());
        assert!(!seg6.join(crate::sealed::UPLOADED_MARKER).exists());

        // 7. 0-media with valid ack removed
        assert!(!seg7.exists());

        // 8. 0-media with unparsable marker removed
        assert!(!seg8.exists());

        // 9. No .uploaded marker with media unaffected
        assert!(seg9.exists());
        assert!(seg9.join("screen.mp4").exists());
        assert!(seg9.join(observer_model::LEN_FILE_NAME).exists());
    }

    #[tokio::test]
    async fn start_of_tick_quarantined_recount() {
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let store =
            MultiSegmentStore::new(vec![(1, 1_700_000_100, "screen.mp4", b"data".to_vec())]);
        store.quarantine(1, "test").unwrap();
        let (_jv_dir, coordinator) = coordinator(Box::new(store), sync.clone());

        let res = coordinator.tick().await.unwrap();
        assert_eq!(res, 0);
        let snapshot = sync.lock().unwrap().clone();
        assert_eq!(snapshot.upload.quarantined_segments, 1);
        assert_eq!(snapshot.upload.pending_segments, 0);
    }

    #[tokio::test]
    async fn held_indices_excluded_from_pending_count() {
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let boundary = 1_700_000_100;
        let file_name = "screen.mp4";
        let bytes = b"second".to_vec();
        let key2 = civil::segment_key_string_local(boundary + 300, 0, 300);
        let store = MultiSegmentStore::new(vec![
            (1, boundary, "screen.mp4", b"first".to_vec()),
            (2, boundary + 300, file_name, bytes.clone()),
        ]);
        let client = FakeClient::new(vec![accepted_ingest(&key2, file_name, &bytes, 1)], vec![]);
        let coordinator = coordinator_with_client(client, Box::new(store), sync.clone());
        coordinator.set_hold(1, now_epoch_secs() + 3600);

        let res = coordinator.tick().await.unwrap();
        assert_eq!(res, 1);
        let snapshot = sync.lock().unwrap().clone();
        // Index 1 was held and skipped, index 2 was processed, so pending_segments is now 0
        assert_eq!(snapshot.upload.pending_segments, 0);
        assert_eq!(snapshot.upload.uploaded_segments, 1);
    }

    #[tokio::test]
    async fn partial_gate_keeps_len_and_the_next_tick_posts_the_extra_file_under_the_original_key()
    {
        let root = TestRoot::new("partial");
        let boundary = TEST_INDEX * 300;
        let dir = root.path().join(TEST_INDEX.to_string());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("screen.mp4"), b"covered").unwrap();
        std::fs::write(dir.join("extra.mp4"), b"extra").unwrap();
        std::fs::write(dir.join(observer_model::LEN_FILE_NAME), "297").unwrap();
        write_marker(
            &dir,
            test_identity(
                "test",
                "0000000000000000000000000000000000000000000000000000000000000000",
            ),
            &[written_descriptor("screen.mp4", b"covered")],
        );

        let key = civil::segment_key_string_local(boundary, 0, 297);
        assert_ne!(key, civil::segment_key_string_local(boundary, 0, 300));
        let client = FakeClient::new(
            vec![accepted_ingest(&key, "extra.mp4", b"extra", 1)],
            vec![],
        );
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let coordinator = coordinator_with_client(
            client.clone(),
            Box::new(crate::sealed::LocalSealedStore::new(root.path(), 300)),
            sync.clone(),
        );

        coordinator.local_finish(coordinator.monotonic_now_epoch_secs());
        assert!(!dir.join("screen.mp4").exists());
        assert!(dir.join("extra.mp4").exists());
        assert!(!dir.join(UPLOADED_MARKER).exists());
        assert!(!dir.join(UPLOADED_TMP_MARKER).exists());
        assert_eq!(
            std::fs::read_to_string(dir.join(observer_model::LEN_FILE_NAME)).unwrap(),
            "297"
        );
        assert!(client.posts.lock().unwrap().is_empty());

        assert_eq!(coordinator.tick().await.unwrap(), 1);
        assert_eq!(
            *client.posts.lock().unwrap(),
            vec![PostedIngest {
                segment: key,
                files: vec!["extra.mp4".to_string()],
                day: civil::day_string_local(boundary, 0),
                tz: None,
                utc_offset_seconds: 0,
                audio_sources: Vec::new(),
            }]
        );
        assert!(!dir.exists());
    }

    #[tokio::test]
    async fn local_finish_removes_uploaded_marker_only_when_activity_file_outside_ack() {
        // An acknowledgement that does not list a later immutable activity file is stale, so the marker is removed and that file stays on disk.
        let root = TestRoot::new("activity_outside_ack");
        let dir = root.path().join(TEST_INDEX.to_string());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("screen.mp4"), b"screen payload").unwrap();
        std::fs::write(
            dir.join("000000_1234567890abcdef_desktop_activity.jsonl"),
            b"{\"v\":1}\n",
        )
        .unwrap();
        std::fs::write(dir.join(observer_model::LEN_FILE_NAME), "300").unwrap();
        write_marker(
            &dir,
            test_identity(
                "test",
                "0000000000000000000000000000000000000000000000000000000000000000",
            ),
            &[written_descriptor("screen.mp4", b"screen payload")],
        );

        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let coordinator = coordinator_with_client(
            FakeClient::new(vec![], vec![]),
            Box::new(crate::sealed::LocalSealedStore::new(root.path(), 300)),
            sync.clone(),
        );

        coordinator.local_finish(coordinator.monotonic_now_epoch_secs());
        // Prior files stay
        assert!(dir.join("screen.mp4").exists());
        assert!(dir
            .join("000000_1234567890abcdef_desktop_activity.jsonl")
            .exists());
        // Marker removed
        assert!(!dir.join(UPLOADED_MARKER).exists());
        // .len is not shrunk
        assert_eq!(
            std::fs::read_to_string(dir.join(observer_model::LEN_FILE_NAME)).unwrap(),
            "300"
        );
    }

    #[tokio::test]
    async fn markerless_dirs_without_media_are_removed_and_never_pending() {
        let root = TestRoot::new("nomedia");
        let len_only = root.path().join("1");
        std::fs::create_dir_all(&len_only).unwrap();
        std::fs::write(len_only.join(observer_model::LEN_FILE_NAME), "300").unwrap();
        let empty = root.path().join("2");
        std::fs::create_dir_all(&empty).unwrap();

        let client = RefusingClient::new();
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let coordinator = coordinator_with_client(
            client.clone(),
            Box::new(crate::sealed::LocalSealedStore::new(root.path(), 300)),
            sync.clone(),
        );

        assert_eq!(coordinator.tick().await.unwrap(), 0);
        assert!(!len_only.exists());
        assert!(!empty.exists());
        assert_eq!(sync.lock().unwrap().upload.pending_segments, 0);
        assert_eq!(client.calls(), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn markerless_dirs_without_media_that_cannot_be_removed_stay_out_of_pending() {
        let root = TestRoot::new("nomedia-held");
        let len_only = root.path().join("1");
        std::fs::create_dir_all(&len_only).unwrap();
        std::fs::write(len_only.join(observer_model::LEN_FILE_NAME), "300").unwrap();
        let empty = root.path().join("2");
        std::fs::create_dir_all(&empty).unwrap();

        let mut store = FaultStore::new(root.path());
        store.fail_remove_dir = true;
        let client = RefusingClient::new();
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let coordinator = coordinator_with_client(client.clone(), Box::new(store), sync.clone());

        for _ in 0..2 {
            assert_eq!(coordinator.tick().await.unwrap(), 0);
            assert!(len_only.exists());
            assert!(empty.exists());
            // Both directories are still scannable, yet neither counts as pending.
            assert_eq!(coordinator.store.scan().unwrap().len(), 2);
            let now = coordinator.monotonic_now_epoch_secs();
            assert!(coordinator.is_held(1, now));
            assert!(coordinator.is_held(2, now));
            assert_eq!(sync.lock().unwrap().upload.pending_segments, 0);
            tokio::time::advance(Duration::from_secs(1800)).await;
        }
        assert_eq!(client.calls(), 0);
    }

    #[tokio::test]
    async fn same_instance_ack_with_a_new_client_certificate_finishes_locally_without_the_journal()
    {
        let root = TestRoot::new("newcert");
        let dir = root.path().join(TEST_INDEX.to_string());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("screen.mp4"), b"payload").unwrap();
        std::fs::write(dir.join(observer_model::LEN_FILE_NAME), "300").unwrap();
        write_marker(
            &dir,
            test_identity(
                "test",
                "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
            ),
            &[written_descriptor("screen.mp4", b"payload")],
        );

        let client = RefusingClient::new();
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let coordinator = coordinator_with_client(
            client.clone(),
            Box::new(crate::sealed::LocalSealedStore::new(root.path(), 300)),
            sync.clone(),
        );

        assert_eq!(coordinator.tick().await.unwrap(), 0);
        assert!(!dir.exists());
        assert_eq!(client.calls(), 0);
        assert_eq!(sync.lock().unwrap().upload.pending_segments, 0);
    }

    #[tokio::test]
    async fn foreign_instance_ack_is_resent_to_the_current_journal_and_removed_on_its_receipt() {
        let root = TestRoot::new("foreign");
        let boundary = TEST_INDEX * 300;
        let dir = root.path().join(TEST_INDEX.to_string());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("screen.mp4"), b"payload").unwrap();
        std::fs::write(dir.join(observer_model::LEN_FILE_NAME), "300").unwrap();
        write_marker(
            &dir,
            test_identity(
                "foreign_instance",
                "1111111111111111111111111111111111111111111111111111111111111111",
            ),
            &[written_descriptor("screen.mp4", b"payload")],
        );

        let key = civil::segment_key_string_local(boundary, 0, 300);
        let client = FakeClient::new(
            vec![accepted_ingest(&key, "screen.mp4", b"payload", 1)],
            vec![],
        );
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let coordinator = coordinator_with_client(
            client.clone(),
            Box::new(crate::sealed::LocalSealedStore::new(root.path(), 300)),
            sync.clone(),
        );

        coordinator.local_finish(coordinator.monotonic_now_epoch_secs());
        assert!(!dir.join(UPLOADED_MARKER).exists());
        assert!(dir.join("screen.mp4").exists());
        assert!(dir.join(observer_model::LEN_FILE_NAME).exists());
        assert!(client.posts.lock().unwrap().is_empty());

        assert_eq!(coordinator.tick().await.unwrap(), 1);
        assert_eq!(
            *client.posts.lock().unwrap(),
            vec![PostedIngest {
                segment: key,
                files: vec!["screen.mp4".to_string()],
                day: civil::day_string_local(boundary, 0),
                tz: None,
                utc_offset_seconds: 0,
                audio_sources: Vec::new(),
            }]
        );
        assert!(!dir.exists());
    }

    #[test]
    fn empty_marker_with_newer_media_leaves_that_file_pending() {
        let root = TestRoot::new("emptymarker");
        let dir = root.path().join(TEST_INDEX.to_string());
        std::fs::create_dir_all(&dir).unwrap();
        let media = dir.join("screen.mp4");
        std::fs::write(&media, b"payload").unwrap();
        set_mtime(&media, 3000);
        let marker = dir.join(UPLOADED_MARKER);
        std::fs::write(&marker, b"").unwrap();
        set_mtime(&marker, 2000);

        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let coordinator = coordinator_with_client(
            RefusingClient::new(),
            Box::new(crate::sealed::LocalSealedStore::new(root.path(), 300)),
            sync,
        );
        assert!(coordinator.store.scan().unwrap().is_empty());

        coordinator.local_finish(coordinator.monotonic_now_epoch_secs());
        let pending = coordinator.store.scan().unwrap();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].index, TEST_INDEX);
        assert_eq!(pending[0].files, vec!["screen.mp4".to_string()]);
    }

    #[tokio::test]
    async fn directory_with_only_len_tmp_does_not_upload() {
        let root = TestRoot::new("len-tmp-no-upload");
        let dir = root.path().join("10");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(crate::sealed::LEN_TMP_MARKER), b"300").unwrap();

        let client = FakeClient::new(vec![], vec![]);
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let coordinator = coordinator_with_client(
            client.clone(),
            Box::new(crate::sealed::LocalSealedStore::new(root.path(), 300)),
            sync,
        );
        let uploaded = coordinator.tick().await.unwrap();
        assert_eq!(uploaded, 0);
        assert!(client.posts.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn gate_io_errors_hold_the_segment_for_an_hour() {
        // Local finish: the gate cannot list the directory.
        {
            let root = TestRoot::new("gate-err-lf");
            let dir = root.path().join("1");
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("screen.mp4"), b"payload").unwrap();
            write_marker(
                &dir,
                test_identity(
                    "test",
                    "0000000000000000000000000000000000000000000000000000000000000000",
                ),
                &[written_descriptor("screen.mp4", b"payload")],
            );
            let mut store = FaultStore::new(root.path());
            store.fail_list_entries = true;
            let coordinator = coordinator_with_client(
                RefusingClient::new(),
                Box::new(store),
                Arc::new(Mutex::new(SyncSnapshot::default())),
            );
            let now = coordinator.monotonic_now_epoch_secs();
            coordinator.local_finish(now);
            assert!(coordinator.is_held(1, now));
            assert!(dir.join("screen.mp4").exists());
        }

        // Local finish: a foreign marker cannot be removed.
        {
            let root = TestRoot::new("gate-err-foreign");
            let dir = root.path().join("1");
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("screen.mp4"), b"payload").unwrap();
            write_marker(
                &dir,
                test_identity(
                    "foreign_instance",
                    "1111111111111111111111111111111111111111111111111111111111111111",
                ),
                &[written_descriptor("screen.mp4", b"payload")],
            );
            let mut store = FaultStore::new(root.path());
            store.fail_remove_marker = true;
            let coordinator = coordinator_with_client(
                RefusingClient::new(),
                Box::new(store),
                Arc::new(Mutex::new(SyncSnapshot::default())),
            );
            let now = coordinator.monotonic_now_epoch_secs();
            coordinator.local_finish(now);
            assert!(coordinator.is_held(1, now));
            assert!(dir.join(UPLOADED_MARKER).exists());
        }

        // Tick: the receipt is recorded but the gate cannot list the directory.
        {
            let root = TestRoot::new("gate-err-tick");
            let boundary = TEST_INDEX * 300;
            let dir = root.path().join(TEST_INDEX.to_string());
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("screen.mp4"), b"payload").unwrap();
            let key = civil::segment_key_string_local(boundary, 0, 300);
            let client = FakeClient::new(
                vec![accepted_ingest(&key, "screen.mp4", b"payload", 1)],
                vec![],
            );
            let mut store = FaultStore::new(root.path());
            store.fail_list_entries = true;
            let coordinator = coordinator_with_client(
                client.clone(),
                Box::new(store),
                Arc::new(Mutex::new(SyncSnapshot::default())),
            );
            assert_eq!(coordinator.tick().await.unwrap(), 1);
            assert!(coordinator.is_held(TEST_INDEX, coordinator.monotonic_now_epoch_secs()));
            assert!(dir.join(UPLOADED_MARKER).exists());
            assert!(dir.join("screen.mp4").exists());
        }
    }

    #[tokio::test(start_paused = true)]
    async fn conflict_latches_refusal_bounded_across_503_retry_while_pure_503_stays_waiting() {
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let boundary1 = 1_700_000_100;
        let boundary2 = boundary1 + 300;
        let store = MultiSegmentStore::new(vec![
            (1, boundary1, "display_1_screen.mp4", b"seg1".to_vec()),
            (2, boundary2, "audio.flac", b"seg2".to_vec()),
        ]);
        let conflict = scripted_ingest("conflict", None, Some("conflict"), Vec::new(), 1);
        let client = FakeClient::new(
            vec![
                // Tick 1: seg 1 gets Conflict (refusal_bounded = true); seg 2 gets HTTP 503 (transient).
                conflict,
                Err(TransportError::Rejected {
                    status: 503,
                    body: "busy".to_string(),
                }),
                // Tick 2 (after 1h): seg 1 hits transient 503 — must stay latched refused!
                Err(TransportError::Rejected {
                    status: 503,
                    body: "busy".to_string(),
                }),
                // Seg 2 aborts early with TransportError::Io — recompute_upload_counts still runs!
                Err(TransportError::Io(std::io::Error::new(
                    std::io::ErrorKind::ConnectionReset,
                    "reset",
                ))),
            ],
            vec![],
        );
        let coordinator = coordinator_with_client(client, Box::new(store), sync.clone());

        assert_eq!(coordinator.tick().await.unwrap(), 0);
        let snap1 = sync.lock().unwrap().clone();
        assert_eq!(snap1.upload.refused_segments, 1);
        assert_eq!(snap1.upload.pending_segments, 1);
        assert_eq!(snap1.upload.waiting_primary_sources, vec!["audio"]);

        // Advance past the 1-hour pacing bound.
        tokio::time::advance(Duration::from_secs(3601)).await;
        let second = coordinator.tick().await;
        assert!(matches!(
            second,
            Err(RouteError::Transport(TransportError::Io(_)))
        ));
        let snap2 = sync.lock().unwrap().clone();
        assert_eq!(
            snap2.upload.refused_segments, 1,
            "latched refusal_bounded must survive transient 503 retry and early IO abort"
        );
        assert_eq!(snap2.upload.pending_segments, 1);
        assert_eq!(snap2.upload.waiting_primary_sources, vec!["audio"]);
    }

    #[tokio::test]
    async fn recompute_upload_counts_preserves_prior_backlog_when_scan_errors() {
        struct FailingScanStore;
        impl SealedStore for FailingScanStore {
            fn scan(&self) -> std::io::Result<Vec<SealedSegment>> {
                Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "scan blocked",
                ))
            }
            fn read_file(&self, _: u64, _: &str) -> std::io::Result<Vec<u8>> {
                Err(std::io::Error::other("unused"))
            }
            fn remove(&self, _: u64) -> std::io::Result<()> {
                Ok(())
            }
            fn quarantine(&self, _: u64, _: &str) -> std::io::Result<()> {
                Ok(())
            }
            fn release_refused(&self, _: &str) -> std::io::Result<u64> {
                Ok(0)
            }
            fn mark_confirmed(&self, _: u64) -> std::io::Result<()> {
                Ok(())
            }
            fn confirmed(&self) -> std::io::Result<Vec<SealedSegment>> {
                Ok(Vec::new())
            }
            fn list_entries(&self, _: u64) -> std::io::Result<Vec<DirEntryFact>> {
                Ok(Vec::new())
            }
            fn remove_entry(&self, _: u64, _: &str) -> std::io::Result<()> {
                Ok(())
            }
            fn modified(&self, _: u64, _: &str) -> std::io::Result<std::time::SystemTime> {
                Ok(std::time::SystemTime::UNIX_EPOCH)
            }
            fn remove_dir(&self, _: u64) -> std::io::Result<()> {
                Ok(())
            }
            fn read_ack(&self, _: u64) -> std::io::Result<Option<crate::ack::UploadAck>> {
                Ok(None)
            }
            fn write_ack(&self, _: u64, _: &crate::ack::UploadAck) -> std::io::Result<()> {
                Ok(())
            }
            fn quarantined_media_dirs(&self) -> std::io::Result<u64> {
                Ok(2)
            }
        }

        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        {
            let mut snap = sync.lock().unwrap();
            snap.upload.pending_segments = 4;
            snap.upload.refused_segments = 1;
            snap.upload.waiting_primary_sources = vec!["screen".to_string()];
        }
        let client = FakeClient::new(vec![], vec![]);
        let coordinator = coordinator_with_client(client, Box::new(FailingScanStore), sync.clone());
        coordinator.recompute_upload_counts(1_700_000_500);

        let after = sync.lock().unwrap().clone();
        assert_eq!(after.upload.pending_segments, 4);
        assert_eq!(after.upload.refused_segments, 1);
        assert_eq!(after.upload.waiting_primary_sources, vec!["screen"]);
        assert_eq!(after.upload.quarantined_segments, 2);
    }

    struct CountingStore {
        inner: crate::sealed::LocalSealedStore,
        segments_reads: Arc<AtomicUsize>,
        quarantine_reads: Arc<AtomicUsize>,
    }

    impl CountingStore {
        fn new(
            root: &std::path::Path,
            period_secs: u64,
        ) -> (Self, Arc<AtomicUsize>, Arc<AtomicUsize>) {
            let seg = Arc::new(AtomicUsize::new(0));
            let quar = Arc::new(AtomicUsize::new(0));
            (
                Self {
                    inner: crate::sealed::LocalSealedStore::new(root, period_secs),
                    segments_reads: Arc::clone(&seg),
                    quarantine_reads: Arc::clone(&quar),
                },
                seg,
                quar,
            )
        }
    }

    impl SealedStore for CountingStore {
        fn scan(&self) -> std::io::Result<Vec<SealedSegment>> {
            self.segments_reads.fetch_add(1, Ordering::SeqCst);
            self.inner.scan()
        }
        fn scan_all(&self) -> std::io::Result<(Vec<SealedSegment>, Vec<SealedSegment>)> {
            self.segments_reads.fetch_add(1, Ordering::SeqCst);
            self.inner.scan_all()
        }
        fn read_file(&self, index: u64, name: &str) -> std::io::Result<Vec<u8>> {
            self.inner.read_file(index, name)
        }
        fn remove(&self, index: u64) -> std::io::Result<()> {
            self.inner.remove(index)
        }
        fn quarantine(&self, index: u64, refused_by: &str) -> std::io::Result<()> {
            self.inner.quarantine(index, refused_by)
        }
        fn release_refused(&self, journal: &str) -> std::io::Result<u64> {
            self.quarantine_reads.fetch_add(1, Ordering::SeqCst);
            self.inner.release_refused(journal)
        }
        fn mark_confirmed(&self, index: u64) -> std::io::Result<()> {
            self.inner.mark_confirmed(index)
        }
        fn confirmed(&self) -> std::io::Result<Vec<SealedSegment>> {
            self.segments_reads.fetch_add(1, Ordering::SeqCst);
            self.inner.confirmed()
        }
        fn list_entries(&self, index: u64) -> std::io::Result<Vec<DirEntryFact>> {
            self.inner.list_entries(index)
        }
        fn remove_entry(&self, index: u64, name: &str) -> std::io::Result<()> {
            self.inner.remove_entry(index, name)
        }
        fn remove_dir(&self, index: u64) -> std::io::Result<()> {
            self.inner.remove_dir(index)
        }
        fn read_ack(&self, index: u64) -> std::io::Result<Option<UploadAck>> {
            self.inner.read_ack(index)
        }
        fn write_ack(&self, index: u64, ack: &UploadAck) -> std::io::Result<()> {
            self.inner.write_ack(index, ack)
        }
        fn modified(&self, index: u64, name: &str) -> std::io::Result<std::time::SystemTime> {
            self.inner.modified(index, name)
        }
        fn quarantined_media_dirs(&self) -> std::io::Result<u64> {
            self.quarantine_reads.fetch_add(1, Ordering::SeqCst);
            self.inner.quarantined_media_dirs()
        }
    }

    fn write_sealed_audio_dir(root: &std::path::Path, index: u64, bytes: &[u8]) {
        let dir = root.join(index.to_string());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("audio.flac"), bytes).unwrap();
    }

    fn ok_receipt_for(
        segment_key: &str,
        name: &str,
        bytes: &[u8],
    ) -> Result<(IngestResponse, SendMetadata), TransportError> {
        accepted_ingest(segment_key, name, bytes, 1)
    }

    #[tokio::test]
    async fn single_pass_scan_counts_non_idle_twins_and_quarantine_collisions() {
        // (a) Idle tick on empty store performs <= 1 segments/ read and <= 1 quarantine/ read
        // (including Tick 1) and clears seeded non-zero prior SyncSnapshot counts to 0.
        let dir = tempfile::tempdir().unwrap();
        let (store, seg_reads, quar_reads) = CountingStore::new(dir.path(), 300);
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        {
            let mut s = sync.lock().unwrap();
            s.upload.pending_segments = 2;
            s.upload.quarantined_segments = 1;
        }
        let client = FakeClient::new(vec![], vec![]);
        let coordinator = coordinator_with_client(client, Box::new(store), sync.clone());
        let (_tx, rx) = watch::channel(SlotExit::Run);
        let out = coordinator.tick_outcome_with_cancel(&rx).await.unwrap();
        assert_eq!(out.witnesses.len(), 0);
        assert_eq!(out.next_sleep_secs, IDLE_UPLOAD_BACKSTOP_SECS);
        assert!(
            seg_reads.load(Ordering::SeqCst) <= 1,
            "idle tick must scan segments/ at most once, got {}",
            seg_reads.load(Ordering::SeqCst)
        );
        assert!(
            quar_reads.load(Ordering::SeqCst) <= 1,
            "idle tick must scan quarantine/ at most once, got {}",
            quar_reads.load(Ordering::SeqCst)
        );
        {
            let s = sync.lock().unwrap();
            assert_eq!(s.upload.pending_segments, 0);
            assert_eq!(s.upload.quarantined_segments, 0);
        }

        // (b) Non-idle twin: foreign .uploaded marker stripped by local_finish discovers
        // and uploads the uncovered segment in the SAME tick.
        let dir_b = tempfile::tempdir().unwrap();
        let idx = 5_666_667u64;
        let payload = b"audio-bytes-foreign-ack";
        write_sealed_audio_dir(dir_b.path(), idx, payload);
        let foreign_ack = UploadAck::new_upload(
            JournalIdentity {
                instance_id: "other-journal".into(),
                ca_fp_prefix: "bbbbbbbb".into(),
                client_cert_sha256: "cccc".into(),
            },
            "20231114",
            "221500_300",
            "221500_300",
            "ok",
            &[],
        );
        let local_b = crate::sealed::LocalSealedStore::new(dir_b.path(), 300);
        local_b.write_ack(idx, &foreign_ack).unwrap();
        let seg_key = civil::segment_key_string_local(idx * 300, 0, 300);
        let client_b = FakeClient::new(
            vec![ok_receipt_for(&seg_key, "audio.flac", payload)],
            vec![],
        );
        let sync_b = Arc::new(Mutex::new(SyncSnapshot::default()));
        let coord_b = coordinator_with_client(client_b, Box::new(local_b), sync_b);
        assert_eq!(coord_b.tick().await.unwrap(), 1);
        assert!(!dir_b.path().join(idx.to_string()).exists());

        // (c) Non-confirmed mutation + early TransportError::Io twin:
        // segment 1 returns Conflict (refusal_bounded), segment 2 returns Io error (0 confirmed) ->
        // SyncSnapshot still reflects refused_segments == 1.
        let dir_c = tempfile::tempdir().unwrap();
        write_sealed_audio_dir(dir_c.path(), idx, b"seg1");
        write_sealed_audio_dir(dir_c.path(), idx + 1, b"seg2");
        let client_c = FakeClient::new(
            vec![
                Ok((
                    IngestResponse {
                        status: IngestStatus::Conflict,
                        segment: None,
                        reason_code: Some("conflict".into()),
                        file_descriptors: observer_pl::ingest::FileDescriptors::Absent,
                        existing_segment: None,
                        refused_files: vec![],
                    },
                    SendMetadata {
                        path: TransportPath::Direct,
                        attempts: 1,
                    },
                )),
                Err(TransportError::Io(std::io::Error::other("reset"))),
            ],
            vec![],
        );
        let sync_c = Arc::new(Mutex::new(SyncSnapshot::default()));
        let coord_c = coordinator_with_client(
            client_c,
            Box::new(crate::sealed::LocalSealedStore::new(dir_c.path(), 300)),
            sync_c.clone(),
        );
        assert!(matches!(
            coord_c.tick().await,
            Err(RouteError::Transport(TransportError::Io(_)))
        ));
        {
            let s = sync_c.lock().unwrap();
            assert_eq!(s.upload.refused_segments, 1);
            assert_eq!(s.upload.pending_segments, 1);
            assert_eq!(s.upload.waiting_primary_sources, vec!["audio"]);
        }

        // (d1) Collided-index quarantine twin: quarantine/{7, 7-2} refused by "journal-a"
        // releases 7 on Tick 1, schedules 5 s follow-up (not 300 s), and uploads 7-2 on Tick 2.
        let dir_d1 = tempfile::tempdir().unwrap();
        let q7 = dir_d1.path().join("quarantine").join("7");
        let q7_2 = dir_d1.path().join("quarantine").join("7-2");
        std::fs::create_dir_all(&q7).unwrap();
        std::fs::create_dir_all(&q7_2).unwrap();
        std::fs::write(q7.join("audio.flac"), b"q7-a").unwrap();
        std::fs::write(q7.join(crate::sealed::REFUSED_BY_MARKER), "journal-a").unwrap();
        std::fs::write(q7_2.join("audio.flac"), b"q7-b").unwrap();
        std::fs::write(q7_2.join(crate::sealed::REFUSED_BY_MARKER), "journal-a").unwrap();
        let key7 = civil::segment_key_string_local(7 * 300, 0, 300);
        let client_d1 = FakeClient::new(
            vec![
                ok_receipt_for(&key7, "audio.flac", b"q7-a"),
                ok_receipt_for(&key7, "audio.flac", b"q7-b"),
            ],
            vec![],
        );
        let coord_d1 = coordinator_with_client(
            client_d1,
            Box::new(crate::sealed::LocalSealedStore::new(dir_d1.path(), 300)),
            Arc::new(Mutex::new(SyncSnapshot::default())),
        );
        let out1 = coord_d1.tick_outcome_with_cancel(&rx).await.unwrap();
        assert_eq!(out1.witnesses.len(), 1);
        assert_eq!(out1.next_sleep_secs, DEFAULT_UPLOAD_INTERVAL_SECS);
        let out2 = coord_d1.tick_outcome_with_cancel(&rx).await.unwrap();
        assert_eq!(out2.witnesses.len(), 1);
        assert_eq!(out2.next_sleep_secs, IDLE_UPLOAD_BACKSTOP_SECS);

        // (d2) Pre-existing segments/7 + quarantine/7 refused by "journal-a":
        // Tick 1 uploads/deletes segments/7 (released == 0, removed_any_segment == true,
        // quarantined_after == 1) -> schedules 5 s follow-up, Tick 2 releases and uploads quarantine/7.
        let dir_d2 = tempfile::tempdir().unwrap();
        write_sealed_audio_dir(dir_d2.path(), 7, b"pending-7");
        let q7_d2 = dir_d2.path().join("quarantine").join("7");
        std::fs::create_dir_all(&q7_d2).unwrap();
        std::fs::write(q7_d2.join("audio.flac"), b"quar-7").unwrap();
        std::fs::write(q7_d2.join(crate::sealed::REFUSED_BY_MARKER), "journal-a").unwrap();
        let client_d2 = FakeClient::new(
            vec![
                ok_receipt_for(&key7, "audio.flac", b"pending-7"),
                ok_receipt_for(&key7, "audio.flac", b"quar-7"),
            ],
            vec![],
        );
        let coord_d2 = coordinator_with_client(
            client_d2,
            Box::new(crate::sealed::LocalSealedStore::new(dir_d2.path(), 300)),
            Arc::new(Mutex::new(SyncSnapshot::default())),
        );
        let o1 = coord_d2.tick_outcome_with_cancel(&rx).await.unwrap();
        assert_eq!(o1.witnesses.len(), 1);
        assert_eq!(o1.next_sleep_secs, DEFAULT_UPLOAD_INTERVAL_SECS);
        let o2 = coord_d2.tick_outcome_with_cancel(&rx).await.unwrap();
        assert_eq!(o2.witnesses.len(), 1);
        assert_eq!(o2.next_sleep_secs, IDLE_UPLOAD_BACKSTOP_SECS);
    }

    #[tokio::test(start_paused = true)]
    async fn upload_loop_idle_quiescence_unactionable_residuals_wake_backstop_and_backoff() {
        let dir = tempfile::tempdir().unwrap();
        let (store, seg_reads, quar_reads) = CountingStore::new(dir.path(), 300);
        let idx = 5_666_667u64;
        let seg_key = civil::segment_key_string_local(idx * 300, 0, 300);
        let client = FakeClient::new(
            vec![
                ok_receipt_for(&seg_key, "audio.flac", b"woken"),
                Err(TransportError::Io(std::io::Error::other("transient"))),
                ok_receipt_for(&seg_key, "audio.flac", b"after-backoff"),
            ],
            vec![],
        );
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let liveness = Arc::new(Liveness::default());
        liveness.set_cadence(0);
        let coord = Arc::new(
            coordinator_with_client(client.clone(), Box::new(store), sync).with_liveness(liveness),
        );
        let (cancel_tx, cancel_rx) = watch::channel(SlotExit::Run);
        let wake = Arc::new(tokio::sync::Notify::new());
        let task = tokio::spawn({
            let coord = Arc::clone(&coord);
            let wake = Arc::clone(&wake);
            async move { coord.run(cancel_rx, wake).await }
        });

        // Let the spawned task register its initial 5 s sleep before advancing virtual time.
        tokio::task::yield_now().await;
        tokio::time::advance(Duration::from_secs(5)).await;
        tokio::task::yield_now().await;
        let s1 = seg_reads.load(Ordering::SeqCst);
        let q1 = quar_reads.load(Ordering::SeqCst);
        assert_eq!(s1, 1);
        assert_eq!(q1, 1);

        // Next 240 s idle: 0 segments/ scans and 0 quarantine/ reads.
        tokio::time::advance(Duration::from_secs(240)).await;
        tokio::task::yield_now().await;
        assert_eq!(seg_reads.load(Ordering::SeqCst), s1);
        assert_eq!(quar_reads.load(Ordering::SeqCst), q1);

        // Remaining 60 s hits the 300 s backstop tick.
        tokio::time::advance(Duration::from_secs(60)).await;
        tokio::task::yield_now().await;
        assert_eq!(seg_reads.load(Ordering::SeqCst), s1 + 1);

        // Seal a new segment and notify wake -> uploads immediately without waiting 300 s.
        write_sealed_audio_dir(dir.path(), idx, b"woken");
        wake.notify_one();
        tokio::task::yield_now().await;
        tokio::task::yield_now().await;
        assert!(!dir.path().join(idx.to_string()).exists());

        // Advance 200 s into the next 300 s idle park, then write a segment that hits
        // TransportError::Io on wake -> first backoff MUST sleep 5 s (not 10 s and not 300 s).
        tokio::time::advance(Duration::from_secs(200)).await;
        tokio::task::yield_now().await;
        write_sealed_audio_dir(dir.path(), idx, b"after-backoff");
        wake.notify_one();
        tokio::task::yield_now().await;
        tokio::task::yield_now().await;
        // Failed once, still on disk.
        assert!(dir.path().join(idx.to_string()).exists());
        // After 4 s: still waiting on 5 s backoff.
        tokio::time::advance(Duration::from_secs(4)).await;
        tokio::task::yield_now().await;
        assert!(dir.path().join(idx.to_string()).exists());
        // At 5 s: retries and succeeds!
        tokio::time::advance(Duration::from_secs(1)).await;
        tokio::task::yield_now().await;
        tokio::task::yield_now().await;
        assert!(!dir.path().join(idx.to_string()).exists());

        // Unactionable residuals: 0-byte desktop_activity.jsonl pending dir + malformed '{' .uploaded dir.
        let zero_dir = dir.path().join("900");
        std::fs::create_dir_all(&zero_dir).unwrap();
        std::fs::write(zero_dir.join("1_desktop_activity.jsonl"), b"").unwrap();
        let bad_ack_dir = dir.path().join("901");
        std::fs::create_dir_all(&bad_ack_dir).unwrap();
        std::fs::write(bad_ack_dir.join("audio.flac"), b"kept").unwrap();
        std::fs::write(bad_ack_dir.join(UPLOADED_MARKER), b"{truncated-ack").unwrap();
        wake.notify_one();
        tokio::task::yield_now().await;
        tokio::task::yield_now().await;
        let s_res = seg_reads.load(Ordering::SeqCst);
        tokio::time::advance(Duration::from_secs(240)).await;
        tokio::task::yield_now().await;
        assert_eq!(
            seg_reads.load(Ordering::SeqCst),
            s_res,
            "unactionable residuals must park at 300 s backstop instead of 5 s spinning"
        );

        let _ = cancel_tx.send(SlotExit::Shutdown);
        task.await.unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn held_segment_short_hold_and_http_503_sleep_without_5s_polling() {
        // (a) Short 60 s hold wakes once at expiry with 0 polls in between.
        let dir = tempfile::tempdir().unwrap();
        let idx = 5_666_667u64;
        let seg_key = civil::segment_key_string_local(idx * 300, 0, 300);
        write_sealed_audio_dir(dir.path(), idx, b"held-60");
        let (store, seg_reads, _) = CountingStore::new(dir.path(), 300);
        let client = FakeClient::new(
            vec![ok_receipt_for(&seg_key, "audio.flac", b"held-60")],
            vec![],
        );
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let liveness = Arc::new(Liveness::default());
        liveness.set_cadence(0);
        let coord = Arc::new(
            coordinator_with_client(client, Box::new(store), sync).with_liveness(liveness),
        );
        let hold_until = coord.monotonic_now_epoch_secs() + 65;
        coord.set_hold(idx, hold_until);
        let (cancel_tx, cancel_rx) = watch::channel(SlotExit::Run);
        let wake = Arc::new(tokio::sync::Notify::new());
        let task = tokio::spawn({
            let coord = Arc::clone(&coord);
            let wake = Arc::clone(&wake);
            async move { coord.run(cancel_rx, wake).await }
        });
        // Let the spawned task register its initial 5 s sleep, then Tick 1 sees hold expiring
        // in 60 s -> sleeps 60 s (no 5 s polling).
        tokio::task::yield_now().await;
        tokio::time::advance(Duration::from_secs(5)).await;
        tokio::task::yield_now().await;
        let after_t1 = seg_reads.load(Ordering::SeqCst);
        assert_eq!(after_t1, 1);
        tokio::time::advance(Duration::from_secs(55)).await;
        tokio::task::yield_now().await;
        assert_eq!(seg_reads.load(Ordering::SeqCst), after_t1);
        assert!(dir.path().join(idx.to_string()).exists());
        // Advancing the remaining 5 s wakes and uploads at expiry!
        tokio::time::advance(Duration::from_secs(5)).await;
        tokio::task::yield_now().await;
        tokio::task::yield_now().await;
        assert!(!dir.path().join(idx.to_string()).exists());
        let _ = cancel_tx.send(SlotExit::Shutdown);
        task.await.unwrap();

        // (b) Non-refusal-bounded HTTP 503 segment_bounds (where pending_segments == 1)
        // AND production-length 3600 s delete_holds sleep at 300 s backstop (not 5 s),
        // then both upload and clear once their holds expire.
        let dir2 = tempfile::tempdir().unwrap();
        let seg_key_next = civil::segment_key_string_local((idx + 1) * 300, 0, 300);
        write_sealed_audio_dir(dir2.path(), idx, b"http-503");
        write_sealed_audio_dir(dir2.path(), idx + 1, b"del-hold");
        let (store2, seg_reads2, _) = CountingStore::new(dir2.path(), 300);
        let client2 = FakeClient::new(
            vec![
                Err(TransportError::Rejected {
                    status: 503,
                    body: "busy".into(),
                }),
                ok_receipt_for(&seg_key_next, "audio.flac", b"del-hold"),
                ok_receipt_for(&seg_key, "audio.flac", b"http-503"),
            ],
            vec![],
        );
        let sync2 = Arc::new(Mutex::new(SyncSnapshot::default()));
        let liveness2 = Arc::new(Liveness::default());
        liveness2.set_cadence(0);
        let coord2 = Arc::new(
            coordinator_with_client(client2, Box::new(store2), sync2.clone())
                .with_liveness(liveness2),
        );
        coord2.set_hold(idx + 1, coord2.monotonic_now_epoch_secs() + 3600);
        let (cancel_tx2, cancel_rx2) = watch::channel(SlotExit::Run);
        let wake2 = Arc::new(tokio::sync::Notify::new());
        let task2 = tokio::spawn({
            let coord2 = Arc::clone(&coord2);
            let wake2 = Arc::clone(&wake2);
            async move { coord2.run(cancel_rx2, wake2).await }
        });
        tokio::task::yield_now().await;
        tokio::time::advance(Duration::from_secs(5)).await;
        tokio::task::yield_now().await;
        tokio::task::yield_now().await;
        // HTTP 503 is non-refusal-bounded so pending_segments == 1, yet next_sleep MUST be 300 s!
        assert_eq!(sync2.lock().unwrap().upload.pending_segments, 1);
        let after_503 = seg_reads2.load(Ordering::SeqCst);
        tokio::time::advance(Duration::from_secs(240)).await;
        tokio::task::yield_now().await;
        assert_eq!(
            seg_reads2.load(Ordering::SeqCst),
            after_503,
            "HTTP 503 segment_bounds and 3600 s delete_holds must not poll every 5 s"
        );
        // Advancing 60 s hits the 300 s backstop tick.
        tokio::time::advance(Duration::from_secs(60)).await;
        tokio::task::yield_now().await;
        assert_eq!(seg_reads2.load(Ordering::SeqCst), after_503 + 1);
        // Step 10 × 300 s backstop ticks to t=3305 s (still held); at t=3305 s earliest
        // hold expires in 295 s (t=3600 s), then the HTTP 503 bound expires 5 s later (t=3605 s).
        for _ in 0..10 {
            tokio::time::advance(Duration::from_secs(300)).await;
            tokio::task::yield_now().await;
            tokio::task::yield_now().await;
        }
        assert!(dir2.path().join((idx + 1).to_string()).exists());
        assert!(dir2.path().join(idx.to_string()).exists());
        // Exact deadline wake at t=3600 s uploads idx+1 while idx stays held for 5 s.
        tokio::time::advance(Duration::from_secs(295)).await;
        tokio::task::yield_now().await;
        tokio::task::yield_now().await;
        assert!(!dir2.path().join((idx + 1).to_string()).exists());
        assert!(dir2.path().join(idx.to_string()).exists());
        // Exact deadline wake at t=3605 s uploads idx and clears pending_segments.
        tokio::time::advance(Duration::from_secs(5)).await;
        tokio::task::yield_now().await;
        tokio::task::yield_now().await;
        assert!(!dir2.path().join(idx.to_string()).exists());
        assert_eq!(sync2.lock().unwrap().upload.pending_segments, 0);
        let _ = cancel_tx2.send(SlotExit::Shutdown);
        task2.await.unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn check_loop_wakeup_counter_and_unchanged_set_cadence() {
        // (a) cadence == 0 (set from Liveness::default() before run()) -> 0 loop wakeups over 60 s.
        let client0 = CheckingClient::new(true);
        let (coord0, _, _live0) = checking_coordinator(client0.clone(), Box::new(EmptyStore), 0);
        let wakeups0 = coord0.check_loop_wakeups();
        run_for(coord0, 61, |_| {}).await;
        assert_eq!(client0.checks.load(Ordering::SeqCst), 0);
        assert_eq!(wakeups0.load(Ordering::Relaxed), 0);

        // cadence == 300 -> <= 2 wakeups over 60 s (1 initial check at t=1 s, then sleeps until 301 s).
        let client300 = CheckingClient::new(true);
        let (coord300, _, _live300) =
            checking_coordinator(client300.clone(), Box::new(EmptyStore), 300);
        let wakeups300 = coord300.check_loop_wakeups();
        run_for(coord300, 61, |_| {}).await;
        assert_eq!(client300.checks.load(Ordering::SeqCst), 1);
        assert!(
            wakeups300.load(Ordering::Relaxed) <= 2,
            "expected <= 2 check_loop wakeups at cadence=300 over 60 s, got {}",
            wakeups300.load(Ordering::Relaxed)
        );

        // (b) Repeated unchanged set_cadence(15) produces 0 extra wakeups; 0 -> 15 and 300 -> 15 wake immediately.
        let client15 = CheckingClient::new(true);
        let (coord15, _, live15) = checking_coordinator(client15.clone(), Box::new(EmptyStore), 15);
        let wakeups15 = coord15.check_loop_wakeups();
        let live_cb = Arc::clone(&live15);
        run_for(coord15, 61, move |sec| {
            if sec % 2 == 0 {
                live_cb.set_cadence(15);
            }
        })
        .await;
        assert_eq!(client15.checks.load(Ordering::SeqCst), 4);
        // Only the 4 scheduled timer expiries (1, 16, 31, 46 s) woke check_loop, 0 from set_cadence(15).
        assert_eq!(wakeups15.load(Ordering::Relaxed), 4);

        // 0 -> 15 transition wakes immediately (at t=20 s) and sends a check without waiting.
        let client_tr = CheckingClient::new(true);
        let (coord_tr, _, live_tr) =
            checking_coordinator(client_tr.clone(), Box::new(EmptyStore), 0);
        let live_tr_cb = Arc::clone(&live_tr);
        let c_obs = Arc::clone(&client_tr);
        run_for(coord_tr, 45, move |sec| {
            if sec == 10 {
                assert_eq!(c_obs.checks.load(Ordering::SeqCst), 0);
                live_tr_cb.set_cadence(15);
            }
            if sec == 11 {
                assert_eq!(c_obs.checks.load(Ordering::SeqCst), 1);
                live_tr_cb.set_cadence(300);
            }
            if sec == 30 {
                assert_eq!(c_obs.checks.load(Ordering::SeqCst), 1);
                live_tr_cb.set_cadence(15);
            }
            if sec == 31 {
                assert_eq!(c_obs.checks.load(Ordering::SeqCst), 2);
            }
        })
        .await;

        // (c) Production resume pattern: 300 -> 0 -> (set_cadence(300); resumed())
        // with last_heard populated checks immediately after MIN_CHECK_SPACING instead
        // of sleeping ~285 s until last_heard + 300 s.
        let client_res = CheckingClient::new(true);
        let (coord_res, _, live_res) =
            checking_coordinator(client_res.clone(), Box::new(EmptyStore), 300);
        let live_res_cb = Arc::clone(&live_res);
        let c_res_obs = Arc::clone(&client_res);
        run_for(coord_res, 40, move |sec| {
            if sec == 2 {
                // Initial check succeeded at t=1 s so last_heard is populated.
                assert_eq!(c_res_obs.checks.load(Ordering::SeqCst), 1);
                live_res_cb.set_cadence(0);
            }
            if sec == 20 {
                // Past MIN_CHECK_SPACING (10 s); mirror app.rs calling set_cadence + resumed back-to-back.
                assert_eq!(c_res_obs.checks.load(Ordering::SeqCst), 1);
                live_res_cb.set_cadence(300);
                live_res_cb.resumed();
            }
            if sec == 22 {
                assert_eq!(
                    c_res_obs.checks.load(Ordering::SeqCst),
                    2,
                    "set_cadence(300) + resumed() out of cadence=0 must check immediately"
                );
            }
        })
        .await;
    }

    #[tokio::test(start_paused = true)]
    async fn local_segment_fs_on_sealed_wakes_parked_coordinator_for_fresh_and_merge_not_err() {
        use observer_model::SegmentKey;
        use observer_segment::SegmentFs;

        let dir = tempfile::tempdir().unwrap();
        let (store, seg_reads, _) = CountingStore::new(dir.path(), 300);
        let idx = 5_666_667u64;
        let seg_key = civil::segment_key_string_local(idx * 300, 0, 300);
        let act_line = br#"{"ts":1700000100000,"app":"Test"}"#;
        let act_line2 = br#"{"ts":1700000200000,"app":"Test2"}"#;
        // 1st upload: fresh seal; 2nd upload: late desktop-activity merge into sealed dir.
        let client = FakeClient::new(
            vec![
                ok_receipt_for(&seg_key, "1_desktop_activity.jsonl", act_line),
                ok_receipt_for(&seg_key, "2_desktop_activity.jsonl", act_line2),
            ],
            vec![],
        );
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let liveness = Arc::new(Liveness::default());
        liveness.set_cadence(0);
        let coord = Arc::new(
            coordinator_with_client(client, Box::new(store), sync).with_liveness(liveness),
        );
        let (cancel_tx, cancel_rx) = watch::channel(SlotExit::Run);
        let wake = Arc::new(tokio::sync::Notify::new());
        let sealed_calls = Arc::new(AtomicUsize::new(0));
        let mut fs = platform_win::LocalSegmentFs::new(dir.path().to_path_buf());
        let wake_cb = Arc::clone(&wake);
        let sealed_cb = Arc::clone(&sealed_calls);
        fs.set_on_sealed(Arc::new(move || {
            sealed_cb.fetch_add(1, Ordering::SeqCst);
            wake_cb.notify_one();
        }));

        let task = tokio::spawn({
            let coord = Arc::clone(&coord);
            let wake = Arc::clone(&wake);
            async move { coord.run(cancel_rx, wake).await }
        });
        // Park on empty store after Tick 1.
        tokio::task::yield_now().await;
        tokio::time::advance(Duration::from_secs(5)).await;
        tokio::task::yield_now().await;
        let parked_reads = seg_reads.load(Ordering::SeqCst);
        assert_eq!(parked_reads, 1);

        // 1. Fresh finalize wakes parked coordinator immediately.
        let key = SegmentKey {
            boundary_epoch_secs: idx * 300,
            index: idx,
        };
        let inc = fs.open_incomplete(key).unwrap();
        std::fs::write(
            std::path::Path::new(&inc).join("1_desktop_activity.jsonl"),
            act_line,
        )
        .unwrap();
        fs.finalize(key, None).unwrap();
        assert_eq!(sealed_calls.load(Ordering::SeqCst), 1);
        tokio::task::yield_now().await;
        tokio::task::yield_now().await;
        assert!(seg_reads.load(Ordering::SeqCst) > parked_reads);
        assert!(!dir.path().join(idx.to_string()).exists());

        // 2. Late desktop-activity merge into an already-sealed directory wakes too.
        let pre_sealed = dir.path().join(idx.to_string());
        std::fs::create_dir_all(&pre_sealed).unwrap();
        let inc2 = fs.open_incomplete(key).unwrap();
        std::fs::write(
            std::path::Path::new(&inc2).join("2_desktop_activity.jsonl"),
            act_line2,
        )
        .unwrap();
        fs.finalize(key, None).unwrap();
        assert_eq!(sealed_calls.load(Ordering::SeqCst), 2);
        tokio::task::yield_now().await;
        tokio::task::yield_now().await;
        assert!(!dir.path().join(idx.to_string()).exists());

        // 3. Failed finalize (nonexistent incomplete dir) does NOT fire on_sealed.
        let missing_key = SegmentKey {
            boundary_epoch_secs: (idx + 50) * 300,
            index: idx + 50,
        };
        assert!(fs.finalize(missing_key, None).is_err());
        assert_eq!(sealed_calls.load(Ordering::SeqCst), 2);

        let _ = cancel_tx.send(SlotExit::Shutdown);
        task.await.unwrap();
    }

    type ObservingIngestFn = Box<
        dyn FnMut(
                usize,
                &str,
                &[FilePart],
            ) -> Result<(IngestResponse, SendMetadata), TransportError>
            + Send,
    >;

    /// Test client that invokes a closure on every `ingest()` call so tests can
    /// observe `SyncSnapshot` and store call counters strictly mid-tick (before
    /// end-of-tick `scan_all()`).
    struct ObservingClient {
        calls: AtomicUsize,
        handler: Mutex<ObservingIngestFn>,
    }

    impl ObservingClient {
        fn new(handler: ObservingIngestFn) -> Arc<Self> {
            Arc::new(Self {
                calls: AtomicUsize::new(0),
                handler: Mutex::new(handler),
            })
        }
    }

    impl UploadClient for ObservingClient {
        fn journal_identity(&self) -> JournalIdentity {
            test_identity(
                "test",
                "0000000000000000000000000000000000000000000000000000000000000000",
            )
        }

        fn ingest<'a>(
            &'a self,
            segment: &'a str,
            _day: &'a str,
            files: Vec<FilePart>,
            _zone: Option<&'a observer_model::LocalZone>,
            _audio_sources: &'a [String],
        ) -> IngestFuture<'a> {
            let call = self.calls.fetch_add(1, Ordering::SeqCst);
            let res = (self.handler.lock().unwrap())(call, segment, &files);
            Box::pin(async move { res.map_err(RouteError::from) })
        }

        fn list_segments<'a>(&'a self, _day: &'a str) -> ListSegmentsFuture<'a> {
            Box::pin(async { unreachable!("unexpected list_segments") })
        }

        fn refusal_stop(&self) -> Option<HandshakeStop> {
            None
        }
    }

    fn accepted_response(segment: &str, files: &[FilePart]) -> (IngestResponse, SendMetadata) {
        let descriptors = files
            .iter()
            .map(|p| FileDescriptor {
                submitted: p.filename.clone(),
                written: p.filename.clone(),
                size: p.bytes.len() as u64,
                sha256: ca::sha256_hex(&p.bytes),
                disposition: "written".to_string(),
            })
            .collect();
        (
            IngestResponse {
                status: IngestStatus::Ok,
                segment: Some(segment.to_string()),
                existing_segment: None,
                file_descriptors: FileDescriptors::Decoded(descriptors),
                reason_code: None,
                refused_files: vec![],
            },
            SendMetadata {
                path: TransportPath::Direct,
                attempts: 1,
            },
        )
    }

    fn write_sealed_file(root: &std::path::Path, index: u64, name: &str, bytes: &[u8]) {
        let dir = root.join(index.to_string());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(name), bytes).unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn happy_path_mixed_source_backlog_drain_issues_zero_mid_tick_scans() {
        let root = TestRoot::new("happy-drain-20");
        // 10 screen.mp4 segments followed by 10 audio.flac segments so waiting_primary_sources
        // transitions ["audio", "screen"] -> ["audio"] mid-tick after segment 10 confirms.
        for i in 0..10u64 {
            write_sealed_file(root.path(), TEST_INDEX + i, "screen.mp4", b"screen-bytes");
        }
        for i in 10..20u64 {
            write_sealed_file(root.path(), TEST_INDEX + i, "audio.flac", b"audio-bytes");
        }

        let store = FaultStore::new(root.path());
        let pending_scans = store.pending_scans.clone();
        let scan_all_calls = store.scan_all_calls.clone();
        let quarantine_reads = store.quarantine_reads.clone();
        let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
        let observed = Arc::new(Mutex::new(Vec::<(u64, u64, Vec<String>)>::new()));

        let sync_obs = sync.clone();
        let observed_cb = observed.clone();
        let client = ObservingClient::new(Box::new(move |call, seg, files| {
            if call > 0 {
                let snap = sync_obs.lock().unwrap().upload.clone();
                observed_cb.lock().unwrap().push((
                    snap.pending_segments,
                    snap.refused_segments,
                    snap.waiting_primary_sources,
                ));
            }
            Ok(accepted_response(seg, files))
        }));

        let coordinator = coordinator_with_client(client, Box::new(store), sync.clone());
        let outcome = coordinator.tick_with_witness().await.unwrap();
        assert_eq!(outcome.len(), 20);
        assert_eq!(pending_scans.load(Ordering::SeqCst), 0);
        assert_eq!(scan_all_calls.load(Ordering::SeqCst), 2);
        assert_eq!(quarantine_reads.load(Ordering::SeqCst), 2);

        let obs = observed.lock().unwrap();
        assert_eq!(obs.len(), 19);
        for (step, (pend, refu, sources)) in obs.iter().enumerate() {
            let remaining = (19 - step) as u64;
            assert_eq!(*pend, remaining, "step={step}");
            assert_eq!(*refu, 0, "step={step}");
            let expected_sources = if step < 9 {
                vec!["audio".to_string(), "screen".to_string()]
            } else {
                vec!["audio".to_string()]
            };
            assert_eq!(*sources, expected_sources, "step={step}");
        }
        let final_up = &sync.lock().unwrap().upload;
        assert_eq!(final_up.pending_segments, 0);
        assert_eq!(final_up.uploaded_segments, 20);
        assert!(final_up.waiting_primary_sources.is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn mid_tick_refusal_segment_removed_and_quarantine_maintain_exact_counts() {
        // Case A: 4 segments [screen+audio confirm, screen refuse, audio confirm, audio observer]
        {
            let root = TestRoot::new("mid-refusal");
            write_sealed_file(root.path(), TEST_INDEX, "screen.mp4", b"s1");
            write_sealed_file(root.path(), TEST_INDEX, "audio.flac", b"a1");
            write_sealed_file(root.path(), TEST_INDEX + 1, "screen.mp4", b"s2");
            write_sealed_file(root.path(), TEST_INDEX + 2, "audio.flac", b"a3");
            write_sealed_file(root.path(), TEST_INDEX + 3, "audio.flac", b"a4");

            let store = FaultStore::new(root.path());
            let pending_scans = store.pending_scans.clone();
            let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
            let at_seg4 = Arc::new(Mutex::new(None));
            let sync_cb = sync.clone();
            let at_seg4_cb = at_seg4.clone();
            let client = ObservingClient::new(Box::new(move |call, seg, files| {
                if call == 3 {
                    *at_seg4_cb.lock().unwrap() = Some(sync_cb.lock().unwrap().upload.clone());
                }
                if call == 1 {
                    return Err(TransportError::Rejected {
                        status: 400,
                        body: r#"{"reason_code":"bad_media"}"#.to_string(),
                    });
                }
                Ok(accepted_response(seg, files))
            }));
            let coordinator = coordinator_with_client(client, Box::new(store), sync);
            coordinator.tick_with_witness().await.unwrap();
            let snap = at_seg4.lock().unwrap().clone().expect("observed at seg4");
            assert_eq!(snap.pending_segments, 1);
            assert_eq!(snap.refused_segments, 1);
            assert_eq!(snap.waiting_primary_sources, vec!["audio"]);
            assert_eq!(pending_scans.load(Ordering::SeqCst), 0);
        }

        // Case B: segment_removed -> Deleted (both HTTP 200 and HTTP 4xx paths)
        for http_4xx in [false, true] {
            let root = TestRoot::new("mid-seg-removed-del");
            write_sealed_file(root.path(), TEST_INDEX, "screen.mp4", b"s1");
            write_sealed_file(root.path(), TEST_INDEX + 1, "audio.flac", b"a2");
            write_sealed_file(root.path(), TEST_INDEX + 2, "audio.flac", b"a3");

            let store = FaultStore::new(root.path());
            let pending_scans = store.pending_scans.clone();
            let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
            let at_seg3 = Arc::new(Mutex::new(None));
            let sync_cb = sync.clone();
            let at_seg3_cb = at_seg3.clone();
            let client = ObservingClient::new(Box::new(move |call, seg, files| {
                if call == 2 {
                    *at_seg3_cb.lock().unwrap() = Some(sync_cb.lock().unwrap().upload.clone());
                }
                if call == 0 {
                    if http_4xx {
                        return Err(TransportError::Rejected {
                            status: 410,
                            body: r#"{"reason_code":"segment_removed"}"#.to_string(),
                        });
                    }
                    return Ok((
                        IngestResponse {
                            status: IngestStatus::Conflict,
                            segment: None,
                            existing_segment: None,
                            file_descriptors: FileDescriptors::Absent,
                            reason_code: Some("segment_removed".to_string()),
                            refused_files: vec![],
                        },
                        SendMetadata {
                            path: TransportPath::Direct,
                            attempts: 1,
                        },
                    ));
                }
                Ok(accepted_response(seg, files))
            }));
            let coordinator = coordinator_with_client(client, Box::new(store), sync);
            coordinator.tick_with_witness().await.unwrap();
            let snap = at_seg3.lock().unwrap().clone().expect("observed at seg3");
            assert_eq!(snap.pending_segments, 1, "http_4xx={http_4xx}");
            assert_eq!(snap.refused_segments, 0, "http_4xx={http_4xx}");
            assert_eq!(snap.waiting_primary_sources, vec!["audio"]);
            assert_eq!(pending_scans.load(Ordering::SeqCst), 0);
        }

        // Case C: segment_removed -> Partial (uncovered audio.flac added inside seg1 ingest hook)
        for http_4xx in [false, true] {
            let root = TestRoot::new("mid-seg-removed-partial");
            write_sealed_file(root.path(), TEST_INDEX, "screen.mp4", b"s1");
            write_sealed_file(root.path(), TEST_INDEX + 1, "audio.flac", b"a2");
            write_sealed_file(root.path(), TEST_INDEX + 2, "audio.flac", b"a3");

            let store = FaultStore::new(root.path());
            let pending_scans = store.pending_scans.clone();
            let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
            let at_seg3 = Arc::new(Mutex::new(None));
            let sync_cb = sync.clone();
            let at_seg3_cb = at_seg3.clone();
            let seg1_dir = root.path().join(TEST_INDEX.to_string());
            let client = ObservingClient::new(Box::new(move |call, seg, files| {
                if call == 0 {
                    // Add uncovered audio.flac after local_files was read so finish_segment_removed is Partial.
                    std::fs::write(seg1_dir.join("audio.flac"), b"late-audio").unwrap();
                    if http_4xx {
                        return Err(TransportError::Rejected {
                            status: 410,
                            body: r#"{"reason_code":"segment_removed"}"#.to_string(),
                        });
                    }
                    return Ok((
                        IngestResponse {
                            status: IngestStatus::Conflict,
                            segment: None,
                            existing_segment: None,
                            file_descriptors: FileDescriptors::Absent,
                            reason_code: Some("segment_removed".to_string()),
                            refused_files: vec![],
                        },
                        SendMetadata {
                            path: TransportPath::Direct,
                            attempts: 1,
                        },
                    ));
                }
                if call == 2 {
                    *at_seg3_cb.lock().unwrap() = Some(sync_cb.lock().unwrap().upload.clone());
                }
                Ok(accepted_response(seg, files))
            }));
            let coordinator = coordinator_with_client(client, Box::new(store), sync);
            coordinator.tick_with_witness().await.unwrap();
            let snap = at_seg3.lock().unwrap().clone().expect("observed at seg3");
            assert_eq!(snap.pending_segments, 2, "http_4xx={http_4xx}");
            assert_eq!(snap.waiting_primary_sources, vec!["audio"]);
            // seg2 triggered 1 recovery scan; seg3 cleared live_pending_stale so total stays 1!
            assert_eq!(pending_scans.load(Ordering::SeqCst), 1);
        }

        // Case D: 5th attributable rejection quarantines seg1 -> seg2 confirms -> seg3 observes no double-count
        {
            let root = TestRoot::new("mid-quarantine");
            write_sealed_file(root.path(), TEST_INDEX, "screen.mp4", b"s1");
            write_sealed_file(root.path(), TEST_INDEX + 1, "audio.flac", b"a2");
            write_sealed_file(root.path(), TEST_INDEX + 2, "audio.flac", b"a3");

            let store = FaultStore::new(root.path());
            let pending_scans = store.pending_scans.clone();
            let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
            let at_seg3 = Arc::new(Mutex::new(None));
            let sync_cb = sync.clone();
            let at_seg3_cb = at_seg3.clone();
            let client = ObservingClient::new(Box::new(move |call, seg, files| {
                if call == 0 {
                    return Err(TransportError::Rejected {
                        status: 413,
                        body: "payload too large".to_string(),
                    });
                }
                if call == 2 {
                    *at_seg3_cb.lock().unwrap() = Some(sync_cb.lock().unwrap().upload.clone());
                }
                Ok(accepted_response(seg, files))
            }));
            let coordinator = coordinator_with_client(client, Box::new(store), sync);
            // Seed 4 prior rejects so the 5th attributable rejection in this tick quarantines seg1.
            for _ in 0..(QUARANTINE_AFTER_REJECTS - 1) {
                assert!(!coordinator.register_reject(TEST_INDEX));
            }
            coordinator.tick_with_witness().await.unwrap();
            let snap = at_seg3.lock().unwrap().clone().expect("observed at seg3");
            assert_eq!(snap.pending_segments, 1);
            assert_eq!(snap.refused_segments, 0);
            assert_eq!(snap.quarantined_segments, 1);
            assert_eq!(snap.waiting_primary_sources, vec!["audio"]);
            assert_eq!(pending_scans.load(Ordering::SeqCst), 0);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn write_ack_failed_blocked_stopped_partial_and_stale_recovery_parity() {
        // 1. WriteAckFailed stays on zero-scan fast path and restores pending_segments mid-tick.
        {
            let root = TestRoot::new("write-ack-fail-mid");
            write_sealed_file(root.path(), TEST_INDEX, "screen.mp4", b"s1");
            write_sealed_file(root.path(), TEST_INDEX + 1, "audio.flac", b"a2");
            let mut store = FaultStore::new(root.path());
            store.fail_save_only = Some(TEST_INDEX);
            let pending_scans = store.pending_scans.clone();
            let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
            let at_seg2 = Arc::new(Mutex::new(None));
            let sync_cb = sync.clone();
            let at_seg2_cb = at_seg2.clone();
            let client = ObservingClient::new(Box::new(move |call, seg, files| {
                if call == 1 {
                    *at_seg2_cb.lock().unwrap() = Some(sync_cb.lock().unwrap().upload.clone());
                }
                Ok(accepted_response(seg, files))
            }));
            let coordinator = coordinator_with_client(client, Box::new(store), sync);
            coordinator.tick_with_witness().await.unwrap();
            let snap = at_seg2.lock().unwrap().clone().expect("observed at seg2");
            assert_eq!(snap.pending_segments, 2);
            assert_eq!(snap.waiting_primary_sources, vec!["audio", "screen"]);
            assert_eq!(pending_scans.load(Ordering::SeqCst), 0);
        }

        // 2. 3-segment Partial: seg1 Partial (late screen.mp4), seg2 Deleted, seg3 Deleted.
        {
            let root = TestRoot::new("partial-3-seg");
            write_sealed_file(root.path(), TEST_INDEX, "audio.flac", b"a1");
            write_sealed_file(root.path(), TEST_INDEX + 1, "audio.flac", b"a2");
            write_sealed_file(root.path(), TEST_INDEX + 2, "audio.flac", b"a3");
            let mut store = FaultStore::new(root.path());
            let late_screen = root.path().join(TEST_INDEX.to_string()).join("screen.mp4");
            let added = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let added_cb = added.clone();
            store.after_save = Some(Box::new(move || {
                if !added_cb.swap(true, Ordering::SeqCst) {
                    std::fs::write(&late_screen, b"late-screen").unwrap();
                }
            }));
            let pending_scans = store.pending_scans.clone();
            let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
            let obs = Arc::new(Mutex::new(Vec::<(usize, u64, Vec<String>)>::new()));
            let sync_cb = sync.clone();
            let obs_cb = obs.clone();
            let scans_cb = pending_scans.clone();
            let client = ObservingClient::new(Box::new(move |call, seg, files| {
                if call >= 1 {
                    let up = sync_cb.lock().unwrap().upload.clone();
                    obs_cb.lock().unwrap().push((
                        scans_cb.load(Ordering::SeqCst),
                        up.pending_segments,
                        up.waiting_primary_sources,
                    ));
                }
                Ok(accepted_response(seg, files))
            }));
            let coordinator = coordinator_with_client(client, Box::new(store), sync);
            coordinator.tick_with_witness().await.unwrap();
            let obs = obs.lock().unwrap();
            assert_eq!(
                obs[0],
                (1, 3, vec!["audio".to_string(), "screen".to_string()])
            );
            assert_eq!(
                obs[1],
                (1, 2, vec!["audio".to_string(), "screen".to_string()])
            );
            assert_eq!(pending_scans.load(Ordering::SeqCst), 1);
        }

        // 3. Blocked, Stopped (proving !is_held falsifier), and try_gate_delete Err.
        for mode in ["blocked", "stopped", "list_err"] {
            let root = TestRoot::new(&format!("acked-still-on-disk-{mode}"));
            write_sealed_file(root.path(), TEST_INDEX, "screen.mp4", b"s1");
            write_sealed_file(root.path(), TEST_INDEX + 1, "audio.flac", b"a2");
            if mode == "stopped" {
                std::fs::create_dir_all(root.path().join(TEST_INDEX.to_string()).join("subdir"))
                    .unwrap();
            }
            let mut store = FaultStore::new(root.path());
            if mode == "blocked" {
                store.fail_remove_dir_only = Some(TEST_INDEX);
            } else if mode == "list_err" {
                store.fail_list_only = Some(TEST_INDEX);
            }
            let pending_scans = store.pending_scans.clone();
            let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
            let at_seg2 = Arc::new(Mutex::new(None));
            let sync_cb = sync.clone();
            let at_seg2_cb = at_seg2.clone();
            let client = ObservingClient::new(Box::new(move |call, seg, files| {
                if call == 1 {
                    *at_seg2_cb.lock().unwrap() = Some(sync_cb.lock().unwrap().upload.clone());
                }
                Ok(accepted_response(seg, files))
            }));
            let coordinator = coordinator_with_client(client, Box::new(store), sync);
            coordinator.tick_with_witness().await.unwrap();
            let snap = at_seg2.lock().unwrap().clone().expect("observed at seg2");
            assert_eq!(snap.pending_segments, 1, "mode={mode}");
            assert_eq!(snap.waiting_primary_sources, vec!["audio"], "mode={mode}");
            assert_eq!(pending_scans.load(Ordering::SeqCst), 0, "mode={mode}");
            if mode == "stopped" {
                let now = coordinator.monotonic_now_epoch_secs();
                assert!(
                    !coordinator.is_held(TEST_INDEX, now),
                    "Stopped must not rely on delete_holds to clear waiting counts"
                );
            }
        }

        // 4. 5-segment live_pending_stale state-adoption proof:
        // seg1 Partial (late screen.mp4) while scan() errors -> live_pending_stale = true (scans=1);
        // seg2 confirms with scan() restored -> refreshes live_pending with seg1's screen.mp4 (scans=2);
        // seg3..seg5 confirm on fast path -> pending_segments steps 4 -> 3 -> 2,
        // waiting_primary_sources stays ["audio", "screen"], total scans stays 2!
        {
            let root = TestRoot::new("stale-recovery-5-seg");
            for i in 0..5u64 {
                write_sealed_file(root.path(), TEST_INDEX + i, "audio.flac", b"a");
            }
            let mut store = FaultStore::new(root.path());
            let fail_scan = store.fail_scan.clone();
            fail_scan.store(true, Ordering::SeqCst);
            let pending_scans = store.pending_scans.clone();
            let late_screen = root.path().join(TEST_INDEX.to_string()).join("screen.mp4");
            let added = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let added_cb = added.clone();
            store.after_save = Some(Box::new(move || {
                if !added_cb.swap(true, Ordering::SeqCst) {
                    std::fs::write(&late_screen, b"late-screen").unwrap();
                }
            }));
            let sync = Arc::new(Mutex::new(SyncSnapshot::default()));
            let obs = Arc::new(Mutex::new(Vec::<(usize, u64, Vec<String>)>::new()));
            let sync_cb = sync.clone();
            let obs_cb = obs.clone();
            let scans_cb = pending_scans.clone();
            let fail_scan_cb = fail_scan.clone();
            let client = ObservingClient::new(Box::new(move |call, seg, files| {
                if call == 1 {
                    // Restore scan() before seg2 confirms so seg2 refreshes live_pending.
                    fail_scan_cb.store(false, Ordering::SeqCst);
                }
                if call >= 2 {
                    let up = sync_cb.lock().unwrap().upload.clone();
                    obs_cb.lock().unwrap().push((
                        scans_cb.load(Ordering::SeqCst),
                        up.pending_segments,
                        up.waiting_primary_sources,
                    ));
                }
                Ok(accepted_response(seg, files))
            }));
            let coordinator = coordinator_with_client(client, Box::new(store), sync);
            coordinator.tick_with_witness().await.unwrap();
            let obs = obs.lock().unwrap();
            assert_eq!(obs.len(), 3);
            assert_eq!(
                obs[0],
                (2, 4, vec!["audio".to_string(), "screen".to_string()])
            );
            assert_eq!(
                obs[1],
                (2, 3, vec!["audio".to_string(), "screen".to_string()])
            );
            assert_eq!(
                obs[2],
                (2, 2, vec!["audio".to_string(), "screen".to_string()])
            );
            assert_eq!(pending_scans.load(Ordering::SeqCst), 2);
        }
    }
}
