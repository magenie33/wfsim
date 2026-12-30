import { seedComputeWork, replaceComputeResult } from "./pg/fixtures.mjs";
// SPDX-License-Identifier: AGPL-3.0-or-later
// COMPUTERS ON BUT IDLE (worker/idle_devices.js), found and said by the watchdog.
// Plain node on PGlite: ids that asked in the last half hour are sorted into an
// old engine, an asking loop and not computing; one that holds a row, answered,
// only just opened or went away is none of them; the watchdog writes each kind
// down in Chinese, once a round, listing all of its devices.
import { testDb } from "./pg/test_db.mjs";
import { readFileSync } from "node:fs";
import { idleFindings, loopAsksPerHour } from "../worker/idle_devices.js";
import { watchdog } from "../worker/factory.js";
import { watchdogText } from "../worker/watchdog_say.js";
import { DIALS } from "../worker/dials.js";
import { iso } from "../worker/instant.js";
import { factory } from "../worker/tasks.js";

let failures = 0;
const check = (name, ok, detail) => {
  console.log(`${ok ? "  ok  " : "FAIL  "}${name}${ok || detail === undefined ? "" : `  — ${detail}`}`);
  if (!ok) failures++;
};

const db = await testDb("library"), sent = [];
const env = { LIBRARY: db,
  ASSETS: { fetch: async () => new Response(JSON.stringify({ engine: "e1", release: "r1", accepted: [] })) },
  CLOUD: { fetch: async (r) => { sent.push((await r.json()).text); return new Response('{"ok":true}'); } } };
const NOW = Date.now(), hour = iso(NOW).slice(0, 13);
const id = (c) => c.repeat(24);
const on = async (c, { engine = "e1", ago = 60_000, asks = 3 } = {}) => {
  await db.run("INSERT INTO entity_compute_devices (id, seen, asked_at, asked_engine, asked_lanes) VALUES (?, ?, ?, ?, 8)", id(c), hour.slice(0, 10), iso(NOW - ago), engine);
  if (asks) await db.run("INSERT INTO record_hourly_work_requests (verifier, hour, asks) VALUES (?, ?, ?)", id(c), hour, asks);
};
await on("a", { engine: "e0/p7", asks: 0 });
await on("b", { asks: loopAsksPerHour({ sync_floor_ms: DIALS.sync_floor_ms.default }) + 1 });
await on("c");
await on("d");
await db.run(`INSERT INTO record_candidate_answers (question, engine, device, owner, canon, result, work, at) VALUES ('q1', 'e1', ?, ?, 'x', '{}', 1, ?)`, id("d"), id("d"), iso(NOW - 60_000));
await on("e", { asks: 1 });
await on("f", { ago: 2 * 3_600_000 });

console.log("who is idle");
const found = await idleFindings(env, "e1", NOW);
const of = (kind) => (found.find((f) => f.kind === kind) || { devices: [] }).devices.map((x) => x.device);
check("an id asking with another engine is on an old engine", JSON.stringify(of("idle:old_engine")) === JSON.stringify([id("a")]), JSON.stringify(found));
check("one asking more than twice what a page makes with nothing is a loop", JSON.stringify(of("idle:asking_loop")) === JSON.stringify([id("b")]));
check("one on the served engine, asking, holding and answering nothing is not computing", JSON.stringify(of("idle:not_computing")) === JSON.stringify([id("c")]));
check("one that answered, only just asked once, or went away is none of them",
  ![id("d"), id("e"), id("f")].some((x) => found.some((f) => f.devices.some((y) => y.device === x))));

console.log("\nwhat the watchdog says");
// THE DAEMON'S PICTURE SAYS THE FLEET IS STARVED: the watchdog finds it there.
const picture = (starved) => ({ get: async () => ({ body: JSON.stringify({ at: iso(NOW), orders: [{ kind: "sweep", total: 84_000, dispatched: 32 }],
  now: { window_seconds: 600, asking: 28, held: 48, answered: 110, starved } }) }) });
