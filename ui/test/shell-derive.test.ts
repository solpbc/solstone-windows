import { t } from "../src/i18n";
import { describe, expect, it } from "vitest";
import {
  advanceFirstFill,
  audioTile,
  browsersTile,
  canRestartInPane,
  counterFacts,
  foldersTileLines,
  aboutJournalValue,
  audioSubline,
  sourceSubline,
  derivedComputerSoundWanted,
  greeting,
  greetingMessageId,
  homeJournalStage,
  journalFacts,
  journalStatus,
  legacyRoute,
  settingsNavigate,
  obsidianTile,
  pauseTimeLeft,
  screenTile,
  shelfBadges,
  spaceOnTile,
  widthClass,
  type AudioTileInput,
  type CounterDocument,
  type JournalPillInput,
  type ScreenTileInput,
} from "../src/shell/derive";

const quietAudio: AudioTileInput = {
  micEnabled: false,
  micAccessDenied: false,
  micDevicePresent: true,
  micTakingIn: false,
  systemAudioEnabled: false,
  systemAudioFaulted: false,
  systemAudioTakingIn: false,
  appPaused: false,
  wanted: null,
};

const quietScreen: ScreenTileInput = {
  enabled: false,
  accessDenied: false,
  failed: false,
  activityFailed: false,
  activityOn: false,
  activityRunning: false,
  appPaused: false,
  running: false,
  permissionAsked: true,
};

const caughtUp: JournalPillInput = {
  paired: true,
  refused: false,
  held: false,
  offline: false,
  connecting: false,
  waiting: 0,
  deliveryConfirmed: true,
};

describe("audio", () => {
  it("keeps a denied microphone as needs attention whether computer sound is on or off", () => {
    for (const systemAudioEnabled of [true, false]) {
      const tile = audioTile({
        ...quietAudio,
        micEnabled: true,
        micAccessDenied: true,
        systemAudioEnabled,
        systemAudioTakingIn: systemAudioEnabled,
      });
      expect(tile.word).toBe("needs attention");
    }
  });

  it("is on with no microphone when computer sound is on, and off when computer sound is off", () => {
    expect(
      audioTile({
        ...quietAudio,
        micDevicePresent: false,
        systemAudioEnabled: true,
        systemAudioTakingIn: true,
      }).word,
    ).toBe("on");
    expect(audioTile({ ...quietAudio, micDevicePresent: false }).word).toBe("off");
  });

  it("keeps audio calm while computer sound can start without a mic, and surfaces missing hardware only when no enabled leg can start", () => {
    expect(
      audioTile({
        ...quietAudio,
        micEnabled: true,
        micDevicePresent: false,
        systemAudioEnabled: true,
        systemAudioTakingIn: false,
      }),
    ).toMatchObject({ word: "setting up", switchOn: true });
    expect(
      audioTile({
        ...quietAudio,
        micEnabled: true,
        micDevicePresent: false,
        systemAudioEnabled: false,
      }),
    ).toMatchObject({ word: "needs attention", switchOn: true });
    expect(
      audioTile({
        ...quietAudio,
        micEnabled: true,
        micDevicePresent: true,
        micAllDisabled: true,
        systemAudioEnabled: false,
      }),
    ).toMatchObject({ word: "paused", switchOn: true });
    expect(
      audioTile({
        ...quietAudio,
        micEnabled: true,
        micDevicePresent: true,
        micAllDisabled: true,
        systemAudioEnabled: true,
        systemAudioDevicePresent: false,
      }),
    ).toMatchObject({ word: "needs attention", switchOn: true });
    expect(
      audioTile({
        ...quietAudio,
        micEnabled: true,
        micFaulted: true,
      }),
    ).toMatchObject({ word: "needs attention", switchOn: true });
    expect(audioTile({ ...quietAudio, micEnabled: true, micDevicePresent: true }).word).toBe(
      "setting up",
    );
  });

  it("derives a missing computer-sound bit from the live keys and does not treat both-off as false", () => {
    expect(derivedComputerSoundWanted(true, false, null)).toBe(false);
    expect(derivedComputerSoundWanted(false, true, null)).toBe(true);
    expect(derivedComputerSoundWanted(false, false, null)).toBe(true);
    expect(derivedComputerSoundWanted(true, true, null)).toBe(true);
    expect(derivedComputerSoundWanted(false, true, false)).toBe(false);
  });

  it("shows the tile on when only computer sound is taking in", () => {
    const tile = audioTile({
      ...quietAudio,
      systemAudioEnabled: true,
      systemAudioTakingIn: true,
      wanted: null,
    });
    expect(tile.word).toBe("on");
    expect(tile.switchOn).toBe(true);
  });

  it("does not let off hide a paused tile that is still on", () => {
    expect(audioTile({ ...quietAudio, appPaused: true }).word).toBe("off");
    expect(
      audioTile({ ...quietAudio, micEnabled: true, micTakingIn: true, appPaused: true }).word,
    ).toBe("paused");
  });

  it("names a microphone only while audio is on and that microphone is taking something in", () => {
    expect(
      audioTile({ ...quietAudio, micEnabled: true, micDevicePresent: true, micTakingIn: true }).namesMicrophone,
    ).toBe(true);
    expect(
      audioTile({
        ...quietAudio,
        micDevicePresent: false,
        systemAudioEnabled: true,
        systemAudioTakingIn: true,
      }).namesMicrophone,
    ).toBe(false);
    expect(
      audioTile({ ...quietAudio, micEnabled: true, micAccessDenied: true, micTakingIn: true }).namesMicrophone,
    ).toBe(false);
    expect(
      audioTile({
        ...quietAudio,
        micEnabled: false,
        micTakingIn: true,
        systemAudioEnabled: true,
        systemAudioTakingIn: true,
      }).namesMicrophone,
    ).toBe(false);
  });
});

