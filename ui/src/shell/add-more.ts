// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Pure derivations and in-place DOM patching for the universal `+ add more` pane.

import { stateWord, t } from "../i18n";
import {
  isBackgroundSourceActive,
  isInteractiveSourceActive,
  type SourceId,
  type StagedReviewSummary,
} from "./derive";
import { catalogGlyph, glyph, glyphForTile } from "./glyphs";
import { deviceLine, remoteHeading, type OtherDevice } from "./shared-sources";

export interface CatalogSyncItem {
  slug: string;
  name: string;
  description: string;
  icon: string;
  status: string;
  status_label: string;
  href: string;
  synonyms: string[];
}

export interface CatalogCategoryItem {
  slug: string;
  label: string;
}

export interface CatalogImporterItem {
  slug: string;
  name: string;
  description: string;
  icon: string;
  scope_label: string;
  categories: string[];
  synonyms: string[];
  family: string[];
  popular: boolean;
  heavy_desktop: boolean;
  has_guide: boolean;
  accept?: string | null;
  href: string;
}

export interface CatalogDeviceItem {
  client_id: string;
  label: string;
  platform: string;
  kind: string;
  last_seen_at?: string | null;
  active_sources: string[];
}

export interface CatalogDeviceSourceItem {
  slug: string;
  name: string;
  description: string;
  icon: string;
  platforms: string[];
  scope_label: string;
  synonyms: string[];
  active_on: string[];
}

export interface SourcesCatalogData {
  version: number;
  waiting: {
    repairs_count: number;
    staged_reviews: StagedReviewSummary[];
    active_uploads_count: number;
  };
  syncs: CatalogSyncItem[];
  categories: CatalogCategoryItem[];
  importers: CatalogImporterItem[];
  devices: CatalogDeviceItem[];
  devices_unavailable: boolean;
  device_sources: CatalogDeviceSourceItem[];
}

export type SourcesCatalogOutcome =
  | { status: "ok"; binding: string; self_cid: string | null; catalog: SourcesCatalogData }
  | { status: "unpaired" }
  | { status: "refused"; binding: string; self_cid: string | null }
  | { status: "unsupported"; binding: string; self_cid: string | null }
  | { status: "offline"; binding: string; self_cid: string | null };

export type AddMoreCatalogStatus =
  | "loading"
  | "ok"
  | "unpaired"
  | "refused"
  | "unsupported"
  | "offline";

export interface LocalSourceCandidate {
  id: SourceId;
  name: string;
  word: string;
  sub: string;
  switchOn: boolean | null;
  switchId: string | null;
  switchDisabled?: boolean;
  onHome?: boolean;
  remote?: OtherDevice[];
}

export interface AddMoreLocalRow {
  id: SourceId;
  name: string;
  description: string;
  word: string;
  active: boolean;
  switchOn: boolean | null;
  switchId: string | null;
  switchDisabled?: boolean;
  onHome: boolean;
  remote?: OtherDevice[];
}

export interface AddMoreImporterRow {
  slug: string;
  name: string;
  description: string;
  icon: string;
  scopeLabel: string;
  hasGuide: boolean;
  matchedFamily: string | null;
  href: string;
}

export interface AddMoreOtherDeviceRow {
  slug: string;
  name: string;
  description: string;
  icon: string;
  scopeLabel: string;
  otherDeviceNames: string[];
}

export interface AddMoreModel {
  query: string;
  catalogStatus: AddMoreCatalogStatus;
  localOff: AddMoreLocalRow[];
  localActive: AddMoreLocalRow[];
  syncs: CatalogSyncItem[];
  showChooseFiles: boolean;
  importers: AddMoreImporterRow[];
  showBrowseAll: boolean;
  browseAllHref: string;
  otherDevices: AddMoreOtherDeviceRow[];
  devicesUnavailable: boolean;
  hasAnyMatch: boolean;
}