env.PUBLIC = picture(true);
await watchdog(env, NOW);
const starvedSaid = (await db.all("SELECT said FROM record_monitor_findings WHERE cause = 'starved'")).map((x) => x.said);
check("a starved fleet in the daemon's picture is written down, with the rows waiting", starvedSaid.length === 1
  && starvedSaid[0].includes("领不到活") && starvedSaid[0].includes("83968"), JSON.stringify(starvedSaid));
env.PUBLIC = picture(false);
check("…and one the picture calls fed is not found", !(await watchdog(env, NOW + 30_000)).some((f) => f.kind === "starved"));
const depletedPicture = { get: async () => ({ body: JSON.stringify({ at: iso(NOW), orders: [{ kind: "00", total: 25, dispatched: 20 }],
  now: { window_seconds: 600, asking: 28, held: 20, answered: 40, starved: false, depleted: true } }) }) };
env.PUBLIC = depletedPicture;
const depletedFound = await watchdog(env, NOW + 45_000);
check("order depletion in the daemon's picture is reported and recorded as an incident",
  depletedFound.some((f) => f.kind === "orders_depleted" && f.waiting === 5)
  && (await db.all("SELECT kind FROM record_factory_incidents WHERE kind = 'alert:orders_depleted'")).length === 1
  && watchdogText(depletedFound.find((f) => f.kind === "orders_depleted"), NOW).includes("算力订单即将耗尽"),
  JSON.stringify(depletedFound));
delete env.PUBLIC;
const saidIdle = async () => (await db.all("SELECT said FROM record_monitor_findings ORDER BY at, cause")).map((x) => x.said).filter((t) => /idle:/.test(t));
let idleSaid = await saidIdle();
check("each kind is written down once, in Chinese, in one round", idleSaid.length === 3 && (await db.all("SELECT DISTINCT at FROM record_monitor_findings")).length === 1 && idleSaid.some((t) => t.includes("停在旧引擎"))
  && idleSaid.some((t) => t.includes("频繁请求")) && idleSaid.some((t) => t.includes("在线但没在算")), JSON.stringify(idleSaid));
check("…and sent to nobody", sent.length === 0, JSON.stringify(sent));
await watchdog(env, NOW + 60_000);
idleSaid = await saidIdle();
check("…and not again within the hour", idleSaid.length === 3, String(idleSaid.length));
await on("g");
await db.run("UPDATE record_monitor_findings SET at = ?", iso(NOW - 3_600_000));
await watchdog(env, NOW + 120_000);
const again = (await saidIdle()).slice(3).filter((t) => t.includes("在线但没在算"));
check("…and the next round lists every idle device of a kind, a new one with the rest", again.length === 1
  && again[0].includes(id("c").slice(0, 8)) && again[0].includes(id("g").slice(0, 8)), JSON.stringify(again));
check("every idle kind has its own words, none the fallback", ["old_engine", "asking_loop", "not_computing"].every((why) =>
  !watchdogText({ kind: `idle:${why}`, devices: [{ device: id("z"), engine: "e1", protocol: 8, lanes: 4, asks: 3, last_answer: null, label: null, why }],
    online: 10, served: "e1", loop_per_hour: 120 }, NOW).includes("没有这一类的说明")));

// A REPAIR THAT THROWS — the repay outran its timeout — keeps no round from being written.
await db.run("DELETE FROM record_monitor_findings");
const real = db.prepare.bind(db);
const timingOut = { ...env, PUBLIC: picture(true), LIBRARY: new Proxy(db, { get: (o, k) => k === "prepare"
  ? (sql) => (/name = 'repay'/.test(sql) ? { bind: () => ({ first: async () => { throw new Error("statement timeout"); } }), first: async () => { throw new Error("statement timeout"); } } : real(sql))
  : typeof o[k] === "function" ? o[k].bind(o) : o[k] }) };
await watchdog(timingOut, NOW + 4 * 3_600_000);
check("a repair that throws keeps no round from being written", (await db.all("SELECT cause FROM record_monitor_findings")).some((r) => r.cause === "starved"));

