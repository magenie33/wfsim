// BADGE SETTLEMENT (worker/badges.js, worker/pg/badge_archive.sql): the closed
// week and month are archived from the hourly ledger only after the credit
// pipeline's own ingest progress has passed their end, ranked on the exact work
// with only equal work tied (1, 1, 3) while the table shows whole points, and
// every account whose rank
// reaches the last badge granted one tier once per period; a repeated settlement
// grants nothing and a settlement that stopped part way resumes from its frozen
// table; each UTC day settles its accounts' positive points once; crossing 7, 30,
// 90, 180 or 365 contributed days advances the long-term badge and each
// further whole year a star; a day with a fraction of a point still counts, and a
// refused device's credited hours still settle as the live board counts them.
// A named account chooses up to five profile badges and one ranking-row badge
// from what it earned; a profile, a ranking row and the archived honours board
// show badges or a name only while the account is currently named.
//   node scripts/check_badges.mjs
import { sha256 } from "../worker/accounts.js";
import { readFileSync } from "node:fs";
import { BADGES, badgesArchiveOn, closedDay, closedWindow, ledgerThrough, periodStanding, rankBadge,
  accountBadges, accountBadgeView, backfillDays, contributionState, earnedBadges, honoursBoard, honoursLatest,
  honoursPeriods, rowBadgesByAccount, saveShownBadges, settleBadges, settleDays, settlePeriod, shownBadges,
  weekOf } from "../worker/badges.js";
import { contributionRoute, ranked } from "../worker/contribution.js";
import { contributorProfilesRoute } from "../worker/contributor_profiles.js";
import { contributorAccounts } from "../worker/contributor_identity.js";
import { testDb } from "./pg/test_db.mjs";

let failures = 0;
const check = (what, ok, detail = "") => {
  console.log(`  ${ok ? "ok " : "FAIL"}  ${what}${ok || !detail ? "" : `   ${detail}`}`);
  if (!ok) failures++;
};

const L = await testDb("library"), A = await testDb("accounts");
await A.exec(readFileSync(new URL("../worker/pg/badge_archive.sql", import.meta.url), "utf8"));
const env = { ACCOUNTS: A, LIBRARY: L };
const H = 3_600_000, POINT = 1e9;
const NOW = Date.parse("2026-06-15T02:00:00.000Z");
const WEEK_FROM = "2026-06-08T00:00:00.000Z", WEEK_UNTIL = "2026-06-15T00:00:00.000Z";
const newAccount = (id) => A.run("INSERT INTO entity_accounts (id, created_at, username) VALUES (?, '2026-01-01', ?)", id, id);
const newDevice = async (v, id) => {
  await L.run("INSERT INTO entity_compute_devices (id, seen) VALUES (?, '2026-01-01')", v);
  await A.run("INSERT INTO record_compute_device_ownership_intervals (verifier, account, from_hour, until_hour) VALUES (?, ?, '', NULL)", v, id);
};
const newWork = (v, hour, points) => L.run("INSERT INTO record_hourly_compute_totals (verifier, hour, work) VALUES (?, ?, ?)", v, hour, points * POINT);
const setThrough = (t) => L.run(
  "INSERT INTO state_factory_progress (name, through) VALUES ('repay', ?1) ON CONFLICT (name) DO UPDATE SET through = excluded.through", t);

const week = [];
for (let i = 1; i <= 21; i++) {
  const id = `w${String(i).padStart(2, "0")}`;
  await newAccount(id); await newDevice(`v${id}`, id);
  await newWork(`v${id}`, "2026-06-09T00", 2200 - i * 100);
  week.push(id);
}
// BEFORE THE CLOSED WEEK, so it must not reach the week's table.
await newWork("vw01", "2026-06-01T00", 5_000);
for (const [id, points] of [["m1", 900], ["m2", 800], ["m3", 700]]) {
  await newAccount(id); await newDevice(`v${id}`, id);
  await newWork(`v${id}`, "2026-05-10T00", points);
}
// BEFORE THE CLOSED MONTH.
await newAccount("april"); await newDevice("vapril", "april"); await newWork("vapril", "2026-04-15T00", 9_999);
// A REFUSED CLIENT, ONE NOBODY HELD, AND ONE A FRACTION OF A POINT SHORT OF A
// WHOLE DAY'S POINT: the refusal is momentary and credit is permanent, so the
// refused device's work still counts; the fractional day is not a ranking row but
// is still a contributed day.
await newAccount("refused");
await L.run("INSERT INTO entity_compute_devices (id, seen, banned) VALUES ('vrefused', '2026-01-01', 1)");
await A.run("INSERT INTO record_compute_device_ownership_intervals (verifier, account, from_hour, until_hour) VALUES ('vrefused', 'refused', '', NULL)");
await newWork("vrefused", "2026-06-09T00", 50);
await L.run("INSERT INTO entity_compute_devices (id, seen) VALUES ('vfree', '2026-01-01')");
await newWork("vfree", "2026-06-09T00", 100_000);
await newAccount("frac"); await newDevice("vfrac", "frac"); await newWork("vfrac", "2026-06-09T00", 0.4);
// A TIE ON THE EXACT WORK: tie_c is a fraction of a point ahead, so it ranks first
// and the two accounts with equal work share the rank after it.
for (const [id, points] of [["tie_b", 500], ["tie_a", 500], ["tie_c", 500.9]]) {
  await newAccount(id); await newDevice(`v${id}`, id);
  await newWork(`v${id}`, "2026-03-02T00", points);
}
// TWO ACCOUNTS TIED AT THE TOP, one a whole point behind: the ranks are 1, 1, 3.
for (const [id, points] of [["tie_x", 700], ["tie_y", 700], ["tie_z", 600]]) {
  await newAccount(id); await newDevice(`v${id}`, id);
  await newWork(`v${id}`, "2026-01-05T00", points);
}
// A FRACTION OF A POINT AND EXACTLY ONE: only a whole point admits an account,
// and it is admitted on both sides (the live ranking and the settlement).
for (const [id, points] of [["sub", 0.5], ["subb", 0.999], ["one", 1]]) {
  await newAccount(id); await newDevice(`v${id}`, id);
  await newWork(`v${id}`, "2026-02-02T00", points);
}

