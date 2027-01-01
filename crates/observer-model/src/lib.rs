// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Shared vocabulary for the solstone Windows observer.
//!
//! This is the **pure tier**: no platform dependency, no `unsafe`. Everything a
//! source produces or the shell renders is named here once, so there is exactly
//! one definition of "observing", one set of source states, one health payload.
//!
//! The shell is a pure renderer that subscribes to [`HealthDump`]; it never
//! mints status. `app_state` is *computed* by the reducer (see `observer-state`)
//! and `SourceState` is *reported* by the sources — neither is settable by the
//! UI. That is what makes "status earned, never asserted" an architectural fact.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use strum::{EnumIter, IntoStaticStr};

pub mod about;
pub mod desktop_activity;
pub mod import_id;
pub mod journal_link;
pub mod journal_target;
pub mod launch;
pub mod notice;
pub mod scheme;
pub mod setup;
pub mod transfer_activity;
pub mod tray_status;

pub use desktop_activity::{
    normalize_url, ActivityState, AvailabilityCapability, AvailabilityStatus,
    DesktopActivityProbeEvent, DesktopActivityRow, DesktopActivitySource,
    DesktopActivityUrlRequest, DesktopActivityUrlResult,
};
pub use import_id::{
    connected_pill_state, import_item_journal_path, is_valid_import_id, ConnectedPillState,
};
pub use journal_link::{JournalLink, LinkInput, LinkPresenter};
pub use launch::{is_native_messaging_launch, launch_should_surface, FROM_AUTOSTART_ARG};
pub use notice::{Notice, Problem, TransitionNotifier};
pub use scheme::{
    extract_first_quoted_token, scheme_launch_decision, scheme_open_command,
    scheme_uninstall_should_remove, SchemeLaunchDecision,
};
pub use setup::{
    atomic_write_setup, evaluate_login_decision, load_or_classify, read_setup_read_only, CopyClass,
    FailedSourceWrite, HandoffOverlay, LoadOutcome, LoginDecision, RegistryReadState,
    SetupAuthority, SetupConfig, SetupSnapshot, WizardStep, CURRENT_SETUP_VERSION, SETUP_FILE_NAME,
};
pub use transfer_activity::{
    delivery_confirmed, SyncLingerPresenter, TransferActivityWindow, TransferGuard, SYNC_LINGER_MS,
    TRANSFER_ACTIVITY_WINDOW,
};
pub use tray_status::{
    apply_frame_journal, attention_source, classify_tray, menu_status_line, no_journal_yet,
    owner_fault_detail, pause_enabled, paused_menu_status, permission_blocked, restart_enabled,
    resume_enabled, source_owner_name, PausedMenuStatus, TrayVisual,
};

/// Process-monotonic microsecond clock for timestamping capture chunks.
pub fn monotonic_us() -> u64 {
    static ORIGIN: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let origin = ORIGIN.get_or_init(std::time::Instant::now);
    std::time::Instant::now()
        .duration_since(*origin)
        .as_micros() as u64
}

/// Final screen media filename inside a sealed segment.
pub const SCREEN_FILE_NAME: &str = "display_1_screen.mp4";

/// Final combined-audio filename inside a sealed segment.
pub const AUDIO_FILE_NAME: &str = "audio.flac";

/// Prefix added to fault details when a source lifecycle breaker is open.
pub const BREAKER_OPEN_MARKER: &str = "[breaker-open] ";

/// Sealed-dir sidecar holding the honest captured-media duration (whole seconds,
/// ASCII decimal) for the segment-key LEN suffix.
///
/// Excluded from upload, mirroring the .uploaded marker.
pub const LEN_FILE_NAME: &str = ".len";

/// Sealed-dir sidecar naming the sound `audio.flac` holds, as a JSON array of
/// `"microphone"` and `"computer"` (the system's own sound), written when the
/// seal combines the per-source audio and those sources are about to go.
///
/// Excluded from upload; the uploader sends it as the envelope's `audio_sources`.
pub const AUDIO_SOURCES_FILE_NAME: &str = ".audio_sources";

/// The observer's top-level phase. **Computed** from real source state by the
/// reducer in `observer-state` — never set directly by the UI or any command.
///
/// `Observing` exists only as a derived conclusion: it is reachable when the
/// engine is running and the required sources are `Active`. There is no setter.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, EnumIter, IntoStaticStr,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum AppPhase {
    /// Tray-resident, nothing running.
    Idle,
    /// Engine starting; sources not yet all active.
    Starting,
    /// Computed-true: engine running and required sources active.
    Observing,
    /// Operator-requested pause.
    Paused,
    /// A required source faulted; the observer cannot honestly claim observing.
    Error,
}

/// Which capture source a [`SourceState`] describes.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    EnumIter,
    IntoStaticStr,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum SourceKind {
    /// Windows.Graphics.Capture screen source.
    Screen,
    /// WASAPI render-loopback system audio.
    SystemAudio,
    /// WASAPI eCapture microphone.
    Mic,
    /// Desktop activity (foreground window, idle, page address).
    DesktopActivity,
}

/// Why a pause is in effect.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, EnumIter, IntoStaticStr,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum PauseReason {
    /// The operator paused from the tray or Settings.
    Operator,
    /// The interactive session locked.
    SessionLocked,
    /// The machine is entering sleep / standby.
    SystemSuspending,
}

/// A coarse, owner-meaningful classification of a source fault. The detailed
/// string lives alongside in [`SourceState::Faulted`].
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, EnumIter, IntoStaticStr,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum ErrorReason {
    /// The OS endpoint or capture handle went away (device unplugged, session change).
    EndpointLost,
    /// Access to the device was denied.
    AccessDenied,
    /// The exclusion policy file could not be read or validated.
    PolicyUnavailable,
    /// The writer could not persist a segment.
    WriteFailed,
    /// An unclassified platform error.
    Unknown,
}

/// The honest, reported state of a single source. This is what a source tells
/// the engine; the engine never overrides it upward.
///
/// `NoInputDevice` is a **first-class** variant, not an error: a machine with no
/// microphone is a normal, supported configuration. The owner sees "no
/// microphone input device", never a fake "mic active" or a scary fault.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum SourceState {
    /// Producing frames/samples right now.
    Active,
    /// Present but not currently producing (e.g. paused, or silent system audio).
    Inactive,
    /// No input device of this kind exists on the machine. First-class, honest.
    NoInputDevice,
    /// The source faulted; carries a coarse reason and a detail string.
    Faulted { reason: ErrorReason, detail: String },
}

/// PCM format of one audio source, captured at WASAPI client-open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioFormat {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub bits_per_sample: u16,
    pub is_float: bool,
}

/// A reported source plus which kind it is and the device label, if any.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceReport {
    pub kind: SourceKind,
    #[serde(flatten)]
    pub state: SourceState,
    /// Human-readable device name, when one is known.
    pub device: Option<String>,
}

/// Owned bytes emitted by a source into the capture engine.
///
/// `seq` is a per-source monotonic index used for diagnostics and no-loss tests.
/// `data` is owned so platform capture threads can copy out non-sendable or
/// short-lived buffers before crossing the pure sink seam.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureChunk {
    pub source: SourceKind,
    pub seq: u64,
    pub data: Vec<u8>,
    pub format: Option<AudioFormat>,
    pub at_us: Option<u64>,
}

/// CPU pixel format for screen frames crossing the pure capture seam.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenPixelFormat {
    Rgba8,
    Bgra8,
}

/// Owned screen frame emitted by the WGC source and consumed by the encoder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenFrame {
    pub seq: u64,
    /// Boot-relative SystemRelativeTime (QueryPerformanceCounter-derived), 100ns ticks.
    pub arrival_100ns: i64,
    pub width: u32,
    pub height: u32,
    pub pixel_format: ScreenPixelFormat,
    pub pixels: Arc<[u8]>,
}

/// Ephemeral preview state held inside the engine, off HealthDump.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PreviewSnapshot {
    pub consumer_generation: u64,
    pub mic_level: Option<f32>,
    pub system_audio_level: Option<f32>,
    pub screen_frame: Option<ScreenPreviewFrame>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenPreviewFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Crop a screen frame down to even dimensions for NV12 consumers.
pub fn normalize_even(frame: &ScreenFrame) -> ScreenFrame {
    let even_w = frame.width & !1;
    let even_h = frame.height & !1;
    if even_w == frame.width && even_h == frame.height {
        return frame.clone();
    }

    let Some(expected) = (frame.width as usize)
        .checked_mul(frame.height as usize)
        .and_then(|pixels| pixels.checked_mul(4))
    else {
        return frame.clone();
    };
    if frame.pixels.len() != expected {
        return frame.clone();
    }

    let src_stride = frame.width as usize * 4;
    let new_w = even_w as usize;
    let new_h = even_h as usize;
    let row_bytes = new_w * 4;
    let mut out = Vec::with_capacity(new_h * row_bytes);
    for y in 0..new_h {
        let start = y * src_stride;
        out.extend_from_slice(&frame.pixels[start..start + row_bytes]);
    }

    ScreenFrame {
        seq: frame.seq,
        arrival_100ns: frame.arrival_100ns,
        width: even_w,
        height: even_h,
        pixel_format: frame.pixel_format,
        pixels: Arc::from(out),
    }
}

/// Coarse encoder failure category. The engine maps all variants to
/// [`ErrorReason::WriteFailed`] when surfacing a source fault.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EncoderErrorKind {
    OpenFailed,
    EncodeFailed,
    FinalizeFailed,
    InvalidFrameDimensions,
    DeviceLost,
    Unavailable,
    WorkerStopped,
}

/// Error returned by the screen encoder seam.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncoderError {
    pub kind: EncoderErrorKind,
    pub detail: String,
}

impl EncoderError {
    pub fn new(kind: EncoderErrorKind, detail: impl Into<String>) -> Self {
        Self {
            kind,
            detail: detail.into(),
        }
    }
}

impl core::fmt::Display for EncoderError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{:?}: {}", self.kind, self.detail)
    }
}

impl std::error::Error for EncoderError {}

