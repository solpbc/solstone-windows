// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

// Isolated Google Takeout Photos component for desktop Import on Windows.
// Mounted into the active-run slot above discovery and the idle card slot
// below discovery. Uses pure DOM APIs (zero innerHTML) and resolves all copy
// through catalog keys (`windows.ui.takeoutphotos.*`).

import { t, number as formatNumber } from "../i18n";

export const TAKEOUT_REVIEW_ID_RE = /^[0-9a-f]{64}$/;
export const TAKEOUT_IMPORT_ID_RE = /^\d{8}_\d{6}$/;

export type TakeoutPhotosAvailability =
  | "ready"
  | "feature_disabled"
  | "service_unavailable"
  | "unpaired"
  | "mark_unconfirmed"
  | "journal_offline"
  | "journal_unsupported"
  | "store_unreadable";

export interface JournalMarkChip {
  hex: string;
  rotated: boolean;
}

export interface JournalMarkSummary {
  words: string;
  chips: readonly JournalMarkChip[];
}

export interface TakeoutInputItem {
  id: string;
  display_name: string;
  size_bytes: number | null;
  part_number: number | null;
  is_tgz: boolean;
}

export type TakeoutPreparingIssue =
  | { kind: "missing_parts"; missing_numbers: number[] }
  | { kind: "mixed_series" }
  | { kind: "cloud_placeholder"; count: number }
  | { kind: "unreadable_input" }
  | { kind: "not_photos_export"; suggested_ordinary_kind: string | null }
  | { kind: "unsupported_location" }
  | { kind: "picker_limit" };

export type TakeoutPhotosPhase =
  | { kind: "idle" }
  | {
      kind: "preparing";
      source: "manual" | "discovery" | "drop";
      input_kind: "archives" | "folder";
      items: TakeoutInputItem[];
      total_bytes: number | null;
      has_tgz: boolean;
      unknown_total_parts: boolean;
      blocking_issue: TakeoutPreparingIssue | null;
      can_start_scan: boolean;
    }
  | {
      kind: "scanning";
      stage: "reading_local" | "selecting_in_journal";
      input_kind: "archives" | "folder";
      has_tgz: boolean;
      parts_done: number;
      parts_total: number;
      items_checked: number;
      photos_found: number;
      unsupported_format_skipped: number;
      unreadable_skipped: number;
      fraction: number | null;
      can_cancel: boolean;
    }
  | {
      kind: "ready_to_review";
      review_id: string | null;
      input_kind: "archives" | "folder";
      has_tgz: boolean;
      can_cancel: boolean;
      resuming: boolean;
    }
  | {
      kind: "transferring";
      run_id: string | null;
      import_id: string | null;
      has_tgz: boolean;
      chosen_total: number;
      received_count: number;
      matched_on_receipt: number;
      suppressed_at_receipt: number;
      left_out_at_receipt: number;
      pending_to_deliver: number | null;
      skipped_unsupported_format: number;
      skipped_unreadable: number;
      can_cancel: boolean;
    }
  | {
      kind: "interrupted";
      run_id: string | null;
      import_id: string | null;
      input_kind: "archives" | "folder" | null;
      stage_before_interrupt: "scanning" | "transferring";
      reason: "journal_offline" | "app_restarted" | "source_missing" | "source_changed" | "journal_error";
      error_message: string | null;
      chosen_total: number | null;
      received_count: number | null;
      matched_on_receipt: number | null;
      suppressed_at_receipt: number | null;
      left_out_at_receipt: number | null;
      remaining_count: number | null;
      auto_resumes_when_online: boolean;
      can_resume_in_place: boolean;
      can_relocate: boolean;
    }
  | {
      kind: "cancelled";
      stage_before_cancel: "scanning" | "selection" | "transferring";
      received_count: number;
      matched_on_receipt: number;
      suppressed_at_receipt: number;
      left_out_at_receipt: number;
      import_id: string | null;
    }
  | {
      kind: "completed";
      import_id: string | null;
      scanned_total: number | null;
      received_count: number;
      matched_on_receipt: number;
      suppressed_at_receipt: number;
      left_out_at_receipt: number;
      locally_collapsed_copies: number;
      skipped_unsupported_format: number;
      skipped_unreadable: number;
      left_out_total: number;
      earliest_date: string | null;
      latest_date: string | null;
    }
  | {
      kind: "failed";
      input_kind: "archives" | "folder" | null;
      has_tgz: boolean;
      reason:
        | "unreadable_archive"
        | "encrypted_archive"
        | "corrupt_archive"
        | "no_photos"
        | "limit"
        | "selection_failed"
        | "journal_unsupported"
        | "insufficient_space"
        | "source_changed"
        | "other";
      error_message: string | null;
      received_count: number | null;
      matched_on_receipt: number | null;
      suppressed_at_receipt: number | null;
      left_out_at_receipt: number | null;
      import_id: string | null;
      can_retry: boolean;
    };

export interface TakeoutPhotosDocument {
  service_available: boolean;
  availability: TakeoutPhotosAvailability;
  destination_mark: JournalMarkSummary | null;
  phase: TakeoutPhotosPhase;
}

export type TakeoutEmptySelectionKind = "no_photos_found" | "no_eligible_photos" | "no_memorable_photos";

export type TakeoutTilePriority = "needs_attention" | "ready_to_review" | "sending" | "scanning" | "paused";

export interface TakeoutPhotosTileSignal {
  priority: TakeoutTilePriority;
  wordKey: string;
  sublineKey: string;
  sublineArgs?: Record<string, string | number>;
}

export type TakeoutPhotosTranslator = (key: string, values?: Record<string, string | number>) => string;

export interface TakeoutPhotosContext {
  pairedConfirmed?: boolean;
  busy?: boolean;
  markLabel?: string;
}

export interface TakeoutPhotosMountOptions {
  onAction: (action: string, id?: string) => Promise<void> | void;
  onOpenImport?: (importId: string) => void;
  announce?: (message: string) => void;
  translate?: TakeoutPhotosTranslator;
  formatCount?: (n: number) => string;
  document?: Document;
}

export interface TakeoutPhotosSlotController {
  activeRunRoot: HTMLElement;
  idleCardRoot: HTMLElement;
  update(raw: unknown, ctx?: TakeoutPhotosContext): void;
  getDocument(): TakeoutPhotosDocument;
}

const VALID_AVAILABILITIES = new Set<TakeoutPhotosAvailability>([
  "ready",
  "feature_disabled",
  "service_unavailable",
  "unpaired",
  "mark_unconfirmed",
  "journal_offline",
  "journal_unsupported",
  "store_unreadable",
]);

const VALID_INTERRUPT_REASONS = new Set([
  "journal_offline",
  "app_restarted",
  "source_missing",
  "source_changed",
  "journal_error",
]);

const VALID_FAILED_REASONS = new Set([
  "unreadable_archive",
  "encrypted_archive",
  "corrupt_archive",
  "no_photos",
  "limit",
  "selection_failed",
  "journal_unsupported",
  "insufficient_space",
  "source_changed",
  "other",
]);

export function isValidTakeoutReviewId(value: unknown): value is string {
  return typeof value === "string" && TAKEOUT_REVIEW_ID_RE.test(value);
}

export function isValidTakeoutImportId(value: unknown): value is string {
  return typeof value === "string" && TAKEOUT_IMPORT_ID_RE.test(value);
}

function nonEmptyString(value: unknown): string | null {
  return typeof value === "string" && value.trim().length > 0 ? value.trim() : null;
}

function nonNegInt(value: unknown): number | null {
  if (typeof value !== "number" || !Number.isFinite(value) || value < 0) return null;
  return Math.floor(value);
}

function parseInputKind(value: unknown): "archives" | "folder" | null {
  if (value === "archives" || value === "folder") return value;
  return null;
}

function parseMark(raw: unknown): JournalMarkSummary | null {
  if (!raw || typeof raw !== "object") return null;
  const r = raw as Record<string, unknown>;
  const words = nonEmptyString(r.words);
  if (!words) return null;
  const chipsRaw = Array.isArray(r.chips) ? r.chips : [];
  const chips: JournalMarkChip[] = [];
  for (const item of chipsRaw) {
    if (item && typeof item === "object") {
      const c = item as Record<string, unknown>;
      const hex = nonEmptyString(c.hex);
      if (hex) chips.push({ hex, rotated: c.rotated === true });
    }
  }
  return { words, chips };
}

function parseItem(raw: unknown): TakeoutInputItem | null {
  if (!raw || typeof raw !== "object") return null;
  const r = raw as Record<string, unknown>;
  const id = nonEmptyString(r.id);
  const display_name = nonEmptyString(r.display_name);
  if (!id || !display_name) return null;
  return {
    id,
    display_name,
    size_bytes: nonNegInt(r.size_bytes),
    part_number: nonNegInt(r.part_number),
    is_tgz: r.is_tgz === true,
  };
}

function parseBlockingIssue(raw: unknown): TakeoutPreparingIssue | null {
  if (!raw || typeof raw !== "object") return null;
  const r = raw as Record<string, unknown>;
  switch (r.kind) {
    case "missing_parts": {
      const nums = Array.isArray(r.missing_numbers)
        ? r.missing_numbers
            .map((n) => nonNegInt(n))
            .filter((n): n is number => n !== null && n > 0)
        : [];
      return { kind: "missing_parts", missing_numbers: nums };
    }
    case "mixed_series":
      return { kind: "mixed_series" };
    case "cloud_placeholder":
      return { kind: "cloud_placeholder", count: Math.max(1, nonNegInt(r.count) ?? 1) };
    case "unreadable_input":
      return { kind: "unreadable_input" };
    case "not_photos_export":
      return { kind: "not_photos_export", suggested_ordinary_kind: nonEmptyString(r.suggested_ordinary_kind) };
    case "unsupported_location":
      return { kind: "unsupported_location" };
    case "picker_limit":
      return { kind: "picker_limit" };
    default:
      return null;
  }
}

function failClosedDocument(): TakeoutPhotosDocument {
  return {
    service_available: false,
    availability: "service_unavailable",
    destination_mark: null,
    phase: { kind: "idle" },
  };
}

