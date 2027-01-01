// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Durable acceptance and custody of browser text on this PC.
//!
//! ```text
//! <root>/open/<period>/period.json
//! <root>/open/<period>/<seq>-<ih>-<batch_id>.jsonl
//! <root>/receipts/<ih>-<batch_id>.json
//! <root>/outbox/<start>-<period>/{browser_pages.jsonl,period.json}
//! <root>/outbox/<start>-<period>/terminal.json
//! ```
//!
//! Batch bytes are committed before their receipt. A missing receipt is repaired
//! from the open batch filename on restart. Receipts remain as dedup tombstones
//! after delivery or discard.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use native_browser_frame::constants::ACCEPTED_RETENTION_MS_MIN;
use native_browser_frame::{
    canonical_stringify, FILE_MAX, FUTURE_SKEW_MS_MAX, SPOOL_AGE_MS_MAX, SPOOL_BYTES_MAX,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::identity::hex;

const PERIOD_METADATA_BYTES: u64 = 1024;
const TERMINAL_METADATA_BYTES: u64 = 64;
const RECEIPT_METADATA_BYTES: u64 = 256;

/// The bounds the store enforces. Defaults are the contract's policy.
#[derive(Debug, Clone)]
pub struct Policy {
    pub spool_bytes: u64,
    pub file_max: u64,
    pub spool_age_ms: u64,
    pub future_skew_ms: u64,
    /// The period grid, aligned with the capture segments.
    pub period_ms: u64,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            spool_bytes: SPOOL_BYTES_MAX as u64,
            file_max: FILE_MAX as u64,
            spool_age_ms: SPOOL_AGE_MS_MAX,
            future_skew_ms: FUTURE_SKEW_MS_MAX,
            period_ms: 300_000,
        }
    }
}

/// Names a finalized period for the journal: `(YYYYMMDD, HHMMSS_LEN)` for a
/// period starting at `start_secs` (Unix) lasting `len_secs`, in local time.
pub type Namer = Box<dyn Fn(u64, u64) -> (String, String) + Send + Sync>;

/// The result of offering one batch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BatchResult {
    Accepted { period_id: String },
    Duplicate { period_id: String },
    Rejected { reason: &'static str },
}

impl BatchResult {
    /// The contract class of a rejection reason.
    pub fn class(reason: &str) -> &'static str {
        if native_browser_frame::PERMANENT_REASONS.contains(&reason) {
            "permanent"
        } else {
            "retryable"
        }
    }
}

/// One batch as the session decoded it.
pub struct BatchInput<'a> {
    pub generation: &'a str,
    pub inst: &'a str,
    pub batch_id: &'a str,
    pub queued_at_ms: u64,
    pub records: &'a [Value],
}

/// A finalized period waiting for delivery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutboxEntry {
    pub dir: PathBuf,
    pub period_id: String,
    pub day: String,
    pub segment: String,
    pub start_secs: u64,
    pub len_secs: u64,
    pub size: u64,
    pub sha256: String,
}

impl OutboxEntry {
    pub fn pages_path(&self) -> PathBuf {
        self.dir.join(crate::PAGES_FILE)
    }
}

/// What asking for refused pages to be discarded came to. Only `Removed` may be
/// reported as discarded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Removal {
    /// Nothing that was asked for can be sent or offered again.
    Removed,
    /// A batch is being sent, or a step failed. Asking again can finish it.
    Unfinished,
    /// Nothing is refused any more. Nothing was deleted.
    Nothing,
}

/// What the store can report about its pending custody.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct CustodyStatus {
    pub period_id: Option<String>,
    pub held_bytes: u64,
    pub held_periods: usize,
    pub full: bool,
    pub stale: bool,
    pub failed: bool,
    pub waiting: bool,
    /// Finalized pending outbox periods (including reserved in-flight, excluding
    /// tombstoned `terminal.json` and unfinalized open period).
    #[serde(default)]
    pub sealed_waiting: u64,
    /// A discard was decided and its directory is still in the outbox.
    #[serde(skip)]
    pub discard_unfinished: bool,
}

/// Point-in-time custody counters independent of `now_ms` so `Hub` can
/// recompute `stale` in O(1) without re-walking disk until `status_epoch` bumps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CustodySnapshot {
    pub(crate) period_id: Option<String>,
    pub(crate) held_bytes: u64,
    pub(crate) held_periods: usize,
    pub(crate) full: bool,
    pub(crate) failed: bool,
    pub(crate) waiting: bool,
    pub(crate) sealed_waiting: u64,
    pub(crate) discard_unfinished: bool,
    pub(crate) oldest_held_ms: Option<u64>,
    pub(crate) spool_age_ms: u64,
}

impl CustodySnapshot {
    pub(crate) fn at(&self, now_ms: u64) -> CustodyStatus {
        CustodyStatus {
            period_id: self.period_id.clone(),
            held_bytes: self.held_bytes,
            held_periods: self.held_periods,
            full: self.full,
            stale: self
                .oldest_held_ms
                .is_some_and(|at| now_ms.saturating_sub(at) >= self.spool_age_ms),
            failed: self.failed,
            waiting: self.waiting,
            sealed_waiting: self.sealed_waiting,
            discard_unfinished: self.discard_unfinished,
        }
    }
}

#[derive(Serialize, Deserialize)]
struct OpenPeriodFile {
    period_id: String,
    start_ms: u64,
    end_ms: u64,
}

#[derive(Serialize, Deserialize)]
struct OutboxPeriodFile {
    period_id: String,
    day: String,
    segment: String,
    start_ms: u64,
    len_secs: u64,
    size: u64,
    sha256: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ReceiptState {
    Pending,
    Discarded,
    Delivered,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ReceiptFile {
    period_id: String,
    at_ms: u64,
    state: ReceiptState,
    // Only fresh acceptances have a durable order. Older writers ignore
    // these fields and may drop them on a terminal transition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    order: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    previous: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    legacy: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct OutboxTerminalFile {
    state: ReceiptState,
}

fn valid_period_id(id: &str, start_ms: u64) -> bool {
    id.strip_prefix(&format!("{}-", start_ms / 1000))
        .is_some_and(|token| token.len() == 8 && token.bytes().all(|b| b.is_ascii_hexdigit()))
}

struct OpenPeriod {
    id: String,
    start_ms: u64,
    end_ms: u64,
    bytes: u64,
    contexts: HashSet<(String, String)>,
    /// Runtime-only record of `(browser_id, batch_id)` already durably
    /// reconciled into `source-counters` for this open period.
    counted_batches: HashSet<(String, String)>,
    has_dir: bool,
}

struct Active {
    open: OpenPeriod,
    receipts: HashMap<(String, String), ReceiptFile>,
    last_order: u64,
    tips: HashMap<String, String>,
    legacy: HashMap<String, String>,
    extra_receipt_bytes: u64,
    next_seq: u64,
    reserved: HashSet<PathBuf>,
    missing_receipt: Option<(String, String)>,
}

impl Active {
    // Setup can merge independently numbered stores. Extend one history
    // per install. Only an unbroken chain proves that a lower number was
    // accepted earlier. A gap or a second branch goes into the unordered
    // group, even if its dates or sequence numbers look comparable.
    fn restore_order(&mut self) {
        let mut heads = HashMap::new();
        for ((install, batch), r) in &self.receipts {
            if let Some(order) = r.order {
                let rank = (order, batch.as_str());
                let best = heads.entry(install.as_str()).or_insert(rank);
                *best = (*best).max(rank);
            }
        }
        self.tips = heads
            .into_iter()
            .map(|(install, (_, batch))| (install.to_owned(), batch.to_owned()))
            .collect();
        let mut linked = HashSet::new();
        for (install, batch) in &self.tips {
            let mut key = (install.clone(), batch.clone());
            let mut upper = None;
            while let Some(r) = self.receipts.get(&key) {
                let Some(order) = r.order else { break };
                if upper.is_some_and(|n| order >= n) {
                    break;
                }
                upper = Some(order);
                linked.insert(key);
                let Some(previous) = &r.previous else { break };
                key = (install.clone(), previous.clone());
            }
        }
        for (key, r) in &mut self.receipts {
            if !linked.contains(key) {
                r.order = None;
                r.previous = None;
                r.legacy = None;
            }
        }
        self.index_legacy();
    }

    // Neither rewritten dates nor the per-process filename sequence can
    // order older receipts. Witness the exact unordered group in each new
    // acceptance, without rewriting every legacy file on first launch.
    fn index_legacy(&mut self) {
        let mut groups = HashMap::<&str, Vec<&str>>::new();
        for ((install, batch), r) in &self.receipts {
            if r.order.is_none() {
                groups.entry(install).or_default().push(batch);
            }
        }
        self.legacy.clear();
        for (install, mut ids) in groups {
            ids.sort_unstable();
            let mut hash = Sha256::new();
            for id in ids {
                hash.update((id.len() as u64).to_le_bytes());
                hash.update(id.as_bytes());
            }
            self.legacy
                .insert(install.to_owned(), hex(&hash.finalize()));
        }
    }
}

#[derive(Default)]
struct InstallHistory {
    orders: Vec<u64>,
    witnesses: usize,
}

impl InstallHistory {
    fn cutoff(&mut self, keep: usize) -> Option<u64> {
        let index = self.orders.len().checked_sub(keep)?;
        Some(*self.orders.select_nth_unstable(index).1)
    }
}

fn retained_per_install(installs: usize) -> usize {
    (8192 / installs.max(1)).clamp(1, 2048)
}

pub struct Store {
    root: PathBuf,
    policy: Policy,
    namer: Namer,
    active: Option<Active>,
    failed: bool,
    restore_pending: bool,
    blocked_body: Option<u64>,
    counter: u64,
    /// Fail-closed hint of whether `pending-pages.json` may exist on disk.
    pending_pages_present: AtomicBool,
    #[cfg(test)]
    stop_after_durable_writes: Option<usize>,
    #[cfg(test)]
    fail_next_payload_removes: usize,
    #[cfg(test)]
    fail_purge: bool,
    #[cfg(test)]
    fail_pending_unlink: AtomicBool,
}

impl Store {
    /// Open the store, completing any interrupted tombstones before loading
    /// content. Periods left open by a previous run are finalized as they stand.
    pub fn open(root: impl Into<PathBuf>, policy: Policy, namer: Namer, now_ms: u64) -> Self {
        Self::open_after_setup(root, policy, namer, now_ms, false)
    }

    /// An interrupted restore can separate a discarded batch from its
    /// receipt. Only the next owning launch can finish that merge safely.
    pub fn open_after_setup(
        root: impl Into<PathBuf>,
        policy: Policy,
        namer: Namer,
        now_ms: u64,
        restore_pending: bool,
    ) -> Self {
        let mut store = Store {
            restore_pending,
            root: root.into(),
            policy,
            namer,
            active: None,
            failed: false,
            blocked_body: None,
            counter: 0,
            pending_pages_present: AtomicBool::new(true),
            #[cfg(test)]
            stop_after_durable_writes: None,
            #[cfg(test)]
            fail_next_payload_removes: 0,
            #[cfg(test)]
            fail_purge: false,
            #[cfg(test)]
            fail_pending_unlink: AtomicBool::new(false),
        };
        if let Err(error) = store.load(now_ms) {
            tracing::warn!(target: "browser", component = "custody", outcome = "open_failed", error = %error, "custody open");
            store.failed = true;
            store.active = None;
            store.pending_pages_present.store(true, Ordering::Release);
        } else {
            store.refresh_pending_pages_present();
        }
        store
    }

    fn refresh_pending_pages_present(&self) {
        let present = self
            .root
            .join(PENDING_PAGES_FILE)
            .try_exists()
            .unwrap_or(true);
        self.pending_pages_present.store(present, Ordering::Release);
    }

    /// Re-attempt opening a failed store. Strict no-op returning `true` when
    /// the store is already healthy so active periods and reservations stay intact.
    pub fn reopen(&mut self, now_ms: u64) -> bool {
        if !self.failed {
            return self.retry_stranded(now_ms).is_ok() && !self.status(now_ms).failed;
        }
        match self.load(now_ms) {
            Ok(()) => {
                self.failed = false;
                self.refresh_pending_pages_present();
                true
            }
            Err(error) => {
                tracing::warn!(target: "browser", component = "custody", outcome = "reopen_failed", error = %error, "custody reopen");
                self.failed = true;
                self.active = None;
                self.pending_pages_present.store(true, Ordering::Release);
                false
            }
        }
    }

    fn load(&mut self, now_ms: u64) -> io::Result<()> {
        if self.restore_pending {
            return Err(io::Error::other("browser storage restore incomplete"));
        }
        for legacy in [self.root.join("gen"), self.root.join("retired")] {
            if legacy.try_exists()? {
                fs::remove_dir_all(legacy)?;
            }
        }
        let active_path = self.root.join("active.json");
        if active_path.exists() {
            fs::remove_file(active_path)?;
        }
        fs::create_dir_all(self.root.join("open"))?;
        fs::create_dir_all(self.root.join("receipts"))?;
        fs::create_dir_all(self.root.join("outbox"))?;

        let mut active = Active {
            open: self.new_open(now_ms, false),
            receipts: HashMap::new(),
            last_order: 0,
            tips: HashMap::new(),
            legacy: HashMap::new(),
            extra_receipt_bytes: 0,
            next_seq: 0,
            reserved: HashSet::new(),
            missing_receipt: None,
        };
        for entry in fs::read_dir(self.root.join("receipts"))? {
            let entry = entry?;
            let path = entry.path();
            let bytes = entry.metadata()?.len().max(RECEIPT_METADATA_BYTES);
            let name = path.file_name().and_then(|n| n.to_str());
            let Some(stem) = name.and_then(|n| n.strip_suffix(".json")) else {
                if fs::remove_file(path).is_err() {
                    active.extra_receipt_bytes += bytes;
                }
                continue;
            };
            let Some((ih, batch)) = stem.split_once('-') else {
                active.extra_receipt_bytes += bytes;
                continue;
            };
            let receipt = read_json::<ReceiptFile>(&path)?
                .ok_or_else(|| io::Error::other("missing listed receipt"))?;
            active.extra_receipt_bytes += bytes - RECEIPT_METADATA_BYTES;
            active.last_order = active.last_order.max(receipt.order.unwrap_or(0));
            active
                .receipts
                .insert((ih.to_string(), batch.to_string()), receipt);
        }

        // Recover only missing receipts from batch filenames. Empty period
        // directories are dropped and never become offered content.
        let mut open_dirs = list_dirs(&self.root.join("open"))?;
        open_dirs.sort();
        for dir in &open_dirs {
            let Some(meta) = read_json::<OpenPeriodFile>(&dir.join("period.json"))? else {
                if !batch_files(dir)?.is_empty() {
                    return Err(io::Error::other("missing open period"));
                }
                self.remove_payload_dir(dir)?;
                continue;
            };
            if !valid_period_id(&meta.period_id, meta.start_ms)
                || self.open_dir(&meta.period_id) != *dir
            {
                return Err(io::Error::other("open period identity differs"));
            }
            let files = batch_files(dir)?;
            if files.is_empty() {
                self.remove_payload_dir(dir)?;
                continue;
            }
            for (_, ih, batch) in files {
                let key = (ih.clone(), batch.clone());
                use std::collections::hash_map::Entry;
                match active.receipts.entry(key) {
                    Entry::Occupied(entry) => {
                        // Setup may join an interrupted write with its retry.
                        // A single pending receipt cannot settle two periods.
                        let receipt = entry.get();
                        if receipt.state == ReceiptState::Pending
                            && receipt.period_id != meta.period_id
                        {
                            return Err(io::Error::other(
                                "browser batch pending in conflicting periods",
                            ));
                        }
                    }
                    Entry::Vacant(entry) => {
                        let receipt = ReceiptFile {
                            period_id: meta.period_id.clone(),
                            at_ms: now_ms,
                            state: ReceiptState::Pending,
                            order: None,
                            previous: None,
                            legacy: None,
                        };
                        self.write_json_atomic(&self.receipt_path(&ih, &batch), &receipt)?;
                        entry.insert(receipt);
                    }
                }
            }
        }

        // A finalized directory's marker is the durable intent for that
        // directory. Finish its receipt transitions before removing payload.
        let mut by_period = HashMap::<String, HashSet<ReceiptState>>::new();
        for receipt in active.receipts.values() {
            by_period
                .entry(receipt.period_id.clone())
                .or_default()
                .insert(receipt.state);
        }
        for dir in list_dirs(&self.root.join("outbox"))? {
            if dir
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(".tmp-"))
            {
                continue;
            }
            let marker = read_json::<OutboxTerminalFile>(&dir.join("terminal.json"))?;
            // Older writers unlinked files inside the visible period. Either
            // marker may be gone. Require matching terminal receipts before
            // removing a remnant without both pieces of metadata.
            let (_, id) = self.outbox_identity(&dir)?;
            let states = by_period.remove(id).unwrap_or_default();
            if dir.join("period.json").try_exists()? {
                self.outbox_metadata(&dir)?;
            } else if states.is_empty() || states.contains(&ReceiptState::Pending) {
                return Err(io::Error::other("unproven outbox remnant"));
            }
            // Discarding the open period does not change its identity. Old
            // discarded receipts may coexist with a fresh pending snapshot
            // or its later delivery. Only retire a markerless outbox when
            // every receipt for the period is terminal.
            let all_terminal = !states.is_empty() && !states.contains(&ReceiptState::Pending);
            let Some(marker) = marker else {
                if all_terminal {
                    self.remove_payload_dir(&dir)?;
                }
                continue;
            };
            if marker.state == ReceiptState::Pending
                || (all_terminal && !states.contains(&marker.state))
                || (marker.state == ReceiptState::Discarded
                    && states.contains(&ReceiptState::Delivered))
            {
                return Err(io::Error::other("conflicting terminal states"));
            }
            let pending: Vec<_> = active
                .receipts
                .iter()
                .filter(|(_, receipt)| {
                    receipt.period_id == id && receipt.state == ReceiptState::Pending
                })
                .map(|(key, receipt)| (key.clone(), receipt.clone()))
                .collect();
            for ((ih, batch), mut receipt) in pending {
                receipt.state = marker.state;
                self.write_json_atomic(&self.receipt_path(&ih, &batch), &receipt)?;
                active.receipts.insert((ih, batch), receipt);
            }
            self.remove_payload_dir(&dir)?;
        }

        // Open files are individually identified by their receipt key. Clean
        // terminal batches after marker recovery so a leftover open copy of a
        // finalized period cannot be restarted after its outbox is removed.
        for dir in &open_dirs {
            if !dir.is_dir() {
                continue;
            }
            for (name, ih, batch) in batch_files(dir)? {
                if active
                    .receipts
                    .get(&(ih, batch))
                    .is_some_and(|receipt| receipt.state != ReceiptState::Pending)
                {
                    fs::remove_file(dir.join(name))?;
                }
            }
            if batch_files(dir)?.is_empty() {
                self.remove_payload_dir(dir)?;
            }
        }

        // Open periods from the previous process are finalized after receipt
        // repair and tombstone recovery.
        for dir in open_dirs {
            if !dir.exists() {
                continue;
            }
            let Some(meta) = read_json::<OpenPeriodFile>(&dir.join("period.json"))? else {
                continue;
            };
            if batch_files(&dir)?.is_empty() {
                continue;
            }
            // A pending file that cannot be read or written must not take the
            // batch identity with it. Leave the period open and keep going.
            if self.remember_open_dir(&dir, None).is_err() {
                continue;
            }
            let period = OpenPeriod {
                id: meta.period_id,
                start_ms: meta.start_ms,
                end_ms: meta.end_ms,
                bytes: dir_payload_bytes(&dir),
                contexts: HashSet::new(),
                counted_batches: HashSet::new(),
                has_dir: true,
            };
            self.finalize_dir_inner(&period, &dir, meta.end_ms.min(now_ms), true)?;
        }
        for dir in list_dirs(&self.root.join("outbox"))? {
            if dir
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(".tmp-"))
            {
                self.remove_payload_dir(&dir)?;
            }
        }
        active.restore_order();
        self.active = Some(active);
        self.prune_receipts(now_ms);
        self.blocked_body = (!self.fits(0)).then_some(0);
        Ok(())
    }

