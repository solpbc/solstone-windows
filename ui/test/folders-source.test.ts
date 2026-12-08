// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
// @vitest-environment jsdom

import "./setup";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { t } from "../src/i18n";
import { automationContract } from "../src/lib/contract";
import * as app from "../src/main";
import {
  counterFacts,
  deckTiles,
  foldersTile,
  foldersTileLines,
  folderWord,
  photoSectionVisibility,
  settingsNavigate,
  type FolderSummary,
} from "../src/shell/derive";
import { observingDump } from "./fixtures";

const ids = automationContract.automation_ids;
const invokeMock = vi.mocked(invoke);

type Doc = NonNullable<Parameters<typeof app.__test__.setFolders>[0]>;
type Folder = Doc["folders"][number];

const DEFAULT_KINDS = {
  notes: true,
  documents: true,
  transcripts: true,
  screenshots: true,
  photos: true,
  other: true,
};

function makeFolder(overrides: Partial<Folder> = {}): Folder {
  return {
    id: "fld_work",
    path: "C:\\Users\\ana\\Documents\\Work",
    name: "Work",
    label: "Documents \u203A Work",
    mode: "on",
    attention: null,
    kinds: { ...DEFAULT_KINDS },
    facet: null,
    overlap: null,
    returning: false,
    progress: null,
    waiting: 0,
    cant_read: 0,
    fallback_to_details: 0,
    last_checked_ms: null,
    paused_by_computer: false,
    preview: null,
    ...overrides,
  };
}

function makeDoc(overrides: Partial<Doc> = {}): Doc {
  return {
    v: 1,
    folders: [],
    facets: [
      { name: "work", title: "Work" },
      { name: "home", title: "Home" },
    ],
    facets_state: "ready",
    computer_paused: false,
    paired: true,
    offline: false,
    journal_lists: true,
    ...overrides,
  };
}

const byId = (id: string): HTMLElement | null => document.querySelector(`[data-automation-id="${id}"]`);
const pane = (): HTMLElement => document.querySelector(".desk-pane") as HTMLElement;
const tile = (): HTMLElement => document.querySelector('[data-tile="folders"]') as HTMLElement;
const radios = (): HTMLInputElement[] => Array.from(pane().querySelectorAll('input[type="radio"]'));
const kindChecks = (): HTMLInputElement[] =>
  Array.from(pane().querySelectorAll('input[type="checkbox"][data-folder-kind]'));
const flush = (): Promise<void> => new Promise((resolve) => setTimeout(resolve, 0));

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

function renderDesk(
  doc: Doc | null,
  options: { open?: boolean; selected?: string | null; appState?: "idle" | "paused" } = {},
): void {
  const { open = true, selected = null, appState = "idle" } = options;
  const dump = deskDump(appState);
  app.__test__.setRoute("home");
  app.__test__.setHealth(dump);
  app.__test__.setCounters(null);
  app.__test__.setFolders(doc);
  if (selected) app.__test__.selectFolder(selected);
  if (open) app.__test__.openDeskSource("folders");
  app.__test__.renderSettings(dump);
}