describe("screen", () => {
  it("stays off when activity is kept on, and carries that fact", () => {
    const tile = screenTile({ ...quietScreen, activityOn: true, activityRunning: true });
    expect(tile.word).toBe("off");
    expect(tile.activityKept).toBe(true);
    expect(tile.activityAlongside).toBe(false);
  });

  it("names activity beside an on tile and not beside a fault", () => {
    const on = screenTile({ ...quietScreen, enabled: true, running: true, activityOn: true });
    expect(on.word).toBe("on");
    expect(on.activityAlongside).toBe(true);
    expect(on.activityKept).toBe(false);
    const faulted = screenTile({
      ...quietScreen,
      enabled: true,
      running: true,
      activityOn: true,
      accessDenied: true,
    });
    expect(faulted.word).toBe("needs attention");
    expect(faulted.activityAlongside).toBe(false);
  });

  it("stays paused when activity is still going, and carries that fact", () => {
    const tile = screenTile({
      ...quietScreen,
      enabled: true,
      appPaused: true,
      activityOn: true,
      activityRunning: true,
    });
    expect(tile.word).toBe("paused");
    expect(tile.activityKept).toBe(true);
  });

  it("does not claim activity is still on when the pause stopped it", () => {
    const tile = screenTile({ ...quietScreen, enabled: true, appPaused: true, activityOn: true });
    expect(tile.word).toBe("paused");
    expect(tile.activityKept).toBe(false);
    expect(tile.activityAlongside).toBe(true);
  });

  it("is needs attention when access is denied while enabled, and stays off when disabled", () => {
    expect(screenTile({ ...quietScreen, enabled: true, accessDenied: true }).word).toBe(
      "needs attention",
    );
    expect(screenTile({ ...quietScreen, enabled: false, accessDenied: true }).word).toBe("off");
    expect(screenTile({ ...quietScreen, enabled: false, failed: true }).word).toBe("off");
  });
});

