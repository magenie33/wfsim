// Verify /mechanics across all 8 languages: static HTML, markdown twins,
// SEO/GEO/JSON-LD, 9-way hreflang, calculators, PNG diagram export, citation
// controls, weapon auto-links, and English fallback without a full WASM build.
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, rmSync } from "node:fs";
import { runInNewContext } from "node:vm";
import { webcrypto } from "node:crypto";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const OUT = resolve(ROOT, "target/mechanics-check");
const SITE = "https://wfsim.app";
const py = process.platform === "win32" ? "python" : "python3";
function pickRunner() {
  try {
    execFileSync(py, ["-c", "import yaml, PIL"], { stdio: "ignore" });
    return { cmd: py, prefix: [] };
  } catch {
    return { cmd: "uv", prefix: ["run", "--with", "pyyaml", "--with", "pillow", "python"] };
  }
}
const runner = pickRunner();

let failed = 0;
const check = (name, ok, detail = "") => {
  console.log(`${ok ? "  ok" : "FAIL"}  ${name}${ok ? "" : `  — ${String(detail).slice(0, 260)}`}`);
  if (!ok) failed++;
};

rmSync(OUT, { recursive: true, force: true });
execFileSync(runner.cmd, [...runner.prefix, resolve(ROOT, "scripts/mechanics_site.py"), "--out", OUT], {
  cwd: ROOT,
  stdio: "inherit",
});

// Ask build_site_app for the authoritative set of roster weapon paths.
const validPaths = new Set(JSON.parse(execFileSync(
  runner.cmd,
  [...runner.prefix, "-c",
    "import json, sys; sys.path.insert(0, 'scripts'); import build_site_app as b; " +
    "print(json.dumps(sorted({b.wiki_path(s) for s in b.roster()})))"],
  { cwd: ROOT, encoding: "utf8" },
)));

const slugs = ["beam-weapons", "magnetic-electricity", "extra-hits", "special-multishot"];
const langs = [
  { code: "en", hreflang: "en", arsenal: ">Arsenal</a>" },
  { code: "zh", hreflang: "zh-Hans", arsenal: ">军械库</a>" },
  { code: "tc", hreflang: "zh-Hant", arsenal: ">軍械庫</a>" },
  { code: "ja", hreflang: "ja", arsenal: ">アーセナル</a>" },
  { code: "ko", hreflang: "ko", arsenal: ">무기고</a>" },
  { code: "pt", hreflang: "pt", arsenal: ">Arsenal</a>" },
  { code: "es", hreflang: "es", arsenal: ">Arsenal</a>" },
  { code: "ru", hreflang: "ru", arsenal: ">Арсенал</a>" },
];
const routes = [];
for (const l of langs) {
  const pref = l.code === "en" ? "/mechanics" : `/${l.code}/mechanics`;
  routes.push({ route: pref, lang: l, slug: null });
  for (const s of slugs) routes.push({ route: `${pref}/${s}`, lang: l, slug: s });
}

