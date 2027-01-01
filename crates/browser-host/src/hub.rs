// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The app side of the native host: one session per connected browser, the
//! live capture gate, and update quiescence.
//!
//! A session is a local-pipe connection from a host relay. It carries the
//! relay's `local_hello` (launch shape and mode), then the extension's own
//! frames. Every extension frame is decoded with the shared contract codec
//! here, in the app; the relay never interprets them.
//!
//! The capture gate is a live authorization: `state` is re-sent every renewal
//! interval with a freshness deadline, so an app that goes away closes the gate
//! in the browser by silence. Capture is `permitted` only while the app is
//! paired, the app is not quiescing, the spool is not full, the store has not
//! failed, and the owner has not paused. Pending pages are not bound to a
//! journal. A held journal mark does not close capture: those batches are kept
//! here and sent once the owner confirms the mark.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use native_browser_frame::constants::{
    CONTROL_MAX, FRESHNESS_MS_MAX, HANDSHAKE_MS_BUDGET, STATE_RENEWAL_MS_INTERVAL, WIRE_PROTOCOL,
};
use native_browser_frame::{decode, encode, DecodeOutcome, Direction};
use observer_model::about::NativeAboutSnapshot;
use serde::Serialize;
use serde_json::{json, Map, Value};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::{broadcast, Notify};

use crate::argv::{BrandHint, Mode};
use crate::custody::{
    BatchInput, BatchResult, CustodySnapshot, CustodyStatus, OutboxEntry, Removal, Store,
};
use crate::wire::{write_frame, FrameReader};

/// Largest `local_hello` the relay sends.
const LOCAL_HELLO_MAX: usize = 512;
/// How long an update waits for connected hosts to leave.
pub const QUIESCE_WAIT: Duration = Duration::from_secs(10);
/// How long a quiesce requested over the pipe holds before sessions resume.
pub const QUIESCE_LEASE: Duration = Duration::from_secs(120);
/// Concurrent sessions admitted (two browsers × a few profiles is the real case).
pub const MAX_SESSIONS: usize = 16;

/// What the rest of the app says about pairing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pairing {
    /// Not paired, or pairing in progress.
    NotPaired,
    /// Paired. `identity` is the strict journal identity of the current
    /// credential, `None` if it could not be read.
    Paired { identity: Option<String> },
}

/// The inputs to the capture gate, published by the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gates {
    pub pairing: Pairing,
    pub paused: bool,
    /// The pause means nobody is at the computer (a lock or a suspend), not
    /// the owner's own pause. Sent to the extension as `away`, so one set to
    /// read through the owner's pause still stops here.
    pub away: bool,
}

impl Default for Gates {
    fn default() -> Self {
        Self {
            pairing: Pairing::NotPaired,
            paused: false,
            away: false,
        }
    }
}

#[derive(Debug, Clone)]
enum Publication {
    State(NativeAboutSnapshot),
    Boundary,
    Bye {
        reason: &'static str,
        target: Option<u64>,
    },
}

/// A connected browser, for the owner-facing row and the health dump.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ConnectedBrowser {
    pub brand: String,
    pub connected_at_ms: u64,
}

#[derive(Debug, Clone)]
struct SessionEntry {
    brand: String,
    inst: String,
    connected_at_ms: u64,
}

/// The browser path's status for the health dump.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct BrowserStatus {
    pub capture: &'static str,
    pub delivery: &'static str,
    pub failure: Option<&'static str>,
    pub local_io_failed: bool,
    pub connected: Vec<ConnectedBrowser>,
    pub custody: CustodyStatus,
    pub stores: Vec<&'static str>,
    /// Finalized pending periods genuinely queued to sync (zeroed on local
    /// custody/IO failure, excluding any refused period).
    #[serde(default)]
    pub sealed_waiting: u64,
    /// Some pages can be discarded: the journal refused them, their saved copy
    /// is damaged, or an earlier discard of them did not finish. Never true for
    /// pages that are only waiting.
    pub removable: bool,
    /// True when local custody/IO failed or some pages can be discarded.
    #[serde(default)]
    pub has_refused: bool,
}

pub type Clock = Box<dyn Fn() -> u64 + Send + Sync>;

pub struct HubConfig {
    /// Admit the development ids (never set by a release build).
    pub development: bool,
    pub app_version: String,
    pub about: NativeAboutSnapshot,
}

pub struct Hub {
    cfg: HubConfig,
    clock: Clock,
    store: Mutex<Store>,
    advertised_generation: Mutex<Option<String>>,
    generation_counter: AtomicU64,
    gates: Mutex<Gates>,
    about: Mutex<NativeAboutSnapshot>,
    failure: Mutex<Option<&'static str>>,
    /// The period delivery stopped at, while its last attempt ended in a
    /// refusal or found its saved copy damaged.
    refused: Mutex<Option<String>>,
    quiescing: AtomicBool,
    sessions: Mutex<HashMap<u64, SessionEntry>>,
    next_session: AtomicU64,
    sessions_changed: Notify,
    uploader_wake: Arc<Notify>,
    status_epoch: AtomicU64,
    #[cfg(test)]
    last_published_state_epoch: AtomicU64,
    custody_cache: Mutex<Option<(u64, CustodySnapshot)>>,
    tx: broadcast::Sender<Publication>,
    page_counters: Mutex<Option<source_counters::SharedCounters>>,
}

fn destination_key(gates: &Gates) -> Option<String> {
    match &gates.pairing {
        Pairing::NotPaired => None,
        Pairing::Paired { identity } => Some(identity.clone().unwrap_or_default()),
    }
}

impl Hub {
    pub fn new(cfg: HubConfig, store: Store, clock: Clock) -> Arc<Self> {
        let (tx, _) = broadcast::channel(64);
        let about = NativeAboutSnapshot::unknown(
            cfg.about.os.clone(),
            cfg.about.os_version.clone(),
            cfg.about.arch.clone(),
        );
        Arc::new(Self {
            cfg,
            clock,
            store: Mutex::new(store),
            advertised_generation: Mutex::new(None),
            generation_counter: AtomicU64::new(1),
            gates: Mutex::new(Gates::default()),
            about: Mutex::new(about),
            failure: Mutex::new(None),
            refused: Mutex::new(None),
            quiescing: AtomicBool::new(false),
            sessions: Mutex::new(HashMap::new()),
            next_session: AtomicU64::new(1),
            sessions_changed: Notify::new(),
            uploader_wake: Arc::new(Notify::new()),
            status_epoch: AtomicU64::new(1),
            #[cfg(test)]
            last_published_state_epoch: AtomicU64::new(0),
            custody_cache: Mutex::new(None),
            tx,
            page_counters: Mutex::new(None),
        })
    }

    /// Monotonic counter bumped (Release) after every mutation that can change
    /// [`Self::status`]. Callers that skip redundant status snapshots must load
    /// this with `Acquire` BEFORE calling [`Self::status`] so a concurrent
    /// mutation cannot be missed.
    pub fn status_epoch(&self) -> u64 {
        self.status_epoch.load(Ordering::Acquire)
    }

    fn bump_status_epoch(&self) {
        self.status_epoch.fetch_add(1, Ordering::Release);
    }

    /// Count visits the store already accepted, including a batch whose save
    /// did not reach the counter file before the last process stopped.
    pub fn set_counters(&self, counters: source_counters::SharedCounters) {
        self.reconcile_counters_with(&counters);
        *self
            .page_counters
            .lock()
            .unwrap_or_else(|poison| poison.into_inner()) = Some(counters);
    }

    fn reconcile_counters_with(&self, counters: &source_counters::SharedCounters) {
        let Ok(batches) = self.store().pending_batches() else {
            return;
        };
        if batches.is_empty() {
            return;
        }
        let mapped: Vec<source_counters::PageBatch> = batches
            .iter()
            .map(|batch| source_counters::PageBatch {
                browser_id: batch.browser_id.clone(),
                batch_id: batch.batch_id.clone(),
                records: batch
                    .records
                    .iter()
                    .map(|record| source_counters::PageRecord {
                        snapshot: record.snapshot,
                        ctx: record.ctx.clone(),
                        url: record.url.clone(),
                        url_is_digest: true,
                        at_secs: record.at_secs,
                    })
                    .collect(),
            })
            .collect();
        if counters.reconcile_pages(&mapped) {
            let ids: Vec<(&str, &str)> = batches
                .iter()
                .map(|batch| (batch.browser_id.as_str(), batch.batch_id.as_str()))
                .collect();
            self.store().forget_pending_batches(&ids);
        }
    }

    fn reconcile_pending_if_present(&self) {
        if !self.store().has_pending_pages() {
            return;
        }
        let counters = self
            .page_counters
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone();
        if let Some(counters) = counters {
            self.reconcile_counters_with(&counters);
        }
    }

    pub fn uploader_wake(&self) -> Arc<Notify> {
        Arc::clone(&self.uploader_wake)
    }

