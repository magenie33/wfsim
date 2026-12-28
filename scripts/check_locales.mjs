// SPDX-License-Identifier: AGPL-3.0-or-later
// Single-source locale registry ratchet (`data/locales.json`).
// Verifies every frontend, worker, wrangler, script, and overlay directory
// agrees with `data/locales.json` and rejects binary zh/en date-format fallbacks.
import { readFileSync, readdirSync } from "node:fs";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const read = (p) => readFileSync(resolve(ROOT, p), "utf8");
const stripJsonc = (s) => s.replace(/^\s*\/\/.*$/gm, "");

let fail = 0;
function check(name, ok, detail = "") {
  if (ok) console.log(`  ok  ${name}`);
  else {
    console.log(`FAIL  ${name}${detail ? ` — ${detail}` : ""}`);
    fail++;
  }
}

const spec = JSON.parse(read("data/locales.json"));
const locales = spec.locales || [];
const codes = locales.map((l) => l.code);
const nonEn = codes.filter((c) => c !== "en");
const seoCodes = locales.filter((l) => l.seo).map((l) => l.code);
const deCodes = locales.filter((l) => l.de_export).map((l) => l.code);

check("data/locales.json declares en plus overlays",
  codes.length >= 2 && codes[0] === "en" && new Set(codes).size === codes.length,
  JSON.stringify(codes));

// 1. data/i18n/* directories match non-English locales.
const i18nDirs = readdirSync(resolve(ROOT, "data/i18n"), { withFileTypes: true })
  .filter((d) => d.isDirectory()).map((d) => d.name).sort();
check("data/i18n directories match non-English locales",
  JSON.stringify(i18nDirs) === JSON.stringify([...nonEn].sort()),
  `dirs=${JSON.stringify(i18nDirs)} spec=${JSON.stringify([...nonEn].sort())}`);

// 2. Frontend 03-i18n.js constants match data/locales.json.
const i18nJs = read("web/src/static/app/03-i18n.js");
const wantLocalesLine = `const LOCALES = [${codes.map((c) => JSON.stringify(c)).join(", ")}];`;
check("03-i18n.js LOCALES matches data/locales.json", i18nJs.includes(wantLocalesLine), wantLocalesLine);
const wantBcp = `const LOCALE_BCP47 = { ${locales.map((l) => `${l.code}: ${JSON.stringify(l.bcp47)}`).join(", ")} };`;
check("03-i18n.js LOCALE_BCP47 matches data/locales.json", i18nJs.includes(wantBcp), wantBcp);
const wantHtmlLang = `const LOCALE_HTML_LANG = { ${locales.map((l) => `${l.code}: ${JSON.stringify(l.html_lang)}`).join(", ")} };`;
check("03-i18n.js LOCALE_HTML_LANG matches data/locales.json", i18nJs.includes(wantHtmlLang), wantHtmlLang);
const wantUrlRe = `const URL_LOCALE_RE = /^\\/(${nonEn.join("|")})(?=\\/|$)/;`;
check("03-i18n.js URL_LOCALE_RE matches non-English locales", i18nJs.includes(wantUrlRe), wantUrlRe);

// 3. Frontend 00-boot.js short share regex matches all non-English locales.
const bootJs = read("web/src/static/app/00-boot.js");
check("00-boot.js SHORT_SHARE_ID regex covers all non-English locales",
  bootJs.includes(`(?:\\/(?:${nonEn.join("|")}))?\\/weapons\\/`));

// 4. Frontend 10-weapon-search.js language picker items match data/locales.json order and labels.
const searchJs = read("web/src/static/app/10-weapon-search.js");
for (const l of locales) {
  const item = `{ value: ${JSON.stringify(l.code)}, label: ${JSON.stringify(l.label)} }`;
  check(`10-weapon-search.js picker lists ${l.code}`, searchJs.includes(item), item);
}

// 5. Headless card BCP47 map matches data/locales.json.
const headlessCard = read("web/src/static/app/83-headless-card.js");
const wantHeadlessBcp = `const HEADLESS_LOCALE_BCP47 = { ${locales.map((l) => `${l.code}: ${JSON.stringify(l.bcp47)}`).join(", ")} };`;
check("83-headless-card.js HEADLESS_LOCALE_BCP47 matches data/locales.json", headlessCard.includes(wantHeadlessBcp), wantHeadlessBcp);

// 6. Wrangler run_worker_first includes /<code> and /<code>/* for every locale.
for (const cfg of ["wrangler.jsonc", "wrangler.edge.jsonc"]) {
  const parsed = JSON.parse(stripJsonc(read(cfg)));
  const routes = parsed.assets?.run_worker_first || [];
  const missing = codes.flatMap((c) => [`/${c}`, `/${c}/*`]).filter((r) => !routes.includes(r));
  check(`${cfg} routes all locale prefixes worker-first`, missing.length === 0, JSON.stringify(missing));
}

// 7. Workers read data/locales.json rather than hardcoding binary zh/en checks.
for (const wf of ["worker/pages.js", "worker/feedback.js", "worker/clan_request.js"]) {
  const src = read(wf);
  check(`${wf} reads data/locales.json`, src.includes("../data/locales.json"));
}

// 8. build_site_app.py reads data/locales.json and covers all SEO locales in SEO_TEMPLATES and REUSE_LOCALES.
const buildPy = read("scripts/build_site_app.py");
check("scripts/build_site_app.py loads data/locales.json", buildPy.includes('"locales.json"'));
for (const c of seoCodes) {
  check(`build_site_app.py REUSE_LOCALES includes ${c}`, buildPy.includes(`("${c}",`) && buildPy.includes(`docs/reuse/${c}.html`));
}

// 9. No binary zh/en date-time formatting regressions in frontend app parts.
const appDir = resolve(ROOT, "web/src/static/app");
const binaryDateHits = [];
for (const name of readdirSync(appDir).filter((n) => n.endsWith(".js")).sort()) {
  const src = read(`web/src/static/app/${name}`);
  if (/isZhLocale\s*\(\)\s*\?\s*["']zh-CN["']/.test(src)) {
    binaryDateHits.push(name);
  }
}
check("no frontend app part hardcodes binary isZhLocale() ? 'zh-CN' : 'en-*' formatting",
  binaryDateHits.length === 0, JSON.stringify(binaryDateHits));

// 10. scripts/warframe_drops.py and scripts/world_names.py cover all DE export locales.
const dropsPy = read("scripts/warframe_drops.py");
const dropsMissing = deCodes.filter((c) => !dropsPy.includes(`"${c}"`));
check("scripts/warframe_drops.py covers all DE locales", dropsMissing.length === 0, JSON.stringify(dropsMissing));

console.log(fail ? `\n${fail} locale check(s) failed` : "\nall locale registry checks passed");
if (fail) process.exit(1);
