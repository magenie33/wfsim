// SPDX-License-Identifier: AGPL-3.0-or-later
// THE COMPUTE A READER'S MACHINES GIVE THE BOARD, counted under their name —
// docs/BOARD.md §"Contribution". A signed-in page claims the browser it runs
// in (its verifier id, `69-board-work.js`); from then on the work every fact
// credits to that id (`verifier_hours`, worker/verify.js) is the account's, and
// what it earned before anyone claimed it goes to its first claim (§"Spans").
// Only the owner is joined to a device, never a submission. Every account with a claimed
// device is on the public ranking, ANONYMOUS until it agrees to show its name
// (`contribution_choice`): publishing a name is the person's choice, asked once.
//
//   GET  /api/account/devices        → { devices: [{ id, label, claimed_at, points, recent, week, last_at, now }], removed: { count, points }, points, recent, week, ranks, rank_totals, contributor_rank, named, decided, volunteer }
//   POST /api/account/devices/claim  { verifier, label? } → { ok }
//   POST /api/account/devices/label  { id, label }        → { ok }
//   POST /api/account/devices/bulk   { account, action, devices: [{id, claimed_at}], prefix? } → { updated: [id] }
//   POST /api/account/devices/remove { id }               → { ok }
//   POST /api/account/contribution   { named }    → { ok }
//   POST /api/board/points           { verifier, since? } → { points, recent, week, claimed, today? } — `since` the UTC day's first hour;
//        the points are what no account holds yet, so 0 once it is claimed
//   POST /api/board/ledger           { verifier, from? } → the device's ledger (`ledgerOf`), the signed-in reader's account its `you`
//   POST /api/account/devices/ledger { id, from? }       → the same, for one of the account's devices by its six characters
//   GET  /api/account/ledger[?from=] → { devices: [{ id, label, removed, refused }], hours: [{ hour, id, points }] } — what came in, device by device
//   GET  /api/board/computing        → { computing } — the nav's count, cached a minute at the edge
//   GET  /api/board/demand?format=queue → the sealed demand snapshot, including zones and optional throughput
//   GET  /api/board/tally            → { totals: { volunteers, official }, per_hour: { volunteers, official }, computing } — the home hero's
//   GET  /api/contributors[?period=recent|week|last_week][&limit=n] → { period, computing, total, contributors: [{ key, name, points, recent, week, last_week, contributor_rank, mark?, volunteer?, you? }], windows: { week, recent, last_week: { from, until } } }
//        — `last_week` is the calendar week before this one, closed: the weekly summary's.
//        — the first `limit` rows (default `PAGE`, at most `MOST`) of `total`; `key` is the row's
//        own for the page to follow it as it moves, and says nothing of the account behind it.
//   GET  /api/contributors?name=<public name>  → { computing, person: { name, points, recent, week, ranks, rank_totals, contributor_rank, mark?, volunteer? } | null }
//        — `computing` is how many browsers answered in the last `COMPUTING_MS`;
//        a person is found by the exact name the ranking shows, never an anonymous one.
//        — `name` (the display name, else the username) is null for an account
//        that did not agree, and `mark` is the paid half's, for a named one only.
//   GET  /api/account/badges        → the session owner's long-term progress and settled period awards
//   GET  /api/badges                 → { ok, badges: [{ id, name, kind, ranks?: [first, last], stages?: [days…], shape, glyph, tone }] }
//        — the catalog `worker/badges.js` publishes: a ranking badge covers a rank range, the long-term one its stage days
//
// `recent` is this calendar month and `week` this calendar week (`periodStarts`),
// so a newcomer can lead somewhere; `ranks` is the account's place on each of the
// three, for the showcase a share card draws (`31-share-card.js`).
import {queueHours} from './queue_clearance.js';
import { json, no, now, sameSite, sessionAccount, sha256 } from "./accounts.js";
import {statisticsSourceSql} from './statistics_source.js';
import {queuePipeline,readQueueCounts} from './queue_counts.js';
import { iso, PACE_HOURS } from "./instant.js";
import { clearanceOf } from "./clearance.js";
import { SURVEY_CHANNEL, SURVEY_KEEP_MS } from "./appraise.js";
import { kindOf } from "./factory.js";
import { shownName } from "./names.js";
import { noteFactoryCall } from "./factory_calls.js";
import { meritTotals } from "./merit.js";
import { dialsOf } from "./dials.js";
import { BOARD_KINDS } from "./board_kinds.js";
import { BADGES, accountBadgeView, badgesArchiveOn, honoursBoard, honoursLatest, honoursPeriods,
  rowBadgesByAccount, saveShownBadges, weekCount, weekStart } from "./badges.js";
import { readInventoryState } from "./task_inventory.js";
import { contributorAccounts, contributorMarks, publicContributorIdentity } from "./contributor_identity.js";
import {currentStatistics,statisticsExpiresAt} from './statistics_clock.js';

/// Work is counted in billionths of a point (engine/src/fight/gas.rs prices it).
export const WORK_PER_POINT = 1e9;
/// THE SHORT RANKINGS ARE CALENDAR PERIODS IN UTC: the week from Monday 00:00, the
/// month from the 1st, so each opens with everyone at nought and a race to the
/// end of it. A rolling window never restarts, so nobody ever starts level. The
/// page says both ends in the reader's own time (17-account.js `periodWindow`).
/// `at`'s Monday and first of the month, as UTC days.
export function periodStarts(at = Date.now()) {
  const d = new Date(at);
  const monday = Date.UTC(d.getUTCFullYear(), d.getUTCMonth(), d.getUTCDate() - ((d.getUTCDay() + 6) % 7));
  return { week: iso(monday).slice(0, 10), month: iso(at).slice(0, 8) + "01", last_week: iso(monday - 7 * 86_400_000).slice(0, 10) };
}
/// …AND EACH ONE'S ENDS as instants, served beside the ranking so the page says
/// them in the reader's time without a second copy of the rule.
export function periodWindows(at = Date.now()) {
  const { week, month } = periodStarts(at), w = Date.parse(week + "T00:00:00Z"), m = new Date(month + "T00:00:00Z");
  return { week: { from: iso(w), until: iso(w + 7 * 86_400_000) },
    recent: { from: iso(m.getTime()), until: iso(Date.UTC(m.getUTCFullYear(), m.getUTCMonth() + 1, 1)) },
    last_week: { from: iso(w - 7 * 86_400_000), until: iso(w) } };
}
/// THE RANKING IS EVERYONE, served `PAGE` rows at a time as the page scrolls,
/// and asked again whole each minute, so `MOST` bounds what one answer carries.
export const PAGE = 100;
export const MOST = 2000;
const VERIFIER_ID = /^[a-z0-9]{16,40}$/;
/// What the owner calls a device: one short line, no control characters.
const LABEL = /^[^\u0000-\u001f\u007f]{1,40}$/u;
const labelOf = (s) => (typeof s === "string" && LABEL.test(s.trim()) ? s.trim() : null);
/// A LIST OF IDS IS BOUND A PART AT A TIME, this many to a statement.
const PER_STATEMENT = 90;

const points = (work) => Math.floor(work / WORK_PER_POINT);

/// THE CONTRIBUTOR RANK, an account's all-time points on Warframe's Mastery
/// Rank curve: rank n is reached at 2,500·n² experience up to 30, and every
/// 147,500 past rank 30's 2,250,000 is one rank more, without end
/// (wiki "Mastery Rank": "2,500 × Rank²"; Legendary ranks "147,500 each").
/// `xp_at_rank` and `xp_at_next` bound the rank the account holds, for its bar.
export const POINTS_PER_XP = 10;
const XP_PAST_30 = 147_500;
const xpAt = (n) => (n <= 30 ? 2500 * n * n : 2_250_000 + (n - 30) * XP_PAST_30);
export function contributorRank(pts) {
  const xp = Math.floor(Math.max(0, pts) / POINTS_PER_XP);
  let rank = xp < xpAt(30) ? Math.floor(Math.sqrt(xp / 2500)) : 30 + Math.floor((xp - xpAt(30)) / XP_PAST_30);
  // A square root a hair under an integer must not hold a rank back a step.
  while (xpAt(rank + 1) <= xp) rank++;
  return { rank, xp, xp_at_rank: xpAt(rank), xp_at_next: xpAt(rank + 1) };
}

/// WHO OWNS EACH OF `ids`, from the devices their owners claimed
/// (`worker/accounts.js` §devices) — an unclaimed one is absent, its own owner.
export async function ownersOf(env, ids) {
  const out = new Map();
  if (!env.ACCOUNTS || !ids.length) return out;
  const { results } = await env.ACCOUNTS.prepare(
    `SELECT verifier, account FROM relation_account_compute_devices WHERE verifier IN (${ids.map(() => "?").join(", ")})`).bind(...ids).all();
  for (const r of results) out.set(r.verifier, r.account);
  return out;
}


const since = (days) => new Date(Date.now() - (days - 1) * 86_400_000).toISOString().slice(0, 10);

/// Settled contributions remain visible during a device cooldown.
async function workOf(env, ids) {
  const out = new Map();
  const db = env.LIBRARY;
  if (!db || !ids.length) return out;
  const { month: from, week, last_week } = periodStarts();
  // ONE STATEMENT for every id: the ranking asks for all of them, and ninety
  // at a time was a round trip each while a page waited.
  const { results } = await db.prepare(`SELECT v.id, v.work, v.consent_at, v.signatures, v.calculations, v.verifications,
      (SELECT SUM(d.work) FROM record_hourly_compute_totals d WHERE d.verifier = v.id AND d.hour >= ?1::text) AS recent,
      (SELECT SUM(d.work) FROM record_hourly_compute_totals d WHERE d.verifier = v.id AND d.hour >= ?2::text) AS week,
      (SELECT SUM(d.work) FROM record_hourly_compute_totals d WHERE d.verifier = v.id AND d.hour >= ?4::text AND d.hour < ?2::text) AS last_week
    FROM entity_compute_devices v WHERE v.id IN (SELECT jsonb_array_elements_text((?3::text)::jsonb))`)
    .bind(from, week, JSON.stringify(ids), last_week).all();
  for (const r of results) out.set(r.id, { work: r.work || 0, signatures: r.signatures || 0, calculations: r.calculations || 0, verifications: r.verifications || 0, recent: r.recent || 0, week: r.week || 0, last_week: r.last_week || 0, consent_at: r.consent_at || null });
  return out;
}
const NONE = { work: 0, signatures: 0, recent: 0, week: 0, last_week: 0, consent_at: null };

