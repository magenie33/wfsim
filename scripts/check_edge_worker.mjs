// THE TWO WORKERS SERVE ONE SITE (docs/WASM.md §"Two workers"), offline.
// wrangler.edge.jsonc's assets block is wrangler.jsonc's, the edge is never
// placed and binds the worker the other config names, and `edgeServe` answers
// the site's files without the backend while passing on everything else.
import { readFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { edgeServe, localizeHtml, SHORT_SHARE_PATH } from "../worker/pages.js";
import edge from "../worker/edge.js";
import { websiteRequest } from "../worker/website_proxy.js";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
execFileSync(process.platform === "win32" ? "python" : "python3", [resolve(ROOT, "scripts/check_ship_workers.py")],
  { cwd: ROOT, stdio: "inherit" });
let failed = 0;
const check = (name, ok, detail = "") => {
  console.log(`${ok ? "  ok" : "FAIL"}  ${name}${ok ? "" : `  — ${String(detail).slice(0, 300)}`}`);
  if (!ok) failed++;
};

/// JSONC as JSON: a `//` outside a string starts a comment.
function jsonc(file) {
  const text = readFileSync(resolve(ROOT, file), "utf8");
  let out = "", str = false;
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (str) {
      out += c;
      if (c === "\\") out += text[++i];
      else if (c === '"') str = false;
    } else if (c === '"') { str = true; out += c; }
    else if (c === "/" && text[i + 1] === "/") { while (i < text.length && text[i] !== "\n") i++; out += "\n"; }
    else out += c;
  }
  return JSON.parse(out);
}

const back = jsonc("wrangler.jsonc");
const front = jsonc("wrangler.edge.jsonc");
check("the edge serves the same assets, routed the same way",
  JSON.stringify(front.assets) === JSON.stringify(back.assets),
  `${JSON.stringify(front.assets)} against ${JSON.stringify(back.assets)}`);
check("mechanics and reuse routes run worker first for Accept: text/markdown and canonical Link headers",
  ["/mechanics", "/mechanics/*", "/mechanics.md", "/reuse", "/reuse/*", "/reuse.md"].every((r) => (front.assets.run_worker_first || []).includes(r)),
  JSON.stringify(front.assets.run_worker_first));
check("cdn.wfsim.app public R2 routes run worker first before SPA fallback",
  ["/board/*", "/board.meta.json", "/work.json", "/demand.json", "/stats.json", "/stats/*", "/archives/*"]
    .every((r) => (front.assets.run_worker_first || []).includes(r)),
  JSON.stringify(front.assets.run_worker_first));
check("the edge is not placed", !front.placement, JSON.stringify(front.placement));
const binding = (front.services || []).find((s) => s.binding === "BACKEND");
check("the edge passes on to the worker wrangler.jsonc deploys", binding && binding.service === back.name,
  JSON.stringify(front.services));
check("…which is the one placed near its database", back.placement && back.placement.mode === "smart",
  JSON.stringify(back.placement));
check("the two agree on the runtime", front.compatibility_date === back.compatibility_date,
  `${front.compatibility_date} against ${back.compatibility_date}`);

// A FAKE ASSET LAYER: a known file is itself, anything else is the SPA's html.
const FILES = {
  "/index.md": "text/markdown",
  "/zh/method.md": "text/markdown",
  "/reuse.md": "text/markdown",
  "/zh/reuse.md": "text/markdown",
  "/ja/reuse.md": "text/markdown",
  "/mechanics.md": "text/markdown",
  "/zh/mechanics/beam-weapons.md": "text/markdown",
  "/ja/mechanics/beam-weapons.md": "text/markdown",
  "/tc/mechanics/beam-weapons.md": "text/markdown",
  "/pkg/live.wasm": "application/wasm",
  "/": "text/html",
  "/reuse": "text/html",
  "/zh/reuse": "text/html",
  "/ja/reuse": "text/html",
  "/mechanics": "text/html",
  "/zh/mechanics/beam-weapons": "text/html",
  "/ja/mechanics/beam-weapons": "text/html",
  "/tc/mechanics/beam-weapons": "text/html",
};
const assets = {
  async fetch(req) {
    const p = new URL(req.url).pathname;
    const type = FILES[p] || "text/html";
    return new Response(p, { status: 200, headers: { "content-type": type } });
  },
};
const asked = [];
const env = { ASSETS: assets, BACKEND: { async fetch(req) { asked.push(new URL(req.url).pathname); return new Response("backend"); } } };
const get = (path, headers = {}) => new Request(`https://wfsim.app${path}`, { headers });

