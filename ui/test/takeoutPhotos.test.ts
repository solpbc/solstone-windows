// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
// @vitest-environment jsdom

import { describe, expect, it, vi } from "vitest";
import {
  canOpenTakeoutReview,
  canStartTakeoutScan,
  classifyEmptySelection,
  createTakeoutPhotosSlotController,
  isValidTakeoutImportId,
  isValidTakeoutReviewId,
  parseTakeoutPhotosDocument,
  takeoutPhotosTileSignal,
  type TakeoutPhotosDocument,
} from "../src/shell/takeoutPhotos";
import { importTileView } from "../src/shell/derive";

const VALID_REVIEW_ID = "a".repeat(64);
const VALID_IMPORT_ID = "20261211_183000";

function keyEcho(key: string, values?: Record<string, string | number>): string {
  if (!values || Object.keys(values).length === 0) return `[${key}]`;
  const pairs = Object.entries(values)
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([k, v]) => `${k}=${v}`)
    .join(",");
  return `[${key}|${pairs}]`;
}

function mountSlot() {
  const actions: Array<[string, string | undefined]> = [];
  const openedImports: string[] = [];
  const announcements: string[] = [];
  const ctrl = createTakeoutPhotosSlotController({
    onAction: (action, id) => {
      actions.push([action, id]);
    },
    onOpenImport: (importId) => {
      openedImports.push(importId);
    },
    announce: (msg) => {
      announcements.push(msg);
    },
    translate: keyEcho,
    formatCount: (n) => String(n),
    document,
  });
  return { ctrl, actions, openedImports, announcements };
}

