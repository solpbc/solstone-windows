// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
// @vitest-environment jsdom

import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import vm from "node:vm";
import { JSDOM } from "jsdom";
import { describe, expect, it } from "vitest";

const REPO_ROOT = resolve(import.meta.dirname, "../..");
const IMPORT_HOST_RS = readFileSync(
  resolve(REPO_ROOT, "crates/journal-window/src/import_host.rs"),
  "utf8",
);
const IMPORT_CONTRACT = JSON.parse(
  readFileSync(resolve(REPO_ROOT, "contracts/journal-web-host/import-host-contract.json"), "utf8"),
);
const AUTH_CONTRACT = JSON.parse(
  readFileSync(resolve(REPO_ROOT, "contracts/journal-web-host/auth-host-contract.json"), "utf8"),
);
const EXPORT_CONTRACT = JSON.parse(
  readFileSync(resolve(REPO_ROOT, "contracts/journal-web-host/export-host-contract.json"), "utf8"),
);
const TILE_CONTRACT = JSON.parse(
  readFileSync(resolve(REPO_ROOT, "contracts/journal-web-host/tile-host-contract.json"), "utf8"),
);
const WINDOW_CONTRACT = JSON.parse(
  readFileSync(resolve(REPO_ROOT, "contracts/journal-web-host/window-host-contract.json"), "utf8"),
);

const HOST_PATH = "/_solstone/import-host";
const HOST_HEADER = "x-solstone-host";
const REPLY_HEADER = "x-solstone-reply";
const ORIGIN = "http://127.0.0.1:61234";
const MASTER_NONCE = "master-bridge-secret-1111";
const TILES_NONCE = "tiles-event-secret-2222";

function extractPageAdapter(): string {
  const startMarker = 'const PAGE_ADAPTER: &str = r#"';
  const start = IMPORT_HOST_RS.indexOf(startMarker);
  if (start === -1) {
    throw new Error("PAGE_ADAPTER marker not found in import_host.rs");
  }
  const bodyStart = start + startMarker.length;
  const end = IMPORT_HOST_RS.indexOf('"#;', bodyStart);
  if (end === -1) {
    throw new Error("PAGE_ADAPTER closing delimiter not found in import_host.rs");
  }
  return IMPORT_HOST_RS.slice(bodyStart, end);
}

const PAGE_ADAPTER = extractPageAdapter();

function buildAdapterInvocation(
  origin = ORIGIN,
  nonce = MASTER_NONCE,
  tilesNonce: string | null = TILES_NONCE,
): string {
  return `${PAGE_ADAPTER}(${JSON.stringify(IMPORT_CONTRACT)}, ${JSON.stringify(AUTH_CONTRACT)}, ${JSON.stringify(EXPORT_CONTRACT)}, ${JSON.stringify(TILE_CONTRACT)}, ${JSON.stringify(origin)}, ${JSON.stringify(nonce)}, ${JSON.stringify(HOST_PATH)}, ${JSON.stringify(HOST_HEADER)}, ${JSON.stringify(REPLY_HEADER)}, ${JSON.stringify(tilesNonce)}, ${readFileSync(resolve(REPO_ROOT,"contracts/journal-web-host/continuity-host-contract.json"), "utf8")}, ${JSON.stringify(WINDOW_CONTRACT)});`;
}

function extractTilesAvailabilityTemplate(): string {
  const fnStart = IMPORT_HOST_RS.indexOf("pub fn tiles_availability_script(");
  if (fnStart === -1) {
    throw new Error("tiles_availability_script not found in import_host.rs");
  }
  const fmtStart = IMPORT_HOST_RS.indexOf('format!(\n        "', fnStart);
  if (fmtStart === -1) {
    throw new Error("tiles_availability_script format literal not found in import_host.rs");
  }
  const litStart = IMPORT_HOST_RS.indexOf('"', fmtStart) + 1;
  const litEnd = IMPORT_HOST_RS.indexOf('",\n', litStart);
  if (litEnd === -1) {
    throw new Error("tiles_availability_script format literal end not found");
  }
  return IMPORT_HOST_RS.slice(litStart, litEnd);
}

