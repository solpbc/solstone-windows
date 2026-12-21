// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { execFileSync, spawn } from "node:child_process";
import http from "node:http";
import { fileURLToPath } from "node:url";
import { createRequire } from "node:module";
import { writePseudoCatalogArtifacts } from "./lib/pseudo-locale.mjs";
import { catalogHashes } from "./catalog-snapshot.mjs";

const root = fileURLToPath(new URL("..", import.meta.url));
const args = process.argv.slice(2);
const strict = args.includes("--strict");
const wantScreenshots = args.includes("--screenshots");
const requireScreenshots = args.includes("--require-screenshots");
const outDirArgIdx = args.indexOf("--out-dir");
const requestedOutDir = outDirArgIdx >= 0 ? args[outDirArgIdx + 1] : null;
if (outDirArgIdx >= 0 && !requestedOutDir) {
  throw new Error("--out-dir requires a path");
}

const keepScratch = Boolean(requestedOutDir);
const scratchDir = requestedOutDir
  ? path.resolve(requestedOutDir)
  : fs.mkdtempSync(path.join(os.tmpdir(), "solstone-win-pseudo-"));

function cleanup() {
  if (!keepScratch && fs.existsSync(scratchDir)) {
    fs.rmSync(scratchDir, { recursive: true, force: true });
  }
}

function assertSnapshotUnchanged(beforeHashes) {
  const afterHashes = catalogHashes(root);
  const changed = [...new Set([...Object.keys(beforeHashes), ...Object.keys(afterHashes)])].filter(
    (name) => beforeHashes[name] !== afterHashes[name],
  );
  if (changed.length > 0) {
    throw new Error(`Pseudo-locale run mutated catalog files: ${changed.join(", ")}`);
  }
}

function checkRustKeyParity() {
  const metaDir = path.join(root, "i18n/catalog/meta");
  const knownIds = new Set(
    fs
      .readdirSync(metaDir)
      .filter((name) => name.endsWith(".json"))
      .map((name) => name.slice(0, -5)),
  );
  const rustFiles = [];
  function walk(dir) {
    for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
      if (entry.name === "target" || entry.name === "generated") continue;
      const abs = path.join(dir, entry.name);
      if (entry.isDirectory()) walk(abs);
      else if (entry.name.endsWith(".rs")) rustFiles.push(abs);
    }
  }
  walk(path.join(root, "crates"));
  walk(path.join(root, "src-tauri/src"));

  const missing = [];
  const callRe = /(?:\bmessage|\bcopy)\(\s*"(windows\.[a-z0-9_.]+)"/g;
  let callsChecked = 0;
  for (const file of rustFiles) {
    const content = fs.readFileSync(file, "utf8");
    for (const m of content.matchAll(callRe)) {
      callsChecked += 1;
      const id = m[1];
      if (!knownIds.has(id)) {
        missing.push(`${path.relative(root, file)}:${id}`);
      }
    }
  }
  if (missing.length > 0) {
    throw new Error(`Rust message keys missing from catalog: ${missing.join(", ")}`);
  }
  return callsChecked;
}

function findChromiumExecutable() {
  if (process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE && fs.existsSync(process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE)) {
    return process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE;
  }
  const cacheRoot = path.join(os.homedir(), ".cache/ms-playwright");
  if (!fs.existsSync(cacheRoot)) return null;
  const dirs = fs
    .readdirSync(cacheRoot)
    .filter((name) => /^chromium-\d+$/.test(name))
    .sort((a, b) => Number(b.slice("chromium-".length)) - Number(a.slice("chromium-".length)));
  for (const dir of dirs) {
    for (const rel of ["chrome-linux64/chrome", "chrome-linux/chrome"]) {
      const candidate = path.join(cacheRoot, dir, rel);
      if (fs.existsSync(candidate)) return candidate;
    }
  }
  return null;
}

function hasCommand(cmd) {
  try {
    execFileSync("sh", ["-c", `command -v "$1" >/dev/null 2>&1`, "--", cmd], { stdio: "ignore" });
    return true;
  } catch {
    return false;
  }
}

const MIME = {
  ".html": "text/html; charset=utf-8",
  ".js": "application/javascript; charset=utf-8",
  ".mjs": "application/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".woff2": "font/woff2",
  ".json": "application/json",
};

function startStaticServer(distDir) {
  return new Promise((resolve, reject) => {
    const server = http.createServer((req, res) => {
      const urlPath = (req.url || "/").split("?")[0];
      const rel = urlPath === "/" ? "index.html" : urlPath.replace(/^\/+/, "");
      const filePath = path.resolve(distDir, rel);
      if (!filePath.startsWith(distDir + path.sep) && filePath !== path.join(distDir, "index.html")) {
        res.writeHead(403);
        res.end("forbidden");
        return;
      }
      if (!fs.existsSync(filePath) || fs.statSync(filePath).isDirectory()) {
        res.writeHead(404);
        res.end("not found");
        return;
      }
      const ext = path.extname(filePath).toLowerCase();
      res.writeHead(200, { "Content-Type": MIME[ext] || "application/octet-stream" });
      fs.createReadStream(filePath).pipe(res);
    });
    server.on("error", reject);
    server.listen(0, "127.0.0.1", () => {
      const addr = server.address();
      resolve({ server, port: addr.port });
    });
  });
}

