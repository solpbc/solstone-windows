// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
// @vitest-environment jsdom

import "./setup";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { automationContract } from "../src/lib/contract";
import * as app from "../src/main";
import {
  deriveAddMoreModel,
  matchesCatalogQuery,
  type LocalSourceCandidate,
  type SourcesCatalogData,
} from "../src/shell/add-more";
import {
  deckTiles,
  mergeStagedReviewsForImport,
  partitionHomeDeck,
  shouldShowObsidianDiscovery,
  type HomeDeckTileLike,
} from "../src/shell/derive";
import { catalogGlyph } from "../src/shell/glyphs";
import { observingDump, sampleMarkSpec } from "./fixtures";

const ids = automationContract.automation_ids;
const invokeMock = vi.mocked(invoke);
const listenMock = vi.mocked(listen);

const SELF_CID = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const IPHONE_CID = "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const MAC_CID = "sha256:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";

function sampleCatalog(overrides: Partial<SourcesCatalogData> = {}): SourcesCatalogData {
  return {
    version: 1,
    waiting: {
      repairs_count: 1,
      staged_reviews: [
        {
          id: "20261204_120000",
          source: "day_one",
          display_name: "Day One",
          file_name: "DayOne-Journal.zip",
          days: 48,
          thoughts: 142,
          href: "/app/import/20261204_120000",
        },
      ],
      active_uploads_count: 0,
    },
    syncs: [
      {
        slug: "email",
        name: "email",
        description: "Gmail and IMAP mailboxes",
        icon: "mail",
        status: "attention",
        status_label: "reconnect",
        href: "/app/sources/email",
        synonyms: ["gmail", "imap", "mail"],
      },
      {
        slug: "granola",
        name: "Granola",
        description: "meeting notes and transcripts",
        icon: "file-text",
        status: "connected",
        status_label: "connected",
        href: "/app/sources/granola",
        synonyms: ["meetings", "notes"],
      },
      {
        slug: "plaud",
        name: "Plaud",
        description: "voice recordings and transcripts",
        icon: "mic",
        status: "available",
        status_label: "connect",
        href: "/app/sources/plaud",
        synonyms: ["recorder", "voice"],
      },
    ],
    categories: [
      { slug: "popular", label: "popular" },
      { slug: "blogs", label: "blogs" },
    ],
    importers: [
      {
        slug: "day_one",
        name: "Day One",
        description: "journal entries and photos",
        icon: "book-open",
        scope_label: "export zip",
        categories: ["popular", "journals"],
        synonyms: ["diary", "journal"],
        family: [],
        popular: true,
        heavy_desktop: false,
        has_guide: true,
        accept: ".zip",
        href: "/app/import/#guide/day_one",
      },
      {
        slug: "chatgpt",
        name: "ChatGPT",
        description: "conversations export",
        icon: "message-square",
        scope_label: "export zip",
        categories: ["popular", "ai_chats"],
        synonyms: ["openai", "gpt", "ai"],
        family: [],
        popular: true,
        heavy_desktop: false,
        has_guide: true,
        accept: ".zip",
        href: "/app/import/#guide/chatgpt",
      },
      {
        slug: "old_blogs",
        name: "old blogs",
        description: "blog posts and exports",
        icon: "rss",
        scope_label: "blog export",
        categories: ["blogs"],
        synonyms: ["blog", "posts"],
        family: ["WordPress", "Blogger", "Tumblr", "LiveJournal", "Dreamwidth"],
        popular: false,
        heavy_desktop: false,
        has_guide: true,
        accept: ".xml,.zip",
        href: "/app/import/#guide/old_blogs",
      },
    ],
    devices: [
      {
        client_id: SELF_CID,
        label: "This Windows PC",
        platform: "windows",
        kind: "computer",
        last_seen_at: "2026-12-04T12:00:00Z",
        active_sources: ["audio", "browsers"],
      },
      {
        client_id: IPHONE_CID,
        label: "Pocket iPhone",
        platform: "ios",
        kind: "iphone",
        last_seen_at: "2026-12-04T12:00:00Z",
        active_sources: ["location", "watch"],
      },
      {
        client_id: MAC_CID,
        label: "Studio Mac",
        platform: "macos",
        kind: "mac",
        last_seen_at: "2026-12-04T11:55:00Z",
        active_sources: ["terminal"],
      },
    ],
    devices_unavailable: false,
    device_sources: [
      {
        slug: "audio",
        name: "audio",
        description: "microphone and sound",
        icon: "mic",
        platforms: ["ios", "windows", "macos"],
        scope_label: "all apps",
        synonyms: ["microphone"],
        active_on: [SELF_CID],
      },
      {
        slug: "location",
        name: "location",
        description: "places and visits",
        icon: "map-pin",
        platforms: ["ios", "ipados", "android"],
        scope_label: "iphone and android",
        synonyms: ["places", "gps"],
        active_on: [SELF_CID, IPHONE_CID, "sha256:unknown"],
      },
      {
        slug: "watch",
        name: "Apple Watch",
        description: "watch recordings",
        icon: "watch",
        platforms: ["ios", "watchos"],
        scope_label: "iphone",
        synonyms: ["wrist", "watch"],
        active_on: [IPHONE_CID],
      },
      {
        slug: "terminal",
        name: "terminal",
        description: "shell commands",
        icon: "terminal",
        platforms: ["macos", "linux"],
        scope_label: "mac and linux",
        synonyms: ["shell", "cli"],
        active_on: [MAC_CID],
      },
      {
        slug: "safari",
        name: "Safari",
        description: "Safari browsing",
        icon: "globe",
        platforms: ["ios", "ipados"],
        scope_label: "iphone and ipad",
        synonyms: ["web"],
        active_on: [],
      },
    ],
    ...overrides,
  };
}

