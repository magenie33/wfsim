// SPDX-License-Identifier: AGPL-3.0-or-later
// THE CONTRIBUTOR BADGES — worker/pg/badge_archive.sql. A closed
// calendar period is archived with its final ranking, the accounts whose rank
// reaches the last badge are granted one each, and each UTC day an account settled
// points in counts toward the long-term contribution badges.
//
// The archive never changes the compute queue. A settled period, a grant per
// account and period, and a row per account and day make retries idempotent.
// The account reads one long-term badge directly from its credited days.
import { periodStarts, ranked, WORK_PER_POINT } from "./contribution.js";
import { iso } from "./instant.js";
import { json, no } from "./accounts.js";
import { contributorAccounts, contributorMarks, publicContributorIdentity } from "./contributor_identity.js";

/// THE ARCHIVE'S SWITCH: the owner sets `BADGES_ARCHIVE=1` on the worker, and a
/// deployment without it records no badge and touches no table.
export const badgesArchiveOn = (env) => env.BADGES_ARCHIVE === "1";

const DAY_MS = 86_400_000, WEEK_MS = 7 * DAY_MS;
/// HOW MUCH CATCH-UP ONE PASS TAKES: a pass is a Worker invocation, and both
/// loops below are resumable from their own cursors, so a smaller step only
/// means the next tick continues.
const MAX_DAYS_PER_PASS = 7, MAX_PERIODS_PER_PASS = 8;
/// THE CATALOG: the badges the site publishes, and the only place their ids,
/// English names and thresholds are written. A ranking badge names the ranks of
/// its period it covers and is granted as it stands; the long-term one names the
/// UTC days that advance it. The public catalog carries drawing hints alongside
/// those rules.
export const BADGES = [
  { id: "weekly_champion", name: "Weekly Champion", kind: "week", ranks: [1, 1], shape: "circle", glyph: "W", tone: 3 },
  { id: "weekly_top3", name: "Weekly Gold", kind: "week", ranks: [2, 4], shape: "circle", glyph: "W", tone: 2 },
  { id: "weekly_top10", name: "Weekly Silver", kind: "week", ranks: [5, 10], shape: "circle", glyph: "W", tone: 1 },
  { id: "weekly_top20", name: "Weekly Bronze", kind: "week", ranks: [11, 20], shape: "circle", glyph: "W", tone: 0 },
  { id: "monthly_champion", name: "Monthly Champion", kind: "month", ranks: [1, 1], shape: "circle", glyph: "M", tone: 3 },
  { id: "monthly_top3", name: "Monthly Gold", kind: "month", ranks: [2, 4], shape: "circle", glyph: "M", tone: 2 },
  { id: "monthly_top10", name: "Monthly Silver", kind: "month", ranks: [5, 10], shape: "circle", glyph: "M", tone: 1 },
  { id: "monthly_top20", name: "Monthly Bronze", kind: "month", ranks: [11, 20], shape: "circle", glyph: "M", tone: 0 },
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

/// THE INGEST PROGRESS THE ARCHIVE TRUSTS: the instant the credit pipeline's
/// repay pass has swept (`worker/task_credit.js` `repay`), and no answer decided
/// before it still waits for credit — a retry credits into the hour it was
/// decided, so a waiting one can still move an earlier window. A period or a day
/// that ends after this instant can still gain points, and settling it then would
/// archive a table the ledger can still change.
export async function ledgerThrough(env) {
  if (!env.LIBRARY) return null;
  const row = await env.LIBRARY.prepare("SELECT through FROM state_factory_progress WHERE name = 'repay'").first();
  if (!row) return null;
  const pending = await env.LIBRARY.prepare(
    `SELECT 1 AS pending FROM record_candidate_answers
      WHERE credit_work IS NOT NULL AND credited = 0 AND void = 0 AND official = 0
        AND credit_at IS NOT NULL AND credit_at < ?1::text LIMIT 1`,
  ).bind(row.through).first();
  return pending ? null : row.through;
}

/// THE PERIOD THAT CLOSED BEFORE `now`: the Monday-to-Monday week, or the
/// 1st-to-1st month, both UTC — `worker/contribution.js` `periodStarts` owns that
/// calendar, so the page and the archive never disagree about where a week ends.
export function closedWindow(kind, now = Date.now()) {
  const { week, month } = periodStarts(now);
  if (kind === "week") {
    const end = Date.parse(week + "T00:00:00Z");
    return windowAt("week", iso(end - WEEK_MS));
  }
  if (kind !== "month") return null;
  const end = new Date(month + "T00:00:00Z");
  return windowAt("month", iso(Date.UTC(end.getUTCFullYear(), end.getUTCMonth() - 1, 1)));
}

/// THE PERIOD THAT OPENS AT `starts_at`: its end is the next week or the next
/// 1st, so a run that catches up walks them a whole period at a time.
export function windowAt(kind, starts_at) {
  const start = Date.parse(starts_at);
  if (kind === "week") return { starts_at, ends_at: iso(start + WEEK_MS) };
  if (kind !== "month") return null;
  const at = new Date(start);
  return { starts_at, ends_at: iso(Date.UTC(at.getUTCFullYear(), at.getUTCMonth() + 1, 1)) };
}

/// THE PERIOD AFTER ONE THAT OPENS AT `starts_at`.
const nextWindow = (kind, starts_at) => windowAt(kind, starts_at).ends_at;

/// THE DAY THAT CLOSED BEFORE `now`, and whether its last hour is credited yet.
export function closedDay(now = Date.now()) {
  const start = Math.floor((now - DAY_MS) / DAY_MS) * DAY_MS;
  return { day: iso(start).slice(0, 10), starts_at: iso(start), ends_at: iso(start + DAY_MS) };
}

/// THE RANKING BADGE `rank` EARNS in `kind`'s period, or null past the last one.
export function rankBadge(kind, rank) {
  const tier = (TIERS[kind] || []).find(([upTo]) => rank <= upTo);
  return tier ? tier[1] : null;
}

/// Rows arrive in UTC day order with one row per contributing day. The date at
/// each threshold survives gaps and changes automatically after a repair.
export function contributionState(days) {
  const total = days.length;
  const stage = LONG_TERM.filter((threshold) => total >= threshold).length;
  const year = LONG_TERM.at(-1);
  const stars = Math.max(0, Math.floor(total / year) - 1);
  const next = LONG_TERM[stage] ?? (stars + 2) * year;
  const reached = LONG_TERM.slice(0, stage);
  for (let star = 1; star <= stars; star++) reached.push((star + 1) * year);
  return {
    days: total, first_day: days[0] ?? null, stage, stars,
    reached: reached.map((daysNeeded) => ({ days: daysNeeded, day: days[daysNeeded - 1] })),
    next, to_next: next - total,
  };
}

/// The account comes from the session. Only settled periods contribute awards.
/// The day rows alone determine the long-term track, even on an older archive
/// with periodless grants.
export async function accountBadges(env, account) {
  const [days, awards] = await env.ACCOUNTS.batch([
    env.ACCOUNTS.prepare("SELECT day FROM record_contribution_days WHERE account = ?1 ORDER BY day").bind(account),
    env.ACCOUNTS.prepare(
      `SELECT a.badge_id, a.rank, a.points, p.kind, p.starts_at, p.ends_at
         FROM record_badge_awards a JOIN record_badge_periods p ON p.id = a.period_id
        WHERE a.account = ?1 AND p.settled_at IS NOT NULL
        ORDER BY p.ends_at DESC, p.kind`,
    ).bind(account),
  ]);
  return { contribution: contributionState(days.results.map((r) => r.day)),
    awards: awards.results.map((a) => ({ ...a, ...periodLabels(a.kind, a.starts_at) })) };
}

const LONG_TERM_ID = BADGES.find((b) => b.kind === "day").id;
export const PROFILE_BADGES = 5;

/// THE YEAR'S WEEK, Monday UTC to Monday UTC: the week holding January 1 is
/// week 1, so a later December can still belong to the next year's week 1.
export function weekOf(date) {
  const at = new Date(date).getTime();
  const monday = at - ((new Date(at).getUTCDay() + 6) % 7) * DAY_MS;
  const week1 = (year) => {
    const first = Date.UTC(year, 0, 1);
    return first - ((new Date(first).getUTCDay() + 6) % 7) * DAY_MS;
  };
  let year = new Date(monday).getUTCFullYear();
  if (monday < week1(year)) year -= 1;
  else if (monday >= week1(year + 1)) year += 1;
  return { year, week: Math.floor((monday - week1(year)) / WEEK_MS) + 1 };
}
export function weekStart(year, week) {
  const first = Date.UTC(year, 0, 1);
  const monday = first - ((new Date(first).getUTCDay() + 6) % 7) * DAY_MS;
  return iso(monday + (week - 1) * WEEK_MS);
}
export function weekCount(year) {
  const week1 = (y) => {
    const first = Date.UTC(y, 0, 1);
    return first - ((new Date(first).getUTCDay() + 6) % 7) * DAY_MS;
  };
  return Math.round((week1(year + 1) - week1(year)) / WEEK_MS);
}
export function periodLabels(kind, starts_at) {
  if (kind === "week") return weekOf(starts_at);
  const at = new Date(starts_at);
  return { year: at.getUTCFullYear(), month: at.getUTCMonth() + 1 };
}

/// THE EARNED BADGES GROUPED for the page's picker and detail popovers: each
/// ranking badge with its count and grants, the long-term one from the credited
/// days. Built from accountBadges, so awards and days remain the one source.
export function earnedBadges(account) {
  const by = new Map();
  for (const a of account.awards) {
    if (!by.has(a.badge_id)) by.set(a.badge_id, { id: a.badge_id, count: 0, awards: [] });
    const badge = by.get(a.badge_id);
    badge.count += 1;
    badge.awards.push({ rank: a.rank, points: a.points, kind: a.kind, starts_at: a.starts_at, ends_at: a.ends_at,
      year: a.year, week: a.week, month: a.month });
  }
  const out = BADGES.filter((b) => by.has(b.id)).map((b) => by.get(b.id));
  if (account.contribution.stage > 0) out.push({ id: LONG_TERM_ID, ...account.contribution });
  return out;
}

/// THE BADGE SELECTION an account made: ids in display order, and no id it
/// never earned. A missing row is the hidden state.
export async function shownBadges(env, account) {
  const out = { profile: [], row: null };
  if (!env.ACCOUNTS) return out;
  const { results } = await env.ACCOUNTS.prepare(
    "SELECT slot, badge_id FROM state_account_badge_show WHERE account = ?1 ORDER BY slot, position",
  ).bind(account).all();
  for (const r of results) {
    if (r.slot === "row") out.row = r.badge_id;
    else out.profile.push(r.badge_id);
  }
  return out;
}

/// EVERYTHING THE BADGE PAGES NEED for one account: the grouped earned badges
/// and the currently wearable selection.
export async function accountBadgeView(env, account) {
  const { contribution, awards } = await accountBadges(env, account);
  const badges = earnedBadges({ contribution, awards });
  const earned = new Set(badges.map((b) => b.id));
  const shown = await shownBadges(env, account);
  shown.profile = shown.profile.filter((id) => earned.has(id)).slice(0, PROFILE_BADGES);
  if (shown.row && !earned.has(shown.row)) shown.row = null;
  return { contribution, awards, badges, shown };
}

/// ONE ACCOUNT'S CHOICE: replace its profile list and ranking-row badge. Every
/// key must be one the account earned; a wrong shape is a bad choice.
export async function saveShownBadges(env, account, body) {
  if (!body || typeof body !== "object" || Array.isArray(body)) return no("bad_choice");
  const b = body;
  const profile = b.profile === undefined ? [] : b.profile;
  const row = b.row === undefined ? null : b.row;
  if (!Array.isArray(profile) || profile.length > PROFILE_BADGES
    || profile.some((id) => typeof id !== "string") || new Set(profile).size !== profile.length
    || (row !== null && typeof row !== "string")) return no("bad_choice");
  const { contribution, awards } = await accountBadges(env, account);
  const earned = new Set(earnedBadges({ contribution, awards }).map((badge) => badge.id));
  if (profile.some((id) => !earned.has(id)) || (row !== null && !earned.has(row))) return no("not_earned");
  const writes = [env.ACCOUNTS.prepare("DELETE FROM state_account_badge_show WHERE account = ?1").bind(account)];
  profile.forEach((id, position) => writes.push(env.ACCOUNTS.prepare(
    "INSERT INTO state_account_badge_show (account, slot, position, badge_id) VALUES (?1, 'profile', ?2, ?3)",
  ).bind(account, position, id)));
  if (row !== null) writes.push(env.ACCOUNTS.prepare(
    "INSERT INTO state_account_badge_show (account, slot, position, badge_id) VALUES (?1, 'row', 0, ?2)",
  ).bind(account, row));
  await env.ACCOUNTS.batch(writes);
  return json({ ok: true, shown: { profile, row } });
}

/// THE RANKING-ROW BADGES OF EVERY ACCOUNT THAT CHOSE ONE, keyed by account id.
/// The contribution route maps them to that day's public row key and drops
/// anonymous rows; nothing here is public by itself.
export async function rowBadgesByAccount(env) {
  const out = new Map();
  if (!badgesArchiveOn(env) || !env.ACCOUNTS) return out;
  const { results } = await env.ACCOUNTS.prepare(
    "SELECT account, badge_id FROM state_account_badge_show WHERE slot = 'row'",
  ).all();
  if (!results.length) return out;
  const accounts = [...new Set(results.map((r) => r.account))];
  const [awards, days] = await env.ACCOUNTS.batch([
    env.ACCOUNTS.prepare(
      `SELECT a.account, a.badge_id, a.rank, a.points, p.kind, p.starts_at, p.ends_at
         FROM record_badge_awards a JOIN record_badge_periods p ON p.id = a.period_id
        WHERE a.account IN (SELECT jsonb_array_elements_text((?1::text)::jsonb)) AND p.settled_at IS NOT NULL
        ORDER BY p.ends_at DESC, p.kind`,
    ).bind(JSON.stringify(accounts)),
    env.ACCOUNTS.prepare(
      `SELECT account, day FROM record_contribution_days
        WHERE account IN (SELECT jsonb_array_elements_text((?1::text)::jsonb)) ORDER BY account, day`,
    ).bind(JSON.stringify(accounts)),
  ]);
  const grants = new Map();
  for (const award of awards.results) {
    const key = award.account + "\u0000" + award.badge_id;
    if (!grants.has(key)) grants.set(key, []);
    grants.get(key).push({ rank: award.rank, points: award.points, kind: award.kind, starts_at: award.starts_at,
      ends_at: award.ends_at, ...periodLabels(award.kind, award.starts_at) });
  }
  const dayLists = new Map();
  for (const d of days.results) {
    if (!dayLists.has(d.account)) dayLists.set(d.account, []);
    dayLists.get(d.account).push(d.day);
  }
  for (const r of results) {
    let badge = null;
    if (r.badge_id === LONG_TERM_ID) {
      const state = contributionState(dayLists.get(r.account) || []);
      if (state.stage > 0) badge = { id: LONG_TERM_ID, ...state };
    } else {
      const list = grants.get(r.account + "\u0000" + r.badge_id) || [];
      if (list.length) badge = { id: r.badge_id, count: list.length, awards: list };
    }
    if (badge) out.set(r.account, badge);
  }
  return out;
}

/// ONE SETTLED PERIOD'S BOARD, projected with the accounts' current anonymity:
/// rank and points stay, the name only while the account is still named.
/// Internal account ids never leave here.
export async function honoursBoard(env, kind, starts_at) {
  const row = await env.ACCOUNTS.prepare(
    `SELECT kind, starts_at, ends_at, rankings::text AS rankings
       FROM record_badge_periods WHERE kind = ?1 AND starts_at = ?2 AND settled_at IS NOT NULL`,
  ).bind(kind, starts_at).first();
  if (!row) return null;
  const rankings = JSON.parse(row.rankings);
  const people = await contributorAccounts(env, rankings.map((r) => r.account));
  const marks = await contributorMarks(env, people);
  const badges = await rowBadgesByAccount(env);
  const rows = rankings.map((r) => {
    const person = people.get(r.account), named = !!person?.named;
    const who = named ? publicContributorIdentity(person, marks[r.account]) : { name: null, profile: null };
    const badge = named && badges.get(r.account);
    return { rank: r.rank, points: r.rank <= RANK_LIMIT ? r.points : null, ...who,
      ...(badge ? { badge } : {}),
      ...(!named ? { anonymous: true } : {}) };
  });
  return { period: { kind: row.kind, starts_at: row.starts_at, ends_at: row.ends_at, ...periodLabels(row.kind, row.starts_at) },
    total: rows.length, rows };
}
export async function honoursLatest(env, kind) {
  const row = await env.ACCOUNTS.prepare(
    "SELECT starts_at FROM record_badge_periods WHERE kind = ?1 AND settled_at IS NOT NULL ORDER BY starts_at DESC LIMIT 1",
  ).bind(kind).first();
  return row ? honoursBoard(env, kind, row.starts_at) : null;
}
export async function honoursPeriods(env, kind) {
  const { results } = await env.ACCOUNTS.prepare(
    `SELECT kind, starts_at, ends_at FROM record_badge_periods
      WHERE kind = ?1 AND settled_at IS NOT NULL ORDER BY starts_at DESC LIMIT 1000`,
  ).bind(kind).all();
  return results.map((r) => ({ kind: r.kind, starts_at: r.starts_at, ends_at: r.ends_at, ...periodLabels(r.kind, r.starts_at) }));
}

/// THE PERIOD'S FINAL TABLE — `[{ account, rank, points }]` — from the hourly
/// ledger through the ownership span that held each device inside the window: the
/// join `worker/contribution.js` `spanWork` makes for the live ranking. A refusal
/// is momentary (`entity_compute_devices.banned` returns to 0 after the cooldown)
/// and credit is permanent, so the settlement never reads it: a device's credited
/// hours count as they stand, as the live ranking counts them. A span whose device
/// has no row is not read. `points` is the whole point the page shows; the rank is
/// settled on the exact work behind it, and only equal work shares the earlier
/// rank (1, 1, 3), so an account a fraction ahead is never dropped by the order of
/// the accounts it ties with on the page. A tie breaks by account id so the same
/// window always yields the same table. `minimum` is the smallest work that earns
/// a row: a whole point for a ranking, any work at all for a contributed day.
export async function periodStanding(env, from, until, minimum = WORK_PER_POINT) {
  if (!env.ACCOUNTS || !env.LIBRARY) return [];
  const fromHour = from.slice(0, 13), untilHour = until.slice(0, 13);
  const { results: spans } = await env.ACCOUNTS.prepare(
    `SELECT verifier, account, from_hour, until_hour FROM record_compute_device_ownership_intervals
      WHERE account IS NOT NULL AND from_hour < ?2::text AND (until_hour IS NULL OR until_hour > ?1::text)`,
  ).bind(fromHour, untilHour).all();
  if (!spans.length) return [];
  const { results: devices } = await env.LIBRARY.prepare(
    `SELECT id FROM entity_compute_devices
      WHERE id IN (SELECT jsonb_array_elements_text((?1::text)::jsonb))`,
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
  // THE SAME RANKING THE PAGE SHOWS, projected to the archive's own row: the
  // whole point admits the account, the exact work places it, and equal work
  // shares the place.
  return ranked(results.map((r) => {
    const work = Number(r.work || 0);
    return { account: r.account, work, points: Math.floor(work / WORK_PER_POINT) };
  }), "points", {
    minimum,
    work: (r) => r.work,
    id: (r) => r.account,
    project: (r, rank) => ({ account: r.account, rank, points: r.points }),
  });
}

/// ONE PERIOD SETTLED: the ranking archived, each account whose rank reaches the
/// last badge granted its tier once, and its counts raised by that grant. A period
/// already settled returns at once; one whose window the ledger's ingest has not
/// reached yet waits. A settlement that stopped part way resumes from the ranking
/// it already froze, so a later retry can never move an account between tiers.
/// `awards` counts the grants this call wrote.
async function settleWindow(env, kind, window, now) {
  const A = env.ACCOUNTS;
  const frozen = await A.prepare(
    "SELECT id, rankings::text AS rankings, settled_at FROM record_badge_periods WHERE kind = ?1 AND starts_at = ?2",
  ).bind(kind, window.starts_at).first();
  if (frozen && frozen.settled_at) return { kind, ...window, settled: true, already: true, awards: 0 };
  const through = await ledgerThrough(env);
  if (!through || through < window.ends_at) {
    const lag_ms = now - Date.parse(window.ends_at);
    return { kind, ...window, settled: false, waiting: "ledger", awards: 0, lag_ms, overdue: lag_ms > 6 * 3_600_000 };
  }
  const rankings = frozen ? JSON.parse(frozen.rankings) : await periodStanding(env, window.starts_at, window.ends_at);
  const grants = rankings.filter((r) => r.rank <= RANK_LIMIT)
    .map((r) => ({ a: r.account, b: rankBadge(kind, r.rank), r: r.rank, p: r.points }));
  const at = iso(now);
  // THE PERIOD, ITS GRANTS AND THEIR COUNTS IN ONE STATEMENT: the counts rise
  // only for awards this statement actually inserted, so a repeated settlement
  // adds nothing, and the period is marked settled in the same statement — a
  // failure rolls the whole settlement back instead of leaving a half-written one.
  const { results } = await A.prepare(
    `WITH p AS (
       INSERT INTO record_badge_periods (kind, starts_at, ends_at, rankings, ledger_through, settled_at)
       VALUES (?1::text, ?2::text, ?3::text, (?4::text)::jsonb, ?7::text, ?6::text)
       ON CONFLICT (kind, starts_at) DO UPDATE
         SET ends_at = excluded.ends_at, rankings = excluded.rankings,
             ledger_through = excluded.ledger_through, settled_at = excluded.settled_at
         WHERE record_badge_periods.settled_at IS NULL
       RETURNING id
     ), g AS (
       SELECT * FROM jsonb_to_recordset((?5::text)::jsonb) AS g(a text, b text, r bigint, p bigint)
     ), a AS (
       INSERT INTO record_badge_awards (account, badge_id, period_id, rank, points, awarded_at)
       SELECT g.a, g.b, p.id, g.r, g.p, ?6::text FROM p, g
       ON CONFLICT DO NOTHING
       RETURNING account, badge_id
     ), c AS (
       INSERT INTO state_account_badge_counts (account, badge_id, count, first_at, last_at)
       SELECT a.account, a.badge_id, 1, ?6::text, ?6::text FROM a
       ON CONFLICT (account, badge_id) DO UPDATE
         SET count = state_account_badge_counts.count + 1, last_at = excluded.last_at
       RETURNING 1
     )
     SELECT account, badge_id FROM a`,
  ).bind(kind, window.starts_at, window.ends_at, JSON.stringify(rankings), JSON.stringify(grants), at, through).all();
  return { kind, ...window, settled: true, already: false, rows: rankings.length, awards: results.length };
}

/// ONE CLOSED PERIOD SETTLED, as `settleWindow` describes.
export async function settlePeriod(env, kind, now = Date.now()) {
  const window = closedWindow(kind, now);
  if (!window || !env.ACCOUNTS || !env.LIBRARY) return null;
  return settleWindow(env, kind, window, now);
}

/// THE DAILY CURSOR covers every completed UTC day, even when nobody earned
/// work. A failed pass can revisit days safely because each day writes once.
export async function settleDays(env, now = Date.now()) {
  if (!env.ACCOUNTS || !env.LIBRARY) return 0;
  const yesterday = closedDay(now);
  const through = await ledgerThrough(env);
  if (!through || through < yesterday.ends_at) return 0;
  const A = env.ACCOUNTS;
  const last = await A.prepare("SELECT day FROM state_badge_day_progress WHERE singleton").first();
  const end = Date.parse(yesterday.starts_at);
  const start = last ? Date.parse(last.day + "T00:00:00.000Z") + DAY_MS : end;
  if (start > end) return 0;
  const stop = Math.min(end, start + (MAX_DAYS_PER_PASS - 1) * DAY_MS);
  let written = 0;
  for (let at = start; at <= stop; at += DAY_MS) written += await settleDayAt(env, at, now);
  await A.prepare(
    `INSERT INTO state_badge_day_progress (day) VALUES (?1)
     ON CONFLICT (singleton) DO UPDATE SET day = excluded.day
     WHERE state_badge_day_progress.day < excluded.day`,
  ).bind(iso(stop).slice(0, 10)).run();
  return written;
}

/// ONE UTC DAY SETTLED: its accounts and points written once, by a single
/// statement that skips only existing accounts. A day with less than a whole
/// point still counts for the account — the long-term track is days, not points —
/// so it is written with the zero whole points it showed.
async function settleDayAt(env, start, now, preview = false) {
  const A = env.ACCOUNTS;
  const day = iso(start).slice(0, 10);
  const rows = (await periodStanding(env, iso(start), iso(start + DAY_MS), 1))
    .map((r) => ({ a: r.account, p: r.points }));
  if (!rows.length) return 0;
  if (preview) {
    const { results } = await A.prepare("SELECT account FROM record_contribution_days WHERE day = ?1").bind(day).all();
    const recorded = new Set(results.map((r) => r.account));
    return rows.filter((r) => !recorded.has(r.a)).length;
  }
  const { meta } = await A.prepare(
    `INSERT INTO record_contribution_days (account, day, points, settled_at)
     SELECT x.a, ?2::text, x.p, ?3::text
       FROM jsonb_to_recordset((?1::text)::jsonb) AS x(a text, p bigint)
     ON CONFLICT (account, day) DO NOTHING`,
  ).bind(JSON.stringify(rows), day, iso(now)).run();
  return meta.changes;
}

/// An operator supplies a verified interval of closed UTC days. Missing
/// evidence stays missing. Repairs never advance the cron cursor or change
/// a previously recorded account-day.
export async function backfillDays(env, { from, until, apply = false }, now = Date.now()) {
  const midnight = (day) => {
    const at = Date.parse(day + "T00:00:00.000Z");
    if (!Number.isFinite(at) || iso(at).slice(0, 10) !== day) throw new Error("expected a UTC day (YYYY-MM-DD)");
    return at;
  };
  const start = midnight(from), end = midnight(until);
  if (start >= end || end > now || end - start > 30 * DAY_MS) throw new Error("expected 1 to 30 closed UTC days");
  const through = await ledgerThrough(env);
  const days = [];
  for (let at = start; at < end; at += DAY_MS) {
    const day = iso(at).slice(0, 10);
    if (!through || through < iso(at + DAY_MS)) days.push({ day, waiting: "ledger" });
    else days.push({ day, accounts: await settleDayAt(env, at, now, !apply) });
  }
  return { preview: !apply, days };
}

/// EVERY CLOSED PERIOD OF `kind` SINCE THE LAST ARCHIVED ONE, so a worker that
/// missed cron passes settles each period once instead of losing all but the
/// latest. Returns the run of the closed period it stopped at.
async function settlePeriods(env, kind, now) {
  const closed = closedWindow(kind, now);
  if (!closed) return null;
  const A = env.ACCOUNTS;
  const last = await A.prepare(
    "SELECT starts_at, settled_at FROM record_badge_periods WHERE kind = ?1 ORDER BY starts_at DESC LIMIT 1",
  ).bind(kind).first();
  let cursor = last?.starts_at ?? closed.starts_at;
  if (last?.settled_at) cursor = nextWindow(kind, cursor);
  let run = null, windows = 0;
  while (cursor && cursor <= closed.starts_at && windows < MAX_PERIODS_PER_PASS) {
    run = await settleWindow(env, kind, windowAt(kind, cursor), now);
    if (!run.settled) break;
    cursor = nextWindow(kind, cursor);
    windows++;
  }
  return run || settleWindow(env, kind, closed, now);
}

/// The cron records contributed days and closes ranking periods. A waiting
/// period is retried from the same boundary on the next pass.
export async function settleBadges(env, now = Date.now()) {
  if (!env.ACCOUNTS || !env.LIBRARY) return null;
  const days = await settleDays(env, now);
  const week = await settlePeriods(env, "week", now);
  const month = await settlePeriods(env, "month", now);
  for (const run of [week, month]) {
    if (run?.overdue) console.warn(JSON.stringify({ event: "badges.overdue", kind: run.kind,
      ends_at: run.ends_at, lag_ms: run.lag_ms }));
  }
  return { days, week, month };
}
