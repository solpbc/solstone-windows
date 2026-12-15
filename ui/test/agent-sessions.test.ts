// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
// @vitest-environment jsdom

import "./setup";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { automationContract } from "../src/lib/contract";
import * as app from "../src/main";
import { deriveAddMoreModel, type SourcesCatalogData } from "../src/shell/add-more";
import {
  agentSessionTile,
  deckTiles,
  EMPTY_AGENT_SESSION_SOURCE,
  EMPTY_AGENT_SESSIONS_STATUS,
  isAgentSessionVisible,
  partitionHomeDeck,
  settingsNavigate,
  type AgentSessionSourceStatus,
  type AgentSessionsStatus,
} from "../src/shell/derive";
import { patchDeskTile } from "../src/shell/view";
import { observingDump } from "./fixtures";

const ids = automationContract.automation_ids;
const invokeMock = vi.mocked(invoke);

function makeSource(
  overrides: Partial<AgentSessionSourceStatus> = {},
): AgentSessionSourceStatus {
  return { ...EMPTY_AGENT_SESSION_SOURCE, ...overrides };
}

function makeStatus(overrides: {
  terminal_available?: boolean;
  claude_code?: Partial<AgentSessionSourceStatus>;
  codex?: Partial<AgentSessionSourceStatus>;
} = {}): AgentSessionsStatus {
  return {
    terminal_available: overrides.terminal_available ?? false,
    claude_code: makeSource(overrides.claude_code),
    codex: makeSource(overrides.codex),
  };
}