const home = await edgeServe(get("/"), env);
check("the home page is the edge's, with its twin named",
  home && home.status === 200 && (home.headers.get("link") || "").includes("/index.md"), home && home.headers.get("link"));
const md = await edgeServe(get("/", { accept: "text/markdown" }), env);
check("…and its twin to a reader that asks for markdown",
  md && (md.headers.get("content-type") || "").startsWith("text/markdown"), md && md.headers.get("content-type"));
const mechHtml = await edgeServe(get("/mechanics"), env);
check("mechanics index is served at the edge with its markdown twin named",
  mechHtml && mechHtml.status === 200 && (mechHtml.headers.get("link") || "").includes("/mechanics.md"),
  mechHtml && mechHtml.headers.get("link"));
const mechZhMd = await edgeServe(get("/zh/mechanics/beam-weapons", { accept: "text/markdown" }), env);
check("mechanics article serves its markdown twin on Accept: text/markdown",
  mechZhMd && (mechZhMd.headers.get("content-type") || "").startsWith("text/markdown"),
  mechZhMd && mechZhMd.headers.get("content-type"));
const mechCanon = await edgeServe(get("/zh/mechanics/beam-weapons.md"), env);
check("direct mechanics .md twin declares UTF-8 and names the HTML page as canonical",
  mechCanon
    && (mechCanon.headers.get("content-type") || "").toLowerCase().includes("charset=utf-8")
    && (mechCanon.headers.get("link") || "").includes("https://wfsim.app/zh/mechanics/beam-weapons"),
  `${mechCanon && mechCanon.headers.get("content-type")} | ${mechCanon && mechCanon.headers.get("link")}`);
const mechJaMd = await edgeServe(get("/ja/mechanics/beam-weapons", { accept: "text/markdown" }), env);
check("localized /ja/mechanics article serves its markdown twin on Accept: text/markdown",
  mechJaMd && (mechJaMd.headers.get("content-type") || "").startsWith("text/markdown"),
  mechJaMd && mechJaMd.headers.get("content-type"));
const mechTcCanon = await edgeServe(get("/tc/mechanics/beam-weapons.md"), env);
check("direct /tc/mechanics .md twin names the HTML page as canonical",
  mechTcCanon && (mechTcCanon.headers.get("link") || "").includes("https://wfsim.app/tc/mechanics/beam-weapons"),
  mechTcCanon && mechTcCanon.headers.get("link"));
for (const lang of ["zh", "tc", "ja", "ko", "pt", "es", "ru"]) {
  for (const suffix of ["", ".md", "/beam-weapons", "/beam-weapons.md"]) {
    const dst = "/" + lang + "/mechanics" + suffix;
    const response = await edgeServe(get("/mechanics/" + lang + suffix + "?from=wiki"), env);
    check("legacy mechanics URL redirects to " + dst, response?.status === 308 &&
      response.headers.get("location") === "https://wfsim.app" + dst + "?from=wiki");
  }
  const route = "/" + lang + "/mechanics/beam-weapons";
  const legacyHead = await edgeServe(new Request("https://wfsim.app/mechanics/" + lang + "/beam-weapons/index.html?src=old", { method: "HEAD" }), env);
  check("legacy index.html HEAD keeps its language and query", legacyHead.status === 308 &&
    legacyHead.headers.get("location") === "https://wfsim.app" + route + "?src=old");
  const slash = await edgeServe(get(route + "/"), env);
  check("localized article trailing slash points to its canonical URL", slash.status === 308 &&
    slash.headers.get("location") === "https://wfsim.app" + route);
  const html = await edgeServe(get(route), env);
  check("localized mechanics serves its own HTML file at " + route, html && await html.text() === route);
}
const methodRedirect = await edgeServe(get("/method/zh.md?from=docs"), env);
check("the old method twin redirects to its prefixed URL", methodRedirect.status === 308 &&
  methodRedirect.headers.get("location") === "https://wfsim.app/zh/method.md?from=docs");
