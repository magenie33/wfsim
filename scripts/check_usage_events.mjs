// USAGE POINTS — the page's half against the worker's, and the endpoint against
// a test log. What must hold (docs/ANALYTICS.md):
//   - every event the page sends is one the worker accepts, and every one the
//     worker accepts is sent from somewhere: a name on one side only is a time
//     series that silently never starts;
//   - the page writes the schema the worker reads;
//   - every point lands in the usage log under the visitor's hash and nothing
//     that identifies them, a browser's own request deletes its rows, and the
//     log keeps nothing past its days;
//   - anything that is not a point is refused and never written;
//   - a day is kept from the log alone, and only a day the log holds whole;
//   - no dev server or check host is live, so no test writes the live log.
//
//   node scripts/check_usage_events.mjs
import worker, { USAGE_EVENTS, USAGE_SCHEMA, usagePoint } from "../worker/index.js";
import { usageVisitor, USAGE_LOG_DAYS } from "../worker/usage_log.js";
import { appSource } from "./app_source.mjs";
import { USAGE_RESULTS, USAGE_LOG_FROM, POPULARITY_DAYS, TREND_DAYS, USAGE_REACH_EVENTS,
  usageDayRows, rollupUsage, usageMarket } from "../worker/usage_days.js";
import { readWeaponPopularity } from "../worker/board_order_planner.js";
import { testDb } from "./pg/test_db.mjs";
import { readFileSync, readdirSync, mkdtempSync, rmSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { runInNewContext } from "node:vm";
import { PGlite } from "./pg/node_modules/@electric-sql/pglite/dist/index.js";

let failures = 0;
const check = (what, ok, detail = "") => {
  console.log(`  ${ok ? "ok " : "FAIL"}  ${what}${ok || !detail ? "" : `   ${detail}`}`);
  if (!ok) failures++;
};

const reportCheck = spawnSync(process.platform === "win32" ? "python" : "python3", ["scripts/check_usage_report.py"], { encoding: "utf8" });
check("visitor reports keep calendar windows, browser sets and shells distinct", reportCheck.status === 0,
  reportCheck.error?.message || reportCheck.stderr || reportCheck.stdout);
{
  const dir = mkdtempSync(join(tmpdir(), "wfsim-usage-report-"));
  try {
    const pg = new PGlite(dir);
    await pg.exec(readFileSync("worker/pg/library.sql", "utf8").match(/CREATE TABLE IF NOT EXISTS record_usage_events \([\s\S]*?\n\);/)[0]);
    for (const [day, shell, event] of [["2026-11-04", "web", "app.boot"], ["2026-11-05", "web", "simulator.run"],
      ["2026-11-05", "desktop", "app.boot"], ["2026-11-06", "web", "app.boot"]]) {
      await pg.query(`INSERT INTO record_usage_events (at, day, visitor, event, subject, route, lang, shell, release, country, n)
        VALUES ($1, $2, $3, $4, 'direct', 'home', 'en', $5, 'r1', 'XX', 100)`,
      [day + "T12:00:00Z", day, shell === "web" ? "a".repeat(32) : "b".repeat(32), event, shell]);
    }
    for (const browser of ["a", "c"]) {
      await pg.query(`INSERT INTO record_usage_events (at, day, visitor, event, subject, route, lang, shell, release, country, n)
        VALUES ('2026-11-05T11:00:00Z', '2026-11-05', $1, 'app.view', 'mechanics_beam_weapons', 'mechanics', 'zh', 'web', 'r1', 'XX', 0)`, [browser.repeat(32)]);
    }
    await pg.close();
    const python = process.platform === "win32" ? "python" : "python3";
    const args = ["scripts/usage.py", "--before", "2026-11-06", "--days", "14", "--shell", "web"];
    const env = { ...process.env, PG_URL: "pglite:" + dir };
    const result = spawnSync(python, [...args, "--json"], { env, encoding: "utf8" });
    const report = result.status === 0 ? JSON.parse(result.stdout) : {};
    check("the web report counts an article-only reader and deduplicates a reader who also calculated",
      result.status === 0 && report.period?.web.visitors === 2 && report.period.web.result === 1
      && report.latest_point === "2026-11-05T12:00:00Z", result.stderr || result.stdout);
    const full = spawnSync(python, args, { env, encoding: "utf8" });
    check("every detailed report query runs with the same bounds", full.status === 0
      && full.stdout.includes("unknown") && !full.stdout.includes("desktop"), full.stderr || full.stdout);
  } finally { rmSync(dir, { recursive: true, force: true }); }
}

const src = appSource();
const calls = [...src.matchAll(/(?<!function )\btrack\(([^,)]*)/g)].map((m) => m[1].trim());
const named = calls.filter((a) => /^"[^"]*"$/.test(a)).map((a) => a.slice(1, -1));
check("every track() call names its event as a literal", named.length === calls.length,
  calls.filter((a) => !/^"[^"]*"$/.test(a)).join(", "));
const unknown = named.filter((e) => !USAGE_EVENTS.includes(e));
check("every event the page sends is one the worker accepts", !unknown.length, unknown.join(", "));
// NONA'S, named as literals at her `count(...)` calls under `nona/`.
const walk = (d) => readdirSync(d, { withFileTypes: true })
  .flatMap((x) => (x.isDirectory() ? walk(`${d}/${x.name}`) : x.name.endsWith(".js") ? [`${d}/${x.name}`] : []));
const nonaSrc = walk("web/src/static/nona").map((f) => readFileSync(f, "utf8")).join("\n");
const nonaCalls = [...nonaSrc.matchAll(/\bcount\(([^,)]*)/g)].map((m) => m[1].trim());
const nonaNamed = nonaCalls.filter((a) => /^"[^"]*"$/.test(a)).map((a) => a.slice(1, -1));
check("every event Nona sends is a literal of her own the worker accepts",
  nonaNamed.length > 0 && nonaNamed.length === nonaCalls.length
    && nonaNamed.every((e) => e.startsWith("nona.") && USAGE_EVENTS.includes(e)),
  nonaCalls.join(", "));
const unsent = USAGE_EVENTS.filter((e) => !named.includes(e) && !nonaNamed.includes(e));
check("every event the worker accepts is sent by the page", !unsent.length, unsent.join(", "));

const v = src.match(/\bv: (\d+), e: event\b/);
check("the page writes the worker's schema", v && Number(v[1]) === USAGE_SCHEMA,
  v ? `page ${v[1]}, worker ${USAGE_SCHEMA}` : "no `v:` in track()");
// A ROUTE WITHOUT A VIEW KIND sends an empty subject, which the worker accepts.
const kinds = (name) => {
  const m = src.match(new RegExp(`const ${name} = \\{([^}]*)\\}`));
  return m ? [...m[1].matchAll(/:\s*"([a-z_]+)"/g)].map((x) => x[1]) : [];
};
const viewKeys = (() => {
  const m = src.match(/const AUTH_VIEWS = \{([^}]*)\}/);
  return m ? [...m[1].matchAll(/\b([a-z_]+):/g)].map((x) => x[1]) : [];
})();
const authKinds = kinds("AUTH_PATHS");
check("every account route has its own view kind", authKinds.length > 0
  && authKinds.every((k) => viewKeys.includes(k)) && new Set(kinds("AUTH_VIEWS")).size === viewKeys.length,
  `routes ${authKinds.join(",")}; views ${viewKeys.join(",")}`);
const hosts = src.match(/const LIVE_HOSTS = (\[[^\]]*\])/);
const live = hosts ? JSON.parse(hosts[1]) : [];
check("no dev or check host is live", live.length > 0
  && !live.some((h) => /^(127\.|localhost$|0\.0\.0\.0$)/.test(h)), hosts ? hosts[1] : "no LIVE_HOSTS");

