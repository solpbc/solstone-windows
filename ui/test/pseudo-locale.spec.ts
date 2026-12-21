// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

import fs from "node:fs";
import path from "node:path";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";

import { automationContract } from "../src/lib/contract";
import * as app from "../src/main";
import { t, stateWord } from "../src/i18n";
import { renderDesk, type DeskView, type DeskActions } from "../src/shell/view";
import {
  journalPill,
  statusLead,
  importTileView,
  type ImportTileInput,
} from "../src/shell/derive";
import { createDiscoverySection, patchDiscoverySection, type DiscoveryRenderContext } from "../src/discovery";
import { createTakeoutPhotosSlotController } from "../src/shell/takeoutPhotos";
import { createLogHelp } from "../src/logs";
import { renderMarkCard } from "../src/mark";
import { remoteCard } from "../src/shell/shared-sources";
import {
  exclusionRules,
  exclusionsDump,
  faultedSourceDump,
  micDeviceList,
  micView,
  notPairedDump,
  observingDump,
  pairedWithMarkDump,
  pausedDump,
  sampleMarkSpec,
  unknownJournalsDump,
  updateView,
} from "./fixtures";
import { CATALOGS } from "../../i18n/generated/esm/windows/catalogs.mjs";

const ids = automationContract.automation_ids;
const invokeMock = vi.mocked(invoke);
const STRICT = process.env.PSEUDO_LOCALE_STRICT !== "0";

const PSEUDO_OPEN = "\u27E6";
const PSEUDO_CLOSE = "\u27E7";
const BIDI_ISOLATE_RE = /[\u2066-\u2069]/g;

// Surgical allowlist: ONLY distinctive synthetic fixture tokens, fixed marks,
// non-prose symbols/punctuation/numbers, and literal third-party/OS tokens used
// as fixture data. Never add common English UI words here.
const FIXTURE_TOKEN_ALLOWLIST: readonly RegExp[] = [
  /C:\\FixtureVault\\Notes/g,
  /C:\\Users\\FixtureOwner\\FixtureInbox/g,
  /https?:\/\/solstone\.app\/install#windows/g,
  /support@solstone\.app/g,
  /Fixture[A-Za-z0-9_-]*/g,
  /fixture-[a-z0-9._-]+/gi,
  /sample-host\.example/gi,
  /\b2\.0\.99-fx\b/g,
  /\b2\.1\.0-fx\b/g,
  /\b2\.0\.116\b/g,
  /\b192\.168\.1\.50:443\b/g,
  /\bfx-[a-z0-9-]+\b/gi,
  /\bsolstone\.me\b/g,
  /\bsolstone\b/g,
  /\bsol pbc\b/g,
  /\bvit\b/g,
  /\bObsidian\b/g,
  /\bChrome\b/g,
  /\bEdge\b/g,
  /\bFirefox\b/g,
  /\bClaude Code\b/g,
  /\bCodex\b/g,
  /\bDisplay 1\b/g,
  /\bSpeakers\b/g,
  /\bUSB Mic\b/g,
  /\bArray Mic\b/g,
  /\bWebcam Mic\b/g,
  /\bsecret\.exe\b/g,
  /\bnotes\.exe\b/g,
  /\bbanking\b/g,
  /\bmedical\b/g,
  /\bliquefy\b/g,
  /\bsmock\b/g,
  /\bdistrust\b/g,
  /\bchokehold\b/g,
  /\bblue\b/g,
  /\bpurple\b/g,
  /\b(?:KiB|MiB|GiB|TiB)\b/g,
  /\b(?:Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)\b/g,
  /\bwindows app test-version\b/g,
  /\bwindows 11 26100\b/g,
  /\bx86_64\b/g,
  /\bjournal unknown\b/g,
  /\btest-version\b/g,
  /\b0\.2\.1\b/g,
  /\b## 0\.2\.1\b/g,
  /\bOne fix\b/g,
];

type Finding = {
  scenario: string;
  source: string;
  unbracketed: string;
  fullText: string;
};

