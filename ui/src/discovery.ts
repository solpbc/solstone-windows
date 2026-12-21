// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

import { t, formatLocale, number } from "./i18n";
import { relativeTaken } from "./shell/derive";

export const DEFAULT_TRANSFER_LIMIT_BYTES = 4 * 1024 * 1024 * 1024; // 4 GiB
export const MAX_SPLIT_PART_NUMBER = 999;

export type DiscoveryIssue = "changed" | "gone" | "unavailable" | "access" | "failed";
export type DiscoveryCapabilityIssue = "unsupported" | "offline";
export type DiscoveryDefaultUnavailableReason = "access" | "cloud" | "home" | "unavailable";
export type DiscoveryPhase = "checking" | "complete" | "partial" | "paused" | "unavailable";
export type DiscoverySkipReason = "access" | "cloud" | "busy" | "unreadable" | "limit" | "unsupported";
export type DiscoveryRowKind =
  | "keep"
  | "blogger"
  | "keep_blogger"
  | "gemini"
  | "health"
  | "journal"
  | "journal_folder"
  | "enex"
  | "chat"
  | "takeout_photos";
export type DiscoveryWholeZipNotesKind = "keep" | "blogger" | "keep_blogger";
export type DiscoveryConfirmationScope = "whole_file" | "whole_file_with_photos" | "journal_package";

export interface ImportDiscoveryRow {
  id: string;
  name: string;
  size: number | null;
  modified: number | null;
  kind: DiscoveryRowKind;
  mixed: boolean;
  oversize: boolean;
  size_limit: number | null;
  dismissed: boolean;
  can_choose: boolean;
  part: number | null;
  gap: boolean;
  group_id: string | null;
  includes_photos?: boolean;
  whole_zip_notes_kind?: DiscoveryWholeZipNotesKind | null;
}

export interface ImportDiscoveryCheck {
  id: string;
  location: string;
  phase: DiscoveryPhase;
  last_success: number | null;
  skipped: number;
  reasons: DiscoverySkipReason[];
  can_repeat: boolean;
  overlaps_folders: boolean;
  rows: ImportDiscoveryRow[];
}

export interface ImportDiscoveryConfirmation {
  id: string;
  row_id: string;
  destination: string;
  scope: DiscoveryConfirmationScope;
}

export interface ImportDiscoveryState {
  one_time: ImportDiscoveryCheck | null;
  repeat_check: ImportDiscoveryCheck | null;
  unseen: number;
  issue: DiscoveryIssue | null;
  confirmation: ImportDiscoveryConfirmation | null;
  capability_issue: DiscoveryCapabilityIssue | null;
  default_location: string | null;
  default_unavailable_reason: DiscoveryDefaultUnavailableReason | null;
  stopped?: boolean;
  locked?: boolean;
}

export type DiscoveryActionName =
  | "enter"
  | "check_downloads"
  | "check_folder"
  | "check_now"
  | "stop"
  | "seen"
  | "leave"
  | "cancel"
  | "close"
  | "enable_repeat"
  | "retry"
  | "reveal"
  | "dismiss"
  | "recover"
  | "choose"
  | "confirm"
  | "prepare_photos";

/**
 * Typed row-action / confirmation mode, aligned with the Takeout Photos
 * insertion contract so ordinary whole-file transfer confirmation and the 4 GiB
 * oversize cap remain strictly separated from future in-place Photos scans.
 */
export type DiscoveryRowActionMode =
  | { kind: "whole_file_confirm"; mixed: boolean; healthPreview: boolean }
  | { kind: "oversize_manual" }
  | { kind: "takeout_photos_in_place"; candidate_id: string; is_mixed_takeout: boolean };

export type DiscoveryPairingStatus = "ready" | "unpaired" | "mark_unconfirmed";

export interface JournalMarkChip {
  hex: string;
  rotated: boolean;
}

export interface LocalJournalMark {
  words: string;
  chips: readonly JournalMarkChip[] | null;
}

export interface DiscoveryRenderContext {
  state: ImportDiscoveryState | null;
  pairingStatus: DiscoveryPairingStatus;
  localMark: LocalJournalMark | null;
  busy: boolean;
  transportError: string | null;
  cancelledNotice: boolean;
  stoppedFolder: string | null;
  nowSecs: number;
}

export interface DiscoveryCallbacks {
  onAction: (action: DiscoveryActionName, id?: string) => void;
  onRetryCapabilities: () => void;
  onStartTakeoutPhotos?: (candidateId: string) => void;
  onAnnounce?: (message: string) => void;
}

const VALID_ISSUES = new Set<DiscoveryIssue>(["changed", "gone", "unavailable", "access", "failed"]);
const VALID_CAP_ISSUES = new Set<DiscoveryCapabilityIssue>(["unsupported", "offline"]);
const VALID_UNAVAILABLE_REASONS = new Set<DiscoveryDefaultUnavailableReason>([
  "access",
  "cloud",
  "home",
  "unavailable",
]);
const VALID_PHASES = new Set<DiscoveryPhase>(["checking", "complete", "partial", "paused", "unavailable"]);
const VALID_REASONS = new Set<DiscoverySkipReason>([
  "access",
  "cloud",
  "busy",
  "unreadable",
  "limit",
  "unsupported",
]);
const VALID_ROW_KINDS = new Set<DiscoveryRowKind>([
  "keep",
  "blogger",
  "keep_blogger",
  "gemini",
  "health",
  "journal",
  "journal_folder",
  "enex",
  "chat",
  "takeout_photos",
]);
const VALID_WHOLE_ZIP_NOTES_KINDS = new Set<DiscoveryWholeZipNotesKind>([
  "keep",
  "blogger",
  "keep_blogger",
]);
const VALID_SCOPES = new Set<DiscoveryConfirmationScope>([
  "whole_file",
  "whole_file_with_photos",
  "journal_package",
]);

function nonEmptyString(value: unknown): string | null {
  if (typeof value !== "string") return null;
  return value.length > 0 ? value : null;
}

function nonNegInt(value: unknown): number | null {
  if (typeof value !== "number" || !Number.isFinite(value) || value < 0) return null;
  return Math.floor(value);
}

function parseRow(raw: unknown): ImportDiscoveryRow | null {
  if (!raw || typeof raw !== "object") return null;
  const r = raw as Record<string, unknown>;
  const id = nonEmptyString(r.id);
  const name = nonEmptyString(r.name);
  const kind = typeof r.kind === "string" && VALID_ROW_KINDS.has(r.kind as DiscoveryRowKind)
    ? (r.kind as DiscoveryRowKind)
    : null;
  if (!id || !name || !kind) return null;
  const part = nonNegInt(r.part);
  const clampedPart = part !== null && part > 0 && part <= MAX_SPLIT_PART_NUMBER ? part : null;
  const partEligibleForSingleZip =
    r.part === undefined || r.part === null || clampedPart === 1;
  const oversize = kind === "takeout_photos" ? false : r.oversize === true;
  const groupId = nonEmptyString(r.group_id);
  const rawNotesKind =
    typeof r.whole_zip_notes_kind === "string" &&
    VALID_WHOLE_ZIP_NOTES_KINDS.has(r.whole_zip_notes_kind as DiscoveryWholeZipNotesKind)
      ? (r.whole_zip_notes_kind as DiscoveryWholeZipNotesKind)
      : null;
  const gap = r.gap === true;
  const includesPhotos = r.includes_photos === true;
  const wholeZipNotesKind =
    kind === "takeout_photos" && !gap && partEligibleForSingleZip ? rawNotesKind : null;
  const canChoose =
    includesPhotos && kind !== "takeout_photos" && !partEligibleForSingleZip
      ? false
      : r.can_choose === true;
  return {
    id,
    name,
    size: nonNegInt(r.size),
    modified: nonNegInt(r.modified),
    kind,
    mixed: r.mixed === true,
    oversize,
    size_limit: nonNegInt(r.size_limit),
    dismissed: r.dismissed === true,
    can_choose: canChoose,
    part: clampedPart,
    gap,
    group_id: groupId,
    includes_photos: includesPhotos,
    whole_zip_notes_kind: wholeZipNotesKind,
  };
}