    /// Re-open a failed custody store and wake the delivery loop immediately.
    pub fn reopen_custody(&self) -> BrowserStatus {
        let now = self.now();
        let ok = self.store().reopen(now);
        if ok {
            let counters = self
                .page_counters
                .lock()
                .unwrap_or_else(|poison| poison.into_inner())
                .clone();
            if let Some(counters) = counters {
                self.reconcile_counters_with(&counters);
            }
            let mut failure = self.failure.lock().unwrap_or_else(|p| p.into_inner());
            if *failure == Some("local_io") {
                *failure = None;
            }
            drop(failure);
            // Bump before publish_state so connected sessions observe the
            // healthy post-reopen custody snapshot immediately.
            self.bump_status_epoch();
            self.publish_state();
            self.uploader_wake.notify_one();
        } else {
            // Even an unsuccessful retry may change the visible storage failure.
            self.bump_status_epoch();
        }
        self.status()
    }

    fn now(&self) -> u64 {
        (self.clock)()
    }

    fn store(&self) -> std::sync::MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn publish(&self, p: Publication) {
        let _ = self.tx.send(p);
    }

    fn publish_state(&self) {
        #[cfg(test)]
        self.last_published_state_epoch
            .store(self.status_epoch(), Ordering::Release);
        let about = self.about.lock().unwrap_or_else(|p| p.into_inner()).clone();
        self.publish(Publication::State(about));
    }

    /// Accept new gate inputs. A different destination resets the about
    /// snapshot to unknown, mints a new advertised generation, and clears the
    /// delivery-failure flag and the refused period. It does not retire,
    /// discard, or filter pending pages, or publish `bye` `replaced`.
    pub fn update_gates(&self, gates: Gates) {
        let (changed, destination_changed) = {
            let mut current = self.gates.lock().unwrap_or_else(|p| p.into_inner());
            if *current == gates {
                (false, false)
            } else {
                let old_destination = destination_key(&current);
                let new_destination = destination_key(&gates);
                *current = gates.clone();
                (true, old_destination != new_destination)
            }
        };
        if !changed {
            return;
        }
        let state_about = if destination_changed {
            let mut about = self.about.lock().unwrap_or_else(|p| p.into_inner());
            *about = NativeAboutSnapshot::unknown(
                about.os.clone(),
                about.os_version.clone(),
                about.arch.clone(),
            );
            about.clone()
        } else {
            self.about.lock().unwrap_or_else(|p| p.into_inner()).clone()
        };
        if destination_changed {
            let salt = destination_key(&gates).unwrap_or_default();
            *self
                .advertised_generation
                .lock()
                .unwrap_or_else(|p| p.into_inner()) = Some(self.mint_generation(&salt));
            *self.failure.lock().unwrap_or_else(|p| p.into_inner()) = None;
            *self.refused.lock().unwrap_or_else(|p| p.into_inner()) = None;
        }
        self.bump_status_epoch();
        self.publish(Publication::State(state_about));
    }

    /// Publish a changed local/about snapshot through the normal state lane.
    /// Equal snapshots are inert, including a same-version seen-at comparison.
    pub fn update_about_snapshot(&self, mut snapshot: NativeAboutSnapshot) {
        if snapshot.validate().is_err() {
            return;
        }
        let gates = self.gates.lock().unwrap_or_else(|p| p.into_inner()).clone();
        if !matches!(gates.pairing, Pairing::Paired { .. }) {
            snapshot =
                NativeAboutSnapshot::unknown(snapshot.os, snapshot.os_version, snapshot.arch);
        }
        let changed = {
            let mut current = self.about.lock().unwrap_or_else(|p| p.into_inner());
            if *current == snapshot {
                false
            } else {
                *current = snapshot;
                true
            }
        };
        if changed {
            self.bump_status_epoch();
            self.publish_state();
        }
    }

    /// Advance the period clock (call about once a second).
    pub fn tick(&self) {
        let now = self.now();
        let (rotated, finalized_payload) = self.store().tick_detail(now);
        if rotated {
            self.bump_status_epoch();
            self.reconcile_pending_if_present();
            self.publish(Publication::Boundary);
            self.publish_state();
        }
        if finalized_payload {
            self.uploader_wake.notify_one();
        }
    }

    /// The uploader's latest delivery result: `None` when the last pass
    /// delivered (or had nothing to do), else a contract failure code.
    pub fn set_delivery_failure(&self, failure: Option<&'static str>) {
        let mut current = self.failure.lock().unwrap_or_else(|p| p.into_inner());
        if *current != failure {
            *current = failure;
            drop(current);
            self.bump_status_epoch();
            self.publish_state();
        }
    }

    /// How the latest attempt ended: the period it refused or found damaged,
    /// `None` for every other ending. Call it while that period is still
    /// reserved, so a discard never acts on an ending that has been replaced.
    pub fn set_refused(&self, entry: Option<&OutboxEntry>) {
        let refused = entry.map(|entry| entry.period_id.clone());
        let mut current = self.refused.lock().unwrap_or_else(|p| p.into_inner());
        if *current != refused {
            *current = refused;
            drop(current);
            self.bump_status_epoch();
        }
    }

    pub fn outbox(&self) -> Vec<OutboxEntry> {
        self.store().outbox()
    }

    pub fn reserve(&self, entry: &OutboxEntry) -> bool {
        let reserved = self.store().reserve(entry);
        if reserved {
            self.bump_status_epoch();
        }
        reserved
    }

    pub fn release(&self, entry: &OutboxEntry) {
        self.store().release(entry);
        self.bump_status_epoch();
    }

    pub fn delivered(&self, entry: &OutboxEntry) -> std::io::Result<()> {
        let result = self.store().delivered(entry, self.now());
        self.bump_status_epoch();
        self.publish_state();
        result
    }

    /// The owner discards the pages [`BrowserStatus::removable`] speaks of.
    pub fn discard_refused(&self) -> Removal {
        let now = self.now();
        let result = {
            let mut store = self.store();
            let mut refused = self.refused.lock().unwrap_or_else(|p| p.into_inner());
            let result = store.discard_refused(refused.as_deref(), now);
            // A marked discard is finished from its marker, not from the refusal.
            if !store
                .outbox()
                .iter()
                .any(|e| Some(&e.period_id) == refused.as_ref())
            {
                *refused = None;
            }
            result
        };
        if result == Removal::Removed {
            *self.failure.lock().unwrap_or_else(|p| p.into_inner()) = None;
        }
        self.bump_status_epoch();
        self.publish_state();
        if result == Removal::Removed {
            self.uploader_wake.notify_one();
        }
        result
    }

    fn mint_generation(&self, salt: &str) -> String {
        use sha2::{Digest, Sha256};
        let mut h = Sha256::new();
        h.update(salt.as_bytes());
        h.update(self.now().to_le_bytes());
        h.update(
            self.generation_counter
                .fetch_add(1, Ordering::SeqCst)
                .to_le_bytes(),
        );
        h.update(std::process::id().to_le_bytes());
        h.update(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
                .to_le_bytes(),
        );
        crate::identity::hex(&h.finalize())[..32].to_string()
    }

    fn generation_for_pairing(&self, gates: &Gates) -> Option<String> {
        if !matches!(gates.pairing, Pairing::Paired { .. }) {
            return None;
        }
        let mut generation = self
            .advertised_generation
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        if generation.is_none() {
            let salt = destination_key(gates).unwrap_or_default();
            *generation = Some(self.mint_generation(&salt));
        }
        generation.clone()
    }

    /// Update quiescence: refuse new sessions, tell every connected host to go
    /// (`bye(update)`), finalize the open period, and wait up to `wait` for the
    /// hosts to exit. Returns whether every session closed.
    pub async fn quiesce(&self, wait: Duration) -> bool {
        self.quiescing.store(true, Ordering::SeqCst);
        self.publish(Publication::Bye {
            reason: "update",
            target: None,
        });
        let now = self.now();
        let finalized_payload = self.store().finalize_now(now);
        self.bump_status_epoch();
        self.reconcile_pending_if_present();
        if finalized_payload {
            self.uploader_wake.notify_one();
        }
        let deadline = tokio::time::Instant::now() + wait;
        loop {
            let notified = self.sessions_changed.notified();
            if self.session_count() == 0 {
                return true;
            }
            if tokio::time::timeout_at(deadline, notified).await.is_err() {
                return self.session_count() == 0;
            }
        }
    }

    /// The update did not happen: admit sessions again.
    pub fn resume(&self) {
        self.quiescing.store(false, Ordering::SeqCst);
        self.bump_status_epoch();
    }

    pub fn is_quiescing(&self) -> bool {
        self.quiescing.load(Ordering::SeqCst)
    }

    pub fn session_count(&self) -> usize {
        self.sessions
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .len()
    }

