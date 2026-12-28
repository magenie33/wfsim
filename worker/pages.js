// THE SITE'S OWN FILES, served by whichever worker the request reached: the
// edge worker (worker/edge.js) answers them where the reader is, and the
// placed worker (worker/index.js) the same way when it is asked directly.
// Nothing here reads a database or a secret — docs/WASM.md §"Two workers".

// ---- THE SITE AS AN AGENT READS IT -----------------------------------------
//
// A page with a markdown twin (`build_site_app.py` `ship_agent_files`) serves
// the twin to `Accept: text/markdown`, and names it and the discovery documents
// in a `Link` header either way — docs/AGENT.md §Machine-readable.

import LOCALES_DATA from "../data/locales.json" with { type: "json" };

const SEO_CODES = LOCALES_DATA.locales.filter((l) => l.seo).map((l) => l.code);
const NON_EN_CODES = LOCALES_DATA.locales.filter((l) => l.code !== "en").map((l) => l.code);
const ARTICLE_PAGE = new RegExp(`^(?:\\/(?:${SEO_CODES.join("|")}))?\\/(?:method|reuse|mechanics(?:\\/[a-z0-9-]+)?)$`);
const LEGACY_ARTICLE = new RegExp(`^\\/(mechanics|method|reuse)\\/(${SEO_CODES.join("|")})((?:\\/[a-z0-9-]+)?(?:\\.md)?)(?:\\/index\\.html|\\/)?$`);

/// The twin of a page that has one, or null.
function markdownTwin(path) {
  if (path === "/") return "/index.md";
  if (path === "/weapons") return "/weapons.md";
  if (ARTICLE_PAGE.test(path)) return `${path}.md`;
  const m = path.match(/^\/weapons\/([^/.]+)$/);
  return m ? `/weapons/${m[1]}.md` : null;
}

/// The page a twin is the twin of, or null — the inverse of `markdownTwin`.
function twinOf(path) {
  if (path === "/index.md") return "/";
  if (path === "/weapons.md") return "/weapons";
  if (path === "/warframes.md") return "/";
  if (path === "/companions.md") return "/";
  if (path.endsWith(".md") && ARTICLE_PAGE.test(path.slice(0, -3))) return path.slice(0, -3);
  const m = path.match(/^\/weapons\/([^/.]+)\.md$/);
  return m ? `/weapons/${m[1]}` : null;
}

/// A twin fetched by its own address names its page as canonical: without it
/// a search engine finds two copies of every weapon and picks neither.
async function twinFile(request, env, page) {
  const md = await env.ASSETS.fetch(request);
  if (!md.ok || (md.headers.get("content-type") || "").includes("text/html")) return md;
  const headers = new Headers(md.headers);
  headers.set("content-type", "text/markdown; charset=utf-8");
  headers.set("link", `<https://wfsim.app${page}>; rel="canonical"`);
  return new Response(md.body, { status: md.status, headers });
}

/// Whether the client ranks markdown at least as high as html (RFC 9110 q).
function prefersMarkdown(request) {
  const q = {};
  for (const part of (request.headers.get("accept") || "").split(",")) {
    const [type, ...params] = part.trim().toLowerCase().split(";");
    const w = params.map((p) => p.trim()).find((p) => p.startsWith("q="));
    q[type] = w ? Number(w.slice(2)) || 0 : 1;
  }
  const md = q["text/markdown"] ?? 0;
  return md > 0 && md >= (q["text/html"] ?? 0);
}

const DISCOVERY_LINKS = [
  '</llms.txt>; rel="describedby"; type="text/plain"',
  '</.well-known/api-catalog>; rel="api-catalog"',
  '</.well-known/agent-skills/index.json>; rel="describedby"; type="application/json"',
  '</.well-known/mcp/server-card.json>; rel="service-desc"; type="application/json"',
];
const HTML_CACHE = "public, max-age=0, s-maxage=3600, stale-while-revalidate=60";


async function agentPage(request, env, twin) {
  const link = [`<${twin}>; rel="alternate"; type="text/markdown"`, ...DISCOVERY_LINKS].join(", ");
  if ((request.method === "GET" || request.method === "HEAD") && prefersMarkdown(request)) {
    const url = new URL(request.url);
    url.pathname = twin;
    const md = await env.ASSETS.fetch(new Request(url.toString(), request));
    // The SPA fallback answers a missing twin with html: serve the page instead.
    if (md.ok && !(md.headers.get("content-type") || "").includes("text/html")) {
      const headers = new Headers(md.headers);
      headers.set("content-type", "text/markdown; charset=utf-8");
      headers.set("cache-control", HTML_CACHE);
      headers.set("vary", "Accept");
      headers.set("link", link);
      return new Response(md.body, { status: 200, headers });
    }
  }
  const page = await env.ASSETS.fetch(request);
  const headers = new Headers(page.headers);
  headers.set("cache-control", HTML_CACHE);
  headers.append("vary", "Accept");
  headers.set("link", link);
  return new Response(page.body, { status: page.status, headers });
}
/// THE PREFIXES THAT ARE CONTENT-ADDRESSED: nothing under them is ever html.
const HASHED = ["/asset/", "/pkg/", "/ocr/"];

