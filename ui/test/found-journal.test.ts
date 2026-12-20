// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";

import { t } from "../src/i18n";
import { automationContract } from "../src/lib/contract";
import * as app from "../src/main";
import { notPairedDump, pairedWithMarkDump, sampleMarkSpec } from "./fixtures";

const ids = automationContract.automation_ids;
const invokeMock = vi.mocked(invoke);
const found = { instance_id: "journal-instance", mark: sampleMarkSpec("piano", "key") };

const byId = (id: string): HTMLElement | null =>
  document.querySelector(`[data-automation-id="${id}"]`);

function setRoute(route: "home" | "journal"): void {
  document.body.replaceChildren();
  const rootEl = document.createElement("div");
  rootEl.id = "app";
  document.body.append(rootEl);
  app.__test__.reset();
  app.__test__.setRoot(rootEl);
  app.__test__.setRoute(route);
}

function setupDump(wizard: "mic" | "connection") {
  const base = notPairedDump();
  return {
    ...base,
    setup: { ...(base as { setup?: object }).setup, sequence_enabled: true, wizard },
  };
}

async function look(): Promise<void> {
  app.__test__.lookForFoundJournal();
  await vi.waitFor(() => expect(app.__test__.foundJournalPending()).toBe(false));
}

function looks(): number {
  return invokeMock.mock.calls.filter(([command]) => command === "find_local_journal").length;
}

function answering(journal: typeof found | null, connect?: () => Promise<void>): void {
  invokeMock.mockImplementation(async (command: string) => {
    if (command === "find_local_journal") return journal;
    if (command === "connect_found_journal") return connect ? connect() : undefined;
    if (command === "get_health") return app.__test__.getHealth();
    return undefined;
  });
}

beforeEach(() => {
  invokeMock.mockReset();
  vi.spyOn(document, "visibilityState", "get").mockReturnValue("visible");
});

