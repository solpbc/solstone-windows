// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
// @vitest-environment jsdom

import "./setup";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { automationContract } from "../src/lib/contract";
import { t } from "../src/i18n";
import * as app from "../src/main";
import { observingDump, pausedDump } from "./fixtures";
import type { CounterDocument } from "../src/shell/derive";

const ids = automationContract.automation_ids;
const invokeMock = vi.mocked(invoke);

type BrowserStatusFixture = {
  capture: "unavailable" | "not_paired" | "permitted" | "paused" | "intake_off";
  delivery: "unknown" | "kept_locally" | "delivered" | "idle" | "failed";
  failure: string | null;
  connected: { brand: string; connected_at_ms: number }[];
  custody: { held_bytes: number; waiting: boolean; full: boolean };
  removable: boolean;
  stores: string[];
};

function resetRoot(): HTMLDivElement {
  document.body.replaceChildren();
  const root = document.createElement("div");
  root.id = "app";
  root.setAttribute("data-automation-id", ids["settings.window.root"]);
  document.body.append(root);
  app.__test__.reset();
  app.__test__.setRoot(root);
  invokeMock.mockReset();
  return root;
}

function browserStatus(overrides: Partial<BrowserStatusFixture> = {}): BrowserStatusFixture {
  return {
    capture: "permitted",
    delivery: "idle",
    failure: null,
    connected: [],
    custody: { held_bytes: 0, waiting: false, full: false },
    removable: false,
    stores: ["chrome", "edge"],
    ...overrides,
  };
}

function renderSources(status: BrowserStatusFixture): void {
  const dump = observingDump();
  app.__test__.setRoute("sources");
  app.__test__.setHealth(dump);
  app.__test__.setBrowser(status);
  app.__test__.renderSettings(dump);
}

