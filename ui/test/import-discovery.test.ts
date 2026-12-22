// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
// @vitest-environment jsdom

import "./setup";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";

import {
  DEFAULT_TRANSFER_LIMIT_BYTES,
  canRenderWholeFileConfirmation,
  checkEmptyKind,
  confirmationBodyKey,
  confirmationBodyText,
  confirmationPrimaryButtonText,
  effectivePhotosNotesKind,
  folderDisplayName,
  formatBinarySize,
  groupCheckRows,
  issueMessageKey,
  markMatchesDestination,
  parseImportDiscoveryState,
  confirmDiscoveryStopCompleted,
  isDiscoveryStateLockedOrCleared,
  rowCanChoose,
  rowGuaranteeText,
  rowMixedCaveatText,
  rowReasonText,
  skippedSummaryKind,
  type ImportDiscoveryCheck,
  type ImportDiscoveryRow,
  type ImportDiscoveryState,
} from "../src/discovery";
import { t } from "../src/i18n";
import * as app from "../src/main";
import { importTileView } from "../src/shell/derive";
import { observingDump, sampleMarkSpec } from "./fixtures";

const invokeMock = vi.mocked(invoke);

function deskDump(phase: "paired" | "not_paired" | "awaiting_confirmation" = "paired") {
  const base = observingDump();
  return {
    ...base,
    app_state: "idle",
    sync: {
      ...base.sync,
      pairing: {
        ...base.sync.pairing,
        phase,
        mark: phase === "not_paired" ? null : sampleMarkSpec("amber", "pine"),
      },
      journal_link: phase === "paired" ? "connected" : null,
      imports_waiting: 0,
      imports_ready_to_review: 0,
      imports_need_owner: false,
    },
    setup: {
      sequence_enabled: true,
      mic: false,
      system_audio: false,
      screen: false,
      start_at_login: false,
      wizard: "done",
      notice_dismissed: true,
      desktop_activity: false,
      desktop_activity_allowed: true,
      desktop_activity_through_pause: false,
      desktop_activity_window_titles: true,
      desktop_activity_page_addresses: true,
    },
  } as typeof base;
}

function makeRow(overrides: Partial<ImportDiscoveryRow> & { id: string; name: string }): ImportDiscoveryRow {
  return {
    id: overrides.id,
    name: overrides.name,
    size: overrides.size !== undefined ? overrides.size : 42_000_000,
    modified: overrides.modified !== undefined ? overrides.modified : 1_765_400_000,
    kind: overrides.kind ?? "keep",
    mixed: overrides.mixed ?? false,
    oversize: overrides.oversize ?? false,
    size_limit: overrides.size_limit !== undefined ? overrides.size_limit : null,
    dismissed: overrides.dismissed ?? false,
    can_choose: overrides.can_choose ?? true,
    part: overrides.part !== undefined ? overrides.part : null,
    gap: overrides.gap ?? false,
    group_id: overrides.group_id !== undefined ? overrides.group_id : null,
    includes_photos: overrides.includes_photos ?? false,
    whole_zip_notes_kind: overrides.whole_zip_notes_kind !== undefined ? overrides.whole_zip_notes_kind : null,
  };
}

function makeCheck(overrides: Partial<ImportDiscoveryCheck> = {}): ImportDiscoveryCheck {
  return {
    id: overrides.id ?? "chk-1",
    location: overrides.location ?? "C:\\Users\\Alex\\Downloads",
    phase: overrides.phase ?? "complete",
    last_success: overrides.last_success !== undefined ? overrides.last_success : 1_765_400_000,
    skipped: overrides.skipped ?? 0,
    reasons: overrides.reasons ?? [],
    can_repeat: overrides.can_repeat ?? true,
    overlaps_folders: overrides.overlaps_folders ?? false,
    rows: overrides.rows ?? [],
  };
}

function makeState(overrides: Partial<ImportDiscoveryState> = {}): ImportDiscoveryState {
  return {
    one_time: overrides.one_time !== undefined ? overrides.one_time : null,
    repeat_check: overrides.repeat_check !== undefined ? overrides.repeat_check : null,
    unseen: overrides.unseen ?? 0,
    issue: overrides.issue !== undefined ? overrides.issue : null,
    confirmation: overrides.confirmation !== undefined ? overrides.confirmation : null,
    capability_issue: overrides.capability_issue !== undefined ? overrides.capability_issue : null,
    default_location: overrides.default_location !== undefined ? overrides.default_location : "C:\\Users\\Alex\\Downloads",
    default_unavailable_reason:
      overrides.default_unavailable_reason !== undefined ? overrides.default_unavailable_reason : null,
  };
}

function mountImportPane(
  state: ImportDiscoveryState | null,
  phase: "paired" | "not_paired" | "awaiting_confirmation" = "paired",
): HTMLDivElement {
  const root = document.createElement("div");
  document.body.replaceChildren(root);
  app.__test__.setRoot(root);
  app.__test__.setLabel("settings");
  app.__test__.setHealth(deskDump(phase));
  app.__test__.setImport({
    rows: [],
    recent: "",
    recent_receipts: [],
    interrupted: false,
    waiting: 0,
    needs_owner: false,
    available: true,
  });
  app.__test__.setImportDiscovery(state);
  app.__test__.openDeskSource("import");
  return root;
}