const methodPage = await edgeServe(get("/zh/method", { accept: "text/markdown" }), env);
check("the translated method serves its own twin", await methodPage.text() === "/zh/method.md");
const reuseHtml = await edgeServe(get("/reuse"), env);
check("reuse policy is served at the edge with its markdown twin named",
  reuseHtml && reuseHtml.status === 200 && (reuseHtml.headers.get("link") || "").includes("/reuse.md"),
  reuseHtml && reuseHtml.headers.get("link"));
const reuseZhHtml = await edgeServe(get("/zh/reuse"), env);
check("localized /zh/reuse serves its own pre-rendered HTML instead of falling back to English",
  reuseZhHtml && reuseZhHtml.status === 200 && await reuseZhHtml.text() === "/zh/reuse");
const reuseJaMd = await edgeServe(get("/ja/reuse", { accept: "text/markdown" }), env);
check("localized /ja/reuse serves its markdown twin on Accept: text/markdown",
  reuseJaMd && (reuseJaMd.headers.get("content-type") || "").startsWith("text/markdown") && await reuseJaMd.text() === "/ja/reuse.md");
const reuseZhCanon = await edgeServe(get("/zh/reuse.md"), env);
check("direct /zh/reuse.md twin names /zh/reuse as canonical",
  reuseZhCanon && (reuseZhCanon.headers.get("link") || "").includes("https://wfsim.app/zh/reuse"),
  reuseZhCanon && reuseZhCanon.headers.get("link"));
const reuseRedirect = await edgeServe(get("/reuse/zh?from=partner"), env);
check("legacy /reuse/zh redirects 308 to /zh/reuse keeping query",
  reuseRedirect?.status === 308 && reuseRedirect.headers.get("location") === "https://wfsim.app/zh/reuse?from=partner");
for (const doc of ["/privacy", "/terms", "/refunds"]) {
  const locLegal = await edgeServe(get("/zh" + doc + "?ref=app"), env);
  check("localized legal route /zh" + doc + " redirects 308 to canonical " + doc,
    locLegal?.status === 308 && locLegal.headers.get("location") === "https://wfsim.app" + doc + "?ref=app");
}
for (const [src, dst] of [
  ["/en", "/"],
  ["/en/", "/"],
  ["/en/reuse?ref=doc", "/reuse?ref=doc"],
  ["/en/weapons/Torid/", "/weapons/Torid"],
]) {
  const r = await edgeServe(get(src), env);
  check("English prefix " + src + " redirects 308 to root " + dst,
    r?.status === 308 && r.headers.get("location") === "https://wfsim.app" + dst);
}
check("/enemies is never mistaken for the /en prefix", (await edgeServe(get("/enemies"), env)) === null);
const wasm = await edgeServe(get("/pkg/live.wasm"), env);
check("a hashed file is the edge's", wasm && wasm.status === 200, wasm && wasm.status);
const gone = await edgeServe(get("/pkg/gone.wasm"), env);
check("a hashed file that is gone is a 404, not the app", gone && gone.status === 404, gone && gone.status);
check("an endpoint is not the edge's", (await edgeServe(get("/api/board/ping"), env)) === null);