export async function contributionOf(env, account) {
  const { results } = await env.ACCOUNTS.prepare("SELECT verifier,from_hour,until_hour FROM record_compute_device_ownership_intervals WHERE account=?").bind(account).all();
  const shares = await spanWork(env, results);
  const total = key => shares.reduce((sum, item) => sum + (item[key] || 0), 0);
  return { points: points(total("work")), signatures: total("signatures"), calculations: total("calculations"), verifications: total("verifications"), contributor_rank: contributorRank(points(total("work"))) };
}

// ---- Spans ---------------------------------------------------------------------
//
// A DEVICE'S WORK IS WHOSE IT WAS WHEN IT WAS EARNED, never whose it is now.
// A claim opens a span (`device_spans`) and the account holds the device's
// `verifier_hours` in it. The first claim's span reaches back to the device's
// first hour: what it earned unclaimed goes to that account once, and the
// browser's own count is empty after. A later claim by another account closes
// the open span and opens its own, and a removal closes it, so points never
// move between accounts: signing in once on someone's computer takes nothing
// they earned, and a machine passed around carries no points to anyone. A span
// ends at the NEXT hour, so a credit already made is never taken back.
const nextHour = () => iso(Date.now() + 3_600_000).slice(0, 13);
const spanAll = (s) => !s.from_hour && s.until_hour == null;

/// THE WORK IN EACH OF `spans` — `{ work, recent, week, consent_at }` in order —
/// a whole device's from `workOf`, a bounded span's summed over its hours.
async function spanWork(env, spans) {
  const whole = await workOf(env, [...new Set(spans.map((s) => s.verifier))]);
  const out = spans.map((s) => ({ ...(whole.get(s.verifier) || NONE) }));
  const cut = spans.map((s, i) => [s, i]).filter(([s]) => !spanAll(s));
  const db = env.LIBRARY;
  if (!db || !cut.length) return out;
  const { month: from, week, last_week } = periodStarts();
  const list = cut.map(([sp], k) => ({ k, v: sp.verifier, f: sp.from_hour, u: sp.until_hour }));
  const { results } = await db.prepare(`SELECT s.k, SUM(h.work) AS work, SUM(h.signatures) AS signatures, SUM(h.calculations) AS calculations, SUM(h.verifications) AS verifications, SUM(CASE WHEN h.hour >= ?1::text THEN h.work ELSE 0 END) AS recent,
      SUM(CASE WHEN h.hour >= ?2::text THEN h.work ELSE 0 END) AS week,
      SUM(CASE WHEN h.hour >= ?4::text AND h.hour < ?2::text THEN h.work ELSE 0 END) AS last_week
    FROM jsonb_to_recordset((?3::text)::jsonb) AS s(k bigint, v text, f text, u text)
    LEFT JOIN record_hourly_compute_totals h ON h.verifier = s.v COLLATE "C" AND h.hour >= s.f COLLATE "C" AND (s.u IS NULL OR h.hour < s.u COLLATE "C")
    GROUP BY s.k`).bind(from, week, JSON.stringify(list), last_week).all();
  for (const r of results) {
    const [sp, k] = cut[r.k];
    out[k] = whole.has(sp.verifier) ? { ...out[k], work: r.work || 0, signatures: r.signatures || 0, calculations: r.calculations || 0, verifications: r.verifications || 0, recent: r.recent || 0, week: r.week || 0, last_week: r.last_week || 0 } : { ...NONE };
  }
  return out;
}

/// WHAT `verifier` EARNED THAT NO ACCOUNT HOLDS: everything after its last
/// span, or all of it when it never had one; nothing while one is open.
async function unheld(env, verifier) {
  const last = env.ACCOUNTS && await env.ACCOUNTS.prepare(
    "SELECT until_hour FROM record_compute_device_ownership_intervals WHERE verifier = ?1 ORDER BY from_hour DESC LIMIT 1").bind(verifier).first();
  if (last && last.until_hour == null) return { ...NONE, held: true };
  const [w] = await spanWork(env, [{ verifier, from_hour: last ? last.until_hour : "", until_hour: null }]);
  return { ...w, held: false };
}

/// CLOSE `verifier`'S OPEN SPAN at `at`; one that closes empty is dropped.
const closeSpan = (env, verifier, at) => env.ACCOUNTS.batch([
  env.ACCOUNTS.prepare("UPDATE record_compute_device_ownership_intervals SET until_hour = ?1 WHERE verifier = ?2 AND until_hour IS NULL").bind(at, verifier),
  env.ACCOUNTS.prepare("DELETE FROM record_compute_device_ownership_intervals WHERE verifier = ?1 AND until_hour = from_hour").bind(verifier),
]);

/// A VOLUNTEER: a device that said yes to computing and has had work credited
/// for it — an honour earned by computing, not by a click, and never sold.
/// `since` is the earliest such yes.
const volunteerSince = (ws) => ws.filter((w) => w.consent_at && w.work > 0).map((w) => w.consent_at).sort()[0] || null;

/// WHAT EACH OF `ids` IS DOING: when it last answered (`last_at`), and the task
/// it holds a live lease on (`now`) — named as a task KIND and its public facts,
/// so the page draws any kind the same way.
async function activityOf(env, ids) {
  const out = new Map();
  const db = env.LIBRARY;
  if (!db || !ids.length) return out;
  const t = Date.now();
  for (let i = 0; i < ids.length; i += PER_STATEMENT) {
    const part = ids.slice(i, i + PER_STATEMENT);
    const marks = part.map(() => "?").join(", ");
    const [seen, held] = await db.batch([
      db.prepare(`SELECT id, last_at FROM entity_compute_devices WHERE id IN (${marks})`).bind(...part),
      // ONE QUESTION PER DEVICE, its latest lease, named by the producer that
      // asked it: a device holds up to two packs of rows, and only one is shown.
      db.prepare(`WITH held AS (SELECT DISTINCT ON (s.leased_to) s.leased_to, s.id FROM state_compute_scheduling s
          WHERE s.lease_until > ? AND s.leased_to IN (${marks}) ORDER BY s.leased_to, s.leased_at DESC NULLS LAST, s.id)
        SELECT h.leased_to, (SELECT c.request FROM entity_compute_specs c WHERE c.id = h.id) AS request, d.producer, d.payload
          FROM held h CROSS JOIN LATERAL (SELECT x.producer, x.payload FROM relation_task_consumers x
            WHERE x.question = h.id AND x.state = 'live' ORDER BY x.producer, x.ref LIMIT 1) d`).bind(iso(t), ...part),
    ]);
    for (const r of seen.results) out.set(r.id, { last_at: r.last_at || null, now: null });
    for (const r of held.results) {
      let kind = null;
      try { kind = kindOf(r.producer, JSON.parse(r.request), JSON.parse(r.payload)); } catch (_) { /* a row that is not one names nothing */ }
      if (!kind) continue;
      const e = out.get(r.leased_to) || { last_at: null, now: null };
      e.now = kind;
      out.set(r.leased_to, e);
    }
  }
  return out;
}

/// THE OWNER'S DEVICE BY THE SIX CHARACTERS THE PAGE SEES — only theirs, and
/// only when exactly one matches.
async function ownDevice(env, account, id) {
  if (!/^[a-z0-9]{6}$/.test(id || "")) return null;
  const { results } = await env.ACCOUNTS.prepare(
    "SELECT verifier FROM relation_account_compute_devices WHERE account = ?1 AND substr(verifier, 1, 6) = ?2").bind(account, id).all();
  return results.length === 1 ? results[0].verifier : null;
}

export async function devices(request, env, account) {
  // ITS PLACES ARE READ OFF THE RANKING'S OWN MINUTE (`kept`), found by its row
  // key: worked out here, every open account page re-read every claimed device.
  const [{ results }, { results: spans }, choice, { everyone, day, rankings }] = await Promise.all([
    env.ACCOUNTS.prepare("SELECT verifier, claimed_at, label FROM relation_account_compute_devices WHERE account = ?1 ORDER BY claimed_at").bind(account).all(),
    env.ACCOUNTS.prepare("SELECT verifier, from_hour, until_hour FROM record_compute_device_ownership_intervals WHERE account = ?1").bind(account).all(),
    env.ACCOUNTS.prepare("SELECT named FROM state_account_public_attribution WHERE account = ?1").bind(account).first(),
    kept(request, env),
  ]);
  const ids = results.map((d) => d.verifier);
  const [held, doing, mine] = await Promise.all([spanWork(env, spans), activityOf(env, ids), rowKey(env, account, day)]);
  // EACH DEVICE'S SHARE IS WHAT ITS SPANS OF THIS ACCOUNT HOLD; a removed one's still counts.
  const work = new Map();
  spans.forEach((s, i) => {
    const e = work.get(s.verifier) || NONE, w = held[i];
    work.set(s.verifier, { work: e.work + w.work, signatures: e.signatures + w.signatures, recent: e.recent + w.recent, week: e.week + w.week, consent_at: w.consent_at });
  });
  const current = new Set(ids);
  const gone = [...work].filter(([v]) => !current.has(v)).map(([, w]) => w);
  const named = !!(choice && choice.named);
  const { ranks, rank_totals } = placesAndTotals(rankings, everyone, mine);
  const list = results.map((d) => ({ id: d.verifier.slice(0, 6), label: d.label || null, claimed_at: d.claimed_at,
    ...(doing.get(d.verifier) || { last_at: null, now: null }), ...(work.get(d.verifier) || NONE) }));
  const all = [...work.values()];
  const sum = (k) => all.reduce((t, w) => t + w[k], 0);
  // `shown` is `named` for a page from before the ranking was anonymous.
  return json({ ok: true, named, decided: !!choice, shown: named, volunteer: volunteerSince(all),
    points: points(sum("work")), signatures: sum("signatures"), recent: points(sum("recent")), week: points(sum("week")), ranks, rank_totals,
    contributor_rank: contributorRank(points(sum("work"))),
    removed: { count: gone.length, points: points(gone.reduce((t, w) => t + w.work, 0)) },
    devices: list.map(({ work: w, recent: r, week: k, last_week: _l, consent_at: _c, ...d }) => ({ ...d, points: points(w), recent: points(r), week: points(k) })) });
}