const LOCAL_SYNONYMS: Record<SourceId, readonly string[]> = {
  audio: ["microphone", "mic", "voice", "sound", "computer sound", "recordings", "ambient"],
  screen: ["display", "apps", "windows", "activity", "screen"],
  browsers: ["chrome", "edge", "firefox", "brave", "web", "pages", "extension", "browser"],
  obsidian: ["vault", "markdown", "notes", "md", "wiki", "obsidian"],
  screenshots: ["screen grabs", "images", "pictures", "screenshots"],
  folders: ["files", "directory", "local folders", "documents", "onedrive", "folders"],
  claude_code: ["claude", "claude code", "coding", "agent", "sessions", "anthropic", "prompts"],
  codex: ["codex", "openai", "coding", "agent", "sessions", "prompts"],
};

const LOCAL_PLATFORM_SLUGS = new Set<string>([
  "audio",
  "screen",
  "browsers",
  "obsidian",
  "screenshots",
  "folders",
  "claude_code",
  "codex",
]);

const CHOOSE_FILES_KEYWORDS: readonly string[] = [
  "file",
  "files",
  "pdf",
  "pdfs",
  "audio",
  "image",
  "images",
  "photo",
  "photos",
  "zip",
  "export",
  "exports",
  "import",
  "drop",
  "upload",
  "csv",
  "json",
];

function localDescriptionKey(id: SourceId): string {
  switch (id) {
    case "audio":
      return "windows.addmore.localaudiodesc";
    case "screen":
      return "windows.addmore.localscreendesc";
    case "browsers":
      return "windows.addmore.localbrowsersdesc";
    case "obsidian":
      return "windows.addmore.localobsidiandesc";
    case "screenshots":
      return "windows.addmore.localscreenshotsdesc";
    case "folders":
      return "windows.addmore.localfoldersdesc";
    case "claude_code":
      return "windows.addmore.localclaudecodedesc";
    case "codex":
      return "windows.addmore.localcodexdesc";
  }
}

/** Case-insensitive multi-token substring match across item fields, synonyms, and families. */
export function matchesCatalogQuery(
  query: string,
  fields: readonly (string | null | undefined)[],
): boolean {
  const trimmed = query.trim().toLowerCase();
  if (!trimmed) return true;
  const tokens = trimmed.split(/\s+/).filter(Boolean);
  if (tokens.length === 0) return true;
  const haystack = fields
    .filter((v): v is string => typeof v === "string" && v.length > 0)
    .join(" ")
    .toLowerCase();
  return tokens.every((tok) => haystack.includes(tok));
}

function findMatchedFamilyMember(query: string, family: readonly string[]): string | null {
  const trimmed = query.trim().toLowerCase();
  if (!trimmed || family.length === 0) return null;
  const tokens = trimmed.split(/\s+/).filter(Boolean);
  for (const member of family) {
    const lower = member.toLowerCase();
    if (tokens.some((tok) => lower.includes(tok))) {
      return member;
    }
  }
  return null;
}

function isLocalSourceActive(candidate: LocalSourceCandidate): boolean {
  if (candidate.id === "audio" || candidate.id === "screen") {
    return isInteractiveSourceActive(candidate);
  }
  return isBackgroundSourceActive(candidate);
}

export interface DeriveAddMoreInput {
  query: string;
  localSources: readonly LocalSourceCandidate[];
  catalogStatus: AddMoreCatalogStatus;
  catalog: SourcesCatalogData | null;
  selfCid: string | null;
  paired: boolean;
}

/**
 * Pure derivation for all 4 sections of the Universal `+ add more` pane.
 * - Section 1: local Windows sources (off/unconfigured first, active second).
 * - Section 2: journal syncs from `catalog.syncs[]`.
 * - Section 3: native file picker + popular/matching `catalog.importers[]` + browse all.
 * - Section 4: non-Windows `catalog.device_sources[]` with `selfCid` excluded (fail-closed when null).
 */
