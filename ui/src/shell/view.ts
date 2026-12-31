import { t, stateWord, number } from "../i18n";
// The desktop shell's document. Decisions live in derive.ts. This only paints.

import { remoteHeading, deviceLine, type OtherDevice } from "./shared-sources";
import { catalogGlyph, glyph, glyphForTile, type GlyphName } from "./glyphs";
import { wireArrange, type ArrangeActions } from "./arrange";
import { isMovableCard, type LetterChip } from "./tiles";

const ARRANGE_KEYS = "Shift+F10 Alt+ArrowLeft Alt+ArrowRight";

/** A pinned tile's card. Title, origin and glyph only: never journal data. */
export interface PinCard {
  tileId: string;
  manifestCid: string;
  title: string;
  /** The origin line, or `opens when connected` while the journal is unreachable. */
  sub: string;
  /** The full spoken label: title, tile, origin. */
  label: string;
  /** The activation hint; null while the journal is unreachable. */
  hint: string | null;
  offline: boolean;
  chip: { kind: "icon"; url: string } | LetterChip;
}

export interface DeskTile {
  remote?: OtherDevice[];
  id: string;
  name: string;
  word: string;
  sub: string;
  ariaLabel?: string;
  switchOn: boolean | null;
  switchDisabled?: boolean;
  switchId: string | null;
  switchLabel: string;
  selected: boolean;
  pin?: PinCard;
}

export interface DeskQuietItem {
  id: string;
  name: string;
  word: string;
  meta: string;
  selected: boolean;
}

export interface DeskStatusRow {
  id: string;
  name: string;
  nothingYet: boolean;
  /** Empty when the counter read has no rows. That is not `nothing yet`. */
  total: string;
  relative: string;
  hasFacts: boolean;
}

export type DeskWidth = "full" | "narrower" | "phone";
export type DeskRow = "home" | "journal" | "glow" | "thisPc" | "updates" | "help";

export interface DeskPageVerdict {
  id: string;
  word: string;
  switchOn: boolean | null;
  switchDisabled?: boolean;
  switchId: string | null;
  switchLabel: string;
}

export interface DeskView {
  width: DeskWidth;
  row: DeskRow;
  shelfOpen: boolean;
  phoneShowsPane: boolean;
  greeting: string;
  glow?: { waiting: number; failure: string | null };
  pill: string;
  /** Foot of the deck. Hidden when false (e.g. unpaired Home). */
  showJournalFoot?: boolean;
  /** Foot of the deck. Unpaired is the placeholder pair. A pair uses its mark. */
  journalName: string;
  /** The pair's two chip colours, when its mark can be drawn. Null shows no chips. */
  journalChips: readonly { hex: string; rotated: boolean }[] | null;
  pausedLine: string | null;
  badges: readonly string[];
  tiles: readonly DeskTile[];
  quietTiles?: readonly DeskQuietItem[];
  quietOpen?: boolean;
  rows: readonly DeskStatusRow[];
  paneTitle: string;
  titleGlyph: GlyphName | null;
  paneIsStatus: boolean;
  /** Whether the right pane shows an explicit close button on wide/narrower layouts. */
  paneClosable?: boolean;
  /** Caught up: a green dot beside the word. No other pill is green. */
  connected: boolean;
  /** Pill marker kind ("connected" green dot, "syncing" pulsing orange, "waiting" calm ring, "review" orange bullseye, "neutral" ring). */
  pillKind?: "connected" | "syncing" | "waiting" | "review" | "neutral";
  leadHeadline: string;
  leadLines: readonly string[];
  /** Explicit flag that `leadHeadline` is a numeric backlog count (handles locale grouping/digits). */
  leadIsCount?: boolean;
  /** True while actively syncing or lingering, attaching the Status-pane pulsing state hook. */
  leadSyncingPulse?: boolean;
  /** Canonical deduped source rows currently holding sealed items waiting to sync (no per-row numbers). */
  waitingSources?: readonly { id: string; name: string }[];
  /** Unpaired storage, when a real size is known. Not a journal fact. */
  kept: { label: string; value: string } | null;
  facts: readonly { label: string; value: string }[];
  /** Unpaired status offers the existing connect action. */
  showConnect: boolean;
  /** Status offers one closed row. The strip itself is a deeper page. */
  showTechnical: boolean;
  /** Shelf pages replace the deck. Home keeps the deck beside the pane. */
  shelfPage: boolean;
  pageVerdict: DeskPageVerdict | null;
}