    pub fn status(&self) -> BrowserStatus {
        let (capture, delivery, failure, local_io_failed, _, _, custody, _) = self.compute();
        let mut connected: Vec<ConnectedBrowser> = self
            .sessions
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .values()
            .map(|s| ConnectedBrowser {
                brand: s.brand.clone(),
                connected_at_ms: s.connected_at_ms,
            })
            .collect();
        connected.sort_by(|a, b| {
            a.brand
                .cmp(&b.brand)
                .then(a.connected_at_ms.cmp(&b.connected_at_ms))
        });
        let local_fault = custody.failed || local_io_failed;
        let refused = self
            .refused
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .is_some();
        // There is no period id only when the store could not be read.
        let removable = custody.discard_unfinished || (refused && custody.period_id.is_some());
        let has_refused = removable || local_fault;
        // A journal that turned a send down without refusing those pages leaves them waiting.
        let sealed_waiting = if local_fault {
            0
        } else {
            custody.sealed_waiting.saturating_sub(u64::from(refused))
        };
        BrowserStatus {
            capture,
            delivery,
            failure,
            local_io_failed,
            connected,
            custody,
            stores: crate::stores::stores()
                .iter()
                .map(|entry| entry.brand)
                .collect(),
            sealed_waiting,
            removable,
            has_refused,
        }
    }

    /// Count of finalized browser periods queued to sync, excluding local
    /// custody/IO failures and any refused period.
    pub fn sealed_waiting(&self) -> u64 {
        self.status().sealed_waiting
    }

    /// True when local custody/IO failed or some pages can be discarded.
    pub fn has_refused(&self) -> bool {
        self.status().has_refused
    }

    fn custody_status(&self, now: u64) -> CustodyStatus {
        let epoch = self.status_epoch();
        if let Some(cached) = self
            .custody_cache
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .as_ref()
            .filter(|(cached_epoch, _)| *cached_epoch == epoch)
            .map(|(_, snap)| snap.at(now))
        {
            return cached;
        }
        let snap = self.store().status_snapshot();
        let status = snap.at(now);
        if !snap.failed {
            let mut cache = self.custody_cache.lock().unwrap_or_else(|p| p.into_inner());
            if self.status_epoch() == epoch {
                *cache = Some((epoch, snap));
            }
        }
        status
    }

    #[allow(clippy::type_complexity)]
    fn compute(
        &self,
    ) -> (
        &'static str,
        &'static str,
        Option<&'static str>,
        bool,
        Option<String>,
        Option<String>,
        CustodyStatus,
        bool,
    ) {
        let now = self.now();
        let custody = self.custody_status(now);
        let gates = self.gates.lock().unwrap_or_else(|p| p.into_inner()).clone();
        let upload_failure = *self.failure.lock().unwrap_or_else(|p| p.into_inner());
        let paired = matches!(gates.pairing, Pairing::Paired { .. });

        // A delivery failure is only true while something is held to deliver.
        let delivery_failure = if custody.failed {
            Some("local_io")
        } else if custody.held_bytes > 0 {
            upload_failure
        } else {
            None
        };
        let delivery = if delivery_failure.is_some() {
            "failed"
        } else if custody.held_bytes > 0 {
            "kept_locally"
        } else if paired {
            "idle"
        } else {
            "unknown"
        };

        let capture = if self.is_quiescing() || custody.failed {
            "unavailable"
        } else if !paired {
            "not_paired"
        } else if gates.paused {
            // The owner's own move outranks the app's holds.
            "paused"
        } else if custody.full {
            "intake_off"
        } else {
            "permitted"
        };
        // The intake hold is the actionable cause while the store is full.
        // Delivery remains failed independently and its cause returns when room clears.
        let failure = if custody.full && !custody.failed {
            Some("queue_full")
        } else {
            delivery_failure
        };
        let (generation, period) = if matches!(capture, "unavailable" | "not_paired") {
            (None, None)
        } else {
            (
                self.generation_for_pairing(&gates),
                custody.period_id.clone(),
            )
        };
        let local_io_failed = delivery_failure == Some("local_io");
        let away = gates.away;
        (
            capture,
            delivery,
            failure,
            local_io_failed,
            generation,
            period,
            custody,
            away,
        )
    }

    /// The `hello_ack`/`state` message for the current gate.
    fn state_message(&self, kind: &str, about: &NativeAboutSnapshot) -> Value {
        let (capture, delivery, failure, _, generation, period, custody, away) = self.compute();
        let mut m = Map::new();
        m.insert("type".into(), json!(kind));
        m.insert("capture".into(), json!(capture));
        m.insert("delivery".into(), json!(delivery));
        m.insert("freshness_ms".into(), json!(FRESHNESS_MS_MAX));
        m.insert("destination_generation".into(), json!(generation));
        m.insert("period_id".into(), json!(period));
        if let Some(f) = failure {
            m.insert("failure".into(), json!(f));
        }
        m.insert(
            "custody".into(),
            json!({"full": custody.full, "stale": custody.stale}),
        );
        m.insert("away".into(), json!(away));
        m.insert("version".into(), json!(self.cfg.app_version));
        m.insert("about".into(), json!(about));
        Value::Object(m)
    }

    fn admits_brand(&self, hint: BrandHint, mode: Mode, brand: &str) -> bool {
        hint.admits(brand) && (mode == Mode::Production || self.cfg.development)
    }

    fn count_accepted_pages(&self, inst: &str, batch_id: &str, batch: &Value) {
        let Some(counters) = self
            .page_counters
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone()
        else {
            return;
        };
        let pending_records: Vec<crate::custody::PendingRecord> = batch
            .get("records")
            .and_then(Value::as_array)
            .map(|records| {
                records
                    .iter()
                    .filter_map(crate::custody::record_from_value)
                    .collect()
            })
            .unwrap_or_default();
        let browser_id = crate::custody::inst_hash(inst);
        let page_batch = source_counters::PageBatch {
            browser_id: browser_id.clone(),
            batch_id: batch_id.to_string(),
            records: pending_records
                .iter()
                .map(|record| source_counters::PageRecord {
                    snapshot: record.snapshot,
                    ctx: record.ctx.clone(),
                    url: record.url.clone(),
                    url_is_digest: false,
                    at_secs: record.at_secs,
                })
                .collect(),
        };
        if counters.reconcile_pages(std::slice::from_ref(&page_batch)) {
            let mut store = self.store();
            store.mark_open_batch_counted(&browser_id, batch_id);
            store.forget_pending_batch(&browser_id, batch_id);
        } else {
            self.store()
                .remember_pending_batch(&crate::custody::PendingBatch {
                    browser_id,
                    batch_id: batch_id.to_string(),
                    records: pending_records,
                });
        }
    }

    /// Offer one batch (blocking file I/O; call off the async reactor).
    fn offer(&self, batch: &Value, inst: &str) -> Value {
        let batch_generation = batch["destination_generation"].as_str().unwrap_or("");
        let batch_id = batch["batch_id"].as_str().unwrap_or("");
        let gates = self.gates.lock().unwrap_or_else(|p| p.into_inner()).clone();
        let now = self.now();
        let result = if self.is_quiescing() || !matches!(gates.pairing, Pairing::Paired { .. }) {
            BatchResult::Rejected {
                reason: "resource_exhausted",
            }
        } else {
            let records = batch["records"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let input = BatchInput {
                generation: batch_generation,
                inst,
                batch_id,
                queued_at_ms: native_browser_frame::codec::nonnegative_integer(
                    &batch["queued_at_ms"],
                )
                .expect("decoded batch queue time"),
                records,
            };
            let mut store = self.store();
            let before = store.period_id().map(str::to_string);
            let (result, committed, repaired) = store.offer_with_commit(&input, now);
            let after = store.period_id().map(str::to_string);
            drop(store);
            let rotated = before != after;
            if committed || rotated || repaired || !matches!(&result, BatchResult::Duplicate { .. })
            {
                self.bump_status_epoch();
            }
            if committed {
                self.count_accepted_pages(inst, batch_id, batch);
            }
            if rotated {
                self.reconcile_pending_if_present();
                self.publish(Publication::Boundary);
                self.uploader_wake.notify_one();
            }
            if repaired
                || matches!(
                    &result,
                    BatchResult::Rejected {
                        reason: "queue_full"
                    }
                )
                || matches!(&result, BatchResult::Accepted { .. })
            {
                self.publish_state();
            }
            result
        };
        let mut m = Map::new();
        m.insert("type".into(), json!("accepted"));
        match &result {
            BatchResult::Accepted { period_id } => {
                m.insert("result".into(), json!("accepted"));
                m.insert("period_id".into(), json!(period_id));
            }
            BatchResult::Duplicate { period_id } => {
                m.insert("result".into(), json!("duplicate"));
                m.insert("period_id".into(), json!(period_id));
            }
            BatchResult::Rejected { reason } => {
                m.insert("result".into(), json!("rejected"));
                m.insert("reason".into(), json!(reason));
                m.insert("class".into(), json!(BatchResult::class(reason)));
            }
        }
        let response_generation = match result {
            BatchResult::Rejected { .. } => self
                .generation_for_pairing(&gates)
                .unwrap_or_else(|| batch_generation.to_string()),
            BatchResult::Accepted { .. } | BatchResult::Duplicate { .. } => self
                .generation_for_pairing(&gates)
                .unwrap_or_else(|| batch_generation.to_string()),
        };
        m.insert("destination_generation".into(), json!(response_generation));
        m.insert("inst".into(), json!(inst));
        m.insert("batch_id".into(), json!(batch_id));
        Value::Object(m)
    }

    fn register(&self, brand: &str, inst: &str) -> Option<u64> {
        let mut sessions = self.sessions.lock().unwrap_or_else(|p| p.into_inner());
        let replaced: Vec<u64> = sessions
            .iter()
            .filter(|(_, s)| s.brand == brand && s.inst == inst)
            .map(|(id, _)| *id)
            .collect();
        if sessions.len() - replaced.len() >= MAX_SESSIONS {
            return None;
        }
        for id in replaced {
            sessions.remove(&id);
            self.publish(Publication::Bye {
                reason: "replaced",
                target: Some(id),
            });
        }
        let id = self.next_session.fetch_add(1, Ordering::SeqCst);
        sessions.insert(
            id,
            SessionEntry {
                brand: brand.to_string(),
                inst: inst.to_string(),
                connected_at_ms: self.now(),
            },
        );
        drop(sessions);
        self.bump_status_epoch();
        self.sessions_changed.notify_waiters();
        Some(id)
    }

    fn unregister(&self, id: u64) {
        self.sessions
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&id);
        self.bump_status_epoch();
        self.sessions_changed.notify_waiters();
    }