const weaponModule = /\(\?<wfsim_weapon_page>[^\n]+\)\/\(([^)]+)\)/.exec(readFileSync(resolve(ROOT, "deploy/website.nginx"), "utf8"));
const clientModules = ["builder", "build-library", "simulator", "optimizer", "rivens", "riven-analyst", "enemies", "benchmark", "card"];
check("the website serves the weapon document at every module address",
  weaponModule?.[1] === clientModules.join("|"));
for (const module of clientModules) {
  const found = await edgeServe(get(`/weapons/Ack_%26_Brunt/${module}?mode=base`), env);
  check(`the ${module} address has its weapon document`, found && await found.text() === "/weapons/Ack_%26_Brunt");
}
const slash = await edgeServe(get("/weapons/Laetum/build-library/"), env);
check("a trailing slash uses the same weapon document", slash && await slash.text() === "/weapons/Laetum");
const post = new Request("https://wfsim.app/weapons/Laetum/build-library", { method: "POST" });
check("the weapon rewrite is for document reads", (await edgeServe(post, env)) === null);
check("short build links still reach their own handler",
  (await edgeServe(get("/weapons/Laetum/s/0123456789"), env)) === null);
check("an unknown weapon module keeps the normal fallback",
  (await edgeServe(get("/weapons/Laetum/no-such-module"), env)) === null);

for (const p of ["/api/board/ping", "/board.meta.json", "/.well-known/api-catalog", "/og/s/abc"]) {
  const r = await edge.fetch(get(p), env);
  check(`${p} goes to the placed worker`, (await r.text()) === "backend" && asked.includes(p), asked.join(" "));
}
const before = asked.length;
await edge.fetch(get("/pkg/live.wasm"), env);
await edge.fetch(get("/weapons/Braton"), env);
check("the page and the engine never do", asked.length === before, asked.slice(before).join(" "));

const localeRoutes = ["/en", "/en/*", "/zh", "/zh/*", "/cn", "/cn/*", "/tc", "/tc/*", "/ja", "/ja/*", "/ko", "/ko/*", "/pt", "/pt/*", "/es", "/es/*", "/ru", "/ru/*"];
check("edge routes /en redirect and all localized SEO prefixes through the worker first",
  localeRoutes.every((r) => (front.assets.run_worker_first || []).includes(r)),
  JSON.stringify(front.assets.run_worker_first));

