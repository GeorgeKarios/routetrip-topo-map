#!/usr/bin/env node
// Generate the two themes from styles/template.json and styles/tokens.json.
// --check verifies generated output; --tokens tests alternate token definitions.
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));
const read = (p) => JSON.parse(readFileSync(root + p, "utf8"));
const arg = (name) => { const i = process.argv.indexOf(name); return i > 0 ? process.argv[i + 1] : undefined; };
// `--tokens <file>` reads another token file (style.test.ts checks the generator's refusals with one).
const tokens = JSON.parse(readFileSync(arg("--tokens") ?? root + "styles/tokens.json", "utf8"));
const { defs, style } = read("styles/template.json");

function fill(v, theme) {
  if (Array.isArray(v)) return v.map((x) => fill(x, theme));
  if (v && typeof v === "object") return Object.fromEntries(Object.entries(v).map(([k, x]) => [k, fill(x, theme)]));
  if (typeof v !== "string" || v.length < 2) return v;
  if (v[0] === "$") {
    const t = tokens[v.slice(1)];
    if (!Object.hasOwn(tokens, v.slice(1)) || typeof t !== "object" || t === null) throw new Error(`unknown token ${v}`);
    if (!Object.hasOwn(t, theme)) throw new Error(`token ${v.slice(1)} has no ${theme} value`);
    return t[theme];
  }
  if (v[0] === "@") {
    if (!Object.hasOwn(defs, v.slice(1))) throw new Error(`unknown def ${v}`);
    return fill(defs[v.slice(1)], theme);
  }
  return v;
}

const check = process.argv.includes("--check");
if (arg("--tokens") && !check) throw new Error("--tokens is for --check only (it would overwrite the committed styles)");
let stale = [];
for (const theme of ["light", "dark"]) {
  const file = `styles/topo-${theme}.json`;
  const out = JSON.stringify(fill(style, theme), null, 1) + "\n";
  if (!check) writeFileSync(root + file, out);
  else {
    let had = "";
    try { had = readFileSync(root + file, "utf8"); } catch { /* missing counts as stale */ }
    if (had !== out) stale.push(file);
  }
}
if (stale.length) {
  console.error(`out of date: ${stale.join(", ")}. Run: npm run styles`);
  process.exit(1);
}