/// WHAT ONE BROWSER HOLDS, asked by the browser itself: its id is a secret only
/// it holds, so this tells nobody else anything. Its points are what no account
/// holds yet (`unheld`) — all it earned until its first claim, nothing while an
/// account holds it. `claimed` says whether one does, and never which.
async function devicePoints(env, b) {
  if (!VERIFIER_ID.test(b.verifier || "")) return no("bad_device");
  return json({ ok: true, ...await devicePointsOf(env, b.verifier, b.since) });
}
/// …AS A BODY, also carried by `/api/board/answers` (worker/verify.js) to the
/// page that sent results, so it need not ask again.
export async function devicePointsOf(env, verifier, since) {
  const w = await unheld(env, verifier);
  const claimed = w.held;
  // ITS OWN "TODAY": the whole UTC hours from the one the page names as its
  // midnight — results sent, what they took, and the points credited in them.
  let today = null;
  if (/^\d{4}-\d\d-\d\dT\d\d$/.test(since || "") && env.LIBRARY) {
    const t = await env.LIBRARY.prepare("SELECT SUM(tasks) AS tasks, SUM(ms) AS ms, SUM(work) AS work FROM record_hourly_compute_totals WHERE verifier = ? AND hour >= ?")
      .bind(verifier, since).first();
    today = { tasks: (t && t.tasks) || 0, ms: (t && t.ms) || 0, points: points((t && t.work) || 0) };
  }
  return { points: points(w.work), recent: points(w.recent), week: points(w.week), claimed, ...(today ? { today } : {}) };
}

// ---- The ledger ----------------------------------------------------------------
//
// WHERE A DEVICE'S POINTS WENT, hour by hour, as transparent as privacy allows
// (docs/BOARD.md §"Contribution"). Each hour is its span's holder's (§"Spans"):
// `device` while no account held it, `you` for the reader's own account, `other`
// for any other — whose name never leaves here — and `closed` once that span
// ended. A full device id is never sent; only its own browser can ask by it.
const HOUR = /^\d{4}-\d\d-\d\dT\d\d$/;
const LEDGER_DAYS = 30;
/// The first hour a ledger lists: the one asked, "" for all of it, else the last `LEDGER_DAYS`.
export const ledgerFrom = (f) => (f === "" || HOUR.test(f || "") ? f : since(LEDGER_DAYS) + "T00");

/// `verifier`'s ledger as `me` reads it: every hour from `from`, the all-time
/// split by holder, and its results that earned nothing in the window — those
/// that disagreed with the agreed result, those still waiting for another
/// computer, and those set aside with a refusal.
async function ledgerOf(env, verifier, me, from) {
  const db = env.LIBRARY;
  const [spans, hours, v, u, adj] = await Promise.all([
    env.ACCOUNTS ? env.ACCOUNTS.prepare("SELECT account, from_hour, until_hour FROM record_compute_device_ownership_intervals WHERE verifier = ?1 ORDER BY from_hour")
      .bind(verifier).all().then((r) => r.results) : [],
    db.prepare("SELECT hour, work, tasks FROM record_hourly_compute_totals WHERE verifier = ? ORDER BY hour").bind(verifier).all().then((r) => r.results),
    db.prepare("SELECT banned FROM entity_compute_devices WHERE id = ?").bind(verifier).first(),
    db.prepare(`SELECT SUM(CASE WHEN a.void = 1 THEN 1 ELSE 0 END) AS refused,
        SUM(CASE WHEN a.void = 0 AND q.state = 'fact' THEN 1 ELSE 0 END) AS disagreed,
        SUM(CASE WHEN a.void = 0 AND q.state IN ('open', 'disputed', 'spot', 'nondeterministic') THEN 1 ELSE 0 END) AS waiting
        FROM record_candidate_answers a JOIN state_compute_work q ON q.id = a.question
        WHERE a.device = ? AND a.at >= ? AND a.credited = 0 AND a.official = 0`).bind(verifier, from).first(),
    // WHAT OF AN HOUR WAS GIVEN BY HAND (`adjustments`), already in its work and
    // named apart: compensation for an outage reads as that, not as computing.
    db.prepare("SELECT hour, reason, SUM(work) AS work FROM record_compute_credit_adjustments WHERE verifier = ? AND hour >= ? GROUP BY hour, reason")
      .bind(verifier, from).all().then((r) => r.results),
  ]);
  const given = new Map();
  for (const a of adj) given.set(a.hour, [...(given.get(a.hour) || []), { reason: a.reason, points: points(a.work || 0) }]);
  const at = (h) => {
    const s = spans.find((x) => (!x.from_hour || h >= x.from_hour) && (x.until_hour == null || h < x.until_hour));
    return s ? { holder: me && s.account === me ? "you" : "other", closed: s.until_hour != null } : { holder: "device", closed: false };
  };
  const sum = { tasks: 0, device: 0, you: 0, other: 0 }, rows = [];
  for (const r of hours) {
    const w = at(r.hour);
    sum.tasks += r.tasks || 0;
    sum[w.holder] += r.work || 0;
    if (r.hour >= from) rows.push({ hour: r.hour, tasks: r.tasks || 0, points: points(r.work || 0), ...w,
      ...(given.has(r.hour) ? { given: given.get(r.hour) } : {}) });
  }
  return { ok: true, from, earlier: !!hours.length && hours[0].hour < from, refused: !!(v && v.banned),
    summary: { tasks: sum.tasks, points: points(sum.device + sum.you + sum.other), device: points(sum.device), you: points(sum.you), other: points(sum.other) },
    unpaid: { disagreed: (u && u.disagreed) || 0, waiting: (u && u.waiting) || 0, refused: (u && u.refused) || 0 }, hours: rows };
}

async function deviceLedger(request, env, b) {
  if (!VERIFIER_ID.test(b.verifier || "")) return no("bad_device");
  if (!env.LIBRARY) return no("unavailable", 503);
  const me = env.AUTH_SECRET && env.ACCOUNTS ? await sessionAccount(env, request) : null;
  return json(await ledgerOf(env, b.verifier, me, ledgerFrom(b.from)));
}
async function ownLedger(env, account, b) {
  const v = await ownDevice(env, account, b.id);
  if (!v) return no("not_your_device", 404);
  if (!env.LIBRARY) return no("unavailable", 503);
  return json(await ledgerOf(env, v, account, ledgerFrom(b.from)));
}

/// WHAT CAME IN TO THE ACCOUNT, hour by hour and device by device — its spans'
/// hours alone, a removed device's included, each named by its six characters.
export async function accountLedger(env, account, from) {
  const [{ results: spans }, { results: listed }] = await Promise.all([
    env.ACCOUNTS.prepare("SELECT verifier, from_hour, until_hour FROM record_compute_device_ownership_intervals WHERE account = ?1").bind(account).all(),
    env.ACCOUNTS.prepare("SELECT verifier, label FROM relation_account_compute_devices WHERE account = ?1").bind(account).all(),
  ]);
  const hours = [];
  // ONE STATEMENT for every span (`spanWork`'s reason).
  if (spans.length) {
    const list = spans.map((sp, k) => ({ k, v: sp.verifier, f: sp.from_hour, u: sp.until_hour }));
    const { results } = await env.LIBRARY.prepare(`SELECT h.hour, s.v, h.work
        FROM jsonb_to_recordset((?1::text)::jsonb) AS s(k bigint, v text, f text, u text)
        JOIN record_hourly_compute_totals h ON h.verifier = s.v COLLATE "C" AND h.hour >= s.f COLLATE "C" AND h.hour >= ?2::text
          AND (s.u IS NULL OR h.hour < s.u COLLATE "C") ORDER BY s.k, h.hour`).bind(JSON.stringify(list), from).all();
    for (const r of results) hours.push({ hour: r.hour, id: r.v.slice(0, 6), points: points(r.work || 0) });
  }
  const ids = [...new Set(spans.map((s) => s.verifier))];
  const banned = new Set();
  for (let i = 0; i < ids.length; i += PER_STATEMENT) {
    const part = ids.slice(i, i + PER_STATEMENT);
    const { results } = await env.LIBRARY.prepare(`SELECT id FROM entity_compute_devices WHERE banned = 1 AND id IN (${part.map(() => "?").join(", ")})`)
      .bind(...part).all();
    for (const r of results) banned.add(r.id);
  }
  const label = new Map(listed.map((d) => [d.verifier, d.label]));
  const devices = ids.map((v) => ({ id: v.slice(0, 6), label: label.get(v) || null, removed: !label.has(v), refused: banned.has(v) }));
  return json({ ok: true, from, devices, hours: hours.sort((x, y) => (x.hour < y.hour ? -1 : x.hour > y.hour ? 1 : 0)) });
}

/// A DEVICE WORKS FOR THE ACCOUNT SIGNED IN ON IT, from the next hour on
/// (§"Spans"), and what it earned before anyone held it comes with the first
/// claim. ONLY THAT BROWSER CAN CLAIM IT: the full id is a secret it alone
/// keeps, and no endpoint sends it back (an owner's list shows six characters).
export async function claimDevice(env, account, b) {
  if (!VERIFIER_ID.test(b.verifier || "")) return no("bad_device");
  const v = b.verifier, db = env.ACCOUNTS;
  const owner = await db.prepare("SELECT account FROM relation_account_compute_devices WHERE verifier = ?1").bind(v).first();
  if (owner && owner.account === account) return json({ ok: true });
  await closeSpan(env, v, nextHour());
  const last = await db.prepare("SELECT until_hour FROM record_compute_device_ownership_intervals WHERE verifier = ?1 ORDER BY from_hour DESC LIMIT 1").bind(v).first();
  await db.batch([
    db.prepare("INSERT INTO record_compute_device_ownership_intervals (verifier, account, from_hour) VALUES (?1, ?2, ?3) ON CONFLICT DO NOTHING").bind(v, account, last ? last.until_hour : ""),
    db.prepare(`INSERT INTO relation_account_compute_devices (verifier, account, claimed_at, label) VALUES (?1, ?2, ?3, ?4)
      ON CONFLICT (verifier) DO UPDATE SET account = ?2, claimed_at = ?3, label = ?4`).bind(v, account, now(), labelOf(b.label)),
  ]);
  return json({ ok: true });
}