const seoFixture = {
  locales: {
    zh: { html_lang: "zh-Hans", home_title: "WFSim — 首页", home_desc: "中文描述",
      weapon_title: "{name} 最佳配装 | WFSim", weapon_desc: "{name} 配装计算",
      mod_title: "{name} Mod 属性与规则 | WFSim", mod_desc: "{name} Mod 详情",
      arcane_title: "{name} 赋能效果与规则 | WFSim", arcane_desc: "{name} 赋能详情",
      weapon_modules: { "riven-analyst": "{name} 紫卡分析 | WFSim" },
      pages: { "/mods": ["全部 Mod 图鉴 | WFSim", "Mod 列表"], "/arcanes": ["全部赋能图鉴 | WFSim", "赋能列表"] } },
    cn: { html_lang: "zh-Hans-CN", home_title: "WFSim — 首页", home_desc: "中文描述",
      weapon_title: "{name} 最佳配装 | WFSim", weapon_desc: "{name} 配装计算",
      warframe_title: "{name} 战甲配装 | WFSim", warframe_desc: "{name} 配装计算",
      mod_title: "{name} Mod 属性与规则 | WFSim", mod_desc: "{name} Mod 详情",
      arcane_title: "{name} 赋能效果与规则 | WFSim", arcane_desc: "{name} 赋能详情", pages: {} },
    ja: { html_lang: "ja", home_title: "WFSim — ホーム", home_desc: "日本語説明",
      weapon_title: "{name} ビルド | WFSim", weapon_desc: "{name} 計算",
      mod_title: "{name} Mod 仕様 | WFSim", mod_desc: "{name} Mod 説明",
      arcane_title: "{name} アルケイン仕様 | WFSim", arcane_desc: "{name} アルケイン説明",
      weapon_modules: { "riven-analyst": "{name} Riven分析 | WFSim" }, pages: {} },
  },
  weapons: { Torid: { en: "Torid", zh: "托里德", cn: "爆裂生化炮", ja: "トリード" } },
  warframes: { Mesa: { en: "Mesa", cn: "圣枪弥撒" } },
  companions: {},
  mods: { Serration: { en: "Serration", zh: "膛线", cn: "膛线", ja: "Serration" } },
  arcanes: { Primary_Crux: { en: "Primary Crux", zh: "主要·准星", cn: "主要·准星", ja: "プライマリ クラックス" } },
};
const sampleHtml = '<!doctype html><html lang="en"><head><title>Torid Best Builds | WFSim</title>'
  + '<meta name="description" content="en desc" /><link rel="canonical" href="https://wfsim.app/weapons/Torid" />'
  + '<link rel="alternate" hreflang="en" href="https://wfsim.app/weapons/Torid" />'
  + '<link rel="alternate" hreflang="ja" href="https://wfsim.app/ja/weapons/Torid" />'
  + '<link rel="alternate" hreflang="x-default" href="https://wfsim.app/weapons/Torid" />'
  + '<meta property="og:title" content="Torid Best Builds | WFSim" /><meta property="og:description" content="en desc" />'
  + '<meta property="og:url" content="https://wfsim.app/weapons/Torid" />'
  + '<script type="application/ld+json">{"@type":"WebPage","inLanguage":"en","url":"https://wfsim.app/weapons/Torid"}</script>'
  + '</head><body><h1 id="w-name">Torid</h1><a href="/mechanics/beam-weapons">Beam weapons mechanics</a></body></html>';
const seoEnv = {
  ASSETS: {
    async fetch(req) {
      const p = new URL(req.url).pathname;
      if (p === "/seo-i18n.json") return new Response(JSON.stringify(seoFixture), { status: 200, headers: { "content-type": "application/json" } });
      if (p === "/weapons/Torid.md") return new Response("# Torid\n", { status: 200, headers: { "content-type": "text/markdown" } });
      const html = p === "/warframes/Mesa" ? sampleHtml.replace('id="w-name"', 'id="wf-name"')
        : (p.startsWith("/mods/") || p.startsWith("/arcanes/")) ? sampleHtml.replace('id="w-name"', 'id="ent-name"')
        : sampleHtml;
      return new Response(html, { status: 200, headers: { "content-type": "text/html; charset=utf-8" } });
    },
  },
  BACKEND: env.BACKEND,
};
for (const [path, title, heading] of [
  ["/cn", "WFSim — 首页"],
  ["/cn/weapons/Torid", "爆裂生化炮 (Torid) 最佳配装 | WFSim", '<h1 id="w-name">爆裂生化炮 (Torid)</h1>'],
  ["/cn/warframes/Mesa", "圣枪弥撒 (Mesa) 战甲配装 | WFSim", '<h1 id="wf-name">圣枪弥撒 (Mesa)</h1>'],
  ["/cn/mods/Serration", "膛线 (Serration) Mod 属性与规则 | WFSim", '<h1 id="ent-name">膛线 (Serration)</h1>'],
  ["/cn/arcanes/Primary_Crux", "主要·准星 (Primary Crux) 赋能效果与规则 | WFSim", '<h1 id="ent-name">主要·准星 (Primary Crux)</h1>'],
]) {
  const res = await edgeServe(get(path), seoEnv);
  const html = await res?.text();
  check(path + " uses China server names and shared mechanics links",
    res?.status === 200 && html.includes('<html lang="zh-Hans-CN">') &&
    html.includes("<title>" + title + "</title>") && (!heading || html.includes(heading)) &&
    html.includes('window.__wfsimRouteLang="cn"') && html.includes('href="/zh/mechanics/beam-weapons"'));
}
for (const doc of ["/mechanics", "/mechanics/beam-weapons.md", "/method.md", "/reuse"]) {
  const res = await edgeServe(get("/cn" + doc + "?from=app"), seoEnv);
  check("/cn" + doc + " redirects to the shared article with its query",
    res?.status === 308 && res.headers.get("location") === "https://wfsim.app/zh" + doc + "?from=app");
}
const cnSharePath = "/cn/weapons/Torid/s/AAAAAAAAAA";
check("China server short shares pass through to the backend",
  SHORT_SHARE_PATH.test(cnSharePath) && await edgeServe(get(cnSharePath), seoEnv) === null);
