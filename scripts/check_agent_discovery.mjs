// WHAT AN AGENT READS TO FIND WFSIM, as `build_site_app.py` wrote it into
// `site/` (docs/AGENT.md §"Machine-readable"). What it holds: the AI catalog
// (ARD) names only documents the site serves, each entry by exactly one of
// `url` or `data`, under `urn:air:` identifiers and a media type. The page
// links to the catalog, the A2A card matches `mcp/a2a.js` and the method is
// served in every translated language. Run after a site build.
import { readFileSync, existsSync, readdirSync } from "node:fs";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { agentCard } from "../mcp/a2a.js";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const SITE = "https://wfsim.app";
let failed = 0;
const check = (name, ok, detail = "") => {
  console.log(`${ok ? "  ok" : "FAIL"}  ${name}${ok ? "" : `  — ${String(detail).slice(0, 300)}`}`);
  if (!ok) failed++;
};
const read = (p) => readFileSync(resolve(ROOT, "site", p), "utf8");
const served = (url) => url.startsWith(SITE + "/") && existsSync(resolve(ROOT, "site", url.slice(SITE.length + 1)));

const has = existsSync(resolve(ROOT, "site/.well-known/ai-catalog.json"));
check("the site serves an AI catalog", has);
if (!has) { console.log(`\n${failed} failed`); process.exit(1); }
const cat = JSON.parse(read(".well-known/ai-catalog.json"));
check("the catalog names its spec version and its host", !!cat.specVersion && cat.host && cat.host.displayName
  && /^did:web:/.test(cat.host.identifier), JSON.stringify(cat.host));
check("...and has entries", Array.isArray(cat.entries) && cat.entries.length > 0);
for (const e of cat.entries || []) {
  check(`${e.identifier}: one of url or data, a type, a name, 2–5 queries`,
    /^urn:air:wfsim\.app:[a-z0-9-]+:[a-z0-9-]+$/.test(e.identifier) && !!e.displayName && /^[a-z]+\/[a-z0-9.+-]+$/.test(e.type)
      && ("url" in e) !== ("data" in e) && e.representativeQueries.length >= 2 && e.representativeQueries.length <= 5,
    JSON.stringify(e));
  check(`${e.identifier}: names a document the site serves`, !e.url || served(e.url), e.url);
}
const robots = read("robots.txt");
const directives = robots.split("\n").map((line) => line.split("#")[0].trim()).filter(Boolean);
const unsupported = directives.filter((line) => !/^(?:User-agent|Allow|Disallow|Sitemap):\s+\S/.test(line));
check("robots.txt uses crawl directives supported by Googlebot", unsupported.length === 0, unsupported.join(", "));
check("robots.txt names the canonical sitemap",
  directives.filter((line) => line.startsWith("Sitemap:")).join("\n") === `Sitemap: ${SITE}/sitemap.xml`);
const groups = robots.split(/\n\s*\n/).filter((group) => /^User-agent:/m.test(group));
const accessRules = (name) => groups
  .filter((group) => group.split("\n").includes("User-agent: " + name))
  .flatMap((group) => group.match(/^(?:Allow|Disallow): .*$/gm) || []).join("\n");
const expectedRules = "Allow: /\nAllow: /api/board/pages\nDisallow: /api/";
check("search, AI retrieval and AI model crawlers can read public pages while /api/ stays protected",
  ["*", "OAI-SearchBot", "ChatGPT-User", "Claude-SearchBot", "Claude-User", "Amzn-SearchBot", "Amzn-User",
    "PerplexityBot", "Perplexity-User", "meta-externalfetcher",
    "GPTBot", "ClaudeBot", "Applebot-Extended", "Google-Extended", "Amazonbot",
    "meta-externalagent", "Bytespider", "CCBot"].every((name) => accessRules(name) === expectedRules)
    && ["", expectedRules].includes(accessRules("Googlebot")),
  accessRules("*"));
const sitemapIndex = read("sitemap.xml");
const seoLocales = ["en", "zh", "tc", "ja", "ko", "pt", "es", "ru"];
check("sitemap.xml indexes all 8 language sitemaps and every file exists",
  sitemapIndex.includes("<sitemapindex") &&
  seoLocales.every((l) => sitemapIndex.includes(`${SITE}/sitemap-${l}.xml`) && existsSync(resolve(ROOT, "site", `sitemap-${l}.xml`))),
  sitemapIndex.slice(0, 200));
const indexNowMatch = /INDEXNOW_KEY\s*=\s*"([0-9a-f]{32})"/.exec(readFileSync(resolve(ROOT, "scripts/ping_indexnow.py"), "utf8"));
const indexNowKey = indexNowMatch && indexNowMatch[1];
check("IndexNow verification key file is published at site root",
  !!indexNowKey && existsSync(resolve(ROOT, "site", `${indexNowKey}.txt`))
  && read(`${indexNowKey}.txt`).trim() === indexNowKey,
  indexNowKey || "missing INDEXNOW_KEY");
check("llms.txt links to warframes.md, companions.md, and all 8 languages",
  existsSync(resolve(ROOT, "site/warframes.md")) &&
  existsSync(resolve(ROOT, "site/companions.md")) &&
  existsSync(resolve(ROOT, "site/seo-i18n.json")) &&
  read("llms.txt").includes(`${SITE}/warframes.md`) &&
  read("llms.txt").includes(`${SITE}/companions.md`) &&
  ["zh", "tc", "ja", "ko", "pt", "es", "ru"].every((l) => read("llms.txt").includes(`${SITE}/${l}`)));