for (const { route, lang, slug } of routes) {
  const htmlPath = resolve(OUT, route.slice(1), "index.html");
  const mdPath = resolve(OUT, `${route.slice(1)}.md`);
  check(`${route}: HTML and .md twin exist`, existsSync(htmlPath) && existsSync(mdPath));
  if (!existsSync(htmlPath) || !existsSync(mdPath)) continue;

  const html = readFileSync(htmlPath, "utf8");
  const md = readFileSync(mdPath, "utf8");
  check(`${route}: canonical & alternate markdown link`,
    html.includes(`<link rel="canonical" href="${SITE}${route}">`) &&
    html.includes(`<link rel="alternate" type="text/markdown" href="${route}.md">`));

  check(`${route}: first-party article view uses the page language and a bounded subject`,
    html.includes(`src="/article-usage.js" data-lang="${lang.code}" data-route="mechanics" data-view="${slug ? "mechanics_" + slug.replaceAll("-", "_") : "mechanics"}"`)
    && html.includes('href="/support#usage"'));
  const ogm = html.match(/<meta property="og:image" content="https:\/\/wfsim\.app\/(og\/mechanics[^"]*\.png)">/);
  check(`${route}: dedicated 1200x630 OG share card generated`,
    !!ogm && existsSync(resolve(OUT, ogm[1])) && html.includes('<meta name="twitter:card" content="summary_large_image">'),
    ogm ? ogm[1] : "no og:image card");

  const enAlt = slug ? `/mechanics/${slug}` : "/mechanics";
  const allHreflang = langs.every((al) => {
    const p = al.code === "en" ? enAlt : (slug ? `/${al.code}/mechanics/${slug}` : `/${al.code}/mechanics`);
    return html.includes(`hreflang="${al.hreflang}" href="${SITE}${p}"`);
  }) && html.includes(`hreflang="x-default" href="${SITE}${enAlt}"`);
  check(`${route}: 9-way hreflang cluster (8 langs + x-default)`, allHreflang);

  const switchRoutes = JSON.parse(html.match(/var routes=(\{[^;]+\});/)?.[1] || "{}");
  check(`${route}: switching language keeps the same article`, langs.every(l => {
    const prefix = l.code === "en" ? "" : "/" + l.code;
    return switchRoutes[l.code] === prefix + "/mechanics" + (slug ? "/" + slug : "");
  }));
  check(`${route}: unified site topbar, community/settings menus, and 8-lang switcher`,
    html.includes('id="menu-toggle"') &&
    html.includes('id="topmenu"') &&
    html.includes('class="topnav"') &&
    html.includes('class="tnav sel"') &&
    html.includes(lang.arsenal) &&
    html.includes('id="community-toggle"') &&
    html.includes('id="tbmore-toggle"') &&
    html.includes('id="lang-select"') &&
    html.includes('id="theme-toggle"') &&
    html.includes('id="clan-copy"') &&
    html.includes('WFSim#582') &&
    html.includes('wfsim-lang'));

  // Validate all JSON-LD blocks parse cleanly.
  const lds = [...html.matchAll(/<script type="application\/ld\+json">([\s\S]*?)<\/script>/g)]
    .map((m) => JSON.parse(m[1]));
  const types = new Set(lds.map((x) => x["@type"]));
  if (!slug) {
    check(`${route}: CollectionPage + BreadcrumbList JSON-LD`,
      types.has("CollectionPage") && types.has("BreadcrumbList"), [...types]);
  } else {
    const tech = lds.find((x) => x["@type"] === "TechArticle");
    const faq = lds.find((x) => x["@type"] === "FAQPage");
    check(`${route}: TechArticle (license + mentions) + BreadcrumbList + 5-Q&A FAQPage`,
      !!tech && tech.license === `${SITE}/reuse` && tech.isAccessibleForFree === true &&
      Array.isArray(tech.mentions) && tech.mentions.length > 0 &&
      types.has("BreadcrumbList") && !!faq && Array.isArray(faq.mainEntity) && faq.mainEntity.length >= 5,
      [...types]);
  }

  // Every auto-linked weapon in HTML & markdown twin must exist in roster.
  const htmlLinks = [...html.matchAll(/<a class="wlink" href="([^"]+)">/g)].map((m) => m[1]);
  const badHtml = htmlLinks.filter((h) => !validPaths.has(h));
  const mdLinks = [...md.matchAll(/\]\(https:\/\/wfsim\.app(\/weapons\/[^)\s]+)\)/g)].map((m) => m[1]);
  const badMd = mdLinks.filter((h) => !validPaths.has(h));
  check(`${route}: all auto-linked weapons exist in roster (${htmlLinks.length} HTML / ${mdLinks.length} MD)`,
    badHtml.length === 0 && badMd.length === 0, `badHtml=${badHtml.slice(0, 5)} badMd=${badMd.slice(0, 5)}`);

  // Every weapon link renders its same-origin inline icon from /img/*.webp.
  if (htmlLinks.length > 0) {
    const icons = [...html.matchAll(/<img class="wicon" src="(\/img\/[^"]+\.webp)"/g)].map((m) => m[1]);
    const missingImg = icons.filter((src) => !existsSync(resolve(OUT, src.slice(1))));
    check(`${route}: weapon icons present & same-origin (${icons.length} icons)`,
      icons.length >= htmlLinks.length && missingImg.length === 0,
      `icons=${icons.length} links=${htmlLinks.length} missing=${missingImg.slice(0, 5)}`);
  }

  if (slug) {
    const badTokens = [":::", "{#", "$$", "\\text{", "\\sum", "\\underbrace", "&lt;br", "配卡", "mech-build", "[!BUILD]"].filter((tok) => html.includes(tok));
    check(`${route}: zero leaked directives, raw LaTeX, {#id}, build callouts, or deprecated wording`,
      badTokens.length === 0 && !/\$[A-Za-z\\]/.test(html), badTokens.join(", "));
    const srcPath = resolve(ROOT, "docs/mechanics", lang.code, `${slug}.md`);
    if (existsSync(srcPath)) {
      const src = readFileSync(srcPath, "utf8");
      check(`${route}: source markdown omits [!BUILD] advice callouts`, !src.includes("[!BUILD]"));
    }
    check(`${route}: has Save PNG diagram button, Cite & Reuse box, Related Mechanics, and #key-formulas table`,
      html.includes("data-save-svg=") &&
      html.includes('class="mech-cite"') &&
      html.includes('class="mech-related"') &&
      /<h2 id="key-formulas">[^<]+<a[^>]*>#<\/a><\/h2>\s*<div class="mech-table-wrap"><table class="mech-table">/.test(html));
  }
}