const TILES_AVAILABILITY_TEMPLATE = extractTilesAvailabilityTemplate();

function buildTilesAvailabilityScript(
  tilesNonce: string,
  origin: string,
  on: boolean,
  version: number,
): string {
  const args = [
    JSON.stringify(origin),
    JSON.stringify(`solstone-tiles-${tilesNonce}`),
    JSON.stringify(tilesNonce),
    on ? "true" : "false",
  ];
  let idx = 0;
  return TILES_AVAILABILITY_TEMPLATE.replace(/\{\{|\}\}|\{version\}|\{\}/g, (token) => {
    if (token === "{{") return "{";
    if (token === "}}") return "}";
    if (token === "{version}") return String(version);
    if (idx >= args.length) throw new Error("unexpected format placeholder in tiles_availability_script");
    return args[idx++];
  });
}

function encodeReplyHeader(payload: unknown): string {
  return encodeURIComponent(JSON.stringify(payload));
}

function decodeHostHeader(raw: string): { nonce: string; message: Record<string, unknown> } {
  return JSON.parse(decodeURIComponent(raw));
}

interface DeferredFetch {
  message: Record<string, unknown>;
  nonce: string;
  resolve: (reply: unknown) => void;
}

function createJournalDom(url = `${ORIGIN}/app/tiles/`) {
  const dom = new JSDOM("<!doctype html><html><body></body></html>", {
    url,
    runScripts: "dangerously",
  });
  const pending: DeferredFetch[] = [];
  const calls: Array<{ nonce: string; message: Record<string, unknown> }> = [];

  dom.window.fetch = ((input: unknown, init?: { headers?: Record<string, string> }) => {
    expect(input).toBe(HOST_PATH);
    const rawHeader = init?.headers?.[HOST_HEADER];
    expect(typeof rawHeader).toBe("string");
    const envelope = decodeHostHeader(rawHeader!);
    calls.push(envelope);
    return new Promise((resolveFetch) => {
      pending.push({
        nonce: envelope.nonce,
        message: envelope.message,
        resolve: (reply: unknown) => {
          resolveFetch({
            ok: true,
            headers: {
              get(name: string) {
                return name.toLowerCase() === REPLY_HEADER ? encodeReplyHeader(reply) : null;
              },
            },
          });
        },
      });
    });
  }) as unknown as typeof dom.window.fetch;

  if (!dom.window.crypto?.randomUUID) {
    Object.defineProperty(dom.window, "crypto", {
      value: { randomUUID: () => "12345678-aaaa-bbbb-cccc-123456789abc" },
    });
  }

  return { dom, pending, calls };
}

async function flushMicrotasks(): Promise<void> {
  await Promise.resolve();
  await Promise.resolve();
  await new Promise((r) => setTimeout(r, 0));
}