export interface DeskParts {
  /** The same case as the journal's pane, in one row above the tiles where there's no pane. */
  journalWaiting?: HTMLElement;
  deckJournalChoices?: HTMLElement;
  journalChoices?: HTMLElement;
  remoteCard?: HTMLElement | null;
  discoveryCard?: HTMLElement | null;
  notice: HTMLElement | null;
  unread: HTMLElement | null;
  saveRetry: HTMLElement | null;
  pauseFailure?: HTMLElement | null;
  paneExtra: HTMLElement | null;
  shelfBody: HTMLElement | null;
}

export interface DeskActions {
  onShelf: (row: DeskRow) => void;
  onShelfToggle: () => void;
  onBackHome: () => void;
  onPill: () => void;
  onResume: () => void;
  onClosePane: () => void;
  onTechnical: () => void;
  onTile: (id: string) => void;
  onSwitch: (id: string, on: boolean) => void;
  onStatus: (id: string) => void;
  onQuietToggle?: () => void;
  /** Card menus, Alt+arrow moves and drag on the home deck. */
  arrange?: ArrangeActions;
}

const SHELF: readonly { row: DeskRow; label: string; mark: GlyphName }[] = [
  { row: "home", label: t("windows.ui.home"), mark: "home" },
  { row: "journal", label: t("windows.desktop.shared.copy.setupjournalcardheading"), mark: "journal" },
  { row: "glow", label: t("windows.glow.settings.title"), mark: "glow" },
  { row: "thisPc", label: t("windows.ui.thispc"), mark: "device" },
  { row: "updates", label: t("windows.desktop.shared.settings.updates"), mark: "updates" },
  { row: "help", label: t("windows.desktop.shared.settings.help"), mark: "help" },
];

function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  className?: string,
  text?: string,
): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}

export function renderDesk(view: DeskView, parts: DeskParts, actions: DeskActions): HTMLElement {
  const shell = el("div", "desk-shell");
  shell.dataset.width = view.width;
  shell.dataset.row = view.row;
  if (view.glow) shell.dataset.glow = "available";
  shell.dataset.shelf = view.shelfOpen ? "open" : "closed";
  shell.dataset.page = view.phoneShowsPane ? "pane" : "deck";

  shell.append(renderShelf(view, actions));

  if (view.shelfPage && parts.shelfBody) {
    const page = el("main", "desk-deck");
    page.setAttribute("data-automation-id", "settings.deck");
    if (view.width !== "full") page.append(backHome(actions));
    page.append(parts.shelfBody);
    shell.append(page);
    return shell;
  }

  shell.append(renderDeck(view, parts, actions));
  shell.append(renderPane(view, parts, actions));
  return shell;
}

function setBadge(button: HTMLElement, visible: boolean): void {
  const dot = button.querySelector(".desk-badge");
  if (!visible) dot?.remove();
  else if (!dot) {
    const badge = el("span", "desk-badge");
    badge.setAttribute("aria-hidden", "true");
    button.append(badge);
  }
}

function setOpenerBadge(button: HTMLElement, visible: boolean): void {
  setBadge(button, visible);
  if (visible) button.setAttribute("aria-description", t("windows.desktop.shared.copy.settingstabattentiona11y"));
  else button.removeAttribute("aria-description");
}

export function patchDeskBadges(shell: HTMLElement, badges: DeskView["badges"]): void {
  for (const row of shell.querySelectorAll<HTMLElement>("[data-shelf-row]")) {
    setBadge(row, badges.includes(row.dataset.shelfRow!));
  }
  const opener = shell.querySelector<HTMLElement>(".desk-shelf-button");
  if (opener) setOpenerBadge(opener, shell.dataset.shelf === "closed" && badges.length > 0);
}