/// WHAT THE OWNER CALLS IT, or — removed — off their list: its span closes and
/// what it earned in it stays theirs, so a browser whose cookies were cleared
/// is removed without losing a point. Signed in there again, it is claimed again.
// Resolve public IDs within the signed-in account and the claim displayed to the reader.
async function bulkDevices(env, account, body) {
  if (body?.account !== account) return no("account_changed", 409);
  const { action, devices, prefix } = body;
  if (!["label", "remove"].includes(action) || !Array.isArray(devices) || !devices.length || devices.length > 500)
    return no("bad_device_batch");
  if (devices.some(d => !d || typeof d.id !== "string" || !/^[a-z0-9]{6}$/.test(d.id) ||
      typeof d.claimed_at !== "string" || !d.claimed_at || d.claimed_at.length > 40) ||
      new Set(devices.map(d => d.id)).size !== devices.length) return no("bad_device_batch");
  if (action === "label" && (typeof prefix !== "string" || !prefix.trim() || !labelOf(prefix.trim() + "-000000")))
    return no("bad_label");
  const targets = `WITH owned AS (
    SELECT verifier, claimed_at, substr(verifier,1,6) AS id, count(*) OVER (PARTITION BY substr(verifier,1,6)) AS matches
    FROM relation_account_compute_devices WHERE account = ?1
  ), targets AS (
    SELECT o.* FROM owned o JOIN jsonb_to_recordset((?2::text)::jsonb) r(id text, claimed_at text)
      ON o.id = r.id AND o.claimed_at = r.claimed_at WHERE o.matches = 1
  )`;
  const match = "d.verifier = t.verifier AND d.account = ?1 AND d.claimed_at = t.claimed_at";
  const sql = action === "label"
    ? `UPDATE relation_account_compute_devices d SET label = ?3 || '-' || t.id FROM targets t WHERE ${match} RETURNING t.id`
    : `, released AS (
        DELETE FROM relation_account_compute_devices d USING targets t WHERE ${match} RETURNING d.verifier
      ), closed AS (
        UPDATE record_compute_device_ownership_intervals s SET until_hour = ?3 FROM released r
        WHERE s.verifier = r.verifier AND s.account = ?1 AND s.until_hour IS NULL AND s.from_hour <> ?3
      ), empty_spans AS (
        DELETE FROM record_compute_device_ownership_intervals s USING released r
        WHERE s.verifier = r.verifier AND s.account = ?1 AND s.until_hour IS NULL AND s.from_hour = ?3
      ) SELECT substr(verifier,1,6) AS id FROM released`;
  const { results } = await env.ACCOUNTS.prepare(targets + " " + sql)
    .bind(account, JSON.stringify(devices), action === "label" ? prefix.trim() : nextHour()).all();
  return json({ ok: true, updated: results.map(r => r.id) });
}

async function relabel(env, account, b) {
  const v = await ownDevice(env, account, b.id);
  if (!v) return no("not_your_device", 404);
  const label = labelOf(b.label);
  if (!label) return no("bad_label");
  await env.ACCOUNTS.prepare("UPDATE relation_account_compute_devices SET label = ?1 WHERE verifier = ?2").bind(label, v).run();
  return json({ ok: true });
}
async function release(env, account, b) {
  const v = await ownDevice(env, account, b.id);
  if (!v) return no("not_your_device", 404);
  await closeSpan(env, v, nextHour());
  await env.ACCOUNTS.prepare("DELETE FROM relation_account_compute_devices WHERE verifier = ?1").bind(v).run();
  return json({ ok: true });
}

/// THE READER'S ANSWER, either way, so they are asked once. A page from before
/// the ranking was anonymous sends `shown`, which meant the same.
async function choose(env, account, b) {
  const named = typeof b.named === "boolean" ? b.named : b.shown;
  if (typeof named !== "boolean") return no("bad_choice");
  await env.ACCOUNTS.prepare(
    `INSERT INTO state_account_public_attribution (account, named, chosen_at) VALUES (?1, ?2, ?3)
     ON CONFLICT (account) DO UPDATE SET named = ?2, chosen_at = ?3`).bind(account, named ? 1 : 0, now()).run();
  return json({ ok: true });
}

/// THE THREE RANKINGS, by the column each orders on: all of it, this month,
/// this week (`periodStarts`).
const PERIODS = { all: "points", recent: "recent", week: "week" };

/// EVERY ACCOUNT WITH A CLAIMED DEVICE and what its devices were credited, in
/// points — the one list every ranking and every account's place is cut from.
export async function standings(env, day = keyDay()) {
  const { results } = await env.ACCOUNTS.prepare(
    `SELECT a.id, a.username, a.display_name, h.display_name AS held_name, h.reason AS held_reason, c.named, s.verifier, s.from_hour, s.until_hour
       FROM record_compute_device_ownership_intervals s JOIN entity_accounts a ON a.id = s.account LEFT JOIN state_account_public_attribution c ON c.account = s.account
       LEFT JOIN state_account_name_holds h ON h.account = s.account`).all();
  const work = await spanWork(env, results);
  const by = new Map();
  for (const [i, r] of results.entries()) {
    const e = by.get(r.id) || { id: r.id, named: !!r.named, name: shownName(r.display_name, r.username, r.held_name ? { display_name: r.held_name, reason: r.held_reason } : null), work: 0, recent: 0, week: 0, last_week: 0, ws: [] };
    const w = work[i];
    e.work += w.work;
    e.recent += w.recent;
    e.week += w.week;
    e.last_week += w.last_week;
    e.ws.push(w);
    by.set(r.id, e);
  }
  return Promise.all([...by.values()].map(async (e) => ({ id: e.id, key: await rowKey(env, e.id, day), named: e.named, name: e.name,
    points: points(e.work), recent: points(e.recent), week: points(e.week), last_week: points(e.last_week), volunteer: !!volunteerSince(e.ws),
    _work: e.work, _recent: e.recent, _week: e.week, _last: e.last_week })));
}
/// THE WORK BEHIND A ROW, which every place is ordered on: the table shows
/// whole points, and equal points are not a tie. A row read back from the
/// published file carries whole points and no work, so its points are taken as
/// whole; the same goes for a file written before places were published.
const WORK_COLUMN = { all: "_work", points: "_work", recent: "_recent", week: "_week", last_week: "_last" };
const rawWork = (e, key) => { const w = WORK_COLUMN[key]; return typeof w === "string" && typeof e[w] === "number" ? e[w] : e[key]; };
const exactWork = (e, key) => {
  const w = WORK_COLUMN[key], raw = rawWork(e, key);
  return typeof w === "string" && typeof e[w] === "number" ? raw : Number(raw || 0) * WORK_PER_POINT;
};
const publicRow = (e, rank) => { const { _work, _recent, _week, _last, ...row } = e; return { ...row, rank }; };
/// ONE RANKING, the only place the rule is written: a row with at least `minimum`
/// work is admitted (a whole point unless asked otherwise), the exact work orders
/// it, equal work shares a place (1, 1, 3), and the row's id only keeps otherwise
/// equal rows in one order. `project` decides what a row carries — the public file
/// keeps no work, the archive keeps what a settlement needs.
export function ranked(list, key = "points",
  { work = null, id = null, project = publicRow, minimum = WORK_PER_POINT } = {}) {
  const of = work || ((e) => exactWork(e, key));
  const keyOf = id || ((e) => e.key);
  const rows = list.map((e) => ({ e, w: Number(of(e)) || 0 }))
    .filter((r) => r.w >= minimum)
    .sort((x, y) => y.w - x.w || (keyOf(x.e) < keyOf(y.e) ? -1 : keyOf(x.e) > keyOf(y.e) ? 1 : 0));
  let rank = 0, previous = null;
  return rows.map((r, i) => {
    if (previous === null || r.w !== previous) rank = i + 1;
    previous = r.w;
    return project(r.e, rank);
  });
}
/// ONE ROW'S PLACE AND PARTICIPANT COUNT ON EACH PERIOD: the shared ranking
/// when it has one, else the same rule worked out here.
function placesAndTotals(rankings, everyone, key) {
  const ranks = {}, rank_totals = {};
  for (const period of Object.keys(PERIODS)) {
    const rows = (rankings && rankings[period]) || ranked(everyone, period === "all" ? "points" : period);
    const at = rows.findIndex((e) => e.key === key);
    ranks[period] = at < 0 ? null : rows[at].rank ?? at + 1;
    rank_totals[period] = rows.length;
  }
  return { ranks, rank_totals };
}

/// HOW MANY BROWSERS ARE COMPUTING NOW: those that answered an order within
/// this long, refused ones aside — a count, never who.
export const COMPUTING_MS = 10 * 60_000;
async function computingNow(env) {
  if (!env.LIBRARY) return 0;
  const from = iso(Date.now() - COMPUTING_MS);
  const r = await env.LIBRARY.prepare("SELECT COUNT(*) AS n FROM entity_compute_devices WHERE banned = 0 AND last_at >= ?").bind(from).first();
  return (r && r.n) || 0;
}