/// Honest screen encoder accounting folded into health.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct EncoderHealth {
    pub frames_consumed: u64,
    pub frames_dropped: u64,
    pub samples_written: u64,
    /// Samples whose time was clamped to stay monotonic / >= 0.
    ///
    /// Systematic clamping surfaces here.
    pub clamp_events: u64,
    pub last_error: Option<String>,
}

/// Capture-exclusion accounting folded into health so exclusion activity is
/// **never silent**: the owner can see that excluded surfaces are being kept out
/// of segments (regions redacted) and that uncertain frames are being dropped
/// whole rather than risk a leak. Reported by the screen source that enforces
/// exclusions; `None` in [`HealthDump`] when no exclusion-aware source is running.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ExclusionHealth {
    /// Whether any exclusion rule is currently configured.
    pub rules_active: bool,
    /// Frames that had one or more regions blacked out before encoding.
    pub frames_redacted: u64,
    /// Frames dropped whole because an excluded surface could not be safely
    /// redacted (unknown geometry, an unreadable window, or enumeration failure).
    pub frames_dropped: u64,
}

/// Inspectable H.264 encoder defaults used to configure Media Foundation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EncoderConfig {
    pub width: u32,
    pub height: u32,
    pub bitrate: u32,
    pub quality_vbr: bool,
    pub quality: u32,
    pub frame_rate_num: u32,
    pub frame_rate_den: u32,
    pub pixel_aspect_num: u32,
    pub pixel_aspect_den: u32,
    pub progressive: bool,
    pub h264_high_profile: bool,
    pub gop_size: u32,
    pub enable_hardware_transforms: bool,
    pub use_only_hardware_transforms: bool,
    pub use_d3d_manager: bool,
    pub disable_throttling: bool,
}

impl EncoderConfig {
    pub fn for_frame_size(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            bitrate: 1_000_000,
            quality_vbr: true,
            quality: 60,
            frame_rate_num: 1,
            frame_rate_den: 1,
            pixel_aspect_num: 1,
            pixel_aspect_den: 1,
            progressive: true,
            h264_high_profile: true,
            gop_size: 90,
            enable_hardware_transforms: true,
            use_only_hardware_transforms: false,
            use_d3d_manager: false,
            disable_throttling: true,
        }
    }
}

/// Identifies one rotation segment: which capture session and which clock-aligned
/// boundary index within it. The math that produces these lives in
/// `observer-segment`; this is just the key shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SegmentKey {
    /// Unix epoch seconds of the segment's aligned start boundary.
    pub boundary_epoch_secs: u64,
    /// Monotonic index of the segment within the running session.
    pub index: u64,
}

/// The observer's pairing phase with its journal. Like [`AppPhase`], this is a
/// *reported* fact — `Paired` is only ever set after a real pairing handshake
/// and credential persistence succeed, never asserted optimistically.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    Default,
    Serialize,
    Deserialize,
    EnumIter,
    IntoStaticStr,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum PairingPhase {
    /// No pairing credential on disk.
    #[default]
    NotPaired,
    /// A pairing handshake is in progress.
    Pairing,
    /// Handshake succeeded, awaiting owner confirmation of the journal mark.
    AwaitingConfirmation,
    /// Paired with a credential: the observer can upload to the journal.
    Paired,
    /// The last pairing attempt failed; carries a detail in [`PairingState`].
    Failed,
}

pub const MARK_REJECTED_DETAIL: &str = "mark_rejected";
pub const PAIRING_CANCELLED_DETAIL: &str = "pairing_cancelled";
pub const SAME_COMPUTER_UNVERIFIED_DETAIL: &str = "same_computer_unverified";

/// How `--open-journal` / tray Open Journal should route based on honest pairing state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JournalOpenChoice {
    Settings,
    Bridge,
}

pub fn journal_open_choice(pairing: &PairingState) -> JournalOpenChoice {
    match pairing.phase {
        PairingPhase::AwaitingConfirmation => JournalOpenChoice::Settings,
        // The journal refuses this PC. Its window would only close again.
        PairingPhase::Failed if pairing.detail.as_deref() == Some("journal_refused") => {
            JournalOpenChoice::Settings
        }
        _ => JournalOpenChoice::Bridge,
    }
}

/// Render-readiness of one of our webview views. `Rendered` is *earned*: only our
/// own frontend writes it, and only after it has stamped its contract window
/// root. Surfaced on `/healthz` as the value type of `HealthDump::views`. Tokens
/// for this enum flow into the contract via `enum_tokens::<ViewRenderState>()`.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, EnumIter, IntoStaticStr,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum ViewRenderState {
    /// Our frontend has not (yet) reported a painted contract root. Represented on
    /// the live map by absence as well; both mean "not proven rendered".
    Pending,
    /// Our frontend painted its contract window root and called the beacon back.
    Rendered,
}

/// Where the screenshots source stands, for `--dump-state` / `/healthz`. Only
/// the word: no counts, no folder. Tokens flow into the contract via
/// `enum_tokens::<ScreenshotsState>()`.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, EnumIter, IntoStaticStr,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum ScreenshotsState {
    /// Never turned on, with a folder to read: ready to set up.
    NotSetUp,
    /// Turned off after it was on.
    Off,
    /// No Screenshots folder resolves and none was chosen.
    NoFolder,
    /// The folder was there and is gone.
    FolderMissing,
    /// The folder is present but could not be read across repeated checks.
    FolderUnreadable,
    /// On, and waiting for the owner to choose how far back.
    Choosing,
    /// On, and what the owner chose from before is still going in.
    BringingIn,
    On,
    /// On, under the computer's pause.
    Paused,
}

/// The two on-demand webview views. Single source of truth for the `--open-view`
/// startup arg's valid set, the `HealthDump::views` map keys, and the labels of
/// the Tauri webview windows. `ALL` drives `label`/`parse`/`valid_list` so the
/// valid set never drifts into two lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Settings,
    About,
}

impl View {
    /// Every view, in declaration order — the one place the set is enumerated.
    pub const ALL: [View; 2] = [View::Settings, View::About];

    /// The canonical lowercase label: the webview window label, the `--open-view`
    /// value, and the `HealthDump::views` key.
    pub fn label(self) -> &'static str {
        match self {
            View::Settings => "settings",
            View::About => "about",
        }
    }

    /// Parse a view name (an `--open-view` value or a window label). `None` for an
    /// unknown name — callers surface that, never panic.
    pub fn parse(input: &str) -> Option<View> {
        View::ALL.into_iter().find(|view| view.label() == input)
    }

    /// Comma-joined valid names for a user-facing "valid: ..." hint.
    pub fn valid_list() -> String {
        View::ALL
            .iter()
            .map(|view| view.label())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// The honest pairing state surfaced in the health dump.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PairingState {
    pub phase: PairingPhase,
    /// The paired journal's human label, when known.
    pub journal_label: Option<String>,
    /// A failure detail when `phase` is `Failed` or `NotPaired`.
    pub detail: Option<String>,
    /// The paired journal's own visual mark, earned at pairing success and on
    /// every reconnect — the same primitive the unknown-journal comparison
    /// uses for "your journal". `None` until computed, like `journal_label`.
    #[serde(default)]
    pub mark: Option<MarkRenderSpec>,
    /// Digest identifying the bound credential for confirmation matching.
    #[serde(default)]
    pub binding: String,
    #[serde(default)]
    pub finish_connecting: bool,
    #[serde(default)]
    pub setup_browser_ready: bool,
}

/// The honest upload/sync state surfaced in the health dump. Counts are earned
/// from real ingest outcomes — a segment counts as `uploaded` only after the
/// journal proves it holds the submitted files, never on optimistic send.
pub const RECENT_ERROR_COUNT_MAX: u8 = 99;
pub const LAST_ERROR_REASON_MAX_LEN: usize = 200;

/// The observed transport path used by an upload request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransportPath {
    Direct,
    Relay,
}

impl TransportPath {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Direct => "direct",
            Self::Relay => "relay",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct UploadStatus {
    /// Sealed segments on disk not yet confirmed uploaded.
    pub pending_segments: u64,
    /// Segments confirmed landed in the journal this session.
    pub uploaded_segments: u64,
    /// Segments whose upload last failed (will be retried with backoff).
    pub failed_segments: u64,
    /// The number of quarantine directories on disk that hold media, counted at the start of a sync tick.
    #[serde(default)]
    pub quarantined_segments: u64,
    /// Sealed segments held back on refusal pacing (excluded from waiting counts).
    #[serde(default)]
    pub refused_segments: u64,
    /// Canonical deduped primary source IDs ("screen", "audio") for pending sealed segments.
    #[serde(default)]
    pub waiting_primary_sources: Vec<String>,
    /// Invalid upload receipts encountered.
    #[serde(default)]
    pub invalid_receipts: u64,
    /// Segments reported as removed by the journal (HTTP 500 segment_removed).
    #[serde(default)]
    pub segment_removed_segments: u64,
    /// Segments omitted or unproven by listing reconciliation.
    #[serde(default)]
    pub listing_unproven_segments: u64,
    /// Refusals encountered on listing requests.
    #[serde(default)]
    pub listing_refusals: u64,
    /// Segments on unknown track kept after non-proving answer.
    #[serde(default)]
    pub unknown_kept_segments: u64,
    /// The last segment confirmed landed (`HHMMSS_LEN`), as this device named it.
    pub last_uploaded_segment: Option<String>,
    /// The segment key the journal reported for that same upload.
    ///
    /// Normally equal to [`Self::last_uploaded_segment`]; it differs when the
    /// journal remapped a duplicate or a DST-fold collision to another key. It is
    /// recorded rather than discarded so a caller can tell which identity actually
    /// holds the bytes.
    #[serde(default)]
    pub last_uploaded_server_segment: Option<String>,
    /// The last upload error detail, when one occurred.
    pub last_error: Option<String>,
    /// Epoch milliseconds of the journal's last answer to this device: an
    /// upload, a listing or a status check it responded to. A tick with
    /// nothing to send leaves it alone.
    pub last_successful_sync: Option<u64>,
    /// Consecutive failed sync ticks, bounded for journal diagnostics.
    pub recent_error_count: u8,
    /// Sanitized, single-line sync error code for journal diagnostics.
    pub last_error_reason: Option<String>,
    /// Duration in milliseconds of the last confirmed upload.
    pub last_upload_duration_ms: Option<u64>,
    /// Total bytes in the last confirmed upload.
    pub last_upload_bytes: Option<u64>,
    /// Observed transport path for the last confirmed upload.
    pub last_upload_path: Option<TransportPath>,
    /// Dial attempts taken by the winning leg of the last confirmed upload.
    pub last_upload_dial_attempts: Option<u32>,
}

impl UploadStatus {
    pub fn record_failure(&mut self, reason_code: &str) {
        self.recent_error_count = self
            .recent_error_count
            .saturating_add(1)
            .min(RECENT_ERROR_COUNT_MAX);
        self.last_error_reason = Some(bounded_single_line(reason_code, LAST_ERROR_REASON_MAX_LEN));
    }

