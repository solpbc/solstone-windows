// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

import { describe, expect, it, vi } from "vitest";

import { patchDeskPill, renderDesk, type DeskActions, type DeskView } from "../src/shell/view";

function shelfPageView(width: DeskView["width"]): DeskView {
  return {
    width,
    row: "help",
    shelfOpen: false,
    phoneShowsPane: false,
    greeting: "",
    pill: "",
    journalName: "",
    journalChips: null,
    pausedLine: null,
    badges: [],
    tiles: [],
    rows: [],
    paneTitle: "",
    titleGlyph: null,
    paneIsStatus: true,
    connected: false,
    leadHeadline: "",
    leadLines: [],
    kept: null,
    facts: [],
    showConnect: false,
    showTechnical: false,
    shelfPage: true,
    pageVerdict: null,
  };
}

function actions(onBackHome = vi.fn()): DeskActions {
  return {
    onShelf: vi.fn(),
    onShelfToggle: vi.fn(),
    onBackHome,
    onPill: vi.fn(),
    onResume: vi.fn(),
    onClosePane: vi.fn(),
    onTechnical: vi.fn(),
    onTile: vi.fn(),
    onSwitch: vi.fn(),
    onStatus: vi.fn(),
  };
}

const parts = () => ({
  notice: null,
  unread: null,
  saveRetry: null,
  paneExtra: null,
  shelfBody: document.createElement("section"),
});

describe("Glow availability", () => {
  const home = { ...shelfPageView("full"), row: "home" as const, shelfPage: false, connected: true };
  it("shows neither a shelf row nor an opener when unavailable", () => {
    const shell = renderDesk(home, parts(), actions());
    expect(shell.querySelector("#settings-nav")?.textContent).not.toMatch(/glow/i);
    expect(shell.querySelector("#open-glow")).toBeNull();
  });
  it("keeps setup reachable while waiting for the first verified bundle", () => {
    const glow = { ready: false, failure: null, waiting: 0, open: vi.fn() };
    const shell = renderDesk({ ...home, glow }, parts(), actions());
    expect(shell.querySelector("#settings-nav")?.textContent).toMatch(/glow/i);
    expect(shell.querySelector("#open-glow")).toBeNull();
  });
  it("keeps Home free of launch controls and omits standalone glow count row from journal facts", () => {
    const glow = { ready: true, failure: null, waiting: 2, open: vi.fn() };
    const shell = renderDesk(
      { ...home, glow, waitingSources: [{ id: "glow", name: "glow" }] },
      parts(),
      actions(),
    );
    expect(shell.querySelector("#open-glow, .glow-open")).toBeNull();
    expect(shell.querySelector(".desk-journal-facts")).toBeNull();
    const waitingRow = shell.querySelector<HTMLButtonElement>('.desk-waiting-row[data-waiting-source="glow"]');
    expect(waitingRow).not.toBeNull();
    expect(waitingRow!.textContent).not.toMatch(/\d/);
    expect(waitingRow!.querySelector("svg")).not.toBeNull();
  });
});

describe("Status pane syncing pulse, count flag, waiting sources, and pill patching", () => {
  const baseHome = { ...shelfPageView("full"), row: "home" as const, shelfPage: false, connected: false };

  it("attaches leadSyncingPulse and explicit leadIsCount even for formatted numerals", () => {
    const shell = renderDesk(
      {
        ...baseHome,
        pillKind: "syncing",
        leadHeadline: "1,234",
        leadLines: ["syncing to your journal…"],
        leadIsCount: true,
        leadSyncingPulse: true,
      },
      parts(),
      actions(),
    );
    const lead = shell.querySelector<HTMLElement>(".desk-lead");
    expect(lead?.dataset.syncing).toBe("true");
    const headline = shell.querySelector<HTMLElement>(".desk-lead-headline");
    expect(headline?.dataset.count).toBe("true");
  });

  it("hides what is waiting when empty and routes row clicks via onStatus without numbers", () => {
    const emptyShell = renderDesk({ ...baseHome, waitingSources: [] }, parts(), actions());
    expect(emptyShell.querySelector(".desk-waiting-sources")).toBeNull();

    const act = actions();
    const shell = renderDesk(
      {
        ...baseHome,
        waitingSources: [
          { id: "screen", name: "screen" },
          { id: "glow", name: "glow" },
        ],
      },
      parts(),
      act,
    );
    const rows = Array.from(shell.querySelectorAll<HTMLButtonElement>(".desk-waiting-row"));
    expect(rows.map((r) => r.dataset.waitingSource)).toEqual(["screen", "glow"]);
    for (const r of rows) {
      expect(r.textContent).not.toMatch(/\d/);
    }
    rows[1].click();
    expect(act.onStatus).toHaveBeenCalledWith("glow");
  });

  it("patchDeskPill updates dataset.pillKind across syncing, waiting, review, and connected", () => {
    const shell = renderDesk({ ...baseHome, pill: "connected", connected: true, pillKind: "connected" }, parts(), actions());
    const pill = shell.querySelector<HTMLElement>(".desk-pill")!;
    expect(pill.dataset.connected).toBe("true");
    expect(pill.dataset.pillKind).toBeUndefined();

    patchDeskPill(shell, { pill: "2 syncing", connected: false, pillKind: "syncing" });
    expect(pill.dataset.connected).toBeUndefined();
    expect(pill.dataset.pillKind).toBe("syncing");

    patchDeskPill(shell, { pill: "2 waiting", connected: false, pillKind: "waiting" });
    expect(pill.dataset.pillKind).toBe("waiting");

    patchDeskPill(shell, { pill: "1 ready to review", connected: false, pillKind: "review" });
    expect(pill.dataset.pillKind).toBe("review");

    patchDeskPill(shell, { pill: "connected", connected: true, pillKind: "connected" });
    expect(pill.dataset.connected).toBe("true");
    expect(pill.dataset.pillKind).toBeUndefined();
  });
});