export function deriveAddMoreModel(input: DeriveAddMoreInput): AddMoreModel {
  const q = input.query.trim();
  const catalog = input.catalogStatus === "ok" ? input.catalog : null;

  // Section 1: local sources on this PC (off/unconfigured first for 0-hop actionability).
  const localOff: AddMoreLocalRow[] = [];
  const localActive: AddMoreLocalRow[] = [];
  for (const src of input.localSources) {
    const desc = t(localDescriptionKey(src.id));
    const remoteLabels = (src.remote ?? []).map((d) => d.name);
    const matched = matchesCatalogQuery(q, [
      src.name,
      desc,
      src.sub,
      ...LOCAL_SYNONYMS[src.id],
      ...remoteLabels,
    ]);
    if (!matched) continue;
    const active = isLocalSourceActive(src);
    const row: AddMoreLocalRow = {
      id: src.id,
      name: src.name,
      description: active && src.sub ? src.sub : desc,
      word: src.word,
      active,
      switchDisabled: src.switchDisabled,
      switchOn: src.switchOn,
      switchId: src.switchId,
      onHome: Boolean(src.onHome),
      remote: src.remote,
    };
    if (active) localActive.push(row);
    else localOff.push(row);
  }

  // Section 2: journal syncs.
  const syncs = (catalog?.syncs ?? []).filter((sync) =>
    matchesCatalogQuery(q, [
      sync.name,
      sync.description,
      sync.status_label,
      sync.slug,
      ...sync.synonyms,
    ]),
  );

  // Section 3: native choose files + popular/matching importers + browse all.
  const showChooseFiles =
    !q ||
    matchesCatalogQuery(q, [
      t("windows.addmore.choosefiles"),
      t("windows.addmore.choosefilesdesc"),
      ...CHOOSE_FILES_KEYWORDS,
    ]);

  const rawImporters = catalog?.importers ?? [];
  const filteredImporters = q
    ? rawImporters.filter((imp) =>
        matchesCatalogQuery(q, [
          imp.name,
          imp.description,
          imp.scope_label,
          imp.slug,
          ...imp.categories,
          ...imp.synonyms,
          ...imp.family,
        ]),
      )
    : rawImporters.filter((imp) => imp.popular).slice(0, 6);

  const importers: AddMoreImporterRow[] = filteredImporters.map((imp) => ({
    slug: imp.slug,
    name: imp.name,
    description: imp.description,
    icon: imp.icon,
    scopeLabel: imp.scope_label,
    hasGuide: Boolean(imp.has_guide),
    matchedFamily: q ? findMatchedFamilyMember(q, imp.family) : null,
    href: imp.href,
  }));

  const showBrowseAll =
    input.paired &&
    input.catalogStatus !== "unpaired" &&
    input.catalogStatus !== "refused";
  const browseAllHref =
    input.catalogStatus === "unsupported" ? "/app/import/" : "/app/sources/#add";

  // Section 4: available on your other devices (strictly excluding this PC's `selfCid`).
  // Fail closed when `selfCid == null`: omit "used on <devices>" attribution so this PC
  // is never accidentally listed as another device.
  const nonSelfDeviceLabels = new Map<string, string>();
  if (catalog && input.selfCid) {
    for (const dev of catalog.devices) {
      if (!dev.client_id || dev.client_id === input.selfCid) continue;
      const label = dev.label.trim();
      if (label) nonSelfDeviceLabels.set(dev.client_id, label);
    }
  }

  const otherDevices: AddMoreOtherDeviceRow[] = [];
  for (const ds of catalog?.device_sources ?? []) {
    if (ds.platforms.includes("windows") || LOCAL_PLATFORM_SLUGS.has(ds.slug)) continue;
    const otherNames: string[] = [];
    if (input.selfCid) {
      const seenNames = new Set<string>();
      for (const cid of ds.active_on) {
        if (cid === input.selfCid) continue;
        const label = nonSelfDeviceLabels.get(cid);
        if (label && !seenNames.has(label)) {
          seenNames.add(label);
          otherNames.push(label);
        }
      }
    }
    const matched = matchesCatalogQuery(q, [
      ds.name,
      ds.description,
      ds.scope_label,
      ds.slug,
      ...ds.synonyms,
      ...otherNames,
    ]);
    if (!matched) continue;
    otherDevices.push({
      slug: ds.slug,
      name: ds.name,
      description: ds.description,
      icon: ds.icon,
      scopeLabel: ds.scope_label,
      otherDeviceNames: otherNames,
    });
  }

  const hasAnyMatch =
    localOff.length > 0 ||
    localActive.length > 0 ||
    syncs.length > 0 ||
    showChooseFiles ||
    importers.length > 0 ||
    otherDevices.length > 0;

  return {
    query: input.query,
    catalogStatus: input.catalogStatus,
    localOff,
    localActive,
    syncs,
    showChooseFiles,
    importers,
    showBrowseAll,
    browseAllHref,
    otherDevices,
    devicesUnavailable: Boolean(catalog?.devices_unavailable),
    hasAnyMatch,
  };
}