check("weapon markdown twins carry official localized names across languages",
  read("weapons/Torid.md").includes("托里德") && read("weapons/Torid.md").includes("Торид"));
const reuseHreflangs = [
  ["en", "en", "/reuse"],
  ["zh", "zh-Hans", "/zh/reuse"],
  ["tc", "zh-Hant", "/tc/reuse"],
  ["ja", "ja", "/ja/reuse"],
  ["ko", "ko", "/ko/reuse"],
  ["pt", "pt", "/pt/reuse"],
  ["es", "es", "/es/reuse"],
  ["ru", "ru", "/ru/reuse"],
];
check("creator, integration and sponsorship reuse policy is published in all 8 languages with twins and sitemaps",
  served(SITE + "/reuse/index.html") &&
  read("reuse/index.html").includes(readFileSync(resolve(ROOT, "docs/creator-use.html"), "utf8").trim()) &&
  read("terms/index.html").includes('href="/reuse"') &&
  [robots, read("llms.txt"), read("weapons/Braton.md")].every((body) => body.includes(SITE + "/reuse")) &&
  reuseHreflangs.every(([code, _hfl, p]) => {
    const html = read(`${p.slice(1)}/index.html`);
    const sm = read(`sitemap-${code}.xml`);
    return existsSync(resolve(ROOT, `site${p}.md`)) &&
      html.includes(`<link rel="canonical" href="${SITE}${p}">`) &&
      html.includes(`<link rel="alternate" type="text/markdown" href="${p}.md">`) &&
      html.includes(`hreflang="x-default" href="${SITE}/reuse"`) &&
      reuseHreflangs.every(([, ahfl, ap]) => html.includes(`hreflang="${ahfl}" href="${SITE}${ap}"`)) &&
      sm.includes(`<loc>${SITE}${p}</loc>`);
  }));
check("the page's head points at it", /<link rel="ai-catalog" href="\/\.well-known\/ai-catalog\.json"/.test(read("index.html")));

const card = JSON.parse(read(".well-known/agent-card.json"));
const { version, ...rest } = card;
const { version: _v, ...live } = agentCard("x");
check("the A2A card the build wrote is the one the server serves, versioned by an engine",
  JSON.stringify(rest) === JSON.stringify(live) && /^\w+$/.test(version), version);

// THE METHOD (docs/AGENT.md §"The method"): each language's page and twin is
// served, every page names every other, and the index and the skill point at it.
const localeDir = resolve(ROOT, "data/i18n");
const tongues = ["/method", ...readdirSync(localeDir, { withFileTypes: true })
  .filter(d => d.isDirectory() && existsSync(resolve(ROOT, "site", d.name, "method/index.html")))
  .map(d => `/${d.name}/method`)];
const page = (t) => (existsSync(resolve(ROOT, `site${t}/index.html`)) ? read(`${t.slice(1)}/index.html`) : "");
check("the method is served in English and each language it is translated into",
  tongues.length > 1 && tongues.every((t) => page(t) && existsSync(resolve(ROOT, `site${t}.md`))), tongues);
const localeHreflang = Object.fromEntries(
  JSON.parse(readFileSync(resolve(ROOT, "data/locales.json"), "utf8")).locales.map((l) => [l.code, l.hreflang])
);
check("...and each of its pages names every language's", tongues.every((t) =>
  tongues.every((u) => {
    const code = u === "/method" ? "en" : u.split("/")[1];
    const hl = localeHreflang[code] || code;
    return page(t).includes(`hreflang="${hl}" href="${SITE}${u}"`)
      || page(t).includes(`hreflang="${code}" href="${SITE}${u}"`);
  })));
check("llms.txt and the skill point at the method", read("llms.txt").includes(`${SITE}/method.md`)
  && read(".well-known/agent-skills/wfsim-weapon-builds/SKILL.md").includes(`${SITE}/method#ruler`));
check("mechanics reference is served in English and Chinese with markdown twins and llms.txt entry",
  existsSync(resolve(ROOT, "site/mechanics/index.html")) &&
  existsSync(resolve(ROOT, "site/mechanics.md")) &&
  existsSync(resolve(ROOT, "site/zh/mechanics/index.html")) &&
  existsSync(resolve(ROOT, "site/zh/mechanics.md")) &&
  read("llms.txt").includes(`${SITE}/mechanics.md`));

const boardCatalog = `${SITE}/api/board/pages/catalog`;
const weaponCatalog = `${boardCatalog}?weapon=braton`;
const weaponMd = read("weapons/Braton.md");
const weaponHtml = read("weapons/Braton/index.html");
const discoveryPaths = ["index.md", "llms.txt", ".well-known/api-catalog", ".well-known/agent-skills/wfsim-weapon-builds/SKILL.md"];
check("board discovery points to the current revision catalog",
  discoveryPaths.every((path) => {
    const content = read(path);
    return content.includes(boardCatalog) && !content.includes(SITE + "/board/index.json");
  }) && weaponMd.includes(weaponCatalog) && weaponHtml.includes(`href="${weaponCatalog}"`));
if (weaponHtml.includes("data-library-lead") || weaponMd.includes("/board/braton.json")) {
  const publishedAt = new Date(JSON.parse(read("board.meta.json")).scored_at * 1000).toISOString().slice(0, 10);
  check("static build summaries date their scores and label the archived download",
    weaponHtml.includes(`aria-label="Archived WFSim board, ${publishedAt}"`) &&
    weaponMd.includes("Archived board JSON:"));
}

console.log(failed ? `\n${failed} failed` : "\nwhat an agent reads to find WFSim is what the site serves");
process.exit(failed ? 1 : 0);