/// ONE PERSON, by the exact name the ranking shows them under — an account
/// that agreed to be named, the most points first where two share one — with
/// their points and place on each ranking.
async function person(request, env, name) {
  // READ OFF THE RANKING'S OWN MINUTE (`kept`), where only a named row carries a name.
  const { everyone, computing, rankings, day, rowBadges } = await kept(request, env);
  // A named account with no whole point is not on the ranking, but it still has a
  // row: fall back to the unfiltered standing so the page can read a zero.
  const hit = everyone.filter((e) => e.name === name).sort((x, y) => y.points - x.points)[0]
    || (await standings(env, day)).filter((e) => e.named && e.name === name).sort((x, y) => y.points - x.points)[0];
  if (!hit) return json({ ok: true, computing, person: null });
  const { ranks, rank_totals } = placesAndTotals(rankings, everyone, hit.key);
  const badge = hit.name && rowBadges ? rowBadges[hit.key] || null : null;
  return json({ ok: true, computing, person: { name: hit.name, points: hit.points,
    recent: hit.recent, week: hit.week, ranks, rank_totals, contributor_rank: hit.contributor_rank ?? contributorRank(hit.points), ...(hit.volunteer ? { volunteer: true } : {}),
    ...(hit.developer_honors ? { developer_honors: hit.developer_honors } : {}), ...(hit.mark ? { mark: hit.mark } : {}), ...(badge ? { badge } : {}) } });
}

/// THE RANKING the page shows, its first `limit`. A name and a handle leave
/// here only for an account that agreed; the reader's own row is marked `you`,
/// to them alone.
/// THE OFFICIAL POOL, in points and by where it came from (`points_pool`).
async function poolOf(env) {
  if (!env.LIBRARY) return null;
  const { results } = await env.LIBRARY.prepare("SELECT source, SUM(work) AS work FROM record_unowned_credit_transfers GROUP BY source").all();
  const by = Object.fromEntries(results.map((r) => [r.source, points(r.work || 0)]));
  return { points: points(results.reduce((t, r) => t + (r.work || 0), 0)),
    deleted_account: by.deleted_account || 0, refused: by.refused || 0 };
}

/// …and the week before this one, closed, which no page ranks: the weekly
/// summary posted elsewhere reads it, so its numbers are the page's.
const RANKED = { ...PERIODS, last_week: "last_week" };

async function ranking(request, env, period, limit, me) {
  const key = RANKED[period] || "points";
  const { everyone, computing, day, pool, merit, rankings, rowBadges } = await kept(request, env);
  const mine = me && await rowKey(env, me, day);
  const all = (rankings && rankings[period]) || ranked(everyone, key);
  const contributors = all.slice(0, limit).map((e) => ({ ...e, ...(e.key === mine ? { you: true } : {}),
    ...(e.name && rowBadges?.[e.key] ? { badge: rowBadges[e.key] } : {}) }));
  return json({ ok: true, period: Object.keys(RANKED).find((p) => RANKED[p] === key), computing, total: all.length, contributors, pool: pool || null, merit: merit || null,
    windows: periodWindows() });
}

/// A ROW'S KEY, for the page to follow it as it moves: its account's id and
/// the UTC day hashed with the server's secret. A new day is a new key, so a
/// row is followed within a day and never linked across days by its key.
const keyDay = () => new Date().toISOString().slice(0, 10);
const rowKey = async (env, id, day) => (await sha256(`${env.AUTH_SECRET || ""}:contributor:${day}:${id}`)).slice(0, 16);
/// THE ROW BADGES the accounts chose, by today's public row key. A row key is
/// good only for its UTC day, so this map is too; an anonymous row carries no
/// name and the caller never gives it one of these.
async function rowBadgeKeys(env, day) {
  const by = await rowBadgesByAccount(env);
  if (!by.size) return null;
  const out = {};
  for (const [account, badge] of by) out[await rowKey(env, account, day)] = badge;
  return out;
}

/// EVERY ROW AS IT MAY BE SERVED, and the count, kept a minute at the edge:
/// every open ranking asks again each minute and `standings` reads every
/// claimed device. Only what an answer may carry is kept — no account id, and
/// an anonymous row's name never.
const KEPT_SECONDS = 60;
/// …AND ONCE AN ISOLATE, a worked-out ranking and never one being worked out:
/// a request's I/O is its own, so a promise another request began dies with that
/// request and every page that waited on it hangs until its own timeout.
let keptHere = null;
/// A badge choice changes the served rows at once: drop the isolate copy and
/// the edge copy of the worked-out ranking.
export async function forgetKept(request, env) {
  keptHere = null;
  const cache = typeof caches !== "undefined" ? caches.default : null;
  if (cache) await cache.delete(new Request(new URL("/api/contributors/kept", request.url).toString()));
}
async function kept(request, env) {
  // NO FRESHER THAN THE EDGE'S MINUTE, so only where there is an edge.
  if (typeof caches === "undefined") return keptWorkedOut(request, env);
  if (keptHere && Date.now() - keptHere.at < KEPT_SECONDS * 1000) return keptHere.body;
  const body = await keptWorkedOut(request, env);
  keptHere = { at: Date.now(), body };
  return body;
}
/// The edge keeps contribution totals for one minute. Current identity settings
/// are applied when rows are projected for the reader.
async function keptWorkedOut(request, env) {
  const cache = typeof caches !== "undefined" ? caches.default : null;
  const at = new Request(new URL("/api/contributors/kept", request.url).toString());
  const hit = cache && await cache.match(at);
  if (hit) return hit.json();
  // THE PUBLISHED RANKING when it is current: it is this same body, worked out once.
  const published = await publishedContributors(env);
  const base = published ? { rankings: published.rankings, everyone: published.rankings.all, day: published.day, computing: published.computing, pool: published.pool,
    merit: published.merit || null }
    : await everyoneOf(env);
  const rowBadges = await rowBadgeKeys(env, base.day);
  const body = rowBadges ? { ...base, rowBadges } : base;
  if (cache) await cache.put(at, new Response(JSON.stringify(body),
    { headers: { "content-type": "application/json", "cache-control": `public, max-age=${KEPT_SECONDS}` } }));
  return body;
}
/// EVERY ROW AS IT MAY BE SERVED: no account id, and a name, a mark or the
/// honour only on a row whose account agreed to be named. Null when `wait`
/// and the paid half did not answer for the marks.
async function everyoneOf(env, wait = false) {
  const day = keyDay(), rows = await standings(env, day);
  const profiles = await contributorAccounts(env, rows.filter(row => row.named).map(row => row.id));
  // THE PAID HALF answers a hundred accounts an ask, so the named rows go in parts.
  const marks = await contributorMarks(env, profiles, wait);
  if (!marks) return null;
  const everyone = rows.map(e => {
    const person = profiles.get(e.id), named = !!person?.named;
    return { key: e.key, ...(named ? publicContributorIdentity(person, marks[e.id]) : { name: null }),
      points: e.points, recent: e.recent, week: e.week, last_week: e.last_week, contributor_rank: contributorRank(e.points),
      ...(named && e.volunteer ? { volunteer: true } : {}),
      _work: e._work, _recent: e._recent, _week: e._week, _last: e._last };
  });
  const rankings = Object.fromEntries(Object.entries({ ...PERIODS, last_week: "last_week" }).map(([period, key]) => [period, ranked(everyone, key)]));
  return { rankings, everyone: rankings.all, day, computing: await computingNow(env), pool: await poolOf(env), merit: await meritTotals(env).catch(() => null) };
}

/// THE RANKING AS A FILE (docs/BOARD.md §"The public stats"): the worker's
/// ten-minute cron writes it to the public bucket, and a signed-out page reads
/// it from the CDN instead of asking. Each period is placed here by the same
/// `ranked` every answer uses, so the page only slices. The reader's own row
/// (`you`) needs who is asking, so a signed-in page still asks `/api/contributors`,
/// which reads this file back while it is current.
export const CONTRIBUTORS_KEY = "stats/contributors.json";
/// Read back while younger than this many publish periods.
const CONTRIBUTORS_FRESH_PERIODS = 2;
export function contributorsFile(body, at = iso(Date.now())) {
  const rankings = body.rankings || Object.fromEntries(Object.entries(PERIODS).map(([period, key]) => [period, ranked(body.everyone, key)]));
  return { ok: true, v: 1, at, day: body.day, computing: body.computing, pool: body.pool || null, merit: body.merit || null, rankings,
    windows: periodWindows(Date.parse(at)) };
}
export async function publishContributors(env, now = Date.now()) {
  if (!env.PUBLIC || !env.ACCOUNTS) return false;
  const every = (await dialsOf(env, now)).stats_contributors_ms;
  const head = await env.PUBLIC.head(CONTRIBUTORS_KEY).catch(() => null);
  // A CRON A FEW SECONDS EARLY still writes: the dial is a period, not a deadline.
  if (head && head.uploaded && now - new Date(head.uploaded).getTime() < every - 60_000) return false;
  // A RANKING WITHOUT ITS MARKS IS NOT PUBLISHED: the last file stays served while fresh.
  const body = await everyoneOf(env, true);
  if (!body) { console.log(JSON.stringify({ event: "contributors.unmarked" })); return false; }
  const file = contributorsFile(body, iso(now));
  await env.PUBLIC.put(CONTRIBUTORS_KEY, JSON.stringify(file), { httpMetadata: { contentType: "application/json",
    cacheControl: `public, max-age=${Math.round(Math.min(every, 600_000) / 2000)}` } });
  return true;
}
async function publishedContributors(env, now = Date.now()) {
  const obj = env.PUBLIC && await env.PUBLIC.get(CONTRIBUTORS_KEY).catch(() => null);
  if (!obj) return null;
  let file;
  try { file = JSON.parse(await obj.text()); } catch { return null; }
  const every = (await dialsOf(env, now)).stats_contributors_ms;
  // A FILE OF ANOTHER DAY keys its rows by another day: never read across midnight.
  if (!file || file.v !== 1 || file.day !== keyDay() || now - Date.parse(file.at) > every * CONTRIBUTORS_FRESH_PERIODS) return null;
  return file;
}

