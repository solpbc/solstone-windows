// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
// @vitest-environment jsdom

import "./setup";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { automationContract } from "../src/lib/contract";
import { t } from "../src/i18n";
import * as app from "../src/main";
import {
  arrangeHome,
  letterChip,
  moveCard,
  moveOptions,
  movedAnnouncement,
  orderStorageKey,
  originLine,
  savedOrder,
  shownPins,
  tilesLit,
  type PinView,
  type TilesView,
} from "../src/shell/tiles";
import { observingDump, sampleMarkSpec } from "./fixtures";

const ids = automationContract.automation_ids;
const invokeMock = vi.mocked(invoke);

const TILE_A = `tl_${"a1".repeat(12)}`;
const TILE_B = `tl_${"b2".repeat(12)}`;
const TILE_C = `tl_${"c3".repeat(12)}`;
const CID = (n: string) => `bafkrei${n.repeat(52).slice(0, 52)}`;

function pin(tileId: string, overrides: Partial<PinView> = {}): PinView {
  return {
    tileId,
    manifestCid: CID(tileId.slice(3, 4)),
    name: "Garden planner",
    shortName: null,
    themeColor: null,
    backgroundColor: null,
    origin: { kind: "owner_file" },
    icon: null,
    ...overrides,
  };
}

function tilesView(overrides: Partial<TilesView> = {}): TilesView {
  return {
    binding: "pair-a",
    availability: { state: "on", rev: "f".repeat(64) },
    refused: false,
    pins: [
      pin(TILE_A, { name: "Garden planner", origin: { kind: "agent", label: "Claude" } }),
      pin(TILE_B, { name: "Reading list", origin: { kind: "owner_file" } }),
      pin(TILE_C, { name: "Trail log", origin: { kind: "atproto_record", handle_hint: "alice.example.com" } }),
    ],
    ...overrides,
  };
}