    fn receipt_path(&self, ih: &str, batch: &str) -> PathBuf {
        self.root
            .join("receipts")
            .join(format!("{ih}-{batch}.json"))
    }

    fn next_token(&mut self, salt: &str, now_ms: u64) -> String {
        self.counter = self.counter.wrapping_add(1);
        let mut h = Sha256::new();
        h.update(salt.as_bytes());
        h.update(now_ms.to_le_bytes());
        h.update(self.counter.to_le_bytes());
        h.update(std::process::id().to_le_bytes());
        h.update(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
                .to_le_bytes(),
        );
        hex(&h.finalize())
    }

    fn new_open(&mut self, now_ms: u64, early: bool) -> OpenPeriod {
        let floor = now_ms - now_ms % self.policy.period_ms;
        let start_ms = if early { now_ms } else { floor };
        let token = self.next_token("period", now_ms);
        OpenPeriod {
            id: format!("{}-{}", start_ms / 1000, &token[..8]),
            start_ms,
            end_ms: floor + self.policy.period_ms,
            bytes: 0,
            contexts: HashSet::new(),
            counted_batches: HashSet::new(),
            has_dir: false,
        }
    }

    pub fn period_id(&self) -> Option<&str> {
        self.active.as_ref().map(|a| a.open.id.as_str())
    }

    fn repair_receipt(&mut self) -> io::Result<()> {
        let Some(active) = &self.active else {
            return Ok(());
        };
        if let Some(key) = active.missing_receipt.clone() {
            let receipt = active.receipts[&key].clone();
            self.write_json_atomic(&self.receipt_path(&key.0, &key.1), &receipt)?;
            self.active.as_mut().unwrap().missing_receipt = None;
        }
        Ok(())
    }

    // A rolled period is closed to further writes even when publication
    // fails. Include every surviving period in the status.
    fn open_periods(&self) -> io::Result<Vec<OpenPeriod>> {
        let mut periods = Vec::new();
        for dir in list_dirs(&self.root.join("open"))? {
            let batches = batch_files(&dir)?;
            if batches.is_empty() {
                continue;
            }
            let meta = read_json::<OpenPeriodFile>(&dir.join("period.json"))?
                .ok_or_else(|| io::Error::other("missing open period"))?;
            if !valid_period_id(&meta.period_id, meta.start_ms)
                || self.open_dir(&meta.period_id) != dir
            {
                return Err(io::Error::other("open period identity differs"));
            }
            let mut bytes = 0;
            for (name, _, _) in batches {
                bytes += fs::metadata(dir.join(name))?.len();
            }
            periods.push(OpenPeriod {
                id: meta.period_id,
                start_ms: meta.start_ms,
                end_ms: meta.end_ms,
                bytes,
                contexts: HashSet::new(),
                counted_batches: HashSet::new(),
                has_dir: true,
            });
        }
        Ok(periods)
    }

    fn retry_stranded(&mut self, now_ms: u64) -> io::Result<()> {
        self.repair_receipt()?;
        for period in self.open_periods()? {
            if self.period_id() != Some(&period.id) && !self.open_has_terminal_batch(&period.id)? {
                self.finalize_dir(
                    &period,
                    &self.open_dir(&period.id),
                    period.end_ms.min(now_ms),
                )?;
            }
        }
        Ok(())
    }

    pub(crate) fn status_snapshot(&self) -> CustodySnapshot {
        let Some((active, entries, open)) = self
            .active
            .as_ref()
            .and_then(|active| Some((active, self.all_outbox().ok()?, self.open_periods().ok()?)))
        else {
            return CustodySnapshot {
                period_id: None,
                held_bytes: 0,
                held_periods: 0,
                full: self.blocked_body.is_some(),
                failed: true,
                waiting: true,
                sealed_waiting: 0,
                discard_unfinished: false,
                oldest_held_ms: None,
                spool_age_ms: self.policy.spool_age_ms,
            };
        };
        let unpublished: Vec<_> = open
            .iter()
            .filter(|p| !entries.iter().any(|e| e.period_id == p.id))
            .collect();
        let held_bytes = entries.iter().map(|e| e.size).sum::<u64>()
            + unpublished.iter().map(|p| p.bytes).sum::<u64>();
        let held_periods = entries.len() + unpublished.len();
        let oldest = entries
            .iter()
            .map(|e| e.start_secs * 1000)
            .chain(unpublished.iter().map(|p| p.start_ms))
            .min();
        let failed =
            active.missing_receipt.is_some() || unpublished.iter().any(|p| p.id != active.open.id);
        let sealed_waiting = entries
            .iter()
            .filter(|e| matches!(e.dir.join("terminal.json").try_exists(), Ok(false)))
            .count() as u64;
        let discard_unfinished = entries
            .iter()
            .any(|e| matches!(outbox_marker(&e.dir), Ok(Some(ReceiptState::Discarded))));
        let waiting =
            !unpublished.is_empty() || entries.iter().any(|e| !active.reserved.contains(&e.dir));
        CustodySnapshot {
            period_id: Some(active.open.id.clone()),
            held_bytes,
            held_periods,
            full: self.blocked_body.is_some(),
            failed,
            waiting,
            sealed_waiting,
            discard_unfinished,
            oldest_held_ms: oldest,
            spool_age_ms: self.policy.spool_age_ms,
        }
    }

    pub fn status(&self, now_ms: u64) -> CustodyStatus {
        self.status_snapshot().at(now_ms)
    }

    /// Distinguish a durable new payload from a replay even when its receipt
    /// failed, and report whether this call repaired a previously missing
    /// receipt. The hub counts only the original batch, and bumps status epoch
    /// whenever a missing receipt is repaired even on a `Duplicate` retry.
    pub(crate) fn offer_with_commit(
        &mut self,
        batch: &BatchInput<'_>,
        now_ms: u64,
    ) -> (BatchResult, bool, bool) {
        let before = self.active.as_ref().map(|a| a.next_seq);
        let had_missing_receipt = self
            .active
            .as_ref()
            .is_some_and(|a| a.missing_receipt.is_some());
        let result = self.offer(batch, now_ms);
        let committed = before != self.active.as_ref().map(|a| a.next_seq);
        let repaired = had_missing_receipt
            && self
                .active
                .as_ref()
                .is_some_and(|a| a.missing_receipt.is_none());
        (result, committed, repaired)
    }