function parseCheck(raw: unknown): ImportDiscoveryCheck | null {
  if (!raw || typeof raw !== "object") return null;
  const c = raw as Record<string, unknown>;
  const id = nonEmptyString(c.id);
  const location = typeof c.location === "string" ? c.location : null;
  const phase = typeof c.phase === "string" && VALID_PHASES.has(c.phase as DiscoveryPhase)
    ? (c.phase as DiscoveryPhase)
    : null;
  if (!id || location === null || !phase) return null;
  const reasonsRaw = Array.isArray(c.reasons) ? c.reasons : [];
  const reasons: DiscoverySkipReason[] = [];
  for (const item of reasonsRaw) {
    if (typeof item === "string" && VALID_REASONS.has(item as DiscoverySkipReason)) {
      reasons.push(item as DiscoverySkipReason);
    }
  }
  const rowsRaw = Array.isArray(c.rows) ? c.rows : [];
  const rows: ImportDiscoveryRow[] = [];
  for (const item of rowsRaw) {
    const parsed = parseRow(item);
    if (parsed) rows.push(parsed);
  }
  return {
    id,
    location,
    phase,
    last_success: nonNegInt(c.last_success),
    skipped: nonNegInt(c.skipped) ?? 0,
    reasons,
    can_repeat: c.can_repeat === true,
    overlaps_folders: c.overlaps_folders === true,
    rows,
  };
}

function parseConfirmation(raw: unknown): ImportDiscoveryConfirmation | null {
  if (!raw || typeof raw !== "object") return null;
  const c = raw as Record<string, unknown>;
  const id = nonEmptyString(c.id);
  const row_id = nonEmptyString(c.row_id);
  const destination = nonEmptyString(c.destination);
  if (typeof c.scope !== "string" || !VALID_SCOPES.has(c.scope as DiscoveryConfirmationScope)) {
    return null;
  }
  const scope = c.scope as DiscoveryConfirmationScope;
  if (!id || !row_id || !destination) return null;
  return { id, row_id, destination, scope };
}

/**
 * Parses the native snake_case wire payload (JSON string or plain object),
 * tolerating unknown extra fields and absent optional fields.
 */
export function parseImportDiscoveryState(raw: unknown): ImportDiscoveryState | null {
  let obj: unknown = raw;
  if (typeof raw === "string") {
    try {
      obj = JSON.parse(raw);
    } catch {
      return null;
    }
  }
  if (!obj || typeof obj !== "object") return null;
  const d = obj as Record<string, unknown>;
  const issue =
    typeof d.issue === "string" && VALID_ISSUES.has(d.issue as DiscoveryIssue)
      ? (d.issue as DiscoveryIssue)
      : null;
  const capability_issue =
    typeof d.capability_issue === "string" && VALID_CAP_ISSUES.has(d.capability_issue as DiscoveryCapabilityIssue)
      ? (d.capability_issue as DiscoveryCapabilityIssue)
      : null;
  const default_unavailable_reason =
    typeof d.default_unavailable_reason === "string" &&
    VALID_UNAVAILABLE_REASONS.has(d.default_unavailable_reason as DiscoveryDefaultUnavailableReason)
      ? (d.default_unavailable_reason as DiscoveryDefaultUnavailableReason)
      : null;
  const stopped = typeof d.stopped === "boolean" ? d.stopped : undefined;
  const locked = typeof d.locked === "boolean" ? d.locked : undefined;
  return {
    one_time: parseCheck(d.one_time),
    repeat_check: parseCheck(d.repeat_check),
    unseen: nonNegInt(d.unseen) ?? 0,
    issue,
    confirmation: parseConfirmation(d.confirmation),
    capability_issue,
    default_location: nonEmptyString(d.default_location),
    default_unavailable_reason,
    ...(stopped !== undefined ? { stopped } : {}),
    ...(locked !== undefined ? { locked } : {}),
  };
}

export function isDiscoveryStateLockedOrCleared(state: ImportDiscoveryState | null): boolean {
  if (!state || state.locked === true) return true;
  return (
    state.one_time === null &&
    state.repeat_check === null &&
    state.default_location === null &&
    state.default_unavailable_reason === null &&
    state.issue === null &&
    state.capability_issue === null &&
    state.stopped !== true
  );
}

export function confirmDiscoveryStopCompleted(
  state: ImportDiscoveryState | null,
  opts: { pairedConfirmed: boolean; samePairing: boolean },
): boolean {
  if (!opts.pairedConfirmed || !opts.samePairing || !state) return false;
  if (state.stopped !== true || state.locked === true) return false;
  return state.repeat_check === null && state.issue === null;
}

/**
 * Extracts a readable display folder name from a local display path, stripping
 * trailing `/` and `\` while never returning an empty string on root paths.
 */
export function folderDisplayName(location: string): string {
  const trimmed = location.trim();
  if (!trimmed) return "";
  if (/^[A-Za-z]:[\\/]*$/u.test(trimmed)) return trimmed;
  const stripped = trimmed.replace(/[\\/]+$/u, "");
  if (!stripped) return trimmed;
  const parts = stripped.split(/[\\/]+/u).filter((seg) => seg.length > 0);
  if (parts.length === 0) return trimmed;
  return parts[parts.length - 1];
}

/**
 * Formats bytes using binary IEC units (`GiB` / `MiB` / `KiB`) so oversize file
 * sizes and binary limits (`4 GiB`, `2 GiB`, `5.4 GiB`) share one consistent unit.
 */
export function formatBinarySize(bytes: number): string {
  const safe = Number.isFinite(bytes) && bytes > 0 ? bytes : 0;
  const gib = 1024 * 1024 * 1024;
  const mib = 1024 * 1024;
  const kib = 1024;
  if (safe >= gib) {
    const value = safe / gib;
    const isWhole = Math.abs(value - Math.round(value)) < 0.005;
    const formatted = isWhole
      ? number(Math.round(value), { useGrouping: false })
      : number(Number(value.toFixed(1)), { maximumFractionDigits: 1, minimumFractionDigits: 1 });
    return `${formatted} GiB`;
  }
  if (safe >= mib) {
    const value = safe / mib;
    const isWhole = value >= 10 || Math.abs(value - Math.round(value)) < 0.05;
    const formatted = isWhole
      ? number(Math.round(value), { useGrouping: false })
      : number(Number(value.toFixed(1)), { maximumFractionDigits: 1, minimumFractionDigits: 1 });
    return `${formatted} MiB`;
  }
  if (safe >= kib) {
    return `${number(Math.max(1, Math.round(safe / kib)), { useGrouping: false })} KiB`;
  }
  return `${number(safe, { useGrouping: false })} B`;
}

export function formatDiscoveryDate(epochSecs: number): string {
  try {
    return new Intl.DateTimeFormat(formatLocale, {
      month: "short",
      day: "numeric",
      year: "numeric",
    }).format(new Date(epochSecs * 1000));
  } catch {
    return new Date(epochSecs * 1000).toISOString().slice(0, 10);
  }
}

export function formatConjunctionList(items: readonly string[]): string {
  if (items.length === 0) return "";
  if (items.length === 1) return items[0];
  try {
    const ListFormatCtor = (Intl as unknown as {
      ListFormat?: new (
        locale: string,
        opts: { style: "long" | "short" | "narrow"; type: "conjunction" | "disjunction" | "unit" },
      ) => { format: (values: readonly string[]) => string };
    }).ListFormat;
    if (ListFormatCtor) {
      return new ListFormatCtor(formatLocale, { style: "long", type: "conjunction" }).format(items);
    }
  } catch {
    // Fall back to comma-separated list when ListFormat is unavailable.
  }
  return items.join(", ");
}

export function rowActionMode(row: ImportDiscoveryRow): DiscoveryRowActionMode {
  if (row.kind === "takeout_photos") {
    return {
      kind: "takeout_photos_in_place",
      candidate_id: row.id,
      is_mixed_takeout: row.mixed,
    };
  }
  if (row.oversize) {
    return { kind: "oversize_manual" };
  }
  return {
    kind: "whole_file_confirm",
    mixed: row.mixed,
    healthPreview: row.kind === "health",
  };
}

export function rowCanChoose(row: ImportDiscoveryRow): boolean {
  if (row.kind === "takeout_photos") return row.can_choose;
  if (row.includes_photos === true && effectivePhotosNotesKind(row) === null) return false;
  return row.can_choose && !row.oversize;
}

/**
 * Returns the explicit Keep / Blogger whole-ZIP kind when a Photos-bearing row
 * is eligible for the separate `whole_file_with_photos` confirmation path.
 */
export function effectivePhotosNotesKind(row: ImportDiscoveryRow): DiscoveryWholeZipNotesKind | null {
  if (row.oversize || row.gap || (row.part !== null && row.part !== 1)) return null;
  if (row.kind === "takeout_photos") {
    const nk = row.whole_zip_notes_kind ?? null;
    return nk !== null && VALID_WHOLE_ZIP_NOTES_KINDS.has(nk) ? nk : null;
  }
  if (
    row.includes_photos === true &&
    (row.kind === "keep" || row.kind === "blogger" || row.kind === "keep_blogger")
  ) {
    return row.kind;
  }
  return null;
}