function stripBracketed(raw: string): string {
  const cleaned = raw.replace(BIDI_ISOLATE_RE, "");
  let out = "";
  let depth = 0;
  for (const ch of cleaned) {
    if (ch === PSEUDO_OPEN) {
      depth += 1;
      continue;
    }
    if (ch === PSEUDO_CLOSE) {
      depth = Math.max(0, depth - 1);
      continue;
    }
    if (depth === 0) out += ch;
  }
  return out;
}

function residualAfterAllowlist(unbracketed: string): string {
  let text = unbracketed;
  for (const pattern of FIXTURE_TOKEN_ALLOWLIST) {
    text = text.replace(pattern, " ");
  }
  // Ignore bare digits, punctuation, whitespace, separators, and unitless symbols.
  return text.replace(/[\d\s.,;:!?·•—–\-+/\\()[\]{}"'<>×↻‹›…°%#*=~_]+/g, "").trim();
}

function isHidden(el: Element): boolean {
  let cur: Element | null = el;
  while (cur) {
    if (cur.hasAttribute("hidden")) return true;
    const tag = cur.tagName.toLowerCase();
    if (tag === "script" || tag === "style" || tag === "svg") return true;
    if (cur.getAttribute("aria-hidden") === "true") return true;
    if (cur instanceof HTMLElement && cur.style.display === "none") return true;
    cur = cur.parentElement;
  }
  return false;
}

function collectFindings(scenario: string, root: ParentNode): Finding[] {
  const findings: Finding[] = [];
  const checkValue = (source: string, raw: string | null | undefined) => {
    if (!raw) return;
    const trimmed = raw.trim();
    if (!trimmed) return;
    const unbracketed = stripBracketed(trimmed);
    const residual = residualAfterAllowlist(unbracketed);
    if (residual.length > 0) {
      findings.push({
        scenario,
        source,
        unbracketed: residual,
        fullText: trimmed.slice(0, 180),
      });
    }
  };

  if (document.title) {
    checkValue("<title>", document.title);
  }

  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  let node: Node | null;
  while ((node = walker.nextNode())) {
    const parent = node.parentElement;
    if (!parent || isHidden(parent)) continue;
    checkValue(`text:${parent.tagName.toLowerCase()}.${parent.className || "-"}`, node.nodeValue);
  }

  if (root instanceof Element || root === document) {
    const els = root.querySelectorAll("[placeholder], [aria-label], [title], [alt]");
    for (const el of els) {
      if (isHidden(el)) continue;
      for (const attr of ["placeholder", "aria-label", "title", "alt"]) {
        if (el.hasAttribute(attr)) {
          checkValue(`attr:${el.tagName.toLowerCase()}[${attr}]`, el.getAttribute(attr));
        }
      }
    }
  }
  return findings;
}

function resetRoot(): HTMLDivElement {
  document.body.replaceChildren();
  const rootEl = document.createElement("div");
  rootEl.id = "app";
  rootEl.setAttribute("data-automation-id", ids["settings.window.root"]);
  document.body.append(rootEl);
  app.__test__.reset();
  app.__test__.setRoot(rootEl);
  return rootEl;
}

function baseDeskView(overrides: Partial<DeskView> = {}): DeskView {
  return {
    width: "full",
    row: "home",
    shelfOpen: false,
    phoneShowsPane: false,
    greeting: t("windows.ui.goodmorning"),
    pill: t("windows.ui.connected"),
    journalName: t("windows.ui.yourjournal"),
    journalChips: null,
    pausedLine: null,
    badges: [],
    tiles: [
      { id: "audio", name: t("windows.ui.audio"), word: "on", sub: t("windows.addmore.localaudiodesc"), switchOn: true, switchLabel: t("windows.ui.audio"), selected: false, glyph: "audio" },
      { id: "screen", name: t("windows.ui.screen"), word: "off", sub: t("windows.addmore.localscreendesc"), switchOn: false, switchLabel: t("windows.ui.screen"), selected: false, glyph: "screen" },
    ],
    rows: [
      { id: "audio", name: t("windows.ui.audio"), nothingYet: false, total: t("windows.time.takenhours", { count: 3, display: "3" }), relative: t("windows.desktop.shared.app.justnow"), hasFacts: true },
    ],
    paneTitle: "",
    titleGlyph: null,
    paneIsStatus: true,
    connected: true,
    leadHeadline: t("windows.ui.allcaughtup"),
    leadLines: [t("windows.ui.everythingisinyourjournal")],
    kept: null,
    facts: [],
    showConnect: false,
    showTechnical: false,
    shelfPage: false,
    pageVerdict: null,
    ...overrides,
  };
}

function deskActions(): DeskActions {
  return {
    onShelf: vi.fn(),
    onShelfToggle: vi.fn(),
    onBackHome: vi.fn(),
    onPill: vi.fn(),
    onResume: vi.fn(),
    onClosePane: vi.fn(),
    onTechnical: vi.fn(),
    onTile: vi.fn(),
    onSwitch: vi.fn(),
    onStatus: vi.fn(),
  };
}

describe("en-XA pseudo-locale sweep", () => {
  beforeEach(() => {
    invokeMock.mockReset();
    invokeMock.mockResolvedValue(undefined as never);
    resetRoot();
  });

  it("overrides en-US catalog with pre-interpolation en-XA templates and validates Rust/ESM parity", () => {
    expect(CATALOGS["en-US"]).toContain(PSEUDO_OPEN);
    expect(CATALOGS["en-US"]).toContain(PSEUDO_CLOSE);
    expect(t("windows.ui.connected")).toBe("\u27E6cóónnééctééd\u27E7");
    expect(t("windows.desktop.shared.about.opensourcelocalfirst")).toContain("óópéén");
    // Fixed marks remain verbatim inside brackets.
    expect(t("windows.desktop.shared.about.setupwelcomebody1")).toContain("solstone");
    expect(t("windows.desktop.shared.about.setupwelcomebody1")).not.toContain("sóólstóónéé");
    // Non-default plural selector branches fire cleanly and keep raw wire args outside brackets.
    const one = t("windows.agents.waiting", { count: 1, display: "FixtureCount1" });
    const many = t("windows.agents.waiting", { count: 3, display: "FixtureCount3" });
    expect(one).toContain(PSEUDO_OPEN);
    expect(many).toContain("FixtureCount3");
    expect(stripBracketed(many)).toContain("FixtureCount3");
    expect(one).not.toBe(many);
    // Rust transformed FTL file exists and contains the same wrapped structure.
    const rustFtlPath = process.env.PSEUDO_LOCALE_RUST_FTL;
    expect(rustFtlPath).toBeTruthy();
    const rustFtl = fs.readFileSync(rustFtlPath!, "utf8");
    expect(rustFtl).toContain(PSEUDO_OPEN);
    expect(rustFtl).toContain("solstone");
  });

  it("exercises reachable WebView screens and states in en-XA and reports unbracketed runs", () => {
    const allFindings: Finding[] = [];
    const scenariosRun: string[] = [];

    const runScenario = (name: string, render: () => ParentNode | void) => {
      scenariosRun.push(name);
      const target = render() ?? document.body;
      allFindings.push(...collectFindings(name, target));
    };

    // 1–4: Legacy settings routes across core states (home, sources, pairing, exclusions, journal, updates, help)
    const dumpCases: Array<[string, () => ReturnType<typeof observingDump>]> = [
      ["observing", observingDump],
      ["not-paired", notPairedDump],
      ["paused", () => pausedDump(900)],
      ["faulted-screen", faultedSourceDump],
      ["exclusions", exclusionsDump],
      ["paired-with-mark", () => pairedWithMarkDump(sampleMarkSpec("liquefy", "smock"))],
      ["unknown-journal", () => unknownJournalsDump([{}])],
      [
        "waiting-offline",
        () => ({
          ...pairedWithMarkDump(sampleMarkSpec("liquefy", "smock")),
          sync: {
            ...pairedWithMarkDump(sampleMarkSpec("liquefy", "smock")).sync,
            journal_link: "offline",
            upload: {
              pending_segments: 2,
              uploaded_segments: 1,
              failed_segments: 0,
              quarantined_segments: 0,
              last_uploaded_segment: null,
              last_error: null,
            },
          },
        }),
      ],
    ];

    for (const [label, makeDump] of dumpCases) {
      for (const route of ["home", "sources", "journal", "privacy", "updates", "help"] as const) {
        runScenario(`${label}:${route}`, () => {
          const root = resetRoot();
          const dump = makeDump();
          app.__test__.setRoute(route);
          app.__test__.setHealth(dump);
          app.__test__.setExclusions?.(exclusionRules());
          app.__test__.setMicDevices?.(micDeviceList());
          app.__test__.setMicView?.(micView());
          app.__test__.setUpdateView?.(updateView(route === "updates" ? "downloading" : "up_to_date"));
          app.__test__.renderSettings(dump);
          return root;
        });
      }
    }

    // 5: Update display states
    const updateStates = [
      "never_checked",
      "up_to_date",
      "checking",
      "available",
      "downloading",
      "staged",
      "failed",
      "failed_with_available",
      "unavailable",
    ] as const;
    for (const state of updateStates) {
      runScenario(`updates:${state}`, () => {
        const root = resetRoot();
        const dump = observingDump();
        app.__test__.setRoute("updates");
        app.__test__.setHealth(dump);
        app.__test__.setUpdateView?.(updateView(state));
        app.__test__.renderSettings(dump);
        if (state === "downloading") {
          const fill = root.querySelector<HTMLElement>(`[data-automation-id="${ids["settings.updates.progress.fill"]}"]`);
          if (fill) {
            expect(fill.style.width).toMatch(/^\d+%$/);
          }
        }
        return root;
      });
    }

    // 6: Desktop shell views across widths and pill states
    const shellCases: Array<[string, Partial<DeskView>]> = [
      ["desk:full-connected", {}],
      ["desk:narrower-paused", { width: "narrower", pausedLine: t("windows.ui.pausedarg0minleft", { arg0: "15" }), badges: ["updates"] }],
      ["desk:phone-pane", { width: "phone", phoneShowsPane: true, paneIsStatus: false, paneTitle: t("windows.ui.screen"), pageVerdict: { word: "needs attention", switchOn: true, switchLabel: t("windows.ui.screen") } }],
      ["desk:syncing", { pillKind: "syncing", pill: t("windows.pill.syncing", { display: "3" }), leadHeadline: "3", leadLines: [t("windows.ui.syncingtoyourjournal")], leadIsCount: true, leadSyncingPulse: true }],
      ["desk:waiting-row", { waitingSources: [{ id: "screen", name: t("windows.ui.screen") }] }],
      ["desk:shelf-help", { row: "help", shelfPage: true }],
      ["desk:unpaired-no-foot", { showJournalFoot: false, connected: false, pill: t("windows.ui.onthisdevice"), rows: [] }],
    ];
    for (const [name, overrides] of shellCases) {
      runScenario(name, () => {
        const shell = renderDesk(
          baseDeskView(overrides),
          {
            notice: null,
            unread: null,
            saveRetry: null,
            paneExtra: null,
            shelfBody: document.createElement("section"),
          },
          deskActions(),
        );
        document.body.replaceChildren(shell);
        return shell;
      });
    }

    // 7: Pure derive outputs (journalPill, statusLead, importTileView)
    const pillInputs = [
      ["pill:unpaired-local", { paired: false, local: true, waiting: 0, offline: false, connecting: false, held: false, syncPaused: false, refused: false, heldForAuth: false, needsNewLink: false, activelyTransferring: false, syncingLingers: false, waitingToSync: false, heldForJournal: false }],
      ["pill:unpaired-legacy", { paired: false, local: false, waiting: 0, offline: false, connecting: false, held: false, syncPaused: false, refused: false, heldForAuth: false, needsNewLink: false, activelyTransferring: false, syncingLingers: false, waitingToSync: false, heldForJournal: false }],
      ["pill:offline-waiting", { paired: true, local: true, waiting: 4, offline: true, connecting: false, held: false, syncPaused: false, refused: false, heldForAuth: false, needsNewLink: false, activelyTransferring: false, syncingLingers: false, waitingToSync: false, heldForJournal: false }],
      ["pill:syncing", { paired: true, local: true, waiting: 2, offline: false, connecting: false, held: false, syncPaused: false, refused: false, heldForAuth: false, needsNewLink: false, activelyTransferring: true, syncingLingers: false, waitingToSync: false, heldForJournal: false }],
      ["pill:waiting", { paired: true, local: true, waiting: 2, offline: false, connecting: false, held: false, syncPaused: false, refused: false, heldForAuth: false, needsNewLink: false, activelyTransferring: false, syncingLingers: false, waitingToSync: false, heldForJournal: false }],
      ["pill:refused", { paired: true, local: true, waiting: 1, offline: false, connecting: false, held: false, syncPaused: false, refused: true, heldForAuth: true, needsNewLink: false, activelyTransferring: false, syncingLingers: false, waitingToSync: false, heldForJournal: false }],
      ["pill:needs-new-link", { paired: true, local: true, waiting: 0, offline: false, connecting: false, held: false, syncPaused: false, refused: false, heldForAuth: false, needsNewLink: true, activelyTransferring: false, syncingLingers: false, waitingToSync: false, heldForJournal: false }],
      ["pill:sync-paused", { paired: true, local: true, waiting: 2, offline: false, connecting: false, held: false, syncPaused: true, refused: false, heldForAuth: false, needsNewLink: false, activelyTransferring: false, syncingLingers: false, waitingToSync: false, heldForJournal: false }],
      ["pill:held", { paired: true, local: true, waiting: 1, offline: false, connecting: false, held: true, syncPaused: false, refused: false, heldForAuth: false, needsNewLink: false, activelyTransferring: false, syncingLingers: false, waitingToSync: false, heldForJournal: false }],
    ] as const;
    for (const [name, inp] of pillInputs) {
      runScenario(name, () => {
        const box = document.createElement("div");
        const p = document.createElement("span");
        p.textContent = journalPill(inp);
        const lead = statusLead(inp);
        if (name === "pill:needs-new-link" || name === "pill:sync-paused" || name === "pill:held") {
          expect(lead.headline).not.toBe("");
        }
        const h = document.createElement("h2");
        h.textContent = lead.headline;
        box.append(p, h, ...lead.lines.map((line) => {
          const el = document.createElement("p");
          el.textContent = line;
          return el;
        }));
        document.body.replaceChildren(box);
        return box;
      });
    }

    // 8: Import tile states
    const impBase: ImportTileInput = {
      available: true,
      needsAttention: false,
      rows: [],
      stagedReviews: [],
      unseenDiscovery: 0,
      takeoutPhotos: null,
    };
    const impCases: Array<[string, ImportTileInput]> = [
      ["import-tile:idle", impBase],
      ["import-tile:discovery", { ...impBase, unseenDiscovery: 2 }],
      ["import-tile:paused-nonresumable", { ...impBase, rows: [{ id: "fx-1", name: "fixture-alpha.zip", state: "paused", resumable: false, bytes_sent: 0, bytes_total: 0 }] }],
      ["import-tile:review", { ...impBase, rows: [{ id: "fx-2", name: "fixture-beta.zip", state: "ready_to_review", resumable: false, bytes_sent: 0, bytes_total: 1024 }] }],
    ];
    for (const [name, inp] of impCases) {
      runScenario(name, () => {
        const view = importTileView(inp);
        const el = document.createElement("div");
        const w = document.createElement("span");
        w.textContent = view.word ? stateWord(view.word) : "";
        const s = document.createElement("span");
        s.textContent = view.sub;
        if (name === "import-tile:paused-nonresumable") {
          expect(view.sub).not.toContain("0 B");
        }
        el.setAttribute("aria-label", view.ariaLabel);
        el.append(w, s);
        document.body.replaceChildren(el);
        return el;
      });
    }

    // 9: Import Discovery section (unpaired, ready, confirm, partial, empty, error)
    const discCases: Array<[string, Partial<DiscoveryRenderContext>]> = [
      ["discovery:unpaired", { pairingStatus: "unpaired", state: null }],
      [
        "discovery:ready-default",
        {
          pairingStatus: "ready",
          state: {
            one_time: null,
            repeat_check: null,
            unseen: 0,
            issue: null,
            confirmation: null,
            capability_issue: null,
            default_location: "C:\\Users\\FixtureOwner\\FixtureInbox",
            default_unavailable_reason: null,
          },
        },
      ],
      [
        "discovery:partial-with-row",
        {
          pairingStatus: "ready",
          state: {
            one_time: {
              id: "fx-chk-1",
              location: "C:\\Users\\FixtureOwner\\FixtureInbox",
              phase: "partial",
              last_success: 1766200000,
              skipped: 2,
              reasons: ["access"],
              can_repeat: true,
              overlaps_folders: false,
              rows: [
                {
                  id: "fx-row-1",
                  name: "fixture-alpha.zip",
                  size: 1048576,
                  modified: 1766100000,
                  kind: "keep",
                  mixed: false,
                  oversize: false,
                  size_limit: null,
                  dismissed: false,
                  can_choose: true,
                  part: null,
                  gap: false,
                  group_id: null,
                },
              ],
            },
            repeat_check: null,
            unseen: 0,
            issue: null,
            confirmation: null,
            capability_issue: null,
            default_location: "C:\\Users\\FixtureOwner\\FixtureInbox",
            default_unavailable_reason: null,
          },
        },
      ],
    ];
    for (const [name, overrides] of discCases) {
      runScenario(name, () => {
        const ctx: DiscoveryRenderContext = {
          state: null,
          pairingStatus: "ready",
          localMark: { words: "FixtureAlpha·FixtureBeta", chips: null },
          busy: false,
          transportError: null,
          cancelledNotice: false,
          stoppedFolder: null,
          nowSecs: 1766200100,
          ...overrides,
        };
        const section = createDiscoverySection();
        patchDiscoverySection(section, ctx, {
          onAction: vi.fn(),
          onRetryCapabilities: vi.fn(),
        });
        document.body.replaceChildren(section);
        return section;
      });
    }

    // 10: Takeout Photos controller (idle, failed-with-msg, ready_to_review, completed-empty)
    const tpCases: Array<[string, Record<string, unknown>]> = [
      ["takeout:idle", { contract_version: 1, service_available: true, availability: "ready", phase: { kind: "idle" }, can_cancel: false }],
      ["takeout:ready-review", { contract_version: 1, service_available: true, availability: "ready", phase: { kind: "ready_to_review", review_id: "fx-rev-1", photo_count: 12, day_count: 3, estimated_segments: 4, estimated_thoughts: 2, left_out_count: 1, resuming: false }, can_cancel: false }],
      ["takeout:completed-empty", { contract_version: 1, service_available: true, availability: "ready", phase: { kind: "completed", received_count: 0, matched_count: 0, stayed_out_count: 0, scanned_total: 0 }, can_cancel: false }],
      ["takeout:failed-raw-err", { contract_version: 1, service_available: true, availability: "ready", phase: { kind: "failed", reason: "other", error_message: "FixtureErrDetail" }, can_cancel: false }],
    ];
    for (const [name, doc] of tpCases) {
      runScenario(name, () => {
        const ctrl = createTakeoutPhotosSlotController({
          onAction: vi.fn(),
          onOpenReview: vi.fn(),
          onRetryAvailability: vi.fn(),
          announce: vi.fn(),
        });
        ctrl.update(doc as never, { paired: true, offline: false, busy: false, computerPaused: false });
        const wrap = document.createElement("div");
        wrap.append(ctrl.activeRunRoot, ctrl.idleCardRoot);
        if (name === "takeout:failed-raw-err") {
          expect(wrap.textContent).not.toContain("FixtureErrDetail");
        }
        document.body.replaceChildren(wrap);
        return wrap;
      });
    }

    // 11: Logs help, journal mark card, shared-sources remote card
    runScenario("logs:help", () => {
      const el = createLogHelp();
      document.body.replaceChildren(el);
      return el;
    });
    runScenario("mark:generic", () => {
      const el = renderMarkCard(null, "generic");
      document.body.replaceChildren(el);
      return el;
    });
    runScenario("mark:unavailable", () => {
      const el = renderMarkCard(null, "unavailable");
      document.body.replaceChildren(el);
      return el;
    });
    runScenario("mark:not-presented", () => {
      const el = renderMarkCard(null, "not-presented");
      document.body.replaceChildren(el);
      return el;
    });
    runScenario("shared-sources:remote-card", () => {
      const el = remoteCard([
        {
          cid: "fx-cid-1",
          name: "FixtureLaptop",
          mark: "device",
          vaults: [{ detail: "FixtureVault", state: stateWord("paused"), at: Math.floor(Date.now() / 1000) - 300 }],
        },
      ]);
      document.body.replaceChildren(el);
      return el;
    });

    // 12: Shipped Desktop Shell (setup.sequence_enabled = true, wizard = "done") including
    // deskFactBlock ("{total}, since {date}"), refused pairing, access_denied recovery, About, Unavailable
    const withDesktopShell = (base: ReturnType<typeof observingDump>) => ({
      ...base,
      setup: {
        sequence_enabled: true,
        wizard: "done" as const,
        notice_dismissed: true,
        has_deferred_link: false,
        handoff_rejected: false,
        desktop_activity_through_pause: false,
      },
    });
    const sampleCounters = {
      started: "2026-12-01",
      audio: { seconds: 7200, last: Math.floor(Date.now() / 1000) - 300 },
      screen: { seconds: 3600, last: Math.floor(Date.now() / 1000) - 600 },
      browsers: { total: 14, last: Math.floor(Date.now() / 1000) - 120 },
      obsidian: { total: 5, last: null },
      screenshots: { total: 3, last: null },
      folders: { total: 9, last: null },
      imports: { total: 2, last: null },
    };
    runScenario("desktop-shell:paired-status", () => {
      const root = resetRoot();
      const dump = withDesktopShell(pairedWithMarkDump(sampleMarkSpec("liquefy", "smock")));
      app.__test__.setHealth(dump);
      app.__test__.setCounters(sampleCounters);
      app.__test__.renderSettings(dump);
      return root;
    });
    runScenario("desktop-shell:audio-pane-facts", () => {
      const root = resetRoot();
      const dump = withDesktopShell(pairedWithMarkDump(sampleMarkSpec("liquefy", "smock")));
      app.__test__.setHealth(dump);
      app.__test__.setCounters(sampleCounters);
      app.__test__.renderSettings(dump);
      const audioTile = root.querySelector<HTMLButtonElement>(`[data-automation-id="${ids["desk.tile.audio"]}"]`);
      audioTile?.click();
      return root;
    });
    runScenario("desktop-shell:screen-access-denied", () => {
      const root = resetRoot();
      const base = withDesktopShell(faultedSourceDump());
      const dump = {
        ...base,
        sources: base.sources.map((s) =>
          s.kind === "screen" ? { ...s, state: "error" as const, error_reason: "access_denied" as const } : s,
        ),
      };
      app.__test__.setHealth(dump);
      app.__test__.setCounters(sampleCounters);
      app.__test__.renderSettings(dump);
      const screenTile = root.querySelector<HTMLButtonElement>(`[data-automation-id="${ids["desk.tile.screen"]}"]`);
      screenTile?.click();
      expect(root.querySelectorAll("button").length).toBeGreaterThan(0);
      return root;
    });
    runScenario("desktop-shell:refused-pairing", () => {
      const root = resetRoot();
      const base = withDesktopShell(notPairedDump());
      const dump = {
        ...base,
        sync: {
          ...base.sync,
          pairing: {
            ...base.sync.pairing,
            phase: "failed" as const,
            detail: "journal_refused",
          },
        },
      };
      app.__test__.setHealth(dump);
      app.__test__.renderSettings(dump);
      return root;
    });
    runScenario("desktop-shell:about", () => {
      const root = resetRoot();
      app.__test__.renderAbout(withDesktopShell(pairedWithMarkDump(sampleMarkSpec("liquefy", "smock"))));
      return root;
    });
    runScenario("desktop-shell:unavailable", () => {
      const root = resetRoot();
      app.__test__.renderUnavailable();
      return root;
    });

    console.log(`pseudo-locale scenarios: ${scenariosRun.length}, findings: ${allFindings.length}`);
    for (const f of allFindings) {
      console.log(`  [${f.scenario}] ${f.source} => unbracketed=${JSON.stringify(f.unbracketed)} full=${JSON.stringify(f.fullText)}`);
    }

    expect(scenariosRun.length).toBeGreaterThanOrEqual(70);
    if (STRICT) {
      expect(allFindings).toEqual([]);
    }
  });
});
