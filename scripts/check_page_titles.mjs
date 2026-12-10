// SPDX-License-Identifier: AGPL-3.0-or-later
// EVERY LANGUAGE HAS ITS OWN SEO URL AND NATIVE TITLE, LINKED BY HREFLANG.
//
// English lives at the canonical root with clean English titles; the seven
// localized prefixes (/zh, /tc, /ja, /ko, /pt, /es, /ru) are edge-rewritten by
// `worker/pages.js` from `site/seo-i18n.json`. docs/UI.md §Page titles.
//
//   node scripts/check_page_titles.mjs
import { readFileSync } from "node:fs";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { openApp } from "./cdp.mjs";
import { localizeHtml } from "../worker/pages.js";

const SITE = resolve(dirname(fileURLToPath(import.meta.url)), "..", "site");
const page = (p) => readFileSync(resolve(SITE, p), "utf8");
const titleOf = (html) => ((html.match(/<title>([^<]*)<\/title>/) || [])[1] || "")
  .replace(/&amp;/g, "&");
const HAN = /[一-鿿]/;
const HREFLANGS = ["en", "zh-Hans", "zh-Hant", "ja", "ko", "pt", "es", "ru", "x-default"];
// The pages a search finds or a reader pastes, and the <h1> count each owes:
// /compute and /contributors draw theirs in the app.
const SERVED = { "index.html": 1, "weapons/index.html": 1, "weapons/Torid/index.html": 1,
  "warframes/Valkyr/index.html": 1, "companions/Diriga/index.html": 1,
  "support/index.html": 1, "download/index.html": 1, "operator/index.html": 1,
  "utility/fissures/index.html": 1, "utility/arbitrations/index.html": 1,
  "utility/dictionary/index.html": 1, "utility/drops/index.html": 1, "benchmark/index.html": 1, "compute/index.html": 0, "contributors/index.html": 0 };

const app = await openApp({ boot: 14000 });
for (const [file, h1s] of Object.entries(SERVED)) {
  const html = page(file);
  const t = titleOf(html);
  app.check(`${file} has a clean English root title`, t.length > 10 && !HAN.test(t), t);
  app.check(`${file} names the brand`, t.includes("WFSim"), t);
  const og = (html.match(/<meta property="og:title" content="([^"]*)"/) || [])[1] || "";
  app.check(`${file} previews under the same title`, og.replace(/&amp;/g, "&") === t, og);
  app.check(`${file} declares the 9-way hreflang cluster`,
    HREFLANGS.every((h) => html.includes(`hreflang="${h}"`)), file);
  const n = (html.match(/<h1\b/g) || []).length;
  app.check(`${file} has ${h1s} <h1>`, n === h1s, `${n}`);
}
const toridHtml = page("weapons/Torid/index.html");
app.check("Torid JSON-LD carries official localized names across languages",
  toridHtml.includes("托里德") && toridHtml.includes("Торид"));

const seo = JSON.parse(page("seo-i18n.json"));
for (const [lang, htmlLang, expect] of [
  ["zh", "zh-Hans", "托里德 (Torid)"],
  ["tc", "zh-Hant", "托里德 (Torid)"],
  ["ja", "ja", "ビルド"],
  ["ko", "ko", "모딩"],
  ["pt", "pt-BR", "Builds Simulados"],
  ["es", "es", "Builds Simulados"],
  ["ru", "ru", "Торид (Torid)"],
]) {
  const loc = localizeHtml(toridHtml, lang, "/weapons/Torid", null, seo);
  app.check(`edge /${lang}/weapons/Torid sets native title, html lang, canonical and routeLang`,
    loc.includes(`<html lang="${htmlLang}">`) &&
    titleOf(loc).includes(expect) &&
    loc.includes(`<link rel="canonical" href="https://wfsim.app/${lang}/weapons/Torid" />`) &&
    loc.includes(`window.__wfsimRouteLang="${lang}"`),
    titleOf(loc));
}
const rivenLoc = localizeHtml(toridHtml, "en", "/weapons/Torid", "riven-analyst", seo);
app.check("edge /weapons/Torid/riven-analyst sets module title and canonical",
  titleOf(rivenLoc).includes("Riven Analyst") &&
  rivenLoc.includes(`<link rel="canonical" href="https://wfsim.app/weapons/Torid/riven-analyst" />`),
  titleOf(rivenLoc));

// THE APP KEEPS THE SERVED TITLE WHEN LANG MATCHES, then takes the shape on every page after.
await app.load("/weapons/Torid", 14000);
const got = await app.evaluate(`(async () => {
  const sleep = (ms) => new Promise(r => setTimeout(r, ms));
  const first = document.title;
  history.pushState({}, '', '/weapons/Torid/simulator'); route(); await sleep(1500);
  const sim = document.title;
  history.pushState({}, '', '/compute'); route(); await sleep(1500);
  const compute = document.title;
  history.pushState({}, '', '/weapons/Torid'); route(); await sleep(1500);
  return { first, sim, compute, back: document.title };
})()`);
const served = titleOf(toridHtml);
app.check("the served page keeps its served title", got.first === served, got.first);
app.check("a page reached in the app takes the shape", /^(Torid|托里德) · .+ — .+ \| WFSim$/.test(got.sim), got.sim);
app.check("an app page is titled, not blank", /^\S.* \| WFSim$/.test(got.compute), got.compute);
app.check("coming back is a page reached in the app", got.back !== served && got.back.endsWith(" | WFSim"), got.back);
const localized = await app.evaluate(`(() => {
  history.pushState({}, "", "/zh/weapons/Torid/builder");
  nav("/weapons/Torid/simulator?seed=1#view");
  return [location.pathname + location.search + location.hash,
    localizedAppPath("/ja/compute"), localizedAppPath("/api/meta"), localizedAppPath("//example.org/path")];
})()`);
app.check("SPA navigation retains the language and URL suffix, and leaves explicit locales, API and external URLs intact",
  JSON.stringify(localized) === JSON.stringify(["/zh/weapons/Torid/simulator?seed=1#view", "/ja/compute", "/api/meta", "//example.org/path"]),
  JSON.stringify(localized));
await app.finish("every language URL has its native title and hreflang cluster");