/**
 * Fail-closed gate for inline pre-send confirmation rendering:
 * - Photos-bearing rows (`includes_photos === true` or `kind === "takeout_photos"`)
 *   render confirmation ONLY for `scope === "whole_file_with_photos"` and ONLY when
 *   the row carries an eligible Keep / Blogger whole-ZIP notes kind.
 * - Non-Photos rows NEVER render `scope === "whole_file_with_photos"`.
 */
export function canRenderWholeFileConfirmation(
  row: ImportDiscoveryRow,
  confirmation: ImportDiscoveryConfirmation | null,
): boolean {
  if (
    !confirmation ||
    confirmation.row_id !== row.id ||
    row.dismissed ||
    row.oversize ||
    !rowCanChoose(row)
  ) {
    return false;
  }
  const isPhotosBearing = row.includes_photos === true || row.kind === "takeout_photos";
  if (isPhotosBearing) {
    return confirmation.scope === "whole_file_with_photos" && effectivePhotosNotesKind(row) !== null;
  }
  if (confirmation.scope === "whole_file_with_photos") {
    return false;
  }
  if (confirmation.scope === "journal_package") {
    return row.kind === "journal" || row.kind === "journal_folder";
  }
  return confirmation.scope === "whole_file" && rowActionMode(row).kind === "whole_file_confirm";
}

function explicitNotesActionKeys(notesKind: DiscoveryWholeZipNotesKind): {
  label: string;
  a11y: string;
} {
  switch (notesKind) {
    case "keep":
      return {
        label: "windows.import.discovery.actionimportkeep",
        a11y: "windows.import.discovery.a11yimportkeep",
      };
    case "blogger":
      return {
        label: "windows.import.discovery.actionimportblogger",
        a11y: "windows.import.discovery.a11yimportblogger",
      };
    case "keep_blogger":
      return {
        label: "windows.import.discovery.actionimportkeepblogger",
        a11y: "windows.import.discovery.a11yimportkeepblogger",
      };
  }
}

/**
 * Returns the rotating `repeat_check.id` to acknowledge via `seen(id)` when
 * unseen matches exist, keeping late arrivals unseen across result rotations.
 */
export function discoverySeenCheckId(state: ImportDiscoveryState | null): string | null {
  if (!state || state.unseen <= 0) return null;
  const repeatId = state.repeat_check?.id ?? null;
  return repeatId && repeatId.length > 0 ? repeatId : null;
}

/**
 * Deduplication key covering `(repeat_check.id, last_success, unseen)` so a
 * repeat refresh that advances `last_success` or `unseen` before `unseen` drops
 * to 0 still re-dispatches `seen(repeat_check.id)`.
 */
export function discoverySeenKey(state: ImportDiscoveryState | null): string | null {
  const repeatId = discoverySeenCheckId(state);
  if (!repeatId || !state) return null;
  const last = state.repeat_check?.last_success ?? "";
  return `${repeatId}|${last}|${state.unseen}`;
}

export type DiscoveryEmptyKind = "has_rows" | "all_dismissed" | "empty_partial" | "empty_clean" | "other";

export function checkEmptyKind(check: ImportDiscoveryCheck): DiscoveryEmptyKind {
  const activeCount = check.rows.filter((r) => !r.dismissed).length;
  const dismissedCount = check.rows.length - activeCount;
  if (activeCount > 0) return "has_rows";
  if (dismissedCount > 0) return "all_dismissed";
  if (check.phase === "partial") return "empty_partial";
  if (check.phase === "complete") return "empty_clean";
  return "other";
}

export type SkippedSummaryKind =
  | null
  | { kind: "limit" }
  | { kind: "counted"; count: number };

export function skippedSummaryKind(check: ImportDiscoveryCheck): SkippedSummaryKind {
  if (check.phase !== "partial") return null;
  if (check.reasons.includes("limit")) return { kind: "limit" };
  if (check.skipped > 0) return { kind: "counted", count: check.skipped };
  return { kind: "limit" };
}

export interface SplitRowGroup {
  kind: "split";
  key: string;
  rows: ImportDiscoveryRow[];
  presentParts: number[];
  missingParts: number[];
  hasGap: boolean;
}

export interface SingleRowItem {
  kind: "single";
  row: ImportDiscoveryRow;
}

export type GroupedActiveItem = SingleRowItem | SplitRowGroup;

/**
 * Partitions rows into active display groups and dismissed rows.
 * Split rows sharing a non-empty `group_id` are grouped together (distinct
 * `group_id` values never merge). Missing part numbers are computed from
 * `1..=maxPart` across ALL rows in the same `group_id` (active + dismissed)
 * so leading gaps like `[2, 3]` detect missing part `1` while dismissed
 * siblings do not fabricate a missing part.
 */
export function groupCheckRows(rows: readonly ImportDiscoveryRow[]): {
  active: GroupedActiveItem[];
  dismissed: ImportDiscoveryRow[];
} {
  const dismissed: ImportDiscoveryRow[] = [];
  const activeRows: ImportDiscoveryRow[] = [];
  const allByGroup = new Map<string, ImportDiscoveryRow[]>();

  for (const row of rows) {
    if (row.group_id && row.part !== null) {
      const bucket = allByGroup.get(row.group_id) ?? [];
      bucket.push(row);
      allByGroup.set(row.group_id, bucket);
    }
    if (row.dismissed) {
      dismissed.push(row);
    } else {
      activeRows.push(row);
    }
  }

  const emittedGroups = new Set<string>();
  const active: GroupedActiveItem[] = [];

  for (const row of activeRows) {
    if (row.part !== null && row.group_id) {
      if (emittedGroups.has(row.group_id)) continue;
      emittedGroups.add(row.group_id);
      const activeGroupRows = activeRows
        .filter((r) => r.group_id === row.group_id && r.part !== null)
        .sort((a, b) => (a.part ?? 0) - (b.part ?? 0));
      const allGroupRows = allByGroup.get(row.group_id) ?? activeGroupRows;
      const allPresent = new Set<number>();
      let maxPart = 0;
      let anyGap = false;
      for (const r of allGroupRows) {
        if (r.part !== null) {
          allPresent.add(r.part);
          if (r.part > maxPart) maxPart = r.part;
        }
        if (r.gap) anyGap = true;
      }
      const cappedMax = Math.min(maxPart, MAX_SPLIT_PART_NUMBER);
      const missingParts: number[] = [];
      for (let p = 1; p <= cappedMax; p += 1) {
        if (!allPresent.has(p)) missingParts.push(p);
      }
      const presentParts = activeGroupRows
        .map((r) => r.part!)
        .filter((p, idx, arr) => arr.indexOf(p) === idx);
      active.push({
        kind: "split",
        key: `group:${row.group_id}`,
        rows: activeGroupRows,
        presentParts,
        missingParts,
        hasGap: anyGap && missingParts.length > 0,
      });
    } else if (row.part !== null) {
      // Split row without group_id renders in its own 1-row split container (never merged across series).
      const missingParts: number[] = [];
      for (let p = 1; p < row.part; p += 1) {
        missingParts.push(p);
      }
      active.push({
        kind: "split",
        key: `row:${row.id}`,
        rows: [row],
        presentParts: [row.part],
        missingParts,
        hasGap: row.gap && missingParts.length > 0,
      });
    } else {
      active.push({ kind: "single", row });
    }
  }

  return { active, dismissed };
}

export function rowKindLabel(kind: DiscoveryRowKind): string {
  switch (kind) {
    case "keep":
      return t("windows.import.discovery.kindkeep");
    case "blogger":
      return t("windows.import.discovery.kindblogger");
    case "keep_blogger":
      return t("windows.import.discovery.kindkeepblogger");
    case "gemini":
      return t("windows.import.discovery.kindgemini");
    case "health":
      return t("windows.import.discovery.kindhealth");
    case "journal":
    case "journal_folder":
      return t("windows.import.discovery.kindjournal");
    case "enex":
      return t("windows.import.discovery.kindenex");
    case "chat":
      return t("windows.import.discovery.kindchat");
    case "takeout_photos":
      return t("windows.ui.takeoutphotos.discovery.kindphotos");
  }
}

export function rowKindLabelForRow(row: ImportDiscoveryRow): string {
  if (row.kind !== "takeout_photos") return rowKindLabel(row.kind);
  if (row.mixed) {
    return row.group_id !== null || row.part !== null
      ? t("windows.ui.takeoutphotos.discovery.kindphotosmixedexport")
      : t("windows.ui.takeoutphotos.discovery.kindphotosmixedzip");
  }
  return t("windows.ui.takeoutphotos.discovery.kindphotos");
}

