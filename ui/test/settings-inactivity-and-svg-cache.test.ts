// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

import { afterEach, describe, expect, it, vi } from "vitest";
import { invoke as rawInvoke } from "@tauri-apps/api/core";
import { listen as rawListen } from "@tauri-apps/api/event";
import { getCurrentWindow as rawGetCurrentWindow } from "@tauri-apps/api/window";
import { automationContract } from "../src/lib/contract";

vi.hoisted(() => {
  (globalThis as Record<string, unknown>).__SOLSTONE_GLOW__ = true;
});

import * as mainApp from "../src/main";
import { observingDump } from "./fixtures";

const ids = automationContract.automation_ids;

type ListenerFn = (event: { payload: unknown }) => void;

function makePairedDesktopDump(overrides: Record<string, unknown> = {}) {
  const base = observingDump();
  return {
    ...base,
    setup: {
      ...base.setup,
      sequence_enabled: true,
      wizard: "done",
    },
    sync: {
      ...base.sync,
      pairing: {
        ...base.sync.pairing,
        phase: "paired",
        binding: "bind-test-1",
        home_label: "Home",
        mark: {
          icon1: {
            name: "sun",
            svg: '<circle cx="12" cy="12" r="5"/>',
            color: { name: "amber", hex: "#d97706" },
            rot: 0,
          },
          icon2: {
            name: "key",
            svg: '<path d="M4 12h16"/>',
            color: { name: "blue", hex: "#2563eb" },
            rot: 45,
          },
          words: ["bright", "meadow"],
        },
      },
    },
    ...overrides,
  };
}

function makeBrowserStatus(overrides: Record<string, unknown> = {}) {
  return {
    capture: "permitted",
    delivery: "idle",
    connected: [],
    stores: [],
    custody: { held_bytes: 0, waiting: false, full: false },
    ...overrides,
  };
}

function makeAgentSessions(overrides: Record<string, unknown> = {}) {
  return {
    terminal_available: true,
    claude_code: { detected: true, enabled: false, pending: 0, busy: false, error: false },
    codex: { detected: true, enabled: false, pending: 0, busy: false, error: false },
    ...overrides,
  };
}

function makeDiscoveryState(overrides: Record<string, unknown> = {}) {
  return {
    unseen: 0,
    locked: false,
    capability_issue: null,
    one_time: null,
    repeat_check: null,
    ...overrides,
  };
}

const addedListeners: Array<{
  target: EventTarget;
  type: string;
  listener: EventListenerOrEventListenerObject;
  options?: boolean | AddEventListenerOptions;
}> = [];

const origWindowAdd = window.addEventListener.bind(window);
const origDocumentAdd = document.addEventListener.bind(document);

function trackEventListeners(): void {
  const pairs: Array<[EventTarget, typeof origWindowAdd]> = [
    [window, origWindowAdd],
    [document, origDocumentAdd],
  ];
  for (const [target, orig] of pairs) {
    vi.spyOn(target, "addEventListener").mockImplementation(
      (
        type: string,
        listener: EventListenerOrEventListenerObject | null,
        options?: boolean | AddEventListenerOptions,
      ) => {
        if (listener) {
          addedListeners.push({ target, type, listener, options });
        }
        return orig(type, listener, options);
      },
    );
  }
}

function cleanupEventListeners(): void {
  while (addedListeners.length > 0) {
    const entry = addedListeners.pop()!;
    entry.target.removeEventListener(entry.type, entry.listener, entry.options);
  }
}

async function setupHarness(label: "settings" | "about" = "settings") {
  cleanupEventListeners();
  trackEventListeners();
  (globalThis as Record<string, unknown>).__SOLSTONE_GLOW__ = true;
  document.body.replaceChildren();
  const rootEl = document.createElement("div");
  rootEl.id = "app";
  document.body.append(rootEl);

  Object.defineProperty(document, "visibilityState", { value: "visible", configurable: true });
  Object.defineProperty(document, "hidden", { value: false, configurable: true });

  const invoke = vi.mocked(rawInvoke);
  const listen = vi.mocked(rawListen);
  const getCurrentWindow = vi.mocked(rawGetCurrentWindow);

  invoke.mockReset();
  listen.mockReset();
  getCurrentWindow.mockReset();

  const listeners = new Map<string, ListenerFn[]>();
  listen.mockImplementation(async (name: string, cb: unknown) => {
    const arr = listeners.get(name) ?? [];
    arr.push(cb as ListenerFn);
    listeners.set(name, arr);
    return () => {
      const cur = listeners.get(name);
      if (cur) {
        const idx = cur.indexOf(cb as ListenerFn);
        if (idx >= 0) cur.splice(idx, 1);
      }
    };
  });
  getCurrentWindow.mockReturnValue({ label } as ReturnType<typeof rawGetCurrentWindow>);

  const emit = (name: string, payload?: unknown) => {
    for (const cb of listeners.get(name) ?? []) {
      cb({ payload });
    }
  };

  mainApp.__test__.reset();
  return { app: mainApp, invoke, listen, listeners, emit };
}

async function drainMicrotasks(turns = 40): Promise<void> {
  for (let i = 0; i < turns; i += 1) {
    await Promise.resolve();
  }
}