check("the archive is off unless the worker sets BADGES_ARCHIVE=1",
  !badgesArchiveOn({}) && badgesArchiveOn({ BADGES_ARCHIVE: "1" }));
const ids = BADGES.map((b) => b.id);
const SHAPES = new Set(["circle", "shield"]);
const FROZEN_IDS = ["weekly_champion", "weekly_top3", "weekly_top10", "weekly_top20",
  "monthly_champion", "monthly_top3", "monthly_top10", "monthly_top20", "contribution"];
check("the badge ids are the frozen wire names the page and the archive share",
  ids.slice().sort().join() === FROZEN_IDS.slice().sort().join());
check("every badge has a unique id, an English name and a drawing",
  new Set(ids).size === BADGES.length
  && BADGES.every((b) => /^[A-Z][A-Za-z0-9 -]+$/.test(b.name) && SHAPES.has(b.shape) && b.glyph.length === 1 && Number.isInteger(b.tone)),
  ids.join());
const ranks = (kind) => BADGES.filter((b) => b.kind === kind && b.ranks)
  .flatMap((b) => Array.from({ length: b.ranks[1] - b.ranks[0] + 1 }, (_, i) => b.ranks[0] + i));
const FIRST_TWENTY = Array.from({ length: 20 }, (_, i) => i + 1).join();
check("the ranking badges cover ranks 1 to 20 of the week and the month once",
  ["week", "month"].every((kind) => ranks(kind).sort((x, y) => x - y).join() === FIRST_TWENTY));
const contribution = BADGES.find((b) => b.id === "contribution");
check("the long-term badge marks 7, 30, 90, 180 and 365 days",
  (contribution?.stages || []).join() === "7,30,90,180,365");
const catalogId = (kind, rank) => BADGES.find((b) => b.kind === kind && b.ranks && rank >= b.ranks[0] && rank <= b.ranks[1])?.id;
check("every one of the first twenty ranks of both periods earns the badge the catalog names for it",
  ["week", "month"].every((kind) => Array.from({ length: 20 }, (_, i) => i + 1)
    .every((rank) => rankBadge(kind, rank) === catalogId(kind, rank)))
  && rankBadge("week", 21) === null && rankBadge("month", 21) === null);
const catalog = await contributionRoute(new Request("https://wfsim.app/api/badges"), {}, "/api/badges").then((r) => r.json());
check("GET /api/badges returns the catalog as it stands",
  JSON.stringify(catalog.badges) === JSON.stringify(BADGES));
check("the catalog answers GET only",
  (await contributionRoute(new Request("https://wfsim.app/api/badges", { method: "POST" }), {}, "/api/badges")).status === 405);
check("the closed week is the previous Monday to Monday, UTC",
  JSON.stringify(closedWindow("week", NOW)) === JSON.stringify({ starts_at: WEEK_FROM, ends_at: WEEK_UNTIL }),
  JSON.stringify(closedWindow("week", NOW)));
check("the closed month is the previous 1st to 1st, UTC",
  JSON.stringify(closedWindow("month", NOW)) === JSON.stringify({ starts_at: "2026-05-01T00:00:00.000Z", ends_at: "2026-06-01T00:00:00.000Z" }));
check("a kind that is not week or month has no closed period", closedWindow("year", NOW) === null);
check("a day is the UTC day before the run", closedDay(NOW).day === "2026-06-14", JSON.stringify(closedDay(NOW)));
check("equal work shares a rank and a fraction ahead takes the one before it",
  (await periodStanding(env, "2026-03-02T00:00:00.000Z", "2026-03-03T00:00:00.000Z"))
    .map((r) => `${r.account}:${r.rank}`).join() === "tie_c:1,tie_a:2,tie_b:2");
check("two tied at the top share rank 1 and the account a point behind takes rank 3",
  (await periodStanding(env, "2026-01-05T00:00:00.000Z", "2026-01-06T00:00:00.000Z"))
    .map((r) => `${r.account}:${r.rank}`).join() === "tie_x:1,tie_y:1,tie_z:3");
const liveSub = ranked([{ key: "sub", points: 0, _work: 0.5 * POINT }, { key: "subb", points: 0, _work: 0.999 * POINT },
  { key: "one", points: 1, _work: POINT }]);
check("a fraction of a point is admitted by neither the live ranking nor the settlement",
  (await periodStanding(env, "2026-02-02T00:00:00.000Z", "2026-02-03T00:00:00.000Z"))
    .map((r) => `${r.account}:${r.rank}`).join() === "one:1"
  && liveSub.map((r) => `${r.key}:${r.rank}`).join() === "one:1"
  && !liveSub[0]._work, JSON.stringify(liveSub));