    /// Serve one host connection to completion.
    pub async fn serve<S>(self: Arc<Self>, stream: S)
    where
        S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        if self.is_quiescing() {
            return;
        }
        let (r, mut w) = tokio::io::split(stream);
        let mut reader = FrameReader::new(r, Direction::ExtensionToHost);
        let deadline = tokio::time::Instant::now() + Duration::from_millis(HANDSHAKE_MS_BUDGET);

        // The relay's local hello: launch shape and mode.
        let Ok(Ok(Some(local))) = tokio::time::timeout_at(deadline, reader.next()).await else {
            return;
        };
        if local.len() > LOCAL_HELLO_MAX {
            return;
        }
        let Ok(local) = serde_json::from_slice::<Value>(&local) else {
            return;
        };
        if local["type"] == "local_quiesce" {
            // The app's own updater, run as a separate process (`--apply-update`),
            // asks before it applies. Same-user only, like every pipe client.
            let closed = self.quiesce(QUIESCE_WAIT).await;
            let reply = json!({"type": "local_quiesced", "closed": closed});
            if let Ok(bytes) = serde_json::to_vec(&reply) {
                let _ = write_frame(&mut w, Direction::HostToExtension, &bytes).await;
            }
            // If no update follows (the apply failed), admit browsers again.
            let hub = Arc::clone(&self);
            tokio::spawn(async move {
                tokio::time::sleep(QUIESCE_LEASE).await;
                hub.resume();
            });
            return;
        }
        let (Some(hint), Some(mode)) = (
            local["brand"].as_str().and_then(BrandHint::parse),
            local["mode"].as_str().and_then(Mode::parse),
        ) else {
            return;
        };
        if local["type"] != "local_hello" || (mode == Mode::Development && !self.cfg.development) {
            return;
        }

        // The extension's hello.
        let Ok(Ok(Some(first))) = tokio::time::timeout_at(deadline, reader.next()).await else {
            return;
        };
        if first.len() > CONTROL_MAX {
            return;
        }
        let hello = match decode(&first, Direction::ExtensionToHost) {
            DecodeOutcome::Accept(v) if v["type"] == "hello" => v,
            DecodeOutcome::Unsupported { behind, .. } => {
                let reply =
                    json!({"type": "unsupported", "protocol": WIRE_PROTOCOL, "behind": behind});
                let _ = send(&mut w, &reply).await;
                tracing::info!(target: "browser", component = "session", outcome = "unsupported", behind = %behind, "browser hello");
                return;
            }
            _ => return,
        };
        let brand = hello["brand"].as_str().unwrap_or("").to_string();
        let inst = hello["inst"].as_str().unwrap_or("").to_string();
        if !self.admits_brand(hint, mode, &brand) {
            return;
        }
        let mut rx = self.tx.subscribe();
        let Some(id) = self.register(&brand, &inst) else {
            return;
        };
        tracing::info!(target: "browser", component = "session", outcome = "connected", brand = %brand, "browser session");

        let ack_about = self.about.lock().unwrap_or_else(|p| p.into_inner()).clone();
        let ack = self.state_message("hello_ack", &ack_about);
        let mut sent_generation = ack["destination_generation"].as_str().map(str::to_string);
        let mut sent_period = ack["period_id"].as_str().map(str::to_string);
        let mut ok = send(&mut w, &ack).await;

        let renewal = Duration::from_millis(STATE_RENEWAL_MS_INTERVAL);
        let mut renew = tokio::time::interval_at(tokio::time::Instant::now() + renewal, renewal);
        while ok {
            tokio::select! {
                frame = reader.next() => {
                    let Ok(Some(frame)) = frame else { break };
                    let batch = match decode(&frame, Direction::ExtensionToHost) {
                        DecodeOutcome::Accept(v) if v["type"] == "batch" && v["inst"] == inst.as_str() => v,
                        _ => break,
                    };
                    let hub = Arc::clone(&self);
                    let inst = inst.clone();
                    let Ok(reply) = tokio::task::spawn_blocking(move || hub.offer(&batch, &inst)).await else { break };
                    ok = send(&mut w, &reply).await;
                }
                publication = rx.recv() => {
                    match publication {
                        Ok(Publication::Bye { reason, target }) if target.is_none_or(|t| t == id) => {
                            let _ = send(&mut w, &json!({"type": "bye", "reason": reason})).await;
                            break;
                        }
                        Ok(Publication::Bye { .. }) => {}
                        Ok(Publication::Boundary) => {
                            let about = self.about.lock().unwrap_or_else(|p| p.into_inner()).clone();
                            let state = self.state_message("state", &about);
                            let generation = state["destination_generation"].as_str().map(str::to_string);
                            let period = state["period_id"].as_str().map(str::to_string);
                            if let (Some(g), Some(p)) = (&generation, &period) {
                                if generation == sent_generation && period != sent_period {
                                    ok = send(&mut w, &json!({"type": "boundary", "destination_generation": g, "period_id": p})).await;
                                    sent_period = period;
                                }
                            }
                        }
                        Ok(Publication::State(about)) => {
                            let state = self.state_message("state", &about);
                            sent_generation = state["destination_generation"].as_str().map(str::to_string);
                            sent_period = state["period_id"].as_str().map(str::to_string);
                            ok = send(&mut w, &state).await;
                        }
                        Err(broadcast::error::RecvError::Lagged(_)) => {
                            let about = self.about.lock().unwrap_or_else(|p| p.into_inner()).clone();
                            let state = self.state_message("state", &about);
                            sent_generation = state["destination_generation"].as_str().map(str::to_string);
                            sent_period = state["period_id"].as_str().map(str::to_string);
                            ok = send(&mut w, &state).await;
                        }
                        Err(broadcast::error::RecvError::Closed) => break,
                    }
                }
                _ = renew.tick() => {
                    let about = self.about.lock().unwrap_or_else(|p| p.into_inner()).clone();
                    let state = self.state_message("state", &about);
                    sent_generation = state["destination_generation"].as_str().map(str::to_string);
                    sent_period = state["period_id"].as_str().map(str::to_string);
                    ok = send(&mut w, &state).await;
                }
            }
        }
        self.unregister(id);
        tracing::info!(target: "browser", component = "session", outcome = "closed", brand = %brand, "browser session");
    }
}

/// Encode a host message, check it against the contract, and write it.
async fn send<W: AsyncWrite + Unpin>(w: &mut W, message: &Value) -> bool {
    let Ok(bytes) = encode(message) else {
        tracing::warn!(target: "browser", component = "session", outcome = "encode_failed", "host message");
        return false;
    };
    if !matches!(
        decode(&bytes, Direction::HostToExtension),
        DecodeOutcome::Accept(_)
    ) {
        tracing::warn!(target: "browser", component = "session", outcome = "invalid_host_message", kind = %message["type"], "host message");
        return false;
    }
    write_frame(w, Direction::HostToExtension, &bytes)
        .await
        .is_ok()
}

#[cfg(test)]
mod status_epoch_tests {
    use super::*;
    use crate::custody::Policy;
    use std::sync::atomic::AtomicU64;

    fn make_hub(now_ms: Arc<AtomicU64>) -> (tempfile::TempDir, Arc<Hub>) {
        let dir = tempfile::tempdir().unwrap();
        let t0 = now_ms.load(Ordering::SeqCst);
        let store = Store::open(
            dir.path(),
            Policy::default(),
            Box::new(|start, len| ("20261215".to_string(), format!("{start}_{len}"))),
            t0,
        );
        let cfg = HubConfig {
            development: false,
            app_version: "2.0.75".into(),
            about: NativeAboutSnapshot::unknown("windows", "11", "x86_64"),
        };
        let hub = Hub::new(cfg, store, Box::new(move || now_ms.load(Ordering::SeqCst)));
        (dir, hub)
    }

