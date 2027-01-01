// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
// @vitest-environment jsdom

import "./setup";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { t } from "../src/i18n";
import { WINDOWS_GUIDE_SCENES } from "../src/glow-guide-anims";
import * as app from "../src/main";
import { observingDump, sampleMarkSpec } from "./fixtures";

// Messages a test words itself, to show that text comes from the catalog.
const worded = vi.hoisted(() => new Map<string, string>());
vi.mock("../src/i18n", async (original) => {
  const real = await original<typeof import("../src/i18n")>();
  return { ...real, t: ((id, args) => worded.get(id) ?? real.t(id, args)) as typeof real.t };
});

const invokeMock = vi.mocked(invoke);

function pairedDeskDump() {
  const base = observingDump();
  return {
    ...base,
    app_state: "idle",
    sync: {
      ...base.sync,
      pairing: {
        ...base.sync.pairing,
        phase: "paired" as const,
        binding: "journal-binding-1",
        mark: sampleMarkSpec("amber", "pine", "#d97706"),
      },
      journal_link: "connected" as const,
    },
    setup: {
      sequence_enabled: true,
      mic: false,
      system_audio: false,
      screen: false,
      start_at_login: false,
      wizard: "done" as const,
      notice_dismissed: true,
      desktop_activity: false,
    },
  };
}

function sampleGlowView(overrides: Partial<{
  ready: boolean;
  network: boolean;
  registration: "registered" | "combo_taken" | "failed" | "inactive";
  shortcutEnabled: boolean;
}> = {}) {
  const enabled = overrides.shortcutEnabled ?? false;
  return {
    binding: "journal-binding-1",
    ready: overrides.ready ?? true,
    network: overrides.network ?? true,
    waiting: 0,
    settings: {
      scene: "stars" as const,
      sensitivity: 3,
      mic: null,
      shortcut: {
        enabled,
        ctrl: enabled,
        alt: enabled,
        shift: false,
        win: false,
        vk: enabled ? 0x47 : 0,
      },
    },
    shortcut: {
      config: {
        enabled,
        ctrl: enabled,
        alt: enabled,
        shift: false,
        win: false,
        vk: enabled ? 0x47 : 0,
      },
      registration: overrides.registration ?? "inactive",
    },
    failure: null,
  };
}

function mountGlowSettings(overrides: Parameters<typeof sampleGlowView>[0] = {}, denied = false) {
  const dump = pairedDeskDump();
  app.__test__.setHealth(dump);
  app.__test__.setGlow(sampleGlowView(overrides), {
    devices: [{ id: "mic-1", name: "USB Microphone" }],
    denied,
  });
  app.__test__.setDeskRow("glow");
  app.__test__.rerender();
}

interface MockMql {
  query: string;
  matches: boolean;
  listeners: Set<EventListenerOrEventListenerObject>;
  mql: MediaQueryList;
  setMatches(next: boolean): void;
}

function createMockMql(query: string, initial: boolean): MockMql {
  const listeners = new Set<EventListenerOrEventListenerObject>();
  const state: MockMql = {
    query,
    matches: initial,
    listeners,
    mql: {
      get matches() {
        return state.matches;
      },
      media: query,
      onchange: null,
      addEventListener(_type: string, listener: EventListenerOrEventListenerObject) {
        listeners.add(listener);
      },
      removeEventListener(_type: string, listener: EventListenerOrEventListenerObject) {
        listeners.delete(listener);
      },
      addListener() {},
      removeListener() {},
      dispatchEvent() {
        return false;
      },
    } as unknown as MediaQueryList,
    setMatches(next: boolean) {
      state.matches = next;
      const ev = { matches: next, media: query } as MediaQueryListEvent;
      for (const listener of [...listeners]) {
        if (typeof listener === "function") listener(ev);
        else listener.handleEvent(ev);
      }
    },
  };
  return state;
}