const CTX = { waitUntil: () => {} };
const env = { LIBRARY: await testDb("library") };
const points = () => env.LIBRARY.all("SELECT * FROM record_usage_events ORDER BY at");
const cid = "0123456789abcdef0123456789abcdef";
const good = { v: USAGE_SCHEMA, e: "simulator.run", cid, subject: "torid", route: "weapons",
  lang: "zh", shell: "web", release: "r20260927.1", n: 1000 };
const post = (b, e = env, method = "POST") => worker.fetch(Object.assign(new Request("https://wfsim.app/api/e", {
  method, ...(method === "POST" ? { body: typeof b === "string" ? b : JSON.stringify(b) } : {}),
}), { cf: { country: "CN" } }), e, CTX);

let r = await post(good);
check("a point is accepted", r.status === 204, `status ${r.status}`);
let written = await points();
const p = written[0];
const hashed = await usageVisitor(cid);
check("…and written once, under the visitor's hash", written.length === 1 && p.visitor === hashed
  && /^[0-9a-f]{32}$/.test(hashed) && hashed !== cid);
check("…carrying the event, subject, route, language, shell, release, country and count",
  p && p.event === "simulator.run" && p.subject === "torid" && p.route === "weapons" && p.lang === "zh"
    && p.shell === "web" && p.release === "r20260927.1" && p.country === "CN" && p.n === 1000
    && p.day === p.at.slice(0, 10), JSON.stringify(p));
check("…and never the browser's id", !JSON.stringify(p).includes(cid));
check("…answering any origin, so the desktop shell can post",
  r.headers.get("access-control-allow-origin") === "*");

const weaponViewExpression = src.match(/const viewKind = ([\s\S]*?);\n/)[1];
const weaponView = new Function("mod", "const w = {}; return (" + weaponViewExpression + ");");
for (const mod of ["", "build-library", "simulator", "optimizer", "rivens", "riven-analyst"]) {
  const subject = weaponView(mod);
  const response = await post({ ...good, e: "app.view", subject });
  check(`the weapon route's actual view subject is accepted: ${mod || "builder"}`, response.status === 204, subject);
}
for (const [e, subject] of [
  ["partner.view", "biubiu_home"], ["partner.view", "biubiu_support"], ["partner.view", "biubiu_footer"],
  ["partner.copy", "biubiu_home"], ["partner.click", "biubiu_footer"], ["partner.inquiry", "support"],
  ["door.out", "shop_member_month"],
]) {
  const response = await post({ ...good, e, subject, n: 0 });
  check(`partner and outbound usage event is accepted: ${e} ${subject}`, response.status === 204, `${e}:${subject}`);
}

const refused = [
  ["an event nobody declared", { ...good, e: "builder.click" }],
  ["a visitor id that is not one", { ...good, cid: "me@example.com" }],
  ["a subject with a path in it", { ...good, subject: "../x" }],
  ["another schema", { ...good, v: USAGE_SCHEMA + 1 }],
  ["a shell that does not exist", { ...good, shell: "bot" }],
  ["a negative count", { ...good, n: -1 }],
  ["not json", "{"],
];
for (const [what, b] of refused) {
  const before = (await points()).length;
  r = await post(b);
  check(`refused and not written: ${what}`, r.status === 400 && (await points()).length === before, `status ${r.status}`);
}
check("the page's own route fallback is a route the worker accepts",
  ["home", "other"].every((route) => usagePoint({ ...good, route }, "")));