console.log("\nfailed checks remain unknown while other findings survive");
const failAt = NOW + 5 * 3_600_000;
await db.run("UPDATE entity_compute_devices SET last_at = ?", iso(failAt));
await (async (fixtureDb,args)=>{await seedComputeWork(fixtureDb,{id:"odd",verb:"simulate",request:"{}",state:"nondeterministic",opened_at:args[0],due_at:args[1]});})(db,[iso(failAt),iso(failAt)]);
const injections = new Map();
const fails = (pattern) => {
  const timeout = async () => {
    injections.set(pattern, (injections.get(pattern) || 0) + 1);
    throw Object.assign(new Error("SQL private-value"), { code: "57014" });
  };
  return new Proxy(db, { get: (o, k) => {
    if (k === "batch") return statements => statements.some(s => pattern.test(s.sql)) ? timeout() : o.batch(statements);
    if (k !== "prepare") return typeof o[k] === "function" ? o[k].bind(o) : o[k];
    return (sql) => {
      if (!pattern.test(sql)) return real(sql);
      const statement = { sql, bind: () => statement, first: timeout, all: timeout, run: timeout };
      return statement;
    };
  } });
};
const brokenChecks = [
  ["stalled", /WITH RECURSIVE producers\(producer\) AS|SELECT d\.producer, count\(DISTINCT d\.question\)/],
  ["nondeterministic", /SELECT SUM\(n\) AS n FROM/],
  ["unsettled", /\bofficial AS MATERIALIZED\b/],
  ["overdue", /\boverdue AS MATERIALIZED\b/],
  ["disagreeing", /SELECT a\.owner, count\(\*\) AS answers/],
  ["refused_rows", /SELECT question, engine, owners, at FROM record_refusal_withdrawals/],
  ["redeliver", /SELECT through FROM state_factory_progress WHERE name = 'redeliver'/],
  ["cells_filling", /SELECT ruler, count\(\*\) AS owed/],
  ["idle", /WITH online AS/],
];
for (const [step, sql] of brokenChecks) {
  await db.run("DELETE FROM record_monitor_findings");
  const round = await watchdog({ ...env, PUBLIC: picture(true), LIBRARY: fails(sql) }, failAt);
  const rows = await db.all("SELECT cause, said FROM record_monitor_findings");
  const failure = round.find(f => f.kind === `watchdog_failed:${step}`);
  check(`${step} injects the database timeout`, (injections.get(sql) || 0) > 0);
  check(`${step} failure is explicit and preserves another finding`, failure?.code === "timeout"
    && rows.some(r => r.cause === failure.kind && r.said.includes("状态未知") && r.said.includes("🔴"))
    && rows.some(r => r.cause === "starved"), JSON.stringify(round));
  check(`${step} failure stores no raw exception or SQL`, !!failure && !JSON.stringify(rows).includes("private-value"));
}
await db.run("DELETE FROM record_monitor_findings");
const noRelease = await watchdog({ ...env, PUBLIC: picture(true),
  ASSETS: { fetch: async () => { throw new Error("private-release-failure"); } } }, failAt);
const noReleaseRows = await db.all("SELECT cause, said FROM record_monitor_findings");
check("an unread release is explicit while independent findings survive", noRelease.some(f => f.kind === "watchdog_failed:release")
  && noReleaseRows.some(r => r.cause === "watchdog_failed:release" && r.said.includes("状态未知"))
  && noReleaseRows.some(r => r.cause === "starved"));
check("an unread release stores no raw exception", !JSON.stringify(noReleaseRows).includes("private-release-failure"));
const unbound = await watchdog({ ...env, ASSETS: undefined, PUBLIC: picture(true) }, failAt);
check("an intentionally absent release binding keeps the optional checks unchanged", !unbound.some(f => f.kind === "watchdog_failed:release")
  && unbound.some(f => f.kind === "starved"));
await db.run("DELETE FROM record_monitor_findings");
await watchdog({ ...env, PUBLIC: picture(true) }, failAt);
const early = failAt + 60_000, broken = { ...env, PUBLIC: picture(true), LIBRARY: fails(brokenChecks[0][1]) };
await watchdog(broken, early);
const earlyRows = await db.all("SELECT at, cause FROM record_monitor_findings WHERE at = ?", iso(early));
check("a newly failed check writes a whole round before the hour", earlyRows.some(r => r.cause === "watchdog_failed:stalled")
  && earlyRows.some(r => r.cause === "starved") && earlyRows.some(r => r.cause === "nondeterministic"), JSON.stringify(earlyRows));
