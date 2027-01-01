// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use solstone_folder_sync::worker::Journal as FolderJournal;
use solstone_folder_sync::worker::{
    self as folder_worker, CapabilityCache, CheckSchedule, Event, Wake,
};
pub use solstone_folder_sync::worker::{BoxFuture, Capability};
use std::future::Future;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use solstone_vault::engine::TurnOnError;
use solstone_vault::{
    Answer, Attention, Delivery, Engine, ListedVault, Phase, Refusal, ScanOutcome, State, Status,
};
use tokio::sync::{mpsc, oneshot, watch, Notify};

pub const SOURCE: &str = "obsidian";
pub const CAPABILITY: &str = "obsidian_notes";

const TICK: Duration = Duration::from_secs(2);
const IDLE_WAIT: Duration = Duration::from_secs(3600);
/// Between tries to save that the source is off.
const OFF_RETRY: Duration = Duration::from_secs(30);
/// How long quitting waits for the source.
const QUIT_TIMEOUT: Duration = Duration::from_secs(5);
const CAPABILITY_RETRY: Duration = Duration::from_secs(30);
const VAULT_CHECK_RETRY: Duration = Duration::from_secs(30);
const CLOSE_BATCH: usize = 500;

/// Whether the owner has paused. Scanning goes on; delivery waits.
pub type Paused = Arc<dyn Fn() -> bool + Send + Sync>;

/// What the app says about the source to its window.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ObsidianDocument {
    pub v: u32,
    pub status: Status,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refusal: Option<Refusal>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub failed: bool,
    /// Turning the source off isn't saved yet.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub choice_unsaved: bool,
}

pub fn decode_document(text: &str) -> Option<ObsidianDocument> {
    serde_json::from_str(text)
        .ok()
        .filter(|doc: &ObsidianDocument| doc.v == 1)
}

fn windows_status(engine: &Engine, paused: bool, capability: Option<bool>) -> Status {
    let mut status = engine.status(paused, capability);
    status.sealed_waiting = displayed_files(status.state, status.attention, engine.sealed_files());
    status
}

fn displayed_files(state: State, attention: Option<Attention>, files: u64) -> u64 {
    match state {
        State::Off | State::Checking | State::Confirm | State::WaitingForJournalUpdate => 0,
        State::NeedsAttention => match attention {
            Some(Attention::VaultUnreadable | Attention::Storage) => 0,
            _ => files,
        },
        State::On | State::Paused => files,
    }
}

fn off_status() -> Status {
    Status {
        state: State::Off,
        vault: None,
        warning: None,
        last_checked_ms: None,
        waiting: 0,
        sealed_waiting: 0,
        first_sync: None,
        not_on_device: 0,
        too_large: 0,
        aside_count: 0,
        attention: None,
    }
}

/// What became of one attempt to send a waiting file.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DeliveryResult {
    Answer(Answer),
    /// No answer from the journal to act on.
    NoAnswer,
    /// The file is no longer on this computer.
    FileMissing,
}

pub enum VaultList {
    Listed(Vec<ListedVault>),
    Unavailable,
}

/// The journal, as far as the source needs it. The app implements this over
/// its paired upload path; nothing here knows which journal is on the other end.
pub trait Journal: FolderJournal<Upload = Delivery, Reply = DeliveryResult> {
    fn vault_list(&self) -> BoxFuture<'_, VaultList>;
}

enum Command {
    TurnOn {
        path: String,
        reply: oneshot::Sender<ObsidianDocument>,
    },
    TurnOff(oneshot::Sender<ObsidianDocument>),
    Continue(oneshot::Sender<ObsidianDocument>),
    Cancel(oneshot::Sender<ObsidianDocument>),
    TryAgain(oneshot::Sender<ObsidianDocument>),
}

/// The running source, as the rest of the app talks to it. Default is a source
/// that is not available.
#[derive(Clone, Default)]
pub struct ObsidianHandle {
    inner: Option<Arc<HandleInner>>,
}

struct HandleInner {
    /// Gone once the app is quitting.
    commands: Mutex<Option<mpsc::Sender<Command>>>,
    status: Arc<Mutex<Option<Status>>>,
    holds_back: Arc<AtomicBool>,
    has_refused: Arc<AtomicBool>,
    off_unsaved: Arc<AtomicBool>,
    cancel: Arc<AtomicBool>,
    cancel_notify: Arc<Notify>,
    on: watch::Receiver<bool>,
    status_changes: watch::Receiver<u64>,
    wake: Arc<Wake>,
}