    pub fn record_success(&mut self) {
        self.recent_error_count = 0;
        self.last_error_reason = None;
    }

    /// The journal answered this device at `now_ms`.
    pub fn record_answer(&mut self, now_ms: u64) {
        self.last_successful_sync = Some(now_ms);
    }
}

fn bounded_single_line(input: &str, max_chars: usize) -> String {
    input
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(max_chars)
        .collect()
}

/// One chip's tint, as both a locked palette name and its hex value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarkColor {
    pub name: String,
    pub hex: String,
}

/// One chip: a glyph, its tint, and its rotation in degrees (`0` or `45`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarkIconSpec {
    pub name: String,
    pub svg: String,
    pub color: MarkColor,
    pub rot: u16,
}

/// The wire shape a client validates and paints: two chips and two words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarkRenderSpec {
    pub icon1: MarkIconSpec,
    pub icon2: MarkIconSpec,
    pub words: [String; 2],
}

/// A peer that answered where the paired journal was expected but was not it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnknownJournalSighting {
    pub address: Option<String>,
    pub expected_mark: MarkRenderSpec,
    pub responding_mark: Option<MarkRenderSpec>,
}

/// The sync layer's snapshot (pairing + upload), folded into [`HealthDump`] by
/// the engine. `Default` is the honest not-paired, nothing-uploaded state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncSnapshot {
    #[serde(default)]
    pub imports_waiting: u64,
    #[serde(default)]
    pub imports_need_owner: bool,
    #[serde(default)]
    pub imports_ready_to_review: u64,
    /// Native tray only. Home reads the import document directly.
    #[serde(skip)]
    pub imports_held_for_journal: bool,
    /// The current journal has accepted a recorded memory or an imported item
    /// from this PC. Until it has, nothing says it holds everything.
    #[serde(default)]
    pub delivery_confirmed: bool,
    pub pairing: PairingState,
    pub upload: UploadStatus,
    #[serde(default)]
    pub journal_version: Option<String>,
    #[serde(default)]
    pub journal_version_fresh: bool,
    /// Frozen localized journal line used by About.
    #[serde(default = "about::localized_unknown_journal_line")]
    pub journal_display_line: String,
    /// Base journal line for the native protocol, without freshness suffixes.
    #[serde(default = "about::unknown_journal_line")]
    pub journal_base_line: String,
    /// Local acceptance time for the journal version, not the About resource.
    #[serde(default)]
    pub journal_seen_at_epoch_secs: Option<u64>,
    /// Cached local Windows app line. The capture health poll carries this value
    /// forward; it does not resample platform facts.
    #[serde(default)]
    pub about_app_line: String,
    /// Exact two-line About block used by the UI, clipboard, and report form.
    #[serde(default)]
    pub about_block: String,
    #[serde(default)]
    pub unknown_journals: Vec<UnknownJournalSighting>,
    /// The journal connection as the app presents it, written by the app from
    /// [`LinkPresenter`]. `None` unless taking things in while paired.
    #[serde(default)]
    pub journal_link: Option<JournalLink>,
    /// Sealed queued items waiting across non-segment sources (browsers, Obsidian,
    /// screenshots, folders + folder photos, Takeout Photos, glow).
    #[serde(default)]
    pub other_waiting: u64,
    /// A source keeps something the waiting counts leave out, because it can't be
    /// sent yet. Nothing may say everything is in while this holds.
    #[serde(default)]
    pub holds_uncounted: bool,
    /// A source holds a refused or failed-for-good item that stays on this PC.
    #[serde(default)]
    pub has_refused: bool,
    /// Canonical deduped source IDs currently holding sealed queued items waiting to sync.
    #[serde(default)]
    pub waiting_sources: Vec<String>,
    /// True only while bytes are actively transferring or inside the 15s rolling transfer window.
    #[serde(default)]
    pub actively_transferring: bool,
    /// True during the 1.5s post-drain linger after an active transfer drains waiting to zero.
    #[serde(default)]
    pub syncing_lingers: bool,
}

impl SyncSnapshot {
    /// Total sealed items genuinely queued to sync across segments, imports, and other sources.
    pub fn total_waiting(&self) -> u64 {
        self.upload
            .pending_segments
            .saturating_add(self.imports_waiting)
            .saturating_add(self.other_waiting)
    }
}

impl Default for SyncSnapshot {
    fn default() -> Self {
        let unknown = about::unknown_journal_line();
        Self {
            imports_waiting: 0,
            imports_need_owner: false,
            imports_ready_to_review: 0,
            imports_held_for_journal: false,
            delivery_confirmed: false,
            pairing: PairingState::default(),
            upload: UploadStatus::default(),
            journal_version: None,
            journal_version_fresh: false,
            journal_display_line: about::localized_unknown_journal_line(),
            journal_base_line: unknown.clone(),
            journal_seen_at_epoch_secs: None,
            about_app_line: String::new(),
            about_block: unknown,
            unknown_journals: Vec::new(),
            journal_link: None,
            other_waiting: 0,
            holds_uncounted: false,
            has_refused: false,
            waiting_sources: Vec::new(),
            actively_transferring: false,
            syncing_lingers: false,
        }
    }
}

/// The honest pause detail surfaced in the health dump while the observer is
/// paused. Like every other field here it is *earned*, never asserted: it is
/// present only when the reducer is actually in [`AppPhase::Paused`].
///
/// `seconds_remaining` counts down to an automatic resume for a duration-bounded
/// operator pause (15m / 30m / 1h); it is `None` for an indefinite pause — the
/// operator's "until I resume", or a system lock/suspend pause that ends on its
/// own OS event rather than a timer. `away` is true whenever a system lock or
/// suspend pause is simultaneously active, even alongside an operator pause.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PauseSnapshot {
    pub reason: PauseReason,
    pub seconds_remaining: Option<u64>,
    #[serde(default)]
    pub away: bool,
}

/// App-owned loopback listener faults. The engine never computes these; refresh
/// carries them forward like `pump_degraded`. A clear field means that listener
/// has not reported a bind or terminal serve failure. This is not an app phase
/// and not a source fault.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ListenerFaults {
    #[serde(default)]
    pub health: Option<String>,
    #[serde(default)]
    pub control: Option<String>,
}

/// Storage persistence fault surfaced separately from capture-source state.

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageHealth {
    pub detail: String,
}

/// The single honest-state payload, defined once and serialized identically
/// three ways: the `--dump-state` CLI JSON, the localhost `/healthz` body, and
/// the `health://changed` event the shell subscribes to. There is no second
/// representation of "observing" anywhere that could drift.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthDump {
    pub app_state: AppPhase,
    pub sources: Vec<SourceReport>,
    /// Effective capture frame rate, when observing.
    pub frame_rate: Option<u32>,
    /// Absolute path to the active segment directory, when one is open.
    pub segment_dir: Option<String>,
    /// Seconds until the next rotation boundary, when observing.
    pub segment_seconds_remaining: Option<u64>,
    /// Whether the engine has finished construction/recovery and is ready.
    pub engine_ready: bool,
    /// The observer build version.
    pub version: String,
    /// Pairing + upload state from the Wave-2 sync layer. Defaults to the
    /// not-paired/idle snapshot when sync is not running.
    #[serde(default)]
    pub sync: SyncSnapshot,
    /// Screen encoder accounting, present while the engine is running.
    #[serde(default)]
    pub screen_encoder: Option<EncoderHealth>,
    /// Capture-exclusion accounting, present when the screen source enforces it.
    #[serde(default)]
    pub exclusions: Option<ExclusionHealth>,
    /// Storage fault detail, present while segment persistence is unhealthy.
    #[serde(default)]
    pub storage: Option<StorageHealth>,
    /// Honest pause detail (reason + countdown to auto-resume), present only
    /// while the observer is paused. `None` in every non-paused phase.
    #[serde(default)]
    pub pause: Option<PauseSnapshot>,
    /// App-owned per-view render-readiness beacon (label -> render-state). The
    /// engine never computes this; it only carries it forward across its wholesale
    /// dump replace. Meaningful only on the live `/healthz`. Empty until a view
    /// proves it painted.
    #[serde(default)]
    pub views: BTreeMap<String, ViewRenderState>,
    /// App-owned platform notification pump setup flag. The engine never computes
    /// this; it carries the value forward like `views` after the pump thread
    /// writes it once.
    #[serde(default)]
    pub pump_degraded: bool,
    /// App-owned loopback listener faults. Carried forward like `pump_degraded`.
    #[serde(default)]
    pub listener_faults: ListenerFaults,
    /// Durable setup and source preferences snapshot.
    #[serde(default)]
    pub setup: SetupSnapshot,
    /// The current pause choice applies in memory but could not be saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pause_save_error: Option<String>,
    /// The screenshots source's state word. App-owned, carried forward like
    /// `views`; absent until the source reports.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screenshots_state: Option<ScreenshotsState>,
}

