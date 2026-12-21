// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

import path from "node:path";
import { defineConfig } from "vitest/config";

const pseudoCatalogPath = process.env.PSEUDO_LOCALE_CATALOG;
if (!pseudoCatalogPath) {
  throw new Error("PSEUDO_LOCALE_CATALOG must be set by scripts/pseudo-locale.mjs");
}

const realCatalog = path.resolve(__dirname, "../i18n/generated/esm/windows/catalogs.mjs");
const replacement = path.resolve(pseudoCatalogPath);

function pseudoCatalogPlugin() {
  return {
    name: "pseudo-locale-catalog",
    enforce: "pre" as const,
    resolveId(source: string, importer?: string) {
      if (source === realCatalog) return replacement;
      if (importer && source.endsWith("catalogs.mjs")) {
        const resolved = path.resolve(path.dirname(importer), source);
        if (resolved === realCatalog) return replacement;
      }
      return null;
    },
  };
}

export default defineConfig({
  plugins: [pseudoCatalogPlugin()],
  test: {
    environment: "jsdom",
    globals: false,
    setupFiles: ["./test/setup.ts"],
    include: ["test/pseudo-locale.spec.ts"],
  },
});