function renderShelf(view: DeskView, actions: DeskActions): HTMLElement {
  const rail = el("nav", "settings-rail");
  rail.id = "settings-nav";
  rail.setAttribute("aria-label", t("windows.desktop.shared.app.frontendorigin"));
  for (const item of SHELF) {
    if (item.row === "glow" && !view.glow) continue;
    const button = el("button", "settings-nav-item");
    button.type = "button";
    button.append(glyph(item.mark), el("span", "desk-shelf-name", item.label));
    if (item.row === view.row) button.setAttribute("aria-current", "page");
    button.dataset.shelfRow = item.row;
    setBadge(button, view.badges.includes(item.row));
    button.onclick = () => actions.onShelf(item.row);
    rail.append(button);
  }
  return rail;
}

function backHome(actions: DeskActions): HTMLButtonElement {
  const back = el("button", "desk-back", t("windows.ui.homex4e7a5cec"));
  back.type = "button";
  back.setAttribute("aria-label", t("windows.ui.home"));
  back.onclick = () => actions.onBackHome();
  return back;
}

function applyPillState(
  pill: HTMLButtonElement,
  view: Pick<DeskView, "pill" | "connected" | "pillKind">,
): void {
  if (pill.textContent !== view.pill) pill.textContent = view.pill;
  const kind = view.pillKind ?? (view.connected ? "connected" : "neutral");
  if (kind === "connected") {
    pill.dataset.connected = "true";
  } else {
    delete pill.dataset.connected;
  }
  if (kind === "syncing" || kind === "waiting" || kind === "review") {
    pill.dataset.pillKind = kind;
  } else {
    delete pill.dataset.pillKind;
  }
}

export function patchDeskPill(
  shell: HTMLElement,
  view: Pick<DeskView, "pill" | "connected" | "pillKind">,
): void {
  const pill = shell.querySelector<HTMLButtonElement>(".desk-pill");
  if (pill) applyPillState(pill, view);
}

function renderDeck(view: DeskView, parts: DeskParts, actions: DeskActions): HTMLElement {
  const deck = el("main", "desk-deck");
  deck.setAttribute("data-automation-id", "settings.deck");
  if (parts.unread) deck.append(parts.unread);

  const head = el("div", "desk-head");
  if (view.width !== "full") {
    const opener = el("button", "desk-shelf-button");
    opener.type = "button";
    opener.setAttribute("aria-label", t("windows.ui.opennavigation"));
    opener.append(glyph("side"));
    setOpenerBadge(opener, !view.shelfOpen && view.badges.length > 0);
    opener.onclick = () => actions.onShelfToggle();
    head.append(opener);
  }
  const greeting = el("h1", "desk-greeting", view.greeting);
  greeting.tabIndex = -1;
  head.append(greeting);
  const pill = el("button", "desk-pill", view.pill);
  pill.type = "button";
  applyPillState(pill, view);
  pill.onclick = () => actions.onPill();
  head.append(pill);
  deck.append(head);
  if (view.glow?.failure) {
    const failure = el("p", "glow-failure", view.glow.failure);
    failure.setAttribute("role", "status");
    deck.append(failure);
  }

  if (view.pausedLine) {
    deck.append(el("p", "desk-paused", view.pausedLine));
    const resume = el("button", "desk-resume", t("windows.desktop.shared.setup.wizardpausefailure2"));
    resume.type = "button";
    resume.onclick = () => actions.onResume();
    deck.append(resume);
  }

  if (parts.notice) deck.append(parts.notice);
  if (parts.pauseFailure) deck.append(parts.pauseFailure);
  if (parts.saveRetry) deck.append(parts.saveRetry);
  if (parts.discoveryCard) deck.append(parts.discoveryCard);

  if (parts.journalWaiting && view.width === "phone" && !view.phoneShowsPane) deck.append(parts.journalWaiting);

  const grid = el("div", "desk-grid");
  for (const tile of view.tiles) {
    grid.append(renderTile(tile, actions));
  }
  if (actions.arrange) {
    grid.dataset.arrange = "true";
    wireArrange(grid, actions.arrange);
  }
  deck.append(grid);
  const deckChoices = parts.deckJournalChoices ?? parts.journalChoices;
  if (deckChoices && view.width === "phone" && !view.phoneShowsPane) {
    deck.append(deckChoices);
  }
  if (view.quietTiles && view.quietTiles.length > 0) {
    deck.append(renderQuietFold(view.quietTiles, Boolean(view.quietOpen), actions));
  }
  if (view.showJournalFoot !== false) {
    deck.append(journalFoot(view, actions));
  }
  return deck;
}