describe("browsers", () => {
  it("requires configuration before reporting on or paused, and keeps faults ahead of pause", () => {
    expect(
      browsersTile({
        capture: "permitted",
        deliveryFailed: false,
        configured: false,
        appPaused: false,
      }).word,
    ).toBe("ready to set up");
    expect(
      browsersTile({
        capture: "paused",
        deliveryFailed: false,
        configured: false,
        appPaused: true,
      }).word,
    ).toBe("ready to set up");
    expect(
      browsersTile({
        capture: "permitted",
        deliveryFailed: false,
        configured: true,
        appPaused: false,
      }),
    ).toEqual({
      word: "on",
      switchOn: null,
      activityKept: false,
      activityAlongside: false,
      namesMicrophone: false,
    });
    expect(
      browsersTile({
        capture: "permitted",
        deliveryFailed: false,
        configured: true,
        appPaused: true,
      }).word,
    ).toBe("paused");
    expect(
      browsersTile({
        capture: "intake_off",
        deliveryFailed: false,
        configured: false,
        appPaused: false,
      }).word,
    ).toBe("needs attention");
    expect(
      browsersTile({
        capture: "paused",
        deliveryFailed: false,
        custodyFull: true,
        configured: false,
        appPaused: true,
      }).word,
    ).toBe("needs attention");
    expect(
      browsersTile({
        capture: "paused",
        deliveryFailed: true,
        custodyFull: false,
        custodyFailed: false,
        configured: true,
        appPaused: true,
      }).word,
    ).toBe("paused");
    expect(
      browsersTile({
        capture: "permitted",
        deliveryFailed: true,
        custodyFull: false,
        custodyFailed: false,
        configured: true,
        appPaused: false,
      }).word,
    ).toBe("on");
    expect(
      browsersTile({
        capture: "permitted",
        deliveryFailed: false,
        custodyFull: false,
        custodyFailed: true,
        configured: true,
        appPaused: false,
      }).word,
    ).toBe("needs attention");
    expect(
      browsersTile({
        capture: "not_paired",
        deliveryFailed: false,
        configured: false,
        appPaused: false,
      }).word,
    ).not.toBe("needs attention");
  });
});

describe("obsidian", () => {
  it("maps the existing state names", () => {
    expect(obsidianTile({ state: "needs_attention", vault: "v", foundCount: 1 })).toMatchObject({
      word: "needs attention",
      switchOn: true,
    });
    expect(obsidianTile({ state: "paused", vault: "v", foundCount: 1 })).toMatchObject({
      word: "paused",
      switchOn: true,
    });
    expect(obsidianTile({ state: "on", vault: "v", foundCount: 1 })).toMatchObject({
      word: "on",
      switchOn: true,
    });
    expect(
      obsidianTile({ state: "waiting_for_journal_update", vault: "v", foundCount: 1 }),
    ).toMatchObject({
      word: "setting up",
      switchOn: true,
    });
    expect(obsidianTile({ state: "confirm", vault: null, foundCount: 1 })).toMatchObject({
      word: "setting up",
      switchOn: null,
    });
    expect(obsidianTile({ state: "checking", vault: null, foundCount: 0 })).toMatchObject({
      word: "checking…",
      switchOn: true,
    });
    expect(obsidianTile({ state: "off", vault: null, foundCount: 0 }).word).toBe("off");
    expect(obsidianTile({ state: "off", vault: "v", foundCount: 1 }).word).toBe("off");
    expect(obsidianTile({ state: "off", vault: null, foundCount: 0, armed: true }).word).toBe(
      "ready to set up",
    );
    expect(obsidianTile({ state: "off", vault: null, foundCount: 0, armed: true }).switchOn).toBe(
      true,
    );
  });
});

describe("setting-up line", () => {
  it("names what a source waits on when it knows, and falls back when it doesn't", () => {
    const base = { word: "setting up" as const, paired: true, companion: "", setup: "", attention: "" };
    expect(sourceSubline({ ...base, settingUp: "waiting on the owner" })).toBe("waiting on the owner");
    expect(sourceSubline(base)).toBe(sourceSubline({ ...base, paired: false, settingUp: undefined }));
    expect(sourceSubline({ ...base, word: "on", companion: "c", settingUp: "x" })).toBe("c");
  });
});