describe("browser extension sources offer", () => {
  beforeEach(() => {
    resetRoot();
  });

  const hasButton = (label: string) => Array.from(document.querySelectorAll("button"))
    .some((button) => button.textContent === label);

  it("offers no discard for pages that are only waiting, a full room included", () => {
    const label = t("windows.desktop.shared.copy.sourcesbrowserdiscard");
    const draw = {
      rows: (status: BrowserStatusFixture) => renderSources(status),
      pane: (status: BrowserStatusFixture) => {
        const dump = deskPairedDump();
        app.__test__.setRoute("home");
        app.__test__.setHealth(dump);
        app.__test__.setBrowser(status);
        app.__test__.renderSettings(dump);
        app.__test__.openDeskSource("browsers");
      },
    };
    for (const render of [draw.rows, draw.pane]) {
      resetRoot();
      for (const full of [false, true]) {
        for (const delivery of ["kept_locally", "failed"] as const) {
          const custody = { held_bytes: 4096, waiting: true, full };
          render(browserStatus({ delivery, custody }));
          expect(hasButton(label)).toBe(false);
          render(browserStatus({ delivery, custody, removable: true }));
          expect(hasButton(label)).toBe(true);
        }
      }
    }
  });

  it("closes an open confirm once the pages are no longer refused", () => {
    const custody = { held_bytes: 1, waiting: true, full: false };
    renderSources(browserStatus({ custody, removable: true }));
    Array.from(document.querySelectorAll("button"))
      .find((button) => button.textContent === t("windows.desktop.shared.copy.sourcesbrowserdiscard"))!
      .click();
    const commit = t("windows.desktop.shared.copy.sourcesbrowserdiscardcommit");
    expect(hasButton(commit)).toBe(true);
    renderSources(browserStatus({ custody }));
    expect(hasButton(commit)).toBe(false);
    renderSources(browserStatus({ custody, removable: true }));
    expect(hasButton(commit)).toBe(false);
  });

  it("claims nothing when there was nothing left to discard", async () => {
    const custody = { held_bytes: 1, waiting: true, full: false };
    invokeMock.mockImplementation(async (cmd) => {
      if (cmd === "browser_discard_refused") return "nothing";
      if (cmd === "browser_status") return browserStatus({ custody });
      return null;
    });
    renderSources(browserStatus({ custody, removable: true }));
    const click = (label: string) => Array.from(document.querySelectorAll("button"))
      .find((button) => button.textContent === label)!.click();
    const discard = t("windows.desktop.shared.copy.sourcesbrowserdiscard");
    click(discard);
    click(t("windows.desktop.shared.copy.sourcesbrowserdiscardcommit"));
    await vi.waitFor(() => expect(hasButton(discard)).toBe(false));
    expect(document.body.textContent).not.toContain(t("windows.browser.discarded"));
    expect(document.body.textContent).not.toContain(t("windows.ui.thisstepcouldntfinishtryagain"));
  });

  it("keeps the sources discard action while a discard is unfinished", async () => {
    let attempts = 0;
    invokeMock.mockImplementation(async (cmd) => {
      if (cmd === "browser_discard_refused") return ++attempts === 1 ? "unfinished" : "removed";
      if (cmd === "browser_status") return browserStatus({ removable: attempts === 1 });
      return null;
    });
    renderSources(browserStatus({
      custody: { held_bytes: 1, waiting: true, full: false },
      removable: true,
    }));
    const click = (label: string) => Array.from(document.querySelectorAll("button"))
      .find((button) => button.textContent === label)!.click();
    const discard = () => {
      click(t("windows.desktop.shared.copy.sourcesbrowserdiscard"));
      click(t("windows.desktop.shared.copy.sourcesbrowserdiscardcommit"));
    };
    discard();
    const warning = t("windows.ui.thisstepcouldntfinishtryagain");
    await vi.waitFor(() => expect(document.body.textContent).toContain(warning));
    discard();
    await vi.waitFor(() => expect(attempts).toBe(2));
    await vi.waitFor(() => expect(document.body.textContent).not.toContain(warning));
    expect(invokeMock).not.toHaveBeenCalledWith("browser_reopen_custody");
  });

  it("drops a finished discard once the owner leaves the browsers pane", async () => {
    const custody = { held_bytes: 1, waiting: true, full: false };
    invokeMock.mockImplementation(async (cmd) => {
      if (cmd === "browser_discard_refused") return "removed";
      if (cmd === "browser_status") return browserStatus({ custody });
      return null;
    });
    const dump = deskPairedDump();
    app.__test__.setRoute("home");
    app.__test__.setHealth(dump);
    app.__test__.setBrowser(browserStatus({ custody, removable: true }));
    app.__test__.renderSettings(dump);
    app.__test__.openDeskSource("browsers");
    const click = (label: string) => Array.from(document.querySelectorAll<HTMLButtonElement>(".desk-pane button"))
      .find((button) => button.textContent === label)!.click();
    click(t("windows.desktop.shared.copy.sourcesbrowserdiscard"));
    click(t("windows.desktop.shared.copy.sourcesbrowserdiscardcommit"));
    const done = () => document.querySelector('[data-browser-discard="done"]');
    await vi.waitFor(() => expect(done()).not.toBeNull());
    // Pages still waiting don't take it away while the pane stays open.
    app.__test__.renderSettings(dump);
    expect(done()).not.toBeNull();
    document.querySelector<HTMLButtonElement>(".desk-pane .desk-close")!.click();
    app.__test__.openDeskSource("browsers");
    expect(done()).toBeNull();
  });

  it("renders offer and stores in order when permitted and not connected", () => {
    renderSources(
      browserStatus({
        connected: [],
        capture: "permitted",
        stores: ["chrome", "edge"],
      }),
    );
    expect(
      document.querySelector(
        `[data-automation-id="${ids["settings.sources.browser.offer"]}"]`,
      ),
    ).not.toBeNull();
    expect(
      document.querySelector(
        `[data-automation-id="${ids["settings.sources.browser.stores"]}"]`,
      ),
    ).not.toBeNull();
    const buttons = Array.from(
      document.querySelectorAll<HTMLElement>("[data-brand]"),
    );
    expect(buttons.map((b) => b.dataset.brand)).toEqual(["chrome", "edge"]);
  });

  it("hides offer and stores when a browser is connected", () => {
    renderSources(
      browserStatus({
        connected: [{ brand: "chrome", connected_at_ms: 1000 }],
        capture: "permitted",
        stores: ["chrome", "edge"],
      }),
    );
    expect(
      document.querySelector(
        `[data-automation-id="${ids["settings.sources.browser.offer"]}"]`,
      ),
    ).toBeNull();
    expect(
      document.querySelector(
        `[data-automation-id="${ids["settings.sources.browser.stores"]}"]`,
      ),
    ).toBeNull();
  });

  it("hides offer and stores when not paired", () => {
    renderSources(
      browserStatus({
        connected: [],
        capture: "not_paired",
        stores: ["chrome", "edge"],
      }),
    );
    expect(
      document.querySelector(
        `[data-automation-id="${ids["settings.sources.browser.offer"]}"]`,
      ),
    ).toBeNull();
    expect(
      document.querySelector(
        `[data-automation-id="${ids["settings.sources.browser.stores"]}"]`,
      ),
    ).toBeNull();
  });

  it("invokes open_browser_store with brand argument object on button click", async () => {
    invokeMock.mockImplementation(async (cmd: string) => {
      if (cmd === "open_browser_store") {
        return true;
      }
      return null;
    });

    renderSources(
      browserStatus({
        connected: [],
        capture: "permitted",
        stores: ["chrome", "edge"],
      }),
    );

    const chromeButton =
      document.querySelector<HTMLButtonElement>('[data-brand="chrome"]');
    expect(chromeButton).not.toBeNull();
    chromeButton!.click();

    await vi.waitFor(() => {
      const calls = invokeMock.mock.calls.filter(
        ([cmd]) => cmd === "open_browser_store",
      );
      expect(calls.length).toBeGreaterThan(0);
      expect(calls[0][1]).toEqual({ brand: "chrome" });
    });
  });

  it("renders store error when open_browser_store resolves false", async () => {
    invokeMock.mockImplementation(async (cmd: string) => {
      if (cmd === "open_browser_store") {
        return false;
      }
      return null;
    });

    renderSources(
      browserStatus({
        connected: [],
        capture: "permitted",
        stores: ["chrome", "edge"],
      }),
    );

    const chromeButton =
      document.querySelector<HTMLButtonElement>('[data-brand="chrome"]');
    expect(chromeButton).not.toBeNull();
    chromeButton!.click();

    await vi.waitFor(() => {
      expect(
        document.querySelector(
          `[data-automation-id="${ids["settings.sources.browser.storeError"]}"]`,
        ),
      ).not.toBeNull();
    });
  });

  it("does not render element for unlisted store", () => {
    renderSources(
      browserStatus({
        connected: [],
        capture: "permitted",
        stores: ["edge"],
      }),
    );
    expect(document.querySelector('[data-brand="chrome"]')).toBeNull();
    expect(document.querySelector('[data-brand="edge"]')).not.toBeNull();
  });
});