/// WHAT THE BOARD ASKS FOR AND WHAT IS ANSWERING IT, for the compute page's
/// "Demand and compute" (73-compute.js) — docs/BOARD.md §"Demand". ONE COPY FOR
/// EVERY READER: the settler's daemon works it out each minute and writes it to
/// the public bucket as `DEMAND_KEY` (scripts/factoryd.mjs); the page reads that
/// object and `/api/board/demand` serves the same bytes. Worked out per request,
/// each isolate and each edge would keep its own minute, and readers disagree.
const DEMAND_CACHE_SECONDS=30;
export const DEMAND_KEY = "demand.json", DEMAND_CACHE = `public, max-age=${DEMAND_CACHE_SECONDS}`;
/// Answer costs and completed facts share the same bounded current-engine
/// sample and its first timestamp; unrelated official facts cannot dilute it.
export const DEMAND_COST_MS = 86_400_000;
/// The engine/time index supplies at most this many recent answer samples.
export const DEMAND_COST_SCAN = 20_000;
/// …AND PRICED AGAIN THIS OFTEN, kept per `env` between: a day's price moves
/// slowly, and reading the day back is seconds of the database every time. The
/// owed rows and the open questions are counted on the same clock: each reads
/// a table that does not fit in memory, and once a minute it pushed the
/// volunteers' own rows out of the cache until their syncs timed out on locks.
export const DEMAND_COST_EVERY_MS = 10 * 60_000;
/// …EACH OF ITS STATEMENTS GIVEN THIS LONG, past the daemon's thirty seconds: on
/// a board of a million and a half open questions the day's join and counts read
/// for tens of seconds, read-only, once in `DEMAND_COST_EVERY_MS`.
export const DEMAND_COST_TIMEOUT_MS = 120_000;
const demandCosts = new WeakMap();
/// THE BOARD'S KINDS OF ORDER, as `orders` lists them, each by the `k` the
/// owed rows are counted under. A kind is added here and named on the page
/// (73-compute.js `ORDER_KIND_NAMES`); a page that does not know it yet shows it by its id.
export const ORDER_KINDS = [["rescore", 1], ["sweep", 2], ["new_build", 0], ["refresh", 3]];
export const DEMAND_SOURCE = statisticsSourceSql('q');
const emptyDemandSources = () => ({ requested: 0, system: 0, unattributed: 0 });
/// THE FLEET THIS MOMENT (`now`): who asked, what they hold and what they
/// answered over the last `NOW_WINDOW_MS`. Every speed above is a day's, and
/// a day's mean hides an afternoon of nobody handed anything.
export const NOW_WINDOW_MS = 10 * 60_000;
/// STARVED: rows wait on the server, enough of them for every asking device to
/// take a pack, while those devices answer under this many each in the window.
/// A healthy hour's fleet answers 450 to 1600 a device.
/// DEPLETED: the mirror image — devices are online and asking while waiting
/// rows drop below the runway floor, warning before the queue runs dry.
export const STARVED_ANSWERS_PER_DEVICE = 15, STARVED_WAITING_PER_DEVICE = 10, STARVED_MIN_ASKING = 3;
export const DEPLETED_WAITING_FLOOR = 1000, DEPLETED_WAITING_PER_DEVICE = 20;
export function waitingOf(orders) {
  return (orders || []).filter((o) => o.kind !== "riven_gain")
    .reduce((n, o) => n + Math.max(0, (o.total || 0) - (o.dispatched || 0)), 0);
}
export function starvedOf(reading, orders) {
  const waiting = waitingOf(orders);
  return reading.asking >= STARVED_MIN_ASKING && waiting >= STARVED_WAITING_PER_DEVICE * reading.asking
    && reading.answered < STARVED_ANSWERS_PER_DEVICE * reading.asking;
}
export function depletedOf(reading, orders) {
  const waiting = waitingOf(orders);
  return reading.asking >= STARVED_MIN_ASKING
    && waiting < Math.max(DEPLETED_WAITING_FLOOR, DEPLETED_WAITING_PER_DEVICE * reading.asking);
}
/// THE READING: three index reads, cheap enough each minute. A lease is read
/// through `questions_holder`: through the open questions it read every one.
async function nowOf(db, now) {
  const since = iso(now - NOW_WINDOW_MS);
  const [asking, held, answered] = await db.batch([
    db.prepare("SELECT COUNT(*) AS n FROM entity_compute_devices WHERE asked_at > ? AND banned = 0").bind(since),
    db.prepare(`WITH held AS MATERIALIZED(SELECT id FROM state_compute_scheduling WHERE leased_to IS NOT NULL AND lease_until > ?)
      SELECT count(*) AS n FROM held h CROSS JOIN LATERAL(SELECT 1 FROM state_compute_work q WHERE q.id=h.id OFFSET 0)q`).bind(iso(now)),
    db.prepare("SELECT COUNT(*) AS n FROM record_candidate_answers WHERE at > ? AND official = 0").bind(since),
  ]);
  const n = (r) => Number((r.results[0] || {}).n || 0);
  return { window_seconds: NOW_WINDOW_MS / 1000, asking: n(asking), held: n(held), answered: n(answered) };
}

/// THE WHOLE PICTURE, totals only, never a device or a person (docs/BOARD.md
/// §"Demand" says each field).
/// HOURS TO CLEAR ARE COMPUTE, NOT ROWS: one riven search costs as much as
/// dozens of board rows, so rows per hour cannot say when the rest is done.
/// Each verb's open work is priced at what one of its facts cost over the day
/// and divided by the compute the volunteers answered per hour: every order
/// listed, so the countdown is when the total the page shows is done. Null
/// where a verb with work formed no fact to price it by.
/// THE ORDERS ARE ONE LIST, a kind a row (`ORDER_KINDS`): what each kind owes,
/// and how much of it a device has taken — the rest waits on the server.
export async function demandOf(env, now = Date.now(), scan = DEMAND_COST_SCAN, options = {}) {
  const db = env.LIBRARY, at = iso(now);
  const supplied=options.counts,countsAt=Date.parse(supplied?.countsAt);
  if(!supplied?.key||!supplied.by||!supplied.sources||!supplied.takenBy||!Array.isArray(supplied.openOf)||!Number.isFinite(countsAt)||countsAt>now)
    throw Error('complete statistics counts required');
  const { fresh: inventory, lastComplete } = await readInventoryState(db, now);
  const inventorySample = inventory || lastComplete;
  const engine = inventorySample?.engine || null;
  const cut=await db.prepare('SELECT compute_order_cut_epoch() AS at').first();
  const epoch=cut?.at || null;
  const cached = demandCosts.get(env), kept = cached?.engine === engine && cached?.epoch === epoch ? cached : null;
  if(supplied.key.epoch!==epoch || (inventorySample &&
    JSON.stringify(supplied.key.inventory)!==JSON.stringify([engine,inventorySample.source??null,inventorySample.snapshot])))
    throw Error('statistics source changed');
  const counts={...supplied,countsAt};
  const costs = kept && now >= kept.costsAt && now - kept.costsAt < (options.costEveryMs || DEMAND_COST_EVERY_MS) ? kept : null;
  const began = performance.now();
  const reads = await db.batch([
    db.prepare(`SET LOCAL statement_timeout = ${counts && costs ? "DEFAULT" : DEMAND_COST_TIMEOUT_MS}`),
    ...(options.pace ? [] : [db.prepare(`SELECT ${SPLIT} FROM state_board_measurement_selection WHERE finished_at >= ?`).bind(iso(now - PACE_HOURS * 3_600_000))]),
    db.prepare(`SELECT COUNT(*) AS n, SUM(CASE WHEN started_at IS NULL THEN 0 ELSE 1 END) AS started
                FROM entity_appraisal_requests WHERE done_at IS NULL AND request IS NOT NULL AND at > ? AND channel != ?`)
      .bind(iso(now - 86_400_000), SURVEY_CHANNEL),
    // EACH SURVEY AS A GOAL: every riven shape of one weapon on one ruler, how
    // many two owners have agreed on and how many anyone has begun. A survey
    // whose every shape is agreed is reached, and no longer a goal.
    db.prepare(`SELECT weapon, ruler, COUNT(*) AS shapes, SUM(CASE WHEN agreed_at IS NULL THEN 0 ELSE 1 END) AS agreed, SUM(CASE WHEN started_at IS NULL THEN 0 ELSE 1 END) AS started,
                SUM(CASE WHEN agreed_at >= ?3::text THEN 1 ELSE 0 END) AS lately
                FROM entity_appraisal_requests WHERE channel = ?1::text AND request IS NOT NULL AND at > ?2::text GROUP BY weapon, ruler
                HAVING SUM(CASE WHEN agreed_at IS NULL THEN 0 ELSE 1 END) < COUNT(*) ORDER BY MIN(at), weapon`)
      .bind(SURVEY_CHANNEL, iso(now - SURVEY_KEEP_MS), iso(now - PACE_HOURS * 3_600_000)),
    // THE LAST WHOLE HOURS, the one under way left out.
    db.prepare(`SELECT COALESCE(SUM(CASE WHEN hour >= ?1::text THEN ms ELSE 0 END), 0) AS ms,
                  COALESCE(SUM(CASE WHEN hour < ?1::text THEN ms ELSE 0 END), 0) AS previous_ms
                FROM record_hourly_compute_totals WHERE hour >= ?3::text AND hour < ?2::text`)
      .bind(iso(now - PACE_HOURS * 3_600_000).slice(0, 13), iso(now).slice(0, 13), iso(now - 2 * PACE_HOURS * 3_600_000).slice(0, 13)),
    ...(costs ? [] : [
      // Bounded samples and indexed lateral lookups avoid a full question-table
      // join chosen from an underestimated engine population.
      db.prepare(`WITH s AS MATERIALIZED (SELECT question,compute_ms,at FROM record_candidate_answers
                    WHERE at >= ?1::text AND official = 0 AND (?3::text IS NULL OR engine = ?3::text)
                    ORDER BY at DESC,id DESC LIMIT ?2::bigint),
                  sample AS (SELECT MIN(at) AS at FROM s)
                  SELECT q.verb,SUM(COALESCE(s.compute_ms,0)) AS ms,
                    COUNT(DISTINCT CASE WHEN q.fact_at >= sample.at AND (?3::text IS NULL OR q.fact_engine = ?3::text)
                      THEN s.question END) AS facts
                  FROM s CROSS JOIN sample CROSS JOIN LATERAL
                    (SELECT verb,fact_at,fact_engine FROM state_compute_work WHERE id=s.question OFFSET 0) q GROUP BY q.verb`)
        .bind(iso(now - DEMAND_COST_MS), scan, engine),
    ]),
  ]);
  const [, done, gains, surveys, answered, ...rest] = options.pace
    ? [reads[0], { results: [options.pace] }, ...reads.slice(1)] : reads;
  const spent=costs?null:rest[0],counted=counts;
  const by = counted.by;
  const h = done.results[0] || {};
  const perHour = (x) => Math.round(Number(x || 0) / PACE_HOURS);
  const { msOf, factsOf } = costs || { msOf: Object.fromEntries(spent.results.map((r) => [r.verb, Number(r.ms)])),
    factsOf: Object.fromEntries(spent.results.map((r) => [r.verb, Number(r.facts)])) };
  if (!costs) {
    demandCosts.set(env,{engine,epoch,costsAt:now,msOf,factsOf});
    options.onCosts?.(performance.now()-began);
  }
  const msPerHour = Number((answered.results[0] || {}).ms || 0) / PACE_HOURS;
  // THE BOARD'S ROWS are the queue's; every other verb's open questions are its work.
  const left = { simulate: (by[0] || 0) + (by[1] || 0) + (by[2] || 0) + (by[3] || 0) };
  for (const r of counted.openOf) if (r.verb !== "simulate") left[r.verb] = (left[r.verb] || 0) + r.n;
  let ms = 0;
  for (const [verb, n] of Object.entries(left)) {
    if (!n) continue;
    if (!(factsOf[verb] > 0 && msOf[verb] > 0)) { ms = null; break; }
    ms += n * (msOf[verb] || 0) / factsOf[verb];
  }
  const clearHours = ms !== null && msPerHour > 0 ? ms / msPerHour : null;
  const gainsTotal = Number((gains.results[0] || {}).n || 0);
  const orders = [...ORDER_KINDS.map(([kind, k]) => ({ kind, total: by[k] || 0, dispatched: Math.min(by[k] || 0, counted.takenBy[k] || 0),
    sources: counted.sources[k] || emptyDemandSources() })),
    { kind: "riven_gain", total: gainsTotal, dispatched: Number((gains.results[0] || {}).started || 0),
      sources: { ...emptyDemandSources(), requested: gainsTotal } }]
    .filter((o) => o.total > 0);
  // The scheduler attributes a shared question to its earliest live demand once.
  const reports = new Map();
  for (const row of counted.openOf.filter(row => ["simulate_report", "optimize_report"].includes(row.verb))) {
    const kind = row.producer || "unattributed_calculation", order = reports.get(kind) || { kind, total: 0, dispatched: 0, sources: emptyDemandSources() };
    order.total += row.n; order.dispatched += row.dispatched; order.sources[row.source] += row.n; reports.set(kind, order);
  }
  orders.push(...[...reports.values()].sort((a, b) => a.kind.localeCompare(b.kind)));
  const reading = await nowOf(db, now);
  let goal = null;
  if (inventory) {
    let work = 0;
    for (const [verb, count] of Object.entries(inventory.verbs)) {
      if (!count) continue;
      if (!(factsOf[verb] > 0 && msOf[verb] > 0)) { work = null; break; }
      work += count * (msOf[verb] || 0) / factsOf[verb];
    }
    goal = { ...inventory, clear_hours: work !== null && msPerHour > 0 ? work / msPerHour : null };
  }
  const sampledAt=iso(counts ? counts.countsAt : now);
  return { ok: true, v: 1, at, counts_at: sampledAt, expires_at: statisticsExpiresAt(sampledAt), order_epoch: epoch,
    computing: await computingNow(env),
    owed: { new_builds: by[0] || 0, rescores: by[1] || 0, sweeps: by[2] || 0, refreshes: by[3] || 0 },
    riven_gains: Number((gains.results[0] || {}).n || 0),
    orders,
    goal,
    last_complete: lastComplete,
    clearance: clearanceOf(inventory || lastComplete, { msOf, factsOf, perHour: msPerHour,
      previousPerHour: Number((answered.results[0] || {}).previous_ms || 0) / PACE_HOURS, at, sampleHours: PACE_HOURS }),
    surveys: surveys.results.map(({ lately, ...g }) => {
      const s = { weapon: g.weapon, ruler: g.ruler, shapes: Number(g.shapes), agreed: Number(g.agreed), started: Number(g.started) };
      const pace = Number(lately || 0) / (PACE_HOURS);
      return { ...s, clear_hours: pace > 0 ? (s.shapes - s.agreed) / pace : null };
    }),
    per_hour: { volunteers: perHour(h.volunteers), official: perHour(h.official) }, clear_hours: clearHours,
    now: { ...reading, starved: starvedOf(reading, orders), depleted: depletedOf(reading, orders) } };
}