describe("journal status and pause duration", () => {
  it.each([0, 3])("explains a refused pairing with %i waiting", (waiting) => {
    const input = { ...caughtUp, paired: false, local: false, pairingDetail: "journal_refused", refused: true, waiting };
    const headline = waiting ? t("windows.pill.refusedwaitingcount", { count: waiting }) : t("windows.pill.refused");
    expect(journalStatus(input).pill).toBe(headline);
    expect(journalStatus(input).pillKind).toBe("neutral");
    expect(journalStatus(input).lead).toEqual({ headline, lines: [t("windows.ui.thispccantconnecttoyour")] });
  });

  it("does not ask a PC without a previous pairing to pair again", () => {
    const input = { ...caughtUp, paired: false, local: false, pairingDetail: "io" };
    expect(journalStatus(input).pill).toBe(t("windows.desktop.shared.app.notpaired"));
    expect(journalStatus(input).lead.lines).not.toContain(t("windows.ui.thispccantconnecttoyour"));
  });

  it.each([
    ["keyed_retained", "couldn't verify the connection"],
    ["keyed_unfinished", "pairing isn't confirmed"],
    ["keyed_ended", "this pairing has ended"],
  ])("keeps journal pill and status consistent for %s", (pairingDetail, expected) => {
    const input = { ...caughtUp, paired: false, pairingDetail };
    expect(journalStatus(input).pill).toBe(expected);
    expect(journalStatus(input).lead.headline).toBe(expected);
    expect(journalStatus(input).pillKind).toBe("neutral");
  });

  it("leads caught up with the journal line, keeps holds honest, and does not duplicate import faults", () => {
    const calm = journalStatus(caughtUp).lead;
    expect(journalStatus({ ...caughtUp, heldForJournal: true, waiting: 0 }).lead).not.toEqual(calm);
    expect(journalStatus({ ...caughtUp, heldForJournal: true, waiting: 0 }).pillKind).toBe("neutral");
    expect(journalStatus({ ...caughtUp, heldForAuth: true, waiting: 0 }).lead).not.toEqual(calm);
    expect(journalStatus({ ...caughtUp, heldForAuth: true, waiting: 0 }).pillKind).toBe("neutral");
    expect(journalStatus({ ...caughtUp, heldForAuth: true, waiting: 3 }).lead.headline).toBe(
      journalStatus({ ...caughtUp, heldForAuth: true, waiting: 3 }).pill,
    );
    expect(calm.headline).toBe("all caught up");
    expect(calm.lines).toContain("everything is in your journal");

    // Before anything has gone in, connected is all it says.
    const first = journalStatus({ ...caughtUp, deliveryConfirmed: false });
    expect(first.pill).toBe(journalStatus(caughtUp).pill);
    expect(first.lead).toEqual({
      headline: t("windows.ui.connected"),
      lines: [t("windows.ui.nothingwaitingtosync")],
    });
    expect(calm.lines.join(" ")).not.toContain("on this device");

    // Something kept back can't go in yet, so nothing says all is in or nothing waits.
    for (const deliveryConfirmed of [true, false]) {
      for (const hasRefused of [false, true]) {
        const held = journalStatus({ ...caughtUp, deliveryConfirmed, holdsUncounted: true, hasRefused });
        expect(held.lead).toEqual({ headline: t("windows.ui.connected"), lines: [] });
        expect(held.pillKind).toBe("neutral");
      }
    }

    // Refused or failed-for-good items stay quiet on connected without claiming caught up.
    const refusedQuiet = journalStatus({ ...caughtUp, deliveryConfirmed: true, hasRefused: true });
    expect(refusedQuiet.pillKind).toBe("connected");
    expect(refusedQuiet.pill).toBe(t("windows.ui.connected"));
    expect(refusedQuiet.lead).toEqual({
      headline: t("windows.ui.connected"),
      lines: [t("windows.ui.nothingwaitingtosync")],
    });

    // Clearing hasRefused restores caught up when delivery is confirmed and nothing is kept back.
    const restored = journalStatus({ ...caughtUp, deliveryConfirmed: true, hasRefused: false });
    expect(restored.pillKind).toBe("connected");
    expect(restored.lead).toEqual({
      headline: t("windows.ui.allcaughtup"),
      lines: [t("windows.ui.everythingisinyourjournal")],
    });

    const waiting = journalStatus({ ...caughtUp, offline: true, waiting: 4 }).lead;
    expect(waiting.headline).toBe(journalStatus({ ...caughtUp, offline: true, waiting: 4 }).pill);
    expect(waiting.lines).toEqual(["on this device"]);

    const quiet = journalStatus({ ...caughtUp, offline: true, waiting: 0 }).lead;
    expect(quiet.headline).toContain("offline");
    expect(quiet.headline).not.toMatch(/\d/);
    expect(quiet.lines.join(" ")).not.toMatch(/\d/);
    expect(quiet.lines).not.toContain("on this device");

    for (const waiting of [0, 3]) {
      const connecting = { ...caughtUp, connecting: true, waiting };
      expect(journalStatus(connecting).pill).toBe("connecting…");
      expect(journalStatus(connecting).pillKind).toBe("neutral");
      expect(journalStatus(connecting).lead).toEqual({ headline: "connecting…", lines: [] });
    }
  });

  it("names connection, and last reached only for a real instant", () => {
    expect(journalFacts({ paired: false, link: "connected", lastReached: "just now" })).toEqual([]);
    const live = journalFacts({ paired: true, link: "connected", lastReached: "just now" });
    expect(live.map((fact) => fact.label)).toEqual(["connection", "last reached"]);
    const open = journalFacts({ paired: true, link: "offline", lastReached: null });
    expect(open.map((fact) => fact.label)).toEqual(["connection"]);
    expect(open[0]?.value).not.toBe(live[0]?.value);
  });

  it("keeps an offline line, and the count only when there is one", () => {
    const quiet = journalStatus({ ...caughtUp, offline: true, waiting: 0 }).pill;
    const counted = journalStatus({ ...caughtUp, offline: true, waiting: 4 }).pill;
    expect(quiet.trim().length).toBeGreaterThan(0);
    expect(counted).not.toBe(quiet);
    expect(counted).toContain("4");
    expect(quiet).not.toMatch(/\d/);
    expect(quiet).toContain("offline");
  });

  it("rounds a pause up to whole minutes and keeps indefinite apart", () => {
    expect(pauseTimeLeft(null)).toEqual({ kind: "untilResume" });
    expect(pauseTimeLeft(30)).toEqual({ kind: "lessThanAMinute" });
    expect(pauseTimeLeft(61)).toEqual({ kind: "minutes", minutes: 2 });
    expect(pauseTimeLeft(60)).toEqual({ kind: "minutes", minutes: 1 });
  });
});