    /// Offer one decoded batch. Generation and age ceilings are connection
    /// concerns; the durable receipt key is only `(inst hash, batch id)`.
    pub fn offer(&mut self, batch: &BatchInput<'_>, now_ms: u64) -> BatchResult {
        if self.failed {
            return BatchResult::Rejected {
                reason: "resource_exhausted",
            };
        }
        if let Err(error) = self.repair_receipt() {
            return self.io_rejection(error);
        }
        let ih = inst_hash(batch.inst);
        if let Some(receipt) = self
            .active
            .as_ref()
            .and_then(|a| a.receipts.get(&(ih.clone(), batch.batch_id.to_string())))
        {
            return BatchResult::Duplicate {
                period_id: receipt.period_id.clone(),
            };
        }
        let open_id = self
            .active
            .as_ref()
            .filter(|active| active.open.has_dir)
            .map(|active| active.open.id.clone());
        if open_id
            .as_deref()
            .is_some_and(|id| self.open_has_terminal_batch(id).unwrap_or(true))
        {
            return BatchResult::Rejected {
                reason: "resource_exhausted",
            };
        }
        if batch.queued_at_ms > now_ms.saturating_add(self.policy.future_skew_ms) {
            return BatchResult::Rejected {
                reason: "age_policy",
            };
        }
        let mut body = String::new();
        for record in batch.records {
            if canonical_stringify(record, &mut body).is_err() {
                return BatchResult::Rejected {
                    reason: "malformed",
                };
            }
            body.push('\n');
        }
        let body_bytes = body.len() as u64;
        if body_bytes > self.policy.file_max {
            return BatchResult::Rejected { reason: "oversize" };
        }

        let open_end = self.active.as_ref().map_or(0, |a| a.open.end_ms);
        if now_ms >= open_end {
            if let Err(e) = self.rotate(now_ms, false) {
                return self.io_rejection(e);
            }
        }
        let open_bytes = self.active.as_ref().map_or(0, |a| a.open.bytes);
        if open_bytes > 0 && open_bytes.saturating_add(body_bytes) > self.policy.file_max {
            if let Err(e) = self.rotate(now_ms, true) {
                return self.io_rejection(e);
            }
        }
        let period_id = self
            .period_id()
            .expect("open store has a current period")
            .to_string();
        let active = self.active.as_ref().unwrap();
        let Some(order) = active.last_order.checked_add(1) else {
            return BatchResult::Rejected {
                reason: "resource_exhausted",
            };
        };
        if !self.fits(body_bytes) {
            self.prune_receipts(now_ms);
            if !self.fits(body_bytes) {
                self.blocked_body = Some(body_bytes);
                return BatchResult::Rejected {
                    reason: "queue_full",
                };
            }
        }
        self.blocked_body = None;
        let first = batch.records.first();
        let is_delta = first.and_then(|r| r.get("t")).and_then(Value::as_str) == Some("delta");
        let ctx = (
            ih.clone(),
            first
                .and_then(|r| r.get("ctx"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
        );
        let active = self.active.as_ref().unwrap();
        if is_delta && !active.open.contexts.contains(&ctx) {
            return BatchResult::Rejected {
                reason: "snapshot_required",
            };
        }
        let receipt = ReceiptFile {
            period_id,
            order: Some(order),
            previous: active.tips.get(&ih).cloned(),
            legacy: active.legacy.get(&ih).cloned(),
            at_ms: now_ms,
            state: ReceiptState::Pending,
        };
        let committed = commit(self, &ih, batch.batch_id, body.as_bytes(), receipt);
        if !is_delta
            && (committed.is_ok() || self.active.as_ref().unwrap().missing_receipt.is_some())
        {
            self.active.as_mut().unwrap().open.contexts.insert(ctx);
        }
        match committed {
            Ok(()) => BatchResult::Accepted {
                period_id: self.period_id().unwrap().to_string(),
            },
            Err(e) => self.io_rejection(e),
        }
    }

    fn io_rejection(&mut self, error: io::Error) -> BatchResult {
        tracing::warn!(target: "browser", component = "custody", outcome = "commit_failed", error = %error, "custody commit");
        BatchResult::Rejected {
            reason: "resource_exhausted",
        }
    }

    /// Advance the 300-second period grid.
    pub fn tick(&mut self, now_ms: u64) -> bool {
        self.tick_detail(now_ms).0
    }

    /// Like [`Self::tick`], returning `(rotated, finalized_payload)` so callers
    /// can wake upload delivery only when a non-empty period reached `outbox/`.
    /// Even if post-rename cleanup of the old open dir fails, a payload already
    /// moved into `outbox/` still reports `finalized_payload = true`.
    pub fn tick_detail(&mut self, now_ms: u64) -> (bool, bool) {
        if self.active.as_ref().is_none_or(|a| now_ms < a.open.end_ms) {
            return (false, false);
        }
        match self.rotate(now_ms, false) {
            Ok(finalized_payload) => (true, finalized_payload),
            Err(error) => {
                tracing::warn!(target: "browser", component = "custody", outcome = "finalize_failed", error = %error, "custody tick");
                (true, !self.outbox().is_empty())
            }
        }
    }

    pub fn finalize_now(&mut self, now_ms: u64) -> bool {
        if self.active.as_ref().is_some_and(|a| a.open.has_dir) {
            return match self.rotate(now_ms, true) {
                Ok(finalized_payload) => finalized_payload,
                Err(_) => !self.outbox().is_empty(),
            };
        }
        false
    }

    fn rotate(&mut self, now_ms: u64, early: bool) -> io::Result<bool> {
        self.repair_receipt()?;
        let old_id = self
            .active
            .as_ref()
            .filter(|active| active.open.has_dir)
            .map(|active| active.open.id.clone());
        if old_id
            .as_deref()
            .is_some_and(|id| self.open_has_terminal_batch(id).unwrap_or(true))
        {
            return Err(io::Error::other(
                "open period contains a terminal batch awaiting discard",
            ));
        }
        let next = self.new_open(now_ms, early);
        let active = self.active.as_mut().expect("open store");
        let old = std::mem::replace(&mut active.open, next);
        let mut finalized_payload = false;
        if old.has_dir {
            let dir = self.open_dir(&old.id);
            let end = old.end_ms.min(now_ms);
            let size = self.finalize_dir(&old, &dir, end)?;
            let active = self.active.as_mut().unwrap();
            active.open.bytes = 0;
            active.open.contexts.clear();
            active.open.counted_batches.clear();
            if size > 0 {
                finalized_payload = true;
            }
        }
        if self.blocked_body.is_some() {
            self.prune_receipts(now_ms);
            self.refresh_full();
        }
        Ok(finalized_payload)
    }

    fn finalize_dir(&mut self, period: &OpenPeriod, dir: &Path, end_ms: u64) -> io::Result<u64> {
        self.finalize_dir_inner(period, dir, end_ms, false)
    }

    fn finalize_dir_inner(
        &mut self,
        period: &OpenPeriod,
        dir: &Path,
        end_ms: u64,
        already_remembered: bool,
    ) -> io::Result<u64> {
        // The open filename is the only copy of the browser and batch ids.
        // Record visits before that filename is folded away.
        if !already_remembered {
            self.remember_open_dir(dir, Some(&period.counted_batches))?;
        }
        let outbox = self.root.join("outbox");
        let name = format!("{:015}-{}", period.start_ms, period.id);
        let final_dir = outbox.join(&name);
        if final_dir.is_dir() {
            self.remove_payload_dir(dir)?;
            return Ok(0);
        }
        let mut files = batch_files(dir)?;
        files.sort();
        let staging = outbox.join(format!(".tmp-{name}"));
        if staging.exists() {
            self.remove_payload_dir(&staging)?;
        }
        fs::create_dir_all(&staging)?;
        let mut out = fs::File::create(staging.join(crate::PAGES_FILE))?;
        let mut hasher = Sha256::new();
        let mut size = 0u64;
        for (seq_name, _, _) in &files {
            let bytes = fs::read(dir.join(seq_name))?;
            hasher.update(&bytes);
            size += bytes.len() as u64;
            out.write_all(&bytes)?;
        }
        out.sync_all()?;
        drop(out);
        if size == 0 {
            self.remove_payload_dir(&staging)?;
            self.remove_payload_dir(dir)?;
            return Ok(0);
        }
        let start_secs = period.start_ms / 1000;
        let len_secs = (end_ms.saturating_sub(period.start_ms) / 1000).max(1);
        let (day, segment) = (self.namer)(start_secs, len_secs);
        let metadata = OutboxPeriodFile {
            period_id: period.id.clone(),
            day,
            segment,
            start_ms: period.start_ms,
            len_secs,
            size,
            sha256: hex(&hasher.finalize()),
        };
        self.write_json_atomic(&staging.join("period.json"), &metadata)?;
        fs::rename(&staging, &final_dir)?;
        self.remove_payload_dir(dir)?;
        Ok(size)
    }

    fn open_dir(&self, id: &str) -> PathBuf {
        self.root.join("open").join(id)
    }

    fn open_has_terminal_batch(&self, id: &str) -> io::Result<bool> {
        let dir = self.open_dir(id);
        if !dir.try_exists()? {
            return Ok(false);
        }
        let Some(active) = self.active.as_ref() else {
            return Ok(false);
        };
        for (_, ih, batch) in batch_files(&dir)? {
            if active
                .receipts
                .get(&(ih, batch))
                .is_some_and(|receipt| receipt.state != ReceiptState::Pending)
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn outbox_identity<'a>(&self, dir: &'a Path) -> io::Result<(u64, &'a str)> {
        let (start, id) = dir
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.split_once('-'))
            .ok_or_else(|| io::Error::other("invalid outbox name"))?;
        let ms = start.parse::<u64>().map_err(io::Error::other)?;
        if !valid_period_id(id, ms)
            || self.root.join("outbox").join(format!("{ms:015}-{id}")) != dir
        {
            return Err(io::Error::other("invalid outbox identity"));
        }
        Ok((ms, id))
    }

    fn outbox_metadata(&self, dir: &Path) -> io::Result<OutboxPeriodFile> {
        let meta = read_json::<OutboxPeriodFile>(&dir.join("period.json"))?
            .ok_or_else(|| io::Error::other("missing outbox period"))?;
        if self.outbox_identity(dir)? != (meta.start_ms, meta.period_id.as_str()) {
            return Err(io::Error::other("outbox identity differs"));
        }
        Ok(meta)
    }

    fn all_outbox(&self) -> io::Result<Vec<OutboxEntry>> {
        let mut out = list_dirs(&self.root.join("outbox"))?
            .into_iter()
            .filter(|dir| {
                !dir.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with(".tmp-"))
            })
            .map(|dir| {
                let meta = self.outbox_metadata(&dir)?;
                dir.join("terminal.json").try_exists()?;
                Ok(OutboxEntry {
                    dir,
                    period_id: meta.period_id,
                    day: meta.day,
                    segment: meta.segment,
                    start_secs: meta.start_ms / 1000,
                    len_secs: meta.len_secs,
                    size: meta.size,
                    sha256: meta.sha256,
                })
            })
            .collect::<io::Result<Vec<_>>>()?;
        out.sort_by(|a, b| a.dir.cmp(&b.dir));
        Ok(out)
    }

    /// Finalized pending periods, oldest first. Tombstoned payload is never sent.
    pub fn outbox(&self) -> Vec<OutboxEntry> {
        if self.failed {
            return Vec::new();
        }
        self.all_outbox()
            .unwrap_or_default()
            .into_iter()
            .filter(|e| matches!(e.dir.join("terminal.json").try_exists(), Ok(false)))
            .collect()
    }

    pub fn reserve(&mut self, entry: &OutboxEntry) -> bool {
        if entry.dir.join("terminal.json").try_exists().unwrap_or(true) || !entry.dir.is_dir() {
            return false;
        }
        let Some(active) = self.active.as_mut() else {
            return false;
        };
        active.reserved.insert(entry.dir.clone())
    }

    pub fn release(&mut self, entry: &OutboxEntry) {
        if let Some(active) = self.active.as_mut() {
            active.reserved.remove(&entry.dir);
        }
        self.refresh_full();
    }

    /// Receipt-proven delivery is tombstoned before its payload is removed.
    pub fn delivered(&mut self, entry: &OutboxEntry, now_ms: u64) -> io::Result<()> {
        if self.outbox_metadata(&entry.dir)?.period_id != entry.period_id {
            return Err(io::Error::other("delivery period changed"));
        }
        let state = self.write_outbox_terminal(&entry.dir, ReceiptState::Delivered)?;
        self.mark_period(&entry.period_id, state, 0)?;
        let open = self.open_dir(&entry.period_id);
        if open.try_exists()? {
            self.remove_payload_dir(&open)?;
        }
        self.remove_payload_dir(&entry.dir)?;
        if let Some(active) = self.active.as_mut() {
            active.reserved.remove(&entry.dir);
        }
        self.prune_receipts(now_ms);
        self.refresh_full();
        Ok(())
    }

    fn mark_period(&mut self, period: &str, target: ReceiptState, at_ms: u64) -> io::Result<()> {
        let keys: Vec<_> = self
            .active
            .as_ref()
            .map(|a| {
                a.receipts
                    .iter()
                    .filter(|(_, r)| r.period_id == period)
                    .map(|(k, _)| k.clone())
                    .collect()
            })
            .unwrap_or_default();
        for (ih, batch) in keys {
            let mut receipt =
                self.active.as_ref().unwrap().receipts[&(ih.clone(), batch.clone())].clone();
            if receipt.state == ReceiptState::Pending {
                receipt.state = target;
                receipt.at_ms = at_ms.max(receipt.at_ms);
                self.write_json_atomic(&self.receipt_path(&ih, &batch), &receipt)?;
                self.active
                    .as_mut()
                    .unwrap()
                    .receipts
                    .insert((ih, batch), receipt);
            }
        }
        Ok(())
    }

    fn write_outbox_terminal(
        &mut self,
        dir: &Path,
        target: ReceiptState,
    ) -> io::Result<ReceiptState> {
        if let Some(state) = outbox_marker(dir)? {
            return Ok(state);
        }
        self.write_json_atomic(
            &dir.join("terminal.json"),
            &OutboxTerminalFile { state: target },
        )?;
        Ok(target)
    }

    /// Discard the finalized period `refused`, and finish any discard an earlier
    /// attempt left part-way. No other period is touched, and one being sent is
    /// left for another try.
    pub fn discard_refused(&mut self, refused: Option<&str>, now_ms: u64) -> Removal {
        match self.remove_refused(refused, now_ms) {
            Ok(result) => result,
            Err(error) => {
                tracing::warn!(target: "browser", %error, "discard incomplete");
                Removal::Unfinished
            }
        }
    }

    fn remove_refused(&mut self, refused: Option<&str>, now_ms: u64) -> io::Result<Removal> {
        if self.failed {
            return Err(io::Error::other("browser storage is not open"));
        }
        let mut result = Removal::Nothing;
        for entry in self.all_outbox()? {
            let asked = match outbox_marker(&entry.dir) {
                Ok(Some(state)) => state == ReceiptState::Discarded,
                // An unreadable marker fails again below and is left for a retry.
                Ok(None) | Err(_) => refused == Some(entry.period_id.as_str()),
            };
            if !asked {
                continue;
            }
            if self.active.as_ref().unwrap().reserved.contains(&entry.dir) {
                result = Removal::Unfinished;
                continue;
            }
            let discard = self
                .write_outbox_terminal(&entry.dir, ReceiptState::Discarded)
                .and_then(|state| self.mark_period(&entry.period_id, state, now_ms))
                .and_then(|()| self.remove_payload_dir(&self.open_dir(&entry.period_id)))
                .and_then(|()| self.remove_payload_dir(&entry.dir));
            if let Err(error) = discard {
                tracing::warn!(target: "browser", %error, "discard incomplete");
                result = Removal::Unfinished;
            } else if result == Removal::Nothing {
                result = Removal::Removed;
            }
        }
        self.prune_receipts(now_ms);
        self.refresh_full();
        Ok(result)
    }

    // A failed purge leaves an anonymous directory. Until restart can
    // remove it there is no proof of which period's bytes remain.
    fn protected_periods(&self) -> io::Result<HashSet<String>> {
        let retired = self.root.join("retired");
        if retired.try_exists()? && fs::read_dir(retired)?.next().transpose()?.is_some() {
            return Err(io::Error::other("retired payload still present"));
        }
        let mut protected = HashSet::new();
        for dir in list_dirs(&self.root.join("open"))? {
            let meta = read_json::<OpenPeriodFile>(&dir.join("period.json"))?
                .ok_or_else(|| io::Error::other("missing open period"))?;
            if self.open_dir(&meta.period_id) != dir {
                return Err(io::Error::other("open period identity differs"));
            }
            protected.insert(meta.period_id);
        }
        for dir in list_dirs(&self.root.join("outbox"))? {
            // Unknown or partially staged directories also defer the sweep.
            protected.insert(self.outbox_metadata(&dir)?.period_id);
        }
        for dir in &self.active.as_ref().unwrap().reserved {
            protected.insert(self.outbox_identity(dir)?.1.to_string());
        }
        Ok(protected)
    }

    // Each install sends only its oldest batch until answered. Protect its
    // newest receipts even after a long absence. Cleanup is never part of
    // the delivery acknowledgement or the owner's discard transaction.
    fn prune_receipts(&mut self, now_ms: u64) {
        let Some(active) = &self.active else { return };
        if active.missing_receipt.is_some() || active.receipts.len() < 2 {
            return;
        }
        let mut protected = match self.protected_periods() {
            Ok(ids) => ids,
            Err(error) => {
                tracing::warn!(target: "browser", %error, "receipt cleanup deferred");
                return;
            }
        };
        protected.insert(active.open.id.clone());
        let mut histories = HashMap::<&str, InstallHistory>::new();
        for ((install, _), receipt) in &active.receipts {
            if receipt.state == ReceiptState::Pending {
                protected.insert(receipt.period_id.clone());
            }
            let history = histories.entry(install).or_default();
            if let Some(order) = receipt.order {
                history.orders.push(order);
                if receipt.legacy.is_some() && receipt.legacy.as_ref() == active.legacy.get(install)
                {
                    history.witnesses += 1;
                }
            }
        }
        let keep = retained_per_install(histories.len());
        let cutoffs: HashMap<_, _> = histories
            .into_iter()
            .filter_map(|(install, mut history)| {
                history
                    .cutoff(keep)
                    .map(|order| (install, (order, history.witnesses >= keep)))
            })
            .collect();
        let mut remove = Vec::new();
        for (key, r) in &active.receipts {
            let Some(&(cutoff, legacy_ready)) = cutoffs.get(key.0.as_str()) else {
                continue;
            };
            if !protected.contains(&r.period_id)
                && now_ms.saturating_sub(r.at_ms) > ACCEPTED_RETENTION_MS_MIN
                && r.order.map_or(legacy_ready, |order| order < cutoff)
            {
                remove.push(key.clone());
            }
        }
        // Use a single snapshot for the whole sweep, even if a member of
        // an unordered group is removed before the others.
        let mut changed_legacy = false;
        for key in remove {
            if let Err(error) = fs::remove_file(self.receipt_path(&key.0, &key.1)) {
                tracing::warn!(target: "browser", %error, "receipt cleanup deferred");
                continue;
            }
            let active = self.active.as_mut().unwrap();
            changed_legacy |= active.receipts.remove(&key).unwrap().order.is_none();
        }
        if changed_legacy {
            self.active.as_mut().unwrap().index_legacy();
        }
    }

    pub fn spool_bytes(&self) -> u64 {
        let (open_payload, open_periods) = scan_spool_root(&self.root.join("open"));
        let (outbox_payload, outbox_periods) = scan_spool_root(&self.root.join("outbox"));
        // Keep room for the durable finalized copy while open chunks still exist.
        let payload = open_payload
            .saturating_mul(2)
            .saturating_add(outbox_payload);
        // Loading reserves every listed file. Atomic receipt writes stay
        // within a fixed slot, including a missing receipt awaiting repair.
        let receipts = self.active.as_ref().map_or(u64::MAX, |active| {
            (active.receipts.len() as u64 * RECEIPT_METADATA_BYTES)
                .saturating_add(active.extra_receipt_bytes)
        });
        let periods = open_periods.saturating_add(outbox_periods);
        payload.saturating_add(receipts).saturating_add(periods)
    }

    fn fits(&self, body_bytes: u64) -> bool {
        let period_bytes = if self
            .active
            .as_ref()
            .is_some_and(|active| active.open.has_dir)
        {
            0
        } else {
            PERIOD_METADATA_BYTES + TERMINAL_METADATA_BYTES
        };
        self.spool_bytes()
            .saturating_add(body_bytes.saturating_mul(2))
            .saturating_add(RECEIPT_METADATA_BYTES)
            .saturating_add(period_bytes)
            <= self.policy.spool_bytes
    }

    fn refresh_full(&mut self) {
        // A few spare bytes don't mean the refused page can fit again.
        if self.blocked_body.is_some_and(|body| self.fits(body)) {
            self.blocked_body = None;
        }
    }

    fn write_bytes_atomic(&mut self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        #[cfg(test)]
        if let Some(remaining) = self.stop_after_durable_writes.as_mut() {
            if *remaining == 0 {
                self.stop_after_durable_writes = None;
                return Err(io::Error::other("injected durable write interruption"));
            }
        }
        let result = write_bytes_atomic(path, bytes);
        #[cfg(test)]
        if result.is_ok() {
            if let Some(remaining) = self.stop_after_durable_writes.as_mut() {
                *remaining -= 1;
                if *remaining == 0 {
                    self.stop_after_durable_writes = None;
                    return Err(io::Error::other("injected durable write interruption"));
                }
            }
        }
        result
    }

    fn write_json_atomic<T: Serialize>(&mut self, path: &Path, value: &T) -> io::Result<()> {
        let bytes = serde_json::to_vec(value).map_err(io::Error::other)?;
        let budget = if path.parent() == Some(self.root.join("receipts").as_path()) {
            RECEIPT_METADATA_BYTES
        } else if path.file_name().is_some_and(|name| name == "terminal.json") {
            TERMINAL_METADATA_BYTES
        } else {
            PERIOD_METADATA_BYTES
        };
        if bytes.len() as u64 > budget {
            return Err(io::Error::other(
                "browser metadata exceeds reserved capacity",
            ));
        }
        self.write_bytes_atomic(path, &bytes)
    }

    fn remove_payload_dir(&mut self, path: &Path) -> io::Result<()> {
        #[cfg(test)]
        if self.fail_next_payload_removes > 0 {
            self.fail_next_payload_removes -= 1;
            return Err(io::Error::other("injected payload remove failure"));
        }
        // Never unlink the terminal marker or metadata inside a visible
        // period. A crash after this rename leaves only retired bytes.
        if !path.try_exists()? {
            return Ok(());
        }
        let retired = self.root.join("retired");
        fs::create_dir_all(&retired)?;
        let dest = retired.join(self.next_token("retire", 0));
        fs::rename(path, &dest)?;
        #[cfg(test)]
        if self.fail_purge {
            return Ok(());
        }
        if let Err(error) = fs::remove_dir_all(dest) {
            tracing::warn!(target: "browser", %error, "retired period cleanup deferred");
        }
        Ok(())
    }

    #[cfg(test)]
    pub fn stop_after_durable_writes(&mut self, n: usize) {
        self.stop_after_durable_writes = Some(n);
    }

    #[cfg(test)]
    pub fn fail_next_payload_removes(&mut self, n: usize) {
        self.fail_next_payload_removes = n;
    }

    /// Record that an accepted batch in the active open period has already been
    /// durably reconciled into `source-counters`, so finalizing this period does
    /// not need to rewrite it to `pending-pages.json`.
    pub(crate) fn mark_open_batch_counted(&mut self, browser_id: &str, batch_id: &str) {
        if let Some(active) = self.active.as_mut() {
            active
                .open
                .counted_batches
                .insert((browser_id.to_owned(), batch_id.to_owned()));
        }
    }

    pub(crate) fn has_pending_pages(&self) -> bool {
        self.pending_pages_present.load(Ordering::Acquire)
    }

    fn remove_pending_pages_file(&self, path: &Path) {
        #[cfg(test)]
        if self.fail_pending_unlink.load(Ordering::Acquire) {
            return;
        }
        match fs::remove_file(path) {
            Ok(()) => self.pending_pages_present.store(false, Ordering::Release),
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                self.pending_pages_present.store(false, Ordering::Release);
            }
            Err(_) => {
                // Keep `pending_pages_present` true so a later pass retries cleanup.
            }
        }
    }