function parsePhase(raw: unknown): TakeoutPhotosPhase | null {
  if (!raw || typeof raw !== "object") return null;
  const p = raw as Record<string, unknown>;
  switch (p.kind) {
    case "idle":
      return { kind: "idle" };
    case "preparing": {
      const itemsRaw = Array.isArray(p.items) ? p.items : [];
      const items: TakeoutInputItem[] = [];
      for (const item of itemsRaw) {
        const parsed = parseItem(item);
        if (parsed) items.push(parsed);
      }
      const source = p.source === "discovery" || p.source === "drop" ? p.source : "manual";
      const hasRawBlockingIssue = p.blocking_issue !== null && p.blocking_issue !== undefined;
      const blocking_issue = parseBlockingIssue(p.blocking_issue);
      return {
        kind: "preparing",
        source,
        input_kind: parseInputKind(p.input_kind) ?? "archives",
        items,
        total_bytes: nonNegInt(p.total_bytes),
        has_tgz: p.has_tgz === true,
        unknown_total_parts: p.unknown_total_parts === true,
        blocking_issue,
        can_start_scan: p.can_start_scan === true && !hasRawBlockingIssue && items.length > 0,
      };
    }
    case "scanning":
      return {
        kind: "scanning",
        stage: p.stage === "selecting_in_journal" ? "selecting_in_journal" : "reading_local",
        input_kind: parseInputKind(p.input_kind) ?? "archives",
        has_tgz: p.has_tgz === true,
        parts_done: nonNegInt(p.parts_done) ?? 0,
        parts_total: nonNegInt(p.parts_total) ?? 0,
        items_checked: nonNegInt(p.items_checked) ?? 0,
        photos_found: nonNegInt(p.photos_found) ?? 0,
        unsupported_format_skipped: nonNegInt(p.unsupported_format_skipped) ?? 0,
        unreadable_skipped: nonNegInt(p.unreadable_skipped) ?? 0,
        fraction:
          typeof p.fraction === "number" && Number.isFinite(p.fraction)
            ? Math.min(1, Math.max(0, p.fraction))
            : null,
        can_cancel: p.can_cancel !== false,
      };
    case "ready_to_review": {
      const priorTotal =
        (nonNegInt(p.received_count) ?? 0) +
        (nonNegInt(p.matched_on_receipt) ?? 0) +
        (nonNegInt(p.suppressed_at_receipt) ?? 0) +
        (nonNegInt(p.left_out_at_receipt) ?? 0);
      const resuming =
        typeof p.resuming === "boolean" ? p.resuming : isValidTakeoutImportId(p.import_id) || priorTotal > 0;
      return {
        kind: "ready_to_review",
        review_id: isValidTakeoutReviewId(p.review_id) ? p.review_id : null,
        input_kind: parseInputKind(p.input_kind) ?? "archives",
        has_tgz: p.has_tgz === true,
        can_cancel: p.can_cancel !== false,
        resuming,
      };
    }
    case "transferring":
      return {
        kind: "transferring",
        run_id: nonEmptyString(p.run_id),
        import_id: isValidTakeoutImportId(p.import_id) ? p.import_id : null,
        has_tgz: p.has_tgz === true,
        chosen_total: nonNegInt(p.chosen_total) ?? 0,
        received_count: nonNegInt(p.received_count) ?? 0,
        matched_on_receipt: nonNegInt(p.matched_on_receipt) ?? 0,
        suppressed_at_receipt: nonNegInt(p.suppressed_at_receipt) ?? 0,
        left_out_at_receipt: nonNegInt(p.left_out_at_receipt) ?? 0,
        pending_to_deliver: nonNegInt(p.pending_to_deliver),
        skipped_unsupported_format: nonNegInt(p.skipped_unsupported_format) ?? 0,
        skipped_unreadable: nonNegInt(p.skipped_unreadable) ?? 0,
        can_cancel: p.can_cancel !== false,
      };
    case "interrupted": {
      const reason =
        typeof p.reason === "string" && VALID_INTERRUPT_REASONS.has(p.reason)
          ? (p.reason as Extract<TakeoutPhotosPhase, { kind: "interrupted" }>["reason"])
          : "journal_error";
      return {
        kind: "interrupted",
        run_id: nonEmptyString(p.run_id),
        import_id: isValidTakeoutImportId(p.import_id) ? p.import_id : null,
        input_kind: parseInputKind(p.input_kind),
        stage_before_interrupt: p.stage_before_interrupt === "scanning" ? "scanning" : "transferring",
        reason,
        error_message: nonEmptyString(p.error_message),
        chosen_total: nonNegInt(p.chosen_total),
        received_count: nonNegInt(p.received_count),
        matched_on_receipt: nonNegInt(p.matched_on_receipt),
        suppressed_at_receipt: nonNegInt(p.suppressed_at_receipt),
        left_out_at_receipt: nonNegInt(p.left_out_at_receipt),
        remaining_count: nonNegInt(p.remaining_count),
        auto_resumes_when_online: p.auto_resumes_when_online === true,
        can_resume_in_place: p.can_resume_in_place === true,
        can_relocate: p.can_relocate !== false,
      };
    }
    case "cancelled":
      return {
        kind: "cancelled",
        stage_before_cancel:
          p.stage_before_cancel === "selection" || p.stage_before_cancel === "transferring"
            ? p.stage_before_cancel
            : "scanning",
        received_count: nonNegInt(p.received_count) ?? 0,
        matched_on_receipt: nonNegInt(p.matched_on_receipt) ?? 0,
        suppressed_at_receipt: nonNegInt(p.suppressed_at_receipt) ?? 0,
        left_out_at_receipt: nonNegInt(p.left_out_at_receipt) ?? 0,
        import_id: isValidTakeoutImportId(p.import_id) ? p.import_id : null,
      };
    case "completed":
      return {
        kind: "completed",
        import_id: isValidTakeoutImportId(p.import_id) ? p.import_id : null,
        scanned_total: nonNegInt(p.scanned_total),
        received_count: nonNegInt(p.received_count) ?? 0,
        matched_on_receipt: nonNegInt(p.matched_on_receipt) ?? 0,
        suppressed_at_receipt: nonNegInt(p.suppressed_at_receipt) ?? 0,
        left_out_at_receipt: nonNegInt(p.left_out_at_receipt) ?? 0,
        locally_collapsed_copies: nonNegInt(p.locally_collapsed_copies) ?? 0,
        skipped_unsupported_format: nonNegInt(p.skipped_unsupported_format) ?? 0,
        skipped_unreadable: nonNegInt(p.skipped_unreadable) ?? 0,
        left_out_total: nonNegInt(p.left_out_total) ?? 0,
        earliest_date: nonEmptyString(p.earliest_date),
        latest_date: nonEmptyString(p.latest_date),
      };
    case "failed": {
      const reason =
        typeof p.reason === "string" && VALID_FAILED_REASONS.has(p.reason)
          ? (p.reason as Extract<TakeoutPhotosPhase, { kind: "failed" }>["reason"])
          : "other";
      return {
        kind: "failed",
        input_kind: parseInputKind(p.input_kind),
        has_tgz: p.has_tgz === true,
        reason,
        error_message: nonEmptyString(p.error_message),
        received_count: nonNegInt(p.received_count),
        matched_on_receipt: nonNegInt(p.matched_on_receipt),
        suppressed_at_receipt: nonNegInt(p.suppressed_at_receipt),
        left_out_at_receipt: nonNegInt(p.left_out_at_receipt),
        import_id: isValidTakeoutImportId(p.import_id) ? p.import_id : null,
        can_retry: reason === "limit" ? false : p.can_retry === true,
      };
    }
    default:
      return null;
  }
}

export function parseTakeoutPhotosDocument(raw: unknown): TakeoutPhotosDocument {
  let obj: unknown = raw;
  if (typeof raw === "string") {
    if (!raw.trim()) return failClosedDocument();
    try {
      obj = JSON.parse(raw);
    } catch {
      return failClosedDocument();
    }
  }
  if (!obj || typeof obj !== "object") return failClosedDocument();
  const r = obj as Record<string, unknown>;
  if (typeof r.service_available !== "boolean") return failClosedDocument();
  if (typeof r.availability !== "string" || !VALID_AVAILABILITIES.has(r.availability as TakeoutPhotosAvailability)) {
    return failClosedDocument();
  }
  const phase = parsePhase(r.phase);
  if (!phase) return failClosedDocument();
  return {
    service_available: r.service_available,
    availability: r.availability as TakeoutPhotosAvailability,
    destination_mark: parseMark(r.destination_mark),
    phase,
  };
}

export function canStartTakeoutScan(doc: TakeoutPhotosDocument): boolean {
  if (!doc.service_available || doc.availability !== "ready") return false;
  if (doc.phase.kind !== "preparing") return false;
  return doc.phase.can_start_scan && doc.phase.blocking_issue === null && doc.phase.items.length > 0;
}

export function canOpenTakeoutReview(doc: TakeoutPhotosDocument): boolean {
  if (!doc.service_available || doc.availability !== "ready") return false;
  return doc.phase.kind === "ready_to_review" && isValidTakeoutReviewId(doc.phase.review_id);
}

export function classifyEmptySelection(
  phase: Extract<TakeoutPhotosPhase, { kind: "completed" }>,
): TakeoutEmptySelectionKind {
  const scanned = phase.scanned_total ?? 0;
  if (scanned <= 0) return "no_photos_found";
  if (phase.skipped_unsupported_format + phase.skipped_unreadable >= scanned) {
    return "no_eligible_photos";
  }
  return "no_memorable_photos";
}

export function hasAnyReceipt(counts: {
  received_count?: number | null;
  matched_on_receipt?: number | null;
  suppressed_at_receipt?: number | null;
  left_out_at_receipt?: number | null;
}): boolean {
  return (
    (counts.received_count ?? 0) > 0 ||
    (counts.matched_on_receipt ?? 0) > 0 ||
    (counts.suppressed_at_receipt ?? 0) > 0 ||
    (counts.left_out_at_receipt ?? 0) > 0
  );
}

export function takeoutPhotosTileSignal(
  doc: TakeoutPhotosDocument,
  fmtCount: (n: number) => string = (n) => formatNumber(n),
): TakeoutPhotosTileSignal | null {
  switch (doc.phase.kind) {
    case "failed":
      if (doc.phase.reason === "no_photos" || doc.phase.reason === "journal_unsupported") {
        return null;
      }
      return {
        priority: "needs_attention",
        wordKey: "windows.ui.needsattentionword",
        sublineKey: "windows.ui.takeoutphotos.tile.attention",
      };
    case "interrupted":
      if (
        doc.phase.reason === "source_missing" ||
        doc.phase.reason === "source_changed" ||
        doc.phase.reason === "journal_error"
      ) {
        return {
          priority: "needs_attention",
          wordKey: "windows.ui.needsattentionword",
          sublineKey: "windows.ui.takeoutphotos.tile.attention",
        };
      }
      return {
        priority: "paused",
        wordKey: "windows.ui.pausedword",
        sublineKey: "windows.ui.takeoutphotos.tile.paused",
      };
    case "ready_to_review":
      return {
        priority: "ready_to_review",
        wordKey: "windows.import.readytoreviewword",
        sublineKey: "windows.ui.takeoutphotos.tile.review",
      };
    case "transferring": {
      const done =
        doc.phase.received_count +
        doc.phase.matched_on_receipt +
        doc.phase.suppressed_at_receipt +
        doc.phase.left_out_at_receipt;
      const mixed =
        doc.phase.matched_on_receipt > 0 ||
        doc.phase.suppressed_at_receipt > 0 ||
        doc.phase.left_out_at_receipt > 0;
      return {
        priority: "sending",
        wordKey: "windows.ui.sendingword",
        sublineKey: "windows.ui.takeoutphotos.tile.sending",
        sublineArgs: {
          count: doc.phase.chosen_total,
          doneDisplay: fmtCount(mixed ? done : doc.phase.received_count),
          totalDisplay: fmtCount(doc.phase.chosen_total),
        },
      };
    }
    case "scanning":
      return {
        priority: "scanning",
        wordKey: "windows.ui.takeoutphotos.tile.scanningword",
        sublineKey: "windows.ui.takeoutphotos.tile.scanning",
      };
    case "idle":
    case "preparing":
    case "cancelled":
    case "completed":
      return null;
  }
}

