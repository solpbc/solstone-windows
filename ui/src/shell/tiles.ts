// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

import { t, number } from "../i18n";
// Pinned tiles on home: what the tiles client reports, the cards it becomes,
// and this PC's own order of the home deck. No DOM and no commands.

export type TilesAvailability =
  | { state: "off" }
  | { state: "unreadable" }
  | { state: "on"; rev: string }
  | { state: "unknown" };

export type PinOrigin =
  | { kind: "agent"; label: string }
  | { kind: "owner_file" }
  | { kind: "atproto_record"; handle_hint?: string | null }
  | { kind: "other" };

export interface PinView {
  tileId: string;
  manifestCid: string;
  name: string;
  shortName: string | null;
  themeColor: string | null;
  backgroundColor: string | null;
  origin: PinOrigin;
  icon: { cid: string; contentType: string } | null;
}

export interface TilesView {
  binding: string;
  availability: TilesAvailability;
  dashboardLockRevision?: unknown;
  refused: boolean;
  pins: PinView[];
}

/** Whether home has tiles lit for this pairing. Dark, home stays exactly as before. */
export function tilesLit(view: TilesView | null, binding: string): boolean {
  if (!view || !binding || view.binding !== binding) return false;
  if (view.availability.state === "off") return false;
  if (view.availability.state === "unknown") return view.pins.length > 0;
  return true;
}

/** The pins home draws for this pairing. None while tiles are dark. */
export function shownPins(view: TilesView | null, binding: string): PinView[] {
  if (!tilesLit(view, binding)) return [];
  return view!.pins;
}

/** The journal isn't reachable: cards stay, quieter. */
export function pinsOffline(view: TilesView | null): boolean {
  return view?.availability.state === "unknown";
}

export const TILE_CARD_PREFIX = "tile:";

/** A pinned tile's deck id. Source ids keep their existing names. */
export function tileCardId(tileId: string): string {
  return `${TILE_CARD_PREFIX}${tileId}`;
}

export function isTileCardId(id: string): boolean {
  return id.startsWith(TILE_CARD_PREFIX);
}

/** The order key for a deck card: `tile:<id>` or `source:<id>`. */
export function cardKey(id: string): string {
  return isTileCardId(id) ? id : `source:${id}`;
}

/** Cards that always sit last, in this order, and never move. */
export const FIXED_LAST: readonly string[] = ["import", "addMore"];

export function isMovableCard(id: string): boolean {
  return !FIXED_LAST.includes(id);
}

/**
 * This PC's order applied to what's on the deck right now.
 *
 * `cards` is the default order: today's sources, then pins in the journal's
 * order, with `import` and `add more` anywhere (they go last). `saved` ranks
 * card keys. Ranked cards sort by it; an unranked source keeps its default
 * place after its nearest placed default-order neighbour; an unranked pin
 * goes after every other movable card. A saved key with no card is skipped.
 */
export function arrangeHome<T extends { id: string }>(cards: readonly T[], saved: readonly string[]): T[] {
  const movable = cards.filter((card) => isMovableCard(card.id));
  const fixed = FIXED_LAST.map((id) => cards.find((card) => card.id === id)).filter(
    (card): card is T => card !== undefined,
  );
  const byKey = new Map(movable.map((card) => [cardKey(card.id), card]));
  const result: T[] = [];
  const placed = new Set<string>();
  for (const key of saved) {
    const card = byKey.get(key);
    if (!card || placed.has(key)) continue;
    placed.add(key);
    result.push(card);
  }
  movable.forEach((card, index) => {
    const key = cardKey(card.id);
    if (placed.has(key) || isTileCardId(card.id)) return;
    let before = index - 1;
    while (before >= 0 && !placed.has(cardKey(movable[before].id))) before -= 1;
    const at = before < 0 ? 0 : result.indexOf(movable[before]) + 1;
    result.splice(at, 0, card);
    placed.add(key);
  });
  for (const card of movable) {
    const key = cardKey(card.id);
    if (placed.has(key)) continue;
    placed.add(key);
    result.push(card);
  }
  return [...result, ...fixed];
}

/** The order to save after an arrangement: every movable card's key, as shown. */
export function savedOrder(ids: readonly string[]): string[] {
  return ids.filter(isMovableCard).map(cardKey);
}

