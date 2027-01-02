// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

// A redraw replaces every control in the window. A click only lands on a control that is still
// there when the button comes up, so a redraw in between has to wait, and never for good.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { t } from "../src/i18n";
import { automationContract } from "../src/lib/contract";
import { flushAnimationFrames } from "./setup";
import { notPairedDump, pairedWithMarkDump } from "./fixtures";

const ids = automationContract.automation_ids as Record<string, string>;

type Listener = (event: { payload: unknown }) => void;

const setup = {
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
};

function home(waiting: number, extra: Record<string, unknown> = {}) {
  const dump = notPairedDump();
  return {
    ...dump,
    sync: {
      ...dump.sync,
      imports_waiting: 0,
      other_waiting: 0,
      upload: { ...dump.sync.upload, pending_segments: waiting, uploaded_segments: 0 },
      waiting_sources: waiting > 0 ? ["screen"] : [],
    },
    setup: { ...setup, ...extra },
  };
}

function pointer(type: string, target: EventTarget, init: Record<string, unknown> = {}): void {
  const event = new Event(type, { bubbles: true, cancelable: true });
  const fields = { button: 0, buttons: type === "pointerdown" ? 1 : 0, pointerType: "mouse", ...init };
  for (const [key, value] of Object.entries(fields)) Object.defineProperty(event, key, { value });
  target.dispatchEvent(event);
}