const zhTorid = await edgeServe(get("/zh/weapons/Torid"), seoEnv);
const zhBody = zhTorid && await zhTorid.text();
check("edge /zh/weapons/Torid serves zh-Hans title, canonical, localized H1, JSON-LD, Link headers and localized mechanics links",
  zhTorid?.status === 200 && zhBody.includes('<html lang="zh-Hans">') &&
  zhBody.includes("<title>托里德 (Torid) 最佳配装 | WFSim</title>") &&
  zhBody.includes('<link rel="canonical" href="https://wfsim.app/zh/weapons/Torid" />') &&
  zhBody.includes('<h1 id="w-name">托里德 (Torid)</h1>') &&
  zhBody.includes('"inLanguage":"zh-Hans"') &&
  zhBody.includes('window.__wfsimRouteLang="zh"') &&
  zhBody.includes('href="/zh/mechanics/beam-weapons"') &&
  (zhTorid.headers.get("link") || "").includes("/weapons/Torid.md") &&
  (zhTorid.headers.get("vary") || "").includes("Accept"),
  `${zhTorid?.headers.get("link")} | ${zhBody?.slice(0, 260)}`);
const zhToridMd = await edgeServe(get("/zh/weapons/Torid", { accept: "text/markdown" }), seoEnv);
check("edge /zh/weapons/Torid negotiates markdown twin on Accept: text/markdown",
  zhToridMd?.status === 200 && (zhToridMd.headers.get("content-type") || "").startsWith("text/markdown") &&
  (await zhToridMd.text()).startsWith("# Torid"),
  zhToridMd?.headers.get("content-type"));
const zhShortShare = await edgeServe(get("/zh/weapons/Torid/s/AAAAAAAAAA"), seoEnv);
const jaSignedShare = await edgeServe(get("/ja/weapons/Torid/s/AAAAAAAAAA/AbCd1234"), seoEnv);
check("edge delegates localized short share URLs to BACKEND instead of SPA fallback",
  zhShortShare === null && jaSignedShare === null,
  `${zhShortShare?.status} ${jaSignedShare?.status}`);
const jaRiven = await edgeServe(get("/ja/weapons/Torid/riven-analyst"), seoEnv);
const jaBody = jaRiven && await jaRiven.text();
check("edge /ja/weapons/Torid/riven-analyst serves ja module title, canonical and matching hreflang alternates",
  jaRiven?.status === 200 && jaBody.includes("<title>トリード (Torid) Riven分析 | WFSim</title>") &&
  jaBody.includes('<link rel="canonical" href="https://wfsim.app/ja/weapons/Torid/riven-analyst" />') &&
  jaBody.includes('<link rel="alternate" hreflang="ja" href="https://wfsim.app/ja/weapons/Torid/riven-analyst" />') &&
  jaBody.includes('<link rel="alternate" hreflang="en" href="https://wfsim.app/weapons/Torid/riven-analyst" />') &&
  jaBody.includes('<link rel="alternate" hreflang="x-default" href="https://wfsim.app/weapons/Torid/riven-analyst" />'),
  jaBody?.slice(0, 420));
