// ---- USAGE DAYS ---------------------------------------------------------------
//
// docs/ANALYTICS.md §Retention. The usage log keeps 90 days, so once a day the
// worker's cron reads each finished UTC day it has not yet kept and writes that
// day's TOTALS into `usage_days` (worker/pg/library.sql). Totals only: a visitor
// never leaves the log. THE LOG IS THE ONLY SOURCE: a day it does not hold whole
// is never written, since a day kept short is a dip that never happened.
//
// IT FILLS EVERY MISSING DAY STILL IN THE LOG, not just yesterday, so a missed
// run is made up by the next. A day is written once and never revised: its
// numbers are final when it ends.

import { purgeUsageLog } from "./usage_log.js";

/// A RESULT, as opposed to a page opened. `scripts/usage.py` holds the same list
/// and `check_usage_events` holds the two equal: a day kept under another
/// definition is a trend that moves for no reason.
export const USAGE_RESULTS = ["builder.weapon", "builder.warframe", "builder.operator", "builder.riven",
  "simulator.run", "optimizer.run"];
/// A WEAPON TESTED: a simulation or a search that finished on it. Kept per
/// weapon as one visitor count, so a reader who did both on one day is ONE —
/// the popularity ranking reads it (`worker/popularity.js`).
export const USAGE_TESTED = ["simulator.run", "optimizer.run"];
/// AN OPERATOR FOCUS SCHOOL USED: configured intentionally in the Operator
/// builder or active in a finished simulation or search. Kept per school as one
/// visitor count per day so both actions on one day count once
/// (`worker/popularity.js`).
export const USAGE_OPERATOR_USED = ["builder.operator", "operator.run"];
/// POPULARITY AND TREND WINDOWS: 28 days (four full weeks) avoids day-of-week
/// cycle bias; 7 days (one full week) nests cleanly inside it.
export const POPULARITY_DAYS = 28;
export const TREND_DAYS = 7;
/// BREADTH (REACH) EVENT SETS PER CATEGORY: any engagement with an item inside
/// the rolling window counts each browser once across days and markets.
export const USAGE_REACH_EVENTS = {
  weapon: [
    "view.weapon", "board.open", "share.open", "builder.weapon",
    "simulator.start", "optimizer.start", "simulator.run", "optimizer.run",
  ],
  warframe: ["view.warframe", "builder.warframe"],
  companion: ["view.companion", "builder.companion"],
  operator: [...USAGE_OPERATOR_USED],
  mod: ["view.mod"],
  arcane: ["view.arcane"],
};
/// PROTOTYPE SUBJECTS EXCLUDED FROM REACH ROLLUPS: generic template slots are
/// never ranked beside real frames or companions.
export const USAGE_REACH_EXCLUDED_SUBJECTS = {
  warframe: ["prototype"],
  companion: ["prototype_companion", "prototype_hound", "prototype_moa", "sentinel"],
};
/// DEPTH (TESTED) EVENT SET: finished simulations or searches, separate from
/// broad browsing/builder reach.
export const USAGE_DEPTH_EVENTS = {
  weapon: [...USAGE_TESTED],
};
/// THE LOG'S FIRST WHOLE DAY: its first point is 2026-10-15T06:05Z, so that day
/// holds only its last eighteen hours.
export const USAGE_LOG_FROM = "2026-10-16";
const CHECK_RELEASE = "deploy-check";
/// "Returning" is a visitor seen on any of the seven days before.
const RETURN_DAYS = 7;
/// A RUN'S SHARE OF THE BACKLOG: a run after a long outage stays short, and the
/// next run takes the rest.
const DAYS_PER_RUN = 10;
/// ONE STATEMENT A BATCH: each statement is its own round trip, and a day sent
/// a row at a time outlived the cron.
const BATCH_ROWS = 500;

const DAY_MS = 86400000;
const dayOf = (ms) => new Date(ms).toISOString().slice(0, 10);
export const usageMarket = (country) => country === "CN" ? "china"
  : /^[A-Z]{2}$/.test(country || "") && !["XX", "ZZ"].includes(country) ? "overseas" : "unknown";

/// A DAY'S ROWS FROM THE LOG — every point, so `n` is a count.
async function logRows(env, from, next) {
  const { results } = await env.LIBRARY.prepare(`
    SELECT day, visitor AS cid, event AS e, subject, country, COUNT(*) AS n
    FROM record_usage_events WHERE day >= ? AND day < ? AND release != ?
    GROUP BY day, visitor, event, subject, country`).bind(from, next, CHECK_RELEASE).all();
  return results;
}