for (const ua of [
  "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_5) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/13.1.1 Safari/605.1.15 (Applebot/0.1; +http://www.apple.com/go/applebot)",
  "Mozilla/5.0 AppleWebKit/537.36 (KHTML, like Gecko; compatible; Googlebot/2.1; +http://www.google.com/bot.html) Chrome/145.0.0.0 Safari/537.36",
  "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) HeadlessChrome/145.0.0.0 Safari/537.36",
]) {
  const before = (await points()).length;
  r = await worker.fetch(new Request("https://wfsim.app/api/e", { method: "POST", body: JSON.stringify(good),
    headers: { "user-agent": ua } }), env, CTX);
  check(`a crawler that runs the page is answered and not counted: ${ua.match(/\w+(bot|Chrome)\b/i)[0]}`,
    r.status === 204 && (await points()).length === before);
}
{
  const before = (await points()).length;
  r = await worker.fetch(new Request("https://wfsim.app/api/e", { method: "POST", body: JSON.stringify(good),
    headers: { "user-agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/145.0.0.0 Safari/537.36 Edg/145.0.0.0" } }), env, CTX);
  check("…and a reader's browser is", r.status === 204 && (await points()).length === before + 1);
}
r = await post(good, {});
check("no database bound is a 503, not a silent 204", r.status === 503, `status ${r.status}`);
r = await post(null, env, "OPTIONS");
check("a preflight is answered", r.status === 204 && r.headers.get("access-control-allow-methods"));

{
  const before = (await points()).length;
  const proxied = Object.assign(new Request("https://backend.invalid/api/e", {
    method: "POST", body: JSON.stringify(good),
    headers: { "x-wfsim-website": "usage-check", "x-wfsim-website-ip": "192.0.2.1" },
  }), { cf: { country: "US" } });
  r = await worker.fetch(proxied, { ...env, WEBSITE_PROXY_SECRET: "usage-check" }, CTX);
  const rows = await points();
  check("a trusted website proxy writes its usage point with unknown reader country",
    r.status === 204 && rows.length === before + 1 && rows.some((p) => p.country === "XX"));
  const proxiedGeo = Object.assign(new Request("https://backend.invalid/api/e", {
    method: "POST", body: JSON.stringify(good),
    headers: { "x-wfsim-website": "usage-check", "x-wfsim-website-ip": "192.0.2.1", "x-wfsim-website-country": "CN" },
  }), { cf: { country: "US" } });
  r = await worker.fetch(proxiedGeo, { ...env, WEBSITE_PROXY_SECRET: "usage-check" }, CTX);
  const rowsGeo = await points();
  check("a trusted website proxy with verified edge country preserves that country",
    r.status === 204 && rowsGeo.length === before + 2 && rowsGeo[rowsGeo.length - 1].country === "CN");
  const regionReq = Object.assign(new Request("https://backend.invalid/api/region", {
    method: "GET",
    headers: { "x-wfsim-website": "usage-check", "x-wfsim-website-ip": "192.0.2.1", "x-wfsim-website-country": "CN" },
  }), { cf: { country: "US" } });
  const regionRes = await worker.fetch(regionReq, { ...env, WEBSITE_PROXY_SECRET: "usage-check" }, CTX);
  const regionJson = await regionRes.json();
  check("a trusted website proxy with verified edge country answers /api/region with that country",
    regionRes.status === 200 && regionJson.country === "CN", JSON.stringify(regionJson));
}

// THE KEPT DAYS (worker/usage_days.js): one definition of a result, totals
// right, no visitor id written, and a day half written is written again.
const py = readFileSync(new URL("./usage.py", import.meta.url), "utf8").match(/^RESULTS = \(([^)]*)\)/m);
const pyResults = py ? [...py[1].matchAll(/"([^"]+)"/g)].map((m) => m[1]) : [];
check("the kept days and usage.py count a result the same way",
  JSON.stringify(pyResults) === JSON.stringify(USAGE_RESULTS), `${pyResults} vs ${USAGE_RESULTS}`);
const A = "a".repeat(32), B = "b".repeat(32), C = "c".repeat(32);
// THE LOG'S DAYS: the one before its first whole day, that day, and the next.
const dayAfter = (d) => new Date(Date.parse(d) + 86400000).toISOString().slice(0, 10);
const D0 = new Date(Date.parse(USAGE_LOG_FROM) - 86400000).toISOString().slice(0, 10);
const D1 = USAGE_LOG_FROM, D2 = dayAfter(D1), D3 = dayAfter(D2);
const pt = (day, cid, e, subject = "", country = "CN") => ({ day, cid, e, subject, country, n: 1 });
const fixture = [
  pt(D0, A, "app.boot"),
  pt(D1, A, "app.boot"),
  pt(D2, A, "app.boot"), pt(D2, A, "simulator.run", "torid"), pt(D2, A, "optimizer.run", "torid"),
  pt(D2, A, "builder.operator", "madurai"), pt(D2, A, "operator.run", "madurai"),
  pt(D2, B, "app.boot", "", "US"), pt(D2, B, "simulator.run", "furis", "US"),
  pt(D2, B, "operator.run", "naramon", "US"), pt(D2, B, "builder.operator", "", "US"),
  pt(D2, C, "app.view", "home"),
];
const keptDay = usageDayRows(D2, fixture);
check("unknown and invalid countries never become overseas",
  ["", "XX", "ZZ", "T1", "us", null].every((country) => usageMarket(country) === "unknown")
  && usageMarket("CN") === "china" && usageMarket("US") === "overseas");
{
  const mixed = [pt(D2, A, "app.boot", "", "CN"), pt(D2, A, "simulator.run", "torid", "XX"),
    pt(D2, B, "app.boot", "", "XX"), pt(D2, C, "app.boot", "", "US")];
  const classified = (rows) => usageDayRows(D2, rows).filter((r) => r.event === "visitors" && r.subject === "all")
    .map((r) => [r.market, r.visitors]).sort();
  check("unknown and mixed-location browsers keep one stable daily visitor count",
    JSON.stringify(classified(mixed)) === JSON.stringify([["overseas", 1], ["unknown", 2]])
    && JSON.stringify(classified(mixed)) === JSON.stringify(classified([...mixed].reverse())));
}
const cell = (event, subject, market) => (keptDay.find((o) => o.event === event && o.subject === subject
  && (!market || o.market === market)) || {}).visitors || 0;