/// True when `next` differs from `previous` in a way the Settings/About UI
/// renders, so the shell should re-emit `health://changed`. Fail-safe: the
/// ignore-list below is CLOSED — only these six volatile leaves are masked;
/// any other difference (including a field a future arc adds) forces an emit,
/// so the predicate can never swallow a real discrete state change.
///
/// Ignored because they advance ~every 1 s tick during steady observing and are
/// not displayed: `frame_rate`, `segment_seconds_remaining`,
/// `pause.seconds_remaining` (the bounded-pause countdown, advanced UI-side off
/// the 1 s timer instead), and the `screen_encoder` counters
/// `frames_consumed` / `frames_dropped` / `samples_written` / `clamp_events`. The
/// `pause`/`screen_encoder` PRESENCE and `pause.reason` /
/// `screen_encoder.last_error` stay meaningful.
pub fn should_emit(previous: &HealthDump, next: &HealthDump) -> bool {
    canonicalize_for_emit(previous) != canonicalize_for_emit(next)
}

/// Clone `dump` with only the emit-ignored leaves masked to a fixed constant.
/// Everything else is left intact so the derived `PartialEq` compares it.
fn canonicalize_for_emit(dump: &HealthDump) -> HealthDump {
    let mut d = dump.clone();
    d.frame_rate = None;
    d.segment_seconds_remaining = None;
    if let Some(pause) = d.pause.as_mut() {
        pause.seconds_remaining = None;
    }
    if let Some(encoder) = d.screen_encoder.as_mut() {
        encoder.frames_consumed = 0;
        encoder.frames_dropped = 0;
        encoder.samples_written = 0;
        encoder.clamp_events = 0;
    }
    d
}

// ── Source traits ────────────────────────────────────────────────────────────
// The pure tier defines the *seams*; the platform tier (capture-wgc /
// capture-wasapi) implements them, and `capture-engine` is injected the
// concrete `dyn` impls. So the engine is host-testable with fakes on Linux.

/// Synchronous, non-blocking sink that sources emit owned chunks into.
///
/// The channel-backed implementation lives in `capture-engine`, keeping async
/// runtime types out of the pure tier.
pub trait CaptureSink: Send + Sync {
    /// A synchronous producer calls this before admitting input from a new device
    /// stream. Queued input from its previous stream must not become fresh again.
    fn begin_stream(&self) {}
    fn emit(&self, chunk: CaptureChunk);
    fn emit_screen_frame(&self, frame: ScreenFrame);
    /// The frame was not taken in. The open screen interval ends without that gap.
    fn note_screen_held(&self) {}
}

/// Injected wall-clock seam used by the engine's rotation logic.
///
/// The real implementation lives in `capture-engine`; tests use a deterministic
/// fake clock.
pub trait Clock: Send + Sync {
    fn now_epoch_secs(&self) -> u64;
    fn now_epoch_us(&self) -> u64 {
        self.now_epoch_secs().saturating_mul(1_000_000)
    }
    fn now_monotonic_us(&self) -> u64;
}

/// Offset and optional IANA id from one [`LocalOffset`] lookup.
///
/// `day` / `segment` are derived from `utc_offset_seconds` only. `tz` is the
/// IANA id of that same zone when the platform accepted a real mapping. A later
/// upload calls the provider again; this is not a zone saved at capture time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalZone {
    /// Signed local-minus-UTC offset in seconds, east-positive, for the instant
    /// that was looked up.
    pub utc_offset_seconds: i64,
    /// IANA id of that same zone. `None` when no real mapping was accepted.
    pub tz: Option<String>,
}

/// Device-local zone seam. The Windows impl lives in `platform-win`
/// (windows-rs quarantine); off-Windows it is an honest error, never UTC.
pub trait LocalOffset: Send + Sync + std::fmt::Debug {
    /// Zone facts for `epoch_secs` from one lookup.
    fn local_zone(&self, epoch_secs: u64) -> Result<LocalZone, LocalOffsetError>;
}

/// Return `mapped` when it is an IANA time zone id this client will send.
///
/// Accepts `Area/Location` ids (`America/Denver`, `Asia/Tokyo`, `Asia/Kolkata`)
/// and the literal `UTC`. Omits empty strings, Windows zone names
/// (`Mountain Standard Time`), and abbreviations (`MST`).
pub fn accept_iana_tz(mapped: &str) -> Option<&str> {
    if mapped == "UTC" {
        return Some(mapped);
    }
    let mut parts = mapped.split('/');
    let (Some(area), Some(location)) = (parts.next(), parts.next()) else {
        return None;
    };
    if !is_iana_area(area) || !is_iana_component(location) {
        return None;
    }
    if parts.all(is_iana_component) {
        Some(mapped)
    } else {
        None
    }
}

fn is_iana_area(part: &str) -> bool {
    !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_alphabetic())
}

fn is_iana_component(part: &str) -> bool {
    !part.is_empty()
        && part
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'+' | b'-'))
}

/// Why a local-offset lookup failed. Payload-free so no host-specific string
/// (timezone-db path, etc.) can leak into a log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalOffsetError {
    /// The platform local-time lookup call failed.
    Lookup,
    /// No local-offset source on this platform (off-Windows stub).
    Unsupported,
}

/// A screen capture source (implemented by `capture-wgc` on the build box).
pub trait ScreenSource: Send {
    /// Begin producing screen frames into `sink`.
    fn start(&mut self, sink: Arc<dyn CaptureSink>) -> Result<(), SourceError>;
    /// Stop producing.
    fn stop(&mut self);
    /// The current honestly-reported state.
    fn state(&self) -> SourceState;
    /// Re-acquire the screen source after a display topology or resolution change.
    fn on_display_changed(&mut self);
    /// Capture-exclusion accounting, when this source enforces exclusions.
    /// Default `None` for sources that don't (test fakes, the off-Windows stub).
    fn exclusion_health(&self) -> Option<ExclusionHealth> {
        None
    }
}

/// Screen encoder driven by the engine at the segment lifecycle boundary.
pub trait ScreenEncoder: Send {
    fn open(&mut self, dir: &str, width: u32, height: u32) -> Result<(), EncoderError>;
    fn encode_frame(&mut self, frame: &ScreenFrame) -> Result<(), EncoderError>;
    fn finalize(&mut self) -> Result<(), EncoderError>;
    fn frames_consumed(&self) -> u64;
    fn samples_written(&self) -> u64;
    /// The last video sample's end offset in seconds for the just-finalized
    /// segment, or None if the segment produced no video. Feeds the honest LEN
    /// only when audio is absent.
    fn video_end_secs(&self) -> Option<f64>;
    fn last_error(&self) -> Option<String>;
    fn clear_error(&mut self) {}
    fn health(&self) -> EncoderHealth;
}

/// A system-audio (render loopback) source (implemented by `capture-wasapi`).
pub trait SystemAudioSource: Send {
    /// Begin producing PCM chunks into `sink`.
    fn start(&mut self, sink: Arc<dyn CaptureSink>) -> Result<(), SourceError>;
    fn stop(&mut self);
    fn state(&self) -> SourceState;
}

/// A microphone (eCapture) source (implemented by `capture-wasapi`). Owns the
/// [`SourceState::NoInputDevice`] determination when no mic endpoint exists.
pub trait MicSource: Send {
    /// Begin producing PCM chunks into `sink`, or report `NoInputDevice`.
    fn start(&mut self, sink: Arc<dyn CaptureSink>) -> Result<(), SourceError>;
    fn stop(&mut self);
    fn state(&self) -> SourceState;
}

/// Error returned by a source operation. Carries the same coarse reason the UI
/// would surface, so a fault round-trips into [`SourceState::Faulted`] without
/// reclassification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceError {
    pub reason: ErrorReason,
    pub detail: String,
}

impl SourceError {
    pub fn new(reason: ErrorReason, detail: impl Into<String>) -> Self {
        Self {
            reason,
            detail: detail.into(),
        }
    }
}

impl core::fmt::Display for SourceError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let reason: &'static str = self.reason.into();
        write!(f, "{reason}: {}", self.detail)
    }
}

impl std::error::Error for SourceError {}