/// ONE DAY'S ROWS, as `usage_days` holds them: per (event, subject, market) the
/// visitors and the points; and the derived visitor counts under event
/// `visitors` — `all`, `result`, `returning` — `visitors.country`, and per
/// weapon `tested`.
export function usageDayRows(day, rows) {
  const before = new Set(), today = new Map();
  const out = new Map();
  const add = (event, subject, mkt, cid, points) => {
    const k = `${event}\n${subject}\n${mkt}`;
    const o = out.get(k) || { event, subject, market: mkt, cids: new Set(), points: 0 };
    o.cids.add(cid);
    o.points += points;
    out.set(k, o);
  };
  for (const r of rows) {
    if (r.day.slice(0, 10) !== day) { before.add(r.cid); continue; }
    const mkt = usageMarket(r.country);
    add(r.e, r.subject || "", mkt, r.cid, Number(r.n));
    if (USAGE_TESTED.includes(r.e) && r.subject) add("tested", r.subject, mkt, r.cid, Number(r.n));
    if (USAGE_OPERATOR_USED.includes(r.e) && r.subject) add("operator.used", r.subject, mkt, r.cid, Number(r.n));
    const v = today.get(r.cid) || { markets: new Set(), countries: new Set(), result: false };
    v.markets.add(mkt);
    v.countries.add(r.country || "");
    if (USAGE_RESULTS.includes(r.e)) v.result = true;
    today.set(r.cid, v);
  }
  for (const [cid, v] of today) {
    const mkt = v.markets.size === 1 ? [...v.markets][0] : "unknown";
    const country = v.countries.size === 1 ? [...v.countries][0] : "";
    add("visitors", "all", mkt, cid, 0);
    if (v.result) add("visitors", "result", mkt, cid, 0);
    if (before.has(cid)) add("visitors", "returning", mkt, cid, 0);
    add("visitors.country", country, mkt, cid, 0);
  }
  const last = (o) => (o.event === "visitors" && o.subject === "all" ? 1 : 0);
  return [...out.values()].sort((a, b) => last(a) - last(b)).map((o) => ({ day, event: o.event, subject: o.subject, market: o.market,
    visitors: o.cids.size, points: Math.round(o.points), sampled: 0 }));
}

/// EXACT ROLLING 28-DAY AND 7-DAY DEDUPLICATED SNAPSHOTS for `day`: one SQL
/// scan over `[day - 27d, day]` writes `reach_28d.*`, `reach_7d.*`,
/// `tested_28d.weapon`, and `tested_7d.weapon` for both `market = 'all'` (true
/// cross-market distinct visitors) and per-market (`china`, `overseas`,
/// `unknown`). `sampled = 1` when the window starts before `USAGE_LOG_FROM`.
export async function rollingWindowRows(env, day) {
  const dayMs = Date.parse(`${day}T00:00:00Z`);
  const start28 = dayOf(dayMs - (POPULARITY_DAYS - 1) * DAY_MS);
  const start7 = dayOf(dayMs - (TREND_DAYS - 1) * DAY_MS);
  const queryStart28 = start28 < USAGE_LOG_FROM ? USAGE_LOG_FROM : start28;
  const queryStart7 = start7 < USAGE_LOG_FROM ? USAGE_LOG_FROM : start7;
  const sampled28 = start28 < USAGE_LOG_FROM ? 1 : 0;
  const sampled7 = start7 < USAGE_LOG_FROM ? 1 : 0;

  const params = [queryStart28, day, CHECK_RELEASE, queryStart7];
  const bindText = (v) => { params.push(v); return `?${params.length}::text`; };
  const inList = (list) => `(${list.map(bindText).join(", ")})`;
  const allEvents = [...new Set([
    ...Object.values(USAGE_REACH_EVENTS).flat(),
    ...Object.values(USAGE_DEPTH_EVENTS).flat(),
  ])];
  const catCases = Object.entries(USAGE_REACH_EVENTS).map(([cat, events]) => {
    const excl = USAGE_REACH_EXCLUDED_SUBJECTS[cat];
    const guard = excl && excl.length ? ` AND subject NOT IN ${inList(excl)}` : "";
    return `WHEN event IN ${inList(events)}${guard} THEN ${bindText(cat)}`;
  }).join("\n        ");
  const testedIn = inList(USAGE_DEPTH_EVENTS.weapon);
  const allEventsIn = inList(allEvents);

  const sql = `
    WITH base AS (
      SELECT
        day,
        CASE
          ${catCases}
          ELSE NULL
        END AS cat,
        CASE WHEN event IN ${testedIn} THEN 1 ELSE 0 END AS is_tested,
        subject,
        visitor,
        CASE
          WHEN country = 'CN' THEN 'china'
          WHEN country ~ '^[A-Z]{2}$' AND country NOT IN ('XX', 'ZZ') THEN 'overseas'
          ELSE 'unknown'
        END AS market
      FROM record_usage_events
      WHERE day >= ?1::text AND day <= ?2::text AND release != ?3::text
        AND event IN ${allEventsIn}
        AND subject != ''
    )
    SELECT 'reach_28d.' || cat AS event, subject, 'all' AS market,
           COUNT(DISTINCT visitor) AS visitors, COUNT(*) AS points, 28 AS win
    FROM base WHERE cat IS NOT NULL GROUP BY cat, subject
    UNION ALL
    SELECT 'reach_28d.' || cat AS event, subject, market,
           COUNT(DISTINCT visitor) AS visitors, COUNT(*) AS points, 28 AS win
    FROM base WHERE cat IS NOT NULL GROUP BY cat, subject, market
    UNION ALL
    SELECT 'reach_7d.' || cat AS event, subject, 'all' AS market,
           COUNT(DISTINCT visitor) AS visitors, COUNT(*) AS points, 7 AS win
    FROM base WHERE cat IS NOT NULL AND day >= ?4::text GROUP BY cat, subject
    UNION ALL
    SELECT 'reach_7d.' || cat AS event, subject, market,
           COUNT(DISTINCT visitor) AS visitors, COUNT(*) AS points, 7 AS win
    FROM base WHERE cat IS NOT NULL AND day >= ?4::text GROUP BY cat, subject, market
    UNION ALL
    SELECT 'tested_28d.weapon' AS event, subject, 'all' AS market,
           COUNT(DISTINCT visitor) AS visitors, COUNT(*) AS points, 28 AS win
    FROM base WHERE is_tested = 1 GROUP BY subject
    UNION ALL
    SELECT 'tested_28d.weapon' AS event, subject, market,
           COUNT(DISTINCT visitor) AS visitors, COUNT(*) AS points, 28 AS win
    FROM base WHERE is_tested = 1 GROUP BY subject, market
    UNION ALL
    SELECT 'tested_7d.weapon' AS event, subject, 'all' AS market,
           COUNT(DISTINCT visitor) AS visitors, COUNT(*) AS points, 7 AS win
    FROM base WHERE is_tested = 1 AND day >= ?4::text GROUP BY subject
    UNION ALL
    SELECT 'tested_7d.weapon' AS event, subject, market,
           COUNT(DISTINCT visitor) AS visitors, COUNT(*) AS points, 7 AS win
    FROM base WHERE is_tested = 1 AND day >= ?4::text GROUP BY subject, market`;

  const { results } = await env.LIBRARY.prepare(sql).bind(...params).all();
  return results.map((r) => ({
    day,
    event: r.event,
    subject: r.subject,
    market: r.market,
    visitors: Number(r.visitors),
    points: Math.round(Number(r.points)),
    sampled: Number(r.win) === POPULARITY_DAYS ? sampled28 : sampled7,
  }));
}

