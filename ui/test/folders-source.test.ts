// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
// @vitest-environment jsdom

import "./setup";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";

// Real messages, with each call recorded.
vi.mock("../src/i18n", { spy: true });

import { t } from "../src/i18n";
import { automationContract } from "../src/lib/contract";
import * as app from "../src/main";
import {
  counterFacts,
  deckTiles,
  foldersTile,
  foldersTileLines,
  folderWord,
  journalFolderDetailPath,
  photoSectionPresentation,
  settingsNavigate,
  startedLabel,
  type FolderSummary,
} from "../src/shell/derive";
import { announced, observingDump } from "./fixtures";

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
  if (doc?.paired === false) dump.sync.pairing.phase = "not_paired";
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

  it.each([
    [
      { kind: "folder", id: "fld_docs", name: "Documents" },
      "windows.folders.overlapheading.folder",
      "windows.folders.overlapfact.folder",
    ],
    [
      { kind: "obsidian", name: "Notes" },
      "windows.folders.overlapheading.obsidian",
      "windows.folders.overlapfact.obsidian",
    ],
    [
      { kind: "screenshots", name: "Screenshots" },
      "windows.folders.overlapheading.screenshots",
      "windows.folders.overlapfact.screenshots",
    ],
  ] as const)("names the overlap with $kind in its own heading and fact", async (target, heading, fact) => {
    const path = "C:\\Users\\ana\\Shared";
    invokeMock.mockImplementation(async (cmd) => {
      if (cmd === "folders_pick_folder") return path;
      if (cmd === "folders_check_path") return { status: "overlaps", path, name: "Shared", label: "Shared", target };
      return null;
    });
    renderDesk(makeDoc());
    byId(ids["settings.sources.folders.add"])?.click();
    await flush();
    const card = byId(ids["settings.sources.folders.overlap"]);
    expect(card?.querySelector("h3")?.textContent).toBe(t(heading, { name: target.name }));

    const folder = makeFolder({ overlap: target });
    renderDesk(makeDoc({ folders: [folder] }), { selected: folder.id });
    const facts = Array.from(pane().querySelectorAll(".desk-facts > *"), (line) => line.textContent);
    expect(facts).toContain(t(fact, { name: target.name }));
  });

  it("introduces a folder and a date with different messages", () => {
    const messages = vi.mocked(t);
    const settingUp = makeFolder({
      mode: "setting_up",
      preview: {
        span: "thirty_days",
        total_items: 0,
        content_items: 0,
        metadata_only_items: 0,
        content_bytes: 0,
        first_date: "2024-02-29",
        failed: false,
      },
    });
    messages.mockClear();
    renderDesk(makeDoc({ folders: [settingUp] }), { selected: settingUp.id });
    expect(messages).toHaveBeenCalledWith("windows.folders.previewfrom", { date: startedLabel("2024-02-29", 2026) });
    expect(messages).not.toHaveBeenCalledWith("windows.ui.from", expect.anything());

    app.__test__.setScreenshots({
      state: "on",
      folder: "C:\\Users\\ana\\Pictures\\Screenshots",
      folder_line: "Pictures \u203A Screenshots",
      folder_name: "Screenshots",
      windows_folder: true,
      counting: false,
      count_failed: false,
      counts: null,
      span: "thirty_days",
      turned_back_on: false,
      backlog: null,
      waiting_for_journal: false,
      waiting: 0,
      cant_come_in: 0,
      unreadable: 0,
      last_checked_ms: null,
    });
    messages.mockClear();
    renderDesk(makeDoc(), { open: false });
    expect(messages).toHaveBeenCalledWith("windows.ui.from", { value: "Pictures \u203A Screenshots" });
    expect(messages).not.toHaveBeenCalledWith("windows.folders.previewfrom", expect.anything());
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

  it("requires a selected kind and defers history until paired", () => {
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
    expect(byId(ids["settings.sources.folders.confirm"])).toBeNull();
    expect(byId(ids["settings.sources.folders.span"])).toBeNull();
    expect(pane().querySelector('[data-choice="connect"]')).not.toBeNull();
    renderDesk(makeDoc({ paired: false, folders: [makeFolder({ mode: "off" })] }));
    const add = byId(ids["settings.sources.folders.add"]) as HTMLButtonElement;
    expect(add.disabled).toBe(true);
    add.click();
    (pane().querySelector(".desk-folder-row") as HTMLButtonElement).click();
    expect((byId(ids["settings.sources.folders.enabled"]) as HTMLButtonElement).disabled).toBe(true);
    expect(invokeMock.mock.calls.some(([cmd]) => cmd === "folders_pick_folder" || cmd === "folders_action")).toBe(false);
    renderDesk(makeDoc({ paired: false, folders: [makeFolder({ mode: "on" })] }), { selected: unpaired.id });
    byId(ids["settings.sources.folders.pause"])!.click();
    expect(invokeMock).toHaveBeenCalledWith("folders_action", { request: { op: "pause", id: unpaired.id } });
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

  it("says a choice couldn't be saved until it is, on the page and on a folder's own", async () => {
    const line = t("windows.local.saveretrying");
    const poll = (doc: Doc): Promise<void> => {
      invokeMock.mockResolvedValue(doc);
      return app.__test__.pollFoldersStatus();
    };
    renderDesk(makeDoc({ folders: [makeFolder()] }));
    expect(pane().textContent).not.toContain(line);
    for (const _ of ["once", "again"]) {
      // The only folder was just removed.
      await poll(makeDoc({ choice_unsaved: true }));
      expect(pane().textContent).toContain(line);
      expect(await announced()).toBe(line);
      // Announced once, then still shown however often the page is rebuilt.
      await poll(makeDoc({ choice_unsaved: true, computer_paused: true }));
      expect(pane().textContent).toContain(line);
      expect(await announced()).toBe("");
      await poll(makeDoc({ folders: [makeFolder()] }));
      expect(pane().textContent).not.toContain(line);
    }

    // Nor does a screen reader come across it later.
    await poll(makeDoc({ choice_unsaved: true }));
    const region = document.getElementById("solstone-live-region")!;
    await vi.waitFor(() => expect(region.textContent).toBe(line));
    await poll(makeDoc({ folders: [makeFolder()] }));
    expect(region.textContent).toBe("");

    const folders = [makeFolder({ mode: "off" })];
    renderDesk(makeDoc({ folders, choice_unsaved: true }), { selected: "fld_work" });
    expect(pane().querySelector(".desk-folder-title")?.textContent).toBe("Work");
    expect(pane().textContent).toContain(line);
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

  it("gates folder-photo controls behind journal capability, routes history review through the journal, and never commits blind photo history", async () => {
    const baseCounts = {
      scanned_total: 12,
      selected: 5,
      received: 4,
      pending_analysis: 0,
      in_journal: 3,
      waiting_on_device: 0,
      available: 7,
      left_out: 0,
      undated: 0,
      unavailable: 0,
      selected_originals: 0,
      moved_to_trash_by_owner: 0,
    };
    const zeroCounts = {
      ...baseCounts,
      selected: 0,
      received: 0,
      in_journal: 0,
    };
    const uncoveredEstimates = {
      "30d": {
        photos: 4,
        days: 2,
        segments: 2,
        thoughts: 3,
        delta_photos: 4,
        delta_days: 2,
        delta_segments: 2,
        delta_thoughts: 3,
        covered: false,
      },
      all: {
        photos: 12,
        days: 6,
        segments: 6,
        thoughts: 9,
        delta_photos: 12,
        delta_days: 6,
        delta_segments: 6,
        delta_thoughts: 9,
        covered: false,
      },
    };
    const baseStatus = {
      contract_version: 1,
      collection: { kind: "folder" as const, device_cid: "dev_win_1", folder_id: "fld_work" },
      display_name: "Photos",
      state: "on",
      substate: "steady",
      interpretation: "mixed" as const,
      keep_originals: false,
      counts: baseCounts,
      history_estimates: uncoveredEstimates,
    };

    // 0. Journal detail path builder encodes device_cid per RFC 3986, appends action=history when requested,
    //    and falls back to /app/sources/ when device_cid or folder_id is missing or fails journal_target rules.
    expect(journalFolderDetailPath("f1", "sha256:win+1(a)", false)).toBe(
      "/app/sources/folders/f1?device_cid=sha256%3Awin%2B1%28a%29",
    );
    expect(journalFolderDetailPath("f1", "dev_win_1", true)).toBe(
      "/app/sources/folders/f1?device_cid=dev_win_1&action=history",
    );
    expect(journalFolderDetailPath("f1", "dev/win+1", false)).toBe("/app/sources/");
    expect(journalFolderDetailPath("f1", null, true)).toBe("/app/sources/");
    expect(journalFolderDetailPath("f1", "   ", false)).toBe("/app/sources/");
    expect(journalFolderDetailPath("../bad", "dev_win_1", false)).toBe("/app/sources/");

    // 1. Legacy journal (null or false) hides all folder-photo UI and preserves photos kind switch.
    const folder = makeFolder({ mode: "on", photo_path_opted_in: false });
    expect(photoSectionPresentation(makeDoc({ journal_lists_folder_photos: null }), folder).showSection).toBe(false);
    expect(photoSectionPresentation(makeDoc({ journal_lists_folder_photos: false }), folder).showSection).toBe(false);
    renderDesk(makeDoc({ journal_lists_folder_photos: false, folders: [folder] }), { selected: folder.id });
    expect(byId(ids["settings.sources.folders.photosSection"])).toBeNull();

    // 2. Unchecked photos kind hides folder-photo UI even when capability is advertised.
    const noPhotos = makeFolder({
      mode: "on",
      kinds: { ...DEFAULT_KINDS, photos: false },
      photo_path_opted_in: true,
    });
    renderDesk(makeDoc({ journal_lists_folder_photos: true, folders: [noPhotos] }), { selected: noPhotos.id });
    expect(byId(ids["settings.sources.folders.photosSection"])).toBeNull();

    // 3. Existing folder with capability on, opt-in off: opt-in toggle sends include_history: false.
    renderDesk(makeDoc({ journal_lists_folder_photos: true, folders: [folder] }), { selected: folder.id });
    expect(byId(ids["settings.sources.folders.photosSection"])).not.toBeNull();
    const useSwitch = byId(ids["settings.sources.folders.photosUseSelection"]) as HTMLInputElement;
    expect(useSwitch).not.toBeNull();
    expect(useSwitch.checked).toBe(false);
    expect(byId(ids["settings.sources.folders.photosInterpretation"])).toBeNull();
    expect(byId(ids["settings.sources.folders.photosKeepOriginals"])).toBeNull();
    expect(byId(ids["settings.sources.folders.photosScanOlder"])).toBeNull();
    expect(byId(ids["settings.sources.folders.photosOpenJournal"])).toBeNull();
    expect(byId(ids["settings.sources.folders.photosStatus"])).toBeNull();

    invokeMock.mockClear();
    useSwitch.checked = true;
    useSwitch.dispatchEvent(new Event("change", { bubbles: true }));
    expect(invokeMock).toHaveBeenCalledWith("folders_action", {
      request: { op: "set_photo_path", id: folder.id, enabled: true, include_history: false },
    });
    await flush();

    // 4. Existing opted-in folder with held-out older photos: shows future-only caption,
    //    scan older photos action (metadata-only ScanOlderPhotoHistory), and quiet open-journal link.
    const heldOut = makeFolder({
      mode: "on",
      photo_path_opted_in: true,
      photo_interpretation: "mixed",
      keep_originals: false,
      photo_history_opted_in: false,
      has_held_out_photo_history: true,
      older_photo_history_scanned: false,
      photo_status: { ...baseStatus, counts: zeroCounts },
    });
    renderDesk(makeDoc({ journal_lists_folder_photos: true, folders: [heldOut] }), { selected: heldOut.id });
    expect(byId(ids["settings.sources.folders.photosSection"])?.textContent).toContain(
      t("windows.folders.photos.futureonlynote"),
    );
    expect(byId(ids["settings.sources.folders.photosStatus"])?.textContent).toContain(
      t("windows.folders.photos.statuswaitingnew"),
    );

    const interpRadios = Array.from(
      byId(ids["settings.sources.folders.photosInterpretation"])!.querySelectorAll<HTMLInputElement>("input[type=radio]"),
    );
    expect(interpRadios.map((r) => r.value)).toEqual(["mixed", "personal_photo_collection"]);

    invokeMock.mockClear();
    const personalRadio = interpRadios[1];
    personalRadio.checked = true;
    personalRadio.dispatchEvent(new Event("change", { bubbles: true }));
    expect(invokeMock).toHaveBeenCalledWith("folders_action", {
      request: {
        op: "set_photo_interpretation",
        id: heldOut.id,
        interpretation: "personal_photo_collection",
      },
    });
    await flush();

    invokeMock.mockClear();
    const keepOriginals = byId(ids["settings.sources.folders.photosKeepOriginals"]) as HTMLInputElement;
    keepOriginals.checked = true;
    keepOriginals.dispatchEvent(new Event("change", { bubbles: true }));
    expect(invokeMock).toHaveBeenCalledWith("folders_action", {
      request: { op: "set_keep_originals", id: heldOut.id, enabled: true },
    });
    await flush();

    invokeMock.mockClear();
    byId(ids["settings.sources.folders.photosScanOlder"])?.click();
    expect(invokeMock).toHaveBeenCalledWith("folders_action", {
      request: { op: "scan_older_photo_history", id: heldOut.id },
    });
    expect(invokeMock).not.toHaveBeenCalledWith(
      "folders_action",
      expect.objectContaining({ request: expect.objectContaining({ op: "include_photo_history" }) }),
    );
    await flush();

    invokeMock.mockClear();
    const quietOpen = byId(ids["settings.sources.folders.photosOpenJournal"]) as HTMLButtonElement;
    expect(quietOpen.textContent).toBe(t("windows.folders.photos.openjournal"));
    expect(quietOpen.classList.contains("desk-folder-primary")).toBe(false);
    quietOpen.click();
    expect(invokeMock).toHaveBeenCalledWith("open_journal_path", {
      path: "/app/sources/folders/fld_work?device_cid=dev_win_1",
    });
    await flush();

    // 5. Scanning, scan-paused, awaiting initial choice, and paused states.
    const scanning = makeFolder({
      ...heldOut,
      has_held_out_photo_history: false,
      photo_status: { ...baseStatus, state: "setting_up", substate: "scanning", counts: zeroCounts },
    });
    renderDesk(makeDoc({ journal_lists_folder_photos: true, folders: [scanning] }), { selected: scanning.id });
    expect(byId(ids["settings.sources.folders.photosScanOlder"])).toBeNull();
    expect(byId(ids["settings.sources.folders.photosStatus"])?.textContent).toContain(
      t("windows.folders.photos.statusscanning"),
    );

    const scanPaused = makeFolder({
      ...scanning,
      photo_status: { ...baseStatus, state: "setting_up", substate: "scan_paused", counts: zeroCounts },
    });
    renderDesk(makeDoc({ journal_lists_folder_photos: true, folders: [scanPaused] }), { selected: scanPaused.id });
    expect(byId(ids["settings.sources.folders.photosStatus"])?.textContent).toContain(
      t("windows.folders.photos.statusscanpaused"),
    );

    const chooseRange = makeFolder({
      ...scanning,
      photo_status: { ...baseStatus, state: "setting_up", substate: "choose", counts: zeroCounts },
    });
    renderDesk(makeDoc({ journal_lists_folder_photos: true, folders: [chooseRange] }), { selected: chooseRange.id });
    expect(byId(ids["settings.sources.folders.photosStatus"])?.textContent).toContain(
      t("windows.folders.photos.statuschoose"),
    );
    const chooseBtn = byId(ids["settings.sources.folders.photosOpenJournal"]) as HTMLButtonElement;
    expect(chooseBtn.textContent).toBe(t("windows.folders.photos.chooseinjournal"));
    expect(chooseBtn.classList.contains("desk-folder-primary")).toBe(true);
    invokeMock.mockClear();
    chooseBtn.click();
    expect(invokeMock).toHaveBeenCalledWith("open_journal_path", {
      path: "/app/sources/folders/fld_work?device_cid=dev_win_1&action=history",
    });
    await flush();

    // Missing or invalid device_cid falls back safely to /app/sources/; RFC 3986 reserved chars stay percent-encoded.
    const missingCid = makeFolder({
      ...chooseRange,
      photo_status: { ...chooseRange.photo_status!, collection: null },
    });
    renderDesk(makeDoc({ journal_lists_folder_photos: true, folders: [missingCid] }), { selected: missingCid.id });
    invokeMock.mockClear();
    byId(ids["settings.sources.folders.photosOpenJournal"])?.click();
    expect(invokeMock).toHaveBeenCalledWith("open_journal_path", { path: "/app/sources/" });
    await flush();

    const colonCid = makeFolder({
      ...chooseRange,
      photo_status: {
        ...chooseRange.photo_status!,
        collection: { kind: "folder", folder_id: "fld_work", device_cid: "sha256:abc(1)" },
      },
    });
    renderDesk(makeDoc({ journal_lists_folder_photos: true, folders: [colonCid] }), { selected: colonCid.id });
    invokeMock.mockClear();
    byId(ids["settings.sources.folders.photosOpenJournal"])?.click();
    expect(invokeMock).toHaveBeenCalledWith("open_journal_path", {
      path: "/app/sources/folders/fld_work?device_cid=sha256%3Aabc%281%29&action=history",
    });
    await flush();

    const unsafeCid = makeFolder({
      ...chooseRange,
      photo_status: {
        ...chooseRange.photo_status!,
        collection: { kind: "folder", folder_id: "fld_work", device_cid: "../bad#cid" },
      },
    });
    renderDesk(makeDoc({ journal_lists_folder_photos: true, folders: [unsafeCid] }), { selected: unsafeCid.id });
    invokeMock.mockClear();
    byId(ids["settings.sources.folders.photosOpenJournal"])?.click();
    expect(invokeMock).toHaveBeenCalledWith("open_journal_path", { path: "/app/sources/" });
    await flush();

    const pausedPhotos = makeFolder({
      ...heldOut,
      has_held_out_photo_history: false,
      photo_history_opted_in: true,
      photo_status: { ...baseStatus, state: "paused", counts: zeroCounts, recognized_export: { kind: "other_export" } },
    });
    renderDesk(makeDoc({ journal_lists_folder_photos: true, folders: [pausedPhotos] }), { selected: pausedPhotos.id });
    expect(byId(ids["settings.sources.folders.photosStatus"])?.textContent).toContain(
      t("windows.folders.photos.statuspaused"),
    );
    expect(byId(ids["settings.sources.folders.photosExportNotice"])?.textContent).toBe(
      t("windows.folders.photos.exportgeneric"),
    );

    const inJournalOnly = makeFolder({
      ...pausedPhotos,
      photo_status: { ...baseStatus, state: "on", counts: { ...zeroCounts, in_journal: 2 } },
    });
    renderDesk(makeDoc({ journal_lists_folder_photos: true, folders: [inJournalOnly] }), { selected: inJournalOnly.id });
    expect(byId(ids["settings.sources.folders.photosStatus"])?.textContent).toContain("2");

    const noneYet = makeFolder({
      ...pausedPhotos,
      photo_status: { ...baseStatus, state: "on", counts: zeroCounts, history_estimates: {} },
    });
    renderDesk(makeDoc({ journal_lists_folder_photos: true, folders: [noneYet] }), { selected: noneYet.id });
    expect(byId(ids["settings.sources.folders.photosStatus"])?.textContent).toContain(
      t("windows.folders.photos.statusnone"),
    );

    // Failed journal open surfaces inline error without breaking the card, and ignores late rejection after folder switch.
    invokeMock.mockImplementationOnce(() => Promise.reject(new Error("closed")));
    byId(ids["settings.sources.folders.photosOpenJournal"])?.click();
    await flush();
    expect(byId(ids["settings.sources.folders.photosSection"])?.textContent).toContain(
      t("windows.addmore.openfailed"),
    );
    let rejectLateOpen!: (err: Error) => void;
    invokeMock.mockImplementationOnce(
      () => new Promise((_resolve, reject) => {
        rejectLateOpen = reject;
      }),
    );
    byId(ids["settings.sources.folders.photosOpenJournal"])?.click();
    const otherFolder = makeFolder({ ...noneYet, id: "fld_other", name: "Trips" });
    renderDesk(makeDoc({ journal_lists_folder_photos: true, folders: [noneYet, otherFolder] }), {
      selected: otherFolder.id,
    });
    rejectLateOpen(new Error("late failure"));
    await flush();
    expect(byId(ids["settings.sources.folders.photosSection"])?.textContent).not.toContain(
      t("windows.addmore.openfailed"),
    );

    // 6. Post-scan new-folder range="none" (older_photo_history_scanned=false) vs post-scan-older
    //    (older_photo_history_scanned=true), and active counts taking priority over waiting/scanned prompts.
    const newOnlyOlder = makeFolder({
      mode: "on",
      photo_path_opted_in: true,
      photo_history_opted_in: false,
      has_held_out_photo_history: false,
      older_photo_history_scanned: false,
      photo_status: { ...baseStatus, counts: zeroCounts },
    });
    renderDesk(makeDoc({ journal_lists_folder_photos: true, folders: [newOnlyOlder] }), { selected: newOnlyOlder.id });
    expect(byId(ids["settings.sources.folders.photosStatus"])?.textContent).toContain(
      t("windows.folders.photos.statusnewonlyolder"),
    );
    const chooseOlderNew = byId(ids["settings.sources.folders.photosOpenJournal"]) as HTMLButtonElement;
    expect(chooseOlderNew.textContent).toBe(t("windows.folders.photos.chooseolderinjournal"));
    expect(chooseOlderNew.classList.contains("desk-folder-primary")).toBe(true);

    const olderScanned = makeFolder({ ...newOnlyOlder, older_photo_history_scanned: true });
    renderDesk(makeDoc({ journal_lists_folder_photos: true, folders: [olderScanned] }), { selected: olderScanned.id });
    expect(byId(ids["settings.sources.folders.photosStatus"])?.textContent).toContain(
      t("windows.folders.photos.statusolderscanned"),
    );

    const freshArrivalWhileUncovered = makeFolder({
      ...olderScanned,
      photo_status: {
        ...baseStatus,
        counts: { ...zeroCounts, selected: 1, in_journal: 1 },
      },
    });
    renderDesk(makeDoc({ journal_lists_folder_photos: true, folders: [freshArrivalWhileUncovered] }), {
      selected: freshArrivalWhileUncovered.id,
    });
    expect(byId(ids["settings.sources.folders.photosStatus"])?.textContent).toContain("1 of 1");
    const secondaryChooseOlder = byId(ids["settings.sources.folders.photosOpenJournal"]) as HTMLButtonElement;
    expect(secondaryChooseOlder.textContent).toBe(t("windows.folders.photos.chooseolderinjournal"));
    expect(secondaryChooseOlder.classList.contains("desk-folder-primary")).toBe(false);

    // 7. Active confirmed folder with all conditional detail lines + Google Takeout export notice.
    const detailed = makeFolder({
      mode: "on",
      photo_path_opted_in: true,
      photo_history_opted_in: true,
      has_held_out_photo_history: false,
      photo_status: {
        ...baseStatus,
        counts: {
          ...baseCounts,
          waiting_on_device: 2,
          unavailable: 1,
          selected_originals: 3,
          undated: 4,
        },
        recognized_export: { kind: "google_takeout", marker: "Takeout/Google Photos", note: "" },
      },
    });
    renderDesk(makeDoc({ journal_lists_folder_photos: true, folders: [detailed] }), { selected: detailed.id });
    expect(byId(ids["settings.sources.folders.photosScanOlder"])).toBeNull();
    const statusText = byId(ids["settings.sources.folders.photosStatus"])?.textContent ?? "";
    expect(statusText).toContain("3 of 5");
    expect(statusText).toContain("2");
    expect(statusText).toContain("1");
    expect(statusText).toContain("3");
    expect(statusText).toContain("4");
    expect(byId(ids["settings.sources.folders.photosExportNotice"])?.textContent).toBe(
      t("windows.folders.photos.exporttakeout"),
    );

    // 8. Setting-up folder shows setup intro, interpretation + keep originals, and ordinary span activity-only note.
    const settingUp = makeFolder({
      mode: "setting_up",
      returning: false,
      photo_path_opted_in: false,
      photo_status: null,
    });
    renderDesk(makeDoc({ journal_lists_folder_photos: true, folders: [settingUp] }), { selected: settingUp.id });
    expect(byId(ids["settings.sources.folders.photosUseSelection"])).toBeNull();
    expect(byId(ids["settings.sources.folders.photosSection"])?.textContent).toContain(
      t("windows.folders.photos.setupintro"),
    );
    expect(byId(ids["settings.sources.folders.photosInterpretation"])).not.toBeNull();
    expect(byId(ids["settings.sources.folders.photosKeepOriginals"])).not.toBeNull();
    expect(byId(ids["settings.sources.folders.photosScanOlder"])).toBeNull();
    expect(byId(ids["settings.sources.folders.photosStatus"])).toBeNull();
    expect(byId(ids["settings.sources.folders.photosSpanNote"])?.textContent).toBe(
      t("windows.folders.photos.spanactivityonly"),
    );

    // Changing the ordinary activity span during setup previews/confirms activity only — never calls include_photo_history.
    invokeMock.mockClear();
    const allSpanRadio = byId(ids["settings.sources.folders.span"])!.querySelector<HTMLInputElement>(
      'input[value="all"]',
    )!;
    allSpanRadio.checked = true;
    allSpanRadio.dispatchEvent(new Event("change", { bubbles: true }));
    expect(invokeMock).toHaveBeenCalledWith("folders_action", {
      request: { op: "preview", id: settingUp.id, span: "all" },
    });
    expect(invokeMock).not.toHaveBeenCalledWith(
      "folders_action",
      expect.objectContaining({ request: expect.objectContaining({ op: "include_photo_history" }) }),
    );
    await flush();
  });

  it("renders software packages in setup preview and active folder page with backslash paths, show-all, staysnote, and confirmation", async () => {
    // Hidden on off folder and when neither included nor any excluded packages.
    const plain = makeFolder({ mode: "setting_up", returning: false, preview: { span: "thirty_days", total_items: 1, content_items: 1, content_bytes: 100, metadata_only_items: 0, notes: 1, documents: 0, transcripts: 0, screenshots: 0, photos: 0, other: 0, unreadable: 0, failed: false } });
    renderDesk(makeDoc({ folders: [plain] }), { selected: plain.id });
    expect(pane().querySelector("[data-software-packages]")).toBeNull();

    const offWithPkgs = makeFolder({ mode: "off", excluded_packages: ["app/node_modules"] });
    renderDesk(makeDoc({ folders: [offWithPkgs] }), { selected: offWithPkgs.id });
    expect(pane().querySelector("[data-software-packages]")).toBeNull();

    // First setup with 5 excluded packages: shows first 3 with `\` separators + show-all button, no staysnote, no confirmation.
    const fivePkgs = [
      "a/node_modules",
      "b/node_modules",
      "c/target",
      "d/venv",
      "e/build",
    ];
    const firstSetup = makeFolder({
      mode: "setting_up",
      returning: false,
      excluded_packages: fivePkgs,
      preview: {
        span: "thirty_days",
        total_items: 2,
        content_items: 2,
        content_bytes: 200,
        metadata_only_items: 0,
        notes: 2,
        documents: 0,
        transcripts: 0,
        screenshots: 0,
        photos: 0,
        other: 0,
        unreadable: 0,
        failed: false,
        excluded_packages: fivePkgs,
      },
    });
    renderDesk(makeDoc({ folders: [firstSetup] }), { selected: firstSetup.id });
    const setupBlock = pane().querySelector<HTMLElement>('[data-software-packages="setup"]')!;
    expect(setupBlock).not.toBeNull();
    expect(setupBlock.querySelector("h4")?.textContent).toBe(t("windows.folders.software.leftout"));
    expect(Array.from(setupBlock.querySelectorAll("li")).map((li) => li.textContent)).toEqual([
      "a\\node_modules",
      "b\\node_modules",
      "c\\target",
    ]);
    expect(setupBlock.textContent).toContain(t("windows.folders.software.offnote"));
    expect(setupBlock.textContent).not.toContain(t("windows.folders.software.staysnote"));

    // Expanding show-all reveals all 5 paths in place.
    const showAll = setupBlock.querySelector<HTMLButtonElement>('[data-software-show-all="true"]')!;
    expect(showAll.textContent).toBe(t("windows.folders.software.showall", { count: "5" }));
    showAll.click();
    const expandedBlock = pane().querySelector<HTMLElement>('[data-software-packages="setup"]')!;
    expect(expandedBlock.querySelectorAll("li")).toHaveLength(5);
    expect(expandedBlock.querySelector('[data-software-show-all="true"]')).toBeNull();

    // Turning ON in setup has no confirmation and refreshes preview.
    invokeMock.mockClear();
    const setupEnabled = makeFolder({
      ...firstSetup,
      include_software_packages: true,
      excluded_packages: [],
      preview: { ...firstSetup.preview!, excluded_packages: [] },
    });
    invokeMock.mockImplementation((cmd: string) =>
      Promise.resolve(cmd === "folders_action" ? makeDoc({ folders: [setupEnabled] }) : null),
    );
    const setupToggle = expandedBlock.querySelector<HTMLInputElement>('[data-software-toggle="true"]')!;
    setupToggle.checked = true;
    setupToggle.dispatchEvent(new Event("change", { bubbles: true }));
    await flush();
    expect(invokeMock).toHaveBeenCalledWith("folders_action", {
      request: { op: "set_include_software_packages", id: firstSetup.id, enabled: true },
    });
    expect(invokeMock).toHaveBeenCalledWith("folders_action", {
      request: { op: "preview", id: firstSetup.id, span: "thirty_days" },
    });

    // Setup ON state omits heading and list, keeps switch ON + onnote, and stays visible during loading/failed preview.
    const loadingOn = makeFolder({ ...setupEnabled, preview: null });
    renderDesk(makeDoc({ folders: [loadingOn] }), { selected: loadingOn.id });
    const loadingBlock = pane().querySelector<HTMLElement>('[data-software-packages="setup"]')!;
    expect(loadingBlock).not.toBeNull();
    expect(loadingBlock.querySelector("h4")).toBeNull();
    expect(loadingBlock.querySelector("ul")).toBeNull();
    expect(loadingBlock.textContent).toContain(t("windows.folders.software.onnote"));

    // Returning setup with software_packages_rechecking stays visible with staysnote on its own element.
    const recheckingSetup = makeFolder({
      mode: "setting_up",
      returning: true,
      include_software_packages: false,
      excluded_packages: [],
      software_packages_rechecking: true,
      preview: null,
    });
    renderDesk(makeDoc({ folders: [recheckingSetup] }), { selected: recheckingSetup.id });
    const recheckBlock = pane().querySelector<HTMLElement>('[data-software-packages="setup"]')!;
    expect(recheckBlock).not.toBeNull();
    const noteEls = Array.from(recheckBlock.querySelectorAll("p")).map((p) => p.textContent);
    expect(noteEls).toContain(t("windows.folders.software.offnote"));
    expect(noteEls).toContain(t("windows.folders.software.staysnote"));

    // Active folder page: shows section after kinds with staysnote, requires confirmation to turn ON,
    // and is NOT duplicated inside "bring in older files" preview while refreshing it on confirm.
    const activeOff = makeFolder({
      mode: "on",
      returning: true,
      include_software_packages: false,
      excluded_packages: ["sdk/cores"],
    });
    renderDesk(makeDoc({ folders: [activeOff] }), { selected: activeOff.id });
    const detailBlock = pane().querySelector<HTMLElement>('[data-software-packages="detail"]')!;
    expect(detailBlock).not.toBeNull();
    expect(detailBlock.querySelector("h3")?.textContent).toBe(t("windows.folders.software.leftout"));
    expect(detailBlock.querySelector("li")?.textContent).toBe("sdk\\cores");
    const detailNotes = Array.from(detailBlock.querySelectorAll("p")).map((p) => p.textContent);
    expect(detailNotes).toContain(t("windows.folders.software.offnote"));
    expect(detailNotes).toContain(t("windows.folders.software.staysnote"));

    // Open "bring in older files": software block stays ONLY in detail, not duplicated in preview card.
    invokeMock.mockResolvedValue(makeDoc({ folders: [activeOff] }));
    const bringOlderBtn = Array.from(pane().querySelectorAll("button")).find(
      (b) => b.textContent === t("windows.folders.bringinolder"),
    )!;
    bringOlderBtn.click();
    await flush();
    expect(pane().querySelectorAll("[data-software-packages]")).toHaveLength(1);
    expect(pane().querySelector('[data-software-packages="setup"]')).toBeNull();

    // Toggling ON shows inline confirmation card without invoking yet.
    invokeMock.mockClear();
    const detailToggle = pane().querySelector<HTMLInputElement>('[data-software-toggle="true"]')!;
    detailToggle.checked = true;
    detailToggle.dispatchEvent(new Event("change", { bubbles: true }));
    expect(invokeMock).not.toHaveBeenCalled();
    const confirmBox = pane().querySelector<HTMLElement>('[data-software-confirm="true"]')!;
    expect(confirmBox).not.toBeNull();
    expect(confirmBox.textContent).toContain(t("windows.folders.software.confirmtitle"));
    expect(confirmBox.textContent).toContain(t("windows.folders.software.confirmbody"));

    // Confirming invokes set_include_software_packages(true) and refreshes open older-files preview.
    const activeOn = makeFolder({
      ...activeOff,
      include_software_packages: true,
      excluded_packages: [],
    });
    invokeMock.mockImplementation((cmd: string) =>
      Promise.resolve(cmd === "folders_action" ? makeDoc({ folders: [activeOn] }) : null),
    );
    const confirmBtn = Array.from(confirmBox.querySelectorAll("button")).find(
      (b) => b.textContent === t("windows.folders.software.confirmaction"),
    )!;
    confirmBtn.click();
    await flush();
    expect(invokeMock).toHaveBeenCalledWith("folders_action", {
      request: { op: "set_include_software_packages", id: activeOff.id, enabled: true },
    });
    expect(invokeMock).toHaveBeenCalledWith("folders_action", {
      request: { op: "preview", id: activeOff.id, span: "thirty_days" },
    });

    // Active ON shows heading (`software packages`), no list, onnote, and turns OFF immediately.
    const onBlock = pane().querySelector<HTMLElement>('[data-software-packages="detail"]')!;
    expect(onBlock.querySelector("h3")?.textContent).toBe(t("windows.folders.software.heading"));
    expect(onBlock.querySelector("ul")).toBeNull();
    expect(onBlock.textContent).toContain(t("windows.folders.software.onnote"));
    invokeMock.mockClear();
    invokeMock.mockImplementation((cmd: string) =>
      Promise.resolve(cmd === "folders_action" ? makeDoc({ folders: [activeOff] }) : null),
    );
    const onToggle = onBlock.querySelector<HTMLInputElement>('[data-software-toggle="true"]')!;
    onToggle.checked = false;
    onToggle.dispatchEvent(new Event("change", { bubbles: true }));
    await flush();
    expect(invokeMock).toHaveBeenCalledWith("folders_action", {
      request: { op: "set_include_software_packages", id: activeOff.id, enabled: false },
    });
    expect(pane().querySelector('[data-software-confirm="true"]')).toBeNull();
    invokeMock.mockResolvedValue(null);
  });
});