impl ObsidianHandle {
    /// The state from the opened vault ledger, once the worker has read it.
    pub fn status(&self) -> Option<Status> {
        self.inner.as_ref().and_then(|inner| {
            inner
                .status
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clone()
        })
    }

    /// Something is kept here that `sealed_waiting` leaves out.
    #[must_use]
    pub fn holds_back(&self) -> bool {
        self.inner
            .as_ref()
            .is_some_and(|inner| inner.holds_back.load(Ordering::Acquire))
    }

    /// Refused or oversized vault notes stay on this PC while the source is on.
    #[must_use]
    pub fn has_refused(&self) -> bool {
        self.inner
            .as_ref()
            .is_some_and(|inner| inner.has_refused.load(Ordering::Acquire))
    }

    /// Whether the source is on, and when that changes. Always off for a source
    /// that isn't available.
    pub fn on_changes(&self) -> watch::Receiver<bool> {
        self.inner
            .as_ref()
            .map_or_else(|| watch::channel(false).1, |inner| inner.on.clone())
    }

    /// Monotonic revision counter that ticks whenever state, attention,
    /// `sealed_waiting`, or whether turning it off is saved changes.
    pub fn status_changes(&self) -> watch::Receiver<u64> {
        self.inner
            .as_ref()
            .map_or_else(|| watch::channel(0).1, |inner| inner.status_changes.clone())
    }

    pub fn document(&self) -> ObsidianDocument {
        ObsidianDocument {
            v: 1,
            status: self.status().unwrap_or_else(off_status),
            refusal: None,
            failed: false,
            choice_unsaved: self
                .inner
                .as_ref()
                .is_some_and(|inner| inner.off_unsaved.load(Ordering::Acquire)),
        }
    }

    async fn call(
        &self,
        build: impl FnOnce(oneshot::Sender<ObsidianDocument>) -> Command,
    ) -> ObsidianDocument {
        let Some(inner) = &self.inner else {
            return self.document();
        };
        let (reply, answer) = oneshot::channel();
        let commands = inner
            .commands
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone();
        let is_sent = match commands {
            Some(commands) => commands.send(build(reply)).await.is_ok(),
            None => false,
        };
        if !is_sent {
            return self.document();
        }
        answer.await.unwrap_or_else(|_| self.document())
    }

    pub async fn turn_on(&self, path: String) -> ObsidianDocument {
        self.call(|reply| Command::TurnOn { path, reply }).await
    }

    pub async fn turn_off(&self) -> ObsidianDocument {
        if let Some(inner) = &self.inner {
            inner.cancel.store(true, Ordering::Release);
            inner.cancel_notify.notify_one();
        }
        self.call(Command::TurnOff).await
    }

    pub async fn continue_warning(&self) -> ObsidianDocument {
        self.call(Command::Continue).await
    }

    pub async fn cancel_warning(&self) -> ObsidianDocument {
        self.call(Command::Cancel).await
    }

    pub async fn try_again(&self) -> ObsidianDocument {
        self.call(Command::TryAgain).await
    }

    /// The app is quitting: save the last choices, which waits a few seconds at most.
    pub async fn shutdown(&self) {
        let Some(inner) = &self.inner else { return };
        // The worker does what is already asked for, then stops.
        inner
            .commands
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .take();
        inner.cancel.store(true, Ordering::Release);
        inner.cancel_notify.notify_one();
        let mut changes = inner.status_changes.clone();
        // Its end closes this once it has saved.
        let _ = tokio::time::timeout(QUIT_TIMEOUT, async {
            while changes.changed().await.is_ok() {}
        })
        .await;
    }

    /// The owner paired a journal: the vault's current notes go to it once, as
    /// their first send. Returns at once; the source does it with its own work,
    /// before it scans again.
    pub fn restart_send(&self) {
        let Some(inner) = &self.inner else { return };
        // A scan under way stops early, so the restart isn't kept waiting.
        inner.cancel.store(true, Ordering::Release);
        inner.wake.restart();
    }
}

/// What the journal answers, or `None` once the source is turned off or the app is
/// quitting.
async fn unless_stopped<R>(stop: &Notify, call: impl Future<Output = R>) -> Option<R> {
    tokio::select! {
        biased;
        answer = call => Some(answer),
        () = stop.notified() => None,
    }
}

