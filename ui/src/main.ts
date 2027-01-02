// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

import { t, stateWord, applyDocumentLocale, formatLocale, number } from "./i18n";
// The webview is a pure renderer. It subscribes to `health://changed` and paints
// the honest state it receives; it has no other input and cannot mint status.
// AutomationIds are stamped from the generated contract (see ./lib/contract.ts).

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";

import lockupSvg from "./brand/lockup-solstone-horizontal.svg?raw";
import "./brand/sunarc.js";
import { automationContract } from "./lib/contract";
import {
  createGuideScene,
  createPauseIconSvg,
  INITIAL_MOUNT_OFFSET,
  MAX_FRAME_DT_MS,
  WINDOWS_GUIDE_SCENES,
  type GuideSceneHandle,
} from "./glow-guide-anims";
import { createLogHelp } from "./logs";
import {
  createDiscoverySection,
  discoverySeenCheckId,
  discoverySeenKey,
  folderDisplayName,
  confirmDiscoveryStopCompleted,
  isDiscoveryStateLockedOrCleared,
  parseImportDiscoveryState,
  patchDiscoverySection,
  type DiscoveryActionName,
  type DiscoveryPairingStatus,
  type ImportDiscoveryState,
} from "./discovery";
import { displayableMark, MARK_CSS, renderMarkCard, type MarkRenderSpec } from "./mark";
import setupFrameCss from "./setup-frame.css?inline";
import shellCss from "./shell/shell.css?inline";
import takeoutPhotosCss from "./shell/takeoutPhotos.css?inline";
import {
  createTakeoutPhotosSlotController,
  parseTakeoutPhotosDocument,
  takeoutPhotosTileSignal,
  type TakeoutPhotosDocument,
  type TakeoutPhotosSlotController,
} from "./shell/takeoutPhotos";
import { publishCaptionColor, resetCaptionReport } from "./shell/caption";
import { glyph, glyphForTile, type GlyphName } from "./shell/glyphs";
import {
  createAddMorePage,
  deriveAddMoreModel,
  patchAddMorePage,
  type AddMoreActions,
  type AddMoreCatalogStatus,
  type LocalSourceCandidate,
  type SourcesCatalogData,
  type SourcesCatalogOutcome,
} from "./shell/add-more";
import {
  aboutJournalValue,
  agentSessionTile,
  addMoreSources,
  audioSubline,
  sourceSubline,
  audioTile,
  browsersTile,
  canRestartInPane,
  quantity,
  counterFacts,
  deckTiles,
  derivedComputerSoundWanted,
  durationTotal,
  EMPTY_AGENT_SESSIONS_STATUS,
  greeting,
  formatTransferSize,
  importTileView,
  isValidImportId,
  journalFacts,
  advanceFirstFill,
  homeJournalStage,
  journalStatus,
  legacyRoute,
  nativeSettingsRoute,
  localDescriptionKey,
  mergeStagedReviewsForImport,
  obsidianTile,
  partitionHomeDeck,
  pauseTimeLeft,
  relativeTaken,
  screenTile,
  settingsNavigate,
  shelfBadges,
  shouldShowObsidianDiscovery,
  sortImportRows,
  spaceOnTile,
  startedLabel,
  widthClass,
  type AgentSessionId,
  type AgentSessionSourceStatus,
  type AgentSessionsStatus,
  type CounterDocument,
  type CounterSourceName,
  type ImportRowState,
  type ImportUploadPhase,
  type FirstFill,
  type HomeJournalStage,
  type JournalPillInput,
  type Pane,
  type ShelfRow,
  type SourceFacts,
  type SourceId,
  type StagedReviewSummary,
  screenshotsTile,
  screenshotsPage,
  screenshotsConfirm,
  type ScreenshotsStateName,
  foldersTile,
  foldersTileLines,
  folderWord,
  photoSectionPresentation,
  type FolderInterpretationName,
  type FoldersDocumentValue,
  type FolderSummaryValue,
  type FolderKindsValue,
  type FolderSpanName,
  type OverlapTargetValue,
  type PathCheckResultValue,
  type PhotoPrimaryStatus,
  type PreviewSummaryValue,
} from "./shell/derive";
import { otherDevices, deviceLine, remoteCard, updateSharedClocks, type KnownSources, type OtherDevice } from "./shell/shared-sources";
import { patchDeskBadges, patchDeskJournalFoot, patchDeskPill, patchDeskTile, renderDesk, renderWaitingSources, type DeskQuietItem, type DeskStatusRow, type DeskTile, type DeskView } from "./shell/view";
import {
  arrangeHome,
  isMovableCard,
  isTileCardId,
  letterChip,
  moveCard,
  moveOptions,
  movedAnnouncement,
  orderStorageKey,
  parseSavedOrder,
  pinHint,
  pinLabel,
  pinSubline,
  pinTitle,
  pinsOffline,
  savedOrder,
  shownPins,
  tileCardId,
  tilesLit,
  TILE_CARD_PREFIX,
  type TilesView,
} from "./shell/tiles";
import { cardMenuOpen, closeCardMenu, type ArrangeActions } from "./shell/arrange";

type FrontendOrigin = "settings" | "about" | "none";
type FrontendErrorKind = "error" | "unhandled_rejection";

interface FrontendErrorRecord {
  kind: FrontendErrorKind;
  level: "error";
  origin: FrontendOrigin;
  line: number;
  column: number;
}

function installFrontendErrorHandlers(): void {
  try {
    window.addEventListener("error", (event: ErrorEvent) => {
      try {
        forwardFrontendError({
          kind: "error",
          level: "error",
          origin: resolveFrontendOrigin(),
          line: event.lineno || 0,
          column: event.colno || 0,
        });
      } catch {
        // Never let the error handler recurse.
      }
    });
    window.addEventListener("unhandledrejection", (_event: PromiseRejectionEvent) => {
      try {
        forwardFrontendError({
          kind: "unhandled_rejection",
          level: "error",
          origin: resolveFrontendOrigin(),
          line: 0,
          column: 0,
        });
      } catch {
        // Never let the error handler recurse.
      }
    });
  } catch {
    // Frontend error capture must be best-effort.
  }
}

function resolveFrontendOrigin(): FrontendOrigin {
  try {
    const label = getCurrentWindow().label;
    if (label === "settings" || label === "about") {
      return label;
    }
  } catch {
    // Tauri API unavailable during early module evaluation.
  }
  return "none";
}

function forwardFrontendError(record: FrontendErrorRecord): void {
  try {
    void invoke("log_frontend_error", { record }).catch(() => {});
  } catch {
    // Fire-and-forget only.
  }
}

type AppPhase = "idle" | "starting" | "observing" | "paused" | "error";
type SourceKind = "screen" | "system_audio" | "mic" | "desktop_activity";
type SourceStatus = "active" | "inactive" | "no_input_device" | "faulted";
type Severity = "ok" | "neutral" | "attention";
type Route = "home" | "sources" | "privacy" | "journal" | "shortcut" | "storage" | "updates" | "help";

interface SourceReport {
  kind: SourceKind;
  status: SourceStatus;
  reason?: string;
  detail?: string;
  device?: string | null;
}

type PairingPhase = "not_paired" | "pairing" | "awaiting_confirmation" | "paired" | "failed";

interface PairingState {
  phase: PairingPhase;
  journal_label: string | null;
  detail: string | null;
  mark?: MarkRenderSpec | null;
  binding?: string;
  finish_connecting?: boolean;
  setup_browser_ready?: boolean;
}

type MigrationChoice = "new_device" | "replace_device";
type MigrationPhase = "offered" | "decision_unknown" | "decided";
type MigrationUiIssue =
  | "offline"
  | "unsupported"
  | "storage_unavailable"
  | "decision_refused"
  | "target_missing"
  | "key_refused";

interface MigrationView {
  phase: MigrationPhase;
  revision: number;
  pairing_generation: number[];
  state: "none" | "pending" | "new_device" | "same_device" | "replaced_device" | null;
  replaced_cid: string | null;
  decision_choice: MigrationChoice | null;
  decision_result: string | null;
  offer_available: boolean;
  offer_binding: string | null;
}

interface MigrationSnapshot {
  migration: MigrationView | null;
  issue: MigrationUiIssue | null;
}

interface MigrationDevice {
  cid: string;
  display_label: string;
}

type MigrationFlow = "replace_offer" | "picker" | "confirm" | null;

const MIGRATION_COPY = {
  "migration.replace_offer.title": t("windows.desktop.shared.copy.replaceoffertitle"),
  "migration.replace_offer.body":
    t("windows.desktop.shared.copy.replaceofferbody"),
  "migration.replace_offer.pick": t("windows.desktop.shared.copy.choosedevice"),
  "migration.replace_offer.keep": t("windows.desktop.shared.copy.keepboth"),
  "migration.replace_offer.defer": t("windows.desktop.shared.copy.deferchoice"),
  "migration.picker.title": t("windows.desktop.shared.copy.choosedevice"),
  "migration.picker.empty": t("windows.desktop.shared.copy.pickerempty"),
  "migration.picker.cancel": t("windows.desktop.shared.setup.cancel"),
  "migration.replace_confirm.title": "",
  "migration.replace_confirm.body":
    t("windows.desktop.shared.copy.replaceconfirmbody"),
  "migration.replace_confirm.replace": t("windows.desktop.shared.copy.replacedevice"),
  "migration.replace_confirm.cancel": t("windows.desktop.shared.setup.cancel"),
  "migration.pending.row": t("windows.ui.devicechoice"),
  "migration.pending.value": t("windows.ui.notanswered"),
  "migration.preparing.title": t("windows.ui.gettingthisdeviceready"),
  "migration.offline.title": t("windows.desktop.shared.app.offlinetitle"),
  "migration.offline.body":
    t("windows.desktop.shared.copy.offlinebody"),
  "migration.offline.action": t("windows.desktop.shared.copy.tryagain"),
  "migration.unsupported.title": t("windows.ui.journalupdateneeded"),
  "migration.unsupported.body":
    t("windows.ui.yourjournaldoesntsupportthismove"),
  "migration.unsupported.action": t("windows.desktop.shared.copy.tryagain"),
  "migration.storage_unavailable.title": t("windows.desktop.shared.copy.storageunavailabletitle"),
  "migration.storage_unavailable.body":
    t("windows.desktop.shared.copy.storageunavailablebody"),
  "migration.storage_unavailable.action": t("windows.desktop.shared.copy.technicaldetails"),
  "migration.deciding.title": t("windows.desktop.shared.copy.decidingtitle"),
  "migration.decision_unknown.title": t("windows.desktop.shared.copy.decisionunknowntitle"),
  "migration.decision_unknown.body": t("windows.desktop.shared.copy.decisionunknownbody"),
  "migration.decision_unknown.action": t("windows.desktop.shared.copy.checkagain"),
  "migration.list_unavailable.title": t("windows.desktop.shared.copy.listunavailabletitle"),
  "migration.list_unavailable.body":
    t("windows.desktop.shared.copy.listunavailablebody"),
  "migration.list_unavailable.action": t("windows.desktop.shared.copy.tryagain"),
  "migration.target_missing.title": t("windows.desktop.shared.copy.targetmissingtitle"),
  "migration.target_missing.body":
    t("windows.desktop.shared.copy.targetmissingbody"),
  "migration.target_missing.action": t("windows.desktop.shared.copy.choosedevice"),
  "migration.decision_refused.title": t("windows.desktop.shared.copy.decisionrefusedtitle"),
  "migration.decision_refused.body":
    t("windows.desktop.shared.copy.decisionrefusedbody"),
  "migration.decision_refused.action": t("windows.desktop.shared.copy.technicaldetails"),
  "migration.key_refused.title": t("windows.ui.pairagain"),
  "migration.key_refused.body":
    t("windows.ui.thisdevicecouldntopenitssaved"),
  "migration.key_refused.action": t("windows.ui.pairagain"),
  "migration.replace_confirm.title_fallback": t("windows.desktop.shared.copy.replaceconfirmtitlefallback"),
} as const;

interface UploadStatus {
  pending_segments: number;
  uploaded_segments: number;
  failed_segments: number;
  quarantined_segments?: number;
  refused_segments?: number;
  waiting_primary_sources?: string[];
  last_uploaded_segment: string | null;
  last_error: string | null;
  last_successful_sync?: number;
  recent_error_count?: number;
  last_error_reason?: string | null;
}

interface UnknownJournalSighting {
  address: string | null;
  expected_mark: MarkRenderSpec;
  responding_mark: MarkRenderSpec | null;
}

interface SyncSnapshot {
  pairing: PairingState;
  upload: UploadStatus;
  imports_waiting?: number;
  imports_ready_to_review?: number;
  imports_need_owner?: boolean;
  other_waiting?: number;
  waiting_sources?: string[];
  actively_transferring?: boolean;
  syncing_lingers?: boolean;
  delivery_confirmed?: boolean;
  holds_uncounted?: boolean;
  has_refused?: boolean;
  journal_version?: string | null;
  journal_version_fresh?: boolean;
  journal_display_line?: string;
  journal_base_line?: string;
  journal_seen_at_epoch_secs?: number | null;
  about_app_line?: string;
  about_block?: string;
  unknown_journals?: UnknownJournalSighting[];
  // The app's one presented journal connection, shared with the tray.
  journal_link?: "connected" | "connecting" | "offline" | null;
}

interface EncoderHealth {
  frames_consumed: number;
  samples_written: number;
  last_error: string | null;
}

interface ExclusionHealth {
  rules_active: boolean;
  frames_redacted: number;
  frames_dropped: number;
}

interface PauseSnapshot {
  reason: "operator" | "session_locked" | "system_suspending";
  seconds_remaining: number | null;
  away?: boolean;
}

type WizardStep = "mic" | "system_audio" | "screen" | "connection" | "done";

interface FailedSourceWrite {
  kind: SourceKind;
  attempted: boolean;
}

interface SetupSnapshot {
  sequence_enabled?: boolean;
  mic: boolean;
  system_audio: boolean;
  screen: boolean;
  start_at_login: boolean | null;
  wizard: WizardStep;
  notice_dismissed: boolean;
  desktop_activity?: boolean;
  desktop_activity_allowed?: boolean;
  desktop_activity_through_pause?: boolean;
  desktop_activity_window_titles?: boolean;
  desktop_activity_page_addresses?: boolean;
  system_audio_wanted?: boolean | null;
  desktop_activity_through_pause_save_failed?: boolean;
  desktop_activity_window_titles_save_failed?: boolean;
  desktop_activity_page_addresses_save_failed?: boolean;
  failed_sources?: FailedSourceWrite[];
  wizard_save_failed?: boolean;
  pending_wizard?: WizardStep | null;
  notice_save_failed?: boolean;
  login_apply_failed?: boolean;
  setup_read_failed?: boolean;
  handoff_id?: string | null;
  handoff_revision?: number | null;
  handoff_expired?: boolean;
  handoff_new_connection?: boolean;
  handoff_deferred?: boolean;
  mailbox_busy?: boolean;
  handoff_rejected?: boolean;
  native_handoff_rejected?: boolean;
  handoff_persist_failed?: boolean;
  has_deferred_link?: boolean;
}

interface ScreenPreviewFrame {
  width: number;
  height: number;
  rgba: number[];
}

interface PreviewSnapshot {
  consumer_generation?: number;
  mic_level?: number | null;
  system_audio_level?: number | null;
  screen_frame?: ScreenPreviewFrame | null;
}

function isSourceEnabled(setup: SetupSnapshot | undefined, kind: SourceKind): boolean {
  if (!setup) {
    return kind === "desktop_activity" ? false : true;
  }
  switch (kind) {
    case "screen":
      return setup.screen;
    case "system_audio":
      return setup.system_audio;
    case "mic":
      return setup.mic;
    case "desktop_activity":
      return Boolean(setup.desktop_activity);
  }
}

// Desktop activity can be kept on through the main pause; every other source pauses.
function isSourcePaused(dump: HealthDump, kind: SourceKind): boolean {
  const paused = dump.pause !== null || dump.app_state === "paused";
  return paused && !(kind === "desktop_activity" && dump.setup?.desktop_activity_through_pause === true);
}

function deriveSourceStatus(
  enabled: boolean,
  isPaused: boolean,
  report: SourceReport | undefined,
): "off" | "paused" | "on" | "unavailable" | "error" | null {
  if (!enabled) {
    return "off";
  }
  if (isPaused) {
    return "paused";
  }
  if (!report) {
    return null;
  }
  if (report.status === "active") {
    return "on";
  }
  if (
    report.status === "no_input_device" ||
    (report.status === "faulted" && (report.reason === "access_denied" || report.reason === "AccessDenied"))
  ) {
    return "unavailable";
  }
  if (report.status === "faulted") {
    return "error";
  }
  return null;
}

interface HealthDump {
  app_state: AppPhase;
  sources: SourceReport[];
  frame_rate: number | null;
  segment_dir: string | null;
  segment_seconds_remaining: number | null;
  engine_ready: boolean;
  version: string;
  sync: SyncSnapshot;
  screen_encoder: EncoderHealth | null;
  exclusions: ExclusionHealth | null;
  storage?: { detail: string } | null;
  pause_save_error?: string | null;
  pause: PauseSnapshot | null;
  views?: Record<string, string>;
  pump_degraded?: boolean;
  setup?: SetupSnapshot;
}

interface StorageInfo {
  root: string;
  bytes: number | null;
}

// ── Capture exclusions (observer-exclusion) ──────────────────────────────────
// The owner's privacy controls. Rules are loaded once and edited in place; each
// edit calls `set_exclusions` (effective on the next captured frame, persisted)
// and re-renders. Exclusion *activity* is read from the health dump so the
// owner can see exclusions working — it is never silent.

interface ExclusionRules {
  excluded_exes: string[];
  title_patterns: string[];
  exclude_private_browsing: boolean;
}

interface RunningApp {
  exe_name: string;
  display_name: string;
}

interface SetExclusionsOutcome {
  persisted: boolean;
}

type ExclusionEdit =
  | { kind: "toggle" }
  | { kind: "appAdd" }
  | { kind: "titleAdd" }
  | { kind: "appRemove"; value: string }
  | { kind: "titleRemove"; value: string };

const SELF_EXE = "solstone-windows-app.exe";
const STORE_APPS_LABEL =
  t("windows.ui.storeappsallappsfromthemicrosoft");

// ── Updater (observer-update) ────────────────────────────────────────────────
// Update state arrives on its own `update://changed` event, separate from the
// health stream, and is rendered into the Updates section honestly: every control
// is enabled only when its `actions` flag is true (no dead buttons), and the
// state text never claims "up to date" without an earned up-to-date result.

type UpdateDisplayKind =
  | "quiet"
  | "never_checked"
  | "up_to_date"
  | "checking"
  | "available"
  | "downloading"
  | "staged"
  | "failed"
  | "failed_with_available"
  | "unavailable";
type UpdateActivityKind = "idle" | "checking" | "downloading" | "installing";
type CheckIntervalKind = "day" | "week" | "month";

interface UpdatePrefs {
  auto_check: boolean;
  interval: CheckIntervalKind;
  auto_download: boolean;
}

interface UpdateActions {
  can_check_now: boolean;
  can_cancel: boolean;
  can_download: boolean;
  can_install: boolean;
  can_retry: boolean;
  can_dismiss: boolean;
  frequency_enabled: boolean;
}

interface UpdateView {
  display: UpdateDisplayKind;
  /** The tray menu's update line; the updates row badges exactly when it is set. */
  notice: "ready" | "available" | "check_failed" | "install_failed" | null;
  activity: UpdateActivityKind;
  last_checked_at: number | null;
  available_version: string | null;
  downloaded_version: string | null;
  downloaded: boolean;
  cost_deferral: "metered" | "roaming" | "restricted" | "unknown" | null;
  installs_next_start: boolean;
  recovery: "check" | "download" | "install" | null;
  notes: string | null;
  download_pct: number | null;
  prefs: UpdatePrefs;
  actions: UpdateActions;
}

// Latest snapshots; the settings view renders from both. Held in module vars so a
// re-render from either stream never loses the other's state.
let latestHealth: HealthDump | null = null;
let aboutClipboardWriter: ((value: string) => Promise<void>) | null = null;
let latestStorage: StorageInfo | null = null;
let latestUpdate: UpdateView | null = null;
let latestMigration: MigrationSnapshot | null = null;
let latestMigrationDevices: MigrationDevice[] | null = null;
let migrationFlow: MigrationFlow = null;
let migrationBusy = false;
let migrationDevicesBusy = false;
let migrationListUnavailable = false;
let migrationShowDetails = false;
let migrationPromptHidden = false;
let migrationRefreshAt = 0;
let migrationRefreshInFlight = false;
let migrationOfferBinding: string | null = null;
let selectedMigrationDevice: MigrationDevice | null = null;
let activeRoute: Route = "home";
let deskRow: ShelfRow = "home";
let deskPane: Pane | "addMore" | "technical" = "status";
let deskShelfOpen = false;
let deskPhonePane = false;
let deskQuietOpen = false;
// Pinned tiles on home, from the tiles client. Null until the first read.
let latestTiles: TilesView | null = null;
let tilesRequest = 0;
let tilesWatchSent: boolean | null = null;
const tileIconUrls = new Map<string, string>();
const tileIconPending = new Set<string>();
// A card menu is open or a card is being dragged: no full rerender until done.
let deckArranging = false;
let addMoreQuery = "";
let addMoreRoot: HTMLDivElement | null = null;
let addMoreOpenError: string | null = null;
let latestCounters: CounterDocument | null | undefined;
let countersFor: HealthDump | null = null;
let captionWatch: MutationObserver | null = null;
let deskKeysBound = false;
// Where the window was asked to open (`?route=` at creation, or a navigation that
// arrived before the first health). It is applied once setup is known: setup that is
// not done shows setup, and a finished setup opens the deck or that source's page.
let startupDestination: string | null = null;
let renderBeaconFired = false;
let focusPaneTitleOnRender = false;
let focusDeskPaneTitle = false;
let liveRegionEl: HTMLDivElement | null = null;
// The live region outlives the page nodes when the window changes width.
let importAnnouncements: { error?: string; intake?: string; recent?: string; photo?: string } = {};
let importPageRoot: HTMLDivElement | null = null;
type ProofConsumerState = "mic" | "system_audio" | "screen" | "closed";
let openProofKind: ProofConsumerState = "closed";
let currentAcceptedProofGeneration = 0;
let proofRequest = 0;
let proofWindowActive = true;
let proofOperations: Promise<unknown> = Promise.resolve();
let focusWizardPrimary = false;
let markCardFocused = false;
// Set when a background event (health/update stream) wants a full rerender but an
// interactive control is active; the next flush or any direct rerender consumes it,
// coalescing many deferred events into a single repaint.
let pendingRerender = false;
// A button pressed but not yet clicked. The click only lands if that same button is still there
// at release, so every redraw waits for it, and the press always ends on its own.
let controlPressed = false;
let pressReleased = false;
let pressTimer: number | undefined;
let redrawAfterPress = false;
// A tap's click can come well after the finger or pen lifts.
const TAP_CLICK_MS = 300;
const PRESS_LIMIT_MS = 10_000;
let windowMinimized = false;
let minimizedEventSeen = false;
let renderDirtyWhileInactive = false;
let forceRerenderWhileInactive = false;
let browserLoaded = false;
let browserRefreshPending = false;
let agentSessionsActionSeq = 0;
let syncGlowGuideLoop: (() => void) | null = null;
let lastSettingsFocusOrRestoreAt = 0;
const SETTINGS_FOCUS_COALESCE_MS = 250;

function windowHiddenOrMinimized(): boolean {
  return document.visibilityState === "hidden" || document.hidden || windowMinimized;
}

function settingsInactive(): boolean {
  return label !== "settings" || windowHiddenOrMinimized();
}
// The last-checked line node, refreshed each render; a 1s interval rewrites its
// text so the relative clock ticks live — the JS analog of the macOS TimelineView.
let lastCheckedEl: HTMLElement | null = null;
// Bounded-pause status pills currently mounted (home route mounts two: the
// status strip + the pause card). The 1 s timer advances their "X min left"
// text without a rerender — (c2) no longer re-emits the per-second countdown.
let pauseStatusEls: HTMLElement[] = [];
// Wall-clock (epoch secs) when the current `latestHealth` was received; the
// anchor for the display-only pause countdown.
let healthReceivedAt: number | null = null;
// The status strip's next-save countdown and last-synced age, refreshed each
// render and advanced by the same 1 s timer without a rerender.
let nextSaveEl: HTMLElement | null = null;
let lastSyncedEl: HTMLElement | null = null;

// The pair-link the owner typed/pasted. Held in a module var (never read back
// from the DOM) so a health re-render never loses it.
let pairingDraft = "";
let pairInputError: "insecure_relay" | "storage_unavailable" | "generic" | null = null;
let pairingAnswerError = "";
let pairingAnswerBinding: string | null = null;
let pairingPromptBinding: string | null = null;
let pairFieldDirty = false;
let pairingBusy = false;
let finishInFlight = false;
let browserInFlight = false;
let retryInFlight = false;
let nativeConnectInFlight = false;
let deferredInFlight = false;
const setupActionError = { finish: "", browser: "", retry: "", connect: "", deferred: "" };
let connectErrorRevision: number | null = null;
// Setup pause and unknown-login failures survive a health rerender. They clear
// on a successful retry, or when the dump shows the pause or login choice landed.
let wizardPauseFailure: "pause" | "resume" | null = null;
let unknownLoginAttempt: boolean | null = null;

// A journal the app found on this computer, while it holds no pairing. Only ever
// an offer: nothing connects until the owner presses its one button.
interface FoundJournal {
  instance_id: string;
  mark: MarkRenderSpec;
}
const SAME_COMPUTER_UNVERIFIED = "same_computer_unverified";
const FOUND_JOURNAL_LOOK_MS = 3000;
let foundJournal: FoundJournal | null = null;
let foundJournalLookInFlight = false;
let foundJournalLookedAt = 0;
let foundJournalConnecting = false;
// A look still in flight when the owner presses answers for the moment before the
// press, so its answer is dropped rather than pulling the offer out from under it.
let foundJournalPresses = 0;
// The press that connected, for this window's life: says "connected to" rather
// than the ordinary paired status, while the journal link presents as connected.
let foundJournalConnected = false;
// The press verified the journal over the pinned connection, which is hearing from
// it. With no source on nothing presents the link, so that answer carries the status
// for one mains lease: lease_ms(FOREGROUND_CHECK_SECS) in observer-model's
// journal_link.rs, 15 s + 5 s + 1 s.
const FOUND_JOURNAL_PRESS_LEASE_MS = 21_000;
let foundJournalConnectedAt: number | null = null;
let pairingStatusEl: HTMLElement | null = null;
let setupConnectionHeadingEl: HTMLElement | null = null;

const SETUP_LINK_ERRORS: Record<string, string> = {
  "no credential access": t("windows.ui.nocredentialaccess"),
  "setup connection changed": t("windows.ui.setupconnectionchanged"),
  "not paired": t("windows.desktop.shared.app.notpaired"),
  "setup unavailable": t("windows.ui.setupunavailable"),
  "source setup is unfinished": t("windows.ui.sourcesetupisunfinished"),
  "browser state unavailable": t("windows.ui.browserstateunavailable"),
  "setup progress could not be saved": t("windows.ui.setupprogresscouldnotbesaved"),
  "no local journal to connect to": t("windows.ui.nolocaljournaltoconnectto"),
  "failed to acquire setup lock": t("windows.ui.failedtoacquiresetuplock"),
  "setup sequence is unavailable in this build": t("windows.ui.setupsequenceisunavailableinthisbuild"),
  setup_connect_failed: t("windows.ui.thisconnectioncouldnotfinishtryagain"),
  setup_finish_failed: t("windows.ui.thisconnectioncouldnotfinishtryagain2"),
  setup_browser_failed: t("windows.ui.thisstepcouldnotfinishtryagain"),
  setup_browser_completion_failed: t("windows.ui.yourjournalopenedbutsetupprogresscould"),
  setup_link_use_failed: t("windows.ui.thislinkcouldnotbeusedtry"),
  setup_link_dismiss_failed: t("windows.ui.thislinkcouldnotbedismissedtry"),
  handoff_persist_failed: t("windows.ui.thisconnectioncouldnotbesavedtry"),
  handoff_busy: t("windows.ui.setupisbusytryagainina"),
  handoff_rejected: t("windows.ui.thissetuplinkcouldnotbeused"),
  handoff_deferred: t("windows.ui.finishthecurrentconnectionthentryagain"),
};

function errorText(error: unknown): string {
  if (error instanceof Error && error.message) {
    return SETUP_LINK_ERRORS[error.message] ?? t("windows.ui.thatdidnotfinish");
  }
  if (typeof error === "string" && error) {
    return SETUP_LINK_ERRORS[error] ?? t("windows.ui.thatdidnotfinish");
  }
  return t("windows.ui.thatdidnotfinish");
}

function appendSetupError(
  parent: HTMLElement,
  kind: "finish" | "browser" | "retry" | "connect" | "deferred",
): void {
  const message = setupActionError[kind];
  if (!message) {
    return;
  }
  const node = document.createElement("div");
  node.dataset.setupError = kind;
  node.textContent = message;
  parent.append(node);
}

function nativeContinuationPending(dump: HealthDump): boolean {
  if (dump.setup?.sequence_enabled !== true) return false;
  const setup = dump.setup;
  const pairing = dump.sync.pairing;
  if (pairing.setup_browser_ready || pairing.finish_connecting) {
    return true;
  }
  return Boolean(
    setup?.handoff_id && !setup.handoff_expired &&
      (pairing.phase !== "paired" || setup.handoff_new_connection === true),
  );
}

// A pairing link that opens the app while it is unpaired and setup is finished
// waits in the journal pane's field, and home has no field. The window's first
// render, and each time it comes forward with an untouched field, opens the
// journal pane so the waiting link is in view.
let waitingLinkChecked = false;

function checkPairingPrompt(): void {
  if (label !== "settings" || latestHealth?.setup?.sequence_enabled !== true) return;
  void Promise.resolve(invoke<boolean>("take_pairing_prompt")).then((requested) => {
    if (requested !== true || !latestHealth) return;
    pairingPromptBinding = latestHealth.sync.pairing.binding ?? "";
    // A previous draft belongs to a different invitation. Preserve only the
    // owner's own in-progress edit while asking them to paste the new link.
    if (!pairFieldDirty) pairingDraft = "";
    pairInputError = null;
    openConnect();
    root.querySelector<HTMLElement>(`[data-automation-id="${ids["settings.pairing.input"]}"]`)?.focus();
  }).catch(() => {});
}

function openJournalPaneForWaitingLink(dump: HealthDump): void {
  if (waitingLinkChecked) return;
  waitingLinkChecked = true;
  checkPairingPrompt();
  if (label !== "settings" || activeRoute !== "home") return;
  // Coming back to a held pairing lands on the panel that answers it.
  if (
    dump.sync.pairing.phase === "awaiting_confirmation" &&
    !settingsShowsSetupFrame(dump) &&
    !dedicatedConnectActive(dump) &&
    !homeShowsPairing(dump)
  ) {
    navigateTo("journal");
    return;
  }
  if (dump.setup?.sequence_enabled !== true || (dump.setup.wizard !== "done" && !standaloneWelcome(dump))) return;
  if (dump.sync.pairing.phase !== "not_paired" || homeShowsPairing(dump)) return;
  void Promise.resolve(invoke<string>("pairing_prefill"))
    .then((link) => {
      if (typeof link !== "string" || !link) return;
      if (activeRoute !== "home" || latestHealth?.sync.pairing.phase !== "not_paired") return;
      if (!pairFieldDirty && !pairingDraft && pairingPromptBinding === null && !homeShowsPairing(latestHealth)) openConnect();
    })
    .catch(() => {});
}

function foundJournalLookApplies(dump: HealthDump): boolean {
  if (settingsInactive()) return false;
  const phase = dump.sync.pairing.phase;
  if (phase !== "not_paired" && phase !== "failed") return false;
  if (dump.sync.pairing.detail === "keyed_retained") return false;
  if (nativeContinuationPending(dump)) return false;
  if (dedicatedConnectActive(dump)) return true;
  return settingsShowsSetupFrame(dump)
    ? dump.setup?.wizard === "connection"
    : activeRoute === "journal" ||
      (showsDesktopShell(dump) && (deskRow === "journal" || deskRow === "home"));
}

// Runs on the window's one-second clock. It costs one local lookup every few
// seconds, and only while the connect step, journal pane or home is showing with no
// pairing held, so a journal that finishes setup later is offered with no restart.
function lookForFoundJournal(): void {
  const dump = latestHealth;
  if (!dump || foundJournalConnecting || pairingBusy || !foundJournalLookApplies(dump)) {
    if (foundJournal && !foundJournalConnecting) {
      foundJournal = null;
      showFoundJournalChange();
    }
    return;
  }
  const now = Date.now();
  if (foundJournalLookInFlight || now - foundJournalLookedAt < FOUND_JOURNAL_LOOK_MS) return;
  foundJournalLookInFlight = true;
  foundJournalLookedAt = now;
  const presses = foundJournalPresses;
  void Promise.resolve(invoke<FoundJournal | null>("find_local_journal"))
    .catch(() => null)
    .then((found) => {
      foundJournalLookInFlight = false;
      if (presses !== foundJournalPresses) return;
      const next = found && displayableMark(found.mark) ? found : null;
      if (next?.instance_id === foundJournal?.instance_id) return;
      foundJournal = next;
      showFoundJournalChange();
    });
}

// A focused paste field holds back other background renders, but this offer is
// what an owner in that field is waiting for, so it renders now and rerender()
// puts the field's focus, caret and draft back.
function showFoundJournalChange(): void {
  if (document.activeElement?.getAttribute("data-automation-id") === ids["settings.pairing.input"]) rerender();
  else requestRerender();
}

async function connectFoundJournal(found: FoundJournal): Promise<void> {
  if (foundJournalConnecting || pairingBusy) return;
  foundJournalConnecting = true;
  pairInputError = null;
  foundJournalPresses += 1;
  rerender();
  try {
    const result = await invoke<string | null>("connect_found_journal", { instanceId: found.instance_id });
    foundJournalConnected = result !== "held";
    foundJournalConnectedAt = foundJournalConnected ? Date.now() : null;
    foundJournal = null;
  } catch (error) {
    if (error === "storage_unavailable") pairInputError = "storage_unavailable";
  } finally {
    foundJournalConnecting = false;
    retryHealth();
  }
}

function foundJournalPressHolds(): boolean {
  if (foundJournalConnectedAt === null) return false;
  const elapsed = Date.now() - foundJournalConnectedAt;
  return elapsed >= 0 && elapsed < FOUND_JOURNAL_PRESS_LEASE_MS;
}

function journalConnectionIsCurrent(dump: HealthDump): boolean {
  const link = dump.sync.journal_link ?? null;
  if (link === "connected") {
    foundJournalConnectedAt = null;
    return true;
  }
  return (link === null || link === "connecting") && foundJournalPressHolds();
}

function pairingStatusLabel(dump: HealthDump): string {
  const presented = presentedPairing(dump.sync.pairing);
  if (foundJournalConnected && presented.phase === "paired" && journalConnectionIsCurrent(dump)) {
    return t("windows.ui.connectedto", { "value": String(markTextForm(presented.mark)) });
  }
  return pairingPhaseLabel(presented);
}

function setupConnectionHeadingLabel(dump: HealthDump): string {
  const pairing = dump.sync.pairing;
  if (pairing.phase === "paired") {
    if (journalConnectionIsCurrent(dump)) {
      return pairing.mark != null
        ? t("windows.ui.connectedto", { "value": markTextForm(pairing.mark) })
        : t("windows.desktop.shared.copy.setupconnectedtoyourjournal");
    }
    if (pairing.mark != null) {
      return t("windows.ui.pairedwith", { "value": markTextForm(pairing.mark) });
    }
  }
  return t("windows.ui.connectyourjournal");
}

// Runs on the window's one-second clock: a lapse changes nothing else, so no health
// update would repaint the status, and a focused paste field holds back a full render.
function lapseFoundJournalPress(): void {
  if (foundJournalConnectedAt === null || foundJournalPressHolds()) return;
  foundJournalConnectedAt = null;
  if (!latestHealth) return;
  if (pairingStatusEl?.isConnected) {
    pairingStatusEl.textContent = pairingStatusLabel(latestHealth);
  }
  if (setupConnectionHeadingEl?.isConnected) {
    setupConnectionHeadingEl.textContent = setupConnectionHeadingLabel(latestHealth);
  }
}

function renderFoundJournal(found: FoundJournal, retry = false): HTMLElement {
  const panel = automation(document.createElement("div"), ids["settings.pairing.foundJournal"]);
  panel.style.display = "flex";
  panel.style.flexDirection = "column";
  panel.style.alignItems = "flex-start";
  panel.style.gap = "10px";
  panel.style.padding = "7px 0 12px";
  const heading = text("div", t("windows.ui.foundjournalpc"));
  heading.style.fontWeight = "600";
  heading.style.fontSize = "14px";
  const connect = actionButton(
    foundJournalConnecting ? t("windows.ui.connecting") : retry ? t("windows.desktop.shared.copy.tryagain") : t("windows.ui.connecttoyourjournal"),
    ids["settings.pairing.foundConnect"],
    !foundJournalConnecting,
    () => void connectFoundJournal(found),
    foundJournalConnecting,
    "accent",
  );
  connect.classList.add("setup-primary");
  panel.append(heading, renderMarkCard(found.mark, "unavailable"), connect);
  return panel;
}

/** Whether the link setup handed over still has a step here: it isn't connected yet, or it's for another connection. */
function handoffNeedsOwner(dump: HealthDump): boolean {
  const setup = dump.setup;
  if (!setup?.handoff_id) return false;
  return dump.sync.pairing.phase !== "paired" ||
    (setup.handoff_new_connection === true && !setup.handoff_expired);
}

/** Whether the pairing page takes home's pane. It does only while the owner has something to do there. */
function homeShowsPairing(dump: HealthDump): boolean {
  if (dump.setup?.sequence_enabled !== true) return false;
  const setup = dump.setup;
  const pairing = dump.sync.pairing;
  return Boolean(
    handoffNeedsOwner(dump) ||
      setup?.handoff_deferred ||
      setup?.mailbox_busy ||
      setup?.handoff_rejected ||
      setup?.native_handoff_rejected ||
      setup?.handoff_persist_failed ||
      setup?.has_deferred_link ||
      pairing.finish_connecting ||
      // Connected, with the journal left to open, which home's own pane offers. Only the
      // question about replacing a device still needs the pairing page.
      (pairing.setup_browser_ready && latestMigration?.migration && renderMigrationPanel()),
  );
}
let journalOpenError = false;

type MigrationCopyKey = keyof typeof MIGRATION_COPY;

function migrationCopy(key: MigrationCopyKey, values: Record<string, string> = {}): string {
  if (key === "migration.replace_confirm.title") {
    return t("windows.desktop.shared.copy.replaceconfirmtitle", { selecteddevicelabel: values.selected_device_label ?? "" });
  }
  return MIGRATION_COPY[key].replace(/\{([^}]+)\}/g, (_match, name: string) => values[name] ?? "");
}

function migrationText<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  key: MigrationCopyKey,
  values: Record<string, string> = {},
): HTMLElementTagNameMap[K] {
  const node = text(tag, migrationCopy(key, values)) as HTMLElementTagNameMap[K];
  node.dataset.migrationKey = key;
  return node;
}

function migrationAction(key: MigrationCopyKey, onClick: () => void): HTMLButtonElement {
  const button = actionButton(migrationCopy(key), undefined, true, onClick, migrationBusy);
  button.dataset.migrationKey = key;
  button.dataset.migrationAction = key;
  return button;
}

async function refreshMigrationState(force = false): Promise<void> {
  if (migrationRefreshInFlight) return;
  if (!force && Date.now() - migrationRefreshAt < 5000) return;
  migrationRefreshInFlight = true;
  migrationRefreshAt = Date.now();
  try {
    latestMigration = await invoke<MigrationSnapshot>("pairing_migration_state");
    const nextBinding = latestMigration.migration?.offer_binding ?? null;
    if (nextBinding !== migrationOfferBinding) {
      migrationOfferBinding = nextBinding;
      migrationPromptHidden = false;
      migrationFlow = null;
      selectedMigrationDevice = null;
    }
  } catch {
    latestMigration = {
      migration: null,
      issue: "storage_unavailable",
    };
  } finally {
    migrationRefreshInFlight = false;
    requestRerender();
  }
}

async function loadMigrationDevices(): Promise<void> {
  if (migrationDevicesBusy) return;
  migrationDevicesBusy = true;
  migrationListUnavailable = false;
  try {
    latestMigrationDevices = await invoke<MigrationDevice[]>("pairing_migration_devices");
  } catch {
    latestMigrationDevices = null;
    migrationListUnavailable = true;
  } finally {
    migrationDevicesBusy = false;
    requestRerender();
  }
}

async function submitMigrationDecision(
  choice: MigrationChoice,
  replacesCid: string | null = null,
): Promise<void> {
  if (migrationBusy) return;
  migrationBusy = true;
  migrationFlow = null;
  latestMigration = {
    migration: latestMigration?.migration ?? null,
    issue: null,
  };
  requestRerender();
  try {
    latestMigration = await invoke<MigrationSnapshot>("pairing_migration_decide", {
      choice,
      replacesCid,
    });
    migrationOfferBinding = latestMigration.migration?.offer_binding ?? migrationOfferBinding;
  } catch {
    latestMigration = {
      migration: latestMigration?.migration ?? null,
      issue: "decision_refused",
    };
  } finally {
    migrationBusy = false;
    requestRerender();
  }
}

async function dismissMigrationOffer(): Promise<void> {
  const migration = latestMigration?.migration;
  if (
    migrationBusy ||
    !migration?.offer_binding ||
    !migration.offer_available
  ) {
    return;
  }
  migrationBusy = true;
  try {
    await invoke("pairing_migration_offer_dismiss", {
      expectedBinding: migration.offer_binding,
      expectedGeneration: migration.pairing_generation,
      expectedRevision: migration.revision,
    });
    migrationPromptHidden = true;
    migrationFlow = null;
    await refreshMigrationState(true);
  } catch {
    latestMigration = { migration, issue: "storage_unavailable" };
  } finally {
    migrationBusy = false;
    requestRerender();
  }
}

// Capture-exclusion rules + the running-app picker list. Held in module vars so a
// 1s health re-render repaints the section without losing edits; `titleDraft`
// preserves a half-typed title keyword across re-renders (like pairingDraft).
let latestExclusions: ExclusionRules | null = null;
let latestHotkey: HotkeyView | null = null;
let exclusionsPending: ExclusionEdit | null = null;
let exclusionsPersisted = true;
// True while the press-to-capture field is listening for the owner's next combo.
// Held in a module var so a 1s health re-render keeps the capturing state; the
// keydown listener lives on the window, added once when capture starts.
let hotkeyCapturing = false;
let latestMic: MicView | null = null;
let latestPreview: PreviewSnapshot = {};

// The browser extension's path, present only in a build with the browser host
// (the backend answers `null` otherwise, and nothing here renders). States and
// counts only: the app never hands page text to the webview.
type BrowserStatus = {
  capture: "unavailable" | "not_paired" | "permitted" | "paused" | "intake_off";
  delivery: "unknown" | "kept_locally" | "delivered" | "idle" | "failed";
  failure: string | null;
  local_io_failed?: boolean;
  connected: { brand: string; connected_at_ms: number }[];
  custody: { held_bytes: number; waiting: boolean; full: boolean; failed?: boolean };
  // Some pages won't go into the journal. Never true for pages only waiting.
  removable?: boolean;
  stores: string[];
};
let latestBrowser: BrowserStatus | null = null;
let browserDiscard: "idle" | "confirm" | "busy" | "done" | "failed" = "idle";
let browserReopenBusy = false;
let browserReopenFailed = false;
let browserStoreFailure: string | null = null;
let exclusionsResetFailed = false;
let importReopenBusy = false;
type ObsidianStateName =
  | "off"
  | "checking"
  | "confirm"
  | "on"
  | "paused"
  | "waiting_for_journal_update"
  | "needs_attention";
type ObsidianAttention = "vault_unreadable" | "part_unreadable" | "storage";
type ObsidianRefusal = "not_a_vault" | "unusable_name";
type ObsidianStatus = {
  state: ObsidianStateName;
  vault: string | null;
  warning: { vault: string; device: string | null; last_synced_at: string | null } | null;
  last_checked_ms: number | null;
  waiting: number;
  first_sync: { found: number; sent: number } | null;
  not_on_device: number;
  too_large: number;
  attention: ObsidianAttention | null;
};
type ObsidianDocument = {
  v: number;
  status: ObsidianStatus;
  refusal?: ObsidianRefusal | null;
  failed?: boolean;
  /** The source is off, but that isn't saved yet. */
  choice_unsaved?: boolean;
};
type ObsidianVault = { name: string; path: string };
type UnsavedSource = "pause" | "folders" | "obsidian" | "screenshots";
let latestObsidian: ObsidianStatus | null = null;
type ScreenshotsSpan = "thirty_days" | "six_months" | "year" | "all" | "nothing";
type ScreenshotsStatus = {
  state: ScreenshotsStateName;
  folder: string | null;
  folder_line: string | null;
  folder_name: string | null;
  windows_folder: boolean;
  counting: boolean;
  count_failed: boolean;
  counts: Partial<Record<ScreenshotsSpan, number>> | null;
  span: ScreenshotsSpan;
  turned_back_on: boolean;
  backlog: { done: number; total: number } | null;
  waiting_for_journal: boolean;
  waiting: number;
  cant_come_in: number;
  unreadable: number;
  last_checked_ms: number | null;
  /** A choice the owner made here isn't saved yet. */
  choice_unsaved?: boolean;
};
type ScreenshotsDocument = { v: number; status: ScreenshotsStatus };
let latestScreenshots: ScreenshotsStatus | null = null;
let screenshotsBusy = false;
/** The span the owner picked in the chooser; the first choice is preselected. */
let screenshotsSpan: ScreenshotsSpan = "thirty_days";

let latestAgentSessions: AgentSessionsStatus = EMPTY_AGENT_SESSIONS_STATUS;
let hasHealthyAgentSessions = false;
let agentSessionsFetching = false;
const agentSessionsInFlight: Record<AgentSessionId, boolean> = {
  claude_code: false,
  codex: false,
};
const agentSessionsRpcError: Record<AgentSessionId, boolean> = {
  claude_code: false,
  codex: false,
};

let latestFolders: FoldersDocumentValue | null = null;
let foldersBusy = false;
let foldersFetching = false;
let foldersRefreshPending = false;
let selectedFolderId: string | null = null;
let folderSpan: FolderSpanName = "thirty_days";
let folderBringingOlder = false;
let folderPendingCheck: PathCheckResultValue | null = null;
let folderConfirmRemoveId: string | null = null;
let folderConfirmCloudId: string | null = null;
let folderConfirmSoftwareId: string | null = null;
const folderExpandedSoftwareIds = new Set<string>();
let folderPreviewLoadingId: string | null = null;
let folderPhotoOpenError: string | null = null;

type ImportReceiptOutcome = "arrived" | "completed" | "failed";

interface ImportReceipt {
  filename: string;
  import_id?: string | null;
  instance_id?: string;
  delivered_at_epoch_ms: number;
  outcome?: ImportReceiptOutcome;
}
interface ImportRow {
  id: string;
  name: string;
  state: ImportRowState;
  reason: string | null;
  retryable: boolean;
  may_have_reached: boolean;
  missing_copy: boolean;
  import_id?: string | null;
  reason_code?: string | null;
  review_kind?: string | null;
  review_expired?: boolean;
  added?: number;
  size?: number;
  bytes_sent?: number | null;
  bytes_total?: number | null;
  resumable?: boolean;
  phase?: ImportUploadPhase | null;
  can_cancel?: boolean;
}
interface ImportDocument {
  recent: string;
  recent_receipts?: ImportReceipt[];
  hold_reason?: string | null;
  rows: ImportRow[];
  intake: { copying: boolean; done: number; total: number; accepted: number; refused: { name: string; reason: string }[] } | null;
  interrupted: boolean;
  waiting: number;
  ready_to_review?: number;
  held_for_journal?: boolean;
  held_for_auth?: boolean;
  needs_owner: boolean;
  available: boolean;
}
let latestImport: ImportDocument | null = null;
let importActionError: string | null = null;
let latestImportDiscovery: ImportDiscoveryState | null = null;
let importDiscoveryBusy = false;
let importDiscoveryInFlight = 0;
let importDiscoveryCancelling = false;
let importDiscoveryActionSeq = 0;
let importDiscoveryError: string | null = null;
let importDiscoveryCancelled = false;
let importDiscoveryStoppedFolder: string | null = null;
let lastDiscoveryPairingKey: string | null = null;
let discoveryPairingGen = 0;
let lastDiscoverySeenKey: string | null = null;
let discoverySeenInFlightKey: string | null = null;
let discoveryImportVisibleCycle = false;
let discoveryEnterInFlight = false;
let discoveryFetchPending = false;
let discoveryFetchPromise: Promise<void> | null = null;
let latestTakeoutPhotos: TakeoutPhotosDocument | null = null;
let takeoutPhotosBusy = false;
let takeoutPhotosActionSeq = 0;
let takeoutPhotosFetchPending = false;
let takeoutPhotosFetchPromise: Promise<void> | null = null;

let obsidianFound: ObsidianVault[] = [];
let obsidianRefusal: ObsidianRefusal | null = null;
let obsidianBusy = false;
let remoteBinding = "";
let remoteDevices: OtherDevice[] = [];
let remoteRequest = 0;
let remotesCheckedBinding: string | null = null;
let sourceViewBinding = "";
let lastOpenDetail = false;

const OBSIDIAN_DISCOVERY_DISMISSED_KEY = "solstone.discovery.dismissed.obsidian";
const SOURCES_CATALOG_FRESH_MS = 15_000;
let sourcesCatalogBinding = "";
let sourcesCatalogState: AddMoreCatalogStatus = "unpaired";
let sourcesCatalogData: SourcesCatalogData | null = null;
let sourcesCatalogSelfCid: string | null = null;
let sourcesCatalogRequest = 0;
let sourcesCatalogFetchedAt = 0;
let sourcesCatalogInFlightBinding: string | null = null;

function isObsidianDiscoveryDismissed(): boolean {
  try {
    return localStorage.getItem(OBSIDIAN_DISCOVERY_DISMISSED_KEY) === "1";
  } catch {
    return false;
  }
}

function dismissObsidianDiscovery(): void {
  try {
    localStorage.setItem(OBSIDIAN_DISCOVERY_DISMISSED_KEY, "1");
  } catch {
    // Ignore storage quota / disabled storage errors.
  }
}

function visibleRemotes(dump: HealthDump): OtherDevice[] {
  const pairing = dump.sync.pairing;
  return pairing.phase === "paired" && pairing.binding === remoteBinding ? remoteDevices : [];
}

function remotesReadyFor(dump: HealthDump): boolean {
  const pairing = dump.sync.pairing;
  if (pairing.phase !== "paired") return true;
  return remotesCheckedBinding === (pairing.binding ?? "");
}

function remoteAtRest(): boolean {
  return latestObsidian?.state === "off" && !latestObsidian.vault && !obsidianWantsFolder;
}

function resetSourcesCatalogForPairing(dump: HealthDump | null): void {
  const paired = dump?.sync.pairing.phase === "paired";
  const binding = paired ? dump?.sync.pairing.binding ?? "" : "";
  if (binding === sourcesCatalogBinding && (paired || sourcesCatalogState === "unpaired")) return;
  sourcesCatalogRequest++;
  sourcesCatalogBinding = binding;
  sourcesCatalogData = null;
  sourcesCatalogSelfCid = null;
  sourcesCatalogFetchedAt = 0;
  sourcesCatalogInFlightBinding = null;
  sourcesCatalogState = paired ? "loading" : "unpaired";
}

function visibleCatalogStagedReviews(dump: HealthDump): StagedReviewSummary[] {
  const pairing = dump.sync.pairing;
  if (
    pairing.phase !== "paired" ||
    sourcesCatalogState !== "ok" ||
    !sourcesCatalogData ||
    sourcesCatalogBinding !== (pairing.binding ?? "")
  ) {
    return [];
  }
  return mergeStagedReviewsForImport(
    latestImport?.rows ?? [],
    sourcesCatalogData.waiting.staged_reviews ?? [],
  );
}

async function refreshSourcesCatalog(force = false): Promise<void> {
  const dump = latestHealth;
  if (!dump || dump.sync.pairing.phase !== "paired") {
    resetSourcesCatalogForPairing(dump);
    if (dump && canPatchAddMoreDesk(dump)) {
      patchAddMoreDesk(canPatchAddMoreDesk(dump)!, dump);
    }
    return;
  }
  const binding = dump.sync.pairing.binding ?? "";
  if (!force && sourcesCatalogInFlightBinding === binding) {
    return;
  }
  if (
    !force &&
    sourcesCatalogBinding === binding &&
    (sourcesCatalogState === "ok" || sourcesCatalogState === "unsupported") &&
    Date.now() - sourcesCatalogFetchedAt < SOURCES_CATALOG_FRESH_MS
  ) {
    return;
  }
  const request = ++sourcesCatalogRequest;
  sourcesCatalogInFlightBinding = binding;
  if (sourcesCatalogBinding !== binding || sourcesCatalogState !== "ok") {
    sourcesCatalogBinding = binding;
    sourcesCatalogState = "loading";
    const shell = canPatchAddMoreDesk(dump);
    if (shell) patchAddMoreDesk(shell, dump);
  }
  let outcome: SourcesCatalogOutcome | null = null;
  try {
    outcome = await invoke<SourcesCatalogOutcome | null>("sources_catalog");
  } catch {
    outcome = null;
  } finally {
    if (request === sourcesCatalogRequest) {
      sourcesCatalogInFlightBinding = null;
    }
  }
  if (request !== sourcesCatalogRequest) return;
  const current = latestHealth;
  const currentBinding = current?.sync.pairing.phase === "paired" ? current.sync.pairing.binding ?? "" : "";
  if (!current || currentBinding !== binding) return;

  const prevStagedKey = JSON.stringify(
    sourcesCatalogState === "ok" ? sourcesCatalogData?.waiting.staged_reviews ?? [] : [],
  );

  if (!outcome) {
    sourcesCatalogState = "offline";
    sourcesCatalogData = null;
    sourcesCatalogSelfCid = null;
  } else if (outcome.status === "ok") {
    if (outcome.binding !== binding) return;
    sourcesCatalogBinding = outcome.binding;
    sourcesCatalogState = "ok";
    sourcesCatalogData = outcome.catalog;
    sourcesCatalogSelfCid = outcome.self_cid ?? null;
    sourcesCatalogFetchedAt = Date.now();
  } else if (outcome.status === "unpaired") {
    sourcesCatalogState = "unpaired";
    sourcesCatalogData = null;
    sourcesCatalogSelfCid = null;
  } else if (outcome.status === "refused") {
    sourcesCatalogState = "refused";
    sourcesCatalogData = null;
    sourcesCatalogSelfCid = outcome.self_cid ?? null;
  } else if (outcome.status === "unsupported") {
    sourcesCatalogState = "unsupported";
    sourcesCatalogData = null;
    sourcesCatalogSelfCid = outcome.self_cid ?? null;
    sourcesCatalogFetchedAt = Date.now();
  } else {
    sourcesCatalogState = "offline";
    sourcesCatalogData = null;
    sourcesCatalogSelfCid = outcome.self_cid ?? null;
  }

  const nextStagedKey = JSON.stringify(
    sourcesCatalogState === "ok" ? sourcesCatalogData?.waiting.staged_reviews ?? [] : [],
  );

  // Patch + add more or import live in place without deferring behind search input focus.
  const addMoreShell = canPatchAddMoreDesk(current);
  if (addMoreShell) {
    patchAddMoreDesk(addMoreShell, current);
    return;
  }
  const importShell = canPatchImportDesk(current);
  if (importShell) {
    patchImportDesk(importShell, current);
    return;
  }
  if (deskPane === "addMore" || deskPane === "import" || prevStagedKey !== nextStagedKey) {
    requestRerender();
  }
}

async function refreshRemotes(
  refresh: "focus" | "detail" | "cached",
  shouldRerender = true,
): Promise<void> {
  const request = ++remoteRequest;
  const startBinding =
    latestHealth?.sync.pairing.phase === "paired" ? latestHealth.sync.pairing.binding ?? "" : "";
  let view: KnownSources | null;
  try { view = await invoke<KnownSources | null>("known_sources", {refresh}); } catch { view = null; }
  if (request !== remoteRequest) return;
  const binding = view?.binding ?? "";
  const devices = view ? otherDevices(view) : [];
  const checkedChanged = remotesCheckedBinding !== startBinding;
  remotesCheckedBinding = startBinding;
  const devicesChanged =
    binding !== remoteBinding || JSON.stringify(devices) !== JSON.stringify(remoteDevices);
  if (!devicesChanged && !checkedChanged) return;
  const hadDevices = remoteDevices.length > 0;
  const lostBinding = remoteBinding !== binding;
  remoteBinding = binding;
  remoteDevices = devices;
  if (!shouldRerender) return;
  if (latestHealth) {
    const addMoreShell = canPatchAddMoreDesk(latestHealth);
    if (addMoreShell) {
      patchAddMoreDesk(addMoreShell, latestHealth);
      return;
    }
  }
  if (hadDevices && (lostBinding || !devices.length)) rerender();
  else if (hadDevices || remoteDevices.length || (checkedChanged && obsidianFound.length > 0)) requestRerender();
}

let obsidianWantsFolder = false;
let obsidianFailed = false;
let obsidianUnsaved = false;
/** The sources whose unsaved choice has been announced, until it is saved. */
const unsavedAnnounced = new Set<UnsavedSource>();
let micDevices: MicDeviceRef[] = [];
let runningApps: RunningApp[] = [];
let titleDraft = "";

const ids = automationContract.automation_ids;
let root!: HTMLDivElement;
let narrowNav!: MediaQueryList;
let label = "settings";

const ROUTES: ReadonlyArray<{ route: Route; label: string; glyph: string }> = [
  { route: "home", label: t("windows.ui.home"), glyph: "\uE80F" },
  { route: "sources", label: t("windows.desktop.shared.app.sourcestitle"), glyph: "\uE8B3" },
  { route: "privacy", label: t("windows.ui.privacy"), glyph: "\uEA18" },
  { route: "journal", label: t("windows.desktop.shared.about.pendingsettingstab"), glyph: "\uE753" },
  { route: "shortcut", label: t("windows.ui.shortcut"), glyph: "\uE765" },
  { route: "storage", label: t("windows.ui.storage"), glyph: "\uE8B7" },
  { route: "updates", label: t("windows.desktop.shared.settings.updates"), glyph: "\uE777" },
  { route: "help", label: t("windows.desktop.shared.settings.help"), glyph: "\uE897" },
];

let logHelp: HTMLElement | null = null;

const NATIVE_FEEL_CSS = `
:root {
  color-scheme: light dark;
  --fg: rgba(0,0,0,0.886);
  --fg-subtle: rgba(0,0,0,0.60);
  --muted: rgba(0,0,0,0.45);
  --bg: rgba(249,249,249,0.80);
  --bg-input: #ffffff;
  --border: rgba(0,0,0,0.0803);
  --border-subtle: rgba(0,0,0,0.06);
  --accent: #0067c0;
  --accent-fg: #ffffff;
  --accent-busy: rgba(0,103,192,0.55);
  --accent-subtle: rgba(0,103,192,0.10);
  --danger: #c42b1c;
  --fill: rgba(0,0,0,0.045);
  --radius-control: 4px;
  --radius-card: 8px;
  --dur-fast: 83ms;
  --ease-standard: cubic-bezier(0,0,0,1);
  --overlay-hover: rgba(0,0,0,0.037);
	  --overlay-pressed: rgba(0,0,0,0.024);
	  --accent-overlay-hover: rgba(255,255,255,0.10);
	  --accent-overlay-pressed: rgba(0,0,0,0.06);
	  --rail-w: 200px;
	}

@media (prefers-color-scheme: dark) {
  :root {
    --fg: #ffffff;
    --fg-subtle: rgba(255,255,255,0.606);
    --muted: rgba(255,255,255,0.50);
    --bg: rgba(32,32,32,0.80);
    --bg-input: #2b2b2b;
    --border: rgba(255,255,255,0.10);
    --border-subtle: rgba(255,255,255,0.07);
    --accent: #60cdff;
    --accent-fg: #000000;
    --accent-busy: rgba(96,205,255,0.45);
    --accent-subtle: rgba(96,205,255,0.14);
    --danger: #ff99a4;
    --fill: rgba(255,255,255,0.065);
    --radius-control: 4px;
    --radius-card: 8px;
    --overlay-hover: rgba(255,255,255,0.045);
    --overlay-pressed: rgba(255,255,255,0.030);
  }
}

@supports (color: AccentColor) {
  :root {
    --accent: AccentColor;
    --accent-fg: AccentColorText;
  }
}

html,
body {
  margin: 0;
  height: 100%;
  overflow: hidden;
  overscroll-behavior: none;
  background: transparent;
}

body {
  font-family: "Segoe UI Variable Text", "Segoe UI Variable", "Segoe UI", system-ui, sans-serif;
  color: var(--fg);
  user-select: none;
  -webkit-user-select: none;
  cursor: default;
}

/* Korean is written with spaces, so a line ends at one and never inside a word.
   Only a run too long for its line breaks. */
:root:lang(ko) {
  word-break: keep-all;
  overflow-wrap: break-word;
}

/* Keep HTML hidden authoritative over author display rules. */
[hidden] {
  display: none !important;
}

#app {
  height: 100vh;
  min-height: 100vh;
  overflow-y: auto;
  overscroll-behavior: none;
  background: var(--bg);
  color: var(--fg);
  scrollbar-width: thin;
}

button,
input,
textarea,
select {
  font: inherit;
}

input[type="checkbox"] {
  accent-color: var(--accent);
}

input,
textarea {
  user-select: text;
  -webkit-user-select: text;
  cursor: text;
}

.log-help p { font-size: 13px; line-height: 1.5; color: var(--fg-subtle); }
.log-help button {
  padding: 6px 12px;
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  background: var(--fill);
  color: var(--fg);
  cursor: pointer;
}
.log-help button:disabled { color: var(--muted); cursor: default; }
.log-help textarea {
  padding: 8px;
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  background: var(--surface);
  color: var(--fg);
  margin-bottom: 12px;
}

.fluent-control:not(:disabled):hover {
  box-shadow: inset 0 0 0 999px var(--overlay-hover);
}

.fluent-control:not(:disabled):active {
  box-shadow: inset 0 0 0 999px var(--overlay-pressed);
}

.fluent-accent:not(:disabled):hover {
  box-shadow: inset 0 0 0 999px var(--accent-overlay-hover);
}

.fluent-accent:not(:disabled):active {
  box-shadow: inset 0 0 0 999px var(--accent-overlay-pressed);
}

/* Decouple Sol Orange button fills from system AccentColorText so accent CTAs
   always stay dark-on-Sol-Orange across Light and Dark in desktop & setup shells. */
.desk-shell button.fluent-accent:not(:disabled),
.setup-frame button.fluent-accent:not(:disabled) {
  background: #E8913A !important;
  border-color: #E8913A !important;
  color: #1A1A1A !important;
}

.desk-shell button.fluent-accent:not(:disabled):hover,
.setup-frame button.fluent-accent:not(:disabled):hover,
.desk-shell button.fluent-accent:not(:disabled):active,
.setup-frame button.fluent-accent:not(:disabled):active {
  background: #DB8330 !important;
  border-color: #DB8330 !important;
  box-shadow: none !important;
}

button:focus-visible,
input:focus-visible,
textarea:focus-visible,
select:focus-visible,
a:focus-visible,
[tabindex]:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}

::selection {
  background: var(--accent);
  color: var(--accent-fg);
}

.selectable {
  user-select: text;
  -webkit-user-select: text;
  cursor: text;
}

	.scroll-surface {
	  scrollbar-width: thin;
	}

	.settings-shell {
	  position: relative;
	  display: grid;
	  grid-template-columns: var(--rail-w) minmax(0, 1fr);
	  height: 100%;
	  min-height: 0;
	  overflow: hidden;
	}

	.settings-scrim {
	  display: none;
	}

	.settings-rail {
	  min-height: 0;
	  overflow-y: auto;
	  border-right: 1px solid var(--border);
	  background: color-mix(in srgb, var(--bg) 92%, transparent);
	  padding: 14px 10px;
	  box-sizing: border-box;
	  scrollbar-width: thin;
	}

	.settings-rail-title {
	  padding: 4px 10px 14px;
	  font-size: 18px;
	  font-weight: 700;
	}

	.settings-nav-item {
	  position: relative;
	  display: flex;
	  align-items: center;
	  gap: 10px;
	  width: 100%;
	  min-height: 36px;
	  padding: 8px 10px;
	  border: 1px solid transparent;
	  border-radius: var(--radius-control);
	  background: transparent;
	  color: var(--fg);
	  font-size: 13px;
	  text-align: left;
	  cursor: pointer;
	}

	.settings-nav-item[aria-current="page"] {
	  background: var(--accent-subtle);
	}

	.settings-nav-item[aria-current="page"]::before {
	  content: "";
	  position: absolute;
	  left: 0;
	  top: 7px;
	  bottom: 7px;
	  width: 3px;
	  border-radius: 0 2px 2px 0;
	  background: var(--accent);
	}

	.settings-nav-glyph,
	.settings-hamburger-glyph {
	  font-family: "Segoe Fluent Icons", "Segoe MDL2 Assets", sans-serif;
	  font-size: 16px;
	  line-height: 1;
	}

	.settings-nav-glyph {
	  width: 20px;
	  flex: 0 0 20px;
	  text-align: center;
	}

	.settings-pane {
	  min-width: 0;
	  height: 100%;
	  overflow-y: auto;
	  scrollbar-width: thin;
	}

	.settings-pane-frame {
	  box-sizing: border-box;
	  width: 100%;
	  max-width: 720px;
	  margin: 0 auto;
	  padding: 24px;
	}

	.settings-pane-topbar {
	  display: flex;
	  align-items: center;
	  gap: 10px;
	  margin: 0 0 14px;
	}

	.settings-pane-title {
	  margin: 0;
	  font-size: 22px;
	  font-weight: 700;
	  line-height: 1.25;
	}

	.settings-hamburger {
	  display: none;
	  align-items: center;
	  justify-content: center;
	  width: 34px;
	  height: 34px;
	  padding: 0;
	  border: 1px solid var(--border);
	  border-radius: var(--radius-control);
	  background: var(--fill);
	  color: var(--fg);
	  cursor: pointer;
	}

	.settings-route-content {
	  min-width: 0;
	}

	.settings-home {
	  display: grid;
	  gap: 16px;
	}

	.settings-status-strip {
	  display: grid;
	  gap: 8px;
	  padding: 14px 16px;
	  border: 1px solid var(--border);
	  border-radius: var(--radius-card);
	  background: var(--bg-input);
	}

	.settings-status-line,
	.settings-status-button {
	  display: grid;
	  grid-template-columns: 116px minmax(0, 1fr);
	  gap: 12px;
	  align-items: center;
	  min-height: 30px;
	  font-size: 13px;
	}

	.settings-status-button {
	  /* Pull the button's own padding and border outside the strip, so its label
	     lines up with the plain rows above and below it. */
	  width: calc(100% + 14px);
	  margin-inline: -7px;
	  padding-inline: 6px;
	  border: 1px solid transparent;
	  border-radius: var(--radius-control);
	  background: transparent;
	  color: var(--fg);
	  text-align: left;
	  cursor: pointer;
	}

	.settings-status-label {
	  color: var(--fg-subtle);
	}

	.settings-status-value {
	  min-width: 0;
	  overflow-wrap: anywhere;
	}

	.settings-card-grid {
	  display: grid;
	  grid-template-columns: repeat(2, minmax(0, 1fr));
	  gap: 12px;
	}

	.settings-card {
	  display: grid;
	  gap: 12px;
	  align-content: start;
	  min-width: 0;
	  padding: 15px;
	  border: 1px solid var(--border);
	  border-radius: var(--radius-card);
	  background: var(--fill);
	}

	.settings-card-title {
	  margin: 0;
	  font-size: 12px;
	  font-weight: 600;
	  color: var(--fg-subtle);
	}

	.settings-card-glance {
	  min-width: 0;
	  font-size: 13px;
	  overflow-wrap: anywhere;
	}

	.settings-card-action {
	  align-self: end;
	}

	@media (max-width: 719px) {
	  .settings-shell {
	    grid-template-columns: minmax(0, 1fr);
	  }

	  .settings-pane-frame {
	    padding: 12px;
	  }

	  .settings-hamburger {
	    display: inline-flex;
	    flex: 0 0 auto;
	  }

	  .settings-rail {
	    position: absolute;
	    inset: 0 auto 0 0;
	    z-index: 3;
	    width: min(280px, calc(100% - 48px));
	    visibility: hidden;
	    transform: translateX(-100%);
	    transition: transform var(--dur-fast) var(--ease-standard), visibility var(--dur-fast) var(--ease-standard);
	  }

	  .settings-shell[data-pane-open="true"] .settings-rail {
	    visibility: visible;
	    transform: translateX(0);
	  }

	  .settings-scrim {
	    display: block;
	    position: absolute;
	    inset: 0;
	    z-index: 2;
	    background: rgba(0,0,0,0.32);
	    opacity: 0;
	    visibility: hidden;
	    transition: opacity var(--dur-fast) var(--ease-standard), visibility var(--dur-fast) var(--ease-standard);
	  }

	  .settings-shell[data-pane-open="true"] .settings-scrim {
	    opacity: 1;
	    visibility: visible;
	  }

	  .settings-card-grid {
	    grid-template-columns: minmax(0, 1fr);
	  }

	  .settings-status-line,
	  .settings-status-button {
	    grid-template-columns: 92px minmax(0, 1fr);
	  }
	}

	@media (prefers-reduced-motion: no-preference) {
	  .fluent-control,
	  .fluent-accent,
	  .settings-nav-item,
	  .settings-status-button,
	  .settings-hamburger {
	    transition: box-shadow var(--dur-fast) var(--ease-standard);
	  }

  @keyframes update-indeterminate {
    0% { left: -35%; }
    100% { left: 100%; }
  }
}
`;

function isTextEntryTarget(target: EventTarget | null): boolean {
  return target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement;
}

// True while the owner is mid-interaction with a control a full rerender would
// disrupt: an open native <select> popup (the picker / frequency
// dropdowns), in-progress text entry, a held press, or hotkey capture. Distinct from
// isTextEntryTarget — it reads document.activeElement and includes <select>.
function isInteractiveControlActive(): boolean {
  const active = document.activeElement;
  return (
    active instanceof HTMLSelectElement ||
    (active instanceof HTMLInputElement && active.type !== "checkbox" && active.type !== "radio") ||
    active instanceof HTMLTextAreaElement ||
    hotkeyCapturing ||
    deckArranging ||
    controlPressed
  );
}

/** Whether this redraw waits for the press under way. It runs when the press ends. */
function waitsForPress(): boolean {
  if (controlPressed) redrawAfterPress = true;
  return controlPressed;
}

function endPressIn(ms: number): void {
  clearTimeout(pressTimer);
  pressTimer = window.setTimeout(endPress, ms);
}

function endPress(): void {
  clearTimeout(pressTimer);
  if (!controlPressed) return;
  controlPressed = false;
  // The click's own handler goes first.
  window.setTimeout(() => {
    if (controlPressed) return;
    if (redrawAfterPress) rerender();
    else if (pendingRerender) requestRerender();
  }, 0);
}

function startsPress(event: PointerEvent): boolean {
  const target = event.target;
  if (event.button !== 0 || !(target instanceof Element)) return false;
  const typed = target.closest("select, textarea, input");
  if (typed && !typed.matches("[type=checkbox], [type=radio]")) return false;
  return target.closest("button, a, summary, label, input") !== null;
}

/** Keyboard presses never come through here. */
function watchPresses(): void {
  const release = (event: PointerEvent) => {
    if (!controlPressed || pressReleased) return;
    pressReleased = true;
    endPressIn(event.pointerType === "mouse" ? 0 : TAP_CLICK_MS);
  };
  window.addEventListener("pointerdown", (event) => {
    if (!startsPress(event)) return;
    controlPressed = true;
    pressReleased = false;
    endPressIn(PRESS_LIMIT_MS);
  }, true);
  window.addEventListener("pointerup", release, true);
  // Moving with nothing held means the release went to another window.
  window.addEventListener("pointermove", (event) => {
    if (event.buttons === 0) release(event);
  }, true);
  window.addEventListener("pointercancel", endPress, true);
  window.addEventListener("click", (event) => {
    // A summary's details says it opened in an event of its own, after the click.
    if (event.target instanceof Element && event.target.closest("summary")) endPressIn(TAP_CLICK_MS);
    else endPress();
  }, true);
  window.addEventListener("toggle", () => {
    if (pressReleased) endPress();
  }, true);
  // A first press brings this window forward, and focus can flicker on the way.
  window.addEventListener("blur", () => {
    window.setTimeout(() => {
      if (!document.hasFocus()) endPress();
    }, TAP_CLICK_MS);
  });
}

function settingsShell(): HTMLElement | null {
  return document.querySelector<HTMLElement>(".settings-shell");
}

function openNavOverlay(): void {
  const shell = settingsShell();
  if (!shell) {
    return;
  }
  shell.dataset.paneOpen = "true";
  const hamburger = document.querySelector<HTMLElement>(".settings-hamburger");
  if (hamburger) {
    hamburger.setAttribute("aria-expanded", "true");
    hamburger.setAttribute("aria-label", t("windows.ui.closenavigation"));
  }
  document.querySelector<HTMLElement>(".settings-rail .settings-nav-item")?.focus();
}

function closeNavOverlay(returnFocusToHamburger = false): void {
  const shell = settingsShell();
  if (!shell) {
    return;
  }
  const wasOpen = navOverlayOpen(shell);
  shell.dataset.paneOpen = "false";
  const hamburger = document.querySelector<HTMLElement>(".settings-hamburger");
  if (hamburger) {
    hamburger.setAttribute("aria-expanded", "false");
    hamburger.setAttribute("aria-label", t("windows.ui.opennavigation"));
  }
  if (returnFocusToHamburger && wasOpen) {
    hamburger?.focus();
  }
}

function navOverlayOpen(shell: HTMLElement): boolean {
  return shell.dataset.paneOpen === "true";
}

function text(tag: keyof HTMLElementTagNameMap, value: string): HTMLElement {
  const node = document.createElement(tag);
  node.textContent = value;
  return node;
}

function automation(node: HTMLElement, id: string): HTMLElement {
  node.dataset.automationId = id;
  return node;
}

function selectable(node: HTMLElement): HTMLElement {
  node.classList.add("selectable");
  return node;
}

function section(title: string): HTMLElement {
  const node = document.createElement("section");
  node.style.padding = "18px 20px";
  node.style.borderBottom = "1px solid var(--border)";

  const heading = text("h2", title);
  heading.style.margin = "0 0 12px";
  heading.style.fontSize = "13px";
  heading.style.fontWeight = "700";
  heading.style.letterSpacing = "0";
  heading.style.color = "var(--fg-subtle)";
  node.append(heading);

  return node;
}

function valueRow(labelText: string, value: HTMLElement): HTMLDivElement {
  const row = document.createElement("div");
  row.className = "value-row";
  row.style.display = "grid";
  row.style.gridTemplateColumns = "132px minmax(0, 1fr)";
  row.style.gap = "12px";
  row.style.alignItems = "start";
  row.style.minHeight = "30px";
  row.style.padding = "7px 0";

  const labelNode = text("div", labelText);
  labelNode.style.color = "var(--fg-subtle)";
  labelNode.style.fontSize = "13px";
  value.style.fontSize = "13px";
  value.style.overflowWrap = "anywhere";
  row.append(labelNode, value);
  return row;
}

// ── Settings experience vocabulary ───────────────────────────────────────────
// The within-section building blocks the Updates pass established (orienting
// caption → subhead → helper caption → trust footnote) so every Settings
// section reads as a status/control surface, not a flat label:value table.

// An orienting line under a section heading or a subhead (the macOS GroupBox caption).
function helpCaption(value: string): HTMLElement {
  const d = text("div", value);
  d.style.color = "var(--fg-subtle)";
  d.style.fontSize = "12px";
  d.style.lineHeight = "1.45";
  d.style.margin = "0 0 8px";
  return d;
}

// A group label within a section (e.g. "device priority", "your shortcut").
function subheadLabel(value: string): HTMLElement {
  const d = text("div", value);
  d.style.fontSize = "12px";
  d.style.fontWeight = "600";
  d.style.color = "var(--fg-subtle)";
  d.style.margin = "14px 0 4px";
  return d;
}

// A trailing caption beneath a control (the macOS "changes take effect…" line).
function microCaption(value: string): HTMLElement {
  const d = text("div", value);
  d.style.color = "var(--fg-subtle)";
  d.style.fontSize = "12px";
  d.style.lineHeight = "1.4";
  d.style.margin = "4px 0 0";
  return d;
}

function pill(label: string, severity: Severity): HTMLElement {
  const colors: Record<Severity, { text: string; bg: string; border: string }> = {
    ok: {
      text: "var(--accent)",
      bg: "var(--accent-subtle)",
      border: "1px solid var(--accent)",
    },
    neutral: {
      text: "var(--fg-subtle)",
      bg: "var(--fill)",
      border: "1px solid var(--border)",
    },
    attention: {
      text: "var(--danger)",
      bg: "var(--fill)",
      border: "1px solid var(--danger)",
    },
  };

  const chip = document.createElement("span");
  const color = colors[severity];
  chip.style.display = "inline-flex";
  chip.style.alignItems = "center";
  chip.style.width = "fit-content";
  chip.style.maxWidth = "100%";
  chip.style.boxSizing = "border-box";
  chip.style.fontSize = "12px";
  chip.style.fontWeight = "500";
  chip.style.lineHeight = "1.35";
  chip.style.padding = "2px 9px";
  chip.style.borderRadius = "999px";
  chip.style.color = color.text;
  chip.style.background = color.bg;
  chip.style.border = color.border;

  const value = text("span", label);
  value.style.minWidth = "0";
  value.style.overflowWrap = "anywhere";
  chip.append(value);
  return chip;
}

function phaseLabel(phase: AppPhase): string {
  switch (phase) {
    case "idle":
      return t("windows.ui.idle");
    case "starting":
      return t("windows.tray.starting");
    case "observing":
      return t("windows.desktop.shared.app.settingsdiagnosticson");
    case "paused":
      return t("windows.ui.pausedxa7a9dc5b");
    case "error":
      return t("windows.desktop.shared.copy.settingstabattentiona11y");
  }
}

function isAccessDenied(report: SourceReport | undefined): boolean {
  return report?.status === "faulted" && (report.reason === "access_denied" || report.reason === "AccessDenied");
}

function isPolicyUnavailable(report: SourceReport | undefined): boolean {
  return (
    report?.status === "faulted" &&
    (report.reason === "policy_unavailable" || report.reason === "PolicyUnavailable")
  );
}

const NO_MICROPHONE_LINE =
  t("windows.ui.nomicrophoneisavailableconnectorenableoneinwindo");
const NO_OUTPUT_LINE =
  t("windows.ui.nosoundoutputisavailableconnectorenableoneinwind");
const ACCESS_DENIED_LINE = t("windows.ui.accesswasdeniedcheckwindowspermissionsfor");
const NO_MICROPHONE_TILE = t("windows.ui.nomicrophonefound");
const NO_OUTPUT_TILE = t("windows.ui.nosoundoutputfound");
const ACCESS_DENIED_TILE = t("windows.ui.accesswasdenied");
const BROWSER_TILE_SETUP = t("windows.ui.addthesolstoneextension");
const OBSIDIAN_TILE_SETUP = t("windows.ui.chooseafolder");

// A source's raw fault detail is a diagnostic for logs and the health dump;
// the pill carries only the status word.
function sourcePill(
  status: "off" | "paused" | "on" | "unavailable" | "error" | null,
  needsPermission = false,
): HTMLElement {
  if (status === null) {
    const el = document.createElement("span");
    el.classList.add("source-status");
    return el;
  }
  const severity: Severity =
    status === "on" ? "ok" : status === "error" || status === "unavailable" ? "attention" : "neutral";
  const word = status === "unavailable" && needsPermission ? t("windows.ui.needspermission") : stateWord(status);
  const el = pill(word, severity);
  el.style.flexShrink = "0";
  el.style.whiteSpace = "nowrap";
  el.style.maxWidth = "100%";
  el.dataset.status = status;
  return el;
}

function sourceSaveFailureMessage(failure: FailedSourceWrite, switchOn: boolean): string {
  if (switchOn) return t("windows.local.save");
  return failure.attempted
    ? t("windows.ui.couldnotsaveturningthisonitstaysofftryagain")
    : t("windows.ui.couldnotsaveturningthisoffitisoffnowbutmayturnon");
}

function sourceByKind(dump: HealthDump, kind: SourceKind): SourceReport | undefined {
  return dump.sources.find((source) => source.kind === kind);
}

function failedPairingLabel(detail: string | null | undefined): string {
  switch (detail) {
    case "pair_link":
      return t("windows.ui.thatpairinglinkisntonethe");
    case "relay_pair_window_closed":
    case "pair_window_closed":
    case "http_410":
      return t("windows.ui.thepairingwindowclosedgetanew");
    case "io":
      return t("windows.ui.thisdeviceisntonanetwork");
    case "relay_unpaid":
      return t("windows.ui.couldntreachyourjournaloveryour");
    case "journal_refused":
      return t("windows.ui.thispccantconnecttoyour");
    case "storage_unavailable":
      return t("windows.pair.storagebody");
    default:
      return t("windows.ui.pairingdidntgothroughgeta");
  }
}

function markTextForm(mark: MarkRenderSpec | null | undefined): string {
  if (!mark) {
    return t("windows.ui.markunavailable");
  }
  return `${mark.words[0].toLowerCase()}\u00B7${mark.words[1].toLowerCase()}`;
}

// journal_label stays on the dump for compatibility and is never rendered.
function pairingPhaseLabel(pairing: PairingState): string {
  switch (pairing.detail) {
    case "keyed_unavailable":
      return t("windows.ui.text", { "name": String(MIGRATION_COPY["migration.storage_unavailable.title"]), "value2": String(MIGRATION_COPY["migration.storage_unavailable.body"]) });
    case "keyed_disconnect_failed": return t("windows.pair.disconnectfailed");
    case "keyed_checking": return t("windows.pair.checking");
    case "keyed_unfinished": return t("windows.pair.unfinished");
    case "keyed_retained": return t("windows.pair.unknown");
    case "keyed_mismatch": return t("windows.pair.mismatch");
    case "keyed_invalid": return t("windows.pair.invalid");
    case "keyed_interrupted": return t("windows.pair.interrupted");
    case "keyed_local_failed": return t("windows.pair.localfail");
    case "keyed_local_mismatch": return t("windows.pair.localmismatch");
    case "keyed_ended": return t("windows.pair.ended");
  }
  switch (pairing.phase) {
    case "not_paired":
      return t("windows.desktop.shared.app.notpaired");
    case "pairing":
      return t("windows.ui.textcontent2");
    case "awaiting_confirmation":
      return pairing.finish_connecting
        ? t("windows.ui.finishconnectingtoyourjournal")
        : t("windows.ui.waitingforyoutoconfirmyourjournalsmark");
    case "paired":
      return t("windows.ui.pairedwith", { "value": String(markTextForm(pairing.mark)) });
    case "failed":
      return failedPairingLabel(pairing.detail);
  }
}

function presentedPairing(pairing: PairingState): PairingState {
  if (pairingBusy && pairing.phase === "awaiting_confirmation" && !pairing.finish_connecting) {
    return { ...pairing, phase: "pairing" };
  }
  return pairing;
}

function formatStorageBytes(bytes: number): string {
  const units = ["bytes", "KB", "MB", "GB", "TB"];
  let value = Math.max(0, bytes);
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  const rendered = unit === 0
    ? number(Math.floor(value), { useGrouping: false })
    : number(Number(value.toFixed(1)), { minimumFractionDigits: 1, maximumFractionDigits: 1, useGrouping: false });
  switch (unit) {
    case 0: return t("windows.ui.arg0bytes", { "arg0": rendered });
    case 1: return t("windows.ui.arg0kbx75b11ba1", { "arg0": rendered });
    case 2: return t("windows.ui.arg0mbxff882f00", { "arg0": rendered });
    case 3: return t("windows.ui.arg0gb", { "arg0": rendered });
    case 4: return t("windows.ui.arg0tb", { "arg0": rendered });
    default: return rendered;
  }
}

function storageRow(storage: StorageInfo | null): HTMLElement {
  const value = document.createElement("div");
  value.style.display = "flex";
  value.style.flexWrap = "wrap";
  value.style.gap = "8px";
  value.style.alignItems = "start";

  const pathWrap = document.createElement("div");
  pathWrap.style.minWidth = "0";
  pathWrap.style.flex = "1 1 160px";
  pathWrap.append(
    selectable(
      automation(
        text("div", storage ? storage.root : t("windows.ui.notavailable")),
        ids["settings.status.segmentDir"],
      ),
    ),
  );
  if (storage && storage.bytes !== null) {
    pathWrap.append(microCaption(t("windows.ui.storedlocally", { "value": String(formatStorageBytes(storage.bytes)) })));
  }

  value.append(
    pathWrap,
    actionButton(t("windows.ui.openfolder"), undefined, true, () => void invoke("open_storage_folder")),
  );
  return valueRow(t("windows.ui.storedonthispc"), value);
}

function syncRow(dump: HealthDump): HTMLElement {
  const label = presentedPairing(dump.sync.pairing).phase === "not_paired"
    ? t("windows.ui.label")
    : syncSummary(dump);

  return valueRow(
    t("windows.ui.journalsync"),
    selectable(automation(text("div", label), ids["settings.status.upload.state"])),
  );
}

function renderJournalOpenSection(dump: HealthDump): HTMLElement {
  const pane = section(t("windows.desktop.shared.copy.setupjournalcardheading"));
  const pairing = presentedPairing(dump.sync.pairing);

  if (pairing.phase === "awaiting_confirmation") {
    pane.append(
      automation(
        text("div", pairing.finish_connecting ? pairingPhaseLabel(pairing) : t("windows.ui.confirmyourjournalsmarktoopen")),
        ids["settings.journal.unavailable"],
      ),
    );
    return pane;
  }

  if (pairing.phase !== "paired") {
    journalOpenError = false;
    pane.append(
      automation(
        text("div", t("windows.ui.pairthispctoyourjournalto")),
        ids["settings.journal.unavailable"],
      ),
    );
    return pane;
  }

  const row = document.createElement("div");
  row.style.display = "flex";
  row.style.flexWrap = "wrap";
  row.style.alignItems = "center";
  row.style.gap = "10px";
  row.style.padding = "7px 0";

  const error = text("div", t("windows.ui.couldntopenyourjournaltryagain"));
  error.style.color = "var(--danger)";
  error.style.fontSize = "12px";
  error.hidden = !journalOpenError;

  const button = actionButton(t("windows.desktop.shared.copy.settingsjournalopen"), ids["settings.journal.open"], true, async () => {
    try {
      await invoke("open_journal");
      journalOpenError = false;
      error.hidden = true;
    } catch {
      journalOpenError = true;
      error.hidden = false;
    }
  });

  row.append(button, error);
  pane.append(row);
  return pane;
}

function migrationCard(): HTMLDivElement {
  const card = document.createElement("div");
  card.classList.add("fluent-card");
  card.style.display = "grid";
  card.style.gap = "10px";
  card.style.marginTop = "12px";
  card.style.padding = "14px";
  card.style.border = "1px solid var(--border)";
  card.style.borderRadius = "var(--radius-control)";
  card.style.background = "var(--fill)";
  return card;
}

function migrationHeading(card: HTMLElement, key: MigrationCopyKey, values?: Record<string, string>): void {
  const heading = migrationText("h3", key, values);
  heading.style.margin = "0";
  heading.style.fontSize = "14px";
  heading.style.fontWeight = "650";
  card.append(heading);
}

function migrationBody(card: HTMLElement, key: MigrationCopyKey, values?: Record<string, string>): void {
  const body = migrationText("p", key, values);
  body.style.margin = "0";
  body.style.fontSize = "12px";
  body.style.color = "var(--fg-subtle)";
  body.style.lineHeight = "1.45";
  card.append(body);
}

function migrationActions(card: HTMLElement, ...buttons: HTMLButtonElement[]): void {
  const row = document.createElement("div");
  row.style.display = "flex";
  row.style.flexWrap = "wrap";
  row.style.justifyContent = "flex-end";
  row.style.gap = "8px";
  row.append(...buttons);
  card.append(row);
}

function renderMigrationIssue(issue: MigrationUiIssue): HTMLElement {
  const card = migrationCard();
  const retry = (key: MigrationCopyKey, action: () => void) => migrationAction(key, action);
  switch (issue) {
    case "offline":
      migrationHeading(card, "migration.offline.title");
      migrationBody(card, "migration.offline.body");
      migrationActions(card, retry("migration.offline.action", () => void refreshMigrationState(true)));
      break;
    case "unsupported":
      migrationHeading(card, "migration.unsupported.title");
      migrationBody(card, "migration.unsupported.body");
      migrationActions(card, retry("migration.unsupported.action", () => void refreshMigrationState(true)));
      break;
    case "storage_unavailable":
      migrationHeading(card, "migration.storage_unavailable.title");
      migrationBody(card, "migration.storage_unavailable.body");
      migrationActions(
        card,
        retry("migration.storage_unavailable.action", () => {
          migrationShowDetails = !migrationShowDetails;
          requestRerender();
        }),
      );
      if (migrationShowDetails) {
        const details = text("code", issue);
        details.dataset.migrationIssue = issue;
        card.append(details);
      }
      break;
    case "decision_refused":
      migrationHeading(card, "migration.decision_refused.title");
      migrationBody(card, "migration.decision_refused.body");
      migrationActions(
        card,
        retry("migration.decision_refused.action", () => {
          migrationShowDetails = !migrationShowDetails;
          requestRerender();
        }),
      );
      if (migrationShowDetails) {
        const details = text("code", issue);
        details.dataset.migrationIssue = issue;
        card.append(details);
      }
      break;
    case "target_missing":
      migrationHeading(card, "migration.target_missing.title");
      migrationBody(card, "migration.target_missing.body");
      migrationActions(
        card,
        retry("migration.target_missing.action", () => {
          latestMigration = {
            migration: latestMigration?.migration ?? null,
            issue: null,
          };
          migrationFlow = "picker";
          void loadMigrationDevices();
          requestRerender();
        }),
      );
      break;
    case "key_refused":
      migrationHeading(card, "migration.key_refused.title");
      migrationBody(card, "migration.key_refused.body");
      migrationActions(
        card,
        retry("migration.key_refused.action", () => {
          document.querySelector<HTMLInputElement>(`[data-automation-id="${ids["settings.pairing.input"]}"]`)?.focus();
        }),
      );
      break;
  }
  return card;
}

function migrationPendingRow(card: HTMLElement): void {
  const row = document.createElement("div");
  row.style.display = "flex";
  row.style.justifyContent = "space-between";
  row.style.gap = "12px";
  const labelNode = migrationText("span", "migration.pending.row");
  const valueNode = migrationText("span", "migration.pending.value");
  row.append(labelNode, valueNode);
  card.append(row);
}

function renderMigrationFlow(): HTMLElement {
  const card = migrationCard();
  if (migrationFlow === "picker") {
    migrationHeading(card, "migration.picker.title");
    if (migrationDevicesBusy) {
      migrationHeading(card, "migration.preparing.title");
    } else if (migrationListUnavailable) {
      migrationHeading(card, "migration.list_unavailable.title");
      migrationBody(card, "migration.list_unavailable.body");
      migrationActions(
        card,
        migrationAction("migration.list_unavailable.action", () => void loadMigrationDevices()),
      );
    } else {
      const choices = latestMigrationDevices ?? [];
      if (choices.length === 0) {
        const empty = migrationText("p", "migration.picker.empty");
        empty.style.margin = "0";
        card.append(empty);
      }
      const list = document.createElement("div");
      list.setAttribute("role", "list");
      list.style.display = "grid";
      list.style.gap = "6px";
      for (const device of choices) {
        const button = document.createElement("button");
        button.type = "button";
        button.setAttribute("role", "listitem");
        button.textContent = device.display_label;
        button.dataset.migrationAction = "select_device";
        button.setAttribute("aria-pressed", String(selectedMigrationDevice?.cid === device.cid));
        button.classList.add("fluent-control");
        button.style.textAlign = "left";
        button.onclick = () => {
          selectedMigrationDevice = device;
          migrationFlow = "confirm";
          requestRerender();
        };
        list.append(button);
      }
      card.append(list);
    }
    migrationActions(
      card,
      migrationAction("migration.picker.cancel", () => {
        migrationFlow = "replace_offer";
        selectedMigrationDevice = null;
        requestRerender();
      }),
    );
    return card;
  }

  if (migrationFlow === "confirm") {
    migrationHeading(
      card,
      selectedMigrationDevice
        ? "migration.replace_confirm.title"
        : "migration.replace_confirm.title_fallback",
      selectedMigrationDevice
        ? { selected_device_label: selectedMigrationDevice.display_label }
        : undefined,
    );
    migrationBody(card, "migration.replace_confirm.body");
    migrationActions(
      card,
      migrationAction("migration.replace_confirm.cancel", () => {
        migrationFlow = "picker";
        requestRerender();
      }),
      migrationAction("migration.replace_confirm.replace", () => {
        const cid = selectedMigrationDevice?.cid;
        if (cid) void submitMigrationDecision("replace_device", cid);
      }),
    );
    return card;
  }

  migrationHeading(card, "migration.replace_offer.title");
  migrationBody(card, "migration.replace_offer.body");
  migrationActions(
    card,
    migrationAction("migration.replace_offer.defer", () => void dismissMigrationOffer()),
    migrationAction("migration.replace_offer.keep", () => void submitMigrationDecision("new_device")),
    migrationAction("migration.replace_offer.pick", () => {
      migrationFlow = "picker";
      void loadMigrationDevices();
      requestRerender();
    }),
  );
  return card;
}

function renderMigrationPanel(): HTMLElement | null {
  const snapshot = latestMigration;
  const view = snapshot?.migration;
  if (snapshot?.issue) return renderMigrationIssue(snapshot.issue);
  if (migrationBusy && view) {
    const card = migrationCard();
    migrationHeading(card, "migration.deciding.title");
    return card;
  }
  if (!view) return null;

  if (view.phase === "decision_unknown" || view.decision_result === "unknown") {
    const card = migrationCard();
    migrationHeading(card, "migration.decision_unknown.title");
    migrationBody(card, "migration.decision_unknown.body");
    migrationPendingRow(card);
    migrationActions(
      card,
      migrationAction("migration.decision_unknown.action", () => void refreshMigrationState(true)),
    );
    return card;
  }

  if (migrationFlow === "replace_offer" || migrationFlow === "picker" || migrationFlow === "confirm") {
    return renderMigrationFlow();
  }
  if (!view.offer_available || migrationPromptHidden) return null;
  return renderMigrationFlow();
}

let abandoning: string | null = null;
let disconnecting: string | null = null;
let pairingActionFailed: string | null = null;

function renderKeyedPairing(pane: HTMLElement, pairing: PairingState): boolean {
  const { binding, detail, mark } = pairing;
  if (abandoning !== binding) abandoning = null;
  if (disconnecting !== binding) disconnecting = null;
  if (pairingActionFailed !== binding) pairingActionFailed = null;
  if (!detail?.startsWith("keyed_")) return false;
  const retry = t("windows.desktop.shared.copy.tryagain");
  const startOver = t("windows.pair.restart");
  const row = document.createElement("div");
  row.style.cssText = "display:flex; flex-wrap:wrap; gap:10px; margin-top:12px";
  const button = (label: string, click: () => void, id?: string) => {
    const b = actionButton(label, id, !pairingBusy, click, pairingBusy, "standard");
    b.style.minHeight = "44px";
    b.style.whiteSpace = "normal";
    b.onkeydown = (event) => {
      if (event.repeat && (event.key === "Enter" || event.key === " ")) event.preventDefault();
    };
    row.append(b);
    return b;
  };
  const answer = (action: string) => async () => {
    if (!binding || pairingBusy || latestHealth?.sync.pairing.binding !== binding) return;
    pairingBusy = true;
    abandoning = null;
    disconnecting = null;
    pairingActionFailed = null;
    try {
      await invoke("answer_pairing", { binding, action });
    } catch {
      pairingActionFailed = binding;
    } finally {
      pairingBusy = false;
      void retryHealth();
    }
  };
  const keep = (mode: "abandon" | "disconnect") => {
    if (latestHealth?.sync.pairing.binding !== binding) return;
    abandoning = null;
    disconnecting = null;
    rerender();
    document.getElementById(mode === "abandon" ? "restart-pairing" : "disconnect-pairing")?.focus();
  };
  if (binding && (abandoning === binding || disconnecting === binding)) {
    pane.addEventListener("keydown", (event) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      keep(abandoning === binding ? "abandon" : "disconnect");
    });
  }
  if (pairingActionFailed && pairingActionFailed === binding) {
    pane.append(text("p", t("windows.ui.setupisbusytryagainina")));
  }
  switch (detail) {
    case "keyed_compare":
    case "keyed_local": {
      if (!displayableMark(mark) || ![mark.icon1, mark.icon2].every(
        (icon) => typeof icon.name === "string" && icon.name.trim(),
      )) {
        pane.append(text("p", t("windows.pair.unreadable")));
        button(retry, answer("recompute"));
        break;
      }
      const local = detail === "keyed_local";
      const card = renderConfirmCard(mark);
      card.style.maxWidth = "100%";
      const full = selectable(text("div", t("windows.pair.full", {
        color1: mark.icon1.color.name, picture1: mark.icon1.name, angle1: String(mark.icon1.rot),
        color2: mark.icon2.color.name, picture2: mark.icon2.name, angle2: String(mark.icon2.rot),
        word1: mark.words[0], word2: mark.words[1],
      })));
      full.style.overflowWrap = "anywhere";
      pane.append(card, text("strong", t("windows.pair.details")), full,
        text("h3", local ? t("windows.pair.local") : t("windows.desktop.shared.copy.journalmarkconfirmquestion")),
        text("p", local ? t("windows.pair.localcheck") : t("windows.pair.compare")));
      button(t("windows.desktop.shared.copy.journalmarkmismatchbutton"), answer("reject"), ids["settings.pairing.confirmReject"]);
      button(t("windows.desktop.shared.copy.journalmarkconfirmbutton"), answer("confirm"), ids["settings.pairing.confirmYes"]);
      break;
    }
    case "keyed_unfinished":
      if (binding && abandoning === binding) {
        pane.append(text("h3", t("windows.pair.abandon")), text("p", t("windows.pair.abandonbody")));
        button(t("windows.pair.keep"), () => keep("abandon")).id = "keep-attempt";
        button(startOver, answer("abandon"));
      } else {
        pane.append(text("p", t("windows.pair.pending")));
        button(retry, answer("retry"));
        button(startOver, () => {
          if (!binding || latestHealth?.sync.pairing.binding !== binding) return;
          abandoning = binding;
          rerender();
          document.getElementById("keep-attempt")?.focus();
        }).id = "restart-pairing";
      }
      break;
    case "keyed_unavailable":
      button(retry, answer("retry"));
      break;
    case "keyed_disconnect_failed":
      button(retry, answer("disconnect"));
      break;
    case "keyed_checking":
      return true;
    case "keyed_connected":
    case "keyed_retained":
      pane.append(renderMarkCard(mark, "unavailable"));
      if (binding && disconnecting === binding) {
        pane.append(text("h3", t("windows.pair.disconnectconfirm")), text("p", t("windows.pair.disconnectbody")));
        button(t("windows.pair.keeppaired"), () => keep("disconnect")).id = "keep-pairing";
        button(t("windows.pair.disconnect"), answer("disconnect")).id = "confirm-disconnect";
      } else {
        if (detail === "keyed_retained") {
          pane.append(text("p", t("windows.pair.retained")));
          button(retry, answer("retry"));
        }
        button(t("windows.pair.disconnect"), () => {
          if (!binding || latestHealth?.sync.pairing.binding !== binding) return;
          disconnecting = binding;
          rerender();
          document.getElementById("keep-pairing")?.focus();
        }).id = "disconnect-pairing";
      }
      break;
    default:
      if (detail === "keyed_ended") pane.append(text("p", t("windows.pair.endedbody")));
      if (detail === "keyed_local_failed") {
        if (!foundJournal) {
          button(retry, () => {
            foundJournalLookedAt = 0;
            lookForFoundJournal();
          });
          pane.append(row);
        }
        return false;
      }
      button(detail === "keyed_ended" ? t("windows.pill.refused") : t("windows.pair.link"), () => {
        const input = pane.querySelector<HTMLInputElement>("input");
        input?.focus();
        input?.select();
      });
      pane.append(row);
      return false;
  }
  pane.append(row);
  return true;
}

function appendSetupOpen(pane: HTMLElement, dump: HealthDump): void {
  const pairing = dump.sync.pairing;
  if (dump.setup?.sequence_enabled === true && pairing.setup_browser_ready) {
    const browserRow = document.createElement("div");
    browserRow.style.marginTop = "8px";
    const openBtn = actionButton(
      t("windows.desktop.shared.copy.setupopenyourjournal"),
      ids["settings.setup.browserJournal"],
      !browserInFlight,
      async () => {
        if (browserInFlight) return;
        browserInFlight = true;
        try {
          await invoke("open_setup_journal", { binding: pairing.binding });
          setupActionError.browser = "";
        } catch (error) {
          setupActionError.browser = errorText(error);
        } finally {
          browserInFlight = false;
          retryHealth();
        }
      },
      browserInFlight,
    );
    browserRow.append(openBtn);
    appendSetupError(browserRow, "browser");
    pane.append(browserRow);
  }
}

// The dashboard illustration cannot start a pairing request.
let guideStartedAt: number | null = null;
function pairingDashboard(): HTMLDetailsElement {
  const help = document.createElement("details");
  help.className = "pair-guide";
  const summary = text("summary", t("windows.local.demowhere"));
  summary.id = "pair-guide-toggle";
  help.append(summary);
  if (guideStartedAt !== null) {
    help.open = true;
    help.style.setProperty("--guide-elapsed", (guideStartedAt - performance.now()) + "ms");
  }
  help.ontoggle = () => {
    if (!help.isConnected) return;
    if (!help.open) {
      guideStartedAt = null;
      help.style.removeProperty("--guide-elapsed");
    } else if (guideStartedAt === null) {
      guideStartedAt = performance.now();
      help.scrollIntoView?.({ block: "nearest" });
    }
  };
  const dashboard = document.createElement("div");
  dashboard.setAttribute("aria-hidden", "true");
  const rail = document.createElement("div");
  const page = document.createElement("div");
  for (let row = 0; row < 4; row++) rail.append(document.createElement("i"));
  rail.append(text("b", t("windows.local.demonetwork")));
  for (let row = 0; row < 3; row++) page.append(document.createElement("i"));
  page.append(text("strong", t("windows.local.demodevices")), text("b", t("windows.local.demopair")));
  dashboard.append(rail, page);
  help.append(dashboard);
  return help;
}

function pairInputErrorText(code: string | null): string | null {
  if (!code) return null;
  if (code === "storage_unavailable") return t("windows.pair.storagebody");
  if (code === "insecure_relay") return t("windows.pair.insecure");
  return t("windows.ui.pairingdidntgothroughgeta");
}

function renderAwaitingConfirmationCard(pane: HTMLElement, dump: HealthDump): void {
  const pairing = dump.sync.pairing;
  if (dump.setup?.sequence_enabled === true && pairing.finish_connecting) {
    const card = document.createElement("div");
    card.style.marginTop = "12px";
    const finishBtn = actionButton(
      t("windows.ui.finishconnecting"),
      ids["settings.pairing.finishConnecting"],
      !finishInFlight,
      async () => {
        if (finishInFlight) return;
        finishInFlight = true;
        try {
          await invoke("finish_connecting", { binding: pairing.binding });
          setupActionError.finish = "";
        } catch (error) {
          setupActionError.finish = errorText(error);
        } finally {
          finishInFlight = false;
          retryHealth();
        }
      },
      finishInFlight,
      "accent",
    );
    card.append(finishBtn);
    appendSetupError(card, "finish");
    pane.append(card);
    return;
  }

  const currentBinding = pairing.binding ?? "";
  if (pairingAnswerBinding !== currentBinding) {
    pairingAnswerBinding = currentBinding;
    pairingAnswerError = "";
  }
  const card = document.createElement("div");
  card.style.marginTop = "12px";

  if (displayableMark(pairing.mark)) {
    const markRow = renderConfirmCard(pairing.mark);

    const emphasis = text("div", t("windows.desktop.shared.copy.journalmarkconfirmquestion"));
    emphasis.style.fontWeight = "600";
    emphasis.style.fontSize = "14px";
    emphasis.style.marginBottom = "4px";
    emphasis.style.textAlign = "center";

    const subtle = text(
      "div",
      t("windows.ui.yourjournalshowsthissamemarkbeside"),
    );
    subtle.style.fontSize = "12px";
    subtle.style.color = "var(--fg-subtle)";
    subtle.style.marginBottom = "14px";
    subtle.style.textAlign = "center";

    const btnRow = document.createElement("div");
    btnRow.style.display = "flex";
    btnRow.style.justifyContent = "flex-end";
    btnRow.style.gap = "8px";
    btnRow.style.marginTop = "8px";

    const rejectBtn = actionButton(
      t("windows.desktop.shared.copy.journalmarkmismatchbutton"),
      ids["settings.pairing.confirmReject"],
      true,
      async () => {
        if (pairingBusy) return;
        pairingBusy = true;
        pairingAnswerError = "";
        try {
          await invoke("answer_pairing", { binding: pairing.binding ?? "", action: "reject" });
        } catch (error) {
          pairingAnswerError = errorText(error);
        } finally {
          pairingBusy = false;
          retryHealth();
          rerender();
        }
      },
      pairingBusy,
      "standard",
    );

    const confirmBtn = actionButton(
      t("windows.desktop.shared.copy.journalmarkconfirmbutton"),
      ids["settings.pairing.confirmYes"],
      true,
      async () => {
        if (pairingBusy) return;
        pairingBusy = true;
        pairingAnswerError = "";
        try {
          await invoke("answer_pairing", { binding: pairing.binding ?? "", action: "confirm" });
        } catch (error) {
          pairingAnswerError = errorText(error);
        } finally {
          pairingBusy = false;
          retryHealth();
          rerender();
        }
      },
      pairingBusy,
      "accent",
    );

    btnRow.append(rejectBtn, confirmBtn);
    card.append(markRow, emphasis, subtle, btnRow);
  } else {
    const markRow = renderConfirmCard(null);

    const emphasis = text("div", t("windows.desktop.shared.copy.journalmarkunverifiedtitle"));
    emphasis.style.fontWeight = "600";
    emphasis.style.fontSize = "14px";
    emphasis.style.marginBottom = "4px";
    emphasis.style.textAlign = "center";

    const subtle = text(
      "div",
      t("windows.ui.thispccouldntworkoutyour"),
    );
    subtle.style.fontSize = "12px";
    subtle.style.color = "var(--fg-subtle)";
    subtle.style.marginBottom = "14px";
    subtle.style.textAlign = "center";

    const btnRow = document.createElement("div");
    btnRow.style.display = "flex";
    btnRow.style.justifyContent = "flex-end";
    btnRow.style.gap = "8px";
    btnRow.style.marginTop = "8px";

    const cancelBtn = actionButton(
      t("windows.desktop.shared.copy.journalmarkunverifiedcancelbutton"),
      ids["settings.pairing.confirmCancel"],
      true,
      async () => {
        if (pairingBusy) return;
        pairingBusy = true;
        pairingAnswerError = "";
        try {
          await invoke("answer_pairing", { binding: pairing.binding ?? "", action: "cancel" });
        } catch (error) {
          pairingAnswerError = errorText(error);
        } finally {
          pairingBusy = false;
          retryHealth();
          rerender();
        }
      },
      pairingBusy,
      "standard",
    );

    const continueBtn = actionButton(
      t("windows.desktop.shared.copy.journalmarkunverifiedcontinuebutton"),
      ids["settings.pairing.confirmContinue"],
      true,
      async () => {
        if (pairingBusy) return;
        pairingBusy = true;
        pairingAnswerError = "";
        try {
          await invoke("answer_pairing", { binding: pairing.binding ?? "", action: "confirm" });
        } catch (error) {
          pairingAnswerError = errorText(error);
        } finally {
          pairingBusy = false;
          retryHealth();
          rerender();
        }
      },
      pairingBusy,
      "accent",
    );

    btnRow.append(cancelBtn, continueBtn);
    card.append(markRow, emphasis, subtle, btnRow);
  }

  if (pairingAnswerError) {
    const errEl = text("div", pairingAnswerError);
    errEl.setAttribute("role", "alert");
    errEl.classList.add("connect-error");
    card.append(errEl);
  }

  pane.append(card);
}

function renderPairingSection(dump: HealthDump, options: { setupStep?: boolean } = {}): HTMLElement {
  const pairing = dump.sync.pairing;
  const presented = presentedPairing(pairing);
  // Once setup's connect step has paired, opening the journal is the only action
  // left there; pasting another link stays available from the journal page.
  const connectedInSetup = options.setupStep === true && pairing.phase === "paired";
  const pane = section(t("windows.ui.pairing"));
  if (!connectedInSetup) {
    pairingStatusEl = text("div", pairingStatusLabel(dump));
    pairingStatusEl.setAttribute("role", "status");
    pairingStatusEl.setAttribute("aria-live", "polite");
    pane.append(
      valueRow(
        t("windows.ui.status"),
        selectable(automation(pairingStatusEl, ids["settings.pairing.state"])),
      ),
    );
  }

  if (pairingPromptBinding !== (pairing.binding ?? "")) pairingPromptBinding = null;
  const canDisconnect = pairing.detail === "keyed_connected" || pairing.detail === "keyed_retained";
  if ((canDisconnect && dump.setup?.has_deferred_link) || pairingPromptBinding !== null) {
    const note = canDisconnect ? t("windows.pair.disconnectfirst")
      : pairing.phase === "paired" ? t("windows.pair.alreadypaired")
      : pairing.phase === "not_paired" ? t("windows.ui.placeholder") : null;
    if (note) {
      const prompt = text("p", note);
      prompt.setAttribute("role", "status");
      pane.append(prompt);
    }
  }
  if (presented.phase === "awaiting_confirmation" &&
      (!pairing.detail?.startsWith("keyed_") || ["keyed_compare", "keyed_local"].includes(pairing.detail))) {
    pane.append(waitingNote(dump), text("p", t("windows.local.confirm")));
  }
  if (renderKeyedPairing(pane, pairing)) {
    if (pairing.detail === "keyed_connected") appendSetupOpen(pane, dump);
    return pane;
  }

  if (presented.phase === "awaiting_confirmation") {
    renderAwaitingConfirmationCard(pane, dump);
    return pane;
  }

  const paired = pairing.phase === "paired";
  const found = !paired && foundJournal && !nativeContinuationPending(dump) ? foundJournal : null;
  if (!paired && !nativeContinuationPending(dump) && presented.phase !== "pairing") {
    pane.append(journalChoices(undefined, "secondary"));
    if (found) pane.append(waitingNote(dump));
  }
  if (found) {
    pane.append(renderFoundJournal(found, pairing.detail === "keyed_local_failed"));
  } else if (paired) {
    pane.append(
      valueRow(
        t("windows.ui.mark"),
        automation(renderMarkCard(pairing.mark, "unavailable"), ids["settings.pairing.mark"]),
      ),
    );
  }

  if (pairing.phase === "not_paired") {
    if (pairing.detail === SAME_COMPUTER_UNVERIFIED) {
      const msg = automation(
        text("div", t("windows.ui.couldntverifyjournalsonothing")),
        ids["settings.pairing.foundFailed"],
      );
      msg.style.fontSize = "12px";
      msg.style.color = "var(--fg-subtle)";
      msg.style.margin = "8px 0";
      pane.append(msg);
    } else if (pairing.detail === "mark_rejected") {
      const msg = text(
        "div",
        t("windows.ui.yousaidthismarkdoesntmatch"),
      );
      msg.style.fontSize = "12px";
      msg.style.color = "var(--fg-subtle)";
      msg.style.margin = "8px 0";
      pane.append(msg);
    } else if (pairing.detail === "pairing_cancelled") {
      const msg = text(
        "div",
        t("windows.ui.pairingcancellednothingthispchaskept"),
      );
      msg.style.fontSize = "12px";
      msg.style.color = "var(--fg-subtle)";
      msg.style.margin = "8px 0";
      pane.append(msg);
    }
  }

  const migrationPanel = renderMigrationPanel();
  if (migrationPanel) pane.append(migrationPanel);

  if (dump.setup?.sequence_enabled === true && pairingPromptBinding === null && !pairFieldDirty && !pairingDraft) {
    void Promise.resolve(invoke<string>("pairing_prefill"))
      .then((prefill) => {
        // A health refresh can replace this field while its prefill is in flight.
        // Only the live field may claim the draft.
        if (!input.isConnected || pairingPromptBinding !== null || pairFieldDirty || pairingDraft) return;
        const link = typeof prefill === "string" ? prefill : "";
        if (!link || pairFieldDirty || pairingDraft) return;
        pairingDraft = link;
        input.value = link;
      })
      .catch(() => {});
  }

  appendSetupOpen(pane, dump);

  const handoffId = dump.setup?.handoff_id;
  const handoffRevision = dump.setup?.handoff_revision;
  if (
    dump.setup?.sequence_enabled === true && handoffId && handoffRevision !== undefined && handoffRevision !== null &&
    !dump.sync.pairing.finish_connecting &&
    !dump.sync.pairing.setup_browser_ready &&
    (dump.sync.pairing.phase === "not_paired" || dump.sync.pairing.phase === "failed" ||
      (dump.sync.pairing.phase === "paired" && dump.setup?.handoff_new_connection === true &&
        !dump.setup.handoff_expired))
  ) {
    const expired = Boolean(dump.setup?.handoff_expired);
    const connectRow = document.createElement("div");
    connectRow.style.marginTop = "8px";
    const connectBtn = actionButton(
      t("windows.ui.continuethisconnection"),
      ids["settings.setup.nativeConnect"],
      !expired && !nativeConnectInFlight,
      async () => {
        if (nativeConnectInFlight || expired) return;
        nativeConnectInFlight = true;
        try {
          await invoke("connect_native_handoff", {
            handoffId,
            revision: handoffRevision,
          });
          setupActionError.connect = "";
        } catch (error) {
          setupActionError.connect = errorText(error);
          connectErrorRevision = handoffRevision;
        } finally {
          nativeConnectInFlight = false;
          retryHealth();
        }
      },
      nativeConnectInFlight,
    );
    if (expired) connectBtn.disabled = true;
    connectRow.append(connectBtn);
    if (expired) {
      connectRow.append(text("p", t("windows.ui.thepairingwindowclosedgetanew")));
    } else if (connectErrorRevision === handoffRevision) {
      // An error from an earlier link says nothing about this one.
      appendSetupError(connectRow, "connect");
    }
    pane.append(connectRow);
  }

  const dismissDeferredButton = () =>
    actionButton(
      t("windows.desktop.shared.updates.dismiss"),
      ids["settings.setup.deferredDismiss"],
      !deferredInFlight,
      async () => {
        if (deferredInFlight) return;
        deferredInFlight = true;
        requestRerender();
        try {
          await invoke("dismiss_deferred_link");
          setupActionError.deferred = "";
        } catch (error) {
          setupActionError.deferred = errorText(error);
        } finally {
          deferredInFlight = false;
          retryHealth();
        }
      },
      deferredInFlight,
      "standard",
    );

  if (dump.setup?.sequence_enabled === true && dump.setup.has_deferred_link && !connectedInSetup) {
    const deferredNote = document.createElement("p");
    deferredNote.classList.add("setup-deferred-note");
    deferredNote.textContent = t("windows.ui.textcontent");
    pane.append(deferredNote);
    const deferredRow = document.createElement("div");
    deferredRow.classList.add("setup-deferred-row");
    deferredRow.style.marginTop = "8px";
    deferredRow.style.display = "flex";
    deferredRow.style.gap = "8px";
    const useBtn = actionButton(
      t("windows.ui.usethislink"),
      ids["settings.setup.deferredUse"],
      !deferredInFlight,
      async () => {
        if (deferredInFlight) return;
        deferredInFlight = true;
        requestRerender();
        try {
          const link = await invoke<string>("use_deferred_link");
          if (typeof link === "string" && link) {
            pairingDraft = link;
            pairInputError = null;
            pairFieldDirty = true;
            input.value = link;
          }
          setupActionError.deferred = "";
        } catch (error) {
          setupActionError.deferred = errorText(error);
        } finally {
          deferredInFlight = false;
          retryHealth();
        }
      },
      deferredInFlight,
      "standard",
    );
    deferredRow.append(useBtn, dismissDeferredButton());
    pane.append(deferredRow);
    appendSetupError(pane, "deferred");
  } else if (dump.setup?.sequence_enabled === true && dump.setup.handoff_rejected) {
    const rejectedRow = document.createElement("div");
    rejectedRow.style.marginTop = "8px";
    rejectedRow.append(dismissDeferredButton());
    pane.append(rejectedRow);
    appendSetupError(pane, "deferred");
  }

  if (dump.setup?.sequence_enabled === true && (
    dump.setup?.mailbox_busy ||
    dump.setup?.handoff_rejected ||
    dump.setup?.native_handoff_rejected ||
    dump.setup?.handoff_deferred ||
    dump.setup?.handoff_persist_failed
  )) {
    const retryRow = document.createElement("div");
    retryRow.style.marginTop = "8px";
    const reason = document.createElement("p");
    const setup = dump.setup;
    reason.textContent = setup?.handoff_persist_failed
      ? SETUP_LINK_ERRORS.handoff_persist_failed
      : setup?.mailbox_busy
        ? SETUP_LINK_ERRORS.handoff_busy
        : setup?.native_handoff_rejected
          ? SETUP_LINK_ERRORS.handoff_rejected
          : setup?.handoff_deferred
            ? SETUP_LINK_ERRORS.handoff_deferred
            : t("windows.ui.anotherpairinglinkcouldnotbeadded");
    retryRow.append(reason);
    const retryBtn = actionButton(
      t("windows.desktop.shared.copy.tryagain"),
      ids["settings.setup.linkRetry"],
      !retryInFlight,
      async () => {
        if (retryInFlight) return;
        retryInFlight = true;
        try {
          await invoke("retry_setup_link");
          setupActionError.retry = "";
        } catch (error) {
          setupActionError.retry = errorText(error);
        } finally {
          retryInFlight = false;
          retryHealth();
        }
      },
      retryInFlight,
    );
    retryRow.append(retryBtn);
    appendSetupError(retryRow, "retry");
    pane.append(retryRow);
  }

  const freshLink = document.createElement("p");
  freshLink.textContent = pairing.phase === "paired"
    ? t("windows.ui.anewlinkfromyourjournalcanbepastedhere")
    : t("windows.local.help");
  freshLink.dataset.automationId = ids["settings.setup.freshLink"];
  if (!connectedInSetup) {
    pane.append(freshLink);
    if (pairing.phase === "not_paired") pane.append(pairingDashboard());
  }

  const inputRow = document.createElement("div");
  inputRow.style.display = "flex";
  inputRow.style.flexWrap = "wrap";
  inputRow.style.gap = "8px";
  inputRow.style.padding = "7px 0";

  const input = document.createElement("input");
  input.type = "text";
  input.placeholder = t("windows.ui.placeholder");
  input.value = pairingDraft;
  input.dataset.automationId = ids["settings.pairing.input"];
  input.setAttribute("aria-label", t("windows.ui.pairinglinkfromyourjournal"));
  input.classList.add("fluent-control");
  input.style.fontSize = "13px";
  input.style.padding = "7px 9px";
  input.style.border = "1px solid var(--border)";
  input.style.borderRadius = "var(--radius-control)";
  input.style.background = "var(--bg-input)";
  input.style.color = "var(--fg)";
  input.style.minWidth = "0";
  input.style.flex = "1 1 260px";
  const linkError = text("p", pairInputErrorText(pairInputError) ?? "");
  linkError.setAttribute("role", "alert");
  input.oninput = () => {
    pairInputError = null;
    linkError.remove();
    pairFieldDirty = true;
    pairingDraft = input.value;
  };

  inputRow.append(input);

  {
    const button = document.createElement("button");
    const busy = pairingBusy || foundJournalConnecting || pairing.phase === "pairing";
    button.textContent = busy ? t("windows.ui.textcontent2") : t("windows.local.connectsubmit");
    button.disabled = busy;
    button.dataset.automationId = ids["settings.pairing.submit"];
    // Beside an offer the connect button is the screen's one primary.
    button.classList.add(found ? "fluent-control" : "fluent-accent");
    button.style.fontSize = "13px";
    button.style.padding = "7px 14px";
    button.style.border = found ? "1px solid var(--border)" : "1px solid var(--accent)";
    button.style.borderRadius = "var(--radius-control)";
    button.style.background = found ? "var(--fill)" : busy ? "var(--accent-busy)" : "var(--accent)";
    button.style.color = found ? "var(--fg)" : "var(--accent-fg)";
    button.style.cursor = busy ? "default" : "pointer";
    button.onclick = async () => {
      const link = pairingDraft.trim();
      if (!link || pairingBusy || foundJournalConnecting) {
        return;
      }
      pairingBusy = true;
      pairInputError = null;
      foundJournalConnected = false;
      foundJournalConnectedAt = null;
      button.disabled = true;
      button.textContent = t("windows.ui.textcontent2");
      try {
        // The result is reflected through the health dump's pairing phase; we
        // ignore the return and let the next render paint the outcome.
        await invoke("pair", { link });
        // The link is spent once pairing succeeds. Keep the field only when a
        // different link replaced it while pairing ran.
        if (pairingDraft.trim() === link) {
          pairingDraft = "";
          pairFieldDirty = false;
          input.value = "";
        }
      } catch (error) {
        // Refusals before a ceremony leave the existing snapshot intact.
        if (pairingDraft.trim() === link) {
          if (error === "already_paired") pairingPromptBinding = pairing.binding ?? "";
          else if (error === "insecure_relay" || error === "storage_unavailable") pairInputError = error;
        }
      } finally {
        pairingBusy = false;
        rerender();
      }
    };
    inputRow.append(button);
  }

  if (!connectedInSetup) pane.append(inputRow);
  if (!connectedInSetup && pairInputError) pane.append(linkError);
  // Keep directions and the link together, ahead of an empty mark.
  if (!found && !paired) {
    pane.append(
      valueRow(
        t("windows.ui.mark"),
        automation(renderMarkCard(null, "generic"), ids["settings.pairing.mark"]),
      ),
    );
  }
  return pane;
}

function renderConfirmCard(mark: MarkRenderSpec | null): HTMLElement {
  const card = automation(renderMarkCard(mark, "unavailable"), ids["settings.pairing.markCard"]);
  card.setAttribute("tabindex", "-1");
  card.style.display = "flex";
  card.style.width = "fit-content";
  card.style.margin = "0 auto 14px";
  return card;
}

function renderUnknownJournalsSection(sightings: UnknownJournalSighting[] | undefined): HTMLElement | null {
  if (!sightings || sightings.length === 0) {
    return null;
  }

  const pane = section(t("windows.ui.unknownjournals"));
  automation(pane, ids["settings.unknown-journal.list"]);

  for (const sighting of sightings) {
    const details = document.createElement("details");
    details.classList.add("unknown-journal-details");
    details.style.marginBottom = "8px";

    const summary = document.createElement("summary");
    summary.classList.add("unknown-journal-summary");
    automation(summary, ids["settings.unknown-journal.summary"]);
    summary.style.cursor = "pointer";
    summary.style.fontSize = "13px";
    summary.style.fontWeight = "600";
    summary.style.color = "var(--fg)";
    summary.style.padding = "4px 0";

    const viewDetails = text("span", t("windows.ui.viewdetails"));
    viewDetails.style.marginLeft = "8px";
    viewDetails.style.fontWeight = "400";
    viewDetails.style.color = "var(--fg-subtle)";
    summary.append(
      text(
        "span",
        sighting.address
          ? t("windows.tray.unknownjournalseenat", { "name": String(sighting.address) })
          : t("windows.tray.unknownjournalseenthroughtherelay"),
      ),
      viewDetails,
    );
    details.append(summary);

    const detailContent = document.createElement("div");
    detailContent.classList.add("unknown-journal-detail");
    automation(detailContent, ids["settings.unknown-journal.detail"]);
    detailContent.style.marginTop = "12px";
    detailContent.style.display = "flex";
    detailContent.style.flexDirection = "column";
    detailContent.style.gap = "12px";

    const heading = text("div", t("windows.ui.somethingotherthanyourjournalansweredcompare"));
    heading.classList.add("unknown-journal-heading");
    heading.style.fontSize = "13px";
    heading.style.fontWeight = "600";

    const body = text(
      "p",
      sighting.address
        ? t("windows.ui.somethingansweredpcatisnt", { "value": String(sighting.address) })
        : t("windows.ui.somethingansweredpcthroughrelayisn"),
    );
    body.classList.add("unknown-journal-body");
    body.style.margin = "-8px 0 0";
    body.style.fontSize = "12px";
    body.style.color = "var(--fg-subtle)";
    detailContent.append(heading, body);

    const comparisonRow = document.createElement("div");
    comparisonRow.style.display = "grid";
    comparisonRow.style.gridTemplateColumns = "repeat(auto-fit, minmax(min(250px, 100%), 1fr))";
    comparisonRow.style.gap = "12px";

    // Responding / what answered
    const respondingBlock = document.createElement("div");
    automation(respondingBlock, ids["settings.unknown-journal.what-answered"]);
    const respondingLabel = text("div", t("windows.ui.whatanswered"));
    respondingLabel.style.fontSize = "11px";
    respondingLabel.style.color = "var(--fg-subtle)";
    respondingLabel.style.marginBottom = "6px";

    const respondingCaption = text(
      "div",
      displayableMark(sighting.responding_mark) ? t("windows.ui.claimednotverified") : t("windows.ui.noidentitypresented"),
    );
    automation(respondingCaption, ids["settings.unknown-journal.responding-caption"]);
    respondingCaption.style.fontSize = "11px";
    respondingCaption.style.color = "var(--fg-subtle)";
    respondingCaption.style.marginTop = "6px";

    respondingBlock.append(
      respondingLabel,
      renderMarkCard(sighting.responding_mark, "not-presented"),
      respondingCaption,
    );

    // Expected / your journal
    const pairedBlock = document.createElement("div");
    automation(pairedBlock, ids["settings.unknown-journal.your-journal"]);
    const pairedLabel = text("div", t("windows.desktop.shared.copy.setupjournalcardheading"));
    pairedLabel.style.fontSize = "11px";
    pairedLabel.style.color = "var(--fg-subtle)";
    pairedLabel.style.marginBottom = "6px";
    pairedBlock.append(pairedLabel, renderMarkCard(sighting.expected_mark, "unavailable"));

    comparisonRow.append(respondingBlock, pairedBlock);
    detailContent.append(comparisonRow);
    details.append(detailContent);
    pane.append(details);
  }

  return pane;
}

async function applyExclusions(next: ExclusionRules, edit: ExclusionEdit): Promise<void> {
  if (exclusionsPending) return;
  exclusionsPending = edit;
  rerender();
  let ok = true;
  let persisted = true;
  try {
    const outcome = await invoke<SetExclusionsOutcome>("set_exclusions", { rules: next });
    persisted = outcome.persisted;
  } catch {
    ok = false;
  }
  // Settled rules always come from the refetch (earned), never the optimistic
  // copy. set_exclusions is synchronous backend-side, so a short delay is enough
  // to keep the pending affordance perceptible before the honest state lands.
  setTimeout(() => {
    void invoke<ExclusionRules>("get_exclusions")
      .then((rules) => {
        latestExclusions = rules;
        if (ok) exclusionsPersisted = persisted;
      })
      .catch(() => {})
      .finally(() => {
        exclusionsPending = null;
        rerender();
      });
  }, 150);
}

function exclusionActivityLabel(health: ExclusionHealth | null): string {
  if (!health || !health.rules_active) return t("windows.ui.noexclusionsactive");
  const dropped = health.frames_dropped;
  const redacted = health.frames_redacted;
  const kept = t("windows.exclusions.activity", { count: dropped, display: number(dropped, { useGrouping: false }) });
  if (redacted > 0) {
    const more = t("windows.exclusions.redactedcount", { count: redacted, display: number(redacted, { useGrouping: false }) });
    return [kept, more].join(" · ");
  }
  return kept;
}

// A removable list of string values (excluded exes / title keywords).
function removableList(
  values: string[],
  listAutomationId: string,
  onRemove: (value: string) => void,
  emptyText = t("windows.desktop.shared.app.emptytext"),
  pendingValue: string | null = null,
): HTMLElement {
  const list = automation(document.createElement("div"), listAutomationId);
  list.style.display = "flex";
  list.style.flexWrap = "wrap";
  list.style.gap = "6px";
  list.style.padding = "4px 0";
  if (values.length === 0) {
    const empty = text("div", emptyText);
    empty.style.color = "var(--muted)";
    empty.style.fontSize = "13px";
    list.append(empty);
    return list;
  }
  for (const value of values) {
    const chip = document.createElement("span");
    chip.style.display = "inline-flex";
    chip.style.alignItems = "center";
    chip.style.gap = "6px";
    chip.style.fontSize = "13px";
    chip.style.padding = "3px 4px 3px 9px";
    chip.style.border = "1px solid var(--border)";
    chip.style.borderRadius = "var(--radius-control)";
    chip.style.background = "var(--fill)";
    chip.append(text("span", value));

    const remove = document.createElement("button");
    remove.textContent = "×";
    remove.setAttribute("aria-label", t("windows.ui.remove", { "value": String(value) }));
    remove.style.border = "none";
    remove.style.background = "transparent";
    remove.style.color = "var(--fg-subtle)";
    remove.style.cursor = "pointer";
    remove.style.fontSize = "15px";
    remove.style.lineHeight = "1";
    remove.style.padding = "0 2px";
    if (value === pendingValue) {
      remove.disabled = true;
      remove.setAttribute("aria-busy", "true");
    } else {
      remove.onclick = () => onRemove(value);
    }
    chip.append(remove);
    list.append(chip);
  }
  return list;
}

function renderExclusionsSection(rules: ExclusionRules, dump: HealthDump, desk = false): HTMLElement {
  const pane = desk ? document.createElement("div") : section(t("windows.ui.privacy"));
  if (!desk) {
    pane.append(
      helpCaption(t("windows.ui.choosewhatstaysoutofyourjournal")),
    );
  }
  if (!exclusionsPersisted) {
    const warn = helpCaption(
      t("windows.ui.theserulesareactivenowbutcouldn"),
    );
    warn.style.color = "var(--danger)";
    pane.append(warn);
  }

  // Private browsing — title-heuristic auto-exclude, on by default. Only the
  // browsers measured to write their private mode into the window title are
  // named (see observer-exclusion); every other browser is stated as not seen.
  if (desk) {
    pane.append(
      deskSwitchRow(
        t("windows.ui.privatewindows"),
        rules.exclude_private_browsing,
        t("windows.ui.edgeandfirefoxsettoenglish"),
        (on) => {
          void applyExclusions({ ...rules, exclude_private_browsing: on }, { kind: "toggle" });
        },
      ),
    );
  } else {
    pane.append(
      toggleRow(
        t("windows.ui.keepprivatewindowsoutofyourjournal"),
        ids["settings.exclusions.privateBrowsing"],
        rules.exclude_private_browsing,
        (on) => {
          void applyExclusions({ ...rules, exclude_private_browsing: on }, { kind: "toggle" });
        },
        exclusionsPending?.kind === "toggle",
      ),
    );
    pane.append(
      microCaption(
        t("windows.ui.thisreadsthewindowtitleandmatches"),
      ),
    );
  }

  // Excluded apps — pick from the live running-app list (robust process identity).
  pane.append(subheadLabel(t("windows.desktop.shared.settings.excludedapps")));
  pane.append(helpCaption(t("windows.ui.windowsfromtheseappsneverreachyour")));
  const appPickRow = document.createElement("div");
  appPickRow.style.display = "flex";
  appPickRow.style.flexWrap = "wrap";
  appPickRow.style.gap = "8px";
  appPickRow.style.padding = "7px 0";

  const appSelect = document.createElement("select");
  appSelect.dataset.automationId = ids["settings.exclusions.appInput"];
  appSelect.setAttribute("aria-label", t("windows.ui.chooseanapptoexclude"));
  appSelect.classList.add("fluent-control");
  appSelect.style.fontSize = "13px";
  appSelect.style.padding = "7px 9px";
  appSelect.style.border = "1px solid var(--border)";
  appSelect.style.borderRadius = "var(--radius-control)";
  appSelect.style.minWidth = "0";
  appSelect.style.flex = "1 1 auto";
  const choices = runningApps.filter(
    (app) =>
      app.exe_name.toLowerCase() !== SELF_EXE &&
      !rules.excluded_exes.includes(app.exe_name),
  );
  const placeholder = document.createElement("option");
  placeholder.value = "";
  placeholder.textContent = choices.length > 0 ? t("windows.ui.choosearunningapp") : t("windows.ui.nootherappsrunning");
  appSelect.append(placeholder);
  for (const app of choices) {
    const opt = document.createElement("option");
    opt.value = app.exe_name;
    opt.textContent =
      app.exe_name === "applicationframehost.exe"
        ? STORE_APPS_LABEL
        : app.display_name || app.exe_name;
    opt.title = app.exe_name;
    appSelect.append(opt);
  }

  const appAdd = actionButton(
    t("windows.ui.exclude"),
    ids["settings.exclusions.appAdd"],
    choices.length > 0,
    () => {
      const exe = appSelect.value.trim().toLowerCase();
      if (!exe || rules.excluded_exes.includes(exe)) {
        return;
      }
      void applyExclusions(
        { ...rules, excluded_exes: [...rules.excluded_exes, exe] },
        { kind: "appAdd" },
      );
    },
    exclusionsPending?.kind === "appAdd",
  );
  appPickRow.append(appSelect, appAdd);
  pane.append(appPickRow);
  pane.append(
    removableList(
      rules.excluded_exes,
      ids["settings.exclusions.appsList"],
      (exe) => {
        void applyExclusions(
          {
            ...rules,
            excluded_exes: rules.excluded_exes.filter((e) => e !== exe),
          },
          { kind: "appRemove", value: exe },
        );
      },
      t("windows.ui.nothingexcludedyet"),
      exclusionsPending?.kind === "appRemove" ? exclusionsPending.value : null,
    ),
  );

  // Title keywords — case-insensitive substring of a window title.
  pane.append(subheadLabel(t("windows.ui.titlekeywords")));
  pane.append(helpCaption(t("windows.ui.windowswhosetitlecontainsawordyou")));
  const titleRow = document.createElement("div");
  titleRow.style.display = "flex";
  titleRow.style.flexWrap = "wrap";
  titleRow.style.gap = "8px";
  titleRow.style.padding = "7px 0";

  const titleInput = document.createElement("input");
  titleInput.type = "text";
  titleInput.placeholder = t("windows.ui.placeholder2");
  titleInput.value = titleDraft;
  titleInput.dataset.automationId = ids["settings.exclusions.titleInput"];
  titleInput.setAttribute("aria-label", t("windows.ui.titlekeywordtoexclude"));
  titleInput.classList.add("fluent-control");
  titleInput.style.fontSize = "13px";
  titleInput.style.padding = "7px 9px";
  titleInput.style.border = "1px solid var(--border)";
  titleInput.style.borderRadius = "var(--radius-control)";
  titleInput.style.background = "var(--bg-input)";
  titleInput.style.color = "var(--fg)";
  titleInput.style.minWidth = "0";
  titleInput.style.flex = "1 1 172px";
  titleInput.oninput = () => {
    titleDraft = titleInput.value;
  };
  const addTitle = (): void => {
    const keyword = titleDraft.trim().toLowerCase();
    if (!keyword || rules.title_patterns.includes(keyword)) {
      return;
    }
    titleDraft = "";
    void applyExclusions(
      { ...rules, title_patterns: [...rules.title_patterns, keyword] },
      { kind: "titleAdd" },
    );
  };
  titleInput.onkeydown = (event) => {
    if (event.key === "Enter") {
      addTitle();
    }
  };

  const titleAdd = actionButton(
    t("windows.desktop.shared.settings.add"),
    ids["settings.exclusions.titleAdd"],
    true,
    addTitle,
    exclusionsPending?.kind === "titleAdd",
  );
  titleRow.append(titleInput, titleAdd);
  pane.append(titleRow);
  pane.append(
    removableList(
      rules.title_patterns,
      ids["settings.exclusions.titlesList"],
      (keyword) => {
        void applyExclusions(
          {
            ...rules,
            title_patterns: rules.title_patterns.filter((k) => k !== keyword),
          },
          { kind: "titleRemove", value: keyword },
        );
      },
      t("windows.ui.nokeywordsyet"),
      exclusionsPending?.kind === "titleRemove" ? exclusionsPending.value : null,
    ),
  );

  pane.append(
    microCaption(
      t("windows.ui.awindowthatclosesormovescan"),
    ),
  );

  // Exclusion activity — the never-silent surface (kept out/dropped this session),
  // landed as a labeled trust footnote: the proof the exclusions are working.
  const activityFoot = document.createElement("div");
  activityFoot.style.marginTop = "16px";
  activityFoot.style.paddingTop = "12px";
  activityFoot.style.borderTop = "1px solid var(--border-subtle)";
  const activityCap = text("div", t("windows.ui.exclusionactivity"));
  activityCap.style.fontSize = "12px";
  activityCap.style.fontWeight = "600";
  activityCap.style.color = "var(--fg-subtle)";
  activityCap.style.margin = "0 0 3px";
  const activityVal = automation(
    text("div", exclusionActivityLabel(dump.exclusions)),
    ids["settings.exclusions.activity"],
  );
  activityVal.style.fontSize = "12px";
  activityVal.style.color = "var(--fg-subtle)";
  activityVal.style.lineHeight = "1.45";
  activityFoot.append(activityCap, activityVal);
  pane.append(activityFoot);

  return pane;
}

function resetRoot(rootId: string): void {
  root.replaceChildren();
  importPageRoot = null;
  pauseStatusEls = [];
  nextSaveEl = null;
  lastSyncedEl = null;
  root.dataset.automationId = rootId;
  root.style.minHeight = "100vh";
  root.style.padding = "";
  root.style.overflow = "";
  root.style.boxSizing = "";
}

// Pause detail for the status line: "paused, 14 min left" while a bounded pause
// counts down, plain "paused" otherwise (indefinite, or no detail yet).
function pausedStatusText(secs: number): string {
  // Rounds a part minute up, like the header's "paused, N min left" beside it.
  if (secs < 60) {
    return t("windows.ui.pausedlessthanaminuteleft");
  }
  const mins = Math.ceil(secs / 60);
  if (mins < 60) {
    return t("windows.ui.pausedminutesleft", { count: mins });
  }
  const h = Math.floor(mins / 60);
  const m = mins % 60;
  if (m === 0) return t("windows.ui.pausedhoursleft", { count: h });
  return t("windows.ui.pausedhoursminutesleft", {
    hours: t("windows.ui.hourscount", { count: h }),
    minutes: t("windows.ui.minutescount", { count: m }),
  });
}

function statusStateLabel(dump: HealthDump): string {
  if (dump.app_state === "paused") {
    const secs = dump.pause?.seconds_remaining;
    return secs != null ? pausedStatusText(secs) : t("windows.ui.pausedxa7a9dc5b");
  }
  return phaseLabel(dump.app_state);
}

// Capture a status pill's text node so the 1 s timer can advance its bounded
// pause countdown in place. No-op unless this pill shows a bounded pause.
function trackPausePill(dump: HealthDump, chip: HTMLElement): void {
  if (dump.app_state === "paused" && dump.pause?.seconds_remaining != null) {
    const textEl = chip.firstElementChild;
    if (textEl instanceof HTMLElement) {
      pauseStatusEls.push(textEl);
    }
  }
}

// ── Global pause/resume hotkey (observer-hotkey) ──────────────────────────────
// A configurable global shortcut that toggles pause/resume. The owner picks
// modifiers + a key; the backend registers it with the OS and reports the honest
// outcome — a combo another app already owns shows as taken, never a silent no-op.
interface HotkeyConfig {
  enabled: boolean;
  ctrl: boolean;
  alt: boolean;
  shift: boolean;
  win: boolean;
  vk: number;
}
type HotkeyRegistration = "inactive" | "registered" | "combo_taken" | "failed";
interface HotkeyView {
  config: HotkeyConfig;
  registration: HotkeyRegistration;
}

// ── Microphone controls (observer-mic) ───────────────────────────────────────
// Device priority + per-device disable + input gain. The owner reorders/disables
// devices and sets gain; the capture loop opens the selected device and reports
// the actually-open id back as active_id, so "active" is earned, not guessed.
interface MicDeviceRef {
  id: string;
  name: string;
}
interface MicConfig {
  priority: string[];
  disabled: string[];
  gain: number;
}
interface MicView {
  config: MicConfig;
  active_id: string | null;
}
const MIC_GAIN_LEVELS = [1, 2, 4, 8];

// VK options the owner can pick as the main key (the backend validates the combo).
// The space bar is one too; `vkLabel` names it, because its name is translated.
const HOTKEY_KEYS: ReadonlyArray<readonly [number, string]> = (() => {
  const out: Array<[number, string]> = [];
  for (let v = 0x41; v <= 0x5a; v++) {
    out.push([v, String.fromCharCode(v)]); // A-Z
  }
  for (let v = 0x30; v <= 0x39; v++) {
    out.push([v, String.fromCharCode(v)]); // 0-9
  }
  for (let n = 1; n <= 12; n++) {
    out.push([0x70 + n - 1, `F${n}`]); // F1-F12
  }
  return out;
})();

function hotkeyHasCombo(c: HotkeyConfig): boolean {
  return c.vk !== 0 && (c.ctrl || c.alt || c.shift || c.win);
}

function hotkeyStatusLabel(view: HotkeyView): string {
  switch (view.registration) {
    case "registered":
      return t("windows.ui.activex96879611");
    case "combo_taken":
      return t("windows.ui.thatcomboisinusebyanother");
    case "failed":
      return t("windows.ui.couldntregisterthatshortcut");
    case "inactive":
      if (!hotkeyHasCombo(view.config)) {
        return t("windows.ui.noshortcutset");
      }
      return view.config.enabled ? t("windows.tray.starting") : t("windows.ui.shortcutsetbutturnedoff");
  }
}

// Honest registration status as [text, color]: semantic color where the job is
// distinguishing states (registered = active, taken/failed = a problem), AA on
// the light ground. The text is the same source of truth as hotkeyStatusLabel.
function hotkeyStatusDisplay(view: HotkeyView): [string, string] {
  const labelText = hotkeyStatusLabel(view);
  switch (view.registration) {
    case "registered":
      return [labelText, "var(--accent)"];
    case "combo_taken":
    case "failed":
      return [labelText, "var(--danger)"];
    case "inactive":
      return [labelText, "var(--fg-subtle)"];
  }
}

function vkLabel(vk: number): string {
  if (vk === 0x20) return t("windows.ui.key.space");
  const found = HOTKEY_KEYS.find(([v]) => v === vk);
  return found ? found[1] : "";
}

// "Ctrl + Alt + P" from a config, with each key named as the owner's language
// names it; "" when there's no real combo to show.
function hotkeyComboString(cfg: HotkeyConfig): string {
  const parts: string[] = [];
  if (cfg.ctrl) parts.push(t("windows.ui.key.ctrl"));
  if (cfg.alt) parts.push(t("windows.ui.key.alt"));
  if (cfg.shift) parts.push(t("windows.ui.key.shift"));
  if (cfg.win) parts.push(t("windows.ui.key.win"));
  const key = vkLabel(cfg.vk);
  if (key) parts.push(key);
  return parts.join(" + ");
}

// Map a keydown to one of the allowed virtual-key codes (A–Z, 0–9, F1–F12,
// Space) — exactly the keys `vkLabel` names. Returns 0 for a modifier-only or
// unsupported key, so the capture keeps waiting for a real key.
function vkFromKeydown(event: KeyboardEvent): number {
  const code = event.code;
  if (code.length === 4 && code.startsWith("Key")) {
    return code.charCodeAt(3); // "KeyA" -> 'A' = 0x41
  }
  if (code.length === 6 && code.startsWith("Digit")) {
    return 0x30 + Number(code.slice(5));
  }
  if (/^F([1-9]|1[0-2])$/.test(code)) {
    return 0x70 + Number(code.slice(1)) - 1;
  }
  if (code === "Space") {
    return 0x20;
  }
  return 0;
}

function onHotkeyCaptureKey(event: KeyboardEvent): void {
  if (!hotkeyCapturing) {
    return;
  }
  event.preventDefault();
  event.stopPropagation();
  if (event.key === "Escape") {
    stopHotkeyCapture();
    return;
  }
  const vk = vkFromKeydown(event);
  if (vk === 0) {
    return; // modifier-only or unsupported — wait for a real key.
  }
  const ctrl = event.ctrlKey;
  const alt = event.altKey;
  const shift = event.shiftKey;
  const win = event.metaKey;
  if (!(ctrl || alt || shift || win)) {
    return; // a global shortcut needs at least one modifier — keep waiting.
  }
  hotkeyCapturing = false;
  window.removeEventListener("keydown", onHotkeyCaptureKey, true);
  // The backend reports the honest registration outcome (registered / taken /
  // failed); the capture only records the owner's intended combo.
  void applyHotkey({ enabled: true, ctrl, alt, shift, win, vk });
}

function startHotkeyCapture(): void {
  if (hotkeyCapturing) {
    return;
  }
  hotkeyCapturing = true;
  window.addEventListener("keydown", onHotkeyCaptureKey, true);
  rerender();
}

function stopHotkeyCapture(): void {
  if (!hotkeyCapturing) {
    return;
  }
  hotkeyCapturing = false;
  window.removeEventListener("keydown", onHotkeyCaptureKey, true);
  rerender();
}

async function applyHotkey(next: HotkeyConfig): Promise<void> {
  latestHotkey = { config: next, registration: latestHotkey?.registration ?? "inactive" };
  rerender();
  try {
    await invoke("set_hotkey", { config: next });
  } catch {
    // Persistence failures are logged backend-side; the desired config still took.
  }
  // The pump reconciles registration within a poll (~250ms); refetch the honest
  // outcome shortly after so the status reflects registered / combo-taken.
  setTimeout(() => {
    void invoke<HotkeyView>("get_hotkey")
      .then((v) => {
        latestHotkey = v;
        rerender();
      })
      .catch(() => {});
  }, 450);
}

function renderHotkeySection(view: HotkeyView): HTMLElement {
  const pane = section(t("windows.ui.globalshortcut"));
  const cfg = view.config;

  pane.append(helpCaption(t("windows.ui.aglobalshortcuttopauseandresume")));

  pane.append(
    toggleRow(
      t("windows.ui.enablethepauseresumeshortcut"),
      ids["settings.hotkey.enabled"],
      cfg.enabled,
      (on) => {
        void applyHotkey({ ...cfg, enabled: on });
      },
    ),
  );

  // Press-to-capture — the native global-shortcut pattern. The owner clicks the
  // field and presses their combo; the field carries the settings.hotkey.combo
  // contract id (the combo control). Writes the same HotkeyConfig fields.
  pane.append(subheadLabel(t("windows.ui.yourshortcut")));
  const combo = hotkeyComboString(cfg);
  const field = document.createElement("button");
  field.dataset.automationId = ids["settings.hotkey.combo"];
  field.classList.add("fluent-control");
  field.style.display = "flex";
  field.style.alignItems = "center";
  field.style.justifyContent = "space-between";
  field.style.gap = "10px";
  field.style.width = "100%";
  field.style.textAlign = "left";
  field.style.fontSize = "13px";
  field.style.padding = "9px 12px";
  field.style.borderRadius = "var(--radius-control)";
  field.style.border = `1px dashed ${hotkeyCapturing ? "var(--accent)" : "var(--border)"}`;
  field.style.background = hotkeyCapturing ? "var(--accent-subtle)" : "var(--bg-input)";
  field.style.color = "var(--fg)";
  field.style.cursor = "pointer";
  if (hotkeyCapturing) {
    const lead = text("span", t("windows.ui.pressyourshortcut"));
    lead.style.color = "var(--accent)";
    lead.style.fontWeight = "600";
    const hint = text("span", t("windows.ui.esctocancel"));
    hint.style.color = "var(--muted)";
    hint.style.fontSize = "12px";
    field.append(lead, hint);
    field.onclick = () => stopHotkeyCapture();
  } else if (combo) {
    const kbd = text("span", combo);
    kbd.style.fontFamily = 'ui-monospace, "Cascadia Code", Consolas, monospace';
    const hint = text("span", t("windows.ui.change"));
    hint.style.color = "var(--fg-subtle)";
    hint.style.fontSize = "12px";
    field.append(kbd, hint);
    field.onclick = () => startHotkeyCapture();
  } else {
    const lead = text("span", t("windows.ui.clickthenpressyourshortcut"));
    lead.style.color = "var(--fg-subtle)";
    const hint = text("span", t("windows.ui.set"));
    hint.style.color = "var(--accent)";
    hint.style.fontSize = "12px";
    hint.style.fontWeight = "600";
    field.append(lead, hint);
    field.onclick = () => startHotkeyCapture();
  }
  pane.append(field);
  pane.append(microCaption(t("windows.ui.holdoneormoreofctrlalt")));

  const [statusText, statusColor] = hotkeyStatusDisplay(view);
  const statusEl = automation(text("div", statusText), ids["settings.hotkey.status"]);
  statusEl.style.color = statusColor;
  pane.append(valueRow(t("windows.ui.status"), statusEl));

  // Clear — a quiet text button, present only when a combo is set.
  if (hotkeyHasCombo(cfg)) {
    const clear = document.createElement("button");
    clear.textContent = t("windows.ui.textcontent4");
    clear.dataset.automationId = ids["settings.hotkey.clear"];
    clear.style.border = "none";
    clear.style.background = "transparent";
    clear.style.color = "var(--fg-subtle)";
    clear.style.cursor = "pointer";
    clear.style.fontSize = "12px";
    clear.style.padding = "6px 0";
    clear.style.textDecoration = "underline";
    clear.onclick = () => {
      stopHotkeyCapture();
      void applyHotkey({
        enabled: false,
        ctrl: false,
        alt: false,
        shift: false,
        win: false,
        vk: 0,
      });
    };
    const clearWrap = document.createElement("div");
    clearWrap.append(clear);
    pane.append(clearWrap);
  }

  return pane;
}

// Display order: priority ids first (those present), then remaining present
// devices in enumeration order. Reorder/disable operate on this list.
function orderedMicDevices(cfg: MicConfig, devices: MicDeviceRef[]): MicDeviceRef[] {
  const byId = new Map(devices.map((d) => [d.id, d]));
  const out: MicDeviceRef[] = [];
  const seen = new Set<string>();
  for (const id of cfg.priority) {
    const d = byId.get(id);
    if (d && !seen.has(id)) {
      out.push(d);
      seen.add(id);
    }
  }
  for (const d of devices) {
    if (!seen.has(d.id)) {
      out.push(d);
      seen.add(d.id);
    }
  }
  return out;
}

async function applyMic(next: MicConfig): Promise<void> {
  latestMic = { config: next, active_id: latestMic?.active_id ?? null };
  rerender();
  try {
    await invoke("set_mic_config", { config: next });
  } catch {
    // Persistence failures are logged backend-side; the desired config still took.
  }
  // The capture loop reconciles selection within ~1s; refetch the active device.
  setTimeout(() => {
    void invoke<MicView>("get_mic_config")
      .then((v) => {
        latestMic = v;
        rerender();
      })
      .catch(() => {});
  }, 1200);
}

function reorderButton(
  glyph: string,
  enabled: boolean,
  ariaLabel: string,
  onClick: () => void,
): HTMLButtonElement {
  const b = document.createElement("button");
  b.textContent = glyph;
  b.disabled = !enabled;
  b.setAttribute("aria-label", ariaLabel);
  b.classList.add("fluent-control");
  b.style.fontSize = "13px";
  b.style.lineHeight = "1";
  b.style.padding = "3px 7px";
  b.style.border = "1px solid var(--border)";
  b.style.borderRadius = "var(--radius-control)";
  b.style.background = "var(--fill)";
  b.style.color = enabled ? "var(--fg-subtle)" : "var(--muted)";
  b.style.cursor = enabled ? "pointer" : "default";
  if (enabled) {
    b.onclick = onClick;
  }
  return b;
}

function renderMicSection(view: MicView): HTMLElement {
  const pane = section(t("windows.ui.microphones"));
  const cfg = view.config;
  const ordered = orderedMicDevices(cfg, micDevices);

  pane.append(
    helpCaption(
      t("windows.ui.thesolstoneappusesonemicrophoneat"),
    ),
  );

  // Device priority first (macOS-sibling order) — reorder + enable/disable.
  pane.append(subheadLabel(t("windows.ui.devicepriority")));
  pane.append(
    helpCaption(
      t("windows.ui.thetopenabledmicrophoneisuseduse"),
    ),
  );
  const list = automation(document.createElement("div"), ids["settings.mic.devices"]);
  list.style.display = "flex";
  list.style.flexDirection = "column";
  list.style.gap = "6px";
  list.style.padding = "4px 0";
  if (ordered.length === 0) {
    const empty = text("div", t("windows.ui.nomicrophoneinputdevices"));
    empty.style.color = "var(--muted)";
    empty.style.fontSize = "13px";
    list.append(empty);
  }
  ordered.forEach((d, idx) => {
    const disabled = cfg.disabled.includes(d.id);
    const row = document.createElement("div");
    row.style.display = "flex";
    row.style.alignItems = "center";
    row.style.gap = "8px";
    row.style.fontSize = "13px";

    const orderIds = ordered.map((x) => x.id);
    row.append(
      reorderButton("↑", idx > 0, t("windows.ui.moveup", { "name": String(d.name) }), () => {
        const o = [...orderIds];
        [o[idx - 1], o[idx]] = [o[idx], o[idx - 1]];
        void applyMic({ ...cfg, priority: o });
      }),
    );
    row.append(
      reorderButton("↓", idx < ordered.length - 1, t("windows.ui.movedown", { "name": String(d.name) }), () => {
        const o = [...orderIds];
        [o[idx + 1], o[idx]] = [o[idx], o[idx + 1]];
        void applyMic({ ...cfg, priority: o });
      }),
    );

    const label = text("span", d.name);
    label.style.flex = "1";
    if (disabled) {
      label.style.textDecoration = "line-through";
      label.style.color = "var(--muted)";
    }
    if (d.id === view.active_id) {
      const badge = text("span", t("windows.ui.activex68f50a9b"));
      badge.style.color = "var(--accent)";
      label.append(badge);
    }
    row.append(label);

    const toggle = document.createElement("button");
    toggle.textContent = disabled ? t("windows.ui.enable") : t("windows.ui.disable");
    toggle.classList.add("fluent-control");
    toggle.style.fontSize = "12px";
    toggle.style.padding = "4px 10px";
    toggle.style.border = "1px solid var(--border)";
    toggle.style.borderRadius = "var(--radius-control)";
    toggle.style.background = "var(--fill)";
    toggle.style.color = "var(--fg-subtle)";
    toggle.style.cursor = "pointer";
    toggle.onclick = () => {
      const next = disabled
        ? cfg.disabled.filter((x) => x !== d.id)
        : [...cfg.disabled, d.id];
      void applyMic({ ...cfg, disabled: next });
    };
    row.append(toggle);

    list.append(row);
  });
  pane.append(list);

  // Active device — earned from what the loop actually opened (never guessed).
  // Carries the settings.mic.active contract id.
  const activeName =
    ordered.find((d) => d.id === view.active_id)?.name ??
    (view.active_id ? t("windows.ui.selecteddevice") : t("windows.ui.nonedisplay"));
  const activeRow = document.createElement("div");
  activeRow.style.display = "flex";
  activeRow.style.gap = "6px";
  activeRow.style.fontSize = "12px";
  activeRow.style.color = "var(--fg-subtle)";
  activeRow.style.margin = "6px 0 0";
  const activeVal = automation(text("span", activeName), ids["settings.mic.active"]);
  activeVal.style.color = "var(--fg)";
  activeRow.append(text("span", t("windows.ui.activex474d1b75")), activeVal);
  pane.append(activeRow);

  // Input gain — segmented 1× / 2× / 4× / 8×.
  pane.append(subheadLabel(t("windows.ui.inputgain")));
  const gainRow = automation(document.createElement("div"), ids["settings.mic.gain"]);
  gainRow.setAttribute("role", "group");
  gainRow.setAttribute("aria-label", t("windows.ui.inputgain"));
  gainRow.style.display = "flex";
  gainRow.style.gap = "6px";
  for (const level of MIC_GAIN_LEVELS) {
    const on = cfg.gain === level;
    const b = document.createElement("button");
    b.textContent = t("windows.ui.textcontent5", { "level": String(level) });
    b.classList.add(on ? "fluent-accent" : "fluent-control");
    b.style.fontSize = "13px";
    b.style.padding = "5px 12px";
    b.style.border = on ? "1px solid var(--accent)" : "1px solid var(--border)";
    b.style.borderRadius = "var(--radius-control)";
    b.style.background = on ? "var(--accent)" : "var(--fill)";
    b.style.color = on ? "var(--accent-fg)" : "var(--fg-subtle)";
    b.style.cursor = "pointer";
    b.onclick = () => {
      void applyMic({ ...cfg, gain: level });
    };
    gainRow.append(b);
  }
  pane.append(gainRow);
  pane.append(
    microCaption(
      t("windows.ui.alouderinputforquietmicrophoneschanges"),
    ),
  );

  return pane;
}

function routeLabel(route: Route): string {
  return ROUTES.find((item) => item.route === route)?.label ?? route;
}

function navigateTo(route: Route): void {
  if (latestHealth && showsDesktopShell(latestHealth)) {
    const mapped = legacyRoute(route);
    deskRow = mapped.row;
    deskPane = mapped.pane;
    deskPhonePane = mapped.row !== "home" || mapped.pane !== "status";
    closeProofConsumer();
    focusPaneTitleOnRender = true;
    closeNavOverlay();
    rerender();
    return;
  }
  activeRoute = route;
  closeProofConsumer();
  focusPaneTitleOnRender = true;
  closeNavOverlay();
  rerender();
}

function loadingCaption(): HTMLElement {
  const cap = helpCaption(t("windows.ui.notavailablerightnow"));
  cap.style.padding = "18px 20px";
  return cap;
}

function clearLastSectionDivider(container: HTMLElement): void {
  const sections = Array.from(container.children).filter(
    (child): child is HTMLElement =>
      child instanceof HTMLElement && child.tagName.toLowerCase() === "section",
  );
  if (sections.length === 0) {
    return;
  }
  sections[sections.length - 1].style.borderBottom = "none";
}

const BROWSER_COPY = {
  connected: t("windows.desktop.shared.copy.sourcesbrowserconnectednow"),
  none: t("windows.ui.nobrowserconnectednow"),
  paused: t("windows.ui.pausedwiththerestofthesolstone"),
  held: t("windows.desktop.shared.copy.sourcesbrowserheld"),
  full: t("windows.ui.noroommorerightnownew"),
  notPaired: t("windows.ui.pairwithyourjournalfirst"),
  setup:
    t("windows.ui.ifyouhaventyetaddthe"),
  failed: t("windows.ui.keptonthispcnotreachingyour"),
  discard: t("windows.desktop.shared.copy.sourcesbrowserdiscard"),
  discardConfirm: t("windows.desktop.shared.copy.sourcesbrowserdiscardconfirm"),
  discardConfirmButton: t("windows.desktop.shared.copy.sourcesbrowserdiscardcommit"),
  cancel: t("windows.desktop.shared.setup.cancel"),
  discarded: t("windows.browser.discarded"),
  discardFailed: t("windows.ui.thisstepcouldntfinishtryagain"),
} as const;

const BROWSER_NAMES: Record<string, string> = { chrome: "Chrome", edge: "Edge", firefox: "Firefox" };

function browserStateText(status: BrowserStatus): string {
  // The owner's own move first, then what the app is holding.
  if (status.capture === "not_paired") {
    return BROWSER_COPY.notPaired;
  }
  if (status.capture === "paused") {
    return BROWSER_COPY.paused;
  }
  if (status.custody.full) {
    return status.delivery === "failed"
      ? t("windows.tray.text", { "tooltip": String(BROWSER_COPY.full), "notice": String(BROWSER_COPY.failed) })
      : BROWSER_COPY.full;
  }
  if (status.delivery === "failed" && status.custody.held_bytes > 0) {
    return BROWSER_COPY.failed;
  }
  switch (status.capture) {
    case "permitted": {
      if (status.connected.length === 0) {
        return BROWSER_COPY.none;
      }
      const names = [...new Set(status.connected.map((c) => BROWSER_NAMES[c.brand] ?? c.brand))];
      const joined = new Intl.ListFormat(formatLocale, { style: "long", type: "conjunction" }).format(names);
      return t("windows.desktop.shared.copy.text", { "value": String(BROWSER_COPY.connected), "value2": joined });
    }
    case "intake_off":
    case "unavailable":
      return BROWSER_COPY.held;
  }
}

function quietButton(labelText: string, onClick: () => void): HTMLButtonElement {
  const b = document.createElement("button");
  b.type = "button";
  b.textContent = labelText;
  b.style.border = "none";
  b.style.background = "transparent";
  b.style.color = "var(--fg-subtle)";
  b.style.cursor = "pointer";
  b.style.fontSize = "12px";
  b.style.padding = "6px 12px 6px 0";
  b.style.textDecoration = "underline";
  b.onclick = onClick;
  return b;
}

async function discardRefusedBrowserPages(): Promise<void> {
  browserDiscard = "busy";
  requestRerender();
  const result = await invoke<"removed" | "unfinished" | "nothing" | null>("browser_discard_refused").catch(() => null);
  latestBrowser = await invoke<BrowserStatus | null>("browser_status").catch(() => latestBrowser);
  browserDiscard = result === "removed" ? "done" : result === "nothing" ? "idle" : "failed";
  requestRerender();
}

function browserStorageFailed(status: BrowserStatus | null): boolean {
  return status?.custody.failed === true || status?.local_io_failed === true;
}

/** Whether pages can be discarded, closing a step the status no longer supports. */
function settleBrowserDiscard(status: BrowserStatus | null): boolean {
  const removable = status?.removable === true;
  const over = browserDiscard === "done"
    ? removable || browserStorageFailed(status)
    : browserDiscard !== "busy" && !removable;
  if (over) browserDiscard = "idle";
  return removable;
}

function browserRetryButton(): HTMLButtonElement {
  const button = deskAction(t("windows.desktop.shared.copy.tryagain"), async () => {
    browserReopenBusy = true;
    browserReopenFailed = false;
    requestRerender();
    const next = await invoke<BrowserStatus | null>("browser_reopen_custody").catch(() => null);
    if (next) latestBrowser = next;
    browserReopenFailed = !next || browserStorageFailed(next);
    browserReopenBusy = false;
    requestRerender();
  });
  button.disabled = browserReopenBusy;
  return button;
}

async function openBrowserStore(brand: string): Promise<void> {
  const opened = await invoke<boolean>("open_browser_store", { brand }).catch(() => false);
  browserStoreFailure = opened ? null : brand;
  requestRerender();
}

function appendBrowserStores(container: HTMLElement, status: BrowserStatus, button: typeof quietButton): void {
  for (const brand of status.stores) {
    const name = BROWSER_NAMES[brand] ?? brand;
    const add = button(t("windows.ui.addto", { value: name }), () => void openBrowserStore(brand));
    add.dataset.brand = brand;
    container.append(add);
  }
  if (!browserStoreFailure || !status.stores.includes(browserStoreFailure)) {
    browserStoreFailure = null;
    return;
  }
  const err = text("div", t("windows.ui.couldntopenthestorepagein", {
    value: BROWSER_NAMES[browserStoreFailure] ?? browserStoreFailure,
  }));
  automation(err, ids["settings.sources.browser.storeError"]);
  err.style.color = "var(--danger)";
  container.append(err);
}

function renderBrowserRows(status: BrowserStatus): HTMLElement[] {
  const failed = browserStorageFailed(status);
  const removable = settleBrowserDiscard(status);
  const state = text("div", failed
    ? (browserDiscard === "idle" ? t("windows.browser.storagefailed") : "")
    : browserStateText(status));
  const rows: HTMLElement[] = [valueRow(t("windows.desktop.shared.copy.sourcesbrowserpages"), selectable(state))];
  if (failed && browserDiscard === "idle") {
    rows.push(valueRow("", browserRetryButton()));
    if (browserReopenFailed) {
      const err = text("div", t("windows.browser.reopenfailed"));
      err.style.color = "var(--danger)";
      rows.push(valueRow("", err));
    }
  } else {
    browserReopenFailed = false;
  }
  if (failed || status.connected.length || status.capture === "not_paired") {
    browserStoreFailure = null;
  } else {
    const block = document.createElement("div");
    const guidance = text("div", BROWSER_COPY.setup);
    automation(guidance, ids["settings.sources.browser.offer"]);
    const storesContainer = document.createElement("div");
    automation(storesContainer, ids["settings.sources.browser.stores"]);
    appendBrowserStores(storesContainer, status, quietButton);
    block.append(guidance, storesContainer);
    rows.push(valueRow("", block));
  }
  if (!removable && browserDiscard === "idle") {
    return rows;
  }
  const box = document.createElement("div");
  const actions = document.createElement("div");
  if (browserDiscard === "confirm") {
    box.append(text("div", BROWSER_COPY.discardConfirm));
    actions.append(
      quietButton(BROWSER_COPY.discardConfirmButton, () => void discardRefusedBrowserPages()),
      quietButton(BROWSER_COPY.cancel, () => {
        browserDiscard = "idle";
        requestRerender();
      }),
    );
  } else if (browserDiscard === "busy") {
    const busy = quietButton(BROWSER_COPY.discard, () => {});
    busy.disabled = true;
    busy.setAttribute("aria-busy", "true");
    actions.append(busy);
  } else if (removable) {
    actions.append(
      quietButton(BROWSER_COPY.discard, () => {
        browserDiscard = "confirm";
        requestRerender();
      }),
    );
  }
  if (browserDiscard === "done") {
    box.append(text("div", BROWSER_COPY.discarded));
  } else if (browserDiscard === "failed") {
    const failed = text("div", BROWSER_COPY.discardFailed);
    failed.style.color = "var(--danger)";
    box.append(text("strong", BROWSER_COPY.discard), failed);
  }
  box.append(actions);
  rows.push(valueRow("", box));
  return rows;
}

const OBSIDIAN_COPY = {
  label: "Obsidian",
  explain:
    t("windows.ui.solstoneapptakesnotesonevault"),
  foundLabel: t("windows.ui.vaultscomputer"),
  noneFound: t("windows.ui.solstoneappdidntfindvault"),
  use: t("windows.ui.usevault"),
  chooseFolder: t("windows.ui.choosefolder"),
  refusedNotVault: t("windows.ui.thatfolderisntobsidianvault"),
  refusedName: t("windows.ui.thatfoldersnamecant"),
  couldNotTurnOn: t("windows.ui.couldntturntryagain"),
  checking: t("windows.ui.waitingreachjournal"),
  waitingUpdate: t("windows.ui.waitingjournalupdate"),
  waitingUpdateDetail: t("windows.ui.journalneedsupdatebeforecantake"),
  on: t("windows.desktop.shared.app.settingsdiagnosticson"),
  paused: t("windows.ui.pausedxa7a9dc5b"),
  needsAttention: t("windows.desktop.shared.copy.settingstabattentiona11y"),
  vault: t("windows.obsidian.vault"),
  lastChecked: t("windows.ui.lastchecked"),
  notOnDevice: t("windows.ui.notonthiscomputer"),
  tooLarge: t("windows.ui.toolargebring"),
  attentionVault:
    t("windows.ui.solstoneappcantreadvault"),
  attentionPart: t("windows.ui.partvaultcantberead"),
  attentionStorage: t("windows.ui.solstoneappcouldntsaveits"),
  warningHeading: t("windows.ui.vaultwithnamealreadyjournal"),
  waitingAnswer: t("windows.ui.waitingforyouranswer"),
  continue: t("windows.desktop.shared.copy.setupcontinue"),
  cancel: t("windows.desktop.shared.setup.cancel"),
  turnOff: t("windows.ui.turnoff"),
  turnOffNote:
    t("windows.ui.turningoffstopsbringingchangeswhat"),
} as const;

/** Every screenshots string, by its id in the locked owner copy. */
const SCREENSHOTS_COPY = {
  S1: t("windows.ui.screenshots"),
  S4: (folder: string) => t("windows.ui.from", { "value": String(folder) }),
  S5: (done: number, total: number) => t("windows.ui.arg0ofarg1inyourjournal", { "arg0": String(done), "arg1": String(total) }),
  S6: (done: number, total: number) => t("windows.ui.screenshotsinjournal", { count: total, done: String(done), total: String(total) }),
  S7: t("windows.ui.frombeforetoday"),
  S8: {
    thirty_days: t("windows.ui.thelast30days"),
    six_months: t("windows.ui.thelast6months"),
    year: t("windows.ui.thelastyear"),
    all: t("windows.ui.allofit"),
    nothing: t("windows.ui.nothingfrombeforetoday"),
  } as Record<ScreenshotsSpan, string>,
  S9: t("windows.ui.youllseehowmanyscreenshotstherearebeforeanycomei"),
  S10: (count: number) => t("windows.screenshots.bringcount", {count, display: number(count)}),
  S10Today: t("windows.ui.startfromtoday"),
  checking: t("windows.ui.checking"),
  S11: t("windows.ui.choosehowfarbacktostartthenbringthemin"),
  S12: t("windows.ui.couldntcountyourscreenshots"),
  S12Action: t("windows.desktop.shared.copy.tryagain"),
  S14: t("windows.ui.ascreenshotalreadyinyourjournalstaysthereifyoude"),
  S15: t("windows.ui.whatsalreadyinyourjournalstayswhenyoupauseorturn"),
  /** S16's second sentence: under the computer's whole pause it stands alone. */
  S16ComputerPause: t("windows.ui.screenshotsyoutakewhileitspauseddontcomein"),
  S17: t("windows.ui.screenshotsalreadyinyourjournalarentbroughtinaga"),
  S18: t("windows.ui.lastchecked"),
  S19: t("windows.ui.waitingtogotoyourjournal"),
  S20: (count: number) => quantity("screenshots", count),
  S21: t("windows.ui.waitingforajournalupdateyourscreenshotswaitonthi"),
  S22: t("windows.ui.folder"),
  S23: t("windows.ui.onlywhatthesolstoneappcantellisascreenshotcomesi"),
  D1: t("windows.ui.whilethisisonthesolstoneapptakesinthescreenshots"),
  D3: (folder: string) => t("windows.ui.otherfilesinarg0staywheretheyare", { "arg0": String(folder) }),
  D8: t("windows.ui.couldntfindascreenshotsfolderonthispcchoosethefo"),
  D9: (folder: string) => t("windows.ui.thearg0folderisntonthispcanymore", { "arg0": String(folder) }),
  unreadable: (folder: string) => t("windows.screenshots.unreadable", { folder }),
  D12: (count: number) => t("windows.screenshots.cantcount", {count, display: number(count, {useGrouping:false})}),
  D13: (count: number) => t("windows.screenshots.unreadablecount", {count, display: number(count, {useGrouping:false})}),
  D13Action: t("windows.desktop.shared.copy.tryagain"),
  D15: t("windows.ui.moreaboutthis"),
  D16: (folder: string) => t("windows.ui.everypicturesavedinarg0comesinnotonlyyourscreens", { "arg0": String(folder) }),
  D17: t("windows.ui.ascreenshotthatsonlycopiedtotheclipboardisntsave"),
  chooseFolder: t("windows.ui.chooseafolderxdbec742d"),
  resume: t("windows.desktop.shared.setup.wizardpausefailure2"),
} as const;

function obsidianWarningText(warning: NonNullable<ObsidianStatus["warning"]>): string {
  const parsed = warning.last_synced_at ? new Date(warning.last_synced_at) : null;
  const date = parsed && !Number.isNaN(parsed.getTime()) ? parsed.toLocaleDateString(formatLocale, {year:"numeric",month:"short",day:"numeric"}) : null;
  if (warning.device && date) return t("windows.obsidian.warningdevicedate", { vault: String(warning.vault), device: String(warning.device), date: String(date) });
  if (warning.device) return t("windows.obsidian.warningdevice", { vault: String(warning.vault), device: String(warning.device) });
  if (date) return t("windows.obsidian.warningdate", { vault: String(warning.vault), date: String(date) });
  return t("windows.obsidian.warning", { vault: String(warning.vault) });
}

function obsidianProgressText(sync: NonNullable<ObsidianStatus["first_sync"]>): string {
  return t("windows.ui.notesinjournal", { count: sync.found, sent: String(sync.sent), found: String(sync.found) });
}

/** The tile line while Obsidian sets up: what it is waiting on, never a generic one. */
function obsidianSettingUpLine(status: ObsidianStatus | null): string | undefined {
  if (status?.state === "confirm" && status.warning) return OBSIDIAN_COPY.waitingAnswer;
  if (status?.state === "waiting_for_journal_update") return OBSIDIAN_COPY.waitingUpdate;
  return undefined;
}

/** What the Obsidian page shows once a vault is chosen: progress, what waits, and what stays out. */
function obsidianDeskStatus(status: ObsidianStatus): HTMLElement | null {
  if (status.state === "off" || status.state === "confirm") return null;
  const block = document.createElement("div");
  block.className = "desk-facts";
  const fact = (label: string, value: string): void => {
    const row = document.createElement("div");
    row.className = "desk-fact";
    const name = text("span", label);
    name.className = "desk-fact-label";
    const shown = text("span", value);
    shown.className = "desk-fact-value";
    row.append(name, shown);
    block.append(row);
  };
  if (status.vault) fact(OBSIDIAN_COPY.vault, status.vault);
  fact(OBSIDIAN_COPY.lastChecked, lastSyncedLabel(status.last_checked_ms, nowSecs()));
  if (status.not_on_device > 0) fact(OBSIDIAN_COPY.notOnDevice, String(status.not_on_device));
  if (status.too_large > 0) fact(OBSIDIAN_COPY.tooLarge, String(status.too_large));
  return block;
}

function obsidianStateText(state: ObsidianStateName): string {
  switch (state) {
    case "checking":
      return OBSIDIAN_COPY.checking;
    case "confirm":
      return "";
    case "on":
      return OBSIDIAN_COPY.on;
    case "paused":
      return OBSIDIAN_COPY.paused;
    case "waiting_for_journal_update":
      return OBSIDIAN_COPY.waitingUpdate;
    case "needs_attention":
      return OBSIDIAN_COPY.needsAttention;
    case "off":
      return t("windows.desktop.shared.app.microphonemodeoff");
  }
}

function obsidianAttentionText(attention: ObsidianAttention): string {
  switch (attention) {
    case "vault_unreadable":
      return OBSIDIAN_COPY.attentionVault;
    case "part_unreadable":
      return OBSIDIAN_COPY.attentionPart;
    case "storage":
      return OBSIDIAN_COPY.attentionStorage;
  }
}

function obsidianRefusalText(refusal: ObsidianRefusal): string {
  return refusal === "not_a_vault" ? OBSIDIAN_COPY.refusedNotVault : OBSIDIAN_COPY.refusedName;
}

async function refreshObsidianFound(): Promise<void> {
  const listed = await invoke<ObsidianVault[] | null>("obsidian_found_vaults").catch(() => null);
  obsidianFound = listed ?? [];
  requestRerender();
}

async function applyObsidianDocument(run: Promise<ObsidianDocument | null>): Promise<void> {
  obsidianBusy = true;
  obsidianFailed = false;
  requestRerender();
  try {
    const document = await run;
    if (document) {
      latestObsidian = document.status;
      obsidianRefusal = document.refusal ?? null;
      if (document.failed) obsidianFailed = true;
      obsidianUnsaved = document.choice_unsaved ?? false;
    }
  } catch {
    obsidianFailed = true;
  }
  obsidianBusy = false;
  await refreshObsidianFound();
}

function renderObsidianRows(status: ObsidianStatus): HTMLElement[] {
  const stateValue = selectable(automation(text("div", obsidianStateText(status.state)), ids["settings.sources.obsidian.state"]));
  const rows: HTMLElement[] = [valueRow(OBSIDIAN_COPY.label, stateValue)];

  if (status.state === "off") {
    const block = document.createElement("div");
    const explain = text("div", OBSIDIAN_COPY.explain);
    explain.style.margin = "0 0 8px";
    block.append(explain);
    const found = document.createElement("div");
    automation(found, ids["settings.sources.obsidian.found"]);
    if (obsidianFound.length > 0) {
      found.append(text("div", OBSIDIAN_COPY.foundLabel));
      for (const vault of obsidianFound) {
        const row = document.createElement("div");
        row.style.display = "flex";
        row.style.alignItems = "center";
        row.style.gap = "10px";
        row.style.padding = "4px 0";
        row.append(selectable(text("div", vault.name)));
        const use = actionButton(OBSIDIAN_COPY.use, undefined, !obsidianBusy, () => {
          obsidianRefusal = null;
          void applyObsidianDocument(invoke<ObsidianDocument | null>("obsidian_use_found_vault", { path: vault.path }));
        }, obsidianBusy, "standard");
        row.append(use);
        found.append(row);
      }
    } else {
      found.append(text("div", OBSIDIAN_COPY.noneFound));
    }
    block.append(found);
    const choose = actionButton(OBSIDIAN_COPY.chooseFolder, ids["settings.sources.obsidian.choose"], !obsidianBusy, () => {
      obsidianRefusal = null;
      void applyObsidianDocument(invoke<ObsidianDocument | null>("obsidian_choose_folder"));
    }, obsidianBusy, "standard");
    const actions = document.createElement("div");
    actions.style.marginTop = "8px";
    actions.append(choose);
    block.append(actions);
    if (obsidianRefusal !== null || obsidianFailed) {
      const refusal = text("div", obsidianRefusal !== null ? obsidianRefusalText(obsidianRefusal) : OBSIDIAN_COPY.couldNotTurnOn);
      refusal.style.color = "var(--danger)";
      refusal.style.marginTop = "6px";
      block.append(automation(refusal, ids["settings.sources.obsidian.refusal"]));
    }
    if (obsidianUnsaved) block.append(unsavedChoice("obsidian"));
    rows.push(valueRow("", block));
    return rows;
  }

  if (status.state === "confirm" && status.warning) {
    const block = document.createElement("div");
    const heading = text("div", OBSIDIAN_COPY.warningHeading);
    heading.style.fontWeight = "600";
    heading.style.marginBottom = "4px";
    block.append(heading, automation(text("div", obsidianWarningText(status.warning)), ids["settings.sources.obsidian.warning"]));
    const actions = document.createElement("div");
    actions.style.display = "flex";
    actions.style.gap = "8px";
    actions.style.marginTop = "8px";
    actions.append(
      actionButton(OBSIDIAN_COPY.continue, ids["settings.sources.obsidian.continue"], !obsidianBusy, () => {
        void applyObsidianDocument(invoke<ObsidianDocument | null>("obsidian_continue_warning"));
      }, obsidianBusy),
      actionButton(OBSIDIAN_COPY.cancel, ids["settings.sources.obsidian.cancel"], !obsidianBusy, () => {
        void applyObsidianDocument(invoke<ObsidianDocument | null>("obsidian_cancel_warning"));
      }, obsidianBusy, "standard"),
    );
    block.append(actions);
    rows.push(valueRow("", block));
    return rows;
  }

  if (status.vault) {
    rows.push(valueRow(OBSIDIAN_COPY.vault, selectable(text("div", status.vault))));
  }
  if (status.state === "waiting_for_journal_update") {
    rows.push(valueRow("", text("div", OBSIDIAN_COPY.waitingUpdateDetail)));
  }
  if (status.first_sync) {
    rows.push(valueRow("", selectable(text("div", obsidianProgressText(status.first_sync)))));
  }
  if (status.waiting > 0) {
    rows.push(valueRow("", selectable(text("div", t("windows.ui.waitingsynccount", { count: status.waiting })))));
  }
  rows.push(valueRow(OBSIDIAN_COPY.lastChecked, selectable(text("div", lastSyncedLabel(status.last_checked_ms, nowSecs())))));
  if (status.not_on_device > 0) {
    rows.push(valueRow(OBSIDIAN_COPY.notOnDevice, selectable(text("div", String(status.not_on_device)))));
  }
  if (status.too_large > 0) {
    rows.push(valueRow(OBSIDIAN_COPY.tooLarge, selectable(text("div", String(status.too_large)))));
  }
  if (status.attention) {
    const attention = automation(text("div", obsidianAttentionText(status.attention)), ids["settings.sources.obsidian.attention"]);
    attention.style.color = "var(--danger)";
    rows.push(valueRow("", attention));
  }
  const offBlock = document.createElement("div");
  offBlock.append(
    actionButton(OBSIDIAN_COPY.turnOff, ids["settings.sources.obsidian.turnOff"], !obsidianBusy, () => {
      void applyObsidianDocument(invoke<ObsidianDocument | null>("obsidian_turn_off"));
    }, obsidianBusy, "standard"),
  );
  const offNote = text("div", OBSIDIAN_COPY.turnOffNote);
  offNote.style.fontSize = "12px";
  offNote.style.color = "var(--fg-subtle)";
  offNote.style.marginTop = "6px";
  offBlock.append(offNote);
  rows.push(valueRow("", offBlock));
  return rows;
}

function renderSourceControl(
  kind: SourceKind,
  report: SourceReport | undefined,
  stateId: string,
  switchId: string,
  dump: HealthDump,
): HTMLElement {
  const wrap = document.createElement("div");
  wrap.style.display = "flex";
  wrap.style.flexWrap = "wrap";
  wrap.style.alignItems = "center";
  wrap.style.gap = "10px";

  const enabled = isSourceEnabled(dump.setup, kind);
  // Desktop activity's switch is the owner's choice; whether it runs also follows screen.
  const switchOn = kind === "desktop_activity" ? dump.setup?.desktop_activity_allowed === true : enabled;
  const status = deriveSourceStatus(enabled, isSourcePaused(dump, kind), report);
  const failed = dump.setup?.failed_sources?.find((f) => f.kind === kind);

  const accessibleName =
    kind === "mic"
      ? t("windows.ui.microphone")
      : kind === "system_audio"
        ? t("windows.ui.computersound")
        : kind === "desktop_activity"
          ? t("windows.ui.desktopactivity")
          : t("windows.ui.screen");

  const toggle = toggleRow("", switchId, switchOn, (on) => {
    void invoke("set_source_enabled", { kind, enabled: on }).then(() => retryHealth());
  });
  const input = toggle.querySelector("input");
  if (input) {
    input.setAttribute("aria-label", accessibleName);
    if (status !== null) {
      input.dataset.status = status;
    }
  }
  if (status !== null) {
    toggle.dataset.status = status;
  }

  const needsPermission = isAccessDenied(report);
  const pillEl = selectable(automation(sourcePill(status, needsPermission), stateId));
  wrap.append(toggle, pillEl);
  if (status === "unavailable" && needsPermission && kind === "mic") {
    wrap.append(
      actionButton(t("windows.ui.openwindowssettings"), ids["settings.sources.mic.permission"], true, () =>
        void invoke("open_microphone_privacy_settings"),
      ),
    );
  }
  if (failed) {
    const failEl = text("div", sourceSaveFailureMessage(failed, switchOn));
    failEl.classList.add("save-failure");
    failEl.style.flexBasis = "100%";
    wrap.append(failEl);
  }
  return wrap;
}

const ACTIVITY_SENTENCE =
  t("windows.ui.addappnameswindowtitlesandpage");

function renderDesktopActivityControl(
  report: SourceReport | undefined,
  dump: HealthDump,
): HTMLElement {
  const container = document.createElement("div");
  const control = renderSourceControl(
    "desktop_activity",
    report,
    ids["settings.sources.desktopActivity.state"],
    ids["settings.sources.desktopActivity.enabled"],
    dump,
  );
  container.append(control);

  const sentence = text("div", ACTIVITY_SENTENCE);
  sentence.style.fontSize = "12px";
  sentence.style.color = "var(--fg-subtle)";
  sentence.style.margin = "8px 0 6px";
  sentence.style.lineHeight = "1.4";
  container.append(sentence);

  const titlesEnabled = dump.setup?.desktop_activity_window_titles ?? false;
  const addressesEnabled = dump.setup?.desktop_activity_page_addresses ?? false;

  const titlesToggle = toggleRow(
    t("windows.desktop.shared.settings.windowtitles"),
    ids["settings.sources.desktopActivity.windowTitles"],
    titlesEnabled,
    (on) => {
      void invoke("set_desktop_activity_window_titles", { enabled: on }).catch(() => undefined).then(() => retryHealth());
    },
  );
  titlesToggle.style.padding = "2px 0";

  const addressesToggle = toggleRow(
    t("windows.ui.pageaddressesedgeandchrome"),
    ids["settings.sources.desktopActivity.pageAddresses"],
    addressesEnabled,
    (on) => {
      void invoke("set_desktop_activity_page_addresses", { enabled: on }).catch(() => undefined).then(() => retryHealth());
    },
  );
  addressesToggle.style.padding = "2px 0";

  const throughPauseToggle = toggleRow(
    t("windows.ui.keeponwhilepausedorscreenis"),
    ids["settings.sources.desktopActivity.throughPause"],
    dump.setup?.desktop_activity_through_pause ?? false,
    (on) => {
      void invoke("set_desktop_activity_through_pause", { enabled: on }).catch(() => undefined).then(() => retryHealth());
    },
  );
  throughPauseToggle.style.padding = "2px 0";

  for (const [toggle, failed] of [
    [titlesToggle, dump.setup?.desktop_activity_window_titles_save_failed],
    [addressesToggle, dump.setup?.desktop_activity_page_addresses_save_failed],
    [throughPauseToggle, dump.setup?.desktop_activity_through_pause_save_failed],
  ] as const) {
    container.append(toggle);
    if (failed) {
      const failure = text("div", t("windows.ui.couldnotsavethischoiceitmay"));
      failure.classList.add("save-failure");
      container.append(failure);
    }
  }
  return container;
}
const savedChoicesUnread =
  t("windows.ui.couldntreadyoursavedsourcechoices");

function renderSourcesSection(dump: HealthDump): HTMLElement {
  if (dump.setup?.sequence_enabled !== true) {
    const sources = section(t("windows.desktop.shared.app.sourcestitle"));
    if (dump.setup?.setup_read_failed === true) {
      const failureNotice = text("div", savedChoicesUnread);
      failureNotice.classList.add("save-failure");
      sources.prepend(failureNotice);
    }
    for (const [kind, label, id] of [
      ["screen", t("windows.ui.screen"), ids["settings.sources.screen.state"]],
      ["system_audio", t("windows.ui.computersound"), ids["settings.sources.systemAudio.state"]],
      ["mic", t("windows.ui.microphone"), ids["settings.sources.mic.state"]],
      ["desktop_activity", t("windows.ui.desktopactivity"), ids["settings.sources.desktopActivity.state"]],
    ] as const) {
      const report = sourceByKind(dump, kind);
      sources.append(valueRow(label, selectable(automation(sourcePill(deriveSourceStatus(isSourceEnabled(dump.setup, kind), isSourcePaused(dump, kind), report), isAccessDenied(report)), id))));
    }
    if (latestBrowser) sources.append(...renderBrowserRows(latestBrowser));
    if (latestObsidian) sources.append(...renderObsidianRows(latestObsidian));
    return sources;
  }
  const sources = section(t("windows.desktop.shared.app.sourcestitle"));
  if (dump.setup?.setup_read_failed === true) {
    const failureNotice = text("div", savedChoicesUnread);
    failureNotice.classList.add("save-failure");
    sources.prepend(failureNotice);
  }
  const screen = sourceByKind(dump, "screen");
  const systemAudio = sourceByKind(dump, "system_audio");
  const mic = sourceByKind(dump, "mic");
  const desktopActivity = sourceByKind(dump, "desktop_activity");
  sources.append(
    valueRow(
      t("windows.ui.screen"),
      renderSourceControl("screen", screen, ids["settings.sources.screen.state"], ids["settings.sources.screen.enabled"], dump),
    ),
    valueRow(
      t("windows.ui.computersound"),
      renderSourceControl("system_audio", systemAudio, ids["settings.sources.systemAudio.state"], ids["settings.sources.systemAudio.enabled"], dump),
    ),
    valueRow(
      t("windows.ui.microphone"),
      renderSourceControl("mic", mic, ids["settings.sources.mic.state"], ids["settings.sources.mic.enabled"], dump),
    ),
    valueRow(
      t("windows.ui.desktopactivity"),
      renderDesktopActivityControl(desktopActivity, dump),
    ),
  );
  sources.append(renderStartAtLoginControl(dump));

  const hasSourceSaveFailure = Boolean(
    (dump.setup?.failed_sources && dump.setup.failed_sources.length > 0) ||
    dump.setup?.desktop_activity_window_titles_save_failed ||
    dump.setup?.desktop_activity_page_addresses_save_failed ||
    dump.setup?.desktop_activity_through_pause_save_failed,
  );
  if (hasSourceSaveFailure) {
    const failureEl = document.createElement("div");
    failureEl.classList.add("save-failure");
    const retryBtn = actionButton(
      t("windows.desktop.shared.settings.textcontent"),
      ids["settings.sources.saveRetry"],
      true,
      () => {
        void invoke("retry_save").then(() => retryHealth());
      },
    );
    failureEl.append(retryBtn);
    sources.append(failureEl);
  }
  if (latestBrowser) {
    sources.append(...renderBrowserRows(latestBrowser));
  }
  if (latestObsidian) {
    sources.append(...renderObsidianRows(latestObsidian));
  }
  return sources;
}

function statusSeverity(phase: AppPhase): Severity {
  switch (phase) {
    case "observing":
      return "ok";
    case "error":
      return "attention";
    case "idle":
    case "starting":
    case "paused":
      return "neutral";
  }
}

function syncSummary(dump: HealthDump): string {
  const pairing = presentedPairing(dump.sync.pairing);
  switch (pairing.phase) {
    case "not_paired":
      return t("windows.ui.pairtodelivertoyourjournal");
    case "pairing":
    case "awaiting_confirmation":
    case "failed":
      return pairingPhaseLabel(pairing);
    case "paired":
      return journalStatus(deskJournalInput(dump)).pill;
  }
}

function sourceGlanceToken(source: SourceReport | undefined, isMic: boolean): string {
  if (!source) {
    return t("windows.ui.notreported");
  }
  if (isAccessDenied(source)) {
    return t("windows.ui.needspermission");
  }

  switch (source.status) {
    case "active":
      return stateWord("on");
    case "inactive":
      return stateWord("off");
    case "no_input_device":
      return isMic ? t("windows.ui.nonedisplay") : t("windows.ui.noinputdevice");
    case "faulted":
      return t("windows.ui.attentionneeded");
  }
}

function isSourceGlanceOn(source: SourceReport | undefined): boolean {
  return Boolean(source && !isAccessDenied(source) && source.status === "active");
}

function sourcesGlance(dump: HealthDump): string {
  const screenReport = sourceByKind(dump, "screen");
  const systemAudioReport = sourceByKind(dump, "system_audio");
  const micReport = sourceByKind(dump, "mic");
  const activityReport = sourceByKind(dump, "desktop_activity");
  if (
    isSourceGlanceOn(screenReport) &&
    isSourceGlanceOn(systemAudioReport) &&
    isSourceGlanceOn(micReport) &&
    isSourceGlanceOn(activityReport)
  ) {
    return t("windows.ui.allsourceson");
  }
  const screen = sourceGlanceToken(screenReport, false);
  const systemAudio = sourceGlanceToken(systemAudioReport, false);
  const mic = sourceGlanceToken(micReport, true);
  const activity = sourceGlanceToken(activityReport, false);
  return t("windows.ui.screenarg0computersoundarg1micarg2desktopactivit", { "arg0": String(screen), "arg1": String(systemAudio), "arg2": String(mic), "arg3": String(activity) });
}

function statusLabelNode(labelText: string): HTMLElement {
  const node = text("span", labelText);
  node.classList.add("settings-status-label");
  return node;
}

function statusValueNode(value: HTMLElement): HTMLElement {
  const node = document.createElement("span");
  node.classList.add("settings-status-value");
  node.append(value);
  return node;
}

function statusTextValue(value: string): HTMLElement {
  return statusValueNode(text("span", value));
}

function statusLine(labelText: string, value: HTMLElement): HTMLElement {
  const row = document.createElement("div");
  row.classList.add("settings-status-line");
  row.append(statusLabelNode(labelText), statusValueNode(value));
  return row;
}

function statusButton(labelText: string, value: string, route: Route): HTMLButtonElement {
  const row = document.createElement("button");
  row.type = "button";
  row.classList.add("settings-status-button", "fluent-control");
  row.onclick = () => navigateTo(route);
  row.append(statusLabelNode(labelText), statusTextValue(value));
  return row;
}

// Segments end on 5-minute clock boundaries, so the countdown runs 5:00 down to
// 0:01. A rotation always sends a fresh reading; wrapping only bridges the gap.
const SEGMENT_SECS = 300;

function nextSaveRemaining(secs: number, elapsed: number): number {
  return ((((secs - elapsed - 1) % SEGMENT_SECS) + SEGMENT_SECS) % SEGMENT_SECS) + 1;
}

function nextSaveLabel(remaining: number): string {
  const secs = Math.max(0, Math.floor(remaining));
  return t("windows.time.nextsave", { minutes: String(Math.floor(secs / 60)), seconds: String(String(secs % 60).padStart(2, "0")) });
}

function lastSyncedLabel(syncedAtMs: number | null | undefined, secsNow: number): string {
  if (syncedAtMs == null) {
    return t("windows.ui.notyet");
  }
  const secs = Math.max(0, secsNow - Math.floor(syncedAtMs / 1000));
  if (secs < 60) {
    return t("windows.desktop.shared.app.justnow");
  }
  if (secs < 3600) {
    const m = Math.floor(secs / 60);
    return t("windows.ui.minuteago", { count: m });
  }
  if (secs < 86400) {
    const h = Math.floor(secs / 3600);
    return t("windows.ui.hourago", { count: h });
  }
  const d = Math.floor(secs / 86400);
  return t("windows.ui.dayago", { count: d });
}

function updateStatusClocks(): void {
  const now = nowSecs();
  const elapsed = healthReceivedAt == null ? 0 : now - healthReceivedAt;
  const secs = latestHealth?.segment_seconds_remaining;
  if (nextSaveEl && secs != null) {
    const nextText = nextSaveLabel(nextSaveRemaining(secs, elapsed));
    if (nextSaveEl.textContent !== nextText) {
      nextSaveEl.textContent = nextText;
    }
  }
  if (lastSyncedEl && latestHealth) {
    const syncedText = lastSyncedLabel(latestHealth.sync.upload.last_successful_sync, now);
    if (lastSyncedEl.textContent !== syncedText) {
      lastSyncedEl.textContent = syncedText;
    }
  }
}

function renderStatusStrip(dump: HealthDump): HTMLElement {
  const strip = document.createElement("div");
  strip.classList.add("settings-status-strip");
  const statePill = pill(statusStateLabel(dump), statusSeverity(dump.app_state));
  trackPausePill(dump, statePill);
  strip.append(
    statusLine(
      t("windows.ui.state"),
      automation(statePill, ids["settings.status.appState.state"]),
    ),
  );
  if (dump.app_state === "observing" && dump.segment_seconds_remaining != null) {
    nextSaveEl = automation(text("span", nextSaveLabel(dump.segment_seconds_remaining)), ids["settings.status.nextSave"]);
    strip.append(statusLine(t("windows.ui.nextsave"), nextSaveEl));
  }
  strip.append(statusButton(t("windows.desktop.shared.about.pendingsettingstab"), syncSummary(dump), "journal"));
  if (dump.sync.pairing.phase === "paired") {
    lastSyncedEl = automation(
      text("span", lastSyncedLabel(dump.sync.upload.last_successful_sync, nowSecs())),
      ids["settings.status.lastSynced"],
    );
    strip.append(statusLine(t("windows.ui.journallastreached"), lastSyncedEl));
  }
  strip.append(statusButton(t("windows.desktop.shared.app.sourcestitle"), sourcesGlance(dump), "sources"));
  return strip;
}

function homeCard(titleText: string, glanceNode: HTMLElement, actionNode: HTMLElement): HTMLElement {
  const card = document.createElement("div");
  card.classList.add("settings-card");

  const title = text("h2", titleText);
  title.classList.add("settings-card-title");

  const glance = document.createElement("div");
  glance.classList.add("settings-card-glance");
  glance.append(glanceNode);

  const action = document.createElement("div");
  action.classList.add("settings-card-action");
  action.append(actionNode);

  card.append(title, glance, action);
  return card;
}

function storageGlance(): HTMLElement {
  return text("div", t("windows.ui.storedonthispc"));
}

function globalPauseActive(dump: HealthDump): boolean {
  return dump.pause !== null || dump.app_state === "paused";
}

function reconcileWizardPauseFailure(dump: HealthDump): void {
  const active = globalPauseActive(dump);
  if (wizardPauseFailure === "pause" && active) wizardPauseFailure = null;
  if (wizardPauseFailure === "resume" && !active) wizardPauseFailure = null;
}

function reconcileUnknownLoginAttempt(dump: HealthDump): void {
  const choice = dump.setup?.start_at_login;
  if ((choice === true || choice === false) && !dump.setup?.login_apply_failed) {
    unknownLoginAttempt = null;
  }
}

// Home keeps its phase gate: pause only while observing, resume while paused,
// restart from error, and a disabled pause otherwise. Setup uses the control below.
function createPauseButton(dump: HealthDump): HTMLButtonElement {
  const phase = latestHealth?.app_state ?? dump.app_state;
  // The Obsidian source runs beside capture and leaves the phase idle.
  const obsidianOn = latestObsidian !== null && latestObsidian.state !== "off";
  // So does screenshots, once it is taking them in.
  const screenshotsOn =
    latestScreenshots !== null &&
    (latestScreenshots.state === "on" || latestScreenshots.state === "bringing_in");
  // And folders, whenever at least one folder is on.
  const foldersOn = Boolean(latestFolders?.folders.some((f) => f.mode === "on"));
  if (phase === "observing" || (phase === "idle" && (obsidianOn || screenshotsOn || foldersOn))) {
    return actionButton(t("windows.desktop.shared.setup.wizardpausefailure"), undefined, true, async () => {
      try {
        await invoke("pause", { reason: "operator", durationSecs: null });
        retryHealth();
      } catch {
        // The home card does not keep a rejection. Setup stores its own.
      }
    });
  } else if (phase === "paused") {
    return actionButton(t("windows.desktop.shared.setup.wizardpausefailure2"), undefined, true, async () => {
      try {
        await invoke("resume");
        retryHealth();
      } catch {
        // The home card does not keep a rejection. Setup stores its own.
      }
    });
  } else if (phase === "error") {
    return actionButton(t("windows.ui.restartintake"), undefined, true, async () => {
      try {
        await invoke("resume");
        retryHealth();
      } catch {
        // The home card does not keep a rejection. Setup stores its own.
      }
    });
  } else {
    return actionButton(t("windows.desktop.shared.setup.wizardpausefailure"), undefined, false, () => {});
  }
}

function createSetupPauseButton(dump: HealthDump): HTMLButtonElement {
  if (globalPauseActive(dump)) {
    return actionButton(t("windows.desktop.shared.setup.wizardpausefailure2"), undefined, true, async () => {
      try {
        await invoke("resume");
        wizardPauseFailure = null;
      } catch {
        wizardPauseFailure = "resume";
      } finally {
        void retryHealth();
      }
    });
  }
  return actionButton(t("windows.desktop.shared.setup.wizardpausefailure"), undefined, true, async () => {
    try {
      await invoke("pause", { reason: "operator", durationSecs: null });
      wizardPauseFailure = null;
    } catch {
      wizardPauseFailure = "pause";
    } finally {
      void retryHealth();
    }
  });
}

function renderPauseCard(dump: HealthDump): HTMLElement {
  const action = createPauseButton(dump);
  const statePill = pill(statusStateLabel(dump), statusSeverity(dump.app_state));
  trackPausePill(dump, statePill);

  const card = homeCard(t("windows.ui.pauseresume"), statePill, action);
  const warning = pauseSaveFailure(dump, false);
  if (warning) card.append(warning);
  return card;
}

function renderJournalCard(dump: HealthDump): HTMLElement {
  const phase = dump.sync.pairing.phase;
  const labelText = phase === "not_paired" || phase === "failed" ? t("windows.local.connectsubmit") : t("windows.ui.journaldetails");
  return homeCard(
    t("windows.desktop.shared.about.pendingsettingstab"),
    text("div", pairingPhaseLabel(dump.sync.pairing)),
    actionButton(labelText, undefined, true, () => navigateTo("journal")),
  );
}

function renderStorageCard(): HTMLElement {
  return homeCard(
    t("windows.ui.storage"),
    storageGlance(),
    actionButton(t("windows.ui.openfolder"), undefined, true, () => void invoke("open_storage_folder")),
  );
}

function renderUpdatesCard(): HTMLElement {
  const glance = text("div", latestUpdate ? updateHeadline(latestUpdate) : t("windows.ui.notavailablerightnow"));
  if (latestUpdate?.display === "quiet") lastCheckedEl = glance;
  return homeCard(
    t("windows.desktop.shared.settings.updates"),
    glance,
    actionButton(t("windows.desktop.shared.updates.checknow"), undefined, latestUpdate?.actions.can_check_now ?? false, () => void invoke("update_check_now")),
  );
}

function renderSourcesNotice(dump: HealthDump = latestHealth ?? ({} as HealthDump)): HTMLElement {
  const card = document.createElement("div");
  card.classList.add("settings-card");
  automation(card, ids["settings.home.sourcesNotice"]);

  const heading = text("h2", t("windows.ui.youchoosewhichsourcesareon"));
  heading.classList.add("settings-card-title");

  const body = text(
    "div",
    t("windows.ui.youcanturneachsourceonor"),
  );
  body.style.fontSize = "13px";
  body.style.color = "var(--fg-subtle)";
  body.style.margin = "4px 0 12px";

  const dismiss = actionButton(
    t("windows.desktop.shared.updates.dismiss"),
    ids["settings.home.sourcesNotice.dismiss"],
    true,
    () => {
      void invoke("dismiss_notice").then(() => retryHealth());
    },
  );

  card.append(heading, body, dismiss);

  if (dump.setup?.notice_save_failed) {
    const failEl = text("div", t("windows.ui.couldnotsavethisdismissaltryagain"));
    failEl.classList.add("save-failure");
    const retryBtn = actionButton(
      t("windows.desktop.shared.settings.textcontent"),
      ids["settings.sources.saveRetry"],
      true,
      () => {
        void invoke("retry_save").then(() => retryHealth());
      },
    );
    card.append(failEl, retryBtn);
  }

  return card;
}

function setAcceptedProofGeneration(generation: number): void {
  currentAcceptedProofGeneration = generation;
}

function clearVisibleProof(): void {
  latestPreview = {};
  for (const [kind, id] of [
    ["mic", ids["settings.setup.mic.proof"]],
    ["system_audio", ids["settings.setup.systemAudio.proof"]],
    ["screen", ids["settings.setup.screen.proof"]],
  ] as const) {
    const node = document.querySelector<HTMLElement>(`[data-automation-id="${id}"]`);
    if (node) fillProofNode(node, kind, {});
  }
}

function closeProofConsumer(): void {
  ++proofRequest;
  currentAcceptedProofGeneration = 0;
  openProofKind = "closed";
  clearVisibleProof();
  proofOperations = proofOperations.catch(() => {}).then(() => invoke("set_proof_consumer", { source: null })).catch(() => {});
}

function proofEligible(kind: SourceKind, dump: HealthDump | null = latestHealth): boolean {
  return Boolean(dump && deriveSourceStatus(
    isSourceEnabled(dump.setup, kind), dump.pause !== null || dump.app_state === "paused",
    sourceByKind(dump, kind),
  ) === "on");
}

function ensureProofConsumer(step: WizardStep): void {
  const target: ProofConsumerState = proofWindowActive && !windowHiddenOrMinimized() &&
    (step === "mic" || step === "system_audio" || step === "screen") && proofEligible(step) ? step : "closed";
  if (openProofKind === target) return;
  if (target === "closed") {
    closeProofConsumer();
    return;
  }
  const request = ++proofRequest;
  currentAcceptedProofGeneration = 0;
  openProofKind = target;
  clearVisibleProof();
  proofOperations = proofOperations.catch(() => {}).then(() => invoke<number>("set_proof_consumer", { source: target })).then((gen) => {
    if (request === proofRequest && openProofKind === target && typeof gen === "number") {
      currentAcceptedProofGeneration = gen;
      clearVisibleProof();
    }
  }).catch(() => {
    if (request === proofRequest) {
      currentAcceptedProofGeneration = 0;
      openProofKind = "closed";
      clearVisibleProof();
    }
  });
}

function setProofWindowActive(active: boolean): void {
  proofWindowActive = active;
  if (!active) closeProofConsumer();
  else if (label === "settings" && activeRoute === "home" && latestHealth?.setup) {
    ensureProofConsumer(latestHealth.setup.wizard);
  }
}

function handleProofInactive(): void {
  setProofWindowActive(false);
  // A native notice may arrive after focus returned and a newer open completed.
  // Clear that proof, then ask native authority afresh instead of latching stale inactivity.
  if (document.hasFocus() && !windowHiddenOrMinimized()) {
    setProofWindowActive(true);
  }
}

function fillProofNode(node: HTMLElement, kind: SourceKind, preview: PreviewSnapshot): void {
  const enabled = latestHealth ? isSourceEnabled(latestHealth.setup, kind) : false;
  const isPaused = latestHealth ? (latestHealth.pause !== null || latestHealth.app_state === "paused") : false;
  const report = latestHealth ? sourceByKind(latestHealth, kind) : undefined;
  const status = deriveSourceStatus(enabled, isPaused, report);

  if (!enabled) {
    // The control's own state pill already says off; nothing to prove yet.
    node.replaceChildren();
    return;
  }

  if (status === "off" || isPaused || !proofWindowActive || windowHiddenOrMinimized()) {
    const withheldEl = text("span", isPaused ? t("windows.ui.pausedword") : t("windows.ui.previewpaused"));
    withheldEl.classList.add("proof-status");
    node.replaceChildren(withheldEl);
    return;
  }

  if (status === "unavailable" || status === "error") {
    const reason = report?.status === "no_input_device"
      ? (kind === "mic" ? NO_MICROPHONE_LINE : NO_OUTPUT_LINE)
      : report?.reason === "access_denied" || report?.reason === "AccessDenied"
        ? ACCESS_DENIED_LINE
        : undefined;
    const noDevice = reason === NO_MICROPHONE_LINE || reason === NO_OUTPUT_LINE;
    const textEl = text("span", reason ?? stateWord(status));
    textEl.classList.add("proof-status");
    // A missing device is picked up on its own; access denial keeps retry so the
    // owner can re-check after changing Windows privacy settings.
    if (noDevice) {
      node.replaceChildren(textEl);
      return;
    }
    const retryBtn = actionButton(t("windows.desktop.shared.settings.textcontent"), undefined, true, () => {
      void invoke("set_source_enabled", { kind, enabled: true }).then(() => retryHealth());
    }, false, "standard");
    retryBtn.id = "setup-proof-retry";
    retryBtn.style.marginLeft = "12px";
    node.replaceChildren(textEl, retryBtn);
    return;
  }

  const validSnapshot =
    typeof preview.consumer_generation === "number" &&
    preview.consumer_generation !== 0 &&
    preview.consumer_generation === currentAcceptedProofGeneration
      ? preview
      : {};

  if (kind === "mic" || kind === "system_audio") {
    const level = kind === "mic" ? validSnapshot.mic_level : validSnapshot.system_audio_level;
    if (typeof level === "number" && Number.isFinite(level)) {
      const meter = document.createElement("meter");
      meter.setAttribute("role", "meter");
      meter.setAttribute("aria-label", kind === "mic" ? t("windows.ui.microphonelevel") : t("windows.ui.computersoundlevel"));
      meter.min = 0;
      meter.max = 1;
      meter.value = level;
      meter.setAttribute("aria-valuemin", "0");
      meter.setAttribute("aria-valuemax", "1");
      meter.setAttribute("aria-valuenow", String(level));
      node.replaceChildren(meter);
    } else {
      const waitingEl = text("span", t("windows.ui.waiting"));
      waitingEl.classList.add("proof-status");
      node.replaceChildren(waitingEl);
    }
  } else if (kind === "screen") {
    const frame = validSnapshot.screen_frame;
    if (frame && Array.isArray(frame.rgba) && typeof frame.width === "number" && typeof frame.height === "number") {
      const canvas = document.createElement("canvas");
      canvas.setAttribute("aria-label", t("windows.ui.screenpreview"));
      canvas.width = frame.width;
      canvas.height = frame.height;
      const ctx = canvas.getContext("2d");
      if (ctx) {
        try {
          const imgData = ctx.createImageData(frame.width, frame.height);
          imgData.data.set(new Uint8ClampedArray(frame.rgba));
          ctx.putImageData(imgData, 0, 0);
        } catch {
          // ignore canvas paint errors
        }
      }
      const caption = text("p", t("windows.desktop.shared.copy.setupscreenframecaption"));
      caption.classList.add("setup-screen-caption");
      node.replaceChildren(canvas, caption);
    } else {
      const waitingEl = text("span", t("windows.ui.waiting"));
      waitingEl.classList.add("proof-status");
      node.replaceChildren(waitingEl);
    }
  }
}

function renderProofNode(kind: SourceKind, preview: PreviewSnapshot): HTMLElement {
  const node = document.createElement("div");
  node.classList.add("wizard-proof", "proof-node");
  if (kind === "mic") {
    automation(node, ids["settings.setup.mic.proof"]);
  } else if (kind === "system_audio") {
    automation(node, ids["settings.setup.systemAudio.proof"]);
  } else if (kind === "screen") {
    automation(node, ids["settings.setup.screen.proof"]);
  }
  fillProofNode(node, kind, preview);
  return node;
}

function applyPreview(preview: PreviewSnapshot): void {
  if (
    !proofWindowActive || windowHiddenOrMinimized() ||
    typeof preview.consumer_generation !== "number" ||
    preview.consumer_generation === 0 ||
    preview.consumer_generation !== currentAcceptedProofGeneration
  ) {
    return;
  }
  const proofNode = document.querySelector<HTMLElement>(".wizard-proof");
  if (!proofNode) {
    return;
  }
  const autoId = proofNode.dataset.automationId;
  let kind: SourceKind | null = null;
  if (autoId === ids["settings.setup.mic.proof"]) {
    kind = "mic";
  } else if (autoId === ids["settings.setup.systemAudio.proof"]) {
    kind = "system_audio";
  } else if (autoId === ids["settings.setup.screen.proof"]) {
    kind = "screen";
  }
  if (!kind || !proofEligible(kind)) {
    return;
  }
  latestPreview = preview;
  fillProofNode(proofNode, kind, preview);
}

function renderWizardSourceControl(
  kind: SourceKind,
  automationId: string,
  dump: HealthDump,
): HTMLElement {
  const enabled = isSourceEnabled(dump.setup, kind);
  const isPaused = dump.pause !== null || dump.app_state === "paused";
  const report = sourceByKind(dump, kind);
  const status = deriveSourceStatus(enabled, isPaused, report);
  const failure = dump.setup?.failed_sources?.find((f) => f.kind === kind);

  const accessibleName =
    kind === "mic" ? t("windows.ui.microphone") : kind === "system_audio" ? t("windows.ui.computersound") : t("windows.ui.screen");

  const toggle = toggleRow(enabled ? accessibleName : t("windows.ui.turnon", { "accessiblename": String(accessibleName) }), automationId, enabled, async (on) => {
    try {
      await invoke("set_source_enabled", { kind, enabled: on });
    } finally {
      retryHealth();
    }
  });
  toggle.style.fontSize = "16px";
  toggle.style.padding = "12px 0";
  const input = toggle.querySelector("input");
  if (input) {
    input.setAttribute("aria-label", enabled ? accessibleName : t("windows.ui.turnon", { "accessiblename": String(accessibleName) }));
    input.style.width = "20px";
    input.style.height = "20px";
    if (status !== null) {
      input.dataset.status = status;
    }
  }
  if (status !== null) {
    toggle.dataset.status = status;
    toggle.append(sourcePill(status, isAccessDenied(report)));
  }
  const control = document.createElement("div");
  control.append(toggle);
  if (failure) {
    const failEl = text("div", sourceSaveFailureMessage(failure, enabled));
    failEl.classList.add("save-failure");
    const retry = actionButton(t("windows.desktop.shared.settings.textcontent"), ids["settings.sources.saveRetry"], true, () => {
      void invoke("retry_save").then(() => retryHealth());
    });
    retry.style.marginTop = "8px";
    failEl.append(document.createElement("br"), retry);
    control.append(failEl);
  }
  return control;
}

async function commitUnknownLogin(enabled: boolean): Promise<void> {
  try {
    await invoke("set_start_at_login", { enabled });
    unknownLoginAttempt = null;
  } catch {
    unknownLoginAttempt = enabled;
  } finally {
    void retryHealth();
  }
}

function renderStartAtLoginControl(dump: HealthDump): HTMLElement {
  reconcileUnknownLoginAttempt(dump);
  const wrap = document.createElement("div");
  wrap.classList.add("wizard-start-at-login");

  if (dump.setup?.start_at_login === null) {
    const toggle = toggleRow(
      t("windows.desktop.shared.setup.startatlogin"),
      ids["settings.setup.startAtLogin"],
      false,
      () => {},
    );
    const box = toggle.querySelector("input");
    if (box) {
      box.indeterminate = true;
      box.disabled = true;
    }
    const onBtn = actionButton(t("windows.desktop.shared.setup.startatlogin"), undefined, true, () => {
      void commitUnknownLogin(true);
    });
    onBtn.id = "setup-login-on";
    const offBtn = actionButton(t("windows.ui.dontstartatlogin"), undefined, true, () => {
      void commitUnknownLogin(false);
    });
    offBtn.id = "setup-login-off";
    wrap.style.display = "flex";
    wrap.style.flexWrap = "wrap";
    wrap.style.alignItems = "center";
    wrap.style.gap = "8px";
    wrap.append(toggle, onBtn, offBtn);
    if (unknownLoginAttempt !== null || dump.setup.login_apply_failed) {
      const err = text("div", t("windows.ui.couldnotupdatestartatlogin"));
      automation(err, ids["settings.setup.startAtLogin.error"]);
      err.classList.add("save-failure");
      const retry = actionButton(t("windows.desktop.shared.settings.textcontent"), undefined, true, () => {
        if (unknownLoginAttempt !== null) {
          void commitUnknownLogin(unknownLoginAttempt);
          return;
        }
        void invoke("retry_save").then(() => retryHealth());
      });
      retry.id = "setup-login-retry";
      wrap.append(err, retry);
    }
    return wrap;
  }

  const checked = dump.setup?.start_at_login === true;
  const toggle = toggleRow(
    t("windows.desktop.shared.setup.startatlogin"),
    ids["settings.setup.startAtLogin"],
    checked,
    async (on) => {
      try {
        await invoke("set_start_at_login", { enabled: on });
      } finally {
        retryHealth();
      }
    },
  );
  wrap.append(toggle);
  if (dump.setup?.login_apply_failed) {
    const err = text("div", t("windows.ui.couldnotupdatestartatlogin"));
    automation(err, ids["settings.setup.startAtLogin.error"]);
    err.classList.add("wizard-error");
    const retry = actionButton(t("windows.desktop.shared.settings.textcontent"), undefined, true, () => {
      void invoke("retry_save").then(() => retryHealth());
    });
    retry.id = "setup-login-retry";
    wrap.append(err, retry);
  }
  return wrap;
}

async function advanceWizardStep(step: WizardStep): Promise<boolean> {
  try {
    const res = await invoke<{ saved: boolean; proof_generation: number }>("set_wizard_step", {
      step,
    });
    if (res && res.saved === true) {
      closeProofConsumer();
      focusWizardPrimary = true;
      return true;
    }
    return false;
  } finally {
    retryHealth();
  }
}

function renderSetupProgress(stepNum: number, totalSteps: number): HTMLElement {
  const progressText = t("windows.ui.progresstext", { "stepnum": Number(stepNum), "totalsteps": Number(totalSteps) });
  const p = document.createElement("p");
  p.classList.add("setup-progress", "wizard-progress");
  p.dataset.stepNumber = String(stepNum);
  automation(p, ids["settings.setup.stepNumber"]);
  p.setAttribute("aria-label", progressText);

  const textSpan = text("span", progressText);
  textSpan.classList.add("setup-progress-text");
  textSpan.setAttribute("aria-hidden", "true");

  const dotsSpan = document.createElement("span");
  dotsSpan.classList.add("setup-progress-dots");
  dotsSpan.setAttribute("aria-hidden", "true");

  for (let i = 1; i <= totalSteps; i++) {
    const dot = document.createElement("span");
    dot.classList.add("setup-dot");
    dot.setAttribute("aria-hidden", "true");
    const state = i < stepNum ? "done" : i === stepNum ? "current" : "future";
    dot.dataset.state = state;
    if (totalSteps === 8 && i === 5) {
      dot.dataset.gap = "group";
    }
    dotsSpan.append(dot);
  }

  p.append(dotsSpan, textSpan);
  return p;
}

function renderSetupBand(options: {
  plain?: boolean;
  onBack?: () => void;
  backDisabled?: boolean;
} = {}): HTMLElement {
  const header = document.createElement("header");
  header.classList.add("setup-band");

  try {
    const doc = new DOMParser().parseFromString(lockupSvg, "image/svg+xml");
    const docEl = doc.documentElement;
    if (docEl && docEl.tagName.toLowerCase() === "svg") {
      const imported = document.importNode(docEl, true);
      header.append(imported);
    }
  } catch {
    // ignore parsing errors
  }

  if (options.onBack) {
    const backBtn = document.createElement("button");
    backBtn.type = "button";
    backBtn.classList.add("setup-back");
    backBtn.textContent = t("windows.desktop.shared.copy.setupback");
    automation(backBtn, ids["settings.setup.back"]);
    backBtn.disabled = Boolean(options.backDisabled);
    backBtn.onclick = options.onBack;
    header.append(backBtn);
  } else if (!options.plain) {
    const labelNode = text("span", t("windows.desktop.shared.copy.setupapplabel"));
    labelNode.classList.add("setup-band-label");
    header.append(labelNode);
  }

  return header;
}

// Back from PC sound or switching off the mic can recreate the fresh
// configuration. Once the wizard opens, it owns the rest of this setup.
const wizardResumeKey = "solstone.setup.resume";
let wizardInProgress = false;

function rememberWizard(active: boolean): void {
  if (wizardInProgress === active) return;
  wizardInProgress = active;
  try {
    if (active) localStorage.setItem(wizardResumeKey, "1");
    else localStorage.removeItem(wizardResumeKey);
  } catch {
    // This window can still keep its place when WebView storage is unavailable.
  }
}

function standaloneWelcome(dump: HealthDump): boolean {
  const setup = dump.setup;
  return !wizardInProgress && setup?.sequence_enabled === true && setup.wizard === "mic" &&
    !setup.mic && !setup.system_audio && !setup.screen && !setup.desktop_activity &&
    setup.start_at_login === false && setup.notice_dismissed && !setup.setup_read_failed &&
    !setup.failed_sources?.length && !setup.login_apply_failed && !setup.notice_save_failed &&
    (!setup.pending_wizard || setup.pending_wizard === "done") &&
    !homeShowsPairing(dump) && dump.sync.pairing.phase === "not_paired" &&
    !dump.sync.pairing.detail;
}

let welcomeArtStart: number | null = null;
let welcomeSaving = false;
let welcomeFailed = false;
let setupPageFailed = false;
let welcomeConnectOpen = false;
let homeConnectOpen = false;
let welcomeStarted = false;
let welcomePairedFinalizeAttempted = false;
let unpairedStatusRequested = false;
/** Set when the first journal connects with memories waiting for it, until they've had their turn. */
let firstFill: FirstFill | null = null;
/** The most that waited while there was no journal here, or null once there has been one. */
let waitedForJournal: number | null = null;
// The pairing home has already offered to open the journal for, to finish setup.
let setupOpenOffered: string | null = null;

function canShowWelcomeFromBack(dump: HealthDump): boolean {
  if (standaloneWelcome(dump)) return true;
  const setup = dump.setup;
  const pairing = dump.sync.pairing;
  return welcomeStarted && !wizardInProgress && setup?.sequence_enabled === true &&
    setup.wizard === "mic" && !setup.mic && !setup.system_audio && !setup.screen &&
    !setup.desktop_activity && setup.start_at_login === false && setup.notice_dismissed &&
    !setup.setup_read_failed && !setup.failed_sources?.length &&
    !setup.login_apply_failed && !setup.notice_save_failed &&
    (!setup.pending_wizard || setup.pending_wizard === "done") &&
    !homeShowsPairing(dump) &&
    (pairing.phase === "not_paired" || pairing.phase === "failed") &&
    pairing.detail !== "keyed_retained" && pairing.detail !== "keyed_unfinished";
}

function dedicatedConnectActive(dump: HealthDump): boolean {
  if (label !== "settings" || activeRoute !== "home") return false;
  if (dump.setup?.sequence_enabled !== true) return false;
  if (welcomeConnectOpen && !wizardInProgress && dump.setup.wizard !== "done" && !homeShowsPairing(dump)) {
    return true;
  }
  if (homeConnectOpen && dump.setup.wizard === "done" && !homeShowsPairing(dump)) {
    return true;
  }
  return false;
}

async function openJournalSetupPage(): Promise<void> {
  try {
    await invoke("open_journal_setup");
    setupPageFailed = false;
  } catch {
    setupPageFailed = true;
  }
  rerender();
}

function appendSetupPageFailure(container: HTMLElement): void {
  if (!setupPageFailed) return;
  const failure = text("p", t("windows.local.failed"));
  failure.setAttribute("role", "alert");
  container.append(failure, selectable(text("div", "https://solstone.app/install#windows")));
}

async function enterDesktop(destination: "home" | "journal" | "import"): Promise<void> {
  if (welcomeSaving || !latestHealth) return;
  if (!standaloneWelcome(latestHealth) && !welcomeConnectOpen && !canShowWelcomeFromBack(latestHealth)) return;
  welcomeSaving = true;
  welcomeFailed = false;
  deskRow = destination === "journal" ? "journal" : "home";
  deskPane = destination === "import" ? "import" : "status";
  deskPhonePane = destination !== "home";
  try {
    const saved = await advanceWizardStep("done");
    welcomeFailed = !saved;
  } catch {
    welcomeFailed = true;
  } finally {
    welcomeSaving = false;
    rerender();
    if (destination === "journal") {
      root.querySelector<HTMLElement>(`[data-automation-id="${ids["settings.pairing.input"]}"]`)?.focus();
    }
  }
}

function openConnect(): void {
  if (!latestHealth) {
    navigateTo("journal");
    return;
  }
  if (standaloneWelcome(latestHealth) || welcomeConnectOpen || canShowWelcomeFromBack(latestHealth)) {
    welcomeConnectOpen = true;
    welcomeFailed = false;
    setupPageFailed = false;
    welcomePairedFinalizeAttempted = false;
    foundJournalLookedAt = 0;
    rerender();
    root.querySelector<HTMLElement>(`[data-automation-id="${ids["settings.pairing.input"]}"]`)?.focus();
    return;
  }
  if (showsDesktopShell(latestHealth) && localMode(latestHealth)) {
    homeConnectOpen = true;
    setupPageFailed = false;
    foundJournalLookedAt = 0;
    rerender();
    root.querySelector<HTMLElement>(`[data-automation-id="${ids["settings.pairing.input"]}"]`)?.focus();
    return;
  }
  navigateTo("journal");
}

type JournalChoicesVariant = "welcome" | "compact-home" | "gate" | "secondary";

function journalChoices(
  connect?: () => void,
  variant: JournalChoicesVariant = "gate",
  offersCreate = true,
): HTMLElement {
  const choices = document.createElement("div");
  choices.className = "journal-choices";
  choices.dataset.variant = variant;
  const add = (id: string, label: string, action: () => void) => {
    const button = text("button", label) as HTMLButtonElement;
    button.type = "button";
    button.dataset.choice = id;
    button.onclick = action;
    button.disabled = welcomeSaving;
    choices.append(button);
  };
  if (variant === "welcome") add("start", t("windows.local.start"), () => void enterDesktop("home"));
  // With a journal already on this PC, connecting it is the one thing to do.
  if (connect && foundJournal && variant !== "welcome") {
    if (offersCreate) add("found", t("windows.ui.connecttoyourjournal"), connect);
    return choices;
  }
  if (offersCreate) {
    add("create", t("windows.local.create"), () => void openJournalSetupPage());
    appendSetupPageFailure(choices);
  }
  if (connect) {
    add(
      "connect",
      t(variant === "welcome" || variant === "compact-home" ? "windows.local.existing" : "windows.ui.connectyourjournal"),
      connect,
    );
  }
  return choices;
}

function renderWelcome(dump: HealthDump): HTMLElement {
  welcomeStarted = true;
  const main = automation(document.createElement("main"), ids["settings.setup.step"]);
  main.className = "welcome";
  main.dataset.step = "welcome";
  const art = document.createElement("div");
  art.className = "welcome-art";
  // Health events rebuild this view. Keep the sunrise on one timeline.
  welcomeArtStart ??= performance.now();
  art.style.setProperty("--rise-delay", `${welcomeArtStart - performance.now()}ms`);
  art.innerHTML = `<svg viewBox="0 0 325 187" fill="none" stroke-linejoin="round" stroke-linecap="round" aria-hidden="true">
    <g stroke="#e5c89e" stroke-width="1.2"><path d="M11 160H310"/><path d="M25 51v10m-5-5h10m151-22v10m-5-5h10m111 20v11m-5-5h10"/></g>
    <image href="/static/sol-status/mark.svg" x="187" y="19" width="104" height="104"/>
    <g stroke="#594025" stroke-width="2.6"><rect x="10" y="68" width="101" height="80" rx="6" fill="#fffdf8"/>
    <path d="M4 148h113q0 10-10 10H14Q4 158 4 148Z" fill="#eec996"/></g>
    ${["#bd6424", "#da8a2d", "#37795f"].map((color, i) => `<g transform="translate(40 ${81 + i * 20})">
      <rect width="40" height="14" rx="7" fill="${i === 2 ? "#dae7dc" : "#ffe4b8"}"/>
      <circle cx="8" cy="7" r="3.8" fill="${color}"/><path stroke-width="2" stroke="#895b36" d="M16 7h16"/></g>`).join("")}
    <path stroke="#b07846" stroke-width="2" stroke-dasharray="1 6" d="M117 100Q147 73 180 95"/>
    <g stroke="#594025" stroke-width="2.5"><path d="M180 78q32-5 58 7q25-12 58-7v80q-35-4-58 4q-27-8-58-4Z" fill="#e9a55b"/>
    <path d="M185 71q29-5 53 10q22-15 53-10v78q-29-4-53 9q-23-13-53-9ZM238 82v75" fill="#fffdf6"/>
    <path d="M198 149v18l6-5 6 5v-17" stroke="none" fill="#cc6532"/>
    <path d="M197 89q16-2 30 5m-30 7q16-2 30 5m-30 7q16-2 23 2" stroke="#d28a43"/>
    <path d="M250 99l6 7 11-14 13 14M250 117q13-5 29-4m-29 15q13-5 20-4" stroke="#51836c"/></g>
    <circle class="story-dot" style="--stagger:0ms" cx="78" cy="111" r="5" fill="#de7b26"/>
    <circle class="story-dot" style="--stagger:260ms" cx="78" cy="111" r="5" fill="#de7b26"/>
    <circle class="story-dot" style="--stagger:520ms" cx="78" cy="111" r="5" fill="#4e866b"/>
  </svg>`;
  const captions = document.createElement("div");
  captions.className = "welcome-captions";
  captions.append(text("span", t("windows.local.legenddevice")), text("span", t("windows.local.legendbook")));
  const replay = document.createElement("button");
  replay.id = "welcome-replay";
  replay.type = "button";
  replay.textContent = "↻";
  replay.setAttribute("aria-label", t("windows.local.legendplay"));
  replay.onclick = () => {
    welcomeArtStart = performance.now();
    art.style.setProperty("--rise-delay", "0ms");
    for (const animation of art.getAnimations({ subtree: true })) animation.currentTime = 0;
  };
  art.append(captions, replay);
  const copy = document.createElement("div");
  copy.append(text("h1", t("windows.local.welcome")), text("p", t("windows.local.intro")));
  if (welcomeFailed || dump.setup?.wizard_save_failed) {
    const error = text("p", t("windows.local.save"));
    error.setAttribute("role", "alert");
    copy.append(error);
  }
  copy.append(journalChoices(openConnect, "welcome"));
  if (latestImport?.intake || latestImport?.rows.length || latestImport?.interrupted) {
    const intake = latestImport.intake;
    const progress = intake?.copying ? t("windows.ui.savingonthisdevicearg0ofarg1", {
      arg0: String(Math.min(intake.done + 1, intake.total)), arg1: String(intake.total),
    }) : t("windows.ui.import");
    copy.append(deskAction(progress, () => void enterDesktop("import")));
  }
  main.append(art, copy);
  return main;
}

function renderDedicatedConnect(dump: HealthDump, fromWelcome: boolean): HTMLElement {
  const pairing = dump.sync.pairing;
  const presented = presentedPairing(pairing);
  const busy = pairingBusy || foundJournalConnecting || presented.phase === "pairing";
  const backDisabled = fromWelcome
    ? busy || welcomeSaving || !canShowWelcomeFromBack(dump)
    : busy;

  const frame = document.createElement("div");
  frame.classList.add("setup-frame", "setup-frame-calm", "connect-frame");
  frame.append(
    renderSetupBand({
      plain: true,
      backDisabled,
      onBack: () => {
        if (backDisabled) return;
        if (fromWelcome) {
          welcomeConnectOpen = false;
          welcomeFailed = false;
          welcomePairedFinalizeAttempted = false;
        } else {
          homeConnectOpen = false;
        }
        pairInputError = null;
        setupPageFailed = false;
        rerender();
      },
    }),
  );

  const main = automation(document.createElement("main"), ids["settings.setup.step"]);
  main.classList.add("connect-layout");
  main.dataset.step = "connect";

  const left = document.createElement("div");
  left.classList.add("connect-copy");
  const title = text("h1", t("windows.ui.connectyourjournal"));
  title.classList.add("connect-title");
  const help = text("p", t("windows.local.help"));
  help.classList.add("connect-help");
  left.append(title, help);
  if (presented.phase === "not_paired" || presented.phase === "failed") {
    left.append(pairingDashboard());
  }

  const card = document.createElement("div");
  card.classList.add("setup-card", "connect-card");

  if (pairingPromptBinding !== (pairing.binding ?? "")) pairingPromptBinding = null;
  if (presented.phase !== "not_paired" || pairing.detail) {
    pairingStatusEl = text("div", pairingStatusLabel(dump));
    pairingStatusEl.classList.add("connect-status");
    pairingStatusEl.setAttribute("role", "status");
    pairingStatusEl.setAttribute("aria-live", "polite");
    card.append(selectable(automation(pairingStatusEl, ids["settings.pairing.state"])));
  }

  if (
    presented.phase === "awaiting_confirmation" &&
    (!pairing.detail?.startsWith("keyed_") || ["keyed_compare", "keyed_local"].includes(pairing.detail))
  ) {
    card.append(waitingNote(dump), text("p", t("windows.local.confirm")));
  }

  const handledByKeyed = renderKeyedPairing(card, pairing);
  if (handledByKeyed) {
    if (pairing.detail === "keyed_connected") appendSetupOpen(card, dump);
  } else if (presented.phase === "awaiting_confirmation") {
    renderAwaitingConfirmationCard(card, dump);
  } else if (presented.phase === "paired") {
    card.append(automation(renderMarkCard(pairing.mark, "unavailable"), ids["settings.pairing.mark"]));
  } else {
    const found = foundJournal && !nativeContinuationPending(dump) ? foundJournal : null;
    if (found) {
      if (waitingCount(dump)) card.append(waitingNote(dump));
      card.append(renderFoundJournal(found, pairing.detail === "keyed_local_failed"));
    }
    if (pairing.phase === "not_paired") {
      if (pairing.detail === SAME_COMPUTER_UNVERIFIED) {
        const msg = automation(
          text("div", t("windows.ui.couldntverifyjournalsonothing")),
          ids["settings.pairing.foundFailed"],
        );
        msg.classList.add("connect-status");
        card.append(msg);
      } else if (pairing.detail === "mark_rejected") {
        const msg = text("div", t("windows.ui.yousaidthismarkdoesntmatch"));
        msg.classList.add("connect-status");
        card.append(msg);
      } else if (pairing.detail === "pairing_cancelled") {
        const msg = text("div", t("windows.ui.pairingcancellednothingthispchaskept"));
        msg.classList.add("connect-status");
        card.append(msg);
      }
    }

    const field = document.createElement("div");
    field.classList.add("connect-field");

    const fieldLabel = document.createElement("label");
    fieldLabel.classList.add("connect-field-label");
    fieldLabel.htmlFor = "connect-pairing-link";
    fieldLabel.textContent = t("windows.local.pairinglink");

    const input = document.createElement("input");
    input.id = "connect-pairing-link";
    input.type = "text";
    input.placeholder = t("windows.local.pasteplaceholder");
    input.value = pairingDraft;
    input.dataset.automationId = ids["settings.pairing.input"];
    input.setAttribute("aria-label", t("windows.local.pairinglink"));
    input.classList.add("fluent-control", "connect-input");

    const errText = pairInputErrorText(pairInputError);
    const linkError = text("p", errText ?? "");
    linkError.classList.add("connect-error");
    linkError.setAttribute("role", "alert");

    input.oninput = () => {
      pairInputError = null;
      linkError.remove();
      pairFieldDirty = true;
      pairingDraft = input.value;
    };

    if (dump.setup?.sequence_enabled === true && pairingPromptBinding === null && !pairFieldDirty && !pairingDraft) {
      void Promise.resolve(invoke<string>("pairing_prefill"))
        .then((prefill) => {
          if (!input.isConnected || pairingPromptBinding !== null || pairFieldDirty || pairingDraft) return;
          const link = typeof prefill === "string" ? prefill : "";
          if (!link || pairFieldDirty || pairingDraft) return;
          pairingDraft = link;
          input.value = link;
        })
        .catch(() => {});
    }

    const submit = document.createElement("button");
    submit.type = "button";
    submit.textContent = busy ? t("windows.ui.textcontent2") : t("windows.local.connectsubmit");
    submit.disabled = busy;
    submit.dataset.automationId = ids["settings.pairing.submit"];
    submit.classList.add(found ? "connect-submit-secondary" : "setup-primary", "connect-submit");
    submit.onclick = async () => {
      const link = pairingDraft.trim();
      if (!link || pairingBusy || foundJournalConnecting) return;
      pairingBusy = true;
      pairInputError = null;
      foundJournalConnected = false;
      foundJournalConnectedAt = null;
      submit.disabled = true;
      submit.textContent = t("windows.ui.textcontent2");
      try {
        await invoke("pair", { link });
        if (pairingDraft.trim() === link) {
          pairingDraft = "";
          pairFieldDirty = false;
          input.value = "";
        }
      } catch (error) {
        if (pairingDraft.trim() === link) {
          if (error === "already_paired") pairingPromptBinding = pairing.binding ?? "";
          else if (error === "insecure_relay" || error === "storage_unavailable") pairInputError = error;
          else pairInputError = "generic";
        }
      } finally {
        pairingBusy = false;
        rerender();
      }
    };

    field.append(fieldLabel, input, submit);
    if (errText) field.append(linkError);
    card.append(field);

    const altActions = document.createElement("div");
    altActions.classList.add("connect-alt-actions");
    const createBtn = document.createElement("button");
    createBtn.type = "button";
    createBtn.classList.add("connect-create-btn");
    createBtn.dataset.choice = "create";
    createBtn.textContent = t("windows.local.create");
    createBtn.disabled = welcomeSaving;
    createBtn.onclick = () => void openJournalSetupPage();
    altActions.append(createBtn);
    appendSetupPageFailure(altActions);

    if (fromWelcome) {
      const startBtn = document.createElement("button");
      startBtn.type = "button";
      startBtn.classList.add("connect-start-link");
      startBtn.dataset.choice = "start";
      startBtn.textContent = t("windows.local.start");
      startBtn.disabled = welcomeSaving;
      startBtn.onclick = () => void enterDesktop("home");
      altActions.append(startBtn);
      if (welcomeFailed || dump.setup?.wizard_save_failed) {
        const saveErr = text("p", t("windows.local.save"));
        saveErr.classList.add("connect-error");
        saveErr.setAttribute("role", "alert");
        altActions.append(saveErr);
      }
    }
    card.append(altActions);
  }

  if (fromWelcome && presented.phase === "paired" && (welcomeFailed || dump.setup?.wizard_save_failed)) {
    const saveErr = text("p", t("windows.local.save"));
    saveErr.classList.add("connect-error");
    saveErr.setAttribute("role", "alert");
    const retrySave = document.createElement("button");
    retrySave.type = "button";
    retrySave.classList.add("setup-primary", "connect-submit");
    retrySave.textContent = t("windows.desktop.shared.copy.tryagain");
    retrySave.disabled = welcomeSaving;
    retrySave.onclick = () => {
      welcomePairedFinalizeAttempted = true;
      void enterDesktop("home");
    };
    card.append(saveErr, retrySave);
  }

  main.append(left, card);
  frame.append(main);
  return frame;
}

function renderSetupFrame(dump: HealthDump): HTMLElement {
  const calmWelcome = standaloneWelcome(dump) || canShowWelcomeFromBack(dump);
  const frame = document.createElement("div");
  frame.classList.add("setup-frame", "settings-wizard");
  if (calmWelcome) {
    frame.classList.add("setup-frame-calm");
    frame.append(renderSetupBand({ plain: true }), renderWelcome(dump));
    return frame;
  }

  const sheet = document.createElement("div");
  sheet.classList.add("setup-sheet");
  sheet.append(renderSetupBand(), renderWizard(dump, latestPreview));

  frame.append(sheet);
  return frame;
}

// What the screen step turns on, where it is kept, and what it leaves out. The password
// manager defaults match each app's own process, so the line names apps.
const SETUP_SCREEN_TRUST_LINES = [
  t("windows.ui.screenalsoaddstheappsyouuse"),
  t("windows.ui.whatyousharestaysonthispc"),
  t("windows.ui.n1passwordbitwardenandtheotherpasswordmanager"),
] as const;

function renderWizard(dump: HealthDump, preview: PreviewSnapshot): HTMLElement {
  rememberWizard(true);
  reconcileWizardPauseFailure(dump);

  const step = dump.setup?.wizard ?? "mic";
  ensureProofConsumer(step);

  const stepContainer = document.createElement("div");
  stepContainer.classList.add("setup-step");
  automation(stepContainer, ids["settings.setup.step"]);
  stepContainer.dataset.step = step;

  const continuingFromJournal = Boolean(dump.setup?.handoff_id);
  const totalSteps = continuingFromJournal ? 8 : 4;
  const stepNumberMap = continuingFromJournal
    ? { mic: 5, system_audio: 6, screen: 7, connection: 8 }
    : { mic: 1, system_audio: 2, screen: 3, connection: 4 };

  const headings = {
    mic: t("windows.desktop.shared.copy.setupmicrophoneheadline"),
    system_audio: t("windows.ui.sharesoundfromthiscomputer"),
    screen: t("windows.ui.shareyourscreen"),
    connection: setupConnectionHeadingLabel(dump),
  } as const;

  const stepNum = stepNumberMap[step as keyof typeof stepNumberMap] ?? 1;

  const columns = document.createElement("div");
  columns.classList.add("setup-columns");

  const copy = document.createElement("div");
  copy.classList.add("setup-copy");

  const heading = text("h2", headings[step as keyof typeof headings] ?? "");
  heading.classList.add("wizard-step-title");
  heading.tabIndex = -1;

  if (step === "connection" && dump.sync.pairing.phase === "paired") {
    setupConnectionHeadingEl = heading;
    automation(heading, ids["settings.pairing.state"]);
    heading.classList.add("selectable");
  }

  copy.append(heading);

  if (step !== "connection") {
    const sentence = text("p", t("windows.ui.whatyouturnongoesintoyour"));
    sentence.classList.add("wizard-sentence");
    copy.append(sentence);
  }

  if (step === "screen") {
    for (const line of SETUP_SCREEN_TRUST_LINES) {
      const sentence = text("p", line);
      sentence.classList.add("wizard-sentence");
      copy.append(sentence);
    }
  }

  const card = document.createElement("div");
  card.classList.add("setup-card");

  const footer = document.createElement("div");
  footer.classList.add("setup-footer");

  if (step === "mic" || step === "system_audio" || step === "screen") {
    const kind: SourceKind = step;
    const autoId =
      kind === "mic"
        ? "settings.setup.mic"
        : kind === "system_audio"
          ? "settings.setup.systemAudio"
          : "settings.setup.screen";
    const nextStep: WizardStep =
      kind === "mic" ? "system_audio" : kind === "system_audio" ? "screen" : "connection";
    const prevStep: WizardStep =
      kind === "system_audio" ? "mic" : "system_audio";

    const sw = renderWizardSourceControl(kind, autoId, dump);
    const switchRow = document.createElement("div");
    switchRow.classList.add("setup-switch-row");
    const labelEl = sw.querySelector("label");
    if (labelEl) {
      switchRow.append(labelEl);
    }
    if (isSourceEnabled(dump.setup, kind)) {
      const aside = document.createElement("div");
      aside.classList.add("setup-switch-aside");
      const pauseBtn = createSetupPauseButton(dump);
      pauseBtn.id = "setup-pause";
      const hint = text("span", t("windows.ui.pausesallsources"));
      hint.classList.add("setup-pause-hint");
      aside.append(pauseBtn, hint);
      switchRow.append(aside);
    }
    card.append(switchRow);

    while (sw.firstChild) {
      card.append(sw.firstChild);
    }

    const proof = renderProofNode(kind, preview);
    card.append(proof);

    if (step === "mic") {
      card.append(renderStartAtLoginControl(dump));
    }

    if (isSourceEnabled(dump.setup, kind) && wizardPauseFailure) {
      const pauseFailureEl = text(
        "div",
        wizardPauseFailure === "pause" ? t("windows.ui.couldnotpausetryagain") : t("windows.ui.couldnotresumetryagain"),
      );
      pauseFailureEl.classList.add("save-failure");
      card.append(pauseFailureEl);
    }
    const warning = pauseSaveFailure(dump);
    if (warning) card.append(warning);

    if (dump.setup?.wizard_save_failed) {
      const failEl = text("div", t("windows.ui.couldnotsaveyoursetupprogresstry"));
      failEl.classList.add("save-failure");
      card.append(failEl);
    }

    const anyWizardSaveFailed = Boolean(
      (dump.setup?.failed_sources && dump.setup.failed_sources.length > 0) ||
      dump.setup?.wizard_save_failed ||
      dump.setup?.notice_save_failed
    );
    const currentSourceFailure = dump.setup?.failed_sources?.some((failure) => failure.kind === step);
    if (anyWizardSaveFailed && !currentSourceFailure) {
      const retryFailEl = document.createElement("div");
      retryFailEl.classList.add("save-failure");
      const retryBtn = actionButton(
        t("windows.desktop.shared.settings.textcontent"),
        ids["settings.sources.saveRetry"],
        true,
        () => {
          void invoke("retry_save").then(() => retryHealth());
        },
      );
      retryFailEl.append(retryBtn);
      card.append(retryFailEl);
    }

    const notNowBtn = actionButton(
      t("windows.desktop.shared.copy.deferchoice"),
      ids["settings.setup.notNow"],
      true,
      async () => {
        try {
          await invoke("set_source_enabled", { kind, enabled: false });
          await advanceWizardStep(nextStep);
        } finally {
          retryHealth();
        }
      },
      false,
      "standard",
    );
    notNowBtn.classList.add("setup-text");
    card.append(notNowBtn);

    if (step !== "mic") {
      const backBtn = actionButton(
        t("windows.desktop.shared.copy.setupback"),
        ids["settings.setup.back"],
        true,
        async () => {
          await advanceWizardStep(prevStep);
        },
        false,
        "standard",
      );
      backBtn.classList.add("setup-back");
      backBtn.setAttribute("aria-label", t("windows.desktop.shared.copy.setupback"));
      footer.append(backBtn);
    }

    footer.append(renderSetupProgress(stepNum, totalSteps));

    const spacer = document.createElement("span");
    spacer.classList.add("setup-footer-spacer");
    const downloads = document.createElement("span");
    downloads.classList.add("setup-downloads");
    downloads.setAttribute("aria-hidden", "true");
    footer.append(spacer, downloads);

    if (isSourceEnabled(dump.setup, kind)) {
      const continueBtn = actionButton(
        t("windows.desktop.shared.copy.setupcontinue"),
        ids["settings.setup.next"],
        true,
        async () => {
          await advanceWizardStep(nextStep);
        },
        false,
        "accent",
      );
      continueBtn.classList.add("setup-primary");
      footer.append(continueBtn);
    }
  } else if (step === "connection") {
    card.append(renderPairingSection(dump, { setupStep: true }));

    if (dump.setup?.wizard_save_failed) {
      const failEl = text("div", t("windows.ui.couldnotsaveyoursetupprogresstry"));
      failEl.classList.add("save-failure");
      card.append(failEl);
    }

    const anyWizardSaveFailed = Boolean(
      (dump.setup?.failed_sources && dump.setup.failed_sources.length > 0) ||
      dump.setup?.wizard_save_failed ||
      dump.setup?.notice_save_failed
    );
    if (anyWizardSaveFailed) {
      const retryFailEl = document.createElement("div");
      retryFailEl.classList.add("save-failure");
      const retryBtn = actionButton(
        t("windows.desktop.shared.settings.textcontent"),
        ids["settings.sources.saveRetry"],
        true,
        () => {
          void invoke("retry_save").then(() => retryHealth());
        },
      );
      retryFailEl.append(retryBtn);
      card.append(retryFailEl);
    }

    const backBtn = actionButton(
      t("windows.desktop.shared.copy.setupback"),
      ids["settings.setup.back"],
      true,
      async () => {
        await advanceWizardStep("screen");
      },
      false,
      "standard",
    );
    backBtn.classList.add("setup-back");
    backBtn.setAttribute("aria-label", t("windows.desktop.shared.copy.setupback"));
    footer.append(backBtn);

    footer.append(renderSetupProgress(stepNum, totalSteps));

    const spacer = document.createElement("span");
    spacer.classList.add("setup-footer-spacer");
    const downloads = document.createElement("span");
    downloads.classList.add("setup-downloads");
    downloads.setAttribute("aria-hidden", "true");
    footer.append(spacer, downloads);

    const isPaired = dump.sync.pairing.phase === "paired";
    const forwardBtn = isPaired
      ? actionButton(
          t("windows.ui.next"),
          ids["settings.setup.next"],
          true,
          async () => {
            if (!nativeContinuationPending(dump)) {
              await advanceWizardStep("done");
            }
          },
          false,
          "accent",
        )
      : actionButton(
          t("windows.ui.skip"),
          ids["settings.setup.notNow"],
          true,
          async () => {
            if (!nativeContinuationPending(dump)) {
              await advanceWizardStep("done");
            }
          },
          false,
          "standard",
        );

    if (isPaired) {
      forwardBtn.classList.add("setup-primary");
    } else {
      forwardBtn.classList.add("setup-text");
    }

    if (!nativeContinuationPending(dump)) {
      footer.append(forwardBtn);
    }
  }

  columns.append(copy, card);
  stepContainer.append(columns, footer);
  return stepContainer;
}

function renderHome(dump: HealthDump): HTMLElement {
  const home = document.createElement("div");
  home.classList.add("settings-home");

  const cards = document.createElement("div");
  cards.classList.add("settings-card-grid");
  cards.append(
    renderPauseCard(dump),
    renderJournalCard(dump),
    renderStorageCard(),
    renderUpdatesCard(),
  );

  if (dump.setup?.sequence_enabled === true && dump.setup.wizard === "done" && !dump.setup.notice_dismissed) {
    home.append(renderSourcesNotice(), renderStatusStrip(dump), cards);
  } else {
    home.append(renderStatusStrip(dump), cards);
  }
  if (dump.setup?.setup_read_failed === true) {
    const failureNotice = text("div", savedChoicesUnread);
    failureNotice.classList.add("save-failure");
    home.prepend(failureNotice);
    home.append(renderStartAtLoginControl(dump));
  }
  return home;
}

type HelloStatus = { availability: "available" | "setup" | "unavailable" | "busy" | "unsupported"; enabled: boolean };
let helloStatus: HelloStatus | null = null;
let helloPending = false;
let helloFailed = false;

async function refreshHello(render = true): Promise<void> {
  helloStatus = await invoke<HelloStatus>("dashboard_hello_status").catch(() => null);
  if (render && latestHealth) requestRerender();
}

async function setHelloEnabled(enabled: boolean): Promise<void> {
  if (helloPending) return;
  helloPending = true;
  helloFailed = false;
  rerender();
  try {
    helloFailed = !await invoke<boolean>("dashboard_hello_set", { enabled });
  } catch {
    helloFailed = true;
  } finally {
    helloPending = false;
    await refreshHello();
  }
}

function dashboardLockSettings(): HTMLElement | null {
  const state = helloStatus;
  if (!state) return null;
  if ((state.availability === "unsupported" || state.availability === "busy") && !state.enabled) return null;
  const card = section(t("windows.dashboardlock.heading"));
  card.id = "dashboard-lock";
  const unavailable = state.availability === "setup"
    || state.availability === "unavailable"
    || state.availability === "unsupported";
  if (unavailable && state.enabled) {
    card.append(helpCaption(t(
      state.availability === "setup" ? "windows.dashboardlock.paused" : "windows.dashboardlock.pausedunavailable",
    )));
    if (state.availability === "setup") {
      card.append(actionButton(t("windows.dashboardlock.options"), undefined, !helloPending, async () => {
        await invoke("dashboard_hello_options");
      }));
    }
    const turnOff = actionButton(t("windows.dashboardlock.turnoff"), undefined, !helloPending, async () => {
      await setHelloEnabled(false);
    });
    turnOff.dataset.action = "dashboard-lock-turnoff";
    card.append(turnOff);
    if (helloFailed) card.append(helpCaption(t("windows.dashboardlock.retry")));
  } else if (state.availability === "setup") {
    card.append(helpCaption(t("windows.dashboardlock.setup")), actionButton(t("windows.dashboardlock.options"),
      undefined, true, async () => { await invoke("dashboard_hello_options"); }));
  } else if (state.availability === "unavailable") {
    card.append(helpCaption(t("windows.dashboardlock.unavailable")));
  } else {
    const toggle = actionButton(t("windows.dashboardlock.toggle"), undefined, !helloPending, async () => {
      await setHelloEnabled(!state.enabled);
    });
    toggle.setAttribute("role", "switch");
    toggle.setAttribute("aria-checked", String(state.enabled));
    toggle.append(document.createTextNode(" · " + t(state.enabled ? "windows.desktop.shared.app.settingsdiagnosticson" : "windows.desktop.shared.app.microphonemodeoff")));
    card.append(toggle);
    if (state.enabled) card.append(helpCaption(t("windows.dashboardlock.on")));
    if (helloFailed) card.append(helpCaption(t("windows.dashboardlock.retry")));
  }
  return card;
}

type PendingDeviceNotice = {
  event_id: string;
  kind: string;
  at: string;
  recovered_at?: string | null;
  read: boolean;
};
type NoticeDoor = {
  state: "unpaired" | "offline" | "older" | "api_only" | "ready" | "locked";
  alerts_on: boolean;
  os?: "allowed" | "denied" | "unknown";
  pending_device?: PendingDeviceNotice[];
  device_older_journal?: boolean;
};
let noticeDoor: NoticeDoor | null = null;
let noticePending = false;
const openedPendingDeviceIds = new Set<string>();

function formatDeviceNoticeTime(iso: string): string {
  const parsed = new Date(iso);
  if (Number.isNaN(parsed.getTime())) return "";
  try {
    return new Intl.DateTimeFormat(formatLocale, {
      dateStyle: "medium",
      timeStyle: "short",
    }).format(parsed);
  } catch {
    return "";
  }
}

function pendingDeviceCopy(kind: string, recovered: boolean): { title: string; body: string } {
  const stem = kind === "windows_permission"
    ? "permission"
    : kind === "windows_offline"
      ? "offline"
      : "stopped";
  const baseTitle = t(`windows.notices.device.${stem}.title`);
  const title = recovered
    ? t("windows.desktop.shared.copy.text", {
      value: baseTitle,
      value2: t("windows.notices.device.resolved"),
    })
    : baseTitle;
  const body = t(`windows.notices.device.${stem}.${recovered ? "recovered" : "body"}`);
  return { title, body };
}

async function refreshNotices(render = true): Promise<void> {
  noticeDoor = await invoke<NoticeDoor>("notices_door").catch(() => null);
  const currentIds = new Set((noticeDoor?.pending_device ?? []).map((item) => item.event_id));
  for (const id of [...openedPendingDeviceIds]) {
    if (!currentIds.has(id)) openedPendingDeviceIds.delete(id);
  }
  if (render && latestHealth) requestRerender();
}

function renderPendingDeviceNotices(door: NoticeDoor): HTMLElement | null {
  const items = door.pending_device ?? [];
  if (door.state === "unpaired" || items.length === 0) return null;

  const block = document.createElement("div");
  block.dataset.section = "pending-device-notices";
  block.dataset.devicePendingState = door.device_older_journal ? "older" : "pending";
  block.style.marginTop = "14px";
  block.style.paddingTop = "12px";
  block.style.borderTop = "1px solid var(--desk-hairline)";
  block.append(subheadLabel(t(door.device_older_journal ? "windows.ui.waitingjournalupdate" : "windows.ui.waitingtosync")));

  for (const item of items) {
    const recovered = Boolean(item.recovered_at);
    const copy = pendingDeviceCopy(item.kind, recovered);
    const details = document.createElement("details");
    details.classList.add("pending-device-notice");
    details.dataset.deviceNoticeId = item.event_id;
    details.dataset.deviceNoticeKind = item.kind;
    details.dataset.deviceNoticeRead = String(item.read);
    details.style.marginTop = "8px";
    // Restore open state BEFORE attaching `toggle` so re-renders never fire mark_read again.
    details.open = openedPendingDeviceIds.has(item.event_id);

    const summary = document.createElement("summary");
    summary.style.cursor = "pointer";
    summary.style.fontSize = "13px";
    summary.style.fontWeight = "600";
    summary.style.color = "var(--fg)";
    summary.style.padding = "4px 0";

    const titleEl = text("span", copy.title);
    const when = formatDeviceNoticeTime(item.recovered_at ?? item.at);
    summary.append(titleEl);
    if (when) {
      const whenEl = text("span", when);
      whenEl.style.marginLeft = "8px";
      whenEl.style.fontWeight = "400";
      whenEl.style.color = "var(--fg-subtle)";
      summary.append(whenEl);
    }
    const viewDetails = text("span", t("windows.ui.viewdetails"));
    viewDetails.style.marginLeft = "8px";
    viewDetails.style.fontWeight = "400";
    viewDetails.style.color = "var(--fg-subtle)";
    summary.append(viewDetails);
    details.append(summary);

    const detailBody = document.createElement("div");
    detailBody.style.marginTop = "6px";
    detailBody.style.paddingLeft = "14px";
    detailBody.append(helpCaption(copy.body));
    details.append(detailBody);

    details.addEventListener("toggle", () => {
      if (details.open) {
        openedPendingDeviceIds.add(item.event_id);
        if (!item.read) {
          item.read = true;
          details.dataset.deviceNoticeRead = "true";
          void invoke("notices_device_mark_read", { id: item.event_id }).catch(() => {});
        }
      } else {
        openedPendingDeviceIds.delete(item.event_id);
      }
    });
    block.append(details);
  }

  if (door.state === "ready" || door.state === "locked") {
    const retryBtn = actionButton(t("windows.desktop.shared.copy.tryagain"), undefined, true, () => {
      void invoke("notices_device_retry").catch(() => {});
    });
    retryBtn.dataset.action = "notices-device-retry";
    retryBtn.style.marginTop = "10px";
    block.append(retryBtn);
  }

  return block;
}

function historyDoorSettings(): HTMLElement | null {
  const door = noticeDoor;
  if (!door) return null;
  const card = section(t("windows.notices.section"));
  card.id = "history-door";
  card.append(subheadLabel(t("windows.notices.history")));
  const captionId = door.state === "ready"
    ? "windows.notices.body"
    : door.state === "offline"
      ? "windows.notices.offline"
      : door.state === "older"
        ? "windows.notices.older"
        : door.state === "api_only"
          ? "windows.notices.apionly"
          : door.state === "locked"
            ? "windows.notices.locked"
            : "windows.notices.unpaired";
  card.append(helpCaption(t(captionId)));
  if (door.state === "ready") {
    card.dataset.openPath = "/app/notifications/";
  }
  if (door.state === "ready" || door.state === "locked") {
    card.append(actionButton(t("windows.notices.open"), undefined, true, () => {
      void invoke("notices_history_open");
    }));
  } else if (door.state === "offline" || door.state === "older" || door.state === "api_only") {
    card.append(actionButton(t("windows.desktop.shared.copy.tryagain"), undefined, true, () => {
      void invoke("notices_history_open");
    }));
  } else if (door.state === "unpaired") {
    card.append(journalChoices(openConnect));
  }
  if (door.state !== "unpaired" && door.state !== "older" && door.state !== "api_only") {
    const os = door.os ?? "unknown";
    const helpId = os === "denied"
      ? "windows.notices.denied"
      : door.alerts_on
        ? "windows.notices.on"
        : "windows.notices.off";
    const switchRow = deskSwitchRow(
      t("windows.notices.toggle"),
      door.alerts_on,
      t(helpId),
      (on) => {
        if (noticePending) return;
        noticePending = true;
        rerender();
        void invoke("notices_alerts_set", { on })
          .catch(() => {})
          .finally(() => {
            noticePending = false;
            void refreshNotices();
          });
      },
    );
    switchRow.style.marginTop = "14px";
    switchRow.style.borderTop = "1px solid var(--desk-hairline)";
    switchRow.style.borderBottom = "0";
    const input = switchRow.querySelector("input");
    if (input) {
      input.setAttribute("role", "switch");
      input.setAttribute("aria-checked", String(door.alerts_on));
      input.disabled = noticePending;
    }
    card.append(switchRow);
    if (os === "denied") {
      const btn = actionButton(t("windows.notices.deniedcta"), undefined, true, () => {
        void invoke("notices_open_os_settings");
      });
      btn.style.marginTop = "8px";
      card.append(btn);
    }
  }
  const pendingDevice = renderPendingDeviceNotices(door);
  if (pendingDevice) card.append(pendingDevice);
  return card;
}

function renderRouteContent(route: Route, dump: HealthDump): HTMLElement {
  const content = document.createElement("div");
  content.classList.add("settings-route-content");

  switch (route) {
    case "home":
      if (settingsShowsSetupFrame(dump)) {
        // The shell must not also mount a wizard.
      } else {
        const home = renderHome(dump);
        if (homeShowsPairing(dump)) {
          home.append(renderPairingSection(dump));
        }
        content.append(home);
      }
      break;
    case "sources":
      content.append(renderSourcesSection(dump), latestMic ? renderMicSection(latestMic) : loadingCaption());
      break;
    case "privacy":
      content.append(latestExclusions ? renderExclusionsSection(latestExclusions, dump) : loadingCaption());
      break;
    case "journal": {
      const sync = section(t("windows.ui.sync"));
      sync.append(syncRow(dump));
      const neverPaired = localMode(dump);
      const hideOpenRow =
        neverPaired ||
        (dump.sync.pairing.detail?.startsWith("keyed_") && dump.sync.pairing.detail !== "keyed_connected");
      const sections = [
        ...(hideOpenRow ? [] : [renderJournalOpenSection(dump)]),
        renderPairingSection(dump),
        sync,
      ];
      if (dump.sync.unknown_journals && dump.sync.unknown_journals.length > 0) {
        const unknownSection = renderUnknownJournalsSection(dump.sync.unknown_journals);
        if (unknownSection) {
          sections.push(unknownSection);
        }
      }
      if (!neverPaired) {
        const lock = dashboardLockSettings();
        if (lock) {
          if (dump.sync.pairing.phase === "awaiting_confirmation") sections.push(lock);
          else sections.unshift(lock);
        }
      }
      content.append(...sections);
      break;
    }
    case "shortcut":
      content.append(latestHotkey ? renderHotkeySection(latestHotkey) : loadingCaption());
      break;
    case "storage": {
      const location = section(t("windows.ui.storagelocation"));
      location.append(
        storageRow(latestStorage),
        helpCaption(t("windows.ui.segmentsthathavenotreachedyourjournal")),
        helpCaption(
          t("windows.ui.asegmentisa5minutelocal"),
        ),
      );
      content.append(location);
      break;
    }
    case "updates":
      content.append(latestUpdate ? renderUpdatesSection(latestUpdate) : loadingCaption());
      break;
    case "help":
      logHelp ??= createLogHelp();
      content.append(logHelp);
      break;
  }

  clearLastSectionDivider(content);
  return content;
}

function navButton(route: Route, labelText: string, glyph: string): HTMLButtonElement {
  const button = document.createElement("button");
  button.type = "button";
  button.classList.add("settings-nav-item", "fluent-control");
  if (route === activeRoute) {
    button.setAttribute("aria-current", "page");
  }

  const icon = text("span", glyph);
  icon.classList.add("settings-nav-glyph");
  icon.setAttribute("aria-hidden", "true");

  const labelNode = text("span", labelText);
  button.append(icon, labelNode);
  return button;
}

function renderRail(): HTMLElement {
  const rail = document.createElement("nav");
  rail.id = "settings-nav";
  rail.classList.add("settings-rail");
  rail.setAttribute("aria-label", t("windows.desktop.shared.app.frontendorigin"));

  const title = text("div", "solstone");
  title.classList.add("settings-rail-title");
  rail.append(title);

  for (const item of ROUTES) {
    const button = navButton(item.route, item.label, item.glyph);
    button.onclick = () => navigateTo(item.route);
    rail.append(button);
  }

  return rail;
}

function renderPane(dump: HealthDump): HTMLElement {
  const pane = document.createElement("main");
  pane.classList.add("settings-pane");

  const frame = document.createElement("div");
  frame.classList.add("settings-pane-frame");

  const topbar = document.createElement("div");
  topbar.classList.add("settings-pane-topbar");

  const hamburger = document.createElement("button");
  hamburger.type = "button";
  hamburger.classList.add("settings-hamburger", "fluent-control");
  hamburger.setAttribute("aria-label", t("windows.ui.opennavigation"));
  hamburger.setAttribute("aria-expanded", "false");
  hamburger.setAttribute("aria-controls", "settings-nav");
  hamburger.onclick = () => {
    const shell = settingsShell();
    if (shell && navOverlayOpen(shell)) {
      closeNavOverlay();
    } else {
      openNavOverlay();
    }
  };

  const hamburgerGlyph = text("span", "\uE700");
  hamburgerGlyph.classList.add("settings-hamburger-glyph");
  hamburgerGlyph.setAttribute("aria-hidden", "true");
  hamburger.append(hamburgerGlyph);

  const inSetup = settingsShowsSetupFrame(dump);
  const title = text("h1", inSetup ? t("windows.desktop.shared.copy.setupwindowtitle") : routeLabel(activeRoute));
  title.classList.add("settings-pane-title");
  title.tabIndex = -1;

  topbar.append(hamburger, title);
  frame.append(topbar, renderRouteContent(activeRoute, dump));
  pane.append(frame);
  return pane;
}

const DESK_BREATH = {
  audio: t("windows.ui.whilethisisonthesolstoneapptakesinsoundandallofi"),
  screen: t("windows.ui.whilethisisonthesolstoneapptakesinwhatsonyourscr"),
  browsers:
    t("windows.ui.onthesitesyouallowthesolstoneextensiontakesinthe"),
} as const;

function showsDesktopShell(dump: HealthDump | null): boolean {
  if (!dump || label !== "settings") return false;
  if (activeRoute !== "home") return false;
  if (dump.setup?.sequence_enabled !== true || dump.setup.wizard !== "done") return false;
  return !settingsShowsSetupFrame(dump);
}

function ensureShellCss(): void {
  if (document.getElementById("desk-shell-css")) return;
  const style = document.createElement("style");
  style.id = "desk-shell-css";
  style.textContent = `${shellCss}\n${takeoutPhotosCss}`;
  document.head.append(style);
}

function watchCaption(ground: HTMLElement): void {
  captionWatch?.disconnect();
  captionWatch = new MutationObserver(() => reportCaption());
  // The ground hex can stay put while the glow at the top edge moves. Every
  // paint writes a style on the sun or a glow, so the subtree is the signal.
  captionWatch.observe(ground, {
    attributes: true,
    attributeFilter: ["style"],
    subtree: true,
  });
  reportCaption();
}

function reportCaption(): void {
  const ground = document.getElementById("setup-sun");
  if (!ground || ground.hidden || !setupSun?.getFrame) return;
  publishCaptionColor(ground, setupSun.getFrame(), (color) => {
    void Promise.resolve(invoke("set_caption_color", { red: color.red, green: color.green, blue: color.blue })).catch(() => {});
  });
}

function maybeRefreshCounters(dump: HealthDump): void {
  if (countersFor === dump) return;
  countersFor = dump;
  void Promise.resolve(invoke<CounterDocument | null>("get_source_counters"))
    .then((doc) => {
      latestCounters = doc ?? null;
      if (latestHealth === dump) requestRerender();
    })
    .catch(() => {
      latestCounters = null;
    });
}

function bindDeskKeys(): void {
  if (deskKeysBound) return;
  deskKeysBound = true;
  document.addEventListener("keydown", onDeskKey);
  window.addEventListener("resize", () => {
    if (latestHealth && showsDesktopShell(latestHealth)) requestRerender();
  });
}

function restoreDeskFocus(closedPane: string): void {
  const target = closedPane === "screenLeftOut" ? "screen" : closedPane;
  const visibleTile = root.querySelector<HTMLButtonElement>(`[data-tile="${target}"] .desk-tile-open`);
  if (visibleTile) {
    visibleTile.focus();
    return;
  }
  const quietRow = root.querySelector<HTMLButtonElement>(`[data-quiet-source="${target}"]`);
  if (quietRow) {
    quietRow.focus();
    return;
  }
  if (latestHealth) {
    const partition = partitionHomeDeck(deskTilesFor(latestHealth));
    if (partition.quietTiles.some((t) => t.id === target)) {
      const toggle = root.querySelector<HTMLButtonElement>(".desk-quiet-toggle");
      if (toggle) {
        toggle.focus();
        return;
      }
    }
  }
  root.querySelector<HTMLButtonElement>('[data-tile="addMore"] .desk-tile-open')?.focus();
}

/** True while the first journal's pane is on screen. In a narrow window it's behind the tiles. */
function followingFirstJournal(): boolean {
  return firstFill !== null && root.querySelector("[data-home-journal]") !== null &&
    (deskPhonePane || widthClass(window.innerWidth || 1180) !== "phone");
}

/** Closes the open page on home. Closing the journal's own pane leaves status in its place. */
function closeHomePane(): void {
  const closedPane = deskPane;
  if (closedPane === "status") firstFill = null;
  deskPane = "status";
  deskPhonePane = false;
  unpairedStatusRequested = false;
  focusDeskPaneTitle = false;
  addMoreOpenError = null;
  rerender();
  if (closedPane === "status") root.querySelector<HTMLElement>(".desk-pane-title")?.focus();
  else restoreDeskFocus(closedPane);
}

function onDeskKey(event: KeyboardEvent): void {
  if (currentGlow(latestHealth)?.ready && event.ctrlKey && !event.altKey && !event.shiftKey &&
      event.code === "KeyG" && !event.repeat && !isTextEntryTarget(event.target) && !document.querySelector("dialog[open]")) {
    event.preventDefault();
    openGlow();
    return;
  }
  if (!latestHealth || !showsDesktopShell(latestHealth) || dedicatedConnectActive(latestHealth)) return;
  if (
    event.key === "Escape" &&
    deskRow === "home" &&
    (deskPane !== "status" || followingFirstJournal()) &&
    !document.querySelector("dialog[open]") &&
    !isTextEntryTarget(event.target)
  ) {
    event.preventDefault();
    deskShelfOpen = false;
    closeHomePane();
    return;
  }
  if (event.ctrlKey && event.key === ",") {
    if (isTextEntryTarget(event.target)) return;
    event.preventDefault();
    deskRow = "thisPc";
    deskPane = "status";
    deskPhonePane = true;
    rerender();
    return;
  }
  // Alt+arrow and the card menu belong to arranging.
  if (event.defaultPrevented || event.altKey || cardMenuOpen()) return;
  const tiles = [...document.querySelectorAll<HTMLButtonElement>(".desk-tile-open")];
  const index = tiles.indexOf(document.activeElement as HTMLButtonElement);
  if (index < 0) return;
  if (event.key === "ArrowRight" || event.key === "ArrowDown") {
    event.preventDefault();
    tiles[(index + 1) % tiles.length]?.focus();
    return;
  }
  if (event.key === "ArrowLeft" || event.key === "ArrowUp") {
    event.preventDefault();
    tiles[(index - 1 + tiles.length) % tiles.length]?.focus();
    return;
  }
  if (event.key !== " " && event.key !== "Spacebar") return;
  const id = tiles[index].closest("[data-tile]")?.getAttribute("data-tile");
  if (!id || id === "addMore") return;
  const input = tiles[index].closest("[data-tile]")?.querySelector("input");
  const switchOn = input instanceof HTMLInputElement ? input.checked : null;
  const action = spaceOnTile(id as SourceId, id === "browsers" ? null : switchOn);
  if (action === "none") return;
  event.preventDefault();
  if (action === "open") {
    openDeskSource(id);
    return;
  }
  if (input instanceof HTMLInputElement) {
    if (input.disabled) return;
    input.checked = !input.checked;
    input.dispatchEvent(new Event("change"));
  }
}

function sourceFaulted(dump: HealthDump, kind: SourceKind): boolean {
  const report = sourceByKind(dump, kind);
  return Boolean(
    report &&
      report.status === "faulted" &&
      !isAccessDenied(report) &&
      !isPolicyUnavailable(report) &&
      isSourceEnabled(dump.setup, kind),
  );
}

function pauseSaveFailure(dump: HealthDump, heading = true): HTMLElement | null {
  const error = dump.pause_save_error;
  if (!error) return null;
  const warning = document.createElement("div");
  warning.dataset.pauseSaveError = error;
  const details = document.createElement("details");
  details.append(text("summary", t("windows.desktop.shared.copy.technicaldetails")), text("p", error));
  if (heading) warning.append(text("strong", t("windows.ui.pauseresume")));
  warning.append(unsavedChoice("pause"), details);
  return warning;
}

function deskPausedLine(dump: HealthDump): string | null {
  if (!globalPauseActive(dump)) return null;
  const secs = dump.pause?.seconds_remaining;
  const remaining =
    secs == null || healthReceivedAt == null ? null : Math.max(0, secs - (nowSecs() - healthReceivedAt));
  const left = pauseTimeLeft(dump.pause ? remaining : null);
  if (left.kind === "untilResume") return t("windows.ui.pauseduntilyouresume");
  if (left.kind === "lessThanAMinute") return t("windows.ui.pausedlessthanaminuteleft");
  return t("windows.ui.pausedminutesleft", { count: left.minutes });
}

// Mirror SyncSnapshot::total_waiting using a single health reading.
function waitingCount({ sync }: HealthDump): number | null {
  const { pending_segments: media } = sync.upload;
  const { imports_waiting: imports, other_waiting: other } = sync;
  return media != null && imports != null && other != null ? media + imports + other : null;
}

function localMode(dump: HealthDump): boolean {
  return dump.sync.pairing.phase === "not_paired" && !dump.sync.pairing.detail && !homeShowsPairing(dump);
}

function unpairedHasGatheredMemories(dump: HealthDump): boolean {
  if ((waitingCount(dump) ?? 0) > 0) return true;
  if ((dump.sync.waiting_sources?.length ?? 0) > 0) return true;
  if (typeof latestStorage?.bytes === "number" && latestStorage.bytes > 0) return true;
  const facts = counterFacts(latestCounters ?? null);
  if (facts?.some((fact) => !fact.nothingYet)) return true;
  if (latestImport && (latestImport.waiting > 0 || latestImport.rows.length > 0)) return true;
  return false;
}

function currentHomeJournalStage(dump: HealthDump): HomeJournalStage | null {
  const input = deskJournalInput(dump);
  // Something still being taken in is on its way to the count, so the invitation stays for it.
  const uncounted = (waitingCount(dump) === null && unpairedHasGatheredMemories(dump)) ||
    (input.importsReadyToReview ?? 0) > 0;
  return homeJournalStage(input, uncounted, firstFill !== null);
}

/** The journal's pane is home's default while there's a stage for it. Status is one press away. */
function openHomeJournalStage(dump: HealthDump): HomeJournalStage | null {
  if (deskRow !== "home" || deskPane !== "status" || unpairedStatusRequested || homeShowsPairing(dump)) return null;
  return currentHomeJournalStage(dump);
}

function trackFirstFill(dump: HealthDump): void {
  const input = deskJournalInput(dump);
  const phase = dump.sync.pairing.phase;
  if (phase === "not_paired") {
    firstFill = null;
    setupOpenOffered = null;
    waitedForJournal = dump.sync.pairing.detail ? null : input.waiting;
    return;
  }
  if (phase !== "paired") {
    // More can come in while the first one is being connected.
    if (waitedForJournal !== null) waitedForJournal = Math.max(waitedForJournal, input.waiting);
    return;
  }
  const binding = dump.sync.pairing.binding ?? "";
  const offerSetupOpen = dump.sync.pairing.setup_browser_ready === true && setupOpenOffered !== binding;
  if (waitedForJournal || (offerSetupOpen && !firstFill)) {
    firstFill = { most: waitedForJournal ?? 0, emptied: false };
    unpairedStatusRequested = false;
  }
  if (offerSetupOpen) setupOpenOffered = binding;
  waitedForJournal = null;
  if (firstFill) firstFill = advanceFirstFill(firstFill, input);
}

function deskWaitingSources(dump: HealthDump): { id: string; name: string }[] {
  return Array.from(new Set(dump.sync.waiting_sources ?? [])).map((id) => ({ id, name: deskSourceName(id) }));
}

function waitingForJournalText(count: number): string {
  return t("windows.local.homewaiting", { count, display: number(count) });
}

function createJournalButton(): HTMLButtonElement {
  const button = document.createElement("button");
  button.type = "button";
  button.className = "desk-primary-cta";
  button.dataset.choice = "create";
  button.textContent = t("windows.local.create");
  button.disabled = welcomeSaving;
  button.onclick = () => void openJournalSetupPage();
  return button;
}

/** Home's main button: connect the journal already on this PC, or else create one. */
function homeJournalButton(): HTMLButtonElement {
  const button = createJournalButton();
  if (foundJournal) {
    button.dataset.choice = "found";
    button.textContent = t("windows.ui.connecttoyourjournal");
    button.onclick = () => openConnect();
  }
  return button;
}

/** Home's pane about the journal: the invitation, what's waiting for it, and what's left to go in. */
function renderHomeJournalPane(dump: HealthDump, stage: HomeJournalStage): HTMLElement {
  const wrap = document.createElement("div");
  wrap.className = "desk-doors";
  wrap.dataset.homeJournal = stage.kind;
  const hasJournal = stage.kind !== "invite" && stage.kind !== "waiting";

  const markWrap = document.createElement("div");
  markWrap.className = "desk-door-mark";
  markWrap.append(renderMarkCard(hasJournal ? dump.sync.pairing.mark : null, hasJournal ? "unavailable" : "generic"));
  const heading = text("h3", homeJournalHeading(stage));
  heading.className = "desk-journal-heading";
  wrap.append(markWrap, heading);
  const line = (words: string) => {
    const p = text("p", words);
    p.className = "desk-door-lead";
    wrap.append(p);
  };

  const actions = document.createElement("div");
  actions.className = "desk-journal-actions";
  if (!hasJournal) {
    if (stage.kind === "waiting") {
      wrap.append(renderWaitingSources(deskWaitingSources(dump), openDeskSource));
      line(t("windows.local.homewaitingline"));
    } else {
      line(t("windows.local.homeinvite"));
    }
    actions.append(homeJournalButton());
    if (!foundJournal) {
      const connect = document.createElement("button");
      connect.type = "button";
      connect.className = "desk-door-secondary";
      connect.dataset.choice = "connect";
      connect.textContent = t("windows.local.existing");
      connect.disabled = welcomeSaving;
      connect.onclick = () => openConnect();
      actions.append(connect);
      appendSetupPageFailure(actions);
    }
    wrap.append(actions);
    return wrap;
  }

  const left = stage.kind === "connected" || stage.kind === "filling" ? stage.left : null;
  if (left !== null && (left > 0 || stage.kind === "filling")) {
    const most = Math.max(firstFill?.most ?? 0, left, 1);
    const bar = document.createElement("progress");
    bar.className = "desk-journal-progress";
    bar.max = most;
    bar.value = most - left;
    bar.setAttribute("aria-hidden", "true");
    wrap.append(bar);
    if (left > 0) line(t("windows.local.homeleft", { count: left, display: number(left) }));
  }
  if (stage.kind === "connecting") return wrap;
  const open = document.createElement("button");
  open.type = "button";
  open.className = "desk-primary-cta";
  open.dataset.choice = "open";
  open.textContent = t("windows.desktop.shared.copy.setupopenyourjournal");
  open.onclick = () => void openJournalFromHome();
  actions.append(open);
  if (journalOpenError) {
    const failure = text("p", t("windows.ui.couldntopenyourjournaltryagain"));
    failure.setAttribute("role", "alert");
    actions.append(failure);
  }
  wrap.append(actions);
  return wrap;
}

function homeJournalHeading(stage: HomeJournalStage): string {
  switch (stage.kind) {
    case "invite": return t("windows.local.home");
    case "waiting": return waitingForJournalText(stage.count);
    case "connecting": return t("windows.ui.connecting");
    case "connected": return t("windows.local.homeconnected");
    case "filling": return t("windows.local.homefilling");
  }
}

async function openJournalFromHome(): Promise<void> {
  const pairing = latestHealth?.sync.pairing;
  // The first open after setup handed over its link also finishes setup.
  const finishesSetup = pairing?.setup_browser_ready === true;
  if (finishesSetup && browserInFlight) return;
  browserInFlight = finishesSetup;
  try {
    if (finishesSetup) await invoke("open_setup_journal", { binding: pairing?.binding });
    else await invoke("open_journal");
    journalOpenError = false;
  } catch (error) {
    // The journal opened, but the app couldn't save that. The next open tries again.
    journalOpenError = error !== "setup_browser_completion_failed";
  }
  if (!journalOpenError && firstFill?.emptied) firstFill = null;
  if (finishesSetup) {
    await retryHealth();
    browserInFlight = false;
  }
  rerender();
}

/** The same case at phone width, in one row above the tiles, where there's no pane to make it. */
function renderJournalWaitingRow(count: number): HTMLElement {
  const row = document.createElement("div");
  row.className = "desk-journal-waiting";
  row.append(text("p", waitingForJournalText(count)), homeJournalButton());
  if (!foundJournal) appendSetupPageFailure(row);
  return row;
}

function isUnpairedNeverEnabledScreenshots(dump: HealthDump): boolean {
  if (isPairedAndConfirmed(dump)) return false;
  const state = latestScreenshots?.state ?? null;
  return state === null || state === "off" || state === "not_set_up" || state === "no_folder";
}

function isUnpairedNeverEnabledFolders(dump: HealthDump): boolean {
  if (isPairedAndConfirmed(dump)) return false;
  return (latestFolders?.folders.length ?? 0) === 0;
}

function renderUnpairedJournalDoors(dump: HealthDump): HTMLElement {
  const wrap = document.createElement("div");
  wrap.className = "desk-doors";
  wrap.dataset.unpairedDoors = "true";

  const markWrap = document.createElement("div");
  markWrap.className = "desk-door-mark";
  markWrap.append(renderMarkCard(null, "generic"));
  wrap.append(markWrap);

  const lead = text("p", t("windows.local.wait"));
  lead.className = "desk-door-lead";
  wrap.append(lead);

  if (foundJournal && !nativeContinuationPending(dump)) {
    wrap.append(renderFoundJournal(foundJournal, false));
  }
  if (pairInputError) {
    const err = text("p", pairInputErrorText(pairInputError) ?? "");
    err.classList.add("connect-error");
    err.setAttribute("role", "alert");
    wrap.append(err);
  }

  const createCard = document.createElement("section");
  createCard.className = "desk-door-card";
  const createTitle = text("h3", t("windows.local.doorcreate"));
  createTitle.className = "desk-door-title";
  createCard.append(createTitle, createJournalButton());
  appendSetupPageFailure(createCard);

  const connectCard = document.createElement("section");
  connectCard.className = "desk-door-card";
  const connectTitle = text("h3", t("windows.local.doorhaveone"));
  connectTitle.className = "desk-door-title";
  const connectSub = text("p", t("windows.local.doorhaveonesub"));
  connectSub.className = "desk-door-sub";
  const connectBtn = document.createElement("button");
  connectBtn.type = "button";
  connectBtn.className = "desk-door-secondary";
  connectBtn.dataset.choice = "connect";
  connectBtn.textContent = t("windows.local.connectsubmit");
  connectBtn.disabled = welcomeSaving;
  connectBtn.onclick = () => openConnect();
  connectCard.append(connectTitle, connectSub, connectBtn);

  wrap.append(createCard, connectCard);
  return wrap;
}

function waitingNote(dump: HealthDump): HTMLElement {
  const note = document.createElement("div");
  note.className = "waiting-note";
  const count = waitingCount(dump);
  if (count) note.append(text("strong", t("windows.local.waiting", { count, display: number(count) })));
  // Unpaired, the app counts held screen and audio itself; mid-pairing it may not yet.
  if (!count) note.append(text("p", t("windows.local.wait")));
  else if (dump.sync.pairing.phase !== "not_paired") note.append(text("p", t("windows.local.incomplete")));
  return note;
}

function deskJournalInput(dump: HealthDump): JournalPillInput {
  const phase = dump.sync.pairing.phase;
  const waiting = waitingCount(dump) ?? (phase === "paired"
    ? (dump.sync.upload.pending_segments ?? 0) + (latestImport?.waiting ?? dump.sync.imports_waiting ?? 0) +
        (dump.sync.other_waiting ?? currentGlow(dump)?.waiting ?? 0)
    : 0);
  const extraStagedCount = visibleCatalogStagedReviews(dump).length;
  const readyFromDoc = latestImport
    ? (latestImport.ready_to_review ??
        latestImport.rows.filter((r) => r.state === "ready_to_review").length)
    : undefined;
  const importsReadyToReview =
    readyFromDoc !== undefined
      ? readyFromDoc + extraStagedCount
      : Math.max(dump.sync.imports_ready_to_review ?? 0, extraStagedCount);
  const link = dump.sync.journal_link;
  const paired = phase === "paired" || phase === "awaiting_confirmation" || phase === "pairing";
  return {
    paired,
    local: localMode(dump),
    pairingDetail: dump.sync.pairing.detail,
    refused: phase === "failed" && dump.sync.pairing.detail === "journal_refused",
    held: phase === "awaiting_confirmation",
    offline: phase === "paired" && link === "offline",
    connecting:
      phase === "pairing" || (phase === "paired" && (link == null || link === "connecting")),
    waiting,
    activelyTransferring: Boolean(dump.sync.actively_transferring),
    syncingLingers: Boolean(dump.sync.syncing_lingers),
    deliveryConfirmed: Boolean(dump.sync.delivery_confirmed),
    holdsUncounted: Boolean(dump.sync.holds_uncounted),
    hasRefused: Boolean(
      dump.sync.has_refused || dump.sync.imports_need_owner || latestImport?.needs_owner,
    ),
    importsReadyToReview,
    heldForJournal: Boolean(latestImport?.held_for_journal),
    heldForAuth: Boolean(latestImport?.held_for_auth),
  };
}

function deskFacts(dump: HealthDump): { label: string; value: string }[] {
  const phase = dump.sync.pairing.phase;
  const paired = phase === "paired" || phase === "awaiting_confirmation";
  const link = dump.sync.journal_link;
  const synced = dump.sync.upload.last_successful_sync;
  const lastReached = typeof synced === "number" ? lastSyncedLabel(synced, nowSecs()) : null;
  const word =
    link === "connected" || link === "connecting" || link === "offline"
      ? link
      : phase === "paired"
        ? "connecting"
        : null;
  return journalFacts({ paired, link: word, lastReached });
}

function deskSourceName(id: string): string {
  if (id === "obsidian") return "Obsidian";
  if (id === "claude_code") return "Claude Code";
  if (id === "codex") return "Codex";
  if (id === "addMore") return t("windows.ui.addmore");
  if (id === "audio") return t("windows.ui.audio");
  if (id === "screen") return t("windows.ui.screen");
  if (id === "browsers") return t("windows.ui.browsers");
  if (id === "screenshots") return t("windows.ui.screenshots");
  if (id === "folders") return t("windows.folders.tiletitle");
  if (id === "import") return t("windows.ui.import");
  if (id === "glow") return t("windows.glow.name");
  return id;
}

function totalWords(source: CounterSourceName, total: number): string {
  if (source === "audio" || source === "screen") return durationTotal(total);
  if (source === "browsers") return quantity("pages", total);
  if (source === "screenshots") return SCREENSHOTS_COPY.S20(total);
  if (source === "folders" || source === "import") return quantity("items", total);
  return quantity("notes", total);
}

function factFor(source: CounterSourceName): SourceFacts | undefined {
  const facts = counterFacts(latestCounters ?? null);
  return facts?.find((fact) => fact.source === source);
}

function browsersConfigured(): boolean {
  const browserFact = factFor("browsers");
  const hasCounterActivity = Boolean(
    browserFact && (!browserFact.nothingYet || browserFact.last !== null),
  );
  return Boolean(
    (latestBrowser &&
      (latestBrowser.connected.length > 0 || latestBrowser.custody.held_bytes > 0)) ||
      hasCounterActivity,
  );
}

function openDeskSource(id: string): void {
  if (id === "glow") {
    deskRow = "glow";
    deskPhonePane = false;
    deskShelfOpen = false;
    rerender();
    void refreshGlowDevices();
    return;
  }
  deskRow = "home";
  const before = deskPane;
  deskPane = id === "addMore" ? "addMore" : (id as Pane);
  if (deskPane !== before && browserDiscard !== "busy" && browserDiscard !== "failed") {
    browserDiscard = "idle";
  }
  deskPhonePane = true;
  deskShelfOpen = false;
  if (deskPane === "addMore") {
    addMoreOpenError = null;
  }
  if (widthClass(window.innerWidth || 1180) === "phone") {
    focusDeskPaneTitle = true;
  }
  rerender();
  if (deskPane === "import") {
    void invoke("import_reconcile").catch(() => undefined);
    void maybeEnterDiscoveryPane();
    void refreshImportDiscoveryStatus();
    void maybeMarkDiscoverySeen();
  } else {
    discoveryImportVisibleCycle = false;
  }
  if (deskPane === "addMore" || deskPane === "claude_code" || deskPane === "codex") {
    void refreshAgentSessionsStatus();
  }
  if ((deskPane === "addMore" || deskPane === "import") && latestHealth?.sync.pairing.phase === "paired") {
    void refreshSourcesCatalog(false);
  }
}

function onDeskSwitch(id: string, on: boolean): void {
  if (id === "audio") {
    void invoke("set_audio_tile", { on }).then(() => retryHealth());
    return;
  }
  if (id === "screen") {
    void invoke("set_source_enabled", { kind: "screen", enabled: on }).then(() => retryHealth());
    return;
  }
  if (id === "screenshots") {
    if (on && latestHealth?.sync.pairing.phase !== "paired") return;
    if (on) {
      openDeskSource("screenshots");
      // With no folder to read, the page asks for one; the switch does nothing more.
      if (latestScreenshots?.state !== "no_folder") screenshotsCommand("screenshots_turn_on");
    } else {
      screenshotsCommand("screenshots_turn_off");
    }
    return;
  }
  if (id === "obsidian") {
    if (on) {
      obsidianWantsFolder = true;
      openDeskSource("obsidian");
    } else {
      obsidianWantsFolder = false;
      void applyObsidianDocument(invoke<ObsidianDocument | null>("obsidian_turn_off"));
    }
    return;
  }
  if (id === "claude_code" || id === "codex") {
    const status = latestAgentSessions[id];
    if (status.busy || agentSessionsInFlight[id]) return;
    if (!on) {
      void runAgentSessionAction(id, "off");
    } else {
      openDeskSource(id);
    }
  }
}

function deskTilesFor(dump: HealthDump): DeskTile[] {
  const paused = globalPauseActive(dump);
  const setup = dump.setup;
  const mic = sourceByKind(dump, "mic");
  const sound = sourceByKind(dump, "system_audio");
  const screen = sourceByKind(dump, "screen");
  const activity = sourceByKind(dump, "desktop_activity");
  const micAllDisabled = Boolean(
    setup?.mic === true &&
      mic?.status !== "no_input_device" &&
      micDevices.length > 0 &&
      latestMic &&
      micDevices.every((d) => latestMic!.config.disabled.includes(d.id)),
  );
  const audio = audioTile({
    micEnabled: setup?.mic === true,
    micAccessDenied: isAccessDenied(mic),
    micFaulted: Boolean(mic && mic.status === "faulted" && !isAccessDenied(mic)),
    micDevicePresent: mic?.status !== "no_input_device",
    micTakingIn: mic?.status === "active",
    systemAudioEnabled: setup?.system_audio === true,
    systemAudioFaulted: Boolean(sound && sound.status === "faulted"),
    systemAudioDevicePresent: sound?.status !== "no_input_device",
    systemAudioTakingIn: sound?.status === "active",
    micAllDisabled,
    appPaused: paused,
    wanted: setup?.system_audio_wanted ?? null,
  });
  const screenView = screenTile({
    enabled: setup?.screen === true,
    accessDenied: setup?.screen === true && isAccessDenied(screen),
    failed: Boolean(setup?.screen === true && screen && screen.status === "faulted" && !isAccessDenied(screen)),
    activityFailed: Boolean(setup?.desktop_activity === true && activity && activity.status === "faulted"),
    activityOn: setup?.desktop_activity === true,
    activityRunning: activity?.status === "active",
    appPaused: paused,
    running: screen?.status === "active",
    permissionAsked: true,
  });
  const storageFailed = browserStorageFailed(latestBrowser);
  settleBrowserDiscard(latestBrowser);
  const browsers = browsersTile({
    capture: latestBrowser?.capture ?? "unavailable",
    deliveryFailed: latestBrowser?.delivery === "failed",
    custodyFull: latestBrowser?.custody.full === true,
    custodyFailed: storageFailed,
    configured: browsersConfigured(),
    appPaused: paused,
  });
  if (latestObsidian && latestObsidian.state !== "off") obsidianWantsFolder = false;
  const obsidian = obsidianTile({
    state: latestObsidian?.state ?? "off",
    vault: latestObsidian?.vault ?? null,
    foundCount: obsidianFound.length,
    armed: obsidianWantsFolder,
  });
  const screenshots = screenshotsTile(latestScreenshots?.state ?? null);
  const screenshotsLines = screenshotsTileLine(latestScreenshots);
  const folders = foldersTile(latestFolders);
  const foldersLines = foldersTileLines(latestFolders);
  const claudeCode = agentSessionTile({
    status: latestAgentSessions.claude_code,
    appPaused: paused,
    localBusy: agentSessionsInFlight.claude_code,
    localError: agentSessionsRpcError.claude_code,
  });
  const codex = agentSessionTile({
    status: latestAgentSessions.codex,
    appPaused: paused,
    localBusy: agentSessionsInFlight.codex,
    localError: agentSessionsRpcError.codex,
  });
  const browserNames = latestBrowser
    ? [...new Set(latestBrowser.connected.map((item) => BROWSER_NAMES[item.brand] ?? item.brand))]
    : [];
  const paired = dump.sync.pairing.phase === "paired" || dump.sync.pairing.phase === "awaiting_confirmation";
  return deckTiles(latestAgentSessions, agentSessionsRpcError).map((id) => {
    if (id === "import") {
      const phase = dump.sync.pairing.phase;
      const waitingForJournal =
        Boolean(latestImport?.hold_reason) ||
        phase !== "paired" ||
        dump.sync.journal_link === "offline";
      const localSorted = latestImport ? sortImportRows(latestImport.rows) : [];
      const extraStaged = visibleCatalogStagedReviews(dump).map((r) => ({
        name: r.display_name || r.file_name,
        state: "ready_to_review" as const,
      }));
      const tpSignalRaw =
        phase === "paired" && latestTakeoutPhotos
          ? takeoutPhotosTileSignal(latestTakeoutPhotos, (n) => number(n))
          : null;
      const view = importTileView({
        rows: [...localSorted, ...extraStaged],
        waitingForJournal,
        needsAttention: Boolean(
          latestImport?.needs_owner || (latestImport && !latestImport.available),
        ),
        copying: latestImport?.intake?.copying
          ? { done: latestImport.intake.done, total: latestImport.intake.total }
          : null,
        discoveryUnseen: phase === "paired" ? (latestImportDiscovery?.unseen ?? 0) : 0,
        takeoutPhotosSignal: tpSignalRaw
          ? {
              priority: tpSignalRaw.priority,
              subline: t(tpSignalRaw.sublineKey, tpSignalRaw.sublineArgs ?? {}),
            }
          : null,
      });
      return {
        id,
        name: t("windows.ui.import"),
        word: view.word,
        sub: view.sub,
        ariaLabel: view.ariaLabel,
        switchOn: null,
        switchId: null,
        switchLabel: "",
        selected: deskPane === "import",
      };
    }
    if (id === "addMore") {
      return {
        id,
        name: t("windows.ui.addmore"),
        word: "",
        sub: t("windows.home.addmoresub"),
        switchOn: null,
        switchId: null,
        switchLabel: "",
        selected: deskPane === "addMore",
      };
    }
    if (id === "claude_code" || id === "codex") {
      const status = latestAgentSessions[id];
      const view = id === "claude_code" ? claudeCode : codex;
      const busy = status.busy || agentSessionsInFlight[id];
      const waitingText =
        status.pending > 0
          ? t("windows.agents.waiting", {
              count: status.pending,
              display: number(status.pending, { useGrouping: false }),
            })
          : "";
      const companion = busy
        ? t("windows.agents.checking")
        : waitingText;
      const settingUp = busy
        ? t("windows.agents.importing")
        : waitingText;
      const sub = sourceSubline({
        word: view.word,
        paired,
        companion,
        setup: "",
        attention: t("windows.agents.troublesub"),
        offDescription: t(localDescriptionKey(id)),
        settingUp: settingUp || undefined,
      });
      return {
        id,
        name: deskSourceName(id),
        word: view.word,
        sub,
        switchOn: view.switchOn,
        switchDisabled: view.switchDisabled,
        switchId: null,
        switchLabel: deskSourceName(id),
        selected: deskPane === id,
      };
    }
    const view =
      id === "audio"
        ? audio
        : id === "screen"
          ? screenView
          : id === "browsers"
            ? browsers
            : id === "screenshots"
              ? screenshots
              : id === "folders"
                ? folders
                : obsidian;
    const companion =
      id === "audio"
        ? audioSubline({
            systemAudioOn: setup?.system_audio === true,
            word: audio.word,
            microphone: audio.namesMicrophone ? mic?.device || t("windows.ui.microphone") : null,
          })
        : id === "screen"
          ? screenView.activityKept
            ? t("windows.ui.activityisstillon")
            : screenView.activityAlongside
              ? t("windows.ui.withactivity")
              : ""
          : id === "browsers"
            ? browserNames.join(", ")
            : id === "screenshots"
              ? screenshotsLines.companion
              : id === "folders"
                ? foldersLines.companion
                : obsidian.word === "on" || obsidian.word === "paused"
                  ? latestObsidian?.vault ?? ""
                  : "";
    const setupLine =
      id === "browsers"
        ? BROWSER_TILE_SETUP
        : id === "screenshots"
          ? screenshotsLines.setup
          : id === "folders"
            ? foldersLines.setup
            : id === "obsidian"
              ? obsidianFound.length === 0
                ? OBSIDIAN_TILE_SETUP
                : OBSIDIAN_COPY.foundLabel
              : "";
    const attention =
      id === "audio"
        ? audioTileAttention(dump)
        : id === "screen"
          ? screenTileAttention(dump)
          : id === "browsers"
            ? browsers.word === "needs attention"
              ? browserDiscard === "failed"
                ? BROWSER_COPY.discardFailed
                : storageFailed
                ? t("windows.browser.storagefailed")
                : BROWSER_COPY.full
              : ""
            : id === "obsidian" && latestObsidian?.attention
              ? obsidianAttentionText(latestObsidian.attention)
              : id === "screenshots"
                ? screenshotsLines.attention
                : id === "folders"
                  ? foldersLines.attention
                  : "";
    const sub = sourceSubline({
      word: view.word,
      paired,
      companion,
      setup: setupLine,
      attention,
      offDescription: t(localDescriptionKey(id)),
      settingUp:
        id === "obsidian"
          ? obsidianSettingUpLine(latestObsidian)
          : id === "folders"
            ? foldersLines.settingUp || undefined
            : undefined,
    });
    return {
      id,
      name: deskSourceName(id),
      remote: id === "obsidian" && remoteAtRest() ? visibleRemotes(dump) : undefined,
      word: view.word,
      sub,
      switchOn: view.switchOn,
      switchDisabled: id === "screenshots" && !view.switchOn && !isPairedAndConfirmed(dump),
      switchId:
        id === "screen"
          ? ids["settings.sources.screen.enabled"]
          : id === "screenshots"
            ? ids["settings.sources.screenshots.enabled"]
            : null,
      switchLabel: deskSourceName(id),
      selected: deskPane === id,
    };
  });
}

function deskStatusRows(dump: HealthDump, readyCount: number): DeskStatusRow[] {
  const now = nowSecs();
  const rows: DeskStatusRow[] = (["audio", "screen", "browsers", "obsidian", "screenshots", "folders"] as const).map((id) => {
    const fact = factFor(id);
    if (!fact) return { id, name: deskSourceName(id), nothingYet: false, total: "", relative: "", hasFacts: false };
    return {
      id,
      name: deskSourceName(id),
      nothingYet: fact.nothingYet,
      total: fact.nothingYet ? "" : totalWords(id, fact.total),
      relative: fact.last === null ? "" : relativeTaken(fact.last, now),
      hasFacts: true,
    };
  });
  const importRows = latestImport ? sortImportRows(latestImport.rows) : [];
  const sendingRow = importRows.find((r) => r.state === "sending");
  const pausedRow = importRows.find((r) => r.state === "paused");
  const hasWaiting = Boolean(
    latestImport &&
      (latestImport.waiting > 0 || importRows.some((r) => r.state === "waiting")),
  );
  if (readyCount > 0) {
    rows.push({
      id: "import",
      name: t("windows.ui.import"),
      nothingYet: false,
      total: t("windows.pill.readytoreviewcount", { count: readyCount }),
      relative: "",
      hasFacts: true,
    });
  } else if (sendingRow) {
    const sendingTotal =
      sendingRow.resumable && sendingRow.phase === "checking"
        ? t("windows.import.tilechecking")
        : sendingRow.resumable &&
            typeof sendingRow.bytes_total === "number" &&
            sendingRow.bytes_total > 0
          ? t("windows.import.tilesendingbytes", {
              sent: formatTransferSize(sendingRow.bytes_sent ?? 0),
              total: formatTransferSize(sendingRow.bytes_total),
            })
          : t("windows.import.rowsending");
    rows.push({
      id: "import",
      name: t("windows.ui.import"),
      nothingYet: false,
      total: sendingTotal,
      relative: "",
      hasFacts: true,
    });
  } else if (pausedRow) {
    const pausedTotal =
      typeof pausedRow.bytes_total === "number" && pausedRow.bytes_total > 0
        ? t("windows.import.tilesendingbytes", {
            sent: formatTransferSize(pausedRow.bytes_sent ?? 0),
            total: formatTransferSize(pausedRow.bytes_total),
          })
        : stateWord("paused");
    rows.push({
      id: "import",
      name: t("windows.ui.import"),
      nothingYet: false,
      total: pausedTotal,
      relative: stateWord("paused"),
      hasFacts: true,
    });
  } else if (hasWaiting) {
    rows.push({
      id: "import",
      name: t("windows.ui.import"),
      nothingYet: false,
      total: t("windows.ui.waitingtogotoyourjournal"),
      relative: "",
      hasFacts: true,
    });
  } else {
    const importFact = factFor("import");
    if (importFact) {
      rows.push({
        id: "import",
        name: t("windows.ui.import"),
        nothingYet: importFact.nothingYet,
        total: importFact.nothingYet ? "" : totalWords("import", importFact.total),
        relative: importFact.last === null ? "" : relativeTaken(importFact.last, now),
        hasFacts: true,
      });
    } else {
      rows.push({
        id: "import",
        name: t("windows.ui.import"),
        nothingYet: false,
        total: latestImport?.recent ?? "",
        relative: "",
        hasFacts: latestImport !== null,
      });
    }
  }
  if (dump && localMode(dump)) {
    return rows.filter((row) => row.hasFacts && !row.nothingYet && (row.total !== "" || row.relative !== ""));
  }
  return rows;
}

function deskSection(title: string): HTMLElement {
  const node = text("h3", title);
  node.className = "desk-section";
  return node;
}

function deskFactBlock(source: CounterSourceName): HTMLElement | null {
  const fact = factFor(source);
  if (!fact) return null;
  const block = document.createElement("div");
  block.className = "desk-facts";
  const soFar = document.createElement("div");
  soFar.className = "desk-fact";
  const soFarLabel = text("span", t("windows.ui.sofar"));
  soFarLabel.className = "desk-fact-label";
  const total = totalWords(source, fact.total);
  const started = startedLabel(fact.started ?? "", new Date().getUTCFullYear());
  const soFarValue = text(
    "span",
    fact.nothingYet
      ? t("windows.ui.nothingyet")
      : started
        ? t("windows.ui.amountsince", { total, date: started })
        : total,
  );
  soFarValue.className = "desk-fact-value";
  soFar.append(soFarLabel, soFarValue);
  const last = document.createElement("div");
  last.className = "desk-fact";
  const lastLabel = text("span", t("windows.ui.lasttakenin"));
  lastLabel.className = "desk-fact-label";
  const lastValue = text("span", fact.last === null ? t("windows.ui.nothingyet") : relativeTaken(fact.last, nowSecs()));
  lastValue.className = "desk-fact-value";
  last.append(lastLabel, lastValue);
  block.append(soFar, last);
  return block;
}

function deskJournalName(dump: HealthDump): string {
  const phase = dump.sync.pairing.phase;
  if (phase === "paired" || phase === "awaiting_confirmation") {
    const mark = dump.sync.pairing.mark;
    if (!mark) return t("windows.ui.markunavailablex5acbd11e");
    return `${mark.words[0].toLowerCase()} \u00B7 ${mark.words[1].toLowerCase()}`;
  }
  return t("windows.ui.yourjournal");
}

function deskJournalChips(dump: HealthDump): { hex: string; rotated: boolean }[] | null {
  const phase = dump.sync.pairing.phase;
  if (phase !== "paired" && phase !== "awaiting_confirmation") return null;
  const mark = dump.sync.pairing.mark;
  if (!displayableMark(mark)) return null;
  return [mark.icon1, mark.icon2].map((icon) => ({ hex: icon.color.hex, rotated: icon.rot === 45 }));
}

function deskByteLabel(bytes: number): string {
  if (bytes <= 0) return t("windows.ui.nothingyet");
  const mb = 1_000_000;
  const kb = 1_000;
  if (bytes < mb) return t("windows.ui.arg0kb", { "arg0": String(Math.max(1, Math.floor(bytes / kb))) });
  return t("windows.ui.arg0mb", { "arg0": String(Math.floor(bytes / mb)) });
}

function deskKept(dump: HealthDump): { label: string; value: string } | null {
  const phase = dump.sync.pairing.phase;
  if (phase === "paired" || phase === "awaiting_confirmation") return null;
  const bytes = latestStorage?.bytes;
  if (typeof bytes !== "number") return null;
  if (localMode(dump) && bytes <= 0) return null;
  return { label: t("windows.ui.keptonthispc"), value: deskByteLabel(bytes) };
}

function deskTitleGlyph(): GlyphName | null {
  if (deskRow !== "home") return null;
  if (
    deskPane === "audio" ||
    deskPane === "screen" ||
    deskPane === "browsers" ||
    deskPane === "obsidian" ||
    deskPane === "screenshots" ||
    deskPane === "folders" ||
    deskPane === "claude_code" ||
    deskPane === "codex" ||
    deskPane === "import" ||
    deskPane === "addMore"
  ) {
    return glyphForTile(deskPane);
  }
  return null;
}

function restartControl(command: "resume" | "retry_desktop_activity" = "resume"): HTMLButtonElement {
  return actionButton(t("windows.ui.restartintake"), ids["tray.menu.restartObserving"], true, () => {
    void invoke(command).then(() => retryHealth());
  });
}

function deskRestart(dump: HealthDump, place: "audio" | "screen" | "technicalDetails"): HTMLElement | null {
  const activityFaulted = sourceFaulted(dump, "desktop_activity") && !dump.pump_degraded;
  const pausedActivityFault =
    dump.app_state === "paused" &&
    dump.setup?.desktop_activity_through_pause === true &&
    activityFaulted;
  const show = canRestartInPane(
    {
      phaseError: dump.app_state === "error",
      pausedActivityFault,
      micFaulted: sourceFaulted(dump, "mic"),
      systemAudioFaulted: sourceFaulted(dump, "system_audio"),
      screenFaulted: sourceFaulted(dump, "screen"),
      activityFaulted,
      storageFault: Boolean(dump.storage),
    },
    place,
  );
  if (!show) return null;
  return restartControl(
    place === "screen" && pausedActivityFault ? "retry_desktop_activity" : "resume",
  );
}

function breath(sentence: string): HTMLElement {
  const node = text("p", sentence);
  node.classList.add("desk-breath");
  return node;
}

function deskReason(sentence: string): HTMLElement {
  const node = text("p", sentence);
  node.classList.add("desk-reason");
  return node;
}

/** A choice made on this page counts already, but isn't saved yet. A screen reader hears
 * it once, from the region that stays: the page is rebuilt often, at times twice in a row. */
function unsavedChoice(source: UnsavedSource): HTMLElement {
  const sentence = t("windows.local.saveretrying");
  if (!unsavedAnnounced.has(source)) announceDeck(sentence);
  unsavedAnnounced.add(source);
  return deskReason(sentence);
}

function forgetSavedChoices(): void {
  const unsaved: Record<UnsavedSource, boolean | undefined> = {
    pause: !!latestHealth?.pause_save_error,
    folders: latestFolders?.choice_unsaved,
    obsidian: obsidianUnsaved,
    screenshots: latestScreenshots?.choice_unsaved,
  };
  let clearedAny = false;
  for (const source of unsavedAnnounced) {
    if (unsaved[source]) continue;
    unsavedAnnounced.delete(source);
    clearedAny = true;
  }
  if (clearedAny && unsavedAnnounced.size === 0) {
    // It isn't true any more, for a reader that comes to it later.
    const region = ensureLiveRegion();
    if (region.textContent === t("windows.local.saveretrying")) region.textContent = "";
  }
}

function deskAction(labelText: string, onClick: () => void, automationId?: string): HTMLButtonElement {
  const button = document.createElement("button");
  button.type = "button";
  button.className = "desk-connect";
  button.textContent = labelText;
  if (automationId) button.dataset.automationId = automationId;
  button.onclick = onClick;
  return button;
}

function deskSwitchRow(
  labelText: string,
  on: boolean,
  sentence: string | null,
  change: (on: boolean) => void,
): HTMLElement {
  const row = document.createElement("div");
  row.className = "desk-switch-row";
  const head = document.createElement("div");
  head.className = "desk-switch-head";
  const control = document.createElement("label");
  control.className = "desk-switch";
  const input = document.createElement("input");
  input.type = "checkbox";
  input.checked = on;
  input.setAttribute("aria-label", labelText);
  input.onchange = () => change(input.checked);
  control.append(input);
  head.append(text("span", labelText), control);
  row.append(head);
  if (sentence) {
    const note = text("p", sentence);
    note.className = "desk-switch-note";
    row.append(note);
  }
  return row;
}

function deskChild(labelText: string, value: string): HTMLElement {
  const row = document.createElement("div");
  row.className = "desk-fact";
  const label = text("span", labelText);
  label.className = "desk-fact-label";
  const mark = text("span", value);
  mark.className = "desk-fact-value";
  row.append(label, mark);
  return row;
}

function audioDiagnosis(dump: HealthDump): string {
  const mic = sourceByKind(dump, "mic");
  const sound = sourceByKind(dump, "system_audio");
  const micOn = dump.setup?.mic === true;
  const soundOn = dump.setup?.system_audio === true;
  if ((micOn && isAccessDenied(mic)) || (soundOn && isAccessDenied(sound))) return ACCESS_DENIED_LINE;
  if (micOn && mic?.status === "faulted") return t("windows.audio.micfaultdetail");
  if (soundOn && sound?.status === "faulted") return t("windows.audio.soundfaultdetail");
  if (micOn && mic?.status === "no_input_device") return NO_MICROPHONE_LINE;
  if (soundOn && sound?.status === "no_input_device") return NO_OUTPUT_LINE;
  return "";
}

function audioTileAttention(dump: HealthDump): string {
  const mic = sourceByKind(dump, "mic");
  const sound = sourceByKind(dump, "system_audio");
  const micOn = dump.setup?.mic === true;
  const soundOn = dump.setup?.system_audio === true;
  if ((micOn && isAccessDenied(mic)) || (soundOn && isAccessDenied(sound))) return ACCESS_DENIED_TILE;
  if (micOn && mic?.status === "faulted") return t("windows.audio.micfaulttile");
  if (soundOn && sound?.status === "faulted") return t("windows.audio.soundfaulttile");
  if (micOn && mic?.status === "no_input_device") return NO_MICROPHONE_TILE;
  if (soundOn && sound?.status === "no_input_device") return NO_OUTPUT_TILE;
  return "";
}

function screenDiagnosis(dump: HealthDump): string {
  const screen = sourceByKind(dump, "screen");
  const activity = sourceByKind(dump, "desktop_activity");
  const screenOn = dump.setup?.screen === true;
  const activityOn = dump.setup?.desktop_activity === true;
  if ((screenOn && isPolicyUnavailable(screen)) || (activityOn && isPolicyUnavailable(activity))) {
    return t("windows.screen.policyfaultdetail");
  }
  if ((screenOn && isAccessDenied(screen)) || (activityOn && isAccessDenied(activity))) {
    return ACCESS_DENIED_LINE;
  }
  if (screenOn && screen?.status === "faulted") return t("windows.screen.faultdetail");
  if (activityOn && activity?.status === "faulted") {
    return dump.pump_degraded
      ? t("windows.screen.activitydegradeddetail")
      : t("windows.screen.activityfaultdetail");
  }
  return "";
}

function screenTileAttention(dump: HealthDump): string {
  const screen = sourceByKind(dump, "screen");
  const activity = sourceByKind(dump, "desktop_activity");
  const screenOn = dump.setup?.screen === true;
  const activityOn = dump.setup?.desktop_activity === true;
  if ((screenOn && isPolicyUnavailable(screen)) || (activityOn && isPolicyUnavailable(activity))) {
    return t("windows.screen.policyfaulttile");
  }
  if ((screenOn && isAccessDenied(screen)) || (activityOn && isAccessDenied(activity))) {
    return ACCESS_DENIED_TILE;
  }
  if (screenOn && screen?.status === "faulted") return t("windows.screen.faulttile");
  if (activityOn && activity?.status === "faulted") return t("windows.screen.activityfaulttile");
  return "";
}

function deskMicChildren(): HTMLElement | null {
  if (!latestMic) return null;
  const ordered = orderedMicDevices(latestMic.config, micDevices);
  if (ordered.length === 0) return null;
  const block = document.createElement("div");
  block.append(deskSection(t("windows.ui.microphones")));
  for (const device of ordered) {
    block.append(deskChild(device.name, device.id === latestMic.active_id ? t("windows.ui.activex96879611") : ""));
  }
  const gain = document.createElement("div");
  gain.className = "desk-switch-row";
  const head = document.createElement("div");
  head.className = "desk-switch-head";
  head.append(text("span", t("windows.ui.inputgain")));
  const levels = document.createElement("div");
  levels.className = "desk-gain";
  levels.setAttribute("role", "group");
  levels.setAttribute("aria-label", t("windows.ui.inputgain"));
  for (const level of MIC_GAIN_LEVELS) {
    const on = latestMic.config.gain === level;
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = t("windows.ui.textcontent5", { "level": String(level) });
    button.className = on ? "desk-connect" : "desk-gain-level";
    button.onclick = () => {
      if (!latestMic) return;
      void applyMic({ ...latestMic.config, gain: level });
    };
    levels.append(button);
  }
  head.append(levels);
  gain.append(head);
  block.append(gain);
  return block;
}

function deskBrowserChildren(status: BrowserStatus): HTMLElement | null {
  if (status.connected.length === 0) return null;
  const block = document.createElement("div");
  block.append(deskSection(t("windows.ui.browsers")));
  const names = [...new Set(status.connected.map((item) => BROWSER_NAMES[item.brand] ?? item.brand))];
  for (const name of names) block.append(deskChild(name, t("windows.ui.connected")));
  return block;
}


function ensureLiveRegion(): HTMLDivElement {
  if (liveRegionEl?.isConnected) return liveRegionEl;
  const existing = document.getElementById("solstone-live-region");
  if (existing instanceof HTMLDivElement) {
    liveRegionEl = existing;
    return existing;
  }
  const region = document.createElement("div");
  region.id = "solstone-live-region";
  region.className = "desk-sr-only";
  region.setAttribute("role", "status");
  region.setAttribute("aria-live", "polite");
  region.setAttribute("aria-atomic", "true");
  region.dataset.automationId = ids["settings.import.liveRegion"];
  document.body.append(region);
  importAnnouncements = {};
  liveRegionEl = region;
  return region;
}

function announceImport(message: string, newResult: boolean): void {
  const region = ensureLiveRegion();
  const trimmed = message.trim();
  if (!trimmed || (!newResult && trimmed === region.textContent)) return;
  region.textContent = trimmed;
}

function isPairedAndConfirmed(dump: HealthDump): boolean {
  return dump.sync.pairing.phase === "paired";
}

function syncChildrenOrder(parent: HTMLElement, desired: readonly HTMLElement[]): void {
  const keep = new Set<Element>(desired);
  for (const child of Array.from(parent.children)) {
    if (!keep.has(child)) child.remove();
  }
  for (let i = 0; i < desired.length; i++) {
    const node = desired[i];
    if (parent.children[i] !== node) {
      parent.insertBefore(node, parent.children[i] ?? null);
    }
  }
}

function importCheckSvg(): SVGSVGElement {
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("viewBox", "0 0 16 16");
  svg.setAttribute("aria-hidden", "true");
  svg.setAttribute("class", "desk-import-check");
  const path = document.createElementNS(ns, "path");
  path.setAttribute("d", "M3.2 8.4 6.5 11.7 12.8 4.8");
  path.setAttribute("fill", "none");
  path.setAttribute("stroke", "currentColor");
  path.setAttribute("stroke-width", "2");
  path.setAttribute("stroke-linecap", "round");
  path.setAttribute("stroke-linejoin", "round");
  svg.append(path);
  return svg;
}

function importArrivedSvg(): SVGSVGElement {
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("viewBox", "0 0 16 16");
  svg.setAttribute("aria-hidden", "true");
  svg.setAttribute("class", "desk-import-arrived");
  const rect = document.createElementNS(ns, "rect");
  rect.setAttribute("x", "3.25");
  rect.setAttribute("y", "3.25");
  rect.setAttribute("width", "9.5");
  rect.setAttribute("height", "9.5");
  rect.setAttribute("rx", "2.5");
  rect.setAttribute("fill", "none");
  rect.setAttribute("stroke", "currentColor");
  rect.setAttribute("stroke-width", "1.75");
  svg.append(rect);
  return svg;
}

function importFailedSvg(): SVGSVGElement {
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("viewBox", "0 0 16 16");
  svg.setAttribute("aria-hidden", "true");
  svg.setAttribute("class", "desk-import-failed");
  const rect = document.createElementNS(ns, "rect");
  rect.setAttribute("x", "4.25");
  rect.setAttribute("y", "4.25");
  rect.setAttribute("width", "7.5");
  rect.setAttribute("height", "7.5");
  rect.setAttribute("rx", "1.4");
  rect.setAttribute("transform", "rotate(45 8 8)");
  rect.setAttribute("fill", "currentColor");
  svg.append(rect);
  return svg;
}

async function refreshImportStatus(): Promise<void> {
  if (label !== "settings") return;
  let next: ImportDocument | null;
  try {
    next = await invoke<ImportDocument | null>("import_status");
  } catch {
    return;
  }
  if (JSON.stringify(next) !== JSON.stringify(latestImport)) {
    latestImport = next;
    countersFor = null;
    requestRerender();
  }
}

function currentDiscoveryPairingKey(dump: HealthDump | null = latestHealth): string | null {
  if (!dump || dump.sync.pairing.phase !== "paired") return null;
  return `${pairedBinding(dump)}|${deskJournalName(dump)}`;
}

function clearDiscoveryTransientNotices(bumpGen = false): void {
  if (bumpGen) {
    discoveryPairingGen += 1;
  }
  importDiscoveryCancelled = false;
  importDiscoveryStoppedFolder = null;
  importDiscoveryError = null;
  lastDiscoverySeenKey = null;
  discoverySeenInFlightKey = null;
  discoveryImportVisibleCycle = false;
}

function applyImportDiscoveryState(next: ImportDiscoveryState | null): void {
  const prevLocked = isDiscoveryStateLockedOrCleared(latestImportDiscovery);
  const nextLocked = isDiscoveryStateLockedOrCleared(next);
  const changed = JSON.stringify(next) !== JSON.stringify(latestImportDiscovery);
  latestImportDiscovery = next;
  if (!next || nextLocked) {
    if (!prevLocked) {
      discoveryPairingGen += 1;
    }
    importDiscoveryCancelled = false;
    importDiscoveryStoppedFolder = null;
    lastDiscoverySeenKey = null;
    discoverySeenInFlightKey = null;
  } else {
    if (prevLocked) {
      discoveryPairingGen += 1;
    }
    if (next.repeat_check) {
      importDiscoveryStoppedFolder = null;
    }
    if (next.one_time?.phase === "checking" || next.repeat_check?.phase === "checking") {
      importDiscoveryCancelled = false;
    }
    if (next.unseen === 0) {
      lastDiscoverySeenKey = null;
    }
  }
  if (changed) {
    requestRerender();
  }
  void maybeMarkDiscoverySeen();
}

function refreshImportDiscoveryStatus(): Promise<void> {
  if (label !== "settings") return Promise.resolve();
  if (discoveryFetchPromise) {
    discoveryFetchPending = true;
    return discoveryFetchPromise;
  }
  const promise = (async () => {
    try {
      do {
        discoveryFetchPending = false;
        const gen = importDiscoveryActionSeq;
        const raw = await invoke<unknown>("import_discovery_state").catch(() => null);
        if (gen !== importDiscoveryActionSeq) {
          discoveryFetchPending = true;
          continue;
        }
        if (raw !== null && raw !== undefined) {
          const parsed = parseImportDiscoveryState(raw);
          if (parsed) {
            applyImportDiscoveryState(parsed);
          }
        }
        void refreshTakeoutPhotosStatus();
      } while (discoveryFetchPending && label === "settings");
    } finally {
      discoveryFetchPromise = null;
    }
  })();
  discoveryFetchPromise = promise;
  return promise;
}

function pollImportDiscoveryStatus(): Promise<void> {
  if (settingsInactive()) {
    return Promise.resolve();
  }
  const active =
    importDiscoveryInFlight > 0 ||
    discoveryEnterInFlight ||
    takeoutPhotosBusy ||
    latestImportDiscovery?.one_time?.phase === "checking" ||
    latestImportDiscovery?.repeat_check?.phase === "checking" ||
    latestTakeoutPhotos?.phase.kind === "scanning" ||
    latestTakeoutPhotos?.phase.kind === "transferring";
  if (!active) {
    return Promise.resolve();
  }
  return refreshImportDiscoveryStatus();
}

function applyTakeoutPhotosState(next: TakeoutPhotosDocument | null): void {
  const changed = JSON.stringify(next) !== JSON.stringify(latestTakeoutPhotos);
  latestTakeoutPhotos = next;
  if (changed) {
    requestRerender();
  }
}

function refreshTakeoutPhotosStatus(): Promise<void> {
  if (label !== "settings") return Promise.resolve();
  if (takeoutPhotosFetchPromise) {
    takeoutPhotosFetchPending = true;
    return takeoutPhotosFetchPromise;
  }
  const promise = (async () => {
    try {
      do {
        takeoutPhotosFetchPending = false;
        const gen = takeoutPhotosActionSeq;
        const raw = await invoke<unknown>("takeout_photos_state").catch(() => null);
        if (gen !== takeoutPhotosActionSeq) {
          takeoutPhotosFetchPending = true;
          continue;
        }
        if (raw !== null && raw !== undefined) {
          applyTakeoutPhotosState(parseTakeoutPhotosDocument(raw));
        }
      } while (takeoutPhotosFetchPending && label === "settings");
    } finally {
      takeoutPhotosFetchPromise = null;
    }
  })();
  takeoutPhotosFetchPromise = promise;
  return promise;
}

async function runTakeoutPhotosAction(action: string, id?: string): Promise<void> {
  if (label !== "settings") return;
  const mySeq = ++takeoutPhotosActionSeq;
  takeoutPhotosBusy = true;
  requestRerender();
  try {
    const payload = id !== undefined && id !== "" ? { action, id } : { action };
    const res = await invoke<unknown>("takeout_photos_action", payload);
    if (mySeq !== takeoutPhotosActionSeq) {
      await refreshTakeoutPhotosStatus();
    } else if (res !== null && res !== undefined) {
      applyTakeoutPhotosState(parseTakeoutPhotosDocument(res));
    } else {
      await refreshTakeoutPhotosStatus();
    }
  } catch {
    await refreshTakeoutPhotosStatus();
  } finally {
    if (mySeq === takeoutPhotosActionSeq) {
      takeoutPhotosBusy = false;
      requestRerender();
    }
  }
}

async function maybeEnterDiscoveryPane(): Promise<void> {
  const prePairingKey = currentDiscoveryPairingKey();
  const visibleOnImport =
    !settingsInactive() &&
    deskRow === "home" &&
    deskPane === "import" &&
    prePairingKey !== null &&
    latestImportDiscovery !== null &&
    latestImportDiscovery.locked !== true;
  if (!visibleOnImport) {
    discoveryImportVisibleCycle = false;
    return;
  }
  if (discoveryImportVisibleCycle || discoveryEnterInFlight) return;
  discoveryImportVisibleCycle = true;
  discoveryEnterInFlight = true;
  const gen = importDiscoveryActionSeq;
  const prePairingGen = discoveryPairingGen;
  try {
    const res = await invoke<unknown>("import_discovery_action", { action: "enter" });
    if (discoveryPairingGen !== prePairingGen || currentDiscoveryPairingKey() !== prePairingKey) {
      return;
    }
    if (gen !== importDiscoveryActionSeq) {
      await refreshImportDiscoveryStatus();
    } else {
      const parsed = parseImportDiscoveryState(res);
      if (parsed) {
        applyImportDiscoveryState(parsed);
      } else {
        await refreshImportDiscoveryStatus();
      }
    }
  } catch {
    if (discoveryPairingGen === prePairingGen) {
      discoveryImportVisibleCycle = false;
    }
  } finally {
    discoveryEnterInFlight = false;
  }
}

async function maybeMarkDiscoverySeen(): Promise<void> {
  const prePairingKey = currentDiscoveryPairingKey();
  if (settingsInactive()) return;
  if (deskRow !== "home" || deskPane !== "import") return;
  if (prePairingKey === null || isDiscoveryStateLockedOrCleared(latestImportDiscovery)) return;
  const repeatCheckId = discoverySeenCheckId(latestImportDiscovery);
  const seenDedupKey = discoverySeenKey(latestImportDiscovery);
  if (!repeatCheckId || !seenDedupKey || seenDedupKey === lastDiscoverySeenKey || seenDedupKey === discoverySeenInFlightKey) return;
  discoverySeenInFlightKey = seenDedupKey;
  const gen = importDiscoveryActionSeq;
  const prePairingGen = discoveryPairingGen;
  try {
    const res = await invoke<unknown>("import_discovery_action", { action: "seen", id: repeatCheckId });
    if (discoveryPairingGen !== prePairingGen || currentDiscoveryPairingKey() !== prePairingKey) {
      return;
    }
    const parsed = parseImportDiscoveryState(res);
    if (parsed && parsed.locked !== true) {
      if (parsed.unseen === 0 || discoverySeenKey(parsed) !== seenDedupKey) {
        lastDiscoverySeenKey = seenDedupKey;
      }
    }
    if (gen !== importDiscoveryActionSeq) {
      await refreshImportDiscoveryStatus();
    } else if (parsed) {
      applyImportDiscoveryState(parsed);
    } else {
      await refreshImportDiscoveryStatus();
    }
  } catch {
    // Seen acknowledgement is best-effort; retry on next focus or state change.
  } finally {
    if (discoverySeenInFlightKey === seenDedupKey) {
      discoverySeenInFlightKey = null;
    }
  }
}

function syncImportDiscoveryVisibility(): void {
  if (label !== "settings") return;
  if (deskRow === "home" && deskPane === "import") {
    if (!windowHiddenOrMinimized()) {
      void maybeEnterDiscoveryPane();
      void maybeMarkDiscoverySeen();
    } else {
      discoveryImportVisibleCycle = false;
    }
  } else {
    discoveryImportVisibleCycle = false;
  }
}

async function runDiscoveryAction(action: DiscoveryActionName, id?: string): Promise<void> {
  if (label !== "settings") return;
  const isCancel = action === "cancel";
  if (isCancel) {
    if (importDiscoveryCancelling) return;
  } else if (importDiscoveryBusy) {
    return;
  }
  const prevRepeatFolder = latestImportDiscovery?.repeat_check
    ? folderDisplayName(latestImportDiscovery.repeat_check.location) || latestImportDiscovery.repeat_check.location
    : null;
  const effectiveId =
    action === "stop" ? (id && id.length > 0 ? id : latestImportDiscovery?.repeat_check?.id) : id;
  const prePairingKey = currentDiscoveryPairingKey();
  const prePairingGen = discoveryPairingGen;
  const mySeq = ++importDiscoveryActionSeq;
  if (isCancel) {
    importDiscoveryCancelling = true;
  } else {
    importDiscoveryInFlight += 1;
    importDiscoveryBusy = importDiscoveryInFlight > 0;
  }
  importDiscoveryError = null;
  if (
    action === "check_downloads" ||
    action === "check_folder" ||
    action === "check_now" ||
    action === "retry" ||
    action === "close"
  ) {
    importDiscoveryCancelled = false;
    importDiscoveryStoppedFolder = null;
  }
  requestRerender();
  try {
    const payload = effectiveId !== undefined ? { action, id: effectiveId } : { action };
    const res = await invoke<unknown>("import_discovery_action", payload);
    if (mySeq !== importDiscoveryActionSeq) {
      await refreshImportDiscoveryStatus();
    } else {
      const livePairingKey = currentDiscoveryPairingKey();
      const sameGenerationAndPairing =
        discoveryPairingGen === prePairingGen && prePairingKey !== null && livePairingKey === prePairingKey;
      if (!sameGenerationAndPairing) {
        clearDiscoveryTransientNotices();
        return;
      }
      const parsed = parseImportDiscoveryState(res);
      if (parsed) {
        applyImportDiscoveryState(parsed);
      } else {
        await refreshImportDiscoveryStatus();
      }
      if (isDiscoveryStateLockedOrCleared(latestImportDiscovery)) {
        clearDiscoveryTransientNotices();
      } else {
        if (isCancel) {
          const stillChecking =
            latestImportDiscovery?.one_time?.phase === "checking" ||
            latestImportDiscovery?.repeat_check?.phase === "checking";
          if (!latestImportDiscovery?.issue && !stillChecking) {
            importDiscoveryCancelled = true;
          }
        }
        if (
          action === "stop" &&
          prevRepeatFolder &&
          confirmDiscoveryStopCompleted(latestImportDiscovery, {
            pairedConfirmed: livePairingKey !== null,
            samePairing: true,
          })
        ) {
          importDiscoveryCancelled = false;
          importDiscoveryStoppedFolder = prevRepeatFolder;
        }
      }
      if (action === "confirm") {
        void refreshImportStatus();
      }
      if (action === "prepare_photos") {
        void refreshTakeoutPhotosStatus();
      }
    }
  } catch {
    if (mySeq === importDiscoveryActionSeq && discoveryPairingGen === prePairingGen) {
      importDiscoveryError = t("windows.ui.thisstepcouldntfinishtryagain");
    }
  } finally {
    if (isCancel) {
      importDiscoveryCancelling = false;
    } else {
      importDiscoveryInFlight = Math.max(0, importDiscoveryInFlight - 1);
      importDiscoveryBusy = importDiscoveryInFlight > 0;
    }
    requestRerender();
  }
}

async function importAction(command: string, args?: Record<string, unknown>): Promise<void> {
  importActionError = null;
  importAnnouncements.error = undefined;
  try { await invoke(command, args); } catch { importActionError = t("windows.ui.thisstepcouldntfinishtryagain"); }
  await refreshImportStatus();
  requestRerender();
}

async function askRemoveImport(row: ImportRow, trigger?: HTMLElement | null): Promise<void> {
  const prompt = await invoke<{
    name: string;
    may_have_reached: boolean;
    missing_copy: boolean;
    ready_to_review?: boolean;
  } | null>("import_prepare_remove", { id: row.id }).catch(() => null);
  if (!prompt) { await refreshImportStatus(); return; }
  const dialog = document.createElement("dialog");
  dialog.className = "desk-import-confirm";
  const shell = document.querySelector(".desk-shell");
  if (shell) {
    const tokens = getComputedStyle(shell);
    for (const name of ["--desk-ink", "--desk-card", "--desk-hairline"]) dialog.style.setProperty(name, tokens.getPropertyValue(name));
  }
  const title = text("h2", t("windows.ui.removearg0", { "arg0": String(prompt.name) }));
  title.id = "import-remove-title";
  dialog.setAttribute("aria-labelledby", title.id);
  const readyToReview = prompt.ready_to_review === true || row.state === "ready_to_review" || row.state === "review_expired";
  const reason = text(
    "p",
    prompt.missing_copy
      ? t("windows.ui.thecopyisalreadygonesothisonlyclearsitfromhere")
      : readyToReview
        ? t("windows.import.removereadybody")
        : prompt.may_have_reached
          ? t("windows.ui.thisremovesthecopyonthisdeviceyourjournalmaystil")
          : t("windows.ui.thisremovesthecopyonthisdevicesoitwontreachyourj"),
  );
  const closeDialog = (): void => {
    if (typeof dialog.close === "function") {
      try {
        dialog.close();
        return;
      } catch {
        // Fallback for non-modal / jsdom dialogs.
      }
    }
    dialog.removeAttribute("open");
    dialog.dispatchEvent(new Event("close"));
  };
  let removed = false;
  const actions = document.createElement("div");
  actions.className = "desk-actions";
  const cancel = deskAction(t("windows.desktop.shared.setup.cancel"), () => closeDialog());
  const remove = deskAction(t("windows.ui.removex7e5608ab"), () => {
    void invoke("import_remove", { id: row.id }).then(() => {
      removed = true;
      closeDialog();
      void refreshImportStatus();
    }).catch(() => {
      reason.textContent = t("windows.ui.couldntremovethistryagain");
    });
  });
  actions.append(cancel, remove);
  dialog.append(title, reason, actions);
  dialog.addEventListener("close", () => {
    if (!removed) {
      void invoke("import_cancel_remove", { id: row.id }).catch(() => undefined);
    }
    dialog.remove();
    if (trigger?.isConnected) {
      trigger.focus();
    } else {
      root
        .querySelector<HTMLElement>(`[data-automation-id="${ids["settings.import.choose"]}"]`)
        ?.focus();
    }
  }, { once: true });
  document.body.append(dialog);
  if (typeof dialog.showModal === "function") {
    dialog.showModal();
  } else {
    dialog.setAttribute("open", "");
  }
  cancel.focus();
}

type ImportRowActionKind = "review" | "sendAgain" | "retry" | "cancel" | "remove";

interface ImportRowNodeState {
  li: HTMLLIElement;
  head: HTMLDivElement;
  nameEl: HTMLElement;
  badgeEl: HTMLSpanElement;
  progressTrack: HTMLDivElement;
  progressBar: HTMLDivElement;
  detailEl: HTMLParagraphElement;
  actionsEl: HTMLDivElement;
  buttons: Partial<Record<ImportRowActionKind, HTMLButtonElement>>;
  row: ImportRow;
}

interface StagedReviewNodeState {
  li: HTMLLIElement;
  nameEl: HTMLElement;
  detailEl: HTMLParagraphElement;
  reviewBtn: HTMLButtonElement;
  review: StagedReviewSummary;
}

interface ImportPageNodes {
  introEl: HTMLElement;
  actionsEl: HTMLDivElement;
  chooseBtn: HTMLButtonElement;
  moreBtn: HTMLButtonElement;
  helperEl: HTMLParagraphElement;
  bannersEl: HTMLDivElement;
  reviewSection: HTMLElement;
  reviewList: HTMLUListElement;
  deviceSection: HTMLElement;
  deviceHoldEl: HTMLParagraphElement;
  deviceJournalBtn: HTMLButtonElement;
  deviceList: HTMLUListElement;
  takeoutPhotosSlot: HTMLDivElement;
  takeoutPhotosIdleSlot: HTMLDivElement;
  takeoutPhotosCtrl: TakeoutPhotosSlotController;
  discoverySection: HTMLElement;
  recentSection: HTMLElement;
  recentList: HTMLUListElement;
  recentEmptyEl: HTMLParagraphElement;
  allHistoryBtn: HTMLButtonElement;
  factsSlot: HTMLDivElement;
  rowNodes: Map<string, ImportRowNodeState>;
  stagedRowNodes: Map<string, StagedReviewNodeState>;
}

const importPageState = new WeakMap<HTMLDivElement, ImportPageNodes>();

function deriveImportHoldReason(dump: HealthDump, doc: ImportDocument | null): string | null {
  if (!doc) return null;
  if (doc.hold_reason) return doc.hold_reason;
  const hasPending = doc.rows.some(
    (r) => r.state === "waiting" || r.state === "sending" || r.state === "paused",
  );
  if (!hasPending) return null;
  const phase = dump.sync.pairing.phase;
  if (phase === "not_paired" || phase === "pairing") {
    return t("windows.ui.importswaitonthisdeviceuntilyouconnectajournal");
  }
  if (phase === "awaiting_confirmation") {
    return t("windows.ui.importswaituntilyouconfirmyourjournalsmark");
  }
  if (phase === "failed") {
    return t("windows.ui.yourjournalstoppedacceptingthisdeviceimportswait");
  }
  if (dump.sync.journal_link === "offline") {
    return t("windows.import.holdoffline");
  }
  return null;
}

function getOrCreateImportRowButton(
  state: ImportRowNodeState,
  kind: ImportRowActionKind,
  labelText: string,
  ariaLabel: string,
  className: string,
  onClick: () => void,
): HTMLButtonElement {
  let btn = state.buttons[kind];
  if (!btn) {
    btn = document.createElement("button");
    btn.type = "button";
    btn.dataset.action = kind;
    btn.dataset.automationId = `settings.import.row.${state.row.id}.${kind}`;
    state.buttons[kind] = btn;
  }
  if (btn.className !== className) btn.className = className;
  if (btn.textContent !== labelText) btn.textContent = labelText;
  if (btn.getAttribute("aria-label") !== ariaLabel) btn.setAttribute("aria-label", ariaLabel);
  btn.onclick = onClick;
  return btn;
}

function reconcileImportRowItem(
  nodes: ImportPageNodes,
  row: ImportRow,
  pairedConfirmed: boolean,
): HTMLLIElement {
  let item = nodes.rowNodes.get(row.id);
  if (!item) {
    const li = document.createElement("li");
    li.className = "desk-import-item";
    li.dataset.importId = row.id;
    const head = document.createElement("div");
    head.className = "desk-import-item-head";
    const nameEl = document.createElement("strong");
    nameEl.className = "desk-import-name";
    const badgeEl = document.createElement("span");
    badgeEl.className = "desk-import-badge";
    head.append(nameEl, badgeEl);
    const progressTrack = document.createElement("div");
    progressTrack.className = "desk-import-progress";
    progressTrack.setAttribute("role", "progressbar");
    progressTrack.setAttribute("aria-valuemin", "0");
    progressTrack.setAttribute("aria-valuemax", "100");
    const progressBar = document.createElement("div");
    progressBar.className = "desk-import-progress-bar";
    progressTrack.append(progressBar);
    const detailEl = document.createElement("p");
    detailEl.className = "desk-import-detail";
    const actionsEl = document.createElement("div");
    actionsEl.className = "desk-actions";
    li.append(head, detailEl);
    item = { li, head, nameEl, badgeEl, progressTrack, progressBar, detailEl, actionsEl, buttons: {}, row };
    nodes.rowNodes.set(row.id, item);
  }
  item.row = row;

  if (item.nameEl.textContent !== row.name) item.nameEl.textContent = row.name;

  const badgeKey =
    row.state === "ready_to_review"
      ? "ready to review"
      : row.state === "review_expired"
        ? "expired"
        : row.state === "refused"
          ? "needs attention"
          : row.state;
  const badgeLabel = stateWord(badgeKey);
  if (item.badgeEl.dataset.state !== badgeKey) item.badgeEl.dataset.state = badgeKey;
  if (item.badgeEl.textContent !== badgeLabel) item.badgeEl.textContent = badgeLabel;

  const hasResumableProgress =
    (row.state === "sending" || row.state === "paused") &&
    Boolean(row.resumable) &&
    typeof row.bytes_total === "number" &&
    Number.isFinite(row.bytes_total) &&
    row.bytes_total > 0;
  const totalBytes = hasResumableProgress ? (row.bytes_total as number) : 0;
  const sentBytes = hasResumableProgress
    ? Math.min(totalBytes, Math.max(0, Number(row.bytes_sent ?? 0)))
    : 0;
  const percent = hasResumableProgress
    ? row.phase === "checking"
      ? 100
      : Math.min(100, Math.floor((sentBytes / totalBytes) * 100))
    : 0;

  if (hasResumableProgress) {
    const isPausedBar = row.state === "paused" || row.phase === "paused";
    item.progressTrack.classList.toggle("is-paused", isPausedBar);
    const pctStr = String(percent);
    if (item.progressTrack.getAttribute("aria-valuenow") !== pctStr) {
      item.progressTrack.setAttribute("aria-valuenow", pctStr);
    }
    const widthVal = `${percent}%`;
    if (item.progressBar.style.width !== widthVal) {
      item.progressBar.style.width = widthVal;
    }
  }

  let detailText: string;
  if (row.state === "ready_to_review") {
    detailText =
      row.reason ??
      (row.review_kind === "body_confirmation_required"
        ? t("windows.import.reviewdetailbody")
        : t("windows.import.reviewdetail"));
  } else if (row.state === "review_expired") {
    detailText = row.reason ?? t("windows.import.reviewexpired");
  } else if (row.state === "refused") {
    detailText = row.reason ?? t("windows.ui.yourjournalcouldntacceptthis");
  } else if (row.state === "sending") {
    if (hasResumableProgress) {
      detailText =
        row.phase === "checking"
          ? t("windows.import.rowchecking")
          : t("windows.import.rowprogress", {
              sent: formatTransferSize(sentBytes),
              total: formatTransferSize(totalBytes),
              percent: String(percent),
            });
    } else {
      detailText = t("windows.import.rowsending");
    }
  } else if (row.state === "paused") {
    detailText = hasResumableProgress
      ? t("windows.import.rowpaused", {
          sent: formatTransferSize(sentBytes),
          total: formatTransferSize(totalBytes),
        })
      : t("windows.ui.waitingtogotoyourjournal");
  } else {
    detailText = t("windows.ui.waitingtogotoyourjournal");
  }
  if (row.state === "waiting") {
    const when = row.added && row.added > 0 ? new Date(row.added * 1000) : null;
    const details = [
      t("windows.ui.import"),
      when && Number.isFinite(when.getTime()) ? formatDeviceNoticeTime(when.toISOString()) : "",
      row.size != null ? formatTransferSize(row.size) : "",
    ].filter(Boolean);
    if (details.length > 1) detailText = details.join(" · ");
  }
  if (item.detailEl.textContent !== detailText) item.detailEl.textContent = detailText;

  const desiredButtons: HTMLButtonElement[] = [];
  if (row.state === "ready_to_review") {
    const canOpen = pairedConfirmed && isValidImportId(row.import_id);
    const reviewBtn = getOrCreateImportRowButton(
      item,
      "review",
      t("windows.import.reviewaction"),
      t("windows.import.reviewactiona11y", { name: row.name }),
      "desk-connect desk-import-primary",
      () => {
        const importId = item!.row.import_id;
        if (isValidImportId(importId)) {
          void importAction("import_open_journal_item", { id: importId });
        }
      },
    );
    reviewBtn.disabled = !canOpen;
    desiredButtons.push(reviewBtn);
    const removeBtn = getOrCreateImportRowButton(
      item,
      "remove",
      t("windows.ui.removex7e5608ab"),
      t("windows.ui.remove", { value: row.name }),
      "desk-connect desk-import-secondary",
      () => {
        void askRemoveImport(item!.row, item!.buttons.remove);
      },
    );
    desiredButtons.push(removeBtn);
  } else if (row.state === "review_expired") {
    const sendAgainBtn = getOrCreateImportRowButton(
      item,
      "sendAgain",
      t("windows.import.sendagainaction"),
      t("windows.import.sendagainactiona11y", { name: row.name }),
      "desk-connect desk-import-primary",
      () => {
        void importAction("import_send_again", { id: item!.row.id });
      },
    );
    sendAgainBtn.disabled = false;
    desiredButtons.push(sendAgainBtn);
    const removeBtn = getOrCreateImportRowButton(
      item,
      "remove",
      t("windows.ui.removex7e5608ab"),
      t("windows.ui.remove", { value: row.name }),
      "desk-connect desk-import-secondary",
      () => {
        void askRemoveImport(item!.row, item!.buttons.remove);
      },
    );
    desiredButtons.push(removeBtn);
  } else if (row.state === "sending") {
    if (row.can_cancel) {
      const cancelBtn = getOrCreateImportRowButton(
        item,
        "cancel",
        t("windows.import.cancelaction"),
        t("windows.import.cancelactiona11y", { name: row.name }),
        "desk-connect desk-import-secondary",
        () => {
          void importAction("import_cancel", { id: item!.row.id });
        },
      );
      cancelBtn.disabled = false;
      desiredButtons.push(cancelBtn);
    }
  } else if (row.state === "paused") {
    const cancelBtn = getOrCreateImportRowButton(
      item,
      "cancel",
      t("windows.import.cancelaction"),
      t("windows.import.cancelactiona11y", { name: row.name }),
      "desk-connect desk-import-secondary",
      () => {
        void importAction("import_cancel", { id: item!.row.id });
      },
    );
    cancelBtn.disabled = false;
    desiredButtons.push(cancelBtn);
  } else {
    if (row.state === "refused" && row.retryable) {
      const retryBtn = getOrCreateImportRowButton(
        item,
        "retry",
        t("windows.ui.trynow"),
        t("windows.ui.trynowarg0", { arg0: row.name }),
        "desk-connect",
        () => {
          void importAction("import_retry", { id: item!.row.id });
        },
      );
      retryBtn.disabled = false;
      desiredButtons.push(retryBtn);
    }
    const removeBtn = getOrCreateImportRowButton(
      item,
      "remove",
      t("windows.ui.removex7e5608ab"),
      t("windows.ui.remove", { value: row.name }),
      "desk-connect desk-import-secondary",
      () => {
        void askRemoveImport(item!.row, item!.buttons.remove);
      },
    );
    desiredButtons.push(removeBtn);
  }

  const desiredRowChildren: HTMLElement[] = [item.head];
  if (hasResumableProgress) desiredRowChildren.push(item.progressTrack);
  desiredRowChildren.push(item.detailEl);
  if (desiredButtons.length > 0) {
    syncChildrenOrder(item.actionsEl, desiredButtons);
    desiredRowChildren.push(item.actionsEl);
  }
  syncChildrenOrder(item.li, desiredRowChildren);

  return item.li;
}

function createImportPageNodes(): { body: HTMLDivElement; nodes: ImportPageNodes } {
  const body = document.createElement("div");
  body.className = "desk-import-page";

  const introEl = breath(t("windows.import.intro"));
  const actionsEl = document.createElement("div");
  actionsEl.className = "desk-actions";
  const chooseBtn = deskAction(
    t("windows.ui.choosefiles"),
    () => {
      void importAction("import_choose_files");
    },
    ids["settings.import.choose"],
  );
  const moreBtn = deskAction(
    t("windows.ui.moreimports"),
    () => {
      void importAction("import_open_journal_page");
    },
    ids["settings.import.more"],
  );
  const helperEl = document.createElement("p");
  helperEl.className = "desk-import-helper";
  helperEl.textContent = t("windows.import.morehelper");

  const bannersEl = document.createElement("div");
  bannersEl.className = "desk-import-banners";

  const reviewSection = document.createElement("section");
  reviewSection.className = "desk-import-card desk-import-card-review";
  reviewSection.dataset.automationId = ids["settings.import.reviewSection"];
  const reviewHeading = deskSection(t("windows.import.sectionreview"));
  reviewHeading.classList.add("desk-import-card-heading");
  const reviewList = document.createElement("ul");
  reviewList.className = "desk-import-list";
  reviewSection.append(reviewHeading, reviewList);

  const deviceSection = document.createElement("section");
  deviceSection.className = "desk-import-card desk-import-card-device";
  deviceSection.dataset.automationId = ids["settings.import.deviceSection"];
  const deviceHeading = deskSection(t("windows.ui.onthisdevice"));
  deviceHeading.classList.add("desk-import-card-heading");
  const deviceHoldEl = document.createElement("p");
  deviceHoldEl.className = "desk-import-hold";
  const deviceJournalBtn = deskAction(t("windows.ui.connectajournal"), () => {
    deskRow = "journal";
    deskShelfOpen = false;
    rerender();
  });
  const deviceList = document.createElement("ul");
  deviceList.className = "desk-import-list";
  deviceSection.append(deviceHeading, deviceList);

  const takeoutPhotosSlot = document.createElement("div");
  takeoutPhotosSlot.className = "desk-import-takeout-photos-slot";
  takeoutPhotosSlot.dataset.takeoutPhotosSlot = "active-run";

  const takeoutPhotosIdleSlot = document.createElement("div");
  takeoutPhotosIdleSlot.className = "desk-import-takeout-photos-idle-slot";
  takeoutPhotosIdleSlot.dataset.takeoutPhotosSlot = "idle-card";

  const takeoutPhotosCtrl = createTakeoutPhotosSlotController({
    document,
    translate: (id, vars) => t(id, vars ?? {}),
    formatCount: (n) => number(n),
    onAction: (action, id) => runTakeoutPhotosAction(action, id),
    onOpenImport: (importId) => {
      void importAction("import_open_journal_item", { id: importId });
    },
  });
  takeoutPhotosSlot.append(takeoutPhotosCtrl.activeRunRoot);
  takeoutPhotosIdleSlot.append(takeoutPhotosCtrl.idleCardRoot);

  const discoverySection = createDiscoverySection();

  const recentSection = document.createElement("section");
  recentSection.className = "desk-import-card desk-import-card-recent";
  recentSection.dataset.automationId = ids["settings.import.recentSection"];
  const recentHeading = deskSection(t("windows.ui.recent"));
  recentHeading.classList.add("desk-import-card-heading");
  const recentList = document.createElement("ul");
  recentList.className = "desk-import-list desk-import-recent-list";
  const recentEmptyEl = document.createElement("p");
  recentEmptyEl.className = "desk-import-empty";
  const allHistoryBtn = document.createElement("button");
  allHistoryBtn.type = "button";
  allHistoryBtn.className = "desk-import-history-link";
  allHistoryBtn.dataset.automationId = ids["settings.import.allHistory"];
  allHistoryBtn.append(
    text("span", t("windows.import.allhistory")),
    (() => {
      const chev = text("span", "\u203A");
      chev.className = "desk-chevron";
      chev.setAttribute("aria-hidden", "true");
      return chev;
    })(),
  );
  allHistoryBtn.onclick = () => {
    void importAction("import_open_journal_page");
  };
  recentSection.append(recentHeading);

  const factsSlot = document.createElement("div");

  const nodes: ImportPageNodes = {
    introEl,
    actionsEl,
    chooseBtn,
    moreBtn,
    helperEl,
    bannersEl,
    reviewSection,
    reviewList,
    deviceSection,
    deviceHoldEl,
    deviceJournalBtn,
    deviceList,
    takeoutPhotosSlot,
    takeoutPhotosIdleSlot,
    takeoutPhotosCtrl,
    discoverySection,
    recentSection,
    recentList,
    recentEmptyEl,
    allHistoryBtn,
    factsSlot,
    rowNodes: new Map(),
    stagedRowNodes: new Map(),
  };
  importPageState.set(body, nodes);
  return { body, nodes };
}

function stagedReviewDetailText(review: StagedReviewSummary): string {
  const thoughts = typeof review.thoughts === "number" && review.thoughts > 0 ? review.thoughts : null;
  const days = typeof review.days === "number" && review.days > 0 ? review.days : null;
  if (thoughts !== null && days !== null) {
    return t("windows.import.stagedthoughtsdays", {
      thoughts,
      thoughtsDisplay: number(thoughts, { useGrouping: false }),
      days,
      daysDisplay: number(days, { useGrouping: false }),
    });
  }
  if (thoughts !== null) {
    return t("windows.import.stagedthoughts", {
      count: thoughts,
      display: number(thoughts, { useGrouping: false }),
    });
  }
  if (days !== null) {
    return t("windows.import.stageddays", {
      count: days,
      display: number(days, { useGrouping: false }),
    });
  }
  return t("windows.import.stagedfile", { file: review.file_name || review.display_name });
}

function reconcileStagedReviewItem(
  nodes: ImportPageNodes,
  review: StagedReviewSummary,
  pairedConfirmed: boolean,
): HTMLLIElement {
  let item = nodes.stagedRowNodes.get(review.id);
  const title = review.display_name || review.file_name;
  if (!item) {
    const li = document.createElement("li");
    li.className = "desk-import-item";
    li.dataset.stagedReviewId = review.id;
    const head = document.createElement("div");
    head.className = "desk-import-item-head";
    const nameEl = document.createElement("strong");
    nameEl.className = "desk-import-name";
    const badgeEl = document.createElement("span");
    badgeEl.className = "desk-import-badge";
    badgeEl.dataset.state = "ready to review";
    badgeEl.textContent = stateWord("ready to review");
    head.append(nameEl, badgeEl);
    const detailEl = document.createElement("p");
    detailEl.className = "desk-import-detail";
    const actionsEl = document.createElement("div");
    actionsEl.className = "desk-actions";
    const reviewBtn = document.createElement("button");
    reviewBtn.type = "button";
    reviewBtn.className = "desk-connect desk-import-primary";
    reviewBtn.dataset.action = "review";
    reviewBtn.dataset.stagedReviewJump = review.id;
    reviewBtn.textContent = t("windows.import.reviewaction");
    actionsEl.append(reviewBtn);
    li.append(head, detailEl, actionsEl);
    item = { li, nameEl, detailEl, reviewBtn, review };
    nodes.stagedRowNodes.set(review.id, item);
  }
  item.review = review;
  if (item.nameEl.textContent !== title) item.nameEl.textContent = title;
  const detailText = stagedReviewDetailText(review);
  if (item.detailEl.textContent !== detailText) item.detailEl.textContent = detailText;
  const a11y = t("windows.import.reviewactiona11y", { name: title });
  if (item.reviewBtn.getAttribute("aria-label") !== a11y) {
    item.reviewBtn.setAttribute("aria-label", a11y);
  }
  const canOpen = pairedConfirmed && isValidImportId(review.id);
  item.reviewBtn.disabled = !canOpen;
  item.reviewBtn.onclick = () => {
    const id = item!.review.id;
    if (isValidImportId(id)) {
      void importAction("open_journal_path", { path: `/app/import/${id}` });
    }
  };
  return item.li;
}

function patchImportPage(body: HTMLDivElement, dump: HealthDump): void {
  const nodes = importPageState.get(body);
  if (!nodes) return;
  ensureLiveRegion();

  const pairedConfirmed = isPairedAndConfirmed(dump);
  nodes.chooseBtn.disabled = latestImport?.available === false;

  const desiredActions: HTMLElement[] = [nodes.chooseBtn];
  if (pairedConfirmed) desiredActions.push(nodes.moreBtn);
  syncChildrenOrder(nodes.actionsEl, desiredActions);

  // Banners (intake progress, error, interrupted intake)
  let announcement = "";
  let intakeLine: string | undefined;
  const bannerChildren: HTMLElement[] = [];
  const intake = latestImport?.intake;
  if (intake) {
    const line = intake.copying
      ? t("windows.ui.savingonthisdevicearg0ofarg1", {
          arg0: String(Math.min(intake.done + 1, intake.total)),
          arg1: String(intake.total),
        })
      : intake.accepted === 0
        ? t("windows.ui.nothingwassavedonthisdevice")
        : t("windows.ui.savedonthisdevicearg0", { arg0: String(intake.accepted) });
    intakeLine = line;
    if (line !== importAnnouncements.intake) announcement = line;
    bannerChildren.push(deskReason(line));
    for (const refused of intake.refused) {
      bannerChildren.push(
        deskReason(t("windows.ui.text6", { status: String(refused.name), reason: String(refused.reason) })),
      );
    }
  }
  if (importActionError) {
    bannerChildren.push(deskReason(importActionError));
  }
  if (latestImport && !latestImport.available) {
    const reopenBtn = deskAction(t("windows.desktop.shared.copy.tryagain"), () => {
      importReopenBusy = true;
      requestRerender();
      void invoke<ImportDocument | null>("import_reopen_store")
        .then((doc) => {
          if (doc) latestImport = doc;
        })
        .catch(() => undefined)
        .finally(() => {
          importReopenBusy = false;
          requestRerender();
        });
    });
    reopenBtn.disabled = importReopenBusy;
    bannerChildren.push(deskReason(latestImport.recent), reopenBtn);
  }
  if (latestImport?.interrupted) {
    bannerChildren.push(
      deskReason(t("windows.ui.somethingyouwereaddingdidntfinishsavingadditagai")),
      deskAction(t("windows.import.discovery.actiondismiss"), () => {
        void importAction("import_dismiss_interrupted");
      }),
    );
  }
  const showJournalChoices = localMode(dump) && !latestImport?.held_for_auth;
  if (showJournalChoices) {
    bannerChildren.push(journalChoices(openConnect));
  }
  nodes.bannersEl.replaceChildren(...bannerChildren);

  const sortedRows = latestImport ? sortImportRows(latestImport.rows) : [];
  const reviewRows = sortedRows.filter(
    (r) => r.state === "ready_to_review" || r.state === "review_expired",
  );
  const deviceRows = sortedRows.filter(
    (r) =>
      r.state === "refused" ||
      r.state === "sending" ||
      r.state === "paused" ||
      r.state === "waiting",
  );

  // Prune cached row states no longer present in the document.
  const activeIds = new Set(sortedRows.map((r) => r.id));
  for (const id of Array.from(nodes.rowNodes.keys())) {
    if (!activeIds.has(id)) nodes.rowNodes.delete(id);
  }

  const extraStagedReviews = visibleCatalogStagedReviews(dump);
  const activeStagedIds = new Set(extraStagedReviews.map((r) => r.id));
  for (const id of Array.from(nodes.stagedRowNodes.keys())) {
    if (!activeStagedIds.has(id)) nodes.stagedRowNodes.delete(id);
  }

  // Waiting for your review (local rows + live journal staged reviews)
  const hasAnyReview = reviewRows.length > 0 || extraStagedReviews.length > 0;
  if (hasAnyReview) {
    const items: HTMLLIElement[] = [
      ...reviewRows.map((row) => reconcileImportRowItem(nodes, row, pairedConfirmed)),
      ...extraStagedReviews.map((review) => reconcileStagedReviewItem(nodes, review, pairedConfirmed)),
    ];
    syncChildrenOrder(nodes.reviewList, items);
  } else {
    nodes.reviewList.replaceChildren();
  }

  // On this device
  const holdReason = deriveImportHoldReason(dump, latestImport);
  if (deviceRows.length > 0) {
    const deviceHeading = nodes.deviceSection.querySelector<HTMLElement>(".desk-import-card-heading")!;
    const desiredDeviceChildren: HTMLElement[] = [deviceHeading];
    if (holdReason) {
      if (nodes.deviceHoldEl.textContent !== holdReason) nodes.deviceHoldEl.textContent = holdReason;
      desiredDeviceChildren.push(nodes.deviceHoldEl);
      const needsPairAgain = Boolean(
        latestImport?.held_for_auth || dump.sync.pairing.phase === "failed",
      );
      const needsConnectJournal =
        !needsPairAgain &&
        (dump.sync.pairing.phase === "not_paired" || dump.sync.pairing.phase === "pairing");
      if (!showJournalChoices && (needsPairAgain || needsConnectJournal)) {
        const labelText = t(needsPairAgain ? "windows.ui.pairagain" : "windows.ui.connectajournal");
        if (nodes.deviceJournalBtn.textContent !== labelText) {
          nodes.deviceJournalBtn.textContent = labelText;
        }
        desiredDeviceChildren.push(nodes.deviceJournalBtn);
      }
    }
    desiredDeviceChildren.push(nodes.deviceList);
    syncChildrenOrder(nodes.deviceSection, desiredDeviceChildren);
    const items = deviceRows.map((row) => reconcileImportRowItem(nodes, row, pairedConfirmed));
    syncChildrenOrder(nodes.deviceList, items);
  } else {
    nodes.deviceList.replaceChildren();
  }

  // Recent (last 24h receipts, up to 5)
  const receipts = pairedConfirmed && latestImport?.available ? latestImport.recent_receipts?.slice(0, 5) : undefined;
  const recentHeading = nodes.recentSection.querySelector<HTMLElement>(".desk-import-card-heading")!;
  const desiredRecentChildren: HTMLElement[] = [recentHeading];
  if (receipts?.length) {
    const now = nowSecs();
    const recentItems: HTMLLIElement[] = [];
    for (const receipt of receipts) {
      const outcome: ImportReceiptOutcome =
        receipt.outcome === "completed" || receipt.outcome === "failed"
          ? receipt.outcome
          : "arrived";
      const li = document.createElement("li");
      li.className = "desk-import-recent-item";
      li.dataset.outcome = outcome;
      const deliveredSecs = Math.floor(receipt.delivered_at_epoch_ms / 1000);
      const rel = relativeTaken(deliveredSecs, now);
      const metaText =
        outcome === "completed"
          ? t("windows.import.recentcomplete", { relative: rel })
          : outcome === "failed"
            ? t("windows.import.recentfailed", { relative: rel })
            : t("windows.import.recentmeta", { relative: rel });
      const markerSvg =
        outcome === "completed"
          ? importCheckSvg()
          : outcome === "failed"
            ? importFailedSvg()
            : importArrivedSvg();
      const textWrap = document.createElement("span");
      textWrap.className = "desk-import-recent-text";
      const nameSpan = text("strong", receipt.filename);
      nameSpan.className = "desk-import-name";
      const metaSpan = text("span", metaText);
      metaSpan.className =
        outcome === "failed" ? "desk-import-recent-meta is-failed" : "desk-import-recent-meta";
      textWrap.append(nameSpan, metaSpan);

      if (pairedConfirmed && isValidImportId(receipt.import_id)) {
        const openId = receipt.import_id;
        const btn = document.createElement("button");
        btn.type = "button";
        btn.className = "desk-import-recent-link";
        btn.dataset.automationId = `settings.import.recent.${openId}`;
        btn.setAttribute(
          "aria-label",
          outcome === "completed"
            ? t("windows.import.recentcompletea11y", { name: receipt.filename, relative: rel })
            : outcome === "failed"
              ? t("windows.import.recentfaileda11y", { name: receipt.filename, relative: rel })
              : t("windows.import.recenta11y", { name: receipt.filename, relative: rel }),
        );
        const chev = text("span", "\u203A");
        chev.className = "desk-chevron";
        chev.setAttribute("aria-hidden", "true");
        btn.append(markerSvg, textWrap, chev);
        btn.onclick = () => {
          void importAction("import_open_journal_item", { id: openId });
        };
        li.append(btn);
      } else {
        const rowDiv = document.createElement("div");
        rowDiv.className = "desk-import-recent-row";
        rowDiv.setAttribute("role", "group");
        rowDiv.setAttribute(
          "aria-label",
          outcome === "completed"
            ? t("windows.import.recentcompleteplaina11y", { name: receipt.filename, relative: rel })
            : outcome === "failed"
              ? t("windows.import.recentfailedplaina11y", { name: receipt.filename, relative: rel })
              : t("windows.import.recentarrivedplaina11y", { name: receipt.filename, relative: rel }),
        );
        rowDiv.append(markerSvg, textWrap);
        li.append(rowDiv);
      }
      recentItems.push(li);
    }
    nodes.recentList.replaceChildren(...recentItems);
    desiredRecentChildren.push(nodes.recentList);
  } else if (receipts) {
    const emptyText = t("windows.ui.nothingyetxec5a8da6");
    if (nodes.recentEmptyEl.textContent !== emptyText) nodes.recentEmptyEl.textContent = emptyText;
    desiredRecentChildren.push(nodes.recentEmptyEl);
  }
  if (pairedConfirmed) {
    desiredRecentChildren.push(nodes.allHistoryBtn);
  }
  syncChildrenOrder(nodes.recentSection, desiredRecentChildren);

  // So far / last taken in
  const facts = deskFactBlock("import");
  if (facts) {
    nodes.factsSlot.replaceChildren(facts);
  } else {
    nodes.factsSlot.replaceChildren();
  }

  // Find exports discovery card (inline scope disclosure, confirmation, repeat/one-time separation)
  const phase = dump.sync.pairing.phase;
  const pairingStatus: DiscoveryPairingStatus =
    phase === "paired"
      ? "ready"
      : phase === "awaiting_confirmation"
        ? "mark_unconfirmed"
        : "unpaired";
  const nextPairingKey = currentDiscoveryPairingKey(dump);
  const pairingChanged = nextPairingKey !== lastDiscoveryPairingKey;
  if (pairingStatus !== "ready" || !nextPairingKey || pairingChanged) {
    clearDiscoveryTransientNotices(pairingChanged);
    lastDiscoveryPairingKey = nextPairingKey;
  }
  const localChips = pairedConfirmed ? deskJournalChips(dump) : null;
  let discoveryAnnouncement = "";
  patchDiscoverySection(
    nodes.discoverySection,
    {
      state: latestImportDiscovery,
      pairingStatus,
      localMark: localChips ? { words: deskJournalName(dump), chips: localChips } : null,
      busy: importDiscoveryBusy,
      transportError: importDiscoveryError,
      cancelledNotice: importDiscoveryCancelled,
      stoppedFolder: importDiscoveryStoppedFolder,
      nowSecs: nowSecs(),
    },
    {
      onAction: (action, id) => {
        void runDiscoveryAction(action, id);
      },
      onRetryCapabilities: () => {
        void runDiscoveryAction("enter");
      },
      onAnnounce: (msg) => {
        discoveryAnnouncement = msg;
      },
    },
  );

  const photoAnnouncement = nodes.takeoutPhotosCtrl.update(latestTakeoutPhotos, {
    pairedConfirmed,
    busy: takeoutPhotosBusy,
    markLabel: localChips ? (deskJournalName(dump) ?? undefined) : undefined,
  });
  nodes.takeoutPhotosSlot.hidden = nodes.takeoutPhotosCtrl.activeRunRoot.hidden;
  nodes.takeoutPhotosIdleSlot.hidden = nodes.takeoutPhotosCtrl.idleCardRoot.hidden;

  // Assemble top-level sections in place without detaching mounted nodes.
  const desiredTop: HTMLElement[] = [nodes.introEl, nodes.actionsEl];
  if (pairedConfirmed) desiredTop.push(nodes.helperEl);
  if (bannerChildren.length > 0) desiredTop.push(nodes.bannersEl);
  if (hasAnyReview) desiredTop.push(nodes.reviewSection);
  if (deviceRows.length > 0) desiredTop.push(nodes.deviceSection);
  desiredTop.push(nodes.takeoutPhotosSlot);
  if (pairedConfirmed) desiredTop.push(nodes.recentSection);
  desiredTop.push(nodes.discoverySection);
  desiredTop.push(nodes.takeoutPhotosIdleSlot);
  if (facts) desiredTop.push(nodes.factsSlot);
  syncChildrenOrder(body, desiredTop);

  const recent = pairedConfirmed || sortedRows.length > 0 ? latestImport?.recent : undefined;
  const error = latestImport?.available === false ? latestImport.recent : importActionError ?? undefined;
  if (error && error !== importAnnouncements.error) announcement = error;
  importAnnouncements.error = error;
  const changedRecent = recent !== importAnnouncements.recent ? recent : "";
  importAnnouncements.intake = intakeLine;
  importAnnouncements.recent = recent;
  if (!photoAnnouncement) importAnnouncements.photo = undefined;
  announcement ||= discoveryAnnouncement;
  // Leave the result pending while a more urgent notice is speaking.
  if (!announcement && photoAnnouncement && photoAnnouncement.key !== importAnnouncements.photo) {
    importAnnouncements.photo = photoAnnouncement.key;
    announceImport(photoAnnouncement.message, true);
  } else if (announcement || changedRecent) {
    announceImport(announcement || changedRecent || "", false);
  }
}

function renderImportPage(dump: HealthDump): HTMLElement {
  const { body } = createImportPageNodes();
  importPageRoot = body;
  patchImportPage(body, dump);
  return body;
}

type QuarantinedSegmentInfo = {
  name: string;
  primary_source: string | null;
  total_bytes: number;
  file_count: number;
};
let quarantinedSegments: QuarantinedSegmentInfo[] = [];
let quarantinedListFailed = false;
let quarantinedConfirmName: string | null = null;
let quarantinedRemovingName: string | null = null;
let quarantinedRemoveFailedName: string | null = null;

async function refreshStorage(): Promise<void> {
  const storage = await invoke<StorageInfo>("storage_info").catch(() => null);
  if (!storage) return;
  latestStorage = storage;
  requestRerender();
}

async function refreshQuarantinedSegments(): Promise<void> {
  try {
    const list = await invoke<QuarantinedSegmentInfo[]>("list_quarantined_segments");
    quarantinedSegments = Array.isArray(list) ? list : [];
    quarantinedListFailed = false;
    if (
      quarantinedConfirmName &&
      !quarantinedSegments.some((s) => s.name === quarantinedConfirmName)
    ) {
      quarantinedConfirmName = null;
    }
  } catch {
    quarantinedSegments = [];
    quarantinedListFailed = true;
  }
  requestRerender();
}

async function removeQuarantinedSegment(name: string): Promise<void> {
  quarantinedRemovingName = name;
  quarantinedRemoveFailedName = null;
  rerender();
  try {
    await invoke<number>("remove_quarantined_segment", { name });
    quarantinedSegments = quarantinedSegments.filter((s) => s.name !== name);
    quarantinedConfirmName = null;
    quarantinedRemovingName = null;
    await refreshQuarantinedSegments();
    void retryHealth();
  } catch {
    quarantinedRemovingName = null;
    quarantinedRemoveFailedName = name;
    requestRerender();
  }
}

function renderTechnicalHeldSection(dump: HealthDump): HTMLElement | null {
  const refused = dump.sync.upload.refused_segments ?? 0;
  if (quarantinedSegments.length === 0 && !quarantinedListFailed && refused === 0) return null;

  const wrap = document.createElement("div");
  wrap.className = "desk-technical-held";
  const heading = document.createElement("h3");
  heading.className = "desk-section";
  heading.textContent = t("windows.technical.onthisdevice");
  wrap.append(heading);

  if (refused > 0) {
    const refusedNote = document.createElement("p");
    refusedNote.className = "desk-technical-note";
    refusedNote.textContent = t("windows.technical.refusedcount", { count: refused });
    wrap.append(refusedNote);
  }

  if (quarantinedListFailed) {
    const err = document.createElement("p");
    err.className = "desk-technical-error";
    err.textContent = t("windows.technical.listfailed");
    wrap.append(err);
    return wrap;
  }

  if (quarantinedSegments.length > 0) {
    const note = document.createElement("p");
    note.className = "desk-technical-note";
    note.textContent = t("windows.technical.quarantinenote");
    wrap.append(note);

    for (const seg of quarantinedSegments) {
      const row = document.createElement("div");
      row.className = "desk-technical-held-row";
      row.dataset.quarantinedSegment = seg.name;

      const meta = document.createElement("div");
      meta.className = "desk-technical-held-meta";
      const nameEl = document.createElement("div");
      nameEl.className = "desk-technical-name";
      nameEl.textContent = seg.name;
      const detailParts: string[] = [];
      if (seg.primary_source) detailParts.push(deskSourceName(seg.primary_source));
      if (seg.total_bytes > 0) detailParts.push(formatStorageBytes(seg.total_bytes));
      meta.append(nameEl);
      if (detailParts.length > 0) {
        const subEl = document.createElement("div");
        subEl.className = "desk-technical-sub";
        subEl.textContent = detailParts.join(" · ");
        meta.append(subEl);
      }

      const actions = document.createElement("div");
      actions.className = "desk-technical-held-actions";
      const removing = quarantinedRemovingName === seg.name;
      if (quarantinedConfirmName === seg.name) {
        const prompt = document.createElement("span");
        prompt.className = "desk-technical-confirm";
        prompt.textContent = t("windows.technical.removeconfirm");
        const confirmBtn = document.createElement("button");
        confirmBtn.type = "button";
        confirmBtn.className = "desk-technical-remove-confirm";
        confirmBtn.textContent = t("windows.technical.remove");
        confirmBtn.disabled = removing;
        confirmBtn.onclick = () => {
          void removeQuarantinedSegment(seg.name);
        };
        const cancelBtn = document.createElement("button");
        cancelBtn.type = "button";
        cancelBtn.className = "desk-technical-remove-cancel";
        cancelBtn.textContent = t("windows.desktop.shared.setup.cancel");
        cancelBtn.disabled = removing;
        cancelBtn.onclick = () => {
          quarantinedConfirmName = null;
          quarantinedRemoveFailedName = null;
          rerender();
        };
        actions.append(prompt, confirmBtn, cancelBtn);
      } else {
        const removeBtn = document.createElement("button");
        removeBtn.type = "button";
        removeBtn.className = "desk-technical-remove";
        removeBtn.textContent = t("windows.technical.remove");
        removeBtn.disabled = quarantinedRemovingName !== null;
        removeBtn.onclick = () => {
          quarantinedConfirmName = seg.name;
          quarantinedRemoveFailedName = null;
          rerender();
        };
        actions.append(removeBtn);
      }

      row.append(meta, actions);
      wrap.append(row);

      if (quarantinedRemoveFailedName === seg.name) {
        const err = document.createElement("p");
        err.className = "desk-technical-error";
        err.textContent = t("windows.technical.removefailed");
        wrap.append(err);
      }
    }
  }

  return wrap;
}

function deskPaneExtra(dump: HealthDump): HTMLElement | null {
  if (deskRow !== "home") return null;
  if (homeShowsPairing(dump) && deskPane === "status") return renderRouteContent("journal", dump);
  const journalStage = openHomeJournalStage(dump);
  if (journalStage) return renderHomeJournalPane(dump, journalStage);
  if (deskPane === "status") return null;
  const body = document.createElement("div");
  if (deskPane === "import") return renderImportPage(dump);
  if (deskPane === "technical") {
    body.append(renderStatusStrip(dump));
    const held = renderTechnicalHeldSection(dump);
    if (held) body.append(held);
    const restart = deskRestart(dump, "technicalDetails");
    if (restart) body.append(restart);
    return body;
  }
  if (deskPane === "audio") {
    const tiles = deskTilesFor(dump);
    const word = tiles.find((tile) => tile.id === "audio")?.word;
    const mic = sourceByKind(dump, "mic");
    const sound = sourceByKind(dump, "system_audio");
    const micOn = dump.setup?.mic === true;
    const soundOn = dump.setup?.system_audio === true;
    const micAllDisabled = Boolean(
      micOn &&
        mic?.status !== "no_input_device" &&
        micDevices.length > 0 &&
        latestMic &&
        micDevices.every((d) => latestMic!.config.disabled.includes(d.id)),
    );
    if (word === "needs attention") {
      const diagnosis = audioDiagnosis(dump);
      if (diagnosis) body.append(deskReason(diagnosis));
      if (micOn && isAccessDenied(mic)) {
        body.append(
          deskAction(t("windows.ui.openwindowssettings"), () => {
            void invoke("open_microphone_privacy_settings").catch(() => undefined);
          }, ids["settings.sources.mic.permission"]),
        );
      } else if (soundOn && isAccessDenied(sound)) {
        body.append(
          deskAction(t("windows.ui.opensoundsettings"), () => {
            void invoke("open_sound_settings").catch(() => undefined);
          }),
        );
      } else if ((micOn && mic?.status === "faulted") || (soundOn && sound?.status === "faulted")) {
        const restart = deskRestart(dump, "audio");
        if (restart) body.append(restart);
      } else if (diagnosis === NO_MICROPHONE_LINE || diagnosis === NO_OUTPUT_LINE) {
        body.append(
          deskAction(t("windows.ui.opensoundsettings"), () => {
            void invoke("open_sound_settings").catch(() => undefined);
          }),
        );
      }
    } else if (micAllDisabled && !soundOn) {
      body.append(deskReason(t("windows.audio.micsdisabled")));
      body.append(
        deskAction(t("windows.audio.enablemics"), () => {
          if (!latestMic) return;
          void applyMic({ ...latestMic.config, disabled: [] });
        }),
      );
    }
    body.append(breath(DESK_BREATH.audio));
    if (localMode(dump)) body.append(deskReason(t("windows.local.wait")));
    const facts = deskFactBlock("audio");
    if (facts) body.append(facts);
    body.append(deskSection(t("windows.ui.goesalongwithit")));
    const wanted = derivedComputerSoundWanted(
      dump.setup?.mic === true,
      dump.setup?.system_audio === true,
      dump.setup?.system_audio_wanted ?? null,
    );
    body.append(
      deskSwitchRow(t("windows.ui.computersound"), wanted, null, (on) => {
        void invoke("set_computer_sound", { wanted: on }).catch(() => undefined).then(() => retryHealth());
      }),
    );
    const mics = deskMicChildren();
    if (mics) body.append(mics);
    return body;
  }
  if (deskPane === "screen") {
    const screenReport = sourceByKind(dump, "screen");
    const activityReport = sourceByKind(dump, "desktop_activity");
    const screenOn = dump.setup?.screen === true;
    const activityOn = dump.setup?.desktop_activity === true;
    const policyFault =
      (screenOn && isPolicyUnavailable(screenReport)) ||
      (activityOn && isPolicyUnavailable(activityReport));
    if (!policyFault) {
      exclusionsResetFailed = false;
    }
    const accessDenied =
      (screenOn && isAccessDenied(screenReport)) ||
      (activityOn && isAccessDenied(activityReport));
    const screenFault = Boolean(screenOn && screenReport?.status === "faulted" && !isAccessDenied(screenReport) && !isPolicyUnavailable(screenReport));
    const activityFault = Boolean(activityOn && activityReport?.status === "faulted" && !isAccessDenied(activityReport) && !isPolicyUnavailable(activityReport));
    const diagnosis = screenDiagnosis(dump);
    if (diagnosis) {
      body.append(deskReason(diagnosis));
      if (policyFault) {
        body.append(
          deskAction(t("windows.screen.resetexclusions"), () => {
            exclusionsResetFailed = false;
            void invoke<{ persisted?: boolean }>("reset_exclusions")
              .then(async (outcome) => {
                if (outcome?.persisted) {
                  exclusionsResetFailed = false;
                  latestExclusions = await invoke<ExclusionRules>("get_exclusions").catch(
                    () => latestExclusions,
                  );
                } else {
                  exclusionsResetFailed = true;
                }
                await retryHealth();
              })
              .catch(() => {
                exclusionsResetFailed = true;
                requestRerender();
              });
          }),
        );
        if (exclusionsResetFailed) {
          body.append(deskReason(t("windows.screen.resetexclusionsfailed")));
        }
      } else if (accessDenied) {
        const pausedActivityOnly =
          dump.app_state === "paused" &&
          dump.setup?.desktop_activity_through_pause === true &&
          !(screenOn && isAccessDenied(screenReport)) &&
          Boolean(activityOn && isAccessDenied(activityReport));
        body.append(
          deskAction(t("windows.desktop.shared.copy.tryagain"), () => {
            void invoke(pausedActivityOnly ? "retry_desktop_activity" : "resume")
              .catch(() => undefined)
              .then(() => retryHealth());
          }),
        );
      } else if (activityFault && !screenFault && dump.pump_degraded) {
        body.append(
          deskAction(t("windows.screen.turnoffactivity"), () => {
            void invoke("set_source_enabled", { kind: "desktop_activity", enabled: false })
              .catch(() => undefined)
              .then(() => retryHealth());
          }),
        );
      } else if (screenFault || activityFault) {
        const restart = deskRestart(dump, "screen");
        if (restart) body.append(restart);
      }
    }
    body.append(breath(DESK_BREATH.screen));
    if (localMode(dump)) body.append(deskReason(t("windows.local.wait")));
    const facts = deskFactBlock("screen");
    if (facts) body.append(facts);
    body.append(deskSection(t("windows.ui.goesalongwithit")));
    body.append(
      deskSwitchRow(t("windows.ui.activity"), dump.setup?.desktop_activity_allowed === true, ACTIVITY_SENTENCE, (on) => {
        void invoke("set_source_enabled", { kind: "desktop_activity", enabled: on }).catch(() => undefined).then(() => retryHealth());
      }),
    );
    body.append(
      deskSwitchRow(t("windows.desktop.shared.settings.windowtitles"), dump.setup?.desktop_activity_window_titles === true, null, (on) => {
        void invoke("set_desktop_activity_window_titles", { enabled: on }).catch(() => undefined).then(() => retryHealth());
      }),
    );
    body.append(
      deskSwitchRow(t("windows.ui.pageaddresses"), dump.setup?.desktop_activity_page_addresses === true, null, (on) => {
        void invoke("set_desktop_activity_page_addresses", { enabled: on }).catch(() => undefined).then(() => retryHealth());
      }),
    );
    body.append(
      deskSwitchRow(
        t("windows.ui.keeponwhilepausedorscreenis"),
        dump.setup?.desktop_activity_through_pause === true,
        null,
        (on) => {
          void invoke("set_desktop_activity_through_pause", { enabled: on }).catch(() => undefined).then(() => retryHealth());
        },
      ),
    );
    body.append(deskSection(t("windows.ui.leftout")));
    const shared = text("p", t("windows.ui.thislistappliestoactivitytoo"));
    shared.classList.add("desk-breath");
    body.append(shared);
    if (latestExclusions) body.append(renderExclusionsSection(latestExclusions, dump, true));
    return body;
  }
  if (deskPane === "browsers") {
    const capture = latestBrowser?.capture;
    const failed = browserStorageFailed(latestBrowser);
    const full = latestBrowser && (capture === "intake_off" || latestBrowser.custody.full);
    const setup = !latestBrowser || capture === "not_paired" || capture === "unavailable" || !browsersConfigured();
    const offer = !failed && !full && setup && isPairedAndConfirmed(dump) && latestBrowser?.stores.length;
    if (!offer) browserStoreFailure = null;
    if (!failed) browserReopenFailed = false;
    const removable = settleBrowserDiscard(latestBrowser);
    if (failed && browserDiscard === "idle") {
      body.append(deskReason(t("windows.browser.storagefailed")), browserRetryButton());
      if (browserReopenFailed) {
        const err = deskReason(t("windows.browser.reopenfailed"));
        err.style.color = "var(--danger)";
        body.append(err);
      }
    } else if (!failed && full) {
      body.append(deskReason(BROWSER_COPY.full));
    } else if (!failed && setup) {
      if (!isPairedAndConfirmed(dump)) {
        body.append(deskReason(t("windows.local.dependency")));
        if (localMode(dump)) body.append(journalChoices(openConnect));
      } else body.append(deskReason(BROWSER_COPY.setup));
      if (offer && latestBrowser) {
        const stores = document.createElement("div");
        stores.className = "desk-actions";
        appendBrowserStores(stores, latestBrowser, deskAction);
        body.append(stores);
      }
    }
    if (removable || browserDiscard !== "idle") {
      const discardBox = document.createElement("div");
      const discardActions = document.createElement("div");
      discardActions.className = "desk-actions";
      if (browserDiscard === "confirm") {
        discardBox.append(deskReason(BROWSER_COPY.discardConfirm));
        discardActions.append(
          deskAction(BROWSER_COPY.discardConfirmButton, () => void discardRefusedBrowserPages()),
          deskAction(BROWSER_COPY.cancel, () => {
            browserDiscard = "idle";
            requestRerender();
          }),
        );
      } else if (browserDiscard === "busy") {
        const busyBtn = deskAction(BROWSER_COPY.discard, () => {});
        busyBtn.disabled = true;
        busyBtn.setAttribute("aria-busy", "true");
        discardActions.append(busyBtn);
      } else if (removable) {
        discardActions.append(
          deskAction(BROWSER_COPY.discard, () => {
            browserDiscard = "confirm";
            requestRerender();
          }),
        );
      }
      if (browserDiscard === "done") {
        const doneNote = deskReason(BROWSER_COPY.discarded);
        doneNote.dataset.browserDiscard = "done";
        discardBox.append(doneNote);
      } else if (browserDiscard === "failed") {
        const failedNote = deskReason(BROWSER_COPY.discardFailed);
        failedNote.dataset.browserDiscard = "failed";
        discardBox.append(text("strong", BROWSER_COPY.discard), failedNote);
      }
      if (discardActions.childElementCount > 0) discardBox.append(discardActions);
      body.append(discardBox);
    }
    body.append(breath(DESK_BREATH.browsers));
    const facts = deskFactBlock("browsers");
    if (facts) body.append(facts);
    if (latestBrowser) {
      const children = deskBrowserChildren(latestBrowser);
      if (children) body.append(children);
    }
    return body;
  }
  if (deskPane === "screenshots" && isUnpairedNeverEnabledScreenshots(dump)) {
    body.append(deskReason(t("windows.local.history")));
    if (localMode(dump)) body.append(journalChoices(openConnect, "gate"));
    body.append(breath(SCREENSHOTS_COPY.D1));
    return body;
  }
  if (deskPane === "folders" && isUnpairedNeverEnabledFolders(dump)) {
    body.append(deskReason(t("windows.local.history")));
    if (localMode(dump)) body.append(journalChoices(openConnect, "gate"));
    body.append(breath(t("windows.folders.intro")));
    return body;
  }
  if (!isPairedAndConfirmed(dump) && (deskPane === "screenshots" || deskPane === "folders")) {
    body.append(deskReason(t("windows.local.history")));
    if (localMode(dump)) body.append(journalChoices(openConnect, "gate"));
  }
  if (deskPane === "screenshots") return renderScreenshotsPage(body);
  if (deskPane === "folders") return renderFoldersPage(body);
  if (deskPane === "claude_code" || deskPane === "codex") {
    return renderAgentSessionPage(deskPane, dump, body);
  }
  if (deskPane === "obsidian") {
    const status = latestObsidian;
    const ready = status?.state === "off" && obsidianWantsFolder && !status.vault;
    if (obsidianUnsaved) body.append(unsavedChoice("obsidian"));
    if (status?.state === "needs_attention" && status.attention) {
      body.append(automation(deskReason(obsidianAttentionText(status.attention)), ids["settings.sources.obsidian.attention"]));
      const attentionActions = document.createElement("div");
      attentionActions.className = "desk-actions";
      if (status.attention === "vault_unreadable" || status.attention === "part_unreadable") {
        const chooseBtn = deskAction(OBSIDIAN_COPY.chooseFolder, () => {
          obsidianRefusal = null;
          void applyObsidianDocument(invoke<ObsidianDocument | null>("obsidian_choose_folder"));
        }, ids["settings.sources.obsidian.choose"]);
        chooseBtn.disabled = obsidianBusy;
        attentionActions.append(chooseBtn);
      }
      const tryAgainBtn = deskAction(t("windows.desktop.shared.copy.tryagain"), () => {
        obsidianRefusal = null;
        void applyObsidianDocument(invoke<ObsidianDocument | null>("obsidian_try_again"));
      });
      tryAgainBtn.disabled = obsidianBusy;
      attentionActions.append(tryAgainBtn);
      body.append(attentionActions);
      if (obsidianRefusal !== null || obsidianFailed) {
        body.append(
          automation(
            deskReason(obsidianRefusal !== null ? obsidianRefusalText(obsidianRefusal) : OBSIDIAN_COPY.couldNotTurnOn),
            ids["settings.sources.obsidian.refusal"],
          ),
        );
      }
    }
    if (status?.state === "confirm" && status.warning) {
      body.append(automation(deskReason(obsidianWarningText(status.warning)), ids["settings.sources.obsidian.warning"]));
      const answer = document.createElement("div");
      answer.className = "desk-actions";
      const go = deskAction(OBSIDIAN_COPY.continue, () => {
        void applyObsidianDocument(invoke<ObsidianDocument | null>("obsidian_continue_warning"));
      }, ids["settings.sources.obsidian.continue"]);
      const stop = deskAction(OBSIDIAN_COPY.cancel, () => {
        void applyObsidianDocument(invoke<ObsidianDocument | null>("obsidian_cancel_warning"));
      }, ids["settings.sources.obsidian.cancel"]);
      go.disabled = obsidianBusy;
      stop.disabled = obsidianBusy;
      answer.append(go, stop);
      body.append(answer);
    }
    if (status?.state === "waiting_for_journal_update") body.append(deskReason(OBSIDIAN_COPY.waitingUpdateDetail));
    if (status?.first_sync) body.append(deskReason(obsidianProgressText(status.first_sync)));
    if (status && status.waiting > 0 && status.state !== "off" && status.state !== "confirm") {
      body.append(deskReason(t("windows.ui.waitingsynccount", { count: status.waiting })));
    }
    if (ready) {
      if (obsidianFound.length === 0) body.append(deskReason(OBSIDIAN_COPY.noneFound));
      body.append(
        deskAction(OBSIDIAN_COPY.chooseFolder, () => {
          obsidianRefusal = null;
          void applyObsidianDocument(invoke<ObsidianDocument | null>("obsidian_choose_folder"));
        }, ids["settings.sources.obsidian.choose"]),
      );
      if (obsidianRefusal !== null || obsidianFailed) {
        body.append(
          automation(
            deskReason(obsidianRefusal !== null ? obsidianRefusalText(obsidianRefusal) : OBSIDIAN_COPY.couldNotTurnOn),
            ids["settings.sources.obsidian.refusal"],
          ),
        );
      }
    }
    body.append(breath(OBSIDIAN_COPY.explain));
    const facts = deskFactBlock("obsidian");
    if (facts) body.append(facts);
    const vaultFacts = status ? obsidianDeskStatus(status) : null;
    if (vaultFacts) body.append(vaultFacts);
    if (status && ["on", "paused", "needs_attention"].includes(status.state)) {
      const devices = visibleRemotes(dump);
      if (devices.length) {
        const block = document.createElement("div");
        block.className = "desk-facts";
        devices.forEach((device, index) => {
          const row = document.createElement("div");
          row.className = "desk-fact";
          const label = text("span", index === 0 ? t("windows.sharedsources.also") : "");
          label.className = "desk-fact-label";
          row.append(label, deviceLine(device));
          block.append(row);
        });
        body.append(block);
      }
    }
    if (ready && obsidianFound.length > 0) {
      body.append(deskSection(t("windows.ui.vaults")));
      for (const vault of obsidianFound) {
        const row = document.createElement("div");
        row.className = "desk-switch-row";
        const head = document.createElement("div");
        head.className = "desk-switch-head";
        head.append(text("span", vault.name));
        head.append(
          deskAction(OBSIDIAN_COPY.use, () => {
            obsidianRefusal = null;
            void applyObsidianDocument(
              invoke<ObsidianDocument | null>("obsidian_use_found_vault", { path: vault.path }),
            );
          }),
        );
        row.append(head);
        body.append(row);
      }
    }
    return body;
  }
  if (deskPane === "addMore") {
    return renderAddMorePage(dump);
  }
  if (deskPane === "screenLeftOut") {
    body.append(latestExclusions ? renderExclusionsSection(latestExclusions, dump, true) : loadingCaption());
    return body;
  }
  return null;
}

function addMoreActionsFor(): AddMoreActions {
  return {
    onQueryChange: (next) => {
      addMoreQuery = next;
      addMoreOpenError = null;
      if (addMoreRoot && latestHealth) {
        patchAddMorePage(
          addMoreRoot,
          buildAddMoreModel(latestHealth),
          addMoreOpenError,
          addMoreActionsFor(),
        );
      }
    },
    journalChoices: latestHealth && localMode(latestHealth) ? () => journalChoices(openConnect) : undefined,
    onOpenLocal: (id) => openDeskSource(id),
    onToggleLocal: (id, on) => onDeskSwitch(id, on),
    onChooseFiles: () => {
      addMoreOpenError = null;
      openDeskSource("import");
      void importAction("import_choose_files");
    },
    onOpenJournalPath: (path) => {
      addMoreOpenError = null;
      if (addMoreRoot && latestHealth) {
        patchAddMorePage(
          addMoreRoot,
          buildAddMoreModel(latestHealth),
          addMoreOpenError,
          addMoreActionsFor(),
        );
      }
      void invoke("open_journal_path", { path }).catch(() => {
        addMoreOpenError = t("windows.addmore.openfailed");
        const cur = latestHealth;
        if (cur && addMoreRoot?.isConnected) {
          patchAddMorePage(
            addMoreRoot,
            buildAddMoreModel(cur),
            addMoreOpenError,
            addMoreActionsFor(),
          );
        }
      });
    },
    onRetryCatalog: () => {
      addMoreOpenError = null;
      void refreshSourcesCatalog(true);
    },
    onOpenJournalShelf: () => {
      addMoreOpenError = null;
      deskRow = "journal";
      deskShelfOpen = false;
      rerender();
    },
  };
}

function buildAddMoreModel(dump: HealthDump) {
  const allTiles = deskTilesFor(dump);
  const partition = partitionHomeDeck(allTiles);
  const visibleSet = new Set(partition.visibleTiles.map((tile) => tile.id));
  const localIds = addMoreSources(latestAgentSessions, agentSessionsRpcError);
  const localSources: LocalSourceCandidate[] = [];
  for (const id of localIds) {
    const tile = allTiles.find((t) => t.id === id);
    if (!tile) continue;
    const isAgent = id === "claude_code" || id === "codex";
    localSources.push({
      id,
      name: tile.name,
      word: tile.word,
      sub: tile.sub,
      switchDisabled: tile.switchDisabled,
      switchOn: isAgent ? null : tile.switchOn,
      switchId: isAgent ? null : tile.switchId,
      onHome: visibleSet.has(id),
      remote: tile.remote,
    });
  }
  const paired = dump.sync.pairing.phase === "paired";
  const binding = paired ? dump.sync.pairing.binding ?? "" : "";
  const matchesBinding = paired && sourcesCatalogBinding === binding;
  const catalogStatus: AddMoreCatalogStatus = !paired
    ? "unpaired"
    : matchesBinding
      ? sourcesCatalogState
      : "loading";
  return deriveAddMoreModel({
    query: addMoreQuery,
    localSources,
    catalogStatus,
    catalog: matchesBinding && sourcesCatalogState === "ok" ? sourcesCatalogData : null,
    selfCid: matchesBinding ? sourcesCatalogSelfCid : null,
    paired,
  });
}

function renderAddMorePage(dump: HealthDump): HTMLElement {
  const actions = addMoreActionsFor();
  const page = createAddMorePage(addMoreQuery, actions);
  addMoreRoot = page;
  patchAddMorePage(page, buildAddMoreModel(dump), addMoreOpenError, actions);
  return page;
}

function renderObsidianDiscoveryCard(dump: HealthDump): HTMLElement | null {
  const remotes = visibleRemotes(dump);
  const show = shouldShowObsidianDiscovery({
    obsidianState: latestObsidian?.state ?? null,
    obsidianVault: latestObsidian?.vault ?? null,
    obsidianArmed: obsidianWantsFolder,
    foundCount: obsidianFound.length,
    remoteCount: remotes.length,
    remotesReady: remotesReadyFor(dump),
    dismissed: isObsidianDiscoveryDismissed(),
  });
  if (!show) return null;

  const card = document.createElement("section");
  card.className = "desk-discovery-card";
  card.dataset.discoverySource = "obsidian";

  const head = document.createElement("div");
  head.className = "desk-discovery-head";
  head.append(glyph("obsidian"), text("span", t("windows.home.discoveryobsidianheading")));

  const bodyCopy =
    obsidianFound.length === 1
      ? t("windows.home.discoveryobsidianone", { vault: obsidianFound[0].name })
      : t("windows.home.discoveryobsidianmany", {
          count: obsidianFound.length,
          display: number(obsidianFound.length, { useGrouping: false }),
        });
  const bodyEl = text("p", bodyCopy);
  bodyEl.className = "desk-discovery-body";

  const actionsEl = document.createElement("div");
  actionsEl.className = "desk-discovery-actions";
  const turnOnBtn = deskAction(t("windows.home.discoveryturnon"), () => {
    obsidianWantsFolder = true;
    openDeskSource("obsidian");
  });
  turnOnBtn.classList.add("desk-import-primary");
  turnOnBtn.dataset.discoveryAction = "turnOn";

  const dismissBtn = deskAction(t("windows.home.discoverynotnow"), () => {
    dismissObsidianDiscovery();
    rerender();
  });
  dismissBtn.classList.add("desk-import-secondary");
  dismissBtn.dataset.discoveryAction = "dismiss";

  actionsEl.append(turnOnBtn, dismissBtn);
  card.append(head, bodyEl, actionsEl);
  return card;
}

function pairedBinding(dump: HealthDump | null): string {
  return dump?.sync.pairing.phase === "paired" ? dump.sync.pairing.binding ?? "" : "";
}

async function refreshTiles(): Promise<void> {
  const request = ++tilesRequest;
  let view: TilesView | null;
  try {
    view = (await invoke<TilesView | null>("tiles_view")) ?? null;
  } catch {
    view = null;
  }
  if (request !== tilesRequest) return;
  const changed = JSON.stringify(view) !== JSON.stringify(latestTiles);
  latestTiles = view;
  syncTileIcons(view);
  if (changed && latestHealth) requestRerender();
}

/** Turn stored icon bytes into blob URLs once per CID, and let go of the rest. */
function syncTileIcons(view: TilesView | null): void {
  const wanted = new Map<string, string>();
  for (const pin of shownPins(view, pairedBinding(latestHealth))) {
    if (pin.icon) wanted.set(pin.icon.cid, pin.icon.contentType);
  }
  for (const [cid, url] of tileIconUrls) {
    if (!wanted.has(cid)) {
      URL.revokeObjectURL(url);
      tileIconUrls.delete(cid);
    }
  }
  for (const [cid, contentType] of wanted) {
    if (tileIconUrls.has(cid) || tileIconPending.has(cid)) continue;
    tileIconPending.add(cid);
    void Promise.resolve(invoke<string | null>("tile_icon", { cid }))
      .then((encoded) => {
        if (!encoded) return;
        const bytes = Uint8Array.from(atob(encoded), (c) => c.charCodeAt(0));
        tileIconUrls.set(cid, URL.createObjectURL(new Blob([bytes], { type: contentType })));
        if (latestHealth) requestRerender();
      })
      .catch(() => undefined)
      .finally(() => tileIconPending.delete(cid));
  }
}

/** Tell the tiles client whether home is on screen. Focus reads status again. */
function syncTilesWatch(force = false): void {
  if (label !== "settings") return;
  const home =
    !windowHiddenOrMinimized() && showsDesktopShell(latestHealth) && deskRow === "home";
  if (!force && home === tilesWatchSent) return;
  tilesWatchSent = home;
  void Promise.resolve(invoke("tiles_watch", { home })).catch(() => undefined);
}

function pinCardsFor(dump: HealthDump): DeskTile[] {
  const offline = pinsOffline(latestTiles);
  return shownPins(latestTiles, pairedBinding(dump)).map((pin) => {
    const url = pin.icon ? tileIconUrls.get(pin.icon.cid) : undefined;
    const title = pinTitle(pin);
    const sub = pinSubline(pin, offline);
    return {
      id: tileCardId(pin.tileId),
      name: title,
      word: "",
      sub,
      switchOn: null,
      switchId: null,
      switchLabel: "",
      selected: false,
      pin: {
        tileId: pin.tileId,
        manifestCid: pin.manifestCid,
        title,
        sub,
        label: pinLabel(pin, offline),
        hint: pinHint(offline),
        offline,
        chip: url ? { kind: "icon", url } : letterChip(pin),
      },
    };
  });
}

function homeOrderKey(dump: HealthDump | null): string {
  return orderStorageKey(pairedBinding(dump) || "local");
}

function savedHomeOrder(dump: HealthDump): string[] {
  try {
    return parseSavedOrder(localStorage.getItem(homeOrderKey(dump)));
  } catch {
    return [];
  }
}

function saveHomeOrder(ids: readonly string[]): void {
  try {
    localStorage.setItem(homeOrderKey(latestHealth), JSON.stringify(savedOrder(ids)));
  } catch {
    // A full or unavailable store keeps the order for this window only.
  }
}

/** The home deck as drawn: today's deck while tiles are dark, else sources and pins in this PC's order. */
function homeVisibleTiles(dump: HealthDump, visible: readonly DeskTile[]): DeskTile[] {
  if (!tilesLit(latestTiles, pairedBinding(dump))) return [...visible];
  return arrangeHome([...visible, ...pinCardsFor(dump)], savedHomeOrder(dump));
}

function deckCardIds(): string[] {
  return [...root.querySelectorAll<HTMLElement>(".desk-grid > .desk-tile[data-tile]")].map(
    (card) => card.dataset.tile ?? "",
  );
}

function announceDeck(message: string): void {
  const region = ensureLiveRegion();
  region.textContent = "";
  window.setTimeout(() => {
    region.textContent = message;
  }, 50);
}

function focusDeckCard(id: string): void {
  root.querySelector<HTMLElement>(`.desk-grid > [data-tile="${id}"] .desk-tile-open`)?.focus();
}

function moveDeckCard(id: string, delta: -1 | 1): void {
  const ids = deckCardIds();
  const next = moveCard(ids, id, delta);
  if (!next) return;
  saveHomeOrder(next);
  const grid = root.querySelector<HTMLElement>(".desk-grid");
  if (grid) {
    const firstFixed = [...grid.children].find(
      (child) => !isMovableCard((child as HTMLElement).dataset?.tile ?? ""),
    );
    for (const cardId of next) {
      const card = grid.querySelector<HTMLElement>(`:scope > [data-tile="${cardId}"]`);
      if (card) grid.insertBefore(card, firstFixed ?? null);
    }
  }
  focusDeckCard(id);
  announceDeck(movedAnnouncement(deckCardIds(), id));
}

async function unpinDeckCard(id: string): Promise<void> {
  const ids = deckCardIds();
  const at = ids.indexOf(id);
  const neighbour = ids[at + 1] ?? ids[at - 1] ?? "addMore";
  try {
    await invoke("tile_unpin", { tileId: id.slice(TILE_CARD_PREFIX.length) });
  } catch {
    return;
  }
  await refreshTiles();
  window.setTimeout(() => focusDeckCard(neighbour === id ? "addMore" : neighbour), 0);
}

function openPinnedTile(id: string): void {
  const tileId = id.slice(TILE_CARD_PREFIX.length);
  const pin = latestTiles?.pins.find((p) => p.tileId === tileId);
  if (!pin) return;
  // The tile view shows every outcome itself; the card ignores the result.
  void Promise.resolve(
    invoke("open_web_tile", { tileId, manifestCid: pin.manifestCid, title: pinTitle(pin) }),
  ).catch(() => undefined);
}

function deckArrangeActions(): ArrangeActions {
  return {
    menu: (id) => {
      const can = moveOptions(deckCardIds(), id);
      const items = [
        { label: t("windows.home.tile.menu.earlier"), disabled: !can.earlier, run: () => moveDeckCard(id, -1) },
        { label: t("windows.home.tile.menu.later"), disabled: !can.later, run: () => moveDeckCard(id, 1) },
      ];
      if (isTileCardId(id)) {
        items.push({ label: t("windows.home.tile.menu.unpin"), disabled: false, run: () => void unpinDeckCard(id) });
      }
      return items;
    },
    move: (id, delta) => moveDeckCard(id, delta),
    drop: (ids, movedId) => {
      saveHomeOrder(ids);
      announceDeck(movedAnnouncement(ids, movedId));
    },
    busy: (on) => {
      deckArranging = on;
      if (!on && pendingRerender) {
        window.setTimeout(() => {
          if (pendingRerender && !isInteractiveControlActive()) rerender();
        }, 0);
      }
    },
  };
}

function deskQuietItemsFor(quietTiles: readonly DeskTile[]): DeskQuietItem[] {
  const now = nowSecs();
  return quietTiles.map((tile) => {
    const fact = factFor(tile.id as CounterSourceName);
    const freshness =
      fact && !fact.nothingYet && fact.last !== null ? relativeTaken(fact.last, now) : "";
    const meta =
      tile.sub && freshness
        ? `${tile.sub} \u00B7 ${freshness}`
        : tile.sub || freshness;
    return {
      id: tile.id,
      name: tile.name,
      word: tile.word,
      meta,
      selected: tile.selected,
    };
  });
}

interface GlowSettings {
  scene: "stars" | "garden";
  sensitivity: number;
  mic: MicDeviceRef | null;
  shortcut: HotkeyConfig;
}
interface GlowView {
  binding: string;
  ready: boolean;
  network: boolean;
  waiting: number;
  settings: GlowSettings;
  shortcut: HotkeyView;
  failure: string | null;
}
const glowEnabled = (globalThis as { __SOLSTONE_GLOW__?: boolean }).__SOLSTONE_GLOW__ === true;
let latestGlow: GlowView | null = null;
let glowRevision = 0;

function currentGlow(dump: HealthDump | null): GlowView | null {
  return latestGlow?.binding && latestGlow.binding === pairedBinding(dump) ? latestGlow : null;
}

async function refreshGlow(): Promise<void> {
  const rev = ++glowRevision;
  const view = await invoke<GlowView | null>("glow_state").catch(() => null);
  if (rev !== glowRevision || JSON.stringify(view) === JSON.stringify(latestGlow)) return;
  latestGlow = view;
  if (latestHealth) requestRerender();
}

function openGlow(retry = false): void {
  if (currentGlow(latestHealth)) void invoke("glow_open", { retry });
}

const GLOW_GUIDE_TILE_KEYS = [
  { scene: WINDOWS_GUIDE_SCENES[0], title: "windows.glow.guide.tile.open.title", caption: "windows.glow.guide.tile.open.caption.windows" },
  { scene: WINDOWS_GUIDE_SCENES[1], title: "windows.glow.guide.tile.type.title", caption: "windows.glow.guide.tile.type.caption.desktop" },
  { scene: WINDOWS_GUIDE_SCENES[2], title: "windows.glow.guide.tile.voice.title", caption: "windows.glow.guide.tile.voice.caption.winlinux" },
  { scene: WINDOWS_GUIDE_SCENES[3], title: "windows.glow.guide.tile.finish.title", caption: "windows.glow.guide.tile.finish.caption.winlinux" },
] as const;

let disposeGlowGuideDialog: (() => void) | null = null;

function showGlowGuideDialog(micDenied: boolean, trigger?: HTMLElement | null): void {
  const existing = document.querySelector<HTMLDialogElement>("dialog.glow-guide-dialog");
  if (existing) {
    existing.querySelector<HTMLButtonElement>(".glow-guide-cta")?.focus();
    return;
  }
  const reducedMql =
    typeof window.matchMedia === "function" ? window.matchMedia("(prefers-reduced-motion: reduce)") : null;
  const darkMql =
    typeof window.matchMedia === "function" ? window.matchMedia("(prefers-color-scheme: dark)") : null;

  let reducedMotion = reducedMql?.matches ?? false;
  let dark = darkMql?.matches ?? false;
  let activeIdx = 0;
  let userPaused = false;
  let closed = false;
  let disposed = false;
  let rafId: number | null = null;
  let lastFrameTs: number | null = null;

  const dialog = document.createElement("dialog");
  dialog.className = "glow-guide-dialog";

  const header = document.createElement("div");
  header.className = "glow-guide-header";
  const title = text("h2", t("windows.glow.guide.desktop.title"));
  title.id = "glow-guide-title";
  dialog.setAttribute("aria-labelledby", title.id);

  const pauseBtn = document.createElement("button");
  pauseBtn.type = "button";
  pauseBtn.className = "glow-guide-pause";
  const pauseDisc = document.createElement("span");
  pauseDisc.className = "glow-guide-pause-disc";
  pauseBtn.append(pauseDisc);
  header.append(title, pauseBtn);

  const scrollBody = document.createElement("div");
  scrollBody.className = "glow-guide-scroll";

  const body = text("p", t(micDenied ? "windows.glow.guide.desktop.body.micdenied" : "windows.glow.guide.desktop.body"));
  body.className = "glow-guide-body";

  const grid = document.createElement("div");
  grid.className = "glow-guide-grid";

  interface TileRunner {
    scene: GuideSceneHandle;
    stage: HTMLDivElement;
    button: HTMLButtonElement;
    elapsed: number;
  }

  const runners: TileRunner[] = GLOW_GUIDE_TILE_KEYS.map((item) => {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "glow-guide-tile";
    btn.dataset.scene = item.scene;
    const stage = document.createElement("div");
    stage.className = "glow-guide-stage";
    const scene = createGuideScene(item.scene, { dark, micRefused: micDenied });
    stage.append(scene.svg);
    const tileTitle = text("span", t(item.title));
    tileTitle.className = "glow-guide-tile-title";
    const tileCaption = text("span", t(item.caption));
    tileCaption.className = "glow-guide-tile-caption";
    btn.append(stage, tileTitle, tileCaption);
    grid.append(btn);
    return { scene, stage, button: btn, elapsed: 0 };
  });

  if (runners.length > 0 && !reducedMotion) {
    runners[activeIdx].elapsed = INITIAL_MOUNT_OFFSET * runners[activeIdx].scene.dur;
  }

  const footer = document.createElement("div");
  footer.className = "glow-guide-footer-notes";
  footer.append(
    text("p", t("windows.glow.guide.footer.shortcuts.desktop")),
    text("p", t("windows.glow.guide.footer.desktop")),
  );
  scrollBody.append(body, grid, footer);

  const shouldRunLoop = (): boolean =>
    !disposed &&
    !closed &&
    dialog.isConnected &&
    dialog.hasAttribute("open") &&
    !windowHiddenOrMinimized() &&
    !reducedMotion &&
    !userPaused;

  const stopLoop = (): void => {
    if (rafId !== null) {
      cancelAnimationFrame(rafId);
      rafId = null;
    }
    lastFrameTs = null;
  };

  const renderTile = (i: number): void => {
    const r = runners[i];
    const isStatic = reducedMotion || i !== activeIdx;
    const normT = (r.elapsed % r.scene.dur) / r.scene.dur;
    r.scene.update(normT, isStatic);
  };

  const syncPauseBtn = (): void => {
    const paused = reducedMotion || userPaused;
    pauseBtn.hidden = reducedMotion;
    pauseBtn.setAttribute("aria-pressed", paused ? "true" : "false");
    const label = t(paused ? "windows.glow.guide.motion.play.a11y" : "windows.glow.guide.motion.pause.a11y");
    pauseBtn.setAttribute("aria-label", label);
    pauseBtn.title = label;
    pauseDisc.replaceChildren(createPauseIconSvg(paused));
  };

  const syncMotion = (): void => {
    for (let i = 0; i < runners.length; i += 1) {
      const isActive = !reducedMotion && i === activeIdx;
      runners[i].button.setAttribute("data-active", isActive ? "true" : "false");
      runners[i].button.setAttribute("aria-pressed", isActive ? "true" : "false");
      renderTile(i);
    }
  };

  const step = (ts: number): void => {
    rafId = null;
    if (!dialog.isConnected || !dialog.hasAttribute("open")) {
      cleanup();
      return;
    }
    if (!shouldRunLoop()) {
      lastFrameTs = null;
      return;
    }
    if (lastFrameTs !== null) {
      const rawDt = ts - lastFrameTs;
      if (Number.isFinite(rawDt) && rawDt > 0) {
        const dt = Math.min(rawDt, MAX_FRAME_DT_MS);
        const active = runners[activeIdx];
        active.elapsed = (active.elapsed + dt) % active.scene.dur;
        renderTile(activeIdx);
      }
    }
    lastFrameTs = ts;
    if (shouldRunLoop()) {
      rafId = requestAnimationFrame(step);
    }
  };

  const syncLoop = (): void => {
    if (shouldRunLoop()) {
      if (rafId === null) {
        lastFrameTs = null;
        rafId = requestAnimationFrame(step);
      }
    } else {
      stopLoop();
    }
  };

  const onVisibilityChange = (): void => {
    lastFrameTs = null;
    syncLoop();
  };

  const onReducedChange = (): void => {
    reducedMotion = reducedMql?.matches ?? false;
    if (reducedMotion && document.activeElement === pauseBtn) {
      cta.focus();
    }
    syncPauseBtn();
    syncMotion();
    syncLoop();
  };

  const onDarkChange = (): void => {
    dark = darkMql?.matches ?? false;
    for (let i = 0; i < runners.length; i += 1) {
      const next = createGuideScene(GLOW_GUIDE_TILE_KEYS[i].scene, { dark, micRefused: micDenied });
      runners[i].scene = next;
      runners[i].stage.replaceChildren(next.svg);
    }
    syncMotion();
  };

  const cleanup = (): void => {
    if (disposed) return;
    disposed = true;
    stopLoop();
    document.removeEventListener("visibilitychange", onVisibilityChange);
    reducedMql?.removeEventListener("change", onReducedChange);
    darkMql?.removeEventListener("change", onDarkChange);
    if (syncGlowGuideLoop === syncLoop) {
      syncGlowGuideLoop = null;
    }
    if (disposeGlowGuideDialog === cleanup) {
      disposeGlowGuideDialog = null;
    }
  };
  disposeGlowGuideDialog?.();
  disposeGlowGuideDialog = cleanup;
  syncGlowGuideLoop = syncLoop;

  runners.forEach((runner, i) => {
    runner.button.addEventListener("click", () => {
      activeIdx = i;
      runner.elapsed = 0;
      if (!reducedMotion) userPaused = false;
      lastFrameTs = null;
      syncPauseBtn();
      syncMotion();
      syncLoop();
    });
    runner.button.addEventListener("pointerenter", (event) => {
      if ((event as PointerEvent).pointerType !== "mouse") return;
      activeIdx = i;
      runner.elapsed = 0;
      lastFrameTs = null;
      syncMotion();
      syncLoop();
    });
  });

  pauseBtn.addEventListener("click", () => {
    if (reducedMotion) return;
    userPaused = !userPaused;
    lastFrameTs = null;
    syncPauseBtn();
    syncMotion();
    syncLoop();
  });

  const closeDialog = (): void => {
    if (closed) return;
    closed = true;
    cleanup();
    if (typeof dialog.close === "function") {
      try {
        dialog.close();
        return;
      } catch {
        // Fallback for non-modal / jsdom dialogs.
      }
    }
    dialog.removeAttribute("open");
    dialog.dispatchEvent(new Event("close"));
  };

  const actions = document.createElement("div");
  actions.className = "glow-guide-actions";
  const cta = document.createElement("button");
  cta.type = "button";
  cta.className = "glow-guide-cta";
  cta.textContent = t("windows.glow.guide.desktop.cta");
  cta.onclick = () => closeDialog();
  actions.append(cta);

  dialog.append(header, scrollBody, actions);
  dialog.addEventListener("keydown", (event) => {
    if (event.key === "Escape") {
      event.preventDefault();
      closeDialog();
    } else if (event.key === "Enter" && !(event.target instanceof Element && event.target.closest("button"))) {
      event.preventDefault();
      closeDialog();
    }
  });
  dialog.addEventListener("close", () => {
    closed = true;
    cleanup();
    dialog.remove();
    if (trigger?.isConnected) {
      trigger.focus();
    } else {
      root.querySelector<HTMLElement>("#glow-guide-button")?.focus();
    }
  }, { once: true });

  document.addEventListener("visibilitychange", onVisibilityChange);
  reducedMql?.addEventListener("change", onReducedChange);
  darkMql?.addEventListener("change", onDarkChange);

  syncPauseBtn();
  syncMotion();

  document.body.append(dialog);
  if (typeof dialog.showModal === "function") {
    dialog.showModal();
  } else {
    dialog.setAttribute("open", "");
  }
  syncLoop();
  cta.focus();
}

type GlowDevices = { devices: MicDeviceRef[] | null; denied: boolean };
let glowDevices: GlowDevices | undefined;

async function refreshGlowDevices(): Promise<void> {
  const devices = await invoke<GlowDevices>("glow_devices").catch(() => ({ devices: null, denied: false }));
  if (JSON.stringify(devices) !== JSON.stringify(glowDevices)) {
    glowDevices = devices;
    if (deskRow === "glow") requestRerender();
  }
}

function glowSettings(view: GlowView, dump: HealthDump): HTMLElement {
  const body = document.createElement("div");
  body.className = "glow-options";
  const settings = view.settings;
  const saveFailure = helpCaption(t("windows.glow.settings.savefailed"));
  saveFailure.classList.add("glow-save-failure");
  saveFailure.style.color = "var(--danger)";
  saveFailure.setAttribute("role", "alert");
  const save = (patch: Partial<GlowSettings>) => {
    if (currentGlow(latestHealth)?.binding !== view.binding) return;
    const next = { ...currentGlow(latestHealth)!.settings, ...patch };
    void invoke("glow_settings", { settings: next }).then(() => {
      saveFailure.remove();
      void refreshGlow();
      if (patch.shortcut) window.setTimeout(() => void refreshGlow(), 500);
    }).catch(() => {
      const group = patch.scene ? scene : patch.shortcut ? shortcut : "mic" in patch ? inputs : response;
      group.append(saveFailure);
      picker.value = settings.mic?.id ?? "";
      slider.value = String(settings.sensitivity);
      reflect();
    });
  };
  if (!view.ready) {
    const band = document.createElement("div");
    band.className = "glow-band";
    band.append(helpCaption(t("windows.glow.state.notready")));
    if (view.network) {
      const retryWrap = document.createElement("div");
      retryWrap.className = "glow-inline-action";
      retryWrap.append(actionButton(t("windows.glow.state.notready.retry"), undefined, true, () => openGlow(true)));
      band.append(retryWrap);
    }
    body.append(band);
  }
  const scene = section(t("windows.glow.settings.scene.heading"));
  const cards = document.createElement("div");
  cards.className = "glow-scenes";
  for (const name of ["stars", "garden"] as const) {
    const card = document.createElement("button");
    card.type = "button";
    card.id = "glow-" + name;
    card.dataset.scene = name;
    card.setAttribute("aria-pressed", String(settings.scene === name));
    card.textContent = name === "stars" ? t("windows.glow.settings.scene.stars") : t("windows.glow.settings.scene.garden");
    card.onclick = () => save({ scene: name });
    cards.append(card);
  }
  scene.append(cards);
  const response = section(t("windows.glow.settings.sensitivity.heading"));
  const sliderRow = document.createElement("div");
  sliderRow.className = "glow-sensitivity-row";
  const slider = document.createElement("input");
  slider.id = "glow-sensitivity";
  slider.type = "range";
  slider.min = "0.5";
  slider.max = "8";
  slider.step = "0.1";
  slider.value = String(settings.sensitivity);
  slider.setAttribute("aria-label", t("windows.glow.settings.sensitivity.heading"));
  const amount = document.createElement("output");
  const reset = actionButton(t("windows.glow.settings.sensitivity.reset"), undefined, true, () => save({ sensitivity: 3 }), false, "standard");
  const reflect = () => {
    amount.value = number(Number(slider.value)) + "×";
    slider.setAttribute("aria-valuetext", amount.value);
    reset.hidden = Number(slider.value) === 3;
  };
  reflect();
  slider.oninput = reflect;
  slider.onchange = () => save({ sensitivity: Number(slider.value) });
  sliderRow.append(slider, amount, reset);
  response.append(sliderRow, helpCaption(t("windows.glow.settings.sensitivity.help")));
  const inputs = section(t("windows.glow.settings.inputs.heading"));
  const picker = document.createElement("select");
  picker.classList.add("fluent-control", "glow-select");
  picker.id = "glow-microphone";
  const micDevices = glowDevices?.devices ?? [];
  picker.disabled = !glowDevices?.devices;
  picker.setAttribute("aria-label", t("windows.glow.settings.mic.label"));
  picker.add(new Option(t("windows.glow.settings.mic.default"), ""));
  for (const mic of micDevices) picker.add(new Option(mic.name, mic.id));
  if (settings.mic && !micDevices.some((d) => d.id === settings.mic?.id)) {
    const name = settings.mic.name;
    picker.add(new Option(picker.disabled ? name : t("windows.glow.settings.mic.selectedmissing", { name }), settings.mic.id));
  }
  picker.value = settings.mic?.id ?? "";
  picker.onchange = () => save({ mic: micDevices.find((d) => d.id === picker.value) ?? null });
  const micRow = valueRow(t("windows.glow.settings.mic.label"), picker);
  micRow.style.gridTemplateColumns = "fit-content(132px) minmax(0, 1fr)";
  inputs.append(micRow);
  const micDenied = glowDevices?.denied || isAccessDenied(sourceByKind(dump, "mic"));
  if (micDenied) {
    inputs.append(helpCaption(t("windows.glow.settings.mic.denied")));
    const openOsWrap = document.createElement("div");
    openOsWrap.className = "glow-inline-action";
    openOsWrap.append(actionButton(t("windows.glow.settings.openossettings"), undefined, true,
      () => void invoke("open_microphone_privacy_settings")));
    inputs.append(openOsWrap);
  } else if (glowDevices?.devices === null) {
    inputs.append(helpCaption(t("windows.glow.settings.mic.listfailed")));
  } else if (glowDevices && !micDevices.length) inputs.append(helpCaption(t("windows.glow.settings.mic.none")));

  const shortcut = section(t("windows.glow.settings.shortcut.heading"));
  const combo = settings.shortcut;
  const comboText = hotkeyHasCombo(combo) ? hotkeyComboString(combo) : "";
  const key = document.createElement("button");
  key.type = "button";
  key.classList.add("fluent-control", "glow-shortcut");
  key.id = "glow-shortcut";
  let capturing = false;
  const renderShortcutIdle = () => {
    capturing = false;
    key.onkeydown = null;
    key.dataset.capturing = "false";
    key.replaceChildren();
    if (comboText) {
      const kbd = text("span", comboText);
      kbd.className = "glow-shortcut-combo";
      const hint = text("span", t("windows.ui.change"));
      hint.className = "glow-shortcut-hint";
      key.append(kbd, hint);
    } else {
      const lead = text("span", t("windows.ui.clickthenpressyourshortcut"));
      lead.className = "glow-shortcut-placeholder";
      const hint = text("span", t("windows.ui.set"));
      hint.className = "glow-shortcut-set";
      key.append(lead, hint);
    }
  };
  const renderShortcutCapturing = () => {
    capturing = true;
    key.dataset.capturing = "true";
    key.replaceChildren();
    const lead = text("span", t("windows.ui.pressyourshortcut"));
    lead.className = "glow-shortcut-prompt";
    const hint = text("span", t("windows.ui.esctocancel"));
    hint.className = "glow-shortcut-hint";
    key.append(lead, hint);
    key.onkeydown = (event) => {
      event.preventDefault();
      event.stopPropagation();
      if (event.key === "Escape") {
        renderShortcutIdle();
        key.blur();
        return;
      }
      const vk = vkFromKeydown(event);
      if (vk && (event.ctrlKey || event.altKey || event.shiftKey || event.metaKey)) {
        save({ shortcut: { enabled: true, ctrl: event.ctrlKey, alt: event.altKey, shift: event.shiftKey, win: event.metaKey, vk } });
        renderShortcutIdle();
        key.blur();
      }
    };
  };
  renderShortcutIdle();
  key.onclick = () => {
    if (capturing) {
      renderShortcutIdle();
    } else {
      renderShortcutCapturing();
    }
  };
  key.onblur = () => {
    if (capturing) renderShortcutIdle();
  };
  const [statusText, statusColor] = hotkeyStatusDisplay(view.shortcut);
  const statusEl = microCaption(statusText);
  statusEl.classList.add("glow-shortcut-status");
  statusEl.style.color = statusColor;
  statusEl.style.marginTop = "8px";
  shortcut.append(helpCaption(t("windows.glow.settings.shortcut.help")), key, statusEl);
  if (hotkeyHasCombo(combo)) {
    const clearWrap = document.createElement("div");
    clearWrap.className = "glow-inline-action";
    clearWrap.append(actionButton(t("windows.ui.textcontent4"), undefined, true,
      () => save({ shortcut: { enabled: false, ctrl: false, alt: false, shift: false, win: false, vk: 0 } }), false, "standard"));
    shortcut.append(clearWrap);
  }
  const footer = document.createElement("div");
  footer.className = "glow-footer";
  const guideButton = actionButton(t("windows.glow.settings.guide.button"), undefined, true, () => showGlowGuideDialog(micDenied, guideButton), false, "standard");
  guideButton.id = "glow-guide-button";
  footer.append(guideButton);
  body.append(scene, response, inputs, shortcut, footer);
  return body;
}

function deskShelfBody(dump: HealthDump): HTMLElement | null {
  if (deskRow === "glow") {
    if (latestGlow) return glowSettings(latestGlow, dump);
  }
  if (deskRow === "journal") {
    if (localMode(dump)) return renderUnpairedJournalDoors(dump);
    return renderRouteContent("journal", dump);
  }
  if (deskRow === "thisPc") {
    const body = document.createElement("div");
    const history = historyDoorSettings();
    if (history) body.append(history);
    body.append(latestHotkey ? renderHotkeySection(latestHotkey) : loadingCaption());
    const location = document.createElement("div");
    location.append(storageRow(latestStorage));
    body.append(location, renderStartAtLoginControl(dump));
    return body;
  }
  if (deskRow === "updates") return latestUpdate ? renderUpdatesSection(latestUpdate) : loadingCaption();
  if (deskRow === "help") {
    const body = renderRouteContent("help", dump);
    const actions = document.createElement("div");
    actions.style.display = "flex";
    actions.style.flexWrap = "wrap";
    actions.style.gap = "8px";
    actions.append(
      actionButton(t("windows.desktop.shared.settings.gethelp"), undefined, true, () => void invoke("open_help")),
      actionButton(t("windows.desktop.shared.settings.reportaproblem"), undefined, true, () => void invoke("open_support_report")),
    );
    body.append(actions);
    return body;
  }
  return null;
}

function deskPaneTitle(): string {
  if (deskRow === "glow") return t("windows.glow.settings.title");
  if (deskRow === "journal") return t("windows.desktop.shared.copy.setupjournalcardheading");
  if (deskRow === "thisPc") return t("windows.ui.thispc");
  if (deskRow === "updates") return t("windows.desktop.shared.settings.updates");
  if (deskRow === "help") return t("windows.desktop.shared.settings.help");
  if (deskPane === "status") return t("windows.ui.status");
  if (deskPane === "technical") return t("windows.desktop.shared.copy.technicaldetails");
  if (deskPane === "addMore") return t("windows.ui.addmore");
  if (deskPane === "screenLeftOut") return t("windows.ui.leftout");
  return deskSourceName(deskPane);
}

function deskBadges(dump: HealthDump, journal: JournalPillInput) {
  return shelfBadges({
    unknownJournal: (dump.sync.unknown_journals?.length ?? 0) > 0,
    journalOffline: journal.offline,
    shortcutNeedsRepair: latestHotkey?.registration === "combo_taken" || latestHotkey?.registration === "failed",
    updateAvailable: latestUpdate?.notice != null,
  });
}

function renderDesktopShell(dump: HealthDump): HTMLElement {
  const glow = currentGlow(dump);
  if (deskRow === "glow" && !glow) deskRow = "home";
  ensureShellCss();
  const width = widthClass(window.innerWidth || 1180);
  const saveFailed = Boolean(
    (dump.setup?.failed_sources && dump.setup.failed_sources.length > 0) ||
      dump.setup?.desktop_activity_through_pause_save_failed ||
      dump.setup?.desktop_activity_window_titles_save_failed ||
      dump.setup?.desktop_activity_page_addresses_save_failed,
  );
  const retry = saveFailed
    ? actionButton(t("windows.desktop.shared.settings.textcontent"), ids["settings.sources.saveRetry"], true, () => {
        void invoke("retry_save").then(() => retryHealth());
      })
    : null;
  const unread =
    dump.setup?.setup_read_failed === true
      ? (() => {
          const notice = text("div", savedChoicesUnread);
          notice.classList.add("save-failure");
          return notice;
        })()
      : null;
  const journal = deskJournalInput(dump);
  const { lead, pill, pillKind } = journalStatus(journal);
  const allTiles = deskTilesFor(dump);
  if (
    deskRow === "home" &&
    (deskPane === "claude_code" || deskPane === "codex") &&
    !allTiles.some((tile) => tile.id === deskPane)
  ) {
    deskPane = "status";
    deskPhonePane = false;
  }
  const partition = partitionHomeDeck(allTiles);
  const tiles = homeVisibleTiles(dump, partition.visibleTiles);
  const quietTiles = deskQuietItemsFor(partition.quietTiles);
  const hidePageVerdict =
    deskRow === "home" &&
    ((deskPane === "screenshots" && isUnpairedNeverEnabledScreenshots(dump)) ||
      (deskPane === "folders" && isUnpairedNeverEnabledFolders(dump)));
  const pageTile =
    !hidePageVerdict &&
    deskRow === "home" &&
    (deskPane === "audio" ||
      deskPane === "screen" ||
      deskPane === "browsers" ||
      deskPane === "obsidian" ||
      deskPane === "screenshots" ||
      deskPane === "folders" ||
      deskPane === "claude_code" ||
      deskPane === "codex")
      ? allTiles.find((tile) => tile.id === deskPane) ?? null
      : null;
  const journalStage = openHomeJournalStage(dump);
  const waitingStage = localMode(dump) && journal.waiting > 0;
  const statusOpen = deskRow === "home" && deskPane === "status" && !homeShowsPairing(dump) && !journalStage;
  const waitingSources =
    statusOpen && (isPairedAndConfirmed(dump) || localMode(dump))
      ? deskWaitingSources(dump)
      : [];
  const view: DeskView = {
    glow: glow ?? undefined,
    width,
    row: deskRow,
    shelfOpen: deskShelfOpen,
    phoneShowsPane: width === "phone" && deskRow === "home" && deskPhonePane,
    greeting: greeting(new Date().getHours()),
    pill,
    showJournalFoot: !localMode(dump),
    journalName: deskJournalName(dump),
    journalChips: deskJournalChips(dump),
    pausedLine: deskPausedLine(dump),
    badges: deskBadges(dump, journal),
    tiles,
    quietTiles,
    quietOpen: deskQuietOpen,
    rows: deskStatusRows(dump, journal.importsReadyToReview ?? 0),
    paneTitle: journalStage ? t("windows.desktop.shared.copy.setupjournalcardheading") : deskPaneTitle(),
    titleGlyph: deskTitleGlyph(),
    paneIsStatus: statusOpen,
    paneClosable: !statusOpen && !(journalStage && localMode(dump)) && !(homeShowsPairing(dump) && deskPane === "status"),
    connected: pillKind === "connected",
    pillKind,
    leadHeadline: lead.headline || pill,
    leadLines: localMode(dump)
      ? [t("windows.local.wait")]
      : lead.lines,
    leadIsCount: Boolean(lead.leadIsCount),
    leadSyncingPulse: Boolean(lead.syncingPulse),
    waitingSources,
    kept: statusOpen ? deskKept(dump) : null,
    facts: deskFacts(dump),
    showConnect:
      statusOpen && (dump.sync.pairing.phase === "not_paired" || dump.sync.pairing.phase === "failed"),
    showTechnical: statusOpen,
    shelfPage: deskRow !== "home",
    pageVerdict: pageTile
      ? {
          id: pageTile.id,
          word: pageTile.word,
          switchOn: pageTile.switchOn,
          switchDisabled: pageTile.switchDisabled,
          switchId: pageTile.switchId,
          switchLabel: pageTile.switchLabel,
        }
      : null,
  };
  const shell = renderDesk(
    view,
    {
      journalWaiting: waitingStage ? renderJournalWaitingRow(journal.waiting) : undefined,
      // The row above the tiles has the main button while memories wait.
      deckJournalChoices: localMode(dump) ? journalChoices(openConnect, "compact-home", !waitingStage) : undefined,
      journalChoices: statusOpen && localMode(dump) ? journalChoices(openConnect, "gate") : undefined,
      notice: dump.setup?.notice_dismissed ? null : renderSourcesNotice(dump),
      unread,
      saveRetry: retry,
      pauseFailure: pauseSaveFailure(dump),
      discoveryCard: deskRow === "home" ? renderObsidianDiscoveryCard(dump) : null,
      remoteCard: deskRow === "home" && deskPane === "obsidian" && remoteAtRest() && visibleRemotes(dump).length
        ? remoteCard(visibleRemotes(dump)) : null,
      paneExtra: deskPaneExtra(dump),
      shelfBody: deskShelfBody(dump),
    },
    {
      onShelf: (row) => {
        if (deskRow === "journal" && row !== "journal") pairInputError = null;
        deskRow = row;
        if (row === "glow" && glow) void refreshGlowDevices();
        deskShelfOpen = false;
        if (row === "home") {
          unpairedStatusRequested = false;
          deskPhonePane = deskPane !== "status";
        }
        rerender();
      },
      onShelfToggle: () => {
        deskShelfOpen = !deskShelfOpen;
        rerender();
      },
      onBackHome: () => {
        if (deskRow === "journal") pairInputError = null;
        deskRow = "home";
        deskPane = "status";
        deskPhonePane = false;
        deskShelfOpen = false;
        unpairedStatusRequested = false;
        addMoreOpenError = null;
        rerender();
      },
      onPill: () => {
        deskRow = "home";
        deskPane = "status";
        unpairedStatusRequested = true;
        deskPhonePane = width === "phone";
        rerender();
      },
      onResume: () => {
        void invoke("resume").then(() => retryHealth());
      },
      onClosePane: closeHomePane,
      onTechnical: () => {
        deskRow = "home";
        deskPane = "technical";
        deskPhonePane = true;
        deskShelfOpen = false;
        quarantinedConfirmName = null;
        quarantinedRemoveFailedName = null;
        rerender();
        void refreshQuarantinedSegments();
      },
      onTile: (id) => (isTileCardId(id) ? openPinnedTile(id) : openDeskSource(id)),
      onSwitch: (id, on) => onDeskSwitch(id, on),
      onStatus: (id) => openDeskSource(id),
      onQuietToggle: () => {
        deskQuietOpen = !deskQuietOpen;
        rerender();
      },
      arrange: deskRow === "home" && tilesLit(latestTiles, pairedBinding(dump)) ? deckArrangeActions() : undefined,
    },
  );
  if (view.row === "home") shell.dataset.detail = deskPane;
  return shell;
}

function renderSettingsShell(dump: HealthDump): HTMLElement {
  const shell = document.createElement("div");
  shell.classList.add("settings-shell");
  shell.dataset.paneOpen = "false";

  const scrim = document.createElement("div");
  scrim.classList.add("settings-scrim");

  shell.append(scrim, renderRail(), renderPane(dump));
  return shell;
}

function settingsShowsSetupFrame(dump: HealthDump): boolean {
  return activeRoute === "home" && dump.setup?.sequence_enabled === true && dump.setup.wizard !== "done";
}

// The sun arc behind the setup frame, drawn by the journal's own engine (./brand/sunarc.js).
// It lives outside #app, which every health update rebuilds, and is torn down (its clock and
// listeners stopped) whenever the frame is not showing.
interface SunFrame {
  ground?: string;
  glow?: { x: number; y: number; r: number; a: number; color: string } | null;
  halo?: { x: number; y: number; r: number; a: number; color: string } | null;
}
interface SunArcInstance {
  teardown(): void;
  getFrame?: () => SunFrame | null;
}
let setupSun: SunArcInstance | null = null;

function syncSetupSun(framed: boolean): void {
  let ground = document.getElementById("setup-sun");
  if (setupSun && (!framed || !ground?.isConnected)) {
    setupSun.teardown();
    setupSun = null;
    captionWatch?.disconnect();
    captionWatch = null;
    resetCaptionReport();
    if (ground) ground.hidden = true;
  }
  if (!framed || setupSun) return;
  const engine = (window as unknown as { SunArc?: { mount(el: HTMLElement): SunArcInstance | null } }).SunArc;
  if (!engine || !root.parentNode) return;
  if (!ground) {
    ground = document.createElement("div");
    ground.id = "setup-sun";
    ground.setAttribute("aria-hidden", "true");
    root.before(ground);
  }
  ground.hidden = false;
  setupSun = engine.mount(ground);
  if (!setupSun) {
    ground.hidden = true;
    return;
  }
  watchCaption(ground);
}

function canPatchHomeDeskStructure(shell: HTMLElement, dump: HealthDump): boolean {
  const glow = currentGlow(dump);
  if (Boolean(glow) !== (shell.dataset.glow === "available") ||
      Boolean(glow?.failure) !== Boolean(shell.querySelector(".glow-failure"))) return false;
  const width = widthClass(window.innerWidth || 1180);
  const phoneShowsPane = width === "phone" && deskPhonePane;
  if (
    shell.dataset.width !== width ||
    shell.dataset.row !== "home" ||
    shell.dataset.shelf !== (deskShelfOpen ? "open" : "closed") ||
    shell.dataset.page !== (phoneShowsPane ? "pane" : "deck")
  ) {
    return false;
  }
  if ((shell.querySelector<HTMLElement>("[data-pause-save-error]")?.dataset.pauseSaveError ?? null)
      !== (dump.pause_save_error ?? null)) return false;
  const wantsPaused = deskPausedLine(dump) !== null;
  if (wantsPaused !== (shell.querySelector(".desk-paused") !== null)) return false;
  const wantsNotice = !dump.setup?.notice_dismissed;
  if (wantsNotice !== (shell.querySelector(`[data-automation-id="${ids["settings.home.sourcesNotice"]}"]`) !== null)) {
    return false;
  }
  const wantsUnread = dump.setup?.setup_read_failed === true;
  if (wantsUnread !== (shell.querySelector(".save-failure") !== null)) return false;
  const wantsSaveRetry = Boolean(
    (dump.setup?.failed_sources && dump.setup.failed_sources.length > 0) ||
      dump.setup?.desktop_activity_through_pause_save_failed ||
      dump.setup?.desktop_activity_window_titles_save_failed ||
      dump.setup?.desktop_activity_page_addresses_save_failed,
  );
  if (wantsSaveRetry !== (shell.querySelector(`[data-automation-id="${ids["settings.sources.saveRetry"]}"]`) !== null)) {
    return false;
  }
  const grid = shell.querySelector<HTMLElement>(".desk-grid");
  if (Boolean(grid?.dataset.arrange) !== tilesLit(latestTiles, pairedBinding(dump))) return false;
  const wantsJournalFoot = !localMode(dump);
  if (wantsJournalFoot !== (shell.querySelector(".desk-journal") !== null)) return false;
  const wantsDeckJournalChoices = localMode(dump) && width === "phone" && !phoneShowsPane;
  if (wantsDeckJournalChoices !== (shell.querySelector(".desk-deck > .journal-choices") !== null)) return false;
  const partition = partitionHomeDeck(deskTilesFor(dump));
  const renderedTileIds = [...shell.querySelectorAll<HTMLElement>(".desk-tile[data-tile]")]
    .map((el) => el.dataset.tile ?? "");
  const desiredTileIds = homeVisibleTiles(dump, partition.visibleTiles).map((tile) => tile.id);
  if (
    renderedTileIds.length !== desiredTileIds.length ||
    renderedTileIds.some((id, idx) => id !== desiredTileIds[idx])
  ) {
    return false;
  }
  const quietToggle = shell.querySelector<HTMLButtonElement>(".desk-quiet-toggle");
  const wantsQuiet = partition.quietTiles.length > 0;
  if (wantsQuiet !== (quietToggle !== null)) return false;
  if (wantsQuiet && quietToggle) {
    if ((quietToggle.getAttribute("aria-expanded") === "true") !== deskQuietOpen) return false;
    const pausedQuietCount = partition.quietTiles.filter((tile) => tile.word === "paused").length;
    const desiredQuietState =
      pausedQuietCount === partition.quietTiles.length
        ? "paused"
        : pausedQuietCount === 0
          ? "running"
          : "mixed";
    if (quietToggle.dataset.quietState !== desiredQuietState) return false;
    if (quietToggle.dataset.quietCount !== String(partition.quietTiles.length)) return false;
    if (quietToggle.dataset.quietPaused !== String(pausedQuietCount)) return false;
    const renderedQuietIds = [...shell.querySelectorAll<HTMLElement>("[data-quiet-source]")]
      .map((el) => el.dataset.quietSource ?? "");
    const desiredQuietIds = deskQuietOpen ? partition.quietTiles.map((tile) => tile.id) : [];
    if (
      renderedQuietIds.length !== desiredQuietIds.length ||
      renderedQuietIds.some((id, idx) => id !== desiredQuietIds[idx])
    ) {
      return false;
    }
  }
  const wantsDiscovery = shouldShowObsidianDiscovery({
    obsidianState: latestObsidian?.state ?? null,
    obsidianVault: latestObsidian?.vault ?? null,
    obsidianArmed: obsidianWantsFolder,
    foundCount: obsidianFound.length,
    remoteCount: visibleRemotes(dump).length,
    remotesReady: remotesReadyFor(dump),
    dismissed: isObsidianDiscoveryDismissed(),
  });
  if (wantsDiscovery !== (shell.querySelector(".desk-discovery-card") !== null)) return false;
  return true;
}

function canPatchImportDesk(dump: HealthDump): HTMLElement | null {
  if (startupDestination !== null) return null;
  if (dedicatedConnectActive(dump)) return null;
  if (!showsDesktopShell(dump)) return null;
  if (deskRow !== "home" || deskPane !== "import") return null;
  if (!importPageRoot?.isConnected || !root.contains(importPageRoot)) return null;
  const shell = root.querySelector<HTMLElement>(".desk-shell");
  if (!shell || !canPatchHomeDeskStructure(shell, dump)) return null;
  return shell;
}

function canPatchAddMoreDesk(dump: HealthDump): HTMLElement | null {
  if (startupDestination !== null) return null;
  if (dedicatedConnectActive(dump)) return null;
  if (!showsDesktopShell(dump)) return null;
  if (deskRow !== "home" || deskPane !== "addMore") return null;
  if (!addMoreRoot?.isConnected || !root.contains(addMoreRoot)) return null;
  const shell = root.querySelector<HTMLElement>(".desk-shell");
  if (!shell || !canPatchHomeDeskStructure(shell, dump)) return null;
  return shell;
}

function patchHomeDeskChrome(shell: HTMLElement, dump: HealthDump): void {
  ensureShellCss();
  ensureLiveRegion();
  const journal = deskJournalInput(dump);
  const { pill, pillKind } = journalStatus(journal);
  patchDeskBadges(shell, deskBadges(dump, journal));
  patchDeskPill(shell, { pill, connected: pillKind === "connected", pillKind });
  const greetingEl = shell.querySelector<HTMLElement>(".desk-greeting");
  const nextGreeting = greeting(new Date().getHours());
  if (greetingEl && greetingEl.textContent !== nextGreeting) greetingEl.textContent = nextGreeting;
  const pausedEl = shell.querySelector<HTMLElement>(".desk-paused");
  const pausedLine = deskPausedLine(dump);
  if (pausedEl && pausedLine && pausedEl.textContent !== pausedLine) pausedEl.textContent = pausedLine;
  const partition = partitionHomeDeck(deskTilesFor(dump));
  const tileSwitchActions = { onSwitch: (id: string, on: boolean) => onDeskSwitch(id, on) };
  for (const tile of homeVisibleTiles(dump, partition.visibleTiles)) {
    patchDeskTile(shell, tile, tileSwitchActions);
  }
  patchDeskJournalFoot(shell, {
    journalName: deskJournalName(dump),
    journalChips: deskJournalChips(dump),
  });
}

function patchImportDesk(shell: HTMLElement, dump: HealthDump): void {
  if (waitsForPress()) return;
  patchHomeDeskChrome(shell, dump);
  if (importPageRoot) {
    patchImportPage(importPageRoot, dump);
  }
}

function patchAddMoreDesk(shell: HTMLElement, dump: HealthDump): void {
  if (waitsForPress()) return;
  patchHomeDeskChrome(shell, dump);
  if (addMoreRoot) {
    patchAddMorePage(
      addMoreRoot,
      buildAddMoreModel(dump),
      addMoreOpenError,
      addMoreActionsFor(),
    );
  }
}

function renderSettings(dump: HealthDump): void {
  setLatestHealth(dump);
  forgetSavedChoices();
  if (deskRow !== "home" || deskPane !== "import") {
    discoveryImportVisibleCycle = false;
  }
  if (cardMenuOpen() && (!showsDesktopShell(dump) || !tilesLit(latestTiles, pairedBinding(dump)))) {
    closeCardMenu(false);
  }
  resetSourcesCatalogForPairing(dump);
  ensureLiveRegion();
  const patchableImportShell = canPatchImportDesk(dump);
  if (patchableImportShell) {
    patchImportDesk(patchableImportShell, dump);
    syncImportDiscoveryVisibility();
    bindDeskKeys();
    maybeRefreshCounters(dump);
    if (focusDeskPaneTitle) {
      focusDeskPaneTitle = false;
      root.querySelector<HTMLElement>(".desk-pane-title")?.focus();
    }
    return;
  }
  const patchableAddMoreShell = canPatchAddMoreDesk(dump);
  if (patchableAddMoreShell) {
    patchAddMoreDesk(patchableAddMoreShell, dump);
    bindDeskKeys();
    maybeRefreshCounters(dump);
    if (focusDeskPaneTitle) {
      focusDeskPaneTitle = false;
      root.querySelector<HTMLElement>(".desk-pane-title")?.focus();
    }
    return;
  }
  // Navigation may already have changed deskRow and deskPane. Compare the
  // rendered destinations on either side of the rebuild instead.
  const previousDesk = root.querySelector<HTMLElement>(".desk-shell");
  const deckTop = previousDesk?.querySelector<HTMLElement>(".desk-deck")?.scrollTop;
  const logText = logHelp?.querySelector("textarea");
  const logPosition = logText ? [logText.selectionStart, logText.selectionEnd, logText.scrollTop, logText.scrollLeft] : null;
  resetRoot(ids["settings.window.root"]);
  root.style.padding = "0";
  root.style.overflow = "hidden";
  root.style.boxSizing = "border-box";
  if (homeConnectOpen && dump.sync.pairing.phase === "paired") {
    homeConnectOpen = false;
    deskRow = "home";
    deskPane = "status";
    deskPhonePane = false;
  }
  if (welcomeConnectOpen && dump.setup?.wizard === "done") {
    welcomeConnectOpen = false;
    welcomeStarted = false;
    welcomePairedFinalizeAttempted = false;
  }
  if (welcomeConnectOpen && homeShowsPairing(dump)) {
    welcomeConnectOpen = false;
    welcomePairedFinalizeAttempted = false;
  }
  if (homeConnectOpen && homeShowsPairing(dump)) {
    homeConnectOpen = false;
  }
  if (dump.sync.pairing.phase !== "paired") {
    welcomePairedFinalizeAttempted = false;
  }
  if (
    welcomeConnectOpen &&
    dump.setup?.sequence_enabled === true &&
    dump.setup.wizard !== "done" &&
    !homeShowsPairing(dump) &&
    dump.sync.pairing.phase === "paired" &&
    !welcomeSaving &&
    !welcomePairedFinalizeAttempted
  ) {
    welcomePairedFinalizeAttempted = true;
    void enterDesktop("home");
  }
  if (startupDestination) {
    const destination = startupDestination;
    startupDestination = null;
    if (destination === "dashboard-lock") {
      activeRoute = "journal";
      focusPaneTitleOnRender = true;
    } else if (destination === "import" && (standaloneWelcome(dump) || welcomeConnectOpen || canShowWelcomeFromBack(dump))) {
      activeRoute = "home";
      void enterDesktop("import");
    } else if (dump.setup?.sequence_enabled && dump.setup.wizard === "done") {
      activeRoute = "home";
      homeConnectOpen = false;
      deskShelfOpen = false;
      const next = settingsNavigate(destination);
      deskRow = next.row;
      deskPane = next.pane;
      deskPhonePane = next.row !== "home" || next.pane !== "status";
    }
  }
  const showDedicatedConnect = dedicatedConnectActive(dump);
  const showFrame = !showDedicatedConnect && settingsShowsSetupFrame(dump);
  const showCalmWelcome = showFrame && (standaloneWelcome(dump) || canShowWelcomeFromBack(dump));
  const showDesk = !showDedicatedConnect && !showFrame && showsDesktopShell(dump);
  root.classList.remove("desk-about");
  root.append(
    showDedicatedConnect
      ? renderDedicatedConnect(dump, welcomeConnectOpen && dump.setup?.wizard !== "done")
      : showFrame
        ? renderSetupFrame(dump)
        : showDesk
          ? renderDesktopShell(dump)
          : renderSettingsShell(dump),
  );
  syncSetupSun((showFrame && !showCalmWelcome) || showDesk);
  if (showDesk) {
    const binding = pairedBinding(dump);
    const detail = deskRow === "home" && deskPane === "obsidian" && remoteAtRest();
    const bindingChanged = binding !== sourceViewBinding;
    if (previousDesk && deckTop && !bindingChanged) {
      const nextDesk = root.querySelector<HTMLElement>(".desk-shell");
      if (nextDesk && nextDesk.dataset.row === previousDesk.dataset.row &&
          nextDesk.dataset.page === previousDesk.dataset.page &&
          nextDesk.dataset.detail === previousDesk.dataset.detail) {
        // Restore before focus so an explicit target can still scroll into view.
        const deck = nextDesk.querySelector<HTMLElement>(".desk-deck");
        if (deck) deck.scrollTop = deckTop;
      }
    }
    if (bindingChanged) {
      remoteRequest++;
      remoteDevices = [];
      remoteBinding = "";
      if (remotesCheckedBinding !== binding) {
        remotesCheckedBinding = null;
      }
      sourceViewBinding = binding;
    }
    if (binding && (bindingChanged || (detail && !lastOpenDetail))) {
      void refreshRemotes(detail ? "detail" : "focus");
    }
    if (
      binding &&
      (bindingChanged ||
        (sourcesCatalogState === "loading" && sourcesCatalogInFlightBinding !== binding))
    ) {
      void refreshSourcesCatalog(false);
    }
    lastOpenDetail = detail;
    syncImportDiscoveryVisibility();
    bindDeskKeys();
    maybeRefreshCounters(dump);
  }
  if (logText && logPosition) {
    logText.setSelectionRange(logPosition[0], logPosition[1]);
    logText.scrollTop = logPosition[2];
    logText.scrollLeft = logPosition[3];
  }
  // The mark is spoken before the question, the first time its card is on screen.
  // The desk draws a ring only after a keyboard focus, so it does not take one here.
  const unfocusedMarkCard = markCardFocused
    ? null
    : root.querySelector<HTMLElement>(`[data-automation-id="${ids["settings.pairing.markCard"]}"]`);
  if (showDesk) {
    focusPaneTitleOnRender = false;
    if (focusDeskPaneTitle) {
      focusDeskPaneTitle = false;
      root.querySelector<HTMLElement>(".desk-pane-title")?.focus();
    }
  } else if (focusWizardPrimary) {
    focusWizardPrimary = false;
    focusPaneTitleOnRender = false;
    root.querySelector<HTMLElement>(".wizard-step-title")?.focus();
  } else if (unfocusedMarkCard) {
    focusPaneTitleOnRender = false;
    markCardFocused = true;
    unfocusedMarkCard.focus();
  } else if (focusPaneTitleOnRender) {
    focusPaneTitleOnRender = false;
    const target = showFrame
      ? root.querySelector<HTMLElement>(".wizard-step-title")
      : root.querySelector<HTMLElement>(".settings-pane-title");
    target?.focus();
  } else if (dump.sync?.pairing?.phase !== "awaiting_confirmation") {
    markCardFocused = false;
  }
  openJournalPaneForWaitingLink(dump);
}

function renderAbout(dump: HealthDump): void {
  resetRoot(ids["about.window.root"]);
  ensureShellCss();
  root.classList.add("desk-about");
  syncSetupSun(true);
  root.style.padding = "22px";
  root.style.boxSizing = "border-box";

  const title = text("h1", "solstone");
  title.style.margin = "0 0 12px";
  title.style.fontSize = "24px";

  const body1 = text(
    "p",
    t("windows.desktop.shared.about.setupwelcomebody1"),
  );
  const body2 = text("p", t("windows.desktop.shared.copy.setupwelcomebody2"));
  const body3 = text("p", t("windows.desktop.shared.about.opensourcelocalfirst"));
  const body4 = text("p", t("windows.ui.madebysolpbc"));
  for (const body of [body1, body2, body3, body4]) {
    body.style.margin = "0 0 12px";
    body.style.lineHeight = "1.5";
    body.style.color = "var(--fg-subtle)";
  }
  body4.style.margin = "0 0 18px";

  const version = selectable(
    automation(text("div", dump.sync.about_app_line ?? ""), ids["about.version"]),
  );
  version.classList.add("desk-about-version");

  root.append(title, body1, body2, body3, body4, version);

  const jvEl = selectable(
    automation(
      text("div", aboutJournalValue(dump.sync.journal_display_line ?? t("windows.desktop.shared.about.journalunknown"))),
      ids["about.journalVersion"],
    ),
  );
  const journalRow = document.createElement("div");
  journalRow.className = "desk-about-row";
  const journalLabel = text("div", t("windows.ui.journalversion"));
  journalLabel.className = "desk-about-label";
  jvEl.classList.add("desk-about-version");
  journalRow.append(journalLabel, jvEl);
  root.append(journalRow);

  const copy = document.createElement("button");
  copy.type = "button";
  copy.textContent = t("windows.desktop.shared.about.textcontent");
  copy.style.marginTop = "14px";
  copy.style.padding = "7px 12px";
  copy.style.border = "1px solid var(--border)";
  copy.style.borderRadius = "var(--radius-control)";
  copy.style.background = "var(--surface)";
  copy.style.color = "var(--fg)";
  copy.style.cursor = "pointer";
  copy.onclick = async () => {
    try {
      const block = dump.sync.about_block ?? "";
      if (aboutClipboardWriter) {
        await aboutClipboardWriter(block);
      } else {
        await navigator.clipboard.writeText(block);
      }
      copy.textContent = t("windows.ui.copied");
    } catch {
      copy.textContent = t("windows.desktop.shared.about.textcontent2");
    }
  };
  root.append(copy);
}

function nowSecs(): number {
  return Math.floor(Date.now() / 1000);
}

function setLatestHealth(dump: HealthDump | null): void {
  const binding = pairedBinding(latestHealth);
  latestHealth = dump;
  if (dump) trackFirstFill(dump);
  if (dump?.setup?.wizard === "done") rememberWizard(false);
  // Tiles can be read before the first health report says which pairing is
  // live; fetch their icons once it does, or an offline launch keeps letters.
  if (pairedBinding(dump) !== binding) syncTileIcons(latestTiles);
  if (dump?.sync.pairing.phase === "paired" && dump.sync.journal_link === "connected") {
    foundJournalConnectedAt = null;
  }
  if (openProofKind !== "closed" && !proofEligible(openProofKind, dump)) closeProofConsumer();
  healthReceivedAt = dump ? nowSecs() : null;
}

// Mirror of observer_update::last_checked_relative (the Rust-tested canonical
// spec, where the <60s "just now" threshold is pinned). This ticks the live clock.
function lastCheckedRelative(view: UpdateView, secsNow: number): string {
  const checkedAt = view.last_checked_at;
  if (checkedAt == null) {
    if (view.display !== "never_checked") {
      return t("windows.updates.lastcheckedunknown");
    }
    return t("windows.desktop.shared.updates.nevercheckedforupdates");
  }
  const secs = Math.max(0, secsNow - checkedAt);
  if (secs < 60) {
    return t("windows.ui.checkedjustnow");
  }
  if (secs < 3600) {
    const m = Math.floor(secs / 60);
    return t("windows.time.checkedminute", { count: m, display: number(m, { useGrouping: false }) });
  }
  if (secs < 86400) {
    const h = Math.floor(secs / 3600);
    return t("windows.time.checkedhour", { count: h, display: number(h, { useGrouping: false }) });
  }
  const d = Math.floor(secs / 86400);
  return t("windows.time.checkedday", { count: d, display: number(d, { useGrouping: false }) });
}

function updateHeadline(view: UpdateView): string {
  const v = view.available_version ?? "";
  const stagedV = view.downloaded_version ?? "";
  if (view.activity === "installing") {
    return stagedV ? t("windows.ui.installingsolstone", { "v": String(stagedV) }) : t("windows.ui.installing");
  }
  switch (view.display) {
    case "quiet":
      return lastCheckedRelative(view, nowSecs());
    case "never_checked":
      return t("windows.ui.notcheckedforupdatesyet");
    case "up_to_date":
      return t("windows.desktop.shared.copy.settingstabupdatesdonea11y");
    case "checking":
      return t("windows.ui.checkingforupdates");
    case "available":
      return t("windows.ui.solstoneisavailable", { "v": String(v) });
    case "downloading":
      return t("windows.ui.downloadingsolstone", { "v": String(v) });
    case "staged":
      return stagedV ? t("windows.ui.solstoneisreadytoinstall", { "v": String(stagedV) }) : t("windows.ui.solstonereadyinstall");
    case "failed":
      if (view.recovery === "download") {
        return t("windows.ui.couldntdownloadupdate");
      }
      if (view.recovery === "install") {
        return t("windows.ui.couldntinstallupdate");
      }
      return t("windows.ui.couldntcheckforupdates");
    case "failed_with_available":
      if (view.recovery === "download") {
        return t("windows.ui.couldntdownloadsolstone", { "value": String(v) });
      }
      return t("windows.ui.couldntcheckforupdatessolstonewas", { "v": String(v) });
    case "unavailable":
      return t("windows.ui.thisbuildcantupdateitself");
  }
}

function costDeferralText(deferral: "metered" | "roaming" | "restricted" | "unknown"): string {
  switch (deferral) {
    case "metered":
      return t("windows.ui.downloaddeferredmeteredconnection");
    case "roaming":
      return t("windows.ui.downloaddeferredwhileroaming");
    case "restricted":
      return t("windows.ui.backgrounddatauserestricted");
    case "unknown":
      return t("windows.ui.downloaddeferredconnectionstatusunknown");
  }
}

function updateSubtitle(view: UpdateView): string | null {
  if (view.activity === "installing") {
    return t("windows.ui.thisonlytakesamoment");
  }
  if (view.display === "checking" || view.activity === "checking") {
    if (view.downloaded_version) {
      return t("windows.ui.solstonearg0installsthenexttimethesolstoneappsta", { "arg0": String(view.downloaded_version) });
    }
    return null;
  }
  if (view.display === "downloading" || view.activity === "downloading") {
    return null;
  }
  if (view.display === "staged" || view.installs_next_start) {
    let text = t("windows.ui.itinstallsthenexttimethesolstoneappstartsincludi");
    if (view.cost_deferral) {
      text += t("windows.ui.arg0", { "arg0": String(costDeferralText(view.cost_deferral)) });
    }
    if (view.recovery === "check") {
      text += t("windows.ui.thelastcheckforupdatesfailed");
    } else if (view.recovery === "download") {
      text += t("windows.ui.thedownloaddidnotfinish");
    } else if (view.recovery === "install") {
      text += t("windows.ui.theupdatecouldntbeinstalled");
    }
    return text;
  }
  if (view.cost_deferral) {
    return costDeferralText(view.cost_deferral);
  }
  if (view.display === "never_checked") {
    return view.prefs.auto_check
      ? t("windows.ui.automaticchecksareon")
      : t("windows.ui.automaticchecksareoff");
  }
  if (view.display === "unavailable") {
    return t("windows.ui.downloadthelatestfromsolstoneappdownloadwindows");
  }
  return null;
}

function actionButton(
  labelText: string,
  automationId: string | undefined,
  enabled: boolean,
  onClick: () => void,
  busy = false,
  variant: "standard" | "accent" = "accent",
): HTMLButtonElement {
  const effEnabled = enabled && !busy;
  const b = document.createElement("button");
  b.setAttribute("type", "button");
  b.type = "button";
  b.textContent = labelText;
  b.disabled = !effEnabled;
  if (busy) {
    b.setAttribute("aria-busy", "true");
  }
  if (automationId) {
    b.dataset.automationId = automationId;
  }
  const isAccent = variant === "accent";
  b.classList.add(effEnabled ? (isAccent ? "fluent-accent" : "fluent-control") : "fluent-control");
  b.style.fontSize = "13px";
  b.style.padding = "6px 12px";
  b.style.border = effEnabled ? (isAccent ? "1px solid var(--accent)" : "1px solid var(--border)") : "1px solid var(--border)";
  b.style.borderRadius = "var(--radius-control)";
  b.style.background = effEnabled ? (isAccent ? "var(--accent)" : "var(--fill)") : "var(--fill)";
  b.style.color = effEnabled ? (isAccent ? "var(--accent-fg)" : "var(--fg)") : "var(--muted)";
  b.style.cursor = effEnabled ? "pointer" : "default";
  if (effEnabled) {
    b.onclick = onClick;
  }
  return b;
}

function frequencyRow(interval: CheckIntervalKind, enabled: boolean): HTMLElement {
  const row = document.createElement("div");
  row.className = "frequency-row";
  row.style.display = "flex";
  row.style.alignItems = "center";
  row.style.gap = "10px";
  row.style.padding = "6px 0";
  row.style.marginLeft = "26px";

  const labelNode = text("div", t("windows.desktop.shared.updates.howoften"));
  labelNode.style.fontSize = "13px";
  labelNode.style.color = enabled ? "var(--fg-subtle)" : "var(--muted)";

  const sel = document.createElement("select");
  sel.disabled = !enabled;
  sel.dataset.automationId = ids["settings.updates.frequency"];
  sel.setAttribute("aria-label", t("windows.ui.howoftentocheckforupdates"));
  sel.classList.add("fluent-control");
  const options: ReadonlyArray<readonly [CheckIntervalKind, string]> = [
    ["day", t("windows.desktop.shared.updates.everyday")],
    ["week", t("windows.desktop.shared.updates.everyweek")],
    ["month", t("windows.desktop.shared.updates.everymonth")],
  ];
  for (const [val, lbl] of options) {
    const opt = document.createElement("option");
    opt.value = val;
    opt.textContent = lbl;
    if (val === interval) {
      opt.selected = true;
    }
    sel.append(opt);
  }
  sel.style.fontSize = "13px";
  sel.style.padding = "3px 6px";
  sel.style.borderRadius = "var(--radius-control)";
  sel.onchange = () => {
    void invoke("update_set_interval", { interval: sel.value });
  };

  row.append(labelNode, sel);
  return row;
}

// A settings toggle row: checkbox adjacent to its label (the macOS Toggle idiom),
// distinct from valueRow's split label : control grid.
function toggleRow(
  labelText: string,
  automationId: string,
  checked: boolean,
  onChange: (on: boolean) => void,
  busy = false,
): HTMLElement {
  const lab = document.createElement("label");
  lab.style.display = "flex";
  lab.style.alignItems = "center";
  lab.style.gap = "9px";
  lab.style.padding = "6px 0";
  lab.style.fontSize = "13px";
  lab.style.color = "var(--fg)";
  lab.style.cursor = "pointer";

  const box = document.createElement("input");
  box.type = "checkbox";
  box.checked = checked;
  box.disabled = busy;
  if (busy) {
    box.setAttribute("aria-busy", "true");
  }
  box.dataset.automationId = automationId;
  box.style.margin = "0";
  box.onchange = () => onChange(box.checked);

  lab.append(box, text("span", labelText));
  return lab;
}

// A thin update-progress bar: determinate (download percent) or an indeterminate
// sweep while a check/install is in flight, so a wait visibly breathes.
function updateProgressBar(determinate: boolean, pct: number | null): HTMLElement {
  const wrap = document.createElement("div");
  wrap.style.display = "flex";
  wrap.style.alignItems = "center";
  wrap.style.gap = "10px";
  wrap.style.margin = "12px 0 2px";

  const track = document.createElement("div");
  track.style.position = "relative";
  track.style.flex = "1";
  track.style.height = "6px";
  track.style.borderRadius = "3px";
  track.style.background = "var(--fill)";
  track.style.overflow = "hidden";

  const fill = document.createElement("div");
  fill.style.position = "absolute";
  fill.style.top = "0";
  fill.style.bottom = "0";
  fill.style.background = "var(--accent)";
  fill.style.borderRadius = "3px";
  if (determinate) {
    fill.style.left = "0";
    fill.style.width = `${pct ?? 0}%`;
    fill.style.transition = "width .2s";
  } else {
    fill.style.width = "35%";
    fill.style.animation = "update-indeterminate 1.1s ease-in-out infinite";
  }
  track.append(fill);
  wrap.append(track);

  if (determinate) {
    const lbl = text("div", t("windows.ui.arg0x211b8ba1", { "arg0": String(pct ?? 0) }));
    lbl.style.fontSize = "12px";
    lbl.style.color = "var(--fg-subtle)";
    lbl.style.minWidth = "34px";
    lbl.style.textAlign = "right";
    wrap.append(lbl);
  }
  return wrap;
}

// Release notes from the feed, rendered as light markdown (headings + bullets)
// in a quiet card. Carries the settings.updates.notes automation id.
function updateNotesBlock(notes: string): HTMLElement {
  const wrap = document.createElement("div");
  wrap.style.margin = "14px 0 2px";

  const cap = text("div", t("windows.desktop.shared.updates.whatsnew"));
  cap.style.fontSize = "12px";
  cap.style.fontWeight = "600";
  cap.style.color = "var(--fg-subtle)";
  cap.style.margin = "0 0 6px";

  const card = automation(document.createElement("div"), ids["settings.updates.notes"]);
  card.classList.add("scroll-surface");
  card.style.background = "var(--bg-input)";
  card.style.border = "1px solid var(--border-subtle)";
  card.style.borderRadius = "var(--radius-card)";
  card.style.padding = "10px 12px";
  card.style.maxHeight = "150px";
  card.style.overflowY = "auto";

  for (const raw of notes.split("\n")) {
    const line = raw.trim();
    if (!line) {
      const spacer = document.createElement("div");
      spacer.style.height = "5px";
      card.append(spacer);
      continue;
    }
    const heading = /^#{1,3}\s+(.*)$/.exec(line);
    const bullet = /^[-*]\s+(.*)$/.exec(line);
    if (heading) {
      const h = text("div", heading[1]);
      h.style.fontSize = "12.5px";
      h.style.fontWeight = "600";
      h.style.color = "var(--fg)";
      h.style.margin = "6px 0 3px";
      card.append(h);
    } else if (bullet) {
      const row = document.createElement("div");
      row.style.display = "flex";
      row.style.gap = "7px";
      row.style.fontSize = "12.5px";
      row.style.color = "var(--fg-subtle)";
      row.style.lineHeight = "1.45";
      row.style.margin = "2px 0";
      const dot = text("div", "•");
      dot.style.color = "var(--accent)";
      row.append(dot, text("div", bullet[1]));
      card.append(row);
    } else {
      const p = text("div", line);
      p.style.fontSize = "12.5px";
      p.style.color = "var(--fg-subtle)";
      p.style.lineHeight = "1.45";
      p.style.margin = "2px 0";
      card.append(p);
    }
  }
  wrap.append(cap, card, updateNotesOnlineLink());
  return wrap;
}

// The macOS "read the full notes online" affordance (UpdatesCopy.releaseNotesOnlineURL).
// Lives inside the notes block, so it renders only when the feed actually carried
// notes — the same NotesMarkdown the web page renders from the one releases.win.json
// feed — and can therefore never point at an empty release-history page. The webview
// is a sealed renderer with no navigation power: the href mirrors the destination for
// hover/a11y semantics but is never followed (a raw nav would replace the Settings
// shell); the click is handed to the backend, which opens the system browser.
function updateNotesOnlineLink(): HTMLAnchorElement {
  const link = document.createElement("a");
  link.textContent = t("windows.desktop.shared.updates.textcontent");
  link.href = "https://solstone.app/releases/windows";
  link.style.display = "inline-block";
  link.style.margin = "8px 0 0";
  link.style.fontSize = "12.5px";
  link.style.color = "var(--accent)";
  link.style.textDecoration = "none";
  link.style.cursor = "pointer";
  link.onmouseenter = () => {
    link.style.textDecoration = "underline";
  };
  link.onmouseleave = () => {
    link.style.textDecoration = "none";
  };
  link.onclick = (e) => {
    e.preventDefault();
    void invoke("open_release_notes");
  };
  return link;
}

function renderUpdatesSection(view: UpdateView): HTMLElement {
  const pane = section(t("windows.desktop.shared.settings.updates"));
  const a = view.actions;

  // Focal state headline + a quiet subtitle (the macOS Updates header hierarchy),
  // not another label : value row. The headline carries the contract state id.
  const headline = automation(document.createElement("div"), ids["settings.updates.state"]);
  headline.style.fontSize = "16px";
  headline.style.fontWeight = "650";
  headline.style.color = "var(--fg)";
  headline.style.lineHeight = "1.3";
  headline.style.margin = "0";
  pane.append(headline);

  // The time is the entire message when the last result has been dismissed
  // or can't be confirmed. Keep one live clock in either position.
  lastCheckedEl = automation(text("div", lastCheckedRelative(view, nowSecs())), ids["settings.updates.lastChecked"]);
  if (view.display === "quiet") {
    headline.append(lastCheckedEl);
  } else {
    headline.textContent = updateHeadline(view);
    const subtitle = updateSubtitle(view);
    const lines = subtitle ? [text("div", subtitle), lastCheckedEl] : [lastCheckedEl];
    for (const line of lines) {
      line.style.fontSize = "13px";
      line.style.color = "var(--fg-subtle)";
      line.style.margin = "3px 0 0";
      pane.append(line);
    }
  }

  // Progress — determinate for a download, an indeterminate sweep while a check
  // or install is in flight.
  if (view.display === "checking" || view.activity === "installing") {
    pane.append(updateProgressBar(false, null));
  } else if (view.display === "downloading") {
    pane.append(updateProgressBar(true, view.download_pct));
  }

  // Release notes — only present in the available state (the reducer clears them
  // once a version downloads); rendered as light markdown.
  if (view.display === "available" && view.notes) {
    pane.append(updateNotesBlock(view.notes));
  }

  // Action buttons — each shown only when relevant, each disabled from real
  // actionability (no dead buttons). There is no cancel control (Velopack 1.2.0
  // has no cancellation API); an in-flight download/install shows no buttons.
  const actions = document.createElement("div");
  actions.style.display = "flex";
  actions.style.flexWrap = "wrap";
  actions.style.gap = "8px";
  actions.style.margin = "14px 0 2px";
  let anyAction = false;

  const showRetry =
    (view.display === "failed" || view.display === "failed_with_available" || view.recovery === "download") &&
    view.recovery !== "install";
  const isDownloadRecovery = view.recovery === "download";
  const showCheck =
    view.display !== "downloading" &&
    view.display !== "unavailable" &&
    view.activity !== "installing" &&
    !(showRetry && view.recovery === "check");
  if (showCheck) {
    const checkLabel = view.display === "never_checked" ? t("windows.ui.checkforupdates") : t("windows.desktop.shared.copy.checkagain");
    actions.append(
      actionButton(checkLabel, ids["settings.updates.checkNow"], a.can_check_now, () => {
        void invoke("update_check_now");
      }),
    );
    anyAction = true;
  }
  if ((view.display === "available" || a.can_download) && view.recovery !== "download") {
    actions.append(
      actionButton(t("windows.desktop.shared.updates.download"), ids["settings.updates.download"], a.can_download, () => {
        void invoke("update_download");
      }),
    );
    anyAction = true;
  }
  if (view.installs_next_start && view.activity !== "installing") {
    actions.append(
      actionButton(t("windows.ui.relaunchtoinstall"), ids["settings.updates.install"], a.can_install, () => {
        void invoke("update_install");
      }),
    );
    anyAction = true;
  }
  if (showRetry) {
    actions.append(
      actionButton(t("windows.desktop.shared.settings.textcontent"), ids["settings.updates.retry"], a.can_retry, () => {
        if (isDownloadRecovery) {
          void invoke("update_download");
        } else {
          void invoke("update_check_now");
        }
      }),
    );
    anyAction = true;
  }
  if (a.can_dismiss) {
    actions.append(
      actionButton(t("windows.desktop.shared.updates.dismiss"), ids["settings.updates.dismiss"], true, () => {
        void invoke("update_dismiss");
      }),
    );
    anyAction = true;
  }
  if (anyAction) {
    pane.append(actions);
  }

  // Automatic-update preferences, grouped (the macOS "automatic updates" box):
  // the auto-check toggle, the frequency picker indented beneath it (disabled
  // when auto-check is off), and the background-download toggle.
  const prefs = document.createElement("div");
  prefs.style.marginTop = "16px";
  prefs.style.paddingTop = "14px";
  prefs.style.borderTop = "1px solid var(--border-subtle)";

  const prefsLabel = text("div", t("windows.desktop.shared.updates.automaticupdates"));
  prefsLabel.style.fontSize = "12px";
  prefsLabel.style.fontWeight = "600";
  prefsLabel.style.color = "var(--fg-subtle)";
  prefsLabel.style.margin = "0 0 4px";
  prefs.append(prefsLabel);

  prefs.append(
    toggleRow(
      t("windows.desktop.shared.updates.checkforupdatesautomatically"),
      ids["settings.updates.autoCheck"],
      view.prefs.auto_check,
      (on) => {
        void invoke("update_set_auto_check", { on });
      },
    ),
  );
  prefs.append(frequencyRow(view.prefs.interval, a.frequency_enabled));
  prefs.append(
    toggleRow(
      t("windows.desktop.shared.updates.downloadupdatesinthebackground"),
      ids["settings.updates.autoDownload"],
      view.prefs.auto_download,
      (on) => {
        void invoke("update_set_auto_download", { on });
      },
    ),
  );
  pane.append(prefs);

  // Privacy footnote — the trust line for an update surface, ported from the
  // macOS pane. Honest by construction: the check is a first-party manifest GET
  // with no per-user identifier (the stagingId is neutralized — Article 8).
  const foot = document.createElement("div");
  foot.style.marginTop = "16px";
  foot.style.paddingTop = "12px";
  foot.style.borderTop = "1px solid var(--border-subtle)";
  const footText = text(
    "div",
    t("windows.ui.nousagedataiseversentupdate"),
  );
  footText.style.fontSize = "12px";
  footText.style.color = "var(--fg-subtle)";
  footText.style.lineHeight = "1.45";
  foot.append(footText);
  pane.append(foot);

  return pane;
}

function rerender(): void {
  if (waitsForPress()) return;
  if (!document.querySelector(".pair-guide[open]")) guideStartedAt = null;
  const hadFocusWizardPrimary = focusWizardPrimary;
  const hadFocusDeskPaneTitle = focusDeskPaneTitle;
  const active = document.activeElement;
  const caret = active instanceof HTMLInputElement && active.selectionStart !== null
    ? { value: active.value, start: active.selectionStart, end: active.selectionEnd, direction: active.selectionDirection }
    : null;
  let activeSelector: string | null = null;
  if (!hadFocusWizardPrimary && !hadFocusDeskPaneTitle && active && active !== document.body) {
    const autoId = active.getAttribute("data-automation-id");
    if (autoId) {
      activeSelector = `[data-automation-id="${autoId}"]`;
    } else if (active instanceof HTMLElement && active.dataset.choice) {
      activeSelector = `[data-choice="${active.dataset.choice}"]`;
    } else if (active.id) {
      activeSelector = `#${active.id}`;
    } else {
      const tile = active.closest<HTMLElement>(".desk-tile")?.dataset.tile;
      if (tile && active.matches(".desk-tile-open, .desk-tile-switch input")) {
        const control = active instanceof HTMLInputElement ? ".desk-tile-switch input" : ".desk-tile-open";
        activeSelector = `[data-tile="${tile}"] ${control}`;
      } else if (active.matches(".desk-quiet-toggle")) {
        activeSelector = ".desk-quiet-toggle";
      } else if (active.matches("[data-quiet-source]")) {
        const qid = active.getAttribute("data-quiet-source");
        if (qid) activeSelector = `[data-quiet-source="${qid}"]`;
      } else if (active.matches(".desk-add-search")) {
        activeSelector = ".desk-add-search";
      } else {
        const addLocal = active.closest<HTMLElement>("[data-add-local]")?.dataset.addLocal;
        if (addLocal) {
          const control = active instanceof HTMLInputElement ? "input" : ".desk-add-row-main";
          activeSelector = `[data-add-local="${addLocal}"] ${control}`;
        }
      }
    }
  }

  // Any full render satisfies a deferred background request, so direct callers
  // (commits, hotkey-capture end, boot) auto-flush a pending coalesced rerender.
  pendingRerender = false;
  redrawAfterPress = false;
  renderDirtyWhileInactive = false;
  forceRerenderWhileInactive = false;
  if (!latestHealth) {
    renderUnavailable();
  } else if (label === "about") {
    renderAbout(latestHealth);
  } else {
    renderSettings(latestHealth);
  }
  syncTilesWatch();
  scheduleRenderBeacon();

  if (!hadFocusWizardPrimary && !hadFocusDeskPaneTitle && activeSelector) {
    const el = document.querySelector(activeSelector) as HTMLElement | null;
    if (el && el !== document.activeElement && typeof el.focus === "function") {
      el.focus();
      if (caret && el instanceof HTMLInputElement && el.value === caret.value) {
        el.setSelectionRange(caret.start, caret.end, caret.direction ?? undefined);
      }
      if (el.id === "pair-guide-toggle") {
        el.closest<HTMLElement>(".pair-guide[open]")?.scrollIntoView?.({ block: "nearest" });
      }
    }
  }
}

// Background event streams call this instead of rerender() directly: defer + coalesce
// the full rerender while a control is active so an open native popup / in-progress
// edit / hotkey capture isn't torn down; otherwise render immediately (no added latency).
// A pairing link opened while this window is already open is stored by a
// second launch, which only brings this window forward: nothing in health
// changes, so no render would read it. Coming forward re-reads it into a
// field the owner hasn't touched.
function refreshPairingPrefillOnFocus(): void {
  checkPairingPrompt();
  if (label !== "settings" || latestHealth?.setup?.sequence_enabled !== true) return;
  if (latestHealth.sync.pairing.phase !== "not_paired") return;
  if (pairFieldDirty || pairingDraft) return;
  waitingLinkChecked = false;
  requestRerender();
}

function requestRerender(): void {
  if (label === "settings" && windowHiddenOrMinimized()) {
    renderDirtyWhileInactive = true;
    return;
  }
  if (isInteractiveControlActive()) {
    // Search keeps the pending render until blur. Its navigation can update independently.
    if (deskPane === "addMore" && latestHealth && document.activeElement?.matches(".desk-add-search")) {
      const shell = root.querySelector<HTMLElement>(".desk-shell");
      if (shell) patchDeskBadges(shell, deskBadges(latestHealth, deskJournalInput(latestHealth)));
    }
    pendingRerender = true;
    return;
  }
  rerender();
}

function renderUnavailable(): void {
  const rootId = label === "about" ? ids["about.window.root"] : ids["settings.window.root"];
  resetRoot(rootId);
  syncSetupSun(false);

  const title = text("h1", "solstone");
  title.style.margin = "0";
  title.style.padding = "18px 20px 8px";
  title.style.fontSize = "22px";
  title.style.fontWeight = "700";

  const msg = text("p", t("windows.ui.couldntloadthesolstoneapps"));
  msg.style.padding = "0 20px";
  msg.style.color = "var(--fg-subtle)";

  const retry = document.createElement("button");
  retry.textContent = t("windows.desktop.shared.settings.textcontent");
  retry.classList.add("fluent-accent");
  retry.style.margin = "8px 20px";
  retry.style.fontSize = "13px";
  retry.style.padding = "7px 14px";
  retry.style.border = "1px solid var(--accent)";
  retry.style.borderRadius = "var(--radius-control)";
  retry.style.background = "var(--accent)";
  retry.style.color = "var(--accent-fg)";
  retry.style.cursor = "pointer";
  retry.addEventListener("click", () => {
    void retryHealth();
  });

  root.append(title, msg, retry);
}

async function retryHealth(): Promise<void> {
  try {
    const health = await invoke<HealthDump>("get_health");
    if (health) {
      setLatestHealth(health);
    }
  } catch {
    // Ignore error
  }
  requestRerender();
}

function scheduleRenderBeacon(): void {
  if (renderBeaconFired) {
    return;
  }
  const rootId = label === "about" ? ids["about.window.root"] : ids["settings.window.root"];
  requestAnimationFrame(() => {
    if (renderBeaconFired) {
      return;
    }
    // Gate on OUR contract window-root being present — proves our renderer painted,
    // not a foreign error page. Fires for both the real UI and the error state
    // (both call resetRoot with the contract root id); never if our JS never runs.
    if (document.querySelector(`[data-automation-id="${rootId}"]`)) {
      renderBeaconFired = true;
      try {
        void invoke("view_rendered").catch(() => {});
      } catch {
        // Fire-and-forget only.
      }
    }
  });
}

let browserFetching = false;

// The browser row: fetched with the heartbeat, on push updates, and while
// browser intake is active. Coalesces overlapping refreshes so push events
// arriving mid-fetch are never dropped.
async function refreshBrowserStatus(render = true): Promise<void> {
  if (browserFetching) {
    browserRefreshPending = true;
    return;
  }
  browserFetching = true;
  try {
    do {
      browserRefreshPending = false;
      let next: BrowserStatus | null;
      try {
        next = await invoke<BrowserStatus | null>("browser_status");
      } catch {
        return;
      }
      browserLoaded = true;
      const changed = JSON.stringify(next) !== JSON.stringify(latestBrowser);
      latestBrowser = next;
      if (changed && render) {
        countersFor = null;
        requestRerender();
      }
    } while (browserRefreshPending && label === "settings");
  } finally {
    browserFetching = false;
  }
}

function pollBrowserStatus(): Promise<void> {
  if (settingsInactive() || browserDiscard === "busy") {
    return Promise.resolve();
  }
  if (
    browserLoaded &&
    (latestBrowser === null ||
      (latestBrowser.custody.held_bytes === 0 &&
        (latestBrowser.delivery === "idle" || latestBrowser.delivery === "unknown")))
  ) {
    return Promise.resolve();
  }
  return refreshBrowserStatus();
}

let obsidianFetching = false;

// The Obsidian row: fetched with the heartbeat, and every couple of seconds while
// the source is doing something and Settings is on screen. Renders once the
// answer is in, and only when it says something new.
async function refreshObsidianStatus(): Promise<void> {
  if (obsidianFetching) {
    return;
  }
  obsidianFetching = true;
  try {
    let doc: ObsidianDocument | null;
    try {
      doc = await invoke<ObsidianDocument | null>("obsidian_status");
    } catch {
      return;
    }
    const next = doc ? doc.status : null;
    const unsaved = doc?.choice_unsaved ?? false;
    const changed = JSON.stringify(next) !== JSON.stringify(latestObsidian) || unsaved !== obsidianUnsaved;
    latestObsidian = next;
    obsidianUnsaved = unsaved;
    let foundChanged = false;
    if (next?.state === "off") {
      const listed = await invoke<ObsidianVault[] | null>("obsidian_found_vaults").catch(() => null);
      const nextFound = listed ?? [];
      foundChanged = JSON.stringify(nextFound) !== JSON.stringify(obsidianFound);
      obsidianFound = nextFound;
    }
    if (changed || foundChanged) {
      requestRerender();
    }
  } finally {
    obsidianFetching = false;
  }
}

function parseAgentSessionSource(raw: unknown): AgentSessionSourceStatus | null {
  if (!raw || typeof raw !== "object") return null;
  const obj = raw as Record<string, unknown>;
  if (
    typeof obj.detected !== "boolean" ||
    typeof obj.enabled !== "boolean" ||
    typeof obj.busy !== "boolean" ||
    typeof obj.error !== "boolean" ||
    typeof obj.pending !== "number" ||
    !Number.isFinite(obj.pending)
  ) {
    return null;
  }
  return {
    detected: obj.detected,
    enabled: obj.enabled,
    pending: Math.max(0, Math.floor(obj.pending)),
    busy: obj.busy,
    error: obj.error,
  };
}

function parseAgentSessionsStatus(raw: unknown): AgentSessionsStatus | null {
  if (!raw || typeof raw !== "object") return null;
  const obj = raw as Record<string, unknown>;
  const claudeCode = parseAgentSessionSource(obj.claude_code);
  const codex = parseAgentSessionSource(obj.codex);
  if (!claudeCode || !codex) return null;
  return {
    terminal_available: Boolean(obj.terminal_available),
    claude_code: claudeCode,
    codex,
  };
}

async function refreshAgentSessionsStatus(): Promise<void> {
  if (agentSessionsFetching) return;
  agentSessionsFetching = true;
  const gen = agentSessionsActionSeq;
  try {
    const raw = await invoke<unknown>("agent_sessions_status");
    if (gen !== agentSessionsActionSeq) {
      return;
    }
    const parsed = parseAgentSessionsStatus(raw);
    if (!parsed) {
      if (!hasHealthyAgentSessions) {
        latestAgentSessions = EMPTY_AGENT_SESSIONS_STATUS;
      }
      return;
    }
    const changed =
      !hasHealthyAgentSessions ||
      JSON.stringify(parsed) !== JSON.stringify(latestAgentSessions) ||
      agentSessionsRpcError.claude_code ||
      agentSessionsRpcError.codex;
    hasHealthyAgentSessions = true;
    latestAgentSessions = parsed;
    agentSessionsRpcError.claude_code = false;
    agentSessionsRpcError.codex = false;
    if (changed) {
      requestRerender();
    }
  } catch {
    if (gen !== agentSessionsActionSeq) {
      return;
    }
    if (!hasHealthyAgentSessions) {
      latestAgentSessions = EMPTY_AGENT_SESSIONS_STATUS;
    }
  } finally {
    agentSessionsFetching = false;
  }
}

function pollAgentSessionsStatus(): Promise<void> {
  if (settingsInactive()) {
    return Promise.resolve();
  }
  if (agentSessionsInFlight.claude_code || agentSessionsInFlight.codex) {
    return Promise.resolve();
  }
  const active =
    agentSessionsRpcError.claude_code ||
    agentSessionsRpcError.codex ||
    latestAgentSessions.claude_code.enabled ||
    latestAgentSessions.claude_code.busy ||
    latestAgentSessions.claude_code.pending > 0 ||
    latestAgentSessions.claude_code.error ||
    latestAgentSessions.codex.enabled ||
    latestAgentSessions.codex.busy ||
    latestAgentSessions.codex.pending > 0 ||
    latestAgentSessions.codex.error;
  if (!active) return Promise.resolve();
  return refreshAgentSessionsStatus();
}

async function runAgentSessionAction(
  agent: AgentSessionId,
  action: "once" | "on" | "off",
): Promise<void> {
  if (agentSessionsInFlight[agent]) return;
  agentSessionsActionSeq += 1;
  agentSessionsInFlight[agent] = true;
  agentSessionsRpcError[agent] = false;
  requestRerender();
  try {
    const raw = await invoke<unknown>("agent_sessions_set", { agent, action });
    const parsed = parseAgentSessionsStatus(raw);
    if (parsed) {
      hasHealthyAgentSessions = true;
      latestAgentSessions = parsed;
      agentSessionsRpcError[agent] = false;
    } else {
      agentSessionsRpcError[agent] = true;
    }
  } catch {
    agentSessionsRpcError[agent] = true;
  } finally {
    agentSessionsActionSeq += 1;
    agentSessionsInFlight[agent] = false;
    requestRerender();
  }
}

function renderAgentSessionPage(
  agent: AgentSessionId,
  dump: HealthDump,
  body: HTMLDivElement,
): HTMLDivElement {
  const status = latestAgentSessions[agent];
  const agentName = deskSourceName(agent);
  const busy = status.busy || agentSessionsInFlight[agent];
  const errored = status.error || agentSessionsRpcError[agent];
  const appPaused = globalPauseActive(dump);
  body.dataset.agentPage = agent;

  if (errored) {
    const trouble = deskReason(t("windows.agents.trouble", { agent: agentName }));
    trouble.dataset.agentTrouble = agent;
    body.append(trouble);
    if (status.pending > 0) {
      const waiting = text(
        "p",
        t("windows.agents.waiting", {
          count: status.pending,
          display: number(status.pending, { useGrouping: false }),
        }),
      );
      waiting.className = "desk-agent-progress";
      waiting.dataset.agentWaiting = agent;
      body.append(waiting);
    }
    if (status.enabled) {
      const recovery = document.createElement("div");
      recovery.className = "desk-actions";
      const retryBtn = deskAction(t("windows.desktop.shared.copy.tryagain"), () => {
        void runAgentSessionAction(agent, "on");
      });
      retryBtn.classList.add("desk-import-primary");
      retryBtn.dataset.agentAction = "retry";
      retryBtn.disabled = busy;
      const offBtn = deskAction(t("windows.agents.turnoff"), () => {
        void runAgentSessionAction(agent, "off");
      });
      offBtn.classList.add("desk-import-secondary");
      offBtn.dataset.agentAction = "off";
      offBtn.disabled = busy;
      recovery.append(retryBtn, offBtn);
      body.append(recovery);
    }
  } else {
    if (busy && !appPaused) {
      const progress = text(
        "p",
        t(status.enabled ? "windows.agents.checkingdetail" : "windows.agents.importingdetail", {
          agent: agentName,
        }),
      );
      progress.className = "desk-agent-progress";
      progress.dataset.agentProgress = status.enabled ? "checking" : "importing";
      body.append(progress);
    }
    if ((status.enabled || status.busy || status.pending > 0) && appPaused) {
      const pausedNote = text("p", t("windows.agents.paused"));
      pausedNote.className = "desk-agent-progress";
      pausedNote.dataset.agentPaused = "true";
      body.append(pausedNote);
    }
    if (status.pending > 0) {
      const waiting = text(
        "p",
        t("windows.agents.waiting", {
          count: status.pending,
          display: number(status.pending, { useGrouping: false }),
        }),
      );
      waiting.className = "desk-agent-progress";
      waiting.dataset.agentWaiting = agent;
      body.append(waiting);
    }
  }

  const breathKey =
    agent === "claude_code" ? "windows.agents.claudecodebreath" : "windows.agents.codexbreath";
  const explain = breath(t(breathKey));
  explain.dataset.agentCopyKey = breathKey;
  body.append(explain);

  const warning = text("p", t("windows.agents.automationwarning", { agent: agentName }));
  warning.className = "desk-agent-warning";
  warning.dataset.agentWarning = agent;
  body.append(warning);

  if (!status.enabled) {
    const helper = text("p", t("windows.agents.choicehelper"));
    helper.className = "desk-agent-helper";
    body.append(helper);

    const actions = document.createElement("div");
    actions.className = "desk-actions";
    const keepOnBtn = deskAction(t("windows.agents.keepon"), () => {
      void runAgentSessionAction(agent, "on");
    });
    keepOnBtn.classList.add("desk-import-primary");
    keepOnBtn.dataset.agentAction = "on";
    keepOnBtn.disabled = busy;
    const importOnceBtn = deskAction(t("windows.agents.importonce"), () => {
      void runAgentSessionAction(agent, "once");
    });
    importOnceBtn.classList.add("desk-import-secondary");
    importOnceBtn.dataset.agentAction = "once";
    importOnceBtn.disabled = busy;
    actions.append(keepOnBtn, importOnceBtn);
    if (status.busy || status.pending > 0) {
      const stop = deskAction(t("windows.agents.turnoff"), () => {
        void runAgentSessionAction(agent, "off");
      });
      stop.dataset.agentAction = "off";
      stop.disabled = agentSessionsInFlight[agent];
      actions.append(stop);
    }
    body.append(actions);
  }

  const footer = text("p", t("windows.agents.staysinjournal"));
  footer.className = "desk-agent-footer";
  body.append(footer);
  return body;
}

let screenshotsFetching = false;

// The screenshots page: fetched with the heartbeat, and every couple of seconds
// while the source is set up and Settings is on screen. A change also re-reads
// the counters, so `so far` moves as screenshots come in.
async function refreshScreenshotsStatus(): Promise<void> {
  if (screenshotsFetching) return;
  screenshotsFetching = true;
  try {
    let doc: ScreenshotsDocument | null;
    try {
      doc = await invoke<ScreenshotsDocument | null>("screenshots_status");
    } catch {
      return;
    }
    const next = doc ? doc.status : null;
    const changed = JSON.stringify(next) !== JSON.stringify(latestScreenshots);
    latestScreenshots = next;
    if (changed) {
      countersFor = null;
      requestRerender();
    }
  } finally {
    screenshotsFetching = false;
  }
}

function pollScreenshotsStatus(): Promise<void> {
  if (settingsInactive() || screenshotsBusy) {
    return Promise.resolve();
  }
  if (
    !latestScreenshots ||
    (!latestScreenshots.choice_unsaved &&
      (latestScreenshots.state === "off" ||
        latestScreenshots.state === "not_set_up" ||
        latestScreenshots.state === "no_folder"))
  ) {
    return Promise.resolve();
  }
  return refreshScreenshotsStatus();
}

async function applyScreenshotsDocument(run: Promise<ScreenshotsDocument | null>): Promise<void> {
  screenshotsBusy = true;
  requestRerender();
  try {
    const document = await run;
    if (document) {
      latestScreenshots = document.status;
      countersFor = null;
    }
  } catch {
    // The page keeps what it showed; the next read says where things are.
  }
  screenshotsBusy = false;
  requestRerender();
}

function historyAvailable(): boolean {
  return latestHealth?.sync.pairing.phase === "paired";
}

function screenshotsCommand(command: string, args?: Record<string, unknown>): void {
  if (!historyAvailable() && (command === "screenshots_turn_on" || command === "screenshots_confirm" ||
      (command === "screenshots_choose_folder" && latestScreenshots?.state !== "folder_missing" &&
        latestScreenshots?.state !== "folder_unreadable"))) return;
  void applyScreenshotsDocument(
    args ? invoke<ScreenshotsDocument | null>(command, args) : invoke<ScreenshotsDocument | null>(command),
  );
}

/** The tile's line: the folder while on, progress while bringing in, the pause's own words. */
function screenshotsTileLine(status: ScreenshotsStatus | null): { companion: string; setup: string; attention: string } {
  const companion =
    status?.state === "bringing_in" && status.backlog && !status.waiting_for_journal
      ? SCREENSHOTS_COPY.S5(status.backlog.done, status.backlog.total)
      : status?.state === "paused"
        ? SCREENSHOTS_COPY.S16ComputerPause
        : (status?.state === "on" || status?.state === "bringing_in") && status.folder_line
          ? SCREENSHOTS_COPY.S4(status.folder_line)
          : "";
  return {
    companion,
    setup: status?.state === "choosing" ? SCREENSHOTS_COPY.S11 : "",
    attention:
      status?.state === "folder_missing"
        ? SCREENSHOTS_COPY.D9(status.folder_name ?? t("windows.ui.screenshots"))
        : status?.state === "folder_unreadable"
          ? SCREENSHOTS_COPY.unreadable(status.folder_name ?? t("windows.ui.screenshots"))
          : "",
  };
}

function screenshotsFact(labelText: string, value: HTMLElement | string, extra?: HTMLElement): HTMLElement {
  const row = document.createElement("div");
  row.className = "desk-fact";
  const label = text("span", labelText);
  label.className = "desk-fact-label";
  const mark = typeof value === "string" ? text("span", value) : value;
  mark.classList.add("desk-fact-value");
  row.append(label, mark);
  if (extra) row.append(extra);
  return row;
}

function screenshotsLine(sentence: string): HTMLElement {
  const node = text("p", sentence);
  node.className = "desk-fact-line";
  return node;
}

/** The screenshots page, in the desktop shell's page order. */
function renderScreenshotsPage(body: HTMLElement): HTMLElement {
  const status = latestScreenshots;
  if (!status) return body;
  const copy = SCREENSHOTS_COPY;
  const page = screenshotsPage({
    state: status.state,
    countFailed: status.count_failed,
    waitingForJournal: status.waiting_for_journal,
    windowsFolder: status.windows_folder,
    hasFolder: status.folder !== null,
    confirmed:
      status.state === "on" ||
      status.state === "bringing_in" ||
      status.state === "paused" ||
      status.state === "folder_unreadable",
  });
  if (status.choice_unsaved) body.append(unsavedChoice("screenshots"));
  // The reason, and the state's one action.
  if (page.reason) {
    const folderName = status.folder_name ?? t("windows.ui.screenshots");
    const sentence =
      page.reason === "noFolder"
        ? copy.D8
        : page.reason === "folderGone"
          ? copy.D9(folderName)
          : page.reason === "folderUnreadable"
            ? copy.unreadable(folderName)
            : page.reason === "countFailed"
              ? copy.S12
              : page.reason === "paused"
                ? copy.S16ComputerPause
                : page.reason === "waitingForJournal"
                  ? copy.S21
                  : copy.S6(status.backlog?.done ?? 0, status.backlog?.total ?? 0);
    body.append(automation(deskReason(sentence), ids["settings.sources.screenshots.reason"]));
  }
  if (page.action === "tryAgain") {
    const again = deskAction(copy.S12Action, () => screenshotsCommand("screenshots_try_again"), ids["settings.sources.screenshots.tryAgain"]);
    again.disabled = screenshotsBusy;
    body.append(again);
  } else if (page.action === "resume") {
    body.append(
      deskAction(copy.resume, () => {
        void invoke("resume").then(() => retryHealth());
      }),
    );
  }
  // What it takes in, and what stays where it is.
  body.append(breath(copy.D1));
  if (page.otherFilesStay && status.folder_name) body.append(breath(copy.D3(status.folder_name)));
  // How far back.
  if (page.chooser && historyAvailable()) {
    const chooser = document.createElement("fieldset");
    chooser.className = "desk-choices";
    automation(chooser, ids["settings.sources.screenshots.span"]);
    const legend = document.createElement("legend");
    legend.textContent = copy.S7;
    chooser.append(legend);
    for (const span of ["thirty_days", "six_months", "year", "all", "nothing"] as const) {
      const choice = document.createElement("label");
      choice.className = "desk-choice";
      const input = document.createElement("input");
      input.type = "radio";
      input.name = "screenshots-span";
      input.value = span;
      input.checked = screenshotsSpan === span;
      input.onchange = () => {
        screenshotsSpan = span;
        requestRerender();
      };
      choice.append(input, text("span", copy.S8[span]));
      chooser.append(choice);
    }
    body.append(chooser, breath(copy.S9));
    if (status.turned_back_on) body.append(breath(copy.S17));
    const confirm = screenshotsConfirm({
      span: screenshotsSpan,
      count: status.counts?.[screenshotsSpan] ?? null,
      counting: status.counting || status.count_failed,
    });
    const labelText =
      confirm.kind === "checking" ? copy.checking : confirm.kind === "today" ? copy.S10Today : copy.S10(confirm.count);
    const button = deskAction(labelText, () => screenshotsCommand("screenshots_confirm", { span: screenshotsSpan }), ids["settings.sources.screenshots.confirm"]);
    button.disabled = confirm.kind === "checking" || screenshotsBusy;
    body.append(button);
  }
  // So far, last taken in, and the facts.
  const totals = deskFactBlock("screenshots");
  if (totals) body.append(totals);
  const facts = document.createElement("div");
  facts.className = "desk-facts";
  facts.append(screenshotsLine(copy.S14), screenshotsLine(copy.S15));
  facts.append(screenshotsLine(page.everyPicture ? copy.D16(status.folder_name ?? t("windows.ui.screenshots")) : copy.S23));
  const choose = deskAction(copy.chooseFolder, () => screenshotsCommand("screenshots_choose_folder"), ids["settings.sources.screenshots.chooseFolder"]);
  choose.disabled = screenshotsBusy || (!historyAvailable() &&
    status.state !== "folder_missing" && status.state !== "folder_unreadable");
  const folder = selectable(text("span", status.folder ?? ""));
  facts.append(automation(screenshotsFact(copy.S22, folder, choose), ids["settings.sources.screenshots.folder"]));
  if (status.last_checked_ms !== null) {
    facts.append(screenshotsFact(copy.S18, lastSyncedLabel(status.last_checked_ms, nowSecs())));
  }
  if (status.waiting > 0) facts.append(screenshotsFact(copy.S19, number(status.waiting)));
  body.append(facts);
  // What can't come in, and what couldn't be read.
  if (page.finalLine && status.cant_come_in > 0) body.append(deskReason(copy.D12(status.cant_come_in)));
  if (status.unreadable > 0) {
    body.append(deskReason(copy.D13(status.unreadable)));
    const again = deskAction(copy.D13Action, () => screenshotsCommand("screenshots_try_again"));
    again.disabled = screenshotsBusy;
    body.append(again);
  }
  const more = document.createElement("details");
  more.className = "desk-more";
  const summary = document.createElement("summary");
  summary.textContent = copy.D15;
  more.append(summary, screenshotsLine(copy.D17));
  body.append(more);
  return body;
}

function shortDateForMs(ms: number): string {
  const iso = new Date(ms).toISOString().slice(0, 10);
  return startedLabel(iso, new Date().getUTCFullYear());
}

async function refreshFoldersStatus(): Promise<void> {
  if (foldersFetching) {
    foldersRefreshPending = true;
    return;
  }
  foldersFetching = true;
  try {
    do {
      foldersRefreshPending = false;
      const previous = latestFolders;
      const doc = await invoke<FoldersDocumentValue | null>("folders_status").catch(() => null);
      if (doc && previous === latestFolders) {
        const changed = JSON.stringify(doc) !== JSON.stringify(latestFolders);
        latestFolders = doc;
        if (selectedFolderId && !doc.folders.some((f) => f.id === selectedFolderId)) {
          selectedFolderId = null;
          folderBringingOlder = false;
          folderConfirmRemoveId = null;
          folderConfirmCloudId = null;
          folderConfirmSoftwareId = null;
        }
        if (changed) {
          countersFor = null;
          requestRerender();
        }
      }
    } while (foldersRefreshPending);
  } finally {
    foldersFetching = false;
  }
}

function pollFoldersStatus(): Promise<void> {
  if (settingsInactive() || foldersBusy) {
    return Promise.resolve();
  }
  if (!latestFolders || (latestFolders.folders.length === 0 && !latestFolders.choice_unsaved && !latestFolders.add_refused)) {
    return Promise.resolve();
  }
  return refreshFoldersStatus();
}

async function applyFoldersAction(request: Record<string, unknown>): Promise<FoldersDocumentValue | null> {
  if (!historyAvailable() && ["refresh_facets", "set_facet", "begin_setup", "turn_on", "preview", "confirm"].includes(String(request.op))) return null;
  foldersBusy = true;
  if (request.op === "preview" && typeof request.id === "string") {
    folderPreviewLoadingId = request.id;
  }
  requestRerender();
  let next: FoldersDocumentValue | null = null;
  try {
    next = await invoke<FoldersDocumentValue | null>("folders_action", { request });
    if (next) {
      latestFolders = next;
      countersFor = null;
    }
  } catch {
    // Keep existing state; the next status read reports where things are.
  } finally {
    foldersBusy = false;
    folderPreviewLoadingId = null;
    requestRerender();
  }
  return next;
}

async function openFolderDetail(id: string): Promise<void> {
  selectedFolderId = id;
  folderPendingCheck = null;
  folderConfirmRemoveId = null;
  folderConfirmCloudId = null;
  folderConfirmSoftwareId = null;
  folderPhotoOpenError = null;
  folderBringingOlder = false;
  requestRerender();
  const folder = latestFolders?.folders.find((f) => f.id === id);
  await applyFoldersAction({ op: "refresh_facets" });
  if (folder?.mode === "setting_up") {
    await applyFoldersAction({ op: "preview", id, span: folderSpan });
  }
}

async function beginFolderSetup(path: string, overlap: OverlapTargetValue | null): Promise<void> {
  folderPendingCheck = null;
  const beforeIds = new Set((latestFolders?.folders ?? []).map((f) => f.id));
  const next = await applyFoldersAction({ op: "begin_setup", path, overlap });
  if (!next) return;
  const added =
    next.folders.find((f) => !beforeIds.has(f.id)) ??
    next.folders.find((f) => f.path.toLowerCase() === path.toLowerCase());
  if (added) {
    folderSpan = "thirty_days";
    await openFolderDetail(added.id);
  }
}

async function pickAndAddFolder(): Promise<void> {
  if (foldersBusy || !historyAvailable()) return;
  foldersBusy = true;
  requestRerender();
  let chosen: string | null = null;
  try {
    chosen = await invoke<string | null>("folders_pick_folder");
  } catch {
    chosen = null;
  } finally {
    foldersBusy = false;
    requestRerender();
  }
  if (!chosen) return;
  foldersBusy = true;
  requestRerender();
  let check: PathCheckResultValue | null = null;
  try {
    check = await invoke<PathCheckResultValue | null>("folders_check_path", { path: chosen });
  } catch {
    check = null;
  } finally {
    foldersBusy = false;
    requestRerender();
  }
  if (!check) return;
  if (check.status === "ready") {
    await beginFolderSetup(check.path, null);
    return;
  }
  folderPendingCheck = check;
  requestRerender();
}

async function repointFolder(id: string): Promise<void> {
  if (foldersBusy) return;
  foldersBusy = true;
  requestRerender();
  let chosen: string | null = null;
  try {
    chosen = await invoke<string | null>("folders_pick_folder");
  } catch {
    chosen = null;
  } finally {
    foldersBusy = false;
    requestRerender();
  }
  if (!chosen) return;
  await applyFoldersAction({ op: "repoint", id, path: chosen });
}

function formatWindowsPackagePath(relPath: string): string {
  return relPath.replaceAll("/", "\\");
}

function renderSoftwarePackagesBlock(
  folder: FolderSummaryValue,
  inSetup: boolean,
): HTMLElement | null {
  const excluded = inSetup
    ? (folder.preview?.excluded_packages ?? folder.excluded_packages ?? [])
    : (folder.excluded_packages ?? []);
  const included = Boolean(folder.include_software_packages);
  const rechecking = Boolean(folder.software_packages_rechecking);
  if (!included && excluded.length === 0 && !rechecking) {
    return null;
  }

  const block = document.createElement(inSetup ? "div" : "section");
  block.className = inSetup
    ? "desk-folder-est desk-folder-software"
    : "desk-folder-card desk-folder-software";
  block.dataset.softwarePackages = inSetup ? "setup" : "detail";

  if (!included) {
    block.append(text(inSetup ? "h4" : "h3", t("windows.folders.software.leftout")));
  } else if (!inSetup) {
    block.append(text("h3", t("windows.folders.software.heading")));
  }

  if (!included && excluded.length > 0) {
    const list = document.createElement("ul");
    list.className = "desk-folder-software-list";
    const expanded = folderExpandedSoftwareIds.has(folder.id);
    const visible = !expanded && excluded.length >= 5 ? excluded.slice(0, 3) : excluded;
    for (const relPath of visible) {
      list.append(text("li", formatWindowsPackagePath(relPath)));
    }
    block.append(list);

    if (!expanded && excluded.length >= 5) {
      const showAllBtn = document.createElement("button");
      showAllBtn.type = "button";
      showAllBtn.className = "desk-folder-software-showall";
      showAllBtn.dataset.softwareShowAll = "true";
      showAllBtn.textContent = t("windows.folders.software.showall", {
        count: number(excluded.length),
      });
      showAllBtn.onclick = () => {
        folderExpandedSoftwareIds.add(folder.id);
        requestRerender();
      };
      block.append(showAllBtn);
    }
  }

  const noteIdBase = `folders-software-note-${folder.id}-${inSetup ? "setup" : "detail"}`;
  const primaryNoteId = `${noteIdBase}-primary`;
  const staysNoteId = `${noteIdBase}-stays`;
  const showStaysNote = !included && (!inSetup || folder.returning);

  const toggleRow = document.createElement("label");
  toggleRow.className = "desk-folder-kind";
  const toggleInput = document.createElement("input");
  toggleInput.type = "checkbox";
  toggleInput.dataset.softwareToggle = "true";
  toggleInput.checked = included;
  toggleInput.disabled = foldersBusy || (!historyAvailable() && !included);
  toggleInput.setAttribute(
    "aria-describedby",
    showStaysNote ? `${primaryNoteId} ${staysNoteId}` : primaryNoteId,
  );
  toggleInput.onchange = () => {
    if (toggleInput.checked) {
      if (!inSetup) {
        toggleInput.checked = false;
        folderConfirmSoftwareId = folder.id;
        requestRerender();
        return;
      }
      folderConfirmSoftwareId = null;
      void applyFoldersAction({
        op: "set_include_software_packages",
        id: folder.id,
        enabled: true,
      }).then((next) => {
        if (next) {
          void applyFoldersAction({ op: "preview", id: folder.id, span: folderSpan });
        }
      });
      return;
    }
    folderConfirmSoftwareId = null;
    void applyFoldersAction({
      op: "set_include_software_packages",
      id: folder.id,
      enabled: false,
    }).then((next) => {
      if (next && (folder.mode === "setting_up" || folderBringingOlder)) {
        void applyFoldersAction({ op: "preview", id: folder.id, span: folderSpan });
      }
    });
  };
  toggleRow.append(toggleInput, text("span", t("windows.folders.software.toggle")));
  block.append(toggleRow);

  if (!inSetup && folderConfirmSoftwareId === folder.id && !included) {
    const confirmBox = document.createElement("div");
    confirmBox.className = "desk-folder-est";
    confirmBox.dataset.softwareConfirm = "true";
    const confirmTitle = text("p", t("windows.folders.software.confirmtitle"));
    confirmTitle.className = "desk-folder-est-label";
    confirmBox.append(confirmTitle, screenshotsLine(t("windows.folders.software.confirmbody")));
    const actions = document.createElement("div");
    actions.className = "desk-actions";
    const acceptBtn = deskAction(t("windows.folders.software.confirmaction"), () => {
      folderConfirmSoftwareId = null;
      void applyFoldersAction({
        op: "set_include_software_packages",
        id: folder.id,
        enabled: true,
      }).then((next) => {
        if (next && folderBringingOlder) {
          void applyFoldersAction({ op: "preview", id: folder.id, span: folderSpan });
        }
      });
    });
    const cancelBtn = deskAction(t("windows.import.cancelaction"), () => {
      folderConfirmSoftwareId = null;
      requestRerender();
    });
    acceptBtn.disabled = foldersBusy || !historyAvailable();
    cancelBtn.disabled = foldersBusy;
    actions.append(acceptBtn, cancelBtn);
    confirmBox.append(actions);
    block.append(confirmBox);
  }

  const primaryNote = screenshotsLine(
    t(included ? "windows.folders.software.onnote" : "windows.folders.software.offnote"),
  );
  primaryNote.id = primaryNoteId;
  block.append(primaryNote);

  if (showStaysNote) {
    const staysNote = screenshotsLine(t("windows.folders.software.staysnote"));
    staysNote.id = staysNoteId;
    block.append(staysNote);
  }

  return block;
}

function renderFolderPreviewCard(
  folder: FolderSummaryValue,
  doc: FoldersDocumentValue,
  preview: PreviewSummaryValue | null | undefined,
  loading: boolean,
): HTMLElement {
  const card = document.createElement("section");
  card.className = "desk-folder-card";
  automation(card, ids["settings.sources.folders.estimate"]);
  const heading = text("h3", t("windows.folders.preview"));
  card.append(heading);
  const setupSoftwareBlock =
    folder.mode === "setting_up" ? renderSoftwarePackagesBlock(folder, true) : null;

  if (loading || !preview) {
    card.append(screenshotsLine(t("windows.folders.checkingfolder")));
    if (setupSoftwareBlock) card.append(setupSoftwareBlock);
    return card;
  }
  if (preview.failed) {
    card.append(deskReason(t("windows.folders.previewfailed")));
    const retry = deskAction(
      t("windows.desktop.shared.copy.tryagain"),
      () => void applyFoldersAction({ op: "preview", id: folder.id, span: folderSpan }),
      ids["settings.sources.folders.tryAgain"],
    );
    retry.disabled = foldersBusy;
    card.append(retry);
    if (setupSoftwareBlock) card.append(setupSoftwareBlock);
    return card;
  }

  if (preview.first_date) {
    card.append(screenshotsLine(t("windows.folders.previewfrom", {
      date: startedLabel(preview.first_date, new Date().getUTCFullYear()),
    })));
  }
  if (preview.total_items === 0) {
    card.append(screenshotsLine(t("windows.folders.previewzero")));
  } else if (preview.oldest_ms != null && preview.newest_ms != null) {
    const start = shortDateForMs(preview.oldest_ms);
    const end = shortDateForMs(preview.newest_ms);
    card.append(
      screenshotsLine(
        preview.total_items === 1
          ? t("windows.folders.previewspanone", { start, end })
          : t("windows.folders.previewspan", { count: number(preview.total_items), start, end }),
      ),
    );
  } else {
    card.append(
      screenshotsLine(
        preview.total_items === 1
          ? t("windows.folders.previewcountone")
          : t("windows.folders.previewcount", { count: number(preview.total_items) }),
      ),
    );
  }

  const contentPart =
    preview.content_items === 1
      ? t("windows.folders.previewcontentone", { size: formatTransferSize(preview.content_bytes) })
      : t("windows.folders.previewcontentonly", {
          content: number(preview.content_items),
          size: formatTransferSize(preview.content_bytes),
        });
  const metaPart =
    preview.metadata_only_items === 1
      ? t("windows.folders.previewmetaone")
      : t("windows.folders.previewmetaonly", { meta: number(preview.metadata_only_items) });
  if (preview.content_items > 0 && preview.metadata_only_items > 0) {
    card.append(
      screenshotsLine(
        t("windows.folders.previewboth", { content: contentPart, meta: metaPart }),
      ),
    );
  } else if (preview.content_items > 0) {
    card.append(screenshotsLine(contentPart));
  } else if (preview.metadata_only_items > 0) {
    card.append(screenshotsLine(metaPart));
  }

  const cloudItems = preview.cloud_items ?? 0;
  if (cloudItems > 0) {
    const cloudSize = formatTransferSize(preview.cloud_bytes ?? 0);
    const cloudMsg = folder.downloads_from_cloud
      ? cloudItems === 1
        ? t("windows.folders.cloud.previewonone", { size: cloudSize })
        : t("windows.folders.cloud.previewonmany", { count: number(cloudItems), size: cloudSize })
      : cloudItems === 1
        ? t("windows.folders.cloud.previewoffone", { size: cloudSize })
        : t("windows.folders.cloud.previewoffmany", { count: number(cloudItems), size: cloudSize });
    const cloudLine = screenshotsLine(cloudMsg);
    automation(cloudLine, ids["settings.sources.folders.previewCloud"]);
    card.append(cloudLine);
  }

  const estBox = document.createElement("div");
  estBox.className = "desk-folder-est";
  if (!doc.paired) {
    estBox.append(screenshotsLine(t("windows.folders.estunpaired")));
  } else if (doc.offline && !preview.estimate?.from_journal) {
    estBox.append(screenshotsLine(t("windows.folders.estoffline")));
  } else if (preview.estimate) {
    const est = preview.estimate;
    const estLabel = text("p", t("windows.folders.estheading"));
    estLabel.className = "desk-folder-est-label";
    const segText =
      est.segments === 1
        ? t("windows.folders.estsegmentsone")
        : t("windows.folders.estsegmentsmany", { count: number(est.segments) });
    const daysText =
      est.days === 1
        ? t("windows.folders.estdaysone")
        : t("windows.folders.estdaysmany", { count: number(est.days) });
    const thoughtsText =
      est.thoughts === 1
        ? t("windows.folders.estthoughtsone")
        : t("windows.folders.estthoughtsmany", { count: number(est.thoughts) });
    const values = text(
      "p",
      t("windows.folders.estvalues", {
        segments: segText,
        days: daysText,
        thoughts: thoughtsText,
      }),
    );
    values.className = "desk-folder-est-values";
    estBox.append(estLabel, values, screenshotsLine(t("windows.folders.estgloss")));
  }
  card.append(estBox);
  if (setupSoftwareBlock) card.append(setupSoftwareBlock);
  card.append(screenshotsLine(t("windows.folders.scopenote")));
  return card;
}

function renderFoldersPage(body: HTMLElement): HTMLElement {
  const doc: FoldersDocumentValue = latestFolders ?? {
    v: 1,
    folders: [],
    facets: [],
    facets_state: "unpaired",
    computer_paused: false,
    paired: false,
    offline: true,
    journal_lists: null,
  };

  const selected = selectedFolderId
    ? doc.folders.find((f) => f.id === selectedFolderId) ?? null
    : null;
  if (selected) {
    return renderFolderDetail(body, doc, selected);
  }
  if (doc.choice_unsaved) body.append(unsavedChoice("folders"));
  if (doc.add_refused) body.append(deskReason(t("windows.local.save")));

  // Inline path check notices (already added / overlap warning / refusal).
  if (folderPendingCheck && historyAvailable()) {
    const check = folderPendingCheck;
    const card = document.createElement("section");
    card.className = "desk-folder-card";
    if (check.status === "already_added") {
      card.append(deskReason(t("windows.folders.alreadyadded", { folder: check.name })));
      card.append(
        deskAction(t("windows.folders.openfolder", { folder: check.name }), () => {
          void openFolderDetail(check.folder_id);
        }),
      );
    } else if (check.status === "overlaps") {
      automation(card, ids["settings.sources.folders.overlap"]);
      card.append(
        text("h3", t(`windows.folders.overlapheading.${check.target.kind}`, { name: check.target.name })),
        screenshotsLine(t("windows.folders.overlapbody")),
      );
      const actions = document.createElement("div");
      actions.className = "desk-actions";
      const pickOther = deskAction(t("windows.folders.overlapchoose"), () => {
        folderPendingCheck = null;
        void pickAndAddFolder();
      });
      const useAnyway = deskAction(t("windows.folders.overlapoverride"), () => {
        void beginFolderSetup(check.path, check.target);
      });
      pickOther.disabled = foldersBusy;
      useAnyway.disabled = foldersBusy;
      actions.append(pickOther, useAnyway);
      card.append(actions);
    } else if (check.status === "refused") {
      card.append(deskReason(t("windows.folders.refused")));
      const pickOther = deskAction(t("windows.folders.overlapchoose"), () => {
        folderPendingCheck = null;
        void pickAndAddFolder();
      });
      pickOther.disabled = foldersBusy;
      card.append(pickOther);
    }
    body.append(card);
  }

  if (doc.folders.length === 0) {
    body.append(breath(t("windows.folders.intro")));
  }

  const addBtn = deskAction(
    doc.folders.length === 0 ? t("windows.folders.addfolder") : t("windows.folders.addfolderplus"),
    () => void pickAndAddFolder(),
    ids["settings.sources.folders.add"],
  );
  addBtn.disabled = foldersBusy || !historyAvailable();
  body.append(addBtn);

  if (doc.folders.length > 0) {
    const list = document.createElement("div");
    list.className = "desk-folder-list";
    automation(list, ids["settings.sources.folders.list"]);
    for (const folder of doc.folders) {
      const row = document.createElement("button");
      row.type = "button";
      row.className = "desk-folder-row";
      row.dataset.folderId = folder.id;
      row.onclick = () => void openFolderDetail(folder.id);

      const main = document.createElement("span");
      main.className = "desk-folder-row-main";
      const name = text("span", folder.name);
      name.className = "desk-folder-row-name";
      const metaParts = [folder.label];
      if (folder.facet) metaParts.push(folder.facet.title);
      if (folder.progress) {
        metaParts.push(
          t("windows.folders.pageprogresscount", {
            count: folder.progress[1],
            done: number(folder.progress[0]),
            total: number(folder.progress[1]),
          }),
        );
      } else if (folder.waiting > 0 && folder.mode === "on") {
        metaParts.push(t("windows.folders.waitingcount", { count: folder.waiting, display: number(folder.waiting) }));
      }
      const meta = text("span", metaParts.join(" \u00b7 "));
      meta.className = "desk-folder-row-meta";
      main.append(name, meta);

      const word = folderWord(folder);
      const badge = text("span", stateWord(word));
      badge.className = "desk-folder-badge";
      badge.dataset.state = word;
      row.append(main, badge);
      list.append(row);
    }
    body.append(list);

    const totals = deskFactBlock("folders");
    if (totals) body.append(totals);
  }

  return body;
}

function renderPhotoPrimaryStatus(status: PhotoPrimaryStatus): string {
  switch (status.kind) {
    case "scanning":
      return t("windows.folders.photos.statusscanning");
    case "scan_paused":
      return t("windows.folders.photos.statusscanpaused");
    case "choose":
      return t("windows.folders.photos.statuschoose");
    case "paused":
      return t("windows.folders.photos.statuspaused");
    case "counts":
      return t("windows.folders.photos.status", {
        count: status.selected,
        inJournal: number(status.inJournal),
        selected: number(status.selected),
      });
    case "in_journal_only":
      return t("windows.folders.photos.statusinjournal", {
        count: status.count,
        display: number(status.count),
      });
    case "older_scanned":
      return t("windows.folders.photos.statusolderscanned");
    case "new_only_older":
      return t("windows.folders.photos.statusnewonlyolder");
    case "waiting_new":
      return t("windows.folders.photos.statuswaitingnew");
    case "none_yet":
      return t("windows.folders.photos.statusnone");
  }
}

function renderFolderDetail(
  body: HTMLElement,
  doc: FoldersDocumentValue,
  folder: FolderSummaryValue,
): HTMLElement {
  const back = document.createElement("button");
  back.type = "button";
  back.className = "desk-folder-back";
  back.textContent = `\u2039 ${t("windows.folders.back")}`;
  back.onclick = () => {
    selectedFolderId = null;
    folderBringingOlder = false;
    folderConfirmRemoveId = null;
    folderConfirmCloudId = null;
    folderConfirmSoftwareId = null;
    folderPhotoOpenError = null;
    requestRerender();
  };
  body.append(back);

  const head = document.createElement("div");
  head.className = "desk-folder-head";
  const title = text("h2", folder.name);
  title.className = "desk-folder-title";
  const word = folderWord(folder);
  const badge = text("span", stateWord(word));
  badge.className = "desk-folder-badge";
  badge.dataset.state = word;
  head.append(title, badge);
  body.append(head);

  const labelLine = text("p", folder.label);
  labelLine.className = "desk-folder-label";
  body.append(labelLine);
  if (doc.choice_unsaved) body.append(unsavedChoice("folders"));

  // Per-folder controls (pause/resume + turn off / turn on).
  if (folder.mode === "on" || folder.mode === "paused" || folder.mode === "off") {
    const controls = document.createElement("div");
    controls.className = "desk-actions";
    if (folder.mode === "on") {
      const pauseBtn = deskAction(
        t("windows.folders.pauselabel"),
        () => void applyFoldersAction({ op: "pause", id: folder.id }),
        ids["settings.sources.folders.pause"],
      );
      const offBtn = deskAction(
        t("windows.ui.turnoff"),
        () => void applyFoldersAction({ op: "turn_off", id: folder.id }),
        ids["settings.sources.folders.enabled"],
      );
      pauseBtn.disabled = foldersBusy;
      offBtn.disabled = foldersBusy;
      controls.append(pauseBtn, offBtn);
    } else if (folder.mode === "paused") {
      const resumeBtn = deskAction(
        t("windows.folders.resumelabel"),
        () => void applyFoldersAction({ op: "resume", id: folder.id }),
        ids["settings.sources.folders.pause"],
      );
      const offBtn = deskAction(
        t("windows.ui.turnoff"),
        () => void applyFoldersAction({ op: "turn_off", id: folder.id }),
        ids["settings.sources.folders.enabled"],
      );
      resumeBtn.disabled = foldersBusy;
      offBtn.disabled = foldersBusy;
      controls.append(resumeBtn, offBtn);
    } else {
      const onBtn = deskAction(
        t("windows.ui.turnon", { accessiblename: folder.name }),
        () => {
          void applyFoldersAction({ op: "turn_on", id: folder.id }).then((next) => {
            if (next) void applyFoldersAction({ op: "preview", id: folder.id, span: folderSpan });
          });
        },
        ids["settings.sources.folders.enabled"],
      );
      onBtn.disabled = foldersBusy || !historyAvailable();
      controls.append(onBtn);
    }
    body.append(controls);
  }

  // State reason / attention / progress banner.
  if (folder.attention === "missing") {
    body.append(deskReason(t("windows.folders.missing", { folder: folder.name })));
    const fixRow = document.createElement("div");
    fixRow.className = "desk-actions";
    const repointBtn = deskAction(
      t("windows.folders.pickertitle"),
      () => void repointFolder(folder.id),
      ids["settings.sources.folders.repoint"],
    );
    const retryBtn = deskAction(
      t("windows.desktop.shared.copy.tryagain"),
      () => void applyFoldersAction({ op: "retry", id: folder.id }),
      ids["settings.sources.folders.tryAgain"],
    );
    repointBtn.disabled = foldersBusy;
    retryBtn.disabled = foldersBusy;
    fixRow.append(repointBtn, retryBtn);
    body.append(fixRow);
  } else if (folder.attention === "unreadable") {
    body.append(deskReason(t("windows.folders.unreadable", { folder: folder.name })));
    const fixRow = document.createElement("div");
    fixRow.className = "desk-actions";
    const repointBtn = deskAction(
      t("windows.folders.pickertitle"),
      () => void repointFolder(folder.id),
      ids["settings.sources.folders.repoint"],
    );
    const retryBtn = deskAction(
      t("windows.desktop.shared.copy.tryagain"),
      () => void applyFoldersAction({ op: "retry", id: folder.id }),
      ids["settings.sources.folders.tryAgain"],
    );
    repointBtn.disabled = foldersBusy;
    retryBtn.disabled = foldersBusy;
    fixRow.append(repointBtn, retryBtn);
    body.append(fixRow);
  } else if (folder.mode === "paused") {
    body.append(deskReason(t("windows.folders.pausedfolder")));
  } else if (folder.paused_by_computer) {
    body.append(deskReason(t("windows.folders.pausedcomputer")));
  } else if (folder.mode === "on" && !doc.paired) {
    body.append(deskReason(t("windows.folders.unpaired")));
  } else if (folder.mode === "on" && doc.journal_lists === false) {
    body.append(deskReason(t("windows.folders.journalupdate")));
  } else if (folder.mode === "off") {
    body.append(deskReason(t("windows.folders.off")));
  } else if (folder.progress) {
    body.append(
      deskReason(
        t("windows.folders.pageprogresscount", {
          count: folder.progress[1],
          done: number(folder.progress[0]),
          total: number(folder.progress[1]),
        }),
      ),
      screenshotsLine(t("windows.folders.backfillstatus")),
    );
  }

  body.append(breath(t("windows.folders.oneintro", { folder: folder.name })));

  // What comes in (6 kind checkboxes).
  const kindsCard = document.createElement("section");
  kindsCard.className = "desk-folder-card";
  kindsCard.append(text("h3", t("windows.folders.whatcomesin")));
  const kindsWrap = document.createElement("div");
  kindsWrap.className = "desk-folder-kinds";
  const kindDefs: Array<{ key: keyof FolderKindsValue; title: string; desc: string }> = [
    { key: "notes", title: t("windows.folders.kind.notes"), desc: t("windows.folders.kind.notes.desc") },
    { key: "documents", title: t("windows.folders.kind.documents"), desc: t("windows.folders.kind.documents.desc") },
    { key: "transcripts", title: t("windows.folders.kind.transcripts"), desc: t("windows.folders.kind.transcripts.desc") },
    { key: "screenshots", title: t("windows.folders.kind.screenshots"), desc: t("windows.folders.kind.screenshots.desc") },
    { key: "photos", title: t("windows.folders.kind.photos"), desc: t("windows.folders.kind.photos.desc") },
    { key: "other", title: t("windows.folders.kind.other"), desc: t("windows.folders.kind.other.desc") },
  ];
  const anyKindSelected = kindDefs.some((d) => folder.kinds[d.key]);
  for (const def of kindDefs) {
    const row = document.createElement("label");
    row.className = "desk-folder-kind";
    const input = document.createElement("input");
    input.type = "checkbox";
    input.dataset.folderKind = def.key;
    input.checked = folder.kinds[def.key];
    input.disabled = foldersBusy || (!historyAvailable() && folder.mode === "setting_up");
    input.onchange = () => {
      const nextKinds: FolderKindsValue = { ...folder.kinds, [def.key]: input.checked };
      void applyFoldersAction({ op: "set_kinds", id: folder.id, kinds: nextKinds }).then((next) => {
        if (next && (folder.mode === "setting_up" || folderBringingOlder)) {
          void applyFoldersAction({ op: "preview", id: folder.id, span: folderSpan });
        }
      });
    };
    const txt = document.createElement("span");
    txt.className = "desk-folder-kind-text";
    const desc = text("span", def.desc);
    desc.className = "desk-folder-kind-desc";
    txt.append(text("span", def.title), desc);
    row.append(input, txt);
    kindsWrap.append(row);
  }
  kindsCard.append(kindsWrap);
  if (!anyKindSelected) {
    kindsCard.append(deskReason(t("windows.folders.chooseatleastone")));
  } else if (folder.mode === "on" || folder.mode === "paused") {
    kindsCard.append(screenshotsLine(t("windows.folders.kindsgoingforward")));
  }
  body.append(kindsCard);

  if (folder.mode === "on" || folder.mode === "paused") {
    const swCard = renderSoftwarePackagesBlock(folder, false);
    if (swCard) body.append(swCard);
  }

  // Capability-gated shared folder photo selection controls.
  const photoPres = photoSectionPresentation(doc, folder);
  if (photoPres.showSection) {
    const photosCard = document.createElement("section");
    photosCard.className = "desk-folder-card";
    automation(photosCard, ids["settings.sources.folders.photosSection"]);
    photosCard.append(text("h3", t("windows.folders.photos.heading")));

    if (photoPres.showOptInSwitch) {
      const useRow = document.createElement("label");
      useRow.className = "desk-folder-kind";
      const useInput = document.createElement("input");
      useInput.type = "checkbox";
      automation(useInput, ids["settings.sources.folders.photosUseSelection"]);
      useInput.checked = Boolean(folder.photo_path_opted_in);
      useInput.disabled = foldersBusy;
      useInput.onchange = () => {
        folderPhotoOpenError = null;
        void applyFoldersAction({
          op: "set_photo_path",
          id: folder.id,
          enabled: useInput.checked,
          include_history: false,
        });
      };
      useRow.append(useInput, text("span", t("windows.folders.photos.useselection")));
      photosCard.append(useRow);
    }

    if (photoPres.optInCaption) {
      const captionKey =
        photoPres.optInCaption === "off"
          ? "windows.folders.photos.useselectionoff"
          : photoPres.optInCaption === "future_only"
            ? "windows.folders.photos.futureonlynote"
            : photoPres.optInCaption === "setup_intro"
              ? "windows.folders.photos.setupintro"
              : "windows.folders.photos.useselectionon";
      const captionEl = text("p", t(captionKey));
      captionEl.className = "desk-folder-photo-caption";
      photosCard.append(captionEl);
    }

    if (photoPres.showControls) {
      const interpGroup = document.createElement("div");
      interpGroup.className = "desk-folder-photo-group";
      const interpField = document.createElement("fieldset");
      interpField.className = "desk-choices";
      automation(interpField, ids["settings.sources.folders.photosInterpretation"]);
      const interpLegend = document.createElement("legend");
      interpLegend.textContent = t("windows.folders.photos.interpretation");
      interpField.append(interpLegend);

      const currentInterp: FolderInterpretationName = folder.photo_interpretation ?? "mixed";
      const interps: Array<[FolderInterpretationName, string]> = [
        ["mixed", t("windows.folders.photos.mixed")],
        ["personal_photo_collection", t("windows.folders.photos.personal")],
      ];
      for (const [value, labelText] of interps) {
        const choice = document.createElement("label");
        choice.className = "desk-choice";
        const radio = document.createElement("input");
        radio.type = "radio";
        radio.name = `folders-photo-interpretation-${folder.id}`;
        radio.value = value;
        radio.checked = currentInterp === value;
        radio.disabled = foldersBusy;
        radio.onchange = () => {
          if (radio.checked) {
            void applyFoldersAction({
              op: "set_photo_interpretation",
              id: folder.id,
              interpretation: value,
            });
          }
        };
        choice.append(radio, text("span", labelText));
        interpField.append(choice);
      }
      interpGroup.append(interpField);
      const interpNote = text("p", t("windows.folders.photos.interpretationnote"));
      interpNote.className = "desk-folder-photo-caption";
      interpGroup.append(interpNote);
      photosCard.append(interpGroup);

      const keepGroup = document.createElement("div");
      keepGroup.className = "desk-folder-photo-group";
      const keepRow = document.createElement("label");
      keepRow.className = "desk-folder-kind";
      const keepInput = document.createElement("input");
      keepInput.type = "checkbox";
      automation(keepInput, ids["settings.sources.folders.photosKeepOriginals"]);
      keepInput.checked = Boolean(folder.keep_originals);
      keepInput.disabled = foldersBusy;
      keepInput.onchange = () => {
        void applyFoldersAction({
          op: "set_keep_originals",
          id: folder.id,
          enabled: keepInput.checked,
        });
      };
      keepRow.append(keepInput, text("span", t("windows.folders.photos.keeporiginals")));
      keepGroup.append(keepRow);
      const keepNote = text("p", t("windows.folders.photos.keeporiginalsnote"));
      keepNote.className = "desk-folder-photo-caption";
      keepGroup.append(keepNote);
      photosCard.append(keepGroup);

      if (photoPres.showStatus && photoPres.primaryStatus) {
        const statusBox = document.createElement("div");
        statusBox.className = "desk-folder-photo-status";
        automation(statusBox, ids["settings.sources.folders.photosStatus"]);

        const primaryEl = text("p", renderPhotoPrimaryStatus(photoPres.primaryStatus));
        primaryEl.className = "desk-folder-photo-status-primary";
        statusBox.append(primaryEl);

        if (photoPres.waitingOnDevice > 0) {
          const el = text(
            "p",
            t("windows.folders.photos.waitingdevice", {
              count: photoPres.waitingOnDevice,
              display: number(photoPres.waitingOnDevice),
            }),
          );
          el.className = "desk-folder-photo-status-detail";
          statusBox.append(el);
        }
        if (photoPres.unavailable > 0) {
          const el = text(
            "p",
            t("windows.folders.photos.unavailablecount", {
              count: photoPres.unavailable,
              display: number(photoPres.unavailable),
            }),
          );
          el.className = "desk-folder-photo-status-detail";
          statusBox.append(el);
        }
        if (photoPres.selectedOriginals > 0) {
          const el = text(
            "p",
            t("windows.folders.photos.statusoriginals", {
              count: photoPres.selectedOriginals,
              display: number(photoPres.selectedOriginals),
            }),
          );
          el.className = "desk-folder-photo-status-detail";
          statusBox.append(el);
        }
        if (photoPres.undated > 0) {
          const el = text(
            "p",
            t("windows.folders.photos.statusundated", {
              count: photoPres.undated,
              display: number(photoPres.undated),
            }),
          );
          el.className = "desk-folder-photo-status-detail";
          statusBox.append(el);
        }
        photosCard.append(statusBox);
      }

      if (photoPres.exportNotice) {
        const noticeEl = text(
          "p",
          t(
            photoPres.exportNotice === "google_takeout"
              ? "windows.folders.photos.exporttakeout"
              : "windows.folders.photos.exportgeneric",
          ),
        );
        noticeEl.className = "desk-folder-photo-notice";
        automation(noticeEl, ids["settings.sources.folders.photosExportNotice"]);
        photosCard.append(noticeEl);
      }

      if (photoPres.showScanOlderAction || photoPres.journalAction.kind !== "none") {
        const actionsRow = document.createElement("div");
        actionsRow.className = "desk-actions desk-folder-photo-actions";
        if (photoPres.showScanOlderAction) {
          const scanOlderBtn = deskAction(
            t("windows.folders.photos.scanolder"),
            () => {
              folderPhotoOpenError = null;
              void applyFoldersAction({ op: "scan_older_photo_history", id: folder.id });
            },
            ids["settings.sources.folders.photosScanOlder"],
          );
          scanOlderBtn.disabled = foldersBusy;
          actionsRow.append(scanOlderBtn);
        }
        if (photoPres.journalAction.kind !== "none") {
          const journalAct = photoPres.journalAction;
          const btnLabel =
            journalAct.kind === "choose_initial"
              ? t("windows.folders.photos.chooseinjournal")
              : journalAct.kind === "choose_older"
                ? t("windows.folders.photos.chooseolderinjournal")
                : t("windows.folders.photos.openjournal");
          const openBtn = deskAction(
            btnLabel,
            () => {
              const targetFolderId = folder.id;
              folderPhotoOpenError = null;
              requestRerender();
              void invoke("open_journal_path", { path: journalAct.path }).catch(() => {
                if (selectedFolderId !== targetFolderId) return;
                folderPhotoOpenError = t("windows.addmore.openfailed");
                requestRerender();
              });
            },
            ids["settings.sources.folders.photosOpenJournal"],
          );
          if (journalAct.prominent) {
            openBtn.classList.add("desk-folder-primary");
          }
          openBtn.disabled = foldersBusy;
          actionsRow.append(openBtn);
        }
        photosCard.append(actionsRow);
      }

      if (folderPhotoOpenError) {
        photosCard.append(deskReason(folderPhotoOpenError));
      }
    }

    body.append(photosCard);
  }

  // Cloud-backed folder downloads switch (off by default, confirmation before enabling).
  const cloudWaiting = folder.cloud_waiting ?? 0;
  const previewCloudItems = folder.preview?.cloud_items ?? 0;
  const showCloudCard =
    Boolean(folder.is_cloud_folder) ||
    Boolean(folder.downloads_from_cloud) ||
    cloudWaiting > 0 ||
    previewCloudItems > 0;
  if (showCloudCard) {
    const cloudCard = document.createElement("section");
    cloudCard.className = "desk-folder-card";
    cloudCard.append(text("h3", t("windows.folders.cloud.heading")));

    const toggleRow = document.createElement("label");
    toggleRow.className = "desk-folder-kind";
    const toggleInput = document.createElement("input");
    toggleInput.type = "checkbox";
    automation(toggleInput, ids["settings.sources.folders.cloudToggle"]);
    toggleInput.checked = Boolean(folder.downloads_from_cloud);
    toggleInput.disabled = foldersBusy || (!historyAvailable() && !folder.downloads_from_cloud);
    toggleInput.onchange = () => {
      if (toggleInput.checked) {
        // Hold off enabling until the owner confirms the plain explanation.
        toggleInput.checked = false;
        folderConfirmCloudId = folder.id;
        requestRerender();
        return;
      }
      folderConfirmCloudId = null;
      void applyFoldersAction({
        op: "set_downloads_from_cloud",
        id: folder.id,
        enabled: false,
      }).then((next) => {
        if (next && (folder.mode === "setting_up" || folderBringingOlder)) {
          void applyFoldersAction({ op: "preview", id: folder.id, span: folderSpan });
        }
      });
    };
    toggleRow.append(toggleInput, text("span", t("windows.folders.cloud.toggle")));
    cloudCard.append(toggleRow);

    if (folderConfirmCloudId === folder.id && !folder.downloads_from_cloud) {
      const confirmBox = document.createElement("div");
      confirmBox.className = "desk-folder-est";
      automation(confirmBox, ids["settings.sources.folders.cloudConfirm"]);
      const confirmTitle = text("p", t("windows.folders.cloud.confirmtitle"));
      confirmTitle.className = "desk-folder-est-label";
      confirmBox.append(confirmTitle, screenshotsLine(t("windows.folders.cloud.confirmbody")));
      const approxBytes =
        folder.mode === "setting_up" || folderBringingOlder
          ? (folder.preview?.cloud_bytes ?? folder.cloud_waiting_bytes ?? 0)
          : (folder.cloud_waiting_bytes ?? folder.preview?.cloud_bytes ?? 0);
      if (approxBytes > 0) {
        confirmBox.append(
          screenshotsLine(
            t("windows.folders.cloud.confirmsize", { size: formatTransferSize(approxBytes) }),
          ),
        );
      }
      const actions = document.createElement("div");
      actions.className = "desk-actions";
      const acceptBtn = deskAction(t("windows.folders.cloud.confirmaction"), () => {
        folderConfirmCloudId = null;
        void applyFoldersAction({
          op: "set_downloads_from_cloud",
          id: folder.id,
          enabled: true,
        }).then((next) => {
          if (next && (folder.mode === "setting_up" || folderBringingOlder)) {
            void applyFoldersAction({ op: "preview", id: folder.id, span: folderSpan });
          }
        });
      });
      const cancelBtn = deskAction(t("windows.import.cancelaction"), () => {
        folderConfirmCloudId = null;
        requestRerender();
      });
      acceptBtn.disabled = foldersBusy || !historyAvailable();
      cancelBtn.disabled = foldersBusy;
      actions.append(acceptBtn, cancelBtn);
      confirmBox.append(actions);
      cloudCard.append(confirmBox);
    }

    if (folder.mode !== "setting_up" && cloudWaiting > 0) {
      let statusMsg: string | null = null;
      if (!folder.downloads_from_cloud) {
        statusMsg =
          cloudWaiting === 1
            ? t("windows.folders.cloud.waitingoffone")
            : t("windows.folders.cloud.waitingoffmany", { count: number(cloudWaiting) });
      } else if (folder.cloud_pause_reason === "metered_network") {
        statusMsg =
          cloudWaiting === 1
            ? t("windows.folders.cloud.pausedmeteredone")
            : t("windows.folders.cloud.pausedmeteredmany", { count: number(cloudWaiting) });
      } else if (folder.cloud_pause_reason === "battery_saver") {
        statusMsg =
          cloudWaiting === 1
            ? t("windows.folders.cloud.pausedbatteryone")
            : t("windows.folders.cloud.pausedbatterymany", { count: number(cloudWaiting) });
      } else if (folder.cloud_pause_reason === "offline") {
        statusMsg =
          cloudWaiting === 1
            ? t("windows.folders.cloud.pausedofflineone")
            : t("windows.folders.cloud.pausedofflinemany", { count: number(cloudWaiting) });
      } else if (
        folder.mode === "on" &&
        !folder.paused_by_computer &&
        doc.journal_lists !== false &&
        folder.cloud_pause_reason !== "system_suspending"
      ) {
        statusMsg =
          cloudWaiting === 1
            ? t("windows.folders.cloud.downloadingone")
            : t("windows.folders.cloud.downloadingmany", { count: number(cloudWaiting) });
      }
      if (statusMsg) {
        const statusEl = deskReason(statusMsg);
        automation(statusEl, ids["settings.sources.folders.cloudStatus"]);
        cloudCard.append(statusEl);
      }
    }

    cloudCard.append(
      screenshotsLine(
        t(folder.downloads_from_cloud ? "windows.folders.cloud.onnote" : "windows.folders.cloud.offnote"),
      ),
    );
    body.append(cloudCard);
  }

  // Optional facet selector.
  const facetCard = document.createElement("section");
  facetCard.className = "desk-folder-card";
  facetCard.append(text("h3", t("windows.folders.facetheading")));
  if (!historyAvailable() || doc.facets_state === "unpaired") {
    facetCard.append(screenshotsLine(t("windows.folders.facetunpaired")));
  } else if (doc.facets_state === "offline" && doc.facets.length === 0) {
    // A journal that answers but doesn't list folders is too old for them, not offline.
    facetCard.append(
      screenshotsLine(
        t(doc.journal_lists === false ? "windows.folders.facetjournalupdate" : "windows.folders.facetoffline"),
      ),
    );
  } else {
    const select = document.createElement("select");
    select.className = "desk-folder-select";
    automation(select, ids["settings.sources.folders.facet"]);
    select.disabled = foldersBusy;
    const noneOpt = document.createElement("option");
    noneOpt.value = "";
    noneOpt.textContent = t("windows.folders.facetnone");
    select.append(noneOpt);
    const options = [...doc.facets];
    if (folder.facet && !options.some((o) => o.name === folder.facet?.name)) {
      options.push(folder.facet);
    }
    for (const opt of options) {
      const el = document.createElement("option");
      el.value = opt.name;
      el.textContent = opt.title;
      select.append(el);
    }
    select.value = folder.facet?.name ?? "";
    select.onchange = () => {
      const picked = options.find((o) => o.name === select.value) ?? null;
      void applyFoldersAction({ op: "set_facet", id: folder.id, facet: picked });
    };
    facetCard.append(select);
    const helpText = !folder.facet
      ? t("windows.folders.facethelpnone")
      : folder.mode === "setting_up" && !folder.returning
        ? t("windows.folders.facethelpsetup", { facet: folder.facet.title })
        : t("windows.folders.facethelpactive", { facet: folder.facet.title });
    facetCard.append(screenshotsLine(helpText));
  }
  body.append(facetCard);

  // History chooser + preview + confirm (during setup OR "bring in older files").
  const showChooser = folder.mode === "setting_up" || folderBringingOlder;
  if (showChooser && historyAvailable()) {
    const chooser = document.createElement("fieldset");
    chooser.className = "desk-choices";
    automation(chooser, ids["settings.sources.folders.span"]);
    const legend = document.createElement("legend");
    legend.textContent = t("windows.folders.frombefore");
    chooser.append(legend);
    const spans: Array<[FolderSpanName, string]> = [
      ["thirty_days", t("windows.folders.spanthirty")],
      ["six_months", t("windows.folders.spansixmonths")],
      ["year", t("windows.folders.spanyear")],
      ["all", t("windows.folders.spanall")],
      ["nothing", t("windows.folders.spannothing")],
    ];
    for (const [span, labelText] of spans) {
      const choice = document.createElement("label");
      choice.className = "desk-choice";
      const input = document.createElement("input");
      input.type = "radio";
      input.name = "folders-span";
      input.value = span;
      input.checked = folderSpan === span;
      input.disabled = foldersBusy;
      input.onchange = () => {
        folderSpan = span;
        void applyFoldersAction({ op: "preview", id: folder.id, span });
      };
      choice.append(input, text("span", labelText));
      chooser.append(choice);
    }
    body.append(chooser);
    if (photoPres.showSpanActivityOnlyNote) {
      const spanNote = text("p", t("windows.folders.photos.spanactivityonly"));
      spanNote.className = "desk-folder-photo-caption";
      automation(spanNote, ids["settings.sources.folders.photosSpanNote"]);
      body.append(spanNote);
    }

    const loadingPreview =
      folderPreviewLoadingId === folder.id ||
      (folder.preview?.span != null && folder.preview.span !== folderSpan);
    body.append(renderFolderPreviewCard(folder, doc, folder.preview, loadingPreview));

    body.append(
      breath(
        folder.returning || folderBringingOlder
          ? t("windows.folders.norepeat")
          : t("windows.folders.nothinguntilconfirm"),
      ),
    );

    const previewCount = folder.preview?.total_items ?? 0;
    const confirmLabel =
      loadingPreview || !folder.preview
        ? t("windows.folders.checkingfolder")
        : folderSpan === "nothing" || previewCount === 0
          ? t("windows.folders.startfromtoday")
          : previewCount === 1
            ? t("windows.folders.bringinone")
            : t("windows.folders.bringinmany", { count: number(previewCount) });
    const confirmBtn = deskAction(
      confirmLabel,
      () => {
        folderBringingOlder = false;
        void applyFoldersAction({ op: "confirm", id: folder.id, span: folderSpan });
      },
      ids["settings.sources.folders.confirm"],
    );
    confirmBtn.disabled =
      foldersBusy || !anyKindSelected || loadingPreview || !folder.preview || folder.preview.failed;
    body.append(confirmBtn);
  } else if (folder.mode === "on") {
    const olderBtn = deskAction(t("windows.folders.bringinolder"), () => {
      folderBringingOlder = true;
      folderSpan = "thirty_days";
      void applyFoldersAction({ op: "preview", id: folder.id, span: folderSpan });
    });
    olderBtn.disabled = foldersBusy || !historyAvailable();
    body.append(olderBtn);
  }

  // Facts block.
  const facts = document.createElement("div");
  facts.className = "desk-facts";
  facts.append(
    screenshotsLine(t("windows.folders.stays")),
    screenshotsLine(folder.kinds.other ? t("windows.folders.otheron") : t("windows.folders.otheroff")),
  );
  if (folder.overlap) {
    facts.append(
      screenshotsLine(t(`windows.folders.overlapfact.${folder.overlap.kind}`, { name: folder.overlap.name })),
    );
  }
  if (folder.attention == null) {
    const repoint = deskAction(
      t("windows.folders.pickertitle"),
      () => void repointFolder(folder.id),
      ids["settings.sources.folders.repoint"],
    );
    repoint.disabled = foldersBusy || !historyAvailable();
    facts.append(
      screenshotsFact(t("windows.folders.folderlabel"), selectable(text("span", folder.path)), repoint),
    );
  } else {
    facts.append(
      screenshotsFact(t("windows.folders.folderlabel"), selectable(text("span", folder.path))),
    );
  }
  if (folder.last_checked_ms != null) {
    facts.append(screenshotsFact(SCREENSHOTS_COPY.S18, lastSyncedLabel(folder.last_checked_ms, nowSecs())));
  }
  if (folder.waiting > 0) {
    facts.append(screenshotsFact(SCREENSHOTS_COPY.S19, number(folder.waiting)));
  }
  body.append(facts);

  if (folder.attention == null && folder.cant_read > 0) {
    const msg =
      folder.cant_read === 1
        ? t("windows.folders.cantreadone")
        : t("windows.folders.cantreadmany", { count: number(folder.cant_read) });
    body.append(deskReason(msg));
    const retry = deskAction(
      t("windows.desktop.shared.copy.tryagain"),
      () => void applyFoldersAction({ op: "retry", id: folder.id }),
      ids["settings.sources.folders.tryAgain"],
    );
    retry.disabled = foldersBusy;
    body.append(retry);
  }

  if (folder.fallback_to_details > 0) {
    const msg =
      folder.fallback_to_details === 1
        ? t("windows.folders.fallbackone")
        : t("windows.folders.fallbackmany", { count: number(folder.fallback_to_details) });
    body.append(deskReason(msg));
  }

  // Quiet remove folder footer with inline confirmation.
  const footer = document.createElement("div");
  footer.className = "desk-folder-footer";
  if (folderConfirmRemoveId === folder.id) {
    const confirmCard = document.createElement("section");
    confirmCard.className = "desk-folder-card";
    confirmCard.append(
      text("h3", t("windows.folders.removeheading", { folder: folder.name })),
      screenshotsLine(t("windows.folders.removebody", { folder: folder.name })),
    );
    const actions = document.createElement("div");
    actions.className = "desk-actions";
    const confirmRemove = deskAction(
      t("windows.folders.remove"),
      () => {
        void applyFoldersAction({ op: "remove", id: folder.id }).then((next) => {
          if (next && !next.folders.some((f) => f.id === folder.id)) {
            folderConfirmRemoveId = null;
            selectedFolderId = null;
            requestRerender();
          }
        });
      },
      ids["settings.sources.folders.remove"],
    );
    const cancelRemove = deskAction(t("windows.import.cancelaction"), () => {
      folderConfirmRemoveId = null;
      requestRerender();
    });
    confirmRemove.disabled = foldersBusy;
    cancelRemove.disabled = foldersBusy;
    actions.append(confirmRemove, cancelRemove);
    confirmCard.append(actions);
    footer.append(confirmCard);
  } else {
    const removeBtn = deskAction(
      t("windows.folders.remove"),
      () => {
        folderConfirmRemoveId = folder.id;
        requestRerender();
      },
      ids["settings.sources.folders.remove"],
    );
    removeBtn.disabled = foldersBusy;
    footer.append(removeBtn);
  }
  body.append(footer);
  return body;
}

function pollObsidianStatus(): Promise<void> {
  if (settingsInactive() || obsidianBusy) {
    return Promise.resolve();
  }
  if (!latestObsidian || (latestObsidian.state === "off" && !obsidianUnsaved)) {
    return Promise.resolve();
  }
  return refreshObsidianStatus();
}

function handleSettingsInactiveTransition(): void {
  discoveryImportVisibleCycle = false;
  setProofWindowActive(false);
  syncGlowGuideLoop?.();
  syncTilesWatch();
}

function runSettingsFocusOrRestore(kind: "restore" | "focus"): void {
  if (settingsInactive() || !latestHealth) return;
  const now = Date.now();
  if (kind === "focus" && now - lastSettingsFocusOrRestoreAt < SETTINGS_FOCUS_COALESCE_MS) {
    return;
  }
  lastSettingsFocusOrRestoreAt = now;
  if (kind === "restore") {
    setProofWindowActive(true);
    syncGlowGuideLoop?.();
    syncTilesWatch(true);
    const phase = latestHealth?.sync.pairing.phase;
    if (!latestHealth || (phase !== "paired" && phase !== "awaiting_confirmation")) {
      void refreshStorage();
    }
    void refreshBrowserStatus();
    void refreshObsidianStatus();
    void refreshScreenshotsStatus();
    void refreshFoldersStatus();
    void refreshAgentSessionsStatus();
    void refreshImportStatus();
    void refreshImportDiscoveryStatus();
    void refreshMigrationState(true);
    void refreshRemotes("focus");
    void refreshSourcesCatalog(false);
    refreshPairingPrefillOnFocus();
    if (glowEnabled) void refreshGlow();
    void refreshTiles();
    void refreshNotices();
    void refreshHello();
    if (deskPane === "technical") {
      void refreshQuarantinedSegments();
    }
    void maybeEnterDiscoveryPane();
    void maybeMarkDiscoverySeen();
    if (forceRerenderWhileInactive) {
      rerender();
    } else if (renderDirtyWhileInactive || pendingRerender) {
      renderDirtyWhileInactive = false;
      requestRerender();
    }
    return;
  }
  void refreshHello();
  void refreshNotices();
  void refreshRemotes("focus");
  void refreshSourcesCatalog(false);
  void refreshImportDiscoveryStatus();
  void refreshAgentSessionsStatus();
  refreshPairingPrefillOnFocus();
  syncTilesWatch(true);
}

async function boot(): Promise<void> {
  if (label === "about") {
    setLatestHealth(await invoke<HealthDump>("get_health").catch(() => null));
    rerender();
    return;
  }
  // Register the native minimize listener BEFORE querying initial state and
  // BEFORE initial rerender -> syncTilesWatch so an early minimize event wins
  // over a stale query response.
  await listen<boolean>("settings://minimized", (event) => {
    const next = Boolean(event.payload);
    minimizedEventSeen = true;
    const wasInactive = windowHiddenOrMinimized();
    windowMinimized = next;
    const isInactive = windowHiddenOrMinimized();
    if (!wasInactive && isInactive) {
      handleSettingsInactiveTransition();
    } else if (wasInactive && !isInactive) {
      runSettingsFocusOrRestore("restore");
    }
  }).catch(() => undefined);

  const [initialMinimized, health, storage, update, exclusions, apps, hotkey, micCfg, mics, migration, counters] =
    await Promise.all([
      invoke<boolean>("settings_is_minimized").catch(() => false),
      invoke<HealthDump>("get_health").catch(() => null),
      invoke<StorageInfo>("storage_info").catch(() => null),
      invoke<UpdateView>("update_get").catch(() => null),
      invoke<ExclusionRules>("get_exclusions").catch(() => null),
      invoke<RunningApp[]>("list_running_apps").catch(() => [] as RunningApp[]),
      invoke<HotkeyView>("get_hotkey").catch(() => null),
      invoke<MicView>("get_mic_config").catch(() => null),
      invoke<MicDeviceRef[]>("list_mic_devices").catch(() => [] as MicDeviceRef[]),
      invoke<MigrationSnapshot>("pairing_migration_state").catch(
        () => ({ migration: null, issue: "storage_unavailable" }) as MigrationSnapshot,
      ),
      invoke<CounterDocument | null>("get_source_counters").catch(() => null),
      refreshHello(false),
      refreshNotices(false),
    ]);
  if (!minimizedEventSeen) {
    windowMinimized = Boolean(initialMinimized);
  }
  setLatestHealth(health);
  latestCounters = counters ?? null;
  countersFor = latestHealth;
  latestStorage = storage;
  latestUpdate = update;
  latestExclusions = exclusions;
  runningApps = apps;
  latestHotkey = hotkey;
  latestMic = micCfg;
  micDevices = mics;
  latestMigration = migration ?? { migration: null, issue: null };
  migrationOfferBinding = latestMigration.migration?.offer_binding ?? null;
  migrationRefreshAt = Date.now();
  await refreshBrowserStatus(false);
  await refreshObsidianStatus();
  await refreshRemotes("cached", false);
  await refreshTiles();
  if (glowEnabled) await refreshGlow();
  await refreshScreenshotsStatus();
  await refreshFoldersStatus();
  await refreshAgentSessionsStatus();
  await refreshImportStatus();
  await refreshImportDiscoveryStatus();
  rerender();
  if (latestHealth?.sync.pairing.phase === "paired") {
    void refreshSourcesCatalog(false);
  }
}

function updatePauseLabels(): void {
  if (pauseStatusEls.length === 0) return;
  const secs = latestHealth?.pause?.seconds_remaining;
  if (latestHealth?.app_state !== "paused" || secs == null || healthReceivedAt == null) {
    return;
  }
  const remaining = Math.max(0, secs - (nowSecs() - healthReceivedAt));
  const labelText = pausedStatusText(remaining);
  for (const el of pauseStatusEls) {
    if (el.textContent !== labelText) {
      el.textContent = labelText;
    }
  }
}

export function start(): void {
  applyDocumentLocale();
  installFrontendErrorHandlers();

  const queriedRoot = document.querySelector<HTMLDivElement>("#app");
  if (!queriedRoot) {
    throw new Error("missing app root");
  }
  root = queriedRoot;

  try {
    wizardInProgress = localStorage.getItem(wizardResumeKey) === "1";
  } catch {
    wizardInProgress = false;
  }
  const queriedRoute = new URLSearchParams(window.location.search).get("route");
  if (queriedRoute && nativeSettingsRoute(queriedRoute)) {
    startupDestination = queriedRoute;
    focusPaneTitleOnRender = true;
  }

  // The app draws Home's window buttons over the page and keeps this right for
  // the owner's text size.
  const top = document.documentElement.style;
  if (label === "settings" && !top.getPropertyValue("--window-top")) top.setProperty("--window-top", "32px");

  const styleEl = document.createElement("style");
  styleEl.textContent = NATIVE_FEEL_CSS + MARK_CSS;
  document.head.append(styleEl);

  const setupStyleEl = document.createElement("style");
  setupStyleEl.textContent = setupFrameCss;
  document.head.append(setupStyleEl);

  document.addEventListener("contextmenu", (event) => {
    if (isTextEntryTarget(event.target)) {
      return;
    }
    event.preventDefault();
  });

  document.addEventListener("keydown", (event) => {
    const key = event.key;
    const lowerKey = key.toLowerCase();
    const ctrlOrMeta = event.ctrlKey || event.metaKey;
    const zoomKey = key === "+" || key === "=" || key === "-" || key === "_" || key === "0";
    const blocked =
      key === "F5" ||
      key === "F3" ||
      key === "F7" ||
      (ctrlOrMeta &&
        (lowerKey === "r" ||
          lowerKey === "p" ||
          lowerKey === "f" ||
          zoomKey));

    if (blocked) {
      event.preventDefault();
    }
  });

  document.addEventListener(
    "wheel",
    (event) => {
      if (event.ctrlKey) {
        event.preventDefault();
      }
    },
    { passive: false },
  );

  // Flush a deferred background rerender once interaction ends. focusout fires before
  // the new focus settles, so recheck on a microtask (the blur->focusout->focus->focusin
  // sequence dispatches synchronously, so document.activeElement is settled by then) —
  // focus moving control->control doesn't flush; only settling onto a non-control does.
  document.addEventListener(
    "focusout",
    () => {
      queueMicrotask(() => {
        if (pendingRerender && !isInteractiveControlActive()) {
          if (label === "settings" && windowHiddenOrMinimized()) {
            renderDirtyWhileInactive = true;
            pendingRerender = false;
          } else {
            rerender();
          }
        }
      });
    },
    true,
  );

  watchPresses();

  narrowNav = window.matchMedia("(max-width: 719px)");

  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && latestMigration?.migration?.offer_available) {
      migrationPromptHidden = true;
      migrationFlow = null;
      selectedMigrationDevice = null;
      requestRerender();
      return;
    }
    if (event.key !== "Escape" || !narrowNav.matches) {
      return;
    }
    const shell = settingsShell();
    if (shell && navOverlayOpen(shell)) {
      closeNavOverlay(true);
    }
  });

  document.addEventListener("click", (event) => {
    if (!narrowNav.matches) {
      return;
    }
    const shell = settingsShell();
    if (!shell || !navOverlayOpen(shell)) {
      return;
    }
    const target = event.target;
    if (!(target instanceof Node)) {
      return;
    }
    const element = target instanceof Element ? target : target.parentNode;
    if (!(element instanceof Element)) {
      return;
    }
    if (element.closest(".settings-rail") || element.closest(".settings-hamburger")) {
      return;
    }
    closeNavOverlay(true);
  });

  label = getCurrentWindow().label;

  void boot();
  if (label === "about") {
    void listen<HealthDump>("health://changed", (event) => {
      setLatestHealth(event.payload);
      requestRerender();
    });
    return;
  }

  // The URL and later selections share one slot, even during the refreshes in boot().
  const navigate = (target: string) => {
    startupDestination = target;
    if (target === "dashboard-lock") void refreshHello();
    if (latestHealth) {
      closeNavOverlay();
      rerender();
    }
  };
  let receivedNavigation = false;
  void listen<string>("settings://navigate", (event) => {
    receivedNavigation = true;
    navigate(event.payload);
  }).then(async () => {
    const pending = await invoke<string | null>("settings_navigation_ready");
    if (pending && !receivedNavigation) navigate(pending);
  });
  void listen<HealthDump>("health://changed", (event) => {
    const prevPhase = latestHealth?.sync.pairing.phase;
    const prevHomeShowsPairing = latestHealth ? homeShowsPairing(latestHealth) : false;
    const prevQuarantined = latestHealth?.sync.upload.quarantined_segments ?? 0;
    const prevHeld = latestHealth?.sync.upload.pending_segments ?? null;
    const nextQuarantined = event.payload.sync.upload.quarantined_segments ?? 0;
    const lostPair = remoteDevices.length > 0 && (event.payload.sync.pairing.phase !== "paired" ||
      event.payload.sync.pairing.binding !== remoteBinding);
    setLatestHealth(event.payload);
    if (lostPair) {
      remoteRequest++;
      remoteBinding = "";
      remoteDevices = [];
    }
    const phase = event.payload.sync.pairing.phase;
    const connectShouldYield = (welcomeConnectOpen || homeConnectOpen) && !dedicatedConnectActive(event.payload);
    const handoffToggled = homeShowsPairing(event.payload) !== prevHomeShowsPairing;
    const requiresForcedRerender =
      lostPair ||
      connectShouldYield ||
      handoffToggled ||
      (phase !== prevPhase && dedicatedConnectActive(event.payload));
    if (settingsInactive()) {
      renderDirtyWhileInactive = true;
      if (requiresForcedRerender) {
        forceRerenderWhileInactive = true;
      }
      return;
    }
    if (lostPair) {
      rerender();
    }
    if (deskPane === "technical" && nextQuarantined !== prevQuarantined) {
      void refreshQuarantinedSegments();
    }
    // Before a journal is connected, home shows what this PC keeps; it grows as segments seal.
    if (phase !== "paired" && phase !== "awaiting_confirmation" &&
        event.payload.sync.upload.pending_segments !== prevHeld) void refreshStorage();
    void refreshBrowserStatus();
    void refreshObsidianStatus();
    void refreshScreenshotsStatus();
    void refreshFoldersStatus();
    void refreshAgentSessionsStatus();
    void refreshImportStatus();
    void refreshImportDiscoveryStatus();
    void refreshMigrationState();
    if (connectShouldYield || handoffToggled || (phase !== prevPhase && dedicatedConnectActive(event.payload))) {
      rerender();
    } else {
      requestRerender();
    }
  });
  void listen("browser://changed", () => {
    if (!settingsInactive()) void refreshBrowserStatus();
  });
  void listen("import-discovery://changed", () => {
    if (!settingsInactive()) void refreshImportDiscoveryStatus();
  });
  void listen("folders://changed", () => {
    if (!settingsInactive()) void refreshFoldersStatus();
  });
  void listen<ImportDocument>("import://changed", (event) => {
    latestImport = event.payload;
    countersFor = null;
    if (settingsInactive()) {
      renderDirtyWhileInactive = true;
      return;
    }
    requestRerender();
  });
  void listen<UpdateView>("update://changed", (event) => {
    latestUpdate = event.payload;
    if (settingsInactive()) {
      renderDirtyWhileInactive = true;
      return;
    }
    requestRerender();
  });
  void listen("shared-sources://changed", () => {
    if (!settingsInactive()) void refreshRemotes("cached");
  });
  if (glowEnabled) {
    void listen("glow://changed", () => {
      if (!settingsInactive()) void refreshGlow();
    });
  }
  void listen("tiles://changed", () => {
    if (!settingsInactive()) void refreshTiles();
  });
  void listen("notices://changed", () => {
    if (!settingsInactive()) void refreshNotices();
  });
  window.addEventListener("blur", () => setProofWindowActive(false));
  const onSettingsFocus = (): void => {
    setProofWindowActive(!windowHiddenOrMinimized());
    if (!settingsInactive()) {
      runSettingsFocusOrRestore("focus");
    }
  };
  window.addEventListener("focus", onSettingsFocus);
  document.addEventListener("visibilitychange", () => {
    if (windowHiddenOrMinimized()) {
      handleSettingsInactiveTransition();
    } else {
      runSettingsFocusOrRestore("restore");
    }
  });
  window.addEventListener("pagehide", () => setProofWindowActive(false));
  void listen("proof://inactive", handleProofInactive);
  void listen("tauri://focus", onSettingsFocus);
  void listen<PreviewSnapshot>("preview://changed", (event) => {
    applyPreview(event.payload ?? {});
  });

  // Live last-checked clock: tick the relative string once a second without a full
  // re-render (the JS analog of the macOS TimelineView; <60s -> "just now").
  setInterval(() => {
    if (settingsInactive()) return;
    if (lastCheckedEl && latestUpdate) {
      const nextText = lastCheckedRelative(latestUpdate, nowSecs());
      if (lastCheckedEl.textContent !== nextText) {
        lastCheckedEl.textContent = nextText;
      }
    }
    updatePauseLabels();
    updateStatusClocks();
    updateSharedClocks();
    lookForFoundJournal();
    lapseFoundJournalPress();
  }, 1000);
  setInterval(() => {
    if (settingsInactive()) return;
    void pollBrowserStatus();
    void pollObsidianStatus();
    void pollScreenshotsStatus();
    void pollFoldersStatus();
    void pollAgentSessionsStatus();
    void pollImportDiscoveryStatus();
  }, 2500);
}

export const __test__ = {
  refreshRemotes,
  refreshTiles,
  setTiles(view: TilesView | null) {
    latestTiles = view;
  },
  refreshSourcesCatalog,
  refreshPairingPrefillOnFocus,
  lookForFoundJournal,
  lapseFoundJournalPress,
  journalConnectionIsCurrent,
  deskJournalInput,
  deskFacts,
  foundJournalPending: () => foundJournalLookInFlight,
  getHealth: () => latestHealth,
  updateStatusClocks,
  setRoot(el: HTMLDivElement) {
    root = el;
  },
  setLabel(l: string) {
    label = l;
  },
  setRoute(r: Route) {
    activeRoute = r;
  },
  getRoute(): Route {
    return activeRoute;
  },
  openDeskSource,
  setQuietOpen(open: boolean) {
    deskQuietOpen = open;
  },
  setRemotesChecked(binding: string | null) {
    remotesCheckedBinding = binding;
  },
  setSourcesCatalog(outcome: SourcesCatalogOutcome | null) {
    sourcesCatalogRequest++;
    sourcesCatalogInFlightBinding = null;
    if (!outcome) {
      sourcesCatalogBinding = "";
      sourcesCatalogState = "unpaired";
      sourcesCatalogData = null;
      sourcesCatalogSelfCid = null;
      sourcesCatalogFetchedAt = 0;
      return;
    }
    if (outcome.status === "ok") {
      sourcesCatalogBinding = outcome.binding;
      sourcesCatalogState = "ok";
      sourcesCatalogData = outcome.catalog;
      sourcesCatalogSelfCid = outcome.self_cid;
      sourcesCatalogFetchedAt = Date.now();
    } else if (outcome.status === "unpaired") {
      sourcesCatalogBinding = "";
      sourcesCatalogState = "unpaired";
      sourcesCatalogData = null;
      sourcesCatalogSelfCid = null;
      sourcesCatalogFetchedAt = 0;
    } else {
      sourcesCatalogBinding = outcome.binding;
      sourcesCatalogState = outcome.status;
      sourcesCatalogData = null;
      sourcesCatalogSelfCid = outcome.self_cid;
      sourcesCatalogFetchedAt = Date.now();
    }
  },
  getDesk() {
    return { row: deskRow, pane: deskPane };
  },
  receiveHealth(dump: HealthDump | null) {
    setLatestHealth(dump);
  },
  setHealth(dump: HealthDump | null, receivedAt?: number | null) {
    latestHealth = dump;
    healthReceivedAt = receivedAt !== undefined ? receivedAt : (dump ? nowSecs() : null);
  },
  setClipboardWriter(writer: ((value: string) => Promise<void>) | null) {
    aboutClipboardWriter = writer;
  },
  setStorage(v: StorageInfo | null) {
    latestStorage = v;
  },
  setUpdate(v: UpdateView | null) {
    latestUpdate = v;
  },
  setExclusions(v: ExclusionRules | null) {
    latestExclusions = v;
  },
  setHotkey(v: HotkeyView | null) {
    latestHotkey = v;
  },
  setMic(v: MicView | null) {
    latestMic = v;
  },
  setMicDevices(v: MicDeviceRef[]) {
    micDevices = v;
  },
  setMigration(v: MigrationSnapshot | null) {
    latestMigration = v;
    migrationOfferBinding = v?.migration?.offer_binding ?? null;
  },
  setMigrationDevices(v: MigrationDevice[] | null) {
    latestMigrationDevices = v;
    migrationListUnavailable = v === null;
  },
  setMigrationFlow(v: MigrationFlow) {
    migrationFlow = v;
  },
  setRunningApps(v: RunningApp[]) {
    runningApps = v;
  },
  setBrowser(status: BrowserStatus | null) {
    latestBrowser = status;
    browserLoaded = true;
  },
  pollBrowserStatus,
  refreshBrowserStatus,
  pollObsidianStatus,
  pollScreenshotsStatus,
  pollFoldersStatus,
  refreshFoldersStatus,
  pollAgentSessionsStatus,
  refreshAgentSessionsStatus,
  setAgentSessions(status: AgentSessionsStatus | null) {
    latestAgentSessions = status ?? EMPTY_AGENT_SESSIONS_STATUS;
    hasHealthyAgentSessions = status !== null;
    agentSessionsInFlight.claude_code = false;
    agentSessionsInFlight.codex = false;
    agentSessionsRpcError.claude_code = false;
    agentSessionsRpcError.codex = false;
  },
  setFolders(doc: FoldersDocumentValue | null) {
    latestFolders = doc;
    foldersBusy = false;
    selectedFolderId = null;
    folderSpan = "thirty_days";
    folderBringingOlder = false;
    folderPendingCheck = null;
    folderConfirmRemoveId = null;
    quarantinedSegments = [];
    quarantinedListFailed = false;
    quarantinedConfirmName = null;
    quarantinedRemovingName = null;
    quarantinedRemoveFailedName = null;
    folderConfirmCloudId = null;
    folderConfirmSoftwareId = null;
    folderExpandedSoftwareIds.clear();
    folderPreviewLoadingId = null;
    folderPhotoOpenError = null;
  },
  selectFolder(id: string | null) {
    selectedFolderId = id;
  },
  setScreenshots(status: ScreenshotsStatus | null) {
    latestScreenshots = status;
    screenshotsBusy = false;
    screenshotsSpan = "thirty_days";
  },
  setImport(doc: ImportDocument | null) {
    latestImport = doc;
    importActionError = null;
  },
  getImport() {
    return latestImport;
  },
  setImportDiscovery(raw: unknown) {
    latestImportDiscovery = raw === null || raw === undefined ? null : parseImportDiscoveryState(raw);
    importDiscoveryBusy = false;
    importDiscoveryInFlight = 0;
    importDiscoveryCancelling = false;
    importDiscoveryActionSeq += 1;
    importDiscoveryError = null;
    if (!latestImportDiscovery) {
      importDiscoveryCancelled = false;
      importDiscoveryStoppedFolder = null;
      lastDiscoverySeenKey = null;
    }
  },
  getImportDiscovery() {
    return latestImportDiscovery;
  },
  refreshImportDiscoveryStatus,
  pollImportDiscoveryStatus,
  maybeEnterDiscoveryPane,
  maybeMarkDiscoverySeen,
  runDiscoveryAction,
  setCounters(doc: CounterDocument | null) {
    latestCounters = doc;
    countersFor = latestHealth;
  },
  setGlow(view: GlowView | null, devices?: GlowDevices) {
    latestGlow = view;
    if (devices !== undefined) glowDevices = devices;
  },
  setDeskRow(row: typeof deskRow) {
    deskRow = row;
  },
  setObsidian(status: ObsidianStatus | null, found: ObsidianVault[] = [], refusal: ObsidianRefusal | null = null) {
    latestObsidian = status;
    obsidianFound = found;
    obsidianRefusal = refusal;
    obsidianBusy = false;
    obsidianFailed = false;
    obsidianUnsaved = false;
  },
  setPreview(v: PreviewSnapshot | null) {
    applyPreview(v ?? {});
  },
  applyPreview,
  setAcceptedProofGeneration,
  fillProofNode,
  setProofWindowActive,
  handleProofInactive,
  navigateTo,
  proofIdle: () => proofOperations,
  renderSettings,
  renderAbout,
  renderUnavailable,
  renderWizard,
  rerender,
  reset() {
    syncSetupSun(false);
    try {
      localStorage.clear();
    } catch {
      // jsdom always provides localStorage; a real failure isn't testable state.
    }
    openProofKind = "closed";
    currentAcceptedProofGeneration = 0;
    proofRequest += 1;
    proofWindowActive = true;
    proofOperations = Promise.resolve();
    focusWizardPrimary = false;
    latestPreview = {};
    latestHealth = null;
    aboutClipboardWriter = null;
    healthReceivedAt = null;
    latestStorage = null;
    latestUpdate = null;
    latestMigration = null;
    latestMigrationDevices = null;
    migrationFlow = null;
    migrationBusy = false;
    migrationDevicesBusy = false;
    migrationListUnavailable = false;
    migrationShowDetails = false;
    migrationPromptHidden = false;
    migrationRefreshAt = 0;
    migrationRefreshInFlight = false;
    migrationOfferBinding = null;
    selectedMigrationDevice = null;
    latestExclusions = null;
    latestHotkey = null;
    exclusionsPending = null;
    exclusionsPersisted = true;
    latestMic = null;
    micDevices = [];
    runningApps = [];
    latestBrowser = null;
    browserLoaded = false;
    browserFetching = false;
    browserRefreshPending = false;
    latestObsidian = null;
    remoteRequest++;
    remoteDevices = [];
    remoteBinding = "";
    remotesCheckedBinding = null;
    sourceViewBinding = "";
    lastOpenDetail = false;
    sourcesCatalogBinding = "";
    sourcesCatalogState = "unpaired";
    sourcesCatalogData = null;
    sourcesCatalogSelfCid = null;
    sourcesCatalogRequest++;
    sourcesCatalogFetchedAt = 0;
    sourcesCatalogInFlightBinding = null;
    deskQuietOpen = false;
    closeCardMenu(false);
    latestTiles = null;
    tilesRequest++;
    tilesWatchSent = null;
    for (const url of tileIconUrls.values()) URL.revokeObjectURL(url);
    tileIconUrls.clear();
    tileIconPending.clear();
    deckArranging = false;
    addMoreQuery = "";
    addMoreRoot = null;
    addMoreOpenError = null;
    obsidianWantsFolder = false;
    latestScreenshots = null;
    screenshotsBusy = false;
    screenshotsSpan = "thirty_days";
    latestAgentSessions = EMPTY_AGENT_SESSIONS_STATUS;
    hasHealthyAgentSessions = false;
    agentSessionsFetching = false;
    agentSessionsActionSeq = 0;
    agentSessionsInFlight.claude_code = false;
    agentSessionsInFlight.codex = false;
    agentSessionsRpcError.claude_code = false;
    agentSessionsRpcError.codex = false;
    latestFolders = null;
    foldersBusy = false;
    foldersFetching = false;
    foldersRefreshPending = false;
    selectedFolderId = null;
    folderSpan = "thirty_days";
    folderBringingOlder = false;
    folderPendingCheck = null;
    folderConfirmRemoveId = null;
    quarantinedSegments = [];
    quarantinedListFailed = false;
    quarantinedConfirmName = null;
    quarantinedRemovingName = null;
    quarantinedRemoveFailedName = null;
    folderConfirmCloudId = null;
    folderConfirmSoftwareId = null;
    folderExpandedSoftwareIds.clear();
    folderPreviewLoadingId = null;
    folderPhotoOpenError = null;
    latestImport = null;
    importActionError = null;
    latestImportDiscovery = null;
    importDiscoveryBusy = false;
    importDiscoveryInFlight = 0;
    importDiscoveryCancelling = false;
    importDiscoveryActionSeq = 0;
    importDiscoveryError = null;
    importDiscoveryCancelled = false;
    importDiscoveryStoppedFolder = null;
    lastDiscoveryPairingKey = null;
    discoveryPairingGen = 0;
    lastDiscoverySeenKey = null;
    discoverySeenInFlightKey = null;
    discoveryImportVisibleCycle = false;
    discoveryEnterInFlight = false;
    discoveryFetchPending = false;
    discoveryFetchPromise = null;
    latestTakeoutPhotos = null;
    takeoutPhotosBusy = false;
    takeoutPhotosActionSeq = 0;
    takeoutPhotosFetchPending = false;
    takeoutPhotosFetchPromise = null;
    importPageRoot = null;
    focusDeskPaneTitle = false;
    liveRegionEl?.remove();
    liveRegionEl = null;
    obsidianFound = [];
    obsidianRefusal = null;
    obsidianBusy = false;
    obsidianFailed = false;
    obsidianUnsaved = false;
    unsavedAnnounced.clear();
    browserDiscard = "idle";
    browserReopenBusy = false;
    browserReopenFailed = false;
    browserStoreFailure = null;
    exclusionsResetFailed = false;
    importReopenBusy = false;
    activeRoute = "home";
    label = "settings";
    renderBeaconFired = false;
    focusPaneTitleOnRender = false;
    markCardFocused = false;
    pendingRerender = false;
    clearTimeout(pressTimer);
    controlPressed = false;
    pressReleased = false;
    redrawAfterPress = false;
    windowMinimized = false;
    minimizedEventSeen = false;
    renderDirtyWhileInactive = false;
    forceRerenderWhileInactive = false;
    syncGlowGuideLoop = null;
    lastSettingsFocusOrRestoreAt = 0;
    lastCheckedEl = null;
    pauseStatusEls = [];
    nextSaveEl = null;
    lastSyncedEl = null;
    pairingDraft = "";
    pairInputError = null;
    pairFieldDirty = false;
    waitingLinkChecked = false;
    pairingPromptBinding = null;
    pairingBusy = false;
    finishInFlight = false;
    browserInFlight = false;
    retryInFlight = false;
    nativeConnectInFlight = false;
    deferredInFlight = false;
    foundJournal = null;
    foundJournalLookInFlight = false;
    foundJournalLookedAt = 0;
    foundJournalConnecting = false;
    disconnecting = null;
    pairingActionFailed = null;
    abandoning = null;
    foundJournalPresses = 0;
    foundJournalConnected = false;
    foundJournalConnectedAt = null;
    pairingStatusEl = null;
    wizardInProgress = false;
    welcomeSaving = false;
    welcomeFailed = false;
    setupPageFailed = false;
    welcomeConnectOpen = false;
    homeConnectOpen = false;
    welcomeStarted = false;
    welcomePairedFinalizeAttempted = false;
    unpairedStatusRequested = false;
    firstFill = null;
    setupOpenOffered = null;
    waitedForJournal = null;
    setupConnectionHeadingEl = null;
    setupActionError.finish = "";
    setupActionError.browser = "";
    setupActionError.retry = "";
    setupActionError.connect = "";
    connectErrorRevision = null;
    setupActionError.deferred = "";
    wizardPauseFailure = null;
    unknownLoginAttempt = null;
    hotkeyCapturing = false;
    titleDraft = "";
    deskRow = "home";
    deskPane = "status";
    deskShelfOpen = false;
    deskPhonePane = false;
    latestCounters = undefined;
    countersFor = null;
    latestGlow = null;
    glowDevices = undefined;
    glowRevision = 0;
    disposeGlowGuideDialog?.();
    document.querySelectorAll("dialog.glow-guide-dialog").forEach((el) => el.remove());
    startupDestination = null;
  },
};

export { applyPreview, setAcceptedProofGeneration, fillProofNode };