    #[test]
    fn failed_receipt_counts_the_original_visit_once_before_discard() {
        let now = 1_700_000_100_000;
        let (d, hub) = make_hub(Arc::new(AtomicU64::new(now)));
        hub.update_gates(Gates {
            pairing: Pairing::Paired {
                identity: Some("dest".into()),
            },
            paused: false,
            away: false,
        });
        let counts = d.path().join("counts");
        std::fs::create_dir_all(&counts).unwrap();
        let counters = source_counters::SharedCounters::open(&counts, "2026-12-22").unwrap();
        hub.set_counters(counters.clone());
        let mut batch = json!({"batch_id":"first","queued_at_ms":now,"records":[
            {"t":"segment_start","ts":now,"ctx":"tab","url":"https://example.test/first"}]});
        let block = d.path().join("receipts").join(format!(
            "{}-first.partial",
            crate::custody::inst_hash("inst")
        ));
        std::fs::create_dir(&block).unwrap();
        assert_eq!(hub.offer(&batch, "inst")["result"], "rejected");
        std::fs::remove_dir(block).unwrap();
        batch["records"][0]["url"] = json!("https://example.test/other");
        assert_eq!(hub.offer(&batch, "inst")["result"], "duplicate");
        assert_eq!(counters.page_count(), 1);
        assert!(hub.store().finalize_now(now + 1));
        hub.set_refused(hub.outbox().first());
        assert_eq!(hub.discard_refused(), Removal::Removed);
        drop(hub);
        drop(counters);
        let store = Store::open(
            d.path(),
            Policy::default(),
            Box::new(|_, _| unreachable!()),
            now + 1,
        );
        assert!(store.outbox().is_empty());
        assert_eq!(
            source_counters::SharedCounters::open(&counts, "2026-12-22")
                .unwrap()
                .page_count(),
            1
        );
    }

    #[derive(Clone)]
    struct Answer(crate::upload::UploadOutcome);

    impl crate::upload::Journal for Answer {
        fn same_connection(&self, _: &Self) -> bool {
            true
        }

        async fn upload(&self, _: &OutboxEntry, _: Vec<u8>) -> crate::upload::UploadOutcome {
            self.0
        }
    }

    fn sealed_periods(now: u64, count: u64) -> (tempfile::TempDir, Arc<Hub>) {
        let (d, hub) = make_hub(Arc::new(AtomicU64::new(now)));
        hub.update_gates(Gates {
            pairing: Pairing::Paired {
                identity: Some("dest".into()),
            },
            paused: false,
            away: false,
        });
        for n in 0..count {
            let batch = json!({"batch_id": format!("batch{n}"), "queued_at_ms": now, "records": [
                {"t": "segment_start", "ts": now, "ctx": format!("tab{n}"), "site": "example.test"}]});
            assert_eq!(hub.offer(&batch, "inst")["result"], "accepted");
            assert!(hub.store().finalize_now(now + 1 + n));
        }
        assert_eq!(hub.outbox().len() as u64, count);
        (d, hub)
    }

    #[tokio::test]
    async fn an_unfinished_discard_stays_offered_until_a_retry_finishes_it() {
        use crate::upload::{deliver_pending, UploadOutcome};
        for later in [UploadOutcome::Delivered, UploadOutcome::Refused] {
            let (_d, hub) = sealed_periods(1_700_000_100_000, 2);
            let entries = hub.outbox();
            let refusing = Answer(UploadOutcome::Refused);
            deliver_pending(&hub, || async { Some(refusing.clone()) }).await;
            hub.store().fail_next_payload_removes(1);
            assert_eq!(hub.discard_refused(), Removal::Unfinished);
            assert!(hub.status().removable);
            assert!(entries[0].pages_path().exists());

            // The next pass is about the other period only.
            let journal = Answer(later);
            let pass = deliver_pending(&hub, || async { Some(journal.clone()) }).await;
            assert_eq!(pass.stalled, later == UploadOutcome::Refused);
            assert!(hub.status().removable);
            assert_eq!(hub.discard_refused(), Removal::Removed);
            assert!(!hub.status().removable);
            assert!(entries.iter().all(|entry| !entry.dir.exists()));
        }
    }

    #[test]
    fn a_refused_period_is_offered_only_while_the_store_can_be_read() {
        let now = 1_700_000_100_000;
        let (d, hub) = sealed_periods(now, 1);
        hub.set_refused(hub.outbox().first());
        assert!(hub.status().removable);

        // A receipt still to be written leaves the finalized periods usable.
        let block = d.path().join("receipts").join(format!(
            "{}-late.partial",
            crate::custody::inst_hash("inst")
        ));
        std::fs::create_dir(&block).unwrap();
        let batch = json!({"batch_id": "late", "queued_at_ms": now, "records": [
            {"t": "segment_start", "ts": now, "ctx": "tab", "site": "example.test"}]});
        assert_eq!(hub.offer(&batch, "inst")["result"], "rejected");
        let status = hub.status();
        assert!(status.custody.failed && status.removable);

        let outbox = d.path().join("outbox");
        let saved = d.path().join("saved");
        std::fs::rename(&outbox, &saved).unwrap();
        std::fs::write(&outbox, b"unreadable").unwrap();
        hub.bump_status_epoch();
        assert!(!hub.status().removable);
        std::fs::remove_file(&outbox).unwrap();
        std::fs::rename(&saved, &outbox).unwrap();
        hub.bump_status_epoch();
        assert!(hub.status().removable);
    }

    #[tokio::test]
    async fn status_epoch_and_uploader_wake_cover_mutations_and_about_restore() {
        let t0 = 1_700_000_100_000u64;
        let now = Arc::new(AtomicU64::new(t0));
        let (_dir, hub) = make_hub(Arc::clone(&now));
        let wake = hub.uploader_wake();

        // Pair destination A and push a known about snapshot.
        let e0 = hub.status_epoch();
        hub.update_gates(Gates {
            pairing: Pairing::Paired {
                identity: Some("dest-a".into()),
            },
            paused: false,
            away: false,
        });
        let e1 = hub.status_epoch();
        assert!(e1 > e0);

        let known_about = NativeAboutSnapshot::new(
            "windows",
            "11",
            "x86_64",
            "journal 2.0.109 · ubuntu 24.04 · x86_64",
            true,
            Some(t0 / 1000),
        )
        .unwrap();
        hub.update_about_snapshot(known_about.clone());
        assert!(hub.status_epoch() > e1);

        // Switching to destination B resets about to unknown; re-pushing the same
        // known_about restores it instead of being suppressed.
        hub.update_gates(Gates {
            pairing: Pairing::Paired {
                identity: Some("dest-b".into()),
            },
            paused: false,
            away: false,
        });
        assert_eq!(
            hub.about.lock().unwrap().journal_line,
            "journal unknown",
            "destination change resets about to unknown"
        );
        let e_before_restore = hub.status_epoch();
        hub.update_about_snapshot(known_about);
        assert!(hub.status_epoch() > e_before_restore);
        assert_eq!(
            hub.about.lock().unwrap().journal_line,
            "journal 2.0.109 · ubuntu 24.04 · x86_64"
        );

        // Empty tick rollover bumps status_epoch but does NOT wake uploader_wake.
        let e_empty = hub.status_epoch();
        now.store(t0 + 300_000, Ordering::SeqCst);
        hub.tick();
        assert!(hub.status_epoch() > e_empty);
        assert!(
            tokio::time::timeout(Duration::from_millis(20), wake.notified())
                .await
                .is_err(),
            "empty period rollover must not wake uploader"
        );

        // Offer a batch, then roll over -> bumps epoch AND wakes uploader_wake.
        let gen = hub.state_message("state", &hub.about.lock().unwrap())["destination_generation"]
            .as_str()
            .unwrap()
            .to_string();
        let batch = json!({
            "type": "batch",
            "inst": "inst-1",
            "batch_id": "b-1",
            "destination_generation": gen,
            "queued_at_ms": t0 + 300_001,
            "records": [{"context": "c1", "url": "https://example.test/1", "title": "t", "ts_ms": t0 + 300_001}]
        });
        let e_offer = hub.status_epoch();
        let _ = hub.offer(&batch, "inst-1");
        assert!(hub.status_epoch() > e_offer);

        now.store(t0 + 600_000, Ordering::SeqCst);
        hub.tick();
        assert!(
            tokio::time::timeout(Duration::from_millis(50), wake.notified())
                .await
                .is_ok(),
            "populated period rollover must wake uploader"
        );

        // reserve() and release() both bump status_epoch.
        let entry = hub.outbox().into_iter().next().unwrap();
        let e_res = hub.status_epoch();
        assert!(hub.reserve(&entry));
        assert!(hub.status_epoch() > e_res);
        let e_rel = hub.status_epoch();
        hub.release(&entry);
        assert!(hub.status_epoch() > e_rel);

        // quiesce() with open payload wakes uploader_wake and bumps status_epoch.
        let batch2 = json!({
            "type": "batch",
            "inst": "inst-1",
            "batch_id": "b-2",
            "destination_generation": gen,
            "queued_at_ms": t0 + 600_001,
            "records": [{"context": "c2", "url": "https://example.test/2", "title": "t2", "ts_ms": t0 + 600_001}]
        });
        let _ = hub.offer(&batch2, "inst-1");
        let e_q = hub.status_epoch();
        assert!(hub.quiesce(Duration::from_millis(10)).await);
        assert!(hub.status_epoch() > e_q);
        assert!(
            tokio::time::timeout(Duration::from_millis(50), wake.notified())
                .await
                .is_ok(),
            "quiesce finalizing open payload must wake uploader"
        );
    }