// A module opens at its own address with the weapon's document and canonical.
const WEAPON_MODULE = /^(\/weapons\/[^/]+)\/(builder|build-library|simulator|optimizer|rivens|riven-analyst|enemies|benchmark|card)\/?$/;
const SEO_LOCALE = new RegExp(`^\\/(${NON_EN_CODES.join("|")})(?:\\/(.*))?$`);
export const SHORT_SHARE_PATH = new RegExp(`^(?:\\/(${NON_EN_CODES.join("|")}))?\\/weapons\\/([^/]+)\\/s\\/([0-9A-Za-z]{10})(?:\\/[0-9A-Za-z]{8})?\\/?$`);
const EN_MODULE_TITLES = {
  builder: "{name} Build Editor & Stats Calculator | WFSim",
  simulator: "{name} 3D Combat & DPS Simulator | WFSim",
  optimizer: "{name} Best Build & Mod Optimizer | WFSim",
  rivens: "{name} Riven Mod Simulator | WFSim",
  "riven-analyst": "{name} Riven Analyst & Roll Calculator | WFSim",
};
const CJK_CYR = new Set(LOCALES_DATA.locales.filter((l) => l.cjk_or_cyrillic).map((l) => l.code));
const SITE_ORIGIN = "https://wfsim.app";

let seoI18nCache = null;
export async function loadSeoI18n(env, origin) {
  if (seoI18nCache) return seoI18nCache;
  try {
    const r = await env.ASSETS.fetch(new Request(`${origin}/seo-i18n.json`));
    if (r.ok && (r.headers.get("content-type") || "").includes("json")) {
      seoI18nCache = await r.json();
      return seoI18nCache;
    }
  } catch (_) {}
  return null;
}

const escAttr = (s) => String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
const escText = (s) => String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");

function decodeSlug(raw) {
  try { return decodeURIComponent(raw); } catch (_) { return raw; }
}

function localizedLabel(table, rawSlug, lang) {
  const slug = decodeSlug(rawSlug);
  const entry = (table && (table[slug] || table[rawSlug])) || null;
  const en = (entry && entry.en) || slug.replace(/_/g, " ");
  if (!lang || lang === "en" || !entry || !entry[lang] || entry[lang] === en) return en;
  return CJK_CYR.has(lang) ? `${entry[lang]} (${en})` : entry[lang];
}

function rewriteHead(html, { htmlLang, title, desc, canonical, routeLang, basePath, modSuffix, headingId, headingText }) {
  let out = html;
  if (htmlLang) {
    out = out.replace(/<html lang="[^"]*"/, `<html lang="${escAttr(htmlLang)}"`);
  }
  if (title) {
    out = out.replace(/<title>[^<]*<\/title>/, `<title>${escText(title)}</title>`);
    out = out.replace(/<meta property="og:title" content="[^"]*" \/>/, `<meta property="og:title" content="${escAttr(title)}" />`);
  }
  if (desc) {
    out = out.replace(/<meta name="description" content="[^"]*" \/>/, `<meta name="description" content="${escAttr(desc)}" />`);
    out = out.replace(/<meta property="og:description" content="[^"]*" \/>/, `<meta property="og:description" content="${escAttr(desc)}" />`);
  }
  if (canonical) {
    out = out.replace(/<link rel="canonical" href="[^"]*" \/>/, `<link rel="canonical" href="${escAttr(canonical)}" />`);
    out = out.replace(/<meta property="og:url" content="[^"]*" \/>/, `<meta property="og:url" content="${escAttr(canonical)}" />`);
  }
  if (modSuffix && basePath) {
    const baseEsc = basePath.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    out = out.replace(
      new RegExp(`(<link rel="alternate" hreflang="[^"]+" href="${SITE_ORIGIN}(?:/[a-z]{2})?${baseEsc})" \\/>`, "g"),
      `$1${escAttr(modSuffix)}" />`,
    );
  }
  if (htmlLang || canonical) {
    out = out.replace(/<script type="application\/ld\+json">([\s\S]*?)<\/script>/, (whole, body) => {
      try {
        const ld = JSON.parse(body);
        if (htmlLang) ld.inLanguage = htmlLang;
        if (canonical) ld.url = canonical;
        return `<script type="application/ld+json">${JSON.stringify(ld)}</script>`;
      } catch (_) {
        return whole;
      }
    });
  }
  if (headingId && headingText) {
    out = out.replace(
      new RegExp(`<h1 id="${headingId}">[^<]*<\\/h1>`),
      `<h1 id="${headingId}">${escText(headingText)}</h1>`,
    );
  }
  if (routeLang) {
    out = out.replace("</head>", `<script>window.__wfsimRouteLang=${JSON.stringify(routeLang)};</script>\n</head>`);
  }
  return out;
}