describe("journal window live tile availability adapter", () => {
  it("applies live push before a pending stale host.tiles reply and ignores stale reply", async () => {
    const { dom, pending, calls } = createJournalDom();
    dom.window.eval(buildAdapterInvocation());

    const host = (dom.window as unknown as {
      solstoneJournalHost: {
        types: readonly string[];
        send: (msg: Record<string, unknown>) => Promise<Record<string, unknown>>;
      };
    }).solstoneJournalHost;

    expect(host).toBeDefined();
    expect(host.types).not.toContain("tile.open");
    expect(pending).toHaveLength(1);
    expect(pending[0].message).toEqual({ type: "host.tiles" });
    expect(pending[0].nonce).toBe(MASTER_NONCE);

    // Live push (version 1, on: true) arrives while initial host.tiles is still pending.
    dom.window.eval(buildTilesAvailabilityScript(TILES_NONCE, ORIGIN, true, 1));
    expect(host.types).toContain("tile.open");

    // Stale initial host.tiles reply (version 0, on: false) resolves later and must NOT overwrite.
    pending[0].resolve({ on: false, version: 0 });
    await flushMicrotasks();
    expect(host.types).toContain("tile.open");

    // tile.open now forwards through the bridge using the master nonce.
    const openPromise = host.send({
      type: "tile.open",
      id: "open-1",
      tileId: "tl_0123456789abcdef01234567",
    });
    expect(pending).toHaveLength(2);
    expect(pending[1].message).toMatchObject({
      type: "tile.open",
      id: "open-1",
      tileId: "tl_0123456789abcdef01234567",
    });
    expect(pending[1].nonce).toBe(MASTER_NONCE);
    pending[1].resolve({ type: "tile.result", id: "open-1", status: "opened" });
    expect(await openPromise).toEqual({ type: "tile.result", id: "open-1", status: "opened" });
    expect(calls).toHaveLength(2);
  });

  it("ignores out-of-order push versions and blocks tile.open when turned off", async () => {
    const { dom, pending } = createJournalDom();
    dom.window.eval(buildAdapterInvocation());

    const host = (dom.window as unknown as {
      solstoneJournalHost: {
        types: readonly string[];
        send: (msg: Record<string, unknown>) => Promise<Record<string, unknown>>;
      };
    }).solstoneJournalHost;

    pending[0].resolve({ on: true, version: 1 });
    await flushMicrotasks();
    expect(host.types).toContain("tile.open");

    // Newer push (version 2, on: false) turns tiles off.
    dom.window.eval(buildTilesAvailabilityScript(TILES_NONCE, ORIGIN, false, 2));
    expect(host.types).not.toContain("tile.open");

    // Stale push (version 1, on: true) is ignored.
    dom.window.eval(buildTilesAvailabilityScript(TILES_NONCE, ORIGIN, true, 1));
    expect(host.types).not.toContain("tile.open");

    // Attempting tile.open while off returns unsupported locally without hitting fetch.
    const refused = await host.send({
      type: "tile.open",
      id: "open-off",
      tileId: "tl_0123456789abcdef01234567",
    });
    expect(refused).toEqual({ type: "unsupported", id: "open-off" });
    expect(pending).toHaveLength(1);

    // Newer push (version 3, on: true) restores tile.open.
    dom.window.eval(buildTilesAvailabilityScript(TILES_NONCE, ORIGIN, true, 3));
    expect(host.types).toContain("tile.open");
  });

  it("rejects wrong origin, framed documents, and wrong tilesNonce, and never leaks master nonce", async () => {
    // 1. Wrong tilesNonce on top-level paired origin is ignored.
    const { dom, pending } = createJournalDom();
    dom.window.eval(buildAdapterInvocation());
    const host = (dom.window as unknown as {
      solstoneJournalHost: { types: readonly string[] };
    }).solstoneJournalHost;
    pending[0].resolve({ on: false, version: 0 });
    await flushMicrotasks();

    // Hook dispatchEvent / CustomEvent before host push to verify master nonce never appears.
    const observedEvents: Array<{ type: string; detail: unknown }> = [];
    const origDispatch = dom.window.dispatchEvent.bind(dom.window);
    dom.window.dispatchEvent = ((event: Event) => {
      observedEvents.push({
        type: event.type,
        detail: (event as CustomEvent).detail,
      });
      return origDispatch(event);
    }) as typeof dom.window.dispatchEvent;

    // Forged event with wrong detail.nonce on the right channel name.
    dom.window.dispatchEvent(
      new dom.window.CustomEvent(`solstone-tiles-${TILES_NONCE}`, {
        detail: { nonce: "forged-nonce", on: true, version: 99 },
      }),
    );
    expect(host.types).not.toContain("tile.open");

    // Push targeted at a different origin is ignored.
    dom.window.eval(buildTilesAvailabilityScript(TILES_NONCE, "http://127.0.0.1:61999", true, 99));
    expect(host.types).not.toContain("tile.open");

    // Genuine push succeeds and never reveals the master bridge nonce anywhere.
    const pushScript = buildTilesAvailabilityScript(TILES_NONCE, ORIGIN, true, 5);
    expect(pushScript).not.toContain(MASTER_NONCE);
    dom.window.eval(pushScript);
    expect(host.types).toContain("tile.open");
    expect(JSON.stringify(observedEvents)).not.toContain(MASTER_NONCE);

    // 2. Wrong origin never installs the adapter at all.
    const wrongOrigin = createJournalDom("http://127.0.0.1:61999/app/tiles/");
    wrongOrigin.dom.window.eval(buildAdapterInvocation(ORIGIN));
    expect(
      (wrongOrigin.dom.window as unknown as { solstoneJournalHost?: unknown }).solstoneJournalHost,
    ).toBeUndefined();

    // 3. Same-origin framed window (window !== window.top AND location.origin === ORIGIN)
    //    never installs the adapter or dispatches a push event.
    let frameDispatched = false;
    const frameCtx: Record<string, unknown> = {
      top: { marker: "outer-top" },
      location: { origin: ORIGIN },
      CustomEvent: dom.window.CustomEvent,
      addEventListener: () => {},
      dispatchEvent: () => {
        frameDispatched = true;
        return true;
      },
      fetch: () => {
        throw new Error("framed window must never call fetch");
      },
    };
    frameCtx.window = frameCtx;
    vm.createContext(frameCtx);
    expect(frameCtx.window).not.toBe(frameCtx.top);
    expect((frameCtx.location as { origin: string }).origin).toBe(ORIGIN);
    vm.runInContext(buildAdapterInvocation(ORIGIN), frameCtx);
    expect(frameCtx.solstoneJournalHost).toBeUndefined();
    vm.runInContext(buildTilesAvailabilityScript(TILES_NONCE, ORIGIN, true, 1), frameCtx);
    expect(frameDispatched).toBe(false);
  });
});