export function rowGuaranteeText(row: ImportDiscoveryRow): string | null {
  if (row.kind !== "takeout_photos") return null;
  if (effectivePhotosNotesKind(row) !== null) return null;
  return t("windows.ui.takeoutphotos.discovery.guarantee");
}

export function rowReasonText(row: ImportDiscoveryRow): string {
  if (row.kind === "takeout_photos") {
    const dualNotes = effectivePhotosNotesKind(row);
    if (dualNotes === "keep") return t("windows.import.discovery.reasonphotoskeep");
    if (dualNotes === "blogger") return t("windows.import.discovery.reasonphotosblogger");
    if (dualNotes === "keep_blogger") return t("windows.import.discovery.reasonphotoskeepblogger");
    return t("windows.ui.takeoutphotos.discovery.reasonphotos");
  }
  if (row.mixed) {
    switch (row.kind) {
      case "keep":
        return t("windows.import.discovery.reasonmixedkeep");
      case "blogger":
        return t("windows.import.discovery.reasonmixedblogger");
      case "keep_blogger":
        return t("windows.import.discovery.reasonmixedkeepblogger");
      case "gemini":
        return t("windows.import.discovery.reasonmixedgemini");
      default:
        break;
    }
  }
  switch (row.kind) {
    case "keep":
      return t("windows.import.discovery.reasonkeep");
    case "blogger":
      return t("windows.import.discovery.reasonblogger");
    case "keep_blogger":
      return t("windows.import.discovery.reasonkeepblogger");
    case "gemini":
      return t("windows.import.discovery.reasongemini");
    case "health":
      return t("windows.import.discovery.reasonhealth");
    case "journal":
      return t("windows.import.discovery.reasonjournalzip");
    case "journal_folder":
      return t("windows.import.discovery.reasonjournalfolder");
    case "enex":
      return t("windows.import.discovery.reasonenex");
    case "chat":
      return t("windows.import.discovery.reasonchat");
  }
}

export function rowMixedCaveatText(row: ImportDiscoveryRow): string | null {
  if (row.oversize) return null;
  const photosNotes = effectivePhotosNotesKind(row);
  if (row.kind === "takeout_photos") {
    if (photosNotes === "keep") return t("windows.import.discovery.mixedcaveatphotosdualkeep");
    if (photosNotes === "blogger") return t("windows.import.discovery.mixedcaveatphotosdualblogger");
    if (photosNotes === "keep_blogger") {
      return t("windows.import.discovery.mixedcaveatphotosdualkeepblogger");
    }
    return row.mixed ? t("windows.ui.takeoutphotos.discovery.mixedcaveat") : null;
  }
  if (photosNotes !== null) {
    if (!row.can_choose) return null;
    if (photosNotes === "keep") return t("windows.import.discovery.mixedcaveatphotosnoteskeep");
    if (photosNotes === "blogger") {
      return t("windows.import.discovery.mixedcaveatphotosnotesblogger");
    }
    return t("windows.import.discovery.mixedcaveatphotosnoteskeepblogger");
  }
  if (row.includes_photos === true) return null;
  if (!row.mixed) return null;
  switch (row.kind) {
    case "gemini":
      return t("windows.import.discovery.mixedcaveatgemini");
    case "keep":
    case "blogger":
    case "keep_blogger":
      return t("windows.import.discovery.mixedcaveattakeout");
    default:
      return null;
  }
}

export function confirmationBodyKey(row: ImportDiscoveryRow, hasSize: boolean): string {
  const photosNotes = effectivePhotosNotesKind(row);
  if (photosNotes === "keep") {
    return hasSize
      ? "windows.import.discovery.confirmwithphotoskeepsized"
      : "windows.import.discovery.confirmwithphotoskeepunsized";
  }
  if (photosNotes === "blogger") {
    return hasSize
      ? "windows.import.discovery.confirmwithphotosbloggersized"
      : "windows.import.discovery.confirmwithphotosbloggerunsized";
  }
  if (photosNotes === "keep_blogger") {
    return hasSize
      ? "windows.import.discovery.confirmwithphotoskeepbloggersized"
      : "windows.import.discovery.confirmwithphotoskeepbloggerunsized";
  }
  if (row.kind === "health") {
    return hasSize
      ? "windows.import.discovery.confirmhealthsized"
      : "windows.import.discovery.confirmhealthunsized";
  }
  if (row.mixed) {
    switch (row.kind) {
      case "keep":
        return hasSize
          ? "windows.import.discovery.confirmmixedkeepsized"
          : "windows.import.discovery.confirmmixedkeepunsized";
      case "blogger":
        return hasSize
          ? "windows.import.discovery.confirmmixedbloggersized"
          : "windows.import.discovery.confirmmixedbloggerunsized";
      case "keep_blogger":
        return hasSize
          ? "windows.import.discovery.confirmmixedkeepbloggersized"
          : "windows.import.discovery.confirmmixedkeepbloggerunsized";
      case "gemini":
        return hasSize
          ? "windows.import.discovery.confirmmixedgeminisized"
          : "windows.import.discovery.confirmmixedgeminiunsized";
      default:
        return hasSize
          ? "windows.import.discovery.confirmregularautoremovesized"
          : "windows.import.discovery.confirmregularautoremoveunsized";
    }
  }
  if (row.kind === "enex" || row.kind === "chat" || row.kind === "gemini") {
    return hasSize
      ? "windows.import.discovery.confirmregularkeepablesized"
      : "windows.import.discovery.confirmregularkeepableunsized";
  }
  return hasSize
    ? "windows.import.discovery.confirmregularautoremovesized"
    : "windows.import.discovery.confirmregularautoremoveunsized";
}

export function confirmationBodyText(row: ImportDiscoveryRow): string {
  const hasSize = row.size !== null;
  const key = confirmationBodyKey(row, hasSize);
  return hasSize ? t(key, { size: formatBinarySize(row.size!) }) : t(key);
}

export function confirmationPrimaryButtonText(row: ImportDiscoveryRow): string {
  if (effectivePhotosNotesKind(row) !== null) {
    return t("windows.import.discovery.confirmbtnsendentire");
  }
  if (row.mixed) return t("windows.import.discovery.confirmbtnentire");
  return t("windows.import.discovery.confirmbtnfile");
}

export function issueMessageKey(issue: DiscoveryIssue): string {
  switch (issue) {
    case "changed":
      return "windows.import.discovery.issuechanged";
    case "gone":
      return "windows.import.discovery.issuegone";
    case "unavailable":
      return "windows.import.discovery.issueunavailable";
    case "access":
      return "windows.import.discovery.issueaccess";
    case "failed":
      return "windows.import.discovery.issuefailed";
  }
}

export function issueMessageText(issue: DiscoveryIssue, folderName: string): string {
  const key = issueMessageKey(issue);
  if (issue === "gone") {
    return t(key, { folder: folderName });
  }
  return t(key);
}

export function markMatchesDestination(localMark: LocalJournalMark | null, destination: string): boolean {
  if (!localMark || !localMark.chips || localMark.chips.length === 0) return false;
  const normalize = (value: string) =>
    value
      .trim()
      .toLowerCase()
      .replace(/\s*\u00B7\s*/gu, "\u00B7")
      .replace(/\s+/gu, " ");
  return normalize(localMark.words) === normalize(destination);
}

interface DiscoveryUiLocalState {
  openDisclosures: Set<string>;
  switchConfirmCheckId: string | null;
  optInDismissedCheckId: string | null;
  lastFingerprint: string | null;
  lastAnnounced: string | null;
}

const discoverySectionState = new WeakMap<HTMLElement, DiscoveryUiLocalState>();

function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  className?: string,
  text?: string,
): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}

function makeButton(
  label: string,
  className: string,
  focusKey: string,
  actionTag: string,
  disabled: boolean,
  onClick: () => void,
  ariaLabel?: string,
): HTMLButtonElement {
  const btn = el("button", className, label);
  btn.type = "button";
  btn.dataset.discoveryFocusKey = focusKey;
  btn.dataset.discoveryAction = actionTag;
  btn.disabled = disabled;
  if (ariaLabel) btn.setAttribute("aria-label", ariaLabel);
  btn.onclick = onClick;
  return btn;
}

function makeDisclosure(
  uiState: DiscoveryUiLocalState,
  disclosureKey: string,
  summaryText: string,
  bodyNodes: readonly HTMLElement[],
  extraClass = "",
): HTMLDetailsElement {
  const details = el("details", `desk-discovery-fold${extraClass ? ` ${extraClass}` : ""}`);
  details.dataset.discoveryDisclosure = disclosureKey;
  details.open = uiState.openDisclosures.has(disclosureKey);
  const summary = el("summary", "desk-discovery-fold-summary", summaryText);
  summary.dataset.discoveryFocusKey = `disclosure:${disclosureKey}`;
  const body = el("div", "desk-discovery-fold-body");
  body.append(...bodyNodes);
  details.append(summary, body);
  details.addEventListener("toggle", () => {
    if (details.open) uiState.openDisclosures.add(disclosureKey);
    else uiState.openDisclosures.delete(disclosureKey);
  });
  return details;
}

