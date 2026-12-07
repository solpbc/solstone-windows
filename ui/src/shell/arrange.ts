// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

// Arranging the home deck: each card's menu (right click, Shift+F10 or the
// menu key), Alt+arrow moves, and pointer drag. The deck is patched in place;
// nothing here rebuilds it mid-drag. Decisions about order live in tiles.ts.

import { isMovableCard } from "./tiles";

export interface ArrangeMenuItem {
  label: string;
  disabled: boolean;
  run: () => void;
}

export interface ArrangeActions {
  menu: (id: string) => ArrangeMenuItem[];
  move: (id: string, delta: -1 | 1) => void;
  /** The deck's card ids in their new DOM order, after a drop. */
  drop: (ids: string[], movedId: string) => void;
  /** True while a menu is open or a card is being dragged. */
  busy: (on: boolean) => void;
}

const DRAG_THRESHOLD = 6;

function movableCard(target: EventTarget | null): HTMLElement | null {
  if (!(target instanceof Element)) return null;
  if (target.closest(".desk-tile-switch")) return null;
  const card = target.closest<HTMLElement>(".desk-tile[data-tile]");
  if (!card || !isMovableCard(card.dataset.tile ?? "")) return null;
  return card;
}

function deckIds(grid: HTMLElement): string[] {
  return [...grid.children]
    .map((child) => (child as HTMLElement).dataset?.tile ?? "")
    .filter((id) => id !== "");
}

let openMenu: { el: HTMLElement; card: HTMLElement; actions: ArrangeActions; outside: (e: Event) => void } | null =
  null;

export function closeCardMenu(restoreFocus = true): void {
  if (!openMenu) return;
  const { el, card, actions, outside } = openMenu;
  openMenu = null;
  document.removeEventListener("pointerdown", outside, true);
  el.remove();
  actions.busy(false);
  if (restoreFocus) card.querySelector<HTMLElement>(".desk-tile-open")?.focus();
}

export function cardMenuOpen(): boolean {
  return openMenu !== null;
}

function showMenu(card: HTMLElement, actions: ArrangeActions, at: { x: number; y: number } | null): void {
  closeCardMenu(false);
  const id = card.dataset.tile ?? "";
  const items = actions.menu(id);
  if (items.length === 0) return;
  const menu = document.createElement("div");
  menu.className = "desk-card-menu";
  menu.setAttribute("role", "menu");
  const name = card.querySelector(".desk-tile-name")?.textContent;
  if (name) menu.setAttribute("aria-label", name);
  const buttons: HTMLButtonElement[] = [];
  for (const item of items) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "desk-card-menu-item";
    button.setAttribute("role", "menuitem");
    button.tabIndex = -1;
    button.textContent = item.label;
    if (item.disabled) button.setAttribute("aria-disabled", "true");
    button.onclick = () => {
      if (item.disabled) return;
      closeCardMenu(true);
      item.run();
    };
    buttons.push(button);
    menu.append(button);
  }
  const enabled = () => buttons.filter((b) => b.getAttribute("aria-disabled") !== "true");
  menu.addEventListener("keydown", (event) => {
    const list = enabled();
    const at = list.indexOf(document.activeElement as HTMLButtonElement);
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      if (list.length === 0) return;
      const step = event.key === "ArrowDown" ? 1 : -1;
      list[(at + step + list.length) % list.length].focus();
    } else if (event.key === "Home" || event.key === "End") {
      event.preventDefault();
      (event.key === "Home" ? list[0] : list[list.length - 1])?.focus();
    } else if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      closeCardMenu(true);
    } else if (event.key === "Tab") {
      closeCardMenu(false);
    }
  });
  const host = card.closest<HTMLElement>(".desk-shell") ?? document.body;
  host.append(menu);
  const rect = card.getBoundingClientRect();
  const x = at?.x ?? rect.left + 12;
  const y = at?.y ?? rect.bottom - 8;
  const box = menu.getBoundingClientRect();
  const maxX = Math.max(8, window.innerWidth - box.width - 8);
  const maxY = Math.max(8, window.innerHeight - box.height - 8);
  menu.style.left = `${Math.min(Math.max(8, x), maxX)}px`;
  menu.style.top = `${Math.min(Math.max(8, y), maxY)}px`;
  const outside = (event: Event) => {
    if (!menu.contains(event.target as Node)) closeCardMenu(false);
  };
  document.addEventListener("pointerdown", outside, true);
  openMenu = { el: menu, card, actions, outside };
  actions.busy(true);
  (enabled()[0] ?? buttons[0]).focus();
}