    #[tokio::test]
    async fn tick_still_wakes_uploader_when_open_dir_cleanup_fails_after_outbox_rename() {
        let t0 = 1_700_000_100_000u64;
        let now = Arc::new(AtomicU64::new(t0));
        let (_dir, hub) = make_hub(Arc::clone(&now));
        let wake = hub.uploader_wake();

        hub.update_gates(Gates {
            pairing: Pairing::Paired {
                identity: Some("dest-a".into()),
            },
            paused: false,
            away: false,
        });
        let gen = hub.state_message("state", &hub.about.lock().unwrap())["destination_generation"]
            .as_str()
            .unwrap()
            .to_string();
        let batch = json!({
            "type": "batch",
            "inst": "inst-1",
            "batch_id": "b-cleanup-fail",
            "destination_generation": gen,
            "queued_at_ms": t0 + 1,
            "records": [{"context": "c1", "url": "https://example.test/1", "title": "t", "ts_ms": t0 + 1}]
        });
        let _ = hub.offer(&batch, "inst-1");

        // Inject remove_payload_dir failure right after outbox rename succeeds.
        hub.store().fail_next_payload_removes(1);
        now.store(t0 + 300_000, Ordering::SeqCst);
        hub.tick();

        assert!(!hub.outbox().is_empty());
        assert!(
            tokio::time::timeout(Duration::from_millis(50), wake.notified())
                .await
                .is_ok(),
            "uploader must still wake when payload reached outbox before open-dir remove failed"
        );
    }

    fn make_hub_with_policy(
        now_ms: Arc<AtomicU64>,
        policy: Policy,
    ) -> (tempfile::TempDir, Arc<Hub>) {
        let dir = tempfile::tempdir().unwrap();
        let t0 = now_ms.load(Ordering::SeqCst);
        let store = Store::open(
            dir.path(),
            policy,
            Box::new(|start, len| ("20261229".to_string(), format!("{start}_{len}"))),
            t0,
        );
        let cfg = HubConfig {
            development: false,
            app_version: "2.0.88".into(),
            about: NativeAboutSnapshot::unknown("windows", "11", "x86_64"),
        };
        let hub = Hub::new(cfg, store, Box::new(move || now_ms.load(Ordering::SeqCst)));
        (dir, hub)
    }

    fn snapshot_batch(gen: &str, batch_id: &str, at_ms: u64, url: &str, ctx: &str) -> Value {
        json!({
            "type": "batch",
            "inst": "inst-1",
            "batch_id": batch_id,
            "destination_generation": gen,
            "queued_at_ms": at_ms,
            "records": [{
                "t": "segment_start",
                "ts": at_ms,
                "ctx": ctx,
                "url": url,
                "site": "example.test",
                "blocks": [{"id": "b1", "text": "hello"}]
            }]
        })
    }

    #[test]
    fn pending_pages_runtime_bound_skips_writes_when_counted_and_fails_closed_when_uncounted() {
        let t0 = 1_790_000_100_000u64;
        let now = Arc::new(AtomicU64::new(t0));
        let (dir, hub) = make_hub(Arc::clone(&now));
        hub.update_gates(Gates {
            pairing: Pairing::Paired {
                identity: Some("dest-a".into()),
            },
            paused: false,
            away: false,
        });
        let counts_dir = dir.path().join("counts");
        std::fs::create_dir_all(&counts_dir).unwrap();
        let counters = source_counters::SharedCounters::open(&counts_dir, "2026-12-29").unwrap();
        hub.set_counters(counters.clone());

        // Block pending-pages.partial with a directory: any attempt to write
        // pending-pages.json during rollover will fail and set custody.failed = true.
        let partial_blocker = dir.path().join("pending-pages.partial");
        std::fs::create_dir(&partial_blocker).unwrap();

        let gen = hub.state_message("state", &hub.about.lock().unwrap())["destination_generation"]
            .as_str()
            .unwrap()
            .to_string();

        let mut cur = t0;
        for period_idx in 0..10u32 {
            for batch_idx in 0..5u32 {
                let seq = period_idx * 5 + batch_idx;
                let batch = snapshot_batch(
                    &gen,
                    &format!("{seq:032x}"),
                    cur + u64::from(batch_idx) * 10,
                    &format!("https://example.test/p/{seq}"),
                    &format!("tab-{seq}"),
                );
                assert_eq!(hub.offer(&batch, "inst-1")["result"], "accepted");
            }
            cur += 300_000;
            now.store(cur, Ordering::SeqCst);
            hub.tick();
        }

        let status = hub.status();
        assert!(!status.custody.failed);
        assert_eq!(hub.outbox().len(), 10);
        assert!(!dir.path().join("pending-pages.json").exists());
        assert_eq!(counters.page_count(), 50);

        // Negative twin: when source-counters fails to save a batch, it is NOT
        // marked counted, so blocking pending-pages.partial fails rollover.
        counters.fail_next_saves(1);
        let uncounted = snapshot_batch(
            &gen,
            &format!("{:032x}", 999),
            cur + 10,
            "https://example.test/p/999",
            "tab-999",
        );
        assert_eq!(hub.offer(&uncounted, "inst-1")["result"], "accepted");
        cur += 300_000;
        now.store(cur, Ordering::SeqCst);
        hub.tick();
        assert!(hub.status().custody.failed);
    }