describe("folders decisions", () => {
  it("rolls up multiple folders by worst signal with no tile switch", () => {
    expect(foldersTile(null)).toMatchObject({ word: "ready to set up", switchOn: null });
    expect(foldersTile(makeDoc({ folders: [] }))).toMatchObject({ word: "ready to set up", switchOn: null });
    expect(foldersTile(makeDoc({ folders: [makeFolder({ mode: "off" })] }))).toMatchObject({
      word: "off",
      switchOn: null,
    });
    expect(
      foldersTile(makeDoc({ folders: [makeFolder({ mode: "paused" }), makeFolder({ id: "b", mode: "off" })] })),
    ).toMatchObject({
      word: "paused",
      switchOn: null,
    });
    expect(
      foldersTile(
        makeDoc({
          folders: [
            makeFolder({ mode: "on" }),
            makeFolder({ id: "b", mode: "paused" }),
            makeFolder({ id: "c", mode: "off" }),
          ],
        }),
      ),
    ).toMatchObject({ word: "on", switchOn: null });
    expect(
      foldersTile(
        makeDoc({
          folders: [
            makeFolder({ mode: "on" }),
            makeFolder({ id: "b", mode: "setting_up" }),
          ],
        }),
      ),
    ).toMatchObject({ word: "setting up", switchOn: null });
    expect(
      foldersTile(
        makeDoc({
          folders: [
            makeFolder({ mode: "setting_up" }),
            makeFolder({ id: "b", mode: "on", attention: "missing" }),
          ],
        }),
      ),
    ).toMatchObject({ word: "needs attention", switchOn: null });
  });

  it("maps each individual folder state to its canonical word", () => {
    const cases: Array<[Partial<FolderSummary>, ReturnType<typeof folderWord>]> = [
      [{ mode: "setting_up" }, "setting up"],
      [{ mode: "on" }, "on"],
      [{ mode: "on", paused_by_computer: true }, "paused"],
      [{ mode: "paused" }, "paused"],
      [{ mode: "off" }, "off"],
      [{ mode: "on", attention: "missing" }, "needs attention"],
      [{ mode: "on", attention: "unreadable" }, "needs attention"],
    ];
    for (const [override, expected] of cases) {
      expect(folderWord(makeFolder(override))).toBe(expected);
    }
  });

  it("summarizes multiple active folders and suppresses companion text under computer pause", () => {
    const two = [
      makeFolder({ id: "a", name: "Work", label: "Documents \u203A Work" }),
      makeFolder({ id: "b", name: "Notes", label: "Documents \u203A Notes" }),
    ];
    const twoLines = foldersTileLines(makeDoc({ folders: two }));
    expect(twoLines.companion).toContain("Work");
    expect(twoLines.companion).toContain("Notes");
    const three = [...two, makeFolder({ id: "c", name: "Tax", label: "Documents \u203A Tax" })];
    expect(foldersTileLines(makeDoc({ folders: three })).companion).toContain("3");
    const paused = three.map((f) => ({ ...f, paused_by_computer: true }));
    const pausedLines = foldersTileLines(makeDoc({ folders: paused, computer_paused: true }));
    expect(pausedLines.companion).not.toContain("Work");
    expect(pausedLines.companion).not.toContain("Notes");
  });

  it("places folders after screenshots in the deck, navigates directly, and reads legacy counters", () => {
    const order = deckTiles();
    expect(order.indexOf("folders")).toBe(order.indexOf("screenshots") + 1);
    expect(settingsNavigate("folders")).toEqual({ row: "home", pane: "folders" });
    const legacy = counterFacts({
      started: "2026-11-01",
      audio: { seconds: 0, last: null },
      screen: { seconds: 0, last: null },
      browsers: { total: 0, last: null },
      obsidian: { total: 0, last: null },
    });
    expect(legacy?.find((fact) => fact.source === "folders")?.nothingYet).toBe(true);
    const active = counterFacts({
      started: "2026-11-01",
      audio: { seconds: 0, last: null },
      screen: { seconds: 0, last: null },
      browsers: { total: 0, last: null },
      obsidian: { total: 0, last: null },
      folders: { total: 27, last: Math.floor(Date.now() / 1000) - 10 },
    });
    expect(active?.find((fact) => fact.source === "folders")?.nothingYet).toBe(false);
  });
});

