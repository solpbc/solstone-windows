// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

import { describe, expect, it, vi } from "vitest";

import { renderDesk, type DeskActions, type DeskView } from "../src/shell/view";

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
  it("opens directly from Home and displays held sessions on Status", () => {
    const glow = { ready: true, failure: null, waiting: 2, open: vi.fn() };
    const shell = renderDesk({ ...home, glow }, parts(), actions());
    shell.querySelector<HTMLButtonElement>("#open-glow")!.click();
    expect(glow.open).toHaveBeenCalledOnce();
    expect(shell.querySelector(".desk-journal-facts")?.textContent).toMatch(/glow\s*2/i);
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