async function runScreenshots(catalogModulePath) {
  const chromium = findChromiumExecutable();
  const hasUv = hasCommand("uv");
  if (!chromium || !hasUv) {
    const reason = !chromium ? "no cached Chromium executable found" : "uv not available";
    if (requireScreenshots) {
      throw new Error(`--require-screenshots failed: ${reason}`);
    }
    console.log(`pseudo-locale screenshots: skipped (${reason})`);
    return;
  }

  const distDir = path.join(scratchDir, "dist-en-XA");
  const shotsDir = path.join(scratchDir, "shots");
  fs.mkdirSync(shotsDir, { recursive: true });

  const uiDir = path.join(root, "ui");
  const requireFromUi = createRequire(path.join(uiDir, "package.json"));
  const { build } = requireFromUi("vite");
  const realCatalog = path.resolve(root, "i18n/generated/esm/windows/catalogs.mjs");
  const replacement = path.resolve(catalogModulePath);

  await build({
    root: uiDir,
    configFile: path.join(uiDir, "vite.config.ts"),
    plugins: [
      {
        name: "pseudo-locale-catalog",
        enforce: "pre",
        resolveId(source, importer) {
          if (source === realCatalog) return replacement;
          if (importer && source.endsWith("catalogs.mjs")) {
            const resolved = path.resolve(path.dirname(importer), source);
            if (resolved === realCatalog) return replacement;
          }
          return null;
        },
      },
    ],
    build: {
      outDir: distDir,
      target: "es2021",
      emptyOutDir: true,
    },
    logLevel: "warn",
  });

  const { server, port } = await startStaticServer(distDir);
  try {
    const scriptPath = path.join(root, "scripts/pseudo-locale-shots.py");
    const env = {
      ...process.env,
      PLAYWRIGHT_CHROMIUM_EXECUTABLE: chromium,
      PSEUDO_LOCALE_URL: `http://127.0.0.1:${port}/`,
      PSEUDO_LOCALE_SHOTS_DIR: shotsDir,
      PSEUDO_LOCALE_STRICT: strict ? "1" : "0",
    };
    await new Promise((resolve, reject) => {
      const child = spawn("uv", ["run", "--no-project", "--with", "playwright", "python", "-I", scriptPath], {
        stdio: "inherit",
        env,
      });
      child.on("error", reject);
      child.on("close", (code) => {
        if (code === 0) resolve();
        else reject(new Error(`pseudo-locale-shots.py exited with status ${code}`));
      });
    });
  } finally {
    server.close();
  }
}

async function main() {
  const beforeHashes = catalogHashes(root);
  try {
    const artifacts = writePseudoCatalogArtifacts(root, scratchDir);
    const rustCallsChecked = checkRustKeyParity();
    console.log(
      `pseudo-locale catalogs: esm=${artifacts.esmMessageCount} messages (${artifacts.esmVariantCount} variants), rust=${artifacts.rustMessageCount} messages (${artifacts.rustVariantCount} variants), rust_calls_checked=${rustCallsChecked}, cli_flag_warnings=${artifacts.cliWarnings.length}`,
    );
    if (artifacts.cliWarnings.length > 0) {
      for (const w of artifacts.cliWarnings) {
        console.log(`pseudo-locale cli-flag-warning: ${w.id}: ${w.flag}`);
      }
      if (strict) {
        throw new Error(`Found ${artifacts.cliWarnings.length} unprotected CLI flag warning(s) in catalog templates`);
      }
    }

    const vitestBin = path.join(root, "ui/node_modules/vitest/vitest.mjs");
    if (!fs.existsSync(vitestBin)) {
      throw new Error("ui/node_modules/vitest/vitest.mjs not found; run npm --prefix ui ci --offline first");
    }

    execFileSync(process.execPath, [vitestBin, "run", "--config", "vitest.pseudo.config.ts"], {
      cwd: path.join(root, "ui"),
      stdio: "inherit",
      env: {
        ...process.env,
        PSEUDO_LOCALE_CATALOG: artifacts.catalogModulePath,
        PSEUDO_LOCALE_ESM_FTL: artifacts.esmOutPath,
        PSEUDO_LOCALE_RUST_FTL: artifacts.rustOutPath,
        PSEUDO_LOCALE_STRICT: strict ? "1" : "0",
      },
    });

    if (wantScreenshots || requireScreenshots) {
      await runScreenshots(artifacts.catalogModulePath);
    }

    assertSnapshotUnchanged(beforeHashes);
    console.log("pseudo-locale: ok (production catalog snapshot unchanged)");
  } finally {
    cleanup();
  }
}

main().catch((err) => {
  console.error(err instanceof Error ? err.message : String(err));
  process.exit(1);
});