// NO INGEST PROGRESS, NO SETTLEMENT: the ledger's sweep has not passed the window.
await setThrough("2026-06-14T12:00:00.000Z");
check("the archive reads the credit pipeline's ingest progress", (await ledgerThrough(env)) === "2026-06-14T12:00:00.000Z");
// A DECIDED-BUT-UNCREDITED ANSWER before the sweep is the ledger still owing that
// hour: settling now would freeze a table its credit can still change, so the
// progress it reports is "not yet" even though the sweep itself has passed.
await L.run(
  `INSERT INTO record_candidate_answers (question, engine, device, owner, canon, result, work, at, credit_work, credit_at)
   VALUES ('q-wait', 'e', 'vw01', 'w01', '', '', 1, '2026-06-14T06:00:00.000Z', 1, '2026-06-14T06:00:00.000Z')`);
check("an answer decided before the sweep and not yet credited holds the window", (await ledgerThrough(env)) === null);
check("overdue reports the delay but never bypasses pending credit",
  !(await settlePeriod(env, "week", NOW + 4 * H)).overdue
  && (await settlePeriod(env, "week", NOW + 4 * H + 1)).overdue
  && (await A.get("SELECT COUNT(*) AS n FROM record_badge_periods")).n === 0);
await L.run("UPDATE record_candidate_answers SET credited = 1 WHERE question = 'q-wait'");
check("…until the ledger credits it", (await ledgerThrough(env)) === "2026-06-14T12:00:00.000Z");
const early = await settlePeriod(env, "week", NOW);
check("a period whose window the ledger has not fully credited waits",
  early.settled === false && early.waiting === "ledger" && early.awards === 0
  && !(await A.get("SELECT id FROM record_badge_periods WHERE kind = 'week'")));
check("a kind that is not week or month settles nothing", (await settlePeriod(env, "year", NOW)) === null);

await setThrough("2026-06-15T01:00:00.000Z");
const settled = await settlePeriod(env, "week", NOW);
const storedRow = await A.get("SELECT rankings::text AS r, ledger_through FROM record_badge_periods WHERE kind = 'week'");
const stored = JSON.parse(storedRow.r);
check("the closed week is archived with its final table",
  settled.settled === true && settled.already !== true && settled.rows === 22 && stored.length === 22,
  JSON.stringify(settled));
check("…frozen at the ingest instant that settled it", storedRow.ledger_through === "2026-06-15T01:00:00.000Z");
check("…with each rank and the points inside its window only",
  stored.slice(0, 21).map((r) => r.account).join() === week.join() && stored[0].points === 2_100 && stored[20].points === 100
  && stored.every((r, i) => r.rank === i + 1), JSON.stringify([stored[0], stored[20]]));
check("…and a refused device's credited hours still count, as on the board",
  stored[21].account === "refused" && stored[21].rank === 22 && stored[21].points === 50);
check("…while the fractional day ranks nowhere: a ranking needs a whole point",
  !stored.some((r) => r.account === "frac"));

const awarded = await A.all(
  "SELECT a.account, a.badge_id, a.rank FROM record_badge_awards a JOIN record_badge_periods p ON p.id = a.period_id WHERE p.kind = 'week' ORDER BY a.account");
const badgeOf = Object.fromEntries(awarded.map((r) => [r.account, r.badge_id]));
check("rank 1 wins champion, 2-4 gold, 5-10 silver, 11-20 bronze and 21 nothing",
  settled.awards === 20 && awarded.length === 20
  && badgeOf.w01 === "weekly_champion" && badgeOf.w02 === "weekly_top3" && badgeOf.w04 === "weekly_top3"
  && badgeOf.w05 === "weekly_top10" && badgeOf.w10 === "weekly_top10"
  && badgeOf.w11 === "weekly_top20" && badgeOf.w20 === "weekly_top20" && !badgeOf.w21,
  JSON.stringify(awarded.slice(0, 3)));
const champion = await A.get("SELECT count, first_at, last_at FROM state_account_badge_counts WHERE account = 'w01' AND badge_id = 'weekly_champion'");
check("…and each is counted once, with when it was won",
  (await A.get("SELECT COUNT(*) AS n FROM state_account_badge_counts")).n === 20
  && champion.count === 1 && champion.first_at === "2026-06-15T02:00:00.000Z" && champion.last_at === champion.first_at);

// THE DATABASE REFUSES A SECOND TIER FOR THE SAME ACCOUNT AND PERIOD.
const weekPeriod = await A.get("SELECT id FROM record_badge_periods WHERE kind = 'week'");
let secondTier = "accepted";
try {
  await A.run("INSERT INTO record_badge_awards (account, badge_id, period_id, rank, points, awarded_at) VALUES ('w01', 'weekly_top3', ?, 2, 1, '2026-06-15T02:00:00.000Z')", weekPeriod.id);
} catch (_) { secondTier = "refused"; }
check("the database refuses a second tier for one account and period", secondTier === "refused");

