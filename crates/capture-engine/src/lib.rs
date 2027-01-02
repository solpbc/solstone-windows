// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The capture engine — composition-tier orchestrator.
//!
//! Holds boxed `dyn ScreenSource` / `dyn SystemAudioSource` / `dyn MicSource`
//! (traits from `observer-model`), drives per-source segment writers, asks
//! `observer-segment` for rotation boundaries, folds source facts into the
//! `observer-state` reducer, feeds faults to `observer-lifecycle`, and runs
//! `observer-recovery` on construction. It depends on the **trait seams**, not
//! the platform crates — `src-tauri` injects the concrete WGC/WASAPI sources —
//! so the engine is host-testable end-to-end on Linux with fakes.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::io;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use observer_lifecycle::{BackoffConfig, Lifecycle, RetryDecision};
use observer_model::setup::{SetupAuthority, SetupSnapshot};
use observer_model::{
    AppPhase, CaptureChunk, CaptureSink, Clock, EncoderError, ErrorReason, HealthDump, MicSource,
    PauseReason, PreviewSnapshot, ScreenEncoder, ScreenFrame, ScreenPixelFormat,
    ScreenPreviewFrame, ScreenSource, SourceError, SourceKind, SourceReport, SourceState,
    StorageHealth, SyncSnapshot, SystemAudioSource,
};
use observer_recovery::{recover_all, RecoveryFs, RecoveryOutcome};
use observer_segment::{
    seconds_until_next_boundary, segment_for, should_rotate, SegmentFs, DEFAULT_SEGMENT_SECS,
};
use observer_state::{reduce, AppEvent, OwnerPause, StateMachine};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::{mpsc, oneshot, watch};

use observer_model::desktop_activity::{DesktopActivityRow, DesktopActivitySource};
pub use observer_model::BREAKER_OPEN_MARKER;

pub mod desktop_activity;
use desktop_activity::DesktopActivityScheduler;

mod pause_store;
pub use pause_store::{FilePauseStore, HeldPause, PauseStore};

/// Ephemeral preview consumer gate. Tracks the generation and current source kind.
#[derive(Debug, Default)]
pub struct ProofGate {
    generation: u64,
    source: Option<SourceKind>,
}

impl ProofGate {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn open(&mut self, kind: SourceKind) -> u64 {
        self.generation += 1;
        self.source = Some(kind);
        self.generation
    }

    pub fn close(&mut self) -> u64 {
        self.generation += 1;
        self.source = None;
        self.generation
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn source(&self) -> Option<SourceKind> {
        self.source
    }
}

/// Exclusive, per-opening suppression of the ordinary inputs. Dropping an
/// in-flight acquisition (including a cancelled await) releases its own hold.
pub struct PrivateInput {
    commands: mpsc::UnboundedSender<EngineCommand>,
    id: u64,
}

impl PrivateInput {
    pub async fn acquire(commands: &mpsc::UnboundedSender<EngineCommand>) -> Option<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let hold = Self {
            commands: commands.clone(),
            id: NEXT.fetch_add(1, Ordering::Relaxed),
        };
        let (ready, ack) = oneshot::channel();
        commands
            .send(EngineCommand::BeginPrivate { id: hold.id, ready })
            .ok()?;
        ack.await.ok()?;
        Some(hold)
    }
}

impl Drop for PrivateInput {
    fn drop(&mut self) {
        let _ = self.commands.send(EngineCommand::EndPrivate(self.id));
    }
}

/// Commands the shell and lifecycle pump can send to the engine loop.
#[derive(Debug)]
pub enum EngineCommand {
    BeginPrivate {
        id: u64,
        ready: oneshot::Sender<()>,
    },
    EndPrivate(u64),
    /// Pause capture. `duration_secs` bounds an operator pause (15m / 30m / 1h)
    /// after which the engine auto-resumes; `None` is an indefinite pause (the
    /// operator's "until I resume", or a system lock/suspend pause).
    Pause {
        reason: PauseReason,
        duration_secs: Option<u64>,
    },
    /// The owner resumed: ends the owner's pause and any system pause.
    Resume,
    /// The session unlocked or the machine woke: ends a lock/suspend pause and
    /// leaves an owner's pause in place.
    SystemResume,
    /// Toggle between paused and observing — the global hotkey's action. Pauses
    /// indefinitely when observing, resumes when paused. The engine resolves the
    /// direction because it owns the authoritative phase.
    TogglePause,
    DisplayChanged,
    SetSourceEnabled {
        kind: SourceKind,
        enabled: bool,
    },
    SetDesktopActivityPreferences {
        window_titles: bool,
        page_addresses: bool,
    },
    /// Keep desktop activity on through the main pause and with screen off.
    SetDesktopActivityThroughPause {
        enabled: bool,
    },
    /// Retry desktop activity alone without ending an active owner pause.
    RetryDesktopActivity,
    ClearPreviews,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineExit {
    Shutdown,
    CommandChannelClosed,
    EventChannelClosed,
}

/// Real clock implementation for production.
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_epoch_secs(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    }

    fn now_epoch_us(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_micros()
            .min(u64::MAX as u128) as u64
    }

    fn now_monotonic_us(&self) -> u64 {
        observer_model::monotonic_us()
    }
}

struct InputAdmission {
    source_generation: u64,
    stream_generation: u64,
    proof_generation: u64,
}

enum CaptureEvent {
    Audio(SourceKind, InputAdmission, CaptureChunk),
    Screen(InputAdmission, ScreenFrame),
    ScreenHeld(InputAdmission),
}

struct EngineSink {
    tx: mpsc::UnboundedSender<CaptureEvent>,
    generations: BTreeMap<SourceKind, Arc<AtomicU64>>,
    streams: BTreeMap<SourceKind, Arc<AtomicU64>>,
    proof: Arc<Mutex<ProofGate>>,
}

impl EngineSink {
    fn admission(&self, kind: SourceKind) -> InputAdmission {
        InputAdmission {
            source_generation: self.generations[&kind].load(Ordering::SeqCst),
            stream_generation: self.streams[&kind].load(Ordering::SeqCst),
            proof_generation: self.proof.lock().map(|p| p.generation()).unwrap_or(0),
        }
    }
}

impl CaptureSink for EngineSink {
    fn emit(&self, chunk: CaptureChunk) {
        let admission = self.admission(chunk.source);
        let _ = self
            .tx
            .send(CaptureEvent::Audio(chunk.source, admission, chunk));
    }

    fn emit_screen_frame(&self, frame: ScreenFrame) {
        let admission = self.admission(SourceKind::Screen);
        let _ = self.tx.send(CaptureEvent::Screen(admission, frame));
    }

    fn note_screen_held(&self) {
        let admission = self.admission(SourceKind::Screen);
        let _ = self.tx.send(CaptureEvent::ScreenHeld(admission));
    }
}

struct SourceSink {
    kind: SourceKind,
    generation: u64,
    stream: Arc<AtomicU64>,
    proof: Arc<Mutex<ProofGate>>,
    tx: mpsc::UnboundedSender<CaptureEvent>,
}

impl SourceSink {
    fn admission(&self) -> InputAdmission {
        InputAdmission {
            source_generation: self.generation,
            stream_generation: self.stream.load(Ordering::SeqCst),
            proof_generation: self.proof.lock().map(|p| p.generation()).unwrap_or(0),
        }
    }
}

impl CaptureSink for SourceSink {
    fn begin_stream(&self) {
        self.stream.fetch_add(1, Ordering::SeqCst);
    }

    fn emit(&self, chunk: CaptureChunk) {
        let _ = self
            .tx
            .send(CaptureEvent::Audio(self.kind, self.admission(), chunk));
    }

    fn emit_screen_frame(&self, frame: ScreenFrame) {
        let _ = self.tx.send(CaptureEvent::Screen(self.admission(), frame));
    }

    fn note_screen_held(&self) {
        if self.kind != SourceKind::Screen {
            return;
        }
        let _ = self.tx.send(CaptureEvent::ScreenHeld(self.admission()));
    }
}

struct OpenSegment {
    key: observer_model::SegmentKey,
    dir: String,
    opened_epoch_secs: u64,
    opened_monotonic_us: u64,
    boundary_offset_us: u64,
    screen_chunks: u64,
    screen_encoder_open: bool,
    screen_dimension_mismatch_detail: Option<String>,
}

/// The concrete platform sources injected into the engine. `capture-engine`
/// never names the platform crates; the binary constructs these and hands them
/// in, keeping the engine Tauri- and Windows-agnostic.
pub struct Sources {
    pub screen: Box<dyn ScreenSource>,
    pub screen_encoder: Box<dyn ScreenEncoder>,
    pub system_audio: Box<dyn SystemAudioSource>,
    pub mic: Box<dyn MicSource>,
    pub desktop_activity: Box<dyn DesktopActivitySource>,
}