const beforeRepeat = (await db.get("SELECT count(*) AS n FROM record_monitor_findings")).n;
await watchdog(broken, early + 60_000);
check("the same failed check retains the hourly cadence", (await db.get("SELECT count(*) AS n FROM record_monitor_findings")).n === beforeRepeat);

console.log("\nstalls respect each producer's complete demand history");
{
  const db = await testDb("library"), env = { LIBRARY: db }, old = iso(NOW - 3_600_000), at = iso(NOW);
  const f = factory({ verbs: {}, producers: {} });
  await db.run("INSERT INTO entity_compute_devices (id, seen, last_at) VALUES ('busy', 'today', ?)", at);
  for (const id of ["quiet","speaking","held"]) await seedComputeWork(db,{id,verb:"simulate",request:{},state:"open",opened_at:old,due_at:old});
  await db.exec(`INSERT INTO relation_task_consumers (producer,ref,question,state,asked_at,due_at) VALUES
    ('quiet','a','quiet','live','${old}','${old}'),('quiet','b','quiet','live','${old}','${old}'),
    ('speaking','current','speaking','live','${old}','${old}'),('speaking','past','gone','withdrawn','${old}','${old}'),
    ('held','held','held','live','${old}','${old}');`);
  await db.run("UPDATE state_compute_work SET leased_at=?,lease_until=? WHERE id='held'", at, iso(NOW + 3_600_000));
  await db.run("INSERT INTO record_candidate_answers (question,engine,device,owner,canon,result,work,at) VALUES ('gone','e1','busy','busy','{}','{}',1,?)", iso(NOW - 60_000));
  const found = await f.audit(env, NOW);
  check("recent answers through a withdrawn demand still suppress its producer's stall", found.length === 1
    && found[0].kind === "stalled:quiet", JSON.stringify(found));
  check("duplicate demands count their question once and a renewed row is held", found[0]?.questions === 1
    && found[0]?.oldest_due === old && found[0]?.witnesses_active === 1, JSON.stringify(found));
}

console.log("\nonly unresolved official work without a recent answer is unsettled");
{
  const db = await testDb("library"), env = { LIBRARY: db }, f = factory({ verbs: {}, producers: {} });
  const cutoff = iso(NOW - 2 * 3_600_000), old = iso(NOW - 3 * 3_600_000), now = iso(NOW);
  for (const [id, state, opened] of [["old", "spot", old], ["old_answer", "disputed", now],
    ["boundary_answer", "spot", old], ["recent", "spot", now], ["cancelled", "spot", old], ["ordinary", "open", old]])
    await seedComputeWork(db, { id, verb: "simulate", request: {}, state, opened_at: opened, due_at: now });
  for (const [id, at] of [["old_answer", old], ["boundary_answer", cutoff], ["boundary_answer", old]])
    await db.run(`INSERT INTO record_candidate_answers (question,engine,device,owner,canon,result,work,at)
      VALUES (?, 'e1', ?, 'witness', '{}', '{}', 1, ?)`, id, at, at);
  await db.run(`INSERT INTO entity_compute_order_cuts (id,cut_at,task_cutoff,keep_zone,keep_position,keep_id,created_at,source)
    VALUES ('unsettled', ?, 1, 3, 0, '', ?, '{}')`, old, old);
  await db.run(`INSERT INTO record_compute_order_cut_activations VALUES ('unsettled', ?, 0, repeat('0',64), 0, repeat('0',64))`, old);
  await db.run(`INSERT INTO record_compute_order_cancellations
    SELECT id,task_id,'unsettled',? FROM state_compute_scheduling WHERE id='cancelled'`, old);
  const found = (await f.audit(env, NOW)).find(finding => finding.kind === "unsettled");
  check("a recent opening still uses its last answer and a boundary answer is recent", found?.questions === 2 && found.checks === 1 && found.disputes === 1 && found.unstable === 0, JSON.stringify(found));
}

