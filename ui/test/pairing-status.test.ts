// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

import { beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";

import { automationContract } from "../src/lib/contract";
import * as app from "../src/main";
import { notPairedDump, sampleMarkSpec } from "./fixtures";

const ids = automationContract.automation_ids;
const invokeMock = vi.mocked(invoke);

const PAIR_LINK =
  "that pairing link isn't one the solstone app can read. get a new pairing link from your journal and try again.";
const WINDOW_CLOSED =
  "the pairing window closed. get a new pairing link from your journal, then try again.";
const NO_NETWORK =
  "this PC isn't on a network. pairing needs to reach your journal directly, so join the same wi-fi as your journal and try again. everything the solstone app has taken in is on this PC and syncs once you reconnect.";
const GENERIC =
  "pairing didn't go through. get a new pairing link from your journal and try again.";
const JOURNAL_REFUSED =
  "this PC can't connect to your journal with its saved pairing. get a new pairing link from your journal and pair again.";
const PRIVATE_NETWORK_UNAVAILABLE =
  "couldn't reach your journal over your private network. join the same wi-fi as your journal, then try again with a new pairing link from your journal.";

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

function failedDump(detail?: string | null) {
  const base = notPairedDump();
  return {
    ...base,
    sync: {
      ...base.sync,
      pairing: {
        ...base.sync.pairing,
        phase: "failed" as const,
        detail: detail !== undefined ? detail : null,
      },
    },
  };
}

function homeJournalCardGlance(): string {
  const cards = Array.from(document.querySelectorAll<HTMLElement>(".settings-card"));
  const card = cards.find(
    (c) => c.querySelector(".settings-card-title")?.textContent === "journal",
  );
  expect(card).toBeDefined();
  const glance = card?.querySelector<HTMLElement>(".settings-card-glance");
  expect(glance).not.toBeNull();
  return glance?.textContent ?? "";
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

function assertOldPrimaryFormGone(text: string, detail?: string | null): void {
  expect(text).not.toBe("pairing failed");
  if (detail !== undefined && detail !== null && detail !== "") {
    expect(text).not.toBe(`pairing failed: ${detail}`);
    expect(text).not.toBe(detail);
  } else if (detail === "") {
    expect(text).not.toBe("pairing failed: ");
  }
}

describe("failed pairing status sentences", () => {
  beforeEach(() => {
    resetRoot();
  });

  it("discriminates named classes and generic on the pairing pane", () => {
    expect(
      new Set([PAIR_LINK, WINDOW_CLOSED, NO_NETWORK, PRIVATE_NETWORK_UNAVAILABLE, GENERIC])
        .size,
    ).toBe(5);

    const cases = [
      { detail: "pair_link", expected: PAIR_LINK },
      { detail: "relay_pair_window_closed", expected: WINDOW_CLOSED },
      { detail: "pair_window_closed", expected: WINDOW_CLOSED },
      { detail: "http_410", expected: WINDOW_CLOSED },
      { detail: "io", expected: NO_NETWORK },
      { detail: "storage_unavailable", expected: "couldn't read or save pairing details on this PC." },
      { detail: "relay_unpaid", expected: PRIVATE_NETWORK_UNAVAILABLE },
      { detail: "http_403", expected: GENERIC },
    ];

    for (const { detail, expected } of cases) {
      resetRoot();
      const dump = failedDump(detail);
      app.__test__.setRoute("journal");
      app.__test__.setHealth(dump);
      app.__test__.renderSettings(dump);

      const text = present(ids["settings.pairing.state"]).textContent ?? "";
      expect(text).toBe(expected);
      assertOldPrimaryFormGone(text, detail);
    }
  });

  it("maps catch-all codes, extra tokens, missing, empty, and unknown details to generic", () => {
    const frozenCodes = [
      "tls",
      "crypto",
      "mux",
      "http",
      "json",
      "pairing",
      "ingest",
      "http_503",
      "relay_home_offline",
      "relay_unauthorized",
      "relay_unknown_instance",
      "relay_overflow",
      "relay_abnormal",
      "relay_upgrade_rejected",
      "relay_stalled",
      "relay_enroll_device_http_409",
      "relay_refresh_http_404",
      "no_endpoint",
      "not_paired",
      "local_offset",
    ];

    const extraCodes = [
      "http_404",
      "relay_enroll_device_http_500",
      null,
      "",
      "something_new",
    ];

    const allCatchAll = [...frozenCodes, ...extraCodes];

    for (const detail of allCatchAll) {
      resetRoot();
      const dump = failedDump(detail);
      app.__test__.setRoute("journal");
      app.__test__.setHealth(dump);
      app.__test__.renderSettings(dump);

      const text = present(ids["settings.pairing.state"]).textContent ?? "";
      expect(text).toBe(GENERIC);
      if (
        detail === "tls" ||
        detail === "no_endpoint" ||
        detail === "relay_home_offline"
      ) {
        expect(text).not.toBe(NO_NETWORK);
      }
      assertOldPrimaryFormGone(text, detail);
    }
  });

  it("paints named classes on all four pairing-status sites", () => {
    const namedCases = [
      { detail: "io", expected: NO_NETWORK },
      { detail: "pair_link", expected: PAIR_LINK },
      { detail: "relay_unpaid", expected: PRIVATE_NETWORK_UNAVAILABLE },
      { detail: "journal_refused", expected: JOURNAL_REFUSED },
    ];

    for (const { detail, expected } of namedCases) {
      // Home route
      resetRoot();
      const dumpHome = failedDump(detail);
      app.__test__.setRoute("home");
      app.__test__.setHealth(dumpHome);
      app.__test__.renderSettings(dumpHome);

      const glance = homeJournalCardGlance();
      expect(glance).toBe(expected);
      expect(glance).not.toBe(GENERIC);
      assertOldPrimaryFormGone(glance, detail);

      const stripVal = homeStatusStripJournalValue();
      expect(stripVal).toBe(expected);
      expect(stripVal).not.toBe(GENERIC);
      assertOldPrimaryFormGone(stripVal, detail);

      // Journal route
      resetRoot();
      const dumpJournal = failedDump(detail);
      app.__test__.setRoute("journal");
      app.__test__.setHealth(dumpJournal);
      app.__test__.renderSettings(dumpJournal);

      const paneStatus = present(ids["settings.pairing.state"]).textContent ?? "";
      expect(paneStatus).toBe(expected);
      expect(paneStatus).not.toBe(GENERIC);
      assertOldPrimaryFormGone(paneStatus, detail);

      const syncStatus = present(ids["settings.status.upload.state"]).textContent ?? "";
      expect(syncStatus).toBe(expected);
      expect(syncStatus).not.toBe(GENERIC);
      assertOldPrimaryFormGone(syncStatus, detail);
    }
  });

  it("paints the generic sentence on all four pairing-status sites", () => {
    const genericCases: Array<string | null> = ["tls", null, "http_403"];

    for (const detail of genericCases) {
      // Home route
      resetRoot();
      const dumpHome = failedDump(detail);
      app.__test__.setRoute("home");
      app.__test__.setHealth(dumpHome);
      app.__test__.renderSettings(dumpHome);

      const glance = homeJournalCardGlance();
      expect(glance).toBe(GENERIC);
      expect(glance).not.toBe(NO_NETWORK);
      assertOldPrimaryFormGone(glance, detail);

      const stripVal = homeStatusStripJournalValue();
      expect(stripVal).toBe(GENERIC);
      expect(stripVal).not.toBe(NO_NETWORK);
      assertOldPrimaryFormGone(stripVal, detail);

      // Journal route
      resetRoot();
      const dumpJournal = failedDump(detail);
      app.__test__.setRoute("journal");
      app.__test__.setHealth(dumpJournal);
      app.__test__.renderSettings(dumpJournal);

      const paneStatus = present(ids["settings.pairing.state"]).textContent ?? "";
      expect(paneStatus).toBe(GENERIC);
      expect(paneStatus).not.toBe(NO_NETWORK);
      assertOldPrimaryFormGone(paneStatus, detail);

      const syncStatus = present(ids["settings.status.upload.state"]).textContent ?? "";
      expect(syncStatus).toBe(GENERIC);
      expect(syncStatus).not.toBe(NO_NETWORK);
      assertOldPrimaryFormGone(syncStatus, detail);
    }
  });

  it("adjacent pairing copy is not a register sentence", () => {
    const dump = failedDump("http_403");
    app.__test__.setRoute("journal");
    app.__test__.setHealth(dump);
    app.__test__.renderSettings(dump);

    const lockedSentences = [
      PAIR_LINK,
      WINDOW_CLOSED,
      NO_NETWORK,
      PRIVATE_NETWORK_UNAVAILABLE,
      GENERIC,
    ];

    expect(document.querySelector('[data-automation-id="settings.pairing.journal"]')).toBeNull();

    const unavailableText = present(ids["settings.journal.unavailable"]).textContent ?? "";
    for (const s of lockedSentences) {
      expect(unavailableText).not.toBe(s);
    }
    expect(unavailableText).not.toBe("pairing failed");
    expect(unavailableText).not.toBe("pairing failed: http_403");
  });

  it.each(["http_403", "relay_unpaid"] as const)(
    "failed pairing keeps one pair control per route for %s",
    (detail) => {
      resetRoot();
      const dumpHome = failedDump(detail);
      app.__test__.setRoute("home");
      app.__test__.setHealth(dumpHome);
      app.__test__.renderSettings(dumpHome);

      const homeButtons = Array.from(document.querySelectorAll("button"));
      const homePairButtons = homeButtons.filter((b) => b.textContent === "connect");
      expect(homePairButtons.length).toBe(1);

      resetRoot();
      const dumpJournal = failedDump(detail);
      app.__test__.setRoute("journal");
      app.__test__.setHealth(dumpJournal);
      app.__test__.renderSettings(dumpJournal);

      const journalButtons = Array.from(document.querySelectorAll("button"));
      const journalPairButtons = journalButtons.filter((b) => b.textContent === "connect");
      expect(journalPairButtons.length).toBe(1);
      expect(present(ids["settings.pairing.submit"])).not.toBeNull();
      expect(present(ids["settings.pairing.input"])).not.toBeNull();
    },
  );
});

describe("awaiting mark confirmation", () => {
  beforeEach(() => {
    resetRoot();
  });

  function awaitingConfirmationDump(mark?: ReturnType<typeof sampleMarkSpec> | null) {
    const base = notPairedDump();
    return {
      ...base,
      sync: {
        ...base.sync,
        pairing: {
          ...base.sync.pairing,
          phase: "awaiting_confirmation" as const,
          journal_label: "my-journal",
          detail: null,
          mark: mark !== undefined ? mark : null,
          binding: "abc123binding",
        },
      },
    };
  }

  function keyed(detail: string, mark = sampleMarkSpec("liquefy", "smock")) {
    const base = awaitingConfirmationDump(mark);
    const dump = { ...base, sync: { ...base.sync, pairing: {
      ...base.sync.pairing, binding: "keyed-fresh", detail,
      phase: detail === "keyed_retained" ? "failed" as const : "awaiting_confirmation" as const,
    } } };
    app.__test__.setRoute("journal");
    app.__test__.setHealth(dump);
    app.__test__.renderSettings(dump);
    return dump;
  }

  function button(label: string) {
    return [...document.querySelectorAll("button")].find(b => b.textContent === label);
  }

  it.each(["keyed_local", "keyed_compare", null])("shows queued work before answering %s", detail => {
    const base = awaitingConfirmationDump(sampleMarkSpec());
    const sync = { ...base.sync, pairing: { ...base.sync.pairing, detail },
      imports_waiting: 1, other_waiting: 2, upload: { ...base.sync.upload, pending_segments: 4 } };
    app.__test__.setRoute("journal");
    app.__test__.renderSettings({ ...base, sync });
    expect(document.querySelector(".waiting-note strong")?.textContent).toContain("7");
    expect(byId(ids["settings.pairing.confirmYes"])).not.toBeNull();
    expect(invokeMock.mock.calls.some(([cmd]) => cmd === "answer_pairing")).toBe(false);
    app.__test__.renderSettings({ ...base, sync: { ...sync, other_waiting: undefined } });
    expect(document.querySelector(".waiting-note strong")).toBeNull();
  });

  it.each(["keyed_local", "keyed_compare"])("binds the full mark and an explicit answer on %s", detail => {
    invokeMock.mockClear();
    keyed(detail);
    const card = present(ids["settings.pairing.markCard"]);
    expect(card.getAttribute("aria-label")).toBe("blue, purple · liquefy smock");
    expect(card.querySelectorAll(".mark-chip")).toHaveLength(2);
    expect(document.body.textContent).toContain("blue piano 45° · purple key 0° · liquefy · smock");
    expect(document.body.textContent).toContain(detail === "keyed_local"
      ? "pair with the journal on this computer?" : "does this match your journal?");
    expect(byId(ids["settings.pairing.input"])).toBeNull();
    expect(byId(ids["settings.pairing.confirmContinue"])).toBeNull();
    const yes = present(ids["settings.pairing.confirmYes"]);
    expect(document.activeElement).toBe(card);
    expect(yes.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", repeat: true, cancelable: true }))).toBe(false);
    expect(invokeMock.mock.calls.some(([cmd]) => cmd === "answer_pairing")).toBe(false);
    yes.click();
    yes.click();
    expect(invokeMock.mock.calls.filter(([cmd]) => cmd === "answer_pairing"))
      .toEqual([["answer_pairing", { action: "confirm", binding: "keyed-fresh" }]]);
  });

  it("offers recompute only when an otherwise drawable mark has no picture name", () => {
    const mark = sampleMarkSpec();
    mark.icon2.name = "";
    keyed("keyed_compare", mark);
    expect(byId(ids["settings.pairing.confirmYes"])).toBeNull();
    expect(byId(ids["settings.pairing.confirmContinue"])).toBeNull();
    expect(byId(ids["settings.pairing.confirmReject"])).toBeNull();
    button("try again")!.click();
    expect(invokeMock).toHaveBeenCalledWith("answer_pairing", { action: "recompute", binding: "keyed-fresh" });
  });

  it("requires deliberate abandonment and puts focus on keeping the attempt", () => {
    invokeMock.mockClear();
    keyed("keyed_unfinished");
    button("start pairing over")!.click();
    expect(document.activeElement).toBe(button("keep this attempt"));
    button("keep this attempt")!.click();
    expect(button("try again")).toBeDefined();
    expect(invokeMock.mock.calls.some(([cmd]) => cmd === "answer_pairing")).toBe(false);
    button("start pairing over")!.click();
    button("start pairing over")!.click();
    expect(invokeMock).toHaveBeenCalledWith("answer_pairing", { action: "abandon", binding: "keyed-fresh" });
  });

  it("offers the journal after admission without claiming continuing liveness", () => {
    const base = keyed("keyed_unfinished");
    expect(byId(ids["settings.journal.unavailable"])).toBeNull();
    const dump = { ...base, sync: { ...base.sync, journal_link: "offline" as const,
      pairing: { ...base.sync.pairing, phase: "paired" as const, detail: "keyed_connected" } } };
    app.__test__.setHealth(dump);
    app.__test__.renderSettings(dump);
    expect(byId(ids["settings.journal.open"])).not.toBeNull();
    expect(present(ids["settings.pairing.state"]).textContent).toContain("paired with");
    expect(document.body.textContent).not.toContain("connected to your journal");
  });

  it.each(["keyed_connected", "keyed_retained"])("confirms local disconnect against only the displayed %s binding", detail => {
    invokeMock.mockClear();
    const base = keyed(detail);
    const binding = detail === "keyed_connected" ? "a".repeat(64) : "keyed-fresh";
    const dump = { ...base, sync: { ...base.sync, pairing: { ...base.sync.pairing, binding,
      phase: detail === "keyed_connected" ? "paired" as const : "failed" as const } } };
    app.__test__.setHealth(dump);
    app.__test__.renderSettings(dump);
    document.getElementById("disconnect-pairing")!.click();
    expect(document.activeElement).toBe(document.getElementById("keep-pairing"));
    expect(invokeMock.mock.calls.some(([cmd]) => cmd === "answer_pairing")).toBe(false);
    const old = document.getElementById("confirm-disconnect")!;
    const next = { ...dump, sync: { ...dump.sync, pairing: { ...dump.sync.pairing, binding: "b".repeat(64) } } };
    app.__test__.setHealth(next);
    app.__test__.renderSettings(next);
    old.click();
    expect(invokeMock.mock.calls.some(([cmd]) => cmd === "answer_pairing")).toBe(false);
    expect(document.getElementById("confirm-disconnect")).toBeNull();
    document.getElementById("disconnect-pairing")!.click();
    document.getElementById("confirm-disconnect")!.click();
    expect(invokeMock).toHaveBeenCalledWith("answer_pairing", { action: "disconnect", binding: next.sync.pairing.binding });
  });

  it("restores keyboard focus on escape and cancel without abandoning or disconnecting", () => {
    for (const [detail, opener, escape] of [
      ["keyed_unfinished", "restart-pairing", "keep-attempt"],
      ["keyed_retained", "disconnect-pairing", "keep-pairing"],
    ] as const) {
      keyed(detail);
      invokeMock.mockClear();
      expect(present(ids["settings.pairing.state"]).getAttribute("aria-live")).toBe("polite");
      document.getElementById(opener)!.click();
      expect(document.activeElement?.id).toBe(escape);
      document.activeElement!.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
      expect(document.activeElement?.id).toBe(opener);
      document.getElementById(opener)!.click();
      document.getElementById(escape)!.click();
      expect(document.activeElement?.id).toBe(opener);
      expect(invokeMock.mock.calls.some(([cmd]) => cmd === "answer_pairing")).toBe(false);
    }
  });

  it.each(["keyed_connected", "keyed_retained", null])("shows replacement guidance only for the available controls on %s", async detail => {
    const base = notPairedDump();
    const dump = { ...base, setup: { ...base.setup, sequence_enabled: true, wizard: "done" as const },
      sync: { ...base.sync, pairing: { ...base.sync.pairing, binding: "current", detail,
        phase: detail === "keyed_retained" ? "failed" as const : "paired" as const } } };
    invokeMock.mockImplementation(async cmd => cmd === "take_pairing_prompt" ? true : undefined);
    app.__test__.setRoute("journal");
    app.__test__.setHealth(dump);
    app.__test__.renderSettings(dump);
    await new Promise(resolve => setTimeout(resolve, 0));
    expect(document.body.textContent).toContain("your current pairing hasn't changed.");
    expect(document.body.textContent?.includes("disconnect this PC first")).toBe(detail !== null);
    expect(Boolean(document.getElementById("disconnect-pairing"))).toBe(detail !== null);
    invokeMock.mockReset();
  });

  it("opens an empty paste field for a protocol prompt without auto-pairing", async () => {
    const base = notPairedDump();
    const dump = { ...base, setup: { ...base.setup, sequence_enabled: true, wizard: "done" as const } };
    invokeMock.mockReset();
    invokeMock.mockImplementation(async cmd => cmd === "take_pairing_prompt" ? true :
      cmd === "pairing_prefill" ? "old-link" : undefined);
    app.__test__.setRoute("home");
    app.__test__.setHealth(dump);
    app.__test__.renderSettings(dump);
    await new Promise(resolve => setTimeout(resolve, 0));
    const field = present(ids["settings.pairing.input"]) as HTMLInputElement;
    expect(field.value).toBe("");
    expect(document.activeElement).toBe(field);
    expect(invokeMock.mock.calls.some(([cmd]) => cmd === "pair")).toBe(false);
    invokeMock.mockReset();
  });

  it("keeps a local journal lookup retry available while the journal is closed", () => {
    keyed("keyed_local_failed");
    expect(button("try again")).toBeDefined();
  });

  it("keeps disconnect unavailable while storage cannot identify a pairing", () => {
    keyed("keyed_unavailable");
    expect(document.getElementById("disconnect-pairing")).toBeNull();
    expect(byId(ids["settings.pairing.input"])).toBeNull();
  });

  it("preserves an offline confirmed pairing without a discard or new link", () => {
    keyed("keyed_retained");
    expect(byId(ids["settings.journal.unavailable"])).toBeNull();
    expect(document.body.textContent).toContain("your pairing is still on this device");
    expect(button("start pairing over")).toBeUndefined();
    expect(byId(ids["settings.pairing.input"])).toBeNull();
    button("try again")!.click();
    expect(invokeMock).toHaveBeenCalledWith("answer_pairing", { action: "retry", binding: "keyed-fresh" });
  });

  it("paints waiting for you to confirm your journal's mark on all four pairing-status sites", () => {
    const dump = awaitingConfirmationDump(null);

    // Home route. The first render lands on the panel, so come back to home.
    resetRoot();
    app.__test__.setRoute("home");
    app.__test__.setHealth(dump);
    app.__test__.renderSettings(dump);
    app.__test__.setRoute("home");
    app.__test__.renderSettings(dump);

    const homeGlance = homeJournalCardGlance();
    expect(homeGlance).toBe("waiting for you to confirm your journal's mark");
    expect(homeGlance).not.toContain("paired with");
    expect(homeGlance).not.toContain("my-journal");

    const homeStrip = homeStatusStripJournalValue();
    expect(homeStrip).toBe("waiting for you to confirm your journal's mark");
    expect(homeStrip).not.toContain("paired with");
    expect(homeStrip).not.toContain("my-journal");

    // Journal route
    resetRoot();
    app.__test__.setRoute("journal");
    app.__test__.setHealth(dump);
    app.__test__.renderSettings(dump);

    const paneStatus = present(ids["settings.pairing.state"]).textContent ?? "";
    expect(paneStatus).toBe("waiting for you to confirm your journal's mark");
    expect(paneStatus).not.toContain("paired with");

    const syncStatus = present(ids["settings.status.upload.state"]).textContent ?? "";
    expect(syncStatus).toBe("waiting for you to confirm your journal's mark");
    expect(syncStatus).not.toContain("paired with");

    expect(document.body.textContent).not.toContain("my-journal");
  });

  it("renders mark confirmation card when mark is present with accessible name, focus, and non-default buttons", () => {
    const mark = sampleMarkSpec("liquefy", "smock", "#3b82f6");
    mark.icon1.color.name = "Blue";
    mark.icon2.color.name = "Amber";
    const dump = awaitingConfirmationDump(mark);

    app.__test__.setRoute("journal");
    app.__test__.setHealth(dump);
    app.__test__.renderSettings(dump);

    const card = present(ids["settings.pairing.markCard"]);
    expect(card.getAttribute("role")).toBe("img");
    expect(card.getAttribute("tabindex")).toBe("-1");
    const name = card.getAttribute("aria-label") ?? "";
    const positions = ["Blue", "Amber", "liquefy", "smock"].map((token) => name.indexOf(token));
    expect(Math.min(...positions)).toBeGreaterThanOrEqual(0);
    expect(positions).toEqual([...positions].sort((a, b) => a - b));
    expect(document.activeElement).toBe(card);

    // The mark comes first, so it is spoken before the question.
    expect(card.parentElement?.firstElementChild).toBe(card);
    expect(card.parentElement?.textContent).toContain("does this match your journal?");
    expect(card.parentElement?.textContent).toContain(
      "your journal shows this same mark beside the pairing link. it should match, exactly.",
    );

    const rejectBtn = present(ids["settings.pairing.confirmReject"]) as HTMLButtonElement;
    expect(rejectBtn.textContent).toBe("that doesn't match");
    expect(rejectBtn.getAttribute("type")).toBe("button");
    expect(rejectBtn.type).toBe("button");
    expect(rejectBtn.classList.contains("fluent-control")).toBe(true);

    const yesBtn = present(ids["settings.pairing.confirmYes"]) as HTMLButtonElement;
    expect(yesBtn.textContent).toBe("yes, this is my journal");
    expect(yesBtn.getAttribute("type")).toBe("button");
    expect(yesBtn.type).toBe("button");
    expect(yesBtn.classList.contains("fluent-accent")).toBe(true);

    expect(card.contains(rejectBtn)).toBe(false);
    expect(card.contains(yesBtn)).toBe(false);
    expect(rejectBtn.getAttribute("aria-hidden")).toBeNull();
    expect(yesBtn.getAttribute("aria-hidden")).toBeNull();

    expect(byId(ids["settings.pairing.confirmContinue"])).toBeNull();
    expect(byId(ids["settings.pairing.confirmCancel"])).toBeNull();
  });

  it("lands on the mark when Settings opens on a held pairing", () => {
    const dump = awaitingConfirmationDump(sampleMarkSpec("liquefy", "smock", "#3b82f6"));
    app.__test__.setRoute("home");
    app.__test__.setHealth(dump);
    app.__test__.renderSettings(dump);

    expect(app.__test__.getRoute()).toBe("journal");
    expect(document.activeElement).toBe(present(ids["settings.pairing.markCard"]));

    // Only the first render moves the owner. Going back to home stays there.
    app.__test__.setRoute("home");
    app.__test__.renderSettings(dump);
    expect(app.__test__.getRoute()).toBe("home");
  });

  it("stays on home when home already shows the finish-connecting action", () => {
    const base = awaitingConfirmationDump(sampleMarkSpec("liquefy", "smock", "#3b82f6"));
    const dump = {
      ...base,
      sync: { ...base.sync, pairing: { ...base.sync.pairing, finish_connecting: true } },
      setup: { ...base.setup, sequence_enabled: true, wizard: "done" as const },
    };
    app.__test__.setRoute("home");
    app.__test__.setHealth(dump);
    app.__test__.renderSettings(dump);

    expect(app.__test__.getRoute()).toBe("home");
    expect(present(ids["settings.pairing.finishConnecting"])).not.toBeNull();
  });

  it("asks for no mark on the open row while finishing a connection", () => {
    const base = awaitingConfirmationDump(sampleMarkSpec("liquefy", "smock", "#3b82f6"));
    const dump = {
      ...base,
      sync: { ...base.sync, pairing: { ...base.sync.pairing, finish_connecting: true } },
      setup: { ...base.setup, sequence_enabled: true, wizard: "done" as const },
    };
    app.__test__.setRoute("journal");
    app.__test__.setHealth(dump);
    app.__test__.renderSettings(dump);

    expect(present(ids["settings.journal.unavailable"]).textContent).not.toContain("mark");
  });

  it("renders unreadable mark card when mark is absent with accessible name and non-default buttons", () => {
    const dump = awaitingConfirmationDump(null);

    app.__test__.setRoute("journal");
    app.__test__.setHealth(dump);
    app.__test__.renderSettings(dump);

    const card = present(ids["settings.pairing.markCard"]);
    expect(card.getAttribute("role")).toBe("img");
    expect(card.getAttribute("tabindex")).toBe("-1");
    expect(card.getAttribute("aria-label")).toBe("your journal's mark, unavailable right now");
    expect(document.activeElement).toBe(card);

    expect(card.parentElement?.textContent).toContain("couldn't verify");
    expect(card.parentElement?.textContent).toContain(
      "this PC couldn't work out your journal's mark, so there's nothing to compare. continue only if you're sure the link came from your journal.",
    );

    const cancelBtn = present(ids["settings.pairing.confirmCancel"]) as HTMLButtonElement;
    expect(cancelBtn.textContent).toBe("cancel pairing");
    expect(cancelBtn.getAttribute("type")).toBe("button");
    expect(cancelBtn.type).toBe("button");
    expect(cancelBtn.classList.contains("fluent-control")).toBe(true);

    const continueBtn = present(ids["settings.pairing.confirmContinue"]) as HTMLButtonElement;
    expect(continueBtn.textContent).toBe("continue anyway");
    expect(continueBtn.getAttribute("type")).toBe("button");
    expect(continueBtn.type).toBe("button");
    expect(continueBtn.classList.contains("fluent-accent")).toBe(true);

    expect(card.contains(cancelBtn)).toBe(false);
    expect(card.contains(continueBtn)).toBe(false);
    expect(cancelBtn.getAttribute("aria-hidden")).toBeNull();
    expect(continueBtn.getAttribute("aria-hidden")).toBeNull();

    expect(byId(ids["settings.pairing.confirmYes"])).toBeNull();
    expect(byId(ids["settings.pairing.confirmReject"])).toBeNull();
  });

  it("does not render pairing input while awaiting and enter key does not invoke pair or answer", () => {
    invokeMock.mockReset();
    const dump = awaitingConfirmationDump(null);
    app.__test__.setRoute("journal");
    app.__test__.setHealth(dump);
    app.__test__.renderSettings(dump);

    expect(byId(ids["settings.pairing.input"])).toBeNull();

    window.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));

    const pairCalls = invokeMock.mock.calls.filter(
      ([cmd]) => cmd === "pair" || cmd === "answer_pairing",
    );
    expect(pairCalls.length).toBe(0);
  });

  it("retains focus on subsequent renders when focus was moved away from mark card", () => {
    const mark = sampleMarkSpec("liquefy", "smock", "#3b82f6");
    const dump = awaitingConfirmationDump(mark);

    app.__test__.setRoute("journal");
    app.__test__.setHealth(dump);
    app.__test__.renderSettings(dump);

    const card = present(ids["settings.pairing.markCard"]);
    expect(document.activeElement).toBe(card);

    document.body.tabIndex = -1;
    document.body.focus();
    expect(document.activeElement).toBe(document.body);

    app.__test__.renderSettings(dump);
    expect(document.activeElement).toBe(document.body);
  });

  it("renders not paired for not_paired phase even with pair_link detail", () => {
    const base = notPairedDump();
    const dump = {
      ...base,
      sync: {
        ...base.sync,
        pairing: {
          ...base.sync.pairing,
          phase: "not_paired" as const,
          detail: "pair_link",
        },
      },
    };

    app.__test__.setRoute("journal");
    app.__test__.setHealth(dump);
    app.__test__.renderSettings(dump);

    const text = present(ids["settings.pairing.state"]).textContent ?? "";
    expect(text).toBe("not paired");
  });

  it("explains a non-HTTPS 06 refusal without changing the pairing and clears it on edit", async () => {
    const initial = notPairedDump();
    invokeMock.mockImplementation(async (cmd) => {
      if (cmd === "pair") throw "insecure_relay";
    });
    app.__test__.setRoute("journal");
    app.__test__.setHealth(initial);
    app.__test__.renderSettings(initial);
    const input = () => present(ids["settings.pairing.input"]) as HTMLInputElement;
    input().value = "https://go.solstone.app/p#fixture";
    input().dispatchEvent(new Event("input"));
    (present(ids["settings.pairing.submit"]) as HTMLButtonElement).click();
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(document.querySelector('[role="alert"]')?.textContent).toContain("relay address without HTTPS");
    expect(present(ids["settings.pairing.state"]).textContent).toBe("not paired");
    input().value = "";
    input().dispatchEvent(new Event("input"));
    expect(document.body.textContent).not.toContain("relay address without HTTPS");
  });

  it("keeps pending presentation while pair call is pending and renders comparison only after proof settles as awaiting", async () => {
    invokeMock.mockReset();
    const mark = sampleMarkSpec("liquefy", "smock", "#3b82f6");
    const initialDump = notPairedDump();
    const awaitingDump = {
      ...awaitingConfirmationDump(mark),
      sync: {
        ...awaitingConfirmationDump(mark).sync,
        pairing: {
          ...awaitingConfirmationDump(mark).sync.pairing,
          finish_connecting: false,
        },
      },
    };

    // First case: pending pair resolves to paired
    app.__test__.setRoute("journal");
    app.__test__.setHealth(initialDump);
    app.__test__.renderSettings(initialDump);

    const input = present(ids["settings.pairing.input"]) as HTMLInputElement;
    input.value = "https://go.solstone.app/p#testlink1";
    input.dispatchEvent(new Event("input"));

    let resolvePair!: () => void;
    const pairPromise = new Promise<void>((resolve) => {
      resolvePair = resolve;
    });
    invokeMock.mockImplementation(async (cmd) => {
      if (cmd === "pair") return pairPromise;
      return undefined;
    });

    const submitBtn = present(ids["settings.pairing.submit"]) as HTMLButtonElement;
    submitBtn.click();

    // While that call is pending, renderSettings with awaiting_confirmation and a mark, finish_connecting false
    app.__test__.renderSettings(awaitingDump);

    // settings.pairing.confirmYes, confirmReject, confirmContinue, and confirmCancel are absent
    expect(byId(ids["settings.pairing.confirmYes"])).toBeNull();
    expect(byId(ids["settings.pairing.confirmReject"])).toBeNull();
    expect(byId(ids["settings.pairing.confirmContinue"])).toBeNull();
    expect(byId(ids["settings.pairing.confirmCancel"])).toBeNull();

    // Resolve after setHealth of a paired dump with a mark
    const pairedDump = {
      ...notPairedDump(),
      sync: {
        ...notPairedDump().sync,
        pairing: {
          ...notPairedDump().sync.pairing,
          phase: "paired" as const,
          mark,
          binding: "abc123binding",
        },
      },
    };
    app.__test__.setHealth(pairedDump);
    resolvePair();
    await pairPromise;
    await new Promise((r) => setTimeout(r, 0));

    // those controls stay absent, and settings.pairing.mark is present
    expect(byId(ids["settings.pairing.confirmYes"])).toBeNull();
    expect(byId(ids["settings.pairing.confirmReject"])).toBeNull();
    expect(byId(ids["settings.pairing.confirmContinue"])).toBeNull();
    expect(byId(ids["settings.pairing.confirmCancel"])).toBeNull();
    expect(byId(ids["settings.pairing.mark"])).not.toBeNull();

    // Second case, same pending start, resolves while health stays awaiting_confirmation with a mark
    resetRoot();
    app.__test__.setRoute("journal");
    app.__test__.setHealth(initialDump);
    app.__test__.renderSettings(initialDump);

    const input2 = present(ids["settings.pairing.input"]) as HTMLInputElement;
    input2.value = "https://go.solstone.app/p#testlink2";
    input2.dispatchEvent(new Event("input"));

    let resolvePair2!: () => void;
    const pairPromise2 = new Promise<void>((resolve) => {
      resolvePair2 = resolve;
    });
    invokeMock.mockImplementation(async (cmd) => {
      if (cmd === "pair") return pairPromise2;
      return undefined;
    });

    const submitBtn2 = present(ids["settings.pairing.submit"]) as HTMLButtonElement;
    submitBtn2.click();

    app.__test__.setHealth(awaitingDump);
    app.__test__.renderSettings(awaitingDump);
    expect(byId(ids["settings.pairing.confirmYes"])).toBeNull();

    resolvePair2();
    await pairPromise2;
    await new Promise((r) => setTimeout(r, 0));

    expect(byId(ids["settings.pairing.confirmYes"])).not.toBeNull();
  });
  it.each([true, false])("waits for delayed settled health after the pair RPC (confirmed=%s)", async (confirmed) => {
    const initial = notPairedDump();
    const mark = sampleMarkSpec("liquefy", "smock", "#3b82f6");
    let resolvePair!: () => void;
    const pending = new Promise<void>((resolve) => { resolvePair = resolve; });
    invokeMock.mockImplementation(async (cmd) => cmd === "pair" ? pending : undefined);
    app.__test__.setRoute("journal");
    app.__test__.setHealth(initial);
    app.__test__.renderSettings(initial);
    const input = present(ids["settings.pairing.input"]) as HTMLInputElement;
    input.value = "https://go.solstone.app/p#fixture";
    input.dispatchEvent(new Event("input"));
    (present(ids["settings.pairing.submit"]) as HTMLButtonElement).click();
    // Eligible pairing never publishes Awaiting before its proof has settled.
    const inFlight = { ...initial, sync: { ...initial.sync, pairing: {
      ...initial.sync.pairing, phase: "pairing" as const,
    } } };
    app.__test__.setHealth(inFlight);
    app.__test__.renderSettings(inFlight);
    resolvePair();
    await pending;
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(byId(ids["settings.pairing.confirmYes"])).toBeNull();
    expect(byId(ids["settings.pairing.confirmReject"])).toBeNull();
    const settled = { ...initial, sync: { ...initial.sync, pairing: {
      ...initial.sync.pairing, phase: confirmed ? "paired" as const : "awaiting_confirmation" as const,
      mark, binding: "fixture-binding", finish_connecting: false,
    } } };
    app.__test__.setHealth(settled);
    app.__test__.renderSettings(settled);
    expect(Boolean(byId(ids["settings.pairing.confirmYes"]))).toBe(!confirmed);
    expect(byId(ids[confirmed ? "settings.pairing.mark" : "settings.pairing.markCard"])).not.toBeNull();
    if (!confirmed) expect(byId(ids["settings.pairing.mark"])).toBeNull();
  });

});