check("a day counts its visitors, those with a result and those returning",
  cell("visitors", "all", "china") === 2 && cell("visitors", "all", "overseas") === 1
  && cell("visitors", "result", "china") === 1 && cell("visitors", "returning", "china") === 1
  && cell("simulator.run", "torid") === 1 && cell("visitors.country", "US") === 1, JSON.stringify(keptDay));
check("a weapon is tested once a day by a reader who simulated AND searched on it",
  cell("tested", "torid", "china") === 1 && cell("tested", "furis", "overseas") === 1, JSON.stringify(keptDay.filter((o) => o.event === "tested")));
check("an operator focus school counts once a day across builder edits and runs, ignoring empty subjects",
  cell("operator.used", "madurai", "china") === 1 && cell("operator.used", "naramon", "overseas") === 1
  && !keptDay.some((o) => o.event === "operator.used" && !o.subject),
  JSON.stringify(keptDay.filter((o) => o.event === "operator.used")));
check("…and no row carries a visitor id", !JSON.stringify(keptDay).includes(A));
const tail = keptDay[keptDay.length - 1];
check("…and its kept marker is the last row written", tail.event === "visitors" && tail.subject === "all");

// THE LOG (worker/usage_log.js): every point, under the hash; the browser's own
// erasure; each day it holds whole kept from it; the days past keeping dropped.
{
  const LIBRARY = await testDb("library");
  const logged = { LIBRARY };
  r = await post(good, logged);
  r = await post({ ...good, e: "app.boot", subject: "direct" }, logged);
  const rows = await LIBRARY.all("SELECT * FROM record_usage_events");
  check("every point lands in the log", r.status === 204 && rows.length === 2, JSON.stringify(rows));
  const other = "f".repeat(32);
  await post({ ...good, cid: other }, logged);
  const forget = (b, e = logged) => worker.fetch(new Request("https://wfsim.app/api/e/forget",
    { method: "POST", body: JSON.stringify(b) }), e, CTX);
  r = await forget({ cid: "me@example.com" });
  check("a forget that names no id is refused", r.status === 400);
  r = await forget({ cid });
  const j = await r.json();
  const left = await LIBRARY.all("SELECT visitor FROM record_usage_events");
  check("a browser's forget deletes its rows and says how many", r.status === 200 && j.deleted === 2, JSON.stringify(j));
  check("…and nobody else's", left.length === 1 && left[0].visitor === await usageVisitor(other));
  check("…answering any origin, so the desktop shell can ask", r.headers.get("access-control-allow-origin") === "*");
  r = await forget({ cid }, {});
  check("no database bound is a 503", r.status === 503);

  // THE FIXTURE, WRITTEN AS POINTS, and kept from the log.
  await LIBRARY.exec("DELETE FROM record_usage_events");
  for (const x of fixture) {
    await LIBRARY.run(`INSERT INTO record_usage_events (at, day, visitor, event, subject, route, lang, shell, release, country, n)
      VALUES (?, ?, ?, ?, ?, 'home', 'zh', 'web', 'r1', ?, 0)`, `${x.day}T12:00:00.000Z`, x.day, x.cid, x.e, x.subject, x.country);
  }
  const now = Date.parse(`${D3}T00:30:00Z`);
  const kept = await rollupUsage(logged, now);
  check("a run keeps every finished day it lacks, and not today",
    JSON.stringify(kept) === JSON.stringify([D1, D2]), JSON.stringify(kept));
  check("…and never a day before the log's first whole one, though the log holds part of it",
    !(await LIBRARY.get("SELECT 1 AS x FROM record_daily_usage_summaries WHERE day = ?", D0)));
  const cellOf = async (event, subject, market) => (await LIBRARY.get(
    "SELECT visitors, sampled FROM record_daily_usage_summaries WHERE day = ? AND event = ? AND subject = ? AND market = ?",
    D2, event, subject, market)) || {};
  check("…counting what the day's points count",
    (await cellOf("visitors", "all", "china")).visitors === 2 && (await cellOf("visitors", "returning", "china")).visitors === 1
    && (await cellOf("tested", "torid", "china")).visitors === 1
    && (await cellOf("operator.used", "madurai", "china")).visitors === 1
    && (await cellOf("operator.used", "naramon", "overseas")).visitors === 1);

  // POPULARITY: reads `operator.used` for Focus schools and ignores legacy `builder.operator` totals.
  await LIBRARY.run(`INSERT INTO record_daily_usage_summaries (day, event, subject, market, visitors, points, sampled)
    VALUES (?, 'builder.operator', 'vazarin', 'china', 4492, 4492, 0)`, D2);
  const prevCaches = globalThis.caches;
  globalThis.caches = { default: { match: async () => null, put: async () => {} } };
  try {
    const popRes = await worker.fetch(new Request("https://wfsim.app/api/popularity"), logged, CTX);
    const pop = await popRes.json();
    check("/api/popularity ranks operator schools from operator.used and excludes raw builder.operator rows",
      popRes.status === 200 && pop.ok && pop.operators?.madurai === 1 && pop.operators?.naramon === 1
      && !("vazarin" in (pop.operators || {})) && pop.scores?.torid === 1, JSON.stringify(pop));
  } finally {
    if (prevCaches === undefined) delete globalThis.caches; else globalThis.caches = prevCaches;
  }
  check("…and marked unsampled", (await cellOf("visitors", "all", "china")).sampled === 0);
  check("…and a second run keeps nothing again", (await rollupUsage(logged, now)).length === 0);
  await LIBRARY.exec(`DELETE FROM record_daily_usage_summaries WHERE day = '${D2}' AND event = 'visitors' AND subject = 'all'`);
  const redo = await rollupUsage(logged, now);
  check("…but a day without its marker is written again", JSON.stringify(redo) === JSON.stringify([D2]),
    JSON.stringify(redo));

  // THE LOG KEEPS ITS DAYS AND NO MORE.
  await rollupUsage(logged, now + (USAGE_LOG_DAYS + 1) * 86400000);
  check("a point past the log's days is dropped", (await LIBRARY.all("SELECT 1 FROM record_usage_events")).length === 0);
}