console.log("\nlegacy redelivery advances without an unbounded history scan");
{
  const db = await testDb("library"), env = { LIBRARY: db }, delivered = [];
  const start = NOW - 3 * 86_400_000;
  const f = factory({ verbs: { simulate: { cap: 2, canon: (result) => JSON.stringify(result) } },
    producers: { p: { on_fact: async (_, demand) => { delivered.push(demand.ref); } } } });
  const fact = async (ref, at) => {
    await f.demand(env, { producer: "p", ref, verb: "simulate", request: { ref }, due_in_ms: 1000 }, "e1", start);
    const {question}=await db.get("SELECT question FROM relation_task_consumers WHERE ref=?",ref);
    await replaceComputeResult(db,question,{state:"fact",canon:"{}",fact_engine:"e1",fact_at:iso(at)});
  };
  await db.run("INSERT INTO state_factory_progress(name,through) VALUES ('redeliver',?)", iso(start));
  await fact("later", start + 2 * 3_600_000);
  await f.redeliver(env, NOW, 2);
  check("an empty legacy window advances without scanning through later facts", delivered.length === 0
    && (await db.get("SELECT through FROM state_factory_progress WHERE name='redeliver'")).through === iso(start + 3_600_000));
  const tied = start + 3_600_000 + 60_000;
  for (let i = 0; i < 5; i++) await fact(`tie${i}`, tied);
  await f.redeliver(env, NOW, 2);
  await f.redeliver(env, NOW, 2);
  await f.redeliver(env, NOW, 2);
  check("more than a batch of facts at the same timestamp are each delivered", delivered.filter(ref => ref.startsWith("tie")).length === 5
    && new Set(delivered).size === delivered.length, JSON.stringify(delivered));
  await f.redeliver(env, NOW, 2);
  check("the next bounded window reaches its pending fact", delivered.includes("later"), JSON.stringify(delivered));
  await fact("retry", start + 3 * 3_600_000 + 60_000);
  const failed = factory({ verbs: { simulate: { cap: 2, canon: (result) => JSON.stringify(result) } },
    producers: { p: { on_fact: async () => { throw new Error("consumer unavailable"); } } } });
  await failed.redeliver(env, NOW, 2);
  const held = await db.get("SELECT through FROM state_factory_progress WHERE name='redeliver'");
  check("a failed legacy consumer holds the cursor at its fact", held.through === iso(start + 3 * 3_600_000 + 60_000)
    && (await db.get("SELECT state FROM relation_task_consumers WHERE ref='retry'")).state === "live", JSON.stringify(held));
  await f.redeliver(env, NOW + 60_000, 2);
  check("the ready retry path delivers a held legacy fact once", delivered.filter(ref => ref === "retry").length === 1);
}
{
  const db = await testDb("library"), env = { LIBRARY: db }, delivered = [];
  const f = factory({ verbs: { simulate: { cap: 2, canon: (result) => JSON.stringify(result) } },
    producers: { p: { on_fact: async (_, demand) => { delivered.push(demand.ref); } } } });
  await f.demand(env, { producer: "p", ref: "cold", verb: "simulate", request: { cold: true }, due_in_ms: 1000 }, "e1", NOW - 3_600_000);
  const {id}=await db.get("SELECT id FROM state_compute_work");
  await replaceComputeResult(db,id,{state:"fact",canon:"{}",fact_engine:"e1",fact_at:iso(NOW - 30 * 60_000)});
  let through = NOW - 7 * 86_400_000, bounded = true, skipped = false, passes = 0;
  for (; passes < 168 && !delivered.length; passes++) {
    await f.redeliver(env, NOW, 2);
    const next = Date.parse((await db.get("SELECT through FROM state_factory_progress WHERE name='redeliver'")).through);
    bounded &&= next >= through && next <= through + 3_600_000;
    skipped ||= next > NOW - 30 * 60_000 && !delivered.length;
    through = next;
  }
  check("a missing cursor recovers a recent legacy fact through bounded windows", bounded && !skipped
    && delivered.length === 1 && delivered[0] === "cold" && passes > 1, JSON.stringify({ delivered, passes, through: iso(through) }));
}