export function createDiscoverySection(): HTMLElement {
  const section = el("section", "desk-import-card desk-import-card-discovery");
  section.dataset.discoverySection = "find-exports";
  discoverySectionState.set(section, {
    openDisclosures: new Set<string>(),
    switchConfirmCheckId: null,
    optInDismissedCheckId: null,
    lastFingerprint: null,
    lastAnnounced: null,
  });
  return section;
}

function computeRenderFingerprint(
  ctx: DiscoveryRenderContext,
  uiState: DiscoveryUiLocalState,
): string {
  // Exclude rapidly changing fields that don't affect structure (e.g. seconds inside the same minute bucket).
  const minuteBucket = Math.floor(ctx.nowSecs / 60);
  return JSON.stringify({
    state: ctx.state,
    pairingStatus: ctx.pairingStatus,
    markWords: ctx.localMark?.words ?? null,
    markChips: ctx.localMark?.chips ?? null,
    busy: ctx.busy,
    transportError: ctx.transportError,
    cancelledNotice: ctx.cancelledNotice,
    stoppedFolder: ctx.stoppedFolder,
    switchConfirmCheckId: uiState.switchConfirmCheckId,
    optInDismissedCheckId: uiState.optInDismissedCheckId,
    minuteBucket,
  });
}

function renderCheckSkippedBlock(
  check: ImportDiscoveryCheck,
  folder: string,
  uiState: DiscoveryUiLocalState,
): HTMLElement | null {
  const skipped = skippedSummaryKind(check);
  if (!skipped) return null;
  const wrap = el("div", "desk-discovery-partial");
  wrap.dataset.discoveryPartial = check.id;
  const summaryText =
    skipped.kind === "limit"
      ? t("windows.import.discovery.skippedlimit", { folder })
      : t("windows.import.discovery.skippedcounted", {
          count: skipped.count,
          folder,
        });
  wrap.append(el("p", "desk-discovery-partial-note", summaryText));
  const detailP = el("p", "desk-discovery-fold-copy", t("windows.import.discovery.skippedbody"));
  wrap.append(
    makeDisclosure(
      uiState,
      `skipped:${check.id}`,
      t("windows.import.discovery.skippedtoggle"),
      [detailP],
    ),
  );
  return wrap;
}

function renderCandidateRow(
  row: ImportDiscoveryRow,
  folder: string,
  confirmation: ImportDiscoveryConfirmation | null,
  ctx: DiscoveryRenderContext,
  callbacks: DiscoveryCallbacks,
): HTMLLIElement {
  const li = el("li", "desk-discovery-row");
  li.dataset.discoveryRowId = row.id;
  const mode = rowActionMode(row);
  const isConfirming = canRenderWholeFileConfirmation(row, confirmation);
  if (isConfirming) li.dataset.discoveryConfirming = "true";
  if (row.oversize) li.dataset.discoveryOversize = "true";

  const head = el("div", "desk-discovery-row-head");
  const titleWrap = el("div", "desk-discovery-row-titles");
  const kindLabel = rowKindLabelForRow(row);
  if (kindLabel) {
    titleWrap.append(el("span", "desk-discovery-kind", kindLabel));
  }
  titleWrap.append(el("strong", "desk-import-name desk-discovery-filename", row.name));
  head.append(titleWrap);

  if (row.oversize) {
    const chip = el("span", "desk-discovery-chip desk-discovery-chip-oversize", t("windows.import.discovery.oversizechip"));
    head.append(chip);
  }
  li.append(head);

  const dateText = row.modified !== null ? formatDiscoveryDate(row.modified) : "";
  const metaParts: string[] = [];
  if (row.size !== null && dateText) {
    metaParts.push(
      t("windows.import.discovery.metasized", {
        folder,
        size: formatBinarySize(row.size),
        date: dateText,
      }),
    );
  } else if (dateText) {
    metaParts.push(
      t("windows.import.discovery.metaunsized", {
        folder,
        date: dateText,
      }),
    );
  } else if (row.size !== null) {
    metaParts.push(`${folder} · ${formatBinarySize(row.size)}`);
  } else {
    metaParts.push(folder);
  }
  li.append(el("p", "desk-discovery-meta", metaParts[0]));

  if (row.oversize) {
    const limitText = formatBinarySize(row.size_limit ?? DEFAULT_TRANSFER_LIMIT_BYTES);
    const detailText =
      row.size !== null
        ? t("windows.import.discovery.oversizedetailsized", {
            size: formatBinarySize(row.size),
            limit: limitText,
          })
        : t("windows.import.discovery.oversizedetailunsized", {
            limit: limitText,
          });
    li.append(el("p", "desk-discovery-reason", detailText));
  } else {
    const reasonText = rowReasonText(row);
    if (reasonText) {
      li.append(el("p", "desk-discovery-reason", reasonText));
    }
    const guarantee = rowGuaranteeText(row);
    if (guarantee) {
      li.append(el("p", "desk-discovery-reason", guarantee));
    }
    const caveat = rowMixedCaveatText(row);
    if (caveat && !isConfirming) {
      li.append(el("p", "desk-discovery-caveat", caveat));
    }
  }

  if (isConfirming && confirmation) {
    const confirmBox = el("div", "desk-discovery-confirm");
    confirmBox.dataset.discoveryConfirmId = confirmation.id;
    const destRow = el("div", "desk-discovery-dest");
    destRow.append(el("span", "desk-discovery-dest-label", t("windows.import.discovery.confirmdestination")));
    const destVal = el("span", "desk-discovery-dest-value");
    const markOk = markMatchesDestination(ctx.localMark, confirmation.destination);
    if (markOk && ctx.localMark?.chips) {
      for (const chip of ctx.localMark.chips) {
        const markEl = el("span", "desk-mark-chip");
        markEl.setAttribute("aria-hidden", "true");
        if (chip.rotated) markEl.dataset.rotated = "true";
        markEl.style.borderColor = chip.hex;
        markEl.style.background = `${chip.hex}1f`;
        destVal.append(markEl);
      }
    }
    destVal.append(el("span", "desk-discovery-dest-words", confirmation.destination));
    destRow.append(destVal);
    confirmBox.append(destRow);

    confirmBox.append(el("p", "desk-discovery-confirm-body", confirmationBodyText(row)));

    const confirmActions = el("div", "desk-actions");
    confirmActions.append(
      makeButton(
        confirmationPrimaryButtonText(row),
        "desk-connect desk-import-primary",
        `confirm:${confirmation.id}`,
        "confirm",
        ctx.busy || !markOk,
        () => callbacks.onAction("confirm", confirmation.id),
      ),
      makeButton(
        t("windows.import.discovery.confirmbtnleave"),
        "desk-action",
        `leave:${row.id}`,
        "leave",
        ctx.busy,
        () => callbacks.onAction("leave"),
      ),
    );
    confirmBox.append(confirmActions);
    li.append(confirmBox);
  } else {
    const actions = el("div", "desk-actions desk-discovery-row-actions");
    if (mode.kind === "takeout_photos_in_place") {
      if (rowCanChoose(row)) {
        actions.append(
          makeButton(
            t("windows.ui.takeoutphotos.discovery.action.scanphotos"),
            "desk-connect desk-import-primary",
            `photos:${row.id}`,
            "prepare_photos",
            ctx.busy,
            () => {
              if (callbacks.onStartTakeoutPhotos) {
                callbacks.onStartTakeoutPhotos(mode.candidate_id);
              } else {
                callbacks.onAction("prepare_photos", mode.candidate_id);
              }
            },
            t("windows.ui.takeoutphotos.discovery.a11y.scanphotos", { name: row.name }),
          ),
        );
        const dualNotes = effectivePhotosNotesKind(row);
        if (dualNotes !== null) {
          const keys = explicitNotesActionKeys(dualNotes);
          actions.append(
            makeButton(
              t(keys.label),
              "desk-action",
              `choose:${row.id}`,
              "choose",
              ctx.busy,
              () => callbacks.onAction("choose", row.id),
              t(keys.a11y, { name: row.name }),
            ),
          );
        }
      }
    } else if (rowCanChoose(row)) {
      const photosNotes = effectivePhotosNotesKind(row);
      const keys = photosNotes !== null ? explicitNotesActionKeys(photosNotes) : null;
      actions.append(
        makeButton(
          t(keys ? keys.label : "windows.import.discovery.actionimport"),
          "desk-connect desk-import-primary",
          `choose:${row.id}`,
          "choose",
          ctx.busy,
          () => callbacks.onAction("choose", row.id),
          t(keys ? keys.a11y : "windows.import.discovery.a11yimport", { name: row.name }),
        ),
      );
    }
    actions.append(
      makeButton(
        t("windows.import.discovery.actionreveal"),
        "desk-action",
        `reveal:${row.id}`,
        "reveal",
        ctx.busy,
        () => callbacks.onAction("reveal", row.id),
        t("windows.import.discovery.a11yreveal", { name: row.name }),
      ),
      makeButton(
        t("windows.import.discovery.actiondismiss"),
        "desk-action",
        `dismiss:${row.id}`,
        "dismiss",
        ctx.busy,
        () => callbacks.onAction("dismiss", row.id),
        t("windows.import.discovery.a11ydismiss", { name: row.name }),
      ),
    );
    li.append(actions);
  }

  return li;
}