/// Engine configuration.
#[derive(Debug, Clone, Copy)]
pub struct EngineConfig {
    pub segment_secs: u64,
    pub lifecycle: BackoffConfig,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            segment_secs: DEFAULT_SEGMENT_SECS,
            lifecycle: BackoffConfig::default(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct PendingActivityRow {
    pub key: observer_model::SegmentKey,
    pub file_name: String,
    pub line: String,
    pub committed_len: u64,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum ScreenEncoderRecovery {
    #[default]
    Healthy,
    AwaitingEncode(u64),
    AwaitingFinalize,
}

/// The orchestrator. Owns sources, segment fs, the reducer, and the chunk queue.
pub struct CaptureEngine<SFS: SegmentFs> {
    sources: Sources,
    state: StateMachine,
    config: EngineConfig,
    segment_fs: SFS,
    clock: Box<dyn Clock>,
    current_segment: Option<OpenSegment>,
    rx: mpsc::UnboundedReceiver<CaptureEvent>,
    sink: Arc<EngineSink>,
    source_reports: BTreeMap<SourceKind, SourceReport>,
    lifecycles: BTreeMap<SourceKind, Lifecycle>,
    screen_encoder_lifecycle: Lifecycle,
    screen_encoder_recovery: ScreenEncoderRecovery,
    retry_at_epoch_secs: BTreeMap<SourceKind, u64>,
    pending_seals: BTreeMap<observer_model::SegmentKey, Option<f64>>,
    write_stalled: bool,
    storage_fault: Option<String>,
    storage_lifecycle: Lifecycle,
    storage_retry_at: Option<u64>,
    shared_health: Arc<Mutex<HealthDump>>,
    health_tx: watch::Sender<HealthDump>,
    /// Where the owner's pause is kept across restarts; `None` keeps it in memory.
    pause_store: Option<Box<dyn PauseStore>>,
    pause_save_error: Option<String>,
    /// Wave-2 sync (pairing + upload) snapshot, published by the sync layer and
    /// folded into every `HealthDump`. Default = not-paired/idle, so the engine
    /// is unchanged when sync isn't running.
    sync: Arc<Mutex<SyncSnapshot>>,
    generations: BTreeMap<SourceKind, Arc<AtomicU64>>,
    preview: PreviewSnapshot,
    preview_tx: watch::Sender<PreviewSnapshot>,
    last_mic_preview_us: Option<u64>,
    last_sys_preview_us: Option<u64>,
    last_screen_preview_100ns: Option<i64>,
    setup: SetupSnapshot,
    setup_authority: Arc<Mutex<SetupAuthority>>,
    proof: Arc<Mutex<ProofGate>>,
    desktop_activity_scheduler: DesktopActivityScheduler,
    pending_activity_rows: std::collections::VecDeque<PendingActivityRow>,
    committed_activity_lens: std::collections::HashMap<(observer_model::SegmentKey, String), u64>,
    activity_batch_written: bool,
    /// The owner's desktop activity switch. Whether activity runs also
    /// depends on screen and the pause (see `follow_desktop_activity`).
    activity_allowed: bool,
    /// Desktop activity keeps running through the main pause and with screen off.
    private_input: Option<u64>,
    activity_through_pause: bool,
    counters: Option<source_counters::SharedCounters>,
    audio_byte_rate: BTreeMap<SourceKind, u64>,
}

impl<SFS> CaptureEngine<SFS>
where
    SFS: SegmentFs,
{
    /// Construct the engine and run incomplete-segment recovery **before** any
    /// source starts. The first segment opens in `start`, not construction.
    pub fn new<RFS>(
        sources: Sources,
        config: EngineConfig,
        recovery_fs: &mut RFS,
        segment_fs: SFS,
        clock: Box<dyn Clock>,
    ) -> Result<(Self, Vec<RecoveryOutcome>), RFS::Error>
    where
        RFS: RecoveryFs,
    {
        let outcomes = recover_all(recovery_fs)?;
        let (tx, rx) = mpsc::unbounded_channel();
        let (health_tx, _) = watch::channel(Self::empty_health());
        let (preview_tx, _) = watch::channel(PreviewSnapshot::default());
        let generations = BTreeMap::from([
            (SourceKind::Screen, Arc::new(AtomicU64::new(0))),
            (SourceKind::SystemAudio, Arc::new(AtomicU64::new(0))),
            (SourceKind::Mic, Arc::new(AtomicU64::new(0))),
            (SourceKind::DesktopActivity, Arc::new(AtomicU64::new(0))),
        ]);
        let proof = Arc::new(Mutex::new(ProofGate::new()));
        let streams = BTreeMap::from([
            (SourceKind::Screen, Arc::new(AtomicU64::new(0))),
            (SourceKind::SystemAudio, Arc::new(AtomicU64::new(0))),
            (SourceKind::Mic, Arc::new(AtomicU64::new(0))),
            (SourceKind::DesktopActivity, Arc::new(AtomicU64::new(0))),
        ]);
        let sink = Arc::new(EngineSink {
            tx,
            generations: generations.clone(),
            streams,
            proof: proof.clone(),
        });
        let mut state = StateMachine::new();
        reduce(&mut state, AppEvent::EngineReady);

        let setup_authority = Arc::new(Mutex::new(SetupAuthority::new()));

        let mut engine = Self {
            sources,
            state,
            config,
            segment_fs,
            clock,
            current_segment: None,
            rx,
            sink,
            source_reports: BTreeMap::new(),
            lifecycles: Self::new_lifecycles(config.lifecycle),
            screen_encoder_lifecycle: Lifecycle::new(config.lifecycle),
            screen_encoder_recovery: ScreenEncoderRecovery::Healthy,
            retry_at_epoch_secs: BTreeMap::new(),
            pending_seals: BTreeMap::new(),
            write_stalled: false,
            storage_fault: None,
            storage_lifecycle: Lifecycle::new(Self::storage_backoff_config()),
            storage_retry_at: None,
            shared_health: Arc::new(Mutex::new(Self::empty_health())),
            health_tx,
            pause_store: None,
            pause_save_error: None,
            sync: Arc::new(Mutex::new(SyncSnapshot::default())),
            generations,
            preview: PreviewSnapshot::default(),
            preview_tx,
            last_mic_preview_us: None,
            last_sys_preview_us: None,
            last_screen_preview_100ns: None,
            setup: SetupSnapshot::default(),
            setup_authority,
            proof,
            desktop_activity_scheduler: DesktopActivityScheduler::new(
                false,
                false,
                observer_exclusion::ExclusionRules::default(),
                format!(
                    "{:016x}",
                    SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_nanos() as u64
                        ^ (std::process::id() as u64)
                ),
            ),
            pending_activity_rows: std::collections::VecDeque::new(),
            committed_activity_lens: std::collections::HashMap::new(),
            activity_batch_written: false,
            activity_allowed: observer_model::setup::DESKTOP_ACTIVITY_DEFAULT,
            private_input: None,
            activity_through_pause: observer_model::setup::DESKTOP_ACTIVITY_THROUGH_PAUSE_DEFAULT,
            counters: None,
            audio_byte_rate: BTreeMap::new(),
        };
        for outcome in &outcomes {
            if let RecoveryOutcome::Deferred(key) = outcome {
                engine.pending_seals.insert(*key, None);
            }
        }
        if !engine.pending_seals.is_empty() {
            engine.note_storage_fault("recovered segment awaits sealing".into());
        }
        engine.refresh_health();

        Ok((engine, outcomes))
    }

    pub fn set_counters(&mut self, counters: source_counters::SharedCounters) {
        self.counters = Some(counters);
    }

    /// Stores the shared exclusion rules handle for desktop activity.
    pub fn set_exclusion_rules_handle(
        &mut self,
        handle: Arc<RwLock<observer_exclusion::ExclusionRules>>,
    ) {
        self.desktop_activity_scheduler
            .set_exclusion_rules_handle(handle);
    }

    /// Stores the shared exclusion availability handle for desktop activity.
    pub fn set_exclusion_availability_handle(
        &mut self,
        handle: Arc<std::sync::atomic::AtomicBool>,
    ) {
        self.desktop_activity_scheduler
            .set_exclusion_availability_handle(handle);
    }

    /// Setup authority handle.
    pub fn setup_authority(&self) -> Arc<Mutex<SetupAuthority>> {
        self.setup_authority.clone()
    }

    /// Proof gate handle.
    pub fn proof_gate(&self) -> Arc<Mutex<ProofGate>> {
        self.proof.clone()
    }

    /// Bind the setup storage root.
    pub fn set_setup_root(&self, root: std::path::PathBuf) {
        if let Ok(mut auth) = self.setup_authority.lock() {
            auth.set_root(root);
        }
    }

    /// Open ephemeral proof consumer for a source kind.
    pub fn open_proof_consumer(&mut self, kind: SourceKind) -> u64 {
        let gen = self.proof.lock().map(|mut p| p.open(kind)).unwrap_or(0);
        self.clear_previews();
        gen
    }

    /// Close ephemeral proof consumer.
    pub fn close_proof_consumer(&mut self) -> u64 {
        let gen = self.proof.lock().map(|mut p| p.close()).unwrap_or(0);
        self.clear_previews();
        gen
    }

    /// The honest-state reducer, for the shell/health layer to read.
    pub fn state(&self) -> &StateMachine {
        &self.state
    }

    /// Mutable reducer access.
    pub fn state_mut(&mut self) -> &mut StateMachine {
        &mut self.state
    }

    /// The configured rotation period.
    pub fn segment_secs(&self) -> u64 {
        self.config.segment_secs
    }

    /// A cloneable sink tests and sources can emit chunks into.
    pub fn sink(&self) -> Arc<dyn CaptureSink> {
        self.sink.clone()
    }

    /// Shared health payload used by the loopback health server.
    pub fn health_handle(&self) -> Arc<Mutex<HealthDump>> {
        self.shared_health.clone()
    }

    /// Handle the Wave-2 sync layer publishes its pairing/upload snapshot into.
    /// The engine folds it into every `HealthDump` on the next tick, keeping one
    /// serialization of state across capture + sync.
    pub fn sync_handle(&self) -> Arc<Mutex<SyncSnapshot>> {
        self.sync.clone()
    }

    /// Subscribe to change-driven health updates.
    pub fn health_watch(&self) -> watch::Receiver<HealthDump> {
        self.health_tx.subscribe()
    }

    /// Produce the current honest health payload.
    pub fn health_dump(&self) -> HealthDump {
        let now = self.clock.now_epoch_secs();
        let app_state = self.state.phase();
        let observing = app_state == AppPhase::Observing;
        let segment_seconds_remaining =
            observing.then(|| seconds_until_next_boundary(now, self.config.segment_secs));
        let frame_rate = if observing {
            self.current_segment.as_ref().map(|segment| {
                let elapsed = now.saturating_sub(segment.opened_epoch_secs).max(1);
                (segment.screen_chunks / elapsed) as u32
            })
        } else {
            None
        };

        let sync = self
            .sync
            .lock()
            .map(|snapshot| snapshot.clone())
            .unwrap_or_default();

        HealthDump {
            app_state,
            sources: self
                .source_reports
                .values()
                .map(|report| self.projected_source_report(report))
                .collect(),
            frame_rate,
            segment_dir: self.current_segment.as_ref().map(|s| s.dir.clone()),
            segment_seconds_remaining,
            engine_ready: self.state.engine_ready(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            sync,
            screen_encoder: self
                .current_segment
                .is_some()
                .then(|| self.sources.screen_encoder.health()),
            exclusions: self.sources.screen.exclusion_health(),
            storage: self.storage_fault.as_ref().map(|detail| StorageHealth {
                detail: detail.clone(),
            }),
            pause: self.state.pause_snapshot(now),
            views: Default::default(),
            pump_degraded: false,
            listener_faults: observer_model::ListenerFaults::default(),
            setup: self.setup.clone(),
            pause_save_error: self.pause_save_error.clone(),
            screenshots_state: None,
        }
    }

    /// Subscribe to ephemeral preview updates.
    pub fn preview_watch(&self) -> watch::Receiver<PreviewSnapshot> {
        self.preview_tx.subscribe()
    }

    /// Read the latest ephemeral preview snapshot.
    pub fn preview_snapshot(&self) -> PreviewSnapshot {
        self.preview.clone()
    }

    /// Update configured source choices and start-at-login preference from `setup`.
    /// Stores `setup` and reduces `SourceEnabled` for each kind without starting sources
    /// or clearing a pause.
    pub fn set_source_choices(&mut self, setup: SetupSnapshot) {
        if let Ok(mut auth) = self.setup_authority.lock() {
            auth.seed(&setup);
        }
        self.reduce(AppEvent::SourceEnabled {
            kind: SourceKind::Screen,
            enabled: setup.screen,
        });
        self.reduce(AppEvent::SourceEnabled {
            kind: SourceKind::SystemAudio,
            enabled: setup.system_audio,
        });
        self.reduce(AppEvent::SourceEnabled {
            kind: SourceKind::Mic,
            enabled: setup.mic,
        });
        self.activity_allowed = setup.desktop_activity_allowed;
        self.activity_through_pause = setup.desktop_activity_through_pause;
        self.reduce(AppEvent::SourceEnabled {
            kind: SourceKind::DesktopActivity,
            enabled: setup.desktop_activity,
        });
        let now_ms = self.clock.now_epoch_secs() * 1000;
        let closed = self.desktop_activity_scheduler.set_preferences(
            self.sources.desktop_activity.as_mut(),
            setup.desktop_activity_window_titles,
            setup.desktop_activity_page_addresses,
            now_ms,
        );
        for row in closed {
            self.append_activity_row(&row);
        }
        self.refresh_health();
    }

    /// Enable or disable a single source. For desktop activity, `enabled` is
    /// the owner's switch; activity then follows screen and the pause.
    pub fn set_source_enabled(&mut self, kind: SourceKind, enabled: bool) {
        if let Ok(mut auth) = self.setup_authority.lock() {
            auth.note_running(kind, enabled);
        }
        match kind {
            SourceKind::DesktopActivity => {
                self.activity_allowed = enabled;
                self.follow_desktop_activity();
            }
            SourceKind::Screen => {
                self.apply_source_enabled(kind, enabled);
                self.follow_desktop_activity();
            }
            SourceKind::SystemAudio | SourceKind::Mic => self.apply_source_enabled(kind, enabled),
        }
        self.fold_source_states();
        self.refresh_health();
    }

    /// Keep desktop activity on through the main pause and with screen off.
    pub fn set_desktop_activity_through_pause(&mut self, enabled: bool) {
        self.activity_through_pause = enabled;
        self.follow_desktop_activity();
        self.fold_source_states();
        self.refresh_health();
    }

    /// Desktop activity runs when the owner has not turned it off and screen
    /// is on, starting and pausing with it the way audio does; or, when the
    /// owner keeps it on through a pause, whenever the app runs.
    fn follow_desktop_activity(&mut self) {
        let kind = SourceKind::DesktopActivity;
        let wanted = observer_model::setup::desktop_activity_runs(
            self.activity_allowed,
            self.state.is_source_enabled(SourceKind::Screen),
            self.activity_through_pause,
        );
        if wanted != self.state.is_source_enabled(kind) {
            self.apply_source_enabled(kind, wanted);
            return;
        }
        if !wanted || !self.state.run_requested() || self.state.phase() != AppPhase::Paused {
            return;
        }
        let state = self.sources.desktop_activity.state();
        let breaker_open = self.is_breaker_open(kind);
        if self.activity_through_pause && !self.state.is_system_paused() {
            if state == SourceState::Inactive
                && !self.retry_at_epoch_secs.contains_key(&kind)
                && !breaker_open
            {
                self.ensure_segment_for_now();
                self.start_source(kind);
            }
        } else {
            self.retry_at_epoch_secs.remove(&kind);
            if state != SourceState::Inactive {
                self.stop_source(kind);
            }
        }
    }

    /// Desktop activity is on and keeps running through an owner pause (never a
    /// system lock or suspend pause).
    fn activity_runs_through_pause(&self) -> bool {
        !self.state.is_system_paused()
            && self.activity_through_pause
            && self.state.is_source_enabled(SourceKind::DesktopActivity)
    }

    fn source_may_start(&self, kind: SourceKind) -> bool {
        self.state.run_requested()
            && (self.state.phase() != AppPhase::Paused
                || (kind == SourceKind::DesktopActivity
                    && self.activity_through_pause
                    && !self.state.is_system_paused()))
    }

    fn is_breaker_open(&self, kind: SourceKind) -> bool {
        let source_open = self.lifecycles.get(&kind).is_some_and(|lifecycle| {
            matches!(lifecycle.breaker(), observer_lifecycle::BreakerState::Open)
        });
        if kind == SourceKind::Screen {
            source_open
                || matches!(
                    self.screen_encoder_lifecycle.breaker(),
                    observer_lifecycle::BreakerState::Open
                )
        } else {
            source_open
        }
    }

    fn active_screen_encoder_error(&self) -> Option<String> {
        let detail = self.sources.screen_encoder.last_error()?;
        let is_mismatch_only = self.current_segment.as_ref().is_some_and(|segment| {
            segment.screen_dimension_mismatch_detail.as_deref() == Some(detail.as_str())
        });
        (!is_mismatch_only).then_some(detail)
    }

    fn clear_screen_encoder_error(&mut self) {
        if self.active_screen_encoder_error().is_some() {
            if self
                .current_segment
                .as_ref()
                .is_some_and(|segment| segment.screen_encoder_open)
            {
                let _ = self.sources.screen_encoder.finalize();
                if let Some(segment) = &mut self.current_segment {
                    segment.screen_encoder_open = false;
                }
            }
            self.sources.screen_encoder.clear_error();
        }
    }

    fn reset_screen_encoder_lifecycle(&mut self) {
        self.screen_encoder_lifecycle.on_success();
        self.screen_encoder_recovery = ScreenEncoderRecovery::Healthy;
    }

    fn check_screen_encoder_encode_recovery(&mut self) {
        if let ScreenEncoderRecovery::AwaitingEncode(samples_at_fault) =
            self.screen_encoder_recovery
        {
            if self.active_screen_encoder_error().is_none()
                && self.sources.screen_encoder.health().samples_written > samples_at_fault
            {
                self.reset_screen_encoder_lifecycle();
            }
        }
    }

    fn apply_source_enabled(&mut self, kind: SourceKind, enabled: bool) {
        if !enabled {
            self.increment_generation(kind);
            self.stop_source(kind);
            if kind == SourceKind::Screen {
                self.clear_screen_encoder_error();
                self.reset_screen_encoder_lifecycle();
            }
            self.mark_source_success(kind);
            self.clear_source_preview(kind);
            self.reduce(AppEvent::SourceEnabled {
                kind,
                enabled: false,
            });
            self.apply_source_report(SourceReport {
                kind,
                state: SourceState::Inactive,
                device: None,
            });
        } else {
            if kind == SourceKind::Screen {
                self.clear_screen_encoder_error();
                self.reset_screen_encoder_lifecycle();
            }
            self.mark_source_success(kind);
            self.reduce(AppEvent::SourceEnabled {
                kind,
                enabled: true,
            });
            if self.source_may_start(kind) {
                self.ensure_segment_for_now();
                self.start_source(kind);
            }
        }
    }

    /// Clear all ephemeral preview levels and screen frames.
    pub fn clear_previews(&mut self) {
        let consumer_generation = self.proof.lock().map(|p| p.generation()).unwrap_or(0);
        self.preview = PreviewSnapshot {
            consumer_generation,
            ..Default::default()
        };
        self.last_mic_preview_us = None;
        self.last_sys_preview_us = None;
        self.last_screen_preview_100ns = None;
        let _ = self.preview_tx.send(self.preview.clone());
    }

    /// Clear ephemeral preview state for a single source.
    pub fn clear_source_preview(&mut self, kind: SourceKind) {
        let consumer_generation = self.proof.lock().map(|p| p.generation()).unwrap_or(0);
        let mut changed = self.preview.consumer_generation != consumer_generation;
        self.preview.consumer_generation = consumer_generation;
        match kind {
            SourceKind::Mic => {
                if self.preview.mic_level.take().is_some() {
                    changed = true;
                }
                self.last_mic_preview_us = None;
            }
            SourceKind::SystemAudio => {
                if self.preview.system_audio_level.take().is_some() {
                    changed = true;
                }
                self.last_sys_preview_us = None;
            }
            SourceKind::Screen => {
                if self.preview.screen_frame.take().is_some() {
                    changed = true;
                }
                self.last_screen_preview_100ns = None;
            }
            SourceKind::DesktopActivity => {}
        }
        if changed {
            let _ = self.preview_tx.send(self.preview.clone());
        }
    }

    fn increment_generation(&self, kind: SourceKind) {
        if let Some(gen) = self.generations.get(&kind) {
            gen.fetch_add(1, Ordering::SeqCst);
        }
    }

    /// Keep the owner's pause in `store` from now on, restoring one still held
    /// from before a restart. Call before [`Self::start`] so a held pause is in
    /// effect before any source can start. A timed pause whose deadline has
    /// passed is removed and does not apply.
    pub fn hold_owner_pause_in(&mut self, store: Box<dyn PauseStore>) {
        let now = self.clock.now_epoch_secs();
        let expires_at_epoch_secs = match store.load() {
            None => None,
            Some(HeldPause::UntilResumed) => Some(None),
            Some(HeldPause::Until(deadline)) if deadline > now => Some(Some(deadline)),
            Some(HeldPause::Until(_)) => {
                if let Err(error) = store.clear() {
                    tracing::warn!(target: "engine", %error, "could not remove an ended pause");
                }
                None
            }
        };
        if let Some(expires_at_epoch_secs) = expires_at_epoch_secs {
            tracing::info!(target: "engine", timed = expires_at_epoch_secs.is_some(), "owner pause restored");
            self.reduce(AppEvent::RequestedPause {
                reason: PauseReason::Operator,
                expires_at_epoch_secs,
            });
        }
        self.pause_store = Some(store);
        self.refresh_health();
    }

    /// Start enabled sources and open the current segment. Source start failures are
    /// folded into state and do not abort the engine. A pause in effect (an
    /// owner's pause restored at launch) holds: nothing starts until it ends.
    pub fn start(&mut self) {
        self.reduce(AppEvent::RequestedStart);
        self.adopt_current_segment();
        if self.state.phase() == AppPhase::Paused {
            if self.activity_runs_through_pause() {
                self.ensure_segment_for_now();
                self.start_source(SourceKind::DesktopActivity);
            }
            self.fold_source_states();
            self.refresh_health();
            return;
        }
        if self.state.any_source_enabled() {
            self.ensure_segment_for_now();
            for kind in [
                SourceKind::Screen,
                SourceKind::SystemAudio,
                SourceKind::Mic,
                SourceKind::DesktopActivity,
            ] {
                if self.state.is_source_enabled(kind) {
                    self.start_source(kind);
                }
            }
        }
        self.fold_source_states();
        self.refresh_health();
    }

    /// Stop every source and seal the current segment, when one is open.
    pub fn stop(&mut self) {
        self.retry_pause_save();
        self.rotate_segments(true);
        self.sources.screen.stop();
        self.sources.system_audio.stop();
        self.sources.mic.stop();
        let now_ms = self.clock.now_epoch_us() / 1000;
        let closed = self
            .desktop_activity_scheduler
            .close_all(self.sources.desktop_activity.as_mut(), now_ms);
        for row in closed {
            self.append_activity_row(&row);
        }
        self.sources.desktop_activity.stop();
        self.drain_events();
        self.flush_activity_queue();

        if let Some(segment) = self.current_segment.take() {
            self.seal_segment(segment);
        }
        self.clear_previews();
        self.fold_source_states();
        self.refresh_health();
    }

    /// Forward display changes to the screen source. Segment rotation stays
    /// clock-driven.
    pub fn on_display_changed(&mut self) {
        if self.private_input.is_some() || !self.state.is_source_enabled(SourceKind::Screen) {
            return;
        }
        self.clear_source_preview(SourceKind::Screen);
        self.sources.screen.on_display_changed();
    }

    /// Deterministic, host-testable unit of engine work.
    pub fn pump(&mut self) {
        self.drain_events();
        self.tick();
    }

    fn tick(&mut self) {
        self.auto_resume_if_due();
        self.retry_pause_save();
        self.rotate_if_needed();
        self.service_storage();
        self.retry_due_sources();
        self.pump_desktop_activity();
        self.fold_source_states();
        self.refresh_health_if_changed();
        self.pulse_screen_counter();
    }

    /// Production loop. Shutdown exits cleanly; source facts and health are
    /// refreshed on a one-second tick.
    pub async fn run(
        &mut self,
        mut shutdown: oneshot::Receiver<()>,
        mut command_rx: mpsc::UnboundedReceiver<EngineCommand>,
    ) -> EngineExit {
        let mut interval = tokio::time::interval(Duration::from_secs(1));
        loop {
            tokio::select! {
                _ = &mut shutdown => {
                    self.stop();
                    return EngineExit::Shutdown;
                }
                cmd = command_rx.recv() => {
                    match cmd {
                        Some(command) => self.apply_command(command),
                        None => return EngineExit::CommandChannelClosed,
                    }
                }
                event = self.rx.recv() => {
                    if let Some(event) = event {
                        self.handle_event(event);
                    } else {
                        return EngineExit::EventChannelClosed;
                    }
                }
                _ = interval.tick() => self.tick(),
            }
        }
    }

    /// Extend an open screen interval while the source is active and not held.
    /// Paused time, and a segment change, drop the unsaved tail instead of
    /// counting it. A pulse does not open an interval; a kept frame does.
    fn pulse_screen_counter(&mut self) {
        let Some(counters) = self.counters.clone() else {
            return;
        };
        let index = self
            .current_segment
            .as_ref()
            .map(|segment| segment.key.index);
        let counting = self.private_input.is_none()
            && index.is_some()
            && self.state.is_source_enabled(SourceKind::Screen)
            && self.should_be_capturing();
        let at = self.clock.now_monotonic_us();
        if !counting {
            counters.note_screen_held(index.unwrap_or(0), at);
            return;
        }
        let intake = Some(self.clock.now_epoch_secs() as i64);
        counters.pulse_screen(index.expect("counting"), at, intake);
    }

    fn reduce(&mut self, event: AppEvent) -> AppPhase {
        reduce(&mut self.state, event)
    }

    pub fn apply_command(&mut self, command: EngineCommand) {
        self.rotate_if_needed();
        let was_paused = self.state.phase() == AppPhase::Paused;
        let was_system_paused = self.state.is_system_paused();
        let owner_before = self.state.owner_pause();
        // A resume also restarts sources that faulted or tripped their breaker,
        // so it restarts capture even when nothing was paused.
        let restart = matches!(command, EngineCommand::Resume | EngineCommand::SystemResume);
        match command {
            EngineCommand::BeginPrivate { id, ready } => {
                if self.private_input.is_some()
                    || ready.is_closed()
                    || self
                        .state
                        .pause_snapshot(self.clock.now_epoch_secs())
                        .is_some_and(|p| p.away)
                {
                    return;
                }
                self.drain_events();
                for kind in [
                    SourceKind::Mic,
                    SourceKind::Screen,
                    SourceKind::DesktopActivity,
                ] {
                    self.stop_source(kind);
                    self.clear_source_preview(kind);
                }
                self.private_input = Some(id);
                self.fold_source_states();
                self.refresh_health();
                if ready.send(()).is_err() {
                    self.end_private(id);
                }
                return;
            }
            EngineCommand::EndPrivate(id) => {
                self.end_private(id);
                return;
            }
            EngineCommand::Pause {
                reason,
                duration_secs,
            } => {
                let now = self.clock.now_epoch_secs();
                let expires_at_epoch_secs = duration_secs.map(|d| now.saturating_add(d));
                self.reduce(AppEvent::RequestedPause {
                    reason,
                    expires_at_epoch_secs,
                });
            }
            EngineCommand::Resume => {
                self.reduce(AppEvent::RequestedResume);
            }
            EngineCommand::SystemResume => {
                self.reduce(AppEvent::SystemResumed);
            }
            EngineCommand::TogglePause => {
                if was_paused {
                    self.reduce(AppEvent::RequestedResume);
                } else {
                    self.reduce(AppEvent::RequestedPause {
                        reason: PauseReason::Operator,
                        expires_at_epoch_secs: None,
                    });
                }
            }
            EngineCommand::DisplayChanged => {
                self.on_display_changed();
            }
            EngineCommand::SetSourceEnabled { kind, enabled } => {
                self.set_source_enabled(kind, enabled);
                return;
            }
            EngineCommand::SetDesktopActivityPreferences {
                window_titles,
                page_addresses,
            } => {
                let now_ms = self.clock.now_epoch_us() / 1000;
                let closed = self.desktop_activity_scheduler.set_preferences(
                    self.sources.desktop_activity.as_mut(),
                    window_titles,
                    page_addresses,
                    now_ms,
                );
                for row in closed {
                    self.append_activity_row(&row);
                }
                self.refresh_health();
                return;
            }
            EngineCommand::SetDesktopActivityThroughPause { enabled } => {
                self.set_desktop_activity_through_pause(enabled);
                return;
            }
            EngineCommand::RetryDesktopActivity => {
                if self.desktop_activity_may_run() {
                    self.ensure_segment_for_now();
                    self.stop_source(SourceKind::DesktopActivity);
                    self.mark_source_success(SourceKind::DesktopActivity);
                    self.source_reports.insert(
                        SourceKind::DesktopActivity,
                        SourceReport {
                            kind: SourceKind::DesktopActivity,
                            state: SourceState::Inactive,
                            device: None,
                        },
                    );
                    self.start_source(SourceKind::DesktopActivity);
                    self.fold_source_states();
                    self.refresh_health();
                }
                return;
            }
            EngineCommand::ClearPreviews => {
                self.clear_previews();
                return;
            }
        }
        self.settle_pause(was_paused, was_system_paused, restart, owner_before);
        self.refresh_health();
    }

    /// Act on a pause change: stop capture when a pause began, restart it when
    /// the last pause ended (or on `restart` when nothing is paused), stop/restart
    /// desktop activity across lock/suspend transitions even while owner-paused,
    /// and record the owner's pause when it changed.
    fn settle_pause(
        &mut self,
        was_paused: bool,
        was_system_paused: bool,
        restart: bool,
        owner_before: Option<OwnerPause>,
    ) {
        let paused = self.state.phase() == AppPhase::Paused;
        let is_system_paused = self.state.is_system_paused();
        if paused && !was_paused {
            // A pause must actually stop capture, not merely relabel the
            // phase: stop every source so nothing is gathered while paused.
            // The open segment stays incomplete until a boundary or stop.
            self.pause_capture();
        } else if !paused && (was_paused || restart) {
            self.resume_capture();
        } else if paused && was_paused {
            if is_system_paused && !was_system_paused {
                let now_ms = self.clock.now_epoch_us() / 1000;
                let closed = self
                    .desktop_activity_scheduler
                    .close_all(self.sources.desktop_activity.as_mut(), now_ms);
                for row in closed {
                    self.append_activity_row(&row);
                }
                self.sources.desktop_activity.stop();
                self.retry_at_epoch_secs
                    .remove(&SourceKind::DesktopActivity);
                self.fold_source_states();
            } else if !is_system_paused && was_system_paused && self.activity_runs_through_pause() {
                self.ensure_segment_for_now();
                self.start_source(SourceKind::DesktopActivity);
                self.fold_source_states();
            }
        }
        let owner = self.state.owner_pause();
        if owner != owner_before {
            self.record_owner_pause(owner);
        }
    }

    fn retry_pause_save(&mut self) {
        if self.pause_save_error.is_some() {
            self.record_owner_pause(self.state.owner_pause());
        }
    }

    fn record_owner_pause(&mut self, owner: Option<OwnerPause>) {
        let Some(store) = &self.pause_store else {
            return;
        };
        let result = match owner {
            Some(OwnerPause {
                expires_at_epoch_secs: Some(deadline),
            }) => store.save(HeldPause::Until(deadline)),
            Some(OwnerPause {
                expires_at_epoch_secs: None,
            }) => store.save(HeldPause::UntilResumed),
            None => store.clear(),
        };
        let failed = result.err().map(|error| error.to_string());
        if failed != self.pause_save_error {
            if let Some(error) = &failed {
                tracing::warn!(target: "engine", %error, "could not record the owner pause");
            }
            self.pause_save_error = failed;
        }
    }

    /// Stop all sources so capture truly halts while paused. The open segment
    /// stays incomplete and is sealed only at a boundary or stop.
    fn pause_capture(&mut self) {
        self.sources.screen.stop();
        self.sources.system_audio.stop();
        self.sources.mic.stop();
        self.rotate_segments(true);
        if !self.activity_runs_through_pause() {
            let now_ms = self.clock.now_epoch_us() / 1000;
            let closed = self
                .desktop_activity_scheduler
                .close_all(self.sources.desktop_activity.as_mut(), now_ms);
            for row in closed {
                self.append_activity_row(&row);
            }
            self.sources.desktop_activity.stop();
        }
        self.drain_events();
        if self.activity_runs_through_pause() {
            self.retry_at_epoch_secs
                .retain(|kind, _| *kind == SourceKind::DesktopActivity);
        } else {
            self.retry_at_epoch_secs.clear();
        }
        self.clear_screen_encoder_error();
        self.reset_screen_encoder_lifecycle();
        self.write_stalled = false;
        self.attempt_clear_storage();
        self.clear_previews();
        self.fold_source_states();
    }

    /// Re-open the current segment and restart every source. The inverse of
    /// [`Self::pause_capture`], used by both an explicit resume and auto-resume.
    fn resume_capture(&mut self) {
        self.retry_at_epoch_secs.clear();
        for lifecycle in self.lifecycles.values_mut() {
            lifecycle.on_success();
        }
        self.source_reports.clear();
        self.clear_screen_encoder_error();
        self.reset_screen_encoder_lifecycle();
        if !self.state.any_source_enabled() {
            self.fold_source_states();
            return;
        }
        self.ensure_segment_for_now();
        for kind in [
            SourceKind::Screen,
            SourceKind::SystemAudio,
            SourceKind::Mic,
            SourceKind::DesktopActivity,
        ] {
            // Activity kept on through the pause is already running.
            if kind == SourceKind::DesktopActivity
                && self.sources.desktop_activity.state() == SourceState::Active
            {
                continue;
            }
            if self.state.is_source_enabled(kind) {
                self.start_source(kind);
            }
        }
        self.fold_source_states();
    }

    /// Auto-resume when a duration-bounded pause has reached its deadline.
    /// Capture restarts only if no lock/suspend pause is also in effect.
    fn auto_resume_if_due(&mut self) {
        if self.state.pause_due_to_expire(self.clock.now_epoch_secs()) {
            let was_system_paused = self.state.is_system_paused();
            let owner_before = self.state.owner_pause();
            self.reduce(AppEvent::OwnerPauseExpired);
            self.settle_pause(true, was_system_paused, false, owner_before);
        }
    }

    fn ensure_segment_for_now(&mut self) {
        self.rotate_if_needed();
        if self.current_segment.is_none() {
            self.open_current_segment();
        }
    }

    fn open_segment_key(&mut self, key: observer_model::SegmentKey) {
        if self.current_segment.is_some() {
            return;
        }
        let dir = match self.segment_fs.open_incomplete(key) {
            Ok(dir) => dir,
            Err(error) => {
                self.note_storage_fault(format!("{error:?}"));
                return;
            }
        };
        self.attach_segment(key, dir);
        self.attempt_clear_storage();
    }

    fn open_current_segment(&mut self) {
        let now = self.clock.now_epoch_secs();
        let key = segment_for(now, self.config.segment_secs);
        self.open_segment_key(key);
    }

    fn adopt_current_segment(&mut self) {
        if self.current_segment.is_some() {
            return;
        }
        let key = segment_for(self.clock.now_epoch_secs(), self.config.segment_secs);
        match self.segment_fs.existing_incomplete(key) {
            Ok(Some(dir)) => self.attach_segment(key, dir),
            Ok(None) => {}
            Err(error) => self.note_storage_fault(format!("{error:?}")),
        }
    }

    fn attach_segment(&mut self, key: observer_model::SegmentKey, dir: String) {
        self.current_segment = Some(OpenSegment {
            key,
            dir,
            opened_epoch_secs: self.clock.now_epoch_secs(),
            opened_monotonic_us: self.clock.now_monotonic_us(),
            boundary_offset_us: self
                .clock
                .now_epoch_us()
                .saturating_sub(key.boundary_epoch_secs.saturating_mul(1_000_000)),
            screen_chunks: 0,
            screen_encoder_open: false,
            screen_dimension_mismatch_detail: None,
        });
        self.flush_activity_queue();
    }

    fn drain_events(&mut self) {
        while let Ok(event) = self.rx.try_recv() {
            self.handle_event(event);
        }
    }

    fn handle_event(&mut self, event: CaptureEvent) {
        if self.private_input.is_some()
            && !matches!(event, CaptureEvent::Audio(SourceKind::SystemAudio, ..))
        {
            return;
        }
        match event {
            CaptureEvent::Audio(kind, admission, chunk) => {
                let current_gen = self
                    .generations
                    .get(&kind)
                    .map(|g| g.load(Ordering::SeqCst))
                    .unwrap_or(0);
                if admission.source_generation != current_gen
                    || admission.stream_generation
                        != self.sink.streams[&kind].load(Ordering::SeqCst)
                {
                    return;
                }
                if !self.state.is_source_enabled(kind) {
                    return;
                }
                let st = self.source_state(kind);
                if matches!(
                    st,
                    SourceState::Inactive
                        | SourceState::NoInputDevice
                        | SourceState::Faulted { .. }
                ) {
                    self.clear_source_preview(kind);
                    return;
                }
                self.update_audio_preview(kind, &chunk, admission.proof_generation);
                self.write_audio_chunk(chunk);
            }
            CaptureEvent::Screen(admission, frame) => {
                let current_gen = self
                    .generations
                    .get(&SourceKind::Screen)
                    .map(|g| g.load(Ordering::SeqCst))
                    .unwrap_or(0);
                if admission.source_generation != current_gen
                    || admission.stream_generation
                        != self.sink.streams[&SourceKind::Screen].load(Ordering::SeqCst)
                {
                    return;
                }
                if !self.state.is_source_enabled(SourceKind::Screen) {
                    return;
                }
                let st = self.source_state(SourceKind::Screen);
                if matches!(
                    st,
                    SourceState::Inactive
                        | SourceState::NoInputDevice
                        | SourceState::Faulted { .. }
                ) {
                    self.clear_source_preview(SourceKind::Screen);
                    return;
                }
                self.update_screen_preview(&frame, admission.proof_generation);
                self.encode_screen_frame(frame);
            }
            CaptureEvent::ScreenHeld(admission) => {
                let current_gen = self
                    .generations
                    .get(&SourceKind::Screen)
                    .map(|g| g.load(Ordering::SeqCst))
                    .unwrap_or(0);
                if admission.source_generation != current_gen
                    || admission.stream_generation
                        != self.sink.streams[&SourceKind::Screen].load(Ordering::SeqCst)
                {
                    return;
                }
                if !self.state.is_source_enabled(SourceKind::Screen) || !self.should_be_capturing()
                {
                    return;
                }
                let st = self.source_state(SourceKind::Screen);
                if matches!(
                    st,
                    SourceState::Inactive
                        | SourceState::NoInputDevice
                        | SourceState::Faulted { .. }
                ) {
                    return;
                }
                let at = self.clock.now_monotonic_us();
                if let Some(counters) = &self.counters {
                    counters.note_screen_held(0, at);
                }
            }
        }
    }

    fn write_audio_chunk(&mut self, mut chunk: CaptureChunk) {
        let Some(segment) = self.current_segment.as_ref() else {
            return;
        };
        let index = segment.key.index;
        let key = segment.key;
        if let Some(at_us) = chunk.at_us {
            chunk.at_us = Some(
                segment
                    .boundary_offset_us
                    .saturating_add(at_us.saturating_sub(segment.opened_monotonic_us)),
            );
        }
        let at_us = chunk.at_us;
        let source = chunk.source;
        let bytes = chunk.data.len() as u64;
        if let Some(format) = chunk.format {
            let rate = source_counters::pcm_byte_rate(
                format.sample_rate_hz,
                format.channels,
                format.bits_per_sample,
            );
            if rate > 0 {
                self.audio_byte_rate.insert(source, rate);
            }
        }

        match self.segment_fs.write_chunk(key, &chunk) {
            Ok(()) => {
                if self.write_stalled {
                    self.write_stalled = false;
                    self.attempt_clear_storage();
                }
                if let Some(start) = at_us {
                    let rate = self.audio_byte_rate.get(&source).copied().unwrap_or(0);
                    if let Some(dur) = bytes
                        .saturating_mul(1_000_000)
                        .checked_div(rate)
                        .filter(|dur| *dur > 0)
                    {
                        let intake = Some(self.clock.now_epoch_secs() as i64);
                        if let Some(counters) = &self.counters {
                            counters.add_audio_span(
                                index,
                                start,
                                start.saturating_add(dur),
                                intake,
                            );
                        }
                    }
                }
            }
            Err(error) => {
                self.write_stalled = true;
                self.note_storage_fault(format!("{error:?}"));
            }
        }
    }

    fn encode_screen_frame(&mut self, frame: ScreenFrame) {
        if (self.retry_at_epoch_secs.contains_key(&SourceKind::Screen)
            && !matches!(
                self.screen_encoder_recovery,
                ScreenEncoderRecovery::AwaitingFinalize
            ))
            || self.is_breaker_open(SourceKind::Screen)
        {
            return;
        }
        let Some((needs_open, dir)) = self.current_segment.as_mut().map(|segment| {
            segment.screen_chunks = segment.screen_chunks.saturating_add(1);
            (!segment.screen_encoder_open, segment.dir.clone())
        }) else {
            return;
        };

        if needs_open {
            // Display/resolution changes need no separate engine mechanism:
            // lazy open derives the next segment's native dimensions from its
            // first screen frame after WGC has restarted.
            if let Err(error) = self
                .sources
                .screen_encoder
                .open(&dir, frame.width, frame.height)
            {
                self.screen_encoder_recovery = ScreenEncoderRecovery::AwaitingEncode(
                    self.sources.screen_encoder.health().samples_written,
                );
                self.apply_encoder_error(error);
                return;
            }
            if let Some(segment) = self.current_segment.as_mut() {
                segment.screen_encoder_open = true;
            }
        }

        if let Err(error) = self.sources.screen_encoder.encode_frame(&frame) {
            if error.kind == observer_model::EncoderErrorKind::InvalidFrameDimensions {
                // Mid-segment display/resolution change: drop mismatched frames until
                // the next segment rotation without finalizing or overwriting the intact
                // partial recording in this segment directory.
                if let Some(segment) = self.current_segment.as_mut() {
                    segment.screen_dimension_mismatch_detail = Some(error.detail);
                }
                return;
            }
            self.screen_encoder_recovery = ScreenEncoderRecovery::AwaitingEncode(
                self.sources.screen_encoder.health().samples_written,
            );
            self.apply_encoder_error(error);
            return;
        }
        self.check_screen_encoder_encode_recovery();
        let index = self
            .current_segment
            .as_ref()
            .map(|segment| segment.key.index);
        let Some(index) = index else {
            return;
        };
        let at = self.clock.now_monotonic_us();
        let intake = Some(self.clock.now_epoch_secs() as i64);
        if let Some(counters) = &self.counters {
            counters.note_screen_kept(index, at, 0, intake);
        }
    }

    fn rotate_if_needed(&mut self) {
        self.rotate_segments(false);
    }

    fn rotate_segments(&mut self, closing: bool) {
        let now = self.clock.now_epoch_secs();
        while let Some(current) = self.current_segment.as_ref() {
            if !should_rotate(current.key, now, self.config.segment_secs) {
                break;
            }

            if now < current.key.boundary_epoch_secs {
                // A backward clock step cannot be reached by advancing boundaries.
                // End old intervals at their own start, then require a fresh probe.
                let rows = self.desktop_activity_scheduler.close_all(
                    self.sources.desktop_activity.as_mut(),
                    now.saturating_mul(1000),
                );
                for row in rows {
                    self.append_activity_row(&row);
                }
                self.sources.desktop_activity.stop();
                let old = self.current_segment.take().expect("current checked above");
                self.seal_segment(old);
                if closing || self.segment_wanted() {
                    self.open_segment_key(segment_for(now, self.config.segment_secs));
                }
                break;
            }

            let next_boundary_secs = current.key.boundary_epoch_secs + self.config.segment_secs;
            let boundary_ms = next_boundary_secs * 1000;
            let closed = self.desktop_activity_scheduler.on_boundary(boundary_ms);
            for row in closed {
                self.append_activity_row(&row);
            }

            let old_segment = self.current_segment.take().expect("current checked above");
            self.seal_segment(old_segment);

            if closing || self.segment_wanted() {
                let next_key = segment_for(next_boundary_secs, self.config.segment_secs);
                self.open_segment_key(next_key);
            } else {
                break;
            }
        }
    }

    fn finalize_screen_encoder(
        &mut self,
        mismatch_detail: Option<&str>,
    ) -> Result<(), EncoderError> {
        match self.sources.screen_encoder.finalize() {
            Ok(()) => {
                if mismatch_detail.is_some()
                    && self.sources.screen_encoder.last_error().as_deref() == mismatch_detail
                {
                    self.sources.screen_encoder.clear_error();
                }
                if self.screen_encoder_recovery == ScreenEncoderRecovery::AwaitingFinalize
                    && self.sources.screen_encoder.last_error().is_none()
                {
                    self.reset_screen_encoder_lifecycle();
                }
                Ok(())
            }
            Err(error) => {
                if self.state.is_source_enabled(SourceKind::Screen) {
                    self.screen_encoder_recovery = ScreenEncoderRecovery::AwaitingFinalize;
                    self.apply_encoder_error(error.clone());
                } else {
                    self.sources.screen_encoder.clear_error();
                    self.reset_screen_encoder_lifecycle();
                    self.retry_at_epoch_secs.remove(&SourceKind::Screen);
                }
                Err(error)
            }
        }
    }

    fn video_end_for_finalized_segment(&self, segment: &OpenSegment) -> Option<f64> {
        segment
            .screen_encoder_open
            .then(|| self.sources.screen_encoder.video_end_secs())
            .flatten()
    }

    fn should_be_capturing(&self) -> bool {
        !matches!(self.state.phase(), AppPhase::Idle | AppPhase::Paused)
    }

    /// A segment stays open while any source runs, including desktop activity
    /// kept on through a pause.
    fn segment_wanted(&self) -> bool {
        (self.should_be_capturing() && self.state.any_source_enabled())
            || (self.state.run_requested() && self.activity_runs_through_pause())
    }

    fn desktop_activity_may_run(&self) -> bool {
        if self.private_input.is_some() || self.state.is_system_paused() {
            return false;
        }
        if !self.state.is_source_enabled(SourceKind::DesktopActivity) {
            return false;
        }
        if self.state.phase() == AppPhase::Paused {
            self.state.run_requested() && self.activity_through_pause
        } else {
            self.should_be_capturing()
        }
    }

    fn storage_healthy(&self) -> bool {
        self.pending_seals.is_empty()
            && !self.write_stalled
            && self.pending_activity_rows.is_empty()
            && !(self.should_be_capturing() && self.current_segment.is_none())
    }

    fn note_storage_fault(&mut self, detail: String) {
        tracing::warn!(target: "storage", detail = %detail, "segment storage fault");
        self.storage_fault = Some(detail);
        self.reduce(AppEvent::StorageFaultChanged(true));
    }

    fn clear_storage_fault(&mut self) {
        self.storage_fault = None;
        self.storage_retry_at = None;
        self.storage_lifecycle.on_success();
        self.reduce(AppEvent::StorageFaultChanged(false));
    }

    fn attempt_clear_storage(&mut self) {
        if self.storage_fault.is_some() && self.storage_healthy() {
            self.clear_storage_fault();
        }
    }

    fn seal_segment(&mut self, segment: OpenSegment) {
        // A never-opened encoder has no writer to finish. An opened writer
        // publishes only on success, so other inputs can still be sealed.
        let video_ok = !segment.screen_encoder_open
            || self
                .finalize_screen_encoder(segment.screen_dimension_mismatch_detail.as_deref())
                .is_ok();
        if video_ok
            || self.segment_fs.has_sealable_media(segment.key)
            || self
                .pending_activity_rows
                .iter()
                .any(|row| row.key == segment.key)
        {
            let video_end = if video_ok {
                self.video_end_for_finalized_segment(&segment)
            } else {
                None
            };
            if self
                .pending_activity_rows
                .iter()
                .any(|row| row.key == segment.key)
            {
                self.pending_seals.insert(segment.key, video_end);
                self.note_storage_fault("activity rows await durable write before sealing".into());
                self.renew_artifact_id();
                return;
            }
            if let Err(error) = self.segment_fs.finalize(segment.key, video_end) {
                self.pending_seals.insert(segment.key, video_end);
                self.note_storage_fault(format!("{error:?}"));
            } else {
                self.pending_seals.remove(&segment.key);
                self.committed_activity_lens
                    .retain(|(entry_key, _), _| *entry_key != segment.key);
                self.renew_artifact_id();
                self.attempt_clear_storage();
            }
        }
    }

    fn service_storage(&mut self) {
        if self.storage_fault.is_none() {
            return;
        }

        let now = self.clock.now_epoch_secs();
        let retry_due = self.storage_retry_at.is_none_or(|retry_at| now >= retry_at);
        if retry_due {
            self.flush_activity_queue();
            let pending: Vec<_> = self
                .pending_seals
                .iter()
                .map(|(key, video_end)| (*key, *video_end))
                .collect();
            for (key, video_end) in pending {
                if self
                    .current_segment
                    .as_ref()
                    .is_some_and(|segment| segment.key == key)
                    || self.pending_activity_rows.iter().any(|row| row.key == key)
                {
                    continue;
                }
                match self.segment_fs.finalize(key, video_end) {
                    Ok(()) => {
                        self.pending_seals.remove(&key);
                        self.committed_activity_lens
                            .retain(|(entry_key, _), _| *entry_key != key);
                        self.renew_artifact_id();
                    }
                    Err(error) => {
                        self.note_storage_fault(format!("{error:?}"));
                    }
                }
            }

            if self.should_be_capturing()
                && self.state.any_source_enabled()
                && self.current_segment.is_none()
            {
                self.open_current_segment();
            }
        }

        if self.storage_healthy() {
            self.clear_storage_fault();
        } else if retry_due {
            let delay_secs = match self.storage_lifecycle.on_failure() {
                RetryDecision::RetryAfter(delay) => delay.as_secs(),
                RetryDecision::GiveUp => {
                    // Storage uses u32::MAX as a practical never-open breaker; keep retrying anyway.
                    Self::storage_backoff_config().max.as_secs()
                }
            };
            self.storage_retry_at = Some(now.saturating_add(delay_secs));
        }
    }

    fn source_state(&self, kind: SourceKind) -> SourceState {
        if self.private_input.is_some() && kind != SourceKind::SystemAudio {
            return SourceState::Inactive;
        }
        match kind {
            SourceKind::Mic => self.sources.mic.state(),
            SourceKind::SystemAudio => self.sources.system_audio.state(),
            SourceKind::Screen => self.sources.screen.state(),
            SourceKind::DesktopActivity => {
                if !self.desktop_activity_scheduler.is_exclusion_available() {
                    SourceState::Faulted {
                        reason: ErrorReason::PolicyUnavailable,
                        detail: String::new(),
                    }
                } else {
                    self.sources.desktop_activity.state()
                }
            }
        }
    }

    fn fold_source_states(&mut self) {
        if let Some(detail) = self.active_screen_encoder_error() {
            if !self.state.is_source_enabled(SourceKind::Screen) {
                self.clear_screen_encoder_error();
                self.reset_screen_encoder_lifecycle();
                self.retry_at_epoch_secs.remove(&SourceKind::Screen);
                self.apply_source_report(SourceReport {
                    kind: SourceKind::Screen,
                    state: SourceState::Inactive,
                    device: None,
                });
            } else {
                if self.screen_encoder_recovery == ScreenEncoderRecovery::Healthy {
                    self.screen_encoder_recovery = ScreenEncoderRecovery::AwaitingEncode(
                        self.sources.screen_encoder.health().samples_written,
                    );
                }
                self.apply_encoder_fault(detail, false);
            }
        } else if matches!(
            self.screen_encoder_lifecycle.breaker(),
            observer_lifecycle::BreakerState::Open
        ) && self.state.is_source_enabled(SourceKind::Screen)
            && self.source_may_start(SourceKind::Screen)
            && self.private_input.is_none()
        {
            if let Some(SourceState::Faulted { detail, .. }) = self
                .source_reports
                .get(&SourceKind::Screen)
                .map(|r| r.state.clone())
            {
                self.apply_encoder_fault(detail, false);
            }
        } else {
            self.check_screen_encoder_encode_recovery();
            self.apply_source_report(SourceReport {
                kind: SourceKind::Screen,
                state: self.source_state(SourceKind::Screen),
                device: None,
            });
        }
        let reports = [
            SourceReport {
                kind: SourceKind::SystemAudio,
                state: self.source_state(SourceKind::SystemAudio),
                device: None,
            },
            SourceReport {
                kind: SourceKind::Mic,
                state: self.source_state(SourceKind::Mic),
                device: None,
            },
            SourceReport {
                kind: SourceKind::DesktopActivity,
                state: self.source_state(SourceKind::DesktopActivity),
                device: None,
            },
        ];

        for report in reports {
            self.apply_source_report(report);
        }
    }

    pub fn set_exclusion_rules(&mut self, rules: observer_exclusion::ExclusionRules) {
        let now_ms = self.clock.now_epoch_us() / 1000;
        let closed = self.desktop_activity_scheduler.set_exclusion_rules(
            self.sources.desktop_activity.as_mut(),
            rules,
            now_ms,
        );
        for row in closed {
            self.append_activity_row(&row);
        }
    }

    fn generate_artifact_id(&self) -> String {
        static ARTIFACT_COUNTER: std::sync::atomic::AtomicU64 =
            std::sync::atomic::AtomicU64::new(1);
        let count = ARTIFACT_COUNTER.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64;
        let id_val = nanos ^ (std::process::id() as u64).rotate_left(16) ^ count;
        format!("{:016x}", id_val)
    }

    pub fn renew_artifact_id(&mut self) {
        self.desktop_activity_scheduler.artifact_id = self.generate_artifact_id();
        self.activity_batch_written = false;
    }

    fn ensure_unique_artifact_id(&mut self, key: observer_model::SegmentKey) {
        let dir_path_buf = match self.current_segment.as_ref() {
            Some(s) => std::path::PathBuf::from(&s.dir),
            None => return,
        };
        let sealed_dir = dir_path_buf.parent().map(|p| p.join(key.index.to_string()));

        for _ in 0..100 {
            let file_name = desktop_activity::activity_file_name(
                key.boundary_epoch_secs,
                0,
                &self.desktop_activity_scheduler.artifact_id,
                self.config.segment_secs,
            );
            let in_incomplete = dir_path_buf.join(&file_name).exists();
            let in_sealed = sealed_dir
                .as_ref()
                .map(|p| p.join(&file_name).exists())
                .unwrap_or(false);
            if in_incomplete || in_sealed {
                self.renew_artifact_id();
            } else {
                break;
            }
        }
    }

    fn append_activity_row(&mut self, row: &DesktopActivityRow) {
        let line = match row.to_jsonl_line() {
            Ok(line) => line,
            Err(error) => {
                tracing::warn!(target: "engine", %error, "could not serialize desktop activity row");
                return;
            }
        };
        let key = segment_for(row.ts / 1000, self.config.segment_secs);
        if !self.activity_batch_written {
            self.ensure_unique_artifact_id(key);
            self.activity_batch_written = true;
        }

        let file_name = desktop_activity::activity_file_name(
            key.boundary_epoch_secs,
            0,
            &self.desktop_activity_scheduler.artifact_id,
            self.config.segment_secs,
        );
        let committed_len_entry = self
            .committed_activity_lens
            .entry((key, file_name.clone()))
            .or_insert(0);
        let committed_len = *committed_len_entry;
        *committed_len_entry += line.len() as u64;

        self.pending_activity_rows.push_back(PendingActivityRow {
            key,
            file_name,
            line,
            committed_len,
        });
        self.flush_activity_queue();
    }

    fn flush_activity_queue(&mut self) {
        if self.pending_activity_rows.is_empty() {
            return;
        }

        while let Some(pending) = self.pending_activity_rows.front() {
            match self.segment_fs.append_activity(
                pending.key,
                &pending.file_name,
                &pending.line,
                pending.committed_len,
            ) {
                Ok(()) => {
                    self.pending_activity_rows.pop_front();
                }
                Err(error) => {
                    self.note_storage_fault(format!("{error:?}"));
                    return;
                }
            }
        }

        if self.pending_activity_rows.is_empty() {
            self.attempt_clear_storage();
        }
    }

    fn pump_desktop_activity(&mut self) {
        if !self.desktop_activity_may_run() {
            return;
        }
        let breaker_open = self.is_breaker_open(SourceKind::DesktopActivity);
        let mut state = self.sources.desktop_activity.state();
        if state == SourceState::Inactive
            && !self
                .retry_at_epoch_secs
                .contains_key(&SourceKind::DesktopActivity)
            && !breaker_open
        {
            self.start_source(SourceKind::DesktopActivity);
            state = self.sources.desktop_activity.state();
        }
        let now_ms = self.clock.now_epoch_us() / 1000;
        if state != SourceState::Active {
            let rows = self
                .desktop_activity_scheduler
                .source_unavailable(self.sources.desktop_activity.as_mut(), now_ms);
            for row in rows {
                self.append_activity_row(&row);
            }
            return;
        }
        let rows = self
            .desktop_activity_scheduler
            .poll_and_step(self.sources.desktop_activity.as_mut(), now_ms);
        for row in rows {
            self.append_activity_row(&row);
        }
    }

    fn is_absorbing_transient_fault(&self, kind: SourceKind, state: &SourceState) -> bool {
        matches!(
            state,
            SourceState::Faulted { reason, .. }
                if !matches!(
                    reason,
                    ErrorReason::AccessDenied | ErrorReason::PolicyUnavailable
                )
        ) && self.retry_at_epoch_secs.contains_key(&kind)
            && !self.is_breaker_open(kind)
    }

    fn projected_source_report(&self, report: &SourceReport) -> SourceReport {
        if self.is_absorbing_transient_fault(report.kind, &report.state) {
            SourceReport {
                kind: report.kind,
                state: SourceState::Inactive,
                device: report.device.clone(),
            }
        } else {
            report.clone()
        }
    }

    fn apply_source_report(&mut self, mut report: SourceReport) {
        if matches!(
            report.state,
            SourceState::Inactive | SourceState::NoInputDevice | SourceState::Faulted { .. }
        ) {
            self.clear_source_preview(report.kind);
        }
        let previous = self
            .source_reports
            .get(&report.kind)
            .map(|r| r.state.clone());
        let breaker_open = self.is_breaker_open(report.kind);
        if matches!(report.state, SourceState::Inactive)
            && breaker_open
            && matches!(previous, Some(SourceState::Faulted { .. }))
            && self.state.is_source_enabled(report.kind)
            && self.source_may_start(report.kind)
            && (self.private_input.is_none() || report.kind == SourceKind::SystemAudio)
        {
            if let Some(prev) = previous.clone() {
                report.state = prev;
            }
        }
        self.handle_fault_transition(report.kind, previous.as_ref(), &mut report.state, false);
        if matches!(
            report.state,
            SourceState::Active | SourceState::NoInputDevice
        ) {
            self.mark_source_success(report.kind);
        }

        self.source_reports.insert(report.kind, report.clone());
        let projected = self.projected_source_report(&report);
        self.reduce(AppEvent::SourceUpdated(projected));
    }

    fn apply_encoder_error(&mut self, error: EncoderError) {
        self.apply_encoder_fault(error.detail, true);
    }

    fn apply_encoder_fault(&mut self, mut detail: String, force_failure: bool) {
        if !self.state.is_source_enabled(SourceKind::Screen) {
            self.clear_screen_encoder_error();
            self.reset_screen_encoder_lifecycle();
            self.retry_at_epoch_secs.remove(&SourceKind::Screen);
            return;
        }
        self.clear_source_preview(SourceKind::Screen);
        let previous = self
            .source_reports
            .get(&SourceKind::Screen)
            .map(|r| r.state.clone());
        let entering_fault = !matches!(previous, Some(SourceState::Faulted { .. }));
        let retry_pending = self.retry_at_epoch_secs.contains_key(&SourceKind::Screen);
        let breaker_open = self.is_breaker_open(SourceKind::Screen);
        if breaker_open {
            self.retry_at_epoch_secs.remove(&SourceKind::Screen);
            Self::mark_breaker_open(&mut detail);
        } else if (force_failure || entering_fault) && !retry_pending {
            match self.screen_encoder_lifecycle.on_failure() {
                RetryDecision::RetryAfter(delay) => {
                    let retry_at = self.clock.now_epoch_secs().saturating_add(delay.as_secs());
                    self.retry_at_epoch_secs
                        .insert(SourceKind::Screen, retry_at);
                }
                RetryDecision::GiveUp => {
                    self.retry_at_epoch_secs.remove(&SourceKind::Screen);
                    Self::mark_breaker_open(&mut detail);
                }
            }
        }
        let report = SourceReport {
            kind: SourceKind::Screen,
            state: SourceState::Faulted {
                reason: ErrorReason::WriteFailed,
                detail,
            },
            device: None,
        };
        self.source_reports
            .insert(SourceKind::Screen, report.clone());
        let projected = self.projected_source_report(&report);
        self.reduce(AppEvent::SourceUpdated(projected));
    }

    fn apply_source_error(&mut self, kind: SourceKind, error: SourceError) {
        self.clear_source_preview(kind);
        let mut state = SourceState::Faulted {
            reason: error.reason,
            detail: error.detail,
        };
        let previous = self.source_reports.get(&kind).map(|r| r.state.clone());
        self.handle_fault_transition(kind, previous.as_ref(), &mut state, true);
        let report = SourceReport {
            kind,
            state,
            device: None,
        };
        self.source_reports.insert(kind, report.clone());
        let projected = self.projected_source_report(&report);
        self.reduce(AppEvent::SourceUpdated(projected));
    }

    fn handle_fault_transition(
        &mut self,
        kind: SourceKind,
        previous: Option<&SourceState>,
        current: &mut SourceState,
        force_failure: bool,
    ) {
        let SourceState::Faulted { reason, detail } = current else {
            return;
        };
        // A refused permission or unavailable exclusion policy is lifted by the
        // owner, not by a restart; never feed either into the retry breaker.
        if matches!(
            reason,
            ErrorReason::AccessDenied | ErrorReason::PolicyUnavailable
        ) {
            return;
        }

        if self.is_breaker_open(kind) {
            self.retry_at_epoch_secs.remove(&kind);
            Self::mark_breaker_open(detail);
            return;
        }

        let entering_fault = !matches!(previous, Some(SourceState::Faulted { .. }));
        let should_record_failure = force_failure || entering_fault;

        if should_record_failure {
            let decision = self
                .lifecycles
                .get_mut(&kind)
                .expect("lifecycle exists for every source")
                .on_failure();
            match decision {
                RetryDecision::RetryAfter(delay) => {
                    let retry_at = self.clock.now_epoch_secs().saturating_add(delay.as_secs());
                    self.retry_at_epoch_secs.insert(kind, retry_at);
                }
                RetryDecision::GiveUp => {
                    self.retry_at_epoch_secs.remove(&kind);
                    Self::mark_breaker_open(detail);
                }
            }
        }
    }

    fn retry_due_sources(&mut self) {
        let now = self.clock.now_epoch_secs();
        let due: Vec<SourceKind> = self
            .retry_at_epoch_secs
            .iter()
            .filter_map(|(kind, retry_at)| {
                (*retry_at <= now && self.source_may_start(*kind)).then_some(*kind)
            })
            .collect();

        for kind in due {
            self.retry_at_epoch_secs.remove(&kind);
            if self.state.is_source_enabled(kind) {
                self.source_reports.insert(
                    kind,
                    SourceReport {
                        kind,
                        state: SourceState::Inactive,
                        device: None,
                    },
                );
                if kind == SourceKind::Screen {
                    self.clear_screen_encoder_error();
                }
                self.stop_source(kind);
                self.start_source(kind);
            }
        }
    }

    fn build_shared_health_dump(&mut self) -> HealthDump {
        if let Ok(mut auth) = self.setup_authority.lock() {
            auth.expire_handoff(self.clock.now_epoch_us() / 1000);
            self.setup = auth.projection();
        }
        let mut dump = self.health_dump();
        if let Ok(mut shared) = self.shared_health.lock() {
            // `views` is app-owned (the frontend writes it via the beacon command).
            // The engine rebuilds the dump from scratch each tick, so carry the
            // earned beacon forward — never clobber it back to empty.
            dump.views = shared.views.clone();
            // `pump_degraded` is app-owned like `views`; carry it forward too.
            dump.pump_degraded = shared.pump_degraded;
            // `listener_faults` is app-owned like `pump_degraded`; carry it forward too.
            dump.listener_faults = shared.listener_faults.clone();
            // The screenshots source writes its own state word; carry it forward too.
            dump.screenshots_state = shared.screenshots_state;
            // Sync-status overlay fields computed by the app's health loop are app-owned;
            // carry them forward so engine ticks never reset them before the next overlay pass.
            dump.sync.other_waiting = shared.sync.other_waiting;
            dump.sync.holds_uncounted = shared.sync.holds_uncounted;
            dump.sync.has_refused = shared.sync.has_refused;
            dump.sync.waiting_sources = shared.sync.waiting_sources.clone();
            dump.sync.actively_transferring = shared.sync.actively_transferring;
            dump.sync.syncing_lingers = shared.sync.syncing_lingers;
            *shared = dump.clone();
        }
        dump
    }

    fn refresh_health(&mut self) {
        let dump = self.build_shared_health_dump();
        self.health_tx.send_replace(dump);
    }

    fn refresh_health_if_changed(&mut self) {
        let dump = self.build_shared_health_dump();
        self.health_tx.send_if_modified(|current| {
            if *current == dump {
                false
            } else {
                *current = dump;
                true
            }
        });
    }

    fn end_private(&mut self, id: u64) {
        if self.private_input != Some(id) {
            return;
        }
        self.private_input = None;
        for kind in [
            SourceKind::Mic,
            SourceKind::Screen,
            SourceKind::DesktopActivity,
        ] {
            if self.source_may_start(kind) && self.state.is_source_enabled(kind) {
                self.ensure_segment_for_now();
                self.start_source(kind);
            }
        }
        self.fold_source_states();
        self.refresh_health();
    }

    fn start_source(&mut self, kind: SourceKind) {
        if self.private_input.is_some() && kind != SourceKind::SystemAudio {
            return;
        }
        if !self.state.is_source_enabled(kind) {
            return;
        }
        let gen = self
            .generations
            .get(&kind)
            .expect("generations map contains every source")
            .fetch_add(1, Ordering::SeqCst)
            + 1;
        let sink: Arc<dyn CaptureSink> = Arc::new(SourceSink {
            kind,
            generation: gen,
            stream: self.sink.streams[&kind].clone(),
            proof: self.proof.clone(),
            tx: self.sink.tx.clone(),
        });
        let result = match kind {
            SourceKind::Screen => self.sources.screen.start(sink),
            SourceKind::SystemAudio => self.sources.system_audio.start(sink),
            SourceKind::Mic => self.sources.mic.start(sink),
            SourceKind::DesktopActivity => self.sources.desktop_activity.start(),
        };

        // Do not reset the lifecycle breaker on `start() -> Ok(())`: async
        // worker sources return Ok before opening hardware. `apply_source_report`
        // calls `mark_source_success` once the source actually reaches Active or
        // NoInputDevice.
        if let Err(error) = result {
            self.apply_source_error(kind, error);
        }
    }

    fn stop_source(&mut self, kind: SourceKind) {
        self.increment_generation(kind);
        match kind {
            SourceKind::Screen => self.sources.screen.stop(),
            SourceKind::SystemAudio => self.sources.system_audio.stop(),
            SourceKind::Mic => self.sources.mic.stop(),
            SourceKind::DesktopActivity => {
                self.ensure_segment_for_now();
                let now_ms = self.clock.now_epoch_us() / 1000;
                let closed = self
                    .desktop_activity_scheduler
                    .close_all(self.sources.desktop_activity.as_mut(), now_ms);
                for row in closed {
                    self.append_activity_row(&row);
                }
                self.sources.desktop_activity.stop();
            }
        }
    }

    fn mark_source_success(&mut self, kind: SourceKind) {
        self.retry_at_epoch_secs.remove(&kind);
        self.lifecycles
            .get_mut(&kind)
            .expect("lifecycle exists for every source")
            .on_success();
    }

    fn mark_breaker_open(detail: &mut String) {
        if !detail.starts_with(BREAKER_OPEN_MARKER) {
            *detail = format!("{BREAKER_OPEN_MARKER}{detail}");
        }
    }

    fn new_lifecycles(config: BackoffConfig) -> BTreeMap<SourceKind, Lifecycle> {
        BTreeMap::from([
            (SourceKind::Screen, Lifecycle::new(config)),
            (SourceKind::SystemAudio, Lifecycle::new(config)),
            (SourceKind::Mic, Lifecycle::new(config)),
            (SourceKind::DesktopActivity, Lifecycle::new(config)),
        ])
    }

    fn storage_backoff_config() -> BackoffConfig {
        BackoffConfig {
            breaker_threshold: u32::MAX,
            ..BackoffConfig::default()
        }
    }

    fn update_audio_preview(
        &mut self,
        kind: SourceKind,
        chunk: &CaptureChunk,
        admitted_proof: u64,
    ) {
        let (gate_source, gen) = self
            .proof
            .lock()
            .map(|p| (p.source(), p.generation()))
            .unwrap_or((None, 0));
        if gate_source != Some(kind) || gen != admitted_proof {
            return;
        }
        let ts_us = chunk.at_us.unwrap_or_else(|| self.clock.now_monotonic_us());
        match kind {
            SourceKind::Mic => {
                if let Some(last) = self.last_mic_preview_us {
                    if ts_us.saturating_sub(last) < 100_000 {
                        return;
                    }
                }
                let level = chunk
                    .format
                    .map(|fmt| compute_audio_level(&chunk.data, fmt))
                    .unwrap_or(0.0);
                self.last_mic_preview_us = Some(ts_us);
                self.preview.consumer_generation = gen;
                self.preview.mic_level = Some(level);
                let _ = self.preview_tx.send(self.preview.clone());
            }
            SourceKind::SystemAudio => {
                if let Some(last) = self.last_sys_preview_us {
                    if ts_us.saturating_sub(last) < 100_000 {
                        return;
                    }
                }
                let level = chunk
                    .format
                    .map(|fmt| compute_audio_level(&chunk.data, fmt))
                    .unwrap_or(0.0);
                self.last_sys_preview_us = Some(ts_us);
                self.preview.consumer_generation = gen;
                self.preview.system_audio_level = Some(level);
                let _ = self.preview_tx.send(self.preview.clone());
            }
            SourceKind::Screen | SourceKind::DesktopActivity => {}
        }
    }

    fn update_screen_preview(&mut self, frame: &ScreenFrame, admitted_proof: u64) {
        let (gate_source, gen) = self
            .proof
            .lock()
            .map(|p| (p.source(), p.generation()))
            .unwrap_or((None, 0));
        if gate_source != Some(SourceKind::Screen) || gen != admitted_proof {
            return;
        }
        let now_100ns = frame.arrival_100ns;
        if let Some(last) = self.last_screen_preview_100ns {
            if now_100ns.saturating_sub(last) < 2_500_000 {
                return;
            }
        }
        self.last_screen_preview_100ns = Some(now_100ns);
        self.preview.consumer_generation = gen;
        self.preview.screen_frame = Some(downscale_screen_frame(frame));
        let _ = self.preview_tx.send(self.preview.clone());
    }

    fn empty_health() -> HealthDump {
        HealthDump {
            app_state: AppPhase::Idle,
            sources: Vec::new(),
            frame_rate: None,
            segment_dir: None,
            segment_seconds_remaining: None,
            engine_ready: false,
            version: env!("CARGO_PKG_VERSION").to_string(),
            sync: SyncSnapshot::default(),
            screen_encoder: None,
            exclusions: None,
            storage: None,
            pause: None,
            views: Default::default(),
            pump_degraded: false,
            listener_faults: observer_model::ListenerFaults::default(),
            setup: SetupSnapshot::default(),
            pause_save_error: None,
            screenshots_state: None,
        }
    }
}

fn compute_audio_level(data: &[u8], format: observer_model::AudioFormat) -> f32 {
    let channels = format.channels as usize;
    let bytes_per_sample = (format.bits_per_sample / 8) as usize;
    let frame_size = channels.saturating_mul(bytes_per_sample);
    if frame_size == 0 || data.is_empty() {
        return 0.0;
    }
    let usable_len = (data.len() / frame_size) * frame_size;
    if usable_len == 0 {
        return 0.0;
    }
    let mut peak = 0.0f32;
    for frame in data[..usable_len].chunks_exact(frame_size) {
        for channel in 0..channels {
            let offset = channel * bytes_per_sample;
            let sample = if format.is_float && format.bits_per_sample == 32 {
                if offset + 4 <= frame.len() {
                    f32::from_le_bytes([
                        frame[offset],
                        frame[offset + 1],
                        frame[offset + 2],
                        frame[offset + 3],
                    ])
                    .abs()
                } else {
                    0.0
                }
            } else if !format.is_float && format.bits_per_sample == 16 {
                if offset + 2 <= frame.len() {
                    (i16::from_le_bytes([frame[offset], frame[offset + 1]]) as f32 / 32768.0).abs()
                } else {
                    0.0
                }
            } else {
                0.0
            };
            if sample > peak {
                peak = sample;
            }
        }
    }
    peak.clamp(0.0, 1.0)
}

fn downscale_screen_frame(frame: &ScreenFrame) -> ScreenPreviewFrame {
    if frame.width == 0 || frame.height == 0 || frame.pixels.is_empty() {
        return ScreenPreviewFrame {
            width: 0,
            height: 0,
            rgba: Vec::new(),
        };
    }
    let max_dim = frame.width.max(frame.height);
    let (target_w, target_h) = if max_dim <= 320 {
        (frame.width, frame.height)
    } else {
        let tw = (frame.width as u64 * 320 / max_dim as u64).max(1) as u32;
        let th = (frame.height as u64 * 320 / max_dim as u64).max(1) as u32;
        (tw, th)
    };

    let src_stride = frame.width as usize * 4;
    let is_bgra = frame.pixel_format == ScreenPixelFormat::Bgra8;
    let mut rgba = Vec::with_capacity((target_w as usize) * (target_h as usize) * 4);

    for ty in 0..target_h {
        let sy = (ty as u64 * frame.height as u64 / target_h as u64) as usize;
        let row_start = sy * src_stride;
        for tx in 0..target_w {
            let sx = (tx as u64 * frame.width as u64 / target_w as u64) as usize;
            let px_start = row_start + sx * 4;
            if px_start + 4 <= frame.pixels.len() {
                if is_bgra {
                    let b = frame.pixels[px_start];
                    let g = frame.pixels[px_start + 1];
                    let r = frame.pixels[px_start + 2];
                    let a = frame.pixels[px_start + 3];
                    rgba.extend_from_slice(&[r, g, b, a]);
                } else {
                    rgba.extend_from_slice(&frame.pixels[px_start..px_start + 4]);
                }
            } else {
                rgba.extend_from_slice(&[0, 0, 0, 255]);
            }
        }
    }

    ScreenPreviewFrame {
        width: target_w,
        height: target_h,
        rgba,
    }
}

/// Maximum HTTP request head bytes accepted by [`handle_health_stream`].
pub const MAX_HEALTH_REQUEST_BYTES: usize = 64 * 1024;
/// Per-connection I/O timeout for [`handle_health_stream`].
pub const HEALTH_IO_TIMEOUT: Duration = Duration::from_secs(2);

/// Minimal HTTP/1.x `/healthz` responder over an already-admitted local stream.
///
/// The caller owns listener binding, transport ACLs, session admission, and
/// concurrency bounds. Only `GET /healthz HTTP/1.x` returns the JSON snapshot;
/// other well-formed paths return `404 Not Found`, and malformed or oversized
/// request heads (`> 64 KiB`) return `400 Bad Request`. Stalled reads/writes
/// time out after [`HEALTH_IO_TIMEOUT`].
pub async fn handle_health_stream<S: AsyncRead + AsyncWrite + Unpin>(
    mut stream: S,
    dump: &Arc<Mutex<HealthDump>>,
) -> io::Result<()> {
    let mut request = Vec::new();
    let mut buf = [0u8; 1024];
    let deadline = tokio::time::Instant::now() + HEALTH_IO_TIMEOUT;
    let mut oversized = false;
    loop {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        if remaining.is_zero() {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "health request timed out",
            ));
        }
        let n = tokio::time::timeout(remaining, stream.read(&mut buf))
            .await
            .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "health request timed out"))??;
        if n == 0 {
            break;
        }
        request.extend_from_slice(&buf[..n]);
        if let Some(end) = request.windows(4).position(|window| window == b"\r\n\r\n") {
            if end + 4 > MAX_HEALTH_REQUEST_BYTES {
                oversized = true;
            }
            break;
        }
        if request.len() > MAX_HEALTH_REQUEST_BYTES {
            oversized = true;
            break;
        }
    }