// A CREDIT INSIDE THE CLOSED WEEK AFTER THE ARCHIVE IS MADE CHANGES NOTHING.
await newWork("vw21", "2026-06-12T00", 100_000);
const again = await settlePeriod(env, "week", NOW + H);
const kept = JSON.parse((await A.get("SELECT rankings::text AS r FROM record_badge_periods WHERE kind = 'week'")).r);
check("a period already settled returns at once and keeps its table",
  again.already === true && again.awards === 0 && JSON.stringify(kept) === JSON.stringify(stored)
  && (await A.get("SELECT COUNT(*) AS n FROM record_badge_awards")).n === 20
  && (await A.get("SELECT COUNT(*) AS n FROM state_account_badge_counts")).n === 20);

// A SETTLEMENT THAT STOPPED PART WAY RESUMES FROM ITS FROZEN TABLE AND GRANTS
// ONLY WHAT IS MISSING.
await A.run("UPDATE record_badge_periods SET settled_at = NULL WHERE id = ?", weekPeriod.id);
await A.run("DELETE FROM record_badge_awards WHERE account = 'w01' AND period_id = ?", weekPeriod.id);
await A.run("DELETE FROM state_account_badge_counts WHERE account = 'w01' AND badge_id = 'weekly_champion'");
const resumed = await settlePeriod(env, "week", NOW + 2 * H);
check("an interrupted settlement resumes from the frozen table and grants the missing one",
  resumed.awards === 1
  && (await A.get("SELECT COUNT(*) AS n FROM record_badge_awards WHERE period_id = ?", weekPeriod.id)).n === 20
  && (await A.get("SELECT badge_id FROM record_badge_awards WHERE account = 'w01' AND period_id = ?", weekPeriod.id)).badge_id === "weekly_champion",
  JSON.stringify(resumed));
check("…and the credit that landed inside the closed week never moved its table",
  JSON.stringify(JSON.parse((await A.get("SELECT rankings::text AS r FROM record_badge_periods WHERE kind = 'week'")).r)) === JSON.stringify(stored));

const month = await settlePeriod(env, "month", NOW);
const monthStored = JSON.parse((await A.get("SELECT rankings::text AS r FROM record_badge_periods WHERE kind = 'month'")).r);
check("the closed month is archived from its own window",
  month.settled === true && month.rows === 3 && month.awards === 3
  && monthStored.map((r) => `${r.account}:${r.rank}`).join() === "m1:1,m2:2,m3:3" && !monthStored.some((r) => r.account === "april"),
  JSON.stringify(monthStored));
check("…and its grants are the monthly badges",
  (await A.all("SELECT account, badge_id FROM record_badge_awards WHERE badge_id LIKE 'monthly_%' ORDER BY account"))
    .map((r) => `${r.account}:${r.badge_id}`).join() === "m1:monthly_champion,m2:monthly_top3,m3:monthly_top3");

await setThrough("2026-06-09T23:00:00.000Z");
check("a day is not settled before the ledger's ingest passes its end",
  (await settleDays(env, Date.parse("2026-06-10T02:00:00.000Z"))) === 0
  && (await A.get("SELECT COUNT(*) AS n FROM record_contribution_days")).n === 0);
await setThrough("2026-06-15T01:00:00.000Z");
// Interrupted import. A single row does not certify a completed day.
await A.run("INSERT INTO record_contribution_days VALUES ('w01', '2026-06-09', 2100, '2026-06-10T01:00:00.000Z')");
check("a partially recorded day still settles every other account exactly once",
  (await settleDays(env, Date.parse("2026-06-10T02:00:00.000Z"))) === 22
  && (await A.get("SELECT points FROM record_contribution_days WHERE account = 'w01' AND day = '2026-06-09'")).points === 2_100
  && (await A.get("SELECT points FROM record_contribution_days WHERE account = 'frac' AND day = '2026-06-09'")).points === 0
  && (await A.get("SELECT COUNT(*) AS n FROM record_contribution_days")).n === 23);
check("…and a second pass writes it no more",
  (await settleDays(env, Date.parse("2026-06-10T02:00:00.000Z"))) === 0
  && (await A.get("SELECT COUNT(*) AS n FROM record_contribution_days")).n === 23);
check("a fraction counts as one day on a single badge", (await accountBadges(env, "frac")).contribution.days === 1);

await newWork("vw01", "2026-06-20T00", 1);
const afterGap = Date.parse("2026-06-21T02:00:00.000Z");
await setThrough("2026-06-21T01:00:00.000Z");
await settleDays(env, Date.parse("2026-06-13T02:00:00.000Z"));
check("a full pass of empty days advances to the next credited day without granting empty days",
  await settleDays(env, afterGap) === 0 && await settleDays(env, afterGap) === 1
  && (await A.get("SELECT COUNT(*) AS n FROM record_contribution_days WHERE day > '2026-06-12'")).n === 1
  && (await A.get("SELECT points FROM record_contribution_days WHERE day = '2026-06-20'")).points === 1);

const setDays = async (id, n) => {
  await A.run("DELETE FROM record_contribution_days WHERE account = ?", id);
  const rows = Array.from({ length: n }, (_, i) => ({
    d: new Date(Date.parse("2026-01-01T00:00:00.000Z") + i * 86_400_000).toISOString().slice(0, 10), p: 1,
  }));
  await A.run(`INSERT INTO record_contribution_days (account, day, points, settled_at)
    SELECT ?, x.d, x.p, '2026-06-15T00:00:00.000Z' FROM jsonb_to_recordset((?::text)::jsonb) AS x(d text, p bigint)`,
  id, JSON.stringify(rows));
};
await newAccount("long");
const mine = (cookie = "", method = "GET", settings = { ...env, AUTH_SECRET: "test", BADGES_ARCHIVE: "1" }) =>
  contributionRoute(new Request("https://wfsim.app/api/account/badges?account=w01", { method, headers: { cookie } }),
    settings, "/api/account/badges");
