// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
// @vitest-environment jsdom

import "./setup";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";

import * as app from "../src/main";
import { observingDump, sampleMarkSpec } from "./fixtures";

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

function mountGlowSettings(overrides: Parameters<typeof sampleGlowView>[0] = {}) {
  const dump = pairedDeskDump();
  app.__test__.setHealth(dump);
  app.__test__.setGlow(sampleGlowView(overrides), {
    devices: [{ id: "mic-1", name: "USB Microphone" }],
    denied: false,
  });
  app.__test__.setDeskRow("glow");
  app.__test__.rerender();
}

describe("Glow settings behavior", () => {
  beforeEach(() => {
    document.body.innerHTML = '<div id="app"></div>';
    invokeMock.mockReset();
    invokeMock.mockResolvedValue(null);
    app.__test__.reset();
    app.__test__.setRoot(document.querySelector("#app") as HTMLDivElement);
    app.__test__.setLabel("settings");
    Object.defineProperty(window, "innerWidth", { value: 1180, writable: true, configurable: true });
  });

  it("enables guide replay even when Glow is not ready and opens a read-only dialog with zero glow_open IPC", () => {
    mountGlowSettings({ ready: false, network: true });

    const guideBtn = document.querySelector<HTMLButtonElement>("#glow-guide-button");
    expect(guideBtn).not.toBeNull();
    expect(guideBtn!.disabled).toBe(false);

    guideBtn!.click();
    const dialog = document.querySelector<HTMLDialogElement>("dialog.glow-guide-dialog");
    expect(dialog).not.toBeNull();
    expect(dialog!.hasAttribute("open")).toBe(true);
    expect(dialog!.querySelectorAll("li").length).toBe(2);

    const glowOpenCalls = invokeMock.mock.calls.filter(([cmd]) => cmd === "glow_open");
    expect(glowOpenCalls).toHaveLength(0);

    // Dismissing removes the dialog and returns focus to the trigger.
    dialog!.querySelector<HTMLButtonElement>(".glow-guide-cta")!.click();
    expect(document.querySelector("dialog.glow-guide-dialog")).toBeNull();
    expect(document.activeElement).toBe(guideBtn);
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