function renderCheckBody(
  check: ImportDiscoveryCheck,
  isRepeat: boolean,
  hasRepeatSibling: boolean,
  repeatFolderName: string | null,
  ctx: DiscoveryRenderContext,
  uiState: DiscoveryUiLocalState,
  callbacks: DiscoveryCallbacks,
  triggerRerender: () => void,
): HTMLElement {
  const folder = folderDisplayName(check.location) || check.location;
  const container = el(
    "div",
    isRepeat
      ? "desk-discovery-block desk-discovery-block-repeat"
      : hasRepeatSibling
        ? "desk-discovery-block desk-discovery-block-other"
        : "desk-discovery-block desk-discovery-block-onetime",
  );
  container.dataset.discoveryCheckId = check.id;
  container.dataset.discoveryCheckKind = isRepeat ? "repeat" : "one_time";

  // Header & top controls
  if (check.phase === "checking") {
    const head = el("div", "desk-discovery-head");
    const statusWrap = el("div", "desk-discovery-head-text");
    statusWrap.append(
      el("p", "desk-discovery-status", t("windows.import.discovery.checkingfolder", { folder })),
      el("p", "desk-discovery-sub", t("windows.import.discovery.checkingdetail")),
    );
    const actions = el("div", "desk-actions");
    actions.append(
      makeButton(
        t("windows.import.discovery.actioncancel"),
        "desk-action",
        `cancel:${check.id}`,
        "cancel",
        false,
        () => callbacks.onAction("cancel", check.id),
      ),
    );
    head.append(statusWrap, actions);
    container.append(head);
    return container;
  }

  // Paused repeat check OR unavailable/paused one-time check
  if (check.phase === "paused" || check.phase === "unavailable") {
    const isCloud = check.reasons.includes("cloud");
    if (isRepeat) {
      const headline = isCloud
        ? t("windows.import.discovery.pausedcloudheadline", { folder })
        : t("windows.import.discovery.pausedaccessheadline", { folder });
      const body = isCloud
        ? t("windows.import.discovery.pausedcloudbody", { folder })
        : t("windows.import.discovery.pausedaccessbody");
      container.append(
        el("p", "desk-discovery-status desk-discovery-status-attention", headline),
        el("p", "desk-discovery-copy", body),
      );
      const actions = el("div", "desk-actions");
      if (isCloud) {
        actions.append(
          makeButton(
            t("windows.import.discovery.actionchooselocal"),
            "desk-connect",
            `choose-local:${check.id}`,
            "check_folder",
            ctx.busy,
            () => callbacks.onAction("check_folder"),
          ),
        );
      } else {
        actions.append(
          makeButton(
            t("windows.import.discovery.actionchooseanother"),
            "desk-connect",
            `choose-another:${check.id}`,
            "check_folder",
            ctx.busy,
            () => callbacks.onAction("check_folder"),
          ),
          makeButton(
            t("windows.import.discovery.actiontryagain"),
            "desk-action",
            `retry-repeat:${check.id}`,
            "check_now",
            ctx.busy,
            () => callbacks.onAction("check_now"),
          ),
        );
      }
      actions.append(
        makeButton(
          t("windows.import.discovery.actionturnoff"),
          "desk-action",
          `stop:${check.id}`,
          "stop",
          ctx.busy,
          () => callbacks.onAction("stop", check.id),
        ),
      );
      container.append(actions);
      return container;
    }

    // One-time refusal (never "checking paused", never "turn off")
    if (isCloud) {
      container.append(
        el("p", "desk-discovery-status", t("windows.import.discovery.onetimecloudheadline", { folder })),
        el("p", "desk-discovery-copy", t("windows.import.discovery.onetimecloudbody")),
      );
      const actions = el("div", "desk-actions");
      actions.append(
        makeButton(
          t("windows.import.discovery.actionchooselocal"),
          "desk-connect",
          `choose-local:${check.id}`,
          "check_folder",
          ctx.busy,
          () => callbacks.onAction("check_folder"),
        ),
        makeButton(
          t("windows.import.discovery.actionclose"),
          "desk-action",
          `close:${check.id}`,
          "close",
          ctx.busy,
          () => callbacks.onAction("close", check.id),
        ),
      );
      container.append(actions);
      return container;
    }

    container.append(
      el("p", "desk-discovery-copy", t("windows.import.discovery.onetimeaccess", { folder })),
    );
    const actions = el("div", "desk-actions");
    actions.append(
      makeButton(
        t("windows.import.discovery.actionchooseanother"),
        "desk-connect",
        `choose-another:${check.id}`,
        "check_folder",
        ctx.busy,
        () => callbacks.onAction("check_folder"),
      ),
      makeButton(
        t("windows.import.discovery.actiontryagain"),
        "desk-action",
        `retry:${check.id}`,
        "retry",
        ctx.busy,
        () => callbacks.onAction("retry", check.id),
      ),
      makeButton(
        t("windows.import.discovery.actionclose"),
        "desk-action",
        `close:${check.id}`,
        "close",
        ctx.busy,
        () => callbacks.onAction("close", check.id),
      ),
    );
    container.append(actions);
    return container;
  }

  // Complete or partial header
  const when = check.last_success !== null ? relativeTaken(check.last_success, ctx.nowSecs) : t("windows.desktop.shared.app.justnow");
  const head = el("div", "desk-discovery-head");
  const headText = el("div", "desk-discovery-head-text");
  if (isRepeat) {
    headText.append(
      el("p", "desk-discovery-status", t("windows.import.discovery.repeatactiveidle", { folder })),
      el(
        "p",
        "desk-discovery-sub",
        check.phase === "partial"
          ? t("windows.import.discovery.repeatmetapartial", { when })
          : t("windows.import.discovery.repeatmeta", { when }),
      ),
    );
    const actions = el("div", "desk-actions");
    actions.append(
      makeButton(
        t("windows.import.discovery.actionchecknow"),
        "desk-action",
        `check-now:${check.id}`,
        "check_now",
        ctx.busy,
        () => callbacks.onAction("check_now"),
      ),
      makeButton(
        t("windows.import.discovery.actioncheckanother"),
        "desk-action",
        `check-another:${check.id}`,
        "check_folder",
        ctx.busy,
        () => callbacks.onAction("check_folder"),
      ),
      makeButton(
        t("windows.import.discovery.actionturnoff"),
        "desk-action",
        `stop:${check.id}`,
        "stop",
        ctx.busy,
        () => callbacks.onAction("stop", check.id),
      ),
    );
    head.append(headText, actions);
  } else if (hasRepeatSibling && repeatFolderName) {
    headText.append(
      el("p", "desk-discovery-status", t("windows.import.discovery.otherheader", { folder })),
      el("p", "desk-discovery-sub", t("windows.import.discovery.othersubnote", { repeatfolder: repeatFolderName })),
    );
    const actions = el("div", "desk-actions");
    if (check.can_repeat && uiState.switchConfirmCheckId !== check.id) {
      actions.append(
        makeButton(
          t("windows.import.discovery.actionswitchrepeat", { folder }),
          "desk-action",
          `switch-open:${check.id}`,
          "switch_open",
          ctx.busy,
          () => {
            uiState.switchConfirmCheckId = check.id;
            triggerRerender();
          },
        ),
      );
    }
    actions.append(
      makeButton(
        t("windows.import.discovery.actionclose"),
        "desk-action",
        `close:${check.id}`,
        "close",
        ctx.busy,
        () => callbacks.onAction("close", check.id),
      ),
    );
    head.append(headText, actions);
  } else {
    headText.append(
      el("p", "desk-discovery-status", t("windows.import.discovery.checkedheader", { folder, when })),
    );
    const actions = el("div", "desk-actions");
    actions.append(
      makeButton(
        t("windows.import.discovery.actionchooseanother"),
        "desk-action",
        `choose-another:${check.id}`,
        "check_folder",
        ctx.busy,
        () => callbacks.onAction("check_folder"),
      ),
      makeButton(
        t("windows.import.discovery.actionclose"),
        "desk-action",
        `close:${check.id}`,
        "close",
        ctx.busy,
        () => callbacks.onAction("close", check.id),
      ),
    );
    head.append(headText, actions);
  }
  container.append(head);

  // Inline confirmation for switching repeat checks from A to B
  if (!isRepeat && hasRepeatSibling && repeatFolderName && check.can_repeat && uiState.switchConfirmCheckId === check.id) {
    const switchBox = el("div", "desk-discovery-confirm desk-discovery-switch-confirm");
    switchBox.dataset.discoverySwitchConfirm = check.id;
    switchBox.append(
      el("p", "desk-discovery-status", t("windows.import.discovery.switchheading", { newfolder: folder })),
      el("p", "desk-discovery-confirm-body", t("windows.import.discovery.switchbody", { oldfolder: repeatFolderName })),
    );
    const switchActions = el("div", "desk-actions");
    switchActions.append(
      makeButton(
        t("windows.import.discovery.switchconfirm"),
        "desk-connect desk-import-primary",
        `switch-confirm:${check.id}`,
        "enable_repeat",
        ctx.busy,
        () => {
          uiState.switchConfirmCheckId = null;
          callbacks.onAction("enable_repeat", check.id);
        },
      ),
      makeButton(
        t("windows.import.discovery.switchkeep", { oldfolder: repeatFolderName }),
        "desk-action",
        `switch-keep:${check.id}`,
        "switch_keep",
        ctx.busy,
        () => {
          uiState.switchConfirmCheckId = null;
          triggerRerender();
        },
      ),
    );
    switchBox.append(switchActions);
    container.append(switchBox);
  }

  // Syncing-folder overlap note
  if (check.overlaps_folders) {
    container.append(
      el(
        "p",
        "desk-discovery-overlap",
        isRepeat
          ? t("windows.import.discovery.overlaprepeat", { folder })
          : t("windows.import.discovery.overlaponetime", { folder }),
      ),
    );
  }

  // Rows vs empty / partial-empty / all-dismissed
  const { active, dismissed } = groupCheckRows(check.rows);
  const emptyKind = checkEmptyKind(check);
  const activeConfirmation = ctx.state?.confirmation ?? null;

  if (emptyKind === "has_rows") {
    const list = el("ul", "desk-import-list desk-discovery-list");
    for (const item of active) {
      if (item.kind === "single") {
        list.append(renderCandidateRow(item.row, folder, activeConfirmation, ctx, callbacks));
      } else {
        const groupLi = el("li", "desk-discovery-split-group");
        groupLi.dataset.discoverySplitGroup = item.key;
        const partCount = item.rows.length;
        groupLi.append(
          el("p", "desk-discovery-split-head", t("windows.import.discovery.splitheading", { count: partCount })),
        );
        if (item.hasGap) {
          const missingText = formatConjunctionList(item.missingParts.map((p) => number(p, { useGrouping: false })));
          groupLi.append(
            el(
              "p",
              "desk-discovery-split-note",
              t("windows.import.discovery.splitgap", { count: item.missingParts.length, missing: missingText }),
            ),
          );
        } else {
          const partsText = formatConjunctionList(item.presentParts.map((p) => number(p, { useGrouping: false })));
          groupLi.append(
            el(
              "p",
              "desk-discovery-split-note",
              t("windows.import.discovery.splitunknown", { count: item.presentParts.length, parts: partsText }),
            ),
          );
        }
        if (item.rows.length > 0 && item.rows.every((r) => r.kind === "takeout_photos")) {
          groupLi.append(
            el(
              "p",
              "desk-discovery-split-note",
              t("windows.ui.takeoutphotos.discovery.reasonphotosgroup", {
                count: partCount,
                display: number(partCount, { useGrouping: false }),
              }),
            ),
          );
        }
        groupLi.append(el("p", "desk-discovery-split-guidance", t("windows.import.discovery.splitguidance")));
        const subList = el("ul", "desk-import-list desk-discovery-split-list");
        for (const r of item.rows) {
          subList.append(renderCandidateRow(r, folder, activeConfirmation, ctx, callbacks));
        }
        groupLi.append(subList);
        list.append(groupLi);
      }
    }
    container.append(list);
  } else if (emptyKind === "all_dismissed") {
    container.append(el("p", "desk-discovery-empty", t("windows.import.discovery.alldismissed")));
  } else if (emptyKind === "empty_partial") {
    container.append(el("p", "desk-discovery-empty", t("windows.import.discovery.emptypartial", { folder })));
    const retryActions = el("div", "desk-actions");
    retryActions.append(
      makeButton(
        t("windows.import.discovery.actioncheckagain"),
        "desk-action",
        `retry-empty:${check.id}`,
        isRepeat ? "check_now" : "retry",
        ctx.busy,
        () => (isRepeat ? callbacks.onAction("check_now") : callbacks.onAction("retry", check.id)),
      ),
    );
    container.append(retryActions);
  } else if (emptyKind === "empty_clean") {
    container.append(el("p", "desk-discovery-empty", t("windows.import.discovery.emptyclean", { folder })));
  }

  // Partial skipped notice + disclosure (always shown on partial checks, whether rows exist or not)
  const skippedBlock = renderCheckSkippedBlock(check, folder, uiState);
  if (skippedBlock) container.append(skippedBlock);

  // Dismissed recovery fold
  if (dismissed.length > 0) {
    const disList = el("ul", "desk-import-list desk-discovery-dismissed-list");
    for (const row of dismissed) {
      const dli = el("li", "desk-discovery-dismissed-row");
      dli.dataset.discoveryDismissedRowId = row.id;
      const dText = el("div", "desk-discovery-dismissed-text");
      dText.append(
        el("span", "desk-discovery-kind", rowKindLabel(row.kind)),
        el("strong", "desk-import-name", row.name),
      );
      const dActions = el("div", "desk-actions");
      dActions.append(
        makeButton(
          t("windows.import.discovery.actionshowagain"),
          "desk-action",
          `recover:${row.id}`,
          "recover",
          ctx.busy,
          () => callbacks.onAction("recover", row.id),
          t("windows.import.discovery.a11yrecover", { name: row.name }),
        ),
        makeButton(
          t("windows.import.discovery.actionreveal"),
          "desk-action",
          `reveal-dismissed:${row.id}`,
          "reveal",
          ctx.busy,
          () => callbacks.onAction("reveal", row.id),
          t("windows.import.discovery.a11yreveal", { name: row.name }),
        ),
      );
      dli.append(dText, dActions);
      disList.append(dli);
    }
    container.append(
      makeDisclosure(
        uiState,
        `dismissed:${check.id}`,
        t("windows.import.discovery.dismissedtoggle", {
          count: number(dismissed.length, { useGrouping: false }),
        }),
        [disList],
        "desk-discovery-dismissed-fold",
      ),
    );
  }

  // Separate repeat opt-in card (one-time check only, when repeat checks are off and check succeeded with can_repeat)
  if (
    !isRepeat &&
    !hasRepeatSibling &&
    check.can_repeat &&
    uiState.optInDismissedCheckId !== check.id
  ) {
    const optIn = el("div", "desk-discovery-optin");
    optIn.dataset.discoveryOptIn = check.id;
    const isEmptyResult = emptyKind === "empty_clean" || emptyKind === "empty_partial";
    optIn.append(
      el("p", "desk-discovery-status", t("windows.import.discovery.repeatoptinheading", { folder })),
      el(
        "p",
        "desk-discovery-copy",
        isEmptyResult
          ? t("windows.import.discovery.repeatoptinempty", { folder })
          : t("windows.import.discovery.repeatoptinmatches", { folder }),
      ),
    );
    const optActions = el("div", "desk-actions");
    optActions.append(
      makeButton(
        t("windows.import.discovery.repeatoptinenable", { folder }),
        "desk-action",
        `enable-repeat:${check.id}`,
        "enable_repeat",
        ctx.busy,
        () => callbacks.onAction("enable_repeat", check.id),
      ),
      makeButton(
        t("windows.import.discovery.repeatoptinnotnow"),
        "desk-action",
        `optin-dismiss:${check.id}`,
        "optin_not_now",
        ctx.busy,
        () => {
          uiState.optInDismissedCheckId = check.id;
          triggerRerender();
        },
      ),
    );
    optIn.append(optActions);
    container.append(optIn);
  }

  return container;
}