// Confirm key weapons & slot-specific kitguns are linked on both EN and ZH articles.
const beamEn = readFileSync(resolve(OUT, "mechanics/beam-weapons/index.html"), "utf8");
const beamZh = readFileSync(resolve(OUT, "zh/mechanics/beam-weapons/index.html"), "utf8");
const magEn = readFileSync(resolve(OUT, "mechanics/magnetic-electricity/index.html"), "utf8");
const magZh = readFileSync(resolve(OUT, "zh/mechanics/magnetic-electricity/index.html"), "utf8");
const ehEn = readFileSync(resolve(OUT, "mechanics/extra-hits/index.html"), "utf8");
const ehZh = readFileSync(resolve(OUT, "zh/mechanics/extra-hits/index.html"), "utf8");
const msEn = readFileSync(resolve(OUT, "mechanics/special-multishot/index.html"), "utf8");
const msZh = readFileSync(resolve(OUT, "zh/mechanics/special-multishot/index.html"), "utf8");

for (const [label, doc, expected] of [
  ["EN beam weapons", beamEn, ["/weapons/Torid", "/weapons/Phantasma_Prime", "/weapons/Kuva_Nukor", "/weapons/gaze_primary", "/weapons/gaze_secondary", "/weapons/vermisplicer_primary", "/weapons/vermisplicer_secondary"]],
  ["ZH beam weapons", beamZh, ["/weapons/Torid", "/weapons/Phantasma_Prime", "/weapons/Kuva_Nukor", "/weapons/gaze_primary", "/weapons/gaze_secondary", "/weapons/vermisplicer_primary", "/weapons/vermisplicer_secondary"]],
  ["EN magnetic/electricity", magEn, ["/weapons/Laetum", "/weapons/Kuva_Nukor", "/weapons/Lanka", "/weapons/Glaive_Prime", "/weapons/Torid", "/weapons/Vectis_Prime", "/weapons/Nataruk"]],
  ["ZH magnetic/electricity", magZh, ["/weapons/Laetum", "/weapons/Kuva_Nukor", "/weapons/Lanka", "/weapons/Glaive_Prime", "/weapons/Torid", "/weapons/Vectis_Prime", "/weapons/Nataruk"]],
  ["EN extra hits", ehEn, ["/weapons/Akarius_Prime", "/weapons/Laetum", "/weapons/Felarx", "/weapons/Phenmor", "/weapons/Komorex", "/weapons/Glaive_Prime", "/weapons/Hystrix_Prime", "/weapons/Nataruk"]],
  ["ZH extra hits", ehZh, ["/weapons/Akarius_Prime", "/weapons/Laetum", "/weapons/Felarx", "/weapons/Phenmor", "/weapons/Komorex", "/weapons/Glaive_Prime", "/weapons/Hystrix_Prime", "/weapons/Nataruk"]],
  ["EN special multishot", msEn, ["/weapons/Latron_Prime", "/weapons/Latron_Wraith", "/weapons/Tenet_Detron", "/weapons/Kuva_Grattler", "/weapons/Grattler", "/weapons/Arbucep", "/weapons/Vondar", "/weapons/Zylok_Prime", "/weapons/Braton_Prime", "/weapons/Grimoire"]],
  ["ZH special multishot", msZh, ["/weapons/Latron_Prime", "/weapons/Latron_Wraith", "/weapons/Tenet_Detron", "/weapons/Kuva_Grattler", "/weapons/Grattler", "/weapons/Arbucep", "/weapons/Vondar", "/weapons/Zylok_Prime", "/weapons/Braton_Prime", "/weapons/Grimoire"]],
]) {
  const missing = expected.filter((href) => !doc.includes(`href="${href}"`));
  check(`${label}: key weapons linked`, missing.length === 0, missing.join(", "));
}