describe("desktop import discovery — pure wire & presentation contract", () => {
  it("round-trips exact snake_case wire JSON, ignores unknown keys, and covers all issue and capability codes", () => {
    const rawJson = JSON.stringify({
      one_time: {
        id: "chk-one",
        location: "C:\\Users\\Alex\\Downloads\\",
        phase: "partial",
        last_success: 1765400100,
        skipped: 2,
        reasons: ["cloud", "limit", "future_unknown_reason"],
        can_repeat: true,
        overlaps_folders: true,
        future_check_field: "ignored",
        rows: [
          {
            id: "row-enex",
            name: "archive.enex",
            size: 2_684_354_560,
            modified: 1765390000,
            kind: "enex",
            mixed: false,
            oversize: true,
            size_limit: 2_147_483_648,
            dismissed: false,
            can_choose: false,
            gap: false,
            group_id: null,
            future_row_flag: true,
          },
        ],
      },
      repeat_check: null,
      unseen: 3,
      issue: "gone",
      confirmation: {
        id: "cfm-1",
        row_id: "row-enex",
        destination: "amber · pine",
        scope: "whole_file",
        future_confirm_field: 123,
      },
      capability_issue: "offline",
      default_location: null,
      default_unavailable_reason: "home",
      future_top_level: { ok: true },
    });

    const parsed = parseImportDiscoveryState(rawJson);
    expect(parsed).not.toBeNull();
    expect(parsed?.unseen).toBe(3);
    expect(parsed?.issue).toBe("gone");
    expect(parsed?.capability_issue).toBe("offline");
    expect(parsed?.default_unavailable_reason).toBe("home");
    expect(parsed?.one_time?.overlaps_folders).toBe(true);
    expect(parsed?.one_time?.reasons).toEqual(["cloud", "limit"]);
    expect(parsed?.one_time?.rows[0].size_limit).toBe(2_147_483_648);
    expect(folderDisplayName(parsed!.one_time!.location)).toBe("Downloads");
    expect(folderDisplayName("C:\\")).toBe("C:\\");
    expect(folderDisplayName("/")).toBe("/");

    // Distinct catalog keys for all 5 issue codes
    const issueKeys = new Set(
      (["changed", "gone", "unavailable", "access", "failed"] as const).map((code) => issueMessageKey(code)),
    );
    expect(issueKeys.size).toBe(5);

    // Binary GiB formatting uses exact same unit for both size and limit
    expect(formatBinarySize(DEFAULT_TRANSFER_LIMIT_BYTES)).toBe("4 GiB");
    expect(formatBinarySize(2_147_483_648)).toBe("2 GiB");
    expect(formatBinarySize(5_798_205_850)).toBe("5.4 GiB");
  });

  it("enforces Home import tile precedence (3A) strictly below active statuses", () => {
    const idleUnseen1 = importTileView({ rows: [], waitingForJournal: false, needsAttention: false, discoveryUnseen: 1 });
    expect(idleUnseen1.word).toBe("");
    expect(idleUnseen1.sub).toBe(t("windows.import.tilediscovery", { count: 1 }));
    expect(idleUnseen1.ariaLabel).toBe(t("windows.import.tilediscoverya11y", { count: 1 }));

    const idleUnseen3 = importTileView({ rows: [], waitingForJournal: false, needsAttention: false, discoveryUnseen: 3 });
    expect(idleUnseen3.word).toBe("");
    expect(idleUnseen3.sub).toBe(t("windows.import.tilediscovery", { count: 3 }));

    const idleZero = importTileView({ rows: [], waitingForJournal: false, needsAttention: false, discoveryUnseen: 0 });
    expect(idleZero.word).toBe("");
    expect(idleZero.sub).toBe(t("windows.ui.files"));

    // Every active status beats unseen > 0
    for (const [state, expectedWord] of [
      ["refused", "needs attention"],
      ["ready_to_review", "ready to review"],
      ["sending", "sending"],
      ["paused", "paused"],
      ["waiting", "waiting"],
    ] as const) {
      const tile = importTileView({
        rows: [{ name: "export.zip", state }],
        waitingForJournal: false,
        needsAttention: false,
        discoveryUnseen: 4,
      });
      expect(tile.word).toBe(expectedWord);
      expect(tile.sub).not.toBe(t("windows.import.tilediscovery", { count: 4 }));
    }
  });

  it("distinguishes all four empty/partial shapes and limit vs counted skip summaries", () => {
    expect(checkEmptyKind(makeCheck({ phase: "complete", rows: [] }))).toBe("empty_clean");
    expect(checkEmptyKind(makeCheck({ phase: "partial", skipped: 2, reasons: ["cloud"], rows: [] }))).toBe("empty_partial");
    expect(
      checkEmptyKind(
        makeCheck({
          phase: "complete",
          rows: [makeRow({ id: "d1", name: "a.zip", dismissed: true })],
        }),
      ),
    ).toBe("all_dismissed");
    expect(
      checkEmptyKind(
        makeCheck({
          phase: "partial",
          skipped: 1,
          reasons: ["busy"],
          rows: [makeRow({ id: "d1", name: "a.zip", dismissed: true })],
        }),
      ),
    ).toBe("all_dismissed");

    expect(skippedSummaryKind(makeCheck({ phase: "partial", skipped: 3, reasons: ["cloud"] }))).toEqual({
      kind: "counted",
      count: 3,
    });
    expect(skippedSummaryKind(makeCheck({ phase: "partial", skipped: 3, reasons: ["cloud", "limit"] }))).toEqual({
      kind: "limit",
    });
    expect(skippedSummaryKind(makeCheck({ phase: "partial", skipped: 0, reasons: ["limit"] }))).toEqual({
      kind: "limit",
    });
  });

  it("groups split parts by group_id, detects leading gaps [2, 3], ignores dismissed siblings as missing, and honors can_choose", () => {
    const { active } = groupCheckRows([
      makeRow({ id: "g1-p2", name: "takeout-002.zip", part: 2, gap: true, group_id: "series-a", can_choose: true }),
      makeRow({ id: "g1-p3", name: "takeout-003.zip", part: 3, gap: true, group_id: "series-a", can_choose: true }),
      makeRow({ id: "g2-p1", name: "other-001.zip", part: 1, gap: false, group_id: "series-b", can_choose: true }),
      makeRow({ id: "g2-p2", name: "other-002.zip", part: 2, gap: false, group_id: "series-b", dismissed: true }),
      makeRow({ id: "g2-p3", name: "other-003.zip", part: 3, gap: false, group_id: "series-b", can_choose: false }),
    ]);

    expect(active).toHaveLength(2);
    expect(active[0].kind).toBe("split");
    expect(active[1].kind).toBe("split");
    if (active[0].kind === "split" && active[1].kind === "split") {
      // Series A: [2, 3] detects leading missing part 1
      expect(active[0].missingParts).toEqual([1]);
      expect(active[0].hasGap).toBe(true);
      // Series B: part 2 is dismissed, NOT missing; gap is false
      expect(active[1].missingParts).toEqual([]);
      expect(active[1].hasGap).toBe(false);
    }

    expect(rowCanChoose(makeRow({ id: "r1", name: "a.zip", part: 1, can_choose: true, oversize: false }))).toBe(true);
    expect(rowCanChoose(makeRow({ id: "r2", name: "b.zip", can_choose: true, oversize: true }))).toBe(false);
    expect(rowCanChoose(makeRow({ id: "r3", name: "c.zip", can_choose: false, oversize: false }))).toBe(false);

    // Part numbers > 999 are ignored by parser; takeout_photos is never blocked by oversize
    const parsedEdge = parseImportDiscoveryState({
      one_time: {
        id: "chk-cap",
        location: "C:\\Users\\Alex\\Downloads",
        phase: "complete",
        rows: [
          { id: "huge-part", name: "t-9999.zip", kind: "keep", part: 9999, can_choose: true },
          { id: "tp-1", name: "takeout-photos.zip", kind: "takeout_photos", mixed: true, oversize: true, can_choose: true },
        ],
      },
    });
    expect(parsedEdge?.one_time?.rows[0].part).toBeNull();
    expect(parsedEdge?.one_time?.rows[1].oversize).toBe(false);
    expect(rowCanChoose(parsedEdge!.one_time!.rows[1])).toBe(true);
  });

  it("selects distinct size-known and size-absent 2A confirmation copy without double spaces", () => {
    const unsizedEnex = makeRow({ id: "e1", name: "notes.enex", kind: "enex", size: null });
    expect(confirmationBodyKey(unsizedEnex, false)).toBe("windows.import.discovery.confirmregularkeepableunsized");
    expect(confirmationBodyText(unsizedEnex)).not.toContain("  ");

    const sizedKeepMixed = makeRow({ id: "k1", name: "takeout.zip", kind: "keep", mixed: true, size: 120_000_000 });
    expect(confirmationBodyKey(sizedKeepMixed, true)).toBe("windows.import.discovery.confirmmixedkeepsized");

    const sizedGeminiMixed = makeRow({ id: "g1", name: "gemini.zip", kind: "gemini", mixed: true, size: 80_000_000 });
    expect(confirmationBodyKey(sizedGeminiMixed, true)).toBe("windows.import.discovery.confirmmixedgeminisized");
  });
});