/// KEEP EVERY FINISHED DAY THE TABLE LACKS, then drop the log past its time.
/// Returns the days written.
export async function rollupUsage(env, now = Date.now()) {
  if (!env.LIBRARY) return [];
  const written = await keepDays(env, now);
  await purgeUsageLog(env, now);
  return written;
}

async function keepDays(env, now) {
  const today = dayOf(now);
  // A DAY IS KEPT ONCE ITS `visitors`/`all` ROW IS: written last, so a run that
  // stopped part way leaves the day to be written again whole.
  const kept = new Set((await env.LIBRARY.prepare(
    "SELECT day FROM record_daily_usage_summaries WHERE event = 'visitors' AND subject = 'all'").all()).results.map((r) => r.day));
  const logged = (await env.LIBRARY.prepare("SELECT DISTINCT day FROM record_usage_events WHERE day >= ?")
    .bind(USAGE_LOG_FROM).all()).results.map((r) => r.day);
  const days = logged.filter((d) => d < today && !kept.has(d)).sort().slice(0, DAYS_PER_RUN);
  const written = [];
  for (const day of days) {
    const from = dayOf(Date.parse(day) - RETURN_DAYS * DAY_MS);
    const next = dayOf(Date.parse(day) + DAY_MS);
    const daily = usageDayRows(day, await logRows(env, from, next));
    if (!daily.length) continue;
    const rolling = await rollingWindowRows(env, day);
    const out = [...rolling, ...daily];
    const put = (part) => env.LIBRARY.prepare(`INSERT INTO record_daily_usage_summaries
      (day, event, subject, market, visitors, points, sampled) VALUES ${part.map(() => "(?, ?, ?, ?, ?, ?, ?)").join(", ")}
      ON CONFLICT (day, event, subject, market) DO UPDATE SET
        visitors = excluded.visitors, points = excluded.points, sampled = excluded.sampled`)
      .bind(...part.flatMap((o) => [o.day, o.event, o.subject, o.market, o.visitors, o.points, o.sampled]));
    for (let i = 0; i < out.length; i += BATCH_ROWS) await put(out.slice(i, i + BATCH_ROWS)).run();
    written.push(day);
  }
  return written;
}
