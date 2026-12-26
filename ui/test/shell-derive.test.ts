import { t } from "../src/i18n";
import { describe, expect, it } from "vitest";
import {
  audioTile,
  browsersTile,
  canRestartInPane,
  counterFacts,
  foldersTileLines,
  aboutJournalValue,
  audioSubline,
  sourceSubline,
  deckColumns,
  derivedComputerSoundWanted,
  greeting,
  greetingMessageId,
  headerWhilePaused,
  journalFacts,
  journalPill,
  journalPillVisual,
  legacyRoute,
  settingsNavigate,
  menuRows,
  obsidianTile,
  pauseTimeLeft,
  restartPlace,
  screenTile,
  shelfBadges,
  spaceOnTile,
  statusLead,
  statusRowOpens,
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
  needsNewLink: false,
  refused: false,
  syncPaused: false,
  held: false,
  offline: false,
  connecting: false,
  waitingToSync: false,
  waiting: 0,
  sourceNeedsAttention: false,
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

describe("journal pill and pause header", () => {
  it.each([0, 3])("explains a refused pairing with %i waiting", (waiting) => {
    const input = { ...caughtUp, paired: false, local: false, pairingDetail: "journal_refused", refused: true, waiting };
    const headline = waiting ? t("windows.pill.refusedwaitingcount", { count: waiting }) : t("windows.pill.refused");
    expect(journalPill(input)).toBe(headline);
    expect(journalPillVisual(input)).toBe("neutral");
    expect(statusLead(input)).toEqual({ headline, lines: [t("windows.ui.thispccantconnecttoyour")] });
  });

  it("does not ask a PC without a previous pairing to pair again", () => {
    const input = { ...caughtUp, paired: false, local: false, pairingDetail: "io" };
    expect(journalPill(input)).toBe(t("windows.desktop.shared.app.notpaired"));
    expect(statusLead(input).lines).not.toContain(t("windows.ui.thispccantconnecttoyour"));
  });

  it.each([
    ["keyed_retained", "couldn't verify the connection"],
    ["keyed_unfinished", "pairing isn't confirmed"],
    ["keyed_ended", "this pairing has ended"],
  ])("keeps journal pill and status consistent for %s", (pairingDetail, expected) => {
    const input = { ...caughtUp, paired: false, pairingDetail };
    expect(journalPill(input)).toBe(expected);
    expect(statusLead(input).headline).toBe(expected);
    expect(journalPillVisual(input)).toBe("neutral");
  });

  it("ignores a source fault and does not become a source state word", () => {
    const calm = journalPill(caughtUp);
    const faulted = journalPill({ ...caughtUp, sourceNeedsAttention: true });
    expect(faulted).toBe(calm);
    expect(faulted).not.toBe("needs attention");
    expect(faulted).not.toBe("on");
    expect(faulted).not.toBe("off");
  });

  it("leads caught up with the journal line, keeps holds honest, and does not duplicate import faults", () => {
    const calm = statusLead(caughtUp);
    expect(statusLead({ ...caughtUp, importsNeedOwner: true, waiting: 0 })).toEqual(calm);
    expect(statusLead({ ...caughtUp, heldForJournal: true, waiting: 0 })).not.toEqual(calm);
    expect(journalPillVisual({ ...caughtUp, heldForJournal: true, waiting: 0 })).toBe("neutral");
    expect(statusLead({ ...caughtUp, heldForAuth: true, waiting: 0 })).not.toEqual(calm);
    expect(journalPillVisual({ ...caughtUp, heldForAuth: true, waiting: 0 })).toBe("neutral");
    expect(calm.headline).toBe("all caught up");
    expect(calm.lines).toContain("everything is in your journal");
    expect(calm.lines.join(" ")).not.toContain("on this device");

    const waiting = statusLead({ ...caughtUp, offline: true, waiting: 4 });
    expect(waiting.headline).toBe(journalPill({ ...caughtUp, offline: true, waiting: 4 }));
    expect(waiting.lines).toEqual(["on this device"]);

    const quiet = statusLead({ ...caughtUp, offline: true, waiting: 0 });
    expect(quiet.headline).toContain("offline");
    expect(quiet.headline).not.toMatch(/\d/);
    expect(quiet.lines.join(" ")).not.toMatch(/\d/);
    expect(quiet.lines).not.toContain("on this device");

    for (const waiting of [0, 3]) {
      const connecting = { ...caughtUp, connecting: true, waitingToSync: false, waiting };
      expect(journalPill(connecting)).toBe("connecting…");
      expect(journalPillVisual(connecting)).toBe("neutral");
      expect(statusLead(connecting)).toEqual({ headline: "connecting…", lines: [] });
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
    const quiet = journalPill({ ...caughtUp, offline: true, waiting: 0 });
    const counted = journalPill({ ...caughtUp, offline: true, waiting: 4 });
    expect(quiet.trim().length).toBeGreaterThan(0);
    expect(counted).not.toBe(quiet);
    expect(counted).toContain("4");
    expect(quiet).not.toMatch(/\d/);
    expect(quiet).toContain("offline");
  });

  it("uses a journal word for the computer-only cases", () => {
    expect(journalPill({ ...caughtUp, syncPaused: true, waiting: 2 })).toContain("sync paused");
    expect(journalPill({ ...caughtUp, needsNewLink: true })).toBe("your journal needs a new link");
    expect(journalPill({ ...caughtUp, refused: true, waiting: 0 })).toBe("pair again");
  });

  it("shows the time left and one resume while paused, and no pause durations", () => {
    expect(headerWhilePaused(true)).toEqual({ timeLeft: true, resume: true, pauseDurations: false });
    expect(headerWhilePaused(false).resume).toBe(false);
  });

  it("rounds a pause up to whole minutes and keeps indefinite apart", () => {
    expect(pauseTimeLeft(null)).toEqual({ kind: "untilResume" });
    expect(pauseTimeLeft(30)).toEqual({ kind: "lessThanAMinute" });
    expect(pauseTimeLeft(61)).toEqual({ kind: "minutes", minutes: 2 });
    expect(pauseTimeLeft(60)).toEqual({ kind: "minutes", minutes: 1 });
  });
});

describe("menu", () => {
  it("names the first source that needs attention, once", () => {
    const rows = menuRows({
      needsAttention: ["obsidian", "screen"],
      paused: false,
      paired: true,
      journalReachable: true,
    });
    const attention = rows.filter((row) => row.kind === "attention");
    expect(attention).toEqual([{ kind: "attention", source: "screen" }]);
    expect(rows.some((row) => row.kind === "status" && row.disabled)).toBe(true);
    expect(rows.some((row) => row.kind === "pause")).toBe(true);
    expect(rows.some((row) => row.kind === "resume")).toBe(false);
    expect(rows.some((row) => row.kind === "openJournal")).toBe(true);
  });

  it("shows resume instead of pause, and omits the journal when unpaired", () => {
    const rows = menuRows({
      needsAttention: [],
      paused: true,
      paired: false,
      journalReachable: false,
    });
    expect(rows.some((row) => row.kind === "attention")).toBe(false);
    expect(rows.some((row) => row.kind === "resume")).toBe(true);
    expect(rows.some((row) => row.kind === "pause")).toBe(false);
    expect(rows.some((row) => row.kind === "openJournal")).toBe(false);
  });
});

describe("restart", () => {
  it("sits on the audio page for a microphone fault, and nowhere when the phase is not error", () => {
    expect(
      restartPlace({
        phaseError: true,
        micFaulted: true,
        systemAudioFaulted: false,
        screenFaulted: false,
        activityFaulted: false,
        storageFault: false,
      }),
    ).toBe("audio");
    expect(
      restartPlace({
        phaseError: false,
        micFaulted: true,
        systemAudioFaulted: false,
        screenFaulted: false,
        activityFaulted: false,
        storageFault: true,
      }),
    ).toBe("absent");
  });

  it("puts a storage-only fault in technical details", () => {
    expect(
      restartPlace({
        phaseError: true,
        micFaulted: false,
        systemAudioFaulted: false,
        screenFaulted: false,
        activityFaulted: false,
        storageFault: true,
      }),
    ).toBe("technicalDetails");
  });

  it("puts a screen or activity fault on the screen page, and an audio fault wins", () => {
    const quiet = {
      phaseError: true,
      micFaulted: false,
      systemAudioFaulted: false,
      screenFaulted: false,
      activityFaulted: false,
      storageFault: false,
    };
    expect(restartPlace({ ...quiet, screenFaulted: true })).toBe("screen");
    expect(restartPlace({ ...quiet, activityFaulted: true })).toBe("screen");
    expect(restartPlace({ ...quiet, systemAudioFaulted: true })).toBe("audio");
    expect(
      restartPlace({
        ...quiet,
        micFaulted: true,
        screenFaulted: true,
        activityFaulted: true,
        storageFault: true,
      }),
    ).toBe("audio");
    expect(restartPlace(quiet)).toBe("absent");
  });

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

  it("opens a status row onto that source", () => {
    expect(statusRowOpens("audio")).toBe("audio");
    expect(statusRowOpens("browsers")).toBe("browsers");
  });

  it("picks the width from the inner width alone", () => {
    expect(widthClass(719)).toBe("phone");
    expect(widthClass(720)).toBe("narrower");
    expect(widthClass(1099)).toBe("narrower");
    expect(widthClass(1100)).toBe("full");
    expect(deckColumns(widthClass(1100))).toBe(3);
    expect(deckColumns(widthClass(800))).toBe(2);
    expect(deckColumns(widthClass(400))).toBe(2);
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
});