    /// Visits still waiting to be counted. `Err` means the file is present and
    /// unreadable: the caller leaves it in place.
    pub(crate) fn pending_batches(&self) -> Result<Vec<PendingBatch>, ()> {
        if self.restore_pending {
            return Err(());
        }
        match read_pending_batches(&self.root.join(PENDING_PAGES_FILE)) {
            Ok(batches) => {
                self.pending_pages_present.store(true, Ordering::Release);
                Ok(batches)
            }
            Err(PendingError::Absent) => {
                self.pending_pages_present.store(false, Ordering::Release);
                Ok(Vec::new())
            }
            Err(PendingError::Corrupt) => {
                self.pending_pages_present.store(true, Ordering::Release);
                Err(())
            }
        }
    }

    pub(crate) fn forget_pending_batches(&self, ids: &[(&str, &str)]) {
        if ids.is_empty() || !self.has_pending_pages() {
            return;
        }
        let path = self.root.join(PENDING_PAGES_FILE);
        let mut batches = match read_pending_batches(&path) {
            Ok(batches) => batches,
            Err(PendingError::Absent) => {
                self.pending_pages_present.store(false, Ordering::Release);
                return;
            }
            Err(PendingError::Corrupt) => {
                self.pending_pages_present.store(true, Ordering::Release);
                return;
            }
        };
        let before = batches.len();
        batches.retain(|batch| {
            !ids.iter()
                .any(|(b, id)| batch.browser_id == *b && batch.batch_id == *id)
        });
        if batches.len() == before {
            return;
        }
        if batches.is_empty() {
            self.remove_pending_pages_file(&path);
            return;
        }
        self.pending_pages_present.store(true, Ordering::Release);
        let _ = write_pending_batches(&path, &batches);
    }

    pub(crate) fn forget_pending_batch(&self, browser_id: &str, batch_id: &str) {
        if !self.has_pending_pages() {
            return;
        }
        let path = self.root.join(PENDING_PAGES_FILE);
        let mut batches = match read_pending_batches(&path) {
            Ok(batches) => batches,
            Err(PendingError::Absent) => {
                self.pending_pages_present.store(false, Ordering::Release);
                return;
            }
            Err(PendingError::Corrupt) => {
                self.pending_pages_present.store(true, Ordering::Release);
                return;
            }
        };
        let before = batches.len();
        batches.retain(|batch| !(batch.browser_id == browser_id && batch.batch_id == batch_id));
        if batches.len() == before {
            return;
        }
        if batches.is_empty() {
            self.remove_pending_pages_file(&path);
            return;
        }
        self.pending_pages_present.store(true, Ordering::Release);
        let _ = write_pending_batches(&path, &batches);
    }

    pub(crate) fn remember_pending_batch(&self, batch: &PendingBatch) {
        let path = self.root.join(PENDING_PAGES_FILE);
        let mut batches = match read_pending_batches(&path) {
            Ok(batches) => batches,
            Err(PendingError::Absent) => Vec::new(),
            Err(PendingError::Corrupt) => {
                self.pending_pages_present.store(true, Ordering::Release);
                return;
            }
        };
        let mut batch = batch.clone();
        batch.records = batch.records.into_iter().map(stored_record).collect();
        upsert_pending(&mut batches, batch);
        self.pending_pages_present.store(true, Ordering::Release);
        let _ = write_pending_batches(&path, &batches);
    }

    fn remember_open_dir(
        &self,
        dir: &Path,
        skip_counted: Option<&HashSet<(String, String)>>,
    ) -> io::Result<()> {
        if !dir.is_dir() {
            return Ok(());
        }
        let files: Vec<_> = batch_files(dir)?
            .into_iter()
            .filter(|(_, browser_id, batch_id)| {
                skip_counted.is_none_or(|counted| {
                    !counted.contains(&(browser_id.clone(), batch_id.clone()))
                })
            })
            .collect();
        if files.is_empty() {
            return Ok(());
        }
        let path = self.root.join(PENDING_PAGES_FILE);
        let mut batches = match read_pending_batches(&path) {
            Ok(batches) => batches,
            Err(PendingError::Absent) => Vec::new(),
            Err(PendingError::Corrupt) => {
                self.pending_pages_present.store(true, Ordering::Release);
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "pending pages file is unreadable",
                ));
            }
        };
        for (name, browser_id, batch_id) in files {
            let bytes = fs::read(dir.join(name))?;
            upsert_pending(
                &mut batches,
                PendingBatch {
                    browser_id,
                    batch_id,
                    records: records_from_jsonl(&bytes)
                        .into_iter()
                        .map(stored_record)
                        .collect(),
                },
            );
        }
        self.pending_pages_present.store(true, Ordering::Release);
        write_pending_batches(&path, &batches)
    }
}

fn commit(
    store: &mut Store,
    ih: &str,
    batch_id: &str,
    body: &[u8],
    receipt: ReceiptFile,
) -> io::Result<()> {
    let (period_id, has_dir, seq) = {
        let active = store.active.as_ref().expect("open store");
        (active.open.id.clone(), active.open.has_dir, active.next_seq)
    };
    let dir = store.open_dir(&period_id);
    if !has_dir {
        fs::create_dir_all(&dir)?;
        let open = &store.active.as_ref().unwrap().open;
        store.write_json_atomic(
            &dir.join("period.json"),
            &OpenPeriodFile {
                period_id: period_id.clone(),
                start_ms: open.start_ms,
                end_ms: open.end_ms,
            },
        )?;
        store.active.as_mut().unwrap().open.has_dir = true;
    }
    store.write_bytes_atomic(&dir.join(format!("{seq:012}-{ih}-{batch_id}.jsonl")), body)?;
    {
        let active = store.active.as_mut().unwrap();
        active.next_seq += 1;
        active.last_order += 1;
        active.tips.insert(ih.to_string(), batch_id.to_string());
        active.open.bytes += body.len() as u64;
    }
    // The batch filename is now durable. Keep its identity even if the
    // receipt write fails, exactly as startup recovery does.
    let key = (ih.to_string(), batch_id.to_string());
    let active = store.active.as_mut().unwrap();
    active.receipts.insert(key.clone(), receipt);
    active.missing_receipt = Some(key);
    if let Err(error) = store.repair_receipt() {
        let counted = store
            .active
            .as_ref()
            .map(|a| a.open.counted_batches.clone());
        store.remember_open_dir(&dir, counted.as_ref())?;
        return Err(error);
    }
    Ok(())
}

pub(crate) fn inst_hash(inst: &str) -> String {
    hex(&Sha256::digest(inst.as_bytes()))[..16].to_string()
}

const PENDING_PAGES_FILE: &str = "pending-pages.json";

/// The pending file keeps the visit identity, not the address.
fn stored_record(mut record: PendingRecord) -> PendingRecord {
    record.url = record
        .url
        .as_deref()
        .filter(|url| !url.is_empty())
        .map(source_counters::url_digest);
    record
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PendingRecord {
    pub snapshot: bool,
    pub ctx: Option<String>,
    pub url: Option<String>,
    pub at_secs: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PendingBatch {
    pub browser_id: String,
    pub batch_id: String,
    pub records: Vec<PendingRecord>,
}

#[derive(Serialize, Deserialize)]
struct PendingFile {
    v: u32,
    batches: Vec<PendingBatch>,
}

enum PendingError {
    Absent,
    Corrupt,
}

pub(crate) fn record_from_value(value: &Value) -> Option<PendingRecord> {
    let kind = value.get("t")?.as_str()?;
    let at_secs = value.get("ts").and_then(Value::as_i64).map(|ts| {
        if ts.abs() > 10_000_000_000 {
            ts / 1000
        } else {
            ts
        }
    });
    Some(PendingRecord {
        snapshot: kind == "segment_start",
        ctx: value.get("ctx").and_then(Value::as_str).map(str::to_owned),
        url: value.get("url").and_then(Value::as_str).map(str::to_owned),
        at_secs,
    })
}

fn records_from_jsonl(bytes: &[u8]) -> Vec<PendingRecord> {
    let text = String::from_utf8_lossy(bytes);
    let mut records = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if let Some(record) = record_from_value(&value) {
            records.push(record);
        }
    }
    records
}

fn read_pending_batches(path: &Path) -> Result<Vec<PendingBatch>, PendingError> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Err(PendingError::Absent),
        Err(_) => return Err(PendingError::Corrupt),
    };
    let file: PendingFile = serde_json::from_slice(&bytes).map_err(|_| PendingError::Corrupt)?;
    if file.v != 1 {
        return Err(PendingError::Corrupt);
    }
    Ok(file.batches)
}

fn write_pending_batches(path: &Path, batches: &[PendingBatch]) -> io::Result<()> {
    let bytes = serde_json::to_vec(&PendingFile {
        v: 1,
        batches: batches.to_vec(),
    })
    .map_err(io::Error::other)?;
    write_bytes_atomic(path, &bytes)
}

fn upsert_pending(batches: &mut Vec<PendingBatch>, batch: PendingBatch) {
    if let Some(existing) = batches
        .iter_mut()
        .find(|item| item.browser_id == batch.browser_id && item.batch_id == batch.batch_id)
    {
        existing.records = batch.records;
    } else {
        batches.push(batch);
    }
}

/// `(file name, inst hash, batch id)` for each committed batch in `dir`.
fn batch_files(dir: &Path) -> io::Result<Vec<(String, String, String)>> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let Some(stem) = name.strip_suffix(".jsonl") else {
            continue;
        };
        let mut parts = stem.splitn(3, '-');
        if let (Some(_seq), Some(ih), Some(batch)) = (parts.next(), parts.next(), parts.next()) {
            out.push((name.to_string(), ih.to_string(), batch.to_string()));
        }
    }
    Ok(out)
}

