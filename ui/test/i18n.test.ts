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