export interface AddMoreActions {
  onQueryChange: (next: string) => void;
  onOpenLocal: (id: SourceId) => void;
  journalChoices?: () => HTMLElement;
  onToggleLocal: (id: SourceId, on: boolean) => void;
  onChooseFiles: () => void;
  onOpenJournalPath: (path: string) => void;
  onRetryCatalog: () => void;
  onOpenJournalShelf: () => void;
}

export interface AddMorePageNodes {
  root: HTMLDivElement;
  searchInput: HTMLInputElement;
  clearBtn: HTMLButtonElement;
  errorEl: HTMLParagraphElement;
  resultsEl: HTMLDivElement;
}

const pageNodesMap = new WeakMap<HTMLDivElement, AddMorePageNodes>();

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

function chevron(): HTMLSpanElement {
  const node = el("span", "desk-chevron", "\u203A");
  node.setAttribute("aria-hidden", "true");
  return node;
}

export function createAddMorePage(
  initialQuery: string,
  actions: AddMoreActions,
): HTMLDivElement {
  const root = el("div", "desk-add-pane");

  const searchWrap = el("div", "desk-add-search-wrap");
  searchWrap.append(catalogGlyph("search"));

  const searchInput = el("input", "desk-add-search");
  searchInput.type = "search";
  searchInput.value = initialQuery;
  searchInput.placeholder = t("windows.addmore.searchplaceholder");
  searchInput.setAttribute("aria-label", t("windows.addmore.searcharia"));
  searchInput.autocomplete = "off";
  searchInput.spellcheck = false;
  searchInput.addEventListener("input", () => {
    actions.onQueryChange(searchInput.value);
  });

  const clearBtn = el("button", "desk-add-search-clear", "×");
  clearBtn.type = "button";
  clearBtn.setAttribute("aria-label", t("windows.addmore.searchclear"));
  clearBtn.hidden = initialQuery.trim().length === 0;
  clearBtn.onclick = () => {
    searchInput.value = "";
    actions.onQueryChange("");
    searchInput.focus();
  };

  searchWrap.append(searchInput, clearBtn);

  const errorEl = el("p", "desk-add-error");
  errorEl.setAttribute("role", "alert");
  errorEl.hidden = true;

  const resultsEl = el("div", "desk-add-results");

  root.append(searchWrap, errorEl, resultsEl);
  pageNodesMap.set(root, { root, searchInput, clearBtn, errorEl, resultsEl });
  return root;
}

function syncBadgeTone(status: string): "connected" | "attention" | "neutral" | "subtle" {
  if (status === "connected") return "connected";
  if (status === "attention") return "attention";
  if (status === "setting_up" || status === "paused") return "neutral";
  return "subtle";
}