    #[tokio::test]
    async fn rollover_drains_uncounted_batches_across_tick_offer_and_quiesce() {
        // 1. tick() rollover writes ONLY the uncounted batch to pending-pages.json,
        //    then the next rollover drains it once counters recovers.
        {
            let t0 = 1_790_000_100_000u64;
            let now = Arc::new(AtomicU64::new(t0));
            let (dir, hub) = make_hub(Arc::clone(&now));
            hub.update_gates(Gates {
                pairing: Pairing::Paired {
                    identity: Some("dest-a".into()),
                },
                paused: false,
                away: false,
            });
            let counts_dir = dir.path().join("counts");
            std::fs::create_dir_all(&counts_dir).unwrap();
            let counters =
                source_counters::SharedCounters::open(&counts_dir, "2026-12-29").unwrap();
            hub.set_counters(counters.clone());
            let gen = hub.state_message("state", &hub.about.lock().unwrap())
                ["destination_generation"]
                .as_str()
                .unwrap()
                .to_string();

            // Batch 1 succeeds in counters; batch 2 fails during offer AND during tick #1.
            let b1 = snapshot_batch(
                &gen,
                &format!("{:032x}", 1),
                t0 + 1,
                "https://e.test/1",
                "t1",
            );
            assert_eq!(hub.offer(&b1, "inst-1")["result"], "accepted");
            assert_eq!(counters.page_count(), 1);

            counters.fail_next_saves(2);
            let b2 = snapshot_batch(
                &gen,
                &format!("{:032x}", 2),
                t0 + 2,
                "https://e.test/2",
                "t2",
            );
            assert_eq!(hub.offer(&b2, "inst-1")["result"], "accepted");

            now.store(t0 + 300_000, Ordering::SeqCst);
            hub.tick();

            let pending: Value = serde_json::from_slice(
                &std::fs::read(dir.path().join("pending-pages.json")).unwrap(),
            )
            .unwrap();
            let batches = pending["batches"].as_array().unwrap();
            assert_eq!(batches.len(), 1);
            assert_eq!(batches[0]["batch_id"], format!("{:032x}", 2));

            // Counters is now healthy; next tick reconciles and deletes pending-pages.json.
            now.store(t0 + 600_000, Ordering::SeqCst);
            hub.tick();
            assert_eq!(counters.page_count(), 2);
            assert!(!dir.path().join("pending-pages.json").exists());
        }

        // 2. offer() open_end rotation reconciles even when triggering batch is rejected.
        {
            let t0 = 1_790_000_100_000u64;
            let now = Arc::new(AtomicU64::new(t0));
            let (dir, hub) = make_hub(Arc::clone(&now));
            hub.update_gates(Gates {
                pairing: Pairing::Paired {
                    identity: Some("dest-a".into()),
                },
                paused: false,
                away: false,
            });
            let counts_dir = dir.path().join("counts");
            std::fs::create_dir_all(&counts_dir).unwrap();
            let counters =
                source_counters::SharedCounters::open(&counts_dir, "2026-12-29").unwrap();
            hub.set_counters(counters.clone());
            let gen = hub.state_message("state", &hub.about.lock().unwrap())
                ["destination_generation"]
                .as_str()
                .unwrap()
                .to_string();

            counters.fail_next_saves(1);
            let b1 = snapshot_batch(
                &gen,
                &format!("{:032x}", 1),
                t0 + 1,
                "https://e.test/1",
                "t1",
            );
            assert_eq!(hub.offer(&b1, "inst-1")["result"], "accepted");
            assert!(dir.path().join("pending-pages.json").exists());

            // Advance past open_end and send a delta that will be rejected after rotation.
            now.store(t0 + 300_000, Ordering::SeqCst);
            let delta = json!({
                "type": "batch",
                "inst": "inst-1",
                "batch_id": format!("{:032x}", 2),
                "destination_generation": gen,
                "queued_at_ms": t0 + 300_000,
                "records": [{"t": "delta", "ts": t0 + 300_000, "ctx": "missing", "site": "e.test", "op": "add", "block": {"id": "b", "text": "x"}}]
            });
            let reply = hub.offer(&delta, "inst-1");
            assert_eq!(reply["result"], "rejected");
            assert_eq!(reply["reason"], "snapshot_required");
            assert_eq!(counters.page_count(), 1);
            assert!(!dir.path().join("pending-pages.json").exists());
        }

        // 3. offer() file_max rotation reconciles even when triggering batch is rejected.
        {
            let t0 = 1_790_000_100_000u64;
            let now = Arc::new(AtomicU64::new(t0));
            let policy = Policy {
                file_max: 260,
                ..Policy::default()
            };
            let (dir, hub) = make_hub_with_policy(Arc::clone(&now), policy);
            hub.update_gates(Gates {
                pairing: Pairing::Paired {
                    identity: Some("dest-a".into()),
                },
                paused: false,
                away: false,
            });
            let counts_dir = dir.path().join("counts");
            std::fs::create_dir_all(&counts_dir).unwrap();
            let counters =
                source_counters::SharedCounters::open(&counts_dir, "2026-12-29").unwrap();
            hub.set_counters(counters.clone());
            let gen = hub.state_message("state", &hub.about.lock().unwrap())
                ["destination_generation"]
                .as_str()
                .unwrap()
                .to_string();

            counters.fail_next_saves(1);
            let b1 = snapshot_batch(
                &gen,
                &format!("{:032x}", 1),
                t0 + 1,
                "https://e.test/1",
                "t1",
            );
            assert_eq!(hub.offer(&b1, "inst-1")["result"], "accepted");

            // Delta fits within file_max alone (<260 B) but exceeds file_max combined
            // with b1 -> triggers early rotation, then fails with snapshot_required.
            let delta = json!({
                "type": "batch",
                "inst": "inst-1",
                "batch_id": format!("{:032x}", 2),
                "destination_generation": gen,
                "queued_at_ms": t0 + 2,
                "records": [{"t": "delta", "ts": t0 + 2, "ctx": "missing", "site": "e.test", "op": "add", "block": {"id": "b", "text": "0123456789012345678901234567890123456789"}}]
            });
            let reply = hub.offer(&delta, "inst-1");
            assert_eq!(reply["result"], "rejected");
            assert_eq!(reply["reason"], "snapshot_required");
            assert_eq!(counters.page_count(), 1);
            assert!(!dir.path().join("pending-pages.json").exists());
        }

        // 4. quiesce() reconciles unconditionally even when !open.has_dir.
        {
            let t0 = 1_790_000_100_000u64;
            let now = Arc::new(AtomicU64::new(t0));
            let (dir, hub) = make_hub(Arc::clone(&now));
            hub.update_gates(Gates {
                pairing: Pairing::Paired {
                    identity: Some("dest-a".into()),
                },
                paused: false,
                away: false,
            });
            let counts_dir = dir.path().join("counts");
            std::fs::create_dir_all(&counts_dir).unwrap();
            let counters =
                source_counters::SharedCounters::open(&counts_dir, "2026-12-29").unwrap();
            hub.set_counters(counters.clone());
            let gen = hub.state_message("state", &hub.about.lock().unwrap())
                ["destination_generation"]
                .as_str()
                .unwrap()
                .to_string();

            // Fail offer + tick saves so open is empty (!open.has_dir) while pending-pages.json exists.
            counters.fail_next_saves(2);
            let b1 = snapshot_batch(
                &gen,
                &format!("{:032x}", 1),
                t0 + 1,
                "https://e.test/1",
                "t1",
            );
            assert_eq!(hub.offer(&b1, "inst-1")["result"], "accepted");
            now.store(t0 + 300_000, Ordering::SeqCst);
            hub.tick();
            assert!(dir.path().join("pending-pages.json").exists());

            // Now counters is healthy and open has no dir; quiesce must still reconcile!
            assert!(hub.quiesce(Duration::from_millis(10)).await);
            assert_eq!(counters.page_count(), 1);
            assert!(!dir.path().join("pending-pages.json").exists());
        }
    }

