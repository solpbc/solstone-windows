// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

// An owner who starts without a journal keeps what is captured on this PC. Home
// has to say how much is waiting there, and keep saying it as segments seal.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { t } from "../src/i18n";
import { flushAnimationFrames } from "./setup";
import { notPairedDump, pairedWithMarkDump, sampleMarkSpec } from "./fixtures";

type Listener = (event: { payload: unknown }) => void;

function unpairedHome(pending: number) {
  const dump = notPairedDump();
  return {
    ...dump,
    sync: {
      ...dump.sync,
      imports_waiting: 0,
      other_waiting: 0,
      upload: { ...dump.sync.upload, pending_segments: pending, uploaded_segments: 0 },
      waiting_sources: pending > 0 ? ["screen"] : [],
    },
    setup: {
      sequence_enabled: true,
      mic: false,
      system_audio: false,
      screen: true,
      start_at_login: false,
      wizard: "done",
      notice_dismissed: true,
      desktop_activity: true,
      desktop_activity_allowed: true,
      desktop_activity_through_pause: false,
      desktop_activity_window_titles: true,
      desktop_activity_page_addresses: true,
    },
  };
}

describe("home before a journal is connected", () => {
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
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  it("shows what is waiting on this PC once a segment is kept", async () => {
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
    let keptBytes = 0;
    invoke.mockImplementation((cmd) => {
      switch (cmd) {
        case "get_health":
          return Promise.resolve(unpairedHome(0));
        case "storage_info":
          return Promise.resolve({ root: "C:\\segments", bytes: keptBytes });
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
    flushAnimationFrames();
    expect(app.__test__.getDesk()).toEqual({ row: "home", pane: "status" });
    const home = () => document.querySelector(".desk-shell")?.textContent ?? "";
    const keptValue = () => {
      const label = Array.from(document.querySelectorAll(".desk-shell *")).find(
        (el) => el.children.length === 0 && el.textContent === t("windows.ui.keptonthispc"),
      );
      return label?.parentElement?.textContent?.replace(t("windows.ui.keptonthispc"), "") ?? null;
    };
    const storageReads = () => invoke.mock.calls.filter(([cmd]) => cmd === "storage_info").length;
    const oneWaiting = t("windows.local.waiting", { count: 1, display: "1" });

    const stage = () => document.querySelector<HTMLElement>("[data-home-journal]")?.dataset.homeJournal ?? null;

    // At 0 waiting, wide unpaired Home invites a journal, with no bottom
    // journal pill and no "kept on this PC: nothing yet".
    expect(stage()).toBe("invite");
    expect(document.querySelector(".desk-journal")).toBeNull();
    expect(home()).toContain(t("windows.local.home"));
    expect(home()).toContain(t("windows.local.create"));
    expect(home()).toContain(t("windows.local.existing"));
    expect(home()).not.toContain(oneWaiting);
    expect(keptValue()).toBeNull();

    // Clicking the "on this device" pill switches to Status even at 0 waiting,
    // omitting empty status column headers and empty "your journal" facts section.
    document.querySelector<HTMLButtonElement>(".desk-pill")!.click();
    flushAnimationFrames();
    expect(stage()).toBeNull();
    expect(document.querySelector(".desk-status-labels")).toBeNull();
    expect(document.querySelector(".desk-journal-facts")).toBeNull();
    expect(keptValue()).toBeNull();

    // Returning Home restores the invitation at 0 waiting.
    const homeRail = Array.from(document.querySelectorAll<HTMLButtonElement>(".settings-nav-item")).find(
      (btn) => btn.textContent === t("windows.ui.home"),
    )!;
    homeRail.click();
    flushAnimationFrames();
    expect(stage()).toBe("invite");
    const readsAtBoot = storageReads();

    // A segment seals while the window stays open: the pane names what waits and
    // where it came from, still with the button. Status keeps the size.
    keptBytes = 44_852;
    listeners.get("health://changed")!({ payload: unpairedHome(1) });
    await vi.runAllTimersAsync();
    flushAnimationFrames();

    expect(storageReads()).toBe(readsAtBoot + 1);
    expect(stage()).toBe("waiting");
    expect(home()).toContain(oneWaiting);
    expect(home()).toContain(t("windows.local.homewaiting", { count: 1, display: "1" }));
    expect(home()).toContain(t("windows.local.homewaitingline"));
    expect(document.querySelector('.desk-doors [data-waiting-source="screen"]')).not.toBeNull();
    expect(document.querySelector('.desk-doors [data-choice="create"]')).not.toBeNull();
    document.querySelector<HTMLButtonElement>(".desk-pill")!.click();
    flushAnimationFrames();
    expect(stage()).toBeNull();
    expect(home()).toContain(t("windows.local.wait"));
    expect(home()).not.toContain(t("windows.local.incomplete"));
    expect(keptValue()).toBe(t("windows.ui.arg0kb", { arg0: "44" }));
    expect(document.querySelector(".desk-journal")).toBeNull();
  });

  async function openHome(first: unknown) {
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
    invoke.mockImplementation((cmd) => {
      if (cmd === "get_health") return Promise.resolve(first);
      if (cmd === "storage_info") return Promise.resolve({ root: "C:\\segments", bytes: 1_000 });
      if (cmd === "list_running_apps" || cmd === "list_mic_devices") return Promise.resolve([]);
      return Promise.resolve(null);
    });
    const app = await import("../src/main");
    app.start();
    await vi.runAllTimersAsync();
    flushAnimationFrames();
    return {
      app,
      invoke,
      async health(payload: unknown) {
        listeners.get("health://changed")!({ payload });
        await vi.runAllTimersAsync();
        flushAnimationFrames();
      },
    };
  }

  const stage = () => document.querySelector<HTMLElement>("[data-home-journal]")?.dataset.homeJournal ?? null;

  it("keeps the invitation while the first memory is still being taken in", async () => {
    const { health } = await openHome(unpairedHome(0));
    expect(stage()).toBe("invite");
    const unread = unpairedHome(0);
    await health({ ...unread, sync: { ...unread.sync, other_waiting: null } });
    expect(stage()).toBeNull();
  });

  function pairedHome(pending: number, link: string) {
    const dump = pairedWithMarkDump();
    const local = unpairedHome(pending);
    return {
      ...local,
      sync: {
        ...local.sync,
        ...dump.sync,
        imports_waiting: 0,
        other_waiting: 0,
        journal_link: link,
        upload: { ...dump.sync.upload, pending_segments: pending, uploaded_segments: 0 },
        waiting_sources: pending > 0 ? ["screen"] : [],
      },
    };
  }

  it("follows the first journal from connected to nothing waiting, then steps aside", async () => {
    const { invoke, health } = await openHome(unpairedHome(4));
    expect(stage()).toBe("waiting");

    await health(pairedHome(4, "connected"));
    expect(["connected", "filling"]).toContain(stage());
    expect(document.querySelector(".desk-doors")!.textContent).toContain(
      t("windows.local.homeleft", { count: 4, display: "4" }),
    );

    await health(pairedHome(1, "connected"));
    expect(document.querySelector<HTMLProgressElement>(".desk-journal-progress")!.value).toBe(3);

    await health(pairedHome(0, "connected"));
    expect(stage()).toBe("connected");
    expect(document.querySelector(".desk-doors")!.textContent).toContain(t("windows.local.homeconnected"));
    expect(document.querySelector(".desk-journal-progress")).toBeNull();

    document.querySelector<HTMLButtonElement>('.desk-doors [data-choice="open"]')!.click();
    await vi.runAllTimersAsync();
    flushAnimationFrames();
    expect(invoke.mock.calls.some(([cmd]) => cmd === "open_journal")).toBe(true);
    expect(stage()).toBeNull();
  });

  it.each(["the close button", "Escape"])("closes the first journal's pane with %s and moves to status", async (how) => {
    const { health } = await openHome(unpairedHome(4));
    const escape = () => document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    escape();
    flushAnimationFrames();
    expect(stage()).toBe("waiting");

    await health(pairedHome(4, "connected"));
    expect(stage()).not.toBeNull();
    if (how === "Escape") escape();
    else document.querySelector<HTMLButtonElement>(".desk-close")!.click();
    flushAnimationFrames();
    expect(stage()).toBeNull();
    expect(document.activeElement?.classList.contains("desk-pane-title")).toBe(true);

    await health(pairedHome(3, "connected"));
    expect(stage()).toBeNull();
  });

  it("follows the first journal when the window opens on the setup it was handed", async () => {
    const handed = unpairedHome(4);
    const { health } = await openHome({ ...handed, setup: { ...handed.setup, handoff_id: "h1" } });
    expect(stage()).toBeNull();
    const pairing = pairedHome(6, "connecting");
    await health({ ...pairing, sync: { ...pairing.sync, pairing: { ...pairing.sync.pairing, phase: "pairing" } } });
    await health(pairedHome(6, "connected"));
    expect(document.querySelector(".desk-doors")!.textContent).toContain(
      t("windows.local.homeleft", { count: 6, display: "6" }),
    );
  });

  // What the app reports once the link setup handed over is connected and its journal is still to open.
  function connectedFromSetup(pending: number, setup: Record<string, unknown> = {}) {
    const dump = pairedHome(pending, "connected");
    return {
      ...dump,
      setup: { ...dump.setup, handoff_id: "h1", handoff_revision: 1, handoff_expired: false, handoff_new_connection: false, ...setup },
      sync: { ...dump.sync, pairing: { ...dump.sync.pairing, binding: "first", setup_browser_ready: true } },
    };
  }

  function handedOver(pending: number) {
    const dump = unpairedHome(pending);
    return { ...dump, setup: { ...dump.setup, handoff_id: "h1", handoff_revision: 1, handoff_expired: false, handoff_new_connection: true } };
  }

  it("follows the first journal connected with the link setup handed over, and opening it finishes setup", async () => {
    const { invoke, health } = await openHome(handedOver(4));
    expect(stage()).toBeNull();

    await health(connectedFromSetup(4));
    expect(["connected", "filling"]).toContain(stage());
    await health(connectedFromSetup(0));
    expect(stage()).toBe("connected");

    document.querySelector<HTMLButtonElement>('.desk-doors [data-choice="open"]')!.click();
    await vi.runAllTimersAsync();
    expect(invoke).toHaveBeenCalledWith("open_setup_journal", { binding: "first" });
    expect(invoke.mock.calls.some(([cmd]) => cmd === "open_journal")).toBe(false);
  });

  it.each(["when nothing was waiting for it", "after the app restarts"])("offers to open that journal %s", async (when) => {
    const restarted = when === "after the app restarts";
    const { invoke, health } = await openHome(restarted ? connectedFromSetup(0) : handedOver(0));
    if (!restarted) await health(connectedFromSetup(0));
    expect(stage()).toBe("connected");

    await health(connectedFromSetup(1));
    expect(stage()).toBeNull();
    expect(document.querySelector(".desk-journal-facts")).not.toBeNull();
    await health(connectedFromSetup(0));
    expect(stage()).toBeNull();
    expect(invoke.mock.calls.some(([cmd]) => cmd === "open_setup_journal")).toBe(false);
  });

  it("gives home back to the pill and the home button once that journal is connected", async () => {
    const { health } = await openHome(handedOver(4));
    await health(connectedFromSetup(4));
    document.querySelector<HTMLButtonElement>(".desk-pill")!.click();
    flushAnimationFrames();
    expect(stage()).toBeNull();
    expect(document.querySelector(".desk-journal-facts")).not.toBeNull();
  });

  it.each([
    ["a link for another connection", { handoff_id: "h2", handoff_new_connection: true }],
    ["a rejected link", { native_handoff_rejected: true }],
    ["a link waiting its turn", { handoff_deferred: true }],
  ])("keeps the pairing page for %s after the first journal connects", async (_what, setup) => {
    const { health } = await openHome(handedOver(4));
    await health(connectedFromSetup(4, setup));
    expect(stage()).toBeNull();
    expect(document.querySelector('[data-automation-id="settings.setup.browserJournal"]')).not.toBeNull();
  });

  it("keeps the pairing page while it asks whether this PC replaces another device", async () => {
    const { invoke, health } = await openHome(handedOver(4));
    const answer = invoke.getMockImplementation()!;
    let offer = true;
    invoke.mockImplementation((cmd, args) => cmd === "pairing_migration_state"
      ? Promise.resolve({ migration: { phase: "offered", revision: 1, offer_available: offer, offer_binding: "first" }, issue: null })
      : answer(cmd, args));
    await health(connectedFromSetup(4));
    vi.advanceTimersByTime(6_000);
    await health(connectedFromSetup(4));
    expect(stage()).toBeNull();
    expect(document.querySelector('[data-migration-key="migration.replace_offer.title"]')).not.toBeNull();

    offer = false;
    vi.advanceTimersByTime(6_000);
    await health(connectedFromSetup(4));
    expect(["connected", "filling"]).toContain(stage());
  });

  it("shows the first journal's pane even if status was open before it connected", async () => {
    const { health } = await openHome(unpairedHome(4));
    document.querySelector<HTMLButtonElement>(".desk-pill")!.click();
    flushAnimationFrames();
    expect(stage()).toBeNull();
    await health(pairedHome(4, "connected"));
    expect(stage()).not.toBeNull();
  });

  it("stays out of the way on a PC that opened already paired", async () => {
    const { health } = await openHome(pairedHome(4, "connected"));
    expect(stage()).toBeNull();
    await health(pairedHome(0, "connected"));
    expect(stage()).toBeNull();
  });

  const found = { instance_id: "journal-instance", mark: sampleMarkSpec("piano", "key") };
  const choices = () => [...document.querySelectorAll<HTMLElement>(".desk-shell [data-choice]")].map((node) => node.dataset.choice);

  async function findJournal(openHomeResult: Awaited<ReturnType<typeof openHome>>, journal: typeof found | null) {
    const { app, invoke } = openHomeResult;
    const answer = invoke.getMockImplementation()!;
    invoke.mockImplementation((cmd, args) => cmd === "find_local_journal" ? Promise.resolve(journal) : answer(cmd, args));
    vi.advanceTimersByTime(4_000);
    app.__test__.lookForFoundJournal();
    await vi.runAllTimersAsync();
    flushAnimationFrames();
  }

  it("offers the journal already on this PC instead of creating one, and keeps the count", async () => {
    const opened = await openHome(unpairedHome(3));
    expect(choices()).toEqual(["create", "connect"]);

    await findJournal(opened, found);
    expect(choices()).toEqual(["found"]);
    expect(document.querySelector(".desk-doors")!.textContent).toContain(
      t("windows.local.homewaiting", { count: 3, display: "3" }),
    );

    await findJournal(opened, null);
    expect(choices()).toEqual(["create", "connect"]);

    await findJournal(opened, found);
    document.querySelector<HTMLButtonElement>('[data-choice="found"]')!.click();
    flushAnimationFrames();
    expect(document.querySelector('[data-automation-id="settings.pairing.foundConnect"]')).not.toBeNull();
    expect(opened.invoke.mock.calls.some(([cmd]) => cmd === "open_journal_setup" || cmd === "connect_found_journal")).toBe(false);
  });

  it("offers that journal beside a setup link that has run out", async () => {
    const handed = handedOver(3);
    const opened = await openHome({ ...handed, setup: { ...handed.setup, handoff_expired: true } });
    await findJournal(opened, found);
    expect(stage()).toBeNull();
    expect(document.querySelector('[data-automation-id="settings.pairing.foundConnect"]')).not.toBeNull();
  });

  it("leaves home alone once a journal is connected", async () => {
    const opened = await openHome(pairedHome(3, "connected"));
    await findJournal(opened, found);
    expect(opened.invoke.mock.calls.some(([cmd]) => cmd === "find_local_journal")).toBe(false);
    expect(choices()).not.toContain("found");
  });

  it.each([0, 2])("offers the journal already on this PC once at phone width with %i waiting", async (waiting) => {
    const width = window.innerWidth;
    try {
      Object.defineProperty(window, "innerWidth", { value: 420, configurable: true, writable: true });
      await findJournal(await openHome(unpairedHome(waiting)), found);
      const deck = [...document.querySelectorAll<HTMLElement>(".desk-deck [data-choice]")];
      expect(deck.map((node) => node.dataset.choice)).toEqual(["found"]);
    } finally {
      Object.defineProperty(window, "innerWidth", { value: width, configurable: true, writable: true });
    }
  });

  it("makes the case in one row above the tiles at phone width", async () => {
    const width = window.innerWidth;
    try {
      Object.defineProperty(window, "innerWidth", { value: 420, configurable: true, writable: true });
      await openHome(unpairedHome(2));
      const row = document.querySelector<HTMLElement>(".desk-deck .desk-journal-waiting")!;
      expect(row.textContent).toContain(t("windows.local.homewaiting", { count: 2, display: "2" }));
      expect(row.nextElementSibling?.classList.contains("desk-grid")).toBe(true);
      const choices = [...document.querySelectorAll<HTMLElement>(".desk-deck [data-choice]")];
      expect(choices.map((node) => node.dataset.choice)).toEqual(["create", "connect"]);
    } finally {
      Object.defineProperty(window, "innerWidth", { value: width, configurable: true, writable: true });
    }
  });
});
