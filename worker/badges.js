// SPDX-License-Identifier: AGPL-3.0-or-later
// THE CONTRIBUTOR BADGES — worker/pg/badge_archive.sql. A closed
// calendar period is archived with its final ranking, the top twenty accounts are
// granted one ranking badge each, and each UTC day an account settled points in
// counts toward the long-term contribution badges.
//
// THIS PASS ONLY WRITES BADGES: it never reads or reorders the compute queue, and
// it does nothing unless the worker sets `BADGES_ARCHIVE=1`. Idempotency is the
// database's own keys: a period with `settled_at`, an award already recorded and a
// day with its row are written once, so a repeated settlement — or one that
// stopped part way — grants nothing twice.
import { periodStarts } from "./contribution.js";
import { iso } from "./instant.js";

/// THE ARCHIVE'S SWITCH: the owner sets `BADGES_ARCHIVE=1` on the worker, and a
/// deployment without it records no badge and touches no table.
export const badgesArchiveOn = (env) => env.BADGES_ARCHIVE === "1";

/// A CLOSED PERIOD IS SETTLED ONLY AFTER ITS LAST HOUR IS CREDITED, which happens
/// at that hour's rollover: a week whose last hour has not landed yet would
/// otherwise lose every point in it.
export const BADGE_GRACE_MS = 3_600_000;

const DAY_MS = 86_400_000, WEEK_MS = 7 * DAY_MS;
/// Work is counted in billionths of a point (engine/src/fight/gas.rs prices it).
const WORK_PER_POINT = 1e9;
/// THE CATALOG: the badges the site publishes, and the only place their ids,
/// English names and thresholds are written. A ranking badge names the ranks of
/// its period it covers and is granted as it stands; the long-term one names the
/// UTC days contributed it marks, and `contributionBadge` writes its awards as
/// `contribution_<days>` from them. `shape`, `glyph` and `tone` are what a badge
/// draws itself with, and `GET /api/badges` returns this list as it stands.
export const BADGES = [
  { id: "weekly_champion", name: "Weekly Champion", kind: "week", ranks: [1, 1], shape: "circle", glyph: "W", tone: 3 },
  { id: "weekly_top3", name: "Weekly Top 3", kind: "week", ranks: [2, 3], shape: "circle", glyph: "W", tone: 2 },
  { id: "weekly_top10", name: "Weekly Top 10", kind: "week", ranks: [4, 10], shape: "circle", glyph: "W", tone: 1 },
  { id: "weekly_top20", name: "Weekly Top 20", kind: "week", ranks: [11, 20], shape: "circle", glyph: "W", tone: 0 },
  { id: "monthly_champion", name: "Monthly Champion", kind: "month", ranks: [1, 1], shape: "circle", glyph: "M", tone: 3 },
  { id: "monthly_top3", name: "Monthly Top 3", kind: "month", ranks: [2, 3], shape: "circle", glyph: "M", tone: 2 },
  { id: "monthly_top10", name: "Monthly Top 10", kind: "month", ranks: [4, 10], shape: "circle", glyph: "M", tone: 1 },
  { id: "monthly_top20", name: "Monthly Top 20", kind: "month", ranks: [11, 20], shape: "circle", glyph: "M", tone: 0 },
  { id: "contribution", name: "Long-Term Contribution", kind: "day", ranks: null, stages: [7, 30, 90, 180, 365], shape: "shield", glyph: "V", tone: 0 },
];
/// THE RANKING BADGES, ordered per period by the last rank they cover: a rank
/// earns the first badge whose last rank it does not pass, so the catalog may
/// list them in any order.
const RANKING = BADGES.filter((b) => b.ranks);
const TIERS = {
  week: RANKING.filter((b) => b.kind === "week").sort((x, y) => x.ranks[1] - y.ranks[1]).map((b) => [b.ranks[1], b.id]),
  month: RANKING.filter((b) => b.kind === "month").sort((x, y) => x.ranks[1] - y.ranks[1]).map((b) => [b.ranks[1], b.id]),
};
/// The last rank the archive grants; one past it is archived and wins nothing.
const RANK_LIMIT = Math.max(...RANKING.map((b) => b.ranks[1]));
/// THE LONG-TERM BADGE'S THRESHOLDS, in UTC days contributed: the first five are
/// named for their day, and each further whole 365 days adds a star.
const LONG_TERM = BADGES.find((b) => b.kind === "day").stages;