function renderQuietFold(
  items: readonly DeskQuietItem[],
  open: boolean,
  actions: DeskActions,
): HTMLElement {
  const wrap = el("section", "desk-quiet");
  const pausedCount = items.filter((item) => item.word === "paused").length;
  const runningCount = items.length - pausedCount;
  const quietState =
    runningCount === 0 ? "paused" : pausedCount === 0 ? "running" : "mixed";
  const toggle = el("button", "desk-quiet-toggle");
  toggle.type = "button";
  toggle.dataset.quietState = quietState;
  toggle.dataset.quietCount = String(items.length);
  toggle.dataset.quietPaused = String(pausedCount);
  toggle.setAttribute("aria-expanded", open ? "true" : "false");
  toggle.setAttribute("aria-controls", "desk-quiet-list");
  const left = el("span", "desk-quiet-toggle-left");
  const dot = el("span", "desk-quiet-dot");
  dot.setAttribute("aria-hidden", "true");
  if (runningCount > 0) dot.dataset.active = "true";
  const labelText =
    quietState === "paused"
      ? t("windows.home.allpausedcount", {
          count: pausedCount,
          display: number(pausedCount, { useGrouping: false }),
        })
      : quietState === "running"
        ? t("windows.home.allrunningcount", {
            count: runningCount,
            display: number(runningCount, { useGrouping: false }),
          })
        : t("windows.home.runningpausedpair", {
            running: t("windows.home.runningcount", {
              count: runningCount,
              display: number(runningCount, { useGrouping: false }),
            }),
            paused: t("windows.home.pausedcount", {
              count: pausedCount,
              display: number(pausedCount, { useGrouping: false }),
            }),
          });
  const label = el("span", "desk-quiet-label", labelText);
  left.append(dot, label);
  const chev = catalogGlyph(open ? "chevron-down" : "chevron-right");
  chev.classList.add("desk-quiet-chevron");
  toggle.append(left, chev);
  toggle.onclick = () => actions.onQuietToggle?.();
  wrap.append(toggle);

  if (open) {
    const list = el("div", "desk-quiet-list");
    list.id = "desk-quiet-list";
    for (const item of items) {
      const row = el("button", "desk-quiet-row");
      row.type = "button";
      row.dataset.quietSource = item.id;
      if (item.selected) row.setAttribute("aria-current", "true");
      const rowLeft = el("span", "desk-quiet-row-left");
      rowLeft.append(glyph(glyphForTile(item.id)));
      const textWrap = el("span", "desk-quiet-row-text");
      textWrap.append(el("span", "desk-quiet-row-name", item.name));
      if (item.meta) {
        textWrap.append(el("span", "desk-quiet-row-meta", item.meta));
      }
      rowLeft.append(textWrap);
      const rowRight = el("span", "desk-quiet-row-right");
      const word = el("span", "desk-quiet-row-word", stateWord(item.word));
      word.dataset.word = item.word;
      const rowChev = el("span", "desk-chevron", "\u203A");
      rowChev.setAttribute("aria-hidden", "true");
      rowRight.append(word, rowChev);
      row.append(rowLeft, rowRight);
      row.onclick = () => actions.onTile(item.id);
      list.append(row);
    }
    wrap.append(list);
  }
  return wrap;
}

function journalFoot(view: DeskView, actions: DeskActions): HTMLButtonElement {
  const foot = el("button", "desk-journal");
  foot.type = "button";
  // Placeholders are the unpaired pill. A pair already has its name.
  if (view.journalName === t("windows.ui.yourjournal")) {
    const first = el("span", "desk-mark-slot");
    const second = el("span", "desk-mark-slot");
    first.setAttribute("aria-hidden", "true");
    second.setAttribute("aria-hidden", "true");
    foot.append(first, second);
  } else if (view.journalChips) {
    for (const chip of view.journalChips) {
      const mark = el("span", "desk-mark-chip");
      mark.setAttribute("aria-hidden", "true");
      if (chip.rotated) mark.dataset.rotated = "true";
      mark.style.borderColor = chip.hex;
      mark.style.background = `${chip.hex}1f`;
      foot.append(mark);
    }
  }
  foot.append(el("span", "desk-journal-name", view.journalName));
  foot.onclick = () => actions.onShelf("journal");
  return foot;
}