check("badge history requires a session and only answers GET",
  (await mine())?.status === 401 && (await mine("", "POST"))?.status === 405);
const login = async (id) => {
  await A.run("INSERT INTO state_login_sessions (token_hash, account, expires_at) VALUES (?, ?, '2999-01-01')",
    await sha256("token-" + id), id);
  return "wfsim_session=token-" + id;
};
const owner = await login("long"), winner = await login("w01");
check("the archive switch also gates private reads", (await mine(owner, "GET", { ...env, AUTH_SECRET: "test" })).status === 503);
const empty = await (await mine(owner)).json();
check("query parameters cannot select another account's history",
  empty.contribution.days === 0 && empty.contribution.first_day === null && empty.awards.length === 0);
const first = await mine(winner);
const personal = await first.json();
check("only the owner receives their frozen award, without internal ids or other accounts",
  first.headers.get("cache-control") === "no-store" && personal.awards.length === 1
  && personal.awards[0].badge_id === "weekly_champion" && personal.awards[0].rank === 1
  && personal.awards[0].points === 2100 && personal.awards[0].starts_at === WEEK_FROM
  && personal.awards[0].ends_at === WEEK_UNTIL && !JSON.stringify(personal).includes("w01"));
const dates = Array.from({ length: 1095 }, (_, i) =>
  new Date(Date.UTC(2020, 1, 27 + 2 * i)).toISOString().slice(0, 10));
for (const [n, stage, stars, next] of [
  [6, 0, 0, 7], [7, 1, 0, 30], [30, 2, 0, 90], [90, 3, 0, 180], [180, 4, 0, 365],
  [364, 4, 0, 365], [365, 5, 0, 730], [729, 5, 0, 730], [730, 5, 1, 1095], [1095, 5, 2, 1460],
]) {
  const badge = contributionState(dates.slice(0, n));
  check(`stage and star dates follow the ${n} credited days across gaps`,
    badge.stage === stage && badge.stars === stars && badge.next === next && badge.to_next === next - n
    && badge.reached.length === stage + stars && badge.reached.every((r) => r.day === dates[r.days - 1]));
}
await setDays("long", 730);
const advanced = await (await mine(owner)).json();
check("the first star has the date of the 730th credited day",
  advanced.contribution.stars === 1 && advanced.contribution.reached.at(-1).day === "2027-12-31");
await A.run("DELETE FROM record_contribution_days WHERE account = 'long' AND day = '2026-01-02'");
const corrected = await (await mine(owner)).json();
check("the next read follows corrected days without another grant or cron pass",
  corrected.contribution.days === 729 && corrected.contribution.stars === 0
  && corrected.contribution.reached[0].day === "2026-01-08" && corrected.awards.length === 0);

// A gap behind the cursor needs an explicit repair. Two devices get one day.
await newDevice("vsecond", "w01");
await newWork("vsecond", "2026-06-01T10", 1);
const range = { from: "2026-06-01", until: "2026-06-03" };
const cursor = () => A.get("SELECT day FROM state_badge_day_progress WHERE singleton");
const beforeRepair = await cursor();
await setThrough("2026-06-02T00:00:00.000Z");
const preview = await backfillDays(env, range, NOW);
const apply = () => backfillDays(env, { ...range, apply: true }, NOW);
const repair = await apply();
check("a repair previews missing days, waits for the ledger and leaves the cron cursor alone",
  preview.preview && preview.days[0].accounts === 1 && preview.days[1].waiting === "ledger"
  && !repair.preview && repair.days[0].accounts === 1 && repair.days[1].waiting === "ledger"
  && (await apply()).days[0].accounts === 0 && (await cursor()).day === beforeRepair.day
  && (await A.get("SELECT points FROM record_contribution_days WHERE account = 'w01' AND day = '2026-06-01'")).points === 5001);
for (const [from, until] of [["2026-02-29", "2026-03-03"], ["2026-05-01", "2026-06-01"], ["2026-06-14", "2026-06-16"]]) {
  await backfillDays(env, { from, until }, NOW).then(
    () => check("refuse an invalid, oversized or open range", false),
    (e) => check("refuse an invalid, oversized or open range", e.message.includes("UTC day")));
}

// A RUN THAT MISSED A PERIOD SETTLES EVERY CLOSED ONE, NOT ONLY THE LATEST.
await newWork("vw01", "2026-06-16T00", 4_000);
await setThrough("2026-06-22T01:00:00.000Z");
const catchUp = await settleBadges(env, NOW + 7 * 24 * H);
check("a run that missed a week settle both closed weeks",
  (await A.get("SELECT COUNT(*) AS n FROM record_badge_periods WHERE kind = 'week'")).n === 2
  && catchUp.week.settled === true && catchUp.week.starts_at === "2026-06-15T00:00:00.000Z",
  JSON.stringify(catchUp.week));
check("…and the missed week's champion is the account that only worked in it",
  (await A.get("SELECT account FROM record_badge_awards a JOIN record_badge_periods p ON p.id = a.period_id WHERE p.starts_at = '2026-06-15T00:00:00.000Z' AND a.badge_id = 'weekly_champion'")).account === "w01");