describe("restart", () => {
  it("allows both audio and screen panes to show restart when both have retriable faults", () => {
    const both = {
      phaseError: true,
      micFaulted: true,
      systemAudioFaulted: false,
      screenFaulted: true,
      activityFaulted: false,
      storageFault: true,
    };
    expect(canRestartInPane(both, "audio")).toBe(true);
    expect(canRestartInPane(both, "screen")).toBe(true);
    expect(canRestartInPane(both, "technicalDetails")).toBe(false);
    expect(
      canRestartInPane({ ...both, screenFaulted: false, activityFaulted: false }, "screen"),
    ).toBe(false);
    expect(
      canRestartInPane(
        {
          phaseError: true,
          micFaulted: false,
          systemAudioFaulted: false,
          screenFaulted: false,
          activityFaulted: false,
          storageFault: true,
        },
        "technicalDetails",
      ),
    ).toBe(true);

    // Breaker-open desktop_activity kept running through owner pause still gets screen recovery.
    const pausedActivityBreaker = {
      phaseError: false,
      pausedActivityFault: true,
      micFaulted: false,
      systemAudioFaulted: false,
      screenFaulted: false,
      activityFaulted: true,
      storageFault: false,
    };
    expect(canRestartInPane(pausedActivityBreaker, "screen")).toBe(true);
    expect(canRestartInPane(pausedActivityBreaker, "audio")).toBe(false);
    expect(canRestartInPane({ ...pausedActivityBreaker, pausedActivityFault: false }, "screen")).toBe(false);
  });

  it("keeps offline waiting folder counts off the Home folders tile", () => {
    const lines = foldersTileLines({
      v: 1,
      folders: [
        {
          id: "f1",
          name: "Work",
          path: "C:\\Work",
          label: "Work",
          mode: "on",
          returning: false,
          kinds: { notes: true, documents: true, transcripts: false, screenshots: false, photos: false, other: false },
          waiting: 7,
          items_taken_in: 0,
          cant_read: 0,
          fallback_to_details: 0,
          paused_by_computer: false,
        },
      ],
      facets: [],
      facets_state: "ready",
      computer_paused: false,
      paired: true,
      offline: true,
      journal_lists: false,
    });
    expect(lines.companion).toBe("Work");
  });
});