describe("a press that has started on a control", () => {
  const listening: Array<() => void> = [];

  beforeEach(() => {
    localStorage.clear();
    vi.resetModules();
    vi.useFakeTimers({ toFake: ["setInterval", "setTimeout", "clearInterval", "clearTimeout", "Date"] });
    vi.spyOn(globalThis, "setInterval").mockImplementation(() => 0 as unknown as ReturnType<typeof setInterval>);
    for (const target of [window, document]) {
      const add = target.addEventListener.bind(target) as typeof window.addEventListener;
      vi.spyOn(target, "addEventListener").mockImplementation(((type: string, listener: EventListener, options?: boolean) => {
        listening.push(() => target.removeEventListener(type, listener, options));
        add(type, listener, options);
      }) as typeof target.addEventListener);
    }
    const rootEl = document.createElement("div");
    rootEl.id = "app";
    document.body.replaceChildren(rootEl);
  });

  afterEach(() => {
    for (const stop of listening.splice(0)) stop();
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  async function open(first: unknown, answers: Record<string, unknown> = {}) {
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
      if (cmd in answers) return Promise.resolve(answers[cmd]);
      if (cmd === "get_health") return Promise.resolve(first);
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
        // Lets every refresh answer without moving the clock.
        for (let i = 0; i < 40; i += 1) await Promise.resolve();
      },
    };
  }

  const create = () => document.querySelector<HTMLButtonElement>('.desk-doors [data-choice="create"]')!;
  const shown = (count: number) =>
    document.querySelector(".desk-doors")!.textContent!.includes(
      t("windows.local.homewaiting", { count, display: String(count) }),
    );
  const pressed = (invoke: { mock: { calls: unknown[][] } }) =>
    invoke.mock.calls.filter(([cmd]) => cmd === "open_journal_setup").length;

  it("completes when the window comes forward and redraws under it, and the redraw follows", async () => {
    const { invoke, health } = await open(home(1));
    const button = create();
    pointer("pointerdown", button);
    window.dispatchEvent(new Event("focus"));
    await health(home(2));
    expect(create()).toBe(button);
    expect(shown(1)).toBe(true);

    pointer("pointerup", button);
    button.click();
    await vi.advanceTimersByTimeAsync(1);
    expect(pressed(invoke)).toBe(1);
    expect(create()).not.toBe(button);
    expect(shown(2)).toBe(true);
  });

  it("completes on the first try when it moves focus out of the link field", async () => {
    const handed = { handoff_id: "h1", handoff_revision: 7, handoff_expired: false, handoff_new_connection: true };
    const { invoke, health } = await open(home(1, handed), { pairing_prefill: "https://go.solstone.app/p#link" });
    const field = document.querySelector<HTMLInputElement>(`[data-automation-id="${ids["settings.pairing.input"]}"]`)!;
    field.focus();
    await health(home(2, handed));
    const proceed = () =>
      document.querySelector<HTMLButtonElement>(`[data-automation-id="${ids["settings.setup.nativeConnect"]}"]`)!;
    const button = proceed();
    pointer("pointerdown", button);
    button.focus();
    await Promise.resolve();
    expect(proceed()).toBe(button);
    pointer("pointerup", button);
    button.click();
    expect(invoke).toHaveBeenCalledWith("connect_native_handoff", { handoffId: "h1", revision: 7 });
  });

  it("leaves a fold open when a redraw was waiting behind the press that opened it", async () => {
    const handed = { handoff_id: "h1", handoff_revision: 7, handoff_expired: false, handoff_new_connection: true };
    const { health } = await open(home(1, handed), { pairing_prefill: "https://go.solstone.app/p#link" });
    const guide = () => document.querySelector<HTMLDetailsElement>(".pair-guide")!;
    const before = guide();
    const summary = before.querySelector("summary")!;
    pointer("pointerdown", summary);
    await health({ ...home(2, handed), setup: { ...setup, ...handed, handoff_expired: true } });
    expect(guide()).toBe(before);
    pointer("pointerup", summary);
    // The browser opens the fold, then reports it in a task of its own, which can come after other timers.
    summary.dispatchEvent(new Event("click", { bubbles: true }));
    before.open = true;
    await vi.advanceTimersByTimeAsync(20);
    before.dispatchEvent(new Event("toggle"));
    await vi.advanceTimersByTimeAsync(1);
    expect(guide()).not.toBe(before);
    expect(guide().open).toBe(true);
  });

  it("completes on a row of a page that is updated in place", async () => {
    const paired = pairedWithMarkDump();
    const { app, health } = await open({ ...paired, setup });
    app.__test__.openDeskSource("addMore");
    flushAnimationFrames();
    const row = () => document.querySelector<HTMLButtonElement>(".desk-add-row-main")!;
    const before = row();
    pointer("pointerdown", before);
    void app.__test__.refreshSourcesCatalog(true);
    await health({ ...paired, setup });
    expect(row()).toBe(before);
    pointer("pointerup", before);
    await vi.advanceTimersByTimeAsync(1);
    expect(row()).not.toBe(before);
  });

  it.each(["touch", "pen"])("waits for the click that follows a %s", async (pointerType) => {
    const { invoke, health } = await open(home(1));
    const button = create();
    pointer("pointerdown", button, { pointerType });
    pointer("pointerup", button, { pointerType });
    await health(home(2));
    await vi.advanceTimersByTimeAsync(100);
    expect(create()).toBe(button);
    button.click();
    await vi.advanceTimersByTimeAsync(1);
    expect(pressed(invoke)).toBe(1);
    expect(shown(2)).toBe(true);
  });

  const away = () => vi.spyOn(document, "hasFocus").mockReturnValue(false);
  it.each<[string, (button: HTMLElement) => void]>([
    ["is released somewhere else", () => pointer("pointerup", document.body)],
    ["is cancelled", (button) => pointer("pointercancel", button, { pointerType: "touch" })],
    ["is a tap with no click after it", (button) => pointer("pointerup", button, { pointerType: "touch" })],
    ["loses the window", () => { away(); window.dispatchEvent(new Event("blur")); }],
    ["was released outside the window", () => pointer("pointermove", document.body)],
  ])("lets the redraw go when it %s", async (_how, end) => {
    const { invoke, health } = await open(home(1));
    const button = create();
    pointer("pointerdown", button);
    await health(home(2));
    expect(shown(1)).toBe(true);
    end(button);
    await vi.advanceTimersByTimeAsync(400);
    expect(shown(2)).toBe(true);
    await health(home(3));
    expect(shown(3)).toBe(true);
    expect(pressed(invoke)).toBe(0);
  });

  it("lets the redraw go even if nothing ever says it ended", async () => {
    const { health } = await open(home(1));
    pointer("pointerdown", create());
    await health(home(2));
    await vi.advanceTimersByTimeAsync(5_000);
    expect(shown(1)).toBe(true);
    await vi.advanceTimersByTimeAsync(6_000);
    expect(shown(2)).toBe(true);
  });

  it("keeps waiting when focus only flickers as the window comes forward", async () => {
    const { health } = await open(home(1));
    const button = create();
    vi.spyOn(document, "hasFocus").mockReturnValue(true);
    pointer("pointerdown", button);
    window.dispatchEvent(new Event("blur"));
    window.dispatchEvent(new Event("focus"));
    await health(home(2));
    await vi.advanceTimersByTimeAsync(400);
    expect(create()).toBe(button);
  });

  it("leaves a press from the keyboard, and one that isn't on a control, as they were", async () => {
    const { invoke, health } = await open(home(1));
    create().focus();
    create().dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    await health(home(2));
    expect(shown(2)).toBe(true);
    expect(document.activeElement).toBe(create());
    create().click();
    expect(pressed(invoke)).toBe(1);

    pointer("pointerdown", document.querySelector(".desk-journal-heading")!);
    await health(home(3));
    expect(shown(3)).toBe(true);
  });
});
