// SPDX-License-Identifier: AGPL-3.0-or-later
// THE POPULARITY RANKING — docs/ANALYTICS.md §"Shown publicly". Every category
// ranks by exact 28-day deduplicated reach (`reach_28d.*`), with weapon test
// depth (`tested_28d.weapon`) exposed separately. When the latest finished day
// predates the rolling snapshots, falls back to 28-day daily sums.

import {
  POPULARITY_DAYS,
  USAGE_LOG_FROM,
  USAGE_REACH_EVENTS,
  USAGE_REACH_EXCLUDED_SUBJECTS,
} from "./usage_days.js";

const DAYS = POPULARITY_DAYS;
const VALID_MARKETS = new Set(["all", "china", "overseas"]);
const ROLLING_EVENTS = [
  "reach_28d.weapon", "reach_28d.warframe", "reach_28d.companion",
  "reach_28d.operator", "reach_28d.mod", "reach_28d.arcane",
  "tested_28d.weapon",
];
const FALLBACK_WEAPON_REACH = [
  "view.weapon", "board.open", "share.open", "builder.weapon",
  "simulator.start", "optimizer.start", "tested",
];
const FALLBACK_EVENTS = [
  ...new Set([
    ...FALLBACK_WEAPON_REACH,
    "view.warframe", "builder.warframe",
    "view.companion", "builder.companion",
    "operator.used", "view.mod", "view.arcane",
  ]),
];

const reply = (body, status, maxAge) => new Response(JSON.stringify(body), {
  status, headers: { "content-type": "application/json; charset=utf-8",
    "cache-control": maxAge ? `public, max-age=${maxAge}` : "no-store" } });

const mapOf = (rows, ev) => Object.fromEntries(
  rows.filter((r) => r.event === ev && Number(r.n) > 0).map((r) => [r.subject, Number(r.n)]),
);

function sumGroup(rows, events, excluded = []) {
  const allow = new Set(events);
  const skip = new Set(excluded);
  const out = {};
  for (const r of rows) {
    if (!allow.has(r.event) || skip.has(r.subject)) continue;
    const n = Number(r.n);
    if (n > 0) out[r.subject] = (out[r.subject] || 0) + n;
  }
  return out;
}

export async function popularity(request, env, ctx) {
  if (request.method !== "GET") return reply({ ok: false, error: "GET only" }, 405);
  if (!env.LIBRARY) return reply({ ok: false, error: "not offered here" }, 501);
  const url = new URL(request.url);
  const marketParam = url.searchParams.get("market");
  const market = marketParam == null || marketParam === "" ? "all" : marketParam;
  if (!VALID_MARKETS.has(market)) return reply({ ok: false, error: "bad market" }, 400);
  // ONE ANSWER AN HOUR at each edge per market: the totals move once a day.
  const cacheUrl = new URL("/api/popularity", request.url);
  if (market !== "all") cacheUrl.searchParams.set("market", market);
  const cache = typeof caches !== "undefined" ? caches.default : null;
  const key = cache ? new Request(cacheUrl.toString()) : null;
  const hit = key ? await cache.match(key) : null;
  if (hit) return hit;
  // THE WINDOW ENDS AT THE NEWEST FINISHED DAY, not today: a day is written
  // after midnight UTC, so "today" would always be an empty day in the window.
  const last = (await env.LIBRARY.prepare(
    "SELECT MAX(day) AS d FROM record_daily_usage_summaries WHERE event = 'visitors' AND subject = 'all'",
  ).first() || {}).d;

  let scores = {}, tested = {}, warframes = {}, companions = {}, operators = {}, mods = {}, arcanes = {};
  let from = null, to = null, metric = "unique_visitors";

  if (last) {
    const { results: rollingAll } = await env.LIBRARY.prepare(
      `SELECT event, subject, market, visitors AS n FROM record_daily_usage_summaries
       WHERE day = ? AND subject != '' AND (market = ? OR market = 'all')
         AND event IN (${ROLLING_EVENTS.map(() => "?").join(",")})`,
    ).bind(last, market, ...ROLLING_EVENTS).all();

    if (rollingAll.length) {
      const rows = rollingAll.filter((r) => r.market === market && Number(r.n) > 0);
      scores = mapOf(rows, "reach_28d.weapon");
      tested = mapOf(rows, "tested_28d.weapon");
      warframes = mapOf(rows, "reach_28d.warframe");
      companions = mapOf(rows, "reach_28d.companion");
      operators = mapOf(rows, "reach_28d.operator");
      mods = mapOf(rows, "reach_28d.mod");
      arcanes = mapOf(rows, "reach_28d.arcane");
      if (rows.length) {
        const winStart = new Date(Date.parse(`${last}T00:00:00Z`) - (DAYS - 1) * 86_400_000).toISOString().slice(0, 10);
        from = winStart < USAGE_LOG_FROM ? USAGE_LOG_FROM : winStart;
        to = last;
      }
    } else {
      metric = "visitor_days";
      const after = new Date(Date.parse(`${last}T00:00:00Z`) - DAYS * 86_400_000).toISOString().slice(0, 10);
      const marketWhere = market === "all" ? "" : " AND market = ?";
      const binds = market === "all" ? [...FALLBACK_EVENTS, after] : [...FALLBACK_EVENTS, after, market];
      const { results } = await env.LIBRARY.prepare(
        `SELECT event, subject, SUM(visitors) AS n, MIN(day) AS first FROM record_daily_usage_summaries
         WHERE event IN (${FALLBACK_EVENTS.map(() => "?").join(",")}) AND subject != '' AND day > ?${marketWhere}
         GROUP BY event, subject`,
      ).bind(...binds).all();
      scores = sumGroup(results, FALLBACK_WEAPON_REACH);
      tested = sumGroup(results, ["tested"]);
      warframes = sumGroup(results, ["view.warframe", "builder.warframe"], USAGE_REACH_EXCLUDED_SUBJECTS.warframe);
      companions = sumGroup(results, ["view.companion", "builder.companion"], USAGE_REACH_EXCLUDED_SUBJECTS.companion);
      operators = sumGroup(results, ["operator.used"]);
      mods = sumGroup(results, ["view.mod"]);
      arcanes = sumGroup(results, ["view.arcane"]);
      const anyDays = results.filter((r) => Number(r.n) > 0).map((r) => r.first).sort();
      from = anyDays[0] || null;
      to = anyDays.length ? last : null;
    }
  }

  const res = reply({
    ok: true,
    window_days: DAYS,
    market,
    metric,
    from,
    to,
    events: USAGE_REACH_EVENTS.weapon,
    scores,
    tested,
    warframes,
    companions,
    operators,
    mods,
    arcanes,
  }, 200, 3600);
  if (key && ctx) ctx.waitUntil(cache.put(key, res.clone()));
  return res;
}