describe("a journal found on this computer", () => {
  it("is offered on the journal pane with its mark, one button, and the paste field beside it", async () => {
    setRoute("journal");
    answering(found);
    app.__test__.renderSettings(notPairedDump());
    expect(byId(ids["settings.pairing.foundJournal"])).toBeNull();

    await look();

    const offer = byId(ids["settings.pairing.foundJournal"]);
    expect(offer).not.toBeNull();
    expect(offer?.querySelector(".mark-card")?.textContent?.toLowerCase()).toContain("piano");
    expect(byId(ids["settings.pairing.foundConnect"])).not.toBeNull();
    expect(byId(ids["settings.pairing.input"])).not.toBeNull();
    expect(byId(ids["settings.pairing.submit"])).not.toBeNull();
    // Only the found journal's mark is on screen, not the generic one too.
    expect(byId(ids["settings.pairing.mark"])).toBeNull();
  });

  it("is offered while the owner is in the paste field, keeping their place and what they typed", async () => {
    setRoute("journal");
    answering(found);
    app.__test__.renderSettings(notPairedDump());
    const field = byId(ids["settings.pairing.input"]) as HTMLInputElement;
    field.focus();
    field.value = "https://link";
    field.dispatchEvent(new Event("input"));
    field.setSelectionRange(8, 8);

    await look();

    expect(byId(ids["settings.pairing.foundJournal"])).not.toBeNull();
    const after = byId(ids["settings.pairing.input"]) as HTMLInputElement;
    expect(document.activeElement).toBe(after);
    expect(after.value).toBe("https://link");
    expect([after.selectionStart, after.selectionEnd]).toEqual([8, 8]);
  });

  it("is offered at the connect step of setup, and not at the steps before it", async () => {
    setRoute("home");
    answering(found);
    app.__test__.renderSettings(setupDump("mic"));
    await look();
    expect(looks()).toBe(0);

    setRoute("home");
    app.__test__.renderSettings(setupDump("connection"));
    await look();
    expect(looks()).toBe(1);
    expect(byId(ids["settings.pairing.foundJournal"])).not.toBeNull();
  });

  it("appears once a journal starts answering, and goes when it stops", async () => {
    setRoute("journal");
    answering(null);
    app.__test__.renderSettings(notPairedDump());
    await look();
    expect(byId(ids["settings.pairing.foundJournal"])).toBeNull();

    vi.useFakeTimers({ now: Date.now(), toFake: ["Date"] });
    try {
      vi.setSystemTime(Date.now() + 4000);
      answering(found);
      await look();
      expect(byId(ids["settings.pairing.foundJournal"])).not.toBeNull();

      vi.setSystemTime(Date.now() + 4000);
      answering(null);
      await look();
      expect(byId(ids["settings.pairing.foundJournal"])).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });

  it.each([
    ["the app holds a pairing", () => pairedWithMarkDump(sampleMarkSpec()), "journal"],
    [
      "a pairing is waiting for its mark answer",
      () => {
        const base = pairedWithMarkDump(sampleMarkSpec());
        return {
          ...base,
          sync: {
            ...base.sync,
            pairing: { ...base.sync.pairing, phase: "awaiting_confirmation" as const, binding: "b" },
          },
        };
      },
      "journal",
    ],
    ["another pane is showing", () => notPairedDump(), "home"],
  ] as const)("is not looked for while %s", async (_name, dump, route) => {
    setRoute(route);
    answering(found);
    app.__test__.renderSettings(dump() as ReturnType<typeof notPairedDump>);
    await look();
    expect(looks()).toBe(0);
    expect(byId(ids["settings.pairing.foundJournal"])).toBeNull();
  });

  it("is not looked for while the window is hidden", async () => {
    setRoute("journal");
    answering(found);
    app.__test__.renderSettings(notPairedDump());
    vi.spyOn(document, "visibilityState", "get").mockReturnValue("hidden");
    await look();
    expect(looks()).toBe(0);
  });

  it("is not looked for while a setup handoff is waiting to be used", async () => {
    setRoute("journal");
    answering(found);
    const dump = setupDump("connection");
    app.__test__.renderSettings({
      ...dump,
      setup: { ...dump.setup, wizard: "done", handoff_id: "h", handoff_expired: false },
    } as ReturnType<typeof notPairedDump>);
    await look();
    expect(looks()).toBe(0);
  });

  it("offers Connect on the desktop journal shelf after mismatch and excludes handoffs", async () => {
    setRoute("home");
    answering(found);
    const base = setupDump("connection");
    const dump = { ...base, setup: { ...base.setup, wizard: "done" as const },
      sync: { ...base.sync, pairing: { ...base.sync.pairing, detail: "keyed_mismatch" } } };
    app.__test__.setHealth(dump);
    app.__test__.renderSettings(dump);
    const journal = [...document.querySelectorAll<HTMLElement>(".desk-shelf-name")]
      .find(item => item.textContent === t("windows.desktop.shared.copy.setupjournalcardheading"));
    journal!.click();
    await look();
    expect(byId(ids["settings.pairing.foundConnect"])).not.toBeNull();
    const waiting = { ...dump, setup: { ...dump.setup, handoff_id: "h", handoff_expired: false } };
    app.__test__.setHealth(waiting);
    app.__test__.renderSettings(waiting);
    await look();
    expect(byId(ids["settings.pairing.foundConnect"])).toBeNull();
    expect(looks()).toBe(1);
  });

  it("is not looked for when a keyed pairing is retained, but is on other failed details", async () => {
    setRoute("journal");
    answering(found);
    const retained = {
      ...notPairedDump(),
      sync: {
        ...notPairedDump().sync,
        pairing: { ...notPairedDump().sync.pairing, phase: "failed" as const, detail: "keyed_retained" },
      },
    };
    app.__test__.setHealth(retained);
    app.__test__.renderSettings(retained);
    await look();
    expect(looks()).toBe(0);

    const interrupted = {
      ...retained,
      sync: {
        ...retained.sync,
        pairing: { ...retained.sync.pairing, detail: "keyed_interrupted" },
      },
    };
    app.__test__.setHealth(interrupted);
    app.__test__.renderSettings(interrupted);
    await look();
    expect(looks()).toBe(1);
  });

  it("does not infer a connected result from a held same-account invitation", async () => {
    setRoute("journal");
    const dump = notPairedDump();
    app.__test__.setHealth(dump);
    invokeMock.mockImplementation(async (command: string) => {
      if (command === "find_local_journal") return found;
      if (command === "connect_found_journal") return "held";
      if (command === "get_health") return dump;
      return undefined;
    });
    app.__test__.renderSettings(dump);
    await look();
    byId(ids["settings.pairing.foundConnect"])!.click();
    await vi.waitFor(() => expect(byId(ids["settings.pairing.foundJournal"])).toBeNull());
    const paired = pairedWithMarkDump(found.mark);
    app.__test__.renderSettings({ ...paired, sync: { ...paired.sync, journal_link: "connecting" } });
    expect(byId(ids["settings.pairing.state"])?.textContent).not.toContain("connected to");
  });

  it("connects only on the press, naming the journal it offered", async () => {
    setRoute("journal");
    const connect = vi.fn(async () => {
      app.__test__.setHealth(pairedWithMarkDump(found.mark) as ReturnType<typeof notPairedDump>);
    });
    answering(found, connect);
    app.__test__.renderSettings(notPairedDump());
    await look();
    expect(connect).not.toHaveBeenCalled();

    byId(ids["settings.pairing.foundConnect"])?.click();
    await vi.waitFor(() => expect(connect).toHaveBeenCalledTimes(1));
    expect(invokeMock).toHaveBeenCalledWith("connect_found_journal", {
      instanceId: found.instance_id,
    });
    await vi.waitFor(() =>
      expect(byId(ids["settings.pairing.state"])?.textContent).toContain("piano"),
    );
    expect(byId(ids["settings.pairing.foundJournal"])).toBeNull();
    expect(byId(ids["settings.pairing.confirmYes"])).toBeNull();
  });

  it.each([
    ["connected", true],
    ["connecting", false],
    ["offline", false],
  ] as const)("after the press, a journal link that is %s decides whether the status says connected", async (link, says) => {
    setRoute("journal");
    const paired = pairedWithMarkDump(found.mark);
    const withLink = (journal_link: "connected" | "connecting" | "offline") =>
      ({ ...paired, sync: { ...paired.sync, journal_link } }) as ReturnType<typeof notPairedDump>;
    answering(found, async () => {
      app.__test__.setHealth(withLink("connected"));
    });
    app.__test__.renderSettings(notPairedDump());
    await look();
    byId(ids["settings.pairing.foundConnect"])?.click();
    await vi.waitFor(() =>
      expect(byId(ids["settings.pairing.state"])?.textContent).toContain("connected to"),
    );

    app.__test__.renderSettings(withLink(link));
    const status = byId(ids["settings.pairing.state"])?.textContent ?? "";
    expect(status).toContain("piano");
    expect(status.includes("connected to")).toBe(says);
    expect(status.includes("paired with")).toBe(!says);

    // A drop and a recovery are both earned from the link, with no new press.
    app.__test__.renderSettings(withLink("connected"));
    expect(byId(ids["settings.pairing.state"])?.textContent).toContain("connected to");
  });

  describe("with no source on, so no journal link is presented", () => {
    async function pressed(): Promise<ReturnType<typeof pairedWithMarkDump>> {
      setRoute("journal");
      const paired = pairedWithMarkDump(found.mark);
      answering(found, async () => {
        app.__test__.setHealth(paired as ReturnType<typeof notPairedDump>);
      });
      app.__test__.renderSettings(notPairedDump());
      await look();
      byId(ids["settings.pairing.foundConnect"])?.click();
      await vi.waitFor(() =>
        expect(byId(ids["settings.pairing.state"])?.textContent).toContain("connected to"),
      );
      return paired;
    }

    afterEach(() => {
      vi.useRealTimers();
      vi.restoreAllMocks();
    });

    it("the press carries connected for one lease, then the row lapses with nothing else changing", async () => {
      await pressed();
      vi.useFakeTimers({ now: Date.now(), toFake: ["Date"] });
      vi.setSystemTime(Date.now() + 20_000);
      app.__test__.lapseFoundJournalPress();
      expect(byId(ids["settings.pairing.state"])?.textContent).toContain("connected to");

      vi.setSystemTime(Date.now() + 2_000);
      app.__test__.lapseFoundJournalPress();
      const status = byId(ids["settings.pairing.state"])?.textContent ?? "";
      expect(status).toContain("paired with");
      expect(status).toContain("piano");
    });

    it("a render after the lease reads paired too, and a later connected link earns it back", async () => {
      const paired = await pressed();
      vi.useFakeTimers({ now: Date.now(), toFake: ["Date"] });
      vi.setSystemTime(Date.now() + 22_000);
      app.__test__.renderSettings(paired as ReturnType<typeof notPairedDump>);
      expect(byId(ids["settings.pairing.state"])?.textContent).toContain("paired with");

      app.__test__.renderSettings({
        ...paired,
        sync: { ...paired.sync, journal_link: "connected" },
      } as ReturnType<typeof notPairedDump>);
      expect(byId(ids["settings.pairing.state"])?.textContent).toContain("connected to");
    });

    it.each([null, "connected"] as const)("without a press, link %s keeps the ordinary paired label", (journal_link) => {
      setRoute("journal");
      const paired = pairedWithMarkDump(found.mark);
      app.__test__.renderSettings({ ...paired, sync: { ...paired.sync, journal_link } });
      expect(byId(ids["settings.pairing.state"])?.textContent).toBe(
        t("windows.ui.pairedwith", { value: found.mark.words.join("·") }),
      );
    });

    it("setup shows the verified press until the lease expires, then updates the same heading", async () => {
      setRoute("home");
      const setup = setupDump("connection");
      const unpaired = {
        ...setup,
        app_state: "idle",
        sources: setup.sources.map(({ kind }) => ({ kind, status: "inactive", device: "" })),
        setup: { ...setup.setup, mic: false, system_audio: false, screen: false },
      };
      const paired = {
        ...unpaired,
        sync: { ...pairedWithMarkDump(found.mark).sync, journal_link: null },
      };
      const now = Date.now();
      const clock = vi.spyOn(Date, "now").mockReturnValue(now);
      answering(found, async () => {
        app.__test__.setHealth(paired as ReturnType<typeof notPairedDump>);
      });
      app.__test__.renderSettings(unpaired);
      await look();
      const connect = byId(ids["settings.pairing.foundConnect"])!;
      connect.click();
      await vi.waitFor(() => expect(byId(ids["settings.pairing.foundConnect"])).toBeNull());

      const heading = () => byId(ids["settings.pairing.state"]);
      const mark = { value: found.mark.words.join("·") };
      const connectedLabel = t("windows.ui.connectedto", mark);
      const pairedLabel = t("windows.ui.pairedwith", mark);
      expect(heading()?.textContent).toBe(connectedLabel);

      const connectingDump = { ...paired, sync: { ...paired.sync, journal_link: "connecting" as const } };
      app.__test__.renderSettings(connectingDump);
      expect(app.__test__.journalConnectionIsCurrent(connectingDump as ReturnType<typeof notPairedDump>)).toBe(true);
      expect(heading()?.textContent).toBe(connectedLabel);

      app.__test__.renderSettings({ ...paired, sync: { ...paired.sync, journal_link: "offline" as const } });
      expect(heading()?.textContent).toBe(pairedLabel);

      app.__test__.renderSettings(connectingDump);
      const displayedHeading = heading()!;
      expect(displayedHeading.tagName).toBe("H2");
      expect(displayedHeading.textContent).toBe(connectedLabel);

      clock.mockReturnValue(now + 20_999);
      app.__test__.lapseFoundJournalPress();
      expect(displayedHeading.textContent).toBe(connectedLabel);

      clock.mockReturnValue(now + 21_000);
      app.__test__.lapseFoundJournalPress();
      expect(heading()).toBe(displayedHeading);
      expect(displayedHeading.textContent).toBe(pairedLabel);
    });

    it("desktop shell treats paired null journal_link as connecting across pill, visual, lead, and facts", () => {
      setRoute("home");
      const base = pairedWithMarkDump(found.mark);
      for (const pending_segments of [0, 4]) {
        const dump = {
          ...base,
          sync: {
            ...base.sync,
            journal_link: null,
            upload: { ...base.sync.upload, pending_segments },
          },
          setup: {
            sequence_enabled: true,
            mic: false,
            system_audio: false,
            screen: false,
            start_at_login: false,
            wizard: "done" as const,
            notice_dismissed: true,
          },
        } as ReturnType<typeof notPairedDump>;

        const input = app.__test__.deskJournalInput(dump);
        expect(input.connecting).toBe(true);
        expect(input.waitingToSync).toBe(false);
        expect(app.__test__.deskFacts(dump)).toContainEqual({
          label: t("windows.ui.connection"),
          value: t("windows.ui.connecting"),
        });

        app.__test__.renderSettings(dump);
        const pill = document.querySelector<HTMLButtonElement>(".desk-pill");
        expect(pill?.textContent).toBe(t("windows.ui.connecting"));
        expect(pill?.dataset.connected).toBeUndefined();
        expect(document.querySelector(".desk-lead-headline")?.textContent).toBe(
          t("windows.ui.connecting"),
        );
        expect(document.querySelector(".desk-lead-line")).toBeNull();
        const factsText = document.querySelector(".desk-journal-facts")?.textContent ?? "";
        expect(factsText).toContain(t("windows.ui.connection"));
        expect(factsText).toContain(t("windows.ui.connecting"));
      }
    });
  });

  it("keeps the offer on screen when a look from before the press comes back empty", async () => {
    setRoute("journal");
    answering(found);
    app.__test__.renderSettings(notPairedDump());
    await look();
    let answerLook: (value: null) => void = () => {};
    let finishConnect: () => void = () => {};
    invokeMock.mockImplementation((command: string) => {
      if (command === "find_local_journal") {
        return new Promise((resolve) => {
          answerLook = resolve as (value: null) => void;
        });
      }
      if (command === "connect_found_journal") {
        return new Promise<void>((resolve) => {
          finishConnect = resolve;
        });
      }
      return Promise.resolve(undefined);
    });
    vi.useFakeTimers({ now: Date.now(), toFake: ["Date"] });
    try {
      vi.setSystemTime(Date.now() + 4000);
      app.__test__.lookForFoundJournal();
    } finally {
      vi.useRealTimers();
    }
    byId(ids["settings.pairing.foundConnect"])?.click();
    await vi.waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("connect_found_journal", {
        instanceId: found.instance_id,
      }),
    );
    answerLook(null);
    await vi.waitFor(() => expect(app.__test__.foundJournalPending()).toBe(false));
    expect(byId(ids["settings.pairing.foundJournal"])).not.toBeNull();
    finishConnect();
  });

  it("says a failed verification connected nothing, and keeps the offer and the paste field", async () => {
    setRoute("journal");
    answering(found, async () => {
      const base = notPairedDump();
      app.__test__.setHealth({
        ...base,
        sync: {
          ...base.sync,
          pairing: { ...base.sync.pairing, detail: "same_computer_unverified" },
        },
      });
      throw new Error("unverified");
    });
    app.__test__.renderSettings(notPairedDump());
    await look();
    byId(ids["settings.pairing.foundConnect"])?.click();
    await vi.waitFor(() => expect(byId(ids["settings.pairing.foundFailed"])).not.toBeNull());
    expect(byId(ids["settings.pairing.input"])).not.toBeNull();
    expect(byId(ids["settings.pairing.foundConnect"])).not.toBeNull();
    expect(byId(ids["settings.pairing.confirmYes"])).toBeNull();
  });

  it("is offered inside Welcome-origin dedicated Connect without dropping into the legacy wizard", async () => {
    setRoute("home");
    answering(found);
    const base = setupDump("mic");
    const fresh = {
      ...base,
      setup: {
        ...base.setup,
        mic: false,
        system_audio: false,
        screen: false,
        desktop_activity: false,
        start_at_login: false,
        notice_dismissed: true,
      },
    };
    app.__test__.setHealth(fresh);
    app.__test__.renderSettings(fresh);
    expect(document.querySelector('[data-step="welcome"]')).not.toBeNull();
    await look();
    expect(looks()).toBe(0);

    document.querySelector<HTMLButtonElement>('[data-choice="connect"]')!.click();
    expect(document.querySelector('[data-step="connect"]')).not.toBeNull();
    await look();
    expect(looks()).toBe(1);
    expect(byId(ids["settings.pairing.foundJournal"])).not.toBeNull();
    expect(byId(ids["settings.pairing.foundConnect"])).not.toBeNull();
    expect(byId(ids["settings.pairing.input"])).not.toBeNull();
  });
});