describe("Takeout Photos isolated Windows component — parsing, guards, and DOM", () => {
  it("fails closed on null, empty, malformed JSON, or unknown availability/phase", () => {
    for (const bad of [
      null,
      undefined,
      "",
      "{not json",
      {},
      { service_available: true, availability: "unknown_future", phase: { kind: "idle" } },
      { service_available: true, availability: "ready", phase: { kind: "future_phase" } },
    ]) {
      const parsed = parseTakeoutPhotosDocument(bad);
      expect(parsed.service_available).toBe(false);
      expect(parsed.availability).toBe("service_unavailable");
      expect(parsed.phase.kind).toBe("idle");
      expect(canStartTakeoutScan(parsed)).toBe(false);
      expect(canOpenTakeoutReview(parsed)).toBe(false);
    }
  });

  it("validates 64-lowercase-hex review IDs and YYYYMMDD_HHMMSS import IDs strictly", () => {
    expect(isValidTakeoutReviewId(VALID_REVIEW_ID)).toBe(true);
    expect(isValidTakeoutReviewId("A".repeat(64))).toBe(false);
    expect(isValidTakeoutReviewId("a".repeat(63))).toBe(false);
    expect(isValidTakeoutReviewId("a".repeat(65))).toBe(false);
    expect(isValidTakeoutReviewId(`${"a".repeat(63)}g`)).toBe(false);
    expect(isValidTakeoutReviewId(null)).toBe(false);

    expect(isValidTakeoutImportId(VALID_IMPORT_ID)).toBe(true);
    expect(isValidTakeoutImportId("bad")).toBe(false);
  });

  it("enforces scan-start positive and negative twins across every precondition", () => {
    const readyPreparing = {
      service_available: true,
      availability: "ready",
      destination_mark: { words: "amber · pine", chips: [{ hex: "#e8913a", rotated: false }] },
      phase: {
        kind: "preparing",
        source: "manual",
        input_kind: "archives",
        items: [{ id: "1", display_name: "takeout-001.zip", size_bytes: 1024, part_number: 1, is_tgz: false }],
        total_bytes: 1024,
        has_tgz: false,
        unknown_total_parts: true,
        blocking_issue: null,
        can_start_scan: true,
      },
    };

    // Positive twin: scan export enabled and dispatches start_scan
    {
      const { ctrl, actions } = mountSlot();
      ctrl.update(readyPreparing);
      expect(ctrl.idleCardRoot.hidden).toBe(true);
      const scanBtn = ctrl.activeRunRoot.querySelector<HTMLButtonElement>('[data-tp-action="start_scan"]');
      expect(scanBtn).not.toBeNull();
      expect(scanBtn!.disabled).toBe(false);
      scanBtn!.click();
      expect(actions).toEqual([["start_scan", undefined]]);
    }

    // Negative twins: flipping any single precondition disables scan and blocks dispatch
    const negativeCases: Array<Record<string, unknown>> = [
      { ...readyPreparing, service_available: false },
      { ...readyPreparing, availability: "journal_offline" },
      { ...readyPreparing, availability: "journal_unsupported" },
      { ...readyPreparing, availability: "unpaired" },
      { ...readyPreparing, availability: "mark_unconfirmed" },
      { ...readyPreparing, availability: "service_unavailable" },
      { ...readyPreparing, phase: { ...readyPreparing.phase, can_start_scan: false } },
      {
        ...readyPreparing,
        phase: { ...readyPreparing.phase, blocking_issue: { kind: "missing_parts", missing_numbers: [2] } },
      },
    ];

    for (const raw of negativeCases) {
      const { ctrl, actions } = mountSlot();
      ctrl.update(raw);
      const scanBtn = ctrl.activeRunRoot.querySelector<HTMLButtonElement>('[data-tp-action="start_scan"]');
      if (scanBtn) {
        expect(scanBtn.disabled).toBe(true);
        scanBtn.click();
      }
      expect(actions.filter(([a]) => a === "start_scan")).toHaveLength(0);
    }
  });

  it("handles ready_to_review with exact 64-hex review_id and fails closed when missing/malformed", () => {
    // Valid 64-hex review_id -> dispatches ("open_review", review_id)
    {
      const { ctrl, actions } = mountSlot();
      ctrl.update({
        service_available: true,
        availability: "ready",
        destination_mark: null,
        phase: {
          kind: "ready_to_review",
          review_id: VALID_REVIEW_ID,
          input_kind: "archives",
          has_tgz: false,
          can_cancel: true,
          resuming: false,
        },
      });
      const openBtn = ctrl.activeRunRoot.querySelector<HTMLButtonElement>('[data-tp-action="open_review"]');
      const cancelBtn = ctrl.activeRunRoot.querySelector<HTMLButtonElement>('[data-tp-action="cancel_run"]');
      expect(openBtn).not.toBeNull();
      expect(openBtn!.disabled).toBe(false);
      expect(cancelBtn).not.toBeNull();
      expect(cancelBtn!.disabled).toBe(false);
      // Zero desktop confirm_import or select_range controls
      expect(ctrl.activeRunRoot.querySelector('[data-tp-action="confirm_import"]')).toBeNull();
      expect(ctrl.activeRunRoot.querySelector('[data-tp-action="select_range"]')).toBeNull();

      openBtn!.click();
      cancelBtn!.click();
      expect(actions).toEqual([
        ["open_review", VALID_REVIEW_ID],
        ["cancel_run", undefined],
      ]);
    }

    // Missing or malformed review_id -> open_review disabled, cancel stays enabled
    for (const badId of [null, "", "not-hex", "A".repeat(64)]) {
      const { ctrl, actions } = mountSlot();
      ctrl.update({
        service_available: true,
        availability: "ready",
        destination_mark: null,
        phase: {
          kind: "ready_to_review",
          review_id: badId,
          input_kind: "folder",
          has_tgz: false,
          can_cancel: true,
        },
      });
      const openBtn = ctrl.activeRunRoot.querySelector<HTMLButtonElement>('[data-tp-action="open_review"]');
      const cancelBtn = ctrl.activeRunRoot.querySelector<HTMLButtonElement>('[data-tp-action="cancel_run"]');
      expect(openBtn!.disabled).toBe(true);
      openBtn!.click();
      expect(actions).toEqual([]);
      expect(cancelBtn!.disabled).toBe(false);
    }
  });

  it("never renders open_updates on Windows journal_unsupported (availability or failed)", () => {
    for (const raw of [
      {
        service_available: false,
        availability: "journal_unsupported",
        destination_mark: null,
        phase: { kind: "idle" },
      },
      {
        service_available: true,
        availability: "ready",
        destination_mark: null,
        phase: {
          kind: "failed",
          reason: "journal_unsupported",
          received_count: 0,
          can_retry: false,
        },
      },
    ]) {
      const { ctrl } = mountSlot();
      ctrl.update(raw);
      expect(ctrl.idleCardRoot.querySelector('[data-tp-action="open_updates"]')).toBeNull();
      expect(ctrl.activeRunRoot.querySelector('[data-tp-action="open_updates"]')).toBeNull();
    }
  });

  it("renders failed.reason=limit with can_retry forced false, TGZ vs ZIP/folder branching, null counts, and partial receipts", () => {
    // TGZ limit with partial matched_on_receipt > 0 and received_count == 0
    {
      const { ctrl, actions, openedImports } = mountSlot();
      ctrl.update({
        service_available: true,
        availability: "ready",
        destination_mark: null,
        phase: {
          kind: "failed",
          input_kind: "archives",
          has_tgz: true,
          reason: "limit",
          received_count: 0,
          matched_on_receipt: 4,
          import_id: VALID_IMPORT_ID,
          can_retry: true, // parser must force false for limit
        },
      });
      expect(ctrl.getDocument().phase.kind).toBe("failed");
      if (ctrl.getDocument().phase.kind === "failed") {
        expect(ctrl.getDocument().phase.can_retry).toBe(false);
      }
      expect(ctrl.activeRunRoot.querySelector('[data-tp-action="retry_run"]')).toBeNull();
      expect(ctrl.activeRunRoot.textContent).toContain("windows.ui.takeoutphotos.failed.limittgz.heading");
      expect(ctrl.activeRunRoot.querySelector('[data-tp-recap="matched"]')).not.toBeNull();
      ctrl.activeRunRoot.querySelector<HTMLButtonElement>('[data-tp-action="pick_folder"]')!.click();
      ctrl.activeRunRoot.querySelector<HTMLButtonElement>('[data-tp-action="open_import"]')!.click();
      expect(actions).toEqual([["pick_folder", undefined]]);
      expect(openedImports).toEqual([VALID_IMPORT_ID]);
    }

    // ZIP limit with null received_count (corrupt-checkpoint / null-count safety)
    {
      const { ctrl, actions } = mountSlot();
      ctrl.update({
        service_available: true,
        availability: "ready",
        destination_mark: null,
        phase: {
          kind: "failed",
          input_kind: "archives",
          has_tgz: false,
          reason: "limit",
          received_count: null,
          can_retry: false,
        },
      });
      expect(ctrl.activeRunRoot.querySelector('[data-tp-action="retry_run"]')).toBeNull();
      expect(ctrl.activeRunRoot.textContent).toContain("windows.ui.takeoutphotos.failed.limit.heading");
      ctrl.activeRunRoot.querySelector<HTMLButtonElement>('[data-tp-action="pick_archives"]')!.click();
      expect(actions).toEqual([["pick_archives", undefined]]);
    }

    // no_photos on folder
    {
      const { ctrl, actions } = mountSlot();
      ctrl.update({
        service_available: true,
        availability: "ready",
        destination_mark: null,
        phase: {
          kind: "failed",
          input_kind: "folder",
          reason: "no_photos",
          received_count: 0,
          can_retry: false,
        },
      });
      expect(ctrl.activeRunRoot.textContent).toContain("windows.ui.takeoutphotos.issue.notphotos.heading");
      ctrl.activeRunRoot.querySelector<HTMLButtonElement>('[data-tp-action="pick_folder"]')!.click();
      expect(actions).toEqual([["pick_folder", undefined]]);
    }
  });

  it("distinguishes all three empty-selection outcomes including HEIC-only and its negative twin", () => {
    const base = {
      kind: "completed" as const,
      import_id: null,
      received_count: 0,
      matched_on_receipt: 0,
      suppressed_at_receipt: 0,
      left_out_at_receipt: 0,
      locally_collapsed_copies: 0,
      left_out_total: 0,
      earliest_date: null,
      latest_date: null,
    };

    // 1) Videos-only / zero photos found
    expect(classifyEmptySelection({ ...base, scanned_total: 0, skipped_unsupported_format: 0, skipped_unreadable: 0 })).toBe(
      "no_photos_found",
    );

    // 2) HEIC-only: all 10 checked photo files unsupported -> no_eligible_photos
    {
      const { ctrl } = mountSlot();
      ctrl.update({
        service_available: true,
        availability: "ready",
        destination_mark: null,
        phase: { ...base, scanned_total: 10, skipped_unsupported_format: 10, skipped_unreadable: 0 },
      });
      const card = ctrl.activeRunRoot.querySelector('[data-tp-phase="completed"]');
      expect(card?.getAttribute("data-tp-empty-selection")).toBe("no_eligible_photos");
      expect(card?.textContent).toContain("windows.ui.takeoutphotos.empty.noeligible.heading");
      expect(card?.textContent).toContain("windows.ui.takeoutphotos.transfer.unsupportedskipped");
    }

    // 3) Negative twin: 10 checked, 3 unsupported + 1 unreadable (< 10) -> no_memorable_photos
    {
      const { ctrl } = mountSlot();
      ctrl.update({
        service_available: true,
        availability: "ready",
        destination_mark: null,
        phase: { ...base, scanned_total: 10, skipped_unsupported_format: 3, skipped_unreadable: 1 },
      });
      const card = ctrl.activeRunRoot.querySelector('[data-tp-phase="completed"]');
      expect(card?.getAttribute("data-tp-empty-selection")).toBe("no_memorable_photos");
      expect(card?.textContent).toContain("windows.ui.takeoutphotos.empty.nomemorable.heading");
    }
  });

  it("guards mid-transfer cancel with inline confirmation when receipts > 0 and preserves restart null-count interrupted state", () => {
    const { ctrl, actions } = mountSlot();
    ctrl.update({
      service_available: true,
      availability: "ready",
      destination_mark: null,
      phase: {
        kind: "transferring",
        run_id: "r1",
        import_id: VALID_IMPORT_ID,
        has_tgz: false,
        chosen_total: 10,
        received_count: 3,
        matched_on_receipt: 1,
        suppressed_at_receipt: 0,
        left_out_at_receipt: 0,
        pending_to_deliver: 6,
        can_cancel: true,
      },
    });
    ctrl.activeRunRoot.querySelector<HTMLButtonElement>('[data-tp-action="cancel_run"]')!.click();
    expect(actions).toEqual([]);
    expect(ctrl.activeRunRoot.querySelector('[data-tp-cancel-confirm="true"]')).not.toBeNull();
    ctrl.activeRunRoot.querySelector<HTMLButtonElement>('[data-tp-action="confirm_cancel"]')!.click();
    expect(actions).toEqual([["cancel_run", undefined]]);

    // Restart checkpoint with null counts offers archive relocate + folder pick + stop here
    ctrl.update({
      service_available: true,
      availability: "ready",
      destination_mark: null,
      phase: {
        kind: "interrupted",
        stage_before_interrupt: "transferring",
        reason: "app_restarted",
        chosen_total: null,
        received_count: null,
        matched_on_receipt: null,
        remaining_count: null,
        auto_resumes_when_online: false,
        can_resume_in_place: false,
        can_relocate: true,
      },
    });
    expect(ctrl.activeRunRoot.querySelector('[data-tp-action="relocate_export"]')).not.toBeNull();
    expect(ctrl.activeRunRoot.querySelector('[data-tp-action="pick_folder"]')).not.toBeNull();
    expect(ctrl.activeRunRoot.querySelector('[data-tp-action="dismiss_run"]')).not.toBeNull();
  });

  it("maps active phases cleanly onto Import tile rollup signals (scanning never says sending)", () => {
    const mk = (phase: TakeoutPhotosDocument["phase"]): TakeoutPhotosDocument => ({
      service_available: true,
      availability: "ready",
      destination_mark: null,
      phase,
    });
    expect(takeoutPhotosTileSignal(mk({ kind: "idle" }))).toBeNull();
    expect(
      takeoutPhotosTileSignal(
        mk({
          kind: "scanning",
          stage: "reading_local",
          input_kind: "archives",
          has_tgz: false,
          parts_done: 1,
          parts_total: 2,
          items_checked: 100,
          photos_found: 90,
          unsupported_format_skipped: 0,
          unreadable_skipped: 0,
          fraction: 0.5,
          can_cancel: true,
        }),
      )?.priority,
    ).toBe("scanning");
    expect(
      takeoutPhotosTileSignal(
        mk({
          kind: "ready_to_review",
          review_id: VALID_REVIEW_ID,
          input_kind: "archives",
          has_tgz: false,
          can_cancel: true,
          resuming: false,
        }),
      )?.priority,
    ).toBe("ready_to_review");
    expect(
      takeoutPhotosTileSignal(
        mk({
          kind: "failed",
          input_kind: "archives",
          has_tgz: false,
          reason: "limit",
          error_message: null,
          received_count: 0,
          matched_on_receipt: 0,
          suppressed_at_receipt: 0,
          left_out_at_receipt: 0,
          import_id: null,
          can_retry: false,
        }),
      )?.priority,
    ).toBe("needs_attention");
  });

  it("calls vi.fn onOpenImport cleanly when completed has valid import_id and renders textContent safely", () => {
    const onOpenImport = vi.fn();
    const ctrl = createTakeoutPhotosSlotController({
      onAction: vi.fn(),
      onOpenImport,
      translate: keyEcho,
      formatCount: String,
      document,
    });
    ctrl.update({
      service_available: true,
      availability: "ready",
      destination_mark: null,
      phase: {
        kind: "completed",
        import_id: VALID_IMPORT_ID,
        scanned_total: 100,
        received_count: 5,
        matched_on_receipt: 2,
        suppressed_at_receipt: 0,
        left_out_at_receipt: 0,
        locally_collapsed_copies: 1,
        skipped_unsupported_format: 3,
        skipped_unreadable: 0,
        left_out_total: 89,
        earliest_date: "2024-01",
        latest_date: "2026-11",
      },
    });
    ctrl.activeRunRoot.querySelector<HTMLButtonElement>('[data-tp-action="open_import"]')!.click();
    expect(onOpenImport).toHaveBeenCalledWith(VALID_IMPORT_ID);
  });

  it("rolls takeoutPhotosSignal into importTileView with worst-signal-wins priority", () => {
    const idleScanning = importTileView({
      rows: [],
      waitingForJournal: false,
      needsAttention: false,
      takeoutPhotosSignal: { priority: "scanning", subline: "sub-scan" },
    });
    expect(idleScanning.word).toBe("scanning");
    expect(idleScanning.sub).toBe("sub-scan");

    const sendingBeatsScanning = importTileView({
      rows: [{ name: "export.zip", state: "sending" }],
      waitingForJournal: false,
      needsAttention: false,
      takeoutPhotosSignal: { priority: "scanning", subline: "sub-scan" },
    });
    expect(sendingBeatsScanning.word).toBe("sending");

    const tpReviewBeatsOrdinarySending = importTileView({
      rows: [{ name: "export.zip", state: "sending" }],
      waitingForJournal: false,
      needsAttention: false,
      takeoutPhotosSignal: { priority: "ready_to_review", subline: "sub-review" },
    });
    expect(tpReviewBeatsOrdinarySending.word).toBe("ready to review");
    expect(tpReviewBeatsOrdinarySending.sub).toBe("sub-review");

    const tpAttentionBeatsOrdinaryReview = importTileView({
      rows: [{ name: "export.zip", state: "ready_to_review" }],
      waitingForJournal: false,
      needsAttention: false,
      takeoutPhotosSignal: { priority: "needs_attention", subline: "sub-attn" },
    });
    expect(tpAttentionBeatsOrdinaryReview.word).toBe("needs attention");
    expect(tpAttentionBeatsOrdinaryReview.sub).toBe("sub-attn");
  });
});