describe("the folders page, detail view, and tile", () => {
  beforeEach(() => {
    document.body.replaceChildren();
    const root = document.createElement("div");
    root.id = "app";
    root.setAttribute("data-automation-id", ids["settings.window.root"]);
    document.body.append(root);
    app.__test__.reset();
    app.__test__.setRoot(root);
    invokeMock.mockReset();
    invokeMock.mockResolvedValue(null);
  });

  it("keeps unconfigured folders in add more with no toggle switch and opens the empty add state", () => {
    renderDesk(makeDoc());
    expect(tile()).toBeNull();
    expect(byId(ids["settings.sources.folders.add"])).not.toBeNull();
    expect(byId(ids["settings.sources.folders.list"])).toBeNull();
    app.__test__.openDeskSource("addMore");
    expect(document.querySelector('[data-add-local="folders"] input[type="checkbox"]')).toBeNull();
    renderDesk(makeDoc({ folders: [makeFolder({ mode: "on" })] }));
    expect(tile().querySelector('input[type="checkbox"]')).toBeNull();
  });

  it("walks add -> overlap warning -> override -> begin_setup", async () => {
    const added = makeFolder({ id: "fld_shots", path: "C:\\Users\\ana\\Pictures\\Screenshots", mode: "setting_up" });
    invokeMock.mockImplementation(async (cmd, args) => {
      if (cmd === "get_source_counters") return null;
      if (cmd === "folders_pick_folder") return added.path;
      if (cmd === "folders_check_path") {
        return { status: "overlaps", path: added.path, target: { kind: "screenshots", name: "Screenshots" } };
      }
      if (cmd === "folders_action") {
        const req = (args as { request: { op: string } }).request;
        if (req.op === "begin_setup" || req.op === "refresh_facets" || req.op === "preview") {
          return makeDoc({ folders: [added] });
        }
      }
      return null;
    });

    renderDesk(makeDoc());
    byId(ids["settings.sources.folders.add"])?.click();
    await flush();

    const overlapCard = byId(ids["settings.sources.folders.overlap"]);
    expect(overlapCard).not.toBeNull();
    const buttons = Array.from(overlapCard!.querySelectorAll("button"));
    expect(buttons).toHaveLength(2);
    // Second button is the explicit override action.
    buttons[1].click();
    await flush();

    expect(invokeMock).toHaveBeenCalledWith("folders_action", {
      request: {
        op: "begin_setup",
        path: added.path,
        overlap: { kind: "screenshots", name: "Screenshots" },
      },
    });
  });

  it("handles already_added and refused checks inline without starting setup", async () => {
    const existing = makeFolder({ id: "fld_work", name: "Work" });
    invokeMock.mockImplementation(async (cmd) => {
      if (cmd === "get_source_counters") return null;
      if (cmd === "folders_pick_folder") return existing.path;
      if (cmd === "folders_check_path") {
        return { status: "already_added", folder_id: existing.id, name: existing.name };
      }
      return null;
    });

    renderDesk(makeDoc({ folders: [existing] }));
    byId(ids["settings.sources.folders.add"])?.click();
    await flush();
    expect(pane().querySelectorAll(".desk-reason")).toHaveLength(1);
    expect(invokeMock).not.toHaveBeenCalledWith("folders_action", expect.objectContaining({
      request: expect.objectContaining({ op: "begin_setup" }),
    }));

    invokeMock.mockImplementation(async (cmd) => {
      if (cmd === "get_source_counters") return null;
      if (cmd === "folders_pick_folder") return "C:\\Windows";
      if (cmd === "folders_check_path") return { status: "refused", path: "C:\\Windows" };
      return null;
    });
    byId(ids["settings.sources.folders.add"])?.click();
    await flush();
    expect(pane().querySelectorAll(".desk-reason")).toHaveLength(1);
  });

  it("renders setup kinds, facet picker, 5 spans, non-money estimate, and confirm action", async () => {
    const settingUp = makeFolder({
      mode: "setting_up",
      preview: {
        span: "thirty_days",
        total_items: 14,
        content_items: 12,
        metadata_only_items: 2,
        content_bytes: 2_621_440,
        first_date: "2024-02-29",
        oldest_ms: Date.UTC(2026, 10, 1),
        newest_ms: Date.UTC(2026, 10, 27),
        estimate: { segments: 4, days: 3, thoughts: 9, from_journal: true },
        failed: false,
      },
    });
    renderDesk(makeDoc({ folders: [settingUp] }), { selected: settingUp.id });
    invokeMock.mockClear();

    expect(kindChecks()).toHaveLength(6);
    expect(kindChecks().every((c) => c.checked)).toBe(true);
    expect(radios()).toHaveLength(5);
    expect(radios()[0].checked).toBe(true);

    expect(document.body.textContent?.toLowerCase()).toMatch(/from february 29, 2024/);
    const est = byId(ids["settings.sources.folders.estimate"]);
    expect(est).not.toBeNull();
    const estText = est?.textContent ?? "";
    expect(estText).toContain("4");
    expect(estText).toContain("3");
    expect(estText).toContain("9");
    // Hard invariant: never show currency or money symbols in estimates.
    expect(estText).not.toMatch(/[$€£¥]/);

    const facetSelect = byId(ids["settings.sources.folders.facet"]) as HTMLSelectElement;
    expect(facetSelect).not.toBeNull();
    facetSelect.value = "work";
    facetSelect.dispatchEvent(new Event("change"));
    expect(invokeMock).toHaveBeenCalledWith("folders_action", {
      request: { op: "set_facet", id: settingUp.id, facet: { name: "work", title: "Work" } },
    });
    await flush();

    const confirm = byId(ids["settings.sources.folders.confirm"]) as HTMLButtonElement;
    expect(confirm.disabled).toBe(false);
    confirm.click();
    expect(invokeMock).toHaveBeenCalledWith("folders_action", {
      request: { op: "confirm", id: settingUp.id, span: "thirty_days" },
    });
  });

  it("requires a selected kind and accepts a local preview while unpaired", () => {
    const basePreview = {
      span: "thirty_days" as const,
      total_items: 0,
      content_items: 0,
      metadata_only_items: 0,
      content_bytes: 0,
      oldest_ms: null,
      newest_ms: null,
      estimate: { segments: 0, days: 0, thoughts: 0, from_journal: true },
      failed: false,
    };
    const noKinds = makeFolder({
      mode: "setting_up",
      kinds: { notes: false, documents: false, transcripts: false, screenshots: false, photos: false, other: false },
      preview: basePreview,
    });
    renderDesk(makeDoc({ folders: [noKinds] }), { selected: noKinds.id });
    expect((byId(ids["settings.sources.folders.confirm"]) as HTMLButtonElement).disabled).toBe(true);
    expect(pane().querySelectorAll(".desk-reason").length).toBeGreaterThanOrEqual(1);

    const unpaired = makeFolder({ mode: "setting_up", preview: basePreview });
    renderDesk(makeDoc({ paired: false, facets_state: "unpaired", folders: [unpaired] }), { selected: unpaired.id });
    const confirm = byId(ids["settings.sources.folders.confirm"]) as HTMLButtonElement;
    expect(confirm.disabled).toBe(false);
    confirm.click();
    expect(invokeMock).toHaveBeenCalledWith("folders_action", { request: { op: "confirm", id: unpaired.id, span: "thirty_days" } });
  });

  it("says the journal needs an update, not that it is offline, when it answers without listing folders", () => {
    const settingUp = makeFolder({ mode: "setting_up" });
    const facetCard = (): string =>
      Array.from(pane().querySelectorAll(".desk-folder-card")).find((card) =>
        card.textContent?.includes(t("windows.folders.facetheading")),
      )?.textContent ?? "";

    renderDesk(makeDoc({ facets: [], facets_state: "offline", journal_lists: false, folders: [settingUp] }), {
      selected: settingUp.id,
    });
    expect(facetCard()).toContain(t("windows.folders.facetjournalupdate"));
    expect(facetCard()).not.toContain(t("windows.folders.facetoffline"));

    renderDesk(makeDoc({ facets: [], facets_state: "offline", journal_lists: null, folders: [settingUp] }), {
      selected: settingUp.id,
    });
    expect(facetCard()).toContain(t("windows.folders.facetoffline"));
    expect(facetCard()).not.toContain(t("windows.folders.facetjournalupdate"));
  });

  it("exposes pause, resume, turn off, turn on, and inline remove confirmation", async () => {
    const onFolder = makeFolder({ mode: "on" });
    renderDesk(makeDoc({ folders: [onFolder] }), { selected: onFolder.id });
    invokeMock.mockClear();
    byId(ids["settings.sources.folders.pause"])?.click();
    expect(invokeMock).toHaveBeenCalledWith("folders_action", { request: { op: "pause", id: onFolder.id } });
    await flush();
    byId(ids["settings.sources.folders.enabled"])?.click();
    expect(invokeMock).toHaveBeenCalledWith("folders_action", { request: { op: "turn_off", id: onFolder.id } });
    await flush();

    const pausedFolder = makeFolder({ mode: "paused" });
    renderDesk(makeDoc({ folders: [pausedFolder] }), { selected: pausedFolder.id });
    invokeMock.mockClear();
    byId(ids["settings.sources.folders.pause"])?.click();
    expect(invokeMock).toHaveBeenCalledWith("folders_action", { request: { op: "resume", id: pausedFolder.id } });

    const offFolder = makeFolder({ mode: "off" });
    renderDesk(makeDoc({ folders: [offFolder] }), { selected: offFolder.id });
    invokeMock.mockClear();
    byId(ids["settings.sources.folders.enabled"])?.click();
    expect(invokeMock).toHaveBeenCalledWith("folders_action", { request: { op: "turn_on", id: offFolder.id } });
    await flush();

    // Remove requires an explicit inline second step before invoking.
    invokeMock.mockClear();
    byId(ids["settings.sources.folders.remove"])?.click();
    expect(invokeMock).not.toHaveBeenCalledWith("folders_action", expect.objectContaining({
      request: expect.objectContaining({ op: "remove" }),
    }));
    byId(ids["settings.sources.folders.remove"])?.click();
    expect(invokeMock).toHaveBeenCalledWith("folders_action", { request: { op: "remove", id: offFolder.id } });
  });

  it("shows attention controls without duplicates, partial error counts, and hides cloud controls on local folders", () => {
    const missing = makeFolder({ mode: "on", attention: "missing" });
    renderDesk(makeDoc({ folders: [missing] }), { selected: missing.id });
    expect(document.querySelectorAll(`[data-automation-id="${ids["settings.sources.folders.repoint"]}"]`)).toHaveLength(1);
    expect(document.querySelectorAll(`[data-automation-id="${ids["settings.sources.folders.tryAgain"]}"]`)).toHaveLength(1);
    expect(byId(ids["settings.sources.folders.cloudToggle"])).toBeNull();

    const degraded = makeFolder({ mode: "on", cant_read: 2, fallback_to_details: 1 });
    renderDesk(makeDoc({ folders: [degraded] }), { selected: degraded.id });
    invokeMock.mockClear();
    expect(pane().querySelectorAll(".desk-reason")).toHaveLength(2);
    byId(ids["settings.sources.folders.tryAgain"])?.click();
    expect(invokeMock).toHaveBeenCalledWith("folders_action", { request: { op: "retry", id: degraded.id } });
  });

  it("shows online-only preview counts, requires confirmation before enabling cloud downloads, and turns off immediately", async () => {
    const cloudSetup = makeFolder({
      mode: "setting_up",
      is_cloud_folder: true,
      downloads_from_cloud: false,
      preview: {
        span: "thirty_days",
        total_items: 1,
        content_items: 0,
        metadata_only_items: 1,
        content_bytes: 0,
        cloud_items: 3,
        cloud_bytes: 12 * 1024 * 1024,
        oldest_ms: Date.UTC(2026, 10, 10),
        newest_ms: Date.UTC(2026, 10, 27),
        estimate: { segments: 1, days: 1, thoughts: 0, from_journal: true },
        failed: false,
      },
    });
    renderDesk(makeDoc({ folders: [cloudSetup] }), { selected: cloudSetup.id });

    // Preview shows online-only count and size when off.
    const previewCloud = byId(ids["settings.sources.folders.previewCloud"]);
    expect(previewCloud?.textContent).toContain("3 more files are online-only");
    expect(previewCloud?.textContent).toContain("12");

    // Clicking the toggle shows an inline confirmation with size and does NOT invoke yet.
    const toggle = byId(ids["settings.sources.folders.cloudToggle"]) as HTMLInputElement;
    expect(toggle).not.toBeNull();
    expect(toggle.checked).toBe(false);
    invokeMock.mockClear();
    toggle.checked = true;
    toggle.dispatchEvent(new Event("change", { bubbles: true }));
    expect(invokeMock).not.toHaveBeenCalled();

    const confirmBox = byId(ids["settings.sources.folders.cloudConfirm"]);
    expect(confirmBox).not.toBeNull();
    expect(confirmBox?.textContent).toContain("download online-only files?");
    expect(confirmBox?.textContent).toContain("about ");
    expect(confirmBox?.textContent).toContain("your journal");

    // Confirming invokes set_downloads_from_cloud(true) and refreshes preview.
    const cloudEnabled = makeFolder({
      ...cloudSetup,
      downloads_from_cloud: true,
    });
    invokeMock.mockImplementation((cmd: string) =>
      Promise.resolve(cmd === "folders_action" ? makeDoc({ folders: [cloudEnabled] }) : null),
    );
    const acceptBtn = Array.from(confirmBox!.querySelectorAll("button")).find(
      (b) => b.textContent === "download online-only files",
    );
    expect(acceptBtn).not.toBeUndefined();
    acceptBtn!.click();
    await flush();
    expect(invokeMock).toHaveBeenCalledWith("folders_action", {
      request: { op: "set_downloads_from_cloud", id: cloudSetup.id, enabled: true },
    });
    expect(invokeMock).toHaveBeenCalledWith("folders_action", {
      request: { op: "preview", id: cloudSetup.id, span: "thirty_days" },
    });

    // Turning OFF is immediate with no confirmation.
    renderDesk(makeDoc({ folders: [cloudEnabled] }), { selected: cloudEnabled.id });
    const onPreview = byId(ids["settings.sources.folders.previewCloud"]);
    expect(onPreview?.textContent).toContain("3 of these download to this PC first");
    const toggleOn = byId(ids["settings.sources.folders.cloudToggle"]) as HTMLInputElement;
    expect(toggleOn.checked).toBe(true);
    invokeMock.mockClear();
    invokeMock.mockImplementation((cmd: string) =>
      Promise.resolve(cmd === "folders_action" ? makeDoc({ folders: [cloudSetup] }) : null),
    );
    toggleOn.checked = false;
    toggleOn.dispatchEvent(new Event("change", { bubbles: true }));
    await flush();
    expect(invokeMock).toHaveBeenCalledWith("folders_action", {
      request: { op: "set_downloads_from_cloud", id: cloudSetup.id, enabled: false },
    });
    expect(byId(ids["settings.sources.folders.cloudConfirm"])).toBeNull();
    invokeMock.mockResolvedValue(null);

    // Steady-state status messages show waiting-off and pause reasons clearly.
    const activeOff = makeFolder({
      mode: "on",
      is_cloud_folder: true,
      downloads_from_cloud: false,
      cloud_waiting: 4,
      cloud_waiting_bytes: 2 * 1024 * 1024,
    });
    renderDesk(makeDoc({ folders: [activeOff] }), { selected: activeOff.id });
    expect(byId(ids["settings.sources.folders.cloudStatus"])?.textContent).toContain(
      "4 files are online-only, so they can't come in yet.",
    );

    const activeMetered = makeFolder({
      mode: "on",
      is_cloud_folder: true,
      downloads_from_cloud: true,
      cloud_waiting: 2,
      cloud_pause_reason: "metered_network",
    });
    renderDesk(makeDoc({ folders: [activeMetered] }), { selected: activeMetered.id });
    expect(byId(ids["settings.sources.folders.cloudStatus"])?.textContent).toContain(
      "downloads pause on a metered connection.",
    );

    const activeBattery = makeFolder({
      mode: "on",
      is_cloud_folder: true,
      downloads_from_cloud: true,
      cloud_waiting: 1,
      cloud_pause_reason: "battery_saver",
    });
    renderDesk(makeDoc({ folders: [activeBattery] }), { selected: activeBattery.id });
    expect(byId(ids["settings.sources.folders.cloudStatus"])?.textContent).toContain(
      "downloads pause while battery saver is on.",
    );

    // Paused folder suppresses active "waiting to download" copy.
    const pausedCloud = makeFolder({
      mode: "paused",
      is_cloud_folder: true,
      downloads_from_cloud: true,
      cloud_waiting: 3,
    });
    renderDesk(makeDoc({ folders: [pausedCloud] }), { selected: pausedCloud.id });
    expect(byId(ids["settings.sources.folders.cloudStatus"])).toBeNull();
  });

  it("lets an owner using only folders pause from home and polls only while folders exist", async () => {
    const dump = { ...observingDump(), app_state: "idle" as const };
    app.__test__.setRoute("home");
    app.__test__.setHealth(dump);
    app.__test__.setCounters(null);
    app.__test__.setFolders(makeDoc({ folders: [makeFolder({ mode: "on" })] }));
    app.__test__.renderSettings(dump);
    const pause = Array.from(document.querySelectorAll("button")).find((b) => b.textContent === "pause");
    expect(pause?.disabled).toBe(false);

    renderDesk(makeDoc({ folders: [] }));
    invokeMock.mockClear();
    await app.__test__.pollFoldersStatus();
    expect(invokeMock).not.toHaveBeenCalled();

    renderDesk(makeDoc({ folders: [makeFolder({ mode: "on" })] }));
    invokeMock.mockClear();
    invokeMock.mockResolvedValue(makeDoc({ folders: [makeFolder({ mode: "on" })] }));
    await app.__test__.pollFoldersStatus();
    expect(invokeMock).toHaveBeenCalledWith("folders_status");
  });

  it("reads the latest folder receipt when it changes during an outstanding status read", async () => {
    let resolve!: (value: Doc) => void;
    const pending = new Promise<Doc>((done) => { resolve = done; });
    invokeMock.mockClear();
    invokeMock.mockImplementationOnce(() => pending);
    const first = app.__test__.refreshFoldersStatus();
    await app.__test__.refreshFoldersStatus();
    await app.__test__.refreshFoldersStatus();
    const doc = makeDoc({ folders: [makeFolder()] });
    invokeMock.mockResolvedValueOnce(doc);
    resolve(doc);
    await first;
    expect(invokeMock.mock.calls.filter(([op]) => op === "folders_status")).toHaveLength(2);
  });

  it("uses no forbidden owner words across list and detail views", () => {
    const busy = makeFolder({
      mode: "setting_up",
      is_cloud_folder: true,
      downloads_from_cloud: false,
      cloud_waiting: 2,
      cloud_waiting_bytes: 2048,
      cant_read: 1,
      fallback_to_details: 1,
      preview: {
        span: "thirty_days",
        total_items: 5,
        content_items: 4,
        metadata_only_items: 1,
        content_bytes: 4096,
        cloud_items: 2,
        cloud_bytes: 2048,
        oldest_ms: Date.UTC(2026, 10, 10),
        newest_ms: Date.UTC(2026, 10, 27),
        estimate: { segments: 2, days: 2, thoughts: 4, from_journal: true },
        failed: false,
      },
    });
    renderDesk(makeDoc({ folders: [busy] }), { selected: busy.id });
    const toggle = byId(ids["settings.sources.folders.cloudToggle"]) as HTMLInputElement;
    toggle.checked = true;
    toggle.dispatchEvent(new Event("change", { bubbles: true }));
    const words = (document.body.textContent ?? "").toLowerCase();
    for (const word of ["capture", "record", "watch", "monitor", "track", "collect", "observer"]) {
      expect(words.includes(word), word).toBe(false);
    }
  });

  it("gates folder-photo controls behind journal capability and wires all photo actions", async () => {
    const baseCounts = {
      scanned_total: 12,
      selected: 5,
      received: 4,
      pending_analysis: 0,
      in_journal: 3,
      waiting_on_device: 0,
      available: 7,
      left_out: 0,
      undated: 1,
      unavailable: 0,
      selected_originals: 0,
      moved_to_trash_by_owner: 0,
    };
    const baseStatus = {
      contract_version: 1,
      display_name: "Photos",
      state: "active",
      substate: "steady",
      interpretation: "mixed" as const,
      keep_originals: false,
      counts: baseCounts,
    };

    // 1. Hidden when journal does not advertise folder_photos (null or false).
    const folder = makeFolder({ mode: "on", photo_path_opted_in: false });
    expect(photoSectionVisibility(makeDoc({ journal_lists_folder_photos: null }), folder).showSection).toBe(false);
    expect(photoSectionVisibility(makeDoc({ journal_lists_folder_photos: false }), folder).showSection).toBe(false);
    renderDesk(makeDoc({ journal_lists_folder_photos: false, folders: [folder] }), { selected: folder.id });
    expect(byId(ids["settings.sources.folders.photosSection"])).toBeNull();

    // 2. Hidden when photos kind is unchecked even if capability is advertised.
    const noPhotos = makeFolder({
      mode: "on",
      kinds: { ...DEFAULT_KINDS, photos: false },
      photo_path_opted_in: true,
    });
    renderDesk(makeDoc({ journal_lists_folder_photos: true, folders: [noPhotos] }), { selected: noPhotos.id });
    expect(byId(ids["settings.sources.folders.photosSection"])).toBeNull();

    // 3. Existing folder with capability on, opt-in off: only opt-in switch + prospective note show.
    renderDesk(makeDoc({ journal_lists_folder_photos: true, folders: [folder] }), { selected: folder.id });
    expect(byId(ids["settings.sources.folders.photosSection"])).not.toBeNull();
    const useSwitch = byId(ids["settings.sources.folders.photosUseSelection"]) as HTMLInputElement;
    expect(useSwitch).not.toBeNull();
    expect(useSwitch.checked).toBe(false);
    expect(byId(ids["settings.sources.folders.photosInterpretation"])).toBeNull();
    expect(byId(ids["settings.sources.folders.photosKeepOriginals"])).toBeNull();
    expect(byId(ids["settings.sources.folders.photosIncludeOlder"])).toBeNull();
    expect(byId(ids["settings.sources.folders.photosStatus"])).toBeNull();

    invokeMock.mockClear();
    useSwitch.checked = true;
    useSwitch.dispatchEvent(new Event("change", { bubbles: true }));
    expect(invokeMock).toHaveBeenCalledWith("folders_action", {
      request: { op: "set_photo_path", id: folder.id, enabled: true, include_history: false },
    });

    // 4. Opted-in active folder: interpretation, keep originals, status, include older all wire cleanly.
    const optedIn = makeFolder({
      mode: "on",
      photo_path_opted_in: true,
      photo_interpretation: "mixed",
      keep_originals: false,
      photo_history_opted_in: false,
      photo_status: baseStatus,
    });
    renderDesk(makeDoc({ journal_lists_folder_photos: true, folders: [optedIn] }), { selected: optedIn.id });
    expect(byId(ids["settings.sources.folders.photosStatus"])?.textContent).toContain("3 of 5 chosen photos");

    // Verify no forbidden owner words appear when all photo controls are visible.
    const visibleText = (document.body.textContent ?? "").toLowerCase();
    for (const word of ["capture", "record", "watch", "monitor", "track", "collect", "observer"]) {
      expect(visibleText.includes(word), word).toBe(false);
    }

    invokeMock.mockClear();
    const interpField = byId(ids["settings.sources.folders.photosInterpretation"])!;
    const personalRadio = interpField.querySelector('input[value="personal_photo_collection"]') as HTMLInputElement;
    expect(personalRadio).not.toBeNull();
    personalRadio.checked = true;
    personalRadio.dispatchEvent(new Event("change", { bubbles: true }));
    expect(invokeMock).toHaveBeenCalledWith("folders_action", {
      request: {
        op: "set_photo_interpretation",
        id: optedIn.id,
        interpretation: "personal_photo_collection",
      },
    });
    await flush();

    invokeMock.mockClear();
    const keepOriginals = byId(ids["settings.sources.folders.photosKeepOriginals"]) as HTMLInputElement;
    keepOriginals.checked = true;
    keepOriginals.dispatchEvent(new Event("change", { bubbles: true }));
    expect(invokeMock).toHaveBeenCalledWith("folders_action", {
      request: { op: "set_keep_originals", id: optedIn.id, enabled: true },
    });
    await flush();

    invokeMock.mockClear();
    byId(ids["settings.sources.folders.photosIncludeOlder"])?.click();
    expect(invokeMock).toHaveBeenCalledWith("folders_action", {
      request: { op: "include_photo_history", id: optedIn.id, span: "all" },
    });
    await flush();

    // 5. Status prioritizes unavailable > waiting > normal; history opted-in hides include older button.
    const waitingFolder = makeFolder({
      ...optedIn,
      photo_history_opted_in: true,
      photo_status: { ...baseStatus, counts: { ...baseCounts, waiting_on_device: 2 } },
    });
    renderDesk(makeDoc({ journal_lists_folder_photos: true, folders: [waitingFolder] }), {
      selected: waitingFolder.id,
    });
    expect(byId(ids["settings.sources.folders.photosIncludeOlder"])).toBeNull();
    expect(byId(ids["settings.sources.folders.photosStatus"])?.textContent).toContain("2 waiting");

    const unavailableFolder = makeFolder({
      ...optedIn,
      photo_history_opted_in: true,
      photo_status: { ...baseStatus, counts: { ...baseCounts, waiting_on_device: 2, unavailable: 1 } },
    });
    renderDesk(makeDoc({ journal_lists_folder_photos: true, folders: [unavailableFolder] }), {
      selected: unavailableFolder.id,
    });
    expect(byId(ids["settings.sources.folders.photosStatus"])?.textContent).toContain("1 unavailable");

    // 6. Setting-up folder hides opt-in switch and status, shows controls when opted in.
    const settingUp = makeFolder({
      mode: "setting_up",
      photo_path_opted_in: true,
      photo_status: baseStatus,
    });
    renderDesk(makeDoc({ journal_lists_folder_photos: true, folders: [settingUp] }), { selected: settingUp.id });
    expect(byId(ids["settings.sources.folders.photosUseSelection"])).toBeNull();
    expect(byId(ids["settings.sources.folders.photosInterpretation"])).not.toBeNull();
    expect(byId(ids["settings.sources.folders.photosKeepOriginals"])).not.toBeNull();
    expect(byId(ids["settings.sources.folders.photosIncludeOlder"])).toBeNull();
    expect(byId(ids["settings.sources.folders.photosStatus"])).toBeNull();
  });
});