describe("journal window messages", () => {
  it("sends the window's messages for this document only, under the bridge's own nonce", async () => {
    const { dom, pending, calls } = createJournalDom();
    dom.window.eval(buildAdapterInvocation());
    const host = dom.window.solstoneJournalHost;
    for (const [index, message] of [
      { type: WINDOW_CONTRACT.menu, version: 1, id: "menu", items: [{ id: "home", label: "home" }] },
      { type: WINDOW_CONTRACT.escape, version: 1, id: "escape" },
    ].entries()) {
      expect(host.types).toContain(message.type);
      void host.send(message);
      await flushMicrotasks();
      // The app names the document once. Every message then carries it.
      if (index === 0) {
        expect(pending.at(-1)!.message.type).toBe("host.dashboard.epoch");
        pending.at(-1)!.resolve({ epoch: 7 });
        await flushMicrotasks();
      }
      expect(pending.at(-1)!.message).toMatchObject({ ...message, epoch: 7 });
      expect(pending.at(-1)!.nonce).toBe(MASTER_NONCE);
    }
    expect(calls.filter(({ message }) => message.type === "host.dashboard.epoch")).toHaveLength(1);
  });

  it("tells the page about its room, and a page that never asks gets Escape seen for it", async () => {
    const press = (dom: JSDOM) =>
      dom.window.document.body.dispatchEvent(
        new dom.window.KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }),
      );
    const room = { version: 1, strip: 32, start: 0, end: 32 };
    const asked = createJournalDom();
    asked.dom.window.eval(buildAdapterInvocation());
    asked.dom.window.eval(`window.__solstoneWindow(${JSON.stringify(room)})`);
    expect(asked.dom.window.solstoneJournalHost[WINDOW_CONTRACT.property]).toEqual(room);
    const quiet = asked.pending.length;
    press(asked.dom);
    await flushMicrotasks();
    expect(asked.pending).toHaveLength(quiet);

    // Pages that don't know the window: one with no use for Escape, one that
    // closes something with it, and one where the owner is typing.
    const seen: Record<string, boolean> = {};
    for (const [name, use] of Object.entries({
      unused: "",
      used: "document.addEventListener('keydown',()=>document.body.classList.toggle('open'))",
      typing: "document.body.appendChild(document.createElement('input')).focus()",
    })) {
      const older = createJournalDom();
      older.dom.window.eval(buildAdapterInvocation());
      older.dom.window.eval(use);
      const before = older.pending.length;
      const target = older.dom.window.document.activeElement ?? older.dom.window.document.body;
      target.dispatchEvent(
        new older.dom.window.KeyboardEvent("keydown", { key: "Escape", bubbles: true }),
      );
      await flushMicrotasks();
      seen[name] = older.pending.length > before;
    }
    expect(seen).toEqual({ unused: true, used: false, typing: false });
  });
});