/** Wire one deck grid. Delegated, so cards can be patched or reordered freely. */
export function wireArrange(grid: HTMLElement, actions: ArrangeActions): void {
  grid.addEventListener("contextmenu", (event) => {
    const card = movableCard(event.target);
    if (!card) return;
    event.preventDefault();
    showMenu(card, actions, { x: event.clientX, y: event.clientY });
  });
  grid.addEventListener("keydown", (event) => {
    const card = movableCard(event.target);
    if (!card || !(event.target as Element).closest(".desk-tile-open")) return;
    if ((event.shiftKey && event.key === "F10") || event.key === "ContextMenu") {
      event.preventDefault();
      showMenu(card, actions, null);
      return;
    }
    if (!event.altKey || event.ctrlKey || event.metaKey) return;
    const delta = event.key === "ArrowLeft" || event.key === "ArrowUp" ? -1 : event.key === "ArrowRight" || event.key === "ArrowDown" ? 1 : 0;
    if (delta === 0) return;
    event.preventDefault();
    actions.move(card.dataset.tile ?? "", delta);
  });
  let suppressClick = false;
  grid.addEventListener(
    "click",
    (event) => {
      if (!suppressClick) return;
      suppressClick = false;
      event.preventDefault();
      event.stopPropagation();
    },
    true,
  );
  grid.addEventListener("pointerdown", (down) => {
    if (down.button !== 0) return;
    const card = movableCard(down.target);
    if (!card) return;
    const startX = down.clientX;
    const startY = down.clientY;
    const origin = card.getBoundingClientRect();
    const home = card.nextSibling;
    let slot: HTMLElement | null = null;

    const placeSlot = (x: number, y: number) => {
      if (!slot) return;
      const others = [...grid.children].filter(
        (child): child is HTMLElement => child !== card && child !== slot && child instanceof HTMLElement,
      );
      const firstFixed = others.find((child) => !isMovableCard(child.dataset.tile ?? ""));
      let target: HTMLElement | null = null;
      let best = Infinity;
      for (const child of others) {
        if (!isMovableCard(child.dataset.tile ?? "")) continue;
        const r = child.getBoundingClientRect();
        const d = Math.hypot(x - (r.left + r.width / 2), y - (r.top + r.height / 2));
        if (d < best) {
          best = d;
          target = child;
        }
      }
      if (!target) return;
      const r = target.getBoundingClientRect();
      const after = y > r.bottom || (y >= r.top && x > r.left + r.width / 2);
      let ref: Element | null = after ? target.nextElementSibling : target;
      while (ref === card || ref === slot) ref = ref.nextElementSibling;
      // Never past `import` and `add more`.
      if (!ref || !isMovableCard((ref as HTMLElement).dataset?.tile ?? "")) ref = firstFixed ?? null;
      if (slot.nextElementSibling === ref || (ref === null && grid.lastElementChild === slot)) return;
      grid.insertBefore(slot, ref);
    };

    const finish = (commit: boolean) => {
      document.removeEventListener("pointermove", onMove);
      document.removeEventListener("pointerup", onUp);
      document.removeEventListener("pointercancel", onCancel);
      document.removeEventListener("keydown", onKey, true);
      if (card.hasPointerCapture?.(down.pointerId)) card.releasePointerCapture(down.pointerId);
      if (!slot) return;
      if (commit) grid.insertBefore(card, slot);
      else grid.insertBefore(card, home);
      slot.remove();
      slot = null;
      card.classList.remove("desk-tile-lifted");
      card.style.removeProperty("position");
      card.style.removeProperty("left");
      card.style.removeProperty("top");
      card.style.removeProperty("width");
      card.style.removeProperty("height");
      suppressClick = true;
      window.setTimeout(() => {
        suppressClick = false;
      }, 0);
      actions.busy(false);
      if (commit) {
        const ids = deckIds(grid);
        actions.drop(ids, card.dataset.tile ?? "");
      }
      card.querySelector<HTMLElement>(".desk-tile-open")?.focus();
    };
    const onMove = (move: PointerEvent) => {
      if (move.pointerId !== down.pointerId) return;
      const dx = move.clientX - startX;
      const dy = move.clientY - startY;
      if (!slot) {
        if (Math.hypot(dx, dy) < DRAG_THRESHOLD) return;
        closeCardMenu(false);
        actions.busy(true);
        slot = document.createElement("div");
        slot.className = "desk-tile-slot";
        slot.setAttribute("aria-hidden", "true");
        slot.style.height = `${origin.height}px`;
        grid.insertBefore(slot, card);
        card.classList.add("desk-tile-lifted");
        card.style.position = "fixed";
        card.style.width = `${origin.width}px`;
        card.style.height = `${origin.height}px`;
        // Captured only once it's a drag, so a plain click still reaches the card's button.
        card.setPointerCapture?.(down.pointerId);
      }
      card.style.left = `${origin.left + dx}px`;
      card.style.top = `${origin.top + dy}px`;
      placeSlot(move.clientX, move.clientY);
    };
    const onUp = (up: PointerEvent) => {
      if (up.pointerId === down.pointerId) finish(true);
    };
    const onCancel = (cancel: PointerEvent) => {
      if (cancel.pointerId === down.pointerId) finish(false);
    };
    const onKey = (key: KeyboardEvent) => {
      if (key.key !== "Escape" || !slot) return;
      key.preventDefault();
      key.stopPropagation();
      finish(false);
    };
    document.addEventListener("pointermove", onMove);
    document.addEventListener("pointerup", onUp);
    document.addEventListener("pointercancel", onCancel);
    document.addEventListener("keydown", onKey, true);
  });
}