function pinChip(chip: PinCard["chip"]): HTMLElement {
  const node = el("span", "desk-pin-chip");
  node.setAttribute("aria-hidden", "true");
  node.dataset.chip = chip.kind;
  if (chip.kind === "icon") {
    const img = document.createElement("img");
    img.alt = "";
    img.decoding = "async";
    img.draggable = false;
    img.src = chip.url;
    node.append(img);
  } else {
    node.textContent = chip.letter;
    if (chip.kind === "colors") {
      node.style.background = chip.background;
      node.style.color = chip.ink;
    }
  }
  return node;
}

function chipKey(chip: PinCard["chip"]): string {
  return chip.kind === "icon"
    ? `icon:${chip.url}`
    : chip.kind === "colors"
      ? `colors:${chip.letter}:${chip.background}:${chip.ink}`
      : `neutral:${chip.letter}`;
}

function applyPinLabels(open: HTMLButtonElement, pin: PinCard): void {
  open.setAttribute("aria-label", pin.label);
  if (pin.hint) open.setAttribute("aria-description", pin.hint);
  else open.removeAttribute("aria-description");
}

function renderPinCard(tile: DeskTile, pin: PinCard, actions: DeskActions): HTMLElement {
  const card = el("div", "desk-tile desk-tile-pin");
  card.dataset.tile = tile.id;
  if (pin.offline) card.dataset.offline = "true";
  const open = el("button", "desk-tile-open");
  open.type = "button";
  open.setAttribute("aria-keyshortcuts", ARRANGE_KEYS);
  applyPinLabels(open, pin);
  const top = el("span", "desk-pin-top");
  const chip = pinChip(pin.chip);
  chip.dataset.key = chipKey(pin.chip);
  const arrow = glyph("opens");
  arrow.classList.add("desk-pin-arrow");
  top.append(chip, arrow);
  open.append(top, el("span", "desk-tile-name desk-pin-name", pin.title), el("span", "desk-pin-origin", pin.sub));
  open.onclick = () => actions.onTile(tile.id);
  card.append(open);
  return card;
}

function patchPinCard(card: HTMLElement, pin: PinCard): void {
  if (pin.offline) card.dataset.offline = "true";
  else delete card.dataset.offline;
  const open = card.querySelector<HTMLButtonElement>(".desk-tile-open");
  if (!open) return;
  applyPinLabels(open, pin);
  const name = open.querySelector<HTMLElement>(".desk-pin-name");
  if (name && name.textContent !== pin.title) name.textContent = pin.title;
  const origin = open.querySelector<HTMLElement>(".desk-pin-origin");
  if (origin && origin.textContent !== pin.sub) origin.textContent = pin.sub;
  const chip = open.querySelector<HTMLElement>(".desk-pin-chip");
  const key = chipKey(pin.chip);
  if (chip && chip.dataset.key !== key) {
    const next = pinChip(pin.chip);
    next.dataset.key = key;
    chip.replaceWith(next);
  }
}

function renderTile(tile: DeskTile, actions: DeskActions): HTMLElement {
  if (tile.pin) return renderPinCard(tile, tile.pin, actions);
  const card = el("div", "desk-tile");
  card.dataset.tile = tile.id;
  if (tile.selected) card.setAttribute("aria-current", "true");
  const open = el("button", "desk-tile-open");
  open.type = "button";
  if (tile.ariaLabel) open.setAttribute("aria-label", tile.ariaLabel);
  if (actions.arrange && isMovableCard(tile.id)) open.setAttribute("aria-keyshortcuts", ARRANGE_KEYS);
  open.append(glyph(glyphForTile(tile.id)));
  open.append(el("span", "desk-tile-name", tile.name));
  if (tile.remote?.length) {
    open.append(remoteHeading(tile.remote.length), deviceLine(tile.remote[0], true));
  } else if (tile.word) {
    const word = el("span", "desk-tile-word", stateWord(tile.word));
    word.dataset.word = tile.word;
    open.append(word);
  }
  if (!tile.remote?.length && tile.sub) open.append(el("span", "desk-tile-sub", tile.sub));
  open.onclick = () => actions.onTile(tile.id);
  card.append(open);
  if (tile.switchOn !== null) {
    card.append(
      switchControl(
        tile.id,
        tile.switchOn,
        tile.switchId,
        tile.switchLabel,
        "desk-switch desk-tile-switch",
        actions,
        Boolean(tile.switchDisabled),
      ),
    );
  }
  return card;
}

