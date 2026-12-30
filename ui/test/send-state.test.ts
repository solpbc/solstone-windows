// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

import "./setup";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { t } from "../src/i18n";
import { automationContract } from "../src/lib/contract";
import * as app from "../src/main";
import { observingDump, sampleMarkSpec } from "./fixtures";

const invokeMock = vi.mocked(invoke);

const ids = automationContract.automation_ids;

const byId = (id: string): HTMLElement | null =>
  document.querySelector(`[data-automation-id="${id}"]`);

function resetRoot(rootId = ids["settings.window.root"]): HTMLDivElement {
  document.body.replaceChildren();
  const rootEl = document.createElement("div");
  rootEl.id = "app";
  rootEl.setAttribute("data-automation-id", rootId);
  document.body.append(rootEl);
  app.__test__.reset();
  app.__test__.setRoot(rootEl);
  return rootEl;
}

function present(id: string): HTMLElement {
  const el = byId(id);
  expect(el).not.toBeNull();
  return el as HTMLElement;
}

function homeStatusStripJournalValue(): string {
  const buttons = Array.from(
    document.querySelectorAll<HTMLButtonElement>(".settings-status-button"),
  );
  const button = buttons.find(
    (b) => b.querySelector(".settings-status-label")?.textContent === "journal",
  );
  expect(button).toBeDefined();
  const value = button?.querySelector<HTMLElement>(".settings-status-value");
  expect(value).not.toBeNull();
  return value?.textContent ?? "";
}

function pairedDump(
  upload: {
    uploaded_segments?: number;
    pending_segments?: number;
    failed_segments?: number;
    quarantined_segments?: number;
    last_error?: string | null;
  },
  journalLink: "connected" | "connecting" | "offline" = "connected",
) {
  const base = observingDump();
  return {
    ...base,
    sync: {
      ...base.sync,
      journal_link: journalLink,
      upload: {
        ...base.sync.upload,
        uploaded_segments: 3,
        pending_segments: 1,
        failed_segments: 0,
        quarantined_segments: 0,
        last_error: null,
        ...upload,
      },
    },
  };
}

describe("paired send-state", () => {
  beforeEach(() => {
    resetRoot();
  });

  it("does not alarm on a retryable last_error with nothing quarantined", () => {
    const dump = pairedDump({ last_error: "relay_unpaid", failed_segments: 0 });
    app.__test__.setRoute("home");
    app.__test__.setHealth(dump);
    app.__test__.renderSettings(dump);

    const glance = homeStatusStripJournalValue();
    expect(glance).toBe(t("windows.pill.waitingcount", { count: 1 }));
    expect(glance).not.toBe("sync needs attention");
    expect(glance).not.toContain("last error:");
    expect(glance).not.toContain("relay_unpaid");
  });

  it("keeps the waiting count when the journal goes offline", () => {
    const retried = pairedDump({ failed_segments: 2, last_error: "http_413" });
    app.__test__.setRoute("home");
    app.__test__.setHealth(retried);
    app.__test__.renderSettings(retried);
    expect(homeStatusStripJournalValue()).toBe(t("windows.pill.waitingcount", { count: 1 }));

    const offline = pairedDump({ failed_segments: 0 }, "offline");
    app.__test__.setHealth(offline);
    app.__test__.renderSettings(offline);
    expect(homeStatusStripJournalValue()).toBe(t("windows.pill.offlinewaitingcount", { count: 1 }));
  });

  it("reports import work in Your journal even with no recording segments", () => {
    const base = pairedDump({ pending_segments: 0, uploaded_segments: 0 });
    app.__test__.setRoute("journal");
    for (const [waiting, review, expected] of [
      [0, 0, t("windows.ui.connected")],
      [2, 0, t("windows.pill.waitingcount", { count: 2 })],
      [0, 1, t("windows.pill.readytoreviewcount", { count: 1 })],
    ] as const) {
      const dump = { ...base, sync: { ...base.sync, imports_waiting: waiting, imports_ready_to_review: review } };
      app.__test__.setHealth(dump);
      app.__test__.renderSettings(dump);
      expect(present(ids["settings.status.upload.state"]).textContent).toBe(expected);
    }
  });

  it("silences unfixable delivery faults on home status strip and journal sync row", () => {
    const clean = pairedDump({
      uploaded_segments: 3,
      pending_segments: 1,
      failed_segments: 0,
      quarantined_segments: 0,
      last_error: null,
    });
    const faulted = pairedDump({
      uploaded_segments: 3,
      pending_segments: 1,
      failed_segments: 2,
      quarantined_segments: 4,
      last_error: "http_400",
    });

    app.__test__.setRoute("home");
    app.__test__.setHealth(clean);
    app.__test__.renderSettings(clean);
    const cleanStrip = homeStatusStripJournalValue();

    app.__test__.setHealth(faulted);
    app.__test__.renderSettings(faulted);
    const faultedStrip = homeStatusStripJournalValue();
    expect(faultedStrip).toBe(cleanStrip);
    expect(faultedStrip).not.toContain("http_400");
    expect(document.querySelector(".desk-technical-held")).toBeNull();

    app.__test__.setRoute("journal");
    app.__test__.setHealth(clean);
    app.__test__.renderSettings(clean);
    const cleanRow = present(ids["settings.status.upload.state"]).textContent ?? "";

    app.__test__.setHealth(faulted);
    app.__test__.renderSettings(faulted);
    const faultedRow = present(ids["settings.status.upload.state"]).textContent ?? "";
    expect(faultedRow).toBe(cleanRow);
    expect(faultedRow).not.toContain("last error:");
    expect(faultedRow).not.toContain("http_400");

    // Only work that is still pending contributes to the count.
    const changed = pairedDump({
      uploaded_segments: 5,
      pending_segments: 2,
      failed_segments: 0,
      quarantined_segments: 0,
    });
    app.__test__.setHealth(changed);
    app.__test__.renderSettings(changed);
    const changedRow = present(ids["settings.status.upload.state"]).textContent ?? "";
    expect(changedRow).not.toBe(cleanRow);
    expect(changedRow).toBe(t("windows.pill.waitingcount", { count: 2 }));
  });
});

