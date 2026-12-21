// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { FluentResource } from "../../i18n/generated/esm/vendor/fluent-bundle/index.js";

const VOWEL_MAP = {
  a: "áá",
  e: "éé",
  i: "íí",
  o: "óó",
  u: "úú",
  A: "ÁÁ",
  E: "ÉÉ",
  I: "ÍÍ",
  O: "ÓÓ",
  U: "ÚÚ",
};

// Keep product/public marks, URLs, and email addresses intact inside brackets.
const PROTECTED_TOKEN_RE =
  /(https?:\/\/[^\s)]+|[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}|\bsolstone\.me\b|\bsolstone\b|\bsol pbc\b|\bvit\b)/gi;

const CLI_FLAG_RE = /(?:^|[\s("'])(--[a-z][a-z0-9-]*)/g;

export function expandVowels(segment) {
  return segment.replace(/[aeiouAEIOU]/g, (ch) => VOWEL_MAP[ch] ?? ch);
}

export function pseudoTransformText(text) {
  if (!text) return text;
  let out = "";
  let last = 0;
  PROTECTED_TOKEN_RE.lastIndex = 0;
  let match;
  while ((match = PROTECTED_TOKEN_RE.exec(text)) !== null) {
    out += expandVowels(text.slice(last, match.index));
    out += match[0];
    last = match.index + match[0].length;
  }
  out += expandVowels(text.slice(last));
  return out;
}

function escapeStringLiteral(value) {
  return value
    .replace(/\\/g, "\\\\")
    .replace(/"/g, '\\"')
    .replace(/\r/g, "\\u000d")
    .replace(/\n/g, "\\u000a");
}

function serializeInline(expr, ctx) {
  if (expr === null || expr === undefined) return "";
  if (typeof expr === "string") return expr;
  switch (expr.type) {
    case "var":
      return `$${expr.name}`;
    case "str":
      return `"${escapeStringLiteral(expr.value)}"`;
    case "num":
      return String(expr.value);
    case "mesg":
      return expr.attr ? `${expr.name}.${expr.attr}` : expr.name;
    case "term": {
      const base = expr.attr ? `-${expr.name}.${expr.attr}` : `-${expr.name}`;
      if (!expr.args || expr.args.length === 0) return base;
      return `${base}(${expr.args.map((a) => serializeInline(a, ctx)).join(", ")})`;
    }
    case "narg":
      return `${expr.name}: ${serializeInline(expr.value, ctx)}`;
    case "func":
      return `${expr.name}(${expr.args.map((a) => serializeInline(a, ctx)).join(", ")})`;
    case "select":
      return serializeSelect(expr, ctx);
    default:
      throw new Error(`Unsupported Fluent AST node: ${expr.type}`);
  }
}

function serializeVariantKey(key) {
  if (key.type === "num") return String(key.value);
  return key.value;
}

function wrapTextSegment(segment) {
  if (!segment || !/[A-Za-z]/.test(segment)) return segment;
  const lead = segment.match(/^\s*/)[0];
  const trail = segment.match(/\s*$/)[0];
  const core = segment.slice(lead.length, segment.length - trail.length);
  if (!core) return segment;
  return `${lead}\u27E6${pseudoTransformText(core)}\u27E7${trail}`;
}

function serializePatternContent(pattern, { cliWarnings, messageId }) {
  if (typeof pattern === "string") {
    for (const m of pattern.matchAll(CLI_FLAG_RE)) {
      cliWarnings.push({ id: messageId, flag: m[1], text: pattern });
    }
    return wrapTextSegment(pattern);
  }
  if (!Array.isArray(pattern)) {
    throw new Error(`Unexpected Fluent pattern node for ${messageId}: ${typeof pattern}`);
  }
  return pattern
    .map((part) => {
      if (typeof part === "string") {
        for (const m of part.matchAll(CLI_FLAG_RE)) {
          cliWarnings.push({ id: messageId, flag: m[1], text: part });
        }
        return wrapTextSegment(part);
      }
      if (part.type === "select") {
        return `{ ${serializeSelect(part, { cliWarnings, messageId })} }`;
      }
      return `{ ${serializeInline(part, { cliWarnings, messageId })} }`;
    })
    .join("");
}

function indentContinuation(text) {
  if (!text.includes("\n")) return text;
  return text.replace(/\n/g, "\n    ");
}

function serializeSelect(node, ctx) {
  const lines = [`${serializeInline(node.selector, ctx)} ->`];
  node.variants.forEach((variant, idx) => {
    const marker = idx === node.star ? "*" : " ";
    const key = serializeVariantKey(variant.key);
    const body = serializePatternContent(variant.value, ctx);
    const indented = body.includes("\n") ? `\n        ${body.replace(/\n/g, "\n        ")}` : ` ${body}`;
    lines.push(`   ${marker}[${key}]${indented}`);
  });
  return `${lines.join("\n")}\n`;
}

export function pseudoTransformFtl(ftlSource) {
  const resource = new FluentResource(ftlSource);
  const out = [];
  let messageCount = 0;
  let variantCount = 0;
  const cliWarnings = [];

  for (const entry of resource.body) {
    if (!entry.id || entry.value === null) continue;
    messageCount += 1;
    const ctx = { cliWarnings, messageId: entry.id };

    if (
      Array.isArray(entry.value) &&
      entry.value.length === 1 &&
      typeof entry.value[0] === "object" &&
      entry.value[0].type === "select"
    ) {
      variantCount += entry.value[0].variants.length;
      out.push(`${entry.id} = { ${serializeSelect(entry.value[0], ctx)}}`);
      continue;
    }

    const content = serializePatternContent(entry.value, ctx);
    if (content.includes("\n")) {
      out.push(`${entry.id} =\n    ${indentContinuation(content)}`);
    } else {
      out.push(`${entry.id} = ${content}`);
    }
  }

  return {
    ftl: `${out.join("\n\n")}\n`,
    messageCount,
    variantCount,
    cliWarnings,
  };
}

export function readSourceFtlMessages(ftlSource) {
  const resource = new FluentResource(ftlSource);
  return resource.body.filter((e) => e && e.id && e.value !== null).map((e) => e.id);
}

export function writePseudoCatalogArtifacts(root, outDir) {
  fs.mkdirSync(outDir, { recursive: true });
  const esmFtlPath = path.join(root, "i18n/generated/esm/windows/en-US.ftl");
  const rustFtlPath = path.join(root, "crates/observer-model/i18n/generated/rust/windows/en-US.ftl");

  const esmSource = fs.readFileSync(esmFtlPath, "utf8");
  const rustSource = fs.readFileSync(rustFtlPath, "utf8");

  const esmPseudo = pseudoTransformFtl(esmSource);
  const rustPseudo = pseudoTransformFtl(rustSource);

  const esmKeys = readSourceFtlMessages(esmSource);
  const rustKeys = readSourceFtlMessages(rustSource);
  if (esmKeys.length !== rustKeys.length || esmKeys.some((k, i) => k !== rustKeys[i])) {
    throw new Error(`ESM and Rust en-US.ftl message sets diverged (${esmKeys.length} vs ${rustKeys.length})`);
  }

  // Re-parse transformed FTL to verify syntax integrity before use.
  const esmReparsed = new FluentResource(esmPseudo.ftl);
  if (esmReparsed.body.length !== esmPseudo.messageCount) {
    throw new Error(
      `Transformed ESM en-XA.ftl lost messages on re-parse (${esmReparsed.body.length} vs ${esmPseudo.messageCount})`,
    );
  }
  const rustReparsed = new FluentResource(rustPseudo.ftl);
  if (rustReparsed.body.length !== rustPseudo.messageCount) {
    throw new Error(
      `Transformed Rust en-XA.ftl lost messages on re-parse (${rustReparsed.body.length} vs ${rustPseudo.messageCount})`,
    );
  }

  // Write a drop-in catalogs module overriding only en-US with pre-interpolation en-XA.
  const pseudoCatalogs = { "en-US": esmPseudo.ftl };
  const catalogModulePath = path.join(outDir, "catalogs-en-XA.mjs");
  fs.writeFileSync(
    catalogModulePath,
    `// Generated in scratch directory by scripts/lib/pseudo-locale.mjs.\nexport const CATALOGS = ${JSON.stringify(pseudoCatalogs, null, 2)};\n`,
    "utf8",
  );

  const esmOutPath = path.join(outDir, "en-XA-esm.ftl");
  const rustOutPath = path.join(outDir, "en-XA-rust.ftl");
  fs.writeFileSync(esmOutPath, esmPseudo.ftl, "utf8");
  fs.writeFileSync(rustOutPath, rustPseudo.ftl, "utf8");

  return {
    catalogModulePath,
    esmOutPath,
    rustOutPath,
    esmMessageCount: esmPseudo.messageCount,
    esmVariantCount: esmPseudo.variantCount,
    rustMessageCount: rustPseudo.messageCount,
    rustVariantCount: rustPseudo.variantCount,
    cliWarnings: [...esmPseudo.cliWarnings, ...rustPseudo.cliWarnings],
  };
}

export function loadRequire(metaUrl) {
  return createRequire(metaUrl);
}