describe("settings inactivity gating, about isolation, idle pollers, focus dedup, and SVG caching", () => {
  afterEach(() => {
    cleanupEventListeners();
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  it("isolates about window: 0 intervals, 0 Settings IPCs, while still updating version & journalVersion on health://changed", async () => {
    const { app, invoke, emit } = await setupHarness("about");
    const setIntervalSpy = vi.spyOn(globalThis, "setInterval");
    const base = makePairedDesktopDump();
    const initialDump = {
      ...base,
      sync: {
        ...base.sync,
        about_app_line: "windows app 2.0.82",
        journal_display_line: "journal 2.0.117",
      },
    };
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "get_health") return initialDump;
      return null;
    });

    app.start();
    await drainMicrotasks();

    // Zero Settings intervals (1 s clock tick / 2.5 s source pollers); only sunarc's 60 s mark may run.
    const settingsIntervals = setIntervalSpy.mock.calls.filter(
      ([, ms]) => ms === 1000 || ms === 2500,
    );
    expect(settingsIntervals).toHaveLength(0);
    expect(document.querySelector(`[data-automation-id="${ids["about.version"]}"]`)?.textContent).toContain("2.0.82");
    expect(document.querySelector(`[data-automation-id="${ids["about.journalVersion"]}"]`)?.textContent).toContain("2.0.117");

    invoke.mockClear();
    emit("health://changed", {
      ...base,
      sync: {
        ...base.sync,
        about_app_line: "windows app 2.0.83",
        journal_display_line: "journal 2.0.118",
      },
    });
    await drainMicrotasks();

    // Positive twin: about version + journalVersion stay live.
    expect(document.querySelector(`[data-automation-id="${ids["about.version"]}"]`)?.textContent).toContain("2.0.83");
    expect(document.querySelector(`[data-automation-id="${ids["about.journalVersion"]}"]`)?.textContent).toContain("2.0.118");
    // Isolation: zero Settings-only source/storage/discovery IPCs invoked.
    expect(invoke).not.toHaveBeenCalledWith("browser_status");
    expect(invoke).not.toHaveBeenCalledWith("obsidian_status");
    expect(invoke).not.toHaveBeenCalledWith("folders_status");
    expect(invoke).not.toHaveBeenCalledWith("agent_sessions_status");
    expect(invoke).not.toHaveBeenCalledWith("import_discovery_state");
    expect(invoke).not.toHaveBeenCalledWith("storage_info");
  });

  it("gates minimized settings, cancels/restarts Glow Guide rAF, and runs complete unconditional restore catch-up", async () => {
    vi.useFakeTimers({
      toFake: ["setInterval", "clearInterval", "setTimeout", "clearTimeout", "Date"],
    });
    let nextRafId = 1;
    const activeRafs = new Map<number, FrameRequestCallback>();
    vi.spyOn(globalThis, "requestAnimationFrame").mockImplementation((cb) => {
      const id = nextRafId++;
      activeRafs.set(id, cb);
      return id;
    });
    vi.spyOn(globalThis, "cancelAnimationFrame").mockImplementation((id) => {
      activeRafs.delete(id);
    });

    const { app, invoke, emit } = await setupHarness("settings");
    const dump = makePairedDesktopDump({
      app_state: "paused",
      pause: { reason: "operator", seconds_remaining: 120 },
    });
    let resolveInFlightBrowser: ((v: unknown) => void) | null = null;
    let holdNextBrowserStatus = false;
    const activeBrowser = makeBrowserStatus({
      custody: { held_bytes: 500, waiting: true, full: false },
    });
    const activeAgents = makeAgentSessions({
      claude_code: { detected: true, enabled: true, pending: 0, busy: false, error: false },
    });
    let currentDiscoveryState: Record<string, unknown> = makeDiscoveryState();
    invoke.mockImplementation((cmd: string) => {
      switch (cmd) {
        case "settings_is_minimized":
          return Promise.resolve(false);
        case "get_health":
          return Promise.resolve(dump);
        case "browser_status":
          if (holdNextBrowserStatus) {
            holdNextBrowserStatus = false;
            return new Promise((resolve) => {
              resolveInFlightBrowser = resolve;
            });
          }
          return Promise.resolve(activeBrowser);
        case "agent_sessions_status":
          return Promise.resolve(activeAgents);
        case "import_discovery_state":
          return Promise.resolve(currentDiscoveryState);
        case "glow_state":
          return Promise.resolve({
            binding: "bind-test-1",
            ready: true,
            network: true,
            waiting: 0,
            settings: {
              scene: "stars",
              sensitivity: 3,
              mic: null,
              shortcut: {
                enabled: false,
                ctrl: false,
                alt: false,
                shift: false,
                win: false,
                vk: 0,
              },
            },
            shortcut: {
              config: {
                enabled: false,
                ctrl: false,
                alt: false,
                shift: false,
                win: false,
                vk: 0,
              },
              registration: "inactive",
            },
            failure: null,
          });
        default:
          return Promise.resolve(null);
      }
    });

    app.start();
    await drainMicrotasks();

    // Open Glow pane and launch Glow Guide dialog, tracking only the dialog's own rAF.
    app.__test__.openDeskSource("glow");
    await drainMicrotasks();
    const guideBtn = document.querySelector<HTMLButtonElement>("#glow-guide-button");
    expect(guideBtn).not.toBeNull();
    activeRafs.clear();
    guideBtn!.click();
    expect(document.querySelector("dialog.glow-guide-dialog")).not.toBeNull();
    expect(activeRafs.size).toBe(1);
    const guideRafIdBeforeMinimize = [...activeRafs.keys()][0];

    // Switch deskRow back to home and rerender BEFORE opening a second check:
    // keep the dialog open, clear non-guide beacon rAFs, verify tiles_watch({ home: true }) is active.
    app.__test__.setDeskRow("home");
    app.__test__.rerender();
    await drainMicrotasks();
    // Only the Glow Guide rAF matters for cancel/restart assertions.
    for (const id of [...activeRafs.keys()]) {
      if (id !== guideRafIdBeforeMinimize) activeRafs.delete(id);
    }
    expect(activeRafs.has(guideRafIdBeforeMinimize)).toBe(true);
    invoke.mockClear();

    // Positive precondition check: while active with active sources, advancing 3 s fires the
    // 2.5 s polling interval (so silencing it below is falsifiable).
    invoke.mockClear();
    vi.advanceTimersByTime(3_000);
    await drainMicrotasks();
    expect(invoke).toHaveBeenCalledWith("browser_status");
    expect(invoke).toHaveBeenCalledWith("agent_sessions_status");

    // Start an in-flight browser_status refresh BEFORE minimize so resolving it AFTER minimize
    // exercises requestRerender() while minimized.
    holdNextBrowserStatus = true;
    const inFlightBrowser = app.__test__.refreshBrowserStatus();
    await drainMicrotasks(5);
    expect(resolveInFlightBrowser).not.toBeNull();

    // Queue pendingRerender = true via a focused input BEFORE minimize so dispatching focusout
    // AFTER minimize falsifies the focusout minimized guard.
    const appRoot = document.getElementById("app")!;
    const focusInput = document.createElement("input");
    focusInput.type = "text";
    appRoot.append(focusInput);
    focusInput.focus();
    emit("update://changed", { state: "idle", last_checked_at: 42 });
    await drainMicrotasks(5);

    const markerNode = document.createElement("span");
    markerNode.id = "minimized-dom-sentinel";
    appRoot.append(markerNode);

    invoke.mockClear();
    // Minimize while document.visibilityState stays "visible" (Windows WebView2 behavior).
    emit("settings://minimized", true);
    await drainMicrotasks();

    // Immediately sends tiles_watch({ home: false }), closes proof consumer, and cancels Glow Guide rAF.
    expect(invoke).toHaveBeenCalledWith("tiles_watch", { home: false });
    expect(invoke).toHaveBeenCalledWith("set_proof_consumer", { source: null });
    expect(activeRafs.has(guideRafIdBeforeMinimize)).toBe(false);
    expect(activeRafs.size).toBe(0);

    invoke.mockClear();

    // While minimized: advancing 3_000 ms (> 1 s clock tick AND > 2.5 s source poller, while
    // < 5 s migration throttle), resolving an in-flight refresh (invoking requestRerender()),
    // flushing focusout with pendingRerender=true, and emitting every push event must produce
    // zero IPC refreshes AND zero DOM rerenders.
    vi.advanceTimersByTime(3_000);
    resolveInFlightBrowser!(
      makeBrowserStatus({ custody: { held_bytes: 777, waiting: true, full: false } }),
    );
    resolveInFlightBrowser = null;
    await inFlightBrowser;
    emit("browser://changed");
    emit("import-discovery://changed");
    emit("folders://changed");
    emit("shared-sources://changed");
    emit("glow://changed");
    emit("tiles://changed");
    emit("notices://changed");
    emit(
      "health://changed",
      makePairedDesktopDump({
        app_state: "paused",
        pause: { reason: "operator", seconds_remaining: 110 },
        sync: {
          ...dump.sync,
          pairing: { ...dump.sync.pairing, journal_label: "Renamed Home" },
        },
      }),
    );
    emit("import://changed", { rows: [] });
    emit("update://changed", { state: "idle", last_checked_at: 100 });
    document.dispatchEvent(new FocusEvent("focusout", { bubbles: true }));
    await drainMicrotasks();

    expect(invoke).not.toHaveBeenCalled();
    // Sentinel still attached proves DOM was NOT rerendered while minimized.
    expect(document.getElementById("minimized-dom-sentinel")).toBe(markerNode);

    // Clear focus before routine restore (forced rerender with retained focus is tested below).
    focusInput.blur();

    // Restore after 3 s (< 5 s migration throttle): unconditionally runs a single full catch-up
    // pass (including forced pairing_migration_state), flushes deferred DOM rerender, resumes
    // tiles_watch({ home: true }), restarts Glow Guide rAF, and coalesces immediate post-restore focus.
    emit("settings://minimized", false);
    window.dispatchEvent(new Event("focus"));
    emit("tauri://focus");
    await drainMicrotasks();

    expect(document.getElementById("minimized-dom-sentinel")).toBeNull();
    const calledCmds = invoke.mock.calls.map(([cmd]) => cmd);
    expect(calledCmds).toContain("browser_status");
    expect(calledCmds).toContain("obsidian_status");
    expect(calledCmds).toContain("screenshots_status");
    expect(calledCmds).toContain("folders_status");
    expect(calledCmds).toContain("agent_sessions_status");
    expect(calledCmds).toContain("import_status");
    expect(calledCmds).toContain("import_discovery_state");
    expect(calledCmds).toContain("pairing_migration_state");
    expect(calledCmds).toContain("known_sources");
    expect(calledCmds).toContain("sources_catalog");
    expect(calledCmds).toContain("glow_state");
    expect(calledCmds).toContain("tiles_view");
    expect(calledCmds).toContain("notices_door");
    expect(calledCmds).toContain("dashboard_hello_status");
    expect(invoke).toHaveBeenCalledWith("tiles_watch", { home: true });
    // Post-restore focus within 250 ms coalesced so sources_catalog was only called once.
    expect(calledCmds.filter((c) => c === "sources_catalog")).toHaveLength(1);
    expect(calledCmds.filter((c) => c === "import_reconcile")).toHaveLength(0);
    // Glow Guide rAF immediately restarted without waiting for visibilitychange.
    expect(activeRafs.size).toBeGreaterThan(0);

    // Zero-push minimize/restore twin: even with 0 push events while minimized,
    // restore unconditionally runs full catch-up (including forced pairing_migration_state).
    emit("settings://minimized", true);
    await drainMicrotasks();
    invoke.mockClear();
    vi.advanceTimersByTime(1_000);
    emit("settings://minimized", false);
    await drainMicrotasks();
    const zeroPushCmds = invoke.mock.calls.map(([cmd]) => cmd);
    expect(zeroPushCmds).toContain("browser_status");
    expect(zeroPushCmds).toContain("import_discovery_state");
    expect(zeroPushCmds).toContain("pairing_migration_state");
    expect(zeroPushCmds).toContain("agent_sessions_status");
    expect(zeroPushCmds).toContain("sources_catalog");

    // Import pane discovery gating twin: minimizing on "import" resets
    // discoveryImportVisibleCycle, silences maybeEnterDiscoveryPane / maybeMarkDiscoverySeen
    // while minimized (even with unseen items arriving while minimized), and re-triggers
    // enter & seen on restore.
    app.__test__.setImportDiscovery(makeDiscoveryState());
    app.__test__.setDeskRow("home");
    app.__test__.openDeskSource("import");
    await drainMicrotasks();
    emit("settings://minimized", true);
    await drainMicrotasks();
    const unseenDiscovery = makeDiscoveryState({
      unseen: 2,
      repeat_check: {
        id: "rep-2",
        location: "C:\\Downloads",
        phase: "complete",
        rows: [],
      },
    });
    currentDiscoveryState = unseenDiscovery;
    app.__test__.setImportDiscovery(unseenDiscovery);
    invoke.mockClear();
    await app.__test__.maybeEnterDiscoveryPane();
    await app.__test__.maybeMarkDiscoverySeen();
    expect(invoke).not.toHaveBeenCalled();
    emit("settings://minimized", false);
    await drainMicrotasks();
    expect(invoke).toHaveBeenCalledWith("import_discovery_action", { action: "enter" });
    expect(invoke).toHaveBeenCalledWith("import_discovery_action", {
      action: "seen",
      id: "rep-2",
    });
    currentDiscoveryState = makeDiscoveryState();

    // Unpaired restore + forced rerender twin: focus stays in an <input> across minimize/restore
    // while pairing handoff arrives externally (health://changed flips homeShowsPairing). While
    // minimized and unpaired, 1 s / 3 s timers do NOT invoke find_local_journal; on restore, forced
    // rerender bypasses isInteractiveControlActive() so stale paired UI is cleared immediately, and
    // storage_info + take_pairing_prompt + pairing_prefill run.
    const unpairedDump = makePairedDesktopDump({
      setup: { ...dump.setup, handoff_id: "handoff-restore-1" },
      sync: {
        ...dump.sync,
        pairing: { ...dump.sync.pairing, phase: "not_paired", binding: "", mark: null },
      },
    });
    const stickyInput = document.createElement("input");
    stickyInput.type = "text";
    const forcedSentinel = document.createElement("span");
    forcedSentinel.id = "forced-rerender-sentinel";
    appRoot.append(stickyInput, forcedSentinel);
    stickyInput.focus();
    emit("settings://minimized", true);
    await drainMicrotasks();
    emit("health://changed", unpairedDump);
    await drainMicrotasks();
    invoke.mockClear();
    vi.advanceTimersByTime(3_000);
    await drainMicrotasks();
    expect(invoke).not.toHaveBeenCalledWith("find_local_journal");
    expect(document.getElementById("forced-rerender-sentinel")).toBe(forcedSentinel);
    expect(document.activeElement).toBe(stickyInput);

    emit("settings://minimized", false);
    window.dispatchEvent(new Event("focus"));
    await drainMicrotasks();
    // Forced rerender bypassed active <input> focus and repainted immediately.
    expect(document.getElementById("forced-rerender-sentinel")).toBeNull();
    expect(invoke).toHaveBeenCalledWith("storage_info");
    expect(invoke).toHaveBeenCalledWith("take_pairing_prompt");

    // Plain unpaired restore (no active handoff) also runs pairing_prefill once.
    const plainUnpairedDump = makePairedDesktopDump({
      sync: {
        ...dump.sync,
        pairing: { ...dump.sync.pairing, phase: "not_paired", binding: "", mark: null },
      },
    });
    emit("settings://minimized", true);
    await drainMicrotasks();
    emit("health://changed", plainUnpairedDump);
    await drainMicrotasks();
    invoke.mockClear();
    emit("settings://minimized", false);
    window.dispatchEvent(new Event("focus"));
    await drainMicrotasks();
    expect(invoke).toHaveBeenCalledWith("storage_info");
    expect(invoke).toHaveBeenCalledWith("take_pairing_prompt");
    expect(invoke.mock.calls.filter(([c]) => c === "pairing_prefill")).toHaveLength(1);

    // document.hidden = true also gates inactive immediately and cancels the restarted Glow Guide rAF.
    const cancelSpy = vi.spyOn(globalThis, "cancelAnimationFrame");
    invoke.mockClear();
    Object.defineProperty(document, "hidden", { value: true, configurable: true });
    document.dispatchEvent(new Event("visibilitychange"));
    await drainMicrotasks();
    expect(invoke).toHaveBeenCalledWith("tiles_watch", { home: false });
    expect(cancelSpy).toHaveBeenCalled();
  });

  it("startup minimize race: settings://minimized(true) before settings_is_minimized(false) keeps minimized and avoids tiles_watch(true); rejection fails open", async () => {
    vi.useFakeTimers({
      toFake: ["setInterval", "clearInterval", "setTimeout", "clearTimeout", "Date"],
    });
    const { app, invoke, emit } = await setupHarness("settings");
    const dump = makePairedDesktopDump();
    let resolveMinQuery!: (v: boolean) => void;
    const minPromise = new Promise<boolean>((resolve) => {
      resolveMinQuery = resolve;
    });

    invoke.mockImplementation((cmd: string) => {
      if (cmd === "settings_is_minimized") return minPromise;
      if (cmd === "get_health") return Promise.resolve(dump);
      return Promise.resolve(null);
    });

    app.start();
    // Wait for listen("settings://minimized") to register before settings_is_minimized resolves.
    await drainMicrotasks();
    emit("settings://minimized", true);
    resolveMinQuery(false);
    await drainMicrotasks();

    expect(invoke).not.toHaveBeenCalledWith("tiles_watch", { home: true });
    expect(invoke).toHaveBeenCalledWith("tiles_watch", { home: false });

    // Rejection twin: settings_is_minimized rejecting fails open to false.
    const h2 = await setupHarness("settings");
    h2.invoke.mockImplementation((cmd: string) => {
      if (cmd === "settings_is_minimized") return Promise.reject(new Error("unavailable"));
      if (cmd === "get_health") return Promise.resolve(dump);
      return Promise.resolve(null);
    });
    h2.app.start();
    await drainMicrotasks();
    expect(h2.invoke).toHaveBeenCalledWith("tiles_watch", { home: true });

    // Pre-boot focus twin: OS focus firing while boot() is still awaiting get_health
    // (latestHealth === null) must NOT run focus source refreshes, paint renderUnavailable,
    // or fire view_rendered prematurely.
    const h3 = await setupHarness("settings");
    let resolveHealth!: (v: unknown) => void;
    h3.invoke.mockImplementation((cmd: string) => {
      if (cmd === "settings_is_minimized") return Promise.resolve(false);
      if (cmd === "get_health") {
        return new Promise((resolve) => {
          resolveHealth = resolve;
        });
      }
      if (cmd === "dashboard_hello_status") {
        return Promise.resolve({ availability: "available", enabled: false });
      }
      if (cmd === "notices_door") {
        return Promise.resolve({ state: "quiet", pending_device: [] });
      }
      return Promise.resolve(null);
    });
    h3.app.start();
    await drainMicrotasks(5);
    h3.invoke.mockClear();
    window.dispatchEvent(new Event("focus"));
    h3.emit("tauri://focus");
    await drainMicrotasks();
    expect(h3.invoke).not.toHaveBeenCalledWith("dashboard_hello_status");
    expect(h3.invoke).not.toHaveBeenCalledWith("notices_door");
    expect(h3.invoke).not.toHaveBeenCalledWith("view_rendered");
    expect(document.getElementById("app")?.children).toHaveLength(0);
    resolveHealth(dump);
    await drainMicrotasks();

    // In-flight refreshHello / refreshNotices resolving AFTER minimize must NOT bypass the
    // minimized DOM gate or wipe a latched forced rerender queued by health://changed.
    let resolveInFlightHello!: (v: unknown) => void;
    let resolveInFlightNotices!: (v: unknown) => void;
    h3.invoke.mockImplementation((cmd: string) => {
      if (cmd === "dashboard_hello_status") {
        return new Promise((resolve) => {
          resolveInFlightHello = resolve;
        });
      }
      if (cmd === "notices_door") {
        return new Promise((resolve) => {
          resolveInFlightNotices = resolve;
        });
      }
      return Promise.resolve(null);
    });
    vi.advanceTimersByTime(300);
    window.dispatchEvent(new Event("focus"));
    await drainMicrotasks(5);
    const appRoot = document.getElementById("app")!;
    const stickyInput = document.createElement("input");
    stickyInput.type = "text";
    const sentinel = document.createElement("span");
    sentinel.id = "hello-notices-gate-sentinel";
    appRoot.append(stickyInput, sentinel);
    stickyInput.focus();

    h3.emit("settings://minimized", true);
    await drainMicrotasks();
    // Queue a forced rerender while minimized (handoffToggled flips homeShowsPairing).
    h3.emit(
      "health://changed",
      makePairedDesktopDump({
        setup: { ...dump.setup, handoff_id: "handoff-restore-2" },
        sync: {
          ...dump.sync,
          pairing: { ...dump.sync.pairing, phase: "not_paired", binding: "", mark: null },
        },
      }),
    );
    await drainMicrotasks();
    // Now in-flight refreshHello & refreshNotices resolve while minimized: must NOT rerender!
    resolveInFlightHello({ availability: "available", enabled: true });
    resolveInFlightNotices({ state: "quiet", pending_device: [] });
    await drainMicrotasks();
    expect(document.getElementById("hello-notices-gate-sentinel")).toBe(sentinel);

    // Restoring while stickyInput still holds focus must still execute the latched forced rerender.
    expect(document.activeElement).toBe(stickyInput);
    h3.emit("settings://minimized", false);
    await drainMicrotasks();
    expect(document.getElementById("hello-notices-gate-sentinel")).toBeNull();
  });

  it("enforces idle poll predicates and coalescing/sequencing concurrency twins for browser, discovery, and agent sessions", async () => {
    vi.useFakeTimers({
      toFake: ["setInterval", "clearInterval", "setTimeout", "clearTimeout", "Date"],
    });
    const { app, invoke, emit } = await setupHarness("settings");
    const dump = makePairedDesktopDump();
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "settings_is_minimized") return false;
      if (cmd === "get_health") return dump;
      if (cmd === "browser_status") return makeBrowserStatus();
      if (cmd === "agent_sessions_status") return makeAgentSessions();
      if (cmd === "import_discovery_state") return makeDiscoveryState();
      return null;
    });

    app.start();
    await drainMicrotasks();

    // (a) Browser idle null / idle delivery skips polling; active custody / failed delivery polls;
    // in-flight browser://changed coalesces into a follow-up fetch instead of dropping.
    app.__test__.setBrowser(null);
    invoke.mockClear();
    await app.__test__.pollBrowserStatus();
    expect(invoke).not.toHaveBeenCalledWith("browser_status");

    app.__test__.setBrowser(makeBrowserStatus({ delivery: "unknown" }));
    await app.__test__.pollBrowserStatus();
    expect(invoke).not.toHaveBeenCalledWith("browser_status");

    app.__test__.setBrowser(makeBrowserStatus({ delivery: "failed" }));
    await app.__test__.pollBrowserStatus();
    expect(invoke).toHaveBeenCalledWith("browser_status");

    invoke.mockClear();
    app.__test__.setBrowser(makeBrowserStatus({ delivery: "kept_locally" }));
    await app.__test__.pollBrowserStatus();
    expect(invoke).toHaveBeenCalledWith("browser_status");

    // Start with browsers unconfigured (pane shows "ready to set up", tile absent) ->
    // browser://changed arrives mid-fetch, coalesces into a second fetch with connected chrome,
    // and the browsers tile appears with word "on".
    app.__test__.setBrowser(makeBrowserStatus());
    app.__test__.openDeskSource("browsers");
    expect(document.querySelector('[data-tile="browsers"]')).toBeNull();
    expect(document.querySelector(".desk-pane .desk-verdict .desk-tile-word")?.textContent).toBe(
      "ready to set up",
    );

    let resolveFirstBrowser!: (v: unknown) => void;
    let browserCalls = 0;
    invoke.mockImplementation((cmd: string) => {
      if (cmd === "browser_status") {
        browserCalls += 1;
        if (browserCalls === 1) {
          return new Promise((resolve) => {
            resolveFirstBrowser = resolve;
          });
        }
        return Promise.resolve(
          makeBrowserStatus({
            connected: [{ brand: "chrome", connected_at_ms: 1000 }],
          }),
        );
      }
      return Promise.resolve(null);
    });
    const firstFetch = app.__test__.refreshBrowserStatus();
    // Push arrives mid-fetch -> must coalesce into a second fetch once the first completes.
    emit("browser://changed");
    resolveFirstBrowser(makeBrowserStatus());
    await firstFetch;
    await drainMicrotasks();
    expect(browserCalls).toBe(2);
    expect(document.querySelector('[data-tile="browsers"] .desk-tile-word')?.textContent).toBe("on");

    // (b) Discovery & Takeout Photos idle/active predicates + discoveryEnterInFlight:
    let takeoutPhase: Record<string, unknown> = { kind: "preparing", items: [] };
    let resolveEnter: ((v: unknown) => void) | null = null;
    invoke.mockImplementation((cmd: string) => {
      if (cmd === "import_discovery_state") return Promise.resolve(makeDiscoveryState());
      if (cmd === "takeout_photos_state") {
        return Promise.resolve({
          service_available: true,
          availability: "ready",
          destination_mark: null,
          phase: takeoutPhase,
        });
      }
      if (cmd === "import_discovery_action") {
        return new Promise((resolve) => {
          resolveEnter = resolve;
        });
      }
      return Promise.resolve(null);
    });
    app.__test__.setImportDiscovery(makeDiscoveryState());
    // Sync takeout_photos_state -> "preparing" (idle) via push.
    emit("import-discovery://changed");
    await drainMicrotasks();
    expect(invoke).toHaveBeenCalledWith("import_discovery_state");
    expect(invoke).toHaveBeenCalledWith("takeout_photos_state");

    invoke.mockClear();
    await app.__test__.pollImportDiscoveryStatus();
    expect(invoke).not.toHaveBeenCalledWith("import_discovery_state");

    // Takeout Photos "scanning" and "transferring" are active -> poll fires.
    for (const activePhase of [
      { kind: "scanning", stage: "reading_local" },
      { kind: "transferring", chosen_total: 4, pending_to_deliver: 2 },
    ]) {
      takeoutPhase = activePhase;
      emit("import-discovery://changed");
      await drainMicrotasks();
      invoke.mockClear();
      await app.__test__.pollImportDiscoveryStatus();
      expect(invoke).toHaveBeenCalledWith("import_discovery_state");
    }

    // Back to idle "preparing"; test discoveryEnterInFlight keeps polling active while enter runs.
    takeoutPhase = { kind: "preparing", items: [] };
    emit("import-discovery://changed");
    await drainMicrotasks();
    app.__test__.setDeskRow("home");
    app.__test__.openDeskSource("import");
    await drainMicrotasks();
    // Enter RPC is pending -> discoveryEnterInFlight === true -> poll must fire.
    expect(resolveEnter).not.toBeNull();
    invoke.mockClear();
    await app.__test__.pollImportDiscoveryStatus();
    expect(invoke).toHaveBeenCalledWith("import_discovery_state");
    resolveEnter!(makeDiscoveryState());
    resolveEnter = null;
    await drainMicrotasks();

    // (c) Agent sessions: detected=true but off skips polling; enabled/busy/pending/error/rpcError polls;
    // openDeskSource refreshes; in-flight status fetch cannot clobber a newer action result or error.
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "agent_sessions_status") return makeAgentSessions();
      return null;
    });
    app.__test__.setAgentSessions(makeAgentSessions());
    invoke.mockClear();
    await app.__test__.pollAgentSessionsStatus();
    expect(invoke).not.toHaveBeenCalledWith("agent_sessions_status");

    for (const activeState of [
      { detected: true, enabled: true, pending: 0, busy: false, error: false },
      { detected: true, enabled: false, pending: 0, busy: true, error: false },
      { detected: true, enabled: false, pending: 2, busy: false, error: false },
      { detected: true, enabled: false, pending: 0, busy: false, error: true },
    ]) {
      app.__test__.setAgentSessions(makeAgentSessions({ claude_code: activeState }));
      invoke.mockClear();
      await app.__test__.pollAgentSessionsStatus();
      expect(invoke).toHaveBeenCalledWith("agent_sessions_status");
    }

    // openDeskSource("addMore" | "claude_code" | "codex") triggers refreshAgentSessionsStatus.
    for (const target of ["addMore", "claude_code", "codex"] as const) {
      invoke.mockClear();
      app.__test__.openDeskSource(target);
      await drainMicrotasks();
      expect(invoke).toHaveBeenCalledWith("agent_sessions_status");
    }

    // Concurrency twin 1: refreshAgentSessionsStatus started BEFORE agent_sessions_set succeeds
    // with enabled: true must NOT overwrite latestAgentSessions when the stale read resolves
    // (even while agent_sessions_set is still pending, proving entry seq bump).
    app.__test__.setAgentSessions(makeAgentSessions());
    app.__test__.openDeskSource("claude_code");
    await drainMicrotasks();

    let resolvePreRead!: (v: unknown) => void;
    let resolveEnableAction!: (v: unknown) => void;
    invoke.mockImplementation((cmd: string) => {
      if (cmd === "agent_sessions_status") {
        return new Promise((resolve) => {
          resolvePreRead = resolve;
        });
      }
      if (cmd === "agent_sessions_set") {
        return new Promise((resolve) => {
          resolveEnableAction = resolve;
        });
      }
      return Promise.resolve(null);
    });

    const preActionRead = app.__test__.refreshAgentSessionsStatus();
    const enableBtn = document.querySelector<HTMLButtonElement>(
      '[data-agent-page="claude_code"] button',
    );
    expect(enableBtn).not.toBeNull();
    enableBtn!.click();
    await drainMicrotasks(5);

    // Resolve stale pre-action read WHILE agent_sessions_set is still pending with a conflicting
    // payload (enabled: false, pending: 99) -> entry seq bump MUST discard it immediately!
    resolvePreRead(
      makeAgentSessions({
        claude_code: { detected: true, enabled: false, pending: 99, busy: false, error: false },
      }),
    );
    await preActionRead;
    await drainMicrotasks(5);
    expect(document.body.textContent).not.toContain("99");

    const enabledPayload = makeAgentSessions({
      claude_code: { detected: true, enabled: true, pending: 0, busy: false, error: false },
    });
    resolveEnableAction(enabledPayload);
    await drainMicrotasks();
    // Enabled state must survive: pollAgentSessionsStatus stays active because enabled === true.
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "agent_sessions_status") return enabledPayload;
      return null;
    });
    invoke.mockClear();
    await app.__test__.pollAgentSessionsStatus();
    expect(invoke).toHaveBeenCalledWith("agent_sessions_status");

    // Concurrency twin 2: refreshAgentSessionsStatus started WHILE agent_sessions_set is in flight
    // (same entry seq) must NOT overwrite/clear the action's RPC error when the action rejects
    // and the stale read resolves afterward (proving finally seq bump).
    app.__test__.setAgentSessions(makeAgentSessions());
    app.__test__.rerender();
    await drainMicrotasks();

    let rejectAction!: (e: Error) => void;
    let resolveMidFlightRead!: (v: unknown) => void;
    invoke.mockImplementation((cmd: string) => {
      if (cmd === "agent_sessions_status") {
        return new Promise((resolve) => {
          resolveMidFlightRead = resolve;
        });
      }
      if (cmd === "agent_sessions_set") {
        return new Promise((_, reject) => {
          rejectAction = reject;
        });
      }
      return Promise.resolve(null);
    });

    const actionBtn = document.querySelector<HTMLButtonElement>(
      '[data-agent-page="claude_code"] button',
    );
    expect(actionBtn).not.toBeNull();
    actionBtn!.click();
    await drainMicrotasks(5);
    // Start status read WHILE agent_sessions_set is still in flight (captures same entry seq).
    const midFlightRead = app.__test__.refreshAgentSessionsStatus();
    // Action now fails -> sets agentSessionsRpcError and bumps seq in finally.
    rejectAction(new Error("action failed"));
    await drainMicrotasks();
    expect(document.querySelector('[data-agent-trouble="claude_code"]')).not.toBeNull();
    resolveMidFlightRead(makeAgentSessions());
    await midFlightRead;
    await drainMicrotasks();
    // Stale mid-flight read must NOT have cleared the trouble state.
    expect(document.querySelector('[data-agent-trouble="claude_code"]')).not.toBeNull();

    // And while agentSessionsRpcError is set, pollAgentSessionsStatus stays active.
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "agent_sessions_status") return makeAgentSessions();
      return null;
    });
    invoke.mockClear();
    await app.__test__.pollAgentSessionsStatus();
    expect(invoke).toHaveBeenCalledWith("agent_sessions_status");
  });

  it("deduplicates back-to-back window.focus + tauri://focus within 250ms, invokes 0 import_reconcile, and allows fresh focus after 250ms", async () => {
    vi.useFakeTimers({
      toFake: ["setInterval", "clearInterval", "setTimeout", "clearTimeout", "Date"],
    });
    const { app, invoke, emit } = await setupHarness("settings");
    const dump = makePairedDesktopDump();
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "settings_is_minimized") return false;
      if (cmd === "get_health") return dump;
      return null;
    });

    app.start();
    await drainMicrotasks();
    invoke.mockClear();

    window.dispatchEvent(new Event("focus"));
    emit("tauri://focus");
    await drainMicrotasks();

    const burstCmds = invoke.mock.calls.map(([cmd]) => cmd);
    expect(burstCmds.filter((c) => c === "import_reconcile")).toHaveLength(0);
    expect(burstCmds.filter((c) => c === "dashboard_hello_status")).toHaveLength(1);
    expect(burstCmds.filter((c) => c === "notices_door")).toHaveLength(1);
    expect(burstCmds.filter((c) => c === "known_sources")).toHaveLength(1);
    expect(burstCmds.filter((c) => c === "sources_catalog")).toHaveLength(1);
    expect(burstCmds.filter((c) => c === "import_discovery_state")).toHaveLength(1);
    expect(burstCmds.filter((c) => c === "agent_sessions_status")).toHaveLength(1);
    expect(burstCmds.filter((c) => c === "take_pairing_prompt")).toHaveLength(1);
    expect(burstCmds.filter((c) => c === "tiles_watch")).toHaveLength(1);

    // Proof window reactivation: blur -> focus inside the 250 ms coalescing window
    // MUST still reactivate setProofWindowActive(true) (set_proof_consumer) even while
    // focus refreshes remain coalesced.
    const proofDump = makePairedDesktopDump({
      setup: { ...dump.setup, wizard: "screen", screen: true },
    });
    app.__test__.setHealth(proofDump);
    app.__test__.rerender();
    await drainMicrotasks();
    invoke.mockClear();
    window.dispatchEvent(new Event("blur"));
    await drainMicrotasks();
    expect(invoke).toHaveBeenCalledWith("set_proof_consumer", { source: null });
    invoke.mockClear();
    window.dispatchEvent(new Event("focus"));
    await drainMicrotasks();
    expect(invoke).toHaveBeenCalledWith("set_proof_consumer", { source: "screen" });
    expect(invoke).not.toHaveBeenCalledWith("sources_catalog");
    app.__test__.setHealth(dump);

    // After 250 ms coalescing window, a fresh focus refreshes again.
    invoke.mockClear();
    vi.advanceTimersByTime(260);
    window.dispatchEvent(new Event("focus"));
    await drainMicrotasks();
    expect(invoke).toHaveBeenCalledWith("sources_catalog");
    expect(invoke).toHaveBeenCalledWith("agent_sessions_status");
    expect(invoke).not.toHaveBeenCalledWith("import_reconcile");

    // Unpaired focus twin: pairing_prefill runs once per focus burst (deduped across window.focus + tauri://focus).
    const unpaired = makePairedDesktopDump({
      sync: {
        ...dump.sync,
        pairing: { ...dump.sync.pairing, phase: "not_paired", binding: "", mark: null },
      },
    });
    app.__test__.setHealth(unpaired);
    vi.advanceTimersByTime(260);
    invoke.mockClear();
    window.dispatchEvent(new Event("focus"));
    emit("tauri://focus");
    await drainMicrotasks();
    expect(invoke.mock.calls.filter(([c]) => c === "pairing_prefill")).toHaveLength(1);
  });

  it("caches SVG templates and sanitized mark descriptors with clone isolation, XSS protection, and 64-entry cap", async () => {
    vi.resetModules();
    const parseSpy = vi.spyOn(DOMParser.prototype, "parseFromString");
    const { glyph, catalogGlyph } = await import("../src/shell/glyphs");
    const { renderMarkCard } = await import("../src/mark");

    // Repeated glyph() parses once and returns distinct cloned SVGElements.
    const g1 = glyph("home");
    const g2 = glyph("home");
    expect(g1).not.toBe(g2);
    expect(g1.outerHTML).toBe(g2.outerHTML);
    expect(parseSpy).toHaveBeenCalledTimes(1);

    // Unknown catalogGlyph keys share the "file-text" cache entry (only 1 parse total).
    parseSpy.mockClear();
    const c1 = catalogGlyph("does-not-exist-a");
    const c2 = catalogGlyph("does-not-exist-b");
    const c3 = catalogGlyph("file-text");
    expect(c1).not.toBe(c2);
    expect(c2).not.toBe(c3);
    expect(c1.outerHTML).toBe(c3.outerHTML);
    expect(parseSpy).toHaveBeenCalledTimes(1);

    // mark.ts: caches descriptors across distinct stroke colors, strips XSS tags/attrs,
    // and enforces the 64-entry cache cap.
    parseSpy.mockClear();
    const dirtySvg =
      '<path d="M4 12h16" onclick="alert(1)"/><script>alert(2)</script><circle cx="12" cy="12" r="4" onload="bad()"/>';
    const cardA = renderMarkCard(
      {
        icon1: { name: "a", svg: dirtySvg, color: { name: "red", hex: "#ef4444" }, rot: 0 },
        icon2: { name: "b", svg: dirtySvg, color: { name: "blue", hex: "#3b82f6" }, rot: 45 },
        words: ["first", "second"],
      },
      "generic",
    );
    // Displayable check + both chips share the single cached parse of dirtySvg.
    expect(parseSpy).toHaveBeenCalledTimes(1);
    const svgs = [...cardA.querySelectorAll("svg")];
    expect(svgs).toHaveLength(2);
    expect(svgs[0].getAttribute("stroke")).toBe("#ef4444");
    expect(svgs[1].getAttribute("stroke")).toBe("#3b82f6");
    expect(cardA.querySelector("script")).toBeNull();
    expect(cardA.innerHTML).not.toContain("onclick");
    expect(cardA.innerHTML).not.toContain("onload");

    // Fill cache past 64 unique SVGs: the oldest entry (dirtySvg) is evicted and reparsed on reuse.
    parseSpy.mockClear();
    for (let i = 1; i <= 65; i += 1) {
      const uniqueSvg = `<circle cx="12" cy="12" r="${i}"/>`;
      renderMarkCard(
        {
          icon1: { name: "x", svg: uniqueSvg, color: { name: "c", hex: "#111111" }, rot: 0 },
          icon2: { name: "y", svg: uniqueSvg, color: { name: "d", hex: "#222222" }, rot: 0 },
          words: ["one", "two"],
        },
        "generic",
      );
    }
    expect(parseSpy).toHaveBeenCalledTimes(65);

    parseSpy.mockClear();
    renderMarkCard(
      {
        icon1: { name: "a", svg: dirtySvg, color: { name: "red", hex: "#ef4444" }, rot: 0 },
        icon2: { name: "b", svg: dirtySvg, color: { name: "blue", hex: "#3b82f6" }, rot: 45 },
        words: ["first", "second"],
      },
      "generic",
    );
    expect(parseSpy).toHaveBeenCalledTimes(1);
  });
});