/** Patch an existing tile card in place so active focus on `.desk-tile-open` or its switch is preserved. */
export function patchDeskTile(
  shell: HTMLElement,
  tile: DeskTile,
  actions?: Pick<DeskActions, "onSwitch">,
): void {
  const card = shell.querySelector<HTMLElement>(`.desk-tile[data-tile="${tile.id}"]`);
  if (!card) return;
  if (tile.pin) {
    patchPinCard(card, tile.pin);
    return;
  }
  if (tile.selected) card.setAttribute("aria-current", "true");
  else card.removeAttribute("aria-current");
  const open = card.querySelector<HTMLButtonElement>(".desk-tile-open");
  if (open) {
    if (tile.ariaLabel) open.setAttribute("aria-label", tile.ariaLabel);
    else open.removeAttribute("aria-label");
    // Patch word and sub children without replacing the button node itself.
    const existingName = open.querySelector<HTMLElement>(".desk-tile-name");
    if (existingName && existingName.textContent !== tile.name) {
      existingName.textContent = tile.name;
    }
    const existingRemote = open.querySelector(".desk-remote-word");
    if (tile.remote?.length || existingRemote) {
      // Rebuild inner content of `open` only when remote card state is involved.
      const keepGlyph = open.querySelector(".desk-glyph") ?? glyph(glyphForTile(tile.id));
      const keepName = existingName ?? el("span", "desk-tile-name", tile.name);
      keepName.textContent = tile.name;
      open.replaceChildren(keepGlyph, keepName);
      if (tile.remote?.length) {
        open.append(remoteHeading(tile.remote.length), deviceLine(tile.remote[0], true));
      } else {
        if (tile.word) {
          const word = el("span", "desk-tile-word", stateWord(tile.word));
          word.dataset.word = tile.word;
          open.append(word);
        }
        if (tile.sub) open.append(el("span", "desk-tile-sub", tile.sub));
      }
    } else {
      let wordEl = open.querySelector<HTMLElement>(".desk-tile-word");
      let subEl = open.querySelector<HTMLElement>(".desk-tile-sub");
      if (tile.word) {
        if (!wordEl) {
          wordEl = el("span", "desk-tile-word");
          if (subEl) open.insertBefore(wordEl, subEl);
          else open.append(wordEl);
        }
        const label = stateWord(tile.word);
        if (wordEl.textContent !== label) wordEl.textContent = label;
        if (wordEl.dataset.word !== tile.word) wordEl.dataset.word = tile.word;
      } else if (wordEl) {
        wordEl.remove();
      }
      if (tile.sub) {
        if (!subEl) {
          subEl = el("span", "desk-tile-sub");
          open.append(subEl);
        }
        if (subEl.textContent !== tile.sub) subEl.textContent = tile.sub;
      } else if (subEl) {
        subEl.remove();
      }
    }
  }
  const existingSwitch = card.querySelector<HTMLElement>(".desk-tile-switch");
  if (tile.switchOn === null) {
    if (existingSwitch) existingSwitch.remove();
  } else if (existingSwitch) {
    const input = existingSwitch.querySelector<HTMLInputElement>("input");
    if (input) {
      input.checked = tile.switchOn;
      input.disabled = Boolean(tile.switchDisabled);
    }
  } else if (actions) {
    card.append(
      switchControl(
        tile.id,
        tile.switchOn,
        tile.switchId,
        tile.switchLabel,
        "desk-switch desk-tile-switch",
        actions,
        Boolean(tile.switchDisabled),
      ),
    );
  }
}

