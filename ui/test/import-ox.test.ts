// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
// @vitest-environment jsdom

import "./setup";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { automationContract } from "../src/lib/contract";
import { t } from "../src/i18n";
import * as app from "../src/main";
import {
  counterFacts,
  formatTransferSize,
  importTileView,
  isValidImportId,
  journalStatus,
  sortImportRows,
  type CounterDocument,
  type JournalPillInput,
} from "../src/shell/derive";
import { observingDump, sampleMarkSpec } from "./fixtures";

const ids = automationContract.automation_ids;
const invokeMock = vi.mocked(invoke);
const listenMock = vi.mocked(listen);

type ImportDoc = NonNullable<Parameters<typeof app.__test__.setImport>[0]>;
type ImportRow = ImportDoc["rows"][number];

const caughtUp: JournalPillInput = {
  paired: true,
  refused: false,
  held: false,
  offline: false,
  connecting: false,
  waiting: 0,
  importsReadyToReview: 0,
  deliveryConfirmed: true,
};

function deskDump(overrides: {
  phase?: "paired" | "not_paired" | "awaiting_confirmation" | "failed" | "pairing";
  link?: "connected" | "connecting" | "offline" | null;
  imports_waiting?: number;
  imports_ready_to_review?: number;
  imports_need_owner?: boolean;
  has_refused?: boolean;
  holds_uncounted?: boolean;
} = {}) {
  const base = observingDump();
  const phase = overrides.phase ?? "paired";
  return {
    ...base,
    app_state: "idle",
    sync: {
      ...base.sync,
      pairing: {
        ...base.sync.pairing,
        phase,
        mark: phase === "not_paired" ? null : sampleMarkSpec("amber", "pine", "#d97706"),
      },
      journal_link: overrides.link !== undefined ? overrides.link : phase === "paired" ? "connected" : null,
      imports_waiting: overrides.imports_waiting ?? 0,
      imports_ready_to_review: overrides.imports_ready_to_review ?? 0,
      imports_need_owner: overrides.imports_need_owner ?? false,
      has_refused: overrides.has_refused ?? Boolean(overrides.imports_need_owner),
      holds_uncounted: overrides.holds_uncounted ?? false,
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

function row(overrides: Partial<ImportRow> & { id: string; name: string; state: ImportRow["state"] }): ImportRow {
  return {
    reason: null,
    retryable: false,
    may_have_reached: false,
    missing_copy: false,
    import_id: null,
    reason_code: null,
    review_kind: null,
    review_expired: false,
    added: 1_700_000_000_000,
    size: 1024,
    ...overrides,
  };
}

function importDoc(overrides: Partial<ImportDoc> = {}): ImportDoc {
  return {
    recent: "nothing yet.",
    recent_receipts: [],
    hold_reason: null,
    rows: [],
    intake: null,
    interrupted: false,
    waiting: 0,
    ready_to_review: 0,
    needs_owner: false,
    available: true,
    ...overrides,
  };
}

function byId(id: string): HTMLElement | null {
  return document.querySelector(`[data-automation-id="${id}"]`);
}

describe("import OX pure derivations", () => {
  it("status pill visual and label honor waiting > holds > ready_to_review > connected without import fault duplication", () => {
    expect(journalStatus(caughtUp).pill).toBe("connected");
    expect(journalStatus(caughtUp).pillKind).toBe("connected");

    const oneReview = { ...caughtUp, importsReadyToReview: 1 };
    expect(journalStatus(oneReview).pill).toBe("1 ready to review");
    expect(journalStatus(oneReview).pillKind).toBe("review");

    const threeReview = { ...caughtUp, importsReadyToReview: 3 };
    expect(journalStatus(threeReview).pill).toBe("3 ready to review");
    expect(journalStatus(threeReview).pillKind).toBe("review");

    // Journal/auth holds stay neutral and never show caught up.
    const heldJournal = { ...caughtUp, heldForJournal: true, waiting: 0 };
    expect(journalStatus(heldJournal).pillKind).toBe("neutral");

    const heldAuth = { ...caughtUp, heldForAuth: true, waiting: 0 };
    expect(journalStatus(heldAuth).pill).toBe("pair again");
    expect(journalStatus(heldAuth).pillKind).toBe("neutral");

    // Waiting and active syncing outrank heldForJournal and ready_to_review.
    const waitingAndReview = { ...caughtUp, waiting: 1, importsReadyToReview: 2 };
    expect(journalStatus(waitingAndReview).pillKind).toBe("waiting");
    expect(journalStatus(waitingAndReview).pill).toContain("1");

    const syncingAndHeld = {
      ...caughtUp,
      waiting: 2,
      activelyTransferring: true,
      heldForJournal: true,
      importsReadyToReview: 3,
    };
    expect(journalStatus(syncingAndHeld).pillKind).toBe("syncing");
    expect(journalStatus(syncingAndHeld).pill).toContain("2");

    const lingerAndReview = {
      ...caughtUp,
      waiting: 0,
      syncingLingers: true,
      heldForJournal: true,
      importsReadyToReview: 2,
    };
    expect(journalStatus(lingerAndReview).pillKind).toBe("syncing");
    expect(journalStatus(lingerAndReview).pill).not.toMatch(/\d/);
  });

  it("status pane lead distinguishes caught up, ready to review, and journal/auth holds without duplicating import faults", () => {
    expect(journalStatus(caughtUp).lead).toEqual({
      headline: "all caught up",
      lines: ["everything is in your journal"],
    });
    expect(journalStatus({ ...caughtUp, deliveryConfirmed: false }).lead.headline).toBe("connected");
    expect(journalStatus({ ...caughtUp, importsReadyToReview: 1 }).lead).toEqual({
      headline: "1 import ready to review",
      lines: ["open import to review and start."],
    });
    expect(journalStatus({ ...caughtUp, importsReadyToReview: 3 }).lead).toEqual({
      headline: "3 imports ready to review",
      lines: ["open import to review and start."],
    });
    expect(journalStatus({ ...caughtUp, heldForJournal: true, waiting: 0 }).lead.headline).not.toBe(
      "all caught up",
    );
    expect(journalStatus({ ...caughtUp, heldForAuth: true, waiting: 0 }).lead.headline).not.toBe(
      "all caught up",
    );
    const activeLead = journalStatus({
      ...caughtUp,
      waiting: 4,
      activelyTransferring: true,
      heldForJournal: true,
      importsReadyToReview: 2,
    }).lead;
    expect(activeLead.leadIsCount).toBe(true);
    expect(activeLead.syncingPulse).toBe(true);
    expect(activeLead.headline).toContain("4");
    expect(activeLead.lines.length).toBe(1);

    const calmWaitingLead = journalStatus({
      ...caughtUp,
      waiting: 4,
      activelyTransferring: false,
      heldForJournal: true,
    }).lead;
    expect(calmWaitingLead.leadIsCount).toBe(true);
    expect(calmWaitingLead.syncingPulse).toBe(false);
    expect(calmWaitingLead.headline).toContain("4");
    expect(calmWaitingLead.lines.length).toBe(2);

    const lingerLead = journalStatus({
      ...caughtUp,
      waiting: 0,
      syncingLingers: true,
      heldForJournal: true,
      importsReadyToReview: 2,
    }).lead;
    expect(lingerLead.leadIsCount).toBe(false);
    expect(lingerLead.syncingPulse).toBe(true);
    expect(lingerLead.headline).not.toMatch(/\d/);
    expect(lingerLead.lines).toEqual([]);
  });

  it("home import tile stays quiet when idle and applies worst-signal-wins when active", () => {
    expect(
      importTileView({ rows: [], waitingForJournal: false, needsAttention: false }),
    ).toEqual({ word: "", sub: "files" });

    expect(
      importTileView({
        rows: [{ name: "notes.pdf", state: "waiting" }],
        waitingForJournal: false,
        needsAttention: false,
      }),
    ).toEqual({
      word: "waiting",
      sub: "1 waiting",
      ariaLabel: "import, waiting. 1 waiting.",
    });

    expect(
      importTileView({
        rows: [{ name: "notes.pdf", state: "waiting" }],
        waitingForJournal: true,
        needsAttention: false,
      }),
    ).toEqual({
      word: "waiting",
      sub: "waiting for your journal",
      ariaLabel: "import, waiting. waiting for your journal.",
    });

    expect(
      importTileView({
        rows: [{ name: "chatgpt-export.zip", state: "sending" }],
        waitingForJournal: false,
        needsAttention: false,
      }),
    ).toEqual({
      word: "sending",
      sub: "chatgpt-export.zip",
      ariaLabel: "import, sending. chatgpt-export.zip.",
    });

    expect(
      importTileView({
        rows: [
          { name: "chatgpt-export.zip", state: "sending" },
          { name: "a.pdf", state: "waiting" },
          { name: "b.pdf", state: "waiting" },
        ],
        waitingForJournal: false,
        needsAttention: false,
      }),
    ).toEqual({
      word: "sending",
      sub: "3 files",
      ariaLabel: "import, sending. 3 files.",
    });

    expect(
      importTileView({
        rows: [
          { name: "export.zip", state: "ready_to_review" },
          { name: "a.pdf", state: "sending" },
        ],
        waitingForJournal: false,
        needsAttention: false,
      }),
    ).toEqual({
      word: "ready to review",
      sub: "export.zip",
      ariaLabel: "import, ready to review. export.zip.",
    });

    expect(
      importTileView({
        rows: [
          { name: "export.zip", state: "ready_to_review" },
          { name: "evernote.enex", state: "ready_to_review" },
        ],
        waitingForJournal: false,
        needsAttention: false,
      }),
    ).toEqual({
      word: "ready to review",
      sub: "2 ready in your journal",
      ariaLabel: "import, ready to review. 2 ready in your journal.",
    });

    expect(
      importTileView({
        rows: [
          { name: "holiday.mov", state: "refused" },
          { name: "export.zip", state: "ready_to_review" },
          { name: "a.pdf", state: "sending" },
        ],
        waitingForJournal: false,
        needsAttention: true,
      }),
    ).toEqual({
      word: "needs attention",
      sub: "holiday.mov",
      ariaLabel: "import, needs attention. holiday.mov.",
    });

    expect(
      importTileView({
        rows: [
          { name: "holiday.mov", state: "refused" },
          { name: "export.zip", state: "review_expired" },
        ],
        waitingForJournal: false,
        needsAttention: true,
      }),
    ).toEqual({
      word: "needs attention",
      sub: "2 items",
      ariaLabel: "import, needs attention. 2 items.",
    });
  });

  it("validates strict ASCII import ids and rejects traversal or Unicode digits", () => {
    expect(isValidImportId("20261122_143000")).toBe(true);
    expect(isValidImportId("20261122_14300")).toBe(false);
    expect(isValidImportId("20261122-143000")).toBe(false);
    expect(isValidImportId("../20261122_143000")).toBe(false);
    expect(isValidImportId("٢٠٢٦١١٢٢_١٤٣٠٠٠")).toBe(false);
    expect(isValidImportId(null)).toBe(false);
    expect(isValidImportId(undefined)).toBe(false);
  });

  it("sorts import rows deterministically by state rank and newest-first timestamp", () => {
    const sorted = sortImportRows([
      { id: "0001", state: "waiting", added: 100 },
      { id: "ffff", state: "waiting", added: 500 },
      { id: "aaaa", state: "sending", added: 200 },
      { id: "0002", state: "refused", added: 300 },
      { id: "bbbb", state: "refused", added: 900 },
      { id: "cccc", state: "review_expired", added: 400 },
      { id: "dddd", state: "ready_to_review", added: 600 },
    ]);
    expect(sorted.map((r) => r.id)).toEqual([
      "dddd", // ready_to_review
      "cccc", // review_expired
      "bbbb", // refused (newest)
      "0002", // refused (older)
      "aaaa", // sending
      "ffff", // waiting (newest)
      "0001", // waiting (older)
    ]);
  });

  it("includes upgrade-safe import counter facts", () => {
    const legacy: CounterDocument = {
      started: "2026-11-09",
      audio: { seconds: 0, last: null },
      screen: { seconds: 0, last: null },
      browsers: { total: 0, last: null },
      obsidian: { total: 0, last: null },
    };
    const legacyMap = Object.fromEntries(counterFacts(legacy)!.map((f) => [f.source, f]));
    expect(legacyMap.import.nothingYet).toBe(true);

    const withImports: CounterDocument = {
      ...legacy,
      imports: { total: 4, last: 1_700_000_000 },
    };
    const nextMap = Object.fromEntries(counterFacts(withImports)!.map((f) => [f.source, f]));
    expect(nextMap.import).toMatchObject({
      nothingYet: false,
      total: 4,
      last: 1_700_000_000,
    });
  });
});

describe("import OX WebView2 UI, focus, and accessibility", () => {
  beforeEach(() => {
    document.body.innerHTML = '<div id="app"></div>';
    vi.clearAllMocks();
    app.__test__.reset();
    app.__test__.setRoot(document.querySelector("#app") as HTMLDivElement);
    app.__test__.setLabel("settings");
    Object.defineProperty(window, "innerWidth", { value: 1180, writable: true, configurable: true });
    invokeMock.mockResolvedValue(null);
  });

  it.each([1180, 800])("updates the shelf during search and Import at width %i", async (width) => {
    window.innerWidth = width;
    const listeners = new Map<string, (event: { payload: unknown }) => void>();
    listenMock.mockImplementation(async (name, cb) => {
      listeners.set(name, cb as (event: { payload: unknown }) => void);
      return () => {};
    });
    const dump = deskDump();
    const doc = importDoc();
    invokeMock.mockImplementation(async (cmd) => {
      if (cmd === "get_health") return dump;
      if (cmd === "import_status") return doc;
      return null;
    });
    app.start();
    await vi.waitFor(() => expect(listeners.has("update://changed")).toBe(true));
    app.__test__.setRoute("home");
    app.__test__.renderSettings(dump);
    const update = (notice: string | null) => listeners.get("update://changed")!({ payload: { notice } });
    const badges = () => Array.from(document.querySelectorAll<HTMLElement>(".settings-nav-item:has(.desk-badge)"),
      (el) => el.dataset.shelfRow);
    const opener = () => document.querySelector(".desk-shelf-button");
    for (const pane of ["addMore", "import"]) {
      app.__test__.openDeskSource(pane);
      const search = document.querySelector<HTMLInputElement>(".desk-add-search");
      const active = pane === "addMore" ? search! : byId(ids["settings.import.choose"])!;
      expect(active, pane).not.toBeNull();
      active.focus();
      if (search) {
        search.value = "photo";
        search.dispatchEvent(new Event("input"));
        search.setSelectionRange(1, 4);
      }
      const scroller = document.querySelector<HTMLElement>(".desk-pane")!;
      scroller.scrollTop = 48;
      update("available");
      expect(badges()).toEqual(["updates"]);
      if (width === 800) {
        expect(opener()?.querySelector(".desk-badge")).not.toBeNull();
        expect(opener()?.getAttribute("aria-description")).toBeTruthy();
      }
      app.__test__.setHotkey({
        config: { enabled: true, ctrl: true, shift: true, win: false, alt: false, vk: 80 },
        registration: "combo_taken",
      });
      listeners.get("health://changed")!({ payload: deskDump({ link: "offline" }) });
      expect(badges().sort()).toEqual(["journal", "thisPc", "updates"]);
      update(null);
      expect(badges().sort()).toEqual(["journal", "thisPc"]);
      app.__test__.setHotkey(null);
      listeners.get("health://changed")!({ payload: dump });
      expect(badges()).toEqual([]);
      if (width === 800) {
        expect(opener()!.querySelector(".desk-badge")).toBeNull();
        expect(opener()!.hasAttribute("aria-description")).toBe(false);
      }
      expect(document.activeElement).toBe(active);
      expect(scroller.isConnected).toBe(true);
      expect(scroller.scrollTop).toBe(48);
      if (search) expect([search.value, search.selectionStart, search.selectionEnd]).toEqual(["photo", 1, 4]);
      active.blur();
    }
  });

  it.each([
    ["empty", { scanned_total: 0 }],
    ["ineligible", { skipped_unsupported_format: 5 }],
    ["unselected", {}],
    ["matched", { matched_on_receipt: 1 }],
    ["excluded", { left_out_at_receipt: 1 }],
    ["received", { received_count: 1 }],
  ])("announces the visible %s result once through Import refreshes", async (variant, counts) => {
    const dump = deskDump();
    const doc = importDoc({
      intake: { copying: false, accepted: 1, total: 1, done: 1, refused: [] },
    });
    const phase = {
      kind: "completed", import_id: null, scanned_total: 5,
      skipped_unsupported_format: 0, skipped_unreadable: 0,
      received_count: 0, matched_on_receipt: 0, suppressed_at_receipt: 0, left_out_at_receipt: 0,
      locally_collapsed_copies: 0, left_out_total: 0, earliest_date: null, latest_date: null,
      ...counts,
    };
    const photos = { service_available: true, availability: "ready", destination_mark: null, phase };
    invokeMock.mockImplementation(async (cmd) => cmd === "takeout_photos_state" ? photos : null);
    app.__test__.setHealth(dump);
    app.__test__.setImport(doc);
    app.__test__.openDeskSource("import");
    const live = byId(ids["settings.import.liveRegion"])!;
    let writes = 0;
    const observer = new MutationObserver((records) => { writes += records.length; });
    observer.observe(live, { childList: true });
    await vi.waitFor(() => expect(document.querySelector('[data-tp-phase="completed"]')).not.toBeNull());
    const card = document.querySelector('[data-tp-phase="completed"]')!;
    const heading = card.querySelector(".tp-heading")!.textContent;
    expect(heading).toBeTruthy();
    expect(live.textContent).toBe(heading);
    expect(card.getAttribute("aria-live")).not.toBe("polite");
    app.__test__.renderSettings(dump);
    app.__test__.renderSettings(dump);
    expect(writes + observer.takeRecords().length).toBe(1);
    expect(live.textContent).toBe(heading);
    photos.phase.kind = "idle";
    await app.__test__.refreshImportDiscoveryStatus();
    await vi.waitFor(() => expect(document.querySelector('[data-tp-phase="completed"]')).toBeNull());
    if (variant === "received") {
      invokeMock.mockImplementation(async (cmd) => {
        if (cmd === "import_open_journal_page") throw new Error("unavailable");
        if (cmd === "import_status") return doc;
        return cmd === "takeout_photos_state" ? photos : null;
      });
      byId(ids["settings.import.more"])!.click();
      await vi.waitFor(() => expect(live.textContent).toBe(t("windows.ui.thisstepcouldntfinishtryagain")));
    }
    const beforeResult = writes;
    photos.phase.kind = "completed";
    await app.__test__.refreshImportDiscoveryStatus();
    await vi.waitFor(() => expect(writes).toBe(beforeResult + 1));
    expect(live.textContent).toBe(heading);
    app.__test__.setImport({ ...doc, recent: "another import" });
    app.__test__.renderSettings(dump);
    expect(live.textContent).toBe("another import");
    window.innerWidth = 800;
    app.__test__.renderSettings(dump);
    expect(card.isConnected).toBe(false);
    expect(live.textContent).toBe("another import");
    expect(writes + observer.takeRecords().length).toBe(beforeResult + 2);
    observer.disconnect();
  });

  it("renders main landmark, semantic lists, ready-to-review / expired / device / recent sections, and counters", async () => {
    const dump = deskDump({ imports_ready_to_review: 1, imports_need_owner: false });
    const nowMs = Date.now();
    const doc = importDoc({
      ready_to_review: 1,
      waiting: 2,
      needs_owner: true,
      rows: [
        row({
          id: "rev1",
          name: "export.zip",
          state: "ready_to_review",
          import_id: "20261122_143000",
          review_kind: "body_confirmation_required",
          reason: "saved in your journal. review within an hour before your journal removes the waiting copy.",
          added: 600,
        }),
        row({
          id: "exp1",
          name: "old-export.zip",
          state: "review_expired",
          import_id: "20261122_120000",
          review_expired: true,
          retryable: true,
          reason: "the waiting copy in your journal expired. this device still holds the file.",
          added: 500,
        }),
        row({
          id: "ref-retry",
          name: "retryable.pdf",
          state: "refused",
          retryable: true,
          reason: "your journal is busy. try again.",
          added: 400,
        }),
        row({
          id: "ref-plan",
          name: "broken.zip",
          state: "refused",
          retryable: false,
          reason_code: "import_preview_required",
          review_kind: "plan_failed",
          reason: "your journal couldn't prepare a preview for this file.",
          added: 300,
        }),
        row({
          id: "send1",
          name: "sending.pdf",
          state: "sending",
          added: 200,
        }),
        row({
          id: "wait1",
          name: "queued.txt",
          state: "waiting",
          added: 100,
        }),
      ],
      recent_receipts: [
        {
          filename: "journal-note.md",
          import_id: "20261122_140000",
          instance_id: "j-1",
          delivered_at_epoch_ms: nowMs - 240_000,
        },
        {
          filename: "unlinked-legacy.txt",
          import_id: null,
          instance_id: "j-1",
          delivered_at_epoch_ms: nowMs - 600_000,
        },
      ],
    });
    app.__test__.setHealth(dump);
    app.__test__.setImport(doc);
    app.__test__.setCounters({
      started: "2026-11-01",
      audio: { seconds: 0, last: null },
      screen: { seconds: 0, last: null },
      browsers: { total: 0, last: null },
      obsidian: { total: 0, last: null },
      imports: { total: 7, last: Math.floor(nowMs / 1000) - 240 },
    });
    app.__test__.openDeskSource("import");

    // Semantic <main> landmark for deck.
    expect(document.querySelector("main.desk-deck")).not.toBeNull();

    // Intro copy verbatim.
    expect(document.querySelector(".desk-import-page .desk-breath")?.textContent).toBe(
      "adds any file you choose here or drop on this window. your journal works out what it is.",
    );

    // Paired & confirmed shows more imports, helper, and all import history.
    expect(byId(ids["settings.import.more"])).not.toBeNull();
    expect(document.querySelector(".desk-import-helper")?.textContent).toBe(
      "guides, options, and import history in your journal",
    );
    expect(byId(ids["settings.import.allHistory"])?.textContent).toContain(
      "all import history in your journal",
    );

    // Review section uses <ul>/<li> and has NO `try now` button.
    const reviewSection = byId(ids["settings.import.reviewSection"])!;
    expect(reviewSection).not.toBeNull();
    expect(reviewSection.querySelector("ul.desk-import-list")).not.toBeNull();
    const reviewItems = reviewSection.querySelectorAll("li.desk-import-item");
    expect(reviewItems.length).toBe(2);
    expect(reviewSection.textContent).not.toContain("try now");

    // Click review in your journal -> invokes import_open_journal_item with validated id.
    const reviewBtn = byId("settings.import.row.rev1.review") as HTMLButtonElement;
    expect(reviewBtn.textContent).toBe("review in your journal");
    expect(reviewBtn.getAttribute("aria-label")).toBe("review export.zip in your journal");
    reviewBtn.click();
    expect(invokeMock).toHaveBeenCalledWith("import_open_journal_item", { id: "20261122_143000" });

    // Click send again to review on expired row -> invokes import_send_again.
    const sendAgainBtn = byId("settings.import.row.exp1.sendAgain") as HTMLButtonElement;
    expect(sendAgainBtn.textContent).toBe("send again to review");
    expect(sendAgainBtn.getAttribute("aria-label")).toBe("send old-export.zip again to review");
    sendAgainBtn.click();
    expect(invokeMock).toHaveBeenCalledWith("import_send_again", { id: "exp1" });

    // Device section: retryable refused gets try now; non-retryable refused gets remove only; sending gets no buttons.
    const deviceSection = byId(ids["settings.import.deviceSection"])!;
    expect(deviceSection.querySelector("ul.desk-import-list")).not.toBeNull();
    expect(byId("settings.import.row.ref-retry.retry")).not.toBeNull();
    expect(byId("settings.import.row.ref-plan.retry")).toBeNull();
    expect(byId("settings.import.row.ref-plan.remove")).not.toBeNull();
    const sendingLi = deviceSection.querySelector('li[data-import-id="send1"]')!;
    expect(sendingLi.querySelectorAll("button").length).toBe(0);

    // Recent section: linked receipt opens detail; missing import_id renders calmly as non-link.
    const recentSection = byId(ids["settings.import.recentSection"])!;
    expect(recentSection.querySelector("ul.desk-import-recent-list")).not.toBeNull();
    const linkedReceipt = byId("settings.import.recent.20261122_140000") as HTMLButtonElement;
    expect(linkedReceipt).not.toBeNull();
    linkedReceipt.click();
    expect(invokeMock).toHaveBeenCalledWith("import_open_journal_item", { id: "20261122_140000" });
    expect(recentSection.querySelector(".desk-import-recent-row")?.textContent).toContain("unlinked-legacy.txt");

    // Counter facts at bottom render items unit.
    expect(document.querySelector(".desk-import-page .desk-facts")?.textContent).toContain("7 items");
  });

  it("preserves exact DOM node identity (toBe) for persistent aria-live region and focused row buttons across import://changed and health://changed", async () => {
    const listeners = new Map<string, (event: { payload: unknown }) => void>();
    listenMock.mockImplementation(async (eventName, cb) => {
      listeners.set(eventName, cb as (event: { payload: unknown }) => void);
      return () => {};
    });

    const initialDump = deskDump({ imports_ready_to_review: 1, imports_need_owner: false });
    const initialDoc = importDoc({
      ready_to_review: 1,
      rows: [
        row({
          id: "rev1",
          name: "export.zip",
          state: "ready_to_review",
          import_id: "20261122_143000",
          added: 200,
        }),
      ],
    });

    invokeMock.mockImplementation(async (cmd: string) => {
      if (cmd === "get_health") return initialDump;
      if (cmd === "import_status") return initialDoc;
      return null;
    });

    app.start();
    // Flush boot promises.
    await new Promise((resolve) => setTimeout(resolve, 0));
    app.__test__.openDeskSource("import");

    const appRoot = document.querySelector("#app")!;
    const liveBefore = document.getElementById("solstone-live-region")!;
    expect(liveBefore).not.toBeNull();
    expect(appRoot.contains(liveBefore)).toBe(false);
    expect(liveBefore.getAttribute("aria-live")).toBe("polite");

    const reviewBtnBefore = byId("settings.import.row.rev1.review") as HTMLButtonElement;
    expect(reviewBtnBefore).not.toBeNull();
    reviewBtnBefore.focus();
    expect(document.activeElement).toBe(reviewBtnBefore);

    // Emit import://changed adding another item while rev1 stays focused.
    const onImportChanged = listeners.get("import://changed");
    expect(onImportChanged).toBeDefined();
    onImportChanged!({
      payload: importDoc({
        ready_to_review: 1,
        waiting: 1,
        rows: [
          row({
            id: "rev1",
            name: "export.zip",
            state: "ready_to_review",
            import_id: "20261122_143000",
            added: 200,
          }),
          row({
            id: "send2",
            name: "notes.pdf",
            state: "sending",
            added: 300,
          }),
        ],
      }),
    });

    expect(byId("settings.import.row.rev1.review")).toBe(reviewBtnBefore);
    expect(document.activeElement).toBe(reviewBtnBefore);
    expect(document.getElementById("solstone-live-region")).toBe(liveBefore);
    expect(byId(ids["settings.import.deviceSection"])?.textContent).toContain("notes.pdf");

    // Emit health://changed (heartbeat + link change) while rev1 stays focused.
    const onHealthChanged = listeners.get("health://changed");
    expect(onHealthChanged).toBeDefined();
    onHealthChanged!({
      payload: deskDump({ link: "offline", imports_ready_to_review: 1, imports_waiting: 1 }),
    });

    expect(byId("settings.import.row.rev1.review")).toBe(reviewBtnBefore);
    expect(document.activeElement).toBe(reviewBtnBefore);
    expect(document.getElementById("solstone-live-region")).toBe(liveBefore);
    expect(document.querySelector(".desk-pill")?.textContent).toContain("offline");
  });

  it("uses the health queue on Home and only available detail for waiting files", () => {
    const dump = deskDump({ phase: "not_paired", imports_waiting: 1 });
    const local = { ...dump, sync: { ...dump.sync, other_waiting: 2, waiting_sources: ["import"] } };
    app.__test__.setImport(importDoc({ waiting: 9, rows: [
      row({ id: "w1", name: "one.txt", state: "waiting", added: 1700000000, size: 2048 }),
      row({ id: "w2", name: "two.txt", state: "waiting", added: undefined, size: undefined }),
    ] }));
    app.__test__.renderSettings(local);
    expect(document.querySelector(".desk-pill")?.textContent).toContain("3");
    document.querySelector<HTMLButtonElement>('[data-waiting-source="import"]')!.click();
    const known = document.querySelector('[data-import-id="w1"] .desk-import-detail')!.textContent;
    expect(known).toContain("2023");
    expect(known).toContain("2");
    const unknown = document.querySelector('[data-import-id="w2"] .desk-import-detail')!.textContent;
    expect(unknown).not.toMatch(/\d/);
    expect(document.querySelector('[data-choice="create"]')).not.toBeNull();
    expect((byId(ids["settings.import.choose"]) as HTMLButtonElement).disabled).toBe(false);
  });

  it("status pill never shows green connected when review or attention items exist, and status pane leads accurately", () => {
    // Ready to review -> orange review pill, never connected=true.
    const reviewDump = deskDump({ imports_ready_to_review: 2, imports_need_owner: false });
    app.__test__.setHealth(reviewDump);
    app.__test__.setImport(
      importDoc({
        ready_to_review: 2,
        rows: [
          row({ id: "r1", name: "a.zip", state: "ready_to_review", import_id: "20261122_143000" }),
          row({ id: "r2", name: "b.zip", state: "ready_to_review", import_id: "20261122_143001" }),
        ],
      }),
    );
    app.__test__.renderSettings(reviewDump);

    const pill = document.querySelector<HTMLButtonElement>(".desk-pill")!;
    expect(pill.textContent).toBe("2 ready to review");
    expect(pill.dataset.pillKind).toBe("review");
    expect(pill.dataset.connected).toBeUndefined();
    expect(document.querySelector(".desk-lead-headline")?.textContent).toBe("2 imports ready to review");
    expect(document.querySelector(".desk-lead-line")?.textContent).toBe("open import to review and start.");

    // Import fault stays on the import tile without a fault line on Status,
    // and Status stays quiet on connected rather than claiming caught up.
    const attnDump = deskDump({ imports_need_owner: true, imports_waiting: 0 });
    app.__test__.setHealth(attnDump);
    app.__test__.setImport(
      importDoc({
        needs_owner: true,
        rows: [row({ id: "f1", name: "bad.mov", state: "refused", reason: "too large" })],
      }),
    );
    app.__test__.renderSettings(attnDump);

    const attnPill = document.querySelector<HTMLButtonElement>(".desk-pill")!;
    expect(attnPill.textContent).toBe(t("windows.ui.connected"));
    expect(attnPill.dataset.connected).toBe("true");
    expect(attnPill.dataset.pillKind).toBeUndefined();
    expect(document.querySelector(".desk-lead-headline")?.textContent).toBe(
      t("windows.ui.connected"),
    );
    expect(document.querySelector(".desk-lead-line")?.textContent).toBe(
      t("windows.ui.nothingwaitingtosync"),
    );

    // has_refused alone (no import fault) keeps green connected + nothing waiting to sync.
    const refusedOnlyDump = deskDump({ has_refused: true, imports_need_owner: false, imports_waiting: 0 });
    app.__test__.setHealth(refusedOnlyDump);
    app.__test__.setImport(importDoc());
    app.__test__.renderSettings(refusedOnlyDump);
    const refusedPill = document.querySelector<HTMLButtonElement>(".desk-pill")!;
    expect(refusedPill.textContent).toBe(t("windows.ui.connected"));
    expect(refusedPill.dataset.connected).toBe("true");
    expect(refusedPill.dataset.pillKind).toBeUndefined();
    expect(document.querySelector(".desk-lead-headline")?.textContent).toBe(
      t("windows.ui.connected"),
    );
    expect(document.querySelector(".desk-lead-line")?.textContent).toBe(
      t("windows.ui.nothingwaitingtosync"),
    );

    // holds_uncounted outranks has_refused: neutral hollow dot, bare connected, no second line.
    app.__test__.renderSettings(deskDump({ has_refused: true, holds_uncounted: true }));
    const keptOverRefusedPill = document.querySelector<HTMLButtonElement>(".desk-pill")!;
    expect(keptOverRefusedPill.textContent).toBe(t("windows.ui.connected"));
    expect(keptOverRefusedPill.dataset.connected).toBeUndefined();
    expect(keptOverRefusedPill.dataset.pillKind).toBeUndefined();
    expect(document.querySelector(".desk-lead-headline")?.textContent).toBe(
      t("windows.ui.connected"),
    );
    expect(document.querySelector(".desk-lead-line")).toBeNull();

    // The status reading reaches the page: nothing gone in, no caught-up claim.
    const firstDump = deskDump({ imports_need_owner: false, imports_waiting: 0 });
    const firstSync = { ...firstDump.sync, delivery_confirmed: false };
    app.__test__.setImport(importDoc());
    app.__test__.renderSettings({ ...firstDump, sync: firstSync });
    expect(document.querySelector(".desk-lead-headline")?.textContent).toBe(
      t("windows.ui.connected"),
    );
    expect(document.querySelector(".desk-lead-line")?.textContent).toBe(
      t("windows.ui.nothingwaitingtosync"),
    );

    // Something a source keeps back: only "connected", and the dot isn't green.
    app.__test__.renderSettings({ ...firstDump, sync: { ...firstDump.sync, holds_uncounted: true } });
    const keptPill = document.querySelector<HTMLButtonElement>(".desk-pill")!;
    expect(keptPill.textContent).toBe(t("windows.ui.connected"));
    expect(keptPill.dataset.connected).toBeUndefined();
    expect(document.querySelector(".desk-lead-headline")?.textContent).toBe(
      t("windows.ui.connected"),
    );
    expect(document.querySelector(".desk-lead-line")).toBeNull();

    // Held imports (journal update or auth block) keep pill neutral and never claim caught up.
    app.__test__.setImport(
      importDoc({
        needs_owner: false,
        held_for_journal: true,
        waiting: 0,
        rows: [row({ id: "w1", name: "held.zip", state: "waiting" })],
      }),
    );
    app.__test__.renderSettings(deskDump({ imports_need_owner: false, imports_waiting: 0 }));
    const heldPill = document.querySelector<HTMLButtonElement>(".desk-pill")!;
    expect(heldPill.dataset.connected).toBeUndefined();
    expect(document.querySelector(".desk-lead-headline")?.textContent).not.toBe("all caught up");
  });

  it("unavailable import store renders one reopen banner with try again and no duplicate in recent", async () => {
    invokeMock.mockReset();
    invokeMock.mockResolvedValue(importDoc({ available: true, needs_owner: false }));
    const dump = deskDump({ imports_need_owner: true, imports_waiting: 0 });
    app.__test__.setHealth(dump);
    app.__test__.setImport(
      importDoc({
        available: false,
        needs_owner: true,
        recent: "couldn't read imports on this PC. nothing has been removed.",
      }),
    );
    app.__test__.openDeskSource("import");
    app.__test__.renderSettings(dump);

    const banners = document.querySelector(".desk-import-banners");
    expect(banners?.textContent).toContain("couldn't read imports on this PC");
    expect(document.querySelector(".desk-import-empty")).toBeNull();
    const tryAgain = Array.from(banners?.querySelectorAll("button") ?? []).find(
      (b) => b.textContent === t("windows.desktop.shared.copy.tryagain"),
    ) as HTMLButtonElement | undefined;
    expect(tryAgain).toBeDefined();
    tryAgain!.click();
    await vi.waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("import_reopen_store");
    });
  });

  it("hides more imports and all import history when unpaired or awaiting confirmation while keeping choose files enabled", () => {
    for (const phase of ["not_paired", "awaiting_confirmation"] as const) {
      const dump = deskDump({ phase, link: null });
      app.__test__.setHealth(dump);
      app.__test__.setImport(
        importDoc({
          waiting: 1,
          rows: [row({ id: "w1", name: "queued.pdf", state: "waiting" })],
        }),
      );
      app.__test__.openDeskSource("import");

      const choose = byId(ids["settings.import.choose"]) as HTMLButtonElement;
      expect(choose).not.toBeNull();
      expect(choose.disabled).toBe(false);
      expect(byId(ids["settings.import.more"])).toBeNull();
      expect(document.querySelector(".desk-import-helper")).toBeNull();
      expect(byId(ids["settings.import.allHistory"])).toBeNull();
      expect(byId(ids["settings.import.recentSection"])).toBeNull();
      expect(document.querySelector(".desk-import-empty")).toBeNull();
      const pane = document.querySelector(".desk-pane")!;
      expect(pane.textContent).toContain("queued.pdf");
      if (phase === "not_paired") {
        const choices = pane.querySelectorAll<HTMLElement>("[data-choice]");
        expect(Array.from(choices, node => node.dataset.choice)).toEqual(["create", "connect"]);
        expect(Array.from(pane.querySelectorAll("button"), node => node.textContent))
          .not.toContain(t("windows.ui.connectajournal"));
      }

      const expectedHold =
        phase === "not_paired"
          ? "imports wait on this device until you connect a journal."
          : "imports wait until you confirm your journal's mark.";
      expect(document.querySelector(".desk-import-hold")?.textContent).toBe(expectedHold);
    }
  });

  it("shows empty recent history only for a paired journal with a known empty list", () => {
    const paired = deskDump();
    app.__test__.setHealth(paired);
    app.__test__.setImport(importDoc({ recent_receipts: [] }));
    app.__test__.openDeskSource("import");
    expect(byId(ids["settings.import.recentSection"])?.querySelector(".desk-import-empty")?.textContent)
      .toBe(t("windows.ui.nothingyetxec5a8da6"));
    expect(byId(ids["settings.import.allHistory"])).not.toBeNull();
    app.__test__.renderSettings(deskDump({ phase: "not_paired", link: null }));
    expect(byId(ids["settings.import.recentSection"])).toBeNull();
  });

  it("remove dialog uses ready-to-review copy and restores focus to triggering button on cancel", async () => {
    const dump = deskDump({ imports_ready_to_review: 1 });
    app.__test__.setHealth(dump);
    app.__test__.setImport(
      importDoc({
        ready_to_review: 1,
        rows: [
          row({
            id: "rev1",
            name: "export.zip",
            state: "ready_to_review",
            import_id: "20261122_143000",
          }),
        ],
      }),
    );
    app.__test__.openDeskSource("import");

    invokeMock.mockImplementation(async (cmd: string) => {
      if (cmd === "import_prepare_remove") {
        return {
          name: "export.zip",
          may_have_reached: true,
          missing_copy: false,
          ready_to_review: true,
        };
      }
      return null;
    });

    const removeBtn = byId("settings.import.row.rev1.remove") as HTMLButtonElement;
    expect(removeBtn.textContent).toBe(t("windows.ui.removex7e5608ab"));
    expect(removeBtn.textContent).not.toBe(t("windows.technical.remove"));
    removeBtn.focus();
    removeBtn.click();
    await new Promise((resolve) => setTimeout(resolve, 0));

    const dialog = document.querySelector("dialog.desk-import-confirm") as HTMLDialogElement;
    expect(dialog).not.toBeNull();
    expect(dialog.querySelector("h2, h3, .desk-confirm-title")?.textContent ?? dialog.textContent).toContain(
      t("windows.ui.removearg0", { arg0: "export.zip" }),
    );
    expect(dialog.querySelector("p")?.textContent).toBe(
      "this removes the copy on this device. the waiting copy in your journal stays there until you discard it or it expires.",
    );
    const dialogButtons = Array.from(dialog.querySelectorAll("button"));
    const confirmRemoveBtn = dialogButtons.find(
      (btn) => btn.textContent === t("windows.ui.removex7e5608ab"),
    );
    expect(confirmRemoveBtn).toBeDefined();
    expect(confirmRemoveBtn!.textContent).not.toBe(t("windows.technical.remove"));

    const cancelBtn = dialog.querySelector("button") as HTMLButtonElement;
    cancelBtn.click();
    expect(document.querySelector("dialog.desk-import-confirm")).toBeNull();
    expect(document.activeElement).toBe(removeBtn);
  });

  it("moves focus to pane title at narrow <720px and closes back to home/status on Escape restoring tile focus", () => {
    const dump = deskDump();
    app.__test__.setHealth(dump);
    app.__test__.setImport(importDoc());

    // Narrow <720px width moves focus to .desk-pane-title.
    Object.defineProperty(window, "innerWidth", { value: 600, writable: true, configurable: true });
    app.__test__.renderSettings(dump);
    app.__test__.openDeskSource("import");
    const paneTitle = document.querySelector<HTMLElement>(".desk-pane-title")!;
    expect(document.activeElement).toBe(paneTitle);

    // Escape closes pane back to status and restores focus to the import tile.
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    expect(app.__test__.getDesk()).toEqual({ row: "home", pane: "status" });
    const importTileBtn = document.querySelector<HTMLButtonElement>('[data-tile="import"] .desk-tile-open');
    expect(document.activeElement).toBe(importTileBtn);
  });

  it("relies on native WindowEvent::Focused for import_reconcile instead of duplicating it from JS focus handlers", async () => {
    const dump = deskDump();
    invokeMock.mockImplementation(async (cmd: string) => {
      if (cmd === "get_health") return dump;
      return null;
    });

    app.start();
    await new Promise((resolve) => setTimeout(resolve, 0));
    invokeMock.mockClear();

    window.dispatchEvent(new Event("focus"));
    expect(invokeMock).not.toHaveBeenCalledWith("import_reconcile");
  });

  it("derives resumable tile progress, checking, paused non-fault, and row sort rank", () => {
    expect(formatTransferSize(0)).toBe("0 B");
    expect(formatTransferSize(1024 * 512)).toBe("512 KB");
    expect(formatTransferSize(16 * 1024 * 1024)).toBe("16.0 MB");
    expect(formatTransferSize(4 * 1024 * 1024 * 1024)).toBe("4.0 GB");

    const gib = 1024 * 1024 * 1024;
    expect(
      importTileView({
        rows: [
          {
            name: "archive.zip",
            state: "sending",
            resumable: true,
            phase: "sending",
            bytes_sent: Math.round(1.2 * gib),
            bytes_total: 4 * gib,
          },
        ],
        waitingForJournal: false,
        needsAttention: false,
      }),
    ).toEqual({
      word: "sending",
      sub: "1.2 GB of 4.0 GB",
      ariaLabel: "import, sending. 1.2 GB of 4.0 GB.",
    });

    expect(
      importTileView({
        rows: [
          {
            name: "archive.zip",
            state: "sending",
            resumable: true,
            phase: "sending",
            bytes_sent: gib,
            bytes_total: 4 * gib,
          },
          { name: "next.pdf", state: "waiting" },
          { name: "later.pdf", state: "waiting" },
        ],
        waitingForJournal: false,
        needsAttention: false,
      }),
    ).toEqual({
      word: "sending",
      sub: "1.0 GB of 4.0 GB · 2 more waiting",
      ariaLabel: "import, sending. 1.0 GB of 4.0 GB · 2 more waiting.",
    });

    expect(
      importTileView({
        rows: [
          {
            name: "archive.zip",
            state: "sending",
            resumable: true,
            phase: "checking",
            bytes_sent: 4 * gib,
            bytes_total: 4 * gib,
          },
        ],
        waitingForJournal: false,
        needsAttention: false,
      }),
    ).toEqual({
      word: "sending",
      sub: "checking file",
      ariaLabel: "import, sending. checking file.",
    });

    expect(
      importTileView({
        rows: [
          {
            name: "archive.zip",
            state: "paused",
            resumable: true,
            phase: "paused",
            bytes_sent: 2 * gib,
            bytes_total: 4 * gib,
          },
        ],
        waitingForJournal: true,
        needsAttention: false,
      }),
    ).toEqual({
      word: "paused",
      sub: "2.0 GB of 4.0 GB",
      ariaLabel: "import, paused. 2.0 GB of 4.0 GB.",
    });

    const sorted = sortImportRows([
      { id: "w", state: "waiting", added: 10 },
      { id: "p", state: "paused", added: 5 },
      { id: "s", state: "sending", added: 1 },
      { id: "f", state: "refused", added: 1 },
    ]);
    expect(sorted.map((r) => r.id)).toEqual(["f", "s", "p", "w"]);
  });

  it("renders resumable progress bar, checking, paused non-fault, and cancel preserving DOM focus", () => {
    const dump = deskDump({ imports_waiting: 1 });
    app.__test__.setHealth(dump);
    const total = 4 * 1024 * 1024 * 1024;
    const first = 1024 * 1024 * 1024;
    const second = 2 * 1024 * 1024 * 1024;

    app.__test__.setImport(
      importDoc({
        waiting: 1,
        rows: [
          row({
            id: "big1",
            name: "takeout.zip",
            state: "sending",
            size: total,
            bytes_sent: first,
            bytes_total: total,
            resumable: true,
            phase: "sending",
            can_cancel: true,
          }),
        ],
      }),
    );
    app.__test__.openDeskSource("import");

    const rowLi = document.querySelector<HTMLLIElement>('li[data-import-id="big1"]')!;
    const bar = rowLi.querySelector<HTMLElement>(".desk-import-progress")!;
    const cancelBtn = byId("settings.import.row.big1.cancel") as HTMLButtonElement;
    expect(bar.getAttribute("aria-valuenow")).toBe("25");
    expect(rowLi.querySelector(".desk-import-detail")?.textContent).toBe("1.0 GB of 4.0 GB (25%)");
    expect(cancelBtn).not.toBeNull();

    // Progress updates preserve DOM node identity and active button focus.
    cancelBtn.focus();
    app.__test__.setImport(
      importDoc({
        waiting: 1,
        rows: [
          row({
            id: "big1",
            name: "takeout.zip",
            state: "sending",
            size: total,
            bytes_sent: second,
            bytes_total: total,
            resumable: true,
            phase: "sending",
            can_cancel: true,
          }),
        ],
      }),
    );
    app.__test__.renderSettings(dump);
    expect(document.querySelector('li[data-import-id="big1"]')).toBe(rowLi);
    expect(document.activeElement).toBe(cancelBtn);
    expect(bar.getAttribute("aria-valuenow")).toBe("50");
    expect(rowLi.querySelector(".desk-import-detail")?.textContent).toBe("2.0 GB of 4.0 GB (50%)");

    // Clicking cancel invokes import_cancel with the item id.
    invokeMock.mockClear();
    cancelBtn.click();
    expect(invokeMock).toHaveBeenCalledWith("import_cancel", { id: "big1" });

    // Paused state renders paused badge + bar + non-fault detail + cancel.
    app.__test__.setImport(
      importDoc({
        waiting: 1,
        needs_owner: false,
        rows: [
          row({
            id: "big1",
            name: "takeout.zip",
            state: "paused",
            size: total,
            bytes_sent: second,
            bytes_total: total,
            resumable: true,
            phase: "paused",
            can_cancel: true,
          }),
        ],
      }),
    );
    app.__test__.renderSettings(dump);
    expect(rowLi.querySelector(".desk-import-badge")?.getAttribute("data-state")).toBe("paused");
    expect(bar.classList.contains("is-paused")).toBe(true);
    expect(byId("settings.import.row.big1.cancel")).not.toBeNull();

    // Checking phase fills bar to 100% and hides cancel while finalizing checksum.
    app.__test__.setImport(
      importDoc({
        waiting: 1,
        rows: [
          row({
            id: "big1",
            name: "takeout.zip",
            state: "sending",
            size: total,
            bytes_sent: total,
            bytes_total: total,
            resumable: true,
            phase: "checking",
            can_cancel: false,
          }),
        ],
      }),
    );
    app.__test__.renderSettings(dump);
    expect(bar.getAttribute("aria-valuenow")).toBe("100");
    expect(rowLi.querySelector(".desk-import-detail")?.textContent).toBe("checking the complete file");
    expect(byId("settings.import.row.big1.cancel")).toBeNull();
  });

  it("renders distinct markers, state transitions, and openable/non-openable accessibility labels for all three recent receipt outcomes", () => {
    const dump = deskDump();
    const nowMs = Date.now();
    app.__test__.setHealth(dump);
    app.__test__.setImport(
      importDoc({
        recent_receipts: [
          {
            filename: "arrived-default.md",
            import_id: "20261213_100001",
            instance_id: "j-1",
            delivered_at_epoch_ms: nowMs - 120_000,
          },
          {
            filename: "completed-openable.md",
            import_id: "20261213_100002",
            instance_id: "j-1",
            delivered_at_epoch_ms: nowMs - 120_000,
            outcome: "completed",
          },
          {
            filename: "failed-openable.md",
            import_id: "20261213_100003",
            instance_id: "j-1",
            delivered_at_epoch_ms: nowMs - 120_000,
            outcome: "failed",
          },
          {
            filename: "plain-arrived.txt",
            import_id: null,
            instance_id: "j-1",
            delivered_at_epoch_ms: nowMs - 120_000,
            outcome: "arrived",
          },
          {
            filename: "plain-failed.txt",
            import_id: null,
            instance_id: "j-1",
            delivered_at_epoch_ms: nowMs - 120_000,
            outcome: "failed",
          },
        ],
      }),
    );
    app.__test__.openDeskSource("import");
    expect(invokeMock).toHaveBeenCalledWith("import_reconcile");

    const recentItems = Array.from(
      document.querySelectorAll<HTMLLIElement>(".desk-import-recent-item"),
    );
    expect(recentItems.length).toBe(5);
    expect(recentItems.map((li) => li.dataset.outcome)).toEqual([
      "arrived",
      "completed",
      "failed",
      "arrived",
      "failed",
    ]);

    // Openable arrived (omitted outcome defaults to arrived): neutral marker, never green check.
    const arrivedBtn = byId("settings.import.recent.20261213_100001") as HTMLButtonElement;
    expect(arrivedBtn.querySelector("svg.desk-import-arrived")).not.toBeNull();
    expect(arrivedBtn.querySelector("svg.desk-import-check")).toBeNull();
    expect(arrivedBtn.querySelector("svg.desk-import-failed")).toBeNull();

    // Openable completed: earned green check marker only.
    const completedBtn = byId("settings.import.recent.20261213_100002") as HTMLButtonElement;
    expect(completedBtn.querySelector("svg.desk-import-check")).not.toBeNull();
    expect(completedBtn.querySelector("svg.desk-import-arrived")).toBeNull();
    expect(completedBtn.querySelector("svg.desk-import-failed")).toBeNull();

    // Openable failed: error diamond marker and failed meta styling.
    const failedBtn = byId("settings.import.recent.20261213_100003") as HTMLButtonElement;
    expect(failedBtn.querySelector("svg.desk-import-failed")).not.toBeNull();
    expect(failedBtn.querySelector("svg.desk-import-check")).toBeNull();
    expect(failedBtn.querySelector(".desk-import-recent-meta.is-failed")).not.toBeNull();

    // Distinct non-empty visible subtitles and aria-labels across outcomes.
    const metas = [arrivedBtn, completedBtn, failedBtn].map(
      (btn) => btn.querySelector(".desk-import-recent-meta")?.textContent ?? "",
    );
    for (const meta of metas) expect(meta.length).toBeGreaterThan(0);
    expect(new Set(metas).size).toBe(3);

    const openLabels = [arrivedBtn, completedBtn, failedBtn].map(
      (btn) => btn.getAttribute("aria-label") ?? "",
    );
    expect(openLabels[0]).toContain("arrived-default.md");
    expect(openLabels[1]).toContain("completed-openable.md");
    expect(openLabels[2]).toContain("failed-openable.md");
    expect(new Set(openLabels).size).toBe(3);

    // Non-openable rows carry role="group", distinct markers, and complete state-accurate aria-labels.
    const plainRows = Array.from(
      document.querySelectorAll<HTMLDivElement>(".desk-import-recent-row"),
    );
    expect(plainRows.length).toBe(2);
    expect(plainRows[0].getAttribute("role")).toBe("group");
    expect(plainRows[0].querySelector("svg.desk-import-arrived")).not.toBeNull();
    expect(plainRows[0].getAttribute("aria-label")).toContain("plain-arrived.txt");
    expect(plainRows[1].getAttribute("role")).toBe("group");
    expect(plainRows[1].querySelector("svg.desk-import-failed")).not.toBeNull();
    expect(plainRows[1].getAttribute("aria-label")).toContain("plain-failed.txt");
    expect(plainRows[0].getAttribute("aria-label")).not.toBe(plainRows[1].getAttribute("aria-label"));

    // Non-openable completed row + transition from arrived -> completed -> arrived (404 clear).
    app.__test__.setImport(
      importDoc({
        recent_receipts: [
          {
            filename: "arrived-default.md",
            import_id: "20261213_100001",
            instance_id: "j-1",
            delivered_at_epoch_ms: nowMs - 120_000,
            outcome: "completed",
          },
          {
            filename: "plain-completed.txt",
            import_id: null,
            instance_id: "j-1",
            delivered_at_epoch_ms: nowMs - 120_000,
            outcome: "completed",
          },
        ],
      }),
    );
    app.__test__.renderSettings(dump);
    const upgradedBtn = byId("settings.import.recent.20261213_100001") as HTMLButtonElement;
    expect(upgradedBtn.querySelector("svg.desk-import-check")).not.toBeNull();
    const plainCompleted = document.querySelector<HTMLDivElement>(".desk-import-recent-row")!;
    expect(plainCompleted.getAttribute("role")).toBe("group");
    expect(plainCompleted.querySelector("svg.desk-import-check")).not.toBeNull();
    expect(plainCompleted.getAttribute("aria-label")).toContain("plain-completed.txt");
    expect(plainCompleted.getAttribute("aria-label")).not.toBe(upgradedBtn.getAttribute("aria-label"));

    // Reset back to arrived (e.g. deleted import 404) clears green check cleanly.
    app.__test__.setImport(
      importDoc({
        recent_receipts: [
          {
            filename: "arrived-default.md",
            import_id: "20261213_100001",
            instance_id: "j-1",
            delivered_at_epoch_ms: nowMs - 120_000,
            outcome: "arrived",
          },
        ],
      }),
    );
    app.__test__.renderSettings(dump);
    const clearedBtn = byId("settings.import.recent.20261213_100001") as HTMLButtonElement;
    expect(clearedBtn.querySelector("svg.desk-import-arrived")).not.toBeNull();
    expect(clearedBtn.querySelector("svg.desk-import-check")).toBeNull();
  });
});
