// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

// The settings window opens with `?route=` from every native entry point: first-run
// auto-open, the tray, `--open-view settings` and a source destination. These tests run
// the real start() path with that query, so the route is read the way the app reads it.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { automationContract } from "../src/lib/contract";
import { flushAnimationFrames } from "./setup";
import { notPairedDump, observingDump } from "./fixtures";

const ids = automationContract.automation_ids;
const byId = (id: string): HTMLElement | null =>
  document.querySelector(`[data-automation-id="${id}"]`);

type Wizard = "mic" | "done";

function withSetup<T extends object>(dump: T, wizard: Wizard) {
  return {
    ...dump,
    setup: {
      sequence_enabled: true,
      mic: false,
      system_audio: false,
      screen: false,
      start_at_login: false,
      wizard,
      notice_dismissed: true,
      desktop_activity: false,
      desktop_activity_allowed: true,
      desktop_activity_through_pause: false,
      desktop_activity_window_titles: true,
      desktop_activity_page_addresses: true,
    },
  };
}

const firstRun = () => withSetup(notPairedDump(), "mic");
const finished = () => withSetup(observingDump(), "done");

type Listener = (event: { payload: unknown }) => void;

async function openWindow(
  route: string | null,
  health: () => object,
  hello: { availability: string; enabled: boolean } = { availability: "available", enabled: false },
  onSetHello?: (enabled: boolean) => Promise<boolean>,
  door: {
    state: string;
    alerts_on: boolean;
    os?: string;
    pending_device?: Array<{
      event_id: string;
      kind: string;
      at: string;
      recovered_at?: string | null;
      read: boolean;
    }>;
    device_older_journal?: boolean;
  } | null = null,
  unavailableImport = false,
  navigation?: { at: string; to: string },
) {
  window.history.replaceState({}, "", route ? `/?route=${route}` : "/");
  const core = await import("@tauri-apps/api/core");
  const event = await import("@tauri-apps/api/event");
  const win = await import("@tauri-apps/api/window");
  const invoke = vi.mocked(core.invoke);
  const listen = vi.mocked(event.listen);
  invoke.mockReset();
  listen.mockReset();
  const listeners = new Map<string, Listener>();
  listen.mockImplementation(async (name: string, handler: unknown) => {
    listeners.set(name, handler as Listener);
    return () => {};
  });
  vi.mocked(win.getCurrentWindow).mockReturnValue({ label: "settings" } as ReturnType<typeof win.getCurrentWindow>);
  let currentHello = { ...hello };
  let started = false;
  invoke.mockImplementation((cmd, args) => {
    if (cmd === navigation?.at) {
      const to = navigation.to;
      navigation = undefined;
      listeners.get("settings://navigate")!({ payload: to });
    }
    switch (cmd) {
      case "settings_navigation_ready":
        return Promise.resolve(navigation?.at === "pending" ? navigation.to : null);
      case "dashboard_hello_status":
        return Promise.resolve(currentHello);
      case "dashboard_hello_set": {
        const next = Boolean((args as { enabled?: boolean } | undefined)?.enabled);
        if (onSetHello) return onSetHello(next);
        currentHello = { ...currentHello, enabled: next };
        return Promise.resolve(true);
      }
      case "notices_door":
        return Promise.resolve(door);
      case "set_wizard_step":
        if (!unavailableImport) return Promise.resolve(null);
        started = true;
        return Promise.resolve({ saved: true });
      case "import_status":
        return Promise.resolve(unavailableImport ? { available: false, rows: [], recent: "reopen fixture" } : null);
      case "get_health":
        return Promise.resolve(started ? withSetup(notPairedDump(), "done") : health());
      case "list_running_apps":
      case "list_mic_devices":
        return Promise.resolve([]);
      default:
        return Promise.resolve(null);
    }
  });
  const app = await import("../src/main");
  app.start();
  await vi.runAllTimersAsync();
  await Promise.resolve();
  flushAnimationFrames();
  return { app, listeners, invoke };
}