/// THE PERIOD THAT CLOSED BEFORE `now`: the Monday-to-Monday week, or the
/// 1st-to-1st month, both UTC — `worker/contribution.js` `periodStarts` owns that
/// calendar, so the page and the archive never disagree about where a week ends.
export function closedWindow(kind, now = Date.now()) {
  const { week, month } = periodStarts(now);
  if (kind === "week") {
    const end = Date.parse(week + "T00:00:00Z");
    return { starts_at: iso(end - WEEK_MS), ends_at: iso(end) };
  }
  if (kind !== "month") return null;
  const end = new Date(month + "T00:00:00Z");
  return { starts_at: iso(Date.UTC(end.getUTCFullYear(), end.getUTCMonth() - 1, 1)), ends_at: iso(end.getTime()) };
}

/// THE DAY THAT CLOSED BEFORE `now`, and whether its last hour is credited yet.
export function closedDay(now = Date.now()) {
  const start = Math.floor((now - DAY_MS) / DAY_MS) * DAY_MS;
  return {
    day: iso(start).slice(0, 10), starts_at: iso(start), ends_at: iso(start + DAY_MS),
    ready: now >= start + DAY_MS + BADGE_GRACE_MS,
  };
}

/// THE RANKING BADGE `rank` EARNS in `kind`'s period, or null past the last one.
export function rankBadge(kind, rank) {
  const tier = (TIERS[kind] || []).find(([upTo]) => rank <= upTo);
  return tier ? tier[1] : null;
}

/// THE LONG-TERM BADGE A CONTRIBUTION LENGTH EARNS: its day for the first five,
/// and one star for each whole year past them.
function contributionBadge(days) {
  if (days < 365) return `contribution_${days}`;
  return days === 365 ? "contribution_365" : `contribution_365_star${days / 365 - 1}`;
}

/// THE PERIOD'S FINAL TABLE — `[{ account, rank, points }]` — from the hourly
/// ledger through the ownership span that held each device inside the window:
/// the join `worker/contribution.js` `spanWork` makes for the live ranking. A
/// device the library refuses counts for nobody, and a span whose account is gone
/// is not read. Points are floored once per account, as the page floors them, and
/// a tie breaks by account id so the same window always yields the same table.
export async function periodStanding(env, from, until) {
  if (!env.ACCOUNTS || !env.LIBRARY) return [];
  const fromHour = from.slice(0, 13), untilHour = until.slice(0, 13);
  const { results: spans } = await env.ACCOUNTS.prepare(
    `SELECT verifier, account, from_hour, until_hour FROM record_compute_device_ownership_intervals
      WHERE account IS NOT NULL AND from_hour < ?2::text AND (until_hour IS NULL OR until_hour > ?1::text)`,
  ).bind(fromHour, untilHour).all();
  if (!spans.length) return [];
  const { results: devices } = await env.LIBRARY.prepare(
    `SELECT id FROM entity_compute_devices
      WHERE banned = 0 AND id IN (SELECT jsonb_array_elements_text((?1::text)::jsonb))`,
  ).bind(JSON.stringify([...new Set(spans.map((s) => s.verifier))])).all();
  const held = new Set(devices.map((d) => d.id));
  const rows = [];
  for (const s of spans) {
    if (!held.has(s.verifier)) continue;
    const f = s.from_hour > fromHour ? s.from_hour : fromHour;
    const u = s.until_hour && s.until_hour < untilHour ? s.until_hour : untilHour;
    if (f < u) rows.push({ v: s.verifier, a: s.account, f, u });
  }
  if (!rows.length) return [];
  const { results } = await env.LIBRARY.prepare(
    `SELECT s.a AS account, SUM(h.work) AS work
       FROM jsonb_to_recordset((?1::text)::jsonb) AS s(v text, a text, f text, u text)
       LEFT JOIN record_hourly_compute_totals h ON h.verifier = s.v COLLATE "C"
         AND h.hour >= s.f COLLATE "C" AND h.hour < s.u COLLATE "C"
      GROUP BY s.a`,
  ).bind(JSON.stringify(rows)).all();
  const table = [];
  for (const r of results) {
    const points = Math.floor((r.work || 0) / WORK_PER_POINT);
    if (points > 0) table.push({ account: r.account, rank: 0, points });
  }
  table.sort((x, y) => y.points - x.points || (x.account < y.account ? -1 : 1));
  table.forEach((r, i) => { r.rank = i + 1; });
  return table;
}