{
  const db = await testDb("library");
  const indexes = readFileSync(new URL("../worker/pg/order_cut_indexes.sql", import.meta.url), "utf8");
  await db.exec(indexes.replaceAll("INDEX CONCURRENTLY", "INDEX"));
  await db.exec(`CREATE TABLE usage_fixture(producer text,task bigint,position bigint,used float8);
    INSERT INTO usage_fixture VALUES ('prefix',1,1,30),('protected',2,20,20),
      ('cancelled-old',3,21,2),('inactive-old',4,22,1),('recent',3005,40,40),('cancelled-new',3006,41,3),
      ('prefix-tail',7,9,15),('idle',NULL,NULL,10);
    INSERT INTO entity_compute_specs(id,verb,request)
      SELECT producer,'simulate','{}' FROM usage_fixture WHERE task IS NOT NULL;
    INSERT INTO entity_compute_tasks(id,computation,generation,created_at,reason)
      SELECT task,producer,1,'2026-01-01','request' FROM usage_fixture WHERE task IS NOT NULL;
    INSERT INTO state_compute_scheduling(id,verb,task_id,state,due_at,opened_at,zone,zone_position,producer)
      SELECT producer,'simulate',task,'open','2026-01-01','2026-01-01',3,position,producer
      FROM usage_fixture WHERE task IS NOT NULL;
    INSERT INTO entity_compute_specs(id,verb,request)
      SELECT 'prefix-page-'||i,'simulate','{}' FROM generate_series(100,1124) i;
    INSERT INTO entity_compute_tasks(id,computation,generation,created_at,reason)
      SELECT i,'prefix-page-'||i,1,'2026-01-01','request' FROM generate_series(100,1124) i;
    INSERT INTO state_compute_scheduling(id,verb,task_id,state,due_at,opened_at,zone,zone_position,producer)
      SELECT 'prefix-page-'||i,'simulate',i,'open','2026-01-01','2026-01-01',3,2,'prefix' FROM generate_series(100,1124) i;
    SELECT compute_order_cut_stage('{"id":"usage","cut_at":"2026-11-16","task_cutoff":2000,"keep_boundary":[3,10,"x"],"source":{}}');
    SELECT compute_order_cut_protect('usage','["cancelled-old","protected"]');
    SELECT compute_order_cut_capture('usage');
    SELECT compute_order_cut_activate('usage',2,
      encode(sha256(convert_to(E'cancelled-old\\nprotected','utf8')),'hex'));
    INSERT INTO record_compute_order_cancellations(question,task_id,cut_id,at)
      SELECT producer,task,'usage','2026-11-23' FROM usage_fixture WHERE producer LIKE 'cancelled-%';
    INSERT INTO state_producer_compute_usage(producer,used) SELECT producer,used FROM usage_fixture;`);
  const f = factory({ verbs: {}, producers: {} });
  const usage = () => db.all("SELECT producer,used FROM state_producer_compute_usage ORDER BY producer");
  await f.liftIdle({LIBRARY:db});
  const fallback = await usage();
  await db.exec(`UPDATE state_producer_compute_usage u SET used=f.used FROM usage_fixture f WHERE f.producer=u.producer;
    CREATE INDEX compute_scheduling_stock_epoch_zone ON state_compute_scheduling
      ((coalesce(zone,factory_default_zone(producer))::numeric),coalesce(zone_position,task_id),id)
      WHERE state='open' AND task_id>2000;`);
  let paged = false;
  await f.liftIdle({LIBRARY:{...db,prepare(sql) {
    if (sql.startsWith("WITH RECURSIVE")) paged = true;
    return db.prepare(sql);
  }}});
  const indexed = await usage();
  check("the idle floor preserves the active prefix, protected and recent producers while lifting only idle producers",
    paged && JSON.stringify(indexed)===JSON.stringify(fallback)
      && indexed.every(({ producer,used }) => used === ({prefix:30, recent:40, protected:20}[producer] ?? 15)),
    JSON.stringify(indexed));
  await db.close();
}

console.log(failures ? `\n${failures} failed` : "\nan idle computer is found by what the server keeps, and said once");
process.exit(failures ? 1 : 0);