// ── Presence classification ──────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presence {
    Absent,
    Present,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionMutexView {
    Exists,
    Missing,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppPopulation {
    Holder,
    Empty,
    Unavailable,
}

pub fn classify_presence(mutex: SessionMutexView, population: AppPopulation) -> Presence {
    if population == AppPopulation::Holder || mutex == SessionMutexView::Exists {
        Presence::Present
    } else if population == AppPopulation::Empty {
        Presence::Absent
    } else {
        Presence::Unknown
    }
}

// ── Control protocol & client ────────────────────────────────────────────────

pub const CONTROL_ACK: &[u8] = b"ok\n";

pub const SHARE_READY_VERB: &[u8] = b"share-ready\n";
pub const OPEN_JOURNAL_VERB: &[u8] = b"open-journal\n";
pub const OPEN_JOURNAL_LINK_VERB: &[u8] = b"open-journal-link\n";
pub const OPEN_SOCIAL_JOIN_VERB: &[u8] = b"open-social-join\n";
pub const SURFACE_ABOUT_VERB: &[u8] = b"surface-about\n";
pub const SURFACE_SETTINGS_VERB: &[u8] = b"surface-settings\n";
pub const PAIRING_PROMPT_VERB: &[u8] = b"pairing-prompt\n";
pub const RELOAD_SETUP_VERB: &[u8] = b"reload-setup\n";
/// `open-web-tile <tile id>\n`: open a tile the owner already added.
pub const OPEN_WEB_TILE_VERB_PREFIX: &[u8] = b"open-web-tile ";
/// `open-notice <id> <digest>\n`: the id and scope digest, never the pairing binding.
pub const OPEN_NOTICE_VERB_PREFIX: &[u8] = b"open-notice ";

/// The control message asking the running app to open one tile.
pub fn open_web_tile_verb(tile_id: &str) -> Option<Vec<u8>> {
    journal_target::is_tile_id(tile_id).then(|| {
        let mut verb = OPEN_WEB_TILE_VERB_PREFIX.to_vec();
        verb.extend_from_slice(tile_id.as_bytes());
        verb.push(b'\n');
        verb
    })
}

pub fn open_notice_verb(id: &str, digest: &str) -> Option<Vec<u8>> {
    journal_notices::parse_launch(&journal_notices::launch_uri(id, digest)).map(|_| {
        let mut verb = OPEN_NOTICE_VERB_PREFIX.to_vec();
        verb.extend_from_slice(id.as_bytes());
        verb.push(b' ');
        verb.extend_from_slice(digest.as_bytes());
        verb.push(b'\n');
        verb
    })
}

pub fn notice_from_verb(buf: &[u8]) -> Option<(&str, &str)> {
    let rest = buf
        .strip_prefix(OPEN_NOTICE_VERB_PREFIX)?
        .strip_suffix(b"\n")?;
    let rest = std::str::from_utf8(rest).ok()?;
    let (id, digest) = rest.split_once(' ')?;
    journal_notices::parse_launch(&journal_notices::launch_uri(id, digest))?;
    Some((id, digest))
}

fn web_tile_from_verb(buf: &[u8]) -> Option<&str> {
    let id = buf
        .strip_prefix(OPEN_WEB_TILE_VERB_PREFIX)?
        .strip_suffix(b"\n")?;
    std::str::from_utf8(id)
        .ok()
        .filter(|id| journal_target::is_tile_id(id))
}
pub const SETUP_HANDOFF_ARG: &str = "--setup-handoff";

pub trait ControlActions {
    fn share_ready(&self) {}
    fn open_settings(&self);
    fn open_about(&self);
    fn open_journal(&self, explicit_link: bool);
    fn open_social_join(&self) {
        self.open_journal(true);
    }
    fn reload_setup(&self);
    fn pairing_prompt(&self) {
        self.reload_setup();
    }
    fn open_web_tile(&self, _tile_id: &str) {}
    fn open_notice(&self, _id: &str, _digest: &str) {}
    fn setup_sequence_enabled(&self) -> bool {
        false
    }
}

pub fn dispatch_control<A: ControlActions>(buf: &[u8], actions: &A) -> bool {
    if buf == SHARE_READY_VERB {
        actions.share_ready();
        true
    } else if buf.starts_with(OPEN_SOCIAL_JOIN_VERB) {
        actions.open_social_join();
        true
    } else if buf.starts_with(OPEN_NOTICE_VERB_PREFIX) {
        match notice_from_verb(buf) {
            Some((id, digest)) => {
                actions.open_notice(id, digest);
                true
            }
            None => false,
        }
    } else if buf.starts_with(OPEN_WEB_TILE_VERB_PREFIX) {
        match web_tile_from_verb(buf) {
            Some(tile_id) => {
                actions.open_web_tile(tile_id);
                true
            }
            None => false,
        }
    } else if buf.starts_with(OPEN_JOURNAL_VERB) {
        actions.open_journal(false);
        true
    } else if buf.starts_with(OPEN_JOURNAL_LINK_VERB) {
        actions.open_journal(true);
        true
    } else if buf.starts_with(SURFACE_ABOUT_VERB) {
        actions.open_about();
        true
    } else if buf.starts_with(SURFACE_SETTINGS_VERB) {
        actions.open_settings();
        true
    } else if buf == PAIRING_PROMPT_VERB && actions.setup_sequence_enabled() {
        actions.pairing_prompt();
        true
    } else if buf.starts_with(RELOAD_SETUP_VERB) && actions.setup_sequence_enabled() {
        actions.reload_setup();
        true
    } else {
        false
    }
}

pub fn control_ack_after_dispatch<A: ControlActions>(
    buf: &[u8],
    actions: &A,
) -> Option<&'static [u8]> {
    if dispatch_control(buf, actions) {
        Some(CONTROL_ACK)
    } else {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlClientError {
    Connect,
    Timeout,
    Foreign,
    Io,
}

pub fn control_client_exit_code(acknowledged: bool) -> i32 {
    if acknowledged {
        0
    } else {
        1
    }
}

pub fn send_control_over<S: std::io::Read + std::io::Write>(
    mut stream: S,
    verb: &[u8],
) -> Result<(), ControlClientError> {
    stream.write_all(verb).map_err(|e| {
        if e.kind() == std::io::ErrorKind::TimedOut || e.kind() == std::io::ErrorKind::WouldBlock {
            ControlClientError::Timeout
        } else {
            ControlClientError::Io
        }
    })?;

    let mut response = Vec::new();
    let mut buf = [0u8; 16];
    loop {
        match stream.read(&mut buf) {
            Ok(0) => {
                if response == CONTROL_ACK {
                    return Ok(());
                } else {
                    return Err(ControlClientError::Foreign);
                }
            }
            Ok(n) => {
                response.extend_from_slice(&buf[..n]);
                if response == CONTROL_ACK {
                    return Ok(());
                }
                if !CONTROL_ACK.starts_with(&response) {
                    return Err(ControlClientError::Foreign);
                }
            }
            Err(e)
                if e.kind() == std::io::ErrorKind::TimedOut
                    || e.kind() == std::io::ErrorKind::WouldBlock =>
            {
                return Err(ControlClientError::Timeout);
            }
            Err(_) => return Err(ControlClientError::Io),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use strum::IntoEnumIterator;

    #[test]
    fn a_refused_journal_leads_to_settings_and_any_other_failure_to_its_window() {
        let at = |phase, detail: Option<&str>| {
            journal_open_choice(&PairingState {
                phase,
                detail: detail.map(str::to_owned),
                ..Default::default()
            })
        };
        assert_eq!(
            at(PairingPhase::Failed, Some("journal_refused")),
            JournalOpenChoice::Settings
        );
        assert_eq!(
            at(PairingPhase::Failed, Some("io")),
            JournalOpenChoice::Bridge
        );
        assert_eq!(at(PairingPhase::Paired, None), JournalOpenChoice::Bridge);
    }

    #[test]
    fn accept_iana_tz_keeps_real_ids_and_omits_windows_names() {
        assert_eq!(accept_iana_tz("America/Denver"), Some("America/Denver"));
        assert_eq!(accept_iana_tz("Asia/Tokyo"), Some("Asia/Tokyo"));
        assert_eq!(accept_iana_tz("Asia/Kolkata"), Some("Asia/Kolkata"));
        assert_eq!(accept_iana_tz("UTC"), Some("UTC"));
        assert_eq!(accept_iana_tz("Mountain Standard Time"), None);
        assert_eq!(accept_iana_tz("MST"), None);
        assert_eq!(accept_iana_tz(""), None);
    }

    fn px(x: usize, y: usize) -> [u8; 4] {
        [
            x as u8,
            y as u8,
            (x as u8).wrapping_mul(31).wrapping_add(y as u8),
            255,
        ]
    }

    fn build_frame(w: u32, h: u32) -> ScreenFrame {
        let mut pixels = Vec::with_capacity(w as usize * h as usize * 4);
        for y in 0..h as usize {
            for x in 0..w as usize {
                pixels.extend_from_slice(&px(x, y));
            }
        }
        ScreenFrame {
            seq: 7,
            arrival_100ns: 0,
            width: w,
            height: h,
            pixel_format: ScreenPixelFormat::Rgba8,
            pixels: Arc::from(pixels),
        }
    }

    fn assert_normalizes_to(input: &ScreenFrame, out_w: u32, out_h: u32) -> ScreenFrame {
        let output = normalize_even(input);
        assert_eq!((output.width, output.height), (out_w, out_h));
        assert_eq!(output.pixels.len(), out_w as usize * out_h as usize * 4);
        for y in 0..out_h as usize {
            for x in 0..out_w as usize {
                let i = (y * out_w as usize + x) * 4;
                assert_eq!(&output.pixels[i..i + 4], &px(x, y), "pixel ({x},{y})");
            }
        }
        output
    }

    fn base_dump() -> HealthDump {
        HealthDump {
            app_state: AppPhase::Observing,
            sources: vec![SourceReport {
                kind: SourceKind::Screen,
                state: SourceState::Active,
                device: Some("d".into()),
            }],
            frame_rate: Some(1),
            segment_dir: Some("segments/2026-07-01T12-00-00Z".into()),
            segment_seconds_remaining: Some(120),
            engine_ready: true,
            version: "test".into(),
            sync: SyncSnapshot {
                pairing: PairingState {
                    phase: PairingPhase::Paired,
                    journal_label: Some("journal".into()),
                    detail: None,
                    ..Default::default()
                },
                upload: UploadStatus {
                    pending_segments: 2,
                    uploaded_segments: 3,
                    failed_segments: 1,
                    quarantined_segments: 0,
                    last_uploaded_segment: Some("120000".into()),
                    last_uploaded_server_segment: Some("120000".into()),
                    last_error: None,
                    last_successful_sync: Some(1_700_000_000_000),
                    recent_error_count: 1,
                    last_error_reason: Some("retry".into()),
                    last_upload_duration_ms: Some(42),
                    last_upload_bytes: Some(12_345),
                    last_upload_path: Some(TransportPath::Direct),
                    last_upload_dial_attempts: Some(2),
                    ..Default::default()
                },
                ..Default::default()
            },
            screen_encoder: Some(EncoderHealth {
                frames_consumed: 10,
                frames_dropped: 0,
                samples_written: 20,
                clamp_events: 0,
                last_error: None,
            }),
            exclusions: None,
            storage: None,
            pause: Some(PauseSnapshot {
                reason: PauseReason::Operator,
                seconds_remaining: Some(900),
                away: false,
            }),
            views: BTreeMap::new(),
            pump_degraded: false,
            listener_faults: ListenerFaults::default(),
            setup: Default::default(),
            pause_save_error: None,
            screenshots_state: None,
        }
    }

    #[test]
    fn normalize_even_preserves_even_frame_arc() {
        let input = build_frame(4, 4);
        let output = assert_normalizes_to(&input, 4, 4);

        assert_eq!(output.pixels, input.pixels);
        assert!(Arc::ptr_eq(&input.pixels, &output.pixels));
    }

    #[test]
    fn normalize_even_crops_odd_height_only() {
        let input = build_frame(4, 3);

        assert_normalizes_to(&input, 4, 2);
    }

    #[test]
    fn normalize_even_crops_odd_width_only() {
        let input = build_frame(3, 4);

        assert_normalizes_to(&input, 2, 4);
    }

    #[test]
    fn normalize_even_crops_odd_width_and_height() {
        let input = build_frame(3, 3);

        assert_normalizes_to(&input, 2, 2);
    }

    #[test]
    fn normalize_even_returns_malformed_frame_unchanged() {
        let input = ScreenFrame {
            seq: 9,
            arrival_100ns: 0,
            width: 3,
            height: 3,
            pixel_format: ScreenPixelFormat::Rgba8,
            pixels: Arc::from(vec![1u8, 2, 3, 4]),
        };
        let output = normalize_even(&input);

        assert_eq!((output.width, output.height), (3, 3));
        assert_eq!(output.pixels, input.pixels);
        assert!(Arc::ptr_eq(&input.pixels, &output.pixels));
    }

    #[test]
    fn encoder_config_matches_ac1_media_foundation_defaults() {
        let config = EncoderConfig::for_frame_size(1920, 1080);

        assert_eq!(config.width, 1920);
        assert_eq!(config.height, 1080);
        assert_eq!(config.bitrate, 1_000_000);
        assert!(config.quality_vbr);
        assert_eq!(config.quality, 60);
        assert_eq!((config.frame_rate_num, config.frame_rate_den), (1, 1));
        assert_eq!((config.pixel_aspect_num, config.pixel_aspect_den), (1, 1));
        assert!(config.progressive);
        assert!(config.h264_high_profile);
        assert_eq!(config.gop_size, 90);
        assert!(config.enable_hardware_transforms);
        assert!(!config.use_only_hardware_transforms);
        assert!(!config.use_d3d_manager);
        assert!(config.disable_throttling);
    }

    #[test]
    fn equal_dumps_do_not_emit() {
        assert!(!should_emit(&base_dump(), &base_dump()));
    }

    #[test]
    fn ignored_leaves_do_not_emit() {
        let base = base_dump();
        let mut next = base.clone();
        next.frame_rate = Some(2);
        next.segment_seconds_remaining = Some(119);
        next.pause.as_mut().unwrap().seconds_remaining = Some(899);
        next.screen_encoder.as_mut().unwrap().frames_consumed = 11;
        next.screen_encoder.as_mut().unwrap().frames_dropped = 1;
        next.screen_encoder.as_mut().unwrap().samples_written = 21;
        assert!(!should_emit(&base, &next));

        let mut next = base.clone();
        next.frame_rate = None;
        assert!(!should_emit(&base, &next));

        let mut next = base.clone();
        next.pause.as_mut().unwrap().seconds_remaining = Some(1);
        assert!(!should_emit(&base, &next));

        let mut next = base.clone();
        next.screen_encoder.as_mut().unwrap().samples_written = 999;
        assert!(!should_emit(&base, &next));
    }

    #[test]
    fn meaningful_differences_emit() {
        let base = base_dump();

        let mut next = base.clone();
        next.app_state = AppPhase::Paused;
        assert!(should_emit(&base, &next));

        let mut next = base.clone();
        next.sources[0].state = SourceState::Faulted {
            reason: ErrorReason::EndpointLost,
            detail: "x".into(),
        };
        assert!(should_emit(&base, &next));

        let mut next = base.clone();
        next.sync.pairing.phase = PairingPhase::Pairing;
        assert!(should_emit(&base, &next));

        let mut next = base.clone();
        next.pause = None;
        assert!(should_emit(&base, &next));

        let mut next = base.clone();
        next.pause.as_mut().unwrap().reason = PauseReason::SessionLocked;
        assert!(should_emit(&base, &next));

        let mut next = base.clone();
        next.sync.upload.uploaded_segments += 1;
        assert!(should_emit(&base, &next));

        let mut next = base.clone();
        next.segment_dir = Some("segments/2026-07-01T12-05-00Z".into());
        assert!(should_emit(&base, &next));

        let mut next = base.clone();
        next.exclusions = Some(ExclusionHealth {
            rules_active: true,
            frames_redacted: 1,
            frames_dropped: 0,
        });
        assert!(should_emit(&base, &next));

        let mut previous = base.clone();
        previous.exclusions = Some(ExclusionHealth {
            rules_active: true,
            frames_redacted: 1,
            frames_dropped: 0,
        });
        let mut next = previous.clone();
        next.exclusions.as_mut().unwrap().frames_redacted = 2;
        assert!(should_emit(&previous, &next));

        let mut next = base.clone();
        next.screen_encoder = None;
        assert!(should_emit(&base, &next));

        let mut next = base.clone();
        next.screen_encoder.as_mut().unwrap().last_error = Some("encoder failed".into());
        assert!(should_emit(&base, &next));

        let mut next = base.clone();
        next.storage = Some(StorageHealth {
            detail: "disk full".into(),
        });
        assert!(should_emit(&base, &next));

        let mut next = base.clone();
        next.views
            .insert("settings".into(), ViewRenderState::Rendered);
        assert!(should_emit(&base, &next));

        let mut next = base.clone();
        next.listener_faults.health = Some("bind: permission denied".into());
        assert!(should_emit(&base, &next));

        let mut next = base.clone();
        next.listener_faults.control = Some("serve: accept failed".into());
        assert!(should_emit(&base, &next));
    }

    #[test]
    fn terminal_error_emits() {
        let base = base_dump();
        let mut terminal = base.clone();
        terminal.app_state = AppPhase::Error;

        assert!(should_emit(&base, &terminal));
    }

    #[test]
    fn health_dump_serializes_views() {
        let mut dump = HealthDump {
            app_state: AppPhase::Idle,
            sources: vec![],
            frame_rate: None,
            segment_dir: None,
            segment_seconds_remaining: None,
            engine_ready: false,
            version: "test".into(),
            sync: SyncSnapshot::default(),
            screen_encoder: None,
            exclusions: None,
            storage: None,
            pause: None,
            views: BTreeMap::new(),
            pump_degraded: false,
            listener_faults: ListenerFaults::default(),
            setup: Default::default(),
            pause_save_error: None,
            screenshots_state: None,
        };

        let empty_json = serde_json::to_string(&dump).unwrap();
        assert!(empty_json.contains("\"views\":{}"));

        dump.views
            .insert("settings".into(), ViewRenderState::Rendered);
        let json = serde_json::to_string(&dump).unwrap();
        assert!(json.contains("\"views\":{\"settings\":\"rendered\"}"));

        let round_trip: HealthDump = serde_json::from_str(&json).unwrap();
        assert_eq!(
            round_trip.views.get("settings"),
            Some(&ViewRenderState::Rendered)
        );
    }

    #[test]
    fn health_about_and_report_omit_counter_document_keys() {
        let mut dump = base_dump();
        dump.setup.system_audio_wanted = Some(false);
        let health = serde_json::to_value(&dump).unwrap();
        let about = serde_json::to_value(crate::about::NativeAboutSnapshot::unknown(
            "windows",
            "10.0.22631",
            "x86_64",
        ))
        .unwrap();
        let report = crate::about::build_report_url(&dump, Some("10.0.22631"));
        for key in [
            "seconds",
            "last",
            "total",
            "audio",
            "browsers",
            "obsidian",
            "remainder_us",
            "note_hashes",
            "pages_applied",
        ] {
            assert!(!json_has_key(&health, key), "{key} is in the health dump");
            assert!(!json_has_key(&about, key), "{key} is in the about snapshot");
            assert!(!report.contains(key), "{key} is in the support report");
        }
        assert!(json_has_key(&health, "last_uploaded_segment"));
        assert!(json_has_key(&health, "system_audio_wanted"));
    }

    fn json_has_key(value: &serde_json::Value, key: &str) -> bool {
        match value {
            serde_json::Value::Object(map) => {
                map.contains_key(key) || map.values().any(|child| json_has_key(child, key))
            }
            serde_json::Value::Array(items) => items.iter().any(|child| json_has_key(child, key)),
            _ => false,
        }
    }

    #[test]
    fn upload_status_failure_clamps_and_single_lines_reason() {
        let mut upload = UploadStatus::default();
        for _ in 0..100 {
            upload.record_failure("  http_500\nretry\tlater  ");
        }

        assert_eq!(upload.recent_error_count, RECENT_ERROR_COUNT_MAX);
        assert_eq!(
            upload.last_error_reason.as_deref(),
            Some("http_500 retry later")
        );
    }

    #[test]
    fn upload_status_failure_truncates_reason_by_chars() {
        let mut upload = UploadStatus::default();
        let reason = "é".repeat(LAST_ERROR_REASON_MAX_LEN + 5);

        upload.record_failure(&reason);

        let bounded = upload.last_error_reason.unwrap();
        assert_eq!(bounded.chars().count(), LAST_ERROR_REASON_MAX_LEN);
        assert!(bounded.len() > LAST_ERROR_REASON_MAX_LEN);
        assert!(bounded.chars().all(|c| c == 'é'));
    }

    #[test]
    fn upload_status_success_resets_consecutive_failure_signal() {
        let mut upload = UploadStatus::default();
        upload.record_failure("tls");

        upload.record_success();

        assert_eq!(upload.recent_error_count, 0);
        assert_eq!(upload.last_error_reason, None);
        assert_eq!(upload.last_successful_sync, None);
    }

    #[test]
    fn transport_path_tokens_round_trip_as_snake_case() {
        assert_eq!(
            serde_json::to_string(&TransportPath::Direct).unwrap(),
            "\"direct\""
        );
        assert_eq!(
            serde_json::to_string(&TransportPath::Relay).unwrap(),
            "\"relay\""
        );

        let direct: TransportPath = serde_json::from_str("\"direct\"").unwrap();
        let relay: TransportPath = serde_json::from_str("\"relay\"").unwrap();

        assert_eq!(direct, TransportPath::Direct);
        assert_eq!(direct.as_str(), "direct");
        assert_eq!(relay, TransportPath::Relay);
        assert_eq!(relay.as_str(), "relay");
    }

    #[test]
    fn upload_status_serializes_earned_last_upload_fields() {
        let upload = UploadStatus {
            pending_segments: 2,
            uploaded_segments: 3,
            failed_segments: 1,
            quarantined_segments: 4,
            last_uploaded_segment: Some("120000_300".into()),
            last_uploaded_server_segment: Some("120000_300".into()),
            last_error: None,
            last_successful_sync: Some(1_700_000_000_000),
            recent_error_count: 1,
            last_error_reason: Some("retry".into()),
            last_upload_duration_ms: Some(42),
            last_upload_bytes: Some(12_345),
            last_upload_path: Some(TransportPath::Direct),
            last_upload_dial_attempts: Some(2),
            ..Default::default()
        };

        let value = serde_json::to_value(&upload).unwrap();

        assert_eq!(value["pending_segments"], 2);
        assert_eq!(value["uploaded_segments"], 3);
        assert_eq!(value["failed_segments"], 1);
        assert_eq!(value["quarantined_segments"], 4);
        assert_eq!(value["last_uploaded_segment"], "120000_300");
        assert_eq!(value["last_error"], serde_json::Value::Null);
        assert_eq!(value["last_successful_sync"], 1_700_000_000_000u64);
        assert_eq!(value["recent_error_count"], 1);
        assert_eq!(value["last_error_reason"], "retry");
        assert_eq!(value["last_upload_duration_ms"], 42);
        assert_eq!(value["last_upload_bytes"], 12_345);
        assert_eq!(value["last_upload_path"], "direct");
        assert_eq!(value["last_upload_dial_attempts"], 2);

        let default_value = serde_json::to_value(UploadStatus::default()).unwrap();
        assert_eq!(default_value["quarantined_segments"], 0);
        for key in [
            "last_upload_duration_ms",
            "last_upload_bytes",
            "last_upload_path",
            "last_upload_dial_attempts",
        ] {
            let Some(value) = default_value.get(key) else {
                continue;
            };
            assert!(value.is_null(), "{key} should default to null when present");
        }
    }

    #[test]
    fn view_render_state_tokens_are_snake_case() {
        assert_eq!(<&str>::from(ViewRenderState::Pending), "pending");
        assert_eq!(<&str>::from(ViewRenderState::Rendered), "rendered");
        assert_eq!(ViewRenderState::iter().count(), 2);
        assert_eq!(
            serde_json::to_string(&ViewRenderState::Rendered).unwrap(),
            "\"rendered\""
        );
    }

    #[test]
    fn view_parse_and_labels() {
        assert_eq!(View::parse("settings"), Some(View::Settings));
        assert_eq!(View::parse("about"), Some(View::About));
        assert_eq!(View::parse("bogus"), None);
        assert_eq!(View::parse(""), None);
        assert_eq!(View::Settings.label(), "settings");
        assert_eq!(View::valid_list(), "settings, about");
    }

    #[test]
    fn unknown_journals_deserializes_missing_to_empty() {
        let json_without_unknown_journals = r#"{
            "pairing": {"phase": "not_paired", "journal_label": null, "detail": null},
            "upload": {
                "pending_segments": 0,
                "uploaded_segments": 0,
                "failed_segments": 0,
                "quarantined_segments": 0,
                "last_uploaded_segment": null,
                "last_uploaded_server_segment": null,
                "last_error": null,
                "last_successful_sync": null,
                "recent_error_count": 0,
                "last_error_reason": null,
                "last_upload_duration_ms": null,
                "last_upload_bytes": null,
                "last_upload_path": null,
                "last_upload_dial_attempts": null
            }
        }"#;

        let snapshot: SyncSnapshot = serde_json::from_str(json_without_unknown_journals).unwrap();
        assert!(snapshot.unknown_journals.is_empty());
    }

    #[test]
    fn unknown_journals_sighting_emits_and_preserves_pairing() {
        let base = base_dump();
        let sighting = UnknownJournalSighting {
            address: Some("192.168.1.50:7657".into()),
            expected_mark: MarkRenderSpec {
                icon1: MarkIconSpec {
                    name: "piano".into(),
                    svg: "<path d=\"...\"/>".into(),
                    color: MarkColor {
                        name: "blue".into(),
                        hex: "#3b82f6".into(),
                    },
                    rot: 45,
                },
                icon2: MarkIconSpec {
                    name: "key".into(),
                    svg: "<path d=\"...\"/>".into(),
                    color: MarkColor {
                        name: "purple".into(),
                        hex: "#a855f7".into(),
                    },
                    rot: 0,
                },
                words: ["liquefy".into(), "smock".into()],
            },
            responding_mark: Some(MarkRenderSpec {
                icon1: MarkIconSpec {
                    name: "turtle".into(),
                    svg: "<path d=\"...\"/>".into(),
                    color: MarkColor {
                        name: "pink".into(),
                        hex: "#ec4899".into(),
                    },
                    rot: 0,
                },
                icon2: MarkIconSpec {
                    name: "pizza".into(),
                    svg: "<path d=\"...\"/>".into(),
                    color: MarkColor {
                        name: "cyan".into(),
                        hex: "#06b6d4".into(),
                    },
                    rot: 0,
                },
                words: ["distrust".into(), "chokehold".into()],
            }),
        };

        let mut with_sighting = base.clone();
        with_sighting.sync.unknown_journals = vec![sighting.clone()];

        // Emits when sighting appears
        assert!(should_emit(&base, &with_sighting));
        assert_eq!(with_sighting.sync.pairing, base.sync.pairing);

        // Does not emit if identical
        assert!(!should_emit(&with_sighting, &with_sighting));

        // Emits when sighting changes
        let mut modified_sighting = with_sighting.clone();
        modified_sighting.sync.unknown_journals[0].address = Some("10.0.0.1:7657".into());
        assert!(should_emit(&with_sighting, &modified_sighting));
        assert_eq!(modified_sighting.sync.pairing, base.sync.pairing);

        // Emits when sightings clear
        let mut cleared = with_sighting.clone();
        cleared.sync.unknown_journals.clear();
        assert!(should_emit(&with_sighting, &cleared));
        assert_eq!(cleared.sync.pairing, base.sync.pairing);
    }

    #[test]
    fn mark_confirmation_should_emit_triggers_on_awaiting_transition() {
        let base = base_dump();
        let mut awaiting = base.clone();
        awaiting.sync.pairing.phase = PairingPhase::AwaitingConfirmation;
        awaiting.sync.pairing.binding = "0123456789abcdef".into();
        assert!(should_emit(&base, &awaiting));

        let mut paired = awaiting.clone();
        paired.sync.pairing.phase = PairingPhase::Paired;
        assert!(should_emit(&awaiting, &paired));

        assert!(!should_emit(&awaiting, &awaiting));
    }

    #[test]
    fn presence_classification_table() {
        assert_eq!(
            classify_presence(SessionMutexView::Missing, AppPopulation::Unavailable),
            Presence::Unknown
        );
        assert_eq!(
            classify_presence(SessionMutexView::Failed, AppPopulation::Unavailable),
            Presence::Unknown
        );
        assert_eq!(
            classify_presence(SessionMutexView::Exists, AppPopulation::Unavailable),
            Presence::Present
        );
        assert_eq!(
            classify_presence(SessionMutexView::Missing, AppPopulation::Holder),
            Presence::Present
        );
        assert_eq!(
            classify_presence(SessionMutexView::Failed, AppPopulation::Holder),
            Presence::Present
        );
        assert_eq!(
            classify_presence(SessionMutexView::Exists, AppPopulation::Holder),
            Presence::Present
        );
        assert_eq!(
            classify_presence(SessionMutexView::Missing, AppPopulation::Empty),
            Presence::Absent
        );
        assert_eq!(
            classify_presence(SessionMutexView::Failed, AppPopulation::Empty),
            Presence::Absent
        );
        assert_eq!(
            classify_presence(SessionMutexView::Exists, AppPopulation::Empty),
            Presence::Present
        );
    }

    #[test]
    fn surface_verbs_are_distinguishable() {
        assert_ne!(SURFACE_SETTINGS_VERB, SURFACE_ABOUT_VERB);
        assert!(!SURFACE_ABOUT_VERB.starts_with(SURFACE_SETTINGS_VERB));
        assert!(!SURFACE_SETTINGS_VERB.starts_with(SURFACE_ABOUT_VERB));
    }

    #[test]
    fn every_view_has_a_surface_verb() {
        for view in View::ALL {
            let verb: &[u8] = match view {
                View::Settings => SURFACE_SETTINGS_VERB,
                View::About => SURFACE_ABOUT_VERB,
            };
            assert!(
                verb.ends_with(b"\n"),
                "{} verb must be newline-terminated",
                view.label()
            );
        }
    }

    #[test]
    fn notice_verb_carries_id_and_digest_without_opening_a_journal_link() {
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::Mutex;

        struct Rec {
            id: Mutex<Option<String>>,
            digest: Mutex<Option<String>>,
            journal: AtomicBool,
        }
        impl ControlActions for Rec {
            fn open_settings(&self) {}
            fn open_about(&self) {}
            fn open_journal(&self, _: bool) {
                self.journal.store(true, Ordering::SeqCst);
            }
            fn reload_setup(&self) {}
            fn open_notice(&self, id: &str, digest: &str) {
                *self.id.lock().expect("id") = Some(id.to_owned());
                *self.digest.lock().expect("digest") = Some(digest.to_owned());
            }
        }
        let id = "0123456789abcdef0123456789abcdef";
        let digest = "0123456789abcdef";
        let verb = open_notice_verb(id, digest).expect("verb");
        let text = String::from_utf8(verb.clone()).expect("utf8");
        assert!(text.contains(id));
        assert!(text.contains(digest));
        assert!(!text.contains("client_cert_sha256"));
        let rec = Rec {
            id: Mutex::new(None),
            digest: Mutex::new(None),
            journal: AtomicBool::new(false),
        };
        assert!(dispatch_control(&verb, &rec));
        assert_eq!(rec.id.lock().expect("id").as_deref(), Some(id));
        assert_eq!(rec.digest.lock().expect("digest").as_deref(), Some(digest));
        assert!(!rec.journal.load(Ordering::SeqCst));
        assert!(dispatch_control(OPEN_JOURNAL_LINK_VERB, &rec));
        assert!(rec.journal.load(Ordering::SeqCst));
    }

    struct MockActions {
        settings: std::sync::atomic::AtomicUsize,
        about: std::sync::atomic::AtomicUsize,
        journal: std::sync::atomic::AtomicUsize,
        explicit: std::sync::atomic::AtomicBool,
        social_join: std::sync::atomic::AtomicUsize,
        reload_setup: std::sync::atomic::AtomicUsize,
    }

    impl MockActions {
        fn new() -> Self {
            Self {
                settings: std::sync::atomic::AtomicUsize::new(0),
                about: std::sync::atomic::AtomicUsize::new(0),
                journal: std::sync::atomic::AtomicUsize::new(0),
                explicit: std::sync::atomic::AtomicBool::new(false),
                social_join: std::sync::atomic::AtomicUsize::new(0),
                reload_setup: std::sync::atomic::AtomicUsize::new(0),
            }
        }
    }

    impl ControlActions for MockActions {
        fn open_settings(&self) {
            self.settings
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
        fn open_about(&self) {
            self.about.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
        fn open_journal(&self, explicit_link: bool) {
            self.explicit
                .store(explicit_link, std::sync::atomic::Ordering::SeqCst);
            self.journal
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
        fn open_social_join(&self) {
            self.social_join
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
        fn reload_setup(&self) {
            self.reload_setup
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
        fn setup_sequence_enabled(&self) -> bool {
            true
        }
    }

    #[test]
    fn the_web_tile_verb_carries_one_valid_tile_id_and_fits_the_control_read() {
        struct Tiles(std::sync::Mutex<Vec<String>>);
        impl ControlActions for Tiles {
            fn open_settings(&self) {}
            fn open_about(&self) {}
            fn open_journal(&self, _: bool) {
                panic!("a tile verb opened the journal");
            }
            fn reload_setup(&self) {}
            fn open_web_tile(&self, tile_id: &str) {
                self.0.lock().unwrap().push(tile_id.to_owned());
            }
        }
        let tiles = Tiles(std::sync::Mutex::new(Vec::new()));
        let id = "tl_0123456789abcdef01234567";
        let verb = open_web_tile_verb(id).expect("valid id");
        // The control server reads at most 64 bytes.
        assert!(verb.len() <= 64);
        assert_eq!(control_ack_after_dispatch(&verb, &tiles), Some(CONTROL_ACK));
        assert_eq!(*tiles.0.lock().unwrap(), vec![id.to_owned()]);
        assert_eq!(open_web_tile_verb("tl_0123"), None);
        for bad in [
            &b"open-web-tile tl_0123456789ABCDEF01234567\n"[..],
            b"open-web-tile tl_0123456789abcdef01234567",
            b"open-web-tile tl_0123456789abcdef01234567x\n",
            b"open-web-tile \n",
        ] {
            assert_eq!(control_ack_after_dispatch(bad, &tiles), None);
        }
        assert_eq!(tiles.0.lock().unwrap().len(), 1);
    }

    #[test]
    fn disabled_control_refuses_reload_without_dispatch() {
        struct Dark;
        impl ControlActions for Dark {
            fn open_settings(&self) {}
            fn open_about(&self) {}
            fn open_journal(&self, _: bool) {}
            fn reload_setup(&self) {
                panic!("inactive setup dispatched");
            }
        }
        assert!(!dispatch_control(RELOAD_SETUP_VERB, &Dark));
        assert_eq!(control_ack_after_dispatch(RELOAD_SETUP_VERB, &Dark), None);
        assert!(dispatch_control(SURFACE_SETTINGS_VERB, &Dark));
    }

    #[test]
    fn warm_journal_dispatch_keeps_link_intent_through_ack() {
        use std::sync::atomic::Ordering::SeqCst;
        let actions = MockActions::new();
        for (arg, explicit) in [
            ("solstone://journal", true),
            ("--open-journal", false),
            ("solstone://open#a-_Z09", true),
        ] {
            let plan = journal_target::plan_launch_ingress(&[arg]);
            assert!(plan.journal_link || plan.open_journal());
            let verb = plan.warm_journal_verb();
            assert_eq!(
                control_ack_after_dispatch(verb, &actions),
                Some(CONTROL_ACK)
            );
            assert_eq!(actions.journal.swap(0, SeqCst), 1);
            assert_eq!(actions.explicit.load(SeqCst), explicit);
        }
        assert_eq!(
            control_ack_after_dispatch(b"open-unknown\n", &actions),
            None
        );
        assert_eq!(actions.journal.load(SeqCst), 0);
    }

    #[test]
    fn control_dispatch_and_ack() {
        let actions = MockActions::new();
        assert_eq!(
            control_ack_after_dispatch(b"open-social-join\n", &actions),
            Some(CONTROL_ACK)
        );
        assert_eq!(
            actions
                .social_join
                .swap(0, std::sync::atomic::Ordering::SeqCst),
            1
        );
        assert_eq!(actions.journal.load(std::sync::atomic::Ordering::SeqCst), 0);

        assert_eq!(
            control_ack_after_dispatch(b"open-journal-link\n", &actions),
            Some(CONTROL_ACK)
        );
        assert_eq!(
            actions.journal.swap(0, std::sync::atomic::Ordering::SeqCst),
            1
        );
        assert!(dispatch_control(b"open-journal\n", &actions));
        assert_eq!(actions.journal.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(
            control_ack_after_dispatch(b"open-journal\n", &actions),
            Some(CONTROL_ACK)
        );

        assert!(dispatch_control(b"surface-about\n", &actions));
        assert_eq!(actions.about.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(
            control_ack_after_dispatch(b"surface-about\n", &actions),
            Some(CONTROL_ACK)
        );

        assert!(dispatch_control(b"surface-settings\n", &actions));
        assert_eq!(
            actions.settings.load(std::sync::atomic::Ordering::SeqCst),
            1
        );
        assert_eq!(
            control_ack_after_dispatch(b"surface-settings\n", &actions),
            Some(CONTROL_ACK)
        );

        // reload-setup does not fire the other verbs
        let actions2 = MockActions::new();
        assert!(!dispatch_control(b"pairing-prompt secret\n", &actions2));
        assert!(dispatch_control(PAIRING_PROMPT_VERB, &MockActions::new()));
        assert!(dispatch_control(RELOAD_SETUP_VERB, &actions2));
        assert_eq!(
            actions2
                .reload_setup
                .load(std::sync::atomic::Ordering::SeqCst),
            1
        );
        assert_eq!(
            actions2.settings.load(std::sync::atomic::Ordering::SeqCst),
            0
        );
        assert_eq!(actions2.about.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(
            actions2.journal.load(std::sync::atomic::Ordering::SeqCst),
            0
        );
        assert_eq!(
            control_ack_after_dispatch(RELOAD_SETUP_VERB, &actions2),
            Some(CONTROL_ACK)
        );

        assert!(!dispatch_control(b"unknown-verb\n", &actions));
        assert_eq!(
            control_ack_after_dispatch(b"unknown-verb\n", &actions),
            None
        );
    }

    #[test]
    fn control_client_exit_code_values() {
        assert_eq!(control_client_exit_code(true), 0);
        assert_eq!(control_client_exit_code(false), 1);
    }

    #[test]
    fn send_control_stream_round_trips() {
        use std::io::{Read, Write};
        use std::net::{TcpListener, TcpStream};
        use std::thread;
        use std::time::Duration;

        let connect_timeout = Duration::from_millis(500);
        let io_timeout = Duration::from_millis(500);
        let dial = |addr, timeout| {
            let stream = TcpStream::connect_timeout(&addr, connect_timeout).unwrap();
            stream.set_write_timeout(Some(timeout)).unwrap();
            stream.set_read_timeout(Some(timeout)).unwrap();
            stream
        };

        // Success: server uses control_ack_after_dispatch
        {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let handle = thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buf = [0u8; 64];
                let n = stream.read(&mut buf).unwrap();
                let actions = MockActions::new();
                if let Some(ack) = control_ack_after_dispatch(&buf[..n], &actions) {
                    stream.write_all(ack).unwrap();
                }
            });
            assert!(send_control_over(dial(addr, io_timeout), OPEN_JOURNAL_VERB).is_ok());
            handle.join().unwrap();
        }

        // Empty EOF fails
        {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let handle = thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buf = [0u8; 64];
                let _ = stream.read(&mut buf);
                // drop stream without writing -> empty EOF
            });
            assert_eq!(
                send_control_over(dial(addr, io_timeout), OPEN_JOURNAL_VERB),
                Err(ControlClientError::Foreign)
            );
            handle.join().unwrap();
        }

        // no\n fails
        {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let handle = thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buf = [0u8; 64];
                let _ = stream.read(&mut buf);
                stream.write_all(b"no\n").unwrap();
            });
            assert_eq!(
                send_control_over(dial(addr, io_timeout), OPEN_JOURNAL_VERB),
                Err(ControlClientError::Foreign)
            );
            handle.join().unwrap();
        }

        // bare ok without newline fails on EOF
        {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let handle = thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buf = [0u8; 64];
                let _ = stream.read(&mut buf);
                stream.write_all(b"ok").unwrap();
            });
            assert_eq!(
                send_control_over(dial(addr, io_timeout), OPEN_JOURNAL_VERB),
                Err(ControlClientError::Foreign)
            );
            handle.join().unwrap();
        }

        // ok\nEXTRA fails
        {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let handle = thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buf = [0u8; 64];
                let _ = stream.read(&mut buf);
                stream.write_all(b"ok\nEXTRA").unwrap();
            });
            assert_eq!(
                send_control_over(dial(addr, io_timeout), OPEN_JOURNAL_VERB),
                Err(ControlClientError::Foreign)
            );
            handle.join().unwrap();
        }

        // Timeout fails (server doesn't respond)
        {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let handle = thread::spawn(move || {
                let (_stream, _) = listener.accept().unwrap();
                thread::sleep(Duration::from_millis(200));
            });
            assert_eq!(
                send_control_over(dial(addr, Duration::from_millis(50)), OPEN_JOURNAL_VERB),
                Err(ControlClientError::Timeout)
            );
            handle.join().unwrap();
        }
    }
}

pub mod i18n;