function deskPairedDump(paused = false) {
  const base = paused ? pausedDump(900) : observingDump();
  return {
    ...base,
    sync: {
      ...base.sync,
      journal_link: "connected" as const,
    },
    setup: {
      sequence_enabled: true,
      mic: true,
      system_audio: true,
      screen: true,
      start_at_login: false,
      wizard: "done" as const,
      notice_dismissed: true,
    },
  };
}

function counterDoc(browsersTotal = 0, browsersLast: number | null = null): CounterDocument {
  return {
    started: "2026-11-25",
    audio: { seconds: 0, last: null },
    screen: { seconds: 0, last: null },
    browsers: { total: browsersTotal, last: browsersLast },
    obsidian: { total: 0, last: null },
    screenshots: { total: 0, last: null },
    imports: { total: 0, last: null },
  };
}

describe("desktop browsers tile, pane, cold boot, and live poll", () => {
  beforeEach(() => {
    resetRoot();
    vi.spyOn(document, "visibilityState", "get").mockReturnValue("visible");
  });

  describe.each(["sources", "home"] as const)("%s recovery", (route) => {
    function show(status: BrowserStatusFixture) {
      const dump = deskPairedDump();
      app.__test__.setRoute(route);
      app.__test__.setBrowser(status);
      app.__test__.renderSettings(dump);
      if (route === "home") app.__test__.openDeskSource("browsers");
    }

    it.each([true, false])("keeps retry until storage recovers (custody failure %s)", async (custody) => {
      const failed = {
        ...browserStatus({ capture: "unavailable", delivery: "failed" }),
        local_io_failed: !custody,
        custody: { ...browserStatus().custody, failed: custody },
      };
      let result = failed as BrowserStatusFixture;
      invokeMock.mockImplementation(async (cmd) => cmd === "browser_reopen_custody" ? result : null);
      show(failed);
      const retry = () => Array.from(document.querySelectorAll("button")).find(
        (b) => b.textContent === t("windows.desktop.shared.copy.tryagain"),
      );
      expect(document.body.textContent).toContain(t("windows.browser.storagefailed"));
      retry()!.click();
      expect(invokeMock).toHaveBeenCalledWith("browser_reopen_custody");
      await vi.waitFor(() => expect(retry()?.disabled).toBe(false));
      result = browserStatus();
      retry()!.click();
      await vi.waitFor(() => expect(retry()).toBeUndefined());
      expect(document.body.textContent).not.toContain(t("windows.browser.storagefailed"));
    });

    it("clears a store error on success and when the affected store goes away", async () => {
      let succeeds = false;
      invokeMock.mockImplementation(async (cmd) => cmd === "open_browser_store" ? succeeds : null);
      show(browserStatus());
      const add = () => Array.from(document.querySelectorAll("button")).find(
        (b) => b.textContent === t("windows.ui.addto", { value: "Chrome" }),
      )!;
      const error = () => document.querySelector('[data-automation-id="' + ids["settings.sources.browser.storeError"] + '"]');
      add().click();
      await vi.waitFor(() => expect(error()?.textContent).toContain("Chrome"));
      succeeds = true;
      add().click();
      await vi.waitFor(() => expect(error()).toBeNull());
      succeeds = false;
      add().click();
      await vi.waitFor(() => expect(error()).not.toBeNull());
      show(browserStatus({ stores: ["edge"] }));
      expect(error()).toBeNull();
      show(browserStatus());
      expect(error()).toBeNull();
    });
  });

  it("keeps resume available while pause cannot be saved and clears the warning on recovery", () => {
    app.__test__.setRoute("home");
    const dump = deskPairedDump(true);
    app.__test__.renderSettings({ ...dump, pause_save_error: "blocked" } as never);
    const warning = document.querySelector("[data-pause-save-error]");
    expect(warning?.querySelector("details")?.textContent).toContain("blocked");
    expect(document.querySelector(".desk-resume")).toBeTruthy();
    app.__test__.renderSettings(dump);
    expect(document.querySelector("[data-pause-save-error]")).toBeNull();
  });

  it("opens each recovery from status and resumes from the narrow paused header", () => {
    invokeMock.mockResolvedValue(null);
    const width = window.innerWidth;
    try {
      window.innerWidth = 800;
      const dump = deskPairedDump();
      app.__test__.setRoute("home");
      app.__test__.renderSettings({
        ...dump, app_state: "error",
        sources: [
          { kind: "system_audio", status: "faulted", reason: "unknown", detail: "audio" },
          { kind: "screen", status: "faulted", reason: "unknown", detail: "screen" },
        ],
      } as never);
      for (const [index, pane] of ["audio", "screen"].entries()) {
        document.querySelectorAll<HTMLButtonElement>(".desk-status-row")[index].click();
        expect(app.__test__.getDesk().pane).toBe(pane);
        document.querySelector<HTMLButtonElement>('[data-automation-id="tray.menu.restartObserving"]')!.click();
        expect(invokeMock).toHaveBeenCalledWith("resume");
        invokeMock.mockClear();
        document.querySelector<HTMLButtonElement>(".desk-close")!.click();
      }
      app.__test__.renderSettings(deskPairedDump(true));
      expect(document.querySelector(".desk-paused")?.textContent).toBeTruthy();
      document.querySelector<HTMLButtonElement>(".desk-resume")!.click();
      expect(invokeMock).toHaveBeenCalledWith("resume");
    } finally {
      window.innerWidth = width;
    }
  });

  it("keeps unconfigured browsers in add more and shows ready to set up and pane store actions when opened", () => {
    const dump = deskPairedDump();
    app.__test__.setRoute("home");
    app.__test__.setHealth(dump);
    app.__test__.setCounters(counterDoc(0, null));
    app.__test__.setBrowser(browserStatus({ connected: [], capture: "permitted" }));
    app.__test__.renderSettings(dump);

    // Unconfigured background source stays tucked off Home inside + add more.
    expect(document.querySelector('[data-tile="browsers"]')).toBeNull();
    app.__test__.openDeskSource("addMore");
    expect(document.querySelector('[data-add-local="browsers"]')).not.toBeNull();

    app.__test__.openDeskSource("browsers");
    const pane = document.querySelector(".desk-pane");
    expect(pane?.querySelector(".desk-verdict .desk-tile-word")?.textContent).toBe("ready to set up");
    expect(pane?.querySelector(".desk-reason")?.textContent).toContain("solstone extension");
    const actions = Array.from(pane?.querySelectorAll(".desk-actions button") ?? []).map(
      (btn) => btn.textContent,
    );
    expect(actions).toEqual(["add to Chrome", "add to Edge"]);
  });

  it("loads counters before initial boot render so closed configured browsers never flash ready to set up", async () => {
    vi.resetModules();
    const core = await import("@tauri-apps/api/core");
    const event = await import("@tauri-apps/api/event");
    const win = await import("@tauri-apps/api/window");
    const freshInvoke = vi.mocked(core.invoke);
    const listen = vi.mocked(event.listen);
    const getCurrentWindow = vi.mocked(win.getCurrentWindow);
    freshInvoke.mockReset();
    listen.mockReset();
    getCurrentWindow.mockReset();
    listen.mockResolvedValue(() => {});
    getCurrentWindow.mockReturnValue({ label: "settings" } as ReturnType<typeof win.getCurrentWindow>);

    document.body.replaceChildren();
    const rootEl = document.createElement("div");
    rootEl.id = "app";
    rootEl.setAttribute("data-automation-id", ids["settings.window.root"]);
    document.body.append(rootEl);

    const observedWords: string[] = [];
    const observer = new MutationObserver(() => {
      const word = document.querySelector('[data-tile="browsers"] .desk-tile-word')?.textContent;
      if (word) observedWords.push(word);
    });
    observer.observe(rootEl, { childList: true, subtree: true, characterData: true });

    const setIntervalSpy = vi
      .spyOn(globalThis, "setInterval")
      .mockImplementation(() => 0 as unknown as ReturnType<typeof setInterval>);

    try {
      freshInvoke.mockImplementation(async (cmd: string) => {
        if (cmd === "get_health") return deskPairedDump(false);
        if (cmd === "get_source_counters") return counterDoc(3, 1_700_000_000);
        if (cmd === "browser_status") {
          return browserStatus({ connected: [], capture: "permitted" });
        }
        if (cmd === "list_running_apps" || cmd === "list_mic_devices") return [];
        return null;
      });

      const freshApp = await import("../src/main");
      freshApp.start();
      await vi.waitFor(() => {
        expect(document.querySelector('[data-tile="browsers"] .desk-tile-word')?.textContent).toBe("on");
      });
      expect(observedWords).not.toContain("ready to set up");
      expect(observedWords).toContain("on");
    } finally {
      observer.disconnect();
      setIntervalSpy.mockRestore();
    }
  });

  it("skips idle polling and updates from ready to set up to on on refresh or active browser status", async () => {
    let current = browserStatus({ connected: [], capture: "permitted" });
    invokeMock.mockImplementation(async (cmd: string) => {
      if (cmd === "browser_status") return current;
      if (cmd === "get_source_counters") return counterDoc(0, null);
      return null;
    });

    const dump = deskPairedDump();
    app.__test__.setRoute("home");
    app.__test__.setHealth(dump);
    app.__test__.setCounters(counterDoc(0, null));
    app.__test__.setBrowser(current);
    app.__test__.renderSettings(dump);
    app.__test__.openDeskSource("browsers");

    expect(document.querySelector('[data-tile="browsers"]')).toBeNull();
    expect(document.querySelector(".desk-pane .desk-verdict .desk-tile-word")?.textContent).toBe(
      "ready to set up",
    );
    expect(document.querySelector(".desk-pane .desk-actions")).not.toBeNull();

    // Idle status (held_bytes == 0, delivery == "idle") skips the 2.5 s timer poll.
    invokeMock.mockClear();
    await app.__test__.pollBrowserStatus();
    expect(invokeMock).not.toHaveBeenCalledWith("browser_status");

    // Push/explicit refresh transitions from "ready to set up" to "on" immediately.
    current = browserStatus({
      connected: [{ brand: "chrome", connected_at_ms: 1_000 }],
      capture: "permitted",
    });
    await app.__test__.refreshBrowserStatus();

    await vi.waitFor(() => {
      expect(document.querySelector('[data-tile="browsers"] .desk-tile-word')?.textContent).toBe("on");
    });
    expect(document.querySelector('[data-tile="browsers"] .desk-tile-sub')?.textContent).toBe("Chrome");
    expect(document.querySelector(".desk-pane .desk-actions")).toBeNull();
    expect(document.querySelector(".desk-pane")?.textContent).toContain("Chrome");

    // Active custody (held_bytes > 0) still polls on the 2.5 s timer.
    app.__test__.setBrowser(
      browserStatus({
        connected: [{ brand: "chrome", connected_at_ms: 1_000 }],
        capture: "permitted",
        custody: { held_bytes: 256, waiting: true, full: false },
      }),
    );
    invokeMock.mockClear();
    await app.__test__.pollBrowserStatus();
    expect(invokeMock).toHaveBeenCalledWith("browser_status");
  });

  it("surfaces full custody and storage failure with working actions while keeping retryable delivery failures calm", async () => {
    const paused = deskPairedDump(true);
    app.__test__.setRoute("home");
    app.__test__.setHealth(paused);
    app.__test__.setCounters(counterDoc(0, null));

    // Retryable delivery failure alone stays calm (Status owns sync).
    app.__test__.setBrowser(
      browserStatus({
        capture: "paused",
        delivery: "failed",
        connected: [],
        custody: { held_bytes: 512, waiting: true, full: false },
      }),
    );
    app.__test__.renderSettings(paused);
    expect(document.querySelector('[data-tile="browsers"] .desk-tile-word')?.textContent).toBe(
      "paused",
    );

    // Full custody alarms. Refused pages expose a working two-step discard, and
    // the pages behind them keep waiting in a room that is still full.
    invokeMock.mockReset();
    invokeMock.mockImplementation(async (cmd: string) => {
      if (cmd === "browser_discard_refused") return "removed";
      if (cmd === "browser_status") {
        return browserStatus({
          capture: "paused",
          delivery: "kept_locally",
          connected: [],
          custody: { held_bytes: 2048, waiting: true, full: true },
        });
      }
      return null;
    });
    app.__test__.setBrowser(
      browserStatus({
        capture: "paused",
        delivery: "failed",
        connected: [],
        custody: { held_bytes: 4096, waiting: true, full: true },
        removable: true,
      }),
    );
    app.__test__.renderSettings(paused);
    expect(document.querySelector('[data-tile="browsers"] .desk-tile-word')?.textContent).toBe(
      "needs attention",
    );
    app.__test__.openDeskSource("browsers");
    expect(document.querySelector(".desk-pane .desk-reason")).not.toBeNull();
    const discardLabel = t("windows.desktop.shared.copy.sourcesbrowserdiscard");
    const discardCommitLabel = t("windows.desktop.shared.copy.sourcesbrowserdiscardcommit");
    const tryAgainLabel = t("windows.desktop.shared.copy.tryagain");
    const discardBtn = Array.from(document.querySelectorAll(".desk-pane button")).find(
      (b) => b.textContent === discardLabel,
    ) as HTMLButtonElement | undefined;
    expect(discardBtn).toBeDefined();
    discardBtn!.click();
    expect(document.querySelector(".desk-pane")?.textContent).toContain(
      t("windows.desktop.shared.copy.sourcesbrowserdiscardconfirm"),
    );
    const confirmBtn = Array.from(document.querySelectorAll(".desk-pane button")).find(
      (b) => b.textContent === discardCommitLabel,
    ) as HTMLButtonElement | undefined;
    expect(confirmBtn).toBeDefined();
    confirmBtn!.click();
    await vi.waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("browser_discard_refused");
      expect(document.querySelector('[data-browser-discard="done"]')).not.toBeNull();
    });
    expect(
      Array.from(document.querySelectorAll(".desk-pane button")).some(
        (b) => b.textContent === discardLabel || b.textContent === discardCommitLabel,
      ),
    ).toBe(false);

    // The next refusal takes the place of the finished one.
    app.__test__.setBrowser(
      browserStatus({
        capture: "paused",
        delivery: "failed",
        connected: [],
        custody: { held_bytes: 2048, waiting: true, full: true },
        removable: true,
      }),
    );
    app.__test__.renderSettings(paused);
    expect(document.querySelector('[data-browser-discard="done"]')).toBeNull();

    // Custody storage failure surfaces storage copy + working try again button.
    invokeMock.mockReset();
    invokeMock.mockResolvedValue(
      browserStatus({
        capture: "permitted",
        delivery: "idle",
        connected: [{ brand: "chrome", connected_at_ms: 1_000 }],
        custody: { held_bytes: 0, waiting: false, full: false },
      }),
    );
    app.__test__.setBrowser({
      ...browserStatus({
        capture: "permitted",
        delivery: "failed",
        connected: [{ brand: "chrome", connected_at_ms: 1_000 }],
        custody: { held_bytes: 128, waiting: true, full: false },
      }),
      local_io_failed: true,
    } as never);
    app.__test__.renderSettings(deskPairedDump(false));
    expect(document.querySelector('[data-tile="browsers"] .desk-tile-word')?.textContent).toBe(
      t("windows.ui.needsattentionword"),
    );
    app.__test__.openDeskSource("browsers");
    const tryAgain = Array.from(document.querySelectorAll(".desk-pane button")).find(
      (b) => b.textContent === tryAgainLabel,
    ) as HTMLButtonElement | undefined;
    expect(tryAgain).toBeDefined();
    tryAgain!.click();
    await vi.waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("browser_reopen_custody");
    });

    // Discard failure twin: an unfinished discard keeps its error visible alongside retry.
    for (const mode of ["unfinished", "reject"] as const) {
      let attempts = 0;
      invokeMock.mockReset();
      invokeMock.mockImplementation(async (cmd: string) => {
        if (cmd === "browser_discard_refused") {
          if (++attempts > 1) return "removed";
          if (mode === "reject") throw new Error("io error");
          return "unfinished";
        }
        if (cmd === "browser_status") {
          return browserStatus({
            capture: "paused",
            delivery: "kept_locally",
            connected: [],
            custody: { held_bytes: 4096, waiting: true, full: true },
            removable: attempts === 1,
          });
        }
        return null;
      });
      app.__test__.setBrowser(
        browserStatus({
          capture: "paused",
          delivery: "kept_locally",
          connected: [],
          custody: { held_bytes: 4096, waiting: true, full: true },
          removable: true,
        }),
      );
      app.__test__.renderSettings(paused);
      app.__test__.openDeskSource("browsers");
      const firstDiscard = Array.from(document.querySelectorAll(".desk-pane button")).find(
        (b) => b.textContent === discardLabel,
      ) as HTMLButtonElement | undefined;
      expect(firstDiscard).toBeDefined();
      firstDiscard!.click();
      const confirmDiscard = Array.from(document.querySelectorAll(".desk-pane button")).find(
        (b) => b.textContent === discardCommitLabel,
      ) as HTMLButtonElement | undefined;
      expect(confirmDiscard).toBeDefined();
      confirmDiscard!.click();
      await vi.waitFor(() => {
        expect(invokeMock).toHaveBeenCalledWith("browser_discard_refused");
        expect(document.querySelector('[data-browser-discard="failed"]')?.textContent)
          .toContain(t("windows.ui.thisstepcouldntfinishtryagain"));
        expect(document.body.textContent).not.toContain(t("windows.browser.storagefailed"));
      });
      expect(
        Array.from(document.querySelectorAll(".desk-pane button")).some(
          (b) => b.textContent === discardLabel,
        ),
      ).toBe(true);
      const click = (label: string) => (Array.from(document.querySelectorAll(".desk-pane button"))
        .find((b) => b.textContent === label) as HTMLButtonElement).click();
      click(discardLabel);
      click(discardCommitLabel);
      await vi.waitFor(() => {
        expect(attempts).toBe(2);
        expect(document.querySelector('[data-browser-discard="done"]')).not.toBeNull();
      });
    }

    // Paused desktop_activity fault restarts desktop_activity only, never global resume.
    invokeMock.mockReset();
    invokeMock.mockResolvedValue(null);
    const pausedBase = deskPairedDump(true);
    const pausedActivityFaultDump = {
      ...pausedBase,
      setup: {
        ...pausedBase.setup,
        desktop_activity: true,
        desktop_activity_through_pause: true,
      },
      sources: [
        { kind: "mic", status: "inactive" },
        { kind: "system_audio", status: "inactive" },
        { kind: "screen", status: "inactive" },
        {
          kind: "desktop_activity",
          status: "faulted",
          reason: "unknown",
          detail: "hook failed (breaker open)",
        },
      ],
    };
    app.__test__.renderSettings(pausedActivityFaultDump as never);
    app.__test__.openDeskSource("screen");
    const restartBtn = document.querySelector(
      '[data-automation-id="tray.menu.restartObserving"]',
    ) as HTMLButtonElement | null;
    expect(restartBtn).not.toBeNull();
    restartBtn!.click();
    await vi.waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith("retry_desktop_activity");
    });
    expect(invokeMock).not.toHaveBeenCalledWith("resume");
  });
});
