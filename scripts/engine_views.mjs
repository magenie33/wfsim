// SPDX-License-Identifier: AGPL-3.0-or-later
// THE ENGINE'S READ-ONLY ANSWERS, worked out once a build: the catalogs take no
// body and depend on nothing but the module and its packs,
// so the build asks the module it publishes and writes each answer beside it.
// A page reads these and draws before its engine has downloaded
// (docs/WASM.md §"Answers the build already knows").
//
//   node scripts/engine_views.mjs <out-dir> <glue.js> <module.wasm> <pack.json>...
//   → prints {"/api/meta": "<file>", ...}, one file per view path.

import fs from "node:fs";
import path from "node:path";
import { createHash } from "node:crypto";
import { loadEngine } from "./wasm_engine.mjs";

/// Each static catalog path the page reads from a file, and its output stem.
export const VIEWS = {
  "/api/meta": "meta",
  "/api/i18n/names": "i18n.names",
  "/api/warframe/catalog": "warframes",
  "/api/catalogue": "catalogue",
};

const [out, js, wasm, ...packs] = process.argv.slice(2);
if (!out || !js || !wasm) {
  console.error("usage: engine_views.mjs <out-dir> <glue.js> <module.wasm> <pack.json>...");
  process.exit(2);
}
const engine = loadEngine({ files: { js, wasm, packs } });
const written = {};
const writeView = (endpoint, stem) => {
  const answer = engine.api(endpoint, {});
  if (!answer || answer.error) {
    console.error(`${endpoint}: ${answer && answer.error}`);
    process.exit(1);
  }
  const body = JSON.stringify(answer);
  const name = `${stem}.${createHash("sha256").update(body).digest("hex").slice(0, 12)}.json`;
  fs.writeFileSync(path.join(out, name), body);
  written[endpoint] = name;
  return answer;
};

for (const [p, stem] of Object.entries(VIEWS)) {
  const answer = writeView(p, stem);
  if (p === "/api/i18n/names") {
    // Emit one core overlay and one lazy card-text overlay per locale so no
    // visitor downloads unused languages or card descriptions on the home page.
    for (const code of Object.keys(answer).sort()) {
      writeView(`/api/i18n/${code}`, `i18n.${code}`);
      writeView(`/api/i18n/${code}/cards`, `i18n.${code}.cards`);
    }
  }
}
console.log(JSON.stringify(written));