describe("routes and widths", () => {
  it("opens the deck from sources, and a source page from the attention payload", () => {
    expect(settingsNavigate("sources")).toEqual({ row: "home", pane: "status" });
    expect(settingsNavigate("home")).toEqual({ row: "home", pane: "status" });
    expect(settingsNavigate("audio")).toEqual({ row: "home", pane: "audio" });
    expect(settingsNavigate("screen")).toEqual({ row: "home", pane: "screen" });
    expect(settingsNavigate("journal")).toEqual({ row: "journal", pane: "status" });
  });

  it("maps each old route", () => {
    expect(legacyRoute("home")).toEqual({ row: "home", pane: "status" });
    expect(legacyRoute("sources")).toEqual({ row: "home", pane: "status" });
    expect(legacyRoute("privacy")).toEqual({ row: "home", pane: "screenLeftOut" });
    expect(legacyRoute("journal")).toEqual({ row: "journal", pane: "status" });
    expect(legacyRoute("shortcut")).toEqual({ row: "thisPc", pane: "status" });
    expect(legacyRoute("storage")).toEqual({ row: "thisPc", pane: "status" });
    expect(legacyRoute("updates")).toEqual({ row: "updates", pane: "status" });
    expect(legacyRoute("help")).toEqual({ row: "help", pane: "status" });
  });

  it("picks the width from the inner width alone", () => {
    expect(widthClass(719)).toBe("phone");
    expect(widthClass(720)).toBe("narrower");
    expect(widthClass(1099)).toBe("narrower");
    expect(widthClass(1100)).toBe("full");
  });

  it("names computer sound ahead of a microphone", () => {
    expect(audioSubline({ systemAudioOn: true, word: "on", microphone: "mic" })).toBe("with computer sound");
    expect(audioSubline({ systemAudioOn: true, word: "paused", microphone: null })).toBe("with computer sound");
    expect(audioSubline({ systemAudioOn: false, word: "on", microphone: "mic" })).toBe("mic");
    expect(audioSubline({ systemAudioOn: false, word: "off", microphone: "mic" })).toBe("");
    expect(audioSubline({ systemAudioOn: true, word: "needs attention", microphone: null })).toBe("");
  });

  it("gives every state its line, and a fault its own diagnosis", () => {
    expect(
      sourceSubline({
        word: "off",
        paired: false,
        companion: "x",
        setup: "s",
        attention: "a",
        offDescription: "microphone and computer sound",
      }),
    ).toBe("microphone and computer sound");
    expect(
      sourceSubline({
        word: "off",
        paired: true,
        companion: "x",
        setup: "s",
        attention: "a",
        offDescription: "microphone and computer sound",
      }),
    ).toBe("microphone and computer sound");
    expect(sourceSubline({ word: "off", paired: false, companion: "x", setup: "s", attention: "a" })).toBe("");
    expect(sourceSubline({ word: "setting up", paired: false, companion: "x", setup: "s", attention: "a" })).toBe(
      "getting ready…",
    );
    expect(sourceSubline({ word: "ready to set up", paired: false, companion: "x", setup: "s", attention: "a" })).toBe(
      "s",
    );
    expect(
      sourceSubline({
        word: "needs attention",
        paired: false,
        companion: "with computer sound",
        setup: "s",
        attention: "no microphone is available.",
      }),
    ).toBe("no microphone is available.");
    expect(sourceSubline({ word: "on", paired: false, companion: "with computer sound", setup: "", attention: "" })).toBe(
      "with computer sound",
    );
  });

  it("does not repeat journal on the unknown about value", () => {
    expect(aboutJournalValue("journal unknown")).toBe("unknown");
    expect(aboutJournalValue("journal 0.4.2 · ubuntu 24.04 · x86_64")).toBe(
      "journal 0.4.2 · ubuntu 24.04 · x86_64",
    );
  });
});