export function patchDiscoverySection(
  section: HTMLElement,
  ctx: DiscoveryRenderContext,
  callbacks: DiscoveryCallbacks,
): void {
  let uiState = discoverySectionState.get(section);
  if (!uiState) {
    uiState = {
      openDisclosures: new Set<string>(),
      switchConfirmCheckId: null,
      optInDismissedCheckId: null,
      lastFingerprint: null,
      lastAnnounced: null,
    };
    discoverySectionState.set(section, uiState);
  }

  // Discard view-local caches immediately when checks disappear (e.g. OS lock or close/stop).
  const oneTimeId = ctx.state?.one_time?.id ?? null;
  const repeatId = ctx.state?.repeat_check?.id ?? null;
  const liveCheckIds = new Set<string>();
  if (oneTimeId) liveCheckIds.add(oneTimeId);
  if (repeatId) liveCheckIds.add(repeatId);
  for (const key of Array.from(uiState.openDisclosures)) {
    if (key.startsWith("skipped:") || key.startsWith("dismissed:")) {
      const checkId = key.slice(key.indexOf(":") + 1);
      if (!liveCheckIds.has(checkId)) {
        uiState.openDisclosures.delete(key);
      }
    }
  }
  if (!oneTimeId || !ctx.state?.repeat_check || uiState.switchConfirmCheckId !== oneTimeId) {
    uiState.switchConfirmCheckId = null;
  }
  if (!oneTimeId || uiState.optInDismissedCheckId !== oneTimeId) {
    uiState.optInDismissedCheckId = null;
  }

  const fingerprint = computeRenderFingerprint(ctx, uiState);
  if (uiState.lastFingerprint === fingerprint) {
    return;
  }

  // Capture focus inside section so in-place refresh preserves keyboard focus.
  const activeEl = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  const focusedKey =
    activeEl && section.contains(activeEl) ? activeEl.dataset.discoveryFocusKey ?? null : null;

  uiState.lastFingerprint = fingerprint;

  const triggerRerender = () => {
    patchDiscoverySection(section, ctx, callbacks);
  };

  const children: HTMLElement[] = [];
  const heading = el("h2", "desk-section desk-import-card-heading", t("windows.import.discovery.heading"));
  children.push(heading);

  // Transient banners (cancelled, stopped, issue, transport error)
  let announceMsg: string | null = null;
  if (ctx.cancelledNotice) {
    const msg = t("windows.import.discovery.cancelled");
    children.push(el("p", "desk-discovery-banner", msg));
    announceMsg = msg;
  }
  if (ctx.stoppedFolder && !ctx.state?.repeat_check) {
    const msg = t("windows.import.discovery.stopped", { folder: ctx.stoppedFolder });
    children.push(el("p", "desk-discovery-banner", msg));
    announceMsg = msg;
  }
  if (ctx.state?.issue) {
    const folderForIssue =
      folderDisplayName(ctx.state.one_time?.location ?? ctx.state.repeat_check?.location ?? ctx.state.default_location ?? "") ||
      t("windows.ui.folder");
    const msg = issueMessageText(ctx.state.issue, folderForIssue);
    const issueEl = el("p", "desk-discovery-banner desk-discovery-banner-issue", msg);
    issueEl.dataset.discoveryIssue = ctx.state.issue;
    children.push(issueEl);
    announceMsg = msg;
  }
  if (ctx.transportError) {
    const errEl = el("p", "desk-discovery-banner desk-discovery-banner-issue", ctx.transportError);
    errEl.dataset.discoveryError = "true";
    children.push(errEl);
    announceMsg = ctx.transportError;
  }

  const state = ctx.state;
  const hasChecks = Boolean(state?.one_time || state?.repeat_check);

  // Pre-check pairing & capability deferral when no checks are active
  if (ctx.pairingStatus === "unpaired") {
    children.push(el("p", "desk-discovery-copy", t("windows.import.discovery.deferunpaired")));
  } else if (ctx.pairingStatus === "mark_unconfirmed") {
    children.push(el("p", "desk-discovery-copy", t("windows.import.discovery.defermark")));
  } else if (!hasChecks && state?.capability_issue === "unsupported") {
    children.push(el("p", "desk-discovery-copy", t("windows.import.discovery.deferunsupported")));
  } else if (!hasChecks && state?.capability_issue === "offline") {
    children.push(el("p", "desk-discovery-copy", t("windows.import.discovery.deferoffline")));
    const actions = el("div", "desk-actions");
    actions.append(
      makeButton(
        t("windows.import.discovery.actiontryagain"),
        "desk-action",
        "cap-retry",
        "retry_capabilities",
        ctx.busy,
        () => callbacks.onRetryCapabilities(),
      ),
    );
    children.push(actions);
  } else if (!hasChecks && (!state || state.locked === true)) {
    children.push(el("p", "desk-discovery-copy", t("windows.ui.notavailablerightnow")));
  } else if (!hasChecks) {
    // Approved 1A idle entry card
    const defaultLoc = state?.default_location ?? null;
    if (defaultLoc) {
      const folder = folderDisplayName(defaultLoc) || defaultLoc;
      children.push(el("p", "desk-discovery-copy", t("windows.import.discovery.scopedefault", { folder })));
      children.push(el("p", "desk-discovery-path", defaultLoc));
      const actions = el("div", "desk-actions");
      actions.append(
        makeButton(
          t("windows.import.discovery.actioncheckdefault", { folder }),
          "desk-connect desk-import-primary",
          "check-downloads",
          "check_downloads",
          ctx.busy,
          () => callbacks.onAction("check_downloads"),
        ),
        makeButton(
          t("windows.import.discovery.actionchooseanother"),
          "desk-action",
          "check-folder",
          "check_folder",
          ctx.busy,
          () => callbacks.onAction("check_folder"),
        ),
      );
      children.push(actions);
    } else if (state?.default_unavailable_reason === "home") {
      children.push(el("p", "desk-discovery-copy", t("windows.import.discovery.xdghome")));
      const actions = el("div", "desk-actions");
      actions.append(
        makeButton(
          t("windows.import.discovery.actionchoosefolder"),
          "desk-connect desk-import-primary",
          "check-folder",
          "check_folder",
          ctx.busy,
          () => callbacks.onAction("check_folder"),
        ),
      );
      children.push(actions);
    } else {
      children.push(el("p", "desk-discovery-copy", t("windows.import.discovery.scopemanual")));
      const actions = el("div", "desk-actions");
      actions.append(
        makeButton(
          t("windows.import.discovery.actionchoosefolder"),
          "desk-connect desk-import-primary",
          "check-folder",
          "check_folder",
          ctx.busy,
          () => callbacks.onAction("check_folder"),
        ),
      );
      children.push(actions);
    }

    const bulletList = el("ul", "desk-discovery-bullets");
    for (const key of [
      "windows.import.discovery.detailsb1",
      "windows.import.discovery.detailsb2",
      "windows.import.discovery.detailsb3",
      "windows.import.discovery.detailsb4",
    ]) {
      bulletList.append(el("li", "desk-discovery-bullet", t(key)));
    }
    children.push(
      makeDisclosure(
        uiState,
        "what-looks-at",
        t("windows.import.discovery.detailstoggle"),
        [bulletList],
      ),
    );
  } else if (state) {
    // Active repeat_check and/or one_time check (always cleanly separated)
    const repeatCheck = state.repeat_check;
    const oneTimeCheck = state.one_time;
    const repeatFolderName = repeatCheck ? folderDisplayName(repeatCheck.location) || repeatCheck.location : null;
    if (repeatCheck) {
      children.push(
        renderCheckBody(repeatCheck, true, false, null, ctx, uiState, callbacks, triggerRerender),
      );
    }
    if (oneTimeCheck) {
      children.push(
        renderCheckBody(
          oneTimeCheck,
          false,
          Boolean(repeatCheck),
          repeatFolderName,
          ctx,
          uiState,
          callbacks,
          triggerRerender,
        ),
      );
    }
  }

  section.replaceChildren(...children);

  if (focusedKey) {
    const escaped =
      typeof CSS !== "undefined" && typeof CSS.escape === "function"
        ? CSS.escape(focusedKey)
        : focusedKey.replace(/\\/g, "\\\\").replace(/"/g, '\\"');
    const nextFocus = section.querySelector<HTMLElement>(`[data-discovery-focus-key="${escaped}"]`);
    if (nextFocus && typeof nextFocus.focus === "function") {
      nextFocus.focus();
    }
  }

  if (announceMsg && announceMsg !== uiState.lastAnnounced) {
    uiState.lastAnnounced = announceMsg;
    callbacks.onAnnounce?.(announceMsg);
  } else if (!announceMsg) {
    uiState.lastAnnounced = null;
  }
}
