import { t, stateWord, formatLocale, locale, number } from "../i18n";
// Pure decisions for the desktop shell. No DOM and no commands.

export type StateWord =
  | "off"
  | "on"
  | "paused"
  | "setting up"
  | "ready to set up"
  | "checking…"
  | "needs attention";

export type AgentSessionId = "claude_code" | "codex";

export type SourceId =
  | "audio"
  | "screen"
  | "browsers"
  | "obsidian"
  | "screenshots"
  | "folders"
  | AgentSessionId;

export type WidthClass = "full" | "narrower" | "phone";

export type ShelfRow = "home" | "journal" | "glow" | "thisPc" | "updates" | "help";

export type Pane =
  | "status"
  | "audio"
  | "screen"
  | "browsers"
  | "obsidian"
  | "screenshots"
  | "folders"
  | AgentSessionId
  | "import"
  | "screenLeftOut";

const ALWAYS_VISIBLE_SOURCES: readonly SourceId[] = [
  "audio",
  "screen",
  "browsers",
  "obsidian",
  "screenshots",
  "folders",
];

const SOURCE_ORDER: readonly SourceId[] = [
  ...ALWAYS_VISIBLE_SOURCES,
  "claude_code",
  "codex",
];

export interface AgentSessionSourceStatus {
  detected: boolean;
  enabled: boolean;
  pending: number;
  busy: boolean;
  error: boolean;
}

export interface AgentSessionsStatus {
  terminal_available?: boolean;
  claude_code: AgentSessionSourceStatus;
  codex: AgentSessionSourceStatus;
}

export const EMPTY_AGENT_SESSION_SOURCE: AgentSessionSourceStatus = {
  detected: false,
  enabled: false,
  pending: 0,
  busy: false,
  error: false,
};

export const EMPTY_AGENT_SESSIONS_STATUS: AgentSessionsStatus = {
  terminal_available: false,
  claude_code: EMPTY_AGENT_SESSION_SOURCE,
  codex: EMPTY_AGENT_SESSION_SOURCE,
};

export function isAgentSessionVisible(
  status: AgentSessionSourceStatus | null | undefined,
  localError = false,
): boolean {
  if (!status) return localError;
  return Boolean(
    status.detected ||
      status.enabled ||
      status.busy ||
      status.pending > 0 ||
      status.error ||
      localError,
  );
}

export function agentSessionTile(input: {
  status: AgentSessionSourceStatus;
  appPaused: boolean;
  localBusy?: boolean;
  localError?: boolean;
}): TileView & { switchDisabled: boolean } {
  const busy = Boolean(input.status.busy || input.localBusy);
  const errored = Boolean(input.status.error || input.localError);
  let word: StateWord;
  if (errored) word = "needs attention";
  else if (input.status.enabled && input.appPaused) word = "paused";
  else if (input.status.enabled) word = "on";
  else if (busy || input.status.pending > 0) word = "setting up";
  else if (input.status.detected) word = "ready to set up";
  else word = "off";
  return {
    word,
    switchOn: input.status.enabled ? true : null,
    switchDisabled: busy,
    activityKept: false,
    activityAlongside: false,
    namesMicrophone: false,
  };
}

export function visibleSourceOrder(
  agentSessions?: AgentSessionsStatus | null,
  localErrors?: Partial<Record<AgentSessionId, boolean>>,
): readonly SourceId[] {
  const sources: SourceId[] = [...ALWAYS_VISIBLE_SOURCES];
  if (isAgentSessionVisible(agentSessions?.claude_code, Boolean(localErrors?.claude_code))) {
    sources.push("claude_code");
  }
  if (isAgentSessionVisible(agentSessions?.codex, Boolean(localErrors?.codex))) {
    sources.push("codex");
  }
  return sources;
}

export function widthClass(innerWidth: number): WidthClass {
  if (innerWidth >= 1100) return "full";
  if (innerWidth >= 720) return "narrower";
  return "phone";
}

export function deckColumns(width: WidthClass): 2 | 3 {
  if (width === "full") return 3;
  return 2;
}

export function isIndonesianLocale(tag: string): boolean {
  const primary = tag.trim().toLowerCase().replace(/_/g, "-").split("-")[0];
  return primary === "id" || primary === "in";
}

export function greetingMessageId(hour: number, activeLocale: string = locale): string {
  if (hour >= 5 && hour <= 11) return "windows.ui.goodmorning";
  if (isIndonesianLocale(activeLocale)) {
    if (hour >= 12 && hour <= 14) return "windows.ui.goodafternoon";
    if (hour >= 15 && hour <= 17) return "windows.ui.goodlateafternoon";
    return "windows.ui.goodevening";
  }
  if (hour >= 12 && hour <= 16) return "windows.ui.goodafternoon";
  return "windows.ui.goodevening";
}

export function greeting(hour: number): string {
  return t(greetingMessageId(hour, locale));
}

/** Stored bit when present. Otherwise the live computer-sound key if the microphone is on, else true. */
export function derivedComputerSoundWanted(
  micEnabled: boolean,
  systemAudioEnabled: boolean,
  stored: boolean | null,
): boolean {
  if (stored !== null) return stored;
  if (micEnabled) return systemAudioEnabled;
  return true;
}

export type AudioTileInput = {
  micEnabled: boolean;
  micAccessDenied: boolean;
  micFaulted?: boolean;
  micDevicePresent: boolean;
  micTakingIn: boolean;
  systemAudioEnabled: boolean;
  systemAudioFaulted: boolean;
  systemAudioDevicePresent?: boolean;
  systemAudioTakingIn: boolean;
  micAllDisabled?: boolean;
  appPaused: boolean;
  wanted: boolean | null;
};

export type TileView = {
  word: StateWord;
  /** The tile's switch is on. Browsers never has one. */
  switchOn: boolean | null;
  /** Screen is off or paused while activity is still going in. A fact, not a sentence. */
  activityKept: boolean;
  /** Screen is on and activity is on. The on sub-line names activity. */
  activityAlongside: boolean;
  /** Audio is on and a microphone is taking something in. The sub-line names that microphone. */
  namesMicrophone: boolean;
};

export function audioTile(input: AudioTileInput): TileView {
  const eitherOn = input.micEnabled || input.systemAudioEnabled;
  const fault =
    (input.micEnabled && (input.micAccessDenied || Boolean(input.micFaulted))) ||
    (input.systemAudioEnabled && input.systemAudioFaulted);
  const micCanStart = input.micEnabled && input.micDevicePresent && !input.micAllDisabled;
  const soundCanStart = input.systemAudioEnabled && input.systemAudioDevicePresent !== false;
  let word: StateWord;
  if (fault) word = "needs attention";
  else if (!eitherOn) word = "off";
  else if (input.appPaused) word = "paused";
  else if (input.micTakingIn || input.systemAudioTakingIn) word = "on";
  else if (micCanStart || soundCanStart) word = "setting up";
  else if (input.micDevicePresent && input.micAllDisabled && !input.systemAudioEnabled) word = "paused";
  else word = "needs attention";
  const namesMicrophone =
    word === "on" &&
    input.micEnabled &&
    input.micDevicePresent &&
    !input.micAllDisabled &&
    input.micTakingIn;
  return {
    word,
    switchOn: eitherOn,
    activityKept: false,
    activityAlongside: false,
    namesMicrophone,
  };
}

export type ScreenTileInput = {
  enabled: boolean;
  accessDenied: boolean;
  failed: boolean;
  activityFailed: boolean;
  activityOn: boolean;
  /** Activity is really going in right now, not just switched on. */
  activityRunning: boolean;
  appPaused: boolean;
  running: boolean;
  permissionAsked: boolean;
};

export function screenTile(input: ScreenTileInput): TileView {
  const fault = (input.enabled && (input.accessDenied || input.failed)) || input.activityFailed;
  const activityKept = input.activityRunning && (!input.enabled || input.appPaused);
  let word: StateWord;
  if (fault) word = "needs attention";
  else if (!input.enabled) word = "off";
  else if (input.appPaused) word = "paused";
  else if (input.running) word = "on";
  else if (!input.permissionAsked) word = "ready to set up";
  else word = "setting up";
  return {
    word,
    switchOn: input.enabled,
    activityKept,
    // A paused tile keeps its own line, so activity is named there too unless it is still going.
    activityAlongside: (word === "on" || word === "paused") && input.activityOn && !activityKept,
    namesMicrophone: false,
  };
}

export type BrowserCapture = "unavailable" | "not_paired" | "permitted" | "paused" | "intake_off";