const enRiven = await edgeServe(get("/weapons/Torid/riven-analyst"), seoEnv);
const enBody = enRiven && await enRiven.text();
check("edge /weapons/Torid/riven-analyst upgrades English module title, canonical and hreflang alternates",
  enRiven?.status === 200 && enBody.includes("<title>Torid Riven Analyst &amp; Roll Calculator | WFSim</title>") &&
  enBody.includes('<link rel="canonical" href="https://wfsim.app/weapons/Torid/riven-analyst" />') &&
  enBody.includes('<link rel="alternate" hreflang="en" href="https://wfsim.app/weapons/Torid/riven-analyst" />') &&
  enBody.includes('<link rel="alternate" hreflang="ja" href="https://wfsim.app/ja/weapons/Torid/riven-analyst" />'),
  enBody?.slice(0, 420));
const llmsFull = await edgeServe(get("/llms-full.txt"), seoEnv);
check("edge redirects /llms-full.txt 308 to canonical /llms.txt and routes it worker-first",
  llmsFull?.status === 308 && llmsFull.headers.get("location") === "https://wfsim.app/llms.txt" &&
  (front.assets.run_worker_first || []).includes("/llms-full.txt"),
  `${llmsFull?.status} ${llmsFull?.headers.get("location")}`);

check("edge HTML responses declare shared edge cache with browser revalidation",
  (home?.headers.get("cache-control") || "").includes("s-maxage=3600") &&
  (zhTorid?.headers.get("cache-control") || "").includes("s-maxage=3600") &&
  (enRiven?.headers.get("cache-control") || "").includes("s-maxage=3600"),
  `${home?.headers.get("cache-control")} | ${zhTorid?.headers.get("cache-control")} | ${enRiven?.headers.get("cache-control")}`);

const eoBackendHeaders = [];
const eoEnv = {
  ASSETS: seoEnv.ASSETS,
  EDGEONE_ORIGIN_SECRET: "edgeone-edge-secret",
  BACKEND: {
    async fetch(req) {
      let body = null;
      let restoredCountry = null;
      if (req.method === "POST") {
        const inner = websiteRequest(req, { EDGEONE_ORIGIN_SECRET: "edgeone-edge-secret" });
        if (inner instanceof Response) return inner;
        restoredCountry = inner.cf && inner.cf.country;
        body = await inner.text();
      }
      eoBackendHeaders.push({
        url: req.url,
        method: req.method,
        token: req.headers.get("x-wfsim-edgeone"),
        country: req.headers.get("eo-client-ipcountry"),
        body,
        restoredCountry,
      });
      return new Response("backend");
    },
  },
};
const eoRedirect = await edge.fetch(new Request("https://wfsim-edge.example.workers.dev/en/weapons/Torid", {
  headers: { "x-wfsim-edgeone": eoEnv.EDGEONE_ORIGIN_SECRET, "eo-connecting-ip": "203.0.113.5", "eo-client-ipcountry": "CN" },
}), eoEnv);
check("edge restores canonical https://wfsim.app host for direct EdgeOne redirects",
  eoRedirect.status === 308 && eoRedirect.headers.get("location") === "https://wfsim.app/weapons/Torid",
  `${eoRedirect.status} ${eoRedirect.headers.get("location")}`);
const eoApi = await edge.fetch(new Request("https://wfsim-edge.example.workers.dev/api/board/ping", {
  headers: { "x-wfsim-edgeone": eoEnv.EDGEONE_ORIGIN_SECRET, "eo-connecting-ip": "203.0.113.5", "eo-client-ipcountry": "CN" },
}), eoEnv);
check("edge forwards original EdgeOne auth headers to BACKEND service binding",
  eoApi.status === 200 && eoBackendHeaders.length === 1 &&
  eoBackendHeaders[0].token === eoEnv.EDGEONE_ORIGIN_SECRET && eoBackendHeaders[0].country === "CN",
  JSON.stringify(eoBackendHeaders));
