// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

import { beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";

import { automationContract } from "../src/lib/contract";
import * as app from "../src/main";
import {
  exclusionRules,
  exclusionsDump,
  faultedSourceDump,
  micDeviceList,
  micView,
  notPairedDump,
  observingDump,
  pausedDump,
  updateView,
  type UpdateDisplayKind,
} from "./fixtures";

const ids = automationContract.automation_ids;
const invokeMock = vi.mocked(invoke);
const STORE_APPS_LABEL =
  "store apps (all). apps from the Microsoft Store share one entry, so excluding it excludes all of them";
const EXCLUSION_BOUNDARY =
  "a window that closes or moves can appear for up to one frame before exclusion applies.";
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

function absent(id: string): void {
  expect(byId(id)).toBeNull();
}

describe("settings renderer characterization", () => {
  beforeEach(() => {
    resetRoot();
    invokeMock.mockReset();
    invokeMock.mockResolvedValue(undefined as never);
  });

  it("renders the observing home emitted ids", () => {
    const dump = observingDump();
    app.__test__.setRoute("home");
    app.__test__.setHealth(dump);

    app.__test__.renderSettings(dump);

    present(ids["settings.window.root"]);
    expect(present(ids["settings.status.appState.state"]).textContent).toBe("on");
  });

  it("omits the kinship intro on not-paired home", () => {
    const dump = notPairedDump();
    app.__test__.setRoute("home");
    app.__test__.setHealth(dump);

    app.__test__.renderSettings(dump);

    absent(ids["settings.home.kinship"]);
  });

  it("omits the kinship intro once paired", () => {
    const dump = observingDump();
    app.__test__.setRoute("home");
    app.__test__.setHealth(dump);

    app.__test__.renderSettings(dump);

    absent(ids["settings.home.kinship"]);
  });

  it("omits the kinship intro on a later not-paired render, once already shown once", () => {
    const dump = notPairedDump();
    app.__test__.setRoute("home");
    app.__test__.setHealth(dump);

    app.__test__.renderSettings(dump);
    absent(ids["settings.home.kinship"]);

    app.__test__.renderSettings(dump);

    absent(ids["settings.home.kinship"]);
  });

  it.each(["pairing", "failed"] as const)(
    "omits the kinship intro while %s",
    (phase) => {
      const base = notPairedDump();
      const dump = {
        ...base,
        sync: { ...base.sync, pairing: { ...base.sync.pairing, phase } },
      };
      app.__test__.setRoute("home");
      app.__test__.setHealth(dump);

      app.__test__.renderSettings(dump);

      absent(ids["settings.home.kinship"]);
    },
  );

  it("renders the observing sources emitted ids", () => {
    const dump = observingDump();
    app.__test__.setRoute("sources");
    app.__test__.setHealth(dump);

    app.__test__.renderSettings(dump);

    present(ids["settings.sources.screen.state"]);
    present(ids["settings.sources.systemAudio.state"]);
    present(ids["settings.sources.mic.state"]);
    present(ids["settings.sources.desktopActivity.state"]);
  });

  it("renders a bounded pause state on home", () => {
    const dump = pausedDump(900);
    app.__test__.setRoute("home");
    app.__test__.setHealth(dump, 1_700_000_000);

    app.__test__.renderSettings(dump);

    expect(present(ids["settings.status.appState.state"]).textContent).toContain(
      "paused, 15 min left",
    );
  });

  it("renders not-paired journal state", () => {
    const dump = notPairedDump();
    app.__test__.setRoute("journal");
    app.__test__.setHealth(dump);

    app.__test__.renderSettings(dump);

    present(ids["settings.pairing.state"]);
    present(ids["settings.pairing.mark"]);
    expect(document.querySelector('[data-automation-id="settings.pairing.journal"]')).toBeNull();
    present(ids["settings.pairing.input"]);
    present(ids["settings.pairing.submit"]);
    expect(present(ids["settings.status.upload.state"]).textContent).toContain("not paired");
  });

  it("renders the generic failed-pairing sentence for http_403", () => {
    const base = notPairedDump();
    const dump = {
      ...base,
      sync: {
        ...base.sync,
        pairing: {
          ...base.sync.pairing,
          phase: "failed" as const,
          detail: "http_403",
        },
      },
    };
    app.__test__.setRoute("journal");
    app.__test__.setHealth(dump);

    app.__test__.renderSettings(dump);

    expect(present(ids["settings.pairing.state"]).textContent).toBe(
      "pairing didn't go through. get a new pairing link from your journal and try again.",
    );
  });

  it("renders a faulted required source without its raw detail", () => {
    const dump = faultedSourceDump();
    app.__test__.setRoute("sources");
    app.__test__.setHealth(dump);

    app.__test__.renderSettings(dump);

    const screenState = present(ids["settings.sources.screen.state"]).textContent;
    expect(screenState).toContain("needs permission");
    expect(screenState).not.toContain("screen denied");
    present(ids["settings.sources.systemAudio.state"]);
    present(ids["settings.sources.mic.state"]);
    present(ids["settings.sources.desktopActivity.state"]);
  });

  it("renders exclusions chips and filters the app picker", () => {
    const dump = exclusionsDump();
    const rules = exclusionRules({ exes: ["secret.exe", "notes.exe"], titles: ["banking", "medical"] });
    app.__test__.setRoute("privacy");
    app.__test__.setHealth(dump);
    app.__test__.setExclusions(rules);
    app.__test__.setRunningApps([
      { exe_name: "solstone-windows-app.exe", display_name: "solstone" },
      { exe_name: "secret.exe", display_name: "Secret" },
      { exe_name: "browser.exe", display_name: "Browser" },
    ]);

    app.__test__.renderSettings(dump);

    const apps = present(ids["settings.exclusions.appsList"]);
    const titles = present(ids["settings.exclusions.titlesList"]);
    expect(apps.children).toHaveLength(2);
    expect(titles.children).toHaveLength(2);
    for (const chip of Array.from(apps.children)) {
      expect(chip.querySelector("button")?.textContent).toBe("×");
    }
    for (const chip of Array.from(titles.children)) {
      expect(chip.querySelector("button")?.textContent).toBe("×");
    }

    const select = present(ids["settings.exclusions.appInput"]) as HTMLSelectElement;
    const options = Array.from(select.options).map((option) => option.value);
    expect(options).toContain("browser.exe");
    expect(options).not.toContain("solstone-windows-app.exe");
    expect(options).not.toContain("secret.exe");
    present(ids["settings.exclusions.activity"]);
  });

  it("renders store-app label, boundary caption, and unchanged exclusion activity", () => {
    const dump = exclusionsDump();
    const rules = exclusionRules({ exes: [], titles: [] });
    app.__test__.setRoute("privacy");
    app.__test__.setHealth(dump);
    app.__test__.setExclusions(rules);
    app.__test__.setRunningApps([
      { exe_name: "applicationframehost.exe", display_name: "Some Window" },
    ]);

    app.__test__.renderSettings(dump);

    const select = present(ids["settings.exclusions.appInput"]) as HTMLSelectElement;
    const storeOption = Array.from(select.options).find(
      (option) => option.value === "applicationframehost.exe",
    );
    expect(storeOption?.textContent).toBe(STORE_APPS_LABEL);
    expect(storeOption?.value).toBe("applicationframehost.exe");
    expect(
      Array.from(document.querySelectorAll("div")).some(
        (el) => el.textContent === EXCLUSION_BOUNDARY,
      ),
    ).toBe(true);
    expect(present(ids["settings.exclusions.activity"]).textContent).toBe(
      "1 frame kept out of your journal this session · 3 more reached your journal with an excluded window blacked out",
    );
  });

  it("renders one microphone row per ordered device", () => {
    const dump = observingDump();
    app.__test__.setRoute("sources");
    app.__test__.setHealth(dump);
    app.__test__.setMic(micView());
    app.__test__.setMicDevices(micDeviceList());

    app.__test__.renderSettings(dump);

    const list = present(ids["settings.mic.devices"]);
    const rows = Array.from(list.children) as HTMLElement[];
    expect(rows).toHaveLength(3);
    expect(rows.map((row) => row.textContent)).toEqual([
      "↑↓USB Mic · activedisable",
      "↑↓Array Micenable",
      "↑↓Webcam Micdisable",
    ]);
    const disabledLabel = Array.from(rows[1].querySelectorAll("span")).find((span) =>
      span.textContent?.startsWith("Array Mic"),
    ) as HTMLElement;
    expect(disabledLabel.style.textDecoration).toBe("line-through");
    expect(rows[0].textContent).toContain(" · active");
    present(ids["settings.mic.active"]);
    expect(present(ids["settings.mic.gain"]).querySelectorAll("button")).toHaveLength(4);
  });

  it("renders storage route with location, static captions, and no retention selector", () => {
    const dump = observingDump();
    app.__test__.setRoute("storage");
    app.__test__.setHealth(dump);
    app.__test__.setStorage({
      root: "C:\\Users\\me\\AppData\\Local\\Solstone\\segments",
      bytes: 1048576,
    });

    app.__test__.renderSettings(dump);

    const dirEl = present(ids["settings.status.segmentDir"]);
    expect(dirEl.textContent).toBe("C:\\Users\\me\\AppData\\Local\\Solstone\\segments");
    expect(document.body.textContent).toContain(
      "segments that have not reached your journal stay on this PC until your journal confirms receipt, or until you choose to delete a held item in technical details.",
    );
    expect(document.body.textContent).toContain(
      "a segment is a 5-minute local bundle that stays here until your journal receives it.",
    );
    expect(document.querySelector('[data-automation-id="settings.retention"]')).toBeNull();
    expect(document.body.textContent).not.toContain("not available right now.");
  });

  it.each([
    ["never_checked", ["state", "lastChecked", "checkNow", "autoCheck", "frequency", "autoDownload"], ["notes", "download", "install", "retry"]],
    ["available", ["state", "lastChecked", "notes", "checkNow", "download", "autoCheck", "frequency", "autoDownload"], ["install", "retry"]],
    ["downloading", ["state", "lastChecked", "autoCheck", "frequency", "autoDownload"], ["notes", "checkNow", "download", "install", "retry"]],
    ["staged", ["state", "lastChecked", "checkNow", "install", "autoCheck", "frequency", "autoDownload"], ["notes", "download", "retry"]],
    ["failed", ["state", "lastChecked", "checkNow", "retry", "autoCheck", "frequency", "autoDownload"], ["notes", "download", "install"]],
  ] as Array<[UpdateDisplayKind, string[], string[]]>)(
    "renders the %s updates emitted-id subset",
    (display, expected, excluded) => {
      const dump = observingDump();
      app.__test__.setRoute("updates");
      app.__test__.setHealth(dump);
      app.__test__.setUpdate(updateView(display));

      app.__test__.renderSettings(dump);

      for (const key of expected) {
        present(ids[`settings.updates.${key}`]);
      }
      for (const key of excluded) {
        absent(ids[`settings.updates.${key}`]);
      }
      absent(ids["settings.updates.cancel"]);
    },
  );

  it.each([null, 1_700_000_000])("keeps one clock and a working check for quiet history at %s", (when) => {
    const dump = observingDump();
    app.__test__.setRoute("updates");
    app.__test__.setHealth(dump);
    app.__test__.setUpdate(updateView("quiet", { last_checked_at: when, available_version: "2.0.86" }));
    app.__test__.renderSettings(dump);

    const headline = present(ids["settings.updates.state"]);
    const clock = present(ids["settings.updates.lastChecked"]);
    expect(headline.contains(clock)).toBe(true);
    expect(clock.textContent?.trim()).toBeTruthy();
    for (const key of ["download", "install", "retry", "dismiss", "notes"]) {
      absent(ids[`settings.updates.${key}`]);
    }
    invokeMock.mockClear();
    (present(ids["settings.updates.checkNow"]) as HTMLButtonElement).click();
    expect(invokeMock).toHaveBeenCalledWith("update_check_now");
  });

  it("download failure recovery invokes update_download", async () => {
    const dump = observingDump();
    app.__test__.setRoute("updates");
    app.__test__.setHealth(dump);
    app.__test__.setUpdate(
      updateView("failed", {
        recovery: "download",
        actions: { can_retry: true, can_download: true },
      }),
    );

    app.__test__.renderSettings(dump);

    const retryBtn = present(ids["settings.updates.retry"]) as HTMLButtonElement;
    expect(retryBtn.disabled).toBe(false);

    invokeMock.mockClear();
    retryBtn.click();
    expect(invokeMock).toHaveBeenCalledWith("update_download");
    expect(invokeMock).not.toHaveBeenCalledWith("update_check_now");
  });

  it("check now remains enabled while update is pending restart", () => {
    const dump = observingDump();
    app.__test__.setRoute("updates");
    app.__test__.setHealth(dump);
    app.__test__.setUpdate(
      updateView("staged", {
        actions: { can_check_now: true, can_install: true },
      }),
    );

    app.__test__.renderSettings(dump);

    const checkBtn = present(ids["settings.updates.checkNow"]) as HTMLButtonElement;
    expect(checkBtn.disabled).toBe(false);
  });

  it("renders the about surface with its emitted ids", () => {
    const dump = observingDump();
    resetRoot(ids["about.window.root"]);
    app.__test__.setLabel("about");
    app.__test__.setHealth(dump);

    app.__test__.renderAbout(dump);

    present(ids["about.window.root"]);
    expect(present(ids["about.version"]).textContent).toBe(
      "windows app test-version · windows 11 26100 · x86_64",
    );
    expect(present(ids["about.journalVersion"]).textContent).toBe("unknown");
    expect(present(ids["about.version"]).classList.contains("selectable")).toBe(true);
    expect(present(ids["about.journalVersion"]).classList.contains("selectable")).toBe(true);
  });

  it("renders the about surface with fresh journal version", () => {
    const dump = observingDump();
    dump.sync.journal_version = "0.4.2";
    dump.sync.journal_version_fresh = true;
    dump.sync.journal_display_line = "journal 0.4.2 · ubuntu 24.04 · x86_64";
    resetRoot(ids["about.window.root"]);
    app.__test__.setLabel("about");
    app.__test__.setHealth(dump);

    app.__test__.renderAbout(dump);

    expect(present(ids["about.journalVersion"]).textContent).toBe(
      "journal 0.4.2 · ubuntu 24.04 · x86_64",
    );
  });

  it("renders the about surface with last known journal version", () => {
    const dump = observingDump();
    dump.sync.journal_version = "0.4.2";
    dump.sync.journal_version_fresh = false;
    dump.sync.journal_display_line =
      "journal 0.4.2 · ubuntu 24.04 · x86_64 · last seen 2 minutes ago";
    resetRoot(ids["about.window.root"]);
    app.__test__.setLabel("about");
    app.__test__.setHealth(dump);

    app.__test__.renderAbout(dump);

    expect(present(ids["about.journalVersion"]).textContent).toBe(
      "journal 0.4.2 · ubuntu 24.04 · x86_64 · last seen 2 minutes ago",
    );
  });

  it("renders unknown journal version when unpaired", () => {
    const dump = notPairedDump();
    resetRoot(ids["about.window.root"]);
    app.__test__.setLabel("about");
    app.__test__.setHealth(dump);

    app.__test__.renderAbout(dump);

    expect(present(ids["about.journalVersion"]).textContent).toBe("unknown");
  });
});