/// The source's task state.
pub(crate) struct Worker<J: Journal> {
    engine: Option<Engine>,
    /// Where the source is saved, once it is open.
    root: PathBuf,
    journal: J,
    status: Arc<Mutex<Option<Status>>>,
    holds_back: Arc<AtomicBool>,
    has_refused: Arc<AtomicBool>,
    /// The owner turned the source off, and that isn't saved yet.
    off_unsaved: Arc<AtomicBool>,
    /// The source is off and that isn't saved yet, whoever turned it off.
    owes_off: bool,
    paused: Paused,
    commands: mpsc::Receiver<Command>,
    cancel: Arc<AtomicBool>,
    cancel_notify: Arc<Notify>,
    on: watch::Sender<bool>,
    status_changes: watch::Sender<u64>,
    wake: Arc<Wake>,
    next_scan: CheckSchedule,
    next_vault_check: CheckSchedule,
    next_off_save: CheckSchedule,
    capability: CapabilityCache,
    was_paused: bool,
    last_scan_ok: bool,
    #[cfg(test)]
    close_dispatches: Arc<std::sync::atomic::AtomicUsize>,
}

impl<J: Journal> Worker<J> {
    pub(crate) fn new(
        engine: Option<Engine>,
        journal: J,
        paused: Paused,
    ) -> (ObsidianHandle, Self) {
        let (commands, receiver) = mpsc::channel(8);
        let initial = engine
            .as_ref()
            .map(|engine| windows_status(engine, false, None));
        let status = Arc::new(Mutex::new(initial));
        let holds_back = Arc::new(AtomicBool::new(false));
        let has_refused = Arc::new(AtomicBool::new(false));
        let off_unsaved = Arc::new(AtomicBool::new(false));
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_notify = Arc::new(Notify::new());
        let (on, on_rx) = watch::channel(false);
        let (status_changes, status_changes_rx) = watch::channel(0u64);
        let wake = Arc::new(Wake::default());
        let handle = ObsidianHandle {
            inner: Some(Arc::new(HandleInner {
                commands: Mutex::new(Some(commands)),
                status: Arc::clone(&status),
                holds_back: Arc::clone(&holds_back),
                has_refused: Arc::clone(&has_refused),
                off_unsaved: Arc::clone(&off_unsaved),
                cancel: Arc::clone(&cancel),
                cancel_notify: Arc::clone(&cancel_notify),
                on: on_rx,
                status_changes: status_changes_rx,
                wake: Arc::clone(&wake),
            })),
        };
        let worker = Self {
            engine,
            root: PathBuf::new(),
            journal,
            status,
            holds_back,
            has_refused,
            off_unsaved,
            owes_off: false,
            paused,
            commands: receiver,
            cancel,
            cancel_notify,
            on,
            status_changes,
            wake,
            next_scan: CheckSchedule::default(),
            next_vault_check: CheckSchedule::default(),
            next_off_save: CheckSchedule::default(),
            capability: CapabilityCache::default(),
            was_paused: false,
            last_scan_ok: true,
            #[cfg(test)]
            close_dispatches: Arc::new(std::sync::atomic::AtomicUsize::new(0)),
        };
        (handle, worker)
    }

    pub(crate) fn set_engine(&mut self, engine: Engine) {
        self.engine = Some(engine);
    }

    pub(crate) fn set_root(&mut self, root: PathBuf) {
        self.root = root;
    }

    #[cfg(test)]
    pub(crate) fn close_dispatch_counter(&self) -> Arc<std::sync::atomic::AtomicUsize> {
        Arc::clone(&self.close_dispatches)
    }