// TWO CLOSED WEEKS AT THE LAST BADGE'S BOUNDARY: first the two accounts around
// rank twenty hold the same whole points but one did more work, so the places
// differ and only the twentieth earns the badge; then their work is equal, so
// the place is shared and both earn it. The board's rule (`ranked`) and the
// settlement's (`periodStanding`) must name the same rows in both weeks.
for (let i = 1; i <= 19; i++) {
  const id = `b${String(i).padStart(2, "0")}`;
  await newAccount(id); await newDevice(`v${id}`, id);
  await newWork(`v${id}`, "2026-07-07T00", 2_000 - i * 100);
  await newWork(`v${id}`, "2026-07-14T00", 2_000 - i * 100);
}
for (const [id, work] of [["edge0", 1.5], ["edge1", 1.4]]) {
  await newAccount(id); await newDevice(`v${id}`, id);
  await newWork(`v${id}`, "2026-07-07T00", work);
  await newWork(`v${id}`, "2026-07-14T00", 1.4);
}
const liveRows = (edge) => [
  ...Array.from({ length: 19 }, (_, i) => ({ key: `b${String(i + 1).padStart(2, "0")}`,
    points: 1_900 - i * 100, _week: (1_900 - i * 100) * POINT })),
  { key: "edge0", points: 1, _week: edge[0] }, { key: "edge1", points: 1, _week: edge[1] },
];
const places = (rows) => Object.fromEntries(rows.map((r) => [r.key ?? r.account, r.rank]));
await setThrough("2026-07-14T01:00:00.000Z");
const caseA = await settlePeriod(env, "week", Date.parse("2026-07-14T02:00:00.000Z"));
const caseAStored = JSON.parse((await A.get(
  "SELECT rankings::text AS r FROM record_badge_periods WHERE kind = 'week' ORDER BY starts_at DESC LIMIT 1")).r);
check("equal whole points, more work takes the place ahead: rank twenty one earns nothing",
  caseA.settled === true && caseA.awards === 20
  && places(caseAStored).edge0 === 20 && places(caseAStored).edge1 === 21
  && places(ranked(liveRows([1_500_000_000, 1_400_000_000]), "week")).edge0 === 20
  && places(ranked(liveRows([1_500_000_000, 1_400_000_000]), "week")).edge1 === 21
  && rankBadge("week", 20) === "weekly_top20" && rankBadge("week", 21) === null,
  JSON.stringify({ caseA, stored: caseAStored.filter((r) => r.account.startsWith("edge")) }));
await setThrough("2026-07-21T01:00:00.000Z");
const caseB = await settlePeriod(env, "week", Date.parse("2026-07-21T02:00:00.000Z"));
const caseBStored = JSON.parse((await A.get(
  "SELECT rankings::text AS r FROM record_badge_periods WHERE kind = 'week' ORDER BY starts_at DESC LIMIT 1")).r);
check("...equal exact work shares rank twenty and both earn the last badge",
  caseB.settled === true && caseB.awards === 21
  && places(caseBStored).edge0 === 20 && places(caseBStored).edge1 === 20
  && places(ranked(liveRows([1_400_000_000, 1_400_000_000]), "week")).edge0 === 20
  && places(ranked(liveRows([1_400_000_000, 1_400_000_000]), "week")).edge1 === 20
  && rankBadge("week", 20) === "weekly_top20",
  JSON.stringify({ caseB, stored: caseBStored.filter((r) => r.account.startsWith("edge")) }));

// A FILE FROM BEFORE PLACES WERE PUBLISHED carries whole points and no work, and
// no place: the same rule places it on those points, equal points sharing one.
check("a file from before places were published ranks on its whole points",
  ranked([{ key: "lg1", points: 2 }, { key: "lg2", points: 5 }, { key: "lg3", points: 2 }])
    .map((r) => `${r.key}:${r.rank}`).join() === "lg2:1,lg1:2,lg3:2");

// A frozen period at the tip can be unfinished even after a new week closes.
const tip = caseB.starts_at;
await A.run("UPDATE record_badge_periods SET settled_at = NULL WHERE kind = 'week' AND starts_at = ?", tip);
await setThrough("2026-07-28T00:00:00.000Z");
await settleBadges(env, Date.parse("2026-07-28T01:00:00.000Z"));
check("a later closed week does not strand an unfinished frozen predecessor",
  (await A.get("SELECT settled_at FROM record_badge_periods WHERE kind = 'week' AND starts_at = ?", tip)).settled_at
  && (await A.get("SELECT COUNT(*) AS n FROM record_badge_periods WHERE kind = 'week' AND starts_at > ?", tip)).n === 1);
const pass = await settleBadges(env, NOW + 2 * H);
check("the cron records only contributed days and ranking awards",
  pass && pass.week && pass.week.already === true && pass.month && pass.month.already === true
  && typeof pass.days === "number" && !("contribution" in pass)
  && (await A.get("SELECT COUNT(*) AS n FROM record_badge_awards WHERE period_id IS NULL")).n === 0
  && (await A.get("SELECT COUNT(*) AS n FROM state_account_badge_counts WHERE account = 'long'")).n === 0, JSON.stringify(pass));
check("settlement never writes the compute queue", (await L.get("SELECT COUNT(*) AS n FROM state_compute_work")).n === 0);

