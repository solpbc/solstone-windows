// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Pure-`std` transport upload activity tracker and post-drain syncing linger.
//!
//! Kept free of `tokio` and platform crates so `observer-model` remains in the
//! strict Windows-free purity tier.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Rolling window during which recent confirmed upload bytes keep the UI in
/// active pulsing `syncing` between consecutive upload requests.
pub const TRANSFER_ACTIVITY_WINDOW: Duration = Duration::from_secs(15);

/// Duration of the post-drain `syncing` linger after active transfers drain
/// queued items to zero.
pub const SYNC_LINGER_MS: u64 = 1500;

struct TransferState {
    in_flight: usize,
    samples: VecDeque<(Instant, u64)>,
    on_change: Option<Arc<dyn Fn() + Send + Sync>>,
    /// The journal that has accepted something from this PC, once one has.
    delivered_to: Option<String>,
    on_delivered: Option<OnDelivered>,
}

type OnDelivered = Arc<dyn Fn(&str) + Send + Sync>;

impl TransferState {
    fn prune(&mut self, now: Instant) {
        while let Some(&(ts, _)) = self.samples.front() {
            if now.saturating_duration_since(ts) >= TRANSFER_ACTIVITY_WINDOW {
                self.samples.pop_front();
            } else {
                break;
            }
        }
    }

    fn is_active(&self) -> bool {
        self.in_flight > 0 || !self.samples.is_empty()
    }
}

/// Shared upload-activity window instrumented at real transport upload boundaries.
pub struct TransferActivityWindow {
    state: Mutex<TransferState>,
}

impl Default for TransferActivityWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for TransferActivityWindow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let active = self.is_active();
        f.debug_struct("TransferActivityWindow")
            .field("active", &active)
            .finish()
    }
}

impl TransferActivityWindow {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(TransferState {
                in_flight: 0,
                samples: VecDeque::new(),
                on_change: None,
                delivered_to: None,
                on_delivered: None,
            }),
        }
    }

    /// Attach or replace the wake callback fired on active/idle or decay-deadline changes.
    pub fn set_on_change(&self, on_change: Arc<dyn Fn() + Send + Sync>) {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.on_change = Some(on_change);
    }

    /// Restore the journal recorded on an earlier run. Nothing fires.
    pub fn restore_delivered_to(&self, journal: Option<String>) {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.delivered_to = journal;
    }

    /// Attach the callback that keeps the record across runs.
    pub fn set_on_delivered(&self, on_delivered: Arc<dyn Fn(&str) + Send + Sync>) {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.on_delivered = Some(on_delivered);
    }

    /// Note that `journal` accepted a memory or an imported item from this PC.
    pub fn record_delivery(&self, journal: &str) {
        if journal.is_empty() {
            return;
        }
        let (keep, wake) = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if guard.delivered_to.as_deref() == Some(journal) {
                return;
            }
            guard.delivered_to = Some(journal.to_owned());
            (guard.on_delivered.clone(), guard.on_change.clone())
        };
        if let Some(keep) = keep {
            keep(journal);
        }
        if let Some(wake) = wake {
            wake();
        }
    }

    /// The journal last recorded as having accepted something from this PC.
    pub fn delivered_to(&self) -> Option<String> {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.delivered_to.clone()
    }

    /// Mark an upload transfer as in flight; dropping the returned guard ends it.
    pub fn begin_transfer(self: &Arc<Self>) -> TransferGuard {
        let cb = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let now = Instant::now();
            guard.prune(now);
            let was_active = guard.is_active();
            guard.in_flight = guard.in_flight.saturating_add(1);
            if !was_active {
                guard.on_change.clone()
            } else {
                None
            }
        };
        if let Some(cb) = cb {
            cb();
        }
        TransferGuard {
            window: Arc::clone(self),
        }
    }

    /// Record confirmed upload bytes at `Instant::now()`.
    pub fn record_transferred_bytes(&self, bytes: u64) {
        self.record_transferred_bytes_at(bytes, Instant::now());
    }

    /// Record confirmed upload bytes at an explicit monotonic instant.
    pub fn record_transferred_bytes_at(&self, bytes: u64, now: Instant) {
        if bytes == 0 {
            return;
        }
        let cb = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.prune(now);
            let was_active = guard.is_active();
            guard.samples.push_back((now, bytes));
            if !was_active || guard.in_flight == 0 {
                guard.on_change.clone()
            } else {
                None
            }
        };
        if let Some(cb) = cb {
            cb();
        }
    }

    /// True while any upload is in flight or confirmed bytes landed within the last 15 seconds.
    pub fn is_active(&self) -> bool {
        self.is_active_at(Instant::now())
    }

    /// Explicit-instant variant of [`Self::is_active`] for deterministic tests.
    pub fn is_active_at(&self, now: Instant) -> bool {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.prune(now);
        guard.is_active()
    }

    /// Next instant when the rolling 15s window will decay to inactive (while `in_flight == 0`).
    pub fn next_decay_deadline(&self) -> Option<Instant> {
        self.next_decay_deadline_at(Instant::now())
    }

    /// Explicit-instant variant of [`Self::next_decay_deadline`].
    pub fn next_decay_deadline_at(&self, now: Instant) -> Option<Instant> {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.prune(now);
        if guard.in_flight > 0 {
            return None;
        }
        guard
            .samples
            .back()
            .map(|&(ts, _)| ts + TRANSFER_ACTIVITY_WINDOW)
    }

    fn end_transfer(&self) {
        let cb = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let now = Instant::now();
            guard.prune(now);
            guard.in_flight = guard.in_flight.saturating_sub(1);
            if guard.in_flight == 0 {
                guard.on_change.clone()
            } else {
                None
            }
        };
        if let Some(cb) = cb {
            cb();
        }
    }
}