fn list_dirs(path: &Path) -> io::Result<Vec<PathBuf>> {
    let mut dirs = Vec::new();
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            dirs.push(entry.path());
        }
    }
    Ok(dirs)
}

fn is_payload_filename(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n == crate::PAGES_FILE || n.ends_with(".jsonl"))
}

fn dir_payload_bytes(path: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };
    entries
        .flatten()
        .map(|e| {
            let p = e.path();
            if p.is_dir() {
                dir_payload_bytes(&p)
            } else if is_payload_filename(&p) {
                e.metadata().map(|m| m.len()).unwrap_or(0)
            } else {
                0
            }
        })
        .sum()
}

/// Walk one period directory once, accumulating both payload bytes and total
/// direct-entry bytes in a single `read_dir` pass.
fn scan_period_dir(dir: &Path) -> (u64, u64) {
    let Ok(entries) = fs::read_dir(dir) else {
        return (0, 0);
    };
    let mut payload = 0u64;
    let mut total = 0u64;
    for entry in entries.flatten() {
        let path = entry.path();
        let meta = entry.metadata().ok();
        let len = meta.as_ref().map_or(0, |m| m.len());
        total = total.saturating_add(len);
        if meta.as_ref().is_some_and(|m| m.is_dir()) {
            payload = payload.saturating_add(dir_payload_bytes(&path));
        } else if is_payload_filename(&path) {
            payload = payload.saturating_add(len);
        }
    }
    (payload, total)
}

/// Walk `open/` or `outbox/` in a single pass, returning `(payload_bytes, period_bytes)`.
fn scan_spool_root(root: &Path) -> (u64, u64) {
    let Ok(entries) = fs::read_dir(root) else {
        return (0, 0);
    };
    let mut root_payload = 0u64;
    let mut periods = 0u64;
    for entry in entries.flatten() {
        let path = entry.path();
        let is_dir = entry.file_type().is_ok_and(|ft| ft.is_dir());
        if is_dir {
            let (dir_payload, dir_total) = scan_period_dir(&path);
            root_payload = root_payload.saturating_add(dir_payload);
            let metadata = dir_total.saturating_sub(dir_payload);
            periods = periods
                .saturating_add(metadata.max(PERIOD_METADATA_BYTES + TERMINAL_METADATA_BYTES));
        } else if is_payload_filename(&path) {
            root_payload =
                root_payload.saturating_add(entry.metadata().map(|m| m.len()).unwrap_or(0));
        }
    }
    (root_payload, periods)
}