function deskDump(appState: "idle" | "paused" = "idle") {
  const base = observingDump();
  return {
    ...base,
    app_state: appState,
    setup: {
      sequence_enabled: true,
      mic: false,
      system_audio: false,
      screen: false,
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

function renderWithStatus(
  status: AgentSessionsStatus,
  pane: "status" | "addMore" | "claude_code" | "codex" = "status",
  appState: "idle" | "paused" = "idle",
): void {
  app.__test__.setAgentSessions(status);
  app.__test__.renderSettings(deskDump(appState));
  if (pane !== "status") {
    app.__test__.openDeskSource(pane);
  }
}

describe("coding agent sources pure derivations", () => {
  it("gates visibility per agent on each of the five activity flags independently", () => {
    expect(isAgentSessionVisible(EMPTY_AGENT_SESSION_SOURCE)).toBe(false);
    expect(isAgentSessionVisible(makeSource({ detected: true }))).toBe(true);
    expect(isAgentSessionVisible(makeSource({ enabled: true }))).toBe(true);
    expect(isAgentSessionVisible(makeSource({ busy: true }))).toBe(true);
    expect(isAgentSessionVisible(makeSource({ pending: 1 }))).toBe(true);
    expect(isAgentSessionVisible(makeSource({ error: true }))).toBe(true);
    expect(isAgentSessionVisible(EMPTY_AGENT_SESSION_SOURCE, true)).toBe(true);

    const claudeOnly = deckTiles(makeStatus({ claude_code: { detected: true } }));
    expect(claudeOnly).toContain("claude_code");
    expect(claudeOnly).not.toContain("codex");

    const codexOnly = deckTiles(makeStatus({ codex: { pending: 2 } }));
    expect(codexOnly).toContain("codex");
    expect(codexOnly).not.toContain("claude_code");

    const neither = deckTiles(makeStatus());
    expect(neither).not.toContain("claude_code");
    expect(neither).not.toContain("codex");
  });

  it("ignores terminal_available on Windows and exposes no local terminal route", () => {
    const withTerminal = deckTiles(makeStatus({ terminal_available: true }));
    expect(withTerminal).not.toContain("terminal");
    expect(settingsNavigate("terminal")).toEqual({ row: "home", pane: "status" });
    expect(settingsNavigate("claude_code")).toEqual({ row: "home", pane: "claude_code" });
    expect(settingsNavigate("codex")).toEqual({ row: "home", pane: "codex" });
  });

  it("derives state words, null switch when off, disabled switch when busy, and quiet-fold promotion", () => {
    const ready = agentSessionTile({ status: makeSource({ detected: true }), appPaused: false });
    expect(ready.word).toBe("ready to set up");
    expect(ready.switchOn).toBeNull();

    const importing = agentSessionTile({ status: makeSource({ detected: true, busy: true }), appPaused: false });
    expect(importing.word).toBe("setting up");
    expect(importing.switchOn).toBeNull();
    expect(importing.switchDisabled).toBe(true);

    const waitingOnce = agentSessionTile({ status: makeSource({ detected: true, pending: 4 }), appPaused: false });
    expect(waitingOnce.word).toBe("setting up");
    expect(waitingOnce.switchOn).toBeNull();

    const running = agentSessionTile({ status: makeSource({ detected: true, enabled: true }), appPaused: false });
    expect(running.word).toBe("on");
    expect(running.switchOn).toBe(true);
    expect(running.switchDisabled).toBe(false);

    const runningBusy = agentSessionTile({
      status: makeSource({ detected: true, enabled: true, busy: true }),
      appPaused: false,
    });
    expect(runningBusy.word).toBe("on");
    expect(runningBusy.switchOn).toBe(true);
    expect(runningBusy.switchDisabled).toBe(true);

    const paused = agentSessionTile({ status: makeSource({ detected: true, enabled: true }), appPaused: true });
    expect(paused.word).toBe("paused");
    expect(paused.switchOn).toBe(true);

    const errored = agentSessionTile({
      status: makeSource({ detected: true, enabled: true, error: true }),
      appPaused: true,
    });
    expect(errored.word).toBe("needs attention");

    const part = partitionHomeDeck([
      { id: "audio", word: "off", switchOn: false },
      { id: "screen", word: "off", switchOn: false },
      { id: "browsers", word: "on", switchOn: null },
      { id: "obsidian", word: "on", switchOn: true },
      { id: "screenshots", word: "on", switchOn: true },
      { id: "claude_code", word: "ready to set up", switchOn: null },
      { id: "codex", word: "setting up", switchOn: null },
      { id: "import", word: "", switchOn: null },
      { id: "addMore", word: "", switchOn: null },
    ]);
    expect(part.inactiveBackgroundIds).toContain("claude_code");
    expect(part.visibleTiles.map((t) => t.id)).toContain("codex");
    expect(part.visibleTiles.map((t) => t.id)).not.toContain("claude_code");
  });

  it("excludes undetected local coding agents from Section 4 while keeping cross-device terminal", () => {
    const catalog: SourcesCatalogData = {
      version: 1,
      waiting: { repairs_count: 0, staged_reviews: [], active_uploads_count: 0 },
      syncs: [],
      categories: [],
      importers: [],
      devices: [
        {
          client_id: "mac-1",
          label: "Work Mac",
          platform: "macos",
          kind: "desktop",
          active_sources: ["terminal", "claude_code", "codex"],
        },
      ],
      devices_unavailable: false,
      device_sources: [
        {
          slug: "terminal",
          name: "terminal",
          description: "tmux",
          icon: "terminal",
          platforms: ["macos", "linux"],
          scope_label: "macOS & Linux",
          synonyms: ["tmux"],
          active_on: ["mac-1"],
        },
        {
          slug: "claude_code",
          name: "Claude Code",
          description: "sessions",
          icon: "code",
          platforms: ["macos", "linux"],
          scope_label: "Desktop",
          synonyms: ["claude"],
          active_on: ["mac-1"],
        },
        {
          slug: "codex",
          name: "Codex",
          description: "sessions",
          icon: "code",
          platforms: ["macos"],
          scope_label: "Desktop",
          synonyms: ["codex"],
          active_on: ["mac-1"],
        },
      ],
    };

    const model = deriveAddMoreModel({
      query: "",
      localSources: [],
      catalogStatus: "ok",
      catalog,
      selfCid: "win-1",
      paired: true,
    });
    expect(model.otherDevices.map((d) => d.slug)).toEqual(["terminal"]);
  });
});

describe("coding agent sources DOM views and IPC contract", () => {
  beforeEach(() => {
    document.body.replaceChildren();
    const root = document.createElement("div");
    root.id = "app";
    root.setAttribute("data-automation-id", ids["settings.window.root"]);
    document.body.append(root);
    app.__test__.reset();
    app.__test__.setRoot(root);
    invokeMock.mockReset();
    invokeMock.mockResolvedValue(EMPTY_AGENT_SESSIONS_STATUS);
  });

  it("omits undetected agents everywhere and does not fabricate Status rows", () => {
    renderWithStatus(makeStatus({ terminal_available: true }), "status");
    expect(document.querySelector('[data-tile="claude_code"]')).toBeNull();
    expect(document.querySelector('[data-tile="codex"]')).toBeNull();
    expect(document.querySelector('[data-tile="terminal"]')).toBeNull();
    const statusRows = [...document.querySelectorAll(".desk-status-row .desk-status-name")].map(
      (n) => n.textContent,
    );
    expect(statusRows).not.toContain("Claude Code");
    expect(statusRows).not.toContain("Codex");

    app.__test__.openDeskSource("addMore");
    expect(document.querySelector('[data-add-local="claude_code"]')).toBeNull();
    expect(document.querySelector('[data-add-local="codex"]')).toBeNull();
  });

  it("shows detected agent in + add more without a switch, dispatches keep on / import once, and picks per-agent copy keys", async () => {
    const nextEnabled = makeStatus({
      claude_code: { detected: true, enabled: true },
      codex: { detected: true },
    });
    invokeMock.mockResolvedValue(nextEnabled);

    renderWithStatus(makeStatus({ claude_code: { detected: true }, codex: { detected: true } }), "addMore");
    expect(document.querySelector('[data-tile="claude_code"]')).toBeNull();
    const claudeAddRow = document.querySelector('[data-add-local="claude_code"]') as HTMLElement;
    expect(claudeAddRow).not.toBeNull();
    expect(claudeAddRow.querySelector('input[type="checkbox"]')).toBeNull();

    app.__test__.openDeskSource("claude_code");
    expect(document.querySelector('.desk-verdict input[type="checkbox"]')).toBeNull();
    expect(document.querySelector('[data-agent-warning="claude_code"]')).not.toBeNull();
    expect(document.querySelector('[data-agent-copy-key]')?.getAttribute("data-agent-copy-key")).toBe(
      "windows.agents.claudecodebreath",
    );

    (document.querySelector('[data-agent-action="once"]') as HTMLButtonElement).click();
    await vi.waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("agent_sessions_set", {
        agent: "claude_code",
        action: "once",
      });
    });

    app.__test__.openDeskSource("codex");
    expect(document.querySelector('[data-agent-copy-key]')?.getAttribute("data-agent-copy-key")).toBe(
      "windows.agents.codexbreath",
    );
    (document.querySelector('[data-agent-action="on"]') as HTMLButtonElement).click();
    await vi.waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("agent_sessions_set", {
        agent: "codex",
        action: "on",
      });
    });
  });

  it("disables Home tile switch, Space toggle, verdict switch, and buttons while busy", () => {
    renderWithStatus(
      makeStatus({ claude_code: { detected: true, enabled: true, busy: true, error: true } }),
      "claude_code",
    );
    const tileSwitch = document.querySelector(
      '[data-tile="claude_code"] input[type="checkbox"]',
    ) as HTMLInputElement;
    const verdictSwitch = document.querySelector(
      '.desk-verdict input[type="checkbox"]',
    ) as HTMLInputElement;
    const retryBtn = document.querySelector('[data-agent-action="retry"]') as HTMLButtonElement;
    const offBtn = document.querySelector('[data-agent-action="off"]') as HTMLButtonElement;
    expect(tileSwitch.disabled).toBe(true);
    expect(verdictSwitch.disabled).toBe(true);
    expect(retryBtn.disabled).toBe(true);
    expect(offBtn.disabled).toBe(true);

    invokeMock.mockClear();
    const tileOpen = document.querySelector('[data-tile="claude_code"] .desk-tile-open') as HTMLButtonElement;
    tileOpen.focus();
    tileOpen.dispatchEvent(new KeyboardEvent("keydown", { key: " ", bubbles: true }));
    expect(invokeMock).not.toHaveBeenCalledWith("agent_sessions_set", expect.anything());
  });

  it("renders paused alongside waiting count, and avoids duplicate retry/off buttons when error && !enabled", () => {
    renderWithStatus(
      makeStatus({ claude_code: { detected: true, enabled: true, pending: 2 } }),
      "claude_code",
      "paused",
    );
    expect(document.querySelector('[data-agent-paused="true"]')).not.toBeNull();
    expect(document.querySelector('[data-agent-waiting="claude_code"]')).not.toBeNull();

    renderWithStatus(
      makeStatus({ claude_code: { detected: true, enabled: false, error: true } }),
      "claude_code",
    );
    expect(document.querySelector('[data-agent-trouble="claude_code"]')).not.toBeNull();
    expect(document.querySelector('[data-agent-action="retry"]')).toBeNull();
    expect(document.querySelector('[data-agent-action="off"]')).toBeNull();
    expect(document.querySelector('[data-agent-action="on"]')).not.toBeNull();
    expect(document.querySelector('[data-agent-action="once"]')).not.toBeNull();
  });

  it("releases busy, reverts switch, and surfaces trouble on RPC rejection, and preserves active tiles on transient status poll error", async () => {
    renderWithStatus(
      makeStatus({ claude_code: { detected: true, enabled: true } }),
      "claude_code",
    );
    invokeMock.mockRejectedValueOnce(new Error("ipc failure"));
    const verdictSwitch = document.querySelector(
      '.desk-verdict input[type="checkbox"]',
    ) as HTMLInputElement;
    verdictSwitch.checked = false;
    verdictSwitch.dispatchEvent(new Event("change"));

    await vi.waitFor(() => {
      expect(document.querySelector('[data-agent-trouble="claude_code"]')).not.toBeNull();
    });
    const revertedSwitch = document.querySelector(
      '.desk-verdict input[type="checkbox"]',
    ) as HTMLInputElement;
    expect(revertedSwitch.checked).toBe(true);
    expect(revertedSwitch.disabled).toBe(false);

    invokeMock.mockRejectedValueOnce(new Error("transient poll error"));
    await app.__test__.refreshAgentSessionsStatus();
    expect(document.querySelector('[data-tile="claude_code"]')).not.toBeNull();
  });

  it("closes an open undetected coding-agent pane back to Status when turned off", async () => {
    renderWithStatus(
      makeStatus({ claude_code: { detected: false, enabled: true } }),
      "claude_code",
    );
    invokeMock.mockResolvedValueOnce(
      makeStatus({ claude_code: { detected: false, enabled: false } }),
    );
    const verdictSwitch = document.querySelector(
      '.desk-verdict input[type="checkbox"]',
    ) as HTMLInputElement;
    verdictSwitch.checked = false;
    verdictSwitch.dispatchEvent(new Event("change"));

    await vi.waitFor(() => {
      expect(document.querySelector('[data-agent-page="claude_code"]')).toBeNull();
    });
    expect(document.querySelector(".desk-status-labels")).not.toBeNull();
  });

  it("dynamically adds and removes the Home tile switch when patching setting up <-> on", () => {
    renderWithStatus(
      makeStatus({ claude_code: { detected: true, enabled: false, busy: true } }),
      "addMore",
    );
    const shell = document.querySelector(".desk-shell") as HTMLElement;
    expect(shell.querySelector('[data-tile="claude_code"] .desk-tile-switch')).toBeNull();

    const onSwitch = vi.fn();
    patchDeskTile(
      shell,
      {
        id: "claude_code",
        name: "Claude Code",
        word: "on",
        sub: "",
        switchOn: true,
        switchDisabled: true,
        switchId: null,
        switchLabel: "Claude Code",
        selected: false,
      },
      { onSwitch },
    );
    const added = shell.querySelector(
      '[data-tile="claude_code"] .desk-tile-switch input',
    ) as HTMLInputElement;
    expect(added).not.toBeNull();
    expect(added.checked).toBe(true);
    expect(added.disabled).toBe(true);

    patchDeskTile(
      shell,
      {
        id: "claude_code",
        name: "Claude Code",
        word: "setting up",
        sub: "",
        switchOn: null,
        switchDisabled: false,
        switchId: null,
        switchLabel: "Claude Code",
        selected: false,
      },
      { onSwitch },
    );
    expect(shell.querySelector('[data-tile="claude_code"] .desk-tile-switch')).toBeNull();
  });
});