// THE BADGE PAGES: a named account chooses up to five profile badges and one
// ranking-row badge from what it earned; the honours board reads settled periods
// under today's anonymity; a profile carries the chosen badges only while named.
const badgeEnv = { ...env, AUTH_SECRET: "test", BADGES_ARCHIVE: "1" };
const name = (id, on = 1) => A.run(`INSERT INTO state_account_public_attribution (account, named, chosen_at, label)
  VALUES (?, ?, '2026-01-01', 'none') ON CONFLICT (account) DO UPDATE SET named = excluded.named`, id, on);
await name("w01"); await name("long");
const view = await accountBadgeView(badgeEnv, "w01");
check("the badge view groups earned badges in catalog order with an empty selection",
  view.badges.length > 0 && view.badges.every((b) => BADGES.some((c) => c.id === b.id))
  && view.badges.map((b) => b.id).join() === BADGES.filter((c) => view.badges.some((b) => b.id === c.id)).map((c) => c.id).join()
  && view.badges.find((b) => b.id === "weekly_champion").count >= 1
  && JSON.stringify(view.shown) === JSON.stringify({ profile: [], row: null }),
  JSON.stringify(view.badges.map((b) => [b.id, b.count])));
const saved = await saveShownBadges(badgeEnv, "w01", { profile: ["weekly_champion"], row: "weekly_champion" });
const chosen = { profile: ["weekly_champion"], row: "weekly_champion" };
check("a choice saves profile order and the ranking-row badge",
  saved.status === 200 && JSON.stringify((await saved.json()).shown) === JSON.stringify(chosen)
  && JSON.stringify(await shownBadges(badgeEnv, "w01")) === JSON.stringify(chosen));
const refused = async (body) => (await saveShownBadges(badgeEnv, "w01", body)).json().then((b) => b.reason);
check("the choice refuses shapes, duplicates and badges the account never earned",
  await refused({ profile: "weekly_champion" }) === "bad_choice"
  && await refused({ profile: ["weekly_champion", "weekly_champion"] }) === "bad_choice"
  && await refused({ profile: Array.from({ length: 6 }, (_, i) => `badge_${i}`) }) === "bad_choice"
  && await refused({ profile: [1] }) === "bad_choice"
  && await refused({ row: 1 }) === "bad_choice"
  && await refused(null) === "bad_choice"
  && await refused([]) === "bad_choice"
  && await refused({ profile: ["contribution"] }) === "not_earned"
  && await refused({ row: "contribution" }) === "not_earned");
await setDays("long", 7);
check("an account can wear its long-term badge",
  (await saveShownBadges(badgeEnv, "long", { profile: ["contribution"], row: "contribution" })).status === 200);
await setDays("long", 6);
const stale = await accountBadgeView(badgeEnv, "long");
check("a selection whose badge is no longer earned is hidden on read",
  stale.badges.length === 0 && stale.shown.profile.length === 0 && stale.shown.row === null,
  JSON.stringify(stale.shown));
const rows = await rowBadgesByAccount(badgeEnv);
check("ranking-row badges are keyed by account and carry only earned badges",
  rows.get("w01")?.id === "weekly_champion" && rows.get("w01")?.count >= 1 && !rows.has("long")
  && rows.get("w01")?.awards?.some((a) => a.kind === "week" && a.rank === 1 && Number.isInteger(a.week) && a.year === 2026),
  JSON.stringify([...rows]));
const honours = (query, settings = badgeEnv, method = "GET") =>
  contributionRoute(new Request("https://wfsim.app/api/badges/honours" + query, { method }), settings, "/api/badges/honours");
const w = weekOf("2026-06-08T00:00:00.000Z");
const boardRes = await honours(`?period=week&year=${w.year}&week=${w.week}`);
const board = await boardRes.json();
check("the honours board projects a settled week with the current name and no internal ids",
  boardRes.status === 200 && board.ok && board.period.kind === "week" && board.period.starts_at === "2026-06-08T00:00:00.000Z"
  && board.rows[0].name === "w01" && board.rows[0].rank === 1 && board.rows[0].points === 2100
  && board.rows[0].badge?.id === "weekly_champion" && board.rows[0].badge?.awards?.length >= 1
  && board.rows.slice(1).every((r) => r.name === null && r.anonymous === true)
  && !JSON.stringify(board).includes("profile_id") && board.rows.every((r) => !("account" in r)),
  JSON.stringify(board));
await name("w01", 0);
const anonymous = await (await honours(`?period=week&year=${w.year}&week=${w.week}`)).json();
check("an account that turned anonymous keeps rank and points but loses its name",
  anonymous.rows[0].name === null && anonymous.rows[0].anonymous === true
  && anonymous.rows[0].rank === 1 && anonymous.rows[0].points === 2100);
await name("w01");
const latest = await honours("?period=week");
const latestBody = await latest.json();
check("the latest settled week answers without a year",
  latest.status === 200 && latestBody.period.kind === "week" && latestBody.period.starts_at > "2026-06-08T00:00:00.000Z",
  JSON.stringify(latestBody.period));
const periods = await contributionRoute(new Request("https://wfsim.app/api/badges/periods?period=month"),
  badgeEnv, "/api/badges/periods").then((r) => r.json());