const eoPostPayload = '{"event":"app.boot","subject":"direct"}';
let eoPostError = null;
let eoPost = null;
try {
  eoPost = await edge.fetch(new Request("https://wfsim-edge.example.workers.dev/api/e", {
    method: "POST",
    headers: {
      "content-type": "application/json",
      "x-wfsim-edgeone": eoEnv.EDGEONE_ORIGIN_SECRET,
      "eo-connecting-ip": "203.0.113.5",
      "eo-client-ipcountry": "CN",
    },
    body: eoPostPayload,
  }), eoEnv);
} catch (err) {
  eoPostError = err;
}
check("edge forwards EdgeOne POST body undisturbed to BACKEND",
  !eoPostError && eoPost && eoPost.status === 200 && eoBackendHeaders.length === 2 &&
  eoBackendHeaders[1].method === "POST" && eoBackendHeaders[1].body === eoPostPayload &&
  eoBackendHeaders[1].token === eoEnv.EDGEONE_ORIGIN_SECRET && eoBackendHeaders[1].restoredCountry === "CN",
  eoPostError ? String(eoPostError) : JSON.stringify(eoBackendHeaders[1]));
const eoForged = await edge.fetch(new Request("https://wfsim-edge.example.workers.dev/", {
  headers: { "x-wfsim-edgeone": "wrong" },
}), eoEnv);
check("edge rejects forged EdgeOne origin secret", eoForged.status === 403, eoForged.status);
const eoForgedPost = await edge.fetch(new Request("https://wfsim-edge.example.workers.dev/api/e", {
  method: "POST",
  headers: { "x-wfsim-edgeone": "wrong", "content-type": "application/json" },
  body: eoPostPayload,
}), eoEnv);
check("edge rejects forged EdgeOne POST before reaching BACKEND",
  eoForgedPost.status === 403 && eoBackendHeaders.length === 2,
  `${eoForgedPost.status} backend=${eoBackendHeaders.length}`);

const wwwRedirect = await edge.fetch(new Request("https://www.wfsim.app/weapons/Torid?tab=sim"), eoEnv);
check("edge redirects www.wfsim.app to canonical wfsim.app",
  wwwRedirect.status === 308 && wwwRedirect.headers.get("location") === "https://wfsim.app/weapons/Torid?tab=sim",
  `${wwwRedirect.status} ${wwwRedirect.headers.get("location")}`);

const cdnObjects = {
  "board.meta.json": {
    body: '{"epoch":1}',
    httpEtag: '"etag-meta-1"',
    size: 11,
    writeHttpMetadata(h) { h.set("content-type", "application/json; charset=utf-8"); h.set("cache-control", "public, max-age=30"); },
  },
};
const cdnEnv = {
  ...eoEnv,
  PUBLIC: {
    async get(k) { return cdnObjects[k] || null; },
    async head(k) { const o = cdnObjects[k]; return o ? { ...o, body: undefined } : null; },
  },
};
const cdnGet = await edge.fetch(new Request("https://cdn.wfsim.app/board.meta.json"), cdnEnv);
check("edge serves cdn.wfsim.app from PUBLIC R2 with CORS and ETag",
  cdnGet.status === 200 && await cdnGet.text() === '{"epoch":1}' &&
  cdnGet.headers.get("access-control-allow-origin") === "*" &&
  cdnGet.headers.get("etag") === '"etag-meta-1"',
  `${cdnGet.status} ${cdnGet.headers.get("etag")}`);
const cdn304 = await edge.fetch(new Request("https://cdn.wfsim.app/board.meta.json", {
  headers: { "if-none-match": '"etag-meta-1"' },
}), cdnEnv);
check("edge answers 304 Not Modified on matching cdn.wfsim.app ETag", cdn304.status === 304, cdn304.status);
const cdn404 = await edge.fetch(new Request("https://cdn.wfsim.app/missing.json"), cdnEnv);
check("edge answers 404 for absent cdn.wfsim.app objects", cdn404.status === 404, cdn404.status);

console.log(failed ? `\n${failed} failed` : "\nthe edge serves the site, and the placed worker everything else");
process.exit(failed ? 1 : 0);