// THE DAILY CRON: a job that throws stops none of the others. The databases
// close once the cron's promise settles, so it must outlast every job: the
// rollup fails at once, and the slow accounts' purges must be done by then.
{
  const real = await testDb("accounts");
  await real.run("INSERT INTO entity_notices (kind, created_at, expires_at) VALUES ('everyone', ?, ?)",
    "2026-01-01T00:00:00.000Z", "2026-01-02T00:00:00.000Z");
  let pending = 0;
  const slow = (f) => async (...a) => { pending++; await new Promise((ok) => setTimeout(ok, 50)); try { return await f(...a); } finally { pending--; } };
  const stmt = (s) => ({ bind: (...a) => stmt(s.bind(...a)), all: slow(() => s.all()), first: slow(() => s.first()), run: slow(() => s.run()) });
  const ACCOUNTS = { ...real, prepare: (sql) => stmt(real.prepare(sql)) };
  const broken = { prepare: () => { throw new Error("library down"); } };
  const waits = [];
  const quiet = console.error;
  console.error = () => {};
  await worker.scheduled({ cron: "30 0 * * *" }, { LIBRARY: broken, ACCOUNTS }, { waitUntil: (p) => waits.push(p) });
  await Promise.allSettled(waits);
  const left = pending;
  await new Promise((ok) => setTimeout(ok, 200));
  console.error = quiet;
  check("a daily cron job that throws stops none of the others, and the cron outlasts them all",
    left === 0 && (await real.all("SELECT 1 FROM entity_notices")).length === 0, `${left} statement(s) still running`);
}