function formatByteSize(bytes: number): string {
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = bytes;
  let idx = 0;
  while (value >= 1024 && idx < units.length - 1) {
    value /= 1024;
    idx += 1;
  }
  const places = idx === 0 ? 0 : value >= 10 ? 1 : 2;
  const rounded = Number(value.toFixed(places));
  const shown = formatNumber(rounded, {
    minimumFractionDigits: Number.isInteger(rounded) ? 0 : places,
    maximumFractionDigits: places,
    useGrouping: false,
  });
  return `${shown} ${units[idx]}`;
}

function formatPartNumbers(nums: readonly number[]): string {
  return nums.map((n) => String(n)).join(", ");
}

function createEl<K extends keyof HTMLElementTagNameMap>(
  doc: Document,
  tag: K,
  className?: string,
  attrs?: Record<string, string | boolean | null | undefined>,
): HTMLElementTagNameMap[K] {
  const node = doc.createElement(tag);
  if (className) node.className = className;
  if (attrs) {
    for (const [key, value] of Object.entries(attrs)) {
      if (value !== null && value !== undefined && value !== false) {
        node.setAttribute(key, value === true ? "" : String(value));
      }
    }
  }
  return node;
}

function createText<K extends keyof HTMLElementTagNameMap>(
  doc: Document,
  tag: K,
  textContent: string,
  className?: string,
  attrs?: Record<string, string | boolean | null | undefined>,
): HTMLElementTagNameMap[K] {
  const node = createEl(doc, tag, className, attrs);
  node.textContent = textContent;
  return node;
}