describe("where the settings window opens", () => {
  beforeEach(() => {
    localStorage.clear();
    vi.resetModules();
    vi.useFakeTimers({ toFake: ["setInterval", "setTimeout", "clearInterval", "clearTimeout", "Date"] });
    vi.spyOn(globalThis, "setInterval").mockImplementation(() => 0 as unknown as ReturnType<typeof setInterval>);
    document.body.replaceChildren();
    const rootEl = document.createElement("div");
    rootEl.id = "app";
    document.body.append(rootEl);
  });

  afterEach(() => {
    window.history.replaceState({}, "", "/");
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  it.each([true, false])("opens the Windows Hello setting with a new or existing window (new=%s)", async (fresh) => {
    const { listeners } = await openWindow(fresh ? "dashboard-lock" : null, finished);
    if (!fresh) {
      listeners.get("settings://navigate")?.({payload:"dashboard-lock"});
      await vi.runAllTimersAsync();
      flushAnimationFrames();
    }
    expect(document.querySelector("#dashboard-lock [role=switch]")?.getAttribute("aria-checked")).toBe("false");
  });

  it("keeps the scrolled journal page across refreshes, but starts a new destination at the top", async () => {
    const { listeners } = await openWindow(null, finished);
    const deck = () => document.querySelector<HTMLElement>(".desk-deck")!;
    document.querySelector<HTMLButtonElement>('[data-shelf-row="journal"]')!.click();
    const previous = deck();
    previous.scrollTop = 277.6;
    listeners.get("health://changed")!({ payload: finished() });
    flushAnimationFrames();
    expect(deck()).not.toBe(previous);
    expect(deck().scrollTop).toBe(277.6);

    listeners.get("settings://navigate")!({ payload: "updates" });
    expect(deck().scrollTop).toBe(0);
    deck().scrollTop = 100;
    document.querySelector<HTMLButtonElement>('[data-shelf-row="journal"]')!.click();
    expect(deck().scrollTop).toBe(0);
  });

  it("does not carry Home's scroll position to a different detail or paired journal", async () => {
    const first = finished();
    const { listeners } = await openWindow(null, () => ({
      ...first, sync: { ...first.sync, pairing: { ...first.sync.pairing, binding: "first-journal" } },
    }));
    const deck = () => document.querySelector<HTMLElement>(".desk-deck")!;
    deck().scrollTop = 120;
    listeners.get("settings://navigate")!({ payload: "audio" });
    expect(deck().scrollTop).toBe(0);
    const next = finished();
    Object.assign(next.sync.pairing, { binding: "another-journal" });
    deck().scrollTop = 120;
    listeners.get("health://changed")!({ payload: next });
    flushAnimationFrames();
    expect(deck().scrollTop).toBe(0);
  });

  it("shows guidance on Windows 11 without Hello hardware and hides the card on Windows 10 when off", async () => {
    await openWindow("dashboard-lock", finished, { availability: "unavailable", enabled: false });
    const card = document.querySelector("#dashboard-lock");
    expect(card).not.toBeNull();
    expect(card?.querySelector("button")).toBeNull();

    vi.resetModules();
    document.body.innerHTML = '<div id="app"></div>';
    await openWindow("dashboard-lock", finished, { availability: "unsupported", enabled: false });
    expect(document.querySelector("#dashboard-lock")).toBeNull();
  });

  it("offers a turn-off action when dashboard lock is paused, disables while pending, and reports failure", async () => {
    let resolveSet: ((ok: boolean) => void) | null = null;
    const { invoke } = await openWindow(
      "dashboard-lock",
      finished,
      { availability: "setup", enabled: true },
      () => new Promise<boolean>((resolve) => { resolveSet = resolve; }),
    );
    const card = document.querySelector("#dashboard-lock");
    expect(card).not.toBeNull();
    // Paused in "setup" shows both open-options and turn-off buttons.
    const buttons = card?.querySelectorAll("button") ?? [];
    expect(buttons.length).toBe(2);
    const turnOff = card?.querySelector<HTMLButtonElement>('[data-action="dashboard-lock-turnoff"]');
    expect(turnOff).not.toBeNull();
    turnOff!.click();
    await Promise.resolve();
    flushAnimationFrames();
    const pendingBtn = document.querySelector<HTMLButtonElement>('[data-action="dashboard-lock-turnoff"]');
    expect(pendingBtn?.disabled).toBe(true);
    expect(invoke).toHaveBeenCalledWith("dashboard_hello_set", { enabled: false });

    resolveSet!(false);
    await vi.runAllTimersAsync();
    await Promise.resolve();
    flushAnimationFrames();
    // Failure surfaces retry caption alongside the paused notice.
    const captions = document.querySelectorAll("#dashboard-lock > div");
    expect(captions.length).toBeGreaterThanOrEqual(2);
  });

  it("shows paused turn-off without open-options when Hello is unavailable and switch is on", async () => {
    await openWindow("dashboard-lock", finished, { availability: "unavailable", enabled: true });
    const buttons = document.querySelectorAll("#dashboard-lock button");
    expect(buttons.length).toBe(1);
    expect(buttons[0].getAttribute("data-action")).toBe("dashboard-lock-turnoff");
  });

  it.each([null, "sources", "audio", "screen", "browsers", "obsidian", "folders", "updates"])(
    "shows setup to a first-time owner when opened with route %s",
    async (route) => {
      await openWindow(route, firstRun);
      expect(byId(ids["settings.setup.step"])).not.toBeNull();
      expect(document.querySelector(".desk-shell")).toBeNull();
    },
  );

  it("keeps setup on screen when the tray or --open-view asks an open window for the deck", async () => {
    const { listeners } = await openWindow("sources", firstRun);
    const navigate = listeners.get("settings://navigate");
    expect(navigate).toBeDefined();
    navigate!({ payload: "sources" });
    navigate!({ payload: "audio" });
    flushAnimationFrames();
    expect(byId(ids["settings.setup.step"])).not.toBeNull();
  });

  it.each([true, false])("reaches Import recovery from a fresh desktop (cold=%s)", async (cold) => {
    const { app, listeners, invoke } = await openWindow(cold ? "import" : null, firstRun, undefined, undefined, null, true);
    if (!cold) listeners.get("settings://navigate")!({ payload: "import" });
    await vi.runAllTimersAsync();
    flushAnimationFrames();
    expect(invoke.mock.calls.filter(([cmd]) => cmd === "set_wizard_step")).toHaveLength(1);
    expect(app.__test__.getDesk().pane).toBe("import");
    expect(document.body.textContent).toContain("reopen fixture");
  });

  it.each(["start", "import"])("saves the local desktop once for %s without enabling anything", async (choice) => {
    const { app, invoke, listeners } = await openWindow(null, firstRun);
    expect(byId("settings.setup.mic")).toBeNull();
    expect(document.querySelector(".setup-frame-calm")).not.toBeNull();
    expect(document.querySelector(".setup-sheet")).toBeNull();
    expect(document.querySelector(".setup-band-label")).toBeNull();
    expect(document.querySelectorAll(".welcome-captions span")).toHaveLength(2);
    expect(document.querySelector(".welcome-art .story-dot")).not.toBeNull();
    const start = document.querySelector<HTMLButtonElement>('[data-choice="start"]')!;
    const original = invoke.getMockImplementation()!;
    invoke.mockImplementation(async (cmd, args) => {
      if (cmd === "get_health") return withSetup(notPairedDump(), "done");
      if (cmd === "set_wizard_step") return { saved: true };
      return original(cmd, args);
    });
    if (choice === "import") listeners.get("settings://navigate")!({ payload: "import" });
    else {
      start.click();
      start.click();
    }
    await vi.runAllTimersAsync();
    flushAnimationFrames();
    expect(invoke.mock.calls.filter(([cmd]) => cmd === "set_wizard_step")).toEqual([["set_wizard_step", { step: "done" }]]);
    expect(invoke.mock.calls.some(([cmd]) =>
      ["set_audio_tile", "set_source_enabled", "set_start_at_login", "pair", "answer_pairing"].includes(cmd))).toBe(false);
    expect(document.querySelector(".desk-shell")).not.toBeNull();
    expect(app.__test__.getDesk()).toEqual({
      row: "home", pane: choice === "import" ? "import" : "status",
    });
    if (choice === "start") {
      const tileIds = [...document.querySelectorAll<HTMLElement>(".desk-tile[data-tile]")].map((el) => el.dataset.tile);
      expect(tileIds).toEqual(["audio", "screen", "import", "addMore"]);
      expect(document.querySelector('[data-tile="screenshots"]')).toBeNull();
      expect(document.querySelector(".desk-tile input:disabled")).toBeNull();
      expect(document.querySelector('[data-tile="audio"] .desk-tile-sub')?.textContent).toBe("microphone and computer sound");
      expect(document.querySelector('[data-tile="screen"] .desk-tile-sub')?.textContent).toBe("screen and app activity");
      expect(document.querySelector("#settings-nav")?.textContent).not.toMatch(/glow/i);
      expect(document.querySelector(".desk-journal")).toBeNull();
      expect(document.querySelector('[data-unpaired-doors="true"]')).not.toBeNull();
    }
  });

  it("opens dedicated Connect from Welcome without dismissing Welcome, supports < back, full pairing lifecycle, and errors without falling into renderWizard", async () => {
    const { invoke, listeners } = await openWindow(null, firstRun);
    const original = invoke.getMockImplementation()!;
    let currentDump: ReturnType<typeof firstRun> = firstRun();
    let failPair = false;
    let failSetupPage = false;
    let failWizardStep = false;
    invoke.mockImplementation(async (cmd, args) => {
      if (cmd === "get_health") return currentDump;
      if (cmd === "open_journal_setup") {
        if (failSetupPage) throw new Error("unavailable");
        return null;
      }
      if (cmd === "pair") {
        if (failPair) throw new Error("network");
        return null;
      }
      if (cmd === "set_wizard_step") {
        if (failWizardStep) return { saved: false };
        currentDump = withSetup(currentDump, "done");
        return { saved: true };
      }
      return original(cmd, args);
    });

    // Click "i already have a journal" on Welcome -> dedicated Connect opens without calling set_wizard_step("done").
    document.querySelector<HTMLButtonElement>('[data-choice="connect"]')!.click();
    await vi.runAllTimersAsync();
    flushAnimationFrames();

    expect(invoke.mock.calls.filter(([cmd]) => cmd === "set_wizard_step")).toHaveLength(0);
    expect(localStorage.getItem("solstone.setup.resume")).toBeNull();
    expect(document.querySelector('[data-step="connect"]')).not.toBeNull();
    expect(document.querySelector(".setup-frame-calm.connect-frame")).not.toBeNull();
    expect(document.querySelector(".setup-band-label")).toBeNull();
    expect(document.querySelector("#dashboard-lock")).toBeNull();
    expect(byId(ids["settings.pairing.input"])).not.toBeNull();
    expect(byId(ids["settings.pairing.submit"])?.textContent).toBe("connect");
    const guide = document.querySelector<HTMLDetailsElement>(".pair-guide")!;
    guide.querySelector("summary")!.click();
    expect(guide.open).toBe(true);
    expect(document.querySelector(".pair-guide button")).toBeNull();

    // < back returns smoothly to Welcome.
    byId(ids["settings.setup.back"])!.click();
    flushAnimationFrames();
    expect(document.querySelector('[data-step="welcome"]')).not.toBeNull();

    // Re-enter Connect, surface inline open_journal_setup and pair errors.
    document.querySelector<HTMLButtonElement>('[data-choice="connect"]')!.click();
    flushAnimationFrames();
    failSetupPage = true;
    document.querySelector<HTMLButtonElement>('[data-choice="create"]')!.click();
    await vi.runAllTimersAsync();
    expect(document.querySelector('.connect-alt-actions [role="alert"]')).not.toBeNull();

    failPair = true;
    const input = byId(ids["settings.pairing.input"]) as HTMLInputElement;
    input.value = "https://go.solstone.app/p#abc";
    input.dispatchEvent(new Event("input"));
    byId(ids["settings.pairing.submit"])!.click();
    await vi.runAllTimersAsync();
    expect(document.querySelector('.connect-field [role="alert"]')).not.toBeNull();

    // Full pairing lifecycle across pairing -> awaiting_confirmation -> failed -> paired NEVER drops into renderWizard!
    const mark = {
      icon1: { name: "piano", svg: '<path d="M4 6h16"/>', color: { name: "blue", hex: "#3b82f6" }, rot: 0 },
      icon2: { name: "key", svg: '<circle cx="12" cy="12" r="5"/>', color: { name: "amber", hex: "#d97706" }, rot: 45 },
      words: ["amber", "pine"] as [string, string],
    };
    currentDump = {
      ...currentDump,
      sync: { ...currentDump.sync, pairing: { ...currentDump.sync.pairing, phase: "pairing" as const } },
    };
    listeners.get("health://changed")!({ payload: currentDump });
    flushAnimationFrames();
    expect(document.querySelector('[data-step="connect"]')).not.toBeNull();
    expect(byId("settings.setup.mic")).toBeNull();
    expect(localStorage.getItem("solstone.setup.resume")).toBeNull();

    currentDump = {
      ...currentDump,
      sync: {
        ...currentDump.sync,
        pairing: { ...currentDump.sync.pairing, phase: "awaiting_confirmation" as const, binding: "b1", mark },
      },
    };
    listeners.get("health://changed")!({ payload: currentDump });
    flushAnimationFrames();
    expect(document.querySelector('[data-step="connect"]')).not.toBeNull();
    expect(byId(ids["settings.pairing.confirmYes"])).not.toBeNull();
    expect(byId("settings.setup.mic")).toBeNull();
    expect(localStorage.getItem("solstone.setup.resume")).toBeNull();

    currentDump = {
      ...currentDump,
      sync: { ...currentDump.sync, pairing: { ...currentDump.sync.pairing, phase: "failed" as const, detail: "io" } },
    };
    listeners.get("health://changed")!({ payload: currentDump });
    flushAnimationFrames();
    expect(document.querySelector('[data-step="connect"]')).not.toBeNull();
    expect(byId(ids["settings.pairing.state"])?.textContent).toContain("same wi-fi");
    expect(byId("settings.setup.mic")).toBeNull();

    // Pairing completes while set_wizard_step fails once -> surfaces inline save error without looping or falling into renderWizard.
    failWizardStep = true;
    currentDump = {
      ...currentDump,
      sync: {
        ...currentDump.sync,
        pairing: { ...currentDump.sync.pairing, phase: "paired" as const, binding: "b1", mark, detail: null },
      },
    };
    listeners.get("health://changed")!({ payload: currentDump });
    await vi.runAllTimersAsync();
    flushAnimationFrames();
    expect(invoke.mock.calls.filter(([cmd]) => cmd === "set_wizard_step")).toHaveLength(1);
    expect(document.querySelector('[data-step="connect"]')).not.toBeNull();
    expect(document.querySelector('.connect-card [role="alert"]')).not.toBeNull();
    expect(localStorage.getItem("solstone.setup.resume")).toBeNull();

    // Retry save succeeds -> lands cleanly on paired Home with bottom journal mark pill visible!
    failWizardStep = false;
    document.querySelector<HTMLButtonElement>(".connect-card .connect-submit")!.click();
    await vi.runAllTimersAsync();
    flushAnimationFrames();
    expect(invoke.mock.calls.filter(([cmd]) => cmd === "set_wizard_step")).toHaveLength(2);
    expect(document.querySelector(".desk-shell")).not.toBeNull();
    expect(document.querySelector(".desk-journal")).not.toBeNull();
  });

  it("surfaces set_wizard_step retry UI on keyed_connected and resets auto-finalize after disconnect-and-re-pair", async () => {
    const { invoke, listeners } = await openWindow(null, firstRun);
    const original = invoke.getMockImplementation()!;
    let currentDump: ReturnType<typeof firstRun> = firstRun();
    let failWizardStep = true;
    invoke.mockImplementation(async (cmd, args) => {
      if (cmd === "get_health") return currentDump;
      if (cmd === "set_wizard_step") {
        if (failWizardStep) return { saved: false };
        currentDump = withSetup(currentDump, "done");
        return { saved: true };
      }
      return original(cmd, args);
    });

    document.querySelector<HTMLButtonElement>('[data-choice="connect"]')!.click();
    flushAnimationFrames();

    const mark = {
      icon1: { name: "piano", svg: '<path d="M4 6h16"/>', color: { name: "blue", hex: "#3b82f6" }, rot: 0 },
      icon2: { name: "key", svg: '<circle cx="12" cy="12" r="5"/>', color: { name: "amber", hex: "#d97706" }, rot: 45 },
      words: ["amber", "pine"] as [string, string],
    };
    // Pairing completes via keyed_connected while set_wizard_step fails -> alert + retry button MUST render.
    currentDump = {
      ...currentDump,
      sync: {
        ...currentDump.sync,
        pairing: { ...currentDump.sync.pairing, phase: "paired" as const, binding: "b1", mark, detail: "keyed_connected" },
      },
    };
    listeners.get("health://changed")!({ payload: currentDump });
    await vi.runAllTimersAsync();
    flushAnimationFrames();
    expect(invoke.mock.calls.filter(([cmd]) => cmd === "set_wizard_step")).toHaveLength(1);
    expect(document.querySelector('.connect-card [role="alert"]')).not.toBeNull();
    expect(document.querySelector<HTMLButtonElement>(".connect-card .connect-submit")).not.toBeNull();

    // Disconnect inside Connect -> phase returns to not_paired, resetting auto-finalize guard.
    currentDump = {
      ...currentDump,
      sync: {
        ...currentDump.sync,
        pairing: { ...currentDump.sync.pairing, phase: "not_paired" as const, binding: null, mark: null, detail: null },
      },
    };
    listeners.get("health://changed")!({ payload: currentDump });
    await vi.runAllTimersAsync();
    flushAnimationFrames();

    // Re-pair via keyed_connected with set_wizard_step succeeding -> auto-finalizes cleanly without stalling.
    failWizardStep = false;
    currentDump = {
      ...currentDump,
      sync: {
        ...currentDump.sync,
        pairing: { ...currentDump.sync.pairing, phase: "paired" as const, binding: "b2", mark, detail: "keyed_connected" },
      },
    };
    listeners.get("health://changed")!({ payload: currentDump });
    await vi.runAllTimersAsync();
    flushAnimationFrames();
    expect(invoke.mock.calls.filter(([cmd]) => cmd === "set_wizard_step")).toHaveLength(2);
    expect(document.querySelector(".desk-shell")).not.toBeNull();
  });

  it("yields Welcome-origin Connect cleanly when a setup handoff arrives", async () => {
    const { listeners } = await openWindow(null, firstRun);
    document.querySelector<HTMLButtonElement>('[data-choice="connect"]')!.click();
    flushAnimationFrames();
    expect(document.querySelector('[data-step="connect"]')).not.toBeNull();

    const withHandoff = {
      ...firstRun(),
      setup: { ...firstRun().setup, handoff_id: "active-handoff", handoff_revision: 1 },
    };
    listeners.get("health://changed")!({ payload: withHandoff });
    flushAnimationFrames();
    expect(document.querySelector('[data-step="connect"]')).toBeNull();
    expect(byId("settings.setup.mic")).not.toBeNull();
  });

  it("ignores desktop keyboard shortcuts while Home-origin Dedicated Connect is open", async () => {
    const { app } = await openWindow(null, () => withSetup(notPairedDump(), "done"));
    app.__test__.openDeskSource("audio");
    flushAnimationFrames();
    expect(app.__test__.getDesk()).toEqual({ row: "home", pane: "audio" });

    // Open Home-origin Dedicated Connect via your journal shelf -> connect.
    const journalNav = Array.from(document.querySelectorAll<HTMLButtonElement>(".settings-nav-item")).find(
      (btn) => btn.textContent === "your journal",
    )!;
    journalNav.click();
    flushAnimationFrames();
    document.querySelector<HTMLButtonElement>('[data-choice="connect"]')!.click();
    flushAnimationFrames();
    expect(document.querySelector('[data-step="connect"]')).not.toBeNull();

    // Move focus off the paste input and press Escape and Ctrl+, -> neither should mutate hidden desk state.
    byId(ids["settings.setup.back"])!.focus();
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    document.dispatchEvent(new KeyboardEvent("keydown", { key: ",", ctrlKey: true, bubbles: true }));
    flushAnimationFrames();
    expect(document.querySelector('[data-step="connect"]')).not.toBeNull();
    expect(app.__test__.getDesk()).toEqual({ row: "journal", pane: "audio" });

    // < back returns to the exact preserved desk state (not thisPc).
    byId(ids["settings.setup.back"])!.click();
    flushAnimationFrames();
    expect(document.querySelector(".desk-shell")).not.toBeNull();
    expect(app.__test__.getDesk()).toEqual({ row: "journal", pane: "audio" });
  });

  it("clears Home-origin Connect when a setup handoff arrives and stays on Home after the handoff clears", async () => {
    const baseDone = () => withSetup(notPairedDump(), "done");
    const { listeners } = await openWindow(null, baseDone);
    // Open Home-origin Dedicated Connect from the unpaired Home two-door pane.
    document.querySelector<HTMLButtonElement>('[data-unpaired-doors="true"] [data-choice="connect"]')!.click();
    flushAnimationFrames();
    expect(document.querySelector('[data-step="connect"]')).not.toBeNull();

    // A deferred handoff arrives -> yields immediately out of Dedicated Connect to the desktop shell.
    const withHandoff = {
      ...baseDone(),
      setup: { ...baseDone().setup, handoff_id: "h-home", handoff_revision: 1 },
    };
    listeners.get("health://changed")!({ payload: withHandoff });
    flushAnimationFrames();
    expect(document.querySelector('[data-step="connect"]')).toBeNull();
    expect(document.querySelector(".desk-shell")).not.toBeNull();

    // Once the handoff is cleared/dismissed, stay on Home rather than snapping back into Dedicated Connect.
    listeners.get("health://changed")!({ payload: baseDone() });
    flushAnimationFrames();
    expect(document.querySelector('[data-step="connect"]')).toBeNull();
    expect(document.querySelector(".desk-shell")).not.toBeNull();
    expect(document.querySelector('[data-unpaired-doors="true"]')).not.toBeNull();
  });

  it("surfaces storage_unavailable inline on the unpaired your journal shelf and clears it on leaving", async () => {
    const { app, invoke } = await openWindow(null, () => withSetup(notPairedDump(), "done"));
    const original = invoke.getMockImplementation()!;
    const found = {
      instance_id: "local-inst",
      mark: {
        icon1: { name: "piano", svg: '<path d="M4 6h16"/>', color: { name: "blue", hex: "#3b82f6" }, rot: 0 },
        icon2: { name: "key", svg: '<circle cx="12" cy="12" r="5"/>', color: { name: "amber", hex: "#d97706" }, rot: 45 },
        words: ["amber", "pine"] as [string, string],
      },
    };
    invoke.mockImplementation(async (cmd, args) => {
      if (cmd === "find_local_journal") return found;
      if (cmd === "connect_found_journal") throw "storage_unavailable";
      return original(cmd, args);
    });

    const journalNav = Array.from(document.querySelectorAll<HTMLButtonElement>(".settings-nav-item")).find(
      (btn) => btn.textContent === "your journal",
    )!;
    journalNav.click();
    flushAnimationFrames();
    app.__test__.lookForFoundJournal();
    await vi.runAllTimersAsync();
    flushAnimationFrames();

    const connectFound = byId(ids["settings.pairing.foundConnect"]) as HTMLButtonElement | null;
    expect(connectFound).not.toBeNull();
    connectFound!.click();
    await vi.runAllTimersAsync();
    flushAnimationFrames();
    expect(document.querySelector('.desk-doors [role="alert"]')?.textContent).toContain(
      "couldn't read or save pairing details on this PC.",
    );

    // Leaving your journal clears the transient error.
    const homeNav = Array.from(document.querySelectorAll<HTMLButtonElement>(".settings-nav-item")).find(
      (btn) => btn.textContent === "home",
    )!;
    homeNav.click();
    flushAnimationFrames();
    journalNav.click();
    flushAnimationFrames();
    expect(document.querySelector('.desk-doors [role="alert"]')).toBeNull();
  });

  it("lets Welcome-origin Connect enter Home via let's start remembering and hides dashboard-lock on unpaired journal shelf", async () => {
    const { invoke } = await openWindow(null, firstRun);
    const original = invoke.getMockImplementation()!;
    let done = false;
    invoke.mockImplementation(async (cmd, args) => {
      if (cmd === "set_wizard_step") {
        done = true;
        return { saved: true };
      }
      if (cmd === "get_health") return withSetup(notPairedDump(), done ? "done" : "mic");
      return original(cmd, args);
    });

    document.querySelector<HTMLButtonElement>('[data-choice="connect"]')!.click();
    flushAnimationFrames();
    expect(document.querySelector('[data-step="connect"]')).not.toBeNull();
    document.querySelector<HTMLButtonElement>('[data-choice="start"]')!.click();
    await vi.runAllTimersAsync();
    flushAnimationFrames();
    expect(document.querySelector(".desk-shell")).not.toBeNull();

    // Open your journal shelf while unpaired -> clean two-door page, zero Windows Hello dashboard lock or "pair this PC" line.
    const journalNav = Array.from(document.querySelectorAll<HTMLButtonElement>(".settings-nav-item")).find(
      (btn) => btn.textContent === "your journal",
    )!;
    journalNav.click();
    flushAnimationFrames();
    expect(document.querySelector("#dashboard-lock")).toBeNull();
    expect(document.body.textContent).not.toContain("pair this PC to your journal to open it");
    expect(document.querySelector('[data-unpaired-doors="true"]')).not.toBeNull();

    // Clicking connect from your journal opens dedicated Connect, and < back returns to your journal shelf!
    document.querySelector<HTMLButtonElement>('[data-choice="connect"]')!.click();
    flushAnimationFrames();
    expect(document.querySelector('[data-step="connect"]')).not.toBeNull();
    byId(ids["settings.setup.back"])!.click();
    flushAnimationFrames();
    expect(document.querySelector(".desk-shell")).not.toBeNull();
    expect(document.querySelector('[data-unpaired-doors="true"]')).not.toBeNull();
  });

  it("keeps compact phone Home to a single footer without bottom journal pill and cleans unpaired never-enabled folders", async () => {
    const width = window.innerWidth;
    try {
      Object.defineProperty(window, "innerWidth", { value: 420, configurable: true, writable: true });
      await openWindow(null, () => withSetup(notPairedDump(), "done"));
      const choices = document.querySelectorAll<HTMLElement>(".desk-deck [data-choice]");
      expect(Array.from(choices, (node) => node.dataset.choice)).toEqual(["create", "connect"]);
      expect(choices[1].textContent).toBe("i already have a journal");
      expect(document.querySelector(".desk-journal")).toBeNull();
      // Clicking "i already have a journal" opens dedicated Connect cleanly.
      (choices[1] as HTMLButtonElement).click();
      flushAnimationFrames();
      expect(document.querySelector('[data-step="connect"]')).not.toBeNull();
      byId(ids["settings.setup.back"])!.click();
      flushAnimationFrames();

      // Open + add more -> folders shows quiet "needs a journal" -> clicking opens clean unpaired folders pane.
      document.querySelector<HTMLButtonElement>('[data-tile="addMore"] .desk-tile-open')!.click();
      flushAnimationFrames();
      for (const id of ["browsers", "screenshots", "folders"]) {
        expect(document.querySelector(`[data-add-local="${id}"] [data-needs-journal="true"]`)).not.toBeNull();
      }
      expect(document.querySelector('[data-add-local="obsidian"] [data-needs-journal="true"]')).toBeNull();
      document.querySelector<HTMLButtonElement>('[data-add-local="folders"] [data-needs-journal="true"]')!.click();
      flushAnimationFrames();
      expect(document.querySelector(".desk-verdict")).toBeNull();
      expect(byId(ids["settings.sources.folders.add"])).toBeNull();
      expect(document.querySelector('.desk-pane [data-choice="create"]')).not.toBeNull();
    } finally {
      Object.defineProperty(window, "innerWidth", { value: width, configurable: true, writable: true });
    }
  });

  it("shows the link brought to a fresh window and leaves pairing to the owner", async () => {
    const { app, invoke } = await openWindow(null, firstRun);
    const original = invoke.getMockImplementation()!;
    const link = "https://go.solstone.app/p#waiting";
    let done = false;
    invoke.mockImplementation(async (cmd, args) => {
      if (cmd === "pairing_prefill") return link;
      if (cmd === "set_wizard_step") {
        done = true;
        return { saved: true };
      }
      if (done && cmd === "get_health") return withSetup(notPairedDump(), "done");
      return original(cmd, args);
    });
    app.__test__.refreshPairingPrefillOnFocus();
    await vi.runAllTimersAsync();
    flushAnimationFrames();
    expect((byId(ids["settings.pairing.input"]) as HTMLInputElement)?.value).toBe(link);
    expect(invoke.mock.calls.some(([cmd]) => cmd === "pair" || cmd === "answer_pairing")).toBe(false);
  });

  it("keeps creation and connection on the narrow deck in that order", async () => {
    const width = window.innerWidth;
    try {
      Object.defineProperty(window, "innerWidth", { value: 360, configurable: true, writable: true });
      await openWindow(null, () => withSetup(notPairedDump(), "done"));
      const choices = document.querySelectorAll<HTMLElement>(".desk-deck [data-choice]");
      expect(Array.from(choices, (node) => node.dataset.choice)).toEqual(["create", "connect"]);
    } finally {
      Object.defineProperty(window, "innerWidth", { value: width, configurable: true, writable: true });
    }
  });

  it("keeps welcome usable after an opener or persistence failure", async () => {
    const { invoke } = await openWindow(null, firstRun);
    const original = invoke.getMockImplementation()!;
    invoke.mockImplementation(async (cmd, args) => {
      if (cmd === "open_journal_setup") throw new Error("unavailable");
      if (cmd === "set_wizard_step") return { saved: false };
      return original(cmd, args);
    });
    document.querySelector<HTMLButtonElement>('[data-choice="create"]')!.click();
    await vi.runAllTimersAsync();
    expect(invoke).toHaveBeenCalledWith("open_journal_setup");
    expect(document.querySelector(".journal-choices [role=alert]")).not.toBeNull();
    expect(invoke.mock.calls.some(([cmd]) => cmd === "set_wizard_step")).toBe(false);
    document.querySelector<HTMLButtonElement>('[data-choice="start"]')!.click();
    await vi.runAllTimersAsync();
    expect(document.querySelector('.welcome [data-choice="start"]:enabled')).not.toBeNull();
    expect(document.querySelector(".welcome > div > [role=alert]")).not.toBeNull();
    expect(document.querySelector(".desk-shell")).toBeNull();
  });

  it.each([{ mic: true }, { start_at_login: true }, { handoff_id: "active" }, { mailbox_busy: true }])(
    "continues existing setup for %j", async (overrides) => {
      await openWindow(null, () => ({ ...firstRun(), setup: { ...firstRun().setup, ...overrides } }));
      expect(byId("settings.setup.mic")).not.toBeNull();
      expect(document.querySelector('[data-choice="start"]')).toBeNull();
    },
  );

  it.each(["back from PC sound", "turn off the microphone"])(
    "stays in the resumed wizard after %s and another health refresh", async (action) => {
      const back = action === "back from PC sound";
      const initial = firstRun();
      let current: object = {
        ...initial,
        setup: { ...initial.setup, wizard: back ? "system_audio" : "mic", mic: !back },
      };
      const { invoke, listeners } = await openWindow(null, () => current);
      const original = invoke.getMockImplementation()!;
      invoke.mockImplementation(async (cmd, args) => {
        if (cmd === "set_wizard_step" || cmd === "set_source_enabled") {
          current = firstRun();
          return { saved: true };
        }
        return original(cmd, args);
      });
      if (back) {
        byId(ids["settings.setup.back"])!.click();
        expect(invoke).toHaveBeenCalledWith("set_wizard_step", { step: "mic" });
      } else {
        byId("settings.setup.mic")!.click();
        expect(invoke).toHaveBeenCalledWith("set_source_enabled", { kind: "mic", enabled: false });
      }
      await vi.runAllTimersAsync();
      expect(byId(ids["settings.setup.step"])?.dataset.step).toBe("mic");
      listeners.get("health://changed")!({ payload: current });
      await vi.runAllTimersAsync();
      flushAnimationFrames();
      expect((byId("settings.setup.mic") as HTMLInputElement)?.checked).toBe(false);
      expect(document.querySelector(".welcome")).toBeNull();
      vi.resetModules();
      document.body.innerHTML = '<div id="app"></div>';
      await openWindow("import", () => current);
      expect(byId(ids["settings.setup.step"])?.dataset.step).toBe("mic");
      expect(document.querySelector(".welcome")).toBeNull();
    },
  );

  it("opens a finished owner on the deck with the status pane", async () => {
    const { app } = await openWindow("sources", finished);
    expect(document.querySelector(".desk-shell")).not.toBeNull();
    expect(byId(ids["settings.setup.step"])).toBeNull();
    expect(app.__test__.getDesk()).toEqual({ row: "home", pane: "status" });
  });

  it.each(["audio", "screen", "browsers", "obsidian"])(
    "opens a finished owner on the %s page when that source is the destination",
    async (source) => {
      const { app } = await openWindow(source, finished);
      expect(document.querySelector(".desk-shell")).not.toBeNull();
      expect(app.__test__.getDesk()).toEqual({ row: "home", pane: source });
    },
  );

  it.each(["updates", "folders", "sources", "audio", "screen", "browsers", "obsidian", "screenshots", "import"])(
    "shows %s from the tray on creation, before health, on Home and from lock settings",
    async (to) => {
      const row = to === "updates" ? "updates" : "home";
      const pane = to === "updates" || to === "sources" ? "status" : to;
      const check = (app: typeof import("../src/main")) => {
        expect(document.querySelector<HTMLElement>(".desk-shell")?.dataset.row).toBe(row);
        expect(app.__test__.getDesk()).toEqual({ row, pane });
      };
      const { app, listeners } = await openWindow(to, finished);
      check(app);
      const navigate = (payload: string) => listeners.get("settings://navigate")!({ payload });
      navigate(to === "audio" ? "screen" : "audio");
      navigate(to);
      check(app);
      navigate("dashboard-lock");
      await vi.runAllTimersAsync();
      expect(document.querySelector("#dashboard-lock")).not.toBeNull();
      navigate(to);
      check(app);
      vi.resetModules();
      document.body.replaceChildren(Object.assign(document.createElement("div"), { id: "app" }));
      const early = await openWindow("dashboard-lock", finished, undefined, undefined, null, false, { at: "get_health", to });
      check(early.app);
    },
  );

  it("closes the narrow navigation shelf when the tray opens updates", async () => {
    const width = window.innerWidth;
    try {
      Object.defineProperty(window, "innerWidth", { value: 360, configurable: true, writable: true });
      const { listeners } = await openWindow(null, finished);
      document.querySelector<HTMLButtonElement>(".desk-shelf-button")!.click();
      expect(document.querySelector('.desk-shell[data-shelf="open"]')).not.toBeNull();
      listeners.get("settings://navigate")!({ payload: "updates" });
      expect(document.querySelector('.desk-shell[data-row="updates"][data-shelf="closed"]')).not.toBeNull();
    } finally {
      Object.defineProperty(window, "innerWidth", { value: width, configurable: true, writable: true });
    }
  });

  it("uses the latest selection made before listener registration", async () => {
    await openWindow("folders", finished, undefined, undefined, null, false, { at: "pending", to: "updates" });
    expect(document.querySelector<HTMLElement>(".desk-shell")?.dataset.row).toBe("updates");
  });

  it.each([["folders", "updates"], ["updates", "folders"]])(
    "keeps the later selection during boot from %s to %s",
    async (from, to) => {
      const { app } = await openWindow(from, finished, undefined, undefined, null, false, { at: "browser_status", to });
      expect(document.querySelector<HTMLElement>(".desk-shell")?.dataset.row).toBe(to === "updates" ? "updates" : "home");
      expect(app.__test__.getDesk().pane).toBe(to === "updates" ? "status" : "folders");
    },
  );

  it.each(["privacy", "storage", "journal", "help", "unknown"])("does not enable %s as a startup URL", async (route) => {
    const { app } = await openWindow(route, finished);
    expect(app.__test__.getDesk()).toEqual({ row: "home", pane: "status" });
  });

  function openThisPc(): void {
    document.dispatchEvent(new KeyboardEvent("keydown", { key: ",", ctrlKey: true, bubbles: true }));
    flushAnimationFrames();
  }

  it("puts notification history first on this PC and names the list only when it can open", async () => {
    const { invoke } = await openWindow(null, finished, { availability: "available", enabled: false }, undefined, {
      state: "ready",
      alerts_on: false,
      os: "unknown",
    });
    openThisPc();
    const door = document.querySelector("#history-door");
    expect(door?.parentElement?.firstElementChild).toBe(door);
    expect(door?.getAttribute("data-open-path")).toBe("/app/notifications/");
    const sw = door?.querySelector("input[type=checkbox][role=switch]") as HTMLInputElement | null;
    expect(sw).not.toBeNull();
    expect(sw?.checked).toBe(false);
    expect(sw?.getAttribute("aria-checked")).toBe("false");
    expect(sw?.closest(".desk-switch")).not.toBeNull();
    expect(document.body.textContent).toContain("open notifications in your journal.");
    expect(document.body.textContent).toContain("off. you can still open notification history anytime.");
    expect(document.body.textContent).not.toContain("history stays here");
    sw!.checked = true;
    sw!.dispatchEvent(new Event("change", { bubbles: true }));
    expect(invoke).toHaveBeenCalledWith("notices_alerts_set", { on: true });
  });

  it("offers connect a journal without a switch when unpaired", async () => {
    await openWindow(null, finished, { availability: "available", enabled: false }, undefined, {
      state: "unpaired",
      alerts_on: false,
      os: "allowed",
    });
    openThisPc();
    const door = document.querySelector("#history-door");
    expect(door).not.toBeNull();
    expect(door?.getAttribute("data-open-path")).toBeNull();
    expect(door?.querySelector("[role=switch]")).toBeNull();
    const connect = door?.querySelector<HTMLButtonElement>('[data-choice="connect"]');
    expect(door?.querySelector('[data-choice="create"]')).not.toBeNull();
    connect!.click();
    flushAnimationFrames();
    expect(document.querySelector("#history-door")).toBeNull();
    expect(document.querySelector("#dashboard-lock")).not.toBeNull();
  });

  it.each(["offline", "older", "api_only", "unpaired", "locked"])(
    "keeps history on this PC without naming the list while %s",
    async (state) => {
      await openWindow(null, finished, { availability: "available", enabled: false }, undefined, {
        state,
        alerts_on: false,
        os: "allowed",
      });
      openThisPc();
      expect(document.querySelector("#history-door")).not.toBeNull();
      expect(document.querySelector("#history-door")?.getAttribute("data-open-path")).toBeNull();
    },
  );

  it.each(["offline", "older", "api_only"])(
    "offers one try again without opening history while %s, hiding the toggle on older/api_only",
    async (state) => {
      const { invoke } = await openWindow(null, finished, { availability: "available", enabled: false }, undefined, {
        state,
        alerts_on: false,
        os: "allowed",
        pending_device: state === "older"
          ? [
              {
                event_id: "0123456789abcdef0123456789abcdef",
                kind: "windows_offline",
                at: "2026-12-13T18:00:00Z",
                read: false,
              },
            ]
          : [],
        device_older_journal: state === "older",
      });
      openThisPc();
      const door = document.querySelector("#history-door");
      expect(door?.getAttribute("data-open-path")).toBeNull();
      const labels = [...(door?.querySelectorAll("button") ?? [])].map((button) => button.textContent);
      expect(labels).toContain("try again");
      expect(labels).not.toContain("open notification history");
      if (state === "offline") {
        expect(door?.querySelector("[role=switch]")?.getAttribute("aria-checked")).toBe("false");
      } else {
        expect(door?.querySelector("[role=switch]")).toBeNull();
      }
      if (state === "older") {
        expect(door?.querySelector('[data-section="pending-device-notices"]')).not.toBeNull();
      }
      const retry = [...(door?.querySelectorAll("button") ?? [])].find((button) => button.textContent === "try again");
      (retry as HTMLButtonElement | undefined)?.click();
      expect(invoke).toHaveBeenCalledWith("notices_history_open");
    },
  );

  it("shows a Windows denial apart from the saved switch", async () => {
    await openWindow(null, finished, { availability: "available", enabled: false }, undefined, {
      state: "ready",
      alerts_on: true,
      os: "denied",
    });
    openThisPc();
    expect(document.body.textContent).toContain(
      "windows notifications are turned off for solstone. open Settings > System > Notifications to turn them on.",
    );
    expect(document.body.textContent).toContain("open windows settings");
    expect(document.querySelector("#history-door [role=switch]")?.getAttribute("aria-checked")).toBe("true");
  });

  it("leaves history off the journal page", async () => {
    await openWindow("dashboard-lock", finished, { availability: "available", enabled: false }, undefined, {
      state: "ready",
      alerts_on: true,
      os: "unknown",
    });
    expect(document.querySelector("#dashboard-lock")).not.toBeNull();
    expect(document.querySelector("#history-door")).toBeNull();
  });

  it.each(["sources", "audio", "screenshots"])(
    "leaves history off the %s shelf",
    async (route) => {
      await openWindow(route, finished, { availability: "available", enabled: false }, undefined, {
        state: "ready",
        alerts_on: true,
      });
      expect(document.querySelector("#history-door")).toBeNull();
    },
  );

  it("omits pending device notices when empty and hides them when unpaired", async () => {
    await openWindow(null, finished, { availability: "available", enabled: false }, undefined, {
      state: "ready",
      alerts_on: true,
      os: "allowed",
      pending_device: [],
      device_older_journal: false,
    });
    openThisPc();
    expect(document.querySelector('#history-door [data-section="pending-device-notices"]')).toBeNull();

    vi.resetModules();
    document.body.innerHTML = '<div id="app"></div>';
    await openWindow(null, finished, { availability: "available", enabled: false }, undefined, {
      state: "unpaired",
      alerts_on: false,
      os: "allowed",
      pending_device: [
        {
          event_id: "0123456789abcdef0123456789abcdef",
          kind: "windows_offline",
          at: "2026-12-13T18:00:00Z",
          read: false,
        },
      ],
      device_older_journal: true,
    });
    openThisPc();
    expect(document.querySelector('#history-door [data-section="pending-device-notices"]')).toBeNull();
  });

  it("renders collapsed pending device notices without marking read, marks read once on expand across rerender, and routes retry separately on ready/locked", async () => {
    const idActive = "0123456789abcdef0123456789abcdef";
    const idRecovered = "fedcba9876543210fedcba9876543210";
    let currentDoor = {
      state: "ready",
      alerts_on: true,
      os: "allowed",
      pending_device: [
        {
          event_id: idRecovered,
          kind: "windows_stopped",
          at: "2026-12-13T18:00:00Z",
          recovered_at: "2026-12-13T18:10:00Z",
          read: false,
        },
        {
          event_id: idActive,
          kind: "windows_permission",
          at: "2026-12-13T17:00:00Z",
          read: false,
        },
      ],
      device_older_journal: true,
    };

    const { invoke, listeners } = await openWindow(
      null,
      finished,
      { availability: "available", enabled: false },
      undefined,
      currentDoor,
    );
    // Keep notices_door reflecting updated read state across notices://changed rerenders.
    const prevImpl = invoke.getMockImplementation();
    invoke.mockImplementation((cmd, args) => {
      if (cmd === "notices_door") {
        return Promise.resolve({
          ...currentDoor,
          pending_device: currentDoor.pending_device.map((item) => ({ ...item })),
        });
      }
      if (cmd === "notices_device_mark_read") {
        const id = (args as { id?: string } | undefined)?.id;
        currentDoor = {
          ...currentDoor,
          pending_device: currentDoor.pending_device.map((item) =>
            item.event_id === id ? { ...item, read: true } : item,
          ),
        };
        return Promise.resolve(null);
      }
      return prevImpl ? prevImpl(cmd, args) : Promise.resolve(null);
    });

    openThisPc();
    const pendingSection = document.querySelector<HTMLElement>('#history-door [data-section="pending-device-notices"]');
    expect(pendingSection).not.toBeNull();
    expect(pendingSection?.dataset.devicePendingState).toBe("older");

    const rows = [...document.querySelectorAll<HTMLDetailsElement>("#history-door details.pending-device-notice")];
    expect(rows.length).toBe(2);
    expect(rows[0].open).toBe(false);
    expect(rows[1].open).toBe(false);
    expect(invoke).not.toHaveBeenCalledWith("notices_device_mark_read", expect.anything());

    // Expanding the first item calls notices_device_mark_read once.
    rows[0].open = true;
    rows[0].dispatchEvent(new Event("toggle"));
    await Promise.resolve();
    expect(
      invoke.mock.calls.filter(([cmd]) => cmd === "notices_device_mark_read"),
    ).toEqual([["notices_device_mark_read", { id: idRecovered }]]);

    // A notices://changed re-render keeps the expanded row open and does not re-fire mark_read.
    listeners.get("notices://changed")?.({ payload: null });
    await vi.runAllTimersAsync();
    await Promise.resolve();
    flushAnimationFrames();

    const rerendered = document.querySelector<HTMLDetailsElement>(
      `#history-door details.pending-device-notice[data-device-notice-id="${idRecovered}"]`,
    );
    expect(rerendered?.open).toBe(true);
    expect(rerendered?.dataset.deviceNoticeRead).toBe("true");
    expect(
      invoke.mock.calls.filter(([cmd]) => cmd === "notices_device_mark_read"),
    ).toHaveLength(1);

    // Retry button on ready state invokes notices_device_retry and never notices_history_open.
    const retry = document.querySelector<HTMLButtonElement>('#history-door button[data-action="notices-device-retry"]');
    expect(retry).not.toBeNull();
    retry!.click();
    expect(invoke).toHaveBeenCalledWith("notices_device_retry");
    expect(invoke).not.toHaveBeenCalledWith("notices_history_open");
  });
});