export function localizeHtml(html, lang, basePath, modName, seo) {
  if (!html || !html.includes("<title>")) return html;
  const modSuffix = modName && modName !== "build-library" ? `/${modName}` : "";
  const canonical = SITE_ORIGIN + (lang && lang !== "en" ? `/${lang}${basePath === "/" ? "" : basePath}` : basePath) + modSuffix;
  if (!lang || lang === "en") {
    const wm = basePath.match(/^\/weapons\/([^/]+)$/);
    const tpl = wm && modName && EN_MODULE_TITLES[modName];
    if (!tpl) return modSuffix ? rewriteHead(html, { canonical, basePath, modSuffix }) : html;
    const label = localizedLabel(seo && seo.weapons, wm[1], "en");
    return rewriteHead(html, { title: tpl.replace("{name}", label), canonical, basePath, modSuffix });
  }
  const loc = seo && seo.locales && seo.locales[lang];
  if (!loc) return rewriteHead(html, { canonical, routeLang: lang, basePath, modSuffix });
  let title = null, desc = null, headingId = null, headingText = null;
  const wm = basePath.match(/^\/weapons\/([^/]+)$/);
  const wfm = !wm && basePath.match(/^\/warframes\/([^/]+)$/);
  const cm = !wm && !wfm && basePath.match(/^\/companions\/([^/]+)$/);
  const mm = !wm && !wfm && !cm && basePath.match(/^\/mods\/([^/]+)$/);
  const am = !wm && !wfm && !cm && !mm && basePath.match(/^\/arcanes\/([^/]+)$/);
  if (basePath === "/") {
    title = loc.home_title;
    desc = loc.home_desc;
  } else if (wm) {
    const label = localizedLabel(seo.weapons, wm[1], lang);
    const mt = modName && loc.weapon_modules && loc.weapon_modules[modName];
    title = (mt || loc.weapon_title).replace("{name}", label);
    desc = loc.weapon_desc.replace("{name}", label);
    headingId = "w-name";
    headingText = label;
  } else if (wfm) {
    const label = localizedLabel(seo.warframes, wfm[1], lang);
    title = loc.warframe_title.replace("{name}", label);
    desc = loc.warframe_desc.replace("{name}", label);
    headingId = "wf-name";
    headingText = label;
  } else if (cm) {
    const label = localizedLabel(seo.companions, cm[1], lang);
    title = loc.companion_title.replace("{name}", label);
    desc = loc.companion_desc.replace("{name}", label);
    headingId = "comp-name";
    headingText = label;
  } else if (mm && loc.mod_title) {
    const label = localizedLabel(seo.mods, mm[1], lang);
    title = loc.mod_title.replace("{name}", label);
    desc = (loc.mod_desc || "").replace("{name}", label);
    headingId = "ent-name";
    headingText = label;
  } else if (am && loc.arcane_title) {
    const label = localizedLabel(seo.arcanes, am[1], lang);
    title = loc.arcane_title.replace("{name}", label);
    desc = (loc.arcane_desc || "").replace("{name}", label);
    headingId = "ent-name";
    headingText = label;
  } else if (loc.pages && loc.pages[basePath]) {
    [title, desc] = loc.pages[basePath];
  }
  const docLang = lang === "cn" ? "zh" : lang;
  return rewriteHead(html, {
    htmlLang: loc.html_lang, title, desc, canonical, routeLang: lang, basePath, modSuffix, headingId, headingText,
  }).replace(/href="\/mechanics\/([a-z0-9-]+)"/g, `href="/${docLang}/mechanics/$1"`);
}