export function createTakeoutPhotosSlotController(opts: TakeoutPhotosMountOptions): TakeoutPhotosSlotController {
  const doc = opts.document ?? globalThis.document;
  const tr: TakeoutPhotosTranslator = opts.translate ?? ((key, values) => t(key, values));
  const fmtCount = opts.formatCount ?? ((n: number) => formatNumber(n));

  const activeRunRoot = createEl(doc, "div", "tp-slot-active", {
    "data-takeout-photos-active": "true",
  });
  const idleCardRoot = createEl(doc, "div", "tp-slot-idle", {
    "data-takeout-photos-idle": "true",
  });

  let currentDoc: TakeoutPhotosDocument = failClosedDocument();
  let currentCtx: TakeoutPhotosContext = {};
  let confirmingCancel = false;
  let confirmingCancelRunId: string | null = null;
  let lastAnnouncedPhase: string | null = null;

  function dispatch(action: string, id?: string): void {
    void Promise.resolve(opts.onAction(action, id));
  }

  function makeButton(
    label: string,
    variant: "primary" | "secondary" | "quiet" | "danger",
    testAction: string,
    disabled: boolean,
    onClick: () => void,
    ariaLabel?: string,
  ): HTMLButtonElement {
    const btn = createText(doc, "button", label, `tp-btn tp-btn--${variant}`, {
      type: "button",
      "data-tp-action": testAction,
      "aria-label": ariaLabel,
    });
    btn.disabled = disabled;
    if (disabled) btn.setAttribute("disabled", "disabled");
    btn.addEventListener("click", () => {
      if (!btn.disabled) onClick();
    });
    return btn;
  }

  function appendRecapLines(
    parent: HTMLElement,
    counts: {
      received_count?: number | null;
      matched_on_receipt?: number | null;
      suppressed_at_receipt?: number | null;
      left_out_at_receipt?: number | null;
    },
    includeZeroLine: boolean,
  ): void {
    const anyKnown =
      (counts.received_count !== null && counts.received_count !== undefined) ||
      (counts.matched_on_receipt !== null && counts.matched_on_receipt !== undefined) ||
      (counts.suppressed_at_receipt !== null && counts.suppressed_at_receipt !== undefined) ||
      (counts.left_out_at_receipt !== null && counts.left_out_at_receipt !== undefined);
    if (!anyKnown) return;
    const r = counts.received_count ?? 0;
    const m = counts.matched_on_receipt ?? 0;
    const s = counts.suppressed_at_receipt ?? 0;
    const l = counts.left_out_at_receipt ?? 0;
    if (r === 0 && m === 0 && s === 0 && l === 0) {
      if (includeZeroLine) {
        parent.append(createText(doc, "p", tr("windows.ui.takeoutphotos.recap.none"), "tp-body"));
      }
      return;
    }
    if (r > 0) {
      parent.append(
        createText(
          doc,
          "p",
          tr("windows.ui.takeoutphotos.recap.received", { count: r, display: fmtCount(r) }),
          "tp-body",
          { "data-tp-recap": "received" },
        ),
      );
    }
    if (m > 0) {
      parent.append(
        createText(
          doc,
          "p",
          tr("windows.ui.takeoutphotos.recap.matched", { count: m, display: fmtCount(m) }),
          "tp-body",
          { "data-tp-recap": "matched" },
        ),
      );
    }
    if (s > 0) {
      parent.append(
        createText(
          doc,
          "p",
          tr("windows.ui.takeoutphotos.recap.suppressed", { count: s, display: fmtCount(s) }),
          "tp-body",
          { "data-tp-recap": "suppressed" },
        ),
      );
    }
    if (l > 0) {
      parent.append(
        createText(
          doc,
          "p",
          tr("windows.ui.takeoutphotos.recap.leftout", { count: l, display: fmtCount(l) }),
          "tp-body",
          { "data-tp-recap": "leftout" },
        ),
      );
    }
  }

  function appendDestinationRow(parent: HTMLElement): void {
    const markWords = currentDoc.destination_mark?.words ?? currentCtx.markLabel;
    if (!markWords) return;
    const row = createEl(doc, "div", "tp-dest-row", { "data-tp-destination": "true" });
    row.append(createText(doc, "span", tr("windows.ui.takeoutphotos.destination"), "tp-dest-label"));
    const markWrap = createEl(doc, "span", "tp-dest-value");
    if (currentDoc.destination_mark && currentDoc.destination_mark.chips.length > 0) {
      const chipsWrap = createEl(doc, "span", "tp-mark-chips", { "aria-hidden": "true" });
      for (const chip of currentDoc.destination_mark.chips.slice(0, 2)) {
        const swatch = createEl(doc, "span", chip.rotated ? "tp-mark-chip is-rotated" : "tp-mark-chip");
        swatch.style.backgroundColor = chip.hex;
        chipsWrap.append(swatch);
      }
      markWrap.append(chipsWrap);
    }
    markWrap.append(createText(doc, "span", markWords, "tp-dest-words"));
    row.append(markWrap);
    parent.append(row);
  }

  function renderAvailabilityBanner(parent: HTMLElement): boolean {
    const avail = currentDoc.service_available ? currentDoc.availability : currentDoc.availability === "ready" ? "service_unavailable" : currentDoc.availability;
    if (avail === "ready" && currentDoc.service_available) return false;

    const box = createEl(doc, "div", "tp-notice", {
      role: "status",
      "data-tp-availability": avail,
    });

    if (avail === "journal_unsupported") {
      box.append(createText(doc, "p", tr("windows.ui.takeoutphotos.unsupported.heading"), "tp-heading"));
      box.append(createText(doc, "p", tr("windows.ui.takeoutphotos.unsupported.body"), "tp-body"));
      // Windows updates pane only updates the Windows app (no open_updates button on Windows).
      if (currentDoc.phase.kind !== "idle") {
        const actions = createEl(doc, "div", "tp-actions");
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.close"), "secondary", "dismiss_run", Boolean(currentCtx.busy), () =>
            dispatch("dismiss_run"),
          ),
        );
        box.append(actions);
      }
      parent.append(box);
      return true;
    }

    const keyByAvail: Record<Exclude<TakeoutPhotosAvailability, "ready" | "journal_unsupported">, string> = {
      unpaired: "windows.ui.takeoutphotos.availability.unpaired",
      mark_unconfirmed: "windows.ui.takeoutphotos.availability.markunconfirmed",
      journal_offline: "windows.ui.takeoutphotos.availability.offline",
      feature_disabled: "windows.ui.takeoutphotos.availability.featuredisabled",
      service_unavailable: "windows.ui.takeoutphotos.availability.serviceunavailable",
      store_unreadable: "windows.ui.takeoutphotos.availability.serviceunavailable",
    };
    box.append(createText(doc, "p", tr(keyByAvail[avail as keyof typeof keyByAvail] ?? "windows.ui.takeoutphotos.availability.serviceunavailable"), "tp-body"));

    if (avail === "journal_offline" || avail === "service_unavailable" || avail === "store_unreadable") {
      const actions = createEl(doc, "div", "tp-actions");
      actions.append(
        makeButton(tr("windows.ui.takeoutphotos.action.tryagain"), "secondary", "retry_run", Boolean(currentCtx.busy), () =>
          dispatch("retry_run"),
        ),
      );
      box.append(actions);
    }
    parent.append(box);
    return true;
  }

  function renderIdleCard(): void {
    idleCardRoot.replaceChildren();
    if (currentDoc.phase.kind !== "idle") {
      idleCardRoot.hidden = true;
      return;
    }
    idleCardRoot.hidden = false;

    const card = createEl(doc, "section", "tp-card tp-card--idle", {
      "data-tp-phase": "idle",
      "aria-label": tr("windows.ui.takeoutphotos.heading"),
    });
    card.append(createText(doc, "h3", tr("windows.ui.takeoutphotos.heading"), "tp-heading"));
    card.append(createText(doc, "p", tr("windows.ui.takeoutphotos.prescan.disclosure"), "tp-body"));

    const details = createEl(doc, "details", "tp-fold");
    details.append(createText(doc, "summary", tr("windows.ui.takeoutphotos.how.trigger"), "tp-fold-summary"));
    const ul = createEl(doc, "ul", "tp-fold-list");
    for (const bulletKey of [
      "windows.ui.takeoutphotos.how.b1",
      "windows.ui.takeoutphotos.how.b2",
      "windows.ui.takeoutphotos.how.b3",
      "windows.ui.takeoutphotos.how.b4",
      "windows.ui.takeoutphotos.how.b5",
      "windows.ui.takeoutphotos.how.b6",
      "windows.ui.takeoutphotos.how.b7",
    ]) {
      ul.append(createText(doc, "li", tr(bulletKey), "tp-fold-item"));
    }
    details.append(ul);
    card.append(details);

    const blocked = renderAvailabilityBanner(card);
    const pickerDisabled = blocked || Boolean(currentCtx.busy) || !currentDoc.service_available || currentDoc.availability !== "ready";

    const actions = createEl(doc, "div", "tp-actions");
    actions.append(
      makeButton(tr("windows.ui.takeoutphotos.action.choosearchives"), "secondary", "pick_archives", pickerDisabled, () =>
        dispatch("pick_archives"),
      ),
    );
    actions.append(
      makeButton(tr("windows.ui.takeoutphotos.action.choosefolder"), "secondary", "pick_folder", pickerDisabled, () =>
        dispatch("pick_folder"),
      ),
    );
    card.append(actions);
    card.append(createText(doc, "p", tr("windows.ui.takeoutphotos.picker.helper"), "tp-caption"));
    idleCardRoot.append(card);
  }

  function renderPreparing(card: HTMLElement, phase: Extract<TakeoutPhotosPhase, { kind: "preparing" }>): void {
    card.append(createText(doc, "h3", tr("windows.ui.takeoutphotos.heading"), "tp-heading"));
    appendDestinationRow(card);
    card.append(createText(doc, "p", tr("windows.ui.takeoutphotos.prescan.disclosure"), "tp-body"));

    if (phase.input_kind === "folder") {
      const folderName = phase.items[0]?.display_name.trim() ?? "";
      if (folderName) {
        card.append(
          createText(doc, "p", tr("windows.ui.takeoutphotos.preparing.folder", { folder: folderName }), "tp-summary"),
        );
      }
    } else if (phase.items.length > 0 && phase.total_bytes !== null) {
      const sizeText = formatByteSize(phase.total_bytes);
      card.append(
        createText(
          doc,
          "p",
          tr("windows.ui.takeoutphotos.preparing.archives", {
            count: phase.items.length,
            display: fmtCount(phase.items.length),
            size: sizeText,
          }),
          "tp-summary",
        ),
      );
    }

    if (phase.items.length > 0) {
      const list = createEl(doc, "ul", "tp-item-list");
      for (const item of phase.items) {
        const li = createEl(doc, "li", "tp-item-row", { "data-tp-item-id": item.id });
        const metaWrap = createEl(doc, "span", "tp-item-name-wrap");
        metaWrap.append(createText(doc, "span", item.display_name, "tp-item-name"));
        if (item.size_bytes !== null) {
          metaWrap.append(createText(doc, "span", formatByteSize(item.size_bytes), "tp-item-size"));
        }
        li.append(metaWrap);
        if (phase.input_kind === "archives") {
          li.append(
            makeButton(
              tr("windows.ui.takeoutphotos.action.remove"),
              "quiet",
              "remove_input_item",
              Boolean(currentCtx.busy),
              () => dispatch("remove_input_item", item.id),
              tr("windows.ui.takeoutphotos.action.removea11y", { name: item.display_name }),
            ),
          );
        }
        list.append(li);
      }
      card.append(list);
    }

    if (phase.has_tgz && phase.items.length > 0) {
      card.append(createText(doc, "p", tr("windows.ui.takeoutphotos.preparing.tgznote"), "tp-caption"));
    }

    if (phase.input_kind === "archives" && phase.unknown_total_parts && !phase.blocking_issue) {
      const partNums = phase.items
        .map((i) => i.part_number)
        .filter((n): n is number => n !== null)
        .sort((a, b) => a - b);
      if (partNums.length > 0) {
        card.append(
          createText(
            doc,
            "p",
            tr("windows.ui.takeoutphotos.preparing.unknowntotal", {
              count: partNums.length,
              parts: formatPartNumbers(partNums),
            }),
            "tp-caption",
          ),
        );
      }
    }

    if (phase.blocking_issue) {
      renderBlockingIssue(card, phase.blocking_issue);
      return;
    }

    const availBlocked = renderAvailabilityBanner(card);
    const scanAllowed = canStartTakeoutScan(currentDoc) && !availBlocked && !currentCtx.busy;

    const actions = createEl(doc, "div", "tp-actions");
    actions.append(
      makeButton(tr("windows.ui.takeoutphotos.action.scanexport"), "primary", "start_scan", !scanAllowed, () => {
        if (canStartTakeoutScan(currentDoc)) dispatch("start_scan");
      }),
    );
    if (phase.input_kind === "archives") {
      actions.append(
        makeButton(tr("windows.ui.takeoutphotos.action.addmoreparts"), "secondary", "add_more_parts", Boolean(currentCtx.busy), () =>
          dispatch("add_more_parts"),
        ),
      );
    } else {
      actions.append(
        makeButton(tr("windows.ui.takeoutphotos.action.chooseanotherfolder"), "secondary", "pick_folder", Boolean(currentCtx.busy), () =>
          dispatch("pick_folder"),
        ),
      );
    }
    actions.append(
      makeButton(tr("windows.ui.takeoutphotos.action.cancel"), "quiet", "dismiss_run", Boolean(currentCtx.busy), () =>
        dispatch("dismiss_run"),
      ),
    );
    card.append(actions);
  }

  function renderBlockingIssue(card: HTMLElement, issue: TakeoutPreparingIssue): void {
    const box = createEl(doc, "div", "tp-notice tp-notice--attention", {
      role: "alert",
      "data-tp-issue": issue.kind,
    });
    const actions = createEl(doc, "div", "tp-actions");
    const busy = Boolean(currentCtx.busy);

    switch (issue.kind) {
      case "missing_parts": {
        const list = formatPartNumbers(issue.missing_numbers);
        const singular = issue.missing_numbers.length === 1;
        box.append(
          createText(
            doc,
            "p",
            tr(singular ? "windows.ui.takeoutphotos.issue.gap.headingsingular" : "windows.ui.takeoutphotos.issue.gap.headingplural", {
              missing: list,
            }),
            "tp-heading",
          ),
        );
        box.append(
          createText(
            doc,
            "p",
            tr(singular ? "windows.ui.takeoutphotos.issue.gap.bodysingular" : "windows.ui.takeoutphotos.issue.gap.bodyplural", {
              missing: list,
            }),
            "tp-body",
          ),
        );
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.addmissingparts"), "secondary", "add_more_parts", busy, () =>
            dispatch("add_more_parts"),
          ),
        );
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.cancel"), "quiet", "dismiss_run", busy, () =>
            dispatch("dismiss_run"),
          ),
        );
        break;
      }
      case "mixed_series":
        box.append(createText(doc, "p", tr("windows.ui.takeoutphotos.issue.mixed.heading"), "tp-heading"));
        box.append(createText(doc, "p", tr("windows.ui.takeoutphotos.issue.mixed.body"), "tp-body"));
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.choosearchives"), "secondary", "pick_archives", busy, () =>
            dispatch("pick_archives"),
          ),
        );
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.cancel"), "quiet", "dismiss_run", busy, () =>
            dispatch("dismiss_run"),
          ),
        );
        break;
      case "cloud_placeholder":
        box.append(
          createText(
            doc,
            "p",
            tr("windows.ui.takeoutphotos.issue.cloud.heading", { count: issue.count, display: fmtCount(issue.count) }),
            "tp-heading",
          ),
        );
        box.append(createText(doc, "p", tr("windows.ui.takeoutphotos.issue.cloud.body"), "tp-body"));
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.choosearchives"), "secondary", "pick_archives", busy, () =>
            dispatch("pick_archives"),
          ),
        );
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.choosefolder"), "secondary", "pick_folder", busy, () =>
            dispatch("pick_folder"),
          ),
        );
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.cancel"), "quiet", "dismiss_run", busy, () =>
            dispatch("dismiss_run"),
          ),
        );
        break;
      case "not_photos_export":
        box.append(createText(doc, "p", tr("windows.ui.takeoutphotos.issue.notphotos.heading"), "tp-heading"));
        box.append(
          createText(
            doc,
            "p",
            tr("windows.ui.takeoutphotos.issue.notphotos.body"),
            "tp-body",
          ),
        );
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.choosearchives"), "secondary", "pick_archives", busy, () =>
            dispatch("pick_archives"),
          ),
        );
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.close"), "quiet", "dismiss_run", busy, () =>
            dispatch("dismiss_run"),
          ),
        );
        break;
      case "unsupported_location":
        box.append(createText(doc, "p", tr("windows.ui.takeoutphotos.issue.location.heading"), "tp-heading"));
        box.append(createText(doc, "p", tr("windows.ui.takeoutphotos.issue.location.body"), "tp-body"));
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.choosefolder"), "secondary", "pick_folder", busy, () =>
            dispatch("pick_folder"),
          ),
        );
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.close"), "quiet", "dismiss_run", busy, () =>
            dispatch("dismiss_run"),
          ),
        );
        break;
      case "unreadable_input":
        box.append(createText(doc, "p", tr("windows.ui.takeoutphotos.issue.unreadable.heading"), "tp-heading"));
        box.append(createText(doc, "p", tr("windows.ui.takeoutphotos.issue.unreadable.body"), "tp-body"));
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.choosearchives"), "secondary", "pick_archives", busy, () =>
            dispatch("pick_archives"),
          ),
        );
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.close"), "quiet", "dismiss_run", busy, () =>
            dispatch("dismiss_run"),
          ),
        );
        break;
      case "picker_limit":
        box.append(createText(doc, "p", tr("windows.ui.takeoutphotos.issue.pickerlimit.heading"), "tp-heading"));
        box.append(createText(doc, "p", tr("windows.ui.takeoutphotos.issue.pickerlimit.body"), "tp-body"));
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.choosearchives"), "secondary", "pick_archives", busy, () =>
            dispatch("pick_archives"),
          ),
        );
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.close"), "quiet", "dismiss_run", busy, () =>
            dispatch("dismiss_run"),
          ),
        );
        break;
    }

    box.append(actions);
    card.append(box);
  }

  function renderScanning(card: HTMLElement, phase: Extract<TakeoutPhotosPhase, { kind: "scanning" }>): void {
    const selecting = phase.stage === "selecting_in_journal";
    card.append(
      createText(
        doc,
        "h3",
        tr(selecting ? "windows.ui.takeoutphotos.scan.selectingheading" : "windows.ui.takeoutphotos.scan.localheading"),
        "tp-heading",
      ),
    );
    card.append(
      createText(
        doc,
        "p",
        tr(selecting ? "windows.ui.takeoutphotos.scan.selectingdetail" : "windows.ui.takeoutphotos.scan.localdetail"),
        "tp-body",
      ),
    );

    const bar = createEl(doc, "div", phase.fraction === null ? "tp-progress is-indeterminate" : "tp-progress", {
      role: "progressbar",
      "aria-valuemin": "0",
      "aria-valuemax": "100",
      "aria-valuenow": phase.fraction === null ? undefined : String(Math.round(phase.fraction * 100)),
    });
    const fill = createEl(doc, "div", "tp-progress-fill");
    if (phase.fraction !== null) fill.style.width = `${Math.round(phase.fraction * 100)}%`;
    bar.append(fill);
    card.append(bar);

    const counters: string[] = [];
    if (!selecting && phase.input_kind === "archives" && phase.parts_total > 1) {
      counters.push(
        tr("windows.ui.takeoutphotos.scan.partcounter", {
          done: fmtCount(phase.parts_done),
          total: fmtCount(phase.parts_total),
        }),
      );
    }
    counters.push(
      tr("windows.ui.takeoutphotos.scan.photosfound", {
        count: phase.photos_found,
        display: fmtCount(phase.photos_found),
      }),
    );
    if (phase.items_checked > phase.photos_found) {
      counters.push(
        tr("windows.ui.takeoutphotos.scan.photoschecked", {
          count: phase.items_checked,
          display: fmtCount(phase.items_checked),
        }),
      );
    }
    card.append(createText(doc, "p", counters.join(" · "), "tp-caption", { "data-tp-scan-counts": "true" }));

    if (phase.unsupported_format_skipped > 0) {
      card.append(
        createText(
          doc,
          "p",
          tr("windows.ui.takeoutphotos.scan.unsupportedskipped", {
            count: phase.unsupported_format_skipped,
            display: fmtCount(phase.unsupported_format_skipped),
          }),
          "tp-caption",
        ),
      );
    }
    if (phase.unreadable_skipped > 0) {
      card.append(
        createText(
          doc,
          "p",
          tr("windows.ui.takeoutphotos.scan.unreadableskipped", {
            count: phase.unreadable_skipped,
            display: fmtCount(phase.unreadable_skipped),
          }),
          "tp-caption",
        ),
      );
    }

    if (phase.can_cancel) {
      const actions = createEl(doc, "div", "tp-actions");
      actions.append(
        makeButton(tr("windows.ui.takeoutphotos.action.cancelscan"), "quiet", "cancel_run", Boolean(currentCtx.busy), () =>
          dispatch("cancel_run"),
        ),
      );
      card.append(actions);
    }
  }

  function renderReadyToReview(card: HTMLElement, phase: Extract<TakeoutPhotosPhase, { kind: "ready_to_review" }>): void {
    card.classList.add("tp-card--review");
    card.append(
      createText(
        doc,
        "h3",
        tr(phase.resuming ? "windows.ui.takeoutphotos.review.headingresuming" : "windows.ui.takeoutphotos.review.heading"),
        "tp-heading",
      ),
    );
    card.append(
      createText(
        doc,
        "p",
        tr(phase.resuming ? "windows.ui.takeoutphotos.review.bodyresuming" : "windows.ui.takeoutphotos.review.body"),
        "tp-body",
      ),
    );

    const openAllowed = canOpenTakeoutReview(currentDoc) && !currentCtx.busy;
    if (!canOpenTakeoutReview(currentDoc)) {
      renderAvailabilityBanner(card);
    }
    const actions = createEl(doc, "div", "tp-actions");
    actions.append(
      makeButton(tr("windows.ui.takeoutphotos.action.openreview"), "primary", "open_review", !openAllowed, () => {
        if (isValidTakeoutReviewId(phase.review_id) && canOpenTakeoutReview(currentDoc)) {
          dispatch("open_review", phase.review_id);
        }
      }),
    );
    if (phase.can_cancel) {
      actions.append(
        makeButton(tr("windows.ui.takeoutphotos.action.cancelimport"), "quiet", "cancel_run", Boolean(currentCtx.busy), () =>
          dispatch("cancel_run"),
        ),
      );
    }
    card.append(actions);
  }

  function renderTransferring(card: HTMLElement, phase: Extract<TakeoutPhotosPhase, { kind: "transferring" }>): void {
    card.append(createText(doc, "h3", tr("windows.ui.takeoutphotos.transfer.heading"), "tp-heading"));
    const done =
      phase.received_count + phase.matched_on_receipt + phase.suppressed_at_receipt + phase.left_out_at_receipt;
    const mixed =
      phase.matched_on_receipt > 0 || phase.suppressed_at_receipt > 0 || phase.left_out_at_receipt > 0;
    const pct = phase.chosen_total > 0 ? Math.min(100, Math.round((done / phase.chosen_total) * 100)) : 0;

    const bar = createEl(doc, "div", "tp-progress", {
      role: "progressbar",
      "aria-valuemin": "0",
      "aria-valuemax": String(phase.chosen_total),
      "aria-valuenow": String(done),
    });
    const fill = createEl(doc, "div", "tp-progress-fill");
    fill.style.width = `${pct}%`;
    bar.append(fill);
    card.append(bar);

    card.append(
      createText(
        doc,
        "p",
        tr(mixed ? "windows.ui.takeoutphotos.transfer.progressfinished" : "windows.ui.takeoutphotos.transfer.progressarrived", {
          count: phase.chosen_total,
          doneDisplay: fmtCount(mixed ? done : phase.received_count),
          totalDisplay: fmtCount(phase.chosen_total),
        }),
        "tp-summary",
      ),
    );

    if (mixed && phase.received_count > 0) {
      card.append(
        createText(
          doc,
          "p",
          tr("windows.ui.takeoutphotos.transfer.arrived", {
            count: phase.received_count,
            display: fmtCount(phase.received_count),
          }),
          "tp-caption",
        ),
      );
    }
    if (phase.matched_on_receipt > 0) {
      card.append(
        createText(
          doc,
          "p",
          tr("windows.ui.takeoutphotos.transfer.linked", {
            count: phase.matched_on_receipt,
            display: fmtCount(phase.matched_on_receipt),
          }),
          "tp-caption",
        ),
      );
    }
    if (phase.suppressed_at_receipt > 0) {
      card.append(
        createText(
          doc,
          "p",
          tr("windows.ui.takeoutphotos.recap.suppressed", {
            count: phase.suppressed_at_receipt,
            display: fmtCount(phase.suppressed_at_receipt),
          }),
          "tp-caption",
        ),
      );
    }
    if (phase.left_out_at_receipt > 0) {
      card.append(
        createText(
          doc,
          "p",
          tr("windows.ui.takeoutphotos.recap.leftout", {
            count: phase.left_out_at_receipt,
            display: fmtCount(phase.left_out_at_receipt),
          }),
          "tp-caption",
        ),
      );
    }

    card.append(createText(doc, "p", tr("windows.ui.takeoutphotos.transfer.availability"), "tp-caption"));
    if (phase.has_tgz) {
      card.append(createText(doc, "p", tr("windows.ui.takeoutphotos.transfer.tgznote"), "tp-caption"));
    }
    if (phase.skipped_unsupported_format > 0) {
      card.append(
        createText(
          doc,
          "p",
          tr("windows.ui.takeoutphotos.transfer.unsupportedskipped", {
            count: phase.skipped_unsupported_format,
            display: fmtCount(phase.skipped_unsupported_format),
          }),
          "tp-caption",
        ),
      );
    }
    if (phase.skipped_unreadable > 0) {
      card.append(
        createText(
          doc,
          "p",
          tr("windows.ui.takeoutphotos.transfer.unreadableskipped", {
            count: phase.skipped_unreadable,
            display: fmtCount(phase.skipped_unreadable),
          }),
          "tp-caption",
        ),
      );
    }

    if (phase.can_cancel && confirmingCancel && hasAnyReceipt(phase)) {
      const confirmBox = createEl(doc, "div", "tp-notice tp-notice--attention", {
        role: "alertdialog",
        "data-tp-cancel-confirm": "true",
      });
      confirmBox.append(createText(doc, "p", tr("windows.ui.takeoutphotos.cancelconfirm.heading"), "tp-heading"));
      confirmBox.append(createText(doc, "p", tr("windows.ui.takeoutphotos.cancelconfirm.untouched"), "tp-body"));
      if (phase.received_count > 0) {
        confirmBox.append(
          createText(
            doc,
            "p",
            tr("windows.ui.takeoutphotos.cancelconfirm.received", {
              count: phase.received_count,
              display: fmtCount(phase.received_count),
            }),
            "tp-body",
          ),
        );
      }
      if (phase.matched_on_receipt > 0) {
        confirmBox.append(
          createText(
            doc,
            "p",
            tr("windows.ui.takeoutphotos.cancelconfirm.matched", {
              count: phase.matched_on_receipt,
              display: fmtCount(phase.matched_on_receipt),
            }),
            "tp-body",
          ),
        );
      }
      if (phase.suppressed_at_receipt > 0) {
        confirmBox.append(
          createText(
            doc,
            "p",
            tr("windows.ui.takeoutphotos.recap.suppressed", {
              count: phase.suppressed_at_receipt,
              display: fmtCount(phase.suppressed_at_receipt),
            }),
            "tp-body",
          ),
        );
      }
      if (phase.left_out_at_receipt > 0) {
        confirmBox.append(
          createText(
            doc,
            "p",
            tr("windows.ui.takeoutphotos.recap.leftout", {
              count: phase.left_out_at_receipt,
              display: fmtCount(phase.left_out_at_receipt),
            }),
            "tp-body",
          ),
        );
      }
      const remaining = phase.pending_to_deliver ?? Math.max(0, phase.chosen_total - done);
      if (remaining > 0) {
        confirmBox.append(
          createText(
            doc,
            "p",
            tr("windows.ui.takeoutphotos.cancelconfirm.remaining", {
              count: remaining,
              display: fmtCount(remaining),
            }),
            "tp-body",
          ),
        );
      }
      const cActions = createEl(doc, "div", "tp-actions");
      cActions.append(
        makeButton(tr("windows.ui.takeoutphotos.cancelconfirm.stop"), "danger", "confirm_cancel", Boolean(currentCtx.busy), () => {
          confirmingCancel = false;
          dispatch("cancel_run");
        }),
      );
      cActions.append(
        makeButton(tr("windows.ui.takeoutphotos.cancelconfirm.keepgoing"), "secondary", "keep_going", false, () => {
          confirmingCancel = false;
          render();
        }),
      );
      confirmBox.append(cActions);
      card.append(confirmBox);
      return;
    }

    if (phase.can_cancel) {
      const actions = createEl(doc, "div", "tp-actions");
      actions.append(
        makeButton(tr("windows.ui.takeoutphotos.action.cancelimport"), "quiet", "cancel_run", Boolean(currentCtx.busy), () => {
          if (hasAnyReceipt(phase)) {
            confirmingCancel = true;
            confirmingCancelRunId = phase.run_id ?? null;
            render();
          } else {
            dispatch("cancel_run");
          }
        }),
      );
      card.append(actions);
    }
  }

  function renderInterrupted(card: HTMLElement, phase: Extract<TakeoutPhotosPhase, { kind: "interrupted" }>): void {
    const busy = Boolean(currentCtx.busy);
    const actions = createEl(doc, "div", "tp-actions");

    if (
      phase.stage_before_interrupt === "scanning" &&
      phase.reason !== "source_changed" &&
      phase.reason !== "source_missing" &&
      phase.reason !== "journal_error"
    ) {
      card.append(createText(doc, "h3", tr("windows.ui.takeoutphotos.interrupted.scanheading"), "tp-heading"));
      card.append(createText(doc, "p", tr("windows.ui.takeoutphotos.interrupted.scanbody"), "tp-body"));
      if (phase.can_resume_in_place) {
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.scanagain"), "secondary", "rescan_to_resume", busy, () =>
            dispatch("rescan_to_resume"),
          ),
        );
      }
      actions.append(
        makeButton(tr("windows.ui.takeoutphotos.action.dismiss"), "quiet", "dismiss_run", busy, () =>
          dispatch("dismiss_run"),
        ),
      );
      card.append(actions);
      return;
    }

    const pickResumeAction = phase.input_kind === "folder" ? "pick_folder" : "relocate_export";

    switch (phase.reason) {
      case "journal_offline":
        card.append(
          createText(
            doc,
            "h3",
            tr(
              phase.auto_resumes_when_online
                ? "windows.ui.takeoutphotos.interrupted.offlineautoheading"
                : "windows.ui.takeoutphotos.interrupted.offlinemanualheading",
            ),
            "tp-heading",
          ),
        );
        appendRecapLines(card, phase, true);
        card.append(
          createText(
            doc,
            "p",
            tr(
              phase.auto_resumes_when_online
                ? "windows.ui.takeoutphotos.interrupted.offlineautobody"
                : phase.can_resume_in_place
                  ? "windows.ui.takeoutphotos.interrupted.offlinemanualinplacebody"
                  : "windows.ui.takeoutphotos.interrupted.offlinemanualrechoosebody",
            ),
            "tp-body",
          ),
        );
        if (!phase.auto_resumes_when_online) {
          if (phase.can_resume_in_place) {
            actions.append(
              makeButton(tr("windows.ui.takeoutphotos.action.rescantoresume"), "secondary", "rescan_to_resume", busy, () =>
                dispatch("rescan_to_resume"),
              ),
            );
          } else {
            actions.append(
              makeButton(tr("windows.ui.takeoutphotos.action.chooseexporttoresume"), "secondary", pickResumeAction, busy, () =>
                dispatch(pickResumeAction),
              ),
            );
          }
        }
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.stophere"), "quiet", "dismiss_run", busy, () =>
            dispatch("dismiss_run"),
          ),
        );
        break;
      case "app_restarted": {
        const countsKnown = phase.chosen_total !== null && phase.received_count !== null;
        if (countsKnown && phase.chosen_total !== null) {
          const done =
            (phase.received_count ?? 0) +
            (phase.matched_on_receipt ?? 0) +
            (phase.suppressed_at_receipt ?? 0) +
            (phase.left_out_at_receipt ?? 0);
          card.append(
            createText(
              doc,
              "h3",
              tr("windows.ui.takeoutphotos.interrupted.restartheadingcounts", {
                count: phase.chosen_total,
                doneDisplay: fmtCount(done),
                totalDisplay: fmtCount(phase.chosen_total),
              }),
              "tp-heading",
            ),
          );
          appendRecapLines(card, phase, true);
          const rem = phase.remaining_count ?? Math.max(0, phase.chosen_total - done);
          card.append(
            createText(
              doc,
              "p",
              tr(
                phase.can_resume_in_place
                  ? "windows.ui.takeoutphotos.interrupted.restartbodyinplace"
                  : "windows.ui.takeoutphotos.interrupted.restartbodyrechoose",
                { count: rem, display: fmtCount(rem) },
              ),
              "tp-body",
            ),
          );
        } else {
          card.append(createText(doc, "h3", tr("windows.ui.takeoutphotos.interrupted.restartheadingplain"), "tp-heading"));
          card.append(createText(doc, "p", tr("windows.ui.takeoutphotos.interrupted.restartbodyunknown"), "tp-body"));
        }
        if (phase.can_resume_in_place) {
          actions.append(
            makeButton(tr("windows.ui.takeoutphotos.action.rescantoresume"), "secondary", "rescan_to_resume", busy, () =>
              dispatch("rescan_to_resume"),
            ),
          );
        } else {
          actions.append(
            makeButton(tr("windows.ui.takeoutphotos.action.choosearchives"), "secondary", "relocate_export", busy, () =>
              dispatch("relocate_export"),
            ),
          );
          actions.append(
            makeButton(tr("windows.ui.takeoutphotos.action.choosefolder"), "secondary", "pick_folder", busy, () =>
              dispatch("pick_folder"),
            ),
          );
        }
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.stophere"), "quiet", "dismiss_run", busy, () =>
            dispatch("dismiss_run"),
          ),
        );
        break;
      }
      case "source_missing":
        card.append(createText(doc, "h3", tr("windows.ui.takeoutphotos.interrupted.missingheading"), "tp-heading"));
        appendRecapLines(card, phase, true);
        card.append(createText(doc, "p", tr("windows.ui.takeoutphotos.interrupted.missingbody"), "tp-body"));
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.locateexport"), "secondary", pickResumeAction, busy, () =>
            dispatch(pickResumeAction),
          ),
        );
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.stophere"), "quiet", "dismiss_run", busy, () =>
            dispatch("dismiss_run"),
          ),
        );
        break;
      case "source_changed": {
        card.append(createText(doc, "h3", tr("windows.ui.takeoutphotos.interrupted.changedheading"), "tp-heading"));
        if (phase.stage_before_interrupt === "transferring") {
          appendRecapLines(card, phase, true);
          card.append(createText(doc, "p", tr("windows.ui.takeoutphotos.interrupted.changedtransferbody"), "tp-body"));
        } else {
          card.append(createText(doc, "p", tr("windows.ui.takeoutphotos.interrupted.changedscanbody"), "tp-body"));
        }
        const freshAction = phase.input_kind === "folder" ? "pick_folder" : "pick_archives";
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.startfreshscan"), "secondary", freshAction, busy, () =>
            dispatch(freshAction),
          ),
        );
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.stophere"), "quiet", "dismiss_run", busy, () =>
            dispatch("dismiss_run"),
          ),
        );
        break;
      }
      case "journal_error":
        card.append(createText(doc, "h3", tr("windows.ui.takeoutphotos.interrupted.journalerror.title"), "tp-heading"));
        appendRecapLines(card, phase, true);
        card.append(
          createText(
            doc,
            "p",
            tr(
              phase.can_resume_in_place
                ? "windows.ui.takeoutphotos.interrupted.errorbodyinplace"
                : "windows.ui.takeoutphotos.interrupted.errorbodyrechoose",
            ),
            "tp-body",
          ),
        );
        if (phase.can_resume_in_place) {
          actions.append(
            makeButton(tr("windows.ui.takeoutphotos.action.rescantoresume"), "secondary", "rescan_to_resume", busy, () =>
              dispatch("rescan_to_resume"),
            ),
          );
        } else {
          actions.append(
            makeButton(tr("windows.ui.takeoutphotos.action.chooseexporttoresume"), "secondary", pickResumeAction, busy, () =>
              dispatch(pickResumeAction),
            ),
          );
        }
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.stophere"), "quiet", "dismiss_run", busy, () =>
            dispatch("dismiss_run"),
          ),
        );
        break;
    }

    card.append(actions);
  }

  function renderCancelled(card: HTMLElement, phase: Extract<TakeoutPhotosPhase, { kind: "cancelled" }>): void {
    const partial = hasAnyReceipt(phase);
    card.append(
      createText(
        doc,
        "h3",
        tr(partial ? "windows.ui.takeoutphotos.cancelled.stoppedheading" : "windows.ui.takeoutphotos.cancelled.heading"),
        "tp-heading",
      ),
    );
    if (partial) {
      if (phase.received_count > 0) {
        card.append(
          createText(
            doc,
            "p",
            tr("windows.ui.takeoutphotos.cancelled.received", {
              count: phase.received_count,
              display: fmtCount(phase.received_count),
            }),
            "tp-body",
          ),
        );
      }
      if (phase.matched_on_receipt > 0) {
        card.append(
          createText(
            doc,
            "p",
            tr("windows.ui.takeoutphotos.recap.matched", {
              count: phase.matched_on_receipt,
              display: fmtCount(phase.matched_on_receipt),
            }),
            "tp-body",
          ),
        );
      }
      if (phase.suppressed_at_receipt > 0) {
        card.append(
          createText(
            doc,
            "p",
            tr("windows.ui.takeoutphotos.recap.suppressed", {
              count: phase.suppressed_at_receipt,
              display: fmtCount(phase.suppressed_at_receipt),
            }),
            "tp-body",
          ),
        );
      }
      if (phase.left_out_at_receipt > 0) {
        card.append(
          createText(
            doc,
            "p",
            tr("windows.ui.takeoutphotos.recap.leftout", {
              count: phase.left_out_at_receipt,
              display: fmtCount(phase.left_out_at_receipt),
            }),
            "tp-body",
          ),
        );
      }
      card.append(createText(doc, "p", tr("windows.ui.takeoutphotos.cancelled.nomore"), "tp-body"));
    } else {
      card.append(createText(doc, "p", tr("windows.ui.takeoutphotos.cancelled.bodynone"), "tp-body"));
    }

    const actions = createEl(doc, "div", "tp-actions");
    if (phase.import_id && opts.onOpenImport) {
      const importId = phase.import_id;
      actions.append(
        makeButton(tr("windows.ui.takeoutphotos.action.viewinjournal"), "secondary", "open_import", false, () =>
          opts.onOpenImport?.(importId),
        ),
      );
    }
    actions.append(
      makeButton(tr("windows.ui.takeoutphotos.action.done"), "quiet", "dismiss_run", Boolean(currentCtx.busy), () =>
        dispatch("dismiss_run"),
      ),
    );
    card.append(actions);
  }

  function renderCompleted(card: HTMLElement, phase: Extract<TakeoutPhotosPhase, { kind: "completed" }>): void {
    const anyReceipt = hasAnyReceipt(phase);

    if (!anyReceipt) {
      const emptyKind = classifyEmptySelection(phase);
      card.setAttribute("data-tp-empty-selection", emptyKind);
      if (emptyKind === "no_photos_found") {
        card.append(createText(doc, "h3", tr("windows.ui.takeoutphotos.empty.nophotos.heading"), "tp-heading"));
        card.append(createText(doc, "p", tr("windows.ui.takeoutphotos.empty.nophotos.body"), "tp-body"));
      } else if (emptyKind === "no_eligible_photos") {
        card.append(createText(doc, "h3", tr("windows.ui.takeoutphotos.empty.noeligible.heading"), "tp-heading"));
        card.append(createText(doc, "p", tr("windows.ui.takeoutphotos.empty.noeligible.body"), "tp-body"));
        if (phase.skipped_unsupported_format > 0) {
          card.append(
            createText(
              doc,
              "p",
              tr("windows.ui.takeoutphotos.transfer.unsupportedskipped", {
                count: phase.skipped_unsupported_format,
                display: fmtCount(phase.skipped_unsupported_format),
              }),
              "tp-caption",
            ),
          );
        }
        if (phase.skipped_unreadable > 0) {
          card.append(
            createText(
              doc,
              "p",
              tr("windows.ui.takeoutphotos.transfer.unreadableskipped", {
                count: phase.skipped_unreadable,
                display: fmtCount(phase.skipped_unreadable),
              }),
              "tp-caption",
            ),
          );
        }
      } else {
        const scanned = phase.scanned_total ?? 0;
        card.append(createText(doc, "h3", tr("windows.ui.takeoutphotos.empty.nomemorable.heading"), "tp-heading"));
        card.append(
          createText(
            doc,
            "p",
            tr("windows.ui.takeoutphotos.empty.nomemorable.body", { count: scanned, display: fmtCount(scanned) }),
            "tp-body",
          ),
        );
        if (phase.skipped_unsupported_format > 0) {
          card.append(
            createText(
              doc,
              "p",
              tr("windows.ui.takeoutphotos.transfer.unsupportedskipped", {
                count: phase.skipped_unsupported_format,
                display: fmtCount(phase.skipped_unsupported_format),
              }),
              "tp-caption",
            ),
          );
        }
        if (phase.skipped_unreadable > 0) {
          card.append(
            createText(
              doc,
              "p",
              tr("windows.ui.takeoutphotos.transfer.unreadableskipped", {
                count: phase.skipped_unreadable,
                display: fmtCount(phase.skipped_unreadable),
              }),
              "tp-caption",
            ),
          );
        }
        if (phase.locally_collapsed_copies > 0) {
          card.append(
            createText(
              doc,
              "p",
              tr("windows.ui.takeoutphotos.completed.localdups", {
                count: phase.locally_collapsed_copies,
                display: fmtCount(phase.locally_collapsed_copies),
              }),
              "tp-caption",
            ),
          );
        }
      }
      const actions = createEl(doc, "div", "tp-actions");
      actions.append(
        makeButton(tr("windows.ui.takeoutphotos.action.done"), "secondary", "dismiss_run", Boolean(currentCtx.busy), () =>
          dispatch("dismiss_run"),
        ),
      );
      card.append(actions);
      return;
    }

    if (phase.received_count === 0 && phase.matched_on_receipt === 0) {
      card.append(createText(doc, "h3", tr("windows.ui.takeoutphotos.completed.stayedout.heading"), "tp-heading"));
      if (phase.suppressed_at_receipt > 0 && phase.left_out_at_receipt === 0) {
        card.append(
          createText(
            doc,
            "p",
            tr("windows.ui.takeoutphotos.completed.stayedout.allsuppressed", {
              count: phase.suppressed_at_receipt,
              display: fmtCount(phase.suppressed_at_receipt),
            }),
            "tp-body",
          ),
        );
      } else if (phase.left_out_at_receipt > 0 && phase.suppressed_at_receipt === 0) {
        card.append(
          createText(
            doc,
            "p",
            tr("windows.ui.takeoutphotos.completed.stayedout.allleftout", {
              count: phase.left_out_at_receipt,
              display: fmtCount(phase.left_out_at_receipt),
            }),
            "tp-body",
          ),
        );
      } else {
        card.append(
          createText(
            doc,
            "p",
            tr("windows.ui.takeoutphotos.recap.suppressed", {
              count: phase.suppressed_at_receipt,
              display: fmtCount(phase.suppressed_at_receipt),
            }),
            "tp-body",
          ),
        );
        card.append(
          createText(
            doc,
            "p",
            tr("windows.ui.takeoutphotos.recap.leftout", {
              count: phase.left_out_at_receipt,
              display: fmtCount(phase.left_out_at_receipt),
            }),
            "tp-body",
          ),
        );
      }
    } else if (phase.received_count === 0 && phase.matched_on_receipt > 0) {
      card.append(createText(doc, "h3", tr("windows.ui.takeoutphotos.completed.matched.heading"), "tp-heading"));
      if (phase.suppressed_at_receipt === 0 && phase.left_out_at_receipt === 0) {
        card.append(
          createText(
            doc,
            "p",
            tr("windows.ui.takeoutphotos.completed.matched.allbody", {
              count: phase.matched_on_receipt,
              display: fmtCount(phase.matched_on_receipt),
            }),
            "tp-body",
          ),
        );
      } else {
        card.append(
          createText(
            doc,
            "p",
            tr("windows.ui.takeoutphotos.completed.matched.partialbody", {
              count: phase.matched_on_receipt,
              display: fmtCount(phase.matched_on_receipt),
            }),
            "tp-body",
          ),
        );
        if (phase.suppressed_at_receipt > 0) {
          card.append(
            createText(
              doc,
              "p",
              tr("windows.ui.takeoutphotos.completed.othersuppressed", {
                count: phase.suppressed_at_receipt,
                display: fmtCount(phase.suppressed_at_receipt),
              }),
              "tp-body",
            ),
          );
        }
        if (phase.left_out_at_receipt > 0) {
          card.append(
            createText(
              doc,
              "p",
              tr("windows.ui.takeoutphotos.completed.otherleftout", {
                count: phase.left_out_at_receipt,
                display: fmtCount(phase.left_out_at_receipt),
              }),
              "tp-body",
            ),
          );
        }
      }
    } else {
      card.append(createText(doc, "h3", tr("windows.ui.takeoutphotos.completed.received.heading"), "tp-heading"));
      if (phase.received_count > 1 && phase.earliest_date && phase.latest_date && phase.earliest_date !== phase.latest_date) {
        card.append(
          createText(
            doc,
            "p",
            tr("windows.ui.takeoutphotos.completed.received.span", {
              display: fmtCount(phase.received_count),
              earliest: phase.earliest_date,
              latest: phase.latest_date,
            }),
            "tp-body",
          ),
        );
      } else if (phase.earliest_date || phase.latest_date) {
        card.append(
          createText(
            doc,
            "p",
            tr("windows.ui.takeoutphotos.completed.received.single", {
              count: phase.received_count,
              display: fmtCount(phase.received_count),
              date: phase.earliest_date ?? phase.latest_date ?? "",
            }),
            "tp-body",
          ),
        );
      } else {
        card.append(
          createText(
            doc,
            "p",
            tr("windows.ui.takeoutphotos.completed.received.plain", {
              count: phase.received_count,
              display: fmtCount(phase.received_count),
            }),
            "tp-body",
          ),
        );
      }
      if (phase.matched_on_receipt > 0) {
        card.append(
          createText(
            doc,
            "p",
            tr("windows.ui.takeoutphotos.completed.othermatched", {
              count: phase.matched_on_receipt,
              display: fmtCount(phase.matched_on_receipt),
            }),
            "tp-body",
          ),
        );
      }
      if (phase.suppressed_at_receipt > 0) {
        card.append(
          createText(
            doc,
            "p",
            tr("windows.ui.takeoutphotos.completed.othersuppressed", {
              count: phase.suppressed_at_receipt,
              display: fmtCount(phase.suppressed_at_receipt),
            }),
            "tp-body",
          ),
        );
      }
      if (phase.left_out_at_receipt > 0) {
        card.append(
          createText(
            doc,
            "p",
            tr("windows.ui.takeoutphotos.completed.otherleftout", {
              count: phase.left_out_at_receipt,
              display: fmtCount(phase.left_out_at_receipt),
            }),
            "tp-body",
          ),
        );
      }
      card.append(
        createText(
          doc,
          "p",
          tr("windows.ui.takeoutphotos.completed.availability", { count: phase.received_count }),
          "tp-caption",
        ),
      );
    }

    card.append(
      createText(
        doc,
        "p",
        tr(
          phase.received_count > 0
            ? "windows.ui.takeoutphotos.completed.maincopyreceived"
            : "windows.ui.takeoutphotos.completed.maincopyplain",
        ),
        "tp-caption",
      ),
    );

    const detailRows: string[] = [];
    if (phase.matched_on_receipt > 0) {
      detailRows.push(
        tr("windows.ui.takeoutphotos.details.linked", {
          count: phase.matched_on_receipt,
          display: fmtCount(phase.matched_on_receipt),
        }),
      );
    }
    if (phase.suppressed_at_receipt > 0) {
      detailRows.push(
        tr("windows.ui.takeoutphotos.details.suppressed", {
          count: phase.suppressed_at_receipt,
          display: fmtCount(phase.suppressed_at_receipt),
        }),
      );
    }
    if (phase.left_out_at_receipt > 0) {
      detailRows.push(
        tr("windows.ui.takeoutphotos.details.leftoutreceipt", {
          count: phase.left_out_at_receipt,
          display: fmtCount(phase.left_out_at_receipt),
        }),
      );
    }
    if (phase.locally_collapsed_copies > 0) {
      detailRows.push(
        tr("windows.ui.takeoutphotos.details.localdups", {
          count: phase.locally_collapsed_copies,
          display: fmtCount(phase.locally_collapsed_copies),
        }),
      );
    }
    if (phase.skipped_unsupported_format > 0) {
      detailRows.push(
        tr("windows.ui.takeoutphotos.details.unsupported", {
          count: phase.skipped_unsupported_format,
          display: fmtCount(phase.skipped_unsupported_format),
        }),
      );
    }
    if (phase.left_out_total > 0) {
      detailRows.push(
        tr("windows.ui.takeoutphotos.details.otherleftout", {
          count: phase.left_out_total,
          display: fmtCount(phase.left_out_total),
        }),
      );
    }
    if (phase.skipped_unreadable > 0) {
      detailRows.push(
        tr("windows.ui.takeoutphotos.details.unreadable", {
          count: phase.skipped_unreadable,
          display: fmtCount(phase.skipped_unreadable),
        }),
      );
    }
    if (detailRows.length > 0) {
      const fold = createEl(doc, "details", "tp-fold");
      fold.append(createText(doc, "summary", tr("windows.ui.takeoutphotos.details.summary"), "tp-fold-summary"));
      const ul = createEl(doc, "ul", "tp-fold-list");
      for (const row of detailRows) ul.append(createText(doc, "li", row, "tp-fold-item"));
      fold.append(ul);
      card.append(fold);
    }

    const actions = createEl(doc, "div", "tp-actions");
    if (phase.import_id && opts.onOpenImport) {
      const importId = phase.import_id;
      actions.append(
        makeButton(tr("windows.ui.takeoutphotos.action.viewinjournal"), "primary", "open_import", false, () =>
          opts.onOpenImport?.(importId),
        ),
      );
    }
    actions.append(
      makeButton(tr("windows.ui.takeoutphotos.action.done"), "secondary", "dismiss_run", Boolean(currentCtx.busy), () =>
        dispatch("dismiss_run"),
      ),
    );
    card.append(actions);
  }

  function renderFailed(card: HTMLElement, phase: Extract<TakeoutPhotosPhase, { kind: "failed" }>): void {
    card.classList.add("tp-card--attention");
    card.setAttribute("data-tp-failed-reason", phase.reason);
    const busy = Boolean(currentCtx.busy);
    const partial = hasAnyReceipt(phase);
    const actions = createEl(doc, "div", "tp-actions");

    const addViewImportIfPresent = (): void => {
      if (phase.import_id && opts.onOpenImport) {
        const importId = phase.import_id;
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.viewinjournal"), "secondary", "open_import", false, () =>
            opts.onOpenImport?.(importId),
          ),
        );
      }
    };

    switch (phase.reason) {
      case "journal_unsupported":
        card.append(createText(doc, "h3", tr("windows.ui.takeoutphotos.unsupported.heading"), "tp-heading"));
        card.append(createText(doc, "p", tr("windows.ui.takeoutphotos.unsupported.body"), "tp-body"));
        // Windows never shows open_updates here.
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.close"), "secondary", "dismiss_run", busy, () =>
            dispatch("dismiss_run"),
          ),
        );
        break;
      case "encrypted_archive":
        card.append(createText(doc, "h3", tr("windows.ui.takeoutphotos.failed.encrypted.heading"), "tp-heading"));
        card.append(createText(doc, "p", tr("windows.ui.takeoutphotos.failed.encrypted.body"), "tp-body"));
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.choosefolder"), "secondary", "pick_folder", busy, () =>
            dispatch("pick_folder"),
          ),
        );
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.close"), "quiet", "dismiss_run", busy, () =>
            dispatch("dismiss_run"),
          ),
        );
        break;
      case "corrupt_archive":
      case "unreadable_archive":
        if (phase.input_kind === "folder") {
          card.append(createText(doc, "h3", tr("windows.ui.takeoutphotos.failed.folder.heading"), "tp-heading"));
          if (partial) appendRecapLines(card, phase, false);
          card.append(
            createText(
              doc,
              "p",
              tr(partial ? "windows.ui.takeoutphotos.failed.folder.bodypartial" : "windows.ui.takeoutphotos.failed.folder.body"),
              "tp-body",
            ),
          );
          actions.append(
            makeButton(tr("windows.ui.takeoutphotos.action.chooseanotherfolder"), "secondary", "pick_folder", busy, () =>
              dispatch("pick_folder"),
            ),
          );
        } else {
          card.append(createText(doc, "h3", tr("windows.ui.takeoutphotos.failed.archive.heading"), "tp-heading"));
          if (partial) appendRecapLines(card, phase, false);
          card.append(
            createText(
              doc,
              "p",
              tr(partial ? "windows.ui.takeoutphotos.failed.archive.bodypartial" : "windows.ui.takeoutphotos.failed.archive.body"),
              "tp-body",
            ),
          );
          actions.append(
            makeButton(tr("windows.ui.takeoutphotos.action.choosearchives"), "secondary", "pick_archives", busy, () =>
              dispatch("pick_archives"),
            ),
          );
        }
        addViewImportIfPresent();
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.close"), "quiet", "dismiss_run", busy, () =>
            dispatch("dismiss_run"),
          ),
        );
        break;
      case "insufficient_space":
        card.append(createText(doc, "h3", tr("windows.ui.takeoutphotos.failed.space.heading"), "tp-heading"));
        if (partial) appendRecapLines(card, phase, false);
        card.append(
          createText(
            doc,
            "p",
            tr(partial ? "windows.ui.takeoutphotos.failed.space.bodypartial" : "windows.ui.takeoutphotos.failed.space.body"),
            "tp-body",
          ),
        );
        if (phase.can_retry) {
          actions.append(
            makeButton(tr("windows.ui.takeoutphotos.action.tryagain"), "secondary", "retry_run", busy, () =>
              dispatch("retry_run"),
            ),
          );
        }
        addViewImportIfPresent();
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.close"), "quiet", "dismiss_run", busy, () =>
            dispatch("dismiss_run"),
          ),
        );
        break;
      case "limit":
        if (phase.has_tgz) {
          card.append(createText(doc, "h3", tr("windows.ui.takeoutphotos.failed.limittgz.heading"), "tp-heading"));
          if (partial) appendRecapLines(card, phase, false);
          card.append(
            createText(
              doc,
              "p",
              tr(partial ? "windows.ui.takeoutphotos.failed.limittgz.bodypartial" : "windows.ui.takeoutphotos.failed.limittgz.body"),
              "tp-body",
            ),
          );
          actions.append(
            makeButton(tr("windows.ui.takeoutphotos.action.choosefolder"), "secondary", "pick_folder", busy, () =>
              dispatch("pick_folder"),
            ),
          );
        } else {
          card.append(createText(doc, "h3", tr("windows.ui.takeoutphotos.failed.limit.heading"), "tp-heading"));
          if (partial) appendRecapLines(card, phase, false);
          card.append(
            createText(
              doc,
              "p",
              tr(partial ? "windows.ui.takeoutphotos.failed.limit.bodypartial" : "windows.ui.takeoutphotos.failed.limit.body"),
              "tp-body",
            ),
          );
          if (phase.input_kind === "folder") {
            actions.append(
              makeButton(tr("windows.ui.takeoutphotos.action.chooseanotherfolder"), "secondary", "pick_folder", busy, () =>
                dispatch("pick_folder"),
              ),
            );
          } else {
            actions.append(
              makeButton(tr("windows.ui.takeoutphotos.action.choosearchives"), "secondary", "pick_archives", busy, () =>
                dispatch("pick_archives"),
              ),
            );
          }
        }
        // Capacity limits are non-retryable (never render retry_run).
        addViewImportIfPresent();
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.close"), "quiet", "dismiss_run", busy, () =>
            dispatch("dismiss_run"),
          ),
        );
        break;
      case "no_photos":
        card.append(createText(doc, "h3", tr("windows.ui.takeoutphotos.issue.notphotos.heading"), "tp-heading"));
        card.append(createText(doc, "p", tr("windows.ui.takeoutphotos.issue.notphotos.body"), "tp-body"));
        if (phase.input_kind === "folder") {
          actions.append(
            makeButton(tr("windows.ui.takeoutphotos.action.chooseanotherfolder"), "secondary", "pick_folder", busy, () =>
              dispatch("pick_folder"),
            ),
          );
        } else {
          actions.append(
            makeButton(tr("windows.ui.takeoutphotos.action.choosearchives"), "secondary", "pick_archives", busy, () =>
              dispatch("pick_archives"),
            ),
          );
        }
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.close"), "quiet", "dismiss_run", busy, () =>
            dispatch("dismiss_run"),
          ),
        );
        break;
      case "source_changed": {
        card.append(createText(doc, "h3", tr("windows.ui.takeoutphotos.interrupted.changedheading"), "tp-heading"));
        if (partial) {
          appendRecapLines(card, phase, false);
          card.append(createText(doc, "p", tr("windows.ui.takeoutphotos.interrupted.changedtransferbody"), "tp-body"));
        } else {
          card.append(createText(doc, "p", tr("windows.ui.takeoutphotos.interrupted.changedscanbody"), "tp-body"));
        }
        const freshAction = phase.input_kind === "folder" ? "pick_folder" : "pick_archives";
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.startfreshscan"), "secondary", freshAction, busy, () =>
            dispatch(freshAction),
          ),
        );
        addViewImportIfPresent();
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.close"), "quiet", "dismiss_run", busy, () =>
            dispatch("dismiss_run"),
          ),
        );
        break;
      }
      default:
        card.append(createText(doc, "h3", tr("windows.ui.takeoutphotos.failed.generic.heading"), "tp-heading"));
        if (partial) appendRecapLines(card, phase, false);
        card.append(
          createText(
            doc,
            "p",
            tr(partial ? "windows.ui.takeoutphotos.failed.generic.bodypartial" : "windows.ui.takeoutphotos.failed.generic.body"),
            "tp-body",
          ),
        );
        if (phase.can_retry) {
          actions.append(
            makeButton(tr("windows.ui.takeoutphotos.action.tryagain"), "secondary", "retry_run", busy, () =>
              dispatch("retry_run"),
            ),
          );
        }
        addViewImportIfPresent();
        actions.append(
          makeButton(tr("windows.ui.takeoutphotos.action.close"), "quiet", "dismiss_run", busy, () =>
            dispatch("dismiss_run"),
          ),
        );
        break;
    }

    card.append(actions);
  }

  function renderActiveRun(): void {
    activeRunRoot.replaceChildren();
    if (currentDoc.phase.kind === "idle") {
      return;
    }

    const card = createEl(doc, "section", "tp-card", {
      "data-tp-phase": currentDoc.phase.kind,
      "aria-live": "polite",
    });

    switch (currentDoc.phase.kind) {
      case "preparing":
        renderPreparing(card, currentDoc.phase);
        break;
      case "scanning":
        renderScanning(card, currentDoc.phase);
        break;
      case "ready_to_review":
        renderReadyToReview(card, currentDoc.phase);
        break;
      case "transferring":
        renderTransferring(card, currentDoc.phase);
        break;
      case "interrupted":
        renderInterrupted(card, currentDoc.phase);
        break;
      case "cancelled":
        renderCancelled(card, currentDoc.phase);
        break;
      case "completed":
        renderCompleted(card, currentDoc.phase);
        break;
      case "failed":
        renderFailed(card, currentDoc.phase);
        break;
    }

    activeRunRoot.append(card);
  }

  function render(): void {
    renderActiveRun();
    renderIdleCard();
  }

  function maybeAnnounce(phase: TakeoutPhotosPhase): void {
    if (!opts.announce) return;
    const key = phase.kind === "failed" ? `failed:${phase.reason}` : phase.kind;
    if (key === lastAnnouncedPhase) return;
    lastAnnouncedPhase = key;
    if (phase.kind === "ready_to_review") {
      opts.announce(tr("windows.ui.takeoutphotos.review.heading"));
    } else if (phase.kind === "completed") {
      const headingKey =
        phase.received_count > 0
          ? "windows.ui.takeoutphotos.completed.received.heading"
          : phase.matched_on_receipt > 0
            ? "windows.ui.takeoutphotos.completed.matched.heading"
            : "windows.ui.takeoutphotos.completed.stayedout.heading";
      opts.announce(tr(headingKey));
    } else if (phase.kind === "failed") {
      opts.announce(tr("windows.ui.takeoutphotos.failed.generic.heading"));
    }
  }

  function update(raw: unknown, ctx?: TakeoutPhotosContext): void {
    const next = parseTakeoutPhotosDocument(raw);
    if (
      next.phase.kind !== "transferring" ||
      (next.phase.run_id ?? null) !== confirmingCancelRunId
    ) {
      confirmingCancel = false;
      confirmingCancelRunId = null;
    }
    currentDoc = next;
    currentCtx = ctx ?? {};
    render();
    maybeAnnounce(next.phase);
  }

  render();

  return {
    activeRunRoot,
    idleCardRoot,
    update,
    getDocument: () => currentDoc,
  };
}