function createRafHarness() {
  let nextId = 1;
  const scheduled = new Map<number, FrameRequestCallback>();
  const canceled: number[] = [];
  const origRaf = globalThis.requestAnimationFrame;
  const origCaf = globalThis.cancelAnimationFrame;
  globalThis.requestAnimationFrame = (cb: FrameRequestCallback): number => {
    const id = nextId++;
    scheduled.set(id, cb);
    return id;
  };
  globalThis.cancelAnimationFrame = (id: number): void => {
    canceled.push(id);
    scheduled.delete(id);
  };
  return {
    scheduled,
    canceled,
    stepAll(ts: number) {
      const entries = [...scheduled.entries()];
      scheduled.clear();
      for (const [, cb] of entries) cb(ts);
    },
    restore() {
      globalThis.requestAnimationFrame = origRaf;
      globalThis.cancelAnimationFrame = origCaf;
    },
  };
}

function dispatchPointerEnter(target: Element, pointerType: string): void {
  const ev = new Event("pointerenter", { bubbles: false });
  Object.defineProperty(ev, "pointerType", { value: pointerType });
  target.dispatchEvent(ev);
}

describe("Glow settings behavior", () => {
  const origMatchMedia = window.matchMedia;
  let reducedMql: MockMql;
  let darkMql: MockMql;
  let raf: ReturnType<typeof createRafHarness>;

  beforeEach(() => {
    document.body.innerHTML = '<div id="app"></div>';
    invokeMock.mockReset();
    invokeMock.mockResolvedValue(null);
    Object.defineProperty(document, "hidden", { value: false, configurable: true });
    reducedMql = createMockMql("(prefers-reduced-motion: reduce)", false);
    darkMql = createMockMql("(prefers-color-scheme: dark)", false);
    window.matchMedia = ((query: string) => {
      if (query === "(prefers-reduced-motion: reduce)") return reducedMql.mql;
      if (query === "(prefers-color-scheme: dark)") return darkMql.mql;
      return createMockMql(query, false).mql;
    }) as typeof window.matchMedia;
    raf = createRafHarness();
    app.__test__.reset();
    app.__test__.setRoot(document.querySelector("#app") as HTMLDivElement);
    app.__test__.setLabel("settings");
    Object.defineProperty(window, "innerWidth", { value: 1180, writable: true, configurable: true });
  });

  afterEach(() => {
    app.__test__.reset();
    raf.restore();
    window.matchMedia = origMatchMedia;
  });

  it("says a glow opens in typing mode when Windows refuses the microphone", () => {
    mountGlowSettings({}, true);
    document.querySelector<HTMLButtonElement>("#glow-guide-button")!.click();
    const lead = document.querySelector("dialog.glow-guide-dialog .glow-guide-body")?.textContent;
    expect(lead).toBe(t("windows.glow.guide.desktop.body.micdenied"));
    expect(lead).not.toBe(t("windows.glow.guide.desktop.body"));
  });

  it("enables guide replay even when Glow is not ready and opens a read-only visual grid with zero glow_open IPC", () => {
    mountGlowSettings({ ready: false, network: true });
    raf.scheduled.clear();
    raf.canceled.length = 0;
    const reducedSetBefore = new Set(reducedMql.listeners);
    const darkSetBefore = new Set(darkMql.listeners);

    const guideBtn = document.querySelector<HTMLButtonElement>("#glow-guide-button");
    expect(guideBtn).not.toBeNull();
    expect(guideBtn!.disabled).toBe(false);

    guideBtn!.click();
    const dialog = document.querySelector<HTMLDialogElement>("dialog.glow-guide-dialog");
    expect(dialog).not.toBeNull();
    expect(dialog!.hasAttribute("open")).toBe(true);

    // Every tile button renders its scene in order, SVG stage, and catalog-wired text.
    const tiles = [...dialog!.querySelectorAll<HTMLButtonElement>(".glow-guide-tile")];
    expect(tiles).toHaveLength(WINDOWS_GUIDE_SCENES.length);
    expect(tiles.map((tile) => tile.dataset.scene)).toEqual([...WINDOWS_GUIDE_SCENES]);
    const expectedTileKeys = [
      ["windows.glow.guide.tile.open.title", "windows.glow.guide.tile.open.caption.windows"],
      ["windows.glow.guide.tile.type.title", "windows.glow.guide.tile.type.caption.desktop"],
      ["windows.glow.guide.tile.voice.title", "windows.glow.guide.tile.voice.caption.winlinux"],
      ["windows.glow.guide.tile.finish.title", "windows.glow.guide.tile.finish.caption.winlinux"],
    ] as const;
    tiles.forEach((tile, i) => {
      const [titleKey, captionKey] = expectedTileKeys[i];
      expect(t(titleKey).trim().length).toBeGreaterThan(0);
      expect(t(captionKey).trim().length).toBeGreaterThan(0);
      expect(tile.querySelector(".glow-guide-tile-title")?.textContent).toBe(t(titleKey));
      expect(tile.querySelector(".glow-guide-tile-caption")?.textContent).toBe(t(captionKey));
      const svg = tile.querySelector("svg.glow-anim-svg");
      expect(svg).not.toBeNull();
      expect(svg!.getAttribute("aria-hidden")).toBe("true");
      expect(tile.getAttribute("data-active")).toBe(i === 0 ? "true" : "false");
      expect(tile.getAttribute("aria-pressed")).toBe(i === 0 ? "true" : "false");
    });

    // Header, lead, two stacked footer notes, and CTA match catalog keys.
    expect(dialog!.querySelector("#glow-guide-title")?.textContent).toBe(t("windows.glow.guide.desktop.title"));
    expect(dialog!.querySelector(".glow-guide-body")?.textContent).toBe(t("windows.glow.guide.desktop.body"));
    const footerNotes = [...dialog!.querySelectorAll<HTMLParagraphElement>(".glow-guide-footer-notes p")];
    expect(footerNotes).toHaveLength(2);
    expect(footerNotes[0].textContent).toBe(t("windows.glow.guide.footer.shortcuts.desktop"));
    expect(footerNotes[1].textContent).toBe(t("windows.glow.guide.footer.desktop"));
    expect(dialog!.querySelector(".glow-guide-cta")?.textContent).toBe(t("windows.glow.guide.desktop.cta"));

    const glowOpenCalls = invokeMock.mock.calls.filter(([cmd]) => cmd === "glow_open");
    expect(glowOpenCalls).toHaveLength(0);

    // Dismissing cancels rAF, removes listeners, removes dialog, and returns focus.
    const addedReduced = [...reducedMql.listeners].filter((l) => !reducedSetBefore.has(l));
    const addedDark = [...darkMql.listeners].filter((l) => !darkSetBefore.has(l));
    expect(addedReduced).toHaveLength(1);
    expect(addedDark).toHaveLength(1);
    expect(raf.scheduled.size).toBe(1);
    const [pendingId, staleCb] = [...raf.scheduled.entries()][0];
    dialog!.querySelector<HTMLButtonElement>(".glow-guide-cta")!.click();
    expect(document.querySelector("dialog.glow-guide-dialog")).toBeNull();
    expect(raf.canceled).toContain(pendingId);
    expect(raf.scheduled.size).toBe(0);
    staleCb(100);
    expect(raf.scheduled.size).toBe(0);
    expect(reducedMql.listeners.has(addedReduced[0])).toBe(false);
    expect(darkMql.listeners.has(addedDark[0])).toBe(false);
    expect(document.activeElement).toBe(guideBtn);
  });

  it("handles replay tile hover, touch negative twin, click unpause, pause toggle, and visibility lifecycle", () => {
    mountGlowSettings({ ready: true });
    raf.scheduled.clear();
    raf.canceled.length = 0;
    const reducedSetBefore = new Set(reducedMql.listeners);
    const darkSetBefore = new Set(darkMql.listeners);
    const addVis = vi.spyOn(document, "addEventListener");
    const remVis = vi.spyOn(document, "removeEventListener");
    document.querySelector<HTMLButtonElement>("#glow-guide-button")!.click();
    const addedReduced = [...reducedMql.listeners].filter((l) => !reducedSetBefore.has(l));
    const addedDark = [...darkMql.listeners].filter((l) => !darkSetBefore.has(l));
    expect(addedReduced).toHaveLength(1);
    expect(addedDark).toHaveLength(1);
    const dialog = document.querySelector<HTMLDialogElement>("dialog.glow-guide-dialog")!;
    const tiles = [...dialog.querySelectorAll<HTMLButtonElement>(".glow-guide-tile")];
    const pauseBtn = dialog.querySelector<HTMLButtonElement>(".glow-guide-pause")!;

    expect(pauseBtn.hidden).toBe(false);
    expect(pauseBtn.getAttribute("aria-label")).toBe(t("windows.glow.guide.motion.pause.a11y"));
    expect(pauseBtn.getAttribute("aria-pressed")).toBe("false");
    expect(raf.scheduled.size).toBe(1);

    // Pause stops the rAF loop and flips accessible label.
    pauseBtn.click();
    expect(pauseBtn.getAttribute("aria-label")).toBe(t("windows.glow.guide.motion.play.a11y"));
    expect(pauseBtn.getAttribute("aria-pressed")).toBe("true");
    expect(raf.scheduled.size).toBe(0);

    // Touch pointerenter leaves active tile unchanged (negative twin).
    dispatchPointerEnter(tiles[2], "touch");
    expect(tiles[0].getAttribute("data-active")).toBe("true");
    expect(tiles[2].getAttribute("data-active")).toBe("false");

    // Mouse pointerenter switches active tile without unpausing.
    dispatchPointerEnter(tiles[2], "mouse");
    expect(tiles[0].getAttribute("data-active")).toBe("false");
    expect(tiles[2].getAttribute("data-active")).toBe("true");
    expect(tiles[2].getAttribute("aria-pressed")).toBe("true");
    expect(pauseBtn.getAttribute("aria-pressed")).toBe("true");
    expect(raf.scheduled.size).toBe(0);

    // Clicking a tile selects it and unpauses the loop.
    tiles[3].click();
    expect(tiles[3].getAttribute("data-active")).toBe("true");
    expect(pauseBtn.getAttribute("aria-pressed")).toBe("false");
    expect(pauseBtn.getAttribute("aria-label")).toBe(t("windows.glow.guide.motion.pause.a11y"));
    expect(raf.scheduled.size).toBe(1);

    // Hiding the document stops rAF; showing resumes it.
    Object.defineProperty(document, "hidden", { value: true, configurable: true });
    document.dispatchEvent(new Event("visibilitychange"));
    expect(raf.scheduled.size).toBe(0);

    Object.defineProperty(document, "hidden", { value: false, configurable: true });
    document.dispatchEvent(new Event("visibilitychange"));
    expect(raf.scheduled.size).toBe(1);
    raf.stepAll(16);
    raf.stepAll(48);
    expect(raf.scheduled.size).toBe(1);

    // Reset tears down rAF and media listeners even without firing dialog close.
    const [, staleCb] = [...raf.scheduled.entries()][0];
    app.__test__.reset();
    expect(raf.scheduled.size).toBe(0);
    expect(reducedMql.listeners.has(addedReduced[0])).toBe(false);
    expect(darkMql.listeners.has(addedDark[0])).toBe(false);
    const addedVis = addVis.mock.calls
      .filter(([ev]) => ev === "visibilitychange")
      .map(([, listener]) => listener);
    const removedVis = remVis.mock.calls
      .filter(([ev]) => ev === "visibilitychange")
      .map(([, listener]) => listener);
    expect(addedVis).toHaveLength(1);
    expect(removedVis).toContain(addedVis[0]);
    addVis.mockRestore();
    remVis.mockRestore();
    staleCb(200);
    expect(raf.scheduled.size).toBe(0);
  });

  it("hides pause toggle, keeps all tiles static, and schedules zero rAF under reduced motion", () => {
    reducedMql.setMatches(true);
    mountGlowSettings({ ready: true });
    raf.scheduled.clear();
    raf.canceled.length = 0;
    document.querySelector<HTMLButtonElement>("#glow-guide-button")!.click();
    const dialog = document.querySelector<HTMLDialogElement>("dialog.glow-guide-dialog")!;
    const tiles = [...dialog.querySelectorAll<HTMLButtonElement>(".glow-guide-tile")];
    const pauseBtn = dialog.querySelector<HTMLButtonElement>(".glow-guide-pause")!;

    expect(pauseBtn.hidden).toBe(true);
    expect(raf.scheduled.size).toBe(0);
    for (const tile of tiles) {
      expect(tile.getAttribute("data-active")).toBe("false");
      expect(tile.getAttribute("aria-pressed")).toBe("false");
    }

    tiles[1].click();
    expect(raf.scheduled.size).toBe(0);
    expect(tiles[1].getAttribute("data-active")).toBe("false");

    // Rebuilds SVG nodes when color-scheme flips while open.
    const firstSvgBefore = tiles[0].querySelector("svg.glow-anim-svg");
    darkMql.setMatches(true);
    const firstSvgAfter = tiles[0].querySelector("svg.glow-anim-svg");
    expect(firstSvgAfter).not.toBeNull();
    expect(firstSvgAfter).not.toBe(firstSvgBefore);
  });

  it("restores focus to live #glow-guide-button when a background rerender detaches the original trigger", () => {
    mountGlowSettings({ ready: true });

    const originalTrigger = document.querySelector<HTMLButtonElement>("#glow-guide-button")!;
    originalTrigger.click();
    const dialog = document.querySelector<HTMLDialogElement>("dialog.glow-guide-dialog")!;
    expect(dialog).not.toBeNull();

    // Simulate a background health / glow://changed rerender replacing #app.
    app.__test__.rerender();
    expect(originalTrigger.isConnected).toBe(false);
    const liveTrigger = document.querySelector<HTMLButtonElement>("#glow-guide-button")!;
    expect(liveTrigger).not.toBe(originalTrigger);

    // Dismiss via Escape.
    dialog.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    expect(document.querySelector("dialog.glow-guide-dialog")).toBeNull();
    expect(document.activeElement).toBe(liveTrigger);
  });

  it("never sends a guide key when invoking glow_open from retry or Ctrl+G", () => {
    mountGlowSettings({ ready: false, network: true });
    const retryBtn = document.querySelector<HTMLButtonElement>(".glow-band button");
    expect(retryBtn).not.toBeNull();
    retryBtn!.click();

    const retryCalls = invokeMock.mock.calls.filter(([cmd]) => cmd === "glow_open");
    expect(retryCalls).toHaveLength(1);
    expect(retryCalls[0][1]).toEqual({ retry: true });
    expect("guide" in (retryCalls[0][1] as Record<string, unknown>)).toBe(false);

    invokeMock.mockClear();
    mountGlowSettings({ ready: true });
    document.dispatchEvent(
      new KeyboardEvent("keydown", { key: "g", code: "KeyG", ctrlKey: true, bubbles: true }),
    );
    const keyCalls = invokeMock.mock.calls.filter(([cmd]) => cmd === "glow_open");
    expect(keyCalls).toHaveLength(1);
    expect(keyCalls[0][1]).toEqual({ retry: false });
    expect("guide" in (keyCalls[0][1] as Record<string, unknown>)).toBe(false);
  });

  it("names the shortcut's keys the way the owner's language does", () => {
    const shown = () => {
      const view = sampleGlowView({ ready: true, shortcutEnabled: true, registration: "registered" });
      Object.assign(view.settings.shortcut, { ctrl: true, alt: true, shift: true, win: true, vk: 0x20 });
      app.__test__.setHealth(pairedDeskDump());
      app.__test__.setGlow(view, { devices: [{ id: "mic-1", name: "USB Microphone" }], denied: false });
      app.__test__.setDeskRow("glow");
      app.__test__.rerender();
      return document.querySelector("#glow-shortcut .glow-shortcut-combo")!.textContent;
    };
    expect(shown()).toBe("Ctrl + Alt + Shift + Win + Space");

    worded.set("windows.ui.key.ctrl", "Strg");
    worded.set("windows.ui.key.shift", "Umschalt");
    worded.set("windows.ui.key.space", "Leertaste");
    try {
      expect(shown()).toBe("Strg + Alt + Umschalt + Win + Leertaste");
    } finally {
      worded.clear();
    }
  });

  it("restores styled idle shortcut children on Escape and blur, and saves on valid combo", () => {
    mountGlowSettings({ ready: true, shortcutEnabled: true, registration: "registered" });
    const shortcutBtn = document.querySelector<HTMLButtonElement>("#glow-shortcut")!;
    expect(shortcutBtn.dataset.capturing).toBe("false");
    expect(shortcutBtn.querySelector(".glow-shortcut-combo")).not.toBeNull();

    // Enter capture, cancel with Escape.
    shortcutBtn.focus();
    shortcutBtn.click();
    expect(shortcutBtn.dataset.capturing).toBe("true");
    expect(shortcutBtn.querySelector(".glow-shortcut-prompt")).not.toBeNull();

    shortcutBtn.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    expect(shortcutBtn.dataset.capturing).toBe("false");
    expect(shortcutBtn.querySelector(".glow-shortcut-combo")).not.toBeNull();

    // Enter capture, cancel via blur.
    shortcutBtn.click();
    expect(shortcutBtn.dataset.capturing).toBe("true");
    shortcutBtn.dispatchEvent(new FocusEvent("blur"));
    expect(shortcutBtn.dataset.capturing).toBe("false");
    expect(shortcutBtn.querySelector(".glow-shortcut-combo")).not.toBeNull();

    // Enter capture, press Ctrl+Shift+K -> saves via glow_settings.
    shortcutBtn.click();
    shortcutBtn.dispatchEvent(
      new KeyboardEvent("keydown", {
        key: "K",
        code: "KeyK",
        ctrlKey: true,
        shiftKey: true,
        bubbles: true,
      }),
    );
    expect(shortcutBtn.dataset.capturing).toBe("false");
    const saveCalls = invokeMock.mock.calls.filter(([cmd]) => cmd === "glow_settings");
    expect(saveCalls).toHaveLength(1);
    const saved = (saveCalls[0][1] as { settings: { shortcut: Record<string, unknown> } }).settings.shortcut;
    expect(saved).toEqual({
      enabled: true,
      ctrl: true,
      alt: false,
      shift: true,
      win: false,
      vk: 0x4b,
    });

    // Clearing the shortcut zeroes all modifier flags and renders the unset placeholder.
    invokeMock.mockClear();
    const clearBtn = document.querySelector<HTMLButtonElement>(".glow-options .glow-inline-action button");
    expect(clearBtn).not.toBeNull();
    clearBtn!.click();
    const clearCalls = invokeMock.mock.calls.filter(([cmd]) => cmd === "glow_settings");
    expect(clearCalls).toHaveLength(1);
    expect((clearCalls[0][1] as { settings: { shortcut: Record<string, unknown> } }).settings.shortcut).toEqual({
      enabled: false,
      ctrl: false,
      alt: false,
      shift: false,
      win: false,
      vk: 0,
    });

    // Even if stale modifier flags remain on a vk=0 config, idle renders placeholder (never dangling modifiers).
    const clearedView = sampleGlowView({ ready: true, shortcutEnabled: false, registration: "inactive" });
    clearedView.settings.shortcut = { enabled: false, ctrl: true, alt: false, shift: true, win: false, vk: 0 };
    app.__test__.setGlow(clearedView);
    app.__test__.rerender();
    const afterClear = document.querySelector<HTMLButtonElement>("#glow-shortcut")!;
    expect(afterClear.querySelector(".glow-shortcut-placeholder")).not.toBeNull();
    expect(afterClear.querySelector(".glow-shortcut-combo")).toBeNull();
  });
});