/// The response for a request the site's files answer alone, or null for one
/// that needs the worker's databases.
export async function edgeServe(request, env) {
  const url = new URL(request.url);
  const path = url.pathname;
  const read = request.method === "GET" || request.method === "HEAD";
  if (read && path === "/llms-full.txt") {
    return Response.redirect(`${SITE_ORIGIN}/llms.txt`, 308);
  }
  const enPrefix = read && /^\/en(?:\/(.*))?$/.exec(path);
  if (enPrefix) {
    let dst = enPrefix[1] ? `/${enPrefix[1]}` : "/";
    if (dst.length > 1 && dst.endsWith("/")) dst = dst.slice(0, -1);
    url.pathname = dst;
    return Response.redirect(url.toString(), 308);
  }
  const legacy = read && LEGACY_ARTICLE.exec(path);
  if (legacy) {
    url.pathname = `/${legacy[2]}/${legacy[1]}${legacy[3]}`;
    return Response.redirect(url.toString(), 308);
  }
  const twin = markdownTwin(path);
  if (twin) return agentPage(request, env, twin);
  const page = twinOf(path);
  if (page) return twinFile(request, env, page);
  const locMatch = read ? SEO_LOCALE.exec(path) : null;
  if (locMatch) {
    const lang = locMatch[1];
    let rest = "/" + (locMatch[2] || "");
    if (rest.length > 1 && rest.endsWith("/")) rest = rest.slice(0, -1);
    if (lang === "cn" && /^\/(mechanics|method|reuse)(?:\/.*|\.md)?$/.test(rest)) {
      url.pathname = "/zh" + rest;
      return Response.redirect(url.toString(), 308);
    }
    if (path.endsWith("/") && markdownTwin("/" + lang + rest)) {
      url.pathname = path.slice(0, -1);
      return Response.redirect(url.toString(), 308);
    }
    if (rest === "/privacy" || rest === "/terms" || rest === "/refunds") {
      url.pathname = rest;
      return Response.redirect(url.toString(), 308);
    }
    if (rest.startsWith("/api/") || HASHED.some((p) => rest.startsWith(p)) || SHORT_SHARE_PATH.test(rest)) return null;
    const wm = WEAPON_MODULE.exec(rest);
    const basePath = wm ? wm[1] : rest;
    const modName = wm ? wm[2] : null;
    const locTwin = !modName ? markdownTwin(rest) : null;
    const locLink = locTwin ? [`<${locTwin}>; rel="alternate"; type="text/markdown"`, ...DISCOVERY_LINKS].join(", ") : null;
    if (locTwin && prefersMarkdown(request)) {
      const mdUrl = new URL(url.toString());
      mdUrl.pathname = locTwin;
      const md = await env.ASSETS.fetch(new Request(mdUrl.toString(), request));
      if (md.ok && !(md.headers.get("content-type") || "").includes("text/html")) {
        const mdHeaders = new Headers(md.headers);
        mdHeaders.set("content-type", "text/markdown; charset=utf-8");
        mdHeaders.set("cache-control", HTML_CACHE);
        mdHeaders.set("vary", "Accept");
        mdHeaders.set("link", locLink);
        return new Response(md.body, { status: 200, headers: mdHeaders });
      }
    }
    const target = new URL(url.toString());
    target.pathname = basePath;
    const [asset, seo] = await Promise.all([
      env.ASSETS.fetch(new Request(target.toString(), request)),
      loadSeoI18n(env, url.origin),
    ]);
    if (!asset.ok || !(asset.headers.get("content-type") || "").includes("text/html")) return asset;
    const headers = new Headers(asset.headers);
    headers.set("content-type", "text/html; charset=utf-8");
    headers.set("cache-control", HTML_CACHE);
    if (locLink) {
      headers.append("vary", "Accept");
      headers.set("link", locLink);
    }
    if (request.method === "HEAD") return new Response(null, { status: asset.status, headers });
    const body = localizeHtml(await asset.text(), lang, basePath, modName, seo);
    return new Response(body, { status: asset.status, headers });
  }
  const weapon = WEAPON_MODULE.exec(path);
  if (weapon && (request.method === "GET" || request.method === "HEAD")) {
    url.pathname = weapon[1];
    const [asset, seo] = await Promise.all([
      env.ASSETS.fetch(new Request(url.toString(), request)),
      loadSeoI18n(env, url.origin),
    ]);
    if (!asset.ok || !(asset.headers.get("content-type") || "").includes("text/html")) {
      return asset;
    }
    const headers = new Headers(asset.headers);
    headers.set("content-type", "text/html; charset=utf-8");
    headers.set("cache-control", HTML_CACHE);
    if (request.method === "HEAD") return new Response(null, { status: asset.status, headers });
    const raw = await asset.text();
    const rewritten = localizeHtml(raw, "en", weapon[1], weapon[2], seo);
    return new Response(rewritten, { status: asset.status, headers });
  }
  if (!HASHED.some((p) => path.startsWith(p))) return null;
  // A HASHED FILE THAT IS GONE IS A 404, AND NOT THE APP.
  //
  // `not_found_handling: single-page-application` answers every unmatched
  // path with index.html and a 200, which is right for a route and wrong for
  // a content-addressed file: an edge holding a page from the previous build
  // asks for `/asset/app.<old>.js`, gets HTML, runs it as JavaScript, and the
  // app never boots. `build_site_app.py` keeps the previous generation so this
  // is rare; this is what makes it LOUD when it happens anyway.
  const asset = await env.ASSETS.fetch(request);
  if ((asset.headers.get("content-type") || "").includes("text/html")) {
    return new Response("not found", { status: 404, headers: { "content-type": "text/plain" } });
  }
  return asset;
}