describe("journal continuity", () => {
  it("pauses a multi-item poll even across in-flight availability changes", async () => {
    const { dom, pending } = createJournalDom();
    dom.window.eval(buildAdapterInvocation());
    const host = dom.window.solstoneJournalHost;
    const picked = host.send({ type: IMPORT_CONTRACT.pick, id: "pick" });
    pending[1].resolve({ items: [{ item: "a" }, { item: "b" }] });
    await picked;
    await flushMicrotasks();
    expect(pending[2].message.item).toBe("a");
    const push = (sequence: number, visibility: string) =>
      dom.window.__solstoneContinuity({ ...host.continuity, sequence, visibility });
    push(1, "visible");
    await flushMicrotasks();
    expect(pending).toHaveLength(3);
    push(2, "hidden");
    pending[2].resolve({ state: "queued" });
    await flushMicrotasks();
    expect(pending).toHaveLength(3);
    push(3, "visible");
    await flushMicrotasks();
    expect(pending).toHaveLength(4);
    dom.window.close();
  });

  it("starts with a session and uses the document's lock epoch for a blocked action", async () => {
    const { dom, pending } = createJournalDom();
    dom.window.eval(buildAdapterInvocation());
    const host = dom.window.solstoneJournalHost;
    expect(host.types).toEqual(expect.arrayContaining(["continuity.ready", "continuity.settled", "continuity.wake"]));
    const { session } = host.continuity;
    expect(session).toBeTruthy();
    const wake = { type: "continuity.wake", session, sequence: 2, version: 1, reason: "blocked", id: "t:2" };
    const reply = host.send(wake);
    expect(pending[1].message.type).toBe("host.dashboard.epoch");
    pending[1].resolve({ epoch: 7 });
    await flushMicrotasks();
    expect(pending[2].message).toMatchObject({ ...wake, epoch: 7, documentId: session });
    const visible = { version: 1, session, sequence: 1, visibility: "visible", availability: "unknown" };
    const hidden = { ...visible, sequence: 2, visibility: "hidden" };
    const seen: unknown[] = [];
    dom.window.addEventListener("solstone-journal-continuity", (event) => seen.push((event as CustomEvent).detail));
    dom.window.__solstoneContinuity(hidden);
    pending[2].resolve(visible);
    expect(await reply).toEqual(visible);
    expect(host.continuity).toEqual(hidden);
    dom.window.__solstoneContinuity({ ...visible, sequence: 3, session: "other" });
    const retired = { ...hidden, sequence: 4, visibility: "retired" };
    dom.window.__solstoneContinuity(retired);
    dom.window.__solstoneContinuity({ ...visible, sequence: 5 });
    expect(seen).toEqual([hidden, retired]);
    dom.window.close();
  });
});