export function patchDeskJournalFoot(
  shell: HTMLElement,
  view: Pick<DeskView, "journalName" | "journalChips">,
): void {
  const foot = shell.querySelector<HTMLButtonElement>(".desk-journal");
  if (!foot) return;
  const name = foot.querySelector<HTMLElement>(".desk-journal-name");
  const currentChips = [...foot.querySelectorAll<HTMLElement>(".desk-mark-chip")].map((c) => c.style.borderColor);
  const nextChips = view.journalChips?.map((c) => c.hex) ?? [];
  const hasPlaceholder = foot.querySelector(".desk-mark-slot") !== null;
  const wantsPlaceholder = view.journalName === t("windows.ui.yourjournal");
  if (
    name &&
    name.textContent === view.journalName &&
    hasPlaceholder === wantsPlaceholder &&
    currentChips.length === nextChips.length
  ) {
    return;
  }
  foot.replaceChildren();
  if (wantsPlaceholder) {
    const first = el("span", "desk-mark-slot");
    const second = el("span", "desk-mark-slot");
    first.setAttribute("aria-hidden", "true");
    second.setAttribute("aria-hidden", "true");
    foot.append(first, second);
  } else if (view.journalChips) {
    for (const chip of view.journalChips) {
      const mark = el("span", "desk-mark-chip");
      mark.setAttribute("aria-hidden", "true");
      if (chip.rotated) mark.dataset.rotated = "true";
      mark.style.borderColor = chip.hex;
      mark.style.background = `${chip.hex}1f`;
      foot.append(mark);
    }
  }
  foot.append(el("span", "desk-journal-name", view.journalName));
}

function switchControl(
  id: string,
  switchOn: boolean,
  switchId: string | null,
  switchLabel: string,
  className: string,
  actions: Pick<DeskActions, "onSwitch">,
  disabled = false,
): HTMLLabelElement {
  const label = el("label", className);
  const input = document.createElement("input");
  input.type = "checkbox";
  input.checked = switchOn;
  input.disabled = disabled;
  if (switchId) input.setAttribute("data-automation-id", switchId);
  input.setAttribute("aria-label", switchLabel);
  input.onchange = () => {
    if (input.disabled) return;
    actions.onSwitch(id, input.checked);
  };
  label.append(input);
  return label;
}