export function browsersTile(input: {
  capture: BrowserCapture;
  deliveryFailed: boolean;
  custodyFull?: boolean;
  custodyFailed?: boolean;
  configured: boolean;
  appPaused: boolean;
}): TileView {
  let word: StateWord;
  if (input.capture === "intake_off" || Boolean(input.custodyFull) || Boolean(input.custodyFailed)) {
    word = "needs attention";
  } else if (
    input.capture === "not_paired" ||
    input.capture === "unavailable" ||
    !input.configured
  ) {
    word = "ready to set up";
  } else if (input.capture === "paused" || input.appPaused) {
    word = "paused";
  } else {
    word = "on";
  }
  return {
    word,
    switchOn: null,
    activityKept: false,
    activityAlongside: false,
    namesMicrophone: false,
  };
}

export type ObsidianStateName =
  | "off"
  | "checking"
  | "confirm"
  | "on"
  | "paused"
  | "waiting_for_journal_update"
  | "needs_attention";

export function obsidianTile(input: {
  state: ObsidianStateName;
  vault: string | null;
  foundCount: number;
  /** The switch was turned on and the folder is still needed. */
  armed?: boolean;
}): TileView {
  let word: StateWord;
  if (input.state === "needs_attention") word = "needs attention";
  else if (input.state === "paused") word = "paused";
  else if (input.state === "on") word = "on";
  else if (input.state === "waiting_for_journal_update" || input.state === "confirm") word = "setting up";
  else if (input.state === "checking") word = "checking…";
  else if (input.armed && input.vault === null) word = "ready to set up";
  else word = "off";
  const switchOn =
    input.state === "off"
      ? input.armed && input.vault === null
        ? true
        : false
      : input.state === "confirm"
        ? null
        : true;
  return {
    word,
    switchOn,
    activityKept: false,
    activityAlongside: false,
    namesMicrophone: false,
  };
}

export type ScreenshotsStateName =
  | "not_set_up"
  | "off"
  | "no_folder"
  | "folder_missing"
  | "folder_unreadable"
  | "choosing"
  | "bringing_in"
  | "on"
  | "paused";

/** The screenshots tile's word and switch. Not yet reported reads as off. */
export function screenshotsTile(state: ScreenshotsStateName | null): TileView {
  let word: StateWord;
  if (state === "folder_missing" || state === "folder_unreadable") word = "needs attention";
  else if (state === "not_set_up" || state === "no_folder" || state === "choosing") word = "ready to set up";
  else if (state === "paused") word = "paused";
  else if (state === "on" || state === "bringing_in") word = "on";
  else word = "off";
  return {
    word,
    switchOn: state !== null && state !== "off" && state !== "not_set_up" && state !== "no_folder",
    activityKept: false,
    activityAlongside: false,
    namesMicrophone: false,
  };
}

export type ScreenshotsReason =
  | "noFolder"
  | "folderGone"
  | "folderUnreadable"
  | "countFailed"
  | "paused"
  | "waitingForJournal"
  | "bringingIn";

export type ScreenshotsAction = "tryAgain" | "resume";

export type ScreenshotsPageInput = {
  state: ScreenshotsStateName;
  countFailed: boolean;
  waitingForJournal: boolean;
  windowsFolder: boolean;
  hasFolder: boolean;
  confirmed: boolean;
};

export type ScreenshotsPage = {
  reason: ScreenshotsReason | null;
  /** The state's one action. Choosing a folder is never it: that sits by the folder fact. */
  action: ScreenshotsAction | null;
  chooser: boolean;
  /** Other files stay where they are: a folder the owner chose. */
  otherFilesStay: boolean;
  /** Every picture comes in: Windows' own folder. Otherwise only what can be told is a screenshot. */
  everyPicture: boolean;
  /** The folder fact and its chooser, in every state. */
  folderFact: true;
  /** What can't come in is said once there is something confirmed. */
  finalLine: boolean;
};

/** What the screenshots page shows, in the page order. */
export function screenshotsPage(input: ScreenshotsPageInput): ScreenshotsPage {
  let reason: ScreenshotsReason | null = null;
  let action: ScreenshotsAction | null = null;
  if (input.state === "no_folder") reason = "noFolder";
  else if (input.state === "folder_missing") reason = "folderGone";
  else if (input.state === "folder_unreadable") {
    reason = "folderUnreadable";
    action = "tryAgain";
  } else if (input.state === "choosing" && input.countFailed) {
    reason = "countFailed";
    action = "tryAgain";
  } else if (input.state === "paused") {
    reason = "paused";
    action = "resume";
  } else if ((input.state === "on" || input.state === "bringing_in") && input.waitingForJournal) {
    reason = "waitingForJournal";
  } else if (input.state === "bringing_in") reason = "bringingIn";
  return {
    reason,
    action,
    chooser: input.state === "choosing",
    otherFilesStay: input.hasFolder && !input.windowsFolder,
    everyPicture: input.hasFolder && input.windowsFolder,
    folderFact: true,
    finalLine: input.confirmed,
  };
}

/** What the confirm button carries: a count, today, or the wait for the count. */
export function screenshotsConfirm(input: {
  span: string;
  count: number | null;
  counting: boolean;
}): { kind: "checking" } | { kind: "today" } | { kind: "count"; count: number } {
  if (input.counting || input.count === null) return { kind: "checking" };
  if (input.span === "nothing" || input.count === 0) return { kind: "today" };
  return { kind: "count", count: input.count };
}

export type FolderModeName = "setting_up" | "on" | "paused" | "off";
export type FolderAttentionName = "missing" | "unreadable";
export type FolderSpanName = "thirty_days" | "six_months" | "year" | "all" | "nothing";
export type FacetsAvailabilityName = "ready" | "unpaired" | "offline";
export type FolderInterpretationName = "personal_photo_collection" | "mixed";

export type PhotoCollectionCountsValue = {
  scanned_total: number;
  selected: number;
  received: number;
  pending_analysis: number;
  in_journal: number;
  waiting_on_device: number;
  waiting_on_phone?: number | null;
  available: number;
  left_out: number;
  undated: number;
  unavailable: number;
  selected_originals: number;
  moved_to_trash_by_owner: number;
};

export type PhotoCollectionRefValue =
  | { kind: "library"; collection_id: string; provider: string }
  | { kind: "folder"; device_cid: string; folder_id: string };

export type CollectionRangeEstimateValue = {
  photos: number;
  days: number;
  segments: number;
  thoughts: number;
  delta_photos: number;
  delta_days: number;
  delta_segments: number;
  delta_thoughts: number;
  covered: boolean;
  earliest_date?: string | null;
  left_out?: number;
};

export type RecognizedExportHintValue = {
  kind: string;
  marker?: string;
  note?: string;
};

export type PhotoCollectionStatusValue = {
  contract_version: number;
  collection?: PhotoCollectionRefValue | null;
  display_name: string;
  state: string;
  substate: string;
  interpretation?: FolderInterpretationName | null;
  keep_originals: boolean;
  counts: PhotoCollectionCountsValue;
  history_estimates?: Record<string, CollectionRangeEstimateValue>;
  recognized_export?: RecognizedExportHintValue | null;
};

export type FolderKindsValue = {
  notes: boolean;
  documents: boolean;
  transcripts: boolean;
  screenshots: boolean;
  photos: boolean;
  other: boolean;
};

export type FacetOptionValue = {
  name: string;
  title: string;
  color?: string | null;
};

export type OverlapTargetValue =
  | { kind: "obsidian"; name: string }
  | { kind: "screenshots"; name: string }
  | { kind: "folder"; id: string; name: string };

export type PathCheckResultValue =
  | { status: "ready"; path: string; name: string; label: string }
  | { status: "already_added"; folder_id: string; name: string }
  | { status: "overlaps"; path: string; name: string; label: string; target: OverlapTargetValue }
  | { status: "refused"; path: string };

export type BackfillEstimateValue = {
  segments: number;
  days: number;
  thoughts: number;
  already_in_journal: number;
  from_journal: boolean;
};

export type CloudDownloadPauseReasonName =
  | "none"
  | "metered_network"
  | "battery_saver"
  | "system_suspending"
  | "offline";

export type PreviewSummaryValue = {
  span: FolderSpanName | null;
  total_items: number;
  content_items: number;
  content_bytes: number;
  metadata_only_items: number;
  notes: number;
  documents: number;
  transcripts: number;
  screenshots: number;
  photos: number;
  other: number;
  cloud_items?: number;
  cloud_bytes?: number;
  first_date?: string | null;
  oldest_ms?: number | null;
  newest_ms?: number | null;
  unreadable: number;
  failed: boolean;
  estimate?: BackfillEstimateValue | null;
};