/** One step earlier (-1) or later (+1) among the movable cards. Null at an end. */
export function moveCard(ids: readonly string[], id: string, delta: -1 | 1): string[] | null {
  const movable = ids.filter(isMovableCard);
  const from = movable.indexOf(id);
  const to = from + delta;
  if (from < 0 || to < 0 || to >= movable.length) return null;
  const next = [...movable];
  next.splice(from, 1);
  next.splice(to, 0, id);
  return next;
}

/** Where a card may move in its menu. */
export function moveOptions(ids: readonly string[], id: string): { earlier: boolean; later: boolean } {
  const movable = ids.filter(isMovableCard);
  const at = movable.indexOf(id);
  return { earlier: at > 0, later: at >= 0 && at < movable.length - 1 };
}

/** `moved to 3 of 7`, counting movable cards only. */
export function movedAnnouncement(ids: readonly string[], id: string): string {
  const movable = ids.filter(isMovableCard);
  return t("windows.home.tile.a11y.moved", {
    position: number(movable.indexOf(id) + 1, { useGrouping: false }),
    count: number(movable.length, { useGrouping: false }),
  });
}

export function orderStorageKey(binding: string): string {
  return `solstone.home.order.${binding}`;
}

export function parseSavedOrder(raw: string | null): string[] {
  if (!raw) return [];
  try {
    const value: unknown = JSON.parse(raw);
    return Array.isArray(value) ? value.filter((key): key is string => typeof key === "string").slice(0, 256) : [];
  } catch {
    return [];
  }
}

export function pinTitle(pin: Pick<PinView, "name" | "shortName">): string {
  return pin.shortName?.trim() || pin.name;
}

/** The card's origin line, in full. Empty for an origin this app doesn't know. */
export function originLine(origin: PinOrigin): string {
  switch (origin.kind) {
    case "agent":
      return t("windows.home.tile.origin.agent", { agent: origin.label });
    case "owner_file":
      return t("windows.home.tile.origin.file");
    case "atproto_record":
      return origin.handle_hint
        ? t("windows.home.tile.origin.record", { handle: origin.handle_hint })
        : t("windows.home.tile.origin.record.nohandle");
    default:
      return "";
  }
}

export function pinSubline(pin: PinView, offline: boolean): string {
  return offline ? t("windows.home.tile.offline") : originLine(pin.origin);
}

/** Spoken as `title, tile, origin`. The full value: the drawn line may end in an ellipsis. */
export function pinLabel(pin: PinView, offline: boolean): string {
  return [pinTitle(pin), t("windows.home.tile.a11y.kind"), pinSubline(pin, offline)]
    .filter((part) => part !== "")
    .join(", ");
}

/** The activation hint, dropped while the journal can't be reached. */
export function pinHint(offline: boolean): string | null {
  return offline ? null : t("windows.home.tile.a11y.hint");
}

export function parseHexColor(value: string | null | undefined): [number, number, number] | null {
  const match = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(value?.trim() ?? "");
  if (!match) return null;
  const hex = match[1].length === 3 ? [...match[1]].map((c) => c + c).join("") : match[1];
  return [0, 2, 4].map((i) => parseInt(hex.slice(i, i + 2), 16)) as [number, number, number];
}

function luminance([r, g, b]: [number, number, number]): number {
  const lin = (c: number) => {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
}

export function contrastRatio(a: [number, number, number], b: [number, number, number]): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

export type LetterChip =
  | { kind: "colors"; letter: string; background: string; ink: string }
  | { kind: "neutral"; letter: string };

/**
 * The first letter of the title on the package's colours, ink in
 * `theme_color` on `background_color`. A pair under 4.5:1, or a missing or
 * malformed colour, falls back to the neutral chip.
 */
export function letterChip(pin: Pick<PinView, "name" | "shortName" | "themeColor" | "backgroundColor">): LetterChip {
  const letter = Array.from(pinTitle(pin).trim())[0] ?? "";
  const ink = parseHexColor(pin.themeColor);
  const background = parseHexColor(pin.backgroundColor);
  if (ink && background && contrastRatio(ink, background) >= 4.5) {
    return { kind: "colors", letter, background: pin.backgroundColor!.trim(), ink: pin.themeColor!.trim() };
  }
  return { kind: "neutral", letter };
}