// One queue entry contributes to one zone, including while leased. Independent
// fleet and throughput readings can be missing without hiding the zone counts.
export async function queueFleetOf(env,pace,now=Date.now()) {
  const db=env.LIBRARY,at=iso(now);
  const cut=await db.prepare('SELECT compute_order_cut_epoch() AS epoch').first();
  const [flow,devices,held,reading]=await Promise.all([
    pace(now).catch(()=>null),computingNow(env).catch(()=>null),
    db.prepare(`WITH cut_epoch AS MATERIALIZED (SELECT compute_order_cut_epoch() AS epoch),
      held AS MATERIALIZED (
        SELECT s.id,s.task_id,coalesce(s.zone,factory_default_zone(s.producer)) AS z,coalesce(s.zone_position,s.task_id) AS pos
        FROM state_compute_scheduling s
        WHERE s.leased_to IS NOT NULL AND s.lease_until>?1::text AND s.state='open'
      ),
      led_ids AS MATERIALIZED (
        SELECT h.question AS id FROM state_task_answer_heads h
        UNION
        SELECT pv.question AS id FROM state_pending_verifications pv
      ),
      led AS MATERIALIZED (
        SELECT s.id,s.task_id,coalesce(s.zone,factory_default_zone(s.producer)) AS z,coalesce(s.zone_position,s.task_id) AS pos
        FROM led_ids l JOIN state_compute_scheduling s ON s.id=l.id AND s.state='open'
      ),
      combined AS (
        SELECT coalesce(h.id,l.id) AS id,coalesce(h.task_id,l.task_id) AS task_id,
          coalesce(h.z,l.z) AS z,coalesce(h.pos,l.pos) AS pos,
          (h.id IS NOT NULL) AS is_held,(l.id IS NOT NULL) AS is_led
        FROM held h FULL OUTER JOIN led l ON h.id=l.id
      )
      SELECT c.z::int AS zone,
        (count(*) FILTER (WHERE c.is_held))::int AS n,
        (count(*) FILTER (WHERE c.is_held AND NOT c.is_led))::int AS computing,
        (count(*) FILTER (WHERE c.is_led))::int AS verifying
      FROM combined c
      WHERE (SELECT epoch FROM cut_epoch) IS NULL
         OR compute_order_cancelled(c.id,c.task_id,c.z,c.pos,'open') IS NULL
      GROUP BY c.z ORDER BY c.z`).bind(at).all().then(r=>r.results).catch(()=>null),
    nowOf(db,now).catch(()=>null),
  ]);
  const per_hour=flow ? {volunteers:Math.round(Number(flow.volunteers)/PACE_HOURS),official:Math.round(Number(flow.official)/PACE_HOURS)} : null;
  return {at,expires_at:statisticsExpiresAt(at),order_epoch:cut.epoch,per_hour,devices:devices===null?null:Number(devices),held,reading};
}

export async function queueDemandOf(env,{fleet=null,detail=null,prices=null,now=Date.now}={}) {
  const db=env.LIBRARY;
  const row=await readQueueCounts(db);
  if(!row)return row;
  const active=fleet && Date.parse(fleet.expires_at)>now() && fleet.order_epoch===row.order_epoch ? fleet : null;
  const {total,activeTotal,stagedTotal,combinedZones,orders,activeOrders,states,zoneStates}=queuePipeline(
    row.zones,row.staged??[],active?.held??null);
  const current=detail && currentStatistics(detail,now()) && detail.order_epoch===row.order_epoch ? detail : null;
  const queue={total,active:activeTotal,staged:stagedTotal,...(states?{states}:{}),zones:combinedZones,zone_states:zoneStates};
  return {...(current??{}),ok:true,v:1,at:row.counts_at,counts_at:row.counts_at,expires_at:statisticsExpiresAt(row.counts_at),
    order_epoch:row.order_epoch,queue,orders,per_hour:active?.per_hour??null,computing:active?.devices??null,
    clear_hours:queueHours(row,total,prices,now()),
    now:active?.reading ? {...active.reading,starved:active.held?starvedOf(active.reading,activeOrders):null,depleted:active.held?depletedOf(active.reading,activeOrders):null} : null,
    fleet_at:active?.at??null,...(current?{details_at:current.counts_at}:{})};
}

/// THE PAGE'S FALLBACK, where the bucket's own address is not reached: the
/// daemon's object as it stands, never worked out here.
// A proxied WebView without a format marker can only render the complete
// category and pace breakdown. Queue zones cannot supply those categories.
function needsCategoryDemand(request) {
  return new URL(request.url).searchParams.get("format") !== "queue"
    && !request.headers.has("sec-fetch-site") && /^Mozilla\//i.test(request.headers.get("user-agent") || "");
}
function hasCategoryDemand({ owed, per_hour, surveys }) {
  return [owed?.new_builds, owed?.rescores, owed?.sweeps, owed?.refreshes ?? 0,
    per_hour?.volunteers, per_hour?.official].every(n => Number.isSafeInteger(n) && n >= 0)
    && (surveys == null || (Array.isArray(surveys) && surveys.every(g => g && typeof g.weapon === "string")));
}
async function demand(request, env) {
  const obj = env.PUBLIC && await env.PUBLIC.get(DEMAND_KEY).catch(() => null);
  if (!obj) return json({ ok: false, error: "no_demand" }, 503);
  const response=new Response(obj.body);
  let value;try{value=await response.clone().json();}catch{return json({ok:false,error:'invalid_demand'},503);}
  if(!currentStatistics(value))return json({ok:false,error:'stale_demand'},503);
  const vary = "User-Agent, Sec-Fetch-Site";
  if (needsCategoryDemand(request) && !hasCategoryDemand(value))
    return json({ ok: false, error: "demand_breakdown_unavailable" }, 200, { vary });
  const seconds=Math.max(0,Math.min(DEMAND_CACHE_SECONDS,Math.floor((Date.parse(value.expires_at)-Date.now())/1000)));
  return new Response(response.body, { headers: { vary, "content-type": "application/json", "cache-control": `public, max-age=${seconds}` } });
}

