// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

// An owner who starts without a journal keeps what is captured on this PC. Home
// has to say how much is waiting there, and keep saying it as segments seal.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { t } from "../src/i18n";
import { flushAnimationFrames } from "./setup";
import { notPairedDump } from "./fixtures";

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

    // At 0 waiting, wide unpaired Home opens to the two-door your journal pane,
    // with no bottom journal pill and no "kept on this PC: nothing yet".
    expect(document.querySelector('[data-unpaired-doors="true"]')).not.toBeNull();
    expect(document.querySelector(".desk-journal")).toBeNull();
    expect(home()).toContain(t("windows.local.wait"));
    expect(home()).toContain(t("windows.local.doorcreate"));
    expect(home()).toContain(t("windows.local.doorhaveone"));
    expect(home()).not.toContain(oneWaiting);
    expect(keptValue()).toBeNull();

    // Clicking the "on this device" pill switches to Status even at 0 waiting,
    // omitting empty status column headers and empty "your journal" facts section.
    document.querySelector<HTMLButtonElement>(".desk-pill")!.click();
    flushAnimationFrames();
    expect(document.querySelector('[data-unpaired-doors="true"]')).toBeNull();
    expect(document.querySelector(".desk-status-labels")).toBeNull();
    expect(document.querySelector(".desk-journal-facts")).toBeNull();
    expect(keptValue()).toBeNull();

    // Returning Home restores the two-door pane at 0 waiting.
    const homeRail = Array.from(document.querySelectorAll<HTMLButtonElement>(".settings-nav-item")).find(
      (btn) => btn.textContent === t("windows.ui.home"),
    )!;
    homeRail.click();
    flushAnimationFrames();
    expect(document.querySelector('[data-unpaired-doors="true"]')).not.toBeNull();
    const readsAtBoot = storageReads();

    // A segment seals while the window stays open: automatically switches to Status.
    keptBytes = 44_852;
    listeners.get("health://changed")!({ payload: unpairedHome(1) });
    await vi.runAllTimersAsync();
    flushAnimationFrames();

    expect(storageReads()).toBe(readsAtBoot + 1);
    expect(document.querySelector('[data-unpaired-doors="true"]')).toBeNull();
    expect(home()).toContain(oneWaiting);
    expect(home()).toContain(t("windows.local.wait"));
    expect(home()).not.toContain(t("windows.local.incomplete"));
    expect(keptValue()).toBe(t("windows.ui.arg0kb", { arg0: "44" }));
    expect(document.querySelector(".desk-journal")).toBeNull();
  });
});