/// Whether `current` has accepted anything from this PC: a recorded memory or an
/// imported item. An unknown journal has confirmed nothing.
pub fn delivery_confirmed(
    current: Option<&str>,
    memory: Option<&str>,
    imported: Option<&str>,
) -> bool {
    current.is_some_and(|journal| {
        !journal.is_empty() && (memory == Some(journal) || imported == Some(journal))
    })
}

/// RAII guard for one in-flight upload transfer.
pub struct TransferGuard {
    window: Arc<TransferActivityWindow>,
}

impl Drop for TransferGuard {
    fn drop(&mut self) {
        self.window.end_transfer();
    }
}

/// Holds the 1.5s post-drain `syncing` linger after an active transfer drains
/// queued items to zero. Calm `waiting -> 0` drops never arm a linger.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SyncLingerPresenter {
    last_waiting: u64,
    last_actively_transferring: bool,
    linger_until_ms: Option<u64>,
}

impl SyncLingerPresenter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        self.last_waiting = 0;
        self.last_actively_transferring = false;
        self.linger_until_ms = None;
    }

    /// Advance the linger state machine and return whether `syncing_lingers` is active.
    pub fn update(
        &mut self,
        connected: bool,
        total_waiting: u64,
        actively_transferring: bool,
        now_ms: u64,
    ) -> bool {
        if !connected || total_waiting > 0 {
            self.linger_until_ms = None;
        } else if self.last_waiting > 0
            && (self.last_actively_transferring || actively_transferring)
        {
            self.linger_until_ms = Some(now_ms.saturating_add(SYNC_LINGER_MS));
        } else if self.linger_until_ms.is_some_and(|until| now_ms >= until) {
            self.linger_until_ms = None;
        }

        self.last_waiting = total_waiting;
        self.last_actively_transferring = actively_transferring;
        self.linger_until_ms.is_some_and(|until| now_ms < until)
    }

    /// Next monotonic millisecond when an active linger expires.
    pub fn next_change_ms(&self, now_ms: u64) -> Option<u64> {
        self.linger_until_ms.filter(|&until| until > now_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn transfer_window_tracks_in_flight_and_decays_after_15s() {
        let window = Arc::new(TransferActivityWindow::new());
        let wakes = Arc::new(AtomicUsize::new(0));
        let w = Arc::clone(&wakes);
        window.set_on_change(Arc::new(move || {
            w.fetch_add(1, Ordering::SeqCst);
        }));

        assert!(!window.is_active());
        assert_eq!(window.next_decay_deadline(), None);

        {
            let _guard = window.begin_transfer();
            assert!(window.is_active());
            assert_eq!(window.next_decay_deadline(), None);
            assert_eq!(wakes.load(Ordering::SeqCst), 1);
        }
        assert!(!window.is_active());
        assert_eq!(wakes.load(Ordering::SeqCst), 2);

        let t0 = Instant::now();
        window.record_transferred_bytes_at(0, t0);
        assert!(!window.is_active_at(t0));

        window.record_transferred_bytes_at(1024, t0);
        assert!(window.is_active_at(t0));
        assert!(window.is_active_at(t0 + Duration::from_secs(14)));
        assert_eq!(
            window.next_decay_deadline_at(t0 + Duration::from_secs(5)),
            Some(t0 + TRANSFER_ACTIVITY_WINDOW)
        );
        assert!(!window.is_active_at(t0 + TRANSFER_ACTIVITY_WINDOW));
        assert_eq!(
            window.next_decay_deadline_at(t0 + TRANSFER_ACTIVITY_WINDOW),
            None
        );
    }

    #[test]
    fn a_delivery_is_kept_once_per_journal() {
        let window = TransferActivityWindow::new();
        let kept = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&kept);
        window.set_on_delivered(Arc::new(move |journal| {
            seen.lock().unwrap().push(journal.to_owned());
        }));

        window.restore_delivered_to(Some("one".into()));
        window.record_delivery("one");
        window.record_delivery("");
        assert!(kept.lock().unwrap().is_empty());

        window.record_delivery("two");
        window.record_delivery("two");
        assert_eq!(window.delivered_to().as_deref(), Some("two"));
        assert_eq!(*kept.lock().unwrap(), ["two"]);
    }

    #[test]
    fn delivery_is_confirmed_only_for_the_current_journal() {
        assert!(!delivery_confirmed(Some("a"), None, None));
        assert!(delivery_confirmed(Some("a"), Some("a"), None));
        assert!(delivery_confirmed(Some("a"), None, Some("a")));
        assert!(!delivery_confirmed(Some("a"), Some("b"), Some("b")));
        assert!(!delivery_confirmed(None, Some("a"), Some("a")));
        assert!(!delivery_confirmed(Some(""), Some(""), None));
    }

    #[test]
    fn linger_arms_only_on_active_transfer_drain_to_zero() {
        let mut presenter = SyncLingerPresenter::new();

        // Calm waiting dropping to 0 must NOT arm a linger.
        assert!(!presenter.update(true, 2, false, 1_000));
        assert!(!presenter.update(true, 0, false, 2_000));
        assert_eq!(presenter.next_change_ms(2_000), None);

        // Active syncing dropping to 0 arms a 1500ms linger.
        assert!(!presenter.update(true, 1, true, 3_000));
        assert!(presenter.update(true, 0, true, 4_000));
        assert_eq!(presenter.next_change_ms(4_000), Some(5_500));
        assert!(presenter.update(true, 0, false, 5_499));
        assert!(!presenter.update(true, 0, false, 5_500));
        assert_eq!(presenter.next_change_ms(5_500), None);
    }

    #[test]
    fn linger_clears_on_disconnect_or_new_waiting_item() {
        let mut presenter = SyncLingerPresenter::new();
        assert!(!presenter.update(true, 1, true, 1_000));
        assert!(presenter.update(true, 0, false, 2_000));
        assert!(!presenter.update(false, 0, false, 2_500));
        assert_eq!(presenter.next_change_ms(2_500), None);

        assert!(!presenter.update(true, 2, true, 3_000));
        assert!(presenter.update(true, 0, false, 4_000));
        assert!(!presenter.update(true, 1, false, 4_200));
        assert_eq!(presenter.next_change_ms(4_200), None);
    }
}