describe("counters", () => {
  it("shows no rows for a missing read, and not a zero", () => {
    expect(counterFacts(null)).toBeNull();
  });

  it("keeps each source's own last, and does not call a quarantined zero nothing yet", () => {
    const document: CounterDocument = {
      started: "2026-11-09",
      audio: { seconds: 0, last: 20 },
      screen: { seconds: 4, last: 99 },
      browsers: { total: 3, last: 5 },
      obsidian: { total: 0, last: null },
    };
    const rows = counterFacts(document);
    expect(rows).not.toBeNull();
    const bySource = Object.fromEntries(rows!.map((row) => [row.source, row]));
    expect(bySource.audio.nothingYet).toBe(false);
    expect(bySource.audio.last).toBe(20);
    expect(bySource.audio.pageIncludesStarted).toBe(true);
    expect(bySource.screen.last).toBe(99);
    expect(bySource.browsers.last).toBe(5);
    expect(bySource.obsidian.nothingYet).toBe(true);
    expect(bySource.obsidian.last).toBeNull();
    expect(bySource.obsidian.pageIncludesStarted).toBe(false);
  });
});

describe("deck and shelf", () => {

  it("badges the shelf row a notice belongs to", () => {
    expect(
      shelfBadges({ unknownJournal: false, journalOffline: false, shortcutNeedsRepair: false, updateAvailable: false }),
    ).toEqual([]);
    expect(
      shelfBadges({ unknownJournal: true, journalOffline: false, shortcutNeedsRepair: true, updateAvailable: true }),
    ).toEqual(["journal", "thisPc", "updates"]);
    expect(
      shelfBadges({ unknownJournal: false, journalOffline: true, shortcutNeedsRepair: false, updateAvailable: false }),
    ).toEqual(["journal"]);
  });

  it("space toggles a switch, skips browsers, and opens Obsidian to turn it on", () => {
    expect(spaceOnTile("audio", true)).toBe("toggle");
    expect(spaceOnTile("screen", false)).toBe("toggle");
    expect(spaceOnTile("browsers", null)).toBe("none");
    expect(spaceOnTile("obsidian", false)).toBe("open");
    expect(spaceOnTile("obsidian", true)).toBe("toggle");
    expect(spaceOnTile("obsidian", null)).toBe("none");
  });
});

describe("greeting", () => {
  it("follows the three hour bands for English and other three-daypart locales", () => {
    for (const loc of ["en-US", "de"]) {
      expect(greetingMessageId(4, loc)).toBe("windows.ui.goodevening");
      expect(greetingMessageId(5, loc)).toBe("windows.ui.goodmorning");
      expect(greetingMessageId(11, loc)).toBe("windows.ui.goodmorning");
      expect(greetingMessageId(12, loc)).toBe("windows.ui.goodafternoon");
      expect(greetingMessageId(14, loc)).toBe("windows.ui.goodafternoon");
      expect(greetingMessageId(15, loc)).toBe("windows.ui.goodafternoon");
      expect(greetingMessageId(16, loc)).toBe("windows.ui.goodafternoon");
      expect(greetingMessageId(17, loc)).toBe("windows.ui.goodevening");
      expect(greetingMessageId(18, loc)).toBe("windows.ui.goodevening");
      expect(greetingMessageId(23, loc)).toBe("windows.ui.goodevening");
    }
    expect(greeting(5)).toBe("good morning");
    expect(greeting(11)).toBe("good morning");
    expect(greeting(12)).toBe("good afternoon");
    expect(greeting(16)).toBe("good afternoon");
    expect(greeting(17)).toBe("good evening");
    expect(greeting(4)).toBe("good evening");
  });

  it("splits Indonesian afternoon into siang (12-14) and sore (15-17) with malam from 18-4", () => {
    for (const loc of ["id", "id-ID", "in", "in-ID", "in_ID", "id_ID"]) {
      expect(greetingMessageId(4, loc)).toBe("windows.ui.goodevening");
      expect(greetingMessageId(5, loc)).toBe("windows.ui.goodmorning");
      expect(greetingMessageId(11, loc)).toBe("windows.ui.goodmorning");
      expect(greetingMessageId(12, loc)).toBe("windows.ui.goodafternoon");
      expect(greetingMessageId(14, loc)).toBe("windows.ui.goodafternoon");
      expect(greetingMessageId(15, loc)).toBe("windows.ui.goodlateafternoon");
      expect(greetingMessageId(16, loc)).toBe("windows.ui.goodlateafternoon");
      expect(greetingMessageId(17, loc)).toBe("windows.ui.goodlateafternoon");
      expect(greetingMessageId(18, loc)).toBe("windows.ui.goodevening");
      expect(greetingMessageId(23, loc)).toBe("windows.ui.goodevening");
    }
  });

  it("keeps Vietnamese afternoon until 18:00", () => {
    for (const loc of ["vi", "vi-VN", "vi_VN"]) {
      expect(greetingMessageId(4, loc)).toBe("windows.ui.goodevening");
      expect(greetingMessageId(5, loc)).toBe("windows.ui.goodmorning");
      expect(greetingMessageId(12, loc)).toBe("windows.ui.goodafternoon");
      expect(greetingMessageId(17, loc)).toBe("windows.ui.goodafternoon");
      expect(greetingMessageId(18, loc)).toBe("windows.ui.goodevening");
    }
  });
});