// EMBEDDED PANES & DEFAULT FLOORS: framed panes drop passive lifecycle events
// while keeping errors and explicit edits; Operator and Warframe builders do not
// report untouched read-only defaults or passive framed renders.
{
  const usageSrc = readFileSync("web/src/static/app/07-usage.js", "utf8");
  const runUsage = (embed) => {
    const sent = [];
    const store = new Map();
    const sandbox = {
      EMBED: embed, LANG: "zh", RELEASE_ID: "r1",
      location: { hostname: "wfsim.app", origin: "https://wfsim.app", pathname: "/operator" },
      navigator: { globalPrivacyControl: false, doNotTrack: "0", hardwareConcurrency: 8, userAgent: "Mozilla/5.0" },
      document: { prerendering: false, hidden: false, getElementById: () => ({}), addEventListener: () => {} },
      localStorage: { getItem: (k) => store.get(k) ?? null, setItem: (k, v) => store.set(k, v) },
      sessionStorage: { getItem: () => null, removeItem: () => {} },
      crypto: globalThis.crypto, performance: { now: () => 42, getEntriesByType: () => [] },
      window: { addEventListener: () => {}, __wfsimReady: true },
      addEventListener: () => {}, requestAnimationFrame: () => {},
      stripLocalePrefix: (p) => p,
      fetch: (_url, opts) => { sent.push(JSON.parse(opts.body)); return Promise.resolve({ ok: true }); },
    };
    runInNewContext(`${usageSrc}\nthis._track = track;`, sandbox);
    for (const [e, s] of [
      ["app.boot", "direct"], ["app.view", "operator"], ["app.usable", "operator"],
      ["view.weapon", "torid"], ["view.warframe", "rhino"], ["view.companion", "nautilus_prime"],
      ["view.mod", "serration"], ["view.arcane", "primary_merciless"],
      ["engine.ready", ""], ["account.state", "signed_out"], ["presets.saved", "presets"],
      ["road.probe", "direct_ok"], ["app.error", "script_app_1_1"],
      ["builder.operator", "madurai"], ["operator.run", "madurai"],
    ]) sandbox._track(e, s, 1);
    return sent.map((x) => x.e);
  };
  const embedded = runUsage(true), standalone = runUsage(false);
  check("framed panes suppress passive lifecycle and view points while keeping errors and explicit operator events",
    JSON.stringify(embedded) === JSON.stringify(["app.error", "builder.operator", "operator.run"])
    && standalone.includes("app.boot") && standalone.includes("app.view")
    && standalone.includes("view.weapon") && standalone.includes("view.warframe")
    && standalone.includes("view.mod") && standalone.includes("view.arcane")
    && standalone.includes("operator.run"),
    `embed=${JSON.stringify(embedded)} standalone=${JSON.stringify(standalone)}`);

  const opSrc = readFileSync("web/src/static/app/86-operator.js", "utf8");
  const wfSrc = readFileSync("web/src/static/app/84-warframe.js", "utf8");
  check("operator builder gates builder.operator on explicit edits or standalone saved presets",
    /const intentional = opUserEdited \|\| \(!EMBED && opHasSavedPreset\(\)\)/.test(opSrc)
    && /if \(req\.wielder\?\.operator\?\.school\) track\("operator\.run"/.test(opSrc));
  check("warframe builder skips builder.warframe on the read-only default preset, prototype frame and passive framed loads",
    /const isDefault = \(wfActive \|\| DEFAULT_PRESET_ID\) === DEFAULT_PRESET_ID/.test(wfSrc)
    && /const allowTrack = !isDefault && \(!EMBED \|\| wfEditedFrame === p\.frame\)/.test(wfSrc)
    && /p\.frame !== "prototype"/.test(wfSrc));
}

// ENTITY VIEW TELEMETRY + 28-DAY / 7-DAY TRUE DEDUPLICATED ROLLUP + /api/popularity
// + FALLBACK + BOARD PLANNER PREFERENCE + CONTENT EDITORIAL RADAR.
{
  for (const [e, subject] of [
    ["view.weapon", "torid"], ["view.warframe", "rhino"], ["view.companion", "nautilus_prime"],
    ["view.mod", "serration"], ["view.arcane", "primary_merciless"],
  ]) {
    const response = await post({ ...good, e, subject, n: 0 });
    check(`entity view usage event is accepted: ${e} ${subject}`, response.status === 204, `${e}:${subject}`);
  }
  check("popularity and trend windows are 28 and 7 days", POPULARITY_DAYS === 28 && TREND_DAYS === 7
    && USAGE_REACH_EVENTS.weapon.includes("view.weapon") && USAGE_REACH_EVENTS.weapon.includes("board.open"));

  const LIBRARY = await testDb("library");
  const logged = { LIBRARY };
  const addEv = async (day, visitor, event, subject, country = "CN") => {
    await LIBRARY.run(
      `INSERT INTO record_usage_events (at, day, visitor, event, subject, route, lang, shell, release, country, n)
       VALUES (?, ?, ?, ?, ?, 'weapons', 'zh', 'web', 'r1', ?, 0)`,
      `${day}T12:00:00.000Z`, day, visitor, event, subject, country,
    );
  };
  const v1 = "1".repeat(32), v2 = "2".repeat(32), v3 = "3".repeat(32), v4 = "4".repeat(32);
  // v1 hits torid on 5 different days across CN and US: must count as 1 in market='all' (and 1 in china, 1 in overseas).
  await addEv("2026-11-05", v1, "view.weapon", "torid", "CN");
  await addEv("2026-11-10", v1, "board.open", "torid", "US");
  await addEv("2026-11-15", v1, "builder.weapon", "torid", "CN");
  await addEv("2026-11-24", v1, "simulator.run", "torid", "US");
  await addEv("2026-11-28", v1, "optimizer.run", "torid", "CN");
  // v2 only does board.open on torid (recent) -> counts in reach (28d & 7d), NOT in tested!
  await addEv("2026-11-28", v2, "board.open", "torid", "CN");
  // v3 hits furis outside 7d but inside 28d via simulator.run -> counts in 28d reach & tested, NOT in 7d.
  await addEv("2026-11-10", v3, "simulator.run", "furis", "US");
  // Prototype warframe and companion prototypes must be excluded from reach snapshots; real ones kept.
  await addEv("2026-11-28", v1, "builder.warframe", "prototype", "CN");
  await addEv("2026-11-28", v1, "view.warframe", "rhino", "CN");
  await addEv("2026-11-28", v2, "builder.companion", "prototype_hound", "US");
  await addEv("2026-11-28", v2, "builder.companion", "prototype_companion", "US");
  await addEv("2026-11-28", v2, "builder.companion", "sentinel", "US");
  await addEv("2026-11-28", v2, "view.companion", "nautilus_prime", "US");
  // Mod, arcane, and operator events.
  await addEv("2026-11-28", v1, "view.mod", "serration", "CN");
  await addEv("2026-11-28", v2, "view.arcane", "primary_merciless", "US");
  await addEv("2026-11-28", v4, "operator.run", "madurai", "CN");
  // Pre-seed earlier days as kept so rollup writes 2026-11-28 directly.
  for (const prevDay of ["2026-11-05", "2026-11-10", "2026-11-15", "2026-11-24"]) {
    await LIBRARY.run(
      "INSERT INTO record_daily_usage_summaries (day, event, subject, market, visitors, points, sampled) VALUES (?, 'visitors', 'all', 'china', 1, 0, 0)",
      prevDay,
    );
  }
  const rolled = await rollupUsage(logged, Date.parse("2026-11-29T00:30:00Z"));
  check("rolling rollup processes finished day 2026-11-28", JSON.stringify(rolled) === JSON.stringify(["2026-11-28"]), JSON.stringify(rolled));

  const snap = async (event, subject, market) => (await LIBRARY.get(
    "SELECT visitors, points, sampled FROM record_daily_usage_summaries WHERE day = '2026-11-28' AND event = ? AND subject = ? AND market = ?",
    event, subject, market,
  )) || {};
  const toridAll = await snap("reach_28d.weapon", "torid", "all");
  const toridCn = await snap("reach_28d.weapon", "torid", "china");
  const toridOs = await snap("reach_28d.weapon", "torid", "overseas");
  const toridTestedAll = await snap("tested_28d.weapon", "torid", "all");
  const furis28 = await snap("reach_28d.weapon", "furis", "all");
  const furis7 = await snap("reach_7d.weapon", "furis", "all");
  check("cross-day and cross-market visitor counts once in reach_28d.weapon (market='all') and per market",
    toridAll.visitors === 2 && toridAll.points === 6 && toridAll.sampled === 0
    && toridCn.visitors === 2 && toridOs.visitors === 1,
    JSON.stringify({ toridAll, toridCn, toridOs }));
  check("breadth vs depth: board.open-only visitor counts in reach_28d.weapon but not tested_28d.weapon",
    toridAll.visitors === 2 && toridTestedAll.visitors === 1,
    JSON.stringify({ reach: toridAll, tested: toridTestedAll }));
  check("7-day rolling snapshot excludes activity older than 7 days while 28-day includes it",
    furis28.visitors === 1 && !furis7.visitors,
    JSON.stringify({ furis28, furis7 }));
  check("prototype warframe and companion prototypes are excluded from reach_28d snapshots",
    !(await snap("reach_28d.warframe", "prototype", "all")).visitors
    && (await snap("reach_28d.warframe", "rhino", "all")).visitors === 1
    && !(await snap("reach_28d.companion", "prototype_hound", "all")).visitors
    && !(await snap("reach_28d.companion", "prototype_companion", "all")).visitors
    && !(await snap("reach_28d.companion", "sentinel", "all")).visitors
    && (await snap("reach_28d.companion", "nautilus_prime", "all")).visitors === 1);

  const prevCaches = globalThis.caches;
  const cachedKeys = [];
  globalThis.caches = {
    default: {
      match: async () => null,
      put: async (req) => { cachedKeys.push(req.url); },
    },
  };
  try {
    const popAll = await (await worker.fetch(new Request("https://wfsim.app/api/popularity"), logged, CTX)).json();
    const popCn = await (await worker.fetch(new Request("https://wfsim.app/api/popularity?market=china"), logged, CTX)).json();
    const popOs = await (await worker.fetch(new Request("https://wfsim.app/api/popularity?market=overseas"), logged, CTX)).json();
    const popBad = await worker.fetch(new Request("https://wfsim.app/api/popularity?market=mars"), logged, CTX);
    check("/api/popularity returns 28-day exact reach, separates tested/mods/arcanes, and supports ?market=",
      popAll.ok && popAll.window_days === 28 && popAll.metric === "unique_visitors" && popAll.market === "all"
      && popAll.from === "2026-11-01" && popAll.to === "2026-11-28"
      && popAll.scores?.torid === 2 && popAll.scores?.furis === 1
      && popAll.tested?.torid === 1 && popAll.tested?.furis === 1
      && popAll.warframes?.rhino === 1 && !("prototype" in (popAll.warframes || {}))
      && popAll.companions?.nautilus_prime === 1 && !("prototype_hound" in (popAll.companions || {}))
      && popAll.operators?.madurai === 1
      && popAll.mods?.serration === 1 && popAll.arcanes?.primary_merciless === 1
      && popCn.market === "china" && popCn.scores?.torid === 2 && !("furis" in (popCn.scores || {}))
      && popOs.market === "overseas" && popOs.scores?.torid === 1 && popOs.scores?.furis === 1
      && popBad.status === 400
      && cachedKeys.some((u) => u.endsWith("/api/popularity"))
      && cachedKeys.some((u) => u.endsWith("/api/popularity?market=china"))
      && cachedKeys.some((u) => u.endsWith("/api/popularity?market=overseas")),
      JSON.stringify({ popAll, popCn, popOs, bad: popBad.status, cachedKeys }));

    // board_order_planner prefers reach_28d.weapon over daily tested sums.
    const planPop = await readWeaponPopularity(LIBRARY);
    check("readWeaponPopularity prefers exact reach_28d.weapon on latest finished day",
      planPop.get("torid") === 2 && planPop.get("furis") === 1, JSON.stringify([...planPop.entries()]));

    // Fallback when reach_28d.* has not been rolled up yet for the newest finished day.
    await LIBRARY.exec("DELETE FROM record_daily_usage_summaries WHERE event LIKE 'reach_%' OR event LIKE 'tested_%'");
    const popFallback = await (await worker.fetch(new Request("https://wfsim.app/api/popularity"), logged, CTX)).json();
    check("/api/popularity falls back cleanly to 28-day daily sums when reach_28d.* is absent",
      popFallback.ok && popFallback.window_days === 28 && popFallback.metric === "visitor_days"
      && popFallback.scores?.torid >= 1 && popFallback.tested?.torid === 1
      && popFallback.warframes?.rhino === 1 && !("prototype" in (popFallback.warframes || {}))
      && popFallback.operators?.madurai === 1,
      JSON.stringify(popFallback));
  } finally {
    if (prevCaches === undefined) delete globalThis.caches; else globalThis.caches = prevCaches;
  }

  // CONTENT EDITORIAL RADAR (scripts/content_radar.py) against a temporary PGlite DB.
  const dir = mkdtempSync(join(tmpdir(), "wfsim-content-radar-"));
  try {
    const pg = new PGlite(dir);
    await pg.exec(readFileSync("worker/pg/library.sql", "utf8").match(/CREATE TABLE IF NOT EXISTS record_usage_events \([\s\S]*?\n\);/)[0]);
    const putRadar = async (day, visitor, event, subject, country = "CN") => {
      await pg.query(
        `INSERT INTO record_usage_events (at, day, visitor, event, subject, route, lang, shell, release, country, n)
         VALUES ($1, $2, $3, $4, $5, 'weapons', 'zh', 'web', 'r1', $6, 0)`,
        [`${day}T12:00:00Z`, day, visitor, event, subject, country],
      );
    };
    const hA = "a".repeat(32), hB = "b".repeat(32), hC = "c".repeat(32), hD = "d".repeat(32), hE = "e".repeat(32);
    // Magistar family: hA touches BOTH magistar and sancti_magistar; hB touches only sancti_magistar.
    // True family deduplicated reach MUST be 2 (never 1 + 2 = 3!).
    await putRadar("2026-11-25", hA, "view.weapon", "magistar", "CN");
    await putRadar("2026-11-26", hA, "simulator.run", "sancti_magistar", "CN");
    await putRadar("2026-11-27", hB, "board.open", "sancti_magistar", "CN");
    // Surge weapon (torid): 1 visitor in week 1, 1 in week 2, 1 in week 3 (baseline_weekly = 1.0),
    // then 4 visitors in week 4 -> surge = 4 / (1.0 + 5) = 0.6667.
    await putRadar("2026-11-02", hA, "view.weapon", "torid", "US");
    await putRadar("2026-11-09", hA, "view.weapon", "torid", "US");
    await putRadar("2026-11-16", hA, "view.weapon", "torid", "US");
    for (const h of [hA, hB, hC, hD]) await putRadar("2026-11-25", h, "view.weapon", "torid", "US");
    await putRadar("2026-11-25", hA, "simulator.run", "torid", "US");
    // Mod and arcane lookup heat + excluded prototype check.
    await putRadar("2026-11-26", hE, "view.mod", "serration", "CN");
    await putRadar("2026-11-26", hE, "view.arcane", "primary_merciless", "US");
    await putRadar("2026-11-26", hE, "builder.warframe", "prototype", "CN");
    await pg.close();

    const python = process.platform === "win32" ? "python" : "python3";
    const envRadar = { ...process.env, PG_URL: "pglite:" + dir };
    const rAll = spawnSync(python, [
      "scripts/content_radar.py", "--before", "2026-11-29", "--days", "28", "--trend-days", "7",
      "--families", "--min-visitors", "3", "--prior", "5", "--json",
    ], { env: envRadar, encoding: "utf8" });
    const jAll = rAll.status === 0 ? JSON.parse(rAll.stdout) : {};
    const magFam = (jAll.families || []).find((f) => f.family === "Magistar");
    const toridRow = (jAll.popularity || []).find((x) => x.subject === "torid");
    const leaked = [hA, hB, hC, hD, hE].some((h) => rAll.stdout.includes(h));
    check("content_radar.py deduplicates Riven families across variants, computes 7d/21d surge, and leaks no visitor hashes",
      rAll.status === 0 && !leaked
      && magFam && magFam.reach === 2 && magFam.tested === 1 && magFam.low_confidence === true
      && toridRow && toridRow.reach === 4 && toridRow.tested === 1 && toridRow.recent === 4
      && toridRow.baseline_weekly === 1.0 && Math.abs(toridRow.surge - (4 / 6)) < 0.001
      && toridRow.low_confidence === false
      && (jAll.lookups?.mods || []).some((m) => m.subject === "serration" && m.reach === 1)
      && (jAll.lookups?.arcanes || []).some((a) => a.subject === "primary_merciless" && a.reach === 1)
      && !(jAll.popularity || []).some((x) => x.subject === "prototype"),
      rAll.stderr || rAll.stdout);

    const rCn = spawnSync(python, [
      "scripts/content_radar.py", "--before", "2026-11-29", "--market", "china", "--families", "--json",
    ], { env: envRadar, encoding: "utf8" });
    const jCn = rCn.status === 0 ? JSON.parse(rCn.stdout) : {};
    check("content_radar.py filters cleanly by market",
      rCn.status === 0 && jCn.market === "china"
      && (jCn.families || []).some((f) => f.family === "Magistar" && f.reach === 2)
      && !(jCn.popularity || []).some((x) => x.subject === "torid")
      && !(jCn.lookups?.arcanes || []).length,
      rCn.stderr || rCn.stdout);

    const rText = spawnSync(python, [
      "scripts/content_radar.py", "--before", "2026-11-29", "--families", "--slot", "melee",
    ], { env: envRadar, encoding: "utf8" });
    check("content_radar.py prints all four editorial sections cleanly",
      rText.status === 0 && rText.stdout.includes("28-Day Popularity")
      && rText.stdout.includes("Weapon Families") && rText.stdout.includes("Rising / Surge Radar")
      && rText.stdout.includes("Research Ratio Quadrants") && rText.stdout.includes("Mod & Arcane Lookup Heat"),
      rText.stderr || rText.stdout);
  } finally { rmSync(dir, { recursive: true, force: true }); }
}

if (failures) {
  console.log(`\n${failures} check(s) failed`);
  process.exit(1);
}
console.log("\nusage points: page and worker agree");