check("all 4 articles embed interactive calculators across all 8 languages",
  langs.every((l) => {
    const p = l.code === "en" ? "mechanics" : `${l.code}/mechanics`;
    return readFileSync(resolve(OUT, p, "beam-weapons/index.html"), "utf8").includes('id="beam-calculator"') &&
      readFileSync(resolve(OUT, p, "magnetic-electricity/index.html"), "utf8").includes('id="magnetic-calculator"') &&
      readFileSync(resolve(OUT, p, "extra-hits/index.html"), "utf8").includes('id="extra-hit-calculator"') &&
      readFileSync(resolve(OUT, p, "special-multishot/index.html"), "utf8").includes('id="multishot-calculator"');
  }));
check("all 32 article pages expose one-click Copy for AI with attribution",
  langs.every((l) => slugs.every((s) => {
    const p = l.code === "en" ? `mechanics/${s}/index.html` : `${l.code}/mechanics/${s}/index.html`;
    return readFileSync(resolve(OUT, p), "utf8").includes("data-copy-ai");
  })));
check("all ZH article titles are pure Chinese without English parentheticals",
  [beamZh, magZh, ehZh, msZh].every((doc) => {
    const m = doc.match(/<h1>([^<]+)<\/h1>/);
    return !!m && !/[A-Za-z]/.test(m[1]);
  }));
check("mobile layout disables sticky floating sidebar",
  [beamEn, beamZh, magEn, magZh, ehEn, ehZh, msEn, msZh].every((doc) => doc.includes("@media(max-width:880px){.mech-layout{grid-template-columns:1fr}.mech-aside{position:static;top:auto;order:0}}")));
check("beam-weapons uses identical permanent semantic anchors across all 8 languages",
  langs.every((l) => {
    const p = l.code === "en" ? "mechanics/beam-weapons/index.html" : `${l.code}/mechanics/beam-weapons/index.html`;
    const doc = readFileSync(resolve(OUT, p), "utf8");
    return ["key-formulas", "ramp-up", "first-tick", "dot-snapshot", "multishot", "formulas", "torid-incarnon"].every((id) => doc.includes(`id="${id}"`));
  }));
check("magnetic-electricity uses identical permanent semantic anchors across all 8 languages",
  langs.every((l) => {
    const p = l.code === "en" ? "mechanics/magnetic-electricity/index.html" : `${l.code}/mechanics/magnetic-electricity/index.html`;
    const doc = readFileSync(resolve(OUT, p), "utf8");
    return ["key-formulas", "electricity-formula", "headshot-anchor", "gas-vs-electricity", "magnetic-break", "weakpoint-tiers"].every((id) => doc.includes(`id="${id}"`));
  }));