/// ONE CLOSED PERIOD SETTLED: the ranking archived, each of its top twenty
/// granted its badge once, and its counts raised by that grant. A period already
/// settled returns at once; one whose last hour has not been credited is left for
/// a later pass. `awards` counts the grants this call wrote.
export async function settlePeriod(env, kind, now = Date.now()) {
  const window = closedWindow(kind, now);
  if (!window || !env.ACCOUNTS || !env.LIBRARY) return null;
  const A = env.ACCOUNTS;
  const done = await A.prepare(
    "SELECT id, settled_at FROM record_badge_periods WHERE kind = ?1 AND starts_at = ?2",
  ).bind(kind, window.starts_at).first();
  if (done && done.settled_at) return { kind, ...window, settled: true, already: true, awards: 0 };
  if (now < Date.parse(window.ends_at) + BADGE_GRACE_MS) return { kind, ...window, settled: false, awards: 0 };
  const rankings = await periodStanding(env, window.starts_at, window.ends_at);
  const grants = rankings.filter((r) => r.rank <= RANK_LIMIT)
    .map((r) => ({ a: r.account, b: rankBadge(kind, r.rank), r: r.rank, p: r.points }));
  const at = iso(now);
  // THE PERIOD, ITS GRANTS AND THEIR COUNTS IN ONE STATEMENT: the counts rise
  // only for awards this statement actually inserted, so a repeated settlement
  // adds nothing. `settled_at` is written next, so a crash between the two leaves
  // a period that settles again without granting twice.
  const { meta } = await A.prepare(
    `WITH p AS (
       INSERT INTO record_badge_periods (kind, starts_at, ends_at, rankings)
       VALUES (?1::text, ?2::text, ?3::text, (?4::text)::jsonb)
       ON CONFLICT (kind, starts_at) DO UPDATE
         SET ends_at = excluded.ends_at, rankings = excluded.rankings
         WHERE record_badge_periods.settled_at IS NULL
       RETURNING id
     ), g AS (
       SELECT * FROM jsonb_to_recordset((?5::text)::jsonb) AS g(a text, b text, r bigint, p bigint)
     ), a AS (
       INSERT INTO record_badge_awards (account, badge_id, period_id, rank, points, awarded_at)
       SELECT g.a, g.b, p.id, g.r, g.p, ?6::text FROM p, g
       ON CONFLICT DO NOTHING
       RETURNING account, badge_id
     )
     INSERT INTO state_account_badge_counts (account, badge_id, count, first_at, last_at)
     SELECT a.account, a.badge_id, 1, ?6::text, ?6::text FROM a
     ON CONFLICT (account, badge_id) DO UPDATE
       SET count = state_account_badge_counts.count + 1, last_at = excluded.last_at`,
  ).bind(kind, window.starts_at, window.ends_at, JSON.stringify(rankings), JSON.stringify(grants), at).run();
  await A.prepare(
    "UPDATE record_badge_periods SET settled_at = ?1 WHERE kind = ?2 AND starts_at = ?3 AND settled_at IS NULL",
  ).bind(at, kind, window.starts_at).run();
  return { kind, ...window, settled: true, already: false, rows: rankings.length, awards: meta.changes };
}