function desktopShellDump(
  upload: Partial<{
    uploaded_segments: number;
    pending_segments: number;
    failed_segments: number;
    quarantined_segments: number;
    refused_segments: number;
    waiting_primary_sources: string[];
    actively_transferring: boolean;
    last_error: string | null;
  }> = {},
) {
  const base = observingDump();
  return {
    ...base,
    sync: {
      ...base.sync,
      pairing: {
        ...base.sync.pairing,
        phase: "paired" as const,
        binding: "journal-binding-1",
        mark: sampleMarkSpec("amber", "pine", "#d97706"),
      },
      journal_link: "connected" as const,
      upload: {
        ...base.sync.upload,
        uploaded_segments: 3,
        pending_segments: 1,
        failed_segments: 2,
        quarantined_segments: 2,
        refused_segments: 1,
        waiting_primary_sources: ["screen"],
        actively_transferring: false,
        last_error: "http_400",
        ...upload,
      },
    },
    setup: {
      sequence_enabled: true,
      mic: true,
      system_audio: true,
      screen: true,
      start_at_login: false,
      wizard: "done" as const,
      notice_dismissed: true,
      desktop_activity: true,
    },
  };
}

async function flushMicrotasks(): Promise<void> {
  await Promise.resolve();
  await Promise.resolve();
  await new Promise((resolve) => setTimeout(resolve, 0));
}