fn outbox_marker(dir: &Path) -> io::Result<Option<ReceiptState>> {
    Ok(read_json::<OutboxTerminalFile>(&dir.join("terminal.json"))?.map(|marker| marker.state))
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> io::Result<Option<T>> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Write, fsync, then rename into place: the file is whole or absent.
fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension("partial");
    let result = (|| {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const T0: u64 = 1_790_000_100_000; // inside a 5-minute window

    const LATE: u64 = T0 + 9 * 86_400_000;

    fn seed_newer(s: &Store, count: u32) {
        let ih = inst_hash("inst-1");
        let active = s.active.as_ref().unwrap();
        for n in 1..=count {
            let order = active.last_order + u64::from(n);
            let r = ReceiptFile {
                period_id: "1790000100-deadbeef".into(),
                at_ms: T0,
                state: ReceiptState::Delivered,
                order: Some(order),
                previous: if n == 1 {
                    active.tips.get(&ih).cloned()
                } else {
                    Some(id(9999 + order as u32))
                },
                legacy: active.legacy.get(&ih).cloned(),
            };
            fs::write(
                s.receipt_path(&ih, &id(10000 + order as u32)),
                serde_json::to_vec(&r).unwrap(),
            )
            .unwrap();
        }
    }

    #[test]
    fn legacy_receipts_wait_for_their_own_newer_group_even_after_downgrade() {
        // Both earlier versions stored only these three fields. The dates
        // can tie on delivery and can be advanced together on discard.
        let old =
            br#"{"period_id":"1790000100-abcdef00","at_ms":1790000100000,"state":"discarded"}"#;
        let dir = tempfile::tempdir().unwrap();
        let mut s = open(dir.path(), T0);
        let ih = inst_hash("inst-1");
        let a = s.receipt_path(&ih, &id(1));
        let b = s.receipt_path(&ih, &id(2));
        let c = s.receipt_path(&ih, &id(3));
        fs::write(&a, old).unwrap();
        fs::write(&b, old).unwrap();
        s = open(dir.path(), LATE);
        s.policy.spool_bytes = 3 * RECEIPT_METADATA_BYTES;
        let page = [snapshot("c", "page")];
        assert_eq!(
            offer(&mut s, &id(4), &page, LATE),
            BatchResult::Rejected {
                reason: "queue_full"
            }
        );
        assert_eq!(fs::read(&a).unwrap(), old);
        assert!(s.tick(LATE + 300_000));
        assert!(s.status(LATE + 300_000).full);
        seed_newer(&s, 2048);
        fs::rename(&b, &c).unwrap();
        s = open(dir.path(), LATE);
        assert_eq!(fs::read(&a).unwrap(), old);
        assert_eq!(fs::read(&c).unwrap(), old);
        seed_newer(&s, 2047);
        s = open(dir.path(), LATE);
        assert!(a.exists() && c.exists());
        // Clock rollback does not reverse acceptance order.
        assert!(matches!(
            offer(&mut s, &id(4), &page, T0 - 1),
            BatchResult::Accepted { .. }
        ));
        drop(s);
        let mut s = open(dir.path(), LATE);
        assert!(!a.exists() && !c.exists());
        assert!(matches!(
            offer(&mut s, &id(4), &page, LATE),
            BatchResult::Duplicate { .. }
        ));
    }

    #[test]
    fn receipt_cutoff_shares_the_budget_and_protects_ties() {
        assert_eq!(retained_per_install(1), 2048);
        assert_eq!(retained_per_install(5), 1638);
        assert_eq!(retained_per_install(10000), 1);
        let mut history = InstallHistory {
            orders: vec![9, 8, 8, 2],
            witnesses: 0,
        };
        assert_eq!(history.cutoff(2), Some(8));
        assert_eq!(history.cutoff(5), None);
    }

    #[test]
    fn failed_purge_after_rename_protects_evidence_until_clean_restart() {
        let d = tempfile::tempdir().unwrap();
        let mut s = open(d.path(), T0);
        let page = [snapshot("c", "a")];
        offer(&mut s, &id(1), &page, T0);
        assert!(s.finalize_now(T0 + 1));
        seed_newer(&s, 2048);
        s = open(d.path(), LATE);
        let entry = s.outbox().pop().unwrap();
        assert!(s.reserve(&entry));
        let path = s.receipt_path(&inst_hash("inst-1"), &id(1));
        assert!(path.exists());
        s.fail_purge = true;
        s.delivered(&entry, LATE).unwrap();
        assert!(!entry.dir.exists());
        assert!(!list_dirs(&d.path().join("retired")).unwrap().is_empty());
        assert!(path.exists());
        assert!(matches!(
            offer(&mut s, &id(1), &page, LATE),
            BatchResult::Duplicate { .. }
        ));
        s = open(d.path(), LATE);
        assert!(!path.exists());
        assert!(s.outbox().is_empty());
    }

    #[test]
    fn volatile_receipt_cannot_displace_a_durable_one() {
        let d = tempfile::tempdir().unwrap();
        let mut s = open(d.path(), T0);
        let page = [snapshot("c", "page")];
        offer(&mut s, &id(1), &page, T0);
        s.finalize_now(T0 + 1);
        seed_newer(&s, 2047);
        s = open(d.path(), LATE);
        let entry = s.outbox().pop().unwrap();
        let ih = inst_hash("inst-1");
        let path = s.receipt_path(&ih, &id(1));
        let block = s.receipt_path(&ih, &id(2)).with_extension("partial");
        fs::create_dir(&block).unwrap();
        assert!(matches!(
            offer(&mut s, &id(2), &page, LATE),
            BatchResult::Rejected {
                reason: "resource_exhausted"
            }
        ));
        s.delivered(&entry, LATE).unwrap();
        assert!(path.exists());
        fs::remove_dir(block).unwrap();
        assert!(matches!(
            offer(&mut s, &id(2), &page, LATE),
            BatchResult::Duplicate { .. }
        ));
        s.prune_receipts(LATE);
        assert!(!path.exists());
    }

    #[test]
    fn terminal_cleanup_needs_both_copies_gone_and_a_successful_unlink() {
        let d = tempfile::tempdir().unwrap();
        let mut s = open(d.path(), T0);
        let page = [snapshot("c", "a")];
        offer(&mut s, &id(1), &page, T0);
        s.finalize_now(T0 + 1);
        seed_newer(&s, 2048);
        s = open(d.path(), LATE);
        let entry = s.outbox().pop().unwrap();
        let path = s.receipt_path(&inst_hash("inst-1"), &id(1));
        let open_copy = s.open_dir(&entry.period_id);
        fs::create_dir(&open_copy).unwrap();
        fs::write(
            open_copy.join("period.json"),
            json!({"period_id":entry.period_id,"start_ms":entry.start_secs*1000,"end_ms":T0+1})
                .to_string(),
        )
        .unwrap();
        fs::write(open_copy.join("000000000000-copy-batch.jsonl"), b"page").unwrap();
        s.fail_next_payload_removes(1);
        assert!(s.delivered(&entry, LATE).is_err());
        s.prune_receipts(LATE);
        assert!(path.exists());
        s.remove_payload_dir(&entry.dir).unwrap();
        s.prune_receipts(LATE);
        assert!(path.exists());
        s.remove_payload_dir(&open_copy).unwrap();
        let outbox = d.path().join("outbox");
        fs::remove_dir(&outbox).unwrap();
        fs::write(&outbox, b"blocked").unwrap();
        s.prune_receipts(LATE);
        assert!(path.exists());
        fs::remove_file(&outbox).unwrap();
        fs::create_dir(outbox).unwrap();
        let charge = s.spool_bytes();
        let saved = d.path().join("receipt");
        fs::rename(&path, &saved).unwrap();
        fs::create_dir(&path).unwrap();
        assert_eq!(s.discard_refused(None, LATE), Removal::Nothing);
        assert_eq!(s.spool_bytes(), charge);
        assert!(matches!(
            offer(&mut s, &id(1), &page, LATE),
            BatchResult::Duplicate { .. }
        ));
        fs::remove_dir(&path).unwrap();
        fs::rename(saved, &path).unwrap();
        assert_eq!(s.discard_refused(None, LATE), Removal::Nothing);
        assert_eq!(s.spool_bytes(), charge - RECEIPT_METADATA_BYTES);
        assert!(!path.exists());
    }

    #[test]
    fn full_store_reclaims_only_proven_older_receipts() {
        let dir = tempfile::tempdir().unwrap();
        let s = open(dir.path(), T0);
        let ih = inst_hash("inst-1");
        let quiet = s.receipt_path(&inst_hash("inst-2"), &id(1));
        fs::write(
            &quiet,
            json!({"period_id":"1790000100-aabbccdd","state":"delivered","at_ms":T0,"order":1})
                .to_string(),
        )
        .unwrap();
        for n in 1..=2056 {
            let path = s.receipt_path(&ih, &id(n));
            fs::write(
                path,
                json!({"period_id":"1790000100-deadbeef","state":"discarded","at_ms":T0,"order":n,"previous":id(n-1)})
                    .to_string(),
            )
            .unwrap();
        }
        drop(s);
        let now = T0 + ACCEPTED_RETENTION_MS_MIN;
        let policy = Policy {
            spool_bytes: 2057 * RECEIPT_METADATA_BYTES,
            ..Policy::default()
        };
        let mut s = Store::open(dir.path(), policy.clone(), namer(), now);
        let page = [snapshot("c", "next")];
        assert_eq!(
            offer(&mut s, &id(2057), &page, now),
            BatchResult::Rejected {
                reason: "queue_full"
            }
        );
        assert!(s.status(now).full);
        assert!(matches!(
            offer(&mut s, &id(2057), &page, now + 1),
            BatchResult::Accepted { .. }
        ));
        assert!(!s.status(now + 1).full);
        assert!(matches!(
            offer(&mut s, &id(2057), &page, now + 1),
            BatchResult::Duplicate { .. }
        ));
        assert!(!s.receipt_path(&ih, &id(8)).exists());
        assert!(s.receipt_path(&ih, &id(9)).exists());
        drop(s);
        let mut s = Store::open(dir.path(), policy, namer(), LATE);
        assert!(!s.receipt_path(&ih, &id(9)).exists());
        assert!(quiet.exists());
        assert!(matches!(
            offer(&mut s, &id(2056), &page, LATE),
            BatchResult::Duplicate { .. }
        ));
    }

    #[test]
    fn another_install_cannot_supply_the_delta_baseline() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = open(dir.path(), T0);
        let block = store
            .receipt_path(&inst_hash("inst-1"), &id(1))
            .with_extension("partial");
        fs::create_dir(&block).unwrap();
        assert!(matches!(
            offer(&mut store, &id(1), &[snapshot("c", "hi")], T0),
            BatchResult::Rejected {
                reason: "resource_exhausted"
            }
        ));
        fs::remove_dir(block).unwrap();
        let result = store.offer(
            &BatchInput {
                generation: "connection-generation",
                inst: "inst-2",
                batch_id: &id(2),
                queued_at_ms: T0,
                records: &[delta("c", "new")],
            },
            T0,
        );
        assert!(
            matches!(
                result,
                BatchResult::Rejected {
                    reason: "snapshot_required"
                }
            ),
            "{result:?}"
        );
    }

    #[test]
    fn receipt_retry_keeps_one_original_batch_and_its_context() {
        let d = tempfile::tempdir().unwrap();
        let mut store = open(d.path(), T0);
        let block = store
            .receipt_path(&inst_hash("inst-1"), &id(1))
            .with_extension("partial");
        fs::create_dir(&block).unwrap();
        let batch = [snapshot("c", "distinct")];
        assert!(matches!(
            offer(&mut store, &id(1), &batch, T0),
            BatchResult::Rejected {
                reason: "resource_exhausted"
            }
        ));
        fs::remove_dir(block).unwrap();
        assert!(matches!(
            offer(
                &mut store,
                &id(1),
                &[snapshot("other", "replacement")],
                T0 + 1
            ),
            BatchResult::Duplicate { .. }
        ));
        assert!(matches!(
            offer(
                &mut store,
                &id(2),
                &[delta("other", "wrong context")],
                T0 + 1
            ),
            BatchResult::Rejected {
                reason: "snapshot_required"
            }
        ));
        assert!(matches!(
            offer(&mut store, &id(2), &[delta("c", "change")], T0 + 1),
            BatchResult::Accepted { .. }
        ));
        assert!(matches!(
            offer(&mut store, &id(2), &[snapshot("c", "replacement")], T0 + 1),
            BatchResult::Duplicate { .. }
        ));
        assert!(store.finalize_now(T0 + 2));
        let n = fs::read_to_string(store.outbox()[0].pages_path())
            .unwrap()
            .matches("distinct")
            .count();
        assert_eq!(n, 1);
        assert!(!all_text(d.path()).contains("replacement"));
        drop(store);
        let mut store = open(d.path(), T0 + 3);
        assert!(matches!(
            offer(&mut store, &id(1), &batch, T0 + 3),
            BatchResult::Duplicate { .. }
        ));
        let period = store.outbox()[0].period_id.clone();
        assert_eq!(
            store.discard_refused(Some(&period), T0 + 4),
            Removal::Removed
        );
        assert!(matches!(
            offer(&mut store, &id(2), &batch, T0 + 4),
            BatchResult::Duplicate { .. }
        ));
    }
    #[test]
    fn a_period_stranded_by_rollover_is_held_and_offered_after_restart() {
        let d = tempfile::tempdir().unwrap();
        let mut store = open(d.path(), T0);
        assert!(matches!(
            offer(&mut store, &id(1), &[snapshot("c", "oldpage")], T0),
            BatchResult::Accepted { .. }
        ));
        let block = d.path().join("pending-pages.partial");
        fs::create_dir(&block).unwrap();
        assert_eq!(store.tick_detail(T0 + 300_001), (true, false));
        assert!(store.status(T0 + 300_001).waiting);
        assert!(store.status(T0 + 300_001).failed);
        fs::remove_dir(block).unwrap();
        assert!(matches!(
            offer(
                &mut store,
                &id(2),
                &[snapshot("b", "nextpage")],
                T0 + 300_002
            ),
            BatchResult::Accepted { .. }
        ));
        assert_eq!(store.status(T0 + 300_003).held_periods, 2);
        assert_eq!(store.discard_refused(None, T0 + 300_004), Removal::Nothing);
        drop(store);
        let next = open(d.path(), T0 + 400_000);
        assert_eq!(next.outbox().len(), 2);
        let sent = all_text(&d.path().join("outbox"));
        assert!(sent.contains("oldpage") && sent.contains("nextpage"));
    }
    #[test]
    fn discard_retries_an_unreadable_period() {
        for mode in ["listing", "metadata"] {
            let d = tempfile::tempdir().unwrap();
            let mut store = open(d.path(), T0);
            let batch = [snapshot("c", "keep out")];
            offer(&mut store, &id(1), &batch, T0);
            assert!(store.finalize_now(T0 + 1));
            let entry = store.outbox().pop().unwrap();
            let path = if mode == "metadata" {
                entry.dir.join("period.json")
            } else {
                d.path().join("outbox")
            };
            let saved = d.path().join("saved");
            fs::rename(&path, &saved).unwrap();
            fs::write(&path, b"unreadable").unwrap();
            let refused = Some(entry.period_id.as_str());
            assert_eq!(store.discard_refused(refused, T0 + 2), Removal::Unfinished);
            assert!(store.status(T0 + 2).failed && store.status(T0 + 2).waiting);
            fs::remove_file(&path).unwrap();
            fs::rename(saved, path).unwrap();
            assert_eq!(store.discard_refused(refused, T0 + 3), Removal::Removed);
            drop(store);
            let mut store = open(d.path(), T0 + 4);
            assert!(!store.status(T0 + 4).waiting);
            assert!(store.outbox().is_empty());
            assert!(matches!(
                offer(&mut store, &id(1), &batch, T0 + 4),
                BatchResult::Duplicate { .. }
            ));
        }
    }

    #[test]
    fn wrong_outbox_identity_cannot_remove_another_period() {
        let d = tempfile::tempdir().unwrap();
        let mut store = open(d.path(), T0);
        offer(&mut store, &id(1), &[snapshot("c", "first")], T0);
        store.finalize_now(T0 + 1);
        let entry = store.outbox().pop().unwrap();
        offer(&mut store, &id(2), &[snapshot("d", "other")], T0 + 2);
        let active = store.period_id().unwrap().to_owned();
        let period = entry.period_id.clone();
        let mut meta = store.outbox_metadata(&entry.dir).unwrap();
        for wrong in [&active, "../receipts"] {
            meta.period_id = wrong.to_string();
            fs::write(
                entry.dir.join("period.json"),
                serde_json::to_vec(&meta).unwrap(),
            )
            .unwrap();
            assert!(store.delivered(&entry, T0 + 300_000).is_err());
            for refused in [&period, &active] {
                assert_eq!(
                    store.discard_refused(Some(refused), T0 + 3),
                    Removal::Unfinished
                );
            }
            assert!(!entry.dir.join("terminal.json").exists());
            assert!(store.outbox().is_empty());
            assert!(all_text(&store.open_dir(&active)).contains("other"));
            assert!(store.receipt_path(&inst_hash("inst-1"), &id(2)).is_file());
        }
    }

    #[test]
    fn legacy_interrupted_terminal_cleanup_preserves_unrelated_periods() {
        for terminal in [ReceiptState::Discarded, ReceiptState::Delivered] {
            for missing in ["period.json", "terminal.json"] {
                let d = tempfile::tempdir().unwrap();
                let mut store = open(d.path(), T0);
                offer(&mut store, &id(1), &[snapshot("c", "ended")], T0);
                store.finalize_now(T0 + 1);
                let entry = store.outbox().pop().unwrap();
                store.write_outbox_terminal(&entry.dir, terminal).unwrap();
                store
                    .mark_period(&entry.period_id, terminal, T0 + 2)
                    .unwrap();
                offer(&mut store, &id(2), &[snapshot("d", "healthy")], T0 + 3);
                store.finalize_now(T0 + 4);
                fs::remove_file(entry.dir.join(missing)).unwrap();
                drop(store);
                let store = open(d.path(), T0 + 5);
                assert!(!store.status(T0 + 5).failed);
                assert!(!entry.dir.exists());
                assert_eq!(store.outbox().len(), 1);
                assert!(fs::read_to_string(store.outbox()[0].pages_path())
                    .unwrap()
                    .contains("healthy"));
            }
        }
    }

    #[test]
    fn interrupted_terminal_purge_is_outside_the_send_queue() {
        let d = tempfile::tempdir().unwrap();
        let mut store = open(d.path(), T0);
        offer(&mut store, &id(1), &[snapshot("c", "retired")], T0);
        store.finalize_now(T0 + 1);
        let entry = store.outbox().pop().unwrap();
        store
            .write_outbox_terminal(&entry.dir, ReceiptState::Discarded)
            .unwrap();
        store
            .mark_period(&entry.period_id, ReceiptState::Discarded, T0 + 2)
            .unwrap();
        let retired = d.path().join("retired/interrupted");
        fs::rename(entry.dir, &retired).unwrap();
        fs::remove_file(retired.join("terminal.json")).unwrap();
        fs::remove_file(retired.join("period.json")).unwrap();
        offer(&mut store, &id(2), &[snapshot("d", "healthy")], T0 + 3);
        drop(store);
        let store = open(d.path(), T0 + 4);
        assert!(!retired.exists());
        assert_eq!(store.outbox().len(), 1);
        assert!(fs::read_to_string(store.outbox()[0].pages_path())
            .unwrap()
            .contains("healthy"));
    }

    #[test]
    fn failed_open_cleanup_never_reopens_a_reserved_period() {
        let d = tempfile::tempdir().unwrap();
        let mut store = open(d.path(), T0);
        offer(&mut store, &id(1), &[snapshot("c", "reserved")], T0);
        store.fail_next_payload_removes(1);
        assert!(store.finalize_now(T0 + 1));
        let entry = store.outbox().pop().unwrap();
        assert!(store.reserve(&entry));
        assert!(!store.status(T0 + 1).waiting);
        assert_eq!(
            store.discard_refused(Some(&entry.period_id), T0 + 2),
            Removal::Unfinished
        );
        assert!(!entry.dir.join("terminal.json").exists());
        assert_ne!(store.period_id(), Some(entry.period_id.as_str()));
        store.delivered(&entry, T0 + 300_000).unwrap();
        drop(store);
        assert!(open(d.path(), T0 + 4).outbox().is_empty());
    }

    fn namer() -> Namer {
        Box::new(|start, len| (format!("d{start}"), format!("s{start}_{len}")))
    }

    fn open(dir: &Path, now: u64) -> Store {
        Store::open(dir, Policy::default(), namer(), now)
    }

    fn snapshot(ctx: &str, text: &str) -> Value {
        json!({"t": "segment_start", "ts": 1, "ctx": ctx, "site": "example.com", "blocks": [{"id": "b1", "text": text}]})
    }

    fn delta(ctx: &str, text: &str) -> Value {
        json!({"t": "delta", "ts": 2, "ctx": ctx, "site": "example.com", "op": "add", "block": {"id": "b2", "text": text}})
    }

    #[test]
    fn an_open_page_is_recorded_before_its_period_is_finalized() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = open(dir.path(), T0);
        let record = json!({
            "t": "segment_start",
            "ts": 1_700_000_000_000i64,
            "ctx": "tab-1",
            "url": "https://example.com/a",
            "blocks": [{"id": "b1", "text": "hi"}]
        });
        let result = offer(&mut store, &id(1), &[record], T0);
        assert!(matches!(result, BatchResult::Accepted { .. }));
        drop(store);

        let store = open(dir.path(), T0 + 1);
        let pending_bytes = fs::read(dir.path().join("pending-pages.json")).expect("pending pages");
        let address = b"https://example.com/a";
        assert!(!pending_bytes
            .windows(address.len())
            .any(|window| window == address));
        let pending: Value = serde_json::from_slice(&pending_bytes).unwrap();
        let batches = pending["batches"].as_array().unwrap();
        assert_eq!(batches.len(), 1);
        assert_eq!(
            batches[0]["records"][0]["url"],
            source_counters::url_digest("https://example.com/a")
        );
        assert_eq!(batches[0]["records"][0]["snapshot"], true);
        assert!(batches[0]["browser_id"].as_str().unwrap().len() == 16);
        drop(store);

        let _store = open(dir.path(), T0 + 2);
        let again: Value = serde_json::from_slice(
            &fs::read(dir.path().join("pending-pages.json")).expect("pending pages"),
        )
        .unwrap();
        assert_eq!(again["batches"].as_array().unwrap().len(), 1);
    }

    fn offer(store: &mut Store, batch_id: &str, records: &[Value], now: u64) -> BatchResult {
        let generation = "connection-generation".to_string();
        store.offer(
            &BatchInput {
                generation: &generation,
                inst: "inst-1",
                batch_id,
                queued_at_ms: now,
                records,
            },
            now,
        )
    }

    fn id(n: u32) -> String {
        format!("{n:032x}")
    }

    fn all_text(root: &Path) -> String {
        let mut out = String::new();
        fn walk(p: &Path, out: &mut String) {
            for e in fs::read_dir(p).unwrap().flatten() {
                let path = e.path();
                if path.is_dir() {
                    walk(&path, out);
                } else {
                    out.push_str(&String::from_utf8_lossy(&fs::read(&path).unwrap()));
                }
            }
        }
        walk(root, &mut out);
        out
    }

    #[test]
    fn intake_bound_includes_first_period_metadata() {
        fn all_file_bytes(root: &Path) -> u64 {
            fs::read_dir(root)
                .unwrap()
                .map(|entry| {
                    let entry = entry.unwrap();
                    if entry.path().is_dir() {
                        all_file_bytes(&entry.path())
                    } else {
                        entry.metadata().unwrap().len()
                    }
                })
                .sum()
        }
        let dir = tempfile::tempdir().unwrap();
        let mut store = open(dir.path(), T0);
        let record = snapshot("c1", "small");
        let mut body = String::new();
        canonical_stringify(&record, &mut body).unwrap();
        body.push('\n');
        let receipt = ReceiptFile {
            period_id: store.period_id().unwrap().to_owned(),
            at_ms: T0,
            state: ReceiptState::Pending,
            order: Some(1),
            previous: None,
            legacy: None,
        };
        store.policy.spool_bytes =
            body.len() as u64 + serde_json::to_vec(&receipt).unwrap().len() as u64 + 1;
        let _ = offer(&mut store, &id(201), &[record], T0);
        assert!(all_file_bytes(dir.path()) <= store.policy.spool_bytes);
    }

    #[test]
    fn intake_reserves_the_finalized_copy_before_acceptance() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = open(dir.path(), T0);
        let record = snapshot("c1", &"x".repeat(1024));
        let mut body = String::new();
        canonical_stringify(&record, &mut body).unwrap();
        body.push('\n');
        let metadata = PERIOD_METADATA_BYTES + TERMINAL_METADATA_BYTES + RECEIPT_METADATA_BYTES;
        store.policy.spool_bytes = metadata + 2 * body.len() as u64 - 1;
        assert!(matches!(
            offer(&mut store, &id(202), std::slice::from_ref(&record), T0),
            BatchResult::Rejected {
                reason: "queue_full"
            }
        ));
        store.policy.spool_bytes += 1;
        assert!(matches!(
            offer(&mut store, &id(202), &[record], T0),
            BatchResult::Accepted { .. }
        ));
        assert_eq!(store.spool_bytes(), store.policy.spool_bytes);
        assert!(store.finalize_now(T0 + 1));
        assert!(store.spool_bytes() <= store.policy.spool_bytes);
    }

    #[test]
    fn accepted_batches_dedup_with_their_original_period() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = open(dir.path(), T0);
        let first = offer(&mut s, &id(1), &[snapshot("c1", "hello")], T0);
        let BatchResult::Accepted { period_id } = first else {
            panic!("{first:?}")
        };
        assert_eq!(
            offer(&mut s, &id(1), &[snapshot("c1", "hello")], T0 + 1000),
            BatchResult::Duplicate { period_id }
        );
    }

    #[test]
    fn a_delta_needs_its_context_snapshot_in_the_same_period() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = open(dir.path(), T0);
        assert_eq!(
            offer(&mut s, &id(1), &[delta("c1", "x")], T0),
            BatchResult::Rejected {
                reason: "snapshot_required"
            }
        );
        assert!(matches!(
            offer(&mut s, &id(2), &[snapshot("c1", "a")], T0),
            BatchResult::Accepted { .. }
        ));
        assert!(matches!(
            offer(&mut s, &id(3), &[delta("c1", "b")], T0),
            BatchResult::Accepted { .. }
        ));
        // A new period needs a new snapshot.
        assert!(s.tick(T0 + 300_000));
        assert_eq!(
            offer(&mut s, &id(4), &[delta("c1", "c")], T0 + 300_001),
            BatchResult::Rejected {
                reason: "snapshot_required"
            }
        );
    }

    #[test]
    fn old_batches_are_admitted_but_future_skew_is_retryable() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = open(dir.path(), T0);
        let old = s.offer(
            &BatchInput {
                generation: "old-generation",
                inst: "i",
                batch_id: &id(1),
                queued_at_ms: T0 - 600_001,
                records: &[snapshot("c", "old")],
            },
            T0,
        );
        assert!(matches!(old, BatchResult::Accepted { .. }));
        let future = s.offer(
            &BatchInput {
                generation: "other-generation",
                inst: "i",
                batch_id: &id(2),
                queued_at_ms: T0 + 61_000,
                records: &[snapshot("c", "future")],
            },
            T0,
        );
        assert_eq!(
            future,
            BatchResult::Rejected {
                reason: "age_policy"
            }
        );
        assert_eq!(BatchResult::class("age_policy"), "retryable");
        assert_eq!(BatchResult::class("stale_generation"), "retryable");
        assert_eq!(BatchResult::class("expired_unaccepted"), "retryable");
    }

    #[test]
    fn a_full_spool_refuses_with_queue_full_until_delivery_frees_room() {
        let dir = tempfile::tempdir().unwrap();
        let policy = Policy {
            // Room for one payload plus both receipts after delivery.
            spool_bytes: 2300,
            ..Policy::default()
        };
        let mut s = Store::open(dir.path(), policy, namer(), T0);
        let big = "x".repeat(150);
        assert!(matches!(
            offer(&mut s, &id(1), &[snapshot("c1", &big)], T0),
            BatchResult::Accepted { .. }
        ));
        assert_eq!(
            offer(&mut s, &id(2), &[snapshot("c2", &big)], T0),
            BatchResult::Rejected {
                reason: "queue_full"
            }
        );
        assert!(s.status(T0).full);
        s.tick(T0 + 300_000);
        let entry = s.outbox().pop().unwrap();
        s.delivered(&entry, T0 + 300_000).unwrap();
        let st = s.status(T0 + 300_000);
        assert!(!st.full);
        assert_eq!(st.held_bytes, 0);
        assert!(matches!(
            offer(&mut s, &id(2), &[snapshot("c2", &big)], T0 + 300_000),
            BatchResult::Accepted { .. }
        ));
    }

    #[test]
    fn the_clock_finalizes_one_jsonl_per_period_named_from_the_window() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = open(dir.path(), T0);
        offer(&mut s, &id(1), &[snapshot("c1", "alpha")], T0);
        offer(&mut s, &id(2), &[delta("c1", "beta")], T0 + 5);
        let before = s.period_id().unwrap().to_string();
        assert!(!s.tick(T0 + 10));
        assert!(s.tick(T0 + 300_000));
        assert_ne!(s.period_id().unwrap(), before);
        let out = s.outbox();
        assert_eq!(out.len(), 1);
        let window = (T0 - T0 % 300_000) / 1000;
        assert_eq!(out[0].day, format!("d{window}"));
        assert_eq!(out[0].segment, format!("s{window}_300"));
        let body = fs::read_to_string(out[0].pages_path()).unwrap();
        let lines: Vec<&str> = body.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("alpha") && lines[1].contains("beta"));
        assert_eq!(out[0].size, body.len() as u64);
    }

    #[test]
    fn the_file_cap_rotates_the_period_early() {
        let dir = tempfile::tempdir().unwrap();
        let policy = Policy {
            file_max: 200,
            ..Policy::default()
        };
        let mut s = Store::open(dir.path(), policy, namer(), T0);
        let text = "y".repeat(100);
        let BatchResult::Accepted { period_id: p1 } =
            offer(&mut s, &id(1), &[snapshot("c1", &text)], T0)
        else {
            panic!()
        };
        let BatchResult::Accepted { period_id: p2 } =
            offer(&mut s, &id(2), &[snapshot("c2", &text)], T0 + 2000)
        else {
            panic!()
        };
        assert_ne!(p1, p2);
        assert_eq!(s.outbox().len(), 1);
    }

    #[test]
    fn a_restart_finalizes_the_open_period_and_keeps_its_receipts() {
        let dir = tempfile::tempdir().unwrap();
        let p1 = {
            let mut s = open(dir.path(), T0);
            let BatchResult::Accepted { period_id } =
                offer(&mut s, &id(1), &[snapshot("c1", "kept")], T0)
            else {
                panic!()
            };
            period_id
        };
        let mut s = open(dir.path(), T0 + 1000);
        assert_eq!(s.outbox().len(), 1);
        assert_eq!(
            offer(&mut s, &id(1), &[snapshot("c1", "kept")], T0 + 2000),
            BatchResult::Duplicate { period_id: p1 }
        );
    }

    #[test]
    fn a_lost_receipt_is_repaired_from_the_batch_file() {
        let dir = tempfile::tempdir().unwrap();
        {
            let mut s = open(dir.path(), T0);
            offer(&mut s, &id(7), &[snapshot("c1", "kept")], T0);
        }
        let receipts = dir.path().join("receipts");
        for e in fs::read_dir(&receipts).unwrap() {
            fs::remove_file(e.unwrap().path()).unwrap();
        }
        let mut s = open(dir.path(), T0 + 1000);
        assert!(matches!(
            offer(&mut s, &id(7), &[snapshot("c1", "kept")], T0 + 1000),
            BatchResult::Duplicate { .. }
        ));
    }

    #[test]
    fn open_removes_legacy_layout_and_does_not_count_its_bytes() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("gen/g1")).unwrap();
        fs::write(dir.path().join("gen/g1/pages"), b"legacy marker").unwrap();
        fs::create_dir_all(dir.path().join("retired/g0")).unwrap();
        fs::write(dir.path().join("retired/g0/pages"), b"retired marker").unwrap();
        fs::write(
            dir.path().join("active.json"),
            b"not json and must not be read",
        )
        .unwrap();
        let s = open(dir.path(), T0);
        assert!(!dir.path().join("gen").exists());
        assert!(!dir.path().join("retired").exists());
        assert!(!dir.path().join("active.json").exists());
        assert_eq!(s.spool_bytes(), 0);
        assert!(!all_text(dir.path()).contains("legacy marker"));
    }

    #[test]
    fn discarded_and_delivered_replays_stay_duplicates_after_restart() {
        for terminal in [ReceiptState::Discarded, ReceiptState::Delivered] {
            let dir = tempfile::tempdir().unwrap();
            {
                let mut s = open(dir.path(), T0);
                offer(&mut s, &id(11), &[snapshot("c", "terminal")], T0);
                s.tick(T0 + 300_000);
                let entry = s.outbox().pop().unwrap();
                if terminal == ReceiptState::Discarded {
                    assert_eq!(
                        s.discard_refused(Some(&entry.period_id), T0 + 300_000),
                        Removal::Removed
                    );
                } else {
                    s.delivered(&entry, T0 + 300_000).unwrap();
                }
            }
            let mut s = open(dir.path(), T0 + 3_700_000);
            let replay = s.offer(
                &BatchInput {
                    generation: "a different generation",
                    inst: "inst-1",
                    batch_id: &id(11),
                    queued_at_ms: T0 + 3_700_000,
                    records: &[snapshot("c", "new payload")],
                },
                T0 + 3_700_000,
            );
            assert!(matches!(replay, BatchResult::Duplicate { .. }));
            assert!(s.outbox().is_empty());
            assert!(!all_text(dir.path()).contains("new payload"));
        }
    }

    #[test]
    fn discard_and_delivery_tombstones_finish_after_restart() {
        for delivered in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            {
                let mut s = open(dir.path(), T0);
                offer(&mut s, &id(12), &[snapshot("c", "interrupt marker")], T0);
                s.tick(T0 + 300_000);
                let entry = s.outbox().pop().unwrap();
                s.stop_after_durable_writes(1);
                if delivered {
                    assert!(s.delivered(&entry, T0 + 300_000).is_err());
                } else {
                    assert_eq!(
                        s.discard_refused(Some(&entry.period_id), T0 + 300_000),
                        Removal::Unfinished
                    );
                }
            }
            let s = open(dir.path(), T0 + 300_001);
            assert!(s.outbox().is_empty());
            assert!(!all_text(dir.path()).contains("interrupt marker"));
            let receipt: ReceiptFile = read_json(
                &fs::read_dir(dir.path().join("receipts"))
                    .unwrap()
                    .next()
                    .unwrap()
                    .unwrap()
                    .path(),
            )
            .unwrap()
            .unwrap();
            assert_eq!(
                receipt.state,
                if delivered {
                    ReceiptState::Delivered
                } else {
                    ReceiptState::Discarded
                }
            );
        }
    }

    #[test]
    fn terminal_marker_recovery_removes_a_leftover_open_copy() {
        for delivered in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let batch_id = id(34);
            let receipt_path = dir
                .path()
                .join("receipts")
                .join(format!("{}-{batch_id}.json", inst_hash("inst-1")));
            {
                let mut s = open(dir.path(), T0);
                let BatchResult::Accepted { period_id } =
                    offer(&mut s, &batch_id, &[snapshot("c", "leftover payload")], T0)
                else {
                    panic!()
                };
                let open_dir = s.open_dir(&period_id);
                s.fail_next_payload_removes(1);
                assert!(s.tick(T0 + 300_000));
                let entry = s.outbox().pop().unwrap();
                assert!(open_dir.is_dir());
                assert!(entry.dir.is_dir());
                assert_eq!(
                    read_json::<ReceiptFile>(&receipt_path)
                        .unwrap()
                        .unwrap()
                        .state,
                    ReceiptState::Pending
                );

                s.stop_after_durable_writes(1);
                if delivered {
                    assert!(s.delivered(&entry, T0 + 300_000).is_err());
                } else {
                    assert_eq!(
                        s.discard_refused(Some(&entry.period_id), T0 + 300_000),
                        Removal::Unfinished
                    );
                }
                assert!(entry.dir.join("terminal.json").is_file());
                assert!(open_dir.is_dir());
                assert_eq!(
                    read_json::<ReceiptFile>(&receipt_path)
                        .unwrap()
                        .unwrap()
                        .state,
                    ReceiptState::Pending
                );
            }

            let mut s = open(dir.path(), T0 + 300_001);
            assert!(s.outbox().is_empty());
            assert!(!all_text(&dir.path().join("open")).contains("leftover payload"));
            assert!(!all_text(&dir.path().join("outbox")).contains("leftover payload"));
            let receipt = read_json::<ReceiptFile>(&receipt_path).unwrap().unwrap();
            assert_eq!(
                receipt.state,
                if delivered {
                    ReceiptState::Delivered
                } else {
                    ReceiptState::Discarded
                }
            );

            let bytes_before_replay = s.spool_bytes();
            assert_eq!(
                s.offer(
                    &BatchInput {
                        generation: "a different generation",
                        inst: "inst-1",
                        batch_id: &batch_id,
                        queued_at_ms: T0 + 3_700_000,
                        records: &[snapshot("c", "replacement payload")],
                    },
                    T0 + 3_700_000,
                ),
                BatchResult::Duplicate {
                    period_id: receipt.period_id
                }
            );
            assert_eq!(s.spool_bytes(), bytes_before_replay);
            assert!(s.outbox().is_empty());
            assert!(!all_text(&dir.path().join("open")).contains("replacement payload"));
            assert!(!all_text(&dir.path().join("outbox")).contains("replacement payload"));
        }
    }

    #[test]
    fn period_metadata_without_a_batch_is_not_offered() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = open(dir.path(), T0);
        let id = s.period_id().unwrap().to_string();
        let dirpath = s.open_dir(&id);
        fs::create_dir_all(&dirpath).unwrap();
        s.write_json_atomic(
            &dirpath.join("period.json"),
            &OpenPeriodFile {
                period_id: id,
                start_ms: T0,
                end_ms: T0 + 300_000,
            },
        )
        .unwrap();
        drop(s);
        s = open(dir.path(), T0 + 1);
        assert!(s.outbox().is_empty());
        assert!(!s.status(T0 + 1).waiting);
    }

    #[test]
    fn discard_removes_only_the_refused_period() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = open(dir.path(), T0);
        offer(&mut s, &id(13), &[snapshot("c", "refused payload")], T0);
        s.tick(T0 + 300_000);
        offer(
            &mut s,
            &id(14),
            &[snapshot("c", "waiting payload")],
            T0 + 300_000,
        );
        s.tick(T0 + 600_000);
        let open_id = s.period_id().unwrap().to_string();
        offer(
            &mut s,
            &id(15),
            &[snapshot("open", "open payload")],
            T0 + 600_000,
        );
        let [refused, waiting] = s.outbox().try_into().unwrap();
        let kept = fs::read(waiting.pages_path()).unwrap();
        let open_kept = all_text(&s.open_dir(&open_id));

        // Neither the period being filled nor one that is gone is ever removed.
        for other in [open_id.as_str(), "not-a-period"] {
            assert_eq!(
                s.discard_refused(Some(other), T0 + 600_001),
                Removal::Nothing
            );
        }
        assert_eq!(s.outbox().len(), 2);
        assert_eq!(
            s.discard_refused(Some(&refused.period_id), T0 + 600_001),
            Removal::Removed
        );
        assert_eq!(
            s.discard_refused(Some(&refused.period_id), T0 + 600_001),
            Removal::Nothing
        );

        assert!(!all_text(dir.path()).contains("refused payload"));
        assert_eq!(s.outbox(), vec![waiting.clone()]);
        assert_eq!(fs::read(waiting.pages_path()).unwrap(), kept);
        assert_eq!(all_text(&s.open_dir(&open_id)), open_kept);
        assert_eq!(s.period_id(), Some(open_id.as_str()));
        assert!(matches!(
            offer(
                &mut s,
                &id(16),
                &[delta("open", "still continues")],
                T0 + 600_002
            ),
            BatchResult::Accepted { .. }
        ));
    }

    #[test]
    fn an_unfinished_discard_is_finished_beside_a_later_refusal() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = open(dir.path(), T0);
        offer(&mut s, &id(1), &[snapshot("c", "first payload")], T0);
        s.tick(T0 + 300_000);
        offer(
            &mut s,
            &id(2),
            &[snapshot("c", "second payload")],
            T0 + 300_000,
        );
        s.tick(T0 + 600_000);
        let [first, second] = s.outbox().try_into().unwrap();

        s.fail_next_payload_removes(1);
        assert_eq!(
            s.discard_refused(Some(&first.period_id), T0 + 600_001),
            Removal::Unfinished
        );
        assert!(s.status(T0 + 600_001).discard_unfinished);
        assert!(!s.reserve(&first));
        assert_eq!(s.outbox(), vec![second.clone()]);

        // The second cannot be removed while it is being sent.
        assert!(s.reserve(&second));
        assert_eq!(
            s.discard_refused(Some(&second.period_id), T0 + 600_003),
            Removal::Unfinished
        );
        assert!(!s.status(T0 + 600_003).discard_unfinished);
        assert!(!first.dir.exists());
        assert!(second.pages_path().exists());
        s.release(&second);
        assert_eq!(
            s.discard_refused(Some(&second.period_id), T0 + 600_004),
            Removal::Removed
        );
        assert!(s.outbox().is_empty());
        let left = all_text(dir.path());
        assert!(!left.contains("first payload") && !left.contains("second payload"));
    }

    #[test]
    fn one_retry_finishes_an_earlier_discard_and_a_new_refusal() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = open(dir.path(), T0);
        offer(&mut s, &id(1), &[snapshot("c", "first payload")], T0);
        s.tick(T0 + 300_000);
        offer(
            &mut s,
            &id(2),
            &[snapshot("c", "second payload")],
            T0 + 300_000,
        );
        s.tick(T0 + 600_000);
        let [first, second] = s.outbox().try_into().unwrap();
        s.fail_next_payload_removes(1);
        assert_eq!(
            s.discard_refused(Some(&first.period_id), T0 + 600_001),
            Removal::Unfinished
        );
        assert_eq!(
            s.discard_refused(Some(&second.period_id), T0 + 600_002),
            Removal::Removed
        );
        assert!(!first.dir.exists() && !second.dir.exists());
        assert!(!s.status(T0 + 600_002).discard_unfinished);
    }

    #[test]
    fn a_store_that_cannot_open_discards_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = open(dir.path(), T0);
        offer(&mut s, &id(1), &[snapshot("c", "kept payload")], T0);
        s.finalize_now(T0 + 1);
        let entry = s.outbox().pop().unwrap();
        drop(s);
        let meta = entry.dir.join("period.json");
        let saved = fs::read(&meta).unwrap();
        fs::write(&meta, b"unreadable").unwrap();
        let mut s = open(dir.path(), T0 + 2);
        assert!(s.status(T0 + 2).failed);
        fs::write(&meta, saved).unwrap();
        assert_eq!(
            s.discard_refused(Some(&entry.period_id), T0 + 3),
            Removal::Unfinished
        );
        assert!(entry.pages_path().exists());
        assert!(s.reopen(T0 + 4));
        assert_eq!(s.outbox(), vec![entry]);
    }

    #[test]
    fn an_open_batch_an_older_version_discarded_is_finished_on_start() {
        for fresh in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            {
                let mut s = open(dir.path(), T0);
                offer(&mut s, &id(31), &[snapshot("c", "discarded text")], T0);
                if fresh {
                    offer(&mut s, &id(33), &[snapshot("c", "fresh text")], T0 + 2);
                }
                // The receipt was settled and the page file was left behind.
                let path = s.receipt_path(&inst_hash("inst-1"), &id(31));
                let mut receipt = read_json::<ReceiptFile>(&path).unwrap().unwrap();
                receipt.state = ReceiptState::Discarded;
                fs::write(&path, serde_json::to_vec(&receipt).unwrap()).unwrap();
            }

            let mut s = open(dir.path(), T0 + 300_001);
            assert_eq!(s.outbox().len(), usize::from(fresh));
            assert!(!all_text(dir.path()).contains("discarded text"));
            assert_eq!(all_text(dir.path()).contains("fresh text"), fresh);
            assert!(!s.status(T0 + 300_001).discard_unfinished);
            let bytes_before_replay = s.spool_bytes();
            assert!(matches!(
                offer(
                    &mut s,
                    &id(31),
                    &[snapshot("c", "replacement text")],
                    T0 + 3_700_000
                ),
                BatchResult::Duplicate { .. }
            ));
            assert_eq!(s.spool_bytes(), bytes_before_replay);
            assert!(!all_text(dir.path()).contains("replacement text"));
        }
    }

    #[test]
    fn discard_leaves_a_period_alone_while_it_is_being_sent() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = open(dir.path(), T0);
        offer(&mut s, &id(21), &[snapshot("one", "reserved")], T0);
        s.tick(T0 + 300_000);
        offer(&mut s, &id(22), &[snapshot("two", "waiting")], T0 + 300_000);
        s.tick(T0 + 600_000);
        let mut entries = s.outbox();
        assert_eq!(entries.len(), 2);
        let reserved = entries.remove(0);
        assert!(s.reserve(&reserved));
        assert_eq!(
            s.discard_refused(Some(&reserved.period_id), T0 + 600_001),
            Removal::Unfinished
        );
        assert_eq!(s.outbox().len(), 2);
        s.delivered(&reserved, T0 + 600_002).unwrap();
        assert_eq!(
            s.discard_refused(Some(&reserved.period_id), T0 + 600_003),
            Removal::Nothing
        );
        assert_eq!(s.outbox(), entries);
    }

    #[test]
    fn reserved_payload_is_not_waiting_and_failed_delete_remains_waiting() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = open(dir.path(), T0);
        offer(&mut s, &id(17), &[snapshot("c", "reserved")], T0);
        s.tick(T0 + 300_000);
        let entry = s.outbox().pop().unwrap();
        assert!(s.reserve(&entry));
        assert!(!s.status(T0 + 300_000).waiting);
        s.release(&entry);
        s.fail_next_payload_removes(1);
        let refused = Some(entry.period_id.as_str());
        assert_eq!(
            s.discard_refused(refused, T0 + 300_002),
            Removal::Unfinished
        );
        assert!(s.status(T0 + 300_002).waiting);
        assert!(entry.pages_path().exists());
        assert_eq!(s.discard_refused(refused, T0 + 300_003), Removal::Removed);
        assert!(!s.status(T0 + 300_003).waiting);
    }

    #[test]
    fn pending_receipts_survive_longer_than_the_old_retention() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = open(dir.path(), T0);
        let first = offer(&mut s, &id(18), &[snapshot("c", "kept")], T0);
        let BatchResult::Accepted { period_id } = first else {
            panic!()
        };
        drop(s);
        let mut s = open(dir.path(), T0 + 3_700_000);
        assert_eq!(
            offer(&mut s, &id(18), &[snapshot("c", "kept")], T0 + 3_700_000),
            BatchResult::Duplicate { period_id }
        );
    }

    #[test]
    fn capacity_counts_receipts_and_duplicates_bypass_queue_full() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Store::open(
            dir.path(),
            Policy {
                spool_bytes: 1800,
                ..Policy::default()
            },
            namer(),
            T0,
        );
        let content = snapshot("c", &"x".repeat(70));
        assert!(matches!(
            offer(&mut s, &id(19), std::slice::from_ref(&content), T0),
            BatchResult::Accepted { .. }
        ));
        let known = offer(&mut s, &id(19), std::slice::from_ref(&content), T0 + 1);
        assert!(matches!(known, BatchResult::Duplicate { .. }));
        let mut n = 20;
        while !s.status(T0).full && n < 40 {
            if matches!(
                offer(
                    &mut s,
                    &id(n),
                    &[snapshot("c", &"x".repeat(70))],
                    T0 + n as u64
                ),
                BatchResult::Rejected {
                    reason: "queue_full"
                }
            ) {
                break;
            }
            n += 1;
        }
        assert!(s.status(T0).full);
        assert!(matches!(
            offer(&mut s, &id(19), &[snapshot("c", "replay")], T0),
            BatchResult::Duplicate { .. }
        ));
        assert!(s.status(T0).full);
    }

    #[test]
    fn reopen_recovers_failed_store_and_is_noop_when_healthy() {
        let dir = tempfile::tempdir().unwrap();
        let open_path = dir.path().join("open");
        fs::write(&open_path, b"blocker").unwrap();
        let mut s = open(dir.path(), T0);
        assert!(s.status(T0).failed);

        fs::remove_file(&open_path).unwrap();
        assert!(s.reopen(T0 + 10));
        assert!(!s.status(T0 + 10).failed);

        // Accept a batch and verify reopen on a healthy store is a strict no-op.
        let BatchResult::Accepted { period_id } =
            offer(&mut s, &id(21), &[snapshot("c", "kept")], T0 + 20)
        else {
            panic!("expected accepted");
        };
        assert!(s.reopen(T0 + 30));
        assert_eq!(
            offer(&mut s, &id(21), &[snapshot("c", "kept")], T0 + 35),
            BatchResult::Duplicate { period_id }
        );
    }

    #[test]
    fn forget_pending_batches_preserves_unlisted_batches() {
        let dir = tempfile::tempdir().unwrap();
        let s = open(dir.path(), T0);
        s.remember_pending_batch(&PendingBatch {
            browser_id: "b1".into(),
            batch_id: "reconciled".into(),
            records: Vec::new(),
        });
        s.remember_pending_batch(&PendingBatch {
            browser_id: "b1".into(),
            batch_id: "concurrent".into(),
            records: Vec::new(),
        });

        s.forget_pending_batches(&[("b1", "reconciled")]);
        let remaining = s.pending_batches().unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].batch_id, "concurrent");

        s.forget_pending_batches(&[("b1", "concurrent")]);
        assert!(s.pending_batches().unwrap().is_empty());
        assert!(!dir.path().join(PENDING_PAGES_FILE).exists());
    }

    #[test]
    fn sealed_waiting_counts_finalized_and_reserved_outbox_excluding_open_and_tombstone() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = open(dir.path(), T0);

        // Period 1 -> finalized, will be marked delivered with failed payload removal (terminal.json tombstone).
        assert!(matches!(
            offer(&mut s, &id(1), &[snapshot("c1", "p1")], T0),
            BatchResult::Accepted { .. }
        ));
        assert!(s.tick(T0 + 300_000));
        let p1 = s.outbox().into_iter().next().unwrap();
        assert!(s.reserve(&p1));
        s.fail_next_payload_removes(1);
        let _ = s.delivered(&p1, T0 + 900_001);
        assert!(
            p1.dir.join("terminal.json").exists(),
            "expected terminal.json tombstone"
        );

        // Period 2 -> finalized, reserved in-flight (must count).
        assert!(matches!(
            offer(&mut s, &id(2), &[snapshot("c2", "p2")], T0 + 300_001),
            BatchResult::Accepted { .. }
        ));
        assert!(s.tick(T0 + 600_000));
        let p2 = s.outbox().into_iter().next().unwrap();
        assert!(s.reserve(&p2));

        // Period 3 -> finalized, unreserved (must count).
        assert!(matches!(
            offer(&mut s, &id(3), &[snapshot("c3", "p3")], T0 + 600_001),
            BatchResult::Accepted { .. }
        ));
        assert!(s.tick(T0 + 900_000));

        // Period 4 -> still open (must NOT count).
        assert!(matches!(
            offer(&mut s, &id(4), &[snapshot("c4", "p4")], T0 + 900_001),
            BatchResult::Accepted { .. }
        ));

        let status = s.status(T0 + 900_002);
        assert_eq!(status.sealed_waiting, 2);
        assert!(status.waiting);
        assert_eq!(status.held_periods, 4);
        assert!(status.held_bytes > 0);
        assert!(!status.stale);
        // Advancing past spool_age_ms flips stale without extra mutations.
        assert!(s.status(T0 + 900_002 + s.policy.spool_age_ms).stale);
    }

    #[test]
    fn tick_detail_distinguishes_empty_and_populated_rollover() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = open(dir.path(), T0);

        // Empty period rollover rotates but does NOT finalize payload.
        assert_eq!(s.tick_detail(T0 + 300_000), (true, false));
        assert!(s.outbox().is_empty());

        // Populated period rollover rotates AND finalizes payload.
        assert!(matches!(
            offer(&mut s, &id(1), &[snapshot("c1", "p1")], T0 + 300_001),
            BatchResult::Accepted { .. }
        ));
        assert_eq!(s.tick_detail(T0 + 600_000), (true, true));
        assert_eq!(s.outbox().len(), 1);
    }

    #[test]
    fn pending_pages_external_seed_and_unlink_failure_stay_fail_closed() {
        let dir = tempfile::tempdir().unwrap();
        let s = open(dir.path(), T0);
        assert!(
            !s.has_pending_pages(),
            "fresh empty store should start with pending_pages_present = false"
        );

        // Seed pending-pages.json externally after open and verify pending_batches()
        // refreshes pending_pages_present so forget_pending_batches() deletes the file.
        let pending_path = dir.path().join(PENDING_PAGES_FILE);
        let seeded = PendingBatch {
            browser_id: inst_hash("inst-1"),
            batch_id: id(1),
            records: vec![PendingRecord {
                snapshot: true,
                ctx: Some("c1".into()),
                url: Some(source_counters::url_digest("https://example.test/ext")),
                at_secs: Some(1_700_000_000),
            }],
        };
        write_pending_batches(&pending_path, &[seeded]).unwrap();
        assert!(!s.has_pending_pages());
        let loaded = s.pending_batches().unwrap();
        assert_eq!(loaded.len(), 1);
        assert!(s.has_pending_pages());

        // Inject remove_file failure -> pending_pages_present must remain true until unlink succeeds.
        s.fail_pending_unlink.store(true, Ordering::Release);
        s.forget_pending_batches(&[(&loaded[0].browser_id, &loaded[0].batch_id)]);
        assert!(pending_path.exists());
        assert!(s.has_pending_pages());

        s.fail_pending_unlink.store(false, Ordering::Release);
        s.forget_pending_batches(&[(&loaded[0].browser_id, &loaded[0].batch_id)]);
        assert!(!pending_path.exists());
        assert!(!s.has_pending_pages());
    }

    #[test]
    fn single_pass_spool_bytes_matches_legacy_multipass_across_shapes_and_edge_cases() {
        fn legacy_dir_file_bytes(path: &Path) -> u64 {
            let Ok(entries) = fs::read_dir(path) else {
                return 0;
            };
            entries
                .flatten()
                .map(|e| e.metadata().map(|m| m.len()).unwrap_or(0))
                .sum()
        }
        fn legacy_spool_bytes(store: &Store) -> u64 {
            let payload = dir_payload_bytes(&store.root.join("open"))
                .saturating_mul(2)
                .saturating_add(dir_payload_bytes(&store.root.join("outbox")));
            let receipts = store.active.as_ref().map_or(u64::MAX, |active| {
                (active.receipts.len() as u64 * RECEIPT_METADATA_BYTES)
                    .saturating_add(active.extra_receipt_bytes)
            });
            let periods = [store.root.join("open"), store.root.join("outbox")]
                .iter()
                .flat_map(|root| list_dirs(root).unwrap_or_default())
                .fold(0_u64, |bytes, directory| {
                    let metadata = legacy_dir_file_bytes(&directory)
                        .saturating_sub(dir_payload_bytes(&directory));
                    bytes.saturating_add(
                        metadata.max(PERIOD_METADATA_BYTES + TERMINAL_METADATA_BYTES),
                    )
                });
            payload.saturating_add(receipts).saturating_add(periods)
        }

        let dir = tempfile::tempdir().unwrap();
        let mut s = open(dir.path(), T0);
        // 1. Empty store.
        assert_eq!(s.spool_bytes(), legacy_spool_bytes(&s));

        // 2. Populated open period only.
        assert!(matches!(
            offer(&mut s, &id(1), &[snapshot("c1", "open-only")], T0),
            BatchResult::Accepted { .. }
        ));
        assert_eq!(s.spool_bytes(), legacy_spool_bytes(&s));

        // 3. Finalized outbox only (open empty).
        assert!(s.tick(T0 + 300_000));
        assert_eq!(s.spool_bytes(), legacy_spool_bytes(&s));

        // 4. Mixed open + outbox + near-limit policy.
        assert!(matches!(
            offer(
                &mut s,
                &id(2),
                &[snapshot("c2", "mixed-open")],
                T0 + 300_001
            ),
            BatchResult::Accepted { .. }
        ));
        s.policy.spool_bytes = s.spool_bytes() + 128;
        assert_eq!(s.spool_bytes(), legacy_spool_bytes(&s));

        // 5. Stray .jsonl directly under open/ and outbox/ AND large non-payload
        //    file inside a period dir exceeding PERIOD_METADATA_BYTES + TERMINAL_METADATA_BYTES.
        fs::write(
            dir.path().join("open").join("stray-open.jsonl"),
            vec![b'a'; 77],
        )
        .unwrap();
        fs::write(
            dir.path().join("outbox").join("stray-outbox.jsonl"),
            vec![b'b'; 91],
        )
        .unwrap();
        let outbox_dir = s.outbox()[0].dir.clone();
        fs::write(
            outbox_dir.join("extra-meta.bin"),
            vec![b'x'; (PERIOD_METADATA_BYTES + TERMINAL_METADATA_BYTES + 512) as usize],
        )
        .unwrap();
        assert_eq!(s.spool_bytes(), legacy_spool_bytes(&s));
    }
}