check("the period list is newest first with its labels",
  periods.ok && periods.periods.length >= 1
  && periods.periods.every((p, i, all) => i === 0 || all[i - 1].starts_at > p.starts_at)
  && periods.periods.every((p) => p.kind === "month" && Number.isInteger(p.year) && Number.isInteger(p.month)),
  JSON.stringify(periods));
const reason = async (query, method = "GET", settings = badgeEnv) => {
  const res = await honours(query, settings, method);
  return `${res.status}:${(await res.json()).reason}`;
};
check("the honours route refuses methods, the closed archive, bad periods and unarchived ones",
  await reason("?period=week", "POST") === "405:method"
  && await reason("?period=week", "GET", { ...env }) === "503:unavailable"
  && await reason("?period=year") === "400:bad_period"
  && await reason("?period=week&year=1969&week=1") === "400:bad_period"
  && await reason("?period=week&year=2026") === "400:bad_period"
  && await reason("?period=week&year=2026&week=54") === "400:bad_period"
  && await reason("?period=month&year=2026&month=13") === "400:bad_period"
  && await reason("?period=month&year=2026&month=12") === "404:not_found");
const people = await contributorAccounts(badgeEnv, ["w01"]);
const pid = people.get("w01").profile_id, profilePath = `/api/contributors/profile/${pid}`;
const profileRes = await contributorProfilesRoute(new Request(`https://wfsim.app${profilePath}?view=summary`),
  badgeEnv, profilePath);
const profile = await profileRes.json();
check("a named profile carries only the chosen profile badges in order",
  profileRes.status === 200
  && JSON.stringify(profile.profile.badges.map((b) => b.id)) === JSON.stringify(["weekly_champion"])
  && profile.profile.badges.every((b) => b.id !== "contribution"), JSON.stringify(profile));
await name("w01", 0);
const anonymousProfile = await contributorProfilesRoute(new Request(`https://wfsim.app${profilePath}?view=summary`),
  badgeEnv, profilePath);
check("an anonymous profile is not public", anonymousProfile.status === 404);
const own = await contributorProfilesRoute(new Request("https://wfsim.app/api/account/contribution-profile?view=summary",
  { headers: { cookie: winner } }), badgeEnv, "/api/account/contribution-profile");
const ownBody = await own.json();
check("the signed-in owner still reads badges hidden from the public",
  own.status === 200 && ownBody.profile.you === true && ownBody.profile.badges.length === 1,
  JSON.stringify(ownBody.profile?.badges));
await name("w01");
const personalView = await (await mine(winner)).json();
check("the private badge read includes earned groups and the saved selection",
  Array.isArray(personalView.badges) && personalView.badges.some((b) => b.id === "weekly_champion")
  && JSON.stringify(personalView.shown) === JSON.stringify(chosen));
const show = (cookie, body, headers = {}) => contributionRoute(new Request("https://wfsim.app/api/account/badges/show", {
  method: "POST", headers: { "content-type": "application/json", origin: "https://wfsim.app", ...(cookie ? { cookie } : {}), ...headers },
  body: JSON.stringify(body),
}), badgeEnv, "/api/account/badges/show");
check("the show route saves only the session owner's choice",
  (await show(winner, { profile: ["weekly_champion"], row: null })).status === 200
  && JSON.stringify(await shownBadges(badgeEnv, "w01")) === JSON.stringify({ profile: ["weekly_champion"], row: null })
  && (await show("", { profile: [] })).status === 401
  && (await show(winner, { profile: "weekly_champion" })).status === 400);
check("the show route refuses another origin",
  (await show(winner, { profile: [] }, { origin: "https://evil.example" })).status === 403);
const closedShow = await contributionRoute(new Request("https://wfsim.app/api/account/badges/show", {
  method: "POST", headers: { "content-type": "application/json", origin: "https://wfsim.app", cookie: winner },
  body: JSON.stringify({ profile: [] }),
}), { ...env, AUTH_SECRET: "test" }, "/api/account/badges/show");
check("the show route refuses the closed archive", closedShow.status === 503);
// THE LIVE RANKING ROW: a named row wears its chosen badge, an anonymous row
// never does, and only the account's day key ties the selection to the row.
await newAccount("today"); await newDevice("vtoday", "today");
await name("today");
const todayHour = new Date().toISOString().slice(0, 13);
await L.run("UPDATE entity_compute_devices SET work = ? WHERE id = 'vtoday'", 50 * POINT);
await newWork("vtoday", todayHour, 50);
await setDays("today", 7);
await saveShownBadges(badgeEnv, "today", { row: "contribution" });
const ranking = () => contributionRoute(new Request("https://wfsim.app/api/contributors?period=week&limit=50"),
  badgeEnv, "/api/contributors").then((r) => r.json());
const withBadge = await ranking();
const todayRow = withBadge.contributors.find((r) => r.key && r.points === 50);
check("a named ranking row carries the badge its account chose",
  todayRow?.name === "today" && todayRow?.badge?.id === "contribution" && todayRow.badge.days === 7,
  JSON.stringify(withBadge.contributors));
await name("today", 0);
const anonymousRow = (await ranking()).contributors.find((r) => r.points === 50);
check("an anonymous ranking row carries no badge and no name",
  anonymousRow && !("badge" in anonymousRow) && !anonymousRow.name, JSON.stringify(anonymousRow));

if (failures) { console.log(`\ncheck_badges: ${failures} failure(s)`); process.exit(1); }
console.log("\ncheck_badges: ok");
