// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
import { afterEach, expect, it, vi } from "vitest";
import compiler from "../../i18n/compiler.json";

afterEach(() => { vi.unstubAllGlobals(); vi.resetModules(); });

it("keeps existing English count formatting when Windows regional format differs", async () => {
  vi.resetModules();
  vi.stubGlobal("__SOLSTONE_LOCALE__", {locale:"en-US", formatLocale:"de-DE"});
  const {number} = await import("../src/i18n");
  expect(number(12345)).toBe("12,345");
  expect(number(12345, {useGrouping:false})).toBe("12345");
});

it("writes 0-9 in Marathi and Burmese with the owner's own grouping, and leaves other regional formats alone", async () => {
  const shown = async (locale: string, formatLocale: string) => {
    vi.resetModules();
    vi.stubGlobal("__SOLSTONE_LOCALE__", {locale, formatLocale});
    const i18n = await import("../src/i18n");
    const date = new Intl.DateTimeFormat(i18n.formatLocale, {day:"numeric", month:"long", year:"numeric", timeZone:"UTC"});
    return [i18n.number(1234567.5), i18n.number(0), date.format(new Date(Date.UTC(2026, 11, 28)))];
  };
  expect(await shown("mr", "mr-IN")).toEqual(["12,34,567.5", "0", "28 डिसेंबर, 2026"]);
  expect(await shown("mr", "de-DE")).toEqual(["1.234.567,5", "0", "28. Dezember 2026"]);
  expect((await shown("mr", "es-ES_tradnl"))[0]).toBe("12,34,567.5");
  expect((await shown("en-US", "mr-IN"))[2]).toBe("२८ डिसेंबर, २०२६");
  expect(await shown("my", "my-MM")).toEqual(["1,234,567.5", "0", "2026 ဒီဇင်ဘာ 28"]);
  expect(await shown("my", "de-DE")).toEqual(["1.234.567,5", "0", "28. Dezember 2026"]);
  expect((await shown("my", "es-ES_tradnl"))[0]).toBe("1,234,567.5");
  expect((await shown("en-US", "my-MM"))[2]).toBe("၂၀၂၆ ဒီဇင်ဘာ ၂၈");
  expect((await shown("hi", "hi-IN"))[0]).toBe("12,34,567.5");
});

it("keeps a value and its Korean ending in one word, and a right-to-left name in order", async () => {
  const marked = "\u2068노트북\u2069 · \u20685\u2069개월", hebrew = "\u2068מחשב\u2069에서";
  const shown = async (locale: string, text: string) => {
    vi.resetModules();
    vi.stubGlobal("__SOLSTONE_LOCALE__", {locale, formatLocale:locale});
    vi.doMock("../../i18n/generated/esm/windows/api.mjs", () => ({render: () => text, integer: Number, cardinal: Number}));
    try { return (await import("../src/i18n")).t("windows.ui.yourjournal"); }
    finally { vi.doUnmock("../../i18n/generated/esm/windows/api.mjs"); }
  };
  expect(await shown("ko", marked)).toBe("노트북 · 5개월");
  expect(await shown("ko", hebrew)).toBe(hebrew);
  expect(await shown("de", marked)).toBe(marked);
});

it.each(compiler.locales)("puts the placeholder's two words in the order %s uses", async (locale) => {
  vi.resetModules();
  vi.stubGlobal("__SOLSTONE_LOCALE__", {locale, formatLocale:locale});
  const {t} = await import("../src/i18n");
  const {renderMarkCard} = await import("../src/mark");
  const words = [...renderMarkCard(null, "generic").querySelectorAll(".mark-words span")].map((span) => span.textContent);
  expect(words).toHaveLength(3);
  expect(words.every(Boolean)).toBe(true);
  expect(words.join(" ")).toBe(t("windows.ui.yourjournal"));
  if (locale === "th") expect(words[0]).toBe("journal");
});

it.each(compiler.locales)("puts the not-presented card's two parts in the order %s uses", async (locale) => {
  vi.resetModules();
  vi.stubGlobal("__SOLSTONE_LOCALE__", {locale, formatLocale:locale});
  const {t} = await import("../src/i18n");
  const {renderMarkCard} = await import("../src/mark");
  const phrase = t("windows.ui.notpresented");
  expect(phrase.split("·")).toHaveLength(2);
  const words = [...renderMarkCard(null, "not-presented").querySelectorAll(".mark-words span")].map((span) => span.textContent);
  expect(words).toHaveLength(3);
  expect(words.every(Boolean)).toBe(true);
  expect(words.join(" ")).toBe(phrase);
  if (locale === "en-US") expect([words[0], words[2]]).toEqual(["not", "presented"]);
});

it("uses four Indonesian greeting dayparts while keeping other locales on three", async () => {
  vi.resetModules();
  vi.stubGlobal("__SOLSTONE_LOCALE__", {locale:"id", formatLocale:"id"});
  const idDerive = await import("../src/shell/derive");
  expect(idDerive.greeting(14)).toBeTruthy();
  expect(idDerive.greeting(15)).toBeTruthy();
  expect(idDerive.greeting(14)).not.toBe(idDerive.greeting(15));
  expect(idDerive.greeting(15)).toBe(idDerive.greeting(17));
  expect(idDerive.greeting(17)).not.toBe(idDerive.greeting(18));
  expect(idDerive.greeting(18)).toBe(idDerive.greeting(4));

  vi.resetModules();
  vi.stubGlobal("__SOLSTONE_LOCALE__", {locale:"de", formatLocale:"de"});
  const deDerive = await import("../src/shell/derive");
  expect(deDerive.greeting(12)).toBe(deDerive.greeting(16));
  expect(deDerive.greeting(16)).not.toBe(deDerive.greeting(17));
});

it("distinguishes permanent held-item deletion from import-list removal across compiled locales", async () => {
  for (const loc of compiler.locales) {
    vi.resetModules();
    vi.stubGlobal("__SOLSTONE_LOCALE__", {locale:loc, formatLocale:loc});
    const {t} = await import("../src/i18n");
    expect(t("windows.technical.remove")).not.toBe(t("windows.ui.removex7e5608ab"));
    expect(t("windows.technical.removeconfirm")).toBeTruthy();
    expect(t("windows.technical.removefailed")).toBeTruthy();
    expect(t("windows.desktop.shared.copy.sourcesbrowserdiscardconfirm")).toBeTruthy();
  }
});