describe("desktop shell sync status and technical details held items", () => {
  beforeEach(() => {
    invokeMock.mockReset();
    resetRoot();
  });

  it("keeps unfixable faults silent across Home, Status, your journal, and source detail panes", () => {
    const dump = desktopShellDump();
    app.__test__.setHealth(dump);
    app.__test__.renderSettings(dump);

    // Real desktop shell mounted (not legacy settings-shell).
    expect(document.querySelector(".desk-shell")).not.toBeNull();
    // Home + Status pane: zero quarantine/removal controls or error codes.
    expect(document.querySelector(".desk-technical-held")).toBeNull();
    expect(document.querySelector(".desk-technical-held-row")).toBeNull();
    expect(document.body.textContent ?? "").not.toContain("http_400");

    // Open a source detail pane: still zero quarantine/removal controls.
    const tile = document.querySelector<HTMLButtonElement>(".desk-tile");
    expect(tile).not.toBeNull();
    tile!.click();
    expect(document.querySelector(".desk-technical-held")).toBeNull();

    // Open `your journal` shelf row: still zero quarantine/removal controls or error codes.
    const shelfButtons = Array.from(document.querySelectorAll<HTMLButtonElement>(".settings-nav-item"));
    const journalBtn = shelfButtons.find((btn) =>
      (btn.textContent ?? "").toLowerCase().includes("your journal"),
    );
    expect(journalBtn).toBeDefined();
    journalBtn!.click();
    expect(document.querySelector(".desk-technical-held")).toBeNull();
    expect(document.body.textContent ?? "").not.toContain("http_400");
  });

  it("gates technical details removal on confirmation and surfaces list and remove errors", async () => {
    const dump = desktopShellDump({ quarantined_segments: 1, refused_segments: 1 });
    let listed = [
      {
        name: "42",
        primary_source: "screen",
        captured_epoch_secs: 1765700000,
        byte_size: 4096,
        file_count: 1,
        refused_by: "journal-1",
      },
    ];
    let failRemove = true;
    invokeMock.mockImplementation(async (cmd: string) => {
      if (cmd === "list_quarantined_segments") return listed;
      if (cmd === "remove_quarantined_segment") {
        if (failRemove) throw new Error("permission denied");
        listed = [];
        return null;
      }
      if (cmd === "health_dump") return desktopShellDump({ quarantined_segments: listed.length, refused_segments: 0 });
      return null;
    });

    app.__test__.setHealth(dump);
    app.__test__.renderSettings(dump);

    // Open technical details from Status pane.
    const techBtn = Array.from(document.querySelectorAll<HTMLButtonElement>("button")).find(
      (b) => (b.textContent ?? "").toLowerCase().includes("technical details"),
    );
    expect(techBtn).toBeDefined();
    techBtn!.click();
    await flushMicrotasks();

    expect(invokeMock).toHaveBeenCalledWith("list_quarantined_segments");
    expect(document.querySelector(".desk-technical-held")).not.toBeNull();
    expect(document.querySelectorAll(".desk-technical-held-row").length).toBe(1);
    expect(document.querySelectorAll(".desk-technical-note").length).toBeGreaterThanOrEqual(2);

    // Clicking delete opens inline confirmation WITHOUT invoking removal yet.
    const removeBtn = document.querySelector<HTMLButtonElement>(".desk-technical-held-row button");
    expect(removeBtn).not.toBeNull();
    expect(removeBtn!.textContent).toBe(t("windows.technical.remove"));
    expect(removeBtn!.textContent).not.toBe(t("windows.ui.removex7e5608ab"));
    removeBtn!.click();
    expect(invokeMock).not.toHaveBeenCalledWith("remove_quarantined_segment", expect.anything());
    expect(document.querySelector(".desk-technical-confirm")?.textContent).toBe(
      t("windows.technical.removeconfirm"),
    );

    // Confirming when delete fails surfaces inline error and keeps the row.
    const confirmBtn = document.querySelector<HTMLButtonElement>(".desk-technical-remove-confirm");
    expect(confirmBtn).not.toBeNull();
    expect(confirmBtn!.textContent).toBe(t("windows.technical.remove"));
    confirmBtn!.click();
    await flushMicrotasks();
    expect(invokeMock).toHaveBeenCalledWith("remove_quarantined_segment", { name: "42" });
    expect(document.querySelector(".desk-technical-error")?.textContent).toBe(
      t("windows.technical.removefailed"),
    );
    expect(document.querySelectorAll(".desk-technical-held-row").length).toBe(1);

    // Retrying confirm when remove succeeds removes the row and clears error.
    failRemove = false;
    const retryConfirmBtn = document.querySelector<HTMLButtonElement>(".desk-technical-remove-confirm");
    expect(retryConfirmBtn).not.toBeNull();
    retryConfirmBtn!.click();
    await flushMicrotasks();
    expect(document.querySelectorAll(".desk-technical-held-row").length).toBe(0);
    expect(document.querySelector(".desk-technical-error")).toBeNull();

    // When list_quarantined_segments fails, technical details surfaces inline list error.
    resetRoot();
    invokeMock.mockReset();
    invokeMock.mockImplementation(async (cmd: string) => {
      if (cmd === "list_quarantined_segments") throw new Error("io error");
      return null;
    });
    const listErrDump = desktopShellDump({ quarantined_segments: 1, refused_segments: 0 });
    app.__test__.setHealth(listErrDump);
    app.__test__.renderSettings(listErrDump);
    const techBtn2 = Array.from(document.querySelectorAll<HTMLButtonElement>("button")).find(
      (b) => (b.textContent ?? "").toLowerCase().includes("technical details"),
    );
    techBtn2!.click();
    await flushMicrotasks();
    expect(document.querySelector(".desk-technical-held")).not.toBeNull();
    expect(document.querySelector(".desk-technical-error")).not.toBeNull();
  });
});