/// THE HOME HERO'S TALLY: every score the board holds, by who computed it, and
/// how many an hour over the pace window (`PACE_HOURS`). Counting the whole table costs a scan, so that count is a
/// BASE kept `TALLY_BASE_MS` at the edge and each answer adds the rows finished
/// since it, read on `scores_pace`. A row replaced since the base is counted
/// again until the next base; the volunteers' count stays exact either way.
export const TALLY_BASE_MS = 60 * 60_000;
const SPLIT = `SUM(CASE WHEN measured_by LIKE 'verified:%' THEN 1 ELSE 0 END) AS volunteers, SUM(CASE WHEN measured_by LIKE 'verified:%' THEN 0 ELSE 1 END) AS official`;
const split = (r) => ({ volunteers: (r && r.volunteers) || 0, official: (r && r.official) || 0 });
export async function scorePace(env, now = Date.now()) {
  return split(await env.LIBRARY.prepare(`SELECT ${SPLIT} FROM state_board_measurement_selection WHERE finished_at >= ?`)
    .bind(iso(now - PACE_HOURS * 3_600_000)).first());
}
/// THE BASE: every score by who computed it, as of `at`.
export async function tallyBase(db, now = Date.now()) {
  return { at: iso(now), ...split(await db.prepare(`SELECT ${SPLIT} FROM state_board_measurement_selection`).first()) };
}
/// THE TALLY'S BODY from a base: the worker's answer and the settler's file
/// (`TALLY_KEY`) are this one function.
export async function tallyOf(env, base, now = Date.now(), pace = null) {
  const db = env.LIBRARY;
  let totals = { volunteers: 0, official: 0 }, perHour = { volunteers: 0, official: 0 };
  if (db && base) {
    const reads = await db.batch([
      db.prepare(`SELECT ${SPLIT} FROM state_board_measurement_selection WHERE finished_at > ?`).bind(base.at),
      ...(pace ? [] : [db.prepare(`SELECT ${SPLIT} FROM state_board_measurement_selection WHERE finished_at >= ?`).bind(iso(now - PACE_HOURS * 3_600_000))]),
    ]);
    const [since, hour] = pace ? [reads[0], { results: [pace] }] : reads;
    const s = split(since.results[0]);
    totals = { volunteers: base.volunteers + s.volunteers, official: base.official + s.official };
    const h = split(hour.results[0]);
    perHour = { volunteers: Math.round(h.volunteers / PACE_HOURS), official: Math.round(h.official / PACE_HOURS) };
  }
  return { ok: true, v: 1, at: iso(now), totals, per_hour: perHour, computing: await computingNow(env) };
}
/// …AS A FILE, written by the settler every `stats_tally_ms` (scripts/factoryd.mjs)
/// and read by the home page from the CDN; this answer is its fallback.
export const TALLY_KEY = "stats/tally.json", TALLY_CACHE = "public, max-age=30";
async function tally(request, env) {
  const cache = typeof caches !== "undefined" ? caches.default : null;
  const key = new Request(new URL("/api/board/tally", request.url).toString());
  const hit = cache && await cache.match(key);
  if (hit) return hit;
  const db = env.LIBRARY;
  const baseKey = new Request(new URL("/api/board/tally/base", request.url).toString());
  let base = cache && await cache.match(baseKey).then((r) => (r ? r.json() : null));
  if (!base && db) {
    base = await tallyBase(db);
    if (cache) await cache.put(baseKey, new Response(JSON.stringify(base),
      { headers: { "content-type": "application/json", "cache-control": `public, max-age=${TALLY_BASE_MS / 1000}` } }));
  }
  const r = new Response(JSON.stringify(await tallyOf(env, base)),
    { headers: { "content-type": "application/json", "cache-control": "public, max-age=60" } });
  if (cache) await cache.put(key, r.clone());
  return r;
}

/// THE NAV'S COUNT, asked by every page a reader opens, so held a minute in the
/// edge cache and computed by one cheap count.
async function computingCount(request, env) {
  const cache = typeof caches !== "undefined" ? caches.default : null;
  const key = new Request(new URL("/api/board/computing", request.url).toString());
  const hit = cache && await cache.match(key);
  if (hit) return hit;
  const r = new Response(JSON.stringify({ ok: true, computing: await computingNow(env) }),
    { headers: { "content-type": "application/json", "cache-control": "public, max-age=60" } });
  if (cache) await cache.put(key, r.clone());
  return r;
}

/// THE ARCHIVED HONOURS BOARD (`/api/badges/honours`) and the settled periods
/// the honours page picks from (`/api/badges/periods`). No internal ids leave;
/// the reader sees the archive's rank and points and the account's current name.
export async function honoursRoute(request, env, path) {
  if (request.method !== "GET") return no("method", 405);
  if (!badgesArchiveOn(env) || !env.ACCOUNTS) return no("unavailable", 503);
  const q = new URL(request.url).searchParams;
  const kind = q.get("period") || "week";
  if (kind !== "week" && kind !== "month") return no("bad_period");
  if (path === "/api/badges/periods") return json({ ok: true, periods: await honoursPeriods(env, kind) });
  const year = q.get("year");
  if (year === null) {
    const latest = await honoursLatest(env, kind);
    return latest ? json({ ok: true, ...latest }) : no("not_found", 404);
  }
  if (!/^\d{4}$/.test(year) || Number(year) < 1970) return no("bad_period");
  const y = Number(year);
  let starts_at;
  if (kind === "week") {
    if (!/^\d{1,2}$/.test(q.get("week") || "")) return no("bad_period");
    const week = Number(q.get("week"));
    if (week < 1 || week > weekCount(y)) return no("bad_period");
    starts_at = weekStart(y, week);
  } else {
    if (!/^\d{1,2}$/.test(q.get("month") || "")) return no("bad_period");
    const month = Number(q.get("month"));
    if (month < 1 || month > 12) return no("bad_period");
    starts_at = iso(Date.UTC(y, month - 1, 1));
  }
  const board = await honoursBoard(env, kind, starts_at);
  return board ? json({ ok: true, ...board }) : no("not_found", 404);
}

/// The response for a contribution path, or null for a path that is not one.
export async function contributionRoute(request, env, path) {
  if (path === "/api/contributors") {
    if (request.method !== "GET") return no("method", 405);
    if (!env.ACCOUNTS) return json({ ok: true, contributors: [] });
    const me = env.AUTH_SECRET ? await sessionAccount(env, request) : null;
    const q = new URL(request.url).searchParams;
    const name = (q.get("name") || "").trim();
    if (name) return person(request, env, name);
    const limit = Math.min(MOST, Math.max(1, parseInt(q.get("limit"), 10) || PAGE));
    return ranking(request, env, q.get("period") || "all", limit, me);
  }
  if (path === "/api/badges") {
    if (request.method !== "GET") return no("method", 405);
    return json({ ok: true, badges: BADGES }, 200, { "cache-control": "public, max-age=300" });
  }
  if (path === "/api/badges/honours" || path === "/api/badges/periods") return honoursRoute(request, env, path);
  if (path === "/api/board/computing") {
    if (request.method !== "GET") return no("method", 405);
    return computingCount(request, env);
  }
  if (path === "/api/board/demand") {
    if (request.method !== "GET") return no("method", 405);
    return demand(request, env);
  }
  if (path === "/api/board/tally") {
    if (request.method !== "GET") return no("method", 405);
    return tally(request, env);
  }
  if (path === "/api/board/points") {
    if (request.method !== "POST") return no("method", 405);
    return noteFactoryCall(request, env, path, async () => {
      let b = {};
      try { b = JSON.parse((await request.text()) || "{}"); } catch (_) { return no("not_json"); }
      return devicePoints(env, b);
    });
  }
  if (path === "/api/board/ledger") {
    if (request.method !== "POST") return no("method", 405);
    let b = {};
    try { b = JSON.parse((await request.text()) || "{}"); } catch (_) { return no("not_json"); }
    return deviceLedger(request, env, b);
  }
  const posts = { "/api/account/devices/claim": claimDevice, "/api/account/devices/label": relabel,
    "/api/account/devices/bulk": bulkDevices, "/api/account/devices/remove": release, "/api/account/contribution": choose, "/api/account/devices/ledger": ownLedger, "/api/account/badges/show": saveShownBadges };
  const gets = ["/api/account/devices", "/api/account/ledger", "/api/account/badges"];
  if (!gets.includes(path) && !posts[path]) return null;
  if (!env.ACCOUNTS || !env.AUTH_SECRET) return no("unavailable", 503);
  const get = gets.includes(path);
  if (request.method !== (get ? "GET" : "POST")) return no("method", 405);
  if (!get && !sameSite(request)) return no("cross_site", 403);
  const account = await sessionAccount(env, request);
  if (!account) return no("not_signed_in", 401);
  if ((path === "/api/account/badges" || path === "/api/account/badges/show") && !badgesArchiveOn(env)) {
    return no("unavailable", 503);
  }
  if (path === "/api/account/badges") {
    return json({ ok: true, ...await accountBadgeView(env, account) });
  }
  if (path === "/api/account/ledger") {
    if (!env.LIBRARY) return no("unavailable", 503);
    return accountLedger(env, account, ledgerFrom(new URL(request.url).searchParams.get("from") ?? undefined));
  }
  if (get) return devices(request, env, account);
  let b = {};
  try { b = JSON.parse((await request.text()) || "{}"); } catch (_) { return no("not_json"); }
  const out = await posts[path](env, account, b);
  if (path === "/api/account/badges/show") await forgetKept(request, env);
  return out;
}