check("extra-hits uses identical permanent semantic anchors across all 8 languages",
  langs.every((l) => {
    const p = l.code === "en" ? "mechanics/extra-hits/index.html" : `${l.code}/mechanics/extra-hits/index.html`;
    const doc = readFileSync(resolve(OUT, p), "utf8");
    return ["key-formulas", "overview", "faction-ladder", "status-base", "members", "hidden-ips", "mode-flips", "xatas-whisper", "elemental-ammo", "primary-debilitate", "melee-arcanes", "summary"].every((id) => doc.includes(`id="${id}"`));
  }));
check("special-multishot uses identical permanent semantic anchors across all 8 languages",
  langs.every((l) => {
    const p = l.code === "en" ? "mechanics/special-multishot/index.html" : `${l.code}/mechanics/special-multishot/index.html`;
    const doc = readFileSync(resolve(OUT, p), "utf8");
    return ["key-formulas", "overview", "asymmetric-projectiles", "latron-prime", "tenet-detron", "grattler-family", "vfx-clones", "multishot-to-damage", "no-multishot-aoe", "non-proportional", "runtime-rules", "misconceptions", "summary"].every((id) => doc.includes(`id="${id}"`));
  }));
check("markdown twins across all 8 languages open with source metadata and strip {#id} and ::: directives",
  langs.every((l) => slugs.every((s) => {
    const p = l.code === "en" ? `mechanics/${s}.md` : `${l.code}/mechanics/${s}.md`;
    const md = readFileSync(resolve(OUT, p), "utf8");
    return (md.startsWith("> Source: WFSim") || md.startsWith("> 出处：WFSim")) && !md.includes("{#") && !md.includes(":::");
  })));
check("beam-weapons embeds collapsible full beam index",
  beamEn.includes('id="full-beam-index"') && beamZh.includes('id="full-beam-index"'));
check("magnetic-electricity embeds collapsible full W-tier index (all 5 tiers + melee)",
  [magEn, magZh].every((doc) =>
    doc.includes('id="full-weakness-index"') &&
    doc.includes("W = 0.0") && doc.includes("W = 0.2") && doc.includes("W = 0.4") &&
    doc.includes("W = 0.5") && doc.includes("W = 1.0") && doc.includes("data-melee-sub")));
check("extra-hits embeds collapsible full hidden IPS index",
  ehEn.includes('id="full-extra-hit-index"') && ehZh.includes('id="full-extra-hit-index"') &&
  ehEn.includes("data-eh-even") && ehZh.includes("data-eh-even"));
check("special-multishot embeds collapsible full special multishot index",
  msEn.includes('id="full-multishot-index"') && msZh.includes('id="full-multishot-index"') &&
  msEn.includes("data-ms-vfx") && msZh.includes("data-ms-vfx"));

// Verify all catalog weapon links inside <details> point to valid roster weapons.
for (const [label, doc] of [["EN beam", beamEn], ["ZH beam", beamZh], ["EN mag", magEn], ["ZH mag", magZh], ["EN extra-hits", ehEn], ["ZH extra-hits", ehZh], ["EN special-multishot", msEn], ["ZH special-multishot", msZh]]) {
  const chips = [...doc.matchAll(/class="mech-chip"[^>]*href="([^"]+)"/g)].map((m) => m[1]);
  const bad = chips.filter((h) => !validPaths.has(h));
  check(`${label}: catalog weapon links valid (${chips.length} chips)`, bad.length === 0, bad.slice(0, 5));
}