function renderLocalRow(row: AddMoreLocalRow, actions: AddMoreActions): HTMLElement {
  const item = el("div", "desk-add-row");
  item.dataset.addLocal = row.id;

  const openBtn = el("button", "desk-add-row-main");
  openBtn.type = "button";
  openBtn.append(glyph(glyphForTile(row.id)));

  const copy = el("span", "desk-add-row-copy");
  copy.append(el("span", "desk-add-row-title", row.name));
  if (row.remote?.length) {
    copy.append(remoteHeading(row.remote.length), deviceLine(row.remote[0], true));
  } else {
    copy.append(el("span", "desk-add-row-sub", row.description));
  }
  openBtn.append(copy);
  openBtn.onclick = () => actions.onOpenLocal(row.id);
  item.append(openBtn);

  if (row.switchOn !== null) {
    const sw = el("label", "desk-switch desk-add-switch");
    const input = document.createElement("input");
    input.type = "checkbox";
    input.checked = row.switchOn;
    input.disabled = Boolean(row.switchDisabled);
    if (row.switchId && !row.onHome) input.setAttribute("data-automation-id", row.switchId);
    input.setAttribute("aria-label", row.name);
    input.onchange = () => actions.onToggleLocal(row.id, input.checked);
    sw.append(input);
    item.append(sw);
  } else {
    const trailing = el(
      "button",
      row.active ? "desk-add-chip" : "desk-add-action",
      row.active ? stateWord(row.word) : t("windows.addmore.setup"),
    );
    trailing.type = "button";
    if (row.active) trailing.dataset.word = row.word;
    trailing.onclick = () => actions.onOpenLocal(row.id);
    item.append(trailing);
  }
  return item;
}

function renderSectionHead(title: string): HTMLElement {
  const h = el("h3", "desk-section desk-add-section-head", title);
  return h;
}