    /// Run the engine off the async runtime.
    async fn with_engine<R: Send + 'static>(
        &mut self,
        call: impl FnOnce(&mut Engine) -> R + Send + 'static,
    ) -> Option<R> {
        match folder_worker::with_state(&mut self.engine, call).await {
            Ok(result) => result,
            Err(error) => {
                tracing::error!(target: "obsidian", %error, "Obsidian vault source stopped");
                None
            }
        }
    }

    fn paused(&self) -> bool {
        (self.paused)()
    }

    pub(crate) async fn run(mut self) {
        if self.engine.is_some() {
            self.publish();
        }
        loop {
            if self.engine.is_none() {
                break;
            }
            self.restart_if_asked().await;
            if self.commands.is_closed() {
                break;
            }
            while let Ok(command) = self.commands.try_recv() {
                self.handle(command).await;
            }
            if self.owes_off && self.next_off_save.due() {
                self.turn_off().await;
                self.publish();
            }
            let is_on = self.engine.as_ref().is_some_and(Engine::is_on);
            let busy = if is_on {
                let b = self.step().await;
                self.publish();
                b
            } else {
                false
            };
            if self.engine.is_none() {
                break;
            }
            let wait = if !self.engine.as_ref().is_some_and(Engine::is_on) {
                if self.owes_off {
                    self.next_off_save.remaining()
                } else {
                    IDLE_WAIT
                }
            } else if busy {
                Duration::ZERO
            } else {
                TICK
            };
            let event = folder_worker::wait(&mut self.commands, &self.wake, wait).await;
            match event {
                Event::Command(command) if self.commands.is_closed() => {
                    self.note_last_off(&command)
                }
                Event::Command(command) => self.handle(command).await,
                Event::Closed | Event::Wake => {}
            }
        }
        // Turning the source off while a send was running still counts.
        while let Ok(command) = self.commands.try_recv() {
            self.note_last_off(&command);
        }
        if self.owes_off {
            self.turn_off().await;
        }
        if let Some(mut engine) = self.engine.take() {
            let _ = tokio::task::spawn_blocking(move || engine.flush()).await;
        }
    }

    pub(crate) fn publish(&self) {
        let Some(engine) = &self.engine else { return };
        let mut status = windows_status(engine, self.paused(), self.capability.listed());
        // The vault check waits for a journal that takes notes.
        if status.state == State::Checking && self.capability.listed() == Some(false) {
            status.state = State::WaitingForJournalUpdate;
        }
        let on = status.state != State::Off;
        // Files kept here that `sealed_waiting` leaves out can't go in yet.
        let held = on && status.sealed_waiting == 0 && engine.sealed_files() > 0;
        let was_held = self.holds_back.swap(held, Ordering::AcqRel);
        let refused = on && (status.aside_count > 0 || status.too_large > 0);
        let was_refused = self.has_refused.swap(refused, Ordering::AcqRel);
        let next_key = (status.state, status.attention, status.sealed_waiting);
        let prev_key = {
            let mut slot = self.status.lock().unwrap_or_else(|p| p.into_inner());
            let prev = slot
                .as_ref()
                .map(|s| (s.state, s.attention, s.sealed_waiting));
            *slot = Some(status);
            prev
        };
        self.on.send_if_modified(|current| {
            let changed = *current != on;
            *current = on;
            changed
        });
        if prev_key != Some(next_key) || was_held != held || was_refused != refused {
            self.status_changes.send_modify(|n| *n = n.wrapping_add(1));
        }
    }

    fn document(&self, refusal: Option<Refusal>) -> ObsidianDocument {
        self.document_with(refusal, false)
    }

    fn document_with(&self, refusal: Option<Refusal>, failed: bool) -> ObsidianDocument {
        self.publish();
        ObsidianDocument {
            v: 1,
            status: self
                .status
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clone()
                .unwrap_or_else(off_status),
            refusal,
            failed,
            choice_unsaved: self.is_off_unsaved(),
        }
    }

    fn is_off_unsaved(&self) -> bool {
        self.off_unsaved.load(Ordering::Acquire)
    }

    fn set_off_unsaved(&mut self, is_unsaved: bool) {
        if self.off_unsaved.swap(is_unsaved, Ordering::AcqRel) != is_unsaved {
            self.status_changes.send_modify(|n| *n = n.wrapping_add(1));
        }
    }

    /// Only an Off matters among what was asked for just before quitting.
    fn note_last_off(&mut self, command: &Command) {
        self.owes_off |= matches!(command, Command::TurnOff(_));
    }

    /// Whether the source is off in what is saved.
    async fn is_off_on_disk(&self) -> bool {
        let source = self.root.join("source.json");
        tokio::task::spawn_blocking(move || {
            let saved = std::fs::read(source).ok()?;
            let saved: serde_json::Value = serde_json::from_slice(&saved).ok()?;
            saved["enabled"].as_bool()
        })
        .await
        .is_ok_and(|enabled| enabled == Some(false))
    }

    /// Turn the source off, and save that. It is off from now on either way, and a save
    /// that fails is tried again.
    async fn turn_off(&mut self) {
        let result = self.with_engine(|engine| engine.turn_off()).await;
        // The engine also reports what it couldn't tidy up, with the choice saved.
        let is_saved = matches!(result, Some(Ok(()))) || self.is_off_on_disk().await;
        if let Some(Err(error)) = result {
            tracing::warn!(target: "obsidian", %error, "Couldn't save that the Obsidian source is off");
        }
        self.owes_off = !is_saved;
        if is_saved {
            self.set_off_unsaved(false);
        }
        self.next_off_save.defer(OFF_RETRY);
    }

    /// The owner turned it off, and is told for as long as that isn't saved.
    async fn choose_off(&mut self) {
        self.turn_off().await;
        self.set_off_unsaved(self.owes_off);
    }

    async fn handle(&mut self, command: Command) {
        self.cancel.store(false, Ordering::Release);
        match command {
            Command::TurnOn { path, reply } => {
                let result = self
                    .with_engine(move |engine| {
                        let folder = std::path::Path::new(&path);
                        if engine.is_enabled() {
                            engine.switch_vault(folder)
                        } else {
                            engine.turn_on(folder)
                        }
                    })
                    .await;
                let (refusal, failed) = match result {
                    Some(Err(TurnOnError::Refused(refusal))) => (Some(refusal), false),
                    Some(Err(TurnOnError::Io(error))) => {
                        tracing::warn!(target: "obsidian", %error, "Couldn't turn on the Obsidian source");
                        (None, true)
                    }
                    None => (None, true),
                    Some(Ok(())) => (None, false),
                };
                if refusal.is_none() && !failed {
                    self.owes_off = false;
                    self.set_off_unsaved(false);
                    self.next_scan.defer(Duration::ZERO);
                    self.next_vault_check.defer(Duration::ZERO);
                    self.capability.clear();
                }
                let _ = reply.send(self.document_with(refusal, failed));
            }
            Command::TurnOff(reply) => {
                self.choose_off().await;
                let _ = reply.send(self.document(None));
            }
            Command::Continue(reply) => {
                let _ = self.with_engine(|engine| engine.continue_warning()).await;
                self.next_scan.defer(Duration::ZERO);
                let _ = reply.send(self.document(None));
            }
            Command::Cancel(reply) => {
                if let Some(Err(_)) = self.with_engine(|engine| engine.cancel_warning()).await {
                    self.choose_off().await;
                }
                let _ = reply.send(self.document(None));
            }
            Command::TryAgain(reply) => {
                if self.engine.as_ref().is_some_and(Engine::should_scan) {
                    let cancel = Arc::clone(&self.cancel);
                    let outcome = self
                        .with_engine(move |engine| engine.scan_with_options(&cancel, true))
                        .await;
                    self.last_scan_ok = matches!(outcome, Some(Ok(ScanOutcome::Done)));
                    match outcome {
                        Some(Ok(ScanOutcome::Cancelled)) => {
                            self.cancel.store(false, Ordering::Release)
                        }
                        Some(Err(error)) => {
                            tracing::warn!(target: "obsidian", %error, "Obsidian manual retry scan failed");
                        }
                        _ => {}
                    }
                    let duration = self
                        .engine
                        .as_ref()
                        .map_or(Duration::ZERO, Engine::last_scan_duration);
                    self.next_scan
                        .defer(solstone_vault::next_scan_delay(duration));
                } else {
                    self.next_scan.defer(Duration::ZERO);
                    self.next_vault_check.defer(Duration::ZERO);
                }
                let _ = reply.send(self.document(None));
            }
        }
    }

    async fn restart_if_asked(&mut self) {
        if !self.wake.take_restart() {
            return;
        }
        self.cancel.store(false, Ordering::Release);
        if let Some(Err(error)) = self.with_engine(Engine::restart_send).await {
            tracing::warn!(target: "obsidian", %error, "Couldn't start the Obsidian first send again");
        }
        // A source that is off writes nothing above. Saving that it is off keeps an
        // older store, put back later, from sending to this journal unchecked.
        if self.engine.as_ref().is_some_and(|engine| !engine.is_on()) {
            self.turn_off().await;
        }
        self.next_scan.defer(Duration::ZERO);
        self.next_vault_check.defer(Duration::ZERO);
        self.capability.clear();
        self.publish();
    }

    /// One turn of the source. Returns whether there's more to do right away.
    async fn step(&mut self) -> bool {
        if self.engine.as_ref().is_none_or(|engine| !engine.is_on()) {
            return false;
        }
        if self.engine.as_ref().and_then(Engine::phase) == Some(&Phase::Checking) {
            // The first send is only worth warning about for a journal that can
            // take it, so the check waits until this one lists the capability.
            if !self.journal_supports_notes().await {
                return false;
            }
            return self.check_vault_list().await;
        }
        if !self.engine.as_ref().is_some_and(Engine::should_scan) {
            return false;
        }
        let paused = self.paused();
        if self.was_paused && !paused {
            self.next_scan.defer(Duration::ZERO);
        }
        self.was_paused = paused;
        let mut busy = false;
        if self.next_scan.due() {
            let cancel = Arc::clone(&self.cancel);
            let outcome = self.with_engine(move |engine| engine.scan(&cancel)).await;
            self.last_scan_ok = matches!(outcome, Some(Ok(ScanOutcome::Done)));
            match outcome {
                Some(Ok(ScanOutcome::Cancelled)) => self.cancel.store(false, Ordering::Release),
                Some(Err(error)) => {
                    tracing::warn!(target: "obsidian", %error, "Obsidian scan failed");
                }
                _ => {}
            }
            let duration = self
                .engine
                .as_ref()
                .map_or(Duration::ZERO, Engine::last_scan_duration);
            self.next_scan
                .defer(solstone_vault::next_scan_delay(duration));
        }
        let paused_now = self.paused();
        if paused_now {
            self.was_paused = true;
        }
        if !paused && !paused_now {
            if self.last_scan_ok
                && self
                    .engine
                    .as_ref()
                    .is_some_and(|e| e.has_pending_windows() || e.needs_recovery())
            {
                #[cfg(test)]
                self.close_dispatches.fetch_add(1, Ordering::Relaxed);
                let closed = self
                    .with_engine(|engine| engine.close_due_windows(CLOSE_BATCH))
                    .await;
                match closed {
                    Some(Ok(count)) if count == CLOSE_BATCH => busy = true,
                    Some(Err(error)) => {
                        tracing::warn!(target: "obsidian", %error, "Obsidian window close failed");
                    }
                    _ => {}
                }
            }
            if self.journal_supports_notes().await {
                busy |= self.deliver_one().await;
            }
        }
        busy
    }

    async fn check_vault_list(&mut self) -> bool {
        if !self.next_vault_check.due() {
            return false;
        }
        self.next_vault_check.defer(VAULT_CHECK_RETRY);
        let ask = async {
            let list = self.journal.vault_list().await;
            (list, self.journal.pairing_unchanged().await)
        };
        if let Some((VaultList::Listed(listed), is_same)) =
            unless_stopped(&self.cancel_notify, ask).await
        {
            if self.wake.restart_pending() || !is_same {
                return false;
            }
            if let Some(Err(error)) = self
                .with_engine(move |engine| engine.apply_vault_list(&listed))
                .await
            {
                tracing::warn!(target: "obsidian", %error, "Couldn't save the Obsidian vault check");
            }
            self.next_scan.defer(Duration::ZERO);
            return true;
        }
        false
    }

    /// Whether the paired journal takes note changes, re-asking now and then or
    /// when the pairing has changed.
    async fn journal_supports_notes(&mut self) -> bool {
        let check = self.capability.check(&self.journal, CAPABILITY_RETRY);
        unless_stopped(&self.cancel_notify, check)
            .await
            .unwrap_or(false)
    }

    /// Deliver one file if the journal allows it. True if one went.
    async fn deliver_one(&mut self) -> bool {
        if self.cancel.load(Ordering::Acquire) {
            return false;
        }
        let Some(delivery) = self.engine.as_ref().and_then(Engine::next_delivery) else {
            return false;
        };
        // Turning off doesn't wait on the journal. The file stays in the outbox, and
        // if the journal did take it, sending it again answers `duplicate`.
        let Some(result) =
            folder_worker::deliver(&self.journal, &delivery, Some(&self.cancel_notify)).await
        else {
            return false;
        };
        if self.wake.restart_pending() {
            return false;
        }
        let answer = match result {
            DeliveryResult::NoAnswer => return false,
            DeliveryResult::FileMissing => {
                let recorded = self
                    .with_engine(move |engine| engine.record_file_missing(&delivery))
                    .await;
                return match recorded {
                    Some(Ok(())) => true,
                    Some(Err(error)) => {
                        tracing::warn!(target: "obsidian", %error, "Couldn't record a missing Obsidian file");
                        false
                    }
                    None => false,
                };
            }
            DeliveryResult::Answer(answer) => answer,
        };
        let recorded = self
            .with_engine(move |engine| engine.record_answer(&delivery, answer))
            .await;
        // Only a recorded answer has moved on: a failed delete would offer the same
        // file straight back.
        match recorded {
            Some(Ok(())) => matches!(answer, Answer::Delivered | Answer::Invalid),
            Some(Err(error)) => {
                tracing::warn!(target: "obsidian", %error, "Couldn't record an Obsidian delivery");
                false
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests;