// Verify guaranteed English fallback when a locale translation file is missing.
const fallbackOk = execFileSync(
  runner.cmd,
  [...runner.prefix, "-c",
    "import pathlib, tempfile, sys; sys.path.insert(0, 'scripts'); " +
    "import build_site_app as b, mechanics_site as m; " +
    "orig = m.load_catalog; " +
    "cat = orig(pathlib.Path('.')); " +
    "cat['articles'] = [dict(cat['articles'][0], slug='beam-weapons-fallback-test', zh={}, tc={}, ja={}, ko={}, pt={}, es={}, ru={})]; " +
    "m.load_catalog = lambda _r: cat; " +
    "out = pathlib.Path(tempfile.mkdtemp(prefix='wfsim-fb-')); " +
    "urls, _ = m.ship_mechanics(pathlib.Path('.'), out, 'https://wfsim.app', '/style.css', b.roster(), b.wiki_path, lambda p, t: (p.parent.mkdir(parents=True, exist_ok=True), p.write_text(t, encoding='utf-8'))); " +
    "zh_html = (out / 'zh/mechanics/beam-weapons-fallback-test/index.html').read_text(encoding='utf-8'); " +
    "ok = ('class=\"mech-fallback\"' in zh_html) and ('<link rel=\"canonical\" href=\"https://wfsim.app/mechanics/beam-weapons-fallback-test\">' in zh_html) and ('https://wfsim.app/zh/mechanics/beam-weapons-fallback-test' not in urls) and ('https://wfsim.app/mechanics/beam-weapons-fallback-test' in urls); " +
    "import shutil; shutil.rmtree(out, ignore_errors=True); " +
    "print('OK' if ok else 'FAIL')"],
  { cwd: ROOT, encoding: "utf8" },
).trim() === "OK";
check("untranslated locale article automatically falls back to English with canonical EN link", fallbackOk);

// Execute the generated collector and the app with the same origin storage.
const collector = readFileSync(resolve(OUT, "article-usage.js"), "utf8");
const common = readFileSync(resolve(ROOT, "web/src/static/app/07-usage.js"), "utf8").split("// ---- Application instrumentation")[0];
const store = new Map(), points = [];
const visit = ({host="wfsim.app", lang="zh", visible=true, prerender=false, redirect=false, navigator={}} = {}) => {
  const document = Object.assign(new EventTarget(), {
    currentScript: {dataset:{lang,release:"fixture",route:"mechanics",view:"mechanics_beam_weapons"}},
    visibilityState:visible ? "visible" : "hidden", prerendering:prerender,
    documentElement:{hasAttribute:() => redirect},
  });
  const env = {document, navigator, window:{}, crypto:webcrypto,
    location:{hostname:host,origin:"https://"+host,pathname:"/"+lang+"/mechanics/beam-weapons"},
    localStorage:{getItem:k=>store.get(k) ?? null,setItem:(k,v)=>store.set(k,v)},
    fetch:(path,init)=>{points.push({path,...JSON.parse(init.body)});return Promise.resolve();}};
  runInNewContext(collector,env);
  return {env,document};
};
visit({navigator:{globalPrivacyControl:true}});
visit({navigator:{doNotTrack:"1"}});
visit({host:"localhost"}); visit({redirect:true});
store.set("wfsim-usage-off","1"); visit(); store.delete("wfsim-usage-off");
check("privacy signals, preview hosts and language redirects create no visitor", !points.length && !store.size);
const delayed = visit({visible:false,prerender:true});
check("a prerendered article waits for a real view", !points.length && !store.size);
delayed.document.prerendering=false; delayed.document.dispatchEvent(new Event("prerenderingchange"));
delayed.document.visibilityState="visible"; delayed.document.dispatchEvent(new Event("visibilitychange"));
delayed.document.dispatchEvent(new Event("visibilitychange"));
check("one visible article sends one valid same-origin web view", points.length===1 && points[0].path==="/api/e"
  && points[0].e==="app.view" && points[0].shell==="web" && points[0].lang==="zh" && points[0].release==="fixture"
  && points[0].route==="mechanics" && points[0].subject==="mechanics_beam_weapons" && /^[a-f0-9]{32}$/.test(points[0].cid));
const appEnv=visit({lang:"ja"}).env;
runInNewContext(common+'\nusageSend("app.boot","direct",100);', {...appEnv,LANG:"ja",RELEASE_ID:"fixture"});
check("an article, its translation and the calculator share one browser ID",
  points.length===3 && new Set(points.map(p=>p.cid)).size===1 && points[2].e==="app.boot");
console.log(failed ? `\n${failed} failed` : "\nmechanics static pages, markdown twins, SEO metadata, and weapon links PASS");
process.exit(failed ? 1 : 0);