export function patchAddMorePage(
  root: HTMLDivElement,
  model: AddMoreModel,
  errorText: string | null,
  actions: AddMoreActions,
): void {
  const nodes = pageNodesMap.get(root);
  if (!nodes) return;

  if (nodes.searchInput.value !== model.query) {
    nodes.searchInput.value = model.query;
  }
  nodes.clearBtn.hidden = model.query.trim().length === 0;

  if (errorText) {
    nodes.errorEl.textContent = errorText;
    nodes.errorEl.hidden = false;
  } else {
    nodes.errorEl.textContent = "";
    nodes.errorEl.hidden = true;
  }

  // Capture focus inside resultsEl (e.g. local Obsidian row button/switch during refreshRemotes)
  // without ever touching the search input above resultsEl.
  const active = document.activeElement;
  let restoreSelector: string | null = null;
  if (active && nodes.resultsEl.contains(active)) {
    const localHost = active.closest<HTMLElement>("[data-add-local]");
    if (localHost?.dataset.addLocal) {
      const part = active instanceof HTMLInputElement ? "input" : ".desk-add-row-main";
      restoreSelector = `[data-add-local="${localHost.dataset.addLocal}"] ${part}`;
    }
  }

  const frag = document.createDocumentFragment();
  const trimmed = model.query.trim();

  if (trimmed && !model.hasAnyMatch) {
    const empty = el("div", "desk-add-empty");
    empty.append(el("p", "desk-add-empty-text", t("windows.addmore.empty", { query: trimmed })));
    const btns = el("div", "desk-actions");
    const clear = el("button", "desk-connect", t("windows.addmore.searchclear"));
    clear.type = "button";
    clear.onclick = () => {
      nodes.searchInput.value = "";
      actions.onQueryChange("");
      nodes.searchInput.focus();
    };
    btns.append(clear);
    if (model.showBrowseAll) {
      const browse = el("button", "desk-connect", t("windows.addmore.browseall"));
      browse.type = "button";
      browse.onclick = () => actions.onOpenJournalPath(model.browseAllHref);
      btns.append(browse);
    }
    empty.append(btns);
    frag.append(empty);
    nodes.resultsEl.replaceChildren(frag);
    return;
  }

  // 1. Turn on on this PC
  if (model.localOff.length > 0 || model.localActive.length > 0) {
    const section = el("section", "desk-add-section");
    section.dataset.addSection = "local";
    section.append(renderSectionHead(t("windows.addmore.sectionlocal")));
    if (model.localOff.length > 0) {
      const list = el("div", "desk-add-list");
      for (const row of model.localOff) list.append(renderLocalRow(row, actions));
      section.append(list);
    }
    if (model.localActive.length > 0) {
      if (model.localOff.length > 0 && !trimmed) {
        section.append(el("p", "desk-add-subhead", t("windows.addmore.sectionlocalactive")));
      }
      const activeList = el("div", "desk-add-list");
      for (const row of model.localActive) activeList.append(renderLocalRow(row, actions));
      section.append(activeList);
    }
    frag.append(section);
  }

  // 2. Connect to your journal
  const showSyncFallback =
    !trimmed &&
    (model.catalogStatus === "loading" ||
      model.catalogStatus === "unpaired" ||
      model.catalogStatus === "refused" ||
      model.catalogStatus === "unsupported" ||
      model.catalogStatus === "offline");

  if (model.syncs.length > 0 || showSyncFallback) {
    const section = el("section", "desk-add-section");
    section.dataset.addSection = "syncs";
    section.append(renderSectionHead(t("windows.addmore.sectionsyncs")));

    if (model.syncs.length > 0) {
      const list = el("div", "desk-add-list");
      for (const sync of model.syncs) {
        const btn = el("button", "desk-add-row desk-add-row-button");
        btn.type = "button";
        btn.dataset.addSync = sync.slug;
        btn.append(catalogGlyph(sync.icon));
        const copy = el("span", "desk-add-row-copy");
        copy.append(
          el("span", "desk-add-row-title", sync.name),
          el("span", "desk-add-row-sub", sync.description),
        );
        const badge = el("span", "desk-add-badge", sync.status_label);
        badge.dataset.tone = syncBadgeTone(sync.status);
        btn.append(copy, badge, chevron());
        btn.onclick = () => actions.onOpenJournalPath(sync.href);
        list.append(btn);
      }
      section.append(list);
    } else if (model.catalogStatus === "loading") {
      section.append(el("p", "desk-add-note", t("windows.addmore.loadingnote")));
    } else if (model.catalogStatus === "unpaired" || model.catalogStatus === "refused") {
      const card = el("div", "desk-add-fallback");
      card.dataset.fallback = model.catalogStatus;
      card.append(
        el(
          "p",
          "desk-add-note",
          t(
            model.catalogStatus === "refused"
              ? "windows.addmore.refusednote"
              : "windows.addmore.unpairednote",
          ),
        ),
      );
      const act = el(
        "button",
        "desk-connect",
        t(
          model.catalogStatus === "refused"
            ? "windows.ui.pairagain"
            : "windows.ui.connectajournal",
        ),
      );
      act.type = "button";
      act.onclick = () => actions.onOpenJournalShelf();
      card.append(model.catalogStatus === "unpaired" && actions.journalChoices ? actions.journalChoices() : act);
      section.append(card);
    } else if (model.catalogStatus === "unsupported" || model.catalogStatus === "offline") {
      const card = el("div", "desk-add-fallback");
      card.dataset.fallback = model.catalogStatus;
      card.append(
        el(
          "p",
          "desk-add-note",
          t(
            model.catalogStatus === "unsupported"
              ? "windows.addmore.unsupportednote"
              : "windows.addmore.offlinenote",
          ),
        ),
      );
      const rowActions = el("div", "desk-actions");
      if (model.catalogStatus === "offline") {
        const retry = el("button", "desk-connect", t("windows.desktop.shared.copy.tryagain"));
        retry.type = "button";
        retry.onclick = () => actions.onRetryCatalog();
        rowActions.append(retry);
      }
      const openSources = el("button", "desk-connect", t("windows.addmore.opensources"));
      openSources.type = "button";
      openSources.onclick = () => actions.onOpenJournalPath("/app/sources/");
      rowActions.append(openSources);
      card.append(rowActions);
      section.append(card);
    }
    frag.append(section);
  }

  // 3. Import from another app
  if (model.showChooseFiles || model.importers.length > 0 || (!trimmed && model.showBrowseAll)) {
    const section = el("section", "desk-add-section");
    section.dataset.addSection = "imports";
    section.append(renderSectionHead(t("windows.addmore.sectionimports")));
    const list = el("div", "desk-add-list");

    if (model.showChooseFiles) {
      const chooseBtn = el("button", "desk-add-row desk-add-row-button desk-add-row-primary");
      chooseBtn.type = "button";
      chooseBtn.dataset.addChooseFiles = "true";
      chooseBtn.append(glyph("import"));
      const copy = el("span", "desk-add-row-copy");
      copy.append(
        el("span", "desk-add-row-title", t("windows.addmore.choosefiles")),
        el("span", "desk-add-row-sub", t("windows.addmore.choosefilesdesc")),
      );
      chooseBtn.append(copy, chevron());
      chooseBtn.onclick = () => actions.onChooseFiles();
      list.append(chooseBtn);
    }

    for (const imp of model.importers) {
      const btn = el("button", "desk-add-row desk-add-row-button");
      btn.type = "button";
      btn.dataset.addImporter = imp.slug;
      btn.append(catalogGlyph(imp.icon));
      const copy = el("span", "desk-add-row-copy");
      copy.append(el("span", "desk-add-row-title", imp.name));
      const subText = imp.matchedFamily
        ? `${t("windows.addmore.includesfamily", { member: imp.matchedFamily })} \u00B7 ${imp.scopeLabel}`
        : imp.scopeLabel || imp.description;
      copy.append(el("span", "desk-add-row-sub", subText));
      if (imp.hasGuide) {
        const tag = el("span", "desk-add-badge", t("windows.addmore.guide"));
        tag.dataset.tone = "subtle";
        btn.append(copy, tag, chevron());
      } else {
        btn.append(copy, chevron());
      }
      btn.onclick = () => actions.onOpenJournalPath(imp.href);
      list.append(btn);
    }

    if (model.showBrowseAll && (!trimmed || model.importers.length > 0)) {
      const browseBtn = el("button", "desk-add-row desk-add-row-button");
      browseBtn.type = "button";
      browseBtn.dataset.addBrowseAll = "true";
      browseBtn.append(catalogGlyph("compass"));
      const copy = el("span", "desk-add-row-copy");
      const browseTitle =
        model.catalogStatus === "unsupported"
          ? t("windows.addmore.openimports")
          : t("windows.addmore.browseall");
      copy.append(
        el("span", "desk-add-row-title", browseTitle),
        el("span", "desk-add-row-sub", t("windows.addmore.browsealldesc")),
      );
      browseBtn.append(copy, chevron());
      browseBtn.onclick = () => actions.onOpenJournalPath(model.browseAllHref);
      list.append(browseBtn);
    }

    section.append(list);
    frag.append(section);
  }

  // 4. Available on your other devices (strictly read-only — never fake toggles!)
  if (model.otherDevices.length > 0) {
    const section = el("section", "desk-add-section");
    section.dataset.addSection = "otherDevices";
    section.append(renderSectionHead(t("windows.addmore.sectionotherdevices")));
    if (model.devicesUnavailable) {
      const notice = el("p", "desk-add-note", t("windows.addmore.devicesunavailable"));
      notice.dataset.devicesUnavailable = "true";
      section.append(notice);
    }
    const list = el("div", "desk-add-list");
    list.setAttribute("role", "list");
    for (const dev of model.otherDevices) {
      const row = el("div", "desk-add-row desk-add-row-readonly");
      row.setAttribute("role", "listitem");
      row.dataset.addOtherDevice = dev.slug;
      row.append(catalogGlyph(dev.icon));
      const copy = el("span", "desk-add-row-copy");
      copy.append(
        el("span", "desk-add-row-title", dev.name),
        el("span", "desk-add-row-sub", dev.description),
      );
      const hasOther = dev.otherDeviceNames.length > 0;
      const badgeText = hasOther
        ? t("windows.addmore.usedon", { devices: dev.otherDeviceNames.join(", ") })
        : dev.scopeLabel;
      const badge = el("span", "desk-add-badge", badgeText);
      badge.dataset.tone = hasOther ? "connected" : "subtle";
      row.append(copy, badge);
      list.append(row);
    }
    section.append(list);
    frag.append(section);
  }

  nodes.resultsEl.replaceChildren(frag);

  if (restoreSelector) {
    const target = nodes.resultsEl.querySelector<HTMLElement>(restoreSelector);
    if (target && target !== document.activeElement) {
      target.focus();
    }
  }
}