function makeTiles(states: Partial<Record<string, { word: string; switchOn?: boolean | null }>>): HomeDeckTileLike[] {
  return deckTiles().map((id) => ({
    id,
    word: states[id]?.word ?? (id === "import" || id === "addMore" ? "" : "off"),
    switchOn: states[id]?.switchOn ?? null,
  }));
}

function deskDump(overrides: {
  phase?: "paired" | "not_paired" | "awaiting_confirmation" | "failed";
  binding?: string;
  mic?: boolean;
  screen?: boolean;
  imports_ready_to_review?: number;
} = {}) {
  const base = observingDump();
  const phase = overrides.phase ?? "paired";
  const binding = overrides.binding ?? "pair-a";
  return {
    ...base,
    app_state: overrides.mic || overrides.screen ? "observing" : "idle",
    sources: [
      { kind: "mic", status: overrides.mic ? "active" : "inactive", device: "USB Mic" },
      { kind: "system_audio", status: "inactive", device: null },
      { kind: "screen", status: overrides.screen ? "active" : "inactive", device: null },
      { kind: "desktop_activity", status: "inactive", device: null },
    ],
    sync: {
      ...base.sync,
      pairing: {
        ...base.sync.pairing,
        phase,
        binding: phase === "not_paired" ? "" : binding,
        mark: phase === "not_paired" ? null : sampleMarkSpec("amber", "pine", "#d97706"),
      },
      journal_link: phase === "paired" ? "connected" : null,
      imports_ready_to_review: overrides.imports_ready_to_review ?? 0,
    },
    setup: {
      sequence_enabled: true,
      mic: overrides.mic ?? false,
      system_audio: false,
      screen: overrides.screen ?? false,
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

describe("Intake Scale OX pure derivations", () => {
  it("keeps fresh 0-active Home deck to interactive + import + addMore and hides inactive background feeders", () => {
    const part = partitionHomeDeck(
      makeTiles({
        audio: { word: "off", switchOn: false },
        screen: { word: "off", switchOn: false },
        browsers: { word: "ready to set up", switchOn: null },
        obsidian: { word: "off", switchOn: false },
        screenshots: { word: "ready to set up", switchOn: false },
        folders: { word: "ready to set up", switchOn: null },
      }),
    );
    expect(part.visibleTiles.map((t) => t.id)).toEqual(["audio", "screen", "import", "addMore"]);
    expect(part.quietTiles).toEqual([]);
    expect(part.inactiveBackgroundIds).toEqual(["browsers", "obsidian", "screenshots", "folders"]);
    expect(part.activeCount).toBe(0);
  });

  it("stays flat at <= 4 active sources with <= 2 healthy background feeders", () => {
    const part = partitionHomeDeck(
      makeTiles({
        audio: { word: "on", switchOn: true },
        screen: { word: "on", switchOn: true },
        browsers: { word: "on" },
        obsidian: { word: "on", switchOn: true },
        screenshots: { word: "off", switchOn: false },
        folders: { word: "ready to set up" },
      }),
    );
    expect(part.activeCount).toBe(4);
    expect(part.quietTiles).toEqual([]);
    expect(part.visibleTiles.map((t) => t.id)).toEqual([
      "audio",
      "screen",
      "browsers",
      "obsidian",
      "import",
      "addMore",
    ]);
  });

  it("folds settled healthy background feeders when > 2 healthy background feeders OR >= 5 active sources, and promotes faults out of fold", () => {
    // > 2 healthy background feeders even with interactive off.
    const threeBg = partitionHomeDeck(
      makeTiles({
        browsers: { word: "on" },
        obsidian: { word: "on", switchOn: true },
        screenshots: { word: "paused", switchOn: true },
      }),
    );
    expect(threeBg.visibleTiles.map((t) => t.id)).toEqual(["audio", "screen", "import", "addMore"]);
    expect(threeBg.quietTiles.map((t) => t.id)).toEqual(["browsers", "obsidian", "screenshots"]);

    // 6 active with obsidian in needs attention: obsidian promotes OUT of fold onto visible deck.
    const faultPromoted = partitionHomeDeck(
      makeTiles({
        audio: { word: "on", switchOn: true },
        screen: { word: "on", switchOn: true },
        browsers: { word: "on" },
        obsidian: { word: "needs attention", switchOn: true },
        screenshots: { word: "on", switchOn: true },
        folders: { word: "on" },
      }),
    );
    expect(faultPromoted.activeCount).toBe(6);
    expect(faultPromoted.visibleTiles.map((t) => t.id)).toEqual([
      "audio",
      "screen",
      "obsidian",
      "import",
      "addMore",
    ]);
    expect(faultPromoted.quietTiles.map((t) => t.id)).toEqual(["browsers", "screenshots", "folders"]);

    // 5 active with 1 faulted background + 2 settled background: settled still fold (>= 5 total active).
    const fiveActive = partitionHomeDeck(
      makeTiles({
        audio: { word: "on", switchOn: true },
        screen: { word: "on", switchOn: true },
        browsers: { word: "on" },
        obsidian: { word: "on", switchOn: true },
        folders: { word: "needs attention" },
      }),
    );
    expect(fiveActive.activeCount).toBe(5);
    expect(fiveActive.visibleTiles.map((t) => t.id)).toEqual([
      "audio",
      "screen",
      "folders",
      "import",
      "addMore",
    ]);
    expect(fiveActive.quietTiles.map((t) => t.id)).toEqual(["browsers", "obsidian"]);
  });

  it("gates gentle local Obsidian discovery strictly on off, found, remotesReady, zero remotes, and not dismissed", () => {
    const base = {
      obsidianState: "off",
      obsidianVault: null,
      obsidianArmed: false,
      foundCount: 1,
      remoteCount: 0,
      remotesReady: true,
      dismissed: false,
    };
    expect(shouldShowObsidianDiscovery(base)).toBe(true);
    expect(shouldShowObsidianDiscovery({ ...base, obsidianState: "on" })).toBe(false);
    expect(shouldShowObsidianDiscovery({ ...base, obsidianState: null })).toBe(false);
    expect(shouldShowObsidianDiscovery({ ...base, obsidianArmed: true })).toBe(false);
    expect(shouldShowObsidianDiscovery({ ...base, foundCount: 0 })).toBe(false);
    expect(shouldShowObsidianDiscovery({ ...base, remotesReady: false })).toBe(false);
    expect(shouldShowObsidianDiscovery({ ...base, remoteCount: 1 })).toBe(false);
    expect(shouldShowObsidianDiscovery({ ...base, dismissed: true })).toBe(false);
  });

  it("deduplicates catalog staged reviews against both ready_to_review and review_expired local rows", () => {
    const extra = mergeStagedReviewsForImport(
      [
        { state: "ready_to_review", import_id: "20261204_120000" },
        { state: "review_expired", import_id: "20261204_110000" },
      ],
      [
        { id: "20261204_120000", source: "day_one", display_name: "Day One", file_name: "a.zip", href: "/app/import/20261204_120000" },
        { id: "20261204_110000", source: "chatgpt", display_name: "ChatGPT", file_name: "b.zip", href: "/app/import/20261204_110000" },
        { id: "20261204_130000", source: "old_blogs", display_name: "old blogs", file_name: "c.xml", href: "/app/import/20261204_130000" },
        { id: "../bad", source: "bad", display_name: "bad", file_name: "bad", href: "/app/import/bad" },
      ],
    );
    expect(extra.map((r) => r.id)).toEqual(["20261204_130000"]);
  });

  it("derives universal add more with off-first local sort, synonym/family search, fail-closed self_cid exclusion, and devices_unavailable", () => {
    const locals: LocalSourceCandidate[] = [
      { id: "audio", name: "audio", word: "on", sub: "USB Mic", switchOn: true, switchId: null, onHome: true },
      { id: "screen", name: "screen", word: "off", sub: "", switchOn: false, switchId: null, onHome: true },
      { id: "browsers", name: "browsers", word: "ready to set up", sub: "", switchOn: null, switchId: null, onHome: false },
      { id: "obsidian", name: "Obsidian", word: "off", sub: "", switchOn: false, switchId: null, onHome: false },
      { id: "screenshots", name: "screenshots", word: "on", sub: "Screenshots", switchOn: true, switchId: null, onHome: true },
      { id: "folders", name: "folders", word: "ready to set up", sub: "", switchOn: null, switchId: null, onHome: false },
    ];

    const full = deriveAddMoreModel({
      query: "",
      localSources: locals,
      catalogStatus: "ok",
      catalog: sampleCatalog({ devices_unavailable: true }),
      selfCid: SELF_CID,
      paired: true,
    });
    expect(full.localOff.map((r) => r.id)).toEqual(["screen", "browsers", "obsidian", "folders"]);
    expect(full.localActive.map((r) => r.id)).toEqual(["audio", "screenshots"]);
    // Default view shows popular importers only (Day One, ChatGPT), not old_blogs.
    expect(full.importers.map((i) => i.slug)).toEqual(["day_one", "chatgpt"]);
    // Section 4 excludes Windows sources (`audio`) and excludes SELF_CID + unknown CIDs.
    expect(full.otherDevices.map((d) => d.slug)).toEqual(["location", "watch", "terminal", "safari"]);
    const loc = full.otherDevices.find((d) => d.slug === "location")!;
    expect(loc.otherDeviceNames).toEqual(["Pocket iPhone"]);
    expect(full.devicesUnavailable).toBe(true);

    // Search by format family ("wordpress") surfaces non-popular `old_blogs` with matchedFamily.
    const wp = deriveAddMoreModel({
      query: "wordpress",
      localSources: locals,
      catalogStatus: "ok",
      catalog: sampleCatalog(),
      selfCid: SELF_CID,
      paired: true,
    });
    expect(wp.importers.map((i) => i.slug)).toEqual(["old_blogs"]);
    expect(wp.importers[0].matchedFamily).toBe("WordPress");
    expect(wp.localOff).toEqual([]);
    expect(wp.syncs).toEqual([]);

    // Search by synonym ("diary") surfaces `day_one`.
    const diary = deriveAddMoreModel({
      query: "diary",
      localSources: locals,
      catalogStatus: "ok",
      catalog: sampleCatalog(),
      selfCid: SELF_CID,
      paired: true,
    });
    expect(diary.importers.map((i) => i.slug)).toEqual(["day_one"]);

    // Fail closed when selfCid is null: never attribute active_on devices.
    const noSelf = deriveAddMoreModel({
      query: "",
      localSources: locals,
      catalogStatus: "ok",
      catalog: sampleCatalog(),
      selfCid: null,
      paired: true,
    });
    expect(noSelf.otherDevices.every((d) => d.otherDeviceNames.length === 0)).toBe(true);

    expect(matchesCatalogQuery("gmail inbox", ["email", "Gmail and IMAP", "inbox"])).toBe(true);
    expect(matchesCatalogQuery("gmail garmin", ["email", "Gmail and IMAP"])).toBe(false);
  });

  it("provides distinct inline SVG glyphs for every icon token shipped by solstone-journal", () => {
    const shippedIcons = [
      "activity",
      "archive",
      "book",
      "book-open",
      "calendar",
      "camera",
      "file",
      "file-text",
      "folder",
      "globe",
      "heart-pulse",
      "image",
      "mail",
      "map-pin",
      "message-circle",
      "message-square",
      "mic",
      "monitor",
      "rss",
      "sparkles",
      "terminal",
      "watch",
      "zap",
    ];
    for (const icon of shippedIcons) {
      const svg = catalogGlyph(icon);
      expect(svg.tagName.toLowerCase()).toBe("svg");
      expect(svg.children.length, icon).toBeGreaterThan(0);
    }
    for (const unsafe of ["toString", "constructor", "__proto__", "unknown_token"]) {
      const svg = catalogGlyph(unsafe);
      expect(svg.tagName.toLowerCase()).toBe("svg");
      expect(svg.querySelector("parsererror")).toBeNull();
      expect(svg.children.length).toBeGreaterThan(0);
    }
  });
});

describe("Intake Scale OX WebView2 DOM & interaction", () => {
  beforeEach(() => {
    document.body.innerHTML = `<div id="app" data-automation-id="${ids["settings.window.root"]}"></div>`;
    vi.clearAllMocks();
    app.__test__.reset();
    app.__test__.setRoot(document.querySelector("#app") as HTMLDivElement);
    app.__test__.setLabel("settings");
    Object.defineProperty(window, "innerWidth", { value: 1180, writable: true, configurable: true });
    invokeMock.mockResolvedValue(null);
    listenMock.mockResolvedValue(() => {});
  });

  it("folds steady background feeders at 5+ active sources, expands compact rows, and restores focus on close and Escape", () => {
    const dump = deskDump({ mic: true, screen: true });
    app.__test__.setHealth(dump);
    app.__test__.setBrowser({
      capture: "permitted",
      delivery: "live",
      connected: [{ brand: "chrome", connected_at_ms: 1000 }],
      stores: [],
      custody: { held_bytes: 0, waiting: false, full: false },
    });
    app.__test__.setObsidian({ state: "on", vault: "Personal", waiting: 0, not_on_device: 0, too_large: 0 });
    app.__test__.setScreenshots({
      state: "on",
      folder: "C:\\Shots",
      folder_name: "Screenshots",
      windows_folder: true,
      turned_back_on: false,
      counting: false,
      count_failed: false,
      counts: null,
      backlog: null,
      waiting_for_journal: false,
      waiting: 0,
      cant_come_in: 0,
      unreadable: 0,
      last_checked_ms: null,
    });
    app.__test__.renderSettings(dump);

    // 5 active sources (audio, screen, browsers, obsidian, screenshots) -> 3 steady background fold.
    const visibleIds = [...document.querySelectorAll<HTMLElement>(".desk-tile[data-tile]")].map(
      (el) => el.dataset.tile,
    );
    expect(visibleIds).toEqual(["audio", "screen", "import", "addMore"]);

    const toggle = document.querySelector<HTMLButtonElement>(".desk-quiet-toggle");
    expect(toggle).not.toBeNull();
    expect(toggle?.getAttribute("aria-expanded")).toBe("false");
    expect(document.querySelectorAll("[data-quiet-source]")).toHaveLength(0);

    // Expanding shows compact rows and clicking opens that source pane.
    toggle!.click();
    const quietRows = [...document.querySelectorAll<HTMLButtonElement>("[data-quiet-source]")];
    expect(quietRows.map((el) => el.dataset.quietSource)).toEqual([
      "browsers",
      "obsidian",
      "screenshots",
    ]);
    quietRows[1].click();
    expect(app.__test__.getDesk().pane).toBe("obsidian");

    // Closing via Escape while expanded focuses the expanded quiet row.
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    expect(app.__test__.getDesk().pane).toBe("status");
    expect(document.activeElement).toBe(document.querySelector('[data-quiet-source="obsidian"]'));

    // Reopen obsidian, collapse quiet fold, then close via × -> focuses .desk-quiet-toggle.
    app.__test__.openDeskSource("obsidian");
    app.__test__.setQuietOpen(false);
    app.__test__.rerender();
    document.querySelector<HTMLButtonElement>(".desk-close")?.click();
    expect(document.activeElement).toBe(document.querySelector(".desk-quiet-toggle"));

    // Mixed running + paused background sources surface mixed state (never misstating paused items as running).
    app.__test__.setObsidian({ state: "paused", vault: "Personal", waiting: 0, not_on_device: 0, too_large: 0 });
    app.__test__.renderSettings(dump);
    const mixedToggle = document.querySelector<HTMLButtonElement>(".desk-quiet-toggle");
    expect(mixedToggle?.getAttribute("data-quiet-state")).toBe("mixed");
    expect(mixedToggle?.getAttribute("data-quiet-count")).toBe("3");
    expect(mixedToggle?.getAttribute("data-quiet-paused")).toBe("1");

    // When all folded background sources are paused, quiet fold switches to paused state (never "running quietly").
    const pausedDump = { ...dump, app_state: "paused" as const, pause: { reason: "operator" as const, seconds_remaining: null } };
    app.__test__.setObsidian({ state: "paused", vault: "Personal", waiting: 0, not_on_device: 0, too_large: 0 });
    app.__test__.setScreenshots({
      state: "paused",
      folder: "C:\\Shots",
      folder_name: "Screenshots",
      windows_folder: true,
      turned_back_on: false,
      counting: false,
      count_failed: false,
      counts: null,
      backlog: null,
      waiting_for_journal: false,
      waiting: 0,
      cant_come_in: 0,
      unreadable: 0,
      last_checked_ms: null,
    });
    app.__test__.renderSettings(pausedDump);
    expect(document.querySelector(".desk-quiet-toggle")?.getAttribute("data-quiet-state")).toBe("paused");
  });

  it("promotes a faulted background source out of running quietly onto the visible deck", () => {
    const dump = deskDump({ mic: true, screen: true });
    app.__test__.setHealth(dump);
    app.__test__.setBrowser({
      capture: "permitted",
      delivery: "live",
      connected: [{ brand: "chrome", connected_at_ms: 1000 }],
      stores: [],
      custody: { held_bytes: 0, waiting: false, full: false },
    });
    app.__test__.setObsidian({
      state: "needs_attention",
      vault: "Personal",
      attention: "missing",
      waiting: 0,
      not_on_device: 0,
      too_large: 0,
    });
    app.__test__.setScreenshots({
      state: "on",
      folder: "C:\\Shots",
      folder_name: "Screenshots",
      windows_folder: true,
      turned_back_on: false,
      counting: false,
      count_failed: false,
      counts: null,
      backlog: null,
      waiting_for_journal: false,
      waiting: 0,
      cant_come_in: 0,
      unreadable: 0,
      last_checked_ms: null,
    });
    app.__test__.renderSettings(dump);

    const visibleIds = [...document.querySelectorAll<HTMLElement>(".desk-tile[data-tile]")].map(
      (el) => el.dataset.tile,
    );
    expect(visibleIds).toEqual(["audio", "screen", "obsidian", "import", "addMore"]);
    expect(document.querySelector('[data-tile="obsidian"] .desk-tile-word')?.getAttribute("data-word")).toBe(
      "needs attention",
    );
  });

  it("shows gentle Obsidian discovery on Home, turns on or persists dismissal, and never flashes on paired cold boot with remote Obsidian", async () => {
    const dump = deskDump({ phase: "paired", binding: "pair-a" });
    app.__test__.setHealth(dump);
    app.__test__.setRemotesChecked("pair-a");
    app.__test__.setObsidian(
      { state: "off", vault: null, waiting: 0, not_on_device: 0, too_large: 0 },
      [{ name: "Notes", path: "C:\\Users\\owner\\Notes" }],
    );
    app.__test__.renderSettings(dump);

    const card = document.querySelector<HTMLElement>('[data-discovery-source="obsidian"]');
    expect(card).not.toBeNull();

    // Clicking turn on opens Obsidian setup pane.
    card!.querySelector<HTMLButtonElement>('[data-discovery-action="turnOn"]')?.click();
    expect(app.__test__.getDesk().pane).toBe("obsidian");
    expect(document.querySelector('[data-discovery-source="obsidian"]')).toBeNull();

    // Reset armed state and test local dismissal persistence.
    app.__test__.reset();
    app.__test__.setRoot(document.querySelector("#app") as HTMLDivElement);
    app.__test__.setHealth(dump);
    app.__test__.setRemotesChecked("pair-a");
    app.__test__.setObsidian(
      { state: "off", vault: null, waiting: 0, not_on_device: 0, too_large: 0 },
      [{ name: "Notes", path: "C:\\Users\\owner\\Notes" }],
    );
    app.__test__.renderSettings(dump);
    document.querySelector<HTMLButtonElement>('[data-discovery-action="dismiss"]')?.click();
    expect(document.querySelector('[data-discovery-source="obsidian"]')).toBeNull();
    app.__test__.renderSettings(dump);
    expect(document.querySelector('[data-discovery-source="obsidian"]')).toBeNull();

    // Cold-boot regression: paired PC with cached remote Obsidian must NEVER flash discovery on initial paint.
    vi.resetModules();
    const core = await import("@tauri-apps/api/core");
    const event = await import("@tauri-apps/api/event");
    const win = await import("@tauri-apps/api/window");
    const freshInvoke = vi.mocked(core.invoke);
    vi.mocked(event.listen).mockResolvedValue(() => {});
    vi.mocked(win.getCurrentWindow).mockReturnValue({ label: "settings" } as ReturnType<typeof win.getCurrentWindow>);
    const rootEl = document.querySelector("#app") as HTMLDivElement;
    rootEl.replaceChildren();
    let sawDiscoveryDuringBoot = false;
    const obs = new MutationObserver(() => {
      if (rootEl.querySelector('[data-discovery-source="obsidian"]')) sawDiscoveryDuringBoot = true;
    });
    obs.observe(rootEl, { childList: true, subtree: true });
    const setIntervalSpy = vi
      .spyOn(globalThis, "setInterval")
      .mockImplementation(() => 0 as unknown as ReturnType<typeof setInterval>);
    try {
      freshInvoke.mockImplementation(async (cmd: string) => {
        if (cmd === "get_health") return deskDump({ phase: "paired", binding: "pair-a" });
        if (cmd === "obsidian_status") return { v: 1, status: { state: "off", vault: null, waiting: 0, not_on_device: 0, too_large: 0 } };
        if (cmd === "obsidian_found_vaults") return [{ name: "Notes", path: "C:\\Notes" }];
        if (cmd === "known_sources") {
          return {
            binding: "pair-a",
            devices: [
              {
                cid: MAC_CID,
                display_label: "Studio Mac",
                device_type: "desktop",
                platform: "macos",
                device_last_seen_at: null,
                sources: [{ source: "obsidian", origin: "declared", detail: "Notes", state: "on", declared_at: null, last_synced_at: null }],
              },
            ],
          };
        }
        if (cmd === "list_running_apps" || cmd === "list_mic_devices") return [];
        return null;
      });
      const freshApp = await import("../src/main");
      freshApp.start();
      await vi.waitFor(() => {
        expect(rootEl.querySelector(".desk-shell")).not.toBeNull();
      });
      expect(sawDiscoveryDuringBoot).toBe(false);
      expect(rootEl.querySelector('[data-discovery-source="obsidian"]')).toBeNull();
    } finally {
      obs.disconnect();
      setIntervalSpy.mockRestore();
    }
  });

  it("merges live catalog staged reviews into import tile and pane without double-counting, preserving local review button identity", () => {
    const dump = deskDump({ phase: "paired", binding: "pair-a", imports_ready_to_review: 1 });
    app.__test__.setHealth(dump);
    app.__test__.setSourcesCatalog({
      status: "ok",
      binding: "pair-a",
      self_cid: SELF_CID,
      catalog: sampleCatalog(),
    });
    // When latestImport is null and sync already reports 1, pill does not double-count to 2.
    expect(app.__test__.deskJournalInput(dump).importsReadyToReview).toBe(1);

    // Even when local import rows are empty, catalog staged review makes review card visible + updates tile.
    app.__test__.setImport({
      recent: "",
      recent_receipts: [],
      hold_reason: null,
      rows: [],
      intake: null,
      interrupted: false,
      waiting: 0,
      ready_to_review: 0,
      needs_owner: false,
      available: true,
    });
    app.__test__.openDeskSource("import");
    expect(document.querySelector('[data-tile="import"] .desk-tile-word')?.getAttribute("data-word")).toBe(
      "ready to review",
    );
    const jumpBtn = document.querySelector<HTMLButtonElement>('[data-staged-review-jump="20261204_120000"]');
    expect(jumpBtn).not.toBeNull();
    jumpBtn!.click();
    expect(invokeMock).toHaveBeenCalledWith("open_journal_path", {
      path: "/app/import/20261204_120000",
    });

    // Local ready_to_review row keeps exact button DOM identity across catalog refresh, and matching review_expired does not duplicate.
    app.__test__.setImport({
      recent: "",
      recent_receipts: [],
      hold_reason: null,
      rows: [
        {
          id: "local-1",
          name: "local.zip",
          state: "ready_to_review",
          reason: null,
          retryable: false,
          may_have_reached: false,
          missing_copy: false,
          import_id: "20261204_100000",
        },
        {
          id: "local-exp",
          name: "expired.zip",
          state: "review_expired",
          reason: null,
          retryable: true,
          may_have_reached: false,
          missing_copy: false,
          import_id: "20261204_120000",
        },
      ],
      intake: null,
      interrupted: false,
      waiting: 0,
      ready_to_review: 1,
      needs_owner: true,
      available: true,
    });
    app.__test__.renderSettings(dump);
    const localReviewBtnBefore = document.querySelector<HTMLButtonElement>(
      '[data-automation-id="settings.import.row.local-1.review"]',
    );
    expect(localReviewBtnBefore).not.toBeNull();
    // Staged review 20261204_120000 was deduplicated against local review_expired!
    expect(document.querySelector('[data-staged-review-jump="20261204_120000"]')).toBeNull();

    // Update catalog with a second distinct staged review; local button node stays identical.
    app.__test__.setSourcesCatalog({
      status: "ok",
      binding: "pair-a",
      self_cid: SELF_CID,
      catalog: sampleCatalog({
        waiting: {
          repairs_count: 0,
          active_uploads_count: 0,
          staged_reviews: [
            {
              id: "20261204_140000",
              source: "chatgpt",
              display_name: "ChatGPT",
              file_name: "chatgpt.zip",
              days: null,
              thoughts: null,
              href: "/app/import/20261204_140000",
            },
          ],
        },
      }),
    });
    app.__test__.renderSettings(dump);
    const localReviewBtnAfter = document.querySelector<HTMLButtonElement>(
      '[data-automation-id="settings.import.row.local-1.review"]',
    );
    expect(localReviewBtnAfter).toBe(localReviewBtnBefore);
    expect(document.querySelector('[data-staged-review-jump="20261204_140000"]')).not.toBeNull();
  });

  it("renders universal add more across 4 sections, patches live while search input is focused, handles open errors, and supports all fallbacks", async () => {
    const dump = deskDump({ phase: "paired", binding: "pair-a" });
    let resolveCatalog!: (v: unknown) => void;
    invokeMock.mockImplementation((cmd: string) => {
      if (cmd === "sources_catalog") {
        return new Promise((resolve) => {
          resolveCatalog = resolve;
        });
      }
      if (cmd === "open_journal_path") {
        return Promise.reject(new Error("open_failed"));
      }
      return Promise.resolve(null);
    });

    app.__test__.setHealth(dump);
    app.__test__.renderSettings(dump);
    app.__test__.openDeskSource("addMore");

    // Focus search input and type "wordpress" BEFORE catalog resolves.
    const search = document.querySelector<HTMLInputElement>(".desk-add-search")!;
    expect(search).not.toBeNull();
    search.focus();
    search.value = "wordpress";
    search.dispatchEvent(new Event("input", { bubbles: true }));
    expect(document.activeElement).toBe(search);

    // Resolve catalog while search input STILL has focus -> must patch live without blur or focus loss!
    // Also verify concurrent non-forced refreshSourcesCatalog calls coalesce into one invoke (no livelock).
    const catalogCallCountBefore = invokeMock.mock.calls.filter(([c]) => c === "sources_catalog").length;
    expect(catalogCallCountBefore).toBe(1);
    void app.__test__.refreshSourcesCatalog(false);
    expect(invokeMock.mock.calls.filter(([c]) => c === "sources_catalog").length).toBe(1);

    const catalogWithNoGuide = sampleCatalog({
      devices_unavailable: true,
      importers: [
        ...sampleCatalog().importers,
        {
          slug: "raw_markdown",
          name: "markdown notes",
          description: "plain markdown files",
          icon: "file-text",
          scope_label: "folder",
          categories: ["popular"],
          synonyms: ["md"],
          family: [],
          popular: true,
          heavy_desktop: false,
          has_guide: false,
          accept: ".md",
          href: "/app/import/#guide/raw_markdown",
        },
      ],
    });
    resolveCatalog({
      status: "ok",
      binding: "pair-a",
      self_cid: SELF_CID,
      catalog: catalogWithNoGuide,
    });
    await vi.waitFor(() => {
      expect(document.querySelector('[data-add-importer="old_blogs"]')).not.toBeNull();
    });
    expect(document.activeElement).toBe(search);

    // Clicking importer row invokes open_journal_path with #guide/old_blogs and surfaces inline error on rejection.
    document.querySelector<HTMLButtonElement>('[data-add-importer="old_blogs"]')?.click();
    expect(invokeMock).toHaveBeenCalledWith("open_journal_path", {
      path: "/app/import/#guide/old_blogs",
    });
    await vi.waitFor(() => {
      const errEl = document.querySelector<HTMLElement>(".desk-add-error");
      expect(errEl?.hidden).toBe(false);
    });

    // Clear search -> inspect all 4 sections including read-only Section 4 and devices_unavailable notice.
    document.querySelector<HTMLButtonElement>(".desk-add-search-clear")?.click();
    expect(document.querySelector('[data-add-sync="email"]')).not.toBeNull();
    expect(document.querySelector('[data-add-choose-files="true"]')).not.toBeNull();
    expect(document.querySelector('[data-add-browse-all="true"]')).not.toBeNull();
    // Importer with has_guide: true shows guide badge; has_guide: false omits it.
    expect(document.querySelector('[data-add-importer="day_one"] .desk-add-badge')).not.toBeNull();
    expect(document.querySelector('[data-add-importer="raw_markdown"] .desk-add-badge')).toBeNull();
    const sec4 = document.querySelector<HTMLElement>('[data-add-section="otherDevices"]')!;
    expect(sec4).not.toBeNull();
    expect(sec4.querySelector('[data-devices-unavailable="true"]')).not.toBeNull();
    // Zero checkboxes or fake toggle buttons in Section 4.
    expect(sec4.querySelectorAll("input, button")).toHaveLength(0);
    // Never lists this PC ("This Windows PC") in Section 4.
    expect(sec4.textContent).not.toContain("This Windows PC");
    expect(sec4.textContent).toContain("Pocket iPhone");

    // Clicking Section 2 sync and browse-all invokes validated 1-hop routes.
    invokeMock.mockResolvedValue(null);
    document.querySelector<HTMLButtonElement>('[data-add-sync="granola"]')?.click();
    expect(invokeMock).toHaveBeenCalledWith("open_journal_path", {
      path: "/app/sources/granola",
    });
    document.querySelector<HTMLButtonElement>('[data-add-browse-all="true"]')?.click();
    expect(invokeMock).toHaveBeenCalledWith("open_journal_path", {
      path: "/app/sources/#add",
    });

    // Fallback states: refused vs unsupported vs offline.
    app.__test__.setSourcesCatalog({ status: "refused", binding: "pair-a", self_cid: SELF_CID });
    app.__test__.renderSettings(dump);
    expect(document.querySelector('[data-fallback="refused"]')).not.toBeNull();
    expect(document.querySelector('[data-add-local="browsers"]')).not.toBeNull();
    expect(document.querySelector('[data-add-choose-files="true"]')).not.toBeNull();

    app.__test__.setSourcesCatalog({ status: "unsupported", binding: "pair-a", self_cid: SELF_CID });
    app.__test__.renderSettings(dump);
    expect(document.querySelector('[data-fallback="unsupported"]')).not.toBeNull();
    invokeMock.mockClear();
    document.querySelector<HTMLButtonElement>('[data-add-browse-all="true"]')?.click();
    expect(invokeMock).toHaveBeenCalledWith("open_journal_path", {
      path: "/app/import/",
    });

    app.__test__.setSourcesCatalog({ status: "offline", binding: "pair-a", self_cid: SELF_CID });
    app.__test__.renderSettings(dump);
    expect(document.querySelector('[data-fallback="offline"]')).not.toBeNull();
    expect(document.querySelector('[data-add-local="obsidian"]')).not.toBeNull();
  });

  it("rebuilds Home structure to restore bottom .desk-journal pill when pairing completes while addMore is open", () => {
    const unpaired = deskDump({ phase: "not_paired" });
    app.__test__.setHealth(unpaired);
    app.__test__.renderSettings(unpaired);
    app.__test__.openDeskSource("addMore");
    expect(document.querySelector(".desk-journal")).toBeNull();
    expect(document.querySelector('[data-add-local="screenshots"] [data-needs-journal="true"]')).not.toBeNull();

    const paired = deskDump({ phase: "paired", binding: "pair-a" });
    app.__test__.setHealth(paired);
    app.__test__.renderSettings(paired);
    expect(document.querySelector(".desk-journal")).not.toBeNull();
    expect(document.querySelector('[data-add-local="screenshots"] [data-needs-journal="true"]')).toBeNull();
  });
});