function renderPane(view: DeskView, parts: DeskParts, actions: DeskActions): HTMLElement {
  const pane = el("aside", "desk-pane");
  const head = el("div", "desk-pane-head");
  if (view.width === "phone") head.append(backHome(actions));
  const titleRow = el("div", "desk-pane-title-row");
  if (view.titleGlyph) titleRow.append(glyph(view.titleGlyph));
  const title = el("h2", "desk-pane-title", view.paneTitle);
  title.tabIndex = -1;
  titleRow.append(title);
  const closable = view.paneClosable ?? !view.paneIsStatus;
  if (closable && view.width !== "phone") {
    const close = el("button", "desk-close", "×");
    close.type = "button";
    close.setAttribute("aria-label", t("windows.share.close"));
    close.onclick = () => actions.onClosePane();
    titleRow.append(close);
  }
  head.append(titleRow);
  pane.append(head);

  if (parts.remoteCard) pane.append(parts.remoteCard);
  if (view.pageVerdict) {
    const verdict = el("div", "desk-verdict");
    const word = el("span", "desk-tile-word", stateWord(view.pageVerdict.word));
    word.dataset.word = view.pageVerdict.word;
    verdict.append(word);
    if (view.pageVerdict.switchOn !== null) {
      verdict.append(
        switchControl(
          view.pageVerdict.id,
          view.pageVerdict.switchOn,
          view.pageVerdict.switchId,
          view.pageVerdict.switchLabel,
          "desk-switch",
          actions,
          Boolean(view.pageVerdict.switchDisabled),
        ),
      );
    }
    pane.append(verdict);
  }

  if (view.paneIsStatus) {
    if (view.leadHeadline || view.leadLines.length > 0) {
      const lead = el("div", "desk-lead");
      if (view.leadSyncingPulse) {
        lead.dataset.syncing = "true";
      }
      if (view.leadHeadline) {
        const headline = el("p", "desk-lead-headline", view.leadHeadline);
        if (view.leadIsCount) headline.dataset.count = "true";
        lead.append(headline);
      }
      for (const line of view.leadLines) lead.append(el("p", "desk-lead-line", line));
      pane.append(lead);
    }
    if (parts.journalChoices) {
      if (view.width !== "phone" || view.phoneShowsPane) pane.append(parts.journalChoices);
    } else if (view.showConnect) {
      const connect = el("button", "desk-connect", t("windows.ui.connectajournal"));
      connect.type = "button";
      connect.onclick = () => actions.onShelf("journal");
      pane.append(connect);
    }
    if (view.waitingSources && view.waitingSources.length > 0) {
      const waitingWrap = renderWaitingSources(view.waitingSources, actions.onStatus);
      waitingWrap.prepend(el("h3", "desk-section", t("windows.ui.whatiswaiting")));
      pane.append(waitingWrap);
    }
    if (view.rows.length > 0) {
      const list = el("div", "desk-status-list");
      const labels = el("div", "desk-status-labels");
      labels.append(
        el("span", "desk-status-glyph"),
        el("span", "", t("windows.desktop.shared.app.sourcestitle")),
        el("span", "", t("windows.ui.sofar")),
        el("span", "", t("windows.ui.lasttakenin")),
      );
      list.append(labels);
      for (const row of view.rows) {
        list.append(renderStatusRow(row, actions));
      }
      pane.append(list);
    }
    if (view.kept !== null || view.facts.length > 0) {
      const journal = el("div", "desk-journal-facts");
      journal.append(el("h3", "desk-section", t("windows.desktop.shared.copy.setupjournalcardheading")));
      if (view.kept) journal.append(factRow(view.kept.label, view.kept.value));
      for (const fact of view.facts) journal.append(factRow(fact.label, fact.value));
      pane.append(journal);
    }
    if (view.showTechnical) {
      const technical = el("button", "desk-technical");
      technical.type = "button";
      technical.append(el("span", "", t("windows.desktop.shared.copy.technicaldetails")), el("span", "desk-chevron", "\u203A"));
      technical.onclick = () => actions.onTechnical();
      pane.append(technical);
    }
  }
  if (parts.paneExtra) pane.append(parts.paneExtra);
  return pane;
}

export function renderWaitingSources(
  sources: readonly { id: string; name: string }[],
  open: (id: string) => void,
): HTMLElement {
  const wrap = el("div", "desk-waiting-sources");
  for (const source of sources) {
    const row = el("button", "desk-waiting-row");
    row.type = "button";
    row.dataset.waitingSource = source.id;
    row.append(
      glyph(glyphForTile(source.id)),
      el("span", "desk-waiting-name", source.name),
      el("span", "desk-chevron", "\u203A"),
    );
    row.onclick = () => open(source.id);
    wrap.append(row);
  }
  return wrap;
}

function factRow(label: string, value: string): HTMLElement {
  const row = el("div", "desk-fact");
  // A long value drops under its label, so the pane keeps its width.
  if (value.length > 22) row.dataset.stacked = "true";
  row.append(el("span", "desk-fact-label", label), el("span", "desk-fact-value", value));
  return row;
}

function renderStatusRow(row: DeskStatusRow, actions: DeskActions): HTMLElement {
  const button = el("button", "desk-status-row");
  button.type = "button";
  if (!row.hasFacts || row.nothingYet) button.classList.add("is-empty");
  button.append(glyph(glyphForTile(row.id)));
  button.append(el("span", "desk-status-name", row.name));
  if (!row.hasFacts) {
    // A missing read is not a fact. The row still opens the page.
  } else if (row.nothingYet) {
    button.append(
      el("span", "desk-status-empty", t("windows.ui.nothingyet")),
      el("span", "desk-status-relative", ""),
    );
  } else {
    button.append(el("span", "desk-status-total", row.total));
    button.append(el("span", "desk-status-relative", row.relative));
  }
  button.onclick = () => actions.onStatus(row.id);
  return button;
}