    let response = if oversized {
        "HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string()
    } else if request.is_empty() {
        return Ok(());
    } else {
        let head = request
            .windows(4)
            .position(|window| window == b"\r\n\r\n")
            .and_then(|end| std::str::from_utf8(&request[..end]).ok());
        match head.and_then(|text| text.split("\r\n").next()) {
            Some(line) => {
                let mut parts = line.split(' ');
                let method = parts.next();
                let target = parts.next();
                let version = parts.next();
                let extra = parts.next();
                match (method, target, version, extra) {
                    (Some("GET"), Some("/healthz"), Some(v), None)
                        if v == "HTTP/1.0" || v == "HTTP/1.1" =>
                    {
                        let body = {
                            let locked = dump
                                .lock()
                                .map_err(|_| io::Error::other("health dump mutex poisoned"))?;
                            observer_health::to_pretty_json(&locked).map_err(io::Error::other)?
                        };
                        format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                            body.len(),
                            body
                        )
                    }
                    (Some("GET"), Some(path), Some(v), None)
                        if path.starts_with('/') && (v == "HTTP/1.0" || v == "HTTP/1.1") =>
                    {
                        "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                            .to_string()
                    }
                    _ => {
                        "HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                            .to_string()
                    }
                }
            }
            None => "HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                .to_string(),
        }
    };

    tokio::time::timeout(HEALTH_IO_TIMEOUT, async {
        stream.write_all(response.as_bytes()).await?;
        stream.flush().await?;
        stream.shutdown().await
    })
    .await
    .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "health response timed out"))??;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeSet, VecDeque};
    use std::sync::atomic::{AtomicU64, Ordering};

    use observer_model::{
        EncoderErrorKind, EncoderHealth, ErrorReason, ScreenPixelFormat, SegmentKey,
        ViewRenderState,
    };
    use observer_recovery::StaleSegment;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};

    #[derive(Clone)]
    struct FakeClock {
        now: Arc<AtomicU64>,
        now_monotonic: Arc<AtomicU64>,
    }

    impl FakeClock {
        fn new(now: u64) -> Self {
            Self {
                now: Arc::new(AtomicU64::new(now)),
                now_monotonic: Arc::new(AtomicU64::new(0)),
            }
        }

        fn set(&self, now: u64) {
            self.now.store(now, Ordering::Relaxed);
        }

        fn advance(&self, secs: u64) {
            self.now.fetch_add(secs, Ordering::Relaxed);
        }

        fn set_monotonic_us(&self, us: u64) {
            self.now_monotonic.store(us, Ordering::Relaxed);
        }
    }

    impl Clock for FakeClock {
        fn now_epoch_secs(&self) -> u64 {
            self.now.load(Ordering::Relaxed)
        }

        fn now_monotonic_us(&self) -> u64 {
            self.now_monotonic.load(Ordering::Relaxed)
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum FsEvent {
        Open(SegmentKey),
        Write(SegmentKey, SourceKind, u64),
        Finalize(SegmentKey),
        EncoderOpen(u32, u32),
        EncoderEncode(u64),
        EncoderFinalize,
    }

    #[derive(Default)]
    struct FakeSegmentState {
        writes: Vec<(SegmentKey, SourceKind, u64)>,
        writes_with_at_us: Vec<(SegmentKey, SourceKind, u64, Option<u64>)>,
        activities: Vec<(SegmentKey, String, String)>,
        video_ends: Vec<Option<f64>>,
        fail_open: bool,
        write_failures_remaining: usize,
        finalize_failures_remaining: usize,
    }

    #[derive(Clone, Default)]
    struct FakeSegmentFs {
        state: Arc<Mutex<FakeSegmentState>>,
        events: Arc<Mutex<Vec<FsEvent>>>,
    }

    impl FakeSegmentFs {
        fn events(&self) -> Vec<FsEvent> {
            self.events.lock().unwrap().clone()
        }

        fn writes(&self) -> Vec<(SegmentKey, SourceKind, u64)> {
            self.state.lock().unwrap().writes.clone()
        }

        fn writes_with_at_us(&self) -> Vec<(SegmentKey, SourceKind, u64, Option<u64>)> {
            self.state.lock().unwrap().writes_with_at_us.clone()
        }

        fn video_ends(&self) -> Vec<Option<f64>> {
            self.state.lock().unwrap().video_ends.clone()
        }

        fn event_log(&self) -> Arc<Mutex<Vec<FsEvent>>> {
            self.events.clone()
        }

        fn fail_next_writes(&self, count: usize) {
            self.state.lock().unwrap().write_failures_remaining = count;
        }

        fn fail_next_finalizes(&self, count: usize) {
            self.state.lock().unwrap().finalize_failures_remaining = count;
        }
    }

    impl SegmentFs for FakeSegmentFs {
        type Error = &'static str;

        fn existing_incomplete(&mut self, _key: SegmentKey) -> Result<Option<String>, Self::Error> {
            Ok(None)
        }

        fn open_incomplete(&mut self, key: SegmentKey) -> Result<String, Self::Error> {
            let state = self.state.lock().unwrap();
            if state.fail_open {
                return Err("open failed");
            }
            self.events.lock().unwrap().push(FsEvent::Open(key));
            Ok(format!("/segments/{}.incomplete", key.index))
        }

        fn write_chunk(
            &mut self,
            key: SegmentKey,
            chunk: &CaptureChunk,
        ) -> Result<(), Self::Error> {
            let mut state = self.state.lock().unwrap();
            if state.write_failures_remaining > 0 {
                state.write_failures_remaining -= 1;
                return Err("write failed");
            }
            self.events
                .lock()
                .unwrap()
                .push(FsEvent::Write(key, chunk.source, chunk.seq));
            state.writes.push((key, chunk.source, chunk.seq));
            state
                .writes_with_at_us
                .push((key, chunk.source, chunk.seq, chunk.at_us));
            Ok(())
        }

        fn has_sealable_media(&self, key: SegmentKey) -> bool {
            let state = self.state.lock().unwrap();
            state.writes.iter().any(|(k, _, _)| *k == key)
                || state.activities.iter().any(|(k, _, _)| *k == key)
        }

        fn finalize(
            &mut self,
            key: SegmentKey,
            video_end_secs: Option<f64>,
        ) -> Result<(), Self::Error> {
            let mut state = self.state.lock().unwrap();
            if state.finalize_failures_remaining > 0 {
                state.finalize_failures_remaining -= 1;
                return Err("finalize failed");
            }
            state.video_ends.push(video_end_secs);
            self.events.lock().unwrap().push(FsEvent::Finalize(key));
            Ok(())
        }

        fn append_activity(
            &mut self,
            key: SegmentKey,
            file_name: &str,
            line: &str,
            _committed_len: u64,
        ) -> Result<(), Self::Error> {
            let mut state = self.state.lock().unwrap();
            if state.write_failures_remaining > 0 {
                state.write_failures_remaining -= 1;
                return Err("write failed");
            }
            state
                .activities
                .push((key, file_name.to_string(), line.to_string()));
            Ok(())
        }
    }

    #[derive(Default)]
    struct FakeRecoveryFs {
        scans: usize,
        finalized: Vec<SegmentKey>,
        quarantined: Vec<SegmentKey>,
        stale: Vec<StaleSegment>,
        fail_finalize: bool,
    }

    impl RecoveryFs for FakeRecoveryFs {
        type Error = ();

        fn scan_incomplete(&mut self) -> Result<Vec<StaleSegment>, ()> {
            self.scans += 1;
            Ok(self.stale.clone())
        }

        fn finalize(&mut self, seg: &StaleSegment) -> Result<(), ()> {
            if self.fail_finalize {
                return Err(());
            }
            self.finalized.push(seg.key);
            Ok(())
        }

        fn quarantine(&mut self, seg: &StaleSegment) -> Result<(), ()> {
            self.quarantined.push(seg.key);
            Ok(())
        }
    }

    #[derive(Clone)]
    struct FakeSourceHandle {
        inner: Arc<Mutex<FakeSourceState>>,
    }

    struct FakeSourceState {
        state: SourceState,
        starts: usize,
        stops: usize,
        display_changes: usize,
        start_errors: VecDeque<SourceError>,
        last_sink: Option<Arc<dyn CaptureSink>>,
    }

    impl FakeSourceHandle {
        fn new(state: SourceState) -> Self {
            Self {
                inner: Arc::new(Mutex::new(FakeSourceState {
                    state,
                    starts: 0,
                    stops: 0,
                    display_changes: 0,
                    start_errors: VecDeque::new(),
                    last_sink: None,
                })),
            }
        }

        fn state(&self) -> SourceState {
            self.inner.lock().unwrap().state.clone()
        }

        fn set_state(&self, state: SourceState) {
            self.inner.lock().unwrap().state = state;
        }

        fn starts(&self) -> usize {
            self.inner.lock().unwrap().starts
        }

        fn stops(&self) -> usize {
            self.inner.lock().unwrap().stops
        }

        fn last_sink(&self) -> Option<Arc<dyn CaptureSink>> {
            self.inner.lock().unwrap().last_sink.clone()
        }

        fn display_changes(&self) -> usize {
            self.inner.lock().unwrap().display_changes
        }

        fn start(&self, sink: Arc<dyn CaptureSink>) -> Result<(), SourceError> {
            let mut inner = self.inner.lock().unwrap();
            inner.starts += 1;
            inner.last_sink = Some(sink);
            if let Some(error) = inner.start_errors.pop_front() {
                Err(error)
            } else {
                Ok(())
            }
        }

        fn queue_start_error(&self, error: SourceError) {
            self.inner.lock().unwrap().start_errors.push_back(error);
        }

        fn stop(&self) {
            self.inner.lock().unwrap().stops += 1;
        }

        fn on_display_changed(&self) {
            self.inner.lock().unwrap().display_changes += 1;
        }
    }

    struct FakeScreen {
        handle: FakeSourceHandle,
    }

    impl ScreenSource for FakeScreen {
        fn start(&mut self, sink: Arc<dyn CaptureSink>) -> Result<(), SourceError> {
            self.handle.start(sink)
        }

        fn stop(&mut self) {
            self.handle.stop();
        }

        fn state(&self) -> SourceState {
            self.handle.state()
        }

        fn on_display_changed(&mut self) {
            self.handle.on_display_changed();
        }
    }

    struct FakeSystemAudio {
        handle: FakeSourceHandle,
    }

    impl SystemAudioSource for FakeSystemAudio {
        fn start(&mut self, sink: Arc<dyn CaptureSink>) -> Result<(), SourceError> {
            self.handle.start(sink)
        }

        fn stop(&mut self) {
            self.handle.stop();
        }

        fn state(&self) -> SourceState {
            self.handle.state()
        }
    }

    struct FakeMic {
        handle: FakeSourceHandle,
    }

    impl MicSource for FakeMic {
        fn start(&mut self, sink: Arc<dyn CaptureSink>) -> Result<(), SourceError> {
            self.handle.start(sink)
        }

        fn stop(&mut self) {
            self.handle.stop();
        }

        fn state(&self) -> SourceState {
            self.handle.state()
        }
    }

    #[derive(Clone, Default)]
    struct FakeScreenEncoder {
        inner: Arc<Mutex<FakeScreenEncoderState>>,
        events: Option<Arc<Mutex<Vec<FsEvent>>>>,
    }

    #[derive(Default)]
    struct FakeScreenEncoderState {
        opened: Option<(String, u32, u32)>,
        frames_consumed: u64,
        samples_written: u64,
        video_end_secs: Option<f64>,
        last_error: Option<String>,
        open_errors: VecDeque<EncoderError>,
        encode_errors: VecDeque<EncoderError>,
        finalize_errors: VecDeque<EncoderError>,
    }

    impl FakeScreenEncoder {
        fn with_events(events: Arc<Mutex<Vec<FsEvent>>>) -> Self {
            Self {
                inner: Arc::new(Mutex::new(FakeScreenEncoderState::default())),
                events: Some(events),
            }
        }

        fn push_encode_error(&self, error: EncoderError) {
            self.inner.lock().unwrap().encode_errors.push_back(error);
        }

        fn push_finalize_error(&self, error: EncoderError) {
            self.inner.lock().unwrap().finalize_errors.push_back(error);
        }

        fn health_snapshot(&self) -> EncoderHealth {
            self.inner.lock().unwrap().health()
        }

        fn set_video_end_secs(&self, video_end_secs: Option<f64>) {
            self.inner.lock().unwrap().video_end_secs = video_end_secs;
        }

        fn open_count(&self) -> usize {
            self.events
                .as_ref()
                .map(|events| {
                    events
                        .lock()
                        .unwrap()
                        .iter()
                        .filter(|event| matches!(event, FsEvent::EncoderOpen(_, _)))
                        .count()
                })
                .unwrap_or(0)
        }
    }

    impl FakeScreenEncoderState {
        fn health(&self) -> EncoderHealth {
            EncoderHealth {
                frames_consumed: self.frames_consumed,
                frames_dropped: 0,
                samples_written: self.samples_written,
                clamp_events: 0,
                last_error: self.last_error.clone(),
            }
        }
    }

    impl ScreenEncoder for FakeScreenEncoder {
        fn open(&mut self, dir: &str, width: u32, height: u32) -> Result<(), EncoderError> {
            let mut inner = self.inner.lock().unwrap();
            if let Some(error) = inner.open_errors.pop_front() {
                inner.last_error = Some(error.detail.clone());
                return Err(error);
            }
            inner.opened = Some((dir.to_string(), width, height));
            inner.last_error = None;
            if let Some(events) = &self.events {
                events
                    .lock()
                    .unwrap()
                    .push(FsEvent::EncoderOpen(width, height));
            }
            Ok(())
        }

        fn encode_frame(&mut self, frame: &ScreenFrame) -> Result<(), EncoderError> {
            let mut inner = self.inner.lock().unwrap();
            inner.frames_consumed = inner.frames_consumed.saturating_add(1);
            let Some((_, width, height)) = inner.opened.as_ref() else {
                let error = EncoderError::new(EncoderErrorKind::EncodeFailed, "encoder not open");
                inner.last_error = Some(error.detail.clone());
                return Err(error);
            };
            if *width != frame.width || *height != frame.height {
                let error = EncoderError::new(
                    EncoderErrorKind::InvalidFrameDimensions,
                    format!(
                        "frame dimensions {}x{} do not match opened {}x{}",
                        frame.width, frame.height, width, height
                    ),
                );
                inner.last_error = Some(error.detail.clone());
                return Err(error);
            }
            if let Some(error) = inner.encode_errors.pop_front() {
                inner.last_error = Some(error.detail.clone());
                return Err(error);
            }
            inner.samples_written = inner.samples_written.saturating_add(1);
            if let Some(events) = &self.events {
                events
                    .lock()
                    .unwrap()
                    .push(FsEvent::EncoderEncode(frame.seq));
            }
            Ok(())
        }

        fn finalize(&mut self) -> Result<(), EncoderError> {
            if let Some(events) = &self.events {
                events.lock().unwrap().push(FsEvent::EncoderFinalize);
            }
            let mut inner = self.inner.lock().unwrap();
            inner.opened = None;
            if let Some(error) = inner.finalize_errors.pop_front() {
                inner.last_error = Some(error.detail.clone());
                return Err(error);
            }
            Ok(())
        }

        fn frames_consumed(&self) -> u64 {
            self.inner.lock().unwrap().frames_consumed
        }

        fn samples_written(&self) -> u64 {
            self.inner.lock().unwrap().samples_written
        }

        fn last_error(&self) -> Option<String> {
            self.inner.lock().unwrap().last_error.clone()
        }

        fn clear_error(&mut self) {
            self.inner.lock().unwrap().last_error = None;
        }

        fn health(&self) -> EncoderHealth {
            self.inner.lock().unwrap().health()
        }

        fn video_end_secs(&self) -> Option<f64> {
            self.inner.lock().unwrap().video_end_secs
        }
    }

    #[derive(Clone)]
    struct FakeDesktopActivityHandle {
        inner: Arc<Mutex<FakeDesktopActivityState>>,
    }

    struct FakeDesktopActivityState {
        state: SourceState,
        /// Start reports Active and stop reports Inactive, like the real probe.
        live: bool,
        start_error: Option<SourceError>,
        starts: usize,
        stops: usize,
        cancels: usize,
        state_calls: usize,
        poll_calls: usize,
        events: Vec<observer_model::desktop_activity::DesktopActivityProbeEvent>,
        url_results: Vec<observer_model::desktop_activity::DesktopActivityUrlResult>,
        url_requests: Vec<observer_model::desktop_activity::DesktopActivityUrlRequest>,
        snapshot: Option<observer_model::desktop_activity::ForegroundSnapshot>,
    }

    impl FakeDesktopActivityHandle {
        fn new(state: SourceState) -> Self {
            Self {
                inner: Arc::new(Mutex::new(FakeDesktopActivityState {
                    state,
                    live: false,
                    start_error: None,
                    starts: 0,
                    stops: 0,
                    cancels: 0,
                    state_calls: 0,
                    poll_calls: 0,
                    events: Vec::new(),
                    url_results: Vec::new(),
                    url_requests: Vec::new(),
                    snapshot: None,
                })),
            }
        }

        fn state(&self) -> SourceState {
            self.inner.lock().unwrap().state.clone()
        }

        fn starts(&self) -> usize {
            self.inner.lock().unwrap().starts
        }

        fn stops(&self) -> usize {
            self.inner.lock().unwrap().stops
        }

        fn make_live(&self) {
            self.inner.lock().unwrap().live = true;
        }

        fn set_start_error(&self, error: Option<SourceError>) {
            self.inner.lock().unwrap().start_error = error;
        }

        fn set_state(&self, state: SourceState) {
            self.inner.lock().unwrap().state = state;
        }

        fn running(&self) -> bool {
            self.state() == SourceState::Active
        }
    }

    struct FakeDesktopActivity {
        handle: FakeDesktopActivityHandle,
    }

    impl DesktopActivitySource for FakeDesktopActivity {
        fn start(&mut self) -> Result<(), SourceError> {
            let mut inner = self.handle.inner.lock().unwrap();
            inner.starts += 1;
            if let Some(error) = inner.start_error.clone() {
                inner.state = SourceState::Faulted {
                    reason: error.reason,
                    detail: error.detail.clone(),
                };
                return Err(error);
            }
            if inner.live {
                inner.state = SourceState::Active;
            }
            Ok(())
        }

        fn stop(&mut self) {
            let mut inner = self.handle.inner.lock().unwrap();
            inner.stops += 1;
            if inner.live {
                inner.state = SourceState::Inactive;
            }
        }

        fn state(&self) -> SourceState {
            let mut inner = self.handle.inner.lock().unwrap();
            inner.state_calls += 1;
            inner.state.clone()
        }

        fn poll_events(
            &mut self,
        ) -> Vec<observer_model::desktop_activity::DesktopActivityProbeEvent> {
            let mut inner = self.handle.inner.lock().unwrap();
            inner.poll_calls += 1;
            std::mem::take(&mut inner.events)
        }

        fn poll_coarse_events(
            &mut self,
        ) -> Vec<observer_model::desktop_activity::DesktopActivityProbeEvent> {
            let mut inner = self.handle.inner.lock().unwrap();
            inner.poll_calls += 1;
            std::mem::take(&mut inner.events)
        }

        fn request_url(
            &mut self,
            request: observer_model::desktop_activity::DesktopActivityUrlRequest,
        ) {
            self.handle.inner.lock().unwrap().url_requests.push(request);
        }

        fn poll_url_result(
            &mut self,
        ) -> Option<observer_model::desktop_activity::DesktopActivityUrlResult> {
            let mut inner = self.handle.inner.lock().unwrap();
            if inner.url_results.is_empty() {
                None
            } else {
                Some(inner.url_results.remove(0))
            }
        }

        fn cancel_url(&mut self) {
            self.handle.inner.lock().unwrap().cancels += 1;
        }

        fn foreground_snapshot(
            &mut self,
        ) -> Option<observer_model::desktop_activity::ForegroundSnapshot> {
            self.handle.inner.lock().unwrap().snapshot.clone()
        }
    }

    struct Handles {
        screen: FakeSourceHandle,
        screen_encoder: FakeScreenEncoder,
        system_audio: FakeSourceHandle,
        mic: FakeSourceHandle,
        desktop_activity: FakeDesktopActivityHandle,
    }

    fn fake_sources(
        screen_state: SourceState,
        system_audio_state: SourceState,
        mic_state: SourceState,
    ) -> (Sources, Handles) {
        fake_sources_with_activity(
            screen_state,
            system_audio_state,
            mic_state,
            SourceState::Inactive,
        )
    }

    fn fake_sources_with_activity(
        screen_state: SourceState,
        system_audio_state: SourceState,
        mic_state: SourceState,
        desktop_activity_state: SourceState,
    ) -> (Sources, Handles) {
        let handles = Handles {
            screen: FakeSourceHandle::new(screen_state),
            screen_encoder: FakeScreenEncoder::default(),
            system_audio: FakeSourceHandle::new(system_audio_state),
            mic: FakeSourceHandle::new(mic_state),
            desktop_activity: FakeDesktopActivityHandle::new(desktop_activity_state),
        };
        let sources = Sources {
            screen: Box::new(FakeScreen {
                handle: handles.screen.clone(),
            }),
            screen_encoder: Box::new(handles.screen_encoder.clone()),
            system_audio: Box::new(FakeSystemAudio {
                handle: handles.system_audio.clone(),
            }),
            mic: Box::new(FakeMic {
                handle: handles.mic.clone(),
            }),
            desktop_activity: Box::new(FakeDesktopActivity {
                handle: handles.desktop_activity.clone(),
            }),
        };
        (sources, handles)
    }

    fn active_sources_with_encoder(screen_encoder: FakeScreenEncoder) -> (Sources, Handles) {
        let (mut sources, mut handles) = active_sources();
        sources.screen_encoder = Box::new(screen_encoder.clone());
        handles.screen_encoder = screen_encoder;
        (sources, handles)
    }

    fn active_sources() -> (Sources, Handles) {
        fake_sources(
            SourceState::Active,
            SourceState::Active,
            SourceState::NoInputDevice,
        )
    }

    fn engine_with(
        clock: FakeClock,
        segment_fs: FakeSegmentFs,
        config: EngineConfig,
        sources: Sources,
    ) -> CaptureEngine<FakeSegmentFs> {
        let mut recovery = FakeRecoveryFs::default();
        let (mut engine, _) =
            CaptureEngine::new(sources, config, &mut recovery, segment_fs, Box::new(clock))
                .unwrap();
        engine.set_source_choices(SetupSnapshot {
            mic: true,
            system_audio: true,
            screen: true,
            ..SetupSnapshot::default()
        });
        engine
    }

    fn breaker_open_engine() -> (CaptureEngine<FakeSegmentFs>, Handles) {
        let config = EngineConfig {
            lifecycle: BackoffConfig {
                breaker_threshold: 1,
                ..BackoffConfig::default()
            },
            ..EngineConfig::default()
        };
        let (sources, handles) = fake_sources(
            SourceState::Faulted {
                reason: ErrorReason::EndpointLost,
                detail: "gone".into(),
            },
            SourceState::Active,
            SourceState::NoInputDevice,
        );
        let mut engine = engine_with(FakeClock::new(0), FakeSegmentFs::default(), config, sources);
        engine.start();

        let dump = engine.health_dump();
        assert_eq!(dump.app_state, AppPhase::Error);
        assert!(fault_details_contain(&dump, BREAKER_OPEN_MARKER));

        (engine, handles)
    }

    fn fault_details_contain(dump: &HealthDump, needle: &str) -> bool {
        dump.sources.iter().any(|source| {
            matches!(
                &source.state,
                SourceState::Faulted { detail, .. } if detail.contains(needle)
            )
        })
    }

    fn emit_screen(sink: &Arc<dyn CaptureSink>, seqs: impl Iterator<Item = u64>) {
        for seq in seqs {
            sink.emit_screen_frame(ScreenFrame {
                seq,
                arrival_100ns: 0,
                width: 2,
                height: 2,
                pixel_format: ScreenPixelFormat::Rgba8,
                pixels: Arc::from(vec![seq as u8; 16]),
            });
        }
    }

    fn emit_screen_size(sink: &Arc<dyn CaptureSink>, seq: u64, width: u32, height: u32) {
        let len = width as usize * height as usize * 4;
        sink.emit_screen_frame(ScreenFrame {
            seq,
            arrival_100ns: 0,
            width,
            height,
            pixel_format: ScreenPixelFormat::Rgba8,
            pixels: Arc::from(vec![seq as u8; len]),
        });
    }

    fn emit_audio(
        sink: &Arc<dyn CaptureSink>,
        source: SourceKind,
        seqs: impl Iterator<Item = u64>,
    ) {
        for seq in seqs {
            sink.emit(CaptureChunk {
                source,
                seq,
                data: vec![seq as u8],
                format: None,
                at_us: None,
            });
        }
    }

    #[test]
    fn engine_constructs_with_fakes_and_runs_recovery_first() {
        let (sources, handles) = active_sources();
        let segment_fs = FakeSegmentFs::default();
        let clock = FakeClock::new(0);
        let mut recovery = FakeRecoveryFs::default();

        let (mut engine, outcomes) = CaptureEngine::new(
            sources,
            EngineConfig::default(),
            &mut recovery,
            segment_fs,
            Box::new(clock),
        )
        .unwrap();

        assert!(outcomes.is_empty());
        assert_eq!(recovery.scans, 1);
        assert_eq!(handles.screen.starts(), 0);
        assert_eq!(engine.segment_secs(), DEFAULT_SEGMENT_SECS);

        engine.set_source_choices(SetupSnapshot {
            mic: true,
            system_audio: true,
            screen: true,
            ..SetupSnapshot::default()
        });
        engine.start();
        assert_eq!(handles.screen.starts(), 1);
        assert_eq!(handles.system_audio.starts(), 1);
        assert_eq!(handles.mic.starts(), 1);
        engine.stop();
    }

    #[test]
    fn deferred_recovery_is_visible_then_existing_storage_retry_clears_it() {
        let (sources, _) = active_sources();
        let key = segment_for(0, DEFAULT_SEGMENT_SECS);
        let mut recovery = FakeRecoveryFs {
            stale: vec![StaleSegment {
                key,
                path: "stale.incomplete".into(),
                has_usable_data: true,
            }],
            fail_finalize: true,
            ..Default::default()
        };
        let segment_fs = FakeSegmentFs::default();
        let (mut engine, outcomes) = CaptureEngine::new(
            sources,
            EngineConfig::default(),
            &mut recovery,
            segment_fs.clone(),
            Box::new(FakeClock::new(1000)),
        )
        .unwrap();
        assert_eq!(outcomes, vec![RecoveryOutcome::Deferred(key)]);
        assert!(engine.health_dump().storage.is_some());
        assert!(engine.pending_seals.contains_key(&key));
        engine.pump();
        assert!(!engine.pending_seals.contains_key(&key));
        assert!(engine.health_dump().storage.is_none());
    }

    #[test]
    fn apply_command_folds_refresh_health() {
        let (sources, handles) = active_sources();
        let mut engine = engine_with(
            FakeClock::new(0),
            FakeSegmentFs::default(),
            EngineConfig::default(),
            sources,
        );
        let mut rx = engine.health_watch();

        engine.start();

        rx.mark_unchanged();
        engine.apply_command(EngineCommand::Pause {
            reason: PauseReason::Operator,
            duration_secs: None,
        });
        assert!(rx.has_changed().unwrap());
        assert_eq!(engine.health_dump().app_state, AppPhase::Paused);

        rx.mark_unchanged();
        engine.apply_command(EngineCommand::Resume);
        assert!(rx.has_changed().unwrap());
        assert_eq!(engine.health_dump().app_state, AppPhase::Observing);

        let display_changes = handles.screen.display_changes();
        rx.mark_unchanged();
        engine.apply_command(EngineCommand::DisplayChanged);
        assert!(rx.has_changed().unwrap());
        assert_eq!(handles.screen.display_changes(), display_changes + 1);
        assert_eq!(engine.health_dump().app_state, AppPhase::Observing);
    }

    /// A source beside capture leaves the phase idle, and the owner can still
    /// pause it: pausing with nothing to stop holds the owner's pause, and resuming
    /// clears it and starts nothing.
    #[test]
    fn pause_and_resume_work_with_every_source_off() {
        let (sources, handles) = active_sources();
        let mut engine = engine_with(
            FakeClock::new(0),
            FakeSegmentFs::default(),
            EngineConfig::default(),
            sources,
        );
        for kind in [
            SourceKind::Screen,
            SourceKind::SystemAudio,
            SourceKind::Mic,
            SourceKind::DesktopActivity,
        ] {
            engine.apply_command(EngineCommand::SetSourceEnabled {
                kind,
                enabled: false,
            });
        }
        engine.start();
        assert_eq!(engine.health_dump().app_state, AppPhase::Idle);

        engine.apply_command(EngineCommand::Pause {
            reason: PauseReason::Operator,
            duration_secs: None,
        });
        let paused = engine.health_dump();
        assert_eq!(paused.app_state, AppPhase::Paused);
        assert_eq!(paused.pause.unwrap().reason, PauseReason::Operator);

        engine.apply_command(EngineCommand::Resume);
        let resumed = engine.health_dump();
        assert_eq!(resumed.app_state, AppPhase::Idle);
        assert!(resumed.pause.is_none());
        assert_eq!(handles.screen.starts(), 0);
    }

    /// An in-memory pause store shared with the test, standing in for the file.
    #[derive(Clone, Default)]
    struct MemoryPauseStore(Arc<Mutex<Option<HeldPause>>>);

    impl MemoryPauseStore {
        fn holding(pause: HeldPause) -> Self {
            Self(Arc::new(Mutex::new(Some(pause))))
        }
        fn held(&self) -> Option<HeldPause> {
            *self.0.lock().unwrap()
        }
    }

    impl PauseStore for MemoryPauseStore {
        fn load(&self) -> Option<HeldPause> {
            self.held()
        }
        fn save(&self, pause: HeldPause) -> io::Result<()> {
            *self.0.lock().unwrap() = Some(pause);
            Ok(())
        }
        fn clear(&self) -> io::Result<()> {
            *self.0.lock().unwrap() = None;
            Ok(())
        }
    }

    #[test]
    fn unavailable_unopened_encoder_does_not_delay_audio() {
        let clock = FakeClock::new(299);
        let fs = FakeSegmentFs::default();
        let encoder = FakeScreenEncoder::with_events(fs.event_log());
        let (sources, handles) = active_sources_with_encoder(encoder.clone());
        let mut engine = engine_with(clock.clone(), fs.clone(), EngineConfig::default(), sources);
        engine.start();
        handles.screen.set_state(SourceState::Inactive);
        engine.apply_command(EngineCommand::SetSourceEnabled {
            kind: SourceKind::Screen,
            enabled: false,
        });
        emit_audio(&engine.sink(), SourceKind::Mic, 0..5);
        engine.pump();
        assert_eq!(encoder.open_count(), 0);
        encoder.push_finalize_error(EncoderError::new(EncoderErrorKind::Unavailable, "no MF"));
        clock.set(300);
        engine.pump();
        clock.set(330);
        engine.pump();
        assert!(!fs.events().contains(&FsEvent::EncoderFinalize));
        assert!(fs
            .events()
            .contains(&FsEvent::Finalize(segment_for(299, DEFAULT_SEGMENT_SECS))));
    }

    #[test]
    fn deferred_cleanup_and_disabled_video_never_publish_partial_media() {
        use observer_model::{AudioFormat, AUDIO_FILE_NAME, SCREEN_FILE_NAME};
        use pl_transport_win::sealed::{LocalSealedStore, SealedStore};
        use platform_win::{LocalRecoveryFs, LocalSegmentFs};
        use std::fs;
        let root = std::env::temp_dir().join(format!("recover-partial-{}", std::process::id()));
        let stale = root.join("2.incomplete");
        let partial = format!("{SCREEN_FILE_NAME}.partial");
        // A directory at the working path prevents the first unlink.
        fs::create_dir_all(stale.join(&partial)).unwrap();
        let fmt = AudioFormat {
            sample_rate_hz: 16000,
            channels: 1,
            bits_per_sample: 16,
            is_float: false,
        };
        fs::write(
            stale.join("mic.fmt.json"),
            serde_json::to_vec(&fmt).unwrap(),
        )
        .unwrap();
        fs::write(stale.join("mic.pcm"), vec![1; 32000]).unwrap();
        let mut recovery = LocalRecoveryFs::new(root.clone(), DEFAULT_SEGMENT_SECS);
        let (sources, handles) = fake_sources(
            SourceState::Active,
            SourceState::Active,
            SourceState::Active,
        );
        let clock = FakeClock::new(1199);
        let (mut engine, outcomes) = CaptureEngine::new(
            sources,
            EngineConfig::default(),
            &mut recovery,
            LocalSegmentFs::new(root.clone()),
            Box::new(clock.clone()),
        )
        .unwrap();
        assert_eq!(
            outcomes,
            vec![RecoveryOutcome::Deferred(segment_for(
                600,
                DEFAULT_SEGMENT_SECS
            ))]
        );
        engine.set_source_choices(SetupSnapshot {
            screen: true,
            mic: true,
            ..Default::default()
        });
        engine.start();
        let live = root.join("3.incomplete").join(&partial);
        fs::write(&live, b"working").unwrap();
        fs::remove_dir(stale.join(&partial)).unwrap();
        fs::write(stale.join(&partial), b"unfinished").unwrap();
        engine.pump();
        assert!(live.is_file());
        let store = LocalSealedStore::new(root.clone(), DEFAULT_SEGMENT_SECS);
        assert_eq!(store.scan().unwrap()[0].files, [AUDIO_FILE_NAME]);
        emit_screen(&engine.sink(), 0..1);
        engine.sink().emit(CaptureChunk {
            source: SourceKind::Mic,
            seq: 1,
            data: vec![1; 32000],
            format: Some(fmt),
            at_us: None,
        });
        engine.pump();
        assert_eq!(handles.screen_encoder.health_snapshot().samples_written, 1);
        handles
            .screen_encoder
            .push_finalize_error(EncoderError::new(
                EncoderErrorKind::FinalizeFailed,
                "unfinished",
            ));
        engine.apply_command(EngineCommand::SetSourceEnabled {
            kind: SourceKind::Screen,
            enabled: false,
        });
        clock.set(1200);
        engine.pump();
        let pending = store.scan().unwrap();
        assert_eq!(pending.len(), 2);
        assert_eq!(pending[1].files, [AUDIO_FILE_NAME]);
        assert_eq!(
            observer_audio::flac_duration_secs(&store.read_file(3, AUDIO_FILE_NAME).unwrap()),
            Some(1.0)
        );
        engine.stop();
        // Restart in an existing window with only screen enabled. Neither
        // retained input has a writer in this process.
        let adopted = root.join("5.incomplete");
        fs::create_dir_all(&adopted).unwrap();
        fs::write(
            adopted.join("mic.fmt.json"),
            serde_json::to_vec(&fmt).unwrap(),
        )
        .unwrap();
        fs::write(adopted.join("mic.pcm"), vec![1; 32000]).unwrap();
        fs::write(adopted.join("existing_desktop_activity.jsonl"), b"{}\n").unwrap();
        clock.set(1500);
        let (sources, handles) = active_sources();
        let (mut engine, _) = CaptureEngine::new(
            sources,
            EngineConfig::default(),
            &mut FakeRecoveryFs::default(),
            LocalSegmentFs::new(root.clone()),
            Box::new(clock.clone()),
        )
        .unwrap();
        engine.set_source_choices(SetupSnapshot {
            screen: true,
            ..Default::default()
        });
        engine.start();
        emit_screen(&engine.sink(), 0..1);
        engine.pump();
        handles
            .screen_encoder
            .push_finalize_error(EncoderError::new(
                EncoderErrorKind::FinalizeFailed,
                "unfinished",
            ));
        clock.set(1800);
        engine.pump();
        let retained = store
            .scan()
            .unwrap()
            .into_iter()
            .find(|entry| entry.index == 5)
            .unwrap();
        assert_eq!(
            retained.files,
            [AUDIO_FILE_NAME, "existing_desktop_activity.jsonl"]
        );
        engine.stop();
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn reopened_mix_with_an_orphan_keeps_only_public_inputs_in_transport() {
        use observer_model::{AudioFormat, AUDIO_FILE_NAME, AUDIO_SOURCES_FILE_NAME};
        use pl_transport_win::sealed::{LocalSealedStore, SealedStore};
        use platform_win::{LocalRecoveryFs, LocalSegmentFs};
        use std::fs;
        for startup in [true, false] {
            let root =
                std::env::temp_dir().join(format!("prior-mix-{}-{startup}", std::process::id()));
            let mut writer = LocalSegmentFs::new(root.clone());
            let key = segment_for(600, DEFAULT_SEGMENT_SECS);
            let dir = std::path::PathBuf::from(writer.open_incomplete(key).unwrap());
            let fmt = AudioFormat {
                sample_rate_hz: 16000,
                channels: 1,
                bits_per_sample: 16,
                is_float: false,
            };
            let mix = observer_audio::combine_to_flac(Some((&vec![1; 32000], fmt)), None)
                .unwrap()
                .unwrap();
            fs::write(dir.join(AUDIO_FILE_NAME), &mix).unwrap();
            fs::write(dir.join(AUDIO_SOURCES_FILE_NAME), br#"["microphone"]"#).unwrap();
            fs::write(dir.join("mic.fmt.json"), b"{").unwrap();
            writer
                .write_chunk(
                    key,
                    &CaptureChunk {
                        source: SourceKind::Mic,
                        seq: 0,
                        data: vec![2; 32000],
                        format: Some(fmt),
                        at_us: None,
                    },
                )
                .unwrap();
            if startup {
                drop(writer);
                let mut recovery = LocalRecoveryFs::new(root.clone(), DEFAULT_SEGMENT_SECS);
                let stale = recovery.scan_incomplete().unwrap();
                recovery.finalize(&stale[0]).unwrap();
            } else {
                writer.finalize(key, None).unwrap();
            }
            let store = LocalSealedStore::new(root.clone(), DEFAULT_SEGMENT_SECS);
            let visible = store.scan().unwrap().pop().unwrap();
            assert_eq!(visible.files, [AUDIO_FILE_NAME, "mic.fmt.json", "mic.pcm"]);
            assert_eq!(visible.audio_sources, ["microphone"]);
            assert_eq!(store.read_file(key.index, AUDIO_FILE_NAME).unwrap(), mix);
            fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn failed_clear_retries_while_locked_without_starting_inputs() {
        use std::fs;
        let dir = std::env::temp_dir().join(format!("pause-clear-{}", std::process::id()));
        let path = dir.join("pause.txt");
        let clock = FakeClock::new(1000);
        FilePauseStore::new(path.clone())
            .save(HeldPause::Until(1005))
            .unwrap();
        let (sources, handles) = active_sources();
        let mut engine = engine_with(
            clock.clone(),
            FakeSegmentFs::default(),
            EngineConfig::default(),
            sources,
        );
        engine.hold_owner_pause_in(Box::new(FilePauseStore::new(path.clone())));
        engine.start();
        engine.apply_command(EngineCommand::Pause {
            reason: PauseReason::SessionLocked,
            duration_secs: None,
        });
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        clock.set(1005);
        engine.pump();
        assert!(engine.health_dump().pause_save_error.is_some());
        fs::remove_dir(&path).unwrap();
        FilePauseStore::new(path.clone())
            .save(HeldPause::UntilResumed)
            .unwrap();
        engine.pump();
        assert!(!path.exists());
        assert!(engine.health_dump().pause_save_error.is_none());
        assert_eq!(handles.screen.starts(), 0);
        engine.apply_command(EngineCommand::SystemResume);
        assert_eq!(handles.screen.starts(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn failed_pause_save_recovers_before_restart() {
        for method in ["pump", "shutdown", "resume", "expiry"] {
            let dir =
                std::env::temp_dir().join(format!("save-pause-{method}-{}", std::process::id()));
            let clock = FakeClock::new(1000);
            let path = dir.join("pause.txt");
            let start = || {
                let (sources, handles) = active_sources();
                let mut engine = engine_with(
                    clock.clone(),
                    FakeSegmentFs::default(),
                    EngineConfig::default(),
                    sources,
                );
                engine.hold_owner_pause_in(Box::new(FilePauseStore::new(path.clone())));
                engine.start();
                (engine, handles)
            };
            std::fs::create_dir_all(path.with_extension("tmp")).unwrap();
            let (mut engine, _) = start();
            engine.apply_command(EngineCommand::Pause {
                reason: PauseReason::Operator,
                duration_secs: (method == "expiry").then_some(5),
            });
            engine.pump();
            assert_eq!(engine.health_dump().app_state, AppPhase::Paused);
            assert!(engine.health_dump().pause_save_error.is_some());
            if method == "resume" {
                engine.apply_command(EngineCommand::Resume);
            }
            if method == "expiry" {
                clock.set(1005);
            }
            std::fs::remove_dir(path.with_extension("tmp")).unwrap();
            let paused = matches!(method, "pump" | "shutdown");
            if method != "shutdown" {
                engine.pump();
                assert_eq!(
                    FilePauseStore::new(path.clone()).load(),
                    paused.then_some(HeldPause::UntilResumed)
                );
                assert!(engine.health_dump().pause_save_error.is_none());
            }
            engine.stop();
            drop(engine);
            let (engine, handles) = start();
            assert_eq!(engine.health_dump().app_state == AppPhase::Paused, paused);
            assert_eq!(handles.mic.starts(), usize::from(!paused));
            assert_eq!(handles.system_audio.starts(), usize::from(!paused));
            assert_eq!(handles.screen.starts(), usize::from(!paused));
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }

    fn restarted_with(
        clock: FakeClock,
        store: &MemoryPauseStore,
    ) -> (CaptureEngine<FakeSegmentFs>, Handles) {
        let (sources, handles) = active_sources();
        let mut engine = engine_with(
            clock,
            FakeSegmentFs::default(),
            EngineConfig::default(),
            sources,
        );
        engine.hold_owner_pause_in(Box::new(store.clone()));
        engine.start();
        (engine, handles)
    }

    #[test]
    fn until_resumed_survives_a_restart_and_starts_nothing() {
        let store = MemoryPauseStore::default();
        let (mut engine, _) = restarted_with(FakeClock::new(1_000), &store);
        engine.apply_command(EngineCommand::Pause {
            reason: PauseReason::Operator,
            duration_secs: None,
        });
        assert_eq!(store.held(), Some(HeldPause::UntilResumed));
        engine.stop();

        let clock = FakeClock::new(90_000);
        let (mut engine, handles) = restarted_with(clock.clone(), &store);
        assert_eq!(engine.health_dump().app_state, AppPhase::Paused);
        assert_eq!(handles.screen.starts(), 0);
        assert_eq!(handles.system_audio.starts(), 0);
        assert_eq!(handles.mic.starts(), 0);
        assert!(engine.health_dump().segment_dir.is_none());
        let pause = engine.health_dump().pause.expect("paused");
        assert_eq!(pause.reason, PauseReason::Operator);
        assert_eq!(pause.seconds_remaining, None);
        clock.set(990_000);
        engine.pump();
        assert_eq!(engine.health_dump().app_state, AppPhase::Paused);

        engine.apply_command(EngineCommand::Resume);
        assert_eq!(handles.screen.starts(), 1);
        assert_eq!(engine.health_dump().app_state, AppPhase::Observing);
        assert_eq!(store.held(), None);
        let (engine, handles) = restarted_with(clock, &store);
        assert_eq!(engine.health_dump().app_state, AppPhase::Observing);
        assert_eq!(handles.screen.starts(), 1);
    }

    #[test]
    fn timed_pause_survives_a_restart_and_ends_at_its_deadline() {
        let store = MemoryPauseStore::default();
        let clock = FakeClock::new(1_000);
        let (mut engine, _) = restarted_with(clock.clone(), &store);
        engine.apply_command(EngineCommand::Pause {
            reason: PauseReason::Operator,
            duration_secs: Some(900),
        });
        assert_eq!(store.held(), Some(HeldPause::Until(1_900)));
        engine.stop();

        clock.set(1_600);
        let (mut engine, handles) = restarted_with(clock.clone(), &store);
        assert_eq!(engine.health_dump().app_state, AppPhase::Paused);
        assert_eq!(
            engine.health_dump().pause.unwrap().seconds_remaining,
            Some(300)
        );
        assert_eq!(handles.screen.starts(), 0);
        clock.set(1_899);
        engine.pump();
        assert_eq!(engine.health_dump().app_state, AppPhase::Paused);
        clock.set(1_900);
        engine.pump();
        assert_eq!(engine.health_dump().app_state, AppPhase::Observing);
        assert_eq!(handles.screen.starts(), 1);
        assert_eq!(store.held(), None);
    }

    #[test]
    fn timed_pause_restarted_after_its_deadline_observes() {
        let store = MemoryPauseStore::holding(HeldPause::Until(1_900));
        let (engine, handles) = restarted_with(FakeClock::new(1_900), &store);
        assert_eq!(engine.health_dump().app_state, AppPhase::Observing);
        assert_eq!(handles.screen.starts(), 1);
        assert_eq!(store.held(), None);
    }

    #[test]
    fn unlock_and_wake_do_not_end_the_owners_pause() {
        let store = MemoryPauseStore::default();
        let (mut engine, handles) = restarted_with(FakeClock::new(1_000), &store);
        engine.apply_command(EngineCommand::Pause {
            reason: PauseReason::Operator,
            duration_secs: None,
        });
        for reason in [PauseReason::SessionLocked, PauseReason::SystemSuspending] {
            engine.apply_command(EngineCommand::Pause {
                reason,
                duration_secs: None,
            });
            engine.apply_command(EngineCommand::SystemResume);
            assert_eq!(engine.health_dump().app_state, AppPhase::Paused);
            assert_eq!(
                engine.health_dump().pause.unwrap().reason,
                PauseReason::Operator
            );
        }
        assert_eq!(handles.screen.starts(), 1, "capture never restarted");
        assert_eq!(store.held(), Some(HeldPause::UntilResumed));
    }

    #[test]
    fn a_lock_pause_is_never_recorded_and_unlock_resumes() {
        let store = MemoryPauseStore::default();
        let (mut engine, handles) = restarted_with(FakeClock::new(1_000), &store);
        engine.apply_command(EngineCommand::Pause {
            reason: PauseReason::SessionLocked,
            duration_secs: None,
        });
        assert_eq!(engine.health_dump().app_state, AppPhase::Paused);
        assert_eq!(store.held(), None);
        engine.apply_command(EngineCommand::SystemResume);
        assert_eq!(engine.health_dump().app_state, AppPhase::Observing);
        assert_eq!(handles.screen.starts(), 2);
    }

    #[test]
    fn owner_deadline_while_locked_waits_for_unlock() {
        let store = MemoryPauseStore::default();
        let clock = FakeClock::new(1_000);
        let (mut engine, handles) = restarted_with(clock.clone(), &store);
        engine.apply_command(EngineCommand::Pause {
            reason: PauseReason::Operator,
            duration_secs: Some(900),
        });
        engine.apply_command(EngineCommand::Pause {
            reason: PauseReason::SessionLocked,
            duration_secs: None,
        });
        clock.set(1_900);
        engine.pump();
        assert_eq!(engine.health_dump().app_state, AppPhase::Paused);
        assert_eq!(handles.screen.starts(), 1, "no capture while locked");
        assert_eq!(store.held(), None, "the owner's pause has ended");
        engine.apply_command(EngineCommand::SystemResume);
        assert_eq!(engine.health_dump().app_state, AppPhase::Observing);
        assert_eq!(handles.screen.starts(), 2);
    }

    #[test]
    fn pause_stops_capture_seals_at_boundary_and_auto_resumes_at_deadline() {
        let clock = FakeClock::new(1_000);
        let segment_fs = FakeSegmentFs::default();
        let segment_view = segment_fs.clone();
        let (sources, handles) = active_sources();
        let mut engine = engine_with(clock.clone(), segment_fs, EngineConfig::default(), sources);
        engine.start();
        assert!(
            engine.health_dump().segment_dir.is_some(),
            "a segment is open while observing"
        );
        let stops_before = handles.screen.stops();

        // Pause for 900s at t=1000 -> auto-resume deadline 1900.
        engine.apply_command(EngineCommand::Pause {
            reason: PauseReason::Operator,
            duration_secs: Some(900),
        });

        // A real pause: sources stopped, phase Paused, and the open segment
        // remains incomplete until its clock boundary.
        assert_eq!(engine.health_dump().app_state, AppPhase::Paused);
        assert!(
            handles.screen.stops() > stops_before,
            "screen source stopped"
        );
        assert!(
            engine.health_dump().segment_dir.is_some(),
            "the open segment stays unsealed while paused"
        );
        assert!(
            segment_view
                .events()
                .iter()
                .all(|e| !matches!(e, FsEvent::Finalize(_))),
            "pause must not finalize the segment"
        );
        assert_eq!(
            engine.health_dump().pause.unwrap().seconds_remaining,
            Some(900)
        );

        // Before the boundary and deadline, pumping keeps it paused and unsealed.
        clock.set(1_199);
        engine.pump();
        assert_eq!(engine.health_dump().app_state, AppPhase::Paused);
        assert_eq!(
            engine.health_dump().pause.unwrap().seconds_remaining,
            Some(701)
        );
        assert!(
            segment_view
                .events()
                .iter()
                .all(|e| !matches!(e, FsEvent::Finalize(_))),
            "pre-boundary pump must not finalize"
        );

        // At the boundary, the paused segment seals once and no successor opens.
        clock.set(1_200);
        engine.pump();
        assert_eq!(engine.health_dump().app_state, AppPhase::Paused);
        assert!(
            segment_view
                .events()
                .iter()
                .any(|e| matches!(e, FsEvent::Finalize(_))),
            "the segment is finalized on the first boundary tick"
        );
        assert!(engine.health_dump().segment_dir.is_none());

        // At the deadline, the engine auto-resumes and re-opens a segment.
        clock.set(1_900);
        engine.pump();
        assert_eq!(engine.health_dump().app_state, AppPhase::Observing);
        assert!(engine.health_dump().pause.is_none());
        assert!(
            engine.health_dump().segment_dir.is_some(),
            "a fresh segment is open after auto-resume"
        );
    }

    #[test]
    fn toggle_pause_flips_between_observing_and_paused() {
        let (sources, _) = active_sources();
        let mut engine = engine_with(
            FakeClock::new(0),
            FakeSegmentFs::default(),
            EngineConfig::default(),
            sources,
        );
        engine.start();
        assert_eq!(engine.health_dump().app_state, AppPhase::Observing);

        // Hotkey once -> indefinite pause.
        engine.apply_command(EngineCommand::TogglePause);
        assert_eq!(engine.health_dump().app_state, AppPhase::Paused);
        assert_eq!(engine.health_dump().pause.unwrap().seconds_remaining, None);

        // Hotkey again -> resume.
        engine.apply_command(EngineCommand::TogglePause);
        assert_eq!(engine.health_dump().app_state, AppPhase::Observing);
        assert!(engine.health_dump().pause.is_none());
    }

    #[test]
    fn indefinite_pause_never_auto_resumes() {
        let clock = FakeClock::new(1_000);
        let (sources, _) = active_sources();
        let mut engine = engine_with(
            clock.clone(),
            FakeSegmentFs::default(),
            EngineConfig::default(),
            sources,
        );
        engine.start();
        engine.apply_command(EngineCommand::Pause {
            reason: PauseReason::Operator,
            duration_secs: None,
        });
        assert_eq!(engine.health_dump().pause.unwrap().seconds_remaining, None);
        clock.set(u64::MAX / 2);
        engine.pump();
        assert_eq!(engine.health_dump().app_state, AppPhase::Paused);
    }

    #[test]
    fn refresh_health_carries_app_owned_views_forward() {
        let (sources, _) = active_sources();
        let mut engine = engine_with(
            FakeClock::new(0),
            FakeSegmentFs::default(),
            EngineConfig::default(),
            sources,
        );
        // Seed the app-owned views into the shared dump (as the beacon command would).
        let handle = engine.health_handle();
        handle
            .lock()
            .unwrap()
            .views
            .insert("settings".to_string(), ViewRenderState::Rendered);

        // A wholesale refresh rebuilds the dump from scratch (empty views) ...
        assert!(engine.health_dump().views.is_empty());
        engine.refresh_health();

        // ... but must preserve the earned beacon on both the shared handle and the
        // watch channel.
        assert_eq!(
            handle.lock().unwrap().views.get("settings"),
            Some(&ViewRenderState::Rendered)
        );
        assert_eq!(
            engine.health_watch().borrow().views.get("settings"),
            Some(&ViewRenderState::Rendered)
        );
    }

    #[test]
    fn refresh_health_carries_sync_overlay_fields_forward() {
        let (sources, _) = active_sources();
        let mut engine = engine_with(
            FakeClock::new(0),
            FakeSegmentFs::default(),
            EngineConfig::default(),
            sources,
        );
        let handle = engine.health_handle();
        {
            let mut h = handle.lock().unwrap();
            h.sync.other_waiting = 3;
            h.sync.holds_uncounted = true;
            h.sync.has_refused = true;
            h.sync.waiting_sources = vec!["screen".into(), "browsers".into()];
            h.sync.actively_transferring = true;
            h.sync.syncing_lingers = true;
        }
        engine.refresh_health();
        let after = handle.lock().unwrap().clone();
        assert_eq!(after.sync.other_waiting, 3);
        assert!(after.sync.holds_uncounted);
        assert!(after.sync.has_refused);
        assert_eq!(after.sync.waiting_sources, vec!["screen", "browsers"]);
        assert!(after.sync.actively_transferring);
        assert!(after.sync.syncing_lingers);
    }

    #[test]
    fn refresh_health_carries_pump_degraded_forward() {
        let (sources, _) = active_sources();
        let mut engine = engine_with(
            FakeClock::new(0),
            FakeSegmentFs::default(),
            EngineConfig::default(),
            sources,
        );
        let handle = engine.health_handle();
        handle.lock().unwrap().pump_degraded = true;

        assert!(!engine.health_dump().pump_degraded);
        engine.refresh_health();

        assert!(handle.lock().unwrap().pump_degraded);
        assert!(engine.health_watch().borrow().pump_degraded);
    }

    #[test]
    fn refresh_health_carries_the_screenshots_state_forward() {
        let (sources, _) = active_sources();
        let mut engine = engine_with(
            FakeClock::new(0),
            FakeSegmentFs::default(),
            EngineConfig::default(),
            sources,
        );
        let handle = engine.health_handle();
        handle.lock().unwrap().screenshots_state = Some(observer_model::ScreenshotsState::On);
        engine.refresh_health();
        assert_eq!(
            handle.lock().unwrap().screenshots_state,
            Some(observer_model::ScreenshotsState::On)
        );
    }

    #[test]
    fn refresh_health_carries_listener_faults_forward() {
        let (sources, _) = active_sources();
        let mut engine = engine_with(
            FakeClock::new(0),
            FakeSegmentFs::default(),
            EngineConfig::default(),
            sources,
        );
        engine.start();
        let handle = engine.health_handle();
        handle.lock().unwrap().listener_faults.health = Some("bind: error".into());
        handle.lock().unwrap().listener_faults.control = Some("serve: error".into());

        assert!(engine.health_dump().listener_faults.health.is_none());
        engine.refresh_health();

        assert_eq!(
            handle.lock().unwrap().listener_faults.health.as_deref(),
            Some("bind: error")
        );
        assert_eq!(
            engine
                .health_watch()
                .borrow()
                .listener_faults
                .control
                .as_deref(),
            Some("serve: error")
        );

        engine.apply_command(EngineCommand::Pause {
            reason: PauseReason::Operator,
            duration_secs: None,
        });
        assert_eq!(engine.health_watch().borrow().app_state, AppPhase::Paused);
        assert_eq!(
            engine
                .health_watch()
                .borrow()
                .listener_faults
                .health
                .as_deref(),
            Some("bind: error")
        );
        assert_eq!(
            engine
                .health_watch()
                .borrow()
                .listener_faults
                .control
                .as_deref(),
            Some("serve: error")
        );

        handle.lock().unwrap().listener_faults = observer_model::ListenerFaults::default();
        engine.apply_command(EngineCommand::Resume);
        assert_eq!(
            engine.health_watch().borrow().app_state,
            AppPhase::Observing
        );
        assert!(engine
            .health_watch()
            .borrow()
            .listener_faults
            .health
            .is_none());
        assert!(engine
            .health_watch()
            .borrow()
            .listener_faults
            .control
            .is_none());
    }

    #[test]
    fn rotation_preserves_every_audio_chunk_once_and_splits_segments() {
        let clock = FakeClock::new(299);
        let segment_fs = FakeSegmentFs::default();
        let segment_view = segment_fs.clone();
        let (sources, _) = active_sources();
        let mut engine = engine_with(clock.clone(), segment_fs, EngineConfig::default(), sources);
        engine.start();
        let sink = engine.sink();

        emit_audio(&sink, SourceKind::SystemAudio, 0..5);
        engine.pump();

        clock.set(300);
        emit_audio(&sink, SourceKind::SystemAudio, 5..8);
        engine.pump();

        emit_audio(&sink, SourceKind::SystemAudio, 8..11);
        engine.pump();

        let writes = segment_view.writes();
        let seqs: BTreeSet<u64> = writes.iter().map(|(_, _, seq)| *seq).collect();
        assert_eq!(seqs, (0..11).collect());
        assert_eq!(writes.len(), 11);

        let keys: BTreeSet<SegmentKey> = writes.iter().map(|(key, _, _)| *key).collect();
        assert!(keys.len() >= 2, "writes did not span multiple segment keys");

        let old = segment_for(299, DEFAULT_SEGMENT_SECS);
        let new = segment_for(300, DEFAULT_SEGMENT_SECS);
        let events = segment_view.events();
        let finalize_old = events
            .iter()
            .position(|event| *event == FsEvent::Finalize(old))
            .unwrap();
        let open_new = events
            .iter()
            .position(|event| *event == FsEvent::Open(new))
            .unwrap();
        assert!(finalize_old < open_new);
    }

    #[test]
    fn rotation_finalizes_encoder_before_sealing_segment() {
        let clock = FakeClock::new(299);
        let segment_fs = FakeSegmentFs::default();
        let segment_view = segment_fs.clone();
        let encoder = FakeScreenEncoder::with_events(segment_view.event_log());
        let (sources, _) = active_sources_with_encoder(encoder);
        let mut engine = engine_with(clock.clone(), segment_fs, EngineConfig::default(), sources);
        engine.start();

        emit_screen(&engine.sink(), 0..1);
        engine.pump();

        clock.set(300);
        engine.pump();

        let old = segment_for(299, DEFAULT_SEGMENT_SECS);
        let events = segment_view.events();
        let encoder_finalize = events
            .iter()
            .position(|event| *event == FsEvent::EncoderFinalize)
            .unwrap();
        let segment_finalize = events
            .iter()
            .position(|event| *event == FsEvent::Finalize(old))
            .unwrap();
        assert!(encoder_finalize < segment_finalize);
    }

    #[test]
    fn stop_threads_video_end_hint_to_segment_finalize() {
        let segment_fs = FakeSegmentFs::default();
        let segment_view = segment_fs.clone();
        let encoder = FakeScreenEncoder::default();
        encoder.set_video_end_secs(Some(123.0));
        let (sources, _) = active_sources_with_encoder(encoder);
        let mut engine = engine_with(
            FakeClock::new(0),
            segment_fs,
            EngineConfig::default(),
            sources,
        );

        engine.start();
        emit_screen(&engine.sink(), 0..1);
        engine.pump();
        engine.stop();

        assert_eq!(segment_view.video_ends(), vec![Some(123.0)]);
    }

    #[test]
    fn stop_does_not_reuse_stale_video_end_when_segment_had_no_screen_frames() {
        let segment_fs = FakeSegmentFs::default();
        let segment_view = segment_fs.clone();
        let encoder = FakeScreenEncoder::default();
        encoder.set_video_end_secs(Some(123.0));
        let (sources, _) = active_sources_with_encoder(encoder);
        let mut engine = engine_with(
            FakeClock::new(0),
            segment_fs,
            EngineConfig::default(),
            sources,
        );

        engine.start();
        engine.stop();

        assert_eq!(segment_view.video_ends(), vec![None]);
    }

    #[test]
    fn fault_provenance_is_preserved_in_health() {
        let config = EngineConfig {
            lifecycle: BackoffConfig {
                breaker_threshold: 1,
                ..BackoffConfig::default()
            },
            ..EngineConfig::default()
        };
        let (sources, _) = fake_sources(
            SourceState::Faulted {
                reason: ErrorReason::EndpointLost,
                detail: "x".into(),
            },
            SourceState::Active,
            SourceState::NoInputDevice,
        );
        let mut engine = engine_with(FakeClock::new(0), FakeSegmentFs::default(), config, sources);

        engine.start();
        engine.pump();

        let dump = engine.health_dump();
        let screen = dump
            .sources
            .iter()
            .find(|source| source.kind == SourceKind::Screen)
            .unwrap();
        match &screen.state {
            SourceState::Faulted { reason, detail } => {
                assert_eq!(*reason, ErrorReason::EndpointLost);
                assert!(detail.contains("x"));
                assert!(detail.contains(BREAKER_OPEN_MARKER));
            }
            other => panic!("expected faulted state, got {other:?}"),
        }
        assert_eq!(dump.app_state, AppPhase::Error);
    }

    #[test]
    fn breaker_visibility_marks_give_up_but_not_transient_faults() {
        let config = EngineConfig {
            lifecycle: BackoffConfig {
                breaker_threshold: 1,
                ..BackoffConfig::default()
            },
            ..EngineConfig::default()
        };
        let (sources, _) = fake_sources(
            SourceState::Faulted {
                reason: ErrorReason::EndpointLost,
                detail: "gone".into(),
            },
            SourceState::Active,
            SourceState::NoInputDevice,
        );
        let mut engine = engine_with(FakeClock::new(0), FakeSegmentFs::default(), config, sources);
        engine.start();

        let screen = engine
            .health_dump()
            .sources
            .into_iter()
            .find(|source| source.kind == SourceKind::Screen)
            .unwrap();
        match screen.state {
            SourceState::Faulted { detail, .. } => {
                assert!(detail.contains(BREAKER_OPEN_MARKER));
            }
            other => panic!("expected faulted state, got {other:?}"),
        }

        let clock = FakeClock::new(0);
        let config = EngineConfig {
            lifecycle: BackoffConfig {
                breaker_threshold: 2,
                ..BackoffConfig::default()
            },
            ..EngineConfig::default()
        };
        let (sources, _) = fake_sources(
            SourceState::Faulted {
                reason: ErrorReason::EndpointLost,
                detail: "gone".into(),
            },
            SourceState::Active,
            SourceState::NoInputDevice,
        );
        let mut engine = engine_with(clock.clone(), FakeSegmentFs::default(), config, sources);
        engine.start();

        // First transient retriable fault is absorbed calmly while retry is scheduled.
        let dump = engine.health_dump();
        let screen = dump
            .sources
            .iter()
            .find(|source| source.kind == SourceKind::Screen)
            .unwrap();
        assert_eq!(screen.state, SourceState::Inactive);
        assert_ne!(dump.app_state, AppPhase::Error);
        assert!(engine.retry_at_epoch_secs.contains_key(&SourceKind::Screen));

        // Second consecutive failure opens the breaker and surfaces faulted provenance.
        let retry_at = engine.retry_at_epoch_secs[&SourceKind::Screen];
        clock.set(retry_at);
        engine.pump();
        let dump = engine.health_dump();
        let screen = dump
            .sources
            .iter()
            .find(|source| source.kind == SourceKind::Screen)
            .unwrap();
        match &screen.state {
            SourceState::Faulted { detail, .. } => {
                assert!(detail.contains(BREAKER_OPEN_MARKER));
            }
            other => panic!("expected faulted state after breaker opens, got {other:?}"),
        }
        assert_eq!(dump.app_state, AppPhase::Error);
    }

    #[test]
    fn refused_permission_is_not_retried_or_breaker_marked() {
        let config = EngineConfig {
            lifecycle: BackoffConfig {
                breaker_threshold: 1,
                ..BackoffConfig::default()
            },
            ..EngineConfig::default()
        };
        let (sources, _) = fake_sources(
            SourceState::Active,
            SourceState::Active,
            SourceState::Faulted {
                reason: ErrorReason::AccessDenied,
                detail: String::new(),
            },
        );
        let mut engine = engine_with(FakeClock::new(0), FakeSegmentFs::default(), config, sources);
        engine.start();
        engine.pump();

        assert!(!engine.retry_at_epoch_secs.contains_key(&SourceKind::Mic));
        let dump = engine.health_dump();
        let mic = dump
            .sources
            .iter()
            .find(|source| source.kind == SourceKind::Mic)
            .unwrap();
        assert_eq!(
            mic.state,
            SourceState::Faulted {
                reason: ErrorReason::AccessDenied,
                detail: String::new(),
            }
        );
        assert_eq!(dump.app_state, AppPhase::Observing);
    }

    #[test]
    fn resume_from_breaker_open_restarts_sources_and_clears_marker() {
        let (mut engine, handles) = breaker_open_engine();
        let starts_before = (
            handles.screen.starts(),
            handles.system_audio.starts(),
            handles.mic.starts(),
        );

        handles.screen.set_state(SourceState::Active);
        engine.apply_command(EngineCommand::Resume);

        assert_eq!(handles.screen.starts(), starts_before.0 + 1);
        assert_eq!(handles.system_audio.starts(), starts_before.1 + 1);
        assert_eq!(handles.mic.starts(), starts_before.2 + 1);
        assert!(!fault_details_contain(
            &engine.health_dump(),
            BREAKER_OPEN_MARKER
        ));
    }

    #[test]
    fn resume_from_cleared_fault_rederives_observing() {
        let (mut engine, handles) = breaker_open_engine();

        handles.screen.set_state(SourceState::Active);
        engine.apply_command(EngineCommand::Resume);

        assert_eq!(engine.health_dump().app_state, AppPhase::Observing);
    }

    #[test]
    fn resume_with_persistent_fault_stays_error() {
        let (mut engine, handles) = breaker_open_engine();
        handles
            .screen
            .queue_start_error(SourceError::new(ErrorReason::EndpointLost, "still gone"));

        engine.apply_command(EngineCommand::Resume);

        let phase = engine.health_dump().app_state;
        assert_eq!(phase, AppPhase::Error);
        assert_ne!(phase, AppPhase::Starting);
        assert_ne!(phase, AppPhase::Observing);
    }

    #[test]
    fn no_mic_does_not_block_observing() {
        let (sources, _) = active_sources();
        let mut engine = engine_with(
            FakeClock::new(0),
            FakeSegmentFs::default(),
            EngineConfig::default(),
            sources,
        );

        engine.start();
        engine.pump();

        assert_eq!(engine.health_dump().app_state, AppPhase::Observing);
    }

    #[test]
    fn storage_finalize_failures_retry_past_source_breaker_threshold_and_recover() {
        let config = EngineConfig {
            segment_secs: 10_000,
            ..EngineConfig::default()
        };
        let clock = FakeClock::new(9_999);
        let segment_fs = FakeSegmentFs::default();
        let segment_view = segment_fs.clone();
        segment_fs.fail_next_finalizes(10);
        let (sources, _) = active_sources();
        let mut engine = engine_with(clock.clone(), segment_fs, config, sources);

        engine.start();
        clock.set(10_000);
        engine.pump();

        assert!(engine.health_dump().storage.is_some());
        assert_ne!(engine.health_dump().app_state, AppPhase::Observing);
        assert_eq!(engine.pending_seals.len(), 1);

        for _ in 0..10 {
            if engine.pending_seals.is_empty() {
                break;
            }
            let retry_at = engine.storage_retry_at.unwrap();
            clock.set(retry_at.saturating_add(60));
            engine.pump();
        }

        assert!(engine.pending_seals.is_empty());
        assert!(engine.health_dump().storage.is_none());
        assert_eq!(engine.health_dump().app_state, AppPhase::Observing);

        clock.set(20_000);
        engine.pump();
        let later = segment_for(10_000, config.segment_secs);
        assert!(segment_view.events().contains(&FsEvent::Finalize(later)));
    }

    #[test]
    fn storage_write_fault_uses_storage_facet_not_audio_source_fault() {
        let clock = FakeClock::new(0);
        let segment_fs = FakeSegmentFs::default();
        segment_fs.fail_next_writes(1);
        let (sources, handles) = active_sources();
        let mut engine = engine_with(clock, segment_fs, EngineConfig::default(), sources);
        engine.start();

        emit_audio(&engine.sink(), SourceKind::SystemAudio, 0..1);
        engine.pump();

        let dump = engine.health_dump();
        assert!(dump.storage.is_some());
        assert_ne!(dump.app_state, AppPhase::Observing);
        for kind in [SourceKind::SystemAudio, SourceKind::Mic] {
            let report = dump
                .sources
                .iter()
                .find(|source| source.kind == kind)
                .unwrap();
            assert!(
                !matches!(
                    report.state,
                    SourceState::Faulted {
                        reason: ErrorReason::WriteFailed,
                        ..
                    }
                ),
                "{kind:?} should not be blamed for storage writes"
            );
        }

        let display_changes = handles.screen.display_changes();
        engine.apply_command(EngineCommand::DisplayChanged);
        assert_eq!(handles.screen.display_changes(), display_changes + 1);
    }

    #[test]
    fn pending_seal_sweep_accumulates_multiple_past_keys_and_never_seals_live_key() {
        let clock = FakeClock::new(299);
        let segment_fs = FakeSegmentFs::default();
        let segment_view = segment_fs.clone();
        segment_fs.fail_next_finalizes(10);
        let (sources, _) = active_sources();
        let mut engine = engine_with(
            clock.clone(),
            segment_fs.clone(),
            EngineConfig::default(),
            sources,
        );

        engine.start();
        clock.set(300);
        engine.pump();
        clock.set(600);
        engine.pump();

        let first = segment_for(299, DEFAULT_SEGMENT_SECS);
        let second = segment_for(300, DEFAULT_SEGMENT_SECS);
        let live = segment_for(600, DEFAULT_SEGMENT_SECS);
        assert_eq!(engine.pending_seals.len(), 2);
        assert!(engine.pending_seals.contains_key(&first));
        assert!(engine.pending_seals.contains_key(&second));
        assert_eq!(engine.current_segment.as_ref().unwrap().key, live);

        segment_fs.fail_next_finalizes(0);
        let retry_at = engine.storage_retry_at.unwrap();
        clock.set(retry_at.saturating_add(1));
        engine.pump();

        assert!(engine.pending_seals.is_empty());
        let events = segment_view.events();
        assert!(events.contains(&FsEvent::Finalize(first)));
        assert!(events.contains(&FsEvent::Finalize(second)));
        assert!(!events.contains(&FsEvent::Finalize(live)));
    }

    #[test]
    fn display_change_forwards_to_screen_source() {
        let (sources, handles) = active_sources();
        let mut engine = engine_with(
            FakeClock::new(0),
            FakeSegmentFs::default(),
            EngineConfig::default(),
            sources,
        );

        engine.on_display_changed();

        assert_eq!(handles.screen.display_changes(), 1);
    }

    #[test]
    fn frame_rate_is_measured_from_screen_chunks_and_elapsed_time() {
        let clock = FakeClock::new(0);
        let (sources, _) = active_sources();
        let mut engine = engine_with(
            clock.clone(),
            FakeSegmentFs::default(),
            EngineConfig::default(),
            sources,
        );
        engine.start();
        let sink = engine.sink();

        clock.set(5);
        emit_screen(&sink, 0..10);
        engine.pump();

        assert_eq!(engine.health_dump().frame_rate, Some(2));
    }

    #[test]
    fn finalize_error_leaves_segment_incomplete_and_faults_screen_write_failed() {
        let clock = FakeClock::new(299);
        let segment_fs = FakeSegmentFs::default();
        let segment_view = segment_fs.clone();
        let encoder = FakeScreenEncoder::with_events(segment_view.event_log());
        encoder.push_finalize_error(EncoderError::new(
            EncoderErrorKind::FinalizeFailed,
            "finalize failed",
        ));
        let (sources, _) = active_sources_with_encoder(encoder);
        let config = EngineConfig {
            lifecycle: BackoffConfig {
                breaker_threshold: 1,
                ..BackoffConfig::default()
            },
            ..EngineConfig::default()
        };
        let mut engine = engine_with(clock.clone(), segment_fs, config, sources);
        engine.start();
        emit_screen(&engine.sink(), 0..1);
        engine.pump();

        clock.set(300);
        engine.pump();

        let old = segment_for(299, DEFAULT_SEGMENT_SECS);
        assert!(!segment_view.events().contains(&FsEvent::Finalize(old)));
        let screen = engine
            .health_dump()
            .sources
            .into_iter()
            .find(|source| source.kind == SourceKind::Screen)
            .unwrap();
        match screen.state {
            SourceState::Faulted { reason, detail } => {
                assert_eq!(reason, ErrorReason::WriteFailed);
                assert!(detail.contains("finalize failed"));
            }
            other => panic!("expected WriteFailed fault, got {other:?}"),
        }
    }

    #[test]
    fn encoder_health_is_folded_into_health_dump() {
        let encoder = FakeScreenEncoder::default();
        let encoder_view = encoder.clone();
        let (sources, _) = active_sources_with_encoder(encoder);
        let mut engine = engine_with(
            FakeClock::new(0),
            FakeSegmentFs::default(),
            EngineConfig::default(),
            sources,
        );
        engine.start();
        emit_screen(&engine.sink(), 0..3);
        engine.pump();

        let health = engine.health_dump().screen_encoder.unwrap();
        assert_eq!(health, encoder_view.health_snapshot());
        assert_eq!(health.frames_consumed, 3);
        assert_eq!(health.samples_written, 3);
        assert!(health.last_error.is_none());
    }

    #[test]
    fn encode_error_faults_screen_with_write_failed() {
        let encoder = FakeScreenEncoder::default();
        encoder.push_encode_error(EncoderError::new(
            EncoderErrorKind::EncodeFailed,
            "write sample failed",
        ));
        let (sources, _) = active_sources_with_encoder(encoder);
        let config = EngineConfig {
            lifecycle: BackoffConfig {
                breaker_threshold: 1,
                ..BackoffConfig::default()
            },
            ..EngineConfig::default()
        };
        let mut engine = engine_with(FakeClock::new(0), FakeSegmentFs::default(), config, sources);
        engine.start();
        emit_screen(&engine.sink(), 0..1);
        engine.pump();

        let screen = engine
            .health_dump()
            .sources
            .into_iter()
            .find(|source| source.kind == SourceKind::Screen)
            .unwrap();
        match screen.state {
            SourceState::Faulted { reason, detail } => {
                assert_eq!(reason, ErrorReason::WriteFailed);
                assert!(detail.contains("write sample failed"));
            }
            other => panic!("expected WriteFailed fault, got {other:?}"),
        }
    }

    #[test]
    fn breaker_absorbs_transient_faults_clears_encoder_on_retry_and_resets_only_on_real_progress() {
        let clock = FakeClock::new(0);
        let encoder = FakeScreenEncoder::default();
        let encoder_view = encoder.clone();
        let (sources, handles) = active_sources_with_encoder(encoder);
        let mut engine = engine_with(
            clock.clone(),
            FakeSegmentFs::default(),
            EngineConfig::default(),
            sources,
        );
        engine.start();
        assert_eq!(engine.health_dump().app_state, AppPhase::Observing);

        // Single synchronous encode error is absorbed calmly (default breaker_threshold = 5).
        encoder_view.push_encode_error(EncoderError::new(
            EncoderErrorKind::EncodeFailed,
            "transient encode blip",
        ));
        emit_screen(&engine.sink(), 0..1);
        engine.pump();
        let dump = engine.health_dump();
        assert_ne!(dump.app_state, AppPhase::Error);
        assert!(engine.retry_at_epoch_secs.contains_key(&SourceKind::Screen));
        assert!(encoder_view.health_snapshot().last_error.is_some());

        // Advancing to retry clears screen_encoder last_error and restarts cleanly even with a
        // static screen (zero subsequent frames emitted).
        let retry_at = engine.retry_at_epoch_secs[&SourceKind::Screen];
        clock.set(retry_at);
        engine.pump();
        assert!(encoder_view.health_snapshot().last_error.is_none());
        assert_eq!(engine.health_dump().app_state, AppPhase::Observing);

        // 4 more isolated transient faults separated by real Active recovery never open breaker.
        for i in 0..4 {
            handles.screen.set_state(SourceState::Faulted {
                reason: ErrorReason::EndpointLost,
                detail: format!("blip-{i}"),
            });
            engine.apply_source_report(SourceReport {
                kind: SourceKind::Screen,
                state: SourceState::Faulted {
                    reason: ErrorReason::EndpointLost,
                    detail: format!("blip-{i}"),
                },
                device: None,
            });
            assert_ne!(engine.health_dump().app_state, AppPhase::Error);
            handles.screen.set_state(SourceState::Active);
            let retry_at = engine.retry_at_epoch_secs[&SourceKind::Screen];
            clock.set(retry_at);
            engine.pump();
            assert_eq!(engine.health_dump().app_state, AppPhase::Observing);
        }

        // Pause clears pending retry timers cleanly.
        handles.screen.set_state(SourceState::Faulted {
            reason: ErrorReason::EndpointLost,
            detail: "before-pause".into(),
        });
        engine.apply_source_report(SourceReport {
            kind: SourceKind::Screen,
            state: SourceState::Faulted {
                reason: ErrorReason::EndpointLost,
                detail: "before-pause".into(),
            },
            device: None,
        });
        assert!(engine.retry_at_epoch_secs.contains_key(&SourceKind::Screen));
        engine.apply_command(EngineCommand::Pause {
            reason: PauseReason::Operator,
            duration_secs: None,
        });
        assert!(engine.retry_at_epoch_secs.is_empty());
    }

    #[test]
    fn policy_unavailable_surfaces_without_app_error_or_retry_timer() {
        let (sources, _) = fake_sources(
            SourceState::Faulted {
                reason: ErrorReason::PolicyUnavailable,
                detail: String::new(),
            },
            SourceState::Active,
            SourceState::NoInputDevice,
        );
        let mut engine = engine_with(
            FakeClock::new(0),
            FakeSegmentFs::default(),
            EngineConfig::default(),
            sources,
        );
        engine.start();
        engine.pump();

        assert!(!engine.retry_at_epoch_secs.contains_key(&SourceKind::Screen));
        let dump = engine.health_dump();
        assert_eq!(dump.app_state, AppPhase::Observing);
        let screen = dump
            .sources
            .iter()
            .find(|source| source.kind == SourceKind::Screen)
            .unwrap();
        assert_eq!(
            screen.state,
            SourceState::Faulted {
                reason: ErrorReason::PolicyUnavailable,
                detail: String::new(),
            }
        );
    }

    #[test]
    fn drops_mismatched_resolution_until_next_rotation_and_reports_delta() {
        let clock = FakeClock::new(299);
        let encoder = FakeScreenEncoder::default();
        let encoder_view = encoder.clone();
        let (sources, _) = active_sources_with_encoder(encoder);
        let mut engine = engine_with(
            clock.clone(),
            FakeSegmentFs::default(),
            EngineConfig::default(),
            sources,
        );
        engine.start();
        let sink = engine.sink();

        emit_screen_size(&sink, 0, 2, 2);
        emit_screen_size(&sink, 1, 4, 2);
        engine.pump();

        let health = encoder_view.health_snapshot();
        assert_eq!(health.frames_consumed, 2);
        assert_eq!(health.samples_written, 1);
        assert!(health.last_error.unwrap().contains("do not match"));

        clock.set(300);
        engine.pump();
        emit_screen_size(&sink, 2, 4, 2);
        engine.pump();

        let health = encoder_view.health_snapshot();
        assert_eq!(health.frames_consumed, 3);
        assert_eq!(health.samples_written, 2);
        assert!(health.last_error.is_none());
    }

    #[test]
    fn device_removed_finalize_failure_leaves_incomplete_and_next_open_retries_mft() {
        let clock = FakeClock::new(299);
        let segment_fs = FakeSegmentFs::default();
        let segment_view = segment_fs.clone();
        let encoder = FakeScreenEncoder::with_events(segment_view.event_log());
        let encoder_view = encoder.clone();
        encoder.push_finalize_error(EncoderError::new(
            EncoderErrorKind::DeviceLost,
            "DXGI_ERROR_DEVICE_REMOVED",
        ));
        let (sources, _) = active_sources_with_encoder(encoder);
        let mut engine = engine_with(clock.clone(), segment_fs, EngineConfig::default(), sources);
        engine.start();

        emit_screen(&engine.sink(), 0..1);
        engine.pump();
        clock.set(300);
        engine.pump();
        emit_screen(&engine.sink(), 1..2);
        engine.pump();

        let old = segment_for(299, DEFAULT_SEGMENT_SECS);
        assert!(!segment_view.events().contains(&FsEvent::Finalize(old)));
        assert_eq!(encoder_view.open_count(), 2);
        assert!(encoder_view.health_snapshot().last_error.is_none());
    }

    #[test]
    fn zero_frame_window_produces_no_screen_file_and_empty_upload_is_dropped() {
        let clock = FakeClock::new(299);
        let segment_fs = FakeSegmentFs::default();
        let segment_view = segment_fs.clone();
        let encoder = FakeScreenEncoder::with_events(segment_view.event_log());
        let (sources, _) = active_sources_with_encoder(encoder);
        let mut engine = engine_with(clock.clone(), segment_fs, EngineConfig::default(), sources);
        engine.start();

        clock.set(300);
        engine.pump();

        assert!(!segment_view.events().iter().any(|event| matches!(
            event,
            FsEvent::EncoderOpen(_, _) | FsEvent::EncoderEncode(_)
        )));
        assert!(segment_view.writes().is_empty());
    }

    #[tokio::test]
    async fn health_stream_rejects_wrong_path_oversized_malformed_and_stalled() {
        let fed = HealthDump {
            app_state: AppPhase::Idle,
            sources: Vec::new(),
            frame_rate: None,
            segment_dir: None,
            segment_seconds_remaining: None,
            engine_ready: true,
            version: "test".into(),
            sync: SyncSnapshot::default(),
            screen_encoder: None,
            exclusions: None,
            storage: None,
            pause: None,
            views: Default::default(),
            pump_degraded: false,
            listener_faults: observer_model::ListenerFaults::default(),
            setup: SetupSnapshot::default(),
            pause_save_error: None,
            screenshots_state: None,
        };
        let dump = Arc::new(Mutex::new(fed));
        // Wrong path -> 404
        {
            let (mut client, server) = tokio::io::duplex(4096);
            let dump_ref = Arc::clone(&dump);
            let task = tokio::spawn(async move { handle_health_stream(server, &dump_ref).await });
            client
                .write_all(b"GET /other HTTP/1.1\r\nHost: localhost\r\n\r\n")
                .await
                .unwrap();
            let mut response = Vec::new();
            client.read_to_end(&mut response).await.unwrap();
            task.await.unwrap().unwrap();
            assert!(response.starts_with(b"HTTP/1.1 404 Not Found\r\n"));
        }
        // Oversized head (> 64 KiB) -> 400
        {
            let (mut client, server) = tokio::io::duplex(128 * 1024);
            let dump_ref = Arc::clone(&dump);
            let task = tokio::spawn(async move { handle_health_stream(server, &dump_ref).await });
            let oversized = format!(
                "GET /healthz HTTP/1.1\r\nX-Pad: {}\r\n\r\n",
                "a".repeat(MAX_HEALTH_REQUEST_BYTES + 64)
            );
            let _ = client.write_all(oversized.as_bytes()).await;
            let mut response = Vec::new();
            client.read_to_end(&mut response).await.unwrap();
            task.await.unwrap().unwrap();
            assert!(response.starts_with(b"HTTP/1.1 400 Bad Request\r\n"));
        }
        // Malformed request line -> 400
        {
            let (mut client, server) = tokio::io::duplex(4096);
            let dump_ref = Arc::clone(&dump);
            let task = tokio::spawn(async move { handle_health_stream(server, &dump_ref).await });
            client
                .write_all(b"POST /healthz HTTP/1.1\r\nHost: localhost\r\n\r\n")
                .await
                .unwrap();
            let mut response = Vec::new();
            client.read_to_end(&mut response).await.unwrap();
            task.await.unwrap().unwrap();
            assert!(response.starts_with(b"HTTP/1.1 400 Bad Request\r\n"));
        }
        // Stalled client times out within HEALTH_IO_TIMEOUT
        {
            let (_client, server) = tokio::io::duplex(64);
            let err = handle_health_stream(server, &dump).await.unwrap_err();
            assert_eq!(err.kind(), io::ErrorKind::TimedOut);
        }
    }

    #[tokio::test]
    async fn loopback_health_serves_fixed_dump() {
        let fed = HealthDump {
            app_state: AppPhase::Idle,
            sources: Vec::new(),
            frame_rate: None,
            segment_dir: None,
            segment_seconds_remaining: None,
            engine_ready: true,
            version: "test".into(),
            sync: SyncSnapshot::default(),
            screen_encoder: None,
            exclusions: None,
            storage: None,
            pause: None,
            views: Default::default(),
            pump_degraded: false,
            listener_faults: observer_model::ListenerFaults::default(),
            setup: SetupSnapshot::default(),
            pause_save_error: None,
            screenshots_state: None,
        };
        let expected = observer_health::to_pretty_json(&fed).unwrap();
        let dump = Arc::new(Mutex::new(fed));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let dump_task = Arc::clone(&dump);
        let task = tokio::spawn(async move {
            loop {
                let (stream, _) = listener.accept().await.unwrap();
                let _ = handle_health_stream(stream, &dump_task).await;
            }
        });

        let mut bad = TcpStream::connect(addr).await.unwrap();
        bad.shutdown().await.unwrap();
        drop(bad);

        let mut stream = TcpStream::connect(addr).await.unwrap();
        stream
            .write_all(b"GET /healthz HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .await
            .unwrap();
        let mut response = Vec::new();
        stream.read_to_end(&mut response).await.unwrap();
        task.abort();

        let response = String::from_utf8(response).unwrap();
        let (_, body) = response.split_once("\r\n\r\n").unwrap();
        assert_eq!(body, expected);
    }

    #[test]
    fn all_off_opens_nothing_for_not_paired_and_paired_sync_snapshot() {
        let (sources, handles) = active_sources();
        let segment_fs = FakeSegmentFs::default();
        let clock = FakeClock::new(0);
        let mut recovery = FakeRecoveryFs::default();
        let (mut engine, _) = CaptureEngine::new(
            sources,
            EngineConfig::default(),
            &mut recovery,
            segment_fs.clone(),
            Box::new(clock),
        )
        .unwrap();

        engine.start();
        assert_eq!(handles.screen.starts(), 0);
        assert_eq!(handles.system_audio.starts(), 0);
        assert_eq!(handles.mic.starts(), 0);
        assert!(segment_fs.events().is_empty());
        assert_eq!(engine.health_dump().app_state, AppPhase::Idle);

        engine.sync_handle().lock().unwrap().pairing.phase = observer_model::PairingPhase::Paired;
        engine.pump();

        assert_eq!(handles.screen.starts(), 0);
        assert_eq!(handles.system_audio.starts(), 0);
        assert_eq!(handles.mic.starts(), 0);
        assert!(segment_fs.events().is_empty());
        assert_eq!(engine.health_dump().app_state, AppPhase::Idle);
    }

    #[test]
    fn one_enabled_source_starts_only_that_source() {
        let (sources, handles) = active_sources();
        let segment_fs = FakeSegmentFs::default();
        let clock = FakeClock::new(0);
        let mut recovery = FakeRecoveryFs::default();
        let (mut engine, _) = CaptureEngine::new(
            sources,
            EngineConfig::default(),
            &mut recovery,
            segment_fs.clone(),
            Box::new(clock),
        )
        .unwrap();

        engine.apply_command(EngineCommand::SetSourceEnabled {
            kind: SourceKind::SystemAudio,
            enabled: true,
        });
        engine.start();

        assert_eq!(handles.system_audio.starts(), 1);
        assert_eq!(handles.screen.starts(), 0);
        assert_eq!(handles.mic.starts(), 0);
        assert_eq!(
            segment_fs.events(),
            vec![FsEvent::Open(observer_segment::segment_for(
                0,
                DEFAULT_SEGMENT_SECS
            ))]
        );
        assert_eq!(engine.health_dump().app_state, AppPhase::Observing);
    }

    #[test]
    fn queued_event_and_late_callback_after_off_are_not_written_and_re_enable_does_not_write_them()
    {
        let (sources, handles) = active_sources();
        let segment_fs = FakeSegmentFs::default();
        let clock = FakeClock::new(0);
        let mut engine = engine_with(clock, segment_fs.clone(), EngineConfig::default(), sources);
        engine.start();

        let source_sink = handles
            .system_audio
            .last_sink()
            .expect("source stored sink at start");

        source_sink.emit(CaptureChunk {
            source: SourceKind::SystemAudio,
            seq: 1,
            data: vec![1, 2],
            format: None,
            at_us: Some(1_000),
        });
        engine.pump();
        assert_eq!(segment_fs.writes().len(), 1);

        engine.apply_command(EngineCommand::SetSourceEnabled {
            kind: SourceKind::SystemAudio,
            enabled: false,
        });

        source_sink.emit(CaptureChunk {
            source: SourceKind::SystemAudio,
            seq: 2,
            data: vec![3, 4],
            format: None,
            at_us: Some(2_000),
        });
        engine.pump();
        assert_eq!(segment_fs.writes().len(), 1);

        engine.apply_command(EngineCommand::SetSourceEnabled {
            kind: SourceKind::SystemAudio,
            enabled: true,
        });

        source_sink.emit(CaptureChunk {
            source: SourceKind::SystemAudio,
            seq: 3,
            data: vec![5, 6],
            format: None,
            at_us: Some(3_000),
        });
        engine.pump();
        assert_eq!(segment_fs.writes().len(), 1);

        let new_sink = handles
            .system_audio
            .last_sink()
            .expect("new sink stored on re-enable");
        new_sink.emit(CaptureChunk {
            source: SourceKind::SystemAudio,
            seq: 4,
            data: vec![7, 8],
            format: None,
            at_us: Some(4_000),
        });
        engine.pump();
        assert_eq!(segment_fs.writes().len(), 2);
    }

    #[test]
    fn an_already_written_chunk_still_seals() {
        let (sources, handles) = active_sources();
        let segment_fs = FakeSegmentFs::default();
        let clock = FakeClock::new(0);
        let mut engine = engine_with(
            clock.clone(),
            segment_fs.clone(),
            EngineConfig::default(),
            sources,
        );
        engine.start();

        let sink = handles.system_audio.last_sink().unwrap();
        sink.emit(CaptureChunk {
            source: SourceKind::SystemAudio,
            seq: 1,
            data: vec![1, 2],
            format: None,
            at_us: Some(500),
        });
        engine.pump();
        assert_eq!(segment_fs.writes().len(), 1);

        engine.apply_command(EngineCommand::SetSourceEnabled {
            kind: SourceKind::Screen,
            enabled: false,
        });
        engine.apply_command(EngineCommand::SetSourceEnabled {
            kind: SourceKind::SystemAudio,
            enabled: false,
        });
        engine.apply_command(EngineCommand::SetSourceEnabled {
            kind: SourceKind::Mic,
            enabled: false,
        });
        engine.pump();

        let key = observer_segment::segment_for(0, DEFAULT_SEGMENT_SECS);
        assert!(!segment_fs.events().contains(&FsEvent::Finalize(key)));
        assert_eq!(segment_fs.writes().len(), 1);

        clock.advance(DEFAULT_SEGMENT_SECS);
        engine.pump();

        assert!(segment_fs.events().contains(&FsEvent::Finalize(key)));
        assert_eq!(segment_fs.writes().len(), 1);
    }

    #[test]
    fn stop_seals_an_open_all_off_segment_without_boundary_cross() {
        let (sources, handles) = active_sources();
        let segment_fs = FakeSegmentFs::default();
        let clock = FakeClock::new(0);
        let mut engine = engine_with(clock, segment_fs.clone(), EngineConfig::default(), sources);
        engine.start();

        let sink = handles.system_audio.last_sink().unwrap();
        sink.emit(CaptureChunk {
            source: SourceKind::SystemAudio,
            seq: 1,
            data: vec![1, 2],
            format: None,
            at_us: Some(500),
        });
        engine.pump();
        assert_eq!(segment_fs.writes().len(), 1);

        engine.apply_command(EngineCommand::SetSourceEnabled {
            kind: SourceKind::Screen,
            enabled: false,
        });
        engine.apply_command(EngineCommand::SetSourceEnabled {
            kind: SourceKind::SystemAudio,
            enabled: false,
        });
        engine.apply_command(EngineCommand::SetSourceEnabled {
            kind: SourceKind::Mic,
            enabled: false,
        });
        engine.pump();

        let key = observer_segment::segment_for(0, DEFAULT_SEGMENT_SECS);
        assert!(!segment_fs.events().contains(&FsEvent::Finalize(key)));

        engine.stop();
        assert!(segment_fs.events().contains(&FsEvent::Finalize(key)));
        assert_eq!(segment_fs.writes().len(), 1);
    }

    #[test]
    fn the_other_source_keeps_running() {
        let (sources, handles) = active_sources();
        let segment_fs = FakeSegmentFs::default();
        let clock = FakeClock::new(0);
        let mut engine = engine_with(clock, segment_fs.clone(), EngineConfig::default(), sources);
        engine.start();

        engine.apply_command(EngineCommand::SetSourceEnabled {
            kind: SourceKind::SystemAudio,
            enabled: false,
        });
        engine.pump();

        let screen_sink = handles.screen.last_sink().unwrap();
        screen_sink.emit_screen_frame(ScreenFrame {
            seq: 1,
            arrival_100ns: 10_000,
            width: 100,
            height: 100,
            pixel_format: ScreenPixelFormat::Rgba8,
            pixels: Arc::from(vec![0u8; 100 * 100 * 4]),
        });
        engine.pump();

        assert_eq!(handles.screen_encoder.frames_consumed(), 1);
        assert_eq!(engine.health_dump().app_state, AppPhase::Observing);
    }

    #[test]
    fn resume_system_resume_display_change_and_retry_obey_choices() {
        let (sources, handles) = active_sources();
        let segment_fs = FakeSegmentFs::default();
        let clock = FakeClock::new(0);
        let mut engine = engine_with(clock.clone(), segment_fs, EngineConfig::default(), sources);
        engine.start();

        engine.apply_command(EngineCommand::SetSourceEnabled {
            kind: SourceKind::Screen,
            enabled: false,
        });
        engine.pump();

        let screen_starts = handles.screen.starts();
        let audio_starts = handles.system_audio.starts();

        engine.apply_command(EngineCommand::Pause {
            reason: PauseReason::Operator,
            duration_secs: None,
        });
        engine.pump();
        assert_eq!(engine.health_dump().app_state, AppPhase::Paused);

        engine.apply_command(EngineCommand::Resume);
        engine.pump();
        assert_eq!(handles.screen.starts(), screen_starts);
        assert_eq!(handles.system_audio.starts(), audio_starts + 1);

        engine.apply_command(EngineCommand::Pause {
            reason: PauseReason::SessionLocked,
            duration_secs: None,
        });
        engine.pump();
        engine.apply_command(EngineCommand::SystemResume);
        engine.pump();
        assert_eq!(handles.screen.starts(), screen_starts);
        assert_eq!(handles.system_audio.starts(), audio_starts + 2);

        let display_changes = handles.screen.display_changes();
        engine.apply_command(EngineCommand::DisplayChanged);
        assert_eq!(handles.screen.display_changes(), display_changes);
    }

    #[test]
    fn set_source_enabled_during_pause_does_not_clear_pause_and_does_not_start() {
        let (sources, handles) = active_sources();
        let segment_fs = FakeSegmentFs::default();
        let clock = FakeClock::new(0);
        let mut engine = engine_with(clock, segment_fs, EngineConfig::default(), sources);
        engine.start();

        engine.apply_command(EngineCommand::SetSourceEnabled {
            kind: SourceKind::Screen,
            enabled: false,
        });
        engine.pump();

        engine.apply_command(EngineCommand::Pause {
            reason: PauseReason::Operator,
            duration_secs: None,
        });
        engine.pump();
        assert_eq!(engine.health_dump().app_state, AppPhase::Paused);

        let screen_starts = handles.screen.starts();

        engine.apply_command(EngineCommand::SetSourceEnabled {
            kind: SourceKind::Screen,
            enabled: true,
        });
        engine.pump();

        assert_eq!(engine.health_dump().app_state, AppPhase::Paused);
        assert_eq!(handles.screen.starts(), screen_starts);
    }

    #[test]
    fn write_chunk_rewrites_at_us_to_segment_relative() {
        let (sources, handles) = active_sources();
        let segment_fs = FakeSegmentFs::default();
        let clock = FakeClock::new(0);
        clock.set_monotonic_us(5_000_000);
        let mut engine = engine_with(clock, segment_fs.clone(), EngineConfig::default(), sources);
        engine.start();

        let sink = handles.system_audio.last_sink().unwrap();
        sink.emit(CaptureChunk {
            source: SourceKind::SystemAudio,
            seq: 1,
            data: vec![1, 2],
            format: None,
            at_us: Some(5_250_000),
        });
        engine.pump();

        let writes = segment_fs.writes_with_at_us();
        assert_eq!(writes.len(), 1);
        assert_eq!(writes[0].3, Some(250_000));
    }

    fn temp_test_dir(label: &str) -> std::path::PathBuf {
        let base = std::path::PathBuf::from("/var/tmp/solstone-test").join(format!(
            "{}-{}-{}",
            label,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&base).unwrap();
        base
    }

    #[test]
    fn set_source_choices_fresh_and_legacy_preserved_across_pump() {
        let (sources, _handles) = active_sources();
        let segment_fs = FakeSegmentFs::default();
        let clock = FakeClock::new(0);
        let mut engine = engine_with(clock, segment_fs, EngineConfig::default(), sources);

        let fresh = SetupSnapshot {
            screen: false,
            system_audio: false,
            mic: false,
            wizard: observer_model::setup::WizardStep::Mic,
            notice_dismissed: true,
            start_at_login: observer_model::setup::LoginPreference::explicit(false),
            login_apply_failed: true,
            ..Default::default()
        };
        engine.set_source_choices(fresh);
        engine.pump();
        let dump = engine.health_dump();
        assert_eq!(dump.setup.wizard, observer_model::setup::WizardStep::Mic);
        assert!(dump.setup.notice_dismissed);
        assert_eq!(
            dump.setup.start_at_login,
            observer_model::setup::LoginPreference::explicit(false)
        );
        assert!(dump.setup.login_apply_failed);

        let legacy = SetupSnapshot {
            screen: true,
            system_audio: true,
            mic: true,
            wizard: observer_model::setup::WizardStep::Done,
            notice_dismissed: false,
            start_at_login: observer_model::setup::LoginPreference::explicit(true),
            login_apply_failed: true,
            ..Default::default()
        };
        engine.set_source_choices(legacy);
        engine.pump();
        let dump2 = engine.health_dump();
        assert_eq!(dump2.setup.wizard, observer_model::setup::WizardStep::Done);
        assert!(!dump2.setup.notice_dismissed);
        assert_eq!(
            dump2.setup.start_at_login,
            observer_model::setup::LoginPreference::explicit(true)
        );
        assert!(dump2.setup.login_apply_failed);
    }

    #[test]
    fn a_handed_over_link_reads_as_expired_once_its_time_passes() {
        let (sources, _handles) = active_sources();
        let clock = FakeClock::new(0);
        let mut engine = engine_with(
            clock.clone(),
            FakeSegmentFs::default(),
            EngineConfig::default(),
            sources,
        );
        engine
            .setup_authority()
            .lock()
            .unwrap()
            .set_handoff_overlay(observer_model::HandoffOverlay {
                handoff_id: Some("11111111-1111-4111-8111-111111111111".into()),
                handoff_expires_unix_ms: Some(300_000),
                ..Default::default()
            });
        clock.set(299);
        engine.pump();
        assert!(!engine.health_dump().setup.handoff_expired);
        clock.set(300);
        engine.pump();
        assert!(engine.health_dump().setup.handoff_expired);
    }

    #[test]
    fn authority_set_source_off_publishes_projection_and_preserves_in_file() {
        let root = temp_test_dir("authority-temp-root");
        let (sources, _handles) = active_sources();
        let segment_fs = FakeSegmentFs::default();
        let clock = FakeClock::new(0);
        let mut engine = engine_with(clock, segment_fs, EngineConfig::default(), sources);
        engine.set_setup_root(root.clone());

        let initial = observer_model::setup::SetupConfig::legacy();
        observer_model::setup::atomic_write_setup(&root, &initial).unwrap();
        engine.set_source_choices(initial.to_snapshot());

        let auth = engine.setup_authority();
        let running = auth.lock().unwrap().set_source(SourceKind::Mic, false);
        assert!(!running);

        // Pump before set_source_enabled publishes setup.mic == false
        engine.pump();
        assert!(!engine.health_dump().setup.mic);

        // A following set_wizard_step / set_start_at_login / other set_source leaves mic false in file and load_or_classify
        assert!(auth
            .lock()
            .unwrap()
            .set_wizard_step(observer_model::setup::WizardStep::SystemAudio));
        assert!(auth.lock().unwrap().set_start_at_login(false));
        assert!(auth.lock().unwrap().set_source(SourceKind::Screen, true));

        match observer_model::setup::load_or_classify(&root) {
            observer_model::setup::LoadOutcome::Valid(cfg) => {
                assert!(!cfg.mic);
                assert!(cfg.screen);
                assert_eq!(
                    cfg.start_at_login,
                    observer_model::setup::LoginPreference::explicit(false)
                );
                assert_eq!(cfg.wizard, observer_model::setup::WizardStep::SystemAudio);
            }
            other => panic!("expected Valid, got {other:?}"),
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn two_failed_offs_stay_stopped_across_actions_and_retry_writes_without_extra_starts() {
        let root = temp_test_dir("engine-two-failed-offs");
        let (sources, handles) = active_sources();
        let segment_fs = FakeSegmentFs::default();
        let clock = FakeClock::new(0);
        let mut engine = engine_with(clock, segment_fs, EngineConfig::default(), sources);
        engine.set_setup_root(root.clone());

        let initial = observer_model::setup::SetupConfig::legacy();
        observer_model::setup::atomic_write_setup(&root, &initial).unwrap();
        engine.set_source_choices(initial.to_snapshot());
        engine.start();

        let mic_starts = handles.mic.starts();
        let screen_starts = handles.screen.starts();

        std::fs::create_dir(root.join("setup.json.tmp")).unwrap();

        let auth = engine.setup_authority();
        let mic_running = auth.lock().unwrap().set_source(SourceKind::Mic, false);
        assert!(!mic_running);
        engine.apply_command(EngineCommand::SetSourceEnabled {
            kind: SourceKind::Mic,
            enabled: false,
        });

        let screen_running = auth.lock().unwrap().set_source(SourceKind::Screen, false);
        assert!(!screen_running);
        engine.apply_command(EngineCommand::SetSourceEnabled {
            kind: SourceKind::Screen,
            enabled: false,
        });

        engine.pump();
        assert!(!engine.state().is_source_enabled(SourceKind::Mic));
        assert!(!engine.state().is_source_enabled(SourceKind::Screen));

        auth.lock()
            .unwrap()
            .set_wizard_step(observer_model::setup::WizardStep::SystemAudio);
        auth.lock().unwrap().set_start_at_login(false);
        auth.lock().unwrap().dismiss_notice();
        auth.lock()
            .unwrap()
            .set_source(SourceKind::SystemAudio, true);

        engine.pump();
        assert!(!engine.state().is_source_enabled(SourceKind::Mic));
        assert!(!engine.state().is_source_enabled(SourceKind::Screen));

        std::fs::remove_dir(root.join("setup.json.tmp")).unwrap();

        assert!(auth.lock().unwrap().retry());
        let changes = auth.lock().unwrap().take_source_changes();
        assert!(!changes.contains(&(SourceKind::Mic, true)));
        assert!(!changes.contains(&(SourceKind::Screen, true)));
        for (kind, enabled) in changes {
            engine.apply_command(EngineCommand::SetSourceEnabled { kind, enabled });
        }
        engine.pump();

        assert_eq!(handles.mic.starts(), mic_starts);
        assert_eq!(handles.screen.starts(), screen_starts);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_failed_audio_off_stops_the_inputs_once_any_save_carries_it() {
        type Save = fn(&mut observer_model::setup::SetupAuthority) -> bool;
        let saves: [(&str, Save); 3] = [
            ("retry", |auth| auth.retry()),
            ("screen", |auth| auth.set_source(SourceKind::Screen, true)),
            ("setup step", |auth| {
                auth.set_wizard_step(observer_model::setup::WizardStep::Done)
            }),
        ];
        for (name, save) in saves {
            let root = temp_test_dir("engine-failed-audio-off");
            let (sources, handles) = fake_sources(
                SourceState::Active,
                SourceState::Active,
                SourceState::Active,
            );
            let segment_fs = FakeSegmentFs::default();
            let clock = FakeClock::new(0);
            let mut engine =
                engine_with(clock, segment_fs.clone(), EngineConfig::default(), sources);
            engine.set_setup_root(root.clone());
            let initial = observer_model::setup::SetupConfig::legacy();
            observer_model::setup::atomic_write_setup(&root, &initial).unwrap();
            engine.set_source_choices(initial.to_snapshot());
            engine.start();
            let auth = engine.setup_authority();
            let sinks = [
                (SourceKind::Mic, handles.mic.last_sink().unwrap()),
                (
                    SourceKind::SystemAudio,
                    handles.system_audio.last_sink().unwrap(),
                ),
            ];
            let emit = |seq| {
                for (source, sink) in &sinks {
                    sink.emit(CaptureChunk {
                        source: *source,
                        seq,
                        data: vec![1, 2],
                        format: None,
                        at_us: Some(seq * 1_000),
                    });
                }
            };
            let audio_writes = || {
                [SourceKind::Mic, SourceKind::SystemAudio].map(|wanted| {
                    segment_fs
                        .writes()
                        .iter()
                        .filter(|(_, kind, _)| *kind == wanted)
                        .count()
                })
            };
            // What the app does after every setup change.
            let send = |engine: &mut CaptureEngine<FakeSegmentFs>| {
                let changes = auth.lock().unwrap().take_source_changes();
                for (kind, enabled) in changes {
                    engine.apply_command(EngineCommand::SetSourceEnabled { kind, enabled });
                }
                engine.pump();
            };

            // Unsaved, so both inputs keep going and say so.
            std::fs::create_dir(root.join("setup.json.tmp")).unwrap();
            assert!(!auth.lock().unwrap().set_audio_tile(false));
            assert!(!auth.lock().unwrap().retry());
            send(&mut engine);
            let before = audio_writes();
            emit(1);
            engine.pump();
            assert_eq!(audio_writes(), before.map(|count| count + 1), "{name}");
            assert!(engine.health_dump().setup.mic && engine.health_dump().setup.system_audio);

            std::fs::remove_dir(root.join("setup.json.tmp")).unwrap();
            assert!(save(&mut auth.lock().unwrap()), "{name}");
            send(&mut engine);
            let saved = observer_model::setup::read_readonly(&root);
            assert!(!saved.mic && !saved.system_audio, "{name}");
            let health = engine.health_dump().setup;
            assert!(!health.mic && !health.system_audio, "{name}");
            assert!(health.failed_sources.is_empty(), "{name}");
            for kind in [SourceKind::Mic, SourceKind::SystemAudio] {
                assert!(!engine.state().is_source_enabled(kind), "{name}");
            }
            let before = audio_writes();
            emit(2);
            engine.pump();
            assert_eq!(audio_writes(), before, "{name}: audio kept after off");
            let _ = std::fs::remove_dir_all(&root);
        }
    }

    #[test]
    fn proof_consumer_gate_generation_and_clearing() {
        let (sources, handles) = active_sources();
        handles.mic.set_state(SourceState::Active);
        let segment_fs = FakeSegmentFs::default();
        let clock = FakeClock::new(0);
        let mut engine = engine_with(clock, segment_fs.clone(), EngineConfig::default(), sources);
        engine.start();

        let gen1 = engine.open_proof_consumer(SourceKind::Mic);
        assert!(gen1 > 0);

        let sink = handles.mic.last_sink().unwrap();
        sink.emit(CaptureChunk {
            source: SourceKind::Mic,
            seq: 1,
            data: vec![0, 0, 0, 0],
            format: Some(observer_model::AudioFormat {
                sample_rate_hz: 48_000,
                channels: 1,
                bits_per_sample: 16,
                is_float: false,
            }),
            at_us: Some(100_000),
        });
        engine.pump();

        let snap = engine.preview_snapshot();
        assert_eq!(snap.consumer_generation, gen1);
        assert_eq!(snap.mic_level, Some(0.0));

        let gen2 = engine.close_proof_consumer();
        assert!(gen2 > gen1);

        sink.emit(CaptureChunk {
            source: SourceKind::Mic,
            seq: 2,
            data: vec![0, 0, 0, 0],
            format: Some(observer_model::AudioFormat {
                sample_rate_hz: 48_000,
                channels: 1,
                bits_per_sample: 16,
                is_float: false,
            }),
            at_us: Some(300_000),
        });

        let sys_sink = handles.system_audio.last_sink().unwrap();
        sys_sink.emit(CaptureChunk {
            source: SourceKind::SystemAudio,
            seq: 1,
            data: vec![1, 2, 3, 4],
            format: None,
            at_us: Some(350_000),
        });
        engine.pump();

        let snap_closed = engine.preview_snapshot();
        assert_eq!(snap_closed.mic_level, None);
        assert!(segment_fs
            .writes()
            .iter()
            .any(|(_, kind, _)| *kind == SourceKind::SystemAudio));

        let gen3 = engine.open_proof_consumer(SourceKind::Mic);
        assert!(gen3 > gen2);
        let snap_reopened = engine.preview_snapshot();
        assert_eq!(snap_reopened.consumer_generation, gen3);
        assert_eq!(snap_reopened.mic_level, None);

        sink.emit(CaptureChunk {
            source: SourceKind::Mic,
            seq: 3,
            data: vec![0, 0, 0, 0],
            format: Some(observer_model::AudioFormat {
                sample_rate_hz: 48_000,
                channels: 1,
                bits_per_sample: 16,
                is_float: false,
            }),
            at_us: Some(600_000),
        });
        engine.pump();

        let snap3 = engine.preview_snapshot();
        assert_eq!(snap3.consumer_generation, gen3);
        assert_eq!(snap3.mic_level, Some(0.0));
    }

    #[test]
    fn queued_media_is_not_relabelled_as_proof_after_consumer_reopens() {
        let (sources, handles) = active_sources();
        handles.mic.set_state(SourceState::Active);
        let fs = FakeSegmentFs::default();
        let mut engine = engine_with(
            FakeClock::new(0),
            fs.clone(),
            EngineConfig::default(),
            sources,
        );
        engine.start();
        engine.open_proof_consumer(SourceKind::Mic);
        let sink = handles.mic.last_sink().unwrap();
        emit_audio(&sink, SourceKind::Mic, 1..2);
        engine.close_proof_consumer();
        let generation = engine.open_proof_consumer(SourceKind::Mic);
        engine.pump();
        assert_eq!(engine.preview_snapshot().mic_level, None);
        assert_eq!(
            fs.writes().len(),
            1,
            "authorized media still reaches storage"
        );
        emit_audio(&sink, SourceKind::Mic, 2..3);
        engine.pump();
        assert_eq!(fs.writes().len(), 2);
        assert_eq!(engine.preview_snapshot().consumer_generation, generation);
        assert!(engine.preview_snapshot().mic_level.is_some());
    }

    #[test]
    fn device_stream_recovery_before_pump_rejects_old_queue_and_accepts_new_input() {
        let (sources, handles) = active_sources();
        let fs = FakeSegmentFs::default();
        let mut engine = engine_with(
            FakeClock::new(0),
            fs.clone(),
            EngineConfig::default(),
            sources,
        );
        engine.start();
        engine.open_proof_consumer(SourceKind::Mic);
        let sink = handles.mic.last_sink().unwrap();
        emit_audio(&sink, SourceKind::Mic, 1..2);
        handles.mic.set_state(SourceState::NoInputDevice);
        // The producer reselects a device through the same controller and sink.
        sink.begin_stream();
        handles.mic.set_state(SourceState::Active);
        emit_audio(&sink, SourceKind::Mic, 2..3);
        engine.pump();
        let written: Vec<_> = fs.writes().iter().map(|(_, _, seq)| *seq).collect();
        assert_eq!(written, vec![2]);
        assert!(engine.preview_snapshot().mic_level.is_some());
        assert_eq!(handles.mic.starts(), 1);
    }

    #[test]
    fn screen_stream_replacement_rejects_old_frames_and_accepts_new_proof() {
        let (sources, handles) = active_sources();
        let mut engine = engine_with(
            FakeClock::new(0),
            FakeSegmentFs::default(),
            EngineConfig::default(),
            sources,
        );
        engine.start();
        engine.open_proof_consumer(SourceKind::Screen);
        let sink = handles.screen.last_sink().unwrap();
        emit_screen(&sink, 1..2);
        sink.begin_stream();
        engine.pump();
        assert_eq!(handles.screen_encoder.frames_consumed(), 0);
        assert!(engine.preview_snapshot().screen_frame.is_none());
        emit_screen(&sink, 2..3);
        engine.pump();
        assert_eq!(handles.screen_encoder.frames_consumed(), 1);
        assert!(engine.preview_snapshot().screen_frame.is_some());
    }

    #[test]
    fn inactive_or_no_input_device_clears_level_and_drops_chunk_without_gen_bump() {
        let (sources, handles) = active_sources();
        handles.mic.set_state(SourceState::Active);
        let segment_fs = FakeSegmentFs::default();
        let clock = FakeClock::new(0);
        let mut engine = engine_with(clock, segment_fs.clone(), EngineConfig::default(), sources);
        engine.start();

        engine.open_proof_consumer(SourceKind::Mic);
        let sink = handles.mic.last_sink().unwrap();
        sink.emit(CaptureChunk {
            source: SourceKind::Mic,
            seq: 1,
            data: vec![10, 0, 10, 0],
            format: Some(observer_model::AudioFormat {
                sample_rate_hz: 48_000,
                channels: 1,
                bits_per_sample: 16,
                is_float: false,
            }),
            at_us: Some(100_000),
        });
        engine.pump();
        assert!(engine.preview_snapshot().mic_level.is_some());
        let initial_writes = segment_fs.writes().len();
        let initial_starts = handles.mic.starts();

        // Inactive clears level and chunk emitted before pump is not written
        handles.mic.set_state(SourceState::Inactive);
        sink.emit(CaptureChunk {
            source: SourceKind::Mic,
            seq: 2,
            data: vec![20, 0, 20, 0],
            format: Some(observer_model::AudioFormat {
                sample_rate_hz: 48_000,
                channels: 1,
                bits_per_sample: 16,
                is_float: false,
            }),
            at_us: Some(300_000),
        });
        engine.pump();

        assert_eq!(engine.preview_snapshot().mic_level, None);
        assert_eq!(segment_fs.writes().len(), initial_writes);

        // Active restores writing and preview
        handles.mic.set_state(SourceState::Active);
        sink.emit(CaptureChunk {
            source: SourceKind::Mic,
            seq: 3,
            data: vec![30, 0, 30, 0],
            format: Some(observer_model::AudioFormat {
                sample_rate_hz: 48_000,
                channels: 1,
                bits_per_sample: 16,
                is_float: false,
            }),
            at_us: Some(500_000),
        });
        engine.pump();

        assert_eq!(segment_fs.writes().len(), initial_writes + 1);
        assert!(engine.preview_snapshot().mic_level.is_some());
        assert_eq!(handles.mic.starts(), initial_starts);

        // NoInputDevice clears level as well
        handles.mic.set_state(SourceState::NoInputDevice);
        sink.emit(CaptureChunk {
            source: SourceKind::Mic,
            seq: 4,
            data: vec![40, 0, 40, 0],
            format: Some(observer_model::AudioFormat {
                sample_rate_hz: 48_000,
                channels: 1,
                bits_per_sample: 16,
                is_float: false,
            }),
            at_us: Some(700_000),
        });
        engine.pump();

        assert_eq!(engine.preview_snapshot().mic_level, None);
        assert_eq!(segment_fs.writes().len(), initial_writes + 1);
        assert_eq!(handles.mic.starts(), initial_starts);
    }

    #[test]
    fn closing_consumer_does_not_change_source_bits_pause_or_sealed_media() {
        let (sources, handles) = active_sources();
        let segment_fs = FakeSegmentFs::default();
        let clock = FakeClock::new(0);
        let mut engine = engine_with(
            clock.clone(),
            segment_fs.clone(),
            EngineConfig::default(),
            sources,
        );
        engine.start();

        let sink = handles.system_audio.last_sink().unwrap();
        sink.emit(CaptureChunk {
            source: SourceKind::SystemAudio,
            seq: 1,
            data: vec![1, 2],
            format: None,
            at_us: Some(100),
        });
        engine.pump();
        clock.advance(DEFAULT_SEGMENT_SECS);
        engine.pump();

        let key = observer_segment::segment_for(0, DEFAULT_SEGMENT_SECS);
        assert!(segment_fs.events().contains(&FsEvent::Finalize(key)));
        let finalize_count = segment_fs
            .events()
            .iter()
            .filter(|e| matches!(e, FsEvent::Finalize(_)))
            .count();

        engine.apply_command(EngineCommand::Pause {
            reason: PauseReason::Operator,
            duration_secs: None,
        });
        engine.pump();

        assert_eq!(engine.health_dump().app_state, AppPhase::Paused);
        assert!(engine.state().is_source_enabled(SourceKind::Mic));

        engine.open_proof_consumer(SourceKind::Mic);
        engine.close_proof_consumer();

        // Source bits unchanged
        assert!(engine.state().is_source_enabled(SourceKind::Mic));
        assert!(engine.state().is_source_enabled(SourceKind::Screen));
        assert!(engine.state().is_source_enabled(SourceKind::SystemAudio));

        // Held pause unchanged
        assert_eq!(engine.health_dump().app_state, AppPhase::Paused);

        // Sealed media unchanged
        let finalize_count_after = segment_fs
            .events()
            .iter()
            .filter(|e| matches!(e, FsEvent::Finalize(_)))
            .count();
        assert_eq!(finalize_count, finalize_count_after);
    }

    #[test]
    fn activity_only_opens_segment_and_does_not_start_media() {
        let (sources, handles) = fake_sources_with_activity(
            SourceState::Inactive,
            SourceState::Inactive,
            SourceState::Inactive,
            SourceState::Active,
        );
        let segment_fs = FakeSegmentFs::default();
        let clock = FakeClock::new(0);
        let mut recovery = FakeRecoveryFs::default();
        let (mut engine, _) = CaptureEngine::new(
            sources,
            EngineConfig::default(),
            &mut recovery,
            segment_fs.clone(),
            Box::new(clock),
        )
        .unwrap();
        engine.set_source_choices(SetupSnapshot {
            mic: false,
            system_audio: false,
            screen: false,
            desktop_activity: true,
            desktop_activity_through_pause: true,
            ..SetupSnapshot::default()
        });
        engine.start();
        engine.pump();

        assert_eq!(handles.screen.starts(), 0);
        assert_eq!(handles.system_audio.starts(), 0);
        assert_eq!(handles.mic.starts(), 0);
        assert_eq!(handles.desktop_activity.starts(), 1);

        let key = observer_segment::segment_for(0, DEFAULT_SEGMENT_SECS);
        assert!(segment_fs.events().contains(&FsEvent::Open(key)));
    }

    #[test]
    fn all_four_off_creates_no_segment() {
        let (sources, handles) = fake_sources_with_activity(
            SourceState::Inactive,
            SourceState::Inactive,
            SourceState::Inactive,
            SourceState::Inactive,
        );
        let segment_fs = FakeSegmentFs::default();
        let clock = FakeClock::new(0);
        let mut recovery = FakeRecoveryFs::default();
        let (mut engine, _) = CaptureEngine::new(
            sources,
            EngineConfig::default(),
            &mut recovery,
            segment_fs.clone(),
            Box::new(clock),
        )
        .unwrap();
        engine.set_source_choices(SetupSnapshot {
            mic: false,
            system_audio: false,
            screen: false,
            desktop_activity: false,
            ..SetupSnapshot::default()
        });
        engine.start();
        engine.pump();

        assert_eq!(handles.screen.starts(), 0);
        assert_eq!(handles.system_audio.starts(), 0);
        assert_eq!(handles.mic.starts(), 0);
        assert_eq!(handles.desktop_activity.starts(), 0);
        assert_eq!(segment_fs.events(), Vec::new());
    }

    #[test]
    fn private_input_fences_late_mic_and_screen_across_rotation() {
        let clock = FakeClock::new(299);
        let fs = FakeSegmentFs::default();
        let (sources, h) = fake_sources(
            SourceState::Active,
            SourceState::Active,
            SourceState::Active,
        );
        let mut engine = engine_with(clock.clone(), fs.clone(), EngineConfig::default(), sources);
        engine.start();
        let mic = h.mic.last_sink().unwrap();
        let screen = h.screen.last_sink().unwrap();
        emit_audio(&mic, SourceKind::Mic, 1..2);
        emit_screen(&screen, 1..2);
        let (ready, mut ack) = oneshot::channel();
        engine.apply_command(EngineCommand::BeginPrivate { id: 1, ready });
        ack.try_recv().unwrap();
        let (ready, mut denied) = oneshot::channel();
        engine.apply_command(EngineCommand::BeginPrivate { id: 2, ready });
        assert!(denied.try_recv().is_err());
        engine.apply_command(EngineCommand::EndPrivate(2));
        engine.apply_command(EngineCommand::DisplayChanged);
        clock.set(300);
        engine.pump();
        emit_audio(&mic, SourceKind::Mic, 2..3);
        emit_audio(
            &h.system_audio.last_sink().unwrap(),
            SourceKind::SystemAudio,
            7..8,
        );
        emit_screen(&screen, 2..3);
        engine.pump();
        assert_eq!(h.mic.starts(), 1);
        assert_eq!(h.screen.display_changes(), 0);
        engine.apply_command(EngineCommand::EndPrivate(1));
        emit_audio(&mic, SourceKind::Mic, 3..4);
        emit_screen(&screen, 3..4);
        emit_audio(&h.mic.last_sink().unwrap(), SourceKind::Mic, 4..5);
        emit_screen(&h.screen.last_sink().unwrap(), 4..5);
        engine.pump();
        assert_eq!(
            fs.writes().iter().map(|w| w.2).collect::<Vec<_>>(),
            vec![1, 7, 4]
        );
        assert_eq!(h.screen_encoder.frames_consumed(), 2);
    }

    mod activity_follows_screen {
        use super::*;

        fn pause() -> EngineCommand {
            EngineCommand::Pause {
                reason: PauseReason::Operator,
                duration_secs: None,
            }
        }

        /// Screen on, other sources off, desktop activity at its defaults.
        fn screen_engine(
            clock: FakeClock,
            segment_fs: FakeSegmentFs,
            through_pause: bool,
        ) -> (CaptureEngine<FakeSegmentFs>, Handles) {
            let (sources, handles) = fake_sources(
                SourceState::Active,
                SourceState::Inactive,
                SourceState::Inactive,
            );
            handles.desktop_activity.make_live();
            let mut recovery = FakeRecoveryFs::default();
            let (mut engine, _) = CaptureEngine::new(
                sources,
                EngineConfig::default(),
                &mut recovery,
                segment_fs,
                Box::new(clock),
            )
            .unwrap();
            let mut config = observer_model::setup::SetupConfig::fresh();
            config.screen = true;
            config.desktop_activity_through_pause = through_pause.then_some(true);
            engine.set_source_choices(config.to_snapshot());
            (engine, handles)
        }

        #[test]
        fn private_hold_survives_activity_override_and_owner_resume() {
            let (mut engine, handles) =
                screen_engine(FakeClock::new(0), FakeSegmentFs::default(), true);
            engine.start();
            engine.apply_command(pause());
            let (ready, mut ack) = oneshot::channel();
            engine.apply_command(EngineCommand::BeginPrivate { id: 1, ready });
            ack.try_recv().unwrap();
            engine.apply_command(EngineCommand::Resume);
            engine.apply_command(pause());
            engine.set_desktop_activity_through_pause(true);
            engine.pump();
            assert!(!handles.desktop_activity.running());
            engine.apply_command(EngineCommand::EndPrivate(1));
            assert!(handles.desktop_activity.running());
            assert_eq!(handles.screen.starts(), 1);
            engine.apply_command(EngineCommand::Resume);
            assert_eq!(handles.screen.starts(), 2);
        }

        #[test]
        fn start_starts_both_and_pause_pauses_both() {
            let (mut engine, handles) =
                screen_engine(FakeClock::new(0), FakeSegmentFs::default(), false);
            engine.start();
            assert!(handles.desktop_activity.running());
            assert_eq!(handles.screen.starts(), 1);

            engine.apply_command(pause());
            assert!(!handles.desktop_activity.running());
            assert_eq!(handles.screen.stops(), 1);
            engine.pump();
            assert!(!handles.desktop_activity.running());

            engine.apply_command(EngineCommand::Resume);
            assert!(handles.desktop_activity.running());
            assert_eq!(handles.screen.starts(), 2);
        }

        #[test]
        fn activity_not_ready_at_launch_reads_inactive_then_comes_up() {
            let (sources, handles) = fake_sources(
                SourceState::Active,
                SourceState::Inactive,
                SourceState::Inactive,
            );
            let mut recovery = FakeRecoveryFs::default();
            let (mut engine, _) = CaptureEngine::new(
                sources,
                EngineConfig::default(),
                &mut recovery,
                FakeSegmentFs::default(),
                Box::new(FakeClock::new(0)),
            )
            .unwrap();
            let mut config = observer_model::setup::SetupConfig::fresh();
            config.screen = true;
            engine.set_source_choices(config.to_snapshot());

            // The source starts but is not ready yet: it reads inactive, and the
            // app is observing, not in error.
            engine.start();
            let activity = |engine: &CaptureEngine<FakeSegmentFs>| {
                engine
                    .health_dump()
                    .sources
                    .into_iter()
                    .find(|source| source.kind == SourceKind::DesktopActivity)
                    .map(|source| source.state)
            };
            assert_eq!(activity(&engine), Some(SourceState::Inactive));
            assert_eq!(engine.health_dump().app_state, AppPhase::Observing);

            // Once ready, the next tick starts it again and it comes up.
            handles.desktop_activity.make_live();
            engine.pump();
            assert!(handles.desktop_activity.starts() >= 2);
            assert_eq!(activity(&engine), Some(SourceState::Active));
            assert_eq!(engine.health_dump().app_state, AppPhase::Observing);
        }

        #[test]
        fn activity_turns_off_and_on_with_screen() {
            let (mut engine, handles) =
                screen_engine(FakeClock::new(0), FakeSegmentFs::default(), false);
            engine.start();
            assert!(handles.desktop_activity.running());

            engine.set_source_enabled(SourceKind::Screen, false);
            assert!(!handles.desktop_activity.running());
            assert!(!engine.health_dump().setup.desktop_activity);
            engine.pump();
            assert!(!handles.desktop_activity.running());

            engine.set_source_enabled(SourceKind::Screen, true);
            assert!(handles.desktop_activity.running());
            assert!(engine.health_dump().setup.desktop_activity);
        }

        #[test]
        fn activity_turned_off_entirely_never_runs() {
            let (mut engine, handles) =
                screen_engine(FakeClock::new(0), FakeSegmentFs::default(), false);
            engine.start();
            engine.set_source_enabled(SourceKind::DesktopActivity, false);
            assert!(!handles.desktop_activity.running());
            let starts = handles.desktop_activity.starts();

            engine.set_source_enabled(SourceKind::Screen, false);
            engine.set_source_enabled(SourceKind::Screen, true);
            engine.set_desktop_activity_through_pause(true);
            engine.apply_command(pause());
            engine.apply_command(EngineCommand::Resume);
            engine.pump();
            assert!(!handles.desktop_activity.running());
            assert_eq!(handles.desktop_activity.starts(), starts);
        }

        #[test]
        fn activity_kept_on_runs_through_pause_and_with_screen_off() {
            let clock = FakeClock::new(0);
            let segment_fs = FakeSegmentFs::default();
            let (mut engine, handles) = screen_engine(clock.clone(), segment_fs.clone(), true);
            engine.start();
            assert!(handles.desktop_activity.running());

            engine.apply_command(pause());
            assert_eq!(engine.health_dump().app_state, AppPhase::Paused);
            assert_eq!(handles.screen.stops(), 1);
            assert!(handles.desktop_activity.running());
            assert_eq!(handles.desktop_activity.stops(), 0);

            // The next segment opens for activity while paused.
            clock.advance(DEFAULT_SEGMENT_SECS);
            engine.pump();
            let next = observer_segment::segment_for(DEFAULT_SEGMENT_SECS, DEFAULT_SEGMENT_SECS);
            assert!(segment_fs.events().contains(&FsEvent::Open(next)));
            assert!(handles.desktop_activity.running());

            let starts = handles.desktop_activity.starts();
            engine.apply_command(EngineCommand::Resume);
            assert_eq!(handles.desktop_activity.starts(), starts, "not restarted");

            engine.set_source_enabled(SourceKind::Screen, false);
            assert!(handles.desktop_activity.running());
            engine.apply_command(pause());
            engine.pump();
            assert!(handles.desktop_activity.running());
        }

        #[test]
        fn keeping_activity_on_while_paused_starts_it_and_letting_go_stops_it() {
            let (mut engine, handles) =
                screen_engine(FakeClock::new(0), FakeSegmentFs::default(), false);
            engine.start();
            engine.apply_command(pause());
            assert!(!handles.desktop_activity.running());

            engine.set_desktop_activity_through_pause(true);
            assert!(handles.desktop_activity.running());
            engine.set_desktop_activity_through_pause(false);
            assert!(!handles.desktop_activity.running());
            engine.pump();
            assert!(!handles.desktop_activity.running());
        }

        #[test]
        fn a_held_pause_at_launch_starts_only_activity_kept_on() {
            let store = MemoryPauseStore::holding(HeldPause::UntilResumed);
            let (mut engine, handles) =
                screen_engine(FakeClock::new(0), FakeSegmentFs::default(), true);
            engine.hold_owner_pause_in(Box::new(store));
            engine.start();
            assert_eq!(engine.health_dump().app_state, AppPhase::Paused);
            assert_eq!(handles.screen.starts(), 0);
            assert!(handles.desktop_activity.running());
        }

        #[test]
        fn owner_pause_plus_session_lock_stops_desktop_activity_and_resumes_on_unlock() {
            let (mut engine, handles) =
                screen_engine(FakeClock::new(0), FakeSegmentFs::default(), true);
            engine.start();
            engine.apply_command(pause());
            assert!(handles.desktop_activity.running());

            engine.apply_command(EngineCommand::Pause {
                reason: PauseReason::SessionLocked,
                duration_secs: None,
            });
            assert!(
                !handles.desktop_activity.running(),
                "session lock must stop desktop_activity even while owner_pause is already active"
            );
            assert!(!engine
                .retry_at_epoch_secs
                .contains_key(&SourceKind::DesktopActivity));
            let dump = engine.health_dump();
            let activity = dump
                .sources
                .iter()
                .find(|s| s.kind == SourceKind::DesktopActivity)
                .unwrap();
            assert_eq!(activity.state, SourceState::Inactive);

            // Unlock while owner_pause remains active resumes desktop_activity cleanly.
            engine.apply_command(EngineCommand::SystemResume);
            assert_eq!(engine.health_dump().app_state, AppPhase::Paused);
            assert!(handles.desktop_activity.running());
        }

        #[test]
        fn owner_pause_retries_due_desktop_activity_fault_instead_of_stranding_it() {
            let clock = FakeClock::new(100);
            let (mut engine, handles) =
                screen_engine(clock.clone(), FakeSegmentFs::default(), true);
            engine.start();
            engine.apply_command(pause());
            assert_eq!(engine.health_dump().app_state, AppPhase::Paused);
            assert!(handles.desktop_activity.running());
            let starts_before = handles.desktop_activity.starts();

            // Inject a retriable transient fault on desktop_activity during owner pause.
            {
                let mut inner = handles.desktop_activity.inner.lock().unwrap();
                inner.live = false;
                inner.state = SourceState::Faulted {
                    reason: ErrorReason::Unknown,
                    detail: "transient probe fault".into(),
                };
            }
            engine.pump();
            assert!(engine
                .retry_at_epoch_secs
                .contains_key(&SourceKind::DesktopActivity));
            let dump = engine.health_dump();
            let activity = dump
                .sources
                .iter()
                .find(|s| s.kind == SourceKind::DesktopActivity)
                .unwrap();
            assert_eq!(
                activity.state,
                SourceState::Inactive,
                "retriable first fault is absorbed calmly until retry runs"
            );

            // Advancing clock past backoff retries desktop_activity even while owner pause stays active.
            handles.desktop_activity.make_live();
            let retry_at = engine.retry_at_epoch_secs[&SourceKind::DesktopActivity];
            clock.set(retry_at + 1);
            engine.pump();
            assert_eq!(engine.health_dump().app_state, AppPhase::Paused);
            assert!(handles.desktop_activity.starts() > starts_before);
            assert!(handles.desktop_activity.running());
        }

        #[test]
        fn owner_pause_during_absorbed_desktop_activity_fault_preserves_retry_and_absorption() {
            let clock = FakeClock::new(100);
            let (mut engine, handles) =
                screen_engine(clock.clone(), FakeSegmentFs::default(), true);
            engine.start();
            assert!(handles.desktop_activity.running());
            let starts_before = handles.desktop_activity.starts();

            // Trigger one retriable desktop_activity fault while observing so it is absorbed.
            {
                let mut inner = handles.desktop_activity.inner.lock().unwrap();
                inner.live = false;
                inner.state = SourceState::Faulted {
                    reason: ErrorReason::Unknown,
                    detail: "transient probe fault".into(),
                };
            }
            engine.pump();
            assert!(engine
                .retry_at_epoch_secs
                .contains_key(&SourceKind::DesktopActivity));

            // Owner pause with activity_through_pause must keep DesktopActivity absorbed
            // and retain its live retry timer instead of surfacing red Faulted.
            engine.apply_command(pause());
            assert_eq!(engine.health_dump().app_state, AppPhase::Paused);
            assert!(engine
                .retry_at_epoch_secs
                .contains_key(&SourceKind::DesktopActivity));
            let dump = engine.health_dump();
            let activity = dump
                .sources
                .iter()
                .find(|s| s.kind == SourceKind::DesktopActivity)
                .unwrap();
            assert_eq!(activity.state, SourceState::Inactive);

            // Advancing past retry_at retries and recovers DesktopActivity cleanly.
            handles.desktop_activity.make_live();
            let retry_at = engine.retry_at_epoch_secs[&SourceKind::DesktopActivity];
            clock.set(retry_at + 1);
            engine.pump();
            assert!(handles.desktop_activity.starts() > starts_before);
            assert!(handles.desktop_activity.running());
        }

        #[test]
        fn pause_during_absorbed_screen_encoder_blip_stays_calm_inactive() {
            let clock = FakeClock::new(100);
            let (mut engine, handles) = screen_engine(clock, FakeSegmentFs::default(), false);
            engine.start();

            // Inject a single transient screen encoder error so Screen absorbs it.
            handles.screen_encoder.inner.lock().unwrap().last_error =
                Some("transient encode blip".into());
            engine.pump();
            assert!(engine.retry_at_epoch_secs.contains_key(&SourceKind::Screen));
            let absorbed = engine
                .health_dump()
                .sources
                .into_iter()
                .find(|s| s.kind == SourceKind::Screen)
                .unwrap();
            assert_eq!(absorbed.state, SourceState::Inactive);

            // Session lock / pause must clear the transient encoder error rather than
            // un-absorbing it into visible red Faulted for the duration of the pause.
            engine.apply_command(EngineCommand::Pause {
                reason: PauseReason::SessionLocked,
                duration_secs: None,
            });
            assert_eq!(engine.health_dump().app_state, AppPhase::Paused);
            assert!(handles
                .screen_encoder
                .inner
                .lock()
                .unwrap()
                .last_error
                .is_none());
            let locked = engine
                .health_dump()
                .sources
                .into_iter()
                .find(|s| s.kind == SourceKind::Screen)
                .unwrap();
            assert!(!matches!(locked.state, SourceState::Faulted { .. }));
            assert_eq!(handles.screen.stops(), 1);
        }

        #[test]
        fn synchronous_start_errors_on_inactive_source_preserve_open_breaker_until_resume() {
            let clock = FakeClock::new(100);
            let (sources, handles) = fake_sources(
                SourceState::Inactive,
                SourceState::Active,
                SourceState::NoInputDevice,
            );
            let mut engine = engine_with(
                clock.clone(),
                FakeSegmentFs::default(),
                EngineConfig::default(),
                sources,
            );

            for attempt in 1..=5 {
                handles.screen.queue_start_error(SourceError::new(
                    ErrorReason::EndpointLost,
                    format!("sync-start-fail-{attempt}"),
                ));
                if attempt == 1 {
                    engine.start();
                } else {
                    let retry_at = engine.retry_at_epoch_secs[&SourceKind::Screen];
                    clock.set(retry_at + 1);
                    engine.pump();
                }
                let dump = engine.health_dump();
                let screen = dump
                    .sources
                    .iter()
                    .find(|s| s.kind == SourceKind::Screen)
                    .unwrap();
                if attempt < 5 {
                    assert_eq!(screen.state, SourceState::Inactive);
                    assert_eq!(dump.app_state, AppPhase::Observing);
                    assert!(engine.retry_at_epoch_secs.contains_key(&SourceKind::Screen));
                } else {
                    assert_eq!(dump.app_state, AppPhase::Error);
                    assert!(
                        matches!(
                            &screen.state,
                            SourceState::Faulted { detail, .. } if detail.contains(BREAKER_OPEN_MARKER)
                        ),
                        "expected open-breaker fault to survive fold_source_states, got {:?}",
                        screen.state
                    );
                }
            }

            // Additional ticks must not erase the open breaker back to Inactive.
            engine.pump();
            assert_eq!(engine.health_dump().app_state, AppPhase::Error);
            assert!(fault_details_contain(
                &engine.health_dump(),
                BREAKER_OPEN_MARKER
            ));

            // Explicit Resume recovers once the source can start cleanly.
            handles.screen.set_state(SourceState::Active);
            engine.apply_command(EngineCommand::Resume);
            assert_eq!(engine.health_dump().app_state, AppPhase::Observing);
            assert!(!fault_details_contain(
                &engine.health_dump(),
                BREAKER_OPEN_MARKER
            ));
        }

        #[test]
        fn disabling_screen_clears_transient_encoder_error_without_scheduling_retry() {
            let clock = FakeClock::new(100);
            let (mut engine, handles) = screen_engine(clock, FakeSegmentFs::default(), false);
            engine.start();

            handles.screen_encoder.inner.lock().unwrap().last_error =
                Some("transient encode blip".into());
            engine.set_source_enabled(SourceKind::Screen, false);

            assert!(handles
                .screen_encoder
                .inner
                .lock()
                .unwrap()
                .last_error
                .is_none());
            assert!(!engine.retry_at_epoch_secs.contains_key(&SourceKind::Screen));
            let screen = engine
                .health_dump()
                .sources
                .into_iter()
                .find(|s| s.kind == SourceKind::Screen)
                .unwrap();
            assert_eq!(handles.screen.stops(), 1);
            assert!(!matches!(screen.state, SourceState::Faulted { .. }));
        }

        #[test]
        fn follow_desktop_activity_respects_faulted_backoff_and_stops_on_disable() {
            let clock = FakeClock::new(100);
            let (mut engine, handles) =
                screen_engine(clock.clone(), FakeSegmentFs::default(), true);
            engine.start();
            engine.apply_command(pause());
            let starts_before = handles.desktop_activity.starts();
            let stops_before = handles.desktop_activity.stops();

            {
                let mut inner = handles.desktop_activity.inner.lock().unwrap();
                inner.state = SourceState::Faulted {
                    reason: ErrorReason::Unknown,
                    detail: "transient probe fault".into(),
                };
            }
            engine.pump();
            assert!(engine
                .retry_at_epoch_secs
                .contains_key(&SourceKind::DesktopActivity));

            // Re-asserting activity_through_pause while Faulted must not bypass retry backoff.
            engine.set_desktop_activity_through_pause(true);
            assert_eq!(handles.desktop_activity.starts(), starts_before);

            // Turning activity_through_pause off stops the faulted source and drops its retry timer.
            engine.set_desktop_activity_through_pause(false);
            assert_eq!(handles.desktop_activity.stops(), stops_before + 1);
            assert!(!engine
                .retry_at_epoch_secs
                .contains_key(&SourceKind::DesktopActivity));
            let activity = engine
                .health_dump()
                .sources
                .into_iter()
                .find(|s| s.kind == SourceKind::DesktopActivity)
                .unwrap();
            assert_eq!(activity.state, SourceState::Inactive);
        }

        #[test]
        fn off_then_on_after_open_breaker_restores_transient_retry_absorption() {
            let clock = FakeClock::new(100);
            let (sources, handles) = fake_sources(
                SourceState::Inactive,
                SourceState::Active,
                SourceState::NoInputDevice,
            );
            let mut engine = engine_with(
                clock.clone(),
                FakeSegmentFs::default(),
                EngineConfig::default(),
                sources,
            );

            // Trip Screen's breaker after 5 consecutive synchronous start failures.
            for attempt in 1..=5 {
                handles.screen.queue_start_error(SourceError::new(
                    ErrorReason::EndpointLost,
                    format!("fail-{attempt}"),
                ));
                if attempt == 1 {
                    engine.start();
                } else {
                    let retry_at = engine.retry_at_epoch_secs[&SourceKind::Screen];
                    clock.set(retry_at + 1);
                    engine.pump();
                }
            }
            assert_eq!(engine.health_dump().app_state, AppPhase::Error);
            assert!(fault_details_contain(
                &engine.health_dump(),
                BREAKER_OPEN_MARKER
            ));

            // Toggling Screen OFF and back ON resets its lifecycle so a single transient
            // start error on re-enable is absorbed with retry instead of opening immediately.
            engine.set_source_enabled(SourceKind::Screen, false);
            handles.screen.queue_start_error(SourceError::new(
                ErrorReason::EndpointLost,
                "single-blip-after-reenable",
            ));
            engine.set_source_enabled(SourceKind::Screen, true);
            assert_eq!(engine.health_dump().app_state, AppPhase::Observing);
            assert!(engine.retry_at_epoch_secs.contains_key(&SourceKind::Screen));
            assert!(!fault_details_contain(
                &engine.health_dump(),
                BREAKER_OPEN_MARKER
            ));
        }

        #[test]
        fn five_consecutive_screen_encode_errors_with_active_source_open_breaker() {
            let clock = FakeClock::new(100);
            let encoder = FakeScreenEncoder::default();
            let encoder_view = encoder.clone();
            let (sources, _) = active_sources_with_encoder(encoder);
            let mut engine = engine_with(
                clock.clone(),
                FakeSegmentFs::default(),
                EngineConfig::default(),
                sources,
            );
            engine.start();
            assert_eq!(engine.health_dump().app_state, AppPhase::Observing);

            for attempt in 1..=5 {
                if attempt > 1 {
                    let retry_at = engine.retry_at_epoch_secs[&SourceKind::Screen];
                    clock.set(retry_at + 1);
                    // Retry clears last_error and runs fold_source_states() while ScreenSource is Active.
                    engine.pump();
                    assert!(encoder_view.health_snapshot().last_error.is_none());
                    assert_eq!(engine.health_dump().app_state, AppPhase::Observing);
                }
                encoder_view.push_encode_error(EncoderError::new(
                    EncoderErrorKind::EncodeFailed,
                    format!("persistent-encode-fail-{attempt}"),
                ));
                emit_screen(&engine.sink(), attempt..attempt + 1);
                engine.pump();

                let dump = engine.health_dump();
                if attempt < 5 {
                    assert_ne!(dump.app_state, AppPhase::Error);
                    assert!(engine.retry_at_epoch_secs.contains_key(&SourceKind::Screen));
                } else {
                    assert_eq!(dump.app_state, AppPhase::Error);
                    assert!(fault_details_contain(&dump, BREAKER_OPEN_MARKER));
                    let screen = dump
                        .sources
                        .iter()
                        .find(|s| s.kind == SourceKind::Screen)
                        .unwrap();
                    assert!(matches!(
                        &screen.state,
                        SourceState::Faulted {
                            reason: ErrorReason::WriteFailed,
                            detail,
                        } if detail.contains(BREAKER_OPEN_MARKER)
                    ));
                }
            }

            // Subsequent ticks keep the breaker open until explicit Resume.
            engine.pump();
            assert_eq!(engine.health_dump().app_state, AppPhase::Error);
            assert!(fault_details_contain(
                &engine.health_dump(),
                BREAKER_OPEN_MARKER
            ));

            engine.apply_command(EngineCommand::Resume);
            assert_eq!(engine.health_dump().app_state, AppPhase::Observing);
            assert!(!fault_details_contain(
                &engine.health_dump(),
                BREAKER_OPEN_MARKER
            ));
        }

        #[test]
        fn five_consecutive_screen_finalize_errors_with_active_source_open_breaker() {
            let clock = FakeClock::new(0);
            let encoder = FakeScreenEncoder::default();
            let encoder_view = encoder.clone();
            let (sources, _) = active_sources_with_encoder(encoder);
            let mut engine = engine_with(
                clock.clone(),
                FakeSegmentFs::default(),
                EngineConfig::default(),
                sources,
            );
            engine.start();

            let mut now = 0u64;
            for attempt in 1..=5 {
                // Encode a clean frame into the open segment before rotation: clean frames
                // must NOT reset AwaitingFinalize across persistent finalize failures.
                emit_screen(&engine.sink(), attempt..attempt + 1);
                engine.pump();
                encoder_view.push_finalize_error(EncoderError::new(
                    EncoderErrorKind::FinalizeFailed,
                    format!("persistent-finalize-fail-{attempt}"),
                ));
                now += DEFAULT_SEGMENT_SECS;
                clock.set(now);
                engine.pump();

                let dump = engine.health_dump();
                if attempt < 5 {
                    assert_ne!(dump.app_state, AppPhase::Error);
                    assert!(engine.retry_at_epoch_secs.contains_key(&SourceKind::Screen));
                    let retry_at = engine.retry_at_epoch_secs[&SourceKind::Screen];
                    if retry_at >= now {
                        now = retry_at + 1;
                        clock.set(now);
                    }
                    engine.pump();
                    assert!(encoder_view.health_snapshot().last_error.is_none());
                } else {
                    assert_eq!(dump.app_state, AppPhase::Error);
                    assert!(fault_details_contain(&dump, BREAKER_OPEN_MARKER));
                }
            }

            engine.pump();
            assert_eq!(engine.health_dump().app_state, AppPhase::Error);
            engine.apply_command(EngineCommand::Resume);
            assert_eq!(engine.health_dump().app_state, AppPhase::Observing);
            assert!(!fault_details_contain(
                &engine.health_dump(),
                BREAKER_OPEN_MARKER
            ));
        }

        #[test]
        fn repeated_screen_frames_during_encoder_backoff_do_not_recount_or_extend_retry() {
            let clock = FakeClock::new(100);
            let encoder = FakeScreenEncoder::default();
            let encoder_view = encoder.clone();
            let (sources, _) = active_sources_with_encoder(encoder);
            let mut engine = engine_with(
                clock.clone(),
                FakeSegmentFs::default(),
                EngineConfig::default(),
                sources,
            );
            engine.start();

            // Queue 10 encode errors and emit 10 frames before retry_at arrives.
            for i in 0..10 {
                encoder_view.push_encode_error(EncoderError::new(
                    EncoderErrorKind::EncodeFailed,
                    format!("burst-encode-fail-{i}"),
                ));
            }
            emit_screen(&engine.sink(), 0..1);
            engine.pump();
            let first_retry_at = engine.retry_at_epoch_secs[&SourceKind::Screen];
            assert_eq!(engine.health_dump().app_state, AppPhase::Observing);

            for seq in 1..10u64 {
                emit_screen(&engine.sink(), seq..seq + 1);
                engine.pump();
                assert_eq!(
                    engine.retry_at_epoch_secs.get(&SourceKind::Screen).copied(),
                    Some(first_retry_at),
                    "frames during scheduled encoder backoff must not extend retry_at"
                );
                assert_eq!(
                    engine.health_dump().app_state,
                    AppPhase::Observing,
                    "frames during scheduled encoder backoff must not trip breaker early"
                );
            }
            assert!(matches!(
                engine.screen_encoder_lifecycle.breaker(),
                observer_lifecycle::BreakerState::Closed
            ));
        }

        #[test]
        fn retry_desktop_activity_during_owner_pause_recovers_activity_without_clearing_pause() {
            let clock = FakeClock::new(100);
            let (sources, handles) = active_sources();
            handles.desktop_activity.make_live();
            let mut engine = engine_with(
                clock.clone(),
                FakeSegmentFs::default(),
                EngineConfig::default(),
                sources,
            );
            engine.start();
            engine.apply_command(EngineCommand::SetDesktopActivityThroughPause { enabled: true });
            engine.apply_command(EngineCommand::Pause {
                reason: PauseReason::Operator,
                duration_secs: Some(900),
            });

            assert_eq!(engine.health_dump().app_state, AppPhase::Paused);
            assert!(engine.state.owner_pause().is_some());
            let screen_starts = handles.screen.starts();
            let mic_starts = handles.mic.starts();
            let sys_starts = handles.system_audio.starts();

            // Fail desktop_activity 5 times until its breaker opens while owner pause holds.
            handles
                .desktop_activity
                .set_start_error(Some(SourceError::new(ErrorReason::Unknown, "hook failed")));
            for attempt in 1..=5 {
                if attempt == 1 {
                    handles.desktop_activity.set_state(SourceState::Faulted {
                        reason: ErrorReason::Unknown,
                        detail: "hook failed".into(),
                    });
                    engine.pump();
                } else {
                    let retry_at = engine.retry_at_epoch_secs[&SourceKind::DesktopActivity];
                    clock.set(retry_at + 1);
                    engine.pump();
                }
            }
            let faulted = engine.health_dump();
            assert_eq!(faulted.app_state, AppPhase::Paused);
            assert!(fault_details_contain(&faulted, BREAKER_OPEN_MARKER));

            // Targeted retry recovers desktop_activity without ending owner pause or starting other sources.
            handles.desktop_activity.set_start_error(None);
            engine.apply_command(EngineCommand::RetryDesktopActivity);
            let after = engine.health_dump();
            assert_eq!(after.app_state, AppPhase::Paused);
            assert!(engine.state.owner_pause().is_some());
            assert_eq!(handles.screen.starts(), screen_starts);
            assert_eq!(handles.mic.starts(), mic_starts);
            assert_eq!(handles.system_audio.starts(), sys_starts);
            assert_eq!(handles.desktop_activity.state(), SourceState::Active);
            assert!(!fault_details_contain(&after, BREAKER_OPEN_MARKER));
        }

        #[test]
        fn mid_segment_dimension_mismatch_does_not_fault_or_reopen_before_rotation() {
            let clock = FakeClock::new(100);
            let segment_fs = FakeSegmentFs::default();
            let segment_view = segment_fs.clone();
            let encoder = FakeScreenEncoder::with_events(segment_view.event_log());
            let encoder_view = encoder.clone();
            let (sources, _) = active_sources_with_encoder(encoder);
            let mut engine =
                engine_with(clock.clone(), segment_fs, EngineConfig::default(), sources);
            engine.start();
            let sink = engine.sink();

            emit_screen_size(&sink, 0, 2, 2);
            engine.pump();
            assert_eq!(encoder_view.open_count(), 1);

            // Mid-segment resolution change must drop without faulting, retrying, or finalizing early.
            emit_screen_size(&sink, 1, 4, 2);
            engine.pump();
            assert_eq!(engine.health_dump().app_state, AppPhase::Observing);
            assert!(!engine.retry_at_epoch_secs.contains_key(&SourceKind::Screen));
            assert!(encoder_view
                .health_snapshot()
                .last_error
                .unwrap()
                .contains("do not match"));

            // Advancing time and pausing/resuming before rotation must keep the single open partial intact.
            clock.set(110);
            engine.pump();
            engine.apply_command(EngineCommand::Pause {
                reason: PauseReason::Operator,
                duration_secs: None,
            });
            clock.set(120);
            engine.apply_command(EngineCommand::Resume);
            emit_screen_size(&sink, 2, 4, 2);
            engine.pump();
            assert_eq!(
                encoder_view.open_count(),
                1,
                "encoder must not reopen inside the same segment directory"
            );
            assert!(!segment_view
                .events()
                .iter()
                .any(|event| matches!(event, FsEvent::EncoderFinalize)));

            // Segment rotation finalizes the intact recording once and opens the next segment at 4x2.
            clock.set(300);
            engine.pump();
            assert_eq!(engine.health_dump().app_state, AppPhase::Observing);
            assert!(encoder_view.health_snapshot().last_error.is_none());
            emit_screen_size(&sink, 3, 4, 2);
            engine.pump();
            assert_eq!(encoder_view.open_count(), 2);
            assert!(encoder_view.health_snapshot().last_error.is_none());
        }

        #[test]
        fn open_screen_source_breaker_is_not_cleared_by_subsequent_encoder_finalize_error() {
            let clock = FakeClock::new(100);
            let segment_fs = FakeSegmentFs::default();
            let encoder = FakeScreenEncoder::with_events(segment_fs.event_log());
            let encoder_view = encoder.clone();
            let (sources, handles) = active_sources_with_encoder(encoder);
            let mut engine =
                engine_with(clock.clone(), segment_fs, EngineConfig::default(), sources);
            engine.start();

            // Open the encoder in the current segment with one healthy frame.
            emit_screen(&engine.sink(), 0..1);
            engine.pump();
            assert_eq!(encoder_view.open_count(), 1);

            // Trip the Screen SOURCE breaker to Open while screen_encoder_lifecycle stays Closed.
            handles.screen.set_state(SourceState::Faulted {
                reason: ErrorReason::EndpointLost,
                detail: "display-gone".into(),
            });
            for attempt in 1..=5 {
                if attempt == 1 {
                    engine.pump();
                } else {
                    handles.screen.queue_start_error(SourceError::new(
                        ErrorReason::EndpointLost,
                        format!("display-gone-{attempt}"),
                    ));
                    let retry_at = engine.retry_at_epoch_secs[&SourceKind::Screen];
                    clock.set(retry_at + 1);
                    engine.pump();
                }
            }
            assert_eq!(engine.health_dump().app_state, AppPhase::Error);
            assert!(!engine.retry_at_epoch_secs.contains_key(&SourceKind::Screen));
            assert!(matches!(
                engine.screen_encoder_lifecycle.breaker(),
                observer_lifecycle::BreakerState::Closed
            ));

            // Segment rotation hits an encoder finalize error: must NOT clear AppPhase::Error or schedule a retry.
            encoder_view.push_finalize_error(EncoderError::new(
                EncoderErrorKind::FinalizeFailed,
                "finalize-after-source-breaker",
            ));
            clock.set(300);
            engine.pump();

            let dump = engine.health_dump();
            assert_eq!(
                dump.app_state,
                AppPhase::Error,
                "encoder error while Screen source breaker is open must preserve AppPhase::Error"
            );
            assert!(!engine.retry_at_epoch_secs.contains_key(&SourceKind::Screen));
            assert!(fault_details_contain(&dump, BREAKER_OPEN_MARKER));
        }

        #[test]
        fn disabled_screen_ignores_finalize_error_and_reenables_cleanly() {
            let clock = FakeClock::new(100);
            let segment_fs = FakeSegmentFs::default();
            let encoder = FakeScreenEncoder::with_events(segment_fs.event_log());
            let encoder_view = encoder.clone();
            let (sources, handles) = active_sources_with_encoder(encoder);
            let mut engine =
                engine_with(clock.clone(), segment_fs, EngineConfig::default(), sources);
            engine.start();
            let sink = engine.sink();

            // Open the encoder in the current segment with one healthy frame.
            emit_screen(&sink, 0..1);
            engine.pump();
            assert_eq!(encoder_view.open_count(), 1);

            // Owner disables Screen while the encoder is still open in the active segment.
            handles.screen.set_state(SourceState::Inactive);
            engine.apply_command(EngineCommand::SetSourceEnabled {
                kind: SourceKind::Screen,
                enabled: false,
            });
            engine.pump();
            assert_eq!(
                engine.source_reports[&SourceKind::Screen].state,
                SourceState::Inactive
            );

            // Segment rotation hits an encoder finalize error while Screen is disabled:
            // Screen must stay calm/inactive without scheduling retries or opening the breaker.
            encoder_view.push_finalize_error(EncoderError::new(
                EncoderErrorKind::FinalizeFailed,
                "finalize-while-screen-disabled",
            ));
            clock.set(300);
            engine.pump();
            assert_eq!(engine.health_dump().app_state, AppPhase::Observing);
            assert_eq!(
                engine.source_reports[&SourceKind::Screen].state,
                SourceState::Inactive
            );
            assert!(!engine.retry_at_epoch_secs.contains_key(&SourceKind::Screen));
            assert!(matches!(
                engine.screen_encoder_lifecycle.breaker(),
                observer_lifecycle::BreakerState::Closed
            ));
            assert!(encoder_view.health_snapshot().last_error.is_none());

            // Re-enabling Screen starts cleanly without hitting any stale encoder error.
            handles.screen.set_state(SourceState::Active);
            engine.apply_command(EngineCommand::SetSourceEnabled {
                kind: SourceKind::Screen,
                enabled: true,
            });
            emit_screen(&sink, 1..2);
            engine.pump();
            assert_eq!(engine.health_dump().app_state, AppPhase::Observing);
            assert_eq!(
                engine.source_reports[&SourceKind::Screen].state,
                SourceState::Active
            );
            assert_eq!(encoder_view.open_count(), 2);
            assert!(encoder_view.health_snapshot().last_error.is_none());
        }

        #[test]
        fn idle_pump_does_not_mark_health_or_preview_watch_changed() {
            let clock = FakeClock::new(100);
            let segment_fs = FakeSegmentFs::default();
            let (sources, _handles) = active_sources();
            let mut engine =
                engine_with(clock.clone(), segment_fs, EngineConfig::default(), sources);
            // Disable all sources so the engine starts in idle with zero active capture.
            for kind in [
                SourceKind::Screen,
                SourceKind::SystemAudio,
                SourceKind::Mic,
                SourceKind::DesktopActivity,
            ] {
                engine.apply_command(EngineCommand::SetSourceEnabled {
                    kind,
                    enabled: false,
                });
            }
            engine.start();

            let mut health_rx = engine.health_watch();
            let mut preview_rx = engine.preview_watch();
            let _ = health_rx.borrow_and_update();
            let _ = preview_rx.borrow_and_update();

            // Repeated idle pumps when all sources are off/inactive must not mark watches changed.
            clock.set(101);
            engine.pump();
            clock.set(102);
            engine.pump();
            assert!(
                !health_rx.has_changed().unwrap(),
                "idle pump must not spuriously notify health_watch"
            );
            assert!(
                !preview_rx.has_changed().unwrap(),
                "clear_source_preview on already-empty previews must not spuriously notify preview_watch"
            );

            // Clearing a populated preview DOES notify preview_watch, and a second clear does not.
            engine.preview.mic_level = Some(0.5);
            engine.clear_source_preview(SourceKind::Mic);
            assert!(preview_rx.has_changed().unwrap());
            let _ = preview_rx.borrow_and_update();
            engine.clear_source_preview(SourceKind::Mic);
            assert!(!preview_rx.has_changed().unwrap());

            // Timed pause ticks `remaining_secs` every second -> MUST notify health_watch.
            engine.apply_command(EngineCommand::Pause {
                reason: PauseReason::Operator,
                duration_secs: Some(60),
            });
            assert!(health_rx.has_changed().unwrap());
            let _ = health_rx.borrow_and_update();
            clock.set(103);
            engine.pump();
            assert!(
                health_rx.has_changed().unwrap(),
                "timed pause countdown tick must still update health_watch"
            );
        }

        #[test]
        fn committed_activity_lens_prunes_on_finalize_and_retry_only_for_finalized_key() {
            let (sources, _) = active_sources();
            let clock = FakeClock::new(100);
            let segment_fs = FakeSegmentFs::default();
            let mut engine = engine_with(
                clock.clone(),
                segment_fs.clone(),
                EngineConfig::default(),
                sources,
            );

            let k1 = segment_for(0, DEFAULT_SEGMENT_SECS);
            let k2 = segment_for(DEFAULT_SEGMENT_SECS, DEFAULT_SEGMENT_SECS);
            let k3 = segment_for(DEFAULT_SEGMENT_SECS * 2, DEFAULT_SEGMENT_SECS);
            engine
                .committed_activity_lens
                .insert((k1, "a1.jsonl".into()), 100);
            engine
                .committed_activity_lens
                .insert((k2, "a2.jsonl".into()), 200);
            engine
                .committed_activity_lens
                .insert((k3, "a3.jsonl".into()), 300);

            // (1) Failed finalize in seal_segment retains k1's entry and queues pending_seals.
            segment_fs.fail_next_finalizes(1);
            engine.seal_segment(OpenSegment {
                key: k1,
                dir: "0.incomplete".into(),
                opened_epoch_secs: 0,
                opened_monotonic_us: 0,
                boundary_offset_us: 0,
                screen_chunks: 0,
                screen_encoder_open: false,
                screen_dimension_mismatch_detail: None,
            });
            assert!(engine.pending_seals.contains_key(&k1));
            assert!(engine
                .committed_activity_lens
                .contains_key(&(k1, "a1.jsonl".into())));
            assert!(engine
                .committed_activity_lens
                .contains_key(&(k2, "a2.jsonl".into())));

            // (2) service_storage retry succeeds for k1 -> prunes k1 only, leaves k2 and k3 intact.
            engine.service_storage();
            assert!(!engine.pending_seals.contains_key(&k1));
            assert!(!engine
                .committed_activity_lens
                .contains_key(&(k1, "a1.jsonl".into())));
            assert!(engine
                .committed_activity_lens
                .contains_key(&(k2, "a2.jsonl".into())));
            assert!(engine
                .committed_activity_lens
                .contains_key(&(k3, "a3.jsonl".into())));

            // (3) Direct seal_segment success for k2 -> prunes k2 only, leaves k3 intact.
            engine.seal_segment(OpenSegment {
                key: k2,
                dir: "1.incomplete".into(),
                opened_epoch_secs: DEFAULT_SEGMENT_SECS,
                opened_monotonic_us: 0,
                boundary_offset_us: 0,
                screen_chunks: 0,
                screen_encoder_open: false,
                screen_dimension_mismatch_detail: None,
            });
            assert!(!engine
                .committed_activity_lens
                .contains_key(&(k2, "a2.jsonl".into())));
            assert!(engine
                .committed_activity_lens
                .contains_key(&(k3, "a3.jsonl".into())));
        }

        #[test]
        fn pump_desktop_activity_reads_state_once_when_steady_and_twice_when_starting() {
            let clock = FakeClock::new(100);
            let (sources, handles) = fake_sources_with_activity(
                SourceState::Active,
                SourceState::Active,
                SourceState::Active,
                SourceState::Active,
            );
            let segment_fs = FakeSegmentFs::default();
            let mut engine =
                engine_with(clock.clone(), segment_fs, EngineConfig::default(), sources);
            engine.apply_command(EngineCommand::SetSourceEnabled {
                kind: SourceKind::DesktopActivity,
                enabled: true,
            });
            engine.start();
            assert!(engine.desktop_activity_may_run());

            let reset_counts = || {
                let mut inner = handles.desktop_activity.inner.lock().unwrap();
                inner.state_calls = 0;
                inner.poll_calls = 0;
                inner.cancels = 0;
            };

            // 1. Steady Active -> 1 state() call, poll_events runs.
            handles.desktop_activity.set_state(SourceState::Active);
            reset_counts();
            engine.pump_desktop_activity();
            {
                let inner = handles.desktop_activity.inner.lock().unwrap();
                assert_eq!(inner.state_calls, 1);
                assert_eq!(inner.poll_calls, 1);
            }

            // 2. Faulted -> 1 state() call, source_unavailable runs (cancels URL, 0 poll_events).
            handles.desktop_activity.set_state(SourceState::Faulted {
                reason: ErrorReason::Unknown,
                detail: String::new(),
            });
            reset_counts();
            engine.pump_desktop_activity();
            {
                let inner = handles.desktop_activity.inner.lock().unwrap();
                assert_eq!(inner.state_calls, 1);
                assert_eq!(inner.poll_calls, 0);
                assert_eq!(inner.cancels, 1);
            }

            // 3. Inactive with retry scheduled -> 1 state() call, does not start, source_unavailable runs.
            handles.desktop_activity.set_state(SourceState::Inactive);
            engine
                .retry_at_epoch_secs
                .insert(SourceKind::DesktopActivity, 999);
            reset_counts();
            engine.pump_desktop_activity();
            {
                let inner = handles.desktop_activity.inner.lock().unwrap();
                assert_eq!(inner.state_calls, 1);
                assert_eq!(inner.poll_calls, 0);
                assert_eq!(inner.cancels, 1);
            }
            engine
                .retry_at_epoch_secs
                .remove(&SourceKind::DesktopActivity);

            // 4. Inactive -> Active (live) -> 2 state() calls (before + after start_source), poll_events runs.
            handles.desktop_activity.make_live();
            handles.desktop_activity.set_state(SourceState::Inactive);
            reset_counts();
            engine.pump_desktop_activity();
            {
                let inner = handles.desktop_activity.inner.lock().unwrap();
                assert_eq!(inner.state_calls, 2);
                assert_eq!(inner.poll_calls, 1);
            }

            // 5. Inactive -> still Inactive (not live) -> 2 state() calls, source_unavailable runs.
            handles.desktop_activity.inner.lock().unwrap().live = false;
            handles.desktop_activity.set_state(SourceState::Inactive);
            reset_counts();
            engine.pump_desktop_activity();
            {
                let inner = handles.desktop_activity.inner.lock().unwrap();
                assert_eq!(inner.state_calls, 2);
                assert_eq!(inner.poll_calls, 0);
                assert_eq!(inner.cancels, 1);
            }
        }
    }
}