function deskDump(binding = "pair-a") {
  const base = observingDump();
  return {
    ...base,
    sync: {
      ...base.sync,
      pairing: { ...base.sync.pairing, phase: "paired", binding, mark: sampleMarkSpec("amber", "pine", "#d97706") },
      journal_link: "connected",
    },
    setup: {
      sequence_enabled: true,
      mic: true,
      system_audio: false,
      screen: true,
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

function render(view: TilesView | null, binding = "pair-a"): void {
  const dump = deskDump(binding);
  app.__test__.setRoute("home");
  app.__test__.setHealth(dump);
  app.__test__.setTiles(view);
  app.__test__.renderSettings(dump);
}

const deckIds = () =>
  [...document.querySelectorAll<HTMLElement>(".desk-grid > .desk-tile[data-tile]")].map((el) => el.dataset.tile ?? "");
const card = (tileId: string) => document.querySelector<HTMLElement>(`.desk-tile[data-tile="tile:${tileId}"]`)!;
const openButton = (tileId: string) => card(tileId).querySelector<HTMLButtonElement>(".desk-tile-open")!;

describe("home order", () => {
  const cards = (...idList: string[]) => idList.map((id) => ({ id }));
  const order = (list: { id: string }[]) => list.map((c) => c.id);

  it("puts pins after the sources in the journal's order, with import and add more last", () => {
    const shown = arrangeHome(cards("audio", "screen", "import", "addMore", "tile:a", "tile:b"), []);
    expect(order(shown)).toEqual(["audio", "screen", "tile:a", "tile:b", "import", "addMore"]);
  });

  it("keeps this PC's order, appends a new pin at the end and skips an unpinned one", () => {
    const saved = ["tile:b", "source:screen", "tile:gone", "source:audio", "tile:a"];
    const shown = arrangeHome(cards("audio", "screen", "import", "addMore", "tile:a", "tile:b", "tile:new"), saved);
    expect(order(shown)).toEqual(["tile:b", "screen", "audio", "tile:a", "tile:new", "import", "addMore"]);
  });

  it("puts a source back beside its neighbour when it leaves the quiet fold", () => {
    const saved = ["tile:a", "source:audio", "source:screen"];
    const shown = arrangeHome(cards("audio", "browsers", "screen", "import", "addMore", "tile:a"), saved);
    expect(order(shown)).toEqual(["tile:a", "audio", "browsers", "screen", "import", "addMore"]);
  });

  it("never saves or moves import and add more", () => {
    const ids = ["audio", "tile:a", "import", "addMore"];
    expect(savedOrder(ids)).toEqual(["source:audio", "tile:a"]);
    expect(moveCard(ids, "tile:a", 1)).toBeNull();
    expect(moveCard(ids, "audio", -1)).toBeNull();
    expect(moveCard(ids, "tile:a", -1)).toEqual(["tile:a", "audio"]);
    expect(moveOptions(ids, "tile:a")).toEqual({ earlier: true, later: false });
    expect(movedAnnouncement(["tile:a", "audio", "import"], "tile:a")).toBe(
      t("windows.home.tile.a11y.moved", { position: "1", count: "2" }),
    );
  });
});

describe("pinned tile cards", () => {
  it("draws nothing while tiles are dark or for another pairing", () => {
    expect(shownPins(tilesView({ availability: { state: "off" } }), "pair-a")).toEqual([]);
    expect(shownPins(tilesView(), "pair-b")).toEqual([]);
    expect(shownPins(null, "pair-a")).toEqual([]);
    expect(shownPins(tilesView({ availability: { state: "unreadable" } }), "pair-a")).toHaveLength(3);
    expect(tilesLit(tilesView({ availability: { state: "off" } }), "pair-a")).toBe(false);
    expect(tilesLit(tilesView({ availability: { state: "unknown" }, pins: [] }), "pair-a")).toBe(false);
    expect(tilesLit(tilesView({ availability: { state: "unknown" } }), "pair-a")).toBe(true);
    expect(tilesLit(tilesView(), "pair-a")).toBe(true);
  });

  it("names each origin with its own line", () => {
    expect(originLine({ kind: "agent", label: "Claude" })).toBe(t("windows.home.tile.origin.agent", { agent: "Claude" }));
    expect(originLine({ kind: "owner_file" })).toBe(t("windows.home.tile.origin.file"));
    expect(originLine({ kind: "atproto_record", handle_hint: "alice.example.com" })).toBe(
      t("windows.home.tile.origin.record", { handle: "alice.example.com" }),
    );
    expect(originLine({ kind: "atproto_record" })).toBe(t("windows.home.tile.origin.record.nohandle"));
    expect(originLine({ kind: "other" })).toBe("");
  });

  it("uses the package colours for the letter only when they read at 4.5:1", () => {
    const base = { name: "trail log", shortName: null };
    expect(letterChip({ ...base, themeColor: "#ffffff", backgroundColor: "#1d4ed8" })).toEqual({
      kind: "colors",
      letter: "t",
      background: "#1d4ed8",
      ink: "#ffffff",
    });
    expect(letterChip({ ...base, themeColor: "#eeeeee", backgroundColor: "#ffffff" }).kind).toBe("neutral");
    expect(letterChip({ ...base, themeColor: "blue", backgroundColor: "#000" }).kind).toBe("neutral");
    expect(letterChip({ ...base, themeColor: null, backgroundColor: null })).toEqual({ kind: "neutral", letter: "t" });
  });
});

describe("home deck with pins", () => {
  beforeEach(() => {
    document.body.replaceChildren();
    const root = document.createElement("div");
    root.id = "app";
    root.setAttribute("data-automation-id", ids["settings.window.root"]);
    document.body.append(root);
    app.__test__.reset();
    app.__test__.setRoot(root);
    invokeMock.mockReset();
  });

  it("shows no tile card, saved order or arrange menu when the journal has no tiles", () => {
    localStorage.setItem(orderStorageKey("pair-a"), JSON.stringify(["source:screen", "source:audio"]));
    render(null);
    expect(document.querySelectorAll(".desk-tile-pin")).toHaveLength(0);
    expect(deckIds().slice(0, 2)).toEqual(["audio", "screen"]);
    const source = document.querySelector<HTMLElement>('.desk-tile[data-tile="audio"]')!;
    expect(source.querySelector(".desk-tile-open")?.hasAttribute("aria-keyshortcuts")).toBe(false);
    source.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, clientX: 10, clientY: 10 }));
    expect(document.querySelector(".desk-card-menu")).toBeNull();
    render(tilesView({ availability: { state: "off" }, pins: [] }));
    expect(document.querySelectorAll(".desk-tile-pin")).toHaveLength(0);
    expect(deckIds().slice(0, 2)).toEqual(["audio", "screen"]);
    expect(deckIds().slice(-2)).toEqual(["import", "addMore"]);
  });

  it("places pins after the sources and labels each card title, tile, origin", () => {
    render(tilesView());
    const shown = deckIds();
    expect(shown.slice(-5)).toEqual([`tile:${TILE_A}`, `tile:${TILE_B}`, `tile:${TILE_C}`, "import", "addMore"]);
    const open = openButton(TILE_C);
    expect(open.getAttribute("aria-label")).toBe(
      ["Trail log", t("windows.home.tile.a11y.kind"), t("windows.home.tile.origin.record", { handle: "alice.example.com" })].join(", "),
    );
    expect(open.getAttribute("aria-description")).toBe(t("windows.home.tile.a11y.hint"));
    expect(card(TILE_C).querySelector(".desk-pin-origin")?.textContent).toBe(
      t("windows.home.tile.origin.record", { handle: "alice.example.com" }),
    );
    expect(card(TILE_A).querySelector(".desk-pin-chip")?.textContent).toBe("G");
  });

  it("keeps cards quieter while the journal can't be reached", () => {
    render(tilesView({ availability: { state: "unknown" } }));
    expect(card(TILE_B).dataset.offline).toBe("true");
    expect(card(TILE_B).querySelector(".desk-pin-origin")?.textContent).toBe(t("windows.home.tile.offline"));
    expect(openButton(TILE_B).hasAttribute("aria-description")).toBe(false);
  });

  it("fetches a pin's icon once health names the pairing, even when tiles were read first", async () => {
    const iconCid = CID("e");
    const view = tilesView({ availability: { state: "unknown" }, pins: [pin(TILE_A, { icon: { cid: iconCid, contentType: "image/png" } })] });
    const created: string[] = [];
    const createObjectURL = vi.fn(() => {
      created.push(`blob:icon-${created.length}`);
      return created[created.length - 1];
    });
    vi.stubGlobal("URL", Object.assign(URL, { createObjectURL, revokeObjectURL: vi.fn() }));
    invokeMock.mockImplementation(async (cmd: string) => {
      if (cmd === "tiles_view") return view;
      if (cmd === "tile_icon") return btoa("png");
      return undefined;
    });
    app.__test__.receiveHealth(null);
    await app.__test__.refreshTiles();
    expect(invokeMock).not.toHaveBeenCalledWith("tile_icon", expect.anything());
    app.__test__.receiveHealth(deskDump("pair-a"));
    expect(invokeMock).toHaveBeenCalledWith("tile_icon", { cid: iconCid });
    await vi.waitFor(() => expect(createObjectURL).toHaveBeenCalledTimes(1));
    vi.unstubAllGlobals();
  });

  it("opens a tile through the app with its id, package and title", () => {
    render(tilesView());
    openButton(TILE_B).click();
    expect(invokeMock).toHaveBeenCalledWith("open_web_tile", {
      tileId: TILE_B,
      manifestCid: CID("b"),
      title: "Reading list",
    });
  });

  it("moves a card with Alt+arrow, keeps the order across renders and announces it", async () => {
    render(tilesView());
    openButton(TILE_C).focus();
    openButton(TILE_C).dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowLeft", altKey: true, bubbles: true }));
    const moved = deckIds();
    expect(moved.indexOf(`tile:${TILE_C}`)).toBe(moved.indexOf(`tile:${TILE_B}`) - 1);
    expect(document.activeElement).toBe(openButton(TILE_C));
    expect(JSON.parse(localStorage.getItem(orderStorageKey("pair-a")) ?? "[]")).toContain(`tile:${TILE_C}`);
    await new Promise((resolve) => setTimeout(resolve, 80));
    const movable = moved.filter((id) => id !== "import" && id !== "addMore");
    expect(document.getElementById("solstone-live-region")?.textContent).toBe(
      t("windows.home.tile.a11y.moved", {
        position: String(movable.indexOf(`tile:${TILE_C}`) + 1),
        count: String(movable.length),
      }),
    );
    render(tilesView());
    expect(deckIds()).toEqual(moved);
  });

  it("offers move earlier, move later and remove from home in a tile's menu", async () => {
    render(tilesView());
    openButton(TILE_A).dispatchEvent(new KeyboardEvent("keydown", { key: "F10", shiftKey: true, bubbles: true }));
    const items = [...document.querySelectorAll<HTMLButtonElement>(".desk-card-menu [role=menuitem]")];
    expect(items.map((b) => b.textContent)).toEqual([
      t("windows.home.tile.menu.earlier"),
      t("windows.home.tile.menu.later"),
      t("windows.home.tile.menu.unpin"),
    ]);
    expect(document.activeElement).toBe(items[0]);
    invokeMock.mockResolvedValue(undefined);
    items[2].click();
    await Promise.resolve();
    expect(invokeMock).toHaveBeenCalledWith("tile_unpin", { tileId: TILE_A });
    expect(document.querySelector(".desk-card-menu")).toBeNull();
  });

  it("gives a source card only the moves", () => {
    render(tilesView());
    const source = document.querySelector<HTMLElement>('.desk-tile[data-tile="audio"]')!;
    source.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, clientX: 10, clientY: 10 }));
    const items = [...document.querySelectorAll<HTMLButtonElement>(".desk-card-menu [role=menuitem]")];
    expect(items.map((b) => b.textContent)).toEqual([
      t("windows.home.tile.menu.earlier"),
      t("windows.home.tile.menu.later"),
    ]);
    expect(items[0].getAttribute("aria-disabled")).toBe("true");
    document.querySelector(".desk-card-menu")!.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    expect(document.querySelector(".desk-card-menu")).toBeNull();
  });

  it("puts no menu on import or add more", () => {
    render(tilesView());
    document
      .querySelector('.desk-tile[data-tile="addMore"]')!
      .dispatchEvent(new MouseEvent("contextmenu", { bubbles: true }));
    expect(document.querySelector(".desk-card-menu")).toBeNull();
  });
});