export type FolderSummaryValue = {
  id: string;
  name: string;
  path: string;
  label: string;
  mode: FolderModeName;
  returning: boolean;
  kinds: FolderKindsValue;
  facet?: FacetOptionValue | null;
  overlap?: OverlapTargetValue | null;
  attention?: FolderAttentionName | null;
  preview?: PreviewSummaryValue | null;
  progress?: [number, number] | null;
  waiting: number;
  items_taken_in: number;
  last_taken_in_ms?: number | null;
  last_checked_ms?: number | null;
  cant_read: number;
  fallback_to_details: number;
  journal_lists?: boolean | null;
  paused_by_computer: boolean;
  is_cloud_folder?: boolean;
  downloads_from_cloud?: boolean;
  cloud_waiting?: number;
  cloud_waiting_bytes?: number;
  cloud_pause_reason?: CloudDownloadPauseReasonName;
  photo_path_opted_in?: boolean;
  photo_interpretation?: FolderInterpretationName;
  keep_originals?: boolean;
  photo_history_opted_in?: boolean;
  has_held_out_photo_history?: boolean;
  older_photo_history_scanned?: boolean;
  photo_status?: PhotoCollectionStatusValue | null;
};

export type FoldersDocumentValue = {
  v: number;
  folders: FolderSummaryValue[];
  facets: FacetOptionValue[];
  facets_state: FacetsAvailabilityName;
  computer_paused: boolean;
  paired: boolean;
  offline: boolean;
  journal_lists?: boolean | null;
  journal_lists_folder_photos?: boolean | null;
  /** A choice the owner made here isn't saved yet. */
  choice_unsaved?: boolean;
};

export type PhotoPrimaryStatus =
  | { kind: "scanning" }
  | { kind: "scan_paused" }
  | { kind: "choose" }
  | { kind: "paused" }
  | { kind: "counts"; inJournal: number; selected: number }
  | { kind: "in_journal_only"; count: number }
  | { kind: "older_scanned" }
  | { kind: "new_only_older" }
  | { kind: "waiting_new" }
  | { kind: "none_yet" };

export type PhotoExportNotice = "google_takeout" | "generic";

export type PhotoJournalAction =
  | { kind: "none" }
  | { kind: "choose_initial"; prominent: true; path: string }
  | { kind: "choose_older"; prominent: boolean; path: string }
  | { kind: "open_journal"; prominent: false; path: string };

export type PhotoOptInCaption = "off" | "future_only" | "on" | "setup_intro";

export type PhotoSectionPresentation = {
  showSection: boolean;
  showOptInSwitch: boolean;
  optInCaption: PhotoOptInCaption | null;
  showControls: boolean;
  showSpanActivityOnlyNote: boolean;
  showScanOlderAction: boolean;
  showStatus: boolean;
  primaryStatus: PhotoPrimaryStatus | null;
  waitingOnDevice: number;
  unavailable: number;
  selectedOriginals: number;
  undated: number;
  exportNotice: PhotoExportNotice | null;
  journalAction: PhotoJournalAction;
};

const PHOTO_FOLDER_ID_RE = /^[a-z0-9][a-z0-9_-]{0,63}$/;
const PHOTO_HISTORICAL_PRESETS = ["30d", "6m", "1y", "all"] as const;
const MAX_JOURNAL_FOLDER_DETAIL_PATH_BYTES = 512;
const MAX_JOURNAL_DEVICE_CID_BYTES = 256;

function isValidJournalDeviceCid(cid: string): boolean {
  if (!cid || cid.length > MAX_JOURNAL_DEVICE_CID_BYTES || cid.includes("..")) {
    return false;
  }
  for (let i = 0; i < cid.length; i += 1) {
    const code = cid.charCodeAt(i);
    if (code <= 0x20 || code >= 0x7f || code === 0x23 || code === 0x2f || code === 0x5c) {
      return false;
    }
  }
  return true;
}