/// THE DAYS AN ACCOUNT SETTLED POINTS IN are what the long-term badges count, so
/// one run writes the previous UTC day once its last hour is credited. A day
/// nobody contributed in has no row and is read again on the next pass; the read
/// is one indexed scan of a window smaller than a day.
export async function settleDays(env, now = Date.now()) {
  if (!env.ACCOUNTS || !env.LIBRARY) return 0;
  const { day, starts_at, ends_at, ready } = closedDay(now);
  if (!ready) return 0;
  const A = env.ACCOUNTS;
  if (await A.prepare("SELECT 1 AS any FROM record_contribution_days WHERE day = ?1 LIMIT 1").bind(day).first()) return 0;
  const rows = (await periodStanding(env, starts_at, ends_at)).map((r) => ({ a: r.account, p: r.points }));
  if (!rows.length) return 0;
  const { meta } = await A.prepare(
    `INSERT INTO record_contribution_days (account, day, points, settled_at)
     SELECT x.a, ?2::text, x.p, ?3::text
       FROM jsonb_to_recordset((?1::text)::jsonb) AS x(a text, p bigint)
     ON CONFLICT (account, day) DO NOTHING`,
  ).bind(JSON.stringify(rows), day, iso(now)).run();
  return meta.changes;
}

/// THE LONG-TERM BADGES: an account's number of contributed days, read as the
/// order of its rows in `record_contribution_days`. Crossing a threshold grants
/// that badge once; past 365 days each further whole year adds a star.
export async function settleContribution(env, now = Date.now()) {
  if (!env.ACCOUNTS) return 0;
  const A = env.ACCOUNTS;
  const { results: crossed } = await A.prepare(
    `WITH d AS (
       SELECT account, ROW_NUMBER() OVER (PARTITION BY account ORDER BY day) AS days
         FROM record_contribution_days
     )
     SELECT account, days FROM d
      WHERE days IN (${LONG_TERM.join(", ")}) OR (days > 365 AND days % 365 = 0)`,
  ).all();
  if (!crossed.length) return 0;
  const at = iso(now);
  const grants = crossed.map((r) => ({ a: r.account, b: contributionBadge(Number(r.days)), p: Number(r.days) }));
  const { meta } = await A.prepare(
    `WITH g AS (
       SELECT * FROM jsonb_to_recordset((?1::text)::jsonb) AS g(a text, b text, p bigint)
     ), a AS (
       INSERT INTO record_badge_awards (account, badge_id, rank, points, awarded_at)
       SELECT g.a, g.b, NULL, g.p, ?2::text FROM g
       ON CONFLICT (account, badge_id) WHERE period_id IS NULL DO NOTHING
       RETURNING account, badge_id
     )
     INSERT INTO state_account_badge_counts (account, badge_id, count, first_at, last_at)
     SELECT a.account, a.badge_id, 1, ?2::text, ?2::text FROM a
     ON CONFLICT (account, badge_id) DO NOTHING`,
  ).bind(JSON.stringify(grants), at).run();
  return meta.changes;
}

/// THE CRON'S WHOLE PASS, in the order the data allows: the closed day, the
/// long-term badges its days reach, then the closed week and month. It returns
/// what it wrote so a run can be read in the log.
export async function settleBadges(env, now = Date.now()) {
  if (!env.ACCOUNTS || !env.LIBRARY) return null;
  const days = await settleDays(env, now);
  const contribution = await settleContribution(env, now);
  const week = await settlePeriod(env, "week", now);
  const month = await settlePeriod(env, "month", now);
  return { days, contribution, week, month };
}