describe("desktop import discovery — DOM wiring, IPC guards, polling, and focus", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    app.__test__.reset();
    Object.defineProperty(document, "visibilityState", { value: "visible", configurable: true });
    invokeMock.mockImplementation(async () => null);
  });

  it("never invokes import_discovery_* from non-settings windows and respects visibility on 2500ms polls", async () => {
    app.__test__.setLabel("about");
    await app.__test__.refreshImportDiscoveryStatus();
    await app.__test__.pollImportDiscoveryStatus();
    await app.__test__.runDiscoveryAction("check_downloads");
    expect(invokeMock).not.toHaveBeenCalledWith("import_discovery_state");
    expect(invokeMock).not.toHaveBeenCalledWith("import_discovery_action", expect.anything());

    app.__test__.setLabel("journal");
    await app.__test__.refreshImportDiscoveryStatus();
    expect(invokeMock).not.toHaveBeenCalledWith("import_discovery_state");

    app.__test__.setLabel("settings");
    app.__test__.setImportDiscovery(
      makeState({ one_time: makeCheck({ phase: "checking" }) }),
    );
    Object.defineProperty(document, "visibilityState", { value: "hidden", configurable: true });
    await app.__test__.pollImportDiscoveryStatus();
    expect(invokeMock).not.toHaveBeenCalledWith("import_discovery_state");

    // Idle discovery skips the 2.5 s timer poll even while visible.
    Object.defineProperty(document, "visibilityState", { value: "visible", configurable: true });
    app.__test__.setImportDiscovery(makeState());
    await app.__test__.pollImportDiscoveryStatus();
    expect(invokeMock).not.toHaveBeenCalledWith("import_discovery_state");

    // Active checking phase polls while visible.
    app.__test__.setImportDiscovery(
      makeState({ one_time: makeCheck({ phase: "checking" }) }),
    );
    await app.__test__.pollImportDiscoveryStatus();
    expect(invokeMock).toHaveBeenCalledWith("import_discovery_state");
  });

  it("gates enter (even when unseen=0) and deduplicates seen WITH rotating repeat_check.id on visible Import pane", async () => {
    const unseenState = makeState({
      unseen: 2,
      repeat_check: makeCheck({ id: "rep-1", last_success: 1_765_400_500 }),
    });
    const root = document.createElement("div");
    document.body.replaceChildren(root);
    app.__test__.setRoot(root);
    app.__test__.setLabel("settings");
    app.__test__.setHealth(deskDump("paired"));
    app.__test__.setImportDiscovery(unseenState);

    // Home / status pane open: must NOT send enter or seen
    app.__test__.rerender();
    await app.__test__.maybeEnterDiscoveryPane();
    await app.__test__.maybeMarkDiscoverySeen();
    expect(invokeMock).not.toHaveBeenCalledWith("import_discovery_action", { action: "enter" });
    expect(invokeMock).not.toHaveBeenCalledWith("import_discovery_action", { action: "seen", id: "rep-1" });

    // Hidden window on Import pane: must NOT send enter or seen
    Object.defineProperty(document, "visibilityState", { value: "hidden", configurable: true });
    app.__test__.openDeskSource("import");
    await app.__test__.maybeEnterDiscoveryPane();
    await app.__test__.maybeMarkDiscoverySeen();
    expect(invokeMock).not.toHaveBeenCalledWith("import_discovery_action", { action: "enter" });
    expect(invokeMock).not.toHaveBeenCalledWith("import_discovery_action", { action: "seen", id: "rep-1" });

    // Visible Import pane: sends enter (no id) ONCE and seen WITH repeat_check.id ONCE
    Object.defineProperty(document, "visibilityState", { value: "visible", configurable: true });
    let failFirstSeen = true;
    invokeMock.mockImplementation((cmd: string, payload?: Record<string, unknown>) => {
      if (cmd === "import_discovery_action" && payload?.action === "seen") {
        if (failFirstSeen) {
          failFirstSeen = false;
          return Promise.reject(new Error("transient"));
        }
        return Promise.resolve(makeState({ unseen: 0, repeat_check: makeCheck({ id: String(payload.id ?? "rep-1") }) }));
      }
      if (cmd === "import_discovery_action" && payload?.action === "enter") {
        return Promise.resolve(app.__test__.getImportDiscovery());
      }
      return Promise.resolve(null);
    });
    await app.__test__.maybeEnterDiscoveryPane();
    await app.__test__.maybeEnterDiscoveryPane();
    await app.__test__.maybeMarkDiscoverySeen();
    await app.__test__.maybeMarkDiscoverySeen();
    await app.__test__.maybeMarkDiscoverySeen();
    const enterCalls = invokeMock.mock.calls.filter(
      ([cmd, payload]) => cmd === "import_discovery_action" && (payload as { action?: string; id?: string })?.action === "enter",
    );
    expect(enterCalls).toHaveLength(1);
    expect((enterCalls[0][1] as { id?: string }).id).toBeUndefined();

    const seenCalls = invokeMock.mock.calls.filter(
      ([cmd, payload]) => cmd === "import_discovery_action" && (payload as { action?: string })?.action === "seen",
    );
    expect(seenCalls).toHaveLength(2);
    expect(seenCalls[0][1]).toEqual({ action: "seen", id: "rep-1" });
    expect(seenCalls[1][1]).toEqual({ action: "seen", id: "rep-1" });

    // Rotated repeat_check.id (late arrival) sends seen again with new id
    app.__test__.setImportDiscovery(
      makeState({
        unseen: 1,
        repeat_check: makeCheck({ id: "rep-2", last_success: 1_765_400_900 }),
      }),
    );
    await app.__test__.maybeMarkDiscoverySeen();
    expect(invokeMock).toHaveBeenCalledWith("import_discovery_action", { action: "seen", id: "rep-2" });

    // Leaving Import and returning with unseen=0 still sends enter once
    vi.clearAllMocks();
    app.__test__.setImportDiscovery(makeState({ unseen: 0 }));
    app.__test__.openDeskSource("status");
    app.__test__.openDeskSource("import");
    await Promise.resolve();
    expect(invokeMock).toHaveBeenCalledWith("import_discovery_action", { action: "enter" });
  });

  it("enforces zero-unconsented-transfer, mark-match gating in 2A, and immediate clear on stale confirm", async () => {
    const row1 = makeRow({ id: "row-1", name: "takeout-keep.zip", kind: "keep", mixed: true, size: 650_000_000 });
    const check = makeCheck({ id: "chk-1", rows: [row1] });
    const root = mountImportPane(makeState({ one_time: check }));

    // Reserved Takeout Photos slot mounts directly above find exports
    const photosSlot = root.querySelector("[data-takeout-photos-slot]");
    const discoveryCard = root.querySelector("[data-discovery-section='find-exports']");
    expect(photosSlot).not.toBeNull();
    expect(discoveryCard).not.toBeNull();
    expect(photosSlot?.nextElementSibling).toBe(discoveryCard);

    // Clicking import... invokes ONLY choose(row.id), never confirm
    const importBtn = root.querySelector<HTMLButtonElement>("[data-discovery-action='choose']");
    expect(importBtn).not.toBeNull();
    importBtn!.click();
    await Promise.resolve();
    expect(invokeMock).toHaveBeenCalledWith("import_discovery_action", { action: "choose", id: "row-1" });
    expect(invokeMock).not.toHaveBeenCalledWith(
      "import_discovery_action",
      expect.objectContaining({ action: "confirm" }),
    );

    // Render 2A confirmation with matching mark -> chips shown
    app.__test__.setImportDiscovery(
      makeState({
        one_time: check,
        confirmation: { id: "cfm-1", row_id: "row-1", destination: "amber · pine", scope: "whole_file" },
      }),
    );
    app.__test__.rerender();
    expect(root.querySelector("[data-discovery-confirm-id='cfm-1']")).not.toBeNull();
    expect(root.querySelectorAll("[data-discovery-confirm-id='cfm-1'] .desk-mark-chip")).toHaveLength(2);

    // Mismatched destination mark -> hides mismatched chips, still renders destination text
    app.__test__.setImportDiscovery(
      makeState({
        one_time: check,
        confirmation: { id: "cfm-2", row_id: "row-1", destination: "other · journal", scope: "whole_file" },
      }),
    );
    app.__test__.rerender();
    expect(root.querySelectorAll("[data-discovery-confirm-id='cfm-2'] .desk-mark-chip")).toHaveLength(0);

    // Clicking leave it here dispatches ONLY leave
    vi.clearAllMocks();
    const leaveBtn = root.querySelector<HTMLButtonElement>("[data-discovery-action='leave']");
    leaveBtn!.click();
    await Promise.resolve();
    expect(invokeMock).toHaveBeenCalledWith("import_discovery_action", { action: "leave" });

    // Clearing confirmation (e.g. OS session lock / backend clear) immediately closes 2A
    app.__test__.setImportDiscovery(makeState({ one_time: null, repeat_check: null, unseen: 0, confirmation: null }));
    app.__test__.rerender();
    expect(root.querySelector("[data-discovery-confirm-id]")).toBeNull();
  });

  it("keeps repeat A intact while checking B once, and gates enable_repeat behind two-step inline confirmation", async () => {
    const repeatA = makeCheck({ id: "rep-a", location: "C:\\Users\\Alex\\Downloads", rows: [] });
    const oneTimeB = makeCheck({
      id: "one-b",
      location: "C:\\Users\\Alex\\Desktop\\Backups",
      can_repeat: true,
      overlaps_folders: true,
      rows: [makeRow({ id: "r-b", name: "notes.enex", kind: "enex" })],
    });
    const root = mountImportPane(makeState({ repeat_check: repeatA, one_time: oneTimeB }));

    expect(root.querySelector("[data-discovery-check-kind='repeat']")).not.toBeNull();
    expect(root.querySelector("[data-discovery-check-kind='one_time']")).not.toBeNull();
    expect(root.textContent).toContain(t("windows.import.discovery.overlaponetime", { folder: "Backups" }));

    // First click opens inline switch confirmation without invoking enable_repeat
    vi.clearAllMocks();
    const switchOpenBtn = root.querySelector<HTMLButtonElement>("[data-discovery-action='switch_open']");
    expect(switchOpenBtn).not.toBeNull();
    switchOpenBtn!.click();
    expect(invokeMock).not.toHaveBeenCalled();
    expect(root.querySelector("[data-discovery-switch-confirm='one-b']")).not.toBeNull();

    // Clicking keep A closes switch confirm with zero backend call
    const keepBtn = root.querySelector<HTMLButtonElement>("[data-discovery-action='switch_keep']");
    keepBtn!.click();
    expect(invokeMock).not.toHaveBeenCalled();
    expect(root.querySelector("[data-discovery-switch-confirm='one-b']")).toBeNull();

    // Confirming switch folder dispatches enable_repeat(one_time.id)
    root.querySelector<HTMLButtonElement>("[data-discovery-action='switch_open']")!.click();
    root.querySelector<HTMLButtonElement>("[data-discovery-action='enable_repeat']")!.click();
    await Promise.resolve();
    expect(invokeMock).toHaveBeenCalledWith("import_discovery_action", { action: "enable_repeat", id: "one-b" });
  });

  it("preserves open <details> state and keyboard focus across poll refreshes, and never shows stopped receipt on error", async () => {
    const root = mountImportPane(makeState());
    const details = root.querySelector<HTMLDetailsElement>("[data-discovery-disclosure='what-looks-at']");
    expect(details).not.toBeNull();
    details!.open = true;
    details!.dispatchEvent(new Event("toggle"));

    const checkBtn = root.querySelector<HTMLButtonElement>("[data-discovery-action='check_downloads']");
    checkBtn!.focus();
    expect(document.activeElement).toBe(checkBtn);

    // Refresh with a different render fingerprint forces DOM re-patch while preserving disclosure and focus
    app.__test__.setImportDiscovery(
      makeState({ default_location: "C:\\Users\\Alex\\Downloads", unseen: 0, issue: "changed" }),
    );
    app.__test__.rerender();
    const nextDetails = root.querySelector<HTMLDetailsElement>("[data-discovery-disclosure='what-looks-at']");
    expect(nextDetails).not.toBeNull();
    expect(nextDetails).not.toBe(details);
    expect(nextDetails?.open).toBe(true);
    expect((document.activeElement as HTMLElement | null)?.dataset.discoveryAction).toBe("check_downloads");

    // Failed stop action must show error banner and NEVER show stopped receipt
    app.__test__.setImportDiscovery(makeState({ repeat_check: makeCheck({ id: "rep-err" }) }));
    app.__test__.rerender();
    invokeMock.mockRejectedValueOnce(new Error("ipc failed"));
    await app.__test__.runDiscoveryAction("stop");
    app.__test__.rerender();
    expect(root.querySelector("[data-discovery-error='true']")).not.toBeNull();
    expect(root.textContent).not.toContain(t("windows.import.discovery.stopped", { folder: "Downloads" }));
  });

  it("renders custom size_limit oversize rows without import action and pre-check capability/pairing states cleanly", () => {
    const oversizeRow = makeRow({
      id: "big-enex",
      name: "huge.enex",
      kind: "enex",
      size: 2_684_354_560, // 2.5 GiB
      size_limit: 2_147_483_648, // 2 GiB
      oversize: true,
      can_choose: false,
    });
    const root = mountImportPane(makeState({ one_time: makeCheck({ rows: [oversizeRow] }) }));
    const rowEl = root.querySelector("[data-discovery-row-id='big-enex']");
    expect(rowEl?.querySelector("[data-discovery-action='choose']")).toBeNull();
    expect(rowEl?.textContent).toContain(
      t("windows.import.discovery.oversizedetailsized", {
        size: formatBinarySize(2_684_354_560),
        limit: formatBinarySize(2_147_483_648),
      }),
    );

    // Unpaired and offline capability deferral
    const unpairedRoot = mountImportPane(makeState(), "not_paired");
    expect(unpairedRoot.textContent).toContain(t("windows.import.discovery.deferunpaired"));

    const offlineRoot = mountImportPane(makeState({ capability_issue: "offline" }), "paired");
    expect(offlineRoot.textContent).toContain(t("windows.import.discovery.deferoffline"));
    const retryCapBtn = offlineRoot.querySelector<HTMLButtonElement>("[data-discovery-action='retry_capabilities']");
    expect(retryCapBtn).not.toBeNull();
    invokeMock.mockClear();
    retryCapBtn!.click();
    expect(invokeMock).toHaveBeenCalledWith("import_discovery_action", { action: "enter" });
  });

  it("allows polling checking phase and clicking cancel while a scan action awaits, and ignores stale scan return", async () => {
    const root = mountImportPane(makeState());
    let resolveScan!: (value: unknown) => void;
    const scanPromise = new Promise<unknown>((resolve) => {
      resolveScan = resolve;
    });
    const checkingState = makeState({
      one_time: makeCheck({ id: "chk-live", phase: "checking", rows: [] }),
    });
    const postCancelState = makeState({ one_time: null });
    const staleFinishedState = makeState({
      one_time: makeCheck({ id: "chk-live", phase: "complete", rows: [makeRow({ id: "stale-row" })] }),
    });

    invokeMock.mockImplementation((cmd: string, args?: Record<string, unknown>) => {
      if (cmd === "import_discovery_action" && args?.action === "check_downloads") {
        return scanPromise;
      }
      if (cmd === "import_discovery_state") {
        // First poll sees checking; post-cancel reconcile sees idle post-cancel state.
        const cancelled = invokeMock.mock.calls.some(
          ([c, a]) => c === "import_discovery_action" && (a as Record<string, unknown> | undefined)?.action === "cancel",
        );
        return Promise.resolve(cancelled ? postCancelState : checkingState);
      }
      if (cmd === "import_discovery_action" && args?.action === "cancel") {
        return Promise.resolve(postCancelState);
      }
      return Promise.resolve(null);
    });

    // Start blocking check_downloads action
    const inFlight = app.__test__.runDiscoveryAction("check_downloads");
    // Poll must still run while scan is in flight and surface the checking phase + enabled Cancel button
    await app.__test__.pollImportDiscoveryStatus();
    app.__test__.rerender();

    const cancelBtn = root.querySelector<HTMLButtonElement>("[data-discovery-action='cancel']");
    expect(cancelBtn).not.toBeNull();
    expect(cancelBtn?.disabled).toBe(false);

    // Click Cancel while check_downloads is still pending
    cancelBtn!.click();
    await Promise.resolve();
    await Promise.resolve();
    expect(invokeMock).toHaveBeenCalledWith("import_discovery_action", { action: "cancel", id: "chk-live" });

    // Stale scan finally resolves with old results; UI must reconcile to postCancelState, never stale-row
    resolveScan(staleFinishedState);
    await inFlight;
    app.__test__.rerender();
    expect(app.__test__.getImportDiscovery()?.one_time).toBeNull();
    expect(root.querySelector("[data-discovery-row-id='stale-row']")).toBeNull();
  });

  it("announces discovery issues without being clobbered by recent import copy, fails closed on unknown confirmation scope, matches spaced/unspaced journal marks, and isolates takeout_photos from whole-file confirmation", () => {
    // Unknown confirmation scope fails closed to null
    const badScope = parseImportDiscoveryState({
      confirmation: { id: "c1", row_id: "r1", destination: "amber · pine", scope: "unknown_scope" },
    });
    expect(badScope?.confirmation).toBeNull();

    // Mark matching handles both "amber · pine" and compact "amber·pine"
    const mark = { words: "amber · pine", chips: [{ hex: "#E8913A", rotated: false }] };
    expect(markMatchesDestination(mark, "amber·pine")).toBe(true);
    expect(markMatchesDestination(mark, "amber · pine")).toBe(true);
    expect(markMatchesDestination(mark, "slate · ember")).toBe(false);

    // takeout_photos row must never render whole-file confirmation or mixed whole-file upload caveat
    const photosRow = makeRow({ id: "tp-1", name: "takeout-photos.zip", kind: "takeout_photos", mixed: true });
    const photosRoot = mountImportPane(
      makeState({
        one_time: makeCheck({ rows: [photosRow] }),
        confirmation: { id: "cfm-bad", row_id: "tp-1", destination: "amber · pine", scope: "whole_file" },
      }),
    );
    expect(photosRoot.querySelector("[data-discovery-confirm-id='cfm-bad']")).toBeNull();
    const scanBtn = photosRoot.querySelector<HTMLButtonElement>("[data-discovery-action='prepare_photos']");
    expect(scanBtn).not.toBeNull();
    expect(scanBtn?.textContent).toBe(t("windows.ui.takeoutphotos.discovery.action.scanphotos"));
    expect(scanBtn?.getAttribute("aria-label")).toBe(
      t("windows.ui.takeoutphotos.discovery.a11y.scanphotos", { name: "takeout-photos.zip" }),
    );
    expect(photosRoot.textContent).toContain(t("windows.ui.takeoutphotos.discovery.kindphotosmixedzip"));
    expect(photosRoot.textContent).toContain(t("windows.ui.takeoutphotos.discovery.reasonphotos"));
    expect(photosRoot.textContent).toContain(t("windows.ui.takeoutphotos.discovery.guarantee"));
    expect(photosRoot.textContent).toContain(t("windows.ui.takeoutphotos.discovery.mixedcaveat"));
    expect(photosRoot.textContent).not.toContain(t("windows.import.discovery.mixedcaveattakeout"));

    // Discovery issue aria-live announcement must not be overwritten by non-empty latestImport.recent
    const root = mountImportPane(makeState());
    app.__test__.setImport({
      rows: [],
      recent: "imported chatgpt-export.zip",
      recent_receipts: [],
      interrupted: false,
      waiting: 0,
      needs_owner: false,
      available: true,
    });
    app.__test__.setImportDiscovery(makeState({ issue: "changed" }));
    app.__test__.rerender();
    const live = document.querySelector("[role='status'][aria-live='polite']");
    expect(live?.textContent).toBe(t("windows.import.discovery.issuechanged"));
  });

  it("passes repeat_check.id on stop and rejects false stop notices on locked, explicit-false, or pairing-changed replies", async () => {
    // Explicit stopped=true parses cleanly and distinguishes locked-offline from unlocked-offline stop.
    const explicitStopped = parseImportDiscoveryState({ unseen: 0, stopped: true });
    expect(explicitStopped?.stopped).toBe(true);
    expect(isDiscoveryStateLockedOrCleared(explicitStopped)).toBe(false);
    expect(confirmDiscoveryStopCompleted(explicitStopped, { pairedConfirmed: true, samePairing: true })).toBe(true);

    const unlockedOfflineStopped = parseImportDiscoveryState({
      unseen: 0,
      capability_issue: "offline",
      stopped: true,
    });
    expect(isDiscoveryStateLockedOrCleared(unlockedOfflineStopped)).toBe(false);
    expect(confirmDiscoveryStopCompleted(unlockedOfflineStopped, { pairedConfirmed: true, samePairing: true })).toBe(true);

    const lockedOffline = parseImportDiscoveryState({
      unseen: 0,
      capability_issue: "offline",
      locked: true,
    });
    expect(lockedOffline?.locked).toBe(true);
    expect(isDiscoveryStateLockedOrCleared(lockedOffline)).toBe(true);
    expect(confirmDiscoveryStopCompleted(lockedOffline, { pairedConfirmed: true, samePairing: true })).toBe(false);

    // State read without stopped=true, locked/empty reply, explicit stopped=false, unpaired, or changed pairing all reject stop notice.
    const stateReadWithoutStopped = parseImportDiscoveryState({
      unseen: 0,
      default_location: "C:\\Users\\alex\\Downloads",
    });
    expect(confirmDiscoveryStopCompleted(stateReadWithoutStopped, { pairedConfirmed: true, samePairing: true })).toBe(false);
    const lockedEmpty = parseImportDiscoveryState({ unseen: 0 });
    expect(isDiscoveryStateLockedOrCleared(lockedEmpty)).toBe(true);
    expect(confirmDiscoveryStopCompleted(lockedEmpty, { pairedConfirmed: true, samePairing: true })).toBe(false);
    const explicitFalse = parseImportDiscoveryState({
      unseen: 0,
      default_location: "C:\\Users\\alex\\Downloads",
      stopped: false,
    });
    expect(confirmDiscoveryStopCompleted(explicitFalse, { pairedConfirmed: true, samePairing: true })).toBe(false);
    expect(confirmDiscoveryStopCompleted(explicitStopped, { pairedConfirmed: false, samePairing: true })).toBe(false);
    expect(confirmDiscoveryStopCompleted(explicitStopped, { pairedConfirmed: true, samePairing: false })).toBe(false);

    // Clicking Turn off in both active repeat and paused states sends repeat_check.id.
    const repeatState = makeState({
      repeat_check: makeCheck({ id: "rep-win-1", location: "C:\\Users\\alex\\Downloads", phase: "complete" }),
    });
    const root = mountImportPane(repeatState);
    invokeMock.mockReset();
    invokeMock.mockImplementation((cmd: string) => {
      if (cmd === "import_discovery_action") {
        // Locked/empty reply must NOT show stopped receipt.
        return Promise.resolve({ unseen: 0 });
      }
      return Promise.resolve(null);
    });
    const stopBtn = root.querySelector<HTMLButtonElement>("[data-discovery-action='stop']");
    expect(stopBtn).not.toBeNull();
    stopBtn!.click();
    await Promise.resolve();
    await Promise.resolve();
    expect(invokeMock).toHaveBeenCalledWith("import_discovery_action", { action: "stop", id: "rep-win-1" });
    app.__test__.rerender();
    expect(root.textContent).not.toContain(t("windows.import.discovery.stopped", { folder: "Downloads" }));

    // Real stop with explicit stopped=true under same pairing displays the receipt, then pairing change clears it.
    app.__test__.setImportDiscovery(repeatState);
    app.__test__.rerender();
    invokeMock.mockReset();
    invokeMock.mockImplementation((cmd: string) => {
      if (cmd === "import_discovery_action") {
        return Promise.resolve({ unseen: 0, default_location: "C:\\Users\\alex\\Downloads", stopped: true });
      }
      return Promise.resolve(null);
    });
    await app.__test__.runDiscoveryAction("stop", "rep-win-1");
    app.__test__.rerender();
    expect(root.textContent).toContain(t("windows.import.discovery.stopped", { folder: "Downloads" }));

    // Switching to another journal binding immediately clears the stopped folder receipt.
    const otherDump = observingDump();
    otherDump.sync.pairing.binding = "different-binding-id";
    app.__test__.setHealth(otherDump);
    app.__test__.rerender();
    expect(root.textContent).not.toContain(t("windows.import.discovery.stopped", { folder: "Downloads" }));
  });

  it("handles small mixed Takeout with Photos dual-action, Case-B notes, post-accepted_notes, and fail-closed confirmation gating", async () => {
    // Wire parser parses includes_photos, whole_zip_notes_kind, and whole_file_with_photos, failing closed on invalid inputs.
    const parsed = parseImportDiscoveryState({
      unseen: 0,
      default_location: "C:\\Users\\alex\\Downloads",
      one_time: {
        id: "chk-sm",
        location: "C:\\Users\\alex\\Downloads",
        phase: "complete",
        can_repeat: false,
        overlaps_folders: false,
        skipped: 0,
        reasons: [],
        rows: [
          {
            id: "dual-keep",
            name: "takeout-small-keep.zip",
            size: 18_874_368,
            modified: 1_765_400_000,
            kind: "takeout_photos",
            mixed: true,
            oversize: false,
            dismissed: false,
            can_choose: true,
            includes_photos: true,
            whole_zip_notes_kind: "keep",
          },
          {
            id: "bad-notes-kind",
            name: "takeout-unknown.zip",
            size: 12_000_000,
            kind: "takeout_photos",
            mixed: true,
            can_choose: true,
            includes_photos: true,
            whole_zip_notes_kind: "gemini",
          },
          {
            id: "single-numbered-001",
            name: "takeout-20261212T000000Z-001.zip",
            size: 12_000_000,
            kind: "takeout_photos",
            mixed: true,
            can_choose: true,
            part: 1,
            gap: false,
            group_id: "grp-1",
            includes_photos: true,
            whole_zip_notes_kind: "keep",
          },
          {
            id: "split-part-2",
            name: "takeout-20261212T000000Z-002.zip",
            size: 12_000_000,
            kind: "takeout_photos",
            mixed: true,
            can_choose: true,
            part: 2,
            gap: false,
            group_id: "grp-2",
            includes_photos: true,
            whole_zip_notes_kind: "keep",
          },
          {
            id: "gap-part-1",
            name: "takeout-20261212T000000Z-001.zip",
            size: 12_000_000,
            kind: "takeout_photos",
            mixed: true,
            can_choose: true,
            part: 1,
            gap: true,
            group_id: "grp-gap",
            includes_photos: true,
            whole_zip_notes_kind: "keep",
          },
          {
            id: "invalid-part-zero",
            name: "takeout-000.zip",
            size: 12_000_000,
            kind: "takeout_photos",
            mixed: true,
            can_choose: true,
            part: 0,
            gap: false,
            includes_photos: true,
            whole_zip_notes_kind: "keep",
          },
          {
            id: "invalid-part-overflow",
            name: "takeout-1000.zip",
            size: 12_000_000,
            kind: "takeout_photos",
            mixed: true,
            can_choose: true,
            part: 1000,
            gap: false,
            includes_photos: true,
            whole_zip_notes_kind: "keep",
          },
          {
            id: "case-b-invalid-part-zero",
            name: "takeout-keep-000.zip",
            size: 12_000_000,
            kind: "keep",
            mixed: true,
            can_choose: true,
            part: 0,
            gap: false,
            includes_photos: true,
          },
          {
            id: "case-b-invalid-part-overflow",
            name: "takeout-keep-1000.zip",
            size: 12_000_000,
            kind: "keep",
            mixed: true,
            can_choose: true,
            part: 1000,
            gap: false,
            includes_photos: true,
          },
          {
            id: "case-b-blogger",
            name: "takeout-blogger.zip",
            size: 20_000_000,
            kind: "blogger",
            mixed: true,
            can_choose: true,
            includes_photos: true,
            whole_zip_notes_kind: "blogger",
          },
        ],
      },
      confirmation: {
        id: "cfm-dual",
        row_id: "dual-keep",
        destination: "amber · pine",
        scope: "whole_file_with_photos",
      },
    });
    expect(parsed).not.toBeNull();
    const rows = parsed!.one_time!.rows;
    expect(rows[0].includes_photos).toBe(true);
    expect(rows[0].whole_zip_notes_kind).toBe("keep");
    expect(rows[1].whole_zip_notes_kind).toBeNull();
    // Standard single-file takeout-<ts>-001.zip arrives with part: 1, group_id, gap: false and MUST keep dual-action.
    expect(rows[2].whole_zip_notes_kind).toBe("keep");
    expect(effectivePhotosNotesKind(rows[2])).toBe("keep");
    expect(
      canRenderWholeFileConfirmation(rows[2], {
        id: "c-001",
        row_id: rows[2].id,
        destination: "amber · pine",
        scope: "whole_file_with_photos",
      }),
    ).toBe(true);
    // Multi-part part > 1, gap: true, part: 0, and part > MAX_SPLIT_PART_NUMBER all fail closed.
    expect(rows[3].whole_zip_notes_kind).toBeNull();
    expect(rows[4].whole_zip_notes_kind).toBeNull();
    expect(rows[5].whole_zip_notes_kind).toBeNull();
    expect(rows[6].whole_zip_notes_kind).toBeNull();
    // Case-B with out-of-range/zero raw part also fails closed (cannot choose, no caveat, no confirmation).
    expect(rows[7].can_choose).toBe(false);
    expect(rowCanChoose(rows[7])).toBe(false);
    expect(rowMixedCaveatText(rows[7])).toBeNull();
    expect(
      canRenderWholeFileConfirmation(rows[7], {
        id: "c-b0",
        row_id: rows[7].id,
        destination: "amber · pine",
        scope: "whole_file_with_photos",
      }),
    ).toBe(false);
    expect(rows[8].can_choose).toBe(false);
    expect(rowCanChoose(rows[8])).toBe(false);
    expect(rowMixedCaveatText(rows[8])).toBeNull();
    expect(rows[9].includes_photos).toBe(true);
    expect(rows[9].whole_zip_notes_kind).toBeNull();
    expect(parsed!.confirmation?.scope).toBe("whole_file_with_photos");

    // Fail-closed confirmation gating matrix.
    const dualKeep = rows[0];
    const singleNumbered001 = rows[2];
    const postAccepted = makeRow({
      id: "dual-keep",
      name: "takeout-small-keep.zip",
      kind: "takeout_photos",
      mixed: true,
      can_choose: true,
      includes_photos: true,
      whole_zip_notes_kind: null,
    });
    const caseBKeepBlogger = makeRow({
      id: "case-b-kb",
      name: "takeout-kb.zip",
      kind: "keep_blogger",
      mixed: false,
      can_choose: true,
      includes_photos: true,
      whole_zip_notes_kind: null,
    });
    const plainKeep = makeRow({
      id: "plain-keep",
      name: "keep-only.zip",
      kind: "keep",
      mixed: true,
      can_choose: true,
      includes_photos: false,
      whole_zip_notes_kind: null,
    });
    const geminiWithPhotos = makeRow({
      id: "gem-photos",
      name: "takeout-gemini.zip",
      kind: "gemini",
      mixed: true,
      can_choose: true,
      includes_photos: true,
      whole_zip_notes_kind: null,
    });

    // Photos-bearing rows accept ONLY whole_file_with_photos when eligible and refuse whole_file.
    expect(
      canRenderWholeFileConfirmation(dualKeep, {
        id: "c1",
        row_id: dualKeep.id,
        destination: "amber · pine",
        scope: "whole_file_with_photos",
      }),
    ).toBe(true);
    expect(
      canRenderWholeFileConfirmation(dualKeep, {
        id: "c2",
        row_id: dualKeep.id,
        destination: "amber · pine",
        scope: "whole_file",
      }),
    ).toBe(false);
    // Post-accepted_notes (whole_zip_notes_kind == null) refuses both scopes.
    expect(
      canRenderWholeFileConfirmation(postAccepted, {
        id: "c3",
        row_id: postAccepted.id,
        destination: "amber · pine",
        scope: "whole_file_with_photos",
      }),
    ).toBe(false);
    expect(
      canRenderWholeFileConfirmation(postAccepted, {
        id: "c4",
        row_id: postAccepted.id,
        destination: "amber · pine",
        scope: "whole_file",
      }),
    ).toBe(false);
    // Case-B notes row (includes_photos == true) accepts ONLY whole_file_with_photos, refuses whole_file.
    expect(
      canRenderWholeFileConfirmation(caseBKeepBlogger, {
        id: "c5",
        row_id: caseBKeepBlogger.id,
        destination: "amber · pine",
        scope: "whole_file_with_photos",
      }),
    ).toBe(true);
    expect(
      canRenderWholeFileConfirmation(caseBKeepBlogger, {
        id: "c6",
        row_id: caseBKeepBlogger.id,
        destination: "amber · pine",
        scope: "whole_file",
      }),
    ).toBe(false);
    // Non-Photos row accepts whole_file and refuses whole_file_with_photos.
    expect(
      canRenderWholeFileConfirmation(plainKeep, {
        id: "c7",
        row_id: plainKeep.id,
        destination: "amber · pine",
        scope: "whole_file_with_photos",
      }),
    ).toBe(false);
    expect(
      canRenderWholeFileConfirmation(plainKeep, {
        id: "c8",
        row_id: plainKeep.id,
        destination: "amber · pine",
        scope: "whole_file",
      }),
    ).toBe(true);
    // Non-Keep/Blogger kind or Case-B with gap/part>1 + includes_photos fails closed in rowCanChoose, caveat, and confirmation.
    const caseBWithGap = makeRow({
      id: "case-b-gap",
      name: "takeout-gap.zip",
      kind: "keep",
      mixed: true,
      can_choose: true,
      part: 1,
      gap: true,
      includes_photos: true,
    });
    const dualWithGap = makeRow({
      id: "dual-gap",
      name: "takeout-dual-gap.zip",
      kind: "takeout_photos",
      mixed: true,
      can_choose: true,
      part: 1,
      gap: true,
      includes_photos: true,
      whole_zip_notes_kind: "keep",
    });
    expect(effectivePhotosNotesKind(caseBWithGap)).toBeNull();
    expect(effectivePhotosNotesKind(dualWithGap)).toBeNull();
    expect(rowCanChoose(caseBWithGap)).toBe(false);
    expect(rowMixedCaveatText(caseBWithGap)).toBeNull();
    expect(rowCanChoose(geminiWithPhotos)).toBe(false);
    expect(rowMixedCaveatText(geminiWithPhotos)).toBeNull();
    expect(
      canRenderWholeFileConfirmation(geminiWithPhotos, {
        id: "c9",
        row_id: geminiWithPhotos.id,
        destination: "amber · pine",
        scope: "whole_file_with_photos",
      }),
    ).toBe(false);
    expect(
      canRenderWholeFileConfirmation(geminiWithPhotos, {
        id: "c10",
        row_id: geminiWithPhotos.id,
        destination: "amber · pine",
        scope: "whole_file",
      }),
    ).toBe(false);
    expect(
      canRenderWholeFileConfirmation(caseBWithGap, {
        id: "c11",
        row_id: caseBWithGap.id,
        destination: "amber · pine",
        scope: "whole_file_with_photos",
      }),
    ).toBe(false);
    expect(
      canRenderWholeFileConfirmation(dualWithGap, {
        id: "c12",
        row_id: dualWithGap.id,
        destination: "amber · pine",
        scope: "whole_file_with_photos",
      }),
    ).toBe(false);

    // Copy helpers select the dedicated keys for dual-action, Case-B (even with mixed == false), and post-accepted_notes.
    expect(effectivePhotosNotesKind(dualKeep)).toBe("keep");
    expect(rowGuaranteeText(dualKeep)).toBeNull();
    expect(rowReasonText(dualKeep)).toBe(t("windows.import.discovery.reasonphotoskeep"));
    expect(rowMixedCaveatText(dualKeep)).toBe(t("windows.import.discovery.mixedcaveatphotosdualkeep"));
    expect(confirmationBodyKey(dualKeep, true)).toBe("windows.import.discovery.confirmwithphotoskeepsized");
    expect(confirmationBodyKey(dualKeep, false)).toBe("windows.import.discovery.confirmwithphotoskeepunsized");
    expect(confirmationPrimaryButtonText(dualKeep)).toBe(t("windows.import.discovery.confirmbtnsendentire"));

    expect(effectivePhotosNotesKind(postAccepted)).toBeNull();
    expect(rowGuaranteeText(postAccepted)).toBe(t("windows.ui.takeoutphotos.discovery.guarantee"));
    expect(rowReasonText(postAccepted)).toBe(t("windows.ui.takeoutphotos.discovery.reasonphotos"));
    expect(rowMixedCaveatText(postAccepted)).toBe(t("windows.ui.takeoutphotos.discovery.mixedcaveat"));

    expect(effectivePhotosNotesKind(caseBKeepBlogger)).toBe("keep_blogger");
    expect(rowMixedCaveatText(caseBKeepBlogger)).toBe(t("windows.import.discovery.mixedcaveatphotosnoteskeepblogger"));
    expect(confirmationBodyKey(caseBKeepBlogger, true)).toBe("windows.import.discovery.confirmwithphotoskeepbloggersized");
    expect(confirmationPrimaryButtonText(caseBKeepBlogger)).toBe(t("windows.import.discovery.confirmbtnsendentire"));

    // DOM render: single-numbered takeout-<ts>-001.zip (part: 1, group_id, gap: false) renders both actions and inline confirmation via split-group path.
    const numberedDom = mountImportPane(
      makeState({
        one_time: makeCheck({
          id: "chk-numbered-001",
          rows: [singleNumbered001],
        }),
      }),
    );
    const numRowEl = numberedDom.querySelector<HTMLElement>("[data-discovery-row-id='single-numbered-001']");
    expect(numRowEl).not.toBeNull();
    expect(numRowEl!.querySelector<HTMLButtonElement>("[data-discovery-action='prepare_photos']")?.textContent).toBe(
      t("windows.ui.takeoutphotos.discovery.action.scanphotos"),
    );
    expect(numRowEl!.querySelector<HTMLButtonElement>("[data-discovery-action='choose']")?.textContent).toBe(
      t("windows.import.discovery.actionimportkeep"),
    );
    app.__test__.setImportDiscovery(
      makeState({
        one_time: makeCheck({ id: "chk-numbered-001", rows: [singleNumbered001] }),
        confirmation: {
          id: "cfm-num-1",
          row_id: "single-numbered-001",
          destination: "amber · pine",
          scope: "whole_file_with_photos",
        },
      }),
    );
    app.__test__.rerender();
    expect(numberedDom.querySelector("[data-discovery-confirm-id='cfm-num-1']")).not.toBeNull();

    // DOM render: dual-action row shows both scan photos and explicit Keep button, dispatches choose, then shows inline confirmation.
    const dualAtRest = makeState({
      one_time: makeCheck({
        id: "chk-dual-dom",
        rows: [dualKeep, caseBKeepBlogger],
      }),
    });
    const root = mountImportPane(dualAtRest);
    const dualRowEl = root.querySelector<HTMLElement>("[data-discovery-row-id='dual-keep']");
    expect(dualRowEl).not.toBeNull();
    const scanBtn = dualRowEl!.querySelector<HTMLButtonElement>("[data-discovery-action='prepare_photos']");
    const chooseBtn = dualRowEl!.querySelector<HTMLButtonElement>("[data-discovery-action='choose']");
    expect(scanBtn?.textContent).toBe(t("windows.ui.takeoutphotos.discovery.action.scanphotos"));
    expect(chooseBtn?.textContent).toBe(t("windows.import.discovery.actionimportkeep"));
    expect(chooseBtn?.getAttribute("aria-label")).toBe(
      t("windows.import.discovery.a11yimportkeep", { name: dualKeep.name }),
    );
    expect(dualRowEl!.textContent).toContain(t("windows.import.discovery.reasonphotoskeep"));
    expect(dualRowEl!.textContent).toContain(t("windows.import.discovery.mixedcaveatphotosdualkeep"));
    expect(dualRowEl!.textContent).not.toContain(t("windows.ui.takeoutphotos.discovery.guarantee"));

    // Case-B row uses explicit Keep and Blogger action label and Photos-bearing notes caveat.
    const caseBRowEl = root.querySelector<HTMLElement>("[data-discovery-row-id='case-b-kb']");
    expect(caseBRowEl).not.toBeNull();
    expect(caseBRowEl!.querySelector("[data-discovery-action='prepare_photos']")).toBeNull();
    expect(caseBRowEl!.querySelector<HTMLButtonElement>("[data-discovery-action='choose']")?.textContent).toBe(
      t("windows.import.discovery.actionimportkeepblogger"),
    );
    expect(caseBRowEl!.textContent).toContain(t("windows.import.discovery.mixedcaveatphotosnoteskeepblogger"));

    // Clicking the explicit Keep button dispatches choose with the row ID.
    invokeMock.mockReset();
    invokeMock.mockImplementation(() => Promise.resolve(null));
    chooseBtn!.click();
    await Promise.resolve();
    expect(invokeMock).toHaveBeenCalledWith("import_discovery_action", { action: "choose", id: "dual-keep" });

    // Inline confirmation renders for whole_file_with_photos and hides the pre-confirm caveat.
    const confirmingState = makeState({
      one_time: makeCheck({ id: "chk-dual-dom", rows: [dualKeep] }),
      confirmation: {
        id: "cfm-dual-1",
        row_id: "dual-keep",
        destination: "amber · pine",
        scope: "whole_file_with_photos",
      },
    });
    app.__test__.setImportDiscovery(confirmingState);
    app.__test__.rerender();
    const confirmBox = root.querySelector<HTMLElement>("[data-discovery-confirm-id='cfm-dual-1']");
    expect(confirmBox).not.toBeNull();
    expect(confirmBox!.textContent).toContain(
      t("windows.import.discovery.confirmwithphotoskeepsized", { size: formatBinarySize(dualKeep.size!) }),
    );
    expect(confirmBox!.querySelector<HTMLButtonElement>("[data-discovery-action='confirm']")?.textContent).toBe(
      t("windows.import.discovery.confirmbtnsendentire"),
    );
    expect(root.textContent).not.toContain(t("windows.import.discovery.mixedcaveatphotosdualkeep"));
    expect(root.textContent).not.toContain(t("windows.ui.takeoutphotos.discovery.guarantee"));

    // Post-accepted_notes state drops the explicit Keep button and restores the Photos-only state.
    app.__test__.setImportDiscovery(
      makeState({
        one_time: makeCheck({ id: "chk-dual-dom", rows: [postAccepted] }),
        confirmation: null,
      }),
    );
    app.__test__.rerender();
    const afterRowEl = root.querySelector<HTMLElement>("[data-discovery-row-id='dual-keep']");
    expect(afterRowEl!.querySelector("[data-discovery-action='prepare_photos']")).not.toBeNull();
    expect(afterRowEl!.querySelector("[data-discovery-action='choose']")).toBeNull();
    expect(afterRowEl!.textContent).toContain(t("windows.ui.takeoutphotos.discovery.guarantee"));
    expect(afterRowEl!.textContent).toContain(t("windows.ui.takeoutphotos.discovery.mixedcaveat"));
  });
});