function percentEncodeRfc3986QueryComponent(value: string): string {
  return encodeURIComponent(value).replace(
    /[!'()*]/g,
    (ch) => `%${ch.charCodeAt(0).toString(16).toUpperCase()}`,
  );
}

export function photoStatusDeviceCid(status: PhotoCollectionStatusValue | null | undefined): string | null {
  if (!status?.collection || status.collection.kind !== "folder") return null;
  const trimmed = status.collection.device_cid.trim();
  return trimmed.length > 0 ? trimmed : null;
}

export function photoStatusHasUncoveredHistory(
  status: PhotoCollectionStatusValue | null | undefined,
): boolean {
  const estimates = status?.history_estimates;
  if (!estimates) return false;
  return PHOTO_HISTORICAL_PRESETS.some((key) => {
    const est = estimates[key];
    return Boolean(est && !est.covered && est.delta_photos > 0);
  });
}

export function journalFolderDetailPath(
  folderId: string,
  deviceCid: string | null | undefined,
  openHistory: boolean,
): string {
  const trimmedCid = typeof deviceCid === "string" ? deviceCid.trim() : "";
  if (!PHOTO_FOLDER_ID_RE.test(folderId) || !isValidJournalDeviceCid(trimmedCid)) {
    return "/app/sources/";
  }
  const encodedCid = percentEncodeRfc3986QueryComponent(trimmedCid);
  const path = openHistory
    ? `/app/sources/folders/${folderId}?device_cid=${encodedCid}&action=history`
    : `/app/sources/folders/${folderId}?device_cid=${encodedCid}`;
  return path.length <= MAX_JOURNAL_FOLDER_DETAIL_PATH_BYTES ? path : "/app/sources/";
}

export function photoSectionPresentation(
  doc: FoldersDocumentValue,
  folder: FolderSummaryValue,
): PhotoSectionPresentation {
  const isSetup = folder.mode === "setting_up";
  const optedIn = Boolean(folder.photo_path_opted_in);
  const wideningUnopted = isSetup && folder.returning && !optedIn;
  const showSection =
    doc.journal_lists_folder_photos === true &&
    folder.kinds.photos &&
    folder.mode !== "off" &&
    !wideningUnopted;
  const showOptInSwitch = showSection && !isSetup;
  const showSetupIntro = showSection && isSetup && !folder.returning;
  const showControls = showSection && (isSetup || optedIn);
  const showSpanActivityOnlyNote = showSection && (isSetup || optedIn);

  const status = folder.photo_status ?? null;
  const isScanning = status?.state === "setting_up" && status.substate === "scanning";
  const isScanPaused = status?.state === "setting_up" && status.substate === "scan_paused";
  const awaitingChoice =
    status?.state === "setting_up" &&
    (status.substate === "choose" || status.substate === "awaiting_range");
  const hasHeldOut = Boolean(folder.has_held_out_photo_history);
  const olderScanned = Boolean(folder.older_photo_history_scanned);
  const historyOptedIn = Boolean(folder.photo_history_opted_in);
  const uncoveredHistory = photoStatusHasUncoveredHistory(status);

  const optInCaption: PhotoOptInCaption | null = showOptInSwitch
    ? !optedIn
      ? "off"
      : hasHeldOut
        ? "future_only"
        : "on"
    : showSetupIntro
      ? "setup_intro"
      : showControls
        ? "on"
        : null;

  const showStatus = showSection && !isSetup && optedIn && status != null;
  const hasActiveCounts = Boolean(
    status && (status.counts.selected > 0 || status.counts.in_journal > 0),
  );
  const showScanOlderAction =
    showSection &&
    !isSetup &&
    optedIn &&
    hasHeldOut &&
    folder.mode === "on" &&
    !folder.attention &&
    !isScanning &&
    !isScanPaused;

  let primaryStatus: PhotoPrimaryStatus | null = null;
  if (showStatus && status) {
    const c = status.counts;
    if (isScanning) {
      primaryStatus = { kind: "scanning" };
    } else if (isScanPaused) {
      primaryStatus = { kind: "scan_paused" };
    } else if (!hasHeldOut && awaitingChoice) {
      primaryStatus = { kind: "choose" };
    } else if (status.state === "paused") {
      primaryStatus = { kind: "paused" };
    } else if (c.selected > 0) {
      primaryStatus = { kind: "counts", inJournal: c.in_journal, selected: c.selected };
    } else if (c.in_journal > 0) {
      primaryStatus = { kind: "in_journal_only", count: c.in_journal };
    } else if (!hasHeldOut && !historyOptedIn && uncoveredHistory && olderScanned) {
      primaryStatus = { kind: "older_scanned" };
    } else if (!hasHeldOut && !historyOptedIn && uncoveredHistory) {
      primaryStatus = { kind: "new_only_older" };
    } else if (hasHeldOut || !historyOptedIn) {
      primaryStatus = { kind: "waiting_new" };
    } else {
      primaryStatus = { kind: "none_yet" };
    }
  }

  const exportHint = showControls ? (status?.recognized_export ?? null) : null;
  const exportNotice: PhotoExportNotice | null = exportHint
    ? exportHint.kind === "google_takeout"
      ? "google_takeout"
      : "generic"
    : null;

  let journalAction: PhotoJournalAction = { kind: "none" };
  if (showSection && doc.paired && !isSetup && optedIn) {
    const deviceCid = photoStatusDeviceCid(status);
    const detailPath = journalFolderDetailPath(folder.id, deviceCid, false);
    const historyPath = journalFolderDetailPath(folder.id, deviceCid, true);
    if (!hasHeldOut && awaitingChoice) {
      journalAction = { kind: "choose_initial", prominent: true, path: historyPath };
    } else if (!isScanning && !isScanPaused && !hasHeldOut && !historyOptedIn && uncoveredHistory) {
      journalAction = { kind: "choose_older", prominent: !hasActiveCounts, path: historyPath };
    } else {
      journalAction = { kind: "open_journal", prominent: false, path: detailPath };
    }
  }

  return {
    showSection,
    showOptInSwitch,
    optInCaption,
    showControls,
    showSpanActivityOnlyNote,
    showScanOlderAction,
    showStatus,
    primaryStatus,
    waitingOnDevice: showStatus && status ? Math.max(0, status.counts.waiting_on_device) : 0,
    unavailable: showStatus && status ? Math.max(0, status.counts.unavailable) : 0,
    selectedOriginals: showStatus && status ? Math.max(0, status.counts.selected_originals) : 0,
    undated: showStatus && status ? Math.max(0, status.counts.undated) : 0,
    exportNotice,
    journalAction,
  };
}

export function folderWord(folder: FolderSummaryValue): StateWord {
  if (folder.attention) return "needs attention";
  if (folder.mode === "setting_up") return "setting up";
  if (folder.mode === "off") return "off";
  if (folder.mode === "paused" || folder.paused_by_computer) return "paused";
  return "on";
}

/** Worst-signal-wins tile rollup across all configured folders. */
export function foldersTile(doc: FoldersDocumentValue | null): TileView {
  const folders = doc?.folders ?? [];
  let word: StateWord;
  if (folders.length === 0) {
    word = "ready to set up";
  } else if (folders.some((f) => Boolean(f.attention))) {
    word = "needs attention";
  } else if (folders.some((f) => f.mode === "setting_up")) {
    word = "setting up";
  } else if (folders.some((f) => f.mode === "on" && !f.paused_by_computer)) {
    word = "on";
  } else if (folders.some((f) => f.mode === "paused" || (f.mode === "on" && f.paused_by_computer))) {
    word = "paused";
  } else {
    word = "off";
  }
  return {
    word,
    switchOn: null,
    activityKept: false,
    activityAlongside: false,
    namesMicrophone: false,
  };
}

export function foldersTileLines(doc: FoldersDocumentValue | null): {
  companion: string;
  setup: string;
  settingUp: string;
  attention: string;
} {
  const folders = doc?.folders ?? [];
  if (folders.length === 0) {
    return { companion: "", setup: t("windows.folders.addfolder"), settingUp: "", attention: "" };
  }
  const attn = folders.filter((f) => Boolean(f.attention));
  let attention = "";
  if (attn.length >= 2) {
    attention = t("windows.folders.needattentionmany", { count: number(attn.length) });
  } else if (attn.length === 1) {
    attention =
      attn[0].attention === "missing"
        ? t("windows.folders.missing", { folder: attn[0].name })
        : t("windows.folders.unreadable", { folder: attn[0].name });
  }
  const setupFolder = folders.find((f) => f.mode === "setting_up");
  const settingUp = setupFolder
    ? t("windows.folders.finishsetup", { folder: setupFolder.name })
    : "";

  const active = folders.filter((f) => f.mode === "on" && !f.paused_by_computer);
  const paused = folders.filter((f) => f.mode === "paused" || (f.mode === "on" && f.paused_by_computer));

  let companion = "";
  if (doc?.computer_paused && folders.some((f) => f.mode === "on" || f.mode === "paused")) {
    companion = t("windows.folders.pausedcomputer");
  } else {
    const bf = active.find((f) => Boolean(f.progress));
    if (bf && bf.progress) {
      companion = t("windows.folders.tileprogresscount", {
        count: bf.progress[0],
        folder: bf.name,
        done: number(bf.progress[0]),
        total: number(bf.progress[1]),
      });
    } else if (active.length > 0 && !doc?.paired) {
      companion = t("windows.folders.unpaired");
    } else if (active.length > 0 && paused.length > 0) {
      companion = [
        t("windows.folders.oncount", { count: active.length }),
        t("windows.folders.pausedcount", { count: paused.length }),
      ].join(" · ");
    } else if (active.length === 1) {
      companion = active[0].name;
    } else if (active.length === 2) {
      companion = t("windows.folders.two", { first: active[0].name, second: active[1].name });
    } else if (active.length >= 3) {
      companion = t("windows.folders.many", { count: number(active.length) });
    } else if (paused.length > 0) {
      companion = t("windows.folders.pausedcomputer");
    } else {
      companion = folders[0]?.name ?? "";
    }
  }
  return { companion, setup: t("windows.folders.addfolder"), settingUp, attention };
}

export type DeckTileId = SourceId | "import" | "addMore";

/** Sources, the file-import destination, then add more. */
export function deckTiles(
  agentSessions?: AgentSessionsStatus | null,
  localErrors?: Partial<Record<AgentSessionId, boolean>>,
): readonly DeckTileId[] {
  return [...visibleSourceOrder(agentSessions, localErrors), "import", "addMore"];
}

/** The add-more page lists the visible local sources in canonical order. */
export function addMoreSources(
  agentSessions?: AgentSessionsStatus | null,
  localErrors?: Partial<Record<AgentSessionId, boolean>>,
): readonly SourceId[] {
  return visibleSourceOrder(agentSessions, localErrors);
}

export type ShelfNotice = "journal" | "thisPc" | "updates";

/** A notice that belongs to no tile badges its shelf row. Home and help never badge. */
export function shelfBadges(input: {
  unknownJournal: boolean;
  journalOffline: boolean;
  shortcutNeedsRepair: boolean;
  updateAvailable: boolean;
}): ShelfNotice[] {
  const rows: ShelfNotice[] = [];
  if (input.unknownJournal || input.journalOffline) rows.push("journal");
  if (input.shortcutNeedsRepair) rows.push("thisPc");
  if (input.updateAvailable) rows.push("updates");
  return rows;
}

/** Space toggles a switch. Browsers has none. Obsidian's on action opens the page. Screenshots' switch turns it on and opens the page. */
export function spaceOnTile(source: SourceId, switchOn: boolean | null): "toggle" | "open" | "none" {
  if (source === "browsers" || switchOn === null) return "none";
  if (source === "obsidian") return switchOn ? "toggle" : "open";
  return "toggle";
}

export type JournalPillInput = {
  local?: boolean;
  pairingDetail?: string | null;
  paired: boolean;
  needsNewLink: boolean;
  refused: boolean;
  syncPaused: boolean;
  held: boolean;
  offline: boolean;
  connecting: boolean;
  waitingToSync: boolean;
  waiting: number;
  activelyTransferring?: boolean;
  syncingLingers?: boolean;
  sourceNeedsAttention: boolean;
  importsNeedOwner?: boolean;
  importsReadyToReview?: number;
  heldForJournal?: boolean;
  heldForAuth?: boolean;
};

export type JournalPillKind = "connected" | "syncing" | "waiting" | "review" | "neutral";

/**
 * Pill indicator visual kind.
 * Precedence when paired and connected:
 * waiting > 0 ("syncing" pulsing orange if activelyTransferring, else calm "waiting")
 * > syncingLingers ("syncing" pulsing orange)
 * > heldForJournal ("neutral")
 * > importsReadyToReview > 0 ("review" orange bullseye)
 * > "connected" (green dot).
 */
export function journalPillVisual(input: JournalPillInput): JournalPillKind {
  if (
    !input.paired ||
    input.needsNewLink ||
    input.refused ||
    input.syncPaused ||
    input.held ||
    input.heldForAuth ||
    input.offline ||
    input.connecting
  ) {
    return "neutral";
  }
  if (input.waiting > 0) {
    return input.activelyTransferring ? "syncing" : "waiting";
  }
  if (input.syncingLingers) {
    return "syncing";
  }
  if (input.waitingToSync) {
    return "waiting";
  }
  if (input.heldForJournal) {
    return "neutral";
  }
  if ((input.importsReadyToReview ?? 0) > 0) return "review";
  return "connected";
}

/** Audio's companion line. Computer sound wins over a microphone name, on or paused. */
export function audioSubline(input: {
  systemAudioOn: boolean;
  word: StateWord;
  microphone: string | null;
}): string {
  if ((input.word === "on" || input.word === "paused") && input.systemAudioOn) {
    return t("windows.ui.withcomputersound");
  }
  if (input.word === "on" && input.microphone) return input.microphone;
  return "";
}

export function localDescriptionKey(id: SourceId): string {
  switch (id) {
    case "audio":
      return "windows.addmore.localaudiodesc";
    case "screen":
      return "windows.addmore.localscreendesc";
    case "browsers":
      return "windows.addmore.localbrowsersdesc";
    case "obsidian":
      return "windows.addmore.localobsidiandesc";
    case "screenshots":
      return "windows.addmore.localscreenshotsdesc";
    case "folders":
      return "windows.addmore.localfoldersdesc";
    case "claude_code":
      return "windows.addmore.localclaudecodedesc";
    case "codex":
      return "windows.addmore.localcodexdesc";
  }
}

/** The tile line under the state word. A fault is never a generic companion. */
export function sourceSubline(input: {
  word: StateWord;
  paired: boolean;
  companion: string;
  setup: string;
  attention: string;
  /** Short what-it-takes-in description shown when a source is turned off. */
  offDescription?: string;
  /** What this source is waiting on while it sets up, when it knows. */
  settingUp?: string;
}): string {
  if (input.word === "needs attention") return input.attention;
  if (input.word === "off") {
    return input.offDescription ?? "";
  }
  if (input.word === "setting up") {
    if (input.settingUp) return input.settingUp;
    return t("windows.ui.gettingready");
  }
  if (input.word === "ready to set up") return input.setup;
  return input.companion;
}

/** The about row's value. The unknown line does not repeat the word journal. */
export function aboutJournalValue(line: string): string {
  return line === t("windows.about.unknown") ? t("windows.ui.unknown") : line;
}

function pairingNotice(detail: JournalPillInput["pairingDetail"]): string | null {
  switch (detail) {
    case "keyed_unavailable":
    case "keyed_retained": return t("windows.pair.unknown");
    case "keyed_unfinished": return t("windows.pair.unfinished");
    case "keyed_disconnect_failed": return t("windows.pair.disconnectfailed");
    case "keyed_ended": return t("windows.pair.ended");
    default: return null;
  }
}

/** Journal words only. `sourceNeedsAttention` is ignored on purpose. */
export function journalPill(input: JournalPillInput): string {
  const notice = pairingNotice(input.pairingDetail);
  if (notice) return notice;
  const n = input.waiting;
  // A refusal ends the pairing, but still tells us how to reconnect.
  if (!input.paired && !input.refused) {
    if (!input.local) return t("windows.desktop.shared.app.notpaired");
    return n > 0 ? t("windows.local.waiting", { count: n, display: number(n) }) : t("windows.ui.onthisdevice");
  }
  if (input.needsNewLink) return t("windows.ui.yourjournalneedsanewlink");
  if (input.refused || input.heldForAuth) {
    return n === 0
      ? t("windows.pill.refused")
      : t("windows.pill.refusedwaitingcount", { count: n });
  }
  if (input.syncPaused) return n === 0 ? t("windows.pill.syncpaused") : t("windows.pill.syncpausedwaitingcount", { count: n });
  if (input.held) return n === 0 ? t("windows.pill.held") : t("windows.pill.heldwaitingcount", { count: n });
  if (input.offline) return n === 0 ? t("windows.pill.offline") : t("windows.pill.offlinewaitingcount", { count: n });
  if (input.connecting) return t("windows.ui.connecting");
  if (n > 0) {
    return input.activelyTransferring
      ? t("windows.pill.syncingcount", { count: n })
      : t("windows.pill.waitingcount", { count: n });
  }
  if (input.syncingLingers) return t("windows.pill.syncinglinger");
  if (input.waitingToSync) return t("windows.ui.waitingtosync");
  if (input.heldForJournal) return t("windows.ui.waitingjournalupdate");
  const ready = input.importsReadyToReview ?? 0;
  if (ready > 0) {
    return t("windows.pill.readytoreviewcount", { count: ready });
  }
  return t("windows.ui.connected");
}

export type StatusLead = {
  headline: string;
  lines: readonly string[];
  leadIsCount?: boolean;
  syncingPulse?: boolean;
};

/**
 * Status-pane lead. Caught up is the phone's two lines.
 * Active transfer shows pulsing count + "syncing to your journal…"; linger shows
 * pulsing "syncing to your journal…" with no zero. Calm connected backlog shows
 * count + "waiting to sync" + "connected".
 * Offline with a count leads with the pill's words, then where it waits.
 * A quiet offline lead is the word only: no zero, and nothing is on the device.
 */
export function statusLead(input: JournalPillInput): StatusLead {
  const notice = pairingNotice(input.pairingDetail);
  if (notice) return { headline: notice, lines: [] };
  const ready = input.importsReadyToReview ?? 0;
  const linkConnected =
    input.paired &&
    !input.needsNewLink &&
    !input.refused &&
    !input.heldForAuth &&
    !input.syncPaused &&
    !input.held &&
    !input.offline &&
    !input.connecting;
  const connectedIdle =
    linkConnected &&
    input.waiting === 0 &&
    !input.waitingToSync &&
    !input.syncingLingers;
  if (input.paired && input.needsNewLink) {
    return {
      headline: t("windows.ui.yourjournalneedsanewlink"),
      lines: [],
    };
  }
  if (input.paired && !input.refused && !input.heldForAuth && input.syncPaused) {
    return {
      headline:
        input.waiting === 0
          ? t("windows.pill.syncpaused")
          : t("windows.pill.syncpausedwaitingcount", { count: input.waiting }),
      lines: [],
    };
  }
  if (input.paired && !input.refused && !input.heldForAuth && input.held) {
    return {
      headline:
        input.waiting === 0
          ? t("windows.pill.held")
          : t("windows.pill.heldwaitingcount", { count: input.waiting }),
      lines: [],
    };
  }
  if (input.paired && !input.needsNewLink && input.heldForAuth) {
    return {
      headline: t("windows.pill.refused"),
      lines: [t("windows.ui.yourjournalstoppedacceptingthisdeviceimportswait")],
    };
  }
  if (input.refused) {
    return {
      headline: journalPill(input),
      lines: [t("windows.ui.thispccantconnecttoyour")],
    };
  }
  if (linkConnected && input.waiting > 0) {
    const display = number(input.waiting, { useGrouping: false });
    if (input.activelyTransferring) {
      return {
        headline: display,
        lines: [t("windows.ui.syncingtoyourjournal")],
        leadIsCount: true,
        syncingPulse: true,
      };
    }
    return {
      headline: display,
      lines: [t("windows.ui.waitingtosync"), t("windows.ui.connected")],
      leadIsCount: true,
      syncingPulse: false,
    };
  }
  if (linkConnected && input.syncingLingers) {
    return {
      headline: t("windows.ui.syncingtoyourjournal"),
      lines: [],
      leadIsCount: false,
      syncingPulse: true,
    };
  }
  if (linkConnected && input.waitingToSync) {
    return { headline: t("windows.ui.waitingtosync"), lines: [t("windows.ui.onthisdevice")] };
  }
  if (connectedIdle && input.heldForJournal) {
    return {
      headline: t("windows.ui.waitingjournalupdate"),
      lines: [t("windows.ui.importswaituntilyourjournalisupdated")],
    };
  }
  if (connectedIdle && ready === 0) {
    return { headline: t("windows.ui.allcaughtup"), lines: [t("windows.ui.everythingisinyourjournal")] };
  }
  if (connectedIdle && ready > 0) {
    return {
      headline: t("windows.import.statusreviewheadline", {
        count: ready,
        display: number(ready, { useGrouping: false }),
      }),
      lines: [t("windows.import.statusreviewsub")],
    };
  }
  if (input.paired && input.offline) {
    if (input.waiting > 0) {
      return {
        headline: t("windows.pill.offlinewaitingcount", { count: input.waiting }),
        lines: [t("windows.ui.onthisdevice")],
      };
    }
    return { headline: t("windows.ui.offline"), lines: [] };
  }
  if (input.paired && input.connecting) {
    return { headline: t("windows.ui.connecting"), lines: [] };
  }
  return { headline: "", lines: [] };
}

export type JournalLinkWord = "connected" | "connecting" | "offline";

export type JournalFact = {
  label: string;
  value: string;
};

/** Connection, and last reached only when a pair has a real instant. */
export function journalFacts(input: {
  paired: boolean;
  link: JournalLinkWord | null;
  lastReached: string | null;
}): JournalFact[] {
  if (!input.paired) return [];
  const facts: JournalFact[] = [];
  if (input.link === "connected") facts.push({ label: t("windows.ui.connection"), value: t("windows.ui.connected") });
  if (input.link === "connecting") facts.push({ label: t("windows.ui.connection"), value: t("windows.ui.connecting") });
  if (input.link === "offline") facts.push({ label: t("windows.ui.connection"), value: t("windows.ui.notreachingyourjournalrightnow") });
  if (input.lastReached) facts.push({ label: t("windows.ui.lastreached"), value: input.lastReached });
  return facts;
}

export type PauseTimeLeft =
  | { kind: "untilResume" }
  | { kind: "lessThanAMinute" }
  | { kind: "minutes"; minutes: number };

/** `secondsLeft` null is indefinite. Otherwise whole minutes, rounded up, under a minute on its own. */
export function pauseTimeLeft(secondsLeft: number | null): PauseTimeLeft {
  if (secondsLeft === null) return { kind: "untilResume" };
  if (secondsLeft < 60) return { kind: "lessThanAMinute" };
  return { kind: "minutes", minutes: Math.ceil(secondsLeft / 60) };
}

export function headerWhilePaused(paused: boolean): {
  timeLeft: boolean;
  resume: boolean;
  pauseDurations: boolean;
} {
  return paused
    ? { timeLeft: true, resume: true, pauseDurations: false }
    : { timeLeft: false, resume: false, pauseDurations: false };
}

export type MenuRowKind =
  | "attention"
  | "status"
  | "pause"
  | "resume"
  | "openSettings"
  | "openJournal"
  | "about"
  | "quit";

export type MenuRow = {
  kind: MenuRowKind;
  source?: SourceId;
  disabled?: boolean;
};

export function menuRows(input: {
  needsAttention: readonly SourceId[];
  paused: boolean;
  paired: boolean;
  journalReachable: boolean;
}): MenuRow[] {
  const rows: MenuRow[] = [];
  const first = SOURCE_ORDER.find((source) => input.needsAttention.includes(source));
  if (first) rows.push({ kind: "attention", source: first });
  rows.push({ kind: "status", disabled: true });
  rows.push(input.paused ? { kind: "resume" } : { kind: "pause" });
  rows.push({ kind: "openSettings" });
  if (input.paired) rows.push({ kind: "openJournal", disabled: !input.journalReachable });
  rows.push({ kind: "about" }, { kind: "quit" });
  return rows;
}

export type RestartPlace = "audio" | "screen" | "technicalDetails" | "absent";

export type RestartPaneInput = {
  phaseError: boolean;
  pausedActivityFault?: boolean;
  micFaulted: boolean;
  systemAudioFaulted: boolean;
  screenFaulted: boolean;
  activityFaulted: boolean;
  storageFault: boolean;
};

export function canRestartInPane(
  input: RestartPaneInput,
  pane: "audio" | "screen" | "technicalDetails",
): boolean {
  if (pane === "screen" && input.pausedActivityFault && input.activityFaulted) return true;
  if (!input.phaseError) return false;
  if (pane === "audio") return input.micFaulted || input.systemAudioFaulted;
  if (pane === "screen") return input.screenFaulted || input.activityFaulted;
  const anySourceFault =
    input.micFaulted ||
    input.systemAudioFaulted ||
    input.screenFaulted ||
    input.activityFaulted;
  return !anySourceFault && input.storageFault;
}

export function restartPlace(input: RestartPaneInput): RestartPlace {
  if (input.pausedActivityFault && input.activityFaulted) return "screen";
  if (!input.phaseError) return "absent";
  if (input.micFaulted || input.systemAudioFaulted) return "audio";
  if (input.screenFaulted || input.activityFaulted) return "screen";
  if (input.storageFault) return "technicalDetails";
  return "absent";
}

/** `settings://navigate` payload. `sources` is the deck with status. A source id opens that page. */
export function settingsNavigate(payload: string): { row: ShelfRow; pane: Pane } {
  switch (payload) {
    case "dashboard-lock": return { row: "journal", pane: "status" };
    case "audio":
    case "screen":
    case "browsers":
    case "obsidian":
    case "screenshots":
    case "folders":
    case "claude_code":
    case "codex":
    case "import":
      return { row: "home", pane: payload };
    case "sources":
    case "home":
      return { row: "home", pane: "status" };
    default:
      return legacyRoute(payload);
  }
}

export function legacyRoute(route: string): { row: ShelfRow; pane: Pane } {
  switch (route) {
    case "home":
    case "sources":
      return { row: "home", pane: "status" };
    case "privacy":
      return { row: "home", pane: "screenLeftOut" };
    case "journal":
      return { row: "journal", pane: "status" };
    case "shortcut":
    case "storage":
      return { row: "thisPc", pane: "status" };
    case "updates":
      return { row: "updates", pane: "status" };
    case "help":
      return { row: "help", pane: "status" };
    default:
      return { row: "home", pane: "status" };
  }
}

export function statusRowOpens(source: SourceId): Pane {
  return source;
}

export type CounterSourceName =
  | "audio"
  | "screen"
  | "browsers"
  | "obsidian"
  | "screenshots"
  | "folders"
  | "import";

export type CounterDocument = {
  started: string;
  audio: { seconds: number; last: number | null };
  screen: { seconds: number; last: number | null };
  browsers: { total: number; last: number | null };
  obsidian: { total: number; last: number | null };
  /** Absent from a document written before screenshots were counted. */
  screenshots?: { total: number; last: number | null };
  /** Absent from a document written before folders were counted. */
  folders?: { total: number; last: number | null };
  /** Absent from a document written before imports were counted. */
  imports?: { total: number; last: number | null };
};

export type SourceFacts = {
  source: CounterSourceName;
  nothingYet: boolean;
  total: number;
  last: number | null;
  started: string | null;
  /** Page `so far` carries the started date. A status cell does not. */
  pageIncludesStarted: boolean;
};

const MONTHS = [
  t("windows.ui.january"),
  t("windows.ui.february"),
  t("windows.ui.march"),
  t("windows.ui.april"),
  t("windows.ui.may"),
  t("windows.ui.june"),
  t("windows.ui.july"),
  t("windows.ui.august"),
  t("windows.ui.september"),
  t("windows.ui.october"),
  t("windows.ui.november"),
  t("windows.ui.december"),
] as const;

/** A stored date, month and day, with the year only when it is not `nowYear`. */
export function startedLabel(isoDate: string, nowYear: number): string {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(isoDate);
  if (!match) return isoDate;
  const year = Number(match[1]);
  const month = MONTHS[Number(match[2]) - 1];
  const day = Number(match[3]);
  if (!month || !day) return isoDate;
  if (locale !== "en-US") return new Intl.DateTimeFormat(formatLocale, {month:"long",day:"numeric", ...(year === nowYear ? {} : {year:"numeric"})}).format(new Date(year, Number(match[2])-1, day));
  return year === nowYear ? t("windows.tray.text", { "tooltip": String(month), "notice": String(day) }) : t("windows.ui.arg0arg1arg2", { "arg0": String(month), "arg1": String(day), "arg2": String(year) });
}

/** Hours, or minutes under an hour, or the under-a-minute band. */
export function durationTotal(seconds: number): string {
  if (seconds < 60) return t("windows.tray.lessthanaminute");
  return seconds < 3600 ? quantity("minutes", Math.floor(seconds / 60)) : quantity("hours", Math.floor(seconds / 3600));
}

/** A counted total. One uses `one`, any other count uses `many`. */
export function quantity(
  kind: "pages" | "notes" | "screenshots" | "items" | "minutes" | "hours",
  count: number,
): string {
  return t(`windows.quantity.${kind}`, { count, display: number(count) });
}

export function countTotal(count: number, one: string, many: string): string {
  return `${number(count)} ${count === 1 ? one : many}`;
}

/**
 * How long since `unixSecs`. Under a minute, then minutes, then hours, then
 * yesterday, then the date.
 */
export function relativeTaken(unixSecs: number, nowSecs: number): string {
  const delta = Math.max(0, nowSecs - unixSecs);
  if (delta < 60) return t("windows.desktop.shared.app.justnow");
  if (delta < 3600) {
    const minutes = Math.floor(delta / 60);
    return t("windows.ui.arg0minago", { "arg0": String(minutes) });
  }
  if (delta < 86_400) {
    const hours = Math.floor(delta / 3600);
    return t("windows.time.takenhours", {count: hours, display: number(hours, {useGrouping:false})});
  }
  if (delta < 172_800) return t("windows.ui.yesterday");
  return startedLabel(new Date(unixSecs * 1000).toISOString().slice(0, 10), new Date(nowSecs * 1000).getUTCFullYear());
}

/** `null` is an absent, unreadable, or failed read: no rows, and not `nothing yet`. */
export function counterFacts(document: CounterDocument | null): SourceFacts[] | null {
  if (
    document === null ||
    !document.audio ||
    !document.screen ||
    !document.browsers ||
    !document.obsidian
  ) {
    return null;
  }
  const rows: Array<[CounterSourceName, number, number | null]> = [
    ["audio", document.audio.seconds, document.audio.last],
    ["screen", document.screen.seconds, document.screen.last],
    ["browsers", document.browsers.total, document.browsers.last],
    ["obsidian", document.obsidian.total, document.obsidian.last],
    ["screenshots", document.screenshots?.total ?? 0, document.screenshots?.last ?? null],
    ["folders", document.folders?.total ?? 0, document.folders?.last ?? null],
    ["import", document.imports?.total ?? 0, document.imports?.last ?? null],
  ];
  return rows.map(([source, total, last]) => {
    const nothingYet = total === 0 && last === null;
    return {
      source,
      nothingYet,
      total,
      last: nothingYet ? null : last,
      started: nothingYet ? null : document.started,
      pageIncludesStarted: !nothingYet,
    };
  });
}

/** Strict ASCII `YYYYMMDD_HHMMSS` check matching `observer_model::import_id::is_valid_import_id`. */
export function isValidImportId(value: string | null | undefined): value is string {
  return typeof value === "string" && /^[0-9]{8}_[0-9]{6}$/.test(value);
}

/** Format byte counts identically to the journal transfer strip (`workspace.html`). */
export function formatTransferSize(bytes: number): string {
  const n = Number(bytes);
  if (!Number.isFinite(n) || n <= 0) return "0 B";
  const digits = (value: number, places: number): string =>
    number(Number(value.toFixed(places)), {
      minimumFractionDigits: places,
      maximumFractionDigits: places,
      useGrouping: false,
    });
  if (n < 1024) return `${digits(n, 0)} B`;
  if (n < 1024 * 1024) return `${digits(n / 1024, 0)} KB`;
  if (n < 1024 * 1024 * 1024) return `${digits(n / (1024 * 1024), 1)} MB`;
  return `${digits(n / (1024 * 1024 * 1024), 1)} GB`;
}

export type ImportUploadPhase = "sending" | "paused" | "checking";

export type ImportRowState =
  | "ready_to_review"
  | "review_expired"
  | "refused"
  | "sending"
  | "paused"
  | "waiting";

export type ImportTileRow = {
  name: string;
  state: ImportRowState;
  bytes_sent?: number | null;
  bytes_total?: number | null;
  resumable?: boolean;
  phase?: ImportUploadPhase | null;
};

export type ImportTileTakeoutSignal = {
  priority: "needs_attention" | "ready_to_review" | "sending" | "scanning" | "paused";
  subline: string;
};

export type ImportTileInput = {
  rows: readonly ImportTileRow[];
  /** Queue is held because unpaired, mark held, pairing refused, offline, or journal too old. */
  waitingForJournal: boolean;
  /** Document-level attention even without individual refused rows (e.g. interrupted intake, unavailable store). */
  needsAttention: boolean;
  /** Active local intake copying progress. */
  copying?: { done: number; total: number } | null;
  /** Unseen repeat-check discovery matches (quiet idle sub-line only, strictly below active statuses). */
  discoveryUnseen?: number;
  /** Active one-time in-place Google Takeout photos signal rolled up with worst-signal-wins. */
  takeoutPhotosSignal?: ImportTileTakeoutSignal | null;
};

export type ImportTileView = {
  word: "" | "waiting" | "paused" | "scanning" | "sending" | "ready to review" | "needs attention";
  sub: string;
  ariaLabel?: string;
};

function isResumableRow(row: ImportTileRow): boolean {
  return Boolean(
    row.resumable ||
      (typeof row.bytes_total === "number" && Number.isFinite(row.bytes_total) && row.bytes_total > 0),
  );
}

/**
 * Pure home `import` tile derivation.
 * Quiet when idle (`word: ""`, `sub: "files"`).
 * Active/held follows worst-signal-wins: `needs attention` > `ready to review` > `sending` > `paused` > `waiting`.
 */
export function importTileView(input: ImportTileInput): ImportTileView {
  const attentionRows = input.rows.filter(
    (r) => r.state === "refused" || r.state === "review_expired",
  );
  const reviewRows = input.rows.filter((r) => r.state === "ready_to_review");
  const sendingRows = input.rows.filter((r) => r.state === "sending");
  const pausedRows = input.rows.filter((r) => r.state === "paused");
  const waitingRows = input.rows.filter((r) => r.state === "waiting");

  const tp = input.takeoutPhotosSignal ?? null;

  if (attentionRows.length > 0 || input.needsAttention || tp?.priority === "needs_attention") {
    const word = "needs attention" as const;
    const heldPending = pausedRows.length + waitingRows.length;
    let sub: string;
    if (attentionRows.length === 1) {
      sub = attentionRows[0].name;
    } else if (attentionRows.length > 1) {
      sub = quantity("items", attentionRows.length);
    } else if (tp?.priority === "needs_attention" && !input.needsAttention) {
      sub = tp.subline;
    } else if (heldPending === 1) {
      sub = (pausedRows[0] ?? waitingRows[0]).name;
    } else if (heldPending > 1) {
      sub = quantity("items", heldPending);
    } else {
      sub = t("windows.ui.files");
    }
    return {
      word,
      sub,
      ariaLabel: t("windows.import.tilea11y", { state: stateWord(word), sub }),
    };
  }

  if (reviewRows.length > 0 || tp?.priority === "ready_to_review") {
    const word = "ready to review" as const;
    const sub =
      reviewRows.length === 1
        ? reviewRows[0].name
        : reviewRows.length > 1
          ? t("windows.import.tilereadycount", {
              display: number(reviewRows.length, { useGrouping: false }),
            })
          : tp!.subline;
    return {
      word,
      sub,
      ariaLabel: t("windows.import.tilea11y", { state: stateWord(word), sub }),
    };
  }

  if (sendingRows.length > 0) {
    const word = "sending" as const;
    const head = sendingRows[0];
    let sub: string;
    if (isResumableRow(head)) {
      if (head.phase === "checking") {
        sub = t("windows.import.tilechecking");
      } else if ((head.bytes_total ?? 0) > 0) {
        const sent = formatTransferSize(head.bytes_sent ?? 0);
        const total = formatTransferSize(head.bytes_total ?? 0);
        const queued = sendingRows.length - 1 + pausedRows.length + waitingRows.length;
        sub =
          queued > 0
            ? t("windows.import.tilesendingqueued", { count: queued, sent, total })
            : t("windows.import.tilesendingbytes", { sent, total });
      } else {
        const totalActive = sendingRows.length + pausedRows.length + waitingRows.length;
        sub =
          totalActive === 1
            ? head.name
            : t("windows.import.tilesendingcount", {
                count: totalActive,
                display: number(totalActive, { useGrouping: false }),
              });
      }
    } else {
      const totalActive = sendingRows.length + pausedRows.length + waitingRows.length;
      sub =
        totalActive === 1
          ? head.name
          : t("windows.import.tilesendingcount", {
              count: totalActive,
              display: number(totalActive, { useGrouping: false }),
            });
    }
    return {
      word,
      sub,
      ariaLabel: t("windows.import.tilea11y", { state: stateWord(word), sub }),
    };
  }

  if (tp?.priority === "sending") {
    const word = "sending" as const;
    const sub = tp.subline;
    return {
      word,
      sub,
      ariaLabel: t("windows.import.tilea11y", { state: stateWord(word), sub }),
    };
  }

  if (tp?.priority === "scanning") {
    const word = "scanning" as const;
    const sub = tp.subline;
    return {
      word,
      sub,
      ariaLabel: t("windows.import.tilea11y", { state: stateWord(word), sub }),
    };
  }

  if (pausedRows.length > 0 || tp?.priority === "paused") {
    const word = "paused" as const;
    if (pausedRows.length === 0 && tp?.priority === "paused") {
      const sub = tp.subline;
      return {
        word,
        sub,
        ariaLabel: t("windows.import.tilea11y", { state: stateWord(word), sub }),
      };
    }
    const head = pausedRows[0];
    const queued = pausedRows.length - 1 + waitingRows.length;
    let sub: string;
    if (isResumableRow(head) && (head.bytes_total ?? 0) > 0) {
      const sent = formatTransferSize(head.bytes_sent ?? 0);
      const total = formatTransferSize(head.bytes_total ?? 0);
      sub =
        queued > 0
          ? t("windows.import.tilesendingqueued", { count: queued, sent, total })
          : t("windows.import.tilesendingbytes", { sent, total });
    } else {
      const totalPaused = pausedRows.length + waitingRows.length;
      sub =
        totalPaused === 1
          ? head.name
          : t("windows.import.tilesendingcount", {
              count: totalPaused,
              display: number(totalPaused, { useGrouping: false }),
            });
    }
    return {
      word,
      sub,
      ariaLabel: t("windows.import.tilea11y", { state: stateWord(word), sub }),
    };
  }

  const copyingRemaining = input.copying
    ? Math.max(0, input.copying.total - input.copying.done)
    : 0;
  const totalWaiting = waitingRows.length + copyingRemaining;
  if (totalWaiting > 0) {
    const word = "waiting" as const;
    const sub = input.waitingForJournal
      ? t("windows.import.tilewaitingjournal")
      : t("windows.import.waitingcount", { count: totalWaiting });
    return {
      word,
      sub,
      ariaLabel: t("windows.import.tilea11y", { state: stateWord(word), sub }),
    };
  }

  const unseen =
    typeof input.discoveryUnseen === "number" && Number.isFinite(input.discoveryUnseen) && input.discoveryUnseen > 0
      ? Math.floor(input.discoveryUnseen)
      : 0;
  if (unseen > 0) {
    return {
      word: "",
      sub: t("windows.import.tilediscovery", { count: unseen }),
      ariaLabel: t("windows.import.tilediscoverya11y", { count: unseen }),
    };
  }

  return { word: "", sub: t("windows.ui.files") };
}

function importRowRank(state: string): number {
  switch (state) {
    case "ready_to_review":
      return 0;
    case "review_expired":
      return 1;
    case "refused":
      return 2;
    case "sending":
      return 3;
    case "paused":
      return 4;
    default:
      return 5;
  }
}

/** Deterministic sort mirroring Rust `import_store::build_document`. */
export function sortImportRows<T extends { id: string; state: string; added?: number }>(
  rows: readonly T[],
): T[] {
  return [...rows].sort((a, b) => {
    const rankDiff = importRowRank(a.state) - importRowRank(b.state);
    if (rankDiff !== 0) return rankDiff;
    const addedDiff = (b.added ?? 0) - (a.added ?? 0);
    if (addedDiff !== 0) return addedDiff;
    return a.id < b.id ? -1 : a.id > b.id ? 1 : 0;
  });
}

export const INTERACTIVE_SOURCES: readonly SourceId[] = ["audio", "screen"];
export const BACKGROUND_SOURCES: readonly SourceId[] = [
  "browsers",
  "obsidian",
  "screenshots",
  "folders",
  "claude_code",
  "codex",
];

export interface HomeDeckTileLike {
  id: string;
  word: string;
  switchOn: boolean | null;
}

/**
 * Whether a steady background source (`browsers`, `obsidian`, `screenshots`, `folders`)
 * belongs on the Home deck rather than staying tucked inside `+ add more`.
 */
export function isBackgroundSourceActive(tile: Pick<HomeDeckTileLike, "word" | "switchOn">): boolean {
  if (
    tile.word === "on" ||
    tile.word === "paused" ||
    tile.word === "setting up" ||
    tile.word === "checking…" ||
    tile.word === "needs attention"
  ) {
    return true;
  }
  return tile.word === "ready to set up" && tile.switchOn === true;
}

/** Whether a high-touch interactive source (`audio`, `screen`) is currently active. */
export function isInteractiveSourceActive(tile: Pick<HomeDeckTileLike, "word" | "switchOn">): boolean {
  return tile.word !== "off" && tile.word !== "ready to set up";
}

export interface HomeDeckPartition<T extends HomeDeckTileLike> {
  visibleTiles: T[];
  quietTiles: T[];
  inactiveBackgroundIds: SourceId[];
  activeCount: number;
}

/**
 * Partition the full canonical tile list for the Active-Only Home deck:
 * - High-touch interactive tiles (`audio`, `screen`) and utility tiles (`import`, `addMore`)
 *   always stay visible on Home.
 * - Unconfigured / `off` steady background feeders (`browsers`, `obsidian`, `screenshots`, `folders`)
 *   stay out of Home inside `+ add more` until turned on or actively setting up.
 * - Once active steady background feeders exceed 2 healthy items OR total active local sources
 *   reach 5+, settled healthy background feeders (`on`, `paused`) tuck into `running quietly (N)`.
 * - Any background source in `needs attention` (or mid-setup) stays promoted on the visible deck.
 */
export function partitionHomeDeck<T extends HomeDeckTileLike>(
  tiles: readonly T[],
): HomeDeckPartition<T> {
  const byId = new Map<string, T>();
  for (const tile of tiles) byId.set(tile.id, tile);

  const interactiveSet = new Set<string>(INTERACTIVE_SOURCES);
  const backgroundSet = new Set<string>(BACKGROUND_SOURCES);

  let activeInteractiveCount = 0;
  const promotedBackground: T[] = [];
  const settledBackground: T[] = [];
  const inactiveBackgroundIds: SourceId[] = [];

  for (const tile of tiles) {
    if (interactiveSet.has(tile.id)) {
      if (isInteractiveSourceActive(tile)) activeInteractiveCount += 1;
      continue;
    }
    if (backgroundSet.has(tile.id)) {
      if (!isBackgroundSourceActive(tile)) {
        inactiveBackgroundIds.push(tile.id as SourceId);
      } else if (tile.word === "on" || tile.word === "paused") {
        settledBackground.push(tile);
      } else {
        promotedBackground.push(tile);
      }
    }
  }

  const activeCount =
    activeInteractiveCount + promotedBackground.length + settledBackground.length;
  const shouldFoldQuiet =
    settledBackground.length > 2 || (activeCount >= 5 && settledBackground.length > 0);

  const quietIds = new Set<string>(shouldFoldQuiet ? settledBackground.map((t) => t.id) : []);
  const inactiveSet = new Set<string>(inactiveBackgroundIds);

  const visibleTiles: T[] = [];
  for (const tile of tiles) {
    if (inactiveSet.has(tile.id) || quietIds.has(tile.id)) continue;
    visibleTiles.push(tile);
  }

  const quietTiles = shouldFoldQuiet ? settledBackground : [];
  return { visibleTiles, quietTiles, inactiveBackgroundIds, activeCount };
}

export interface ObsidianDiscoveryInput {
  obsidianState: string | null;
  obsidianVault: string | null;
  obsidianArmed: boolean;
  foundCount: number;
  remoteCount: number;
  remotesReady: boolean;
  dismissed: boolean;
}

/**
 * Show one calm dismissible Obsidian discovery card on Home only when Obsidian
 * is off locally, at least one local vault was found, no other paired device is
 * already feeding Obsidian, and the owner hasn't dismissed it locally.
 */
export function shouldShowObsidianDiscovery(input: ObsidianDiscoveryInput): boolean {
  return (
    input.obsidianState === "off" &&
    !input.obsidianVault &&
    !input.obsidianArmed &&
    input.foundCount > 0 &&
    input.remotesReady &&
    input.remoteCount === 0 &&
    !input.dismissed
  );
}

export interface StagedReviewSummary {
  id: string;
  source: string;
  display_name: string;
  file_name: string;
  days?: number | null;
  thoughts?: number | null;
  href: string;
}

/**
 * Return journal-side staged reviews not already represented in this PC's local
 * `ready_to_review` or `review_expired` rows, keeping only valid ASCII import IDs.
 */
export function mergeStagedReviewsForImport<T extends StagedReviewSummary>(
  localRows: readonly { state: string; import_id?: string | null }[],
  catalogReviews: readonly T[],
): T[] {
  const seenLocal = new Set<string>();
  for (const row of localRows) {
    if (
      (row.state === "ready_to_review" || row.state === "review_expired") &&
      isValidImportId(row.import_id)
    ) {
      seenLocal.add(row.import_id);
    }
  }
  const seenJournal = new Set<string>();
  const extra: T[] = [];
  for (const review of catalogReviews) {
    if (!isValidImportId(review.id)) continue;
    if (seenLocal.has(review.id) || seenJournal.has(review.id)) continue;
    seenJournal.add(review.id);
    extra.push(review);
  }
  return extra;
}