describe("a shelf page", () => {
  it.each(["narrower", "phone"] as const)("has a way back home at %s width, where the rail is hidden", (width) => {
    const onBackHome = vi.fn();
    const shell = renderDesk(shelfPageView(width), parts(), actions(onBackHome));
    const back = shell.querySelector<HTMLButtonElement>(".desk-deck .desk-back");
    expect(back).not.toBeNull();
    back!.click();
    expect(onBackHome).toHaveBeenCalledTimes(1);
  });

  it("leaves home to the rail at full width", () => {
    const shell = renderDesk(shelfPageView("full"), parts(), actions());
    expect(shell.querySelector(".desk-deck .desk-back")).toBeNull();
  });
});

describe("the shelf button", () => {
  const deckView = (width: DeskView["width"], badges: string[], shelfOpen = false): DeskView => ({
    ...shelfPageView(width),
    row: "home",
    shelfPage: false,
    shelfOpen,
    badges,
  });
  const dot = (shell: HTMLElement) => shell.querySelector(".desk-shelf-button .desk-badge");

  it.each(["narrower", "phone"] as const)("carries a hidden row's dot at %s width", (width) => {
    const shell = renderDesk(deckView(width, ["updates"]), parts(), actions());
    expect(dot(shell)).not.toBeNull();
    expect(shell.querySelector(".desk-shelf-button")!.getAttribute("aria-description")).toBeTruthy();
  });

  it("has no dot when no row has one", () => {
    expect(dot(renderDesk(deckView("narrower", []), parts(), actions()))).toBeNull();
  });

  it("has no dot while the shelf is open and shows its rows' own", () => {
    expect(dot(renderDesk(deckView("narrower", ["journal"], true), parts(), actions()))).toBeNull();
  });

  it("is not there at full width, where the rail shows each row's dot", () => {
    expect(renderDesk(deckView("full", ["updates"]), parts(), actions()).querySelector(".desk-shelf-button")).toBeNull();
  });
});

describe("Status pane empty omissions, 4-column rows, and unpaired journal foot hiding", () => {
  const baseHome = { ...shelfPageView("full"), row: "home" as const, shelfPage: false, connected: false };

  it("omits status column headers when rows are empty and omits empty journal facts section", () => {
    const shell = renderDesk({ ...baseHome, rows: [], kept: null, facts: [] }, parts(), actions());
    expect(shell.querySelector(".desk-status-labels")).toBeNull();
    expect(shell.querySelector(".desk-journal-facts")).toBeNull();
  });

  it("keeps nothing-yet status rows aligned on four columns with empty fourth track", () => {
    const shell = renderDesk(
      {
        ...baseHome,
        rows: [{ id: "audio", name: "audio", nothingYet: true, total: "", relative: "", hasFacts: true }],
      },
      parts(),
      actions(),
    );
    expect(shell.querySelector(".desk-status-labels")).not.toBeNull();
    const row = shell.querySelector<HTMLButtonElement>(".desk-status-row")!;
    expect(row.children).toHaveLength(4);
    expect(row.querySelector(".desk-status-empty")?.textContent).toBe("nothing yet");
    expect(row.querySelector(".desk-status-relative")?.textContent).toBe("");
  });

  it.each(["full", "narrower", "phone"] as const)(
    "hides the bottom .desk-journal pill at %s width when showJournalFoot is false",
    (width) => {
      const shell = renderDesk({ ...baseHome, width, showJournalFoot: false }, parts(), actions());
      expect(shell.querySelector(".desk-journal")).toBeNull();
    },
  );
});