    async fn connect_test_client(
        hub: &Arc<Hub>,
    ) -> (
        FrameReader<tokio::io::ReadHalf<tokio::io::DuplexStream>>,
        tokio::io::WriteHalf<tokio::io::DuplexStream>,
        Value,
    ) {
        let (a, b) = tokio::io::duplex(1 << 20);
        tokio::spawn(Arc::clone(hub).serve(b));
        let (r, mut w) = tokio::io::split(a);
        let mut reader = FrameReader::new(r, Direction::HostToExtension);
        let local_bytes = serde_json::to_vec(
            &json!({"type": "local_hello", "brand": "chromium", "mode": "production"}),
        )
        .unwrap();
        write_frame(&mut w, Direction::ExtensionToHost, &local_bytes)
            .await
            .unwrap();
        let hello_bytes = encode(&json!({
            "type": "hello",
            "protocol": 1,
            "version": "0.2.0",
            "brand": "chrome",
            "inst": "inst-1"
        }))
        .unwrap();
        write_frame(&mut w, Direction::ExtensionToHost, &hello_bytes)
            .await
            .unwrap();
        let ack_raw = tokio::time::timeout(Duration::from_secs(5), reader.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        let ack: Value = serde_json::from_slice(&ack_raw).unwrap();
        (reader, w, ack)
    }

    #[tokio::test]
    async fn duplicate_after_receipt_repair_bumps_epoch_clears_failure_and_publishes_state() {
        let t0 = 1_790_000_100_000u64;
        let now = Arc::new(AtomicU64::new(t0));
        let (dir, hub) = make_hub(Arc::clone(&now));
        hub.update_gates(Gates {
            pairing: Pairing::Paired {
                identity: Some("dest-a".into()),
            },
            paused: false,
            away: false,
        });

        let (mut reader, _w, ack) = connect_test_client(&hub).await;
        assert_eq!(ack["type"], "hello_ack");
        assert_eq!(ack["capture"], "permitted");
        let gen = ack["destination_generation"].as_str().unwrap().to_string();

        // Force receipt write failure on batch 1.
        let batch_id = format!("{:032x}", 1);
        let block = dir.path().join("receipts").join(format!(
            "{}-{batch_id}.partial",
            crate::custody::inst_hash("inst-1")
        ));
        std::fs::create_dir(&block).unwrap();
        let batch = snapshot_batch(&gen, &batch_id, t0 + 1, "https://e.test/1", "t1");
        assert_eq!(hub.offer(&batch, "inst-1")["result"], "rejected");
        let failed = hub.status();
        assert!(failed.custody.failed);
        assert!(failed.local_io_failed);

        // Clear blocker and retry same batch -> Duplicate repairs receipt, bumps epoch,
        // clears local_io_failed, and pushes a healthy state frame to connected sessions.
        std::fs::remove_dir(&block).unwrap();
        let before_epoch = hub.status_epoch();
        let reply = hub.offer(&batch, "inst-1");
        assert_eq!(reply["result"], "duplicate");
        assert!(hub.status_epoch() > before_epoch);

        let recovered = hub.status();
        assert!(!recovered.custody.failed);
        assert!(!recovered.local_io_failed);

        let frame_raw = tokio::time::timeout(Duration::from_secs(5), reader.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        let state: Value = serde_json::from_slice(&frame_raw).unwrap();
        assert_eq!(state["type"], "state");
        assert_ne!(state["capture"], "unavailable");
        assert!(state.get("failure").is_none());
    }

    #[tokio::test]
    async fn reopen_custody_bumps_epoch_before_publishing_state_to_connected_session() {
        let t0 = 1_790_000_100_000u64;
        let now = Arc::new(AtomicU64::new(t0));
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("store");
        std::fs::write(&root, b"blocked").unwrap();
        let store = Store::open(
            &root,
            Policy::default(),
            Box::new(|start, len| ("20261229".to_string(), format!("{start}_{len}"))),
            t0,
        );
        let hub = Hub::new(
            HubConfig {
                development: false,
                app_version: "2.0.88".into(),
                about: NativeAboutSnapshot::unknown("windows", "11", "x86_64"),
            },
            store,
            Box::new(move || now.load(Ordering::SeqCst)),
        );
        hub.update_gates(Gates {
            pairing: Pairing::Paired {
                identity: Some("dest-a".into()),
            },
            paused: false,
            away: false,
        });

        let (mut reader, _w, ack) = connect_test_client(&hub).await;
        assert_eq!(ack["capture"], "unavailable");
        assert_eq!(ack["failure"], "local_io");

        // Plant a stale cache entry at before_epoch; if publish_state ran before
        // bump_status_epoch, a reader reacting at before_epoch would see this stale
        // snapshot instead of the reopened store.
        let before_epoch = hub.status_epoch();
        *hub.custody_cache.lock().unwrap() = Some((
            before_epoch,
            CustodySnapshot {
                period_id: Some("STALE-PRE-REOPEN".into()),
                held_bytes: 0,
                held_periods: 0,
                full: false,
                failed: true,
                waiting: true,
                sealed_waiting: 0,
                discard_unfinished: false,
                oldest_held_ms: None,
                spool_age_ms: Policy::default().spool_age_ms,
            },
        ));

        let mut pub_rx = hub.tx.subscribe();
        std::fs::remove_file(&root).unwrap();
        let status = hub.reopen_custody();
        assert!(!status.custody.failed);
        assert!(!status.local_io_failed);
        assert!(hub.status_epoch() > before_epoch);
        assert!(
            hub.last_published_state_epoch.load(Ordering::Acquire) > before_epoch,
            "reopen_custody must bump status_epoch BEFORE calling publish_state"
        );

        // Verify Publication::State was broadcast and the connected session received
        // the healthy post-reopen state frame with no failure and a real period_id.
        assert!(matches!(pub_rx.try_recv(), Ok(Publication::State(_))));
        let frame_raw = tokio::time::timeout(Duration::from_secs(5), reader.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        let state: Value = serde_json::from_slice(&frame_raw).unwrap();
        assert_eq!(state["type"], "state");
        assert_eq!(state["capture"], "permitted");
        assert!(state.get("failure").is_none());
        assert_ne!(state["period_id"].as_str(), Some("STALE-PRE-REOPEN"));
    }

    #[test]
    fn custody_cache_hits_without_disk_walks_and_never_caches_failed_snapshots() {
        let t0 = 1_790_000_100_000u64;
        let now = Arc::new(AtomicU64::new(t0));
        let policy = Policy::default();
        let spool_age_ms = policy.spool_age_ms;
        let (dir, hub) = make_hub_with_policy(Arc::clone(&now), policy);
        hub.update_gates(Gates {
            pairing: Pairing::Paired {
                identity: Some("dest-a".into()),
            },
            paused: false,
            away: false,
        });
        let gen = hub.state_message("state", &hub.about.lock().unwrap())["destination_generation"]
            .as_str()
            .unwrap()
            .to_string();

        // Finalize one held period into outbox/ while leaving open empty.
        let batch = snapshot_batch(
            &gen,
            &format!("{:032x}", 1),
            t0 + 1,
            "https://e.test/1",
            "t1",
        );
        assert_eq!(hub.offer(&batch, "inst-1")["result"], "accepted");
        now.store(t0 + 300_000, Ordering::SeqCst);
        hub.tick();

        // Populate custody_cache at epoch E1.
        let s1 = hub.status();
        assert!(!s1.custody.failed);
        assert!(!s1.custody.stale);
        assert_eq!(s1.custody.held_periods, 1);
        assert_eq!(s1.sealed_waiting, 1);
        let e1 = hub.status_epoch();

        // Block outbox/ on disk without bumping E1; advance clock past spool_age_ms.
        let outbox = dir.path().join("outbox");
        let saved = dir.path().join("outbox-saved");
        std::fs::rename(&outbox, &saved).unwrap();
        std::fs::write(&outbox, b"blocked").unwrap();
        now.store(t0 + 300_000 + spool_age_ms + 1, Ordering::SeqCst);
        assert_eq!(hub.status_epoch(), e1);

        // Cache hit computes stale = true without walking disk -> failed stays false.
        let s2 = hub.status();
        assert!(s2.custody.stale);
        assert!(!s2.custody.failed);
        assert_eq!(s2.custody.held_periods, 1);

        // Bumping epoch via tick() invalidates the cache -> observes failed = true.
        hub.tick();
        assert!(hub.status_epoch() > e1);
        let s3 = hub.status();
        assert!(s3.custody.failed);
        assert!(s3.local_io_failed);
        let e3 = hub.status_epoch();

        // Restore outbox/ WITHOUT another epoch bump -> next status() immediately
        // sees failed = false, proving failed snapshots are never cached.
        std::fs::remove_file(&outbox).unwrap();
        std::fs::rename(&saved, &outbox).unwrap();
        assert_eq!(hub.status_epoch(), e3);
        let s4 = hub.status();
        assert!(!s4.custody.failed);
        assert!(!s4.local_io_failed);
        assert!(s4.custody.stale);
        assert_eq!(s4.custody.held_periods, 1);
    }

    #[test]
    fn has_refused_tracks_removable_local_io_and_custody_failure() {
        let t0 = 1_790_000_100_000u64;
        let now = Arc::new(AtomicU64::new(t0));
        let (dir, hub) = make_hub(Arc::clone(&now));
        hub.update_gates(Gates {
            pairing: Pairing::Paired {
                identity: Some("dest-a".into()),
            },
            paused: false,
            away: false,
        });
        assert!(!hub.has_refused());

        let gen = hub.state_message("state", &hub.about.lock().unwrap())["destination_generation"]
            .as_str()
            .unwrap()
            .to_string();
        let b1 = snapshot_batch(
            &gen,
            &format!("{:032x}", 1),
            t0 + 1,
            "https://e.test/1",
            "t1",
        );
        assert_eq!(hub.offer(&b1, "inst-1")["result"], "accepted");
        now.store(t0 + 300_000, Ordering::SeqCst);
        hub.tick();

        let b2 = snapshot_batch(
            &gen,
            &format!("{:032x}", 2),
            t0 + 300_001,
            "https://e.test/2",
            "t2",
        );
        assert_eq!(hub.offer(&b2, "inst-1")["result"], "accepted");
        now.store(t0 + 600_000, Ordering::SeqCst);
        hub.tick();
        assert_eq!(hub.sealed_waiting(), 2);
        assert!(!hub.has_refused());

        // Transient relay_unavailable stays calm and keeps sealed_waiting counted.
        hub.set_delivery_failure(Some("relay_unavailable"));
        assert!(!hub.has_refused());
        assert_eq!(hub.sealed_waiting(), 2);

        // Whole-journal rejection without refusing specific pages leaves them counted as waiting.
        hub.set_delivery_failure(Some("journal_rejected"));
        assert!(!hub.has_refused());
        assert_eq!(hub.sealed_waiting(), 2);

        // local_io failure sets has_refused and zeroes sealed_waiting.
        hub.set_delivery_failure(Some("local_io"));
        assert!(hub.has_refused());
        assert_eq!(hub.sealed_waiting(), 0);
        hub.set_delivery_failure(None);
        assert!(!hub.has_refused());
        assert_eq!(hub.sealed_waiting(), 2);

        // A refused period sets removable + has_refused and excludes only that period from waiting.
        let entries = hub.outbox();
        assert_eq!(entries.len(), 2);
        hub.set_refused(Some(&entries[0]));
        let refused_status = hub.status();
        assert!(refused_status.removable);
        assert!(refused_status.has_refused);
        assert_eq!(refused_status.sealed_waiting, 1);

        // An unfinished discard keeps removable + has_refused true without double-subtracting waiting.
        hub.store().fail_next_payload_removes(1);
        assert_eq!(hub.discard_refused(), Removal::Unfinished);
        let unfinished_status = hub.status();
        assert!(unfinished_status.removable);
        assert!(unfinished_status.has_refused);
        assert_eq!(unfinished_status.sealed_waiting, 1);

        // Finishing the discard clears removable and has_refused while leaving the second period waiting.
        assert_eq!(hub.discard_refused(), Removal::Removed);
        let after_discard = hub.status();
        assert!(!after_discard.removable);
        assert!(!after_discard.has_refused);
        assert_eq!(after_discard.sealed_waiting, 1);

        // Deliver the remaining period so the outbox is clean before testing custody.failed.
        hub.delivered(&entries[1]).unwrap();
        assert_eq!(hub.sealed_waiting(), 0);
        assert!(!hub.has_refused());

        // custody.failed sets has_refused when rotating into an unreadable outbox.
        let b3 = snapshot_batch(
            &gen,
            &format!("{:032x}", 3),
            t0 + 600_001,
            "https://e.test/3",
            "t3",
        );
        assert_eq!(hub.offer(&b3, "inst-1")["result"], "accepted");
        let outbox = dir.path().join("outbox");
        let saved = dir.path().join("outbox-saved");
        std::fs::rename(&outbox, &saved).unwrap();
        std::fs::write(&outbox, b"blocked").unwrap();
        now.store(t0 + 900_000, Ordering::SeqCst);
        hub.tick();
        let failed = hub.status();
        assert!(failed.custody.failed);
        assert!(failed.has_refused);
        assert_eq!(failed.sealed_waiting, 0);
        assert!(hub.has_refused());

        // Restore outbox and reopen_custody -> recovers cleanly.
        std::fs::remove_file(&outbox).unwrap();
        std::fs::rename(&saved, &outbox).unwrap();
        let recovered = hub.reopen_custody();
        assert!(!recovered.custody.failed);
        assert!(!recovered.has_refused);
        assert!(!hub.has_refused());
    }
}