describe("home's journal pane", () => {
  const local: JournalPillInput = {
    paired: false, refused: false, local: true, heldForAuth: false, held: false, offline: false,
    connecting: false, waiting: 0,
  } as JournalPillInput;
  const paired: JournalPillInput = { ...local, paired: true, local: false };

  it("invites a journal, then counts what waits for it, and leaves uncounted memories to status", () => {
    expect(homeJournalStage(local, false, false)).toEqual({ kind: "invite" });
    expect(homeJournalStage(local, true, false)).toBeNull();
    expect(homeJournalStage({ ...local, waiting: 3 }, true, false)).toEqual({ kind: "waiting", count: 3 });
  });

  it("belongs only to a first journal", () => {
    expect(homeJournalStage({ ...paired, waiting: 3 }, true, false)).toBeNull();
    expect(homeJournalStage({ ...paired, connecting: true }, true, true)).toEqual({ kind: "connecting" });
    expect(homeJournalStage({ ...paired, waiting: 3 }, true, true)).toEqual({ kind: "connected", left: 3 });
    expect(homeJournalStage({ ...paired, waiting: 3, activelyTransferring: true }, true, true))
      .toEqual({ kind: "filling", left: 3 });
    expect(homeJournalStage(paired, true, true)).toEqual({ kind: "connected", left: 0 });
  });

  it.each([
    ["refused", { refused: true }],
    ["held for sign-in", { heldForAuth: true }],
    ["held", { held: true }],
    ["offline", { offline: true }],
    ["waiting on a journal update", { heldForJournal: true }],
    ["imports ready to review", { importsReadyToReview: 2 }],
  ])("hands over to status when the journal is %s", (_name, change) => {
    expect(homeJournalStage({ ...paired, ...change }, true, true)).toBeNull();
  });

  it("ends once the queue has emptied and an ordinary memory comes in", () => {
    let fill = { most: 5, emptied: false };
    const step = (input: JournalPillInput) => {
      const next = advanceFirstFill(fill, input);
      if (next) fill = next;
      return next;
    };
    expect(step({ ...paired, connecting: true })).toEqual({ most: 5, emptied: false });
    expect(step({ ...paired, waiting: 7, activelyTransferring: true })).toEqual({ most: 7, emptied: false });
    expect(step({ ...paired, waiting: 2, offline: true })).toEqual({ most: 7, emptied: false });
    expect(step(paired)).toEqual({ most: 7, emptied: true });
    expect(step({ ...paired, waiting: 1 })).toBeNull();
  });

  it.each([{ importsReadyToReview: 1 }, { heldForJournal: true }])(
    "ends once the queue has emptied with an import left to deal with: %o",
    (left) => {
      const emptied = advanceFirstFill({ most: 3, emptied: false }, { ...paired, ...left });
      expect(emptied).toEqual({ most: 3, emptied: true });
      expect(advanceFirstFill(emptied!, { ...paired, ...left, waiting: 1 })).toBeNull();
    },
  );
});
