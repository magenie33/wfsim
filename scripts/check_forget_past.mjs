import { seedComputeWork } from "./pg/fixtures.mjs";
// Settled task detail expires after KEPT_MS across engines and producers.
// Live delivery, unpaid witnesses, recent activity and refusals remain protected.
//   node scripts/check_forget_past.mjs
import { facts } from "../worker/factory.js";
import { DIALS, resolvedDials } from "../worker/dials.js";
import { KEPT_MS } from "../worker/tasks.js";
import { BOARD_KINDS } from "../worker/board_kinds.js";
import { testDb } from "./pg/test_db.mjs";

let failures = 0;
const check = (what, ok, detail = "") => {
  console.log(`  ${ok ? "ok " : "FAIL"}  ${what}${ok || !detail ? "" : `   ${detail}`}`);
  if (!ok) failures++;
};

const L = await testDb("library");
const env = { LIBRARY: L, ASSETS: { fetch: async () => new Response(JSON.stringify({ engine: "e1", release: "r1" })) } };
const NOW = Date.parse("2026-11-01T12:00:00.000Z"), iso = (ms) => new Date(ms).toISOString(), DAY = 86_400_000;
const OLD = iso(NOW - 20 * DAY), RECENT = iso(NOW - 3 * DAY), BEFORE = iso(NOW - KEPT_MS);
const f = facts();
const MANIFEST = 'r2:wfsim-pg-backup/task-details-v1/20261101/' + 'a'.repeat(32) + '/manifest.json';
const HASH = 'b'.repeat(64);
const capture = async (db = L, limit = 100) => (await db.get("SELECT factory_archive_candidates(?::text,?::bigint) AS rows", BEFORE, limit)).rows;
const prune = async (rows, db = L) => {
  let deleted = 0;
  for (let offset = 0; offset < rows.length; offset += 100) deleted += (await db.get(
    "SELECT factory_forget_archived(?::text,(?::text)::jsonb,?::text,?::text) AS ids",
    BEFORE, JSON.stringify(rows.slice(offset, offset + 100)), MANIFEST, HASH)).ids.length;
  return deleted;
};

const question = (id, state, { fact_engine = null, at = OLD } = {}) => (async (fixtureDb,args)=>{await seedComputeWork(fixtureDb,{id:args[0],verb:"simulate",request:"{}",state:args[1],due_at:args[2],opened_at:args[3],canon:args[4],fact_engine:args[5],fact_at:args[6],withdrawn_at:args[7]});})(L,[id,state,at,at,state === "fact" ? "c" : null,fact_engine,state === "fact" ? at : null,state === "withdrawn" ? at : null]);
const demand = (question, state, producer = "sweep", at = OLD) => L.run(
  `INSERT INTO relation_task_consumers (producer, ref, question, state, asked_at, due_at, payload, served_at) VALUES (?, ?, ?, ?, ?, ?, '{}', ?)`,
  producer, `ref-${question}-${producer}`, question, state, at, at, state === "served" ? at : null);
const answer = (question, device, at = OLD, engine = "e0") => L.run(
  `INSERT INTO record_candidate_answers (question, engine, device, owner, canon, result, work, at, credited) VALUES (?, ?, ?, ?, 'c', '{}', 100, ?, 1)`,
  question, engine, device, `o-${device}`, at);
const forget = async (limit = 1000) => prune(await capture(L, limit));
const has = async (id) => !!(await L.get("SELECT 1 AS x FROM state_compute_work WHERE id = ?", id));
const count = async (table, id) => Number((await L.get(`SELECT count(*) AS n FROM ${table} WHERE question = ?`, id)).n);

// ---- what goes, what stays ----
await question("stale", "fact", { fact_engine: "e0" }); await demand("stale", "served"); await answer("stale", "d1"); await answer("stale", "d2");
await question("served-engine", "fact", { fact_engine: "e1" }); await demand("served-engine", "served"); await answer("served-engine", "d1", OLD, "e1");
await question("recent", "fact", { fact_engine: "e0", at: RECENT }); await demand("recent", "served", "sweep", RECENT);
await question("waited", "fact", { fact_engine: "e0" }); await demand("waited", "live");
await question("survey", "fact", { fact_engine: "e0" }); await demand("survey", "served", "survey");
await question("withdrawn", "withdrawn"); await demand("withdrawn", "withdrawn");
await question("refused", "withdrawn");
await L.run("INSERT INTO record_refusal_withdrawals (question, engine, owners, at) VALUES ('refused', 'e0', 2, ?)", OLD);
await question("open", "open"); await demand("open", "live");
await question("disputed", "disputed");
check("settled detail has a seven-day window", KEPT_MS === 7 * DAY);
check("unarchived cleanup cannot delete even an expired fact", Number((await L.get(
  "SELECT factory_forget_past(?::text,'e1',?::text,100) AS n", BEFORE, JSON.stringify(BOARD_KINDS))).n) === 0 && await has("stale"));
const snapshot = (await capture()).find(x => x.question.id === "stale");
check("an archive carries full input, canonical result and independent witness records",
  snapshot.question.request === '{}' && snapshot.question.canon === 'c' && snapshot.answers.length === 2
  && snapshot.answers.every(a => a.owner && a.work === 100 && a.credited === 1) && snapshot.demands.length === 1);

await L.run("INSERT INTO entity_weapon_builds (id, at, record) VALUES ('published', '2026-10-01', '{}')");
await L.run("INSERT INTO state_board_measurement_selection (identity, ruler, mode, measured_by, score, metric, cost_seconds, started_at, finished_at) VALUES ('published', 'r', 'm', 'verified:e1', 42, 'dps', 1, ?, ?)", OLD, OLD);
const gone = await forget();
check("old facts of either engine and producer, and withdrawn questions expire", gone === 4, `forgot ${gone}`);
check("…the fact with its answers and its served demand",
  !(await has("stale")) && (await count("record_candidate_answers", "stale")) === 0 && (await count("relation_task_consumers", "stale")) === 0);
check("…the withdrawn question with its withdrawn demand", !(await has("withdrawn")) && (await count("relation_task_consumers", "withdrawn")) === 0);
check("current-engine facts and completed non-board demands expire", !(await has("served-engine")) && !(await has("survey")));
for (const [id, why] of [["recent", "a fact inside the window"], ["waited", "a question a live demand waits on"],
  ["refused", "a question its engine refused, which must stay withdrawn"],
  ["open", "an open question"], ["disputed", "a disputed question"]]) {
  check(`stays: ${why}`, await has(id));
}
check("current-engine answer detail expires too", (await count("record_candidate_answers", "served-engine")) === 0);
check("a second call finds nothing more", (await forget()) === 0);

// ---- delivery, credit and recent activity survive the cleanup ----
await question("unpaid", "fact", { fact_engine: "e1" }); await demand("unpaid", "served"); await answer("unpaid", "owed", OLD, "e1");
await L.run("UPDATE record_candidate_answers SET credited = 0 WHERE question = 'unpaid'");
await question("redeliver", "fact", { fact_engine: "e1" }); await demand("redeliver", "live", "chat");
await question("touched", "fact", { fact_engine: "e1" }); await demand("touched", "served", "survey", RECENT);
await question("late-detail", "fact", { fact_engine: "e1" }); await answer("late-detail", "late", RECENT, "e1");
await question("cancelled-now", "open");
await L.run("UPDATE state_compute_work SET state = 'withdrawn' WHERE id = 'cancelled-now'");
await question("leased", "fact", { fact_engine: "e1" });
await L.run("UPDATE state_compute_work SET lease = 'held', lease_until = ? WHERE id = 'leased'", RECENT);
await question("expired-lease", "fact", { fact_engine: "e1" });
await L.run("UPDATE state_compute_work SET lease_prev = 'expired', lease_prev_until = ? WHERE id = 'expired-lease'", OLD);
await question("queued", "fact", { fact_engine: "e1" });
await L.run("INSERT INTO state_pending_verifications (question, engine, peer, joined, queued_at) VALUES ('queued', 'e1', '', 0, ?)", OLD);
await question("spot", "spot", { fact_engine: "e1" });
await question("nondeterministic", "nondeterministic", { fact_engine: "e1" });
await L.run("INSERT INTO entity_compute_devices (id, seen, work) VALUES ('owed', ?, 12345)", OLD);
await L.run("INSERT INTO record_hourly_compute_totals (verifier, hour, work) VALUES ('owed', '2026-10-01T00', 12345)");
await forget();
for (const id of ["unpaid", "redeliver", "touched", "late-detail", "queued", "spot", "nondeterministic", "leased", "cancelled-now"]) check(`protected: ${id}`, await has(id));
check("expired historical leases do not retain completed detail forever", !(await has("expired-lease")));
check("credit aggregates are preserved", (await L.get("SELECT work FROM entity_compute_devices WHERE id = 'owed'")).work === 12345
  && (await L.get("SELECT work FROM record_hourly_compute_totals WHERE verifier = 'owed'")).work === 12345);
await L.run("UPDATE record_candidate_answers SET credited = 1 WHERE question = 'unpaid'");
check("paid task becomes eligible next pass", (await forget()) === 1 && !(await has("unpaid")));

check("published scores and builds survive task expiry", (await L.get("SELECT score FROM state_board_measurement_selection WHERE identity = 'published'")).score === 42
  && !!(await L.get("SELECT id FROM entity_weapon_builds WHERE id = 'published'")));
await question("covered", "fact", { fact_engine: "e1" }); await answer("covered", "paid", OLD, "e1"); await answer("covered", "duplicate", OLD, "e1");
await L.run("UPDATE record_candidate_answers SET credited = 0, owner = 'o-paid' WHERE question = 'covered' AND device = 'duplicate'");
await question("losing", "fact", { fact_engine: "e1" }); await answer("losing", "lost", OLD, "e1");
await L.run("UPDATE record_candidate_answers SET credited = 0, canon = 'different' WHERE question = 'losing'");
await forget();
check("covered and losing answers do not retain tasks forever", !(await has("covered")) && !(await has("losing")));

await question("review-proof", "fact", { fact_engine: "e1" });
await L.run(`INSERT INTO entity_measurement_reviews (ref, id, round_at, identity, ruler, mode, engine, question, record, state,
  baseline_score, baseline_metric, baseline_cost_seconds, baseline_by, baseline_started_at, baseline_finished_at, created_at)
  VALUES ('published|r|m', 'review', ?, 'published', 'r', 'm', 'e1', 'review-proof', '{}', 'succeeded', 40, 'dps', 1, 'old', ?, ?, ?)`, OLD, OLD, OLD, OLD);
await L.run("UPDATE state_board_measurement_selection SET review_id = 'review' WHERE identity = 'published'");
await forget();
check("the current score keeps its calibration proof against older writes", await has("review-proof"));
await L.run("UPDATE state_board_measurement_selection SET review_id = NULL WHERE identity = 'published'");
await forget();
check("superseded calibration proof can expire", !(await has("review-proof")));

// ---- the batch, and what it cannot take ----
for (let i = 0; i < 5; i++) { await question(`b${i}`, "fact", { fact_engine: "e0" }); await demand(`b${i}`, "served"); }
for (let i = 0; i < 3; i++) { await question(`k${i}`, "fact", { fact_engine: "e0" }); await demand(`k${i}`, "live", "chat"); }
check("a call takes at most its batch", (await forget(2)) === 2);
check("…and the questions it may not take never fill a batch: the rest go in later calls",
  (await forget(2)) === 2 && (await forget(2)) === 1 && (await forget(2)) === 0);

// ---- asked again ----
const ask = { producer: "sweep", ref: "again", verb: "simulate", request: { record: { weapon: "w" }, ruler: "r", mode: "m" }, due_in_ms: 3_600_000, payload: {} };
const [qa] = await f.demandAll(env, [ask], "e0", NOW - 20 * DAY);
const expiredTask=await L.get("SELECT task_id FROM state_compute_work WHERE id=?",qa);
await L.run("SELECT compute_accept_result(?1::text,?2::bigint,'open','fact','c','e0',?3::text,0,'[]')",qa,expiredTask.task_id,OLD);
await L.run("UPDATE relation_task_consumers SET state = 'served', served_at = ? WHERE ref = 'again'", OLD);
await forget();
await f.demandAll(env, [ask], "e1", NOW);
check("a row forgotten is asked again as a new open question with a live demand",
  (await L.get("SELECT state FROM state_compute_work WHERE id = ?", qa))?.state === "open"
  && (await L.get("SELECT state FROM relation_task_consumers WHERE ref = 'again'"))?.state === "live");

const oldPacket = { lease: "expired-old-lease", engine: "e0", late: true,
  answers: [{ question: qa, result: { score: 1, metric: "dps" }, work: 100 }] };
const packet = await f.answerPack(env, { device: "owed", owner: "owed" }, oldPacket, NOW);
check("a delayed old packet cannot earn credit after expiry and re-ask", packet.taken.length === 0
  && (await count("record_candidate_answers", qa)) === 0 && (await L.get("SELECT work FROM entity_compute_devices WHERE id = 'owed'")).work === 12345);

// ---- a refusal reaches back the window ----
await question("liar-old", "fact", { fact_engine: "e1" }); await demand("liar-old", "served"); await answer("liar-old", "liar", OLD, "e1");
await question("liar-new", "fact", { fact_engine: "e1", at: RECENT }); await demand("liar-new", "served", "sweep", RECENT); await answer("liar-new", "liar", RECENT, "e1");
await L.run("INSERT INTO entity_compute_devices(id, seen, work, signatures) VALUES ('liar', ?, 200, 2)", OLD);
await L.run("INSERT INTO record_hourly_compute_totals(verifier,hour,work,signatures) VALUES ('liar',?,100,1),('liar',?,100,1)", OLD.slice(0,13), RECENT.slice(0,13));
const out = await f.refuse(env, "liar", NOW);
check("a refusal reopens the fact it witnessed inside the window", (await L.get("SELECT state FROM state_compute_work WHERE id = 'liar-new'")).state === "open");
check("…and leaves standing one it witnessed before it", (await L.get("SELECT state FROM state_compute_work WHERE id = 'liar-old'")).state === "fact");
const balance = await L.get("SELECT work, signatures FROM entity_compute_devices WHERE id='liar'");
const hours = await L.get("SELECT sum(work) total, sum(signatures) n FROM record_hourly_compute_totals WHERE verifier='liar'");
check("both sides of the evidence window retain their device and hourly credit",
  out.taken_back === 0 && out.reopened === 1 && balance.work === 200 && balance.signatures === 2
    && hours.total === 200 && hours.n === 2, JSON.stringify({ out, balance, hours }));

const backlog = await testDb("library");
for (let i=1;i<=5107;i++) await seedComputeWork(backlog,{id:`expired-${i}`,verb:"simulate",request:{},state:"fact",due_at:OLD,opened_at:OLD,canon:"c",fact_engine:"e0",fact_at:OLD});
const capped = async () => prune(await capture(backlog, 20000), backlog);
const batches = [await capped(), await capped(), await capped()];
check("capture bounds large requests while verified deletion stays in small transactions",
  JSON.stringify(batches) === '[5000,107,0]', JSON.stringify(batches));
await backlog.close();

await question("eight-days", "fact", { fact_engine: "e1", at: iso(NOW - 8 * DAY) });
await question("seven-days", "fact", { fact_engine: "e1", at: BEFORE });
await forget();
check("eight-day detail expires while the exact seven-day boundary stays", !(await has("eight-days")) && await has("seven-days"));
for (const change of ['task', 'answer', 'demand']) {
  const id = `changed-${change}`;
  await question(id, "fact", { fact_engine: "e1" });
  const captured = (await capture()).filter(x => x.question.id === id);
  if (change === 'task') await L.run("SELECT compute_open_task(?1::text,'correction','e1',?2::text,true)",id,RECENT);
  if (change === 'answer') await answer(id, 'new-witness', OLD);
  if (change === 'demand') await demand(id, 'live', 'chat', RECENT);
  check(`a ${change} changed after capture cannot be pruned`, await prune(captured) === 0 && await has(id));
}
let refused = false;
try { await L.get("SELECT factory_forget_archived(?::text,(?::text)::jsonb,NULL,NULL)", BEFORE, JSON.stringify(await capture())); }
catch { refused = true; }
check("missing private manifest receipt is rejected", refused);

const plans = await testDb('library');
await plans.run(`INSERT INTO record_candidate_answers(question,engine,device,owner,canon,result,work,at,credited,credit_work)
  SELECT 'plan-'||i,'e','d'||i,'o'||i,'c','{}',1,?1::text,0,1 FROM generate_series(1,20000)i`, OLD);
await plans.run('UPDATE record_candidate_answers SET credited=1,credit_work=NULL');
await plans.exec('ANALYZE record_candidate_answers; SET enable_seqscan=off; SET enable_bitmapscan=off;');
const body = (await plans.get(`SELECT prosrc FROM pg_proc WHERE oid='factory_past_safe(text,text)'::regprocedure`)).prosrc;
const guardSql = body.replace(/^\s*BEGIN\s+RETURN\b/, 'SELECT').replace(/;\s*END\s*$/, '')
  .replaceAll('$1', '?1::text').replaceAll('$2', '?2::text');
const answerReads = value => Array.isArray(value) ? value.flatMap(answerReads)
  : value && typeof value === 'object' ? [...(value['Relation Name'] === 'record_candidate_answers' ? [value] : []), ...Object.values(value).flatMap(answerReads)] : [];
const boundedAnswers = plan => {
  const reads = answerReads(plan);
  return reads.length > 0 && reads.every(node => /question/.test(node['Index Cond'] || node['Recheck Cond'] || ''));
};
for (const mode of ['force_generic_plan','force_custom_plan']) {
  await plans.exec(`SET plan_cache_mode=${mode}`);
  const plan = await plans.all('EXPLAIN (FORMAT JSON,COSTS OFF) '+guardSql, 'plan-1', BEFORE);
  check(`${mode}: retention credit checks read only the candidate question`,
    boundedAnswers(plan), JSON.stringify(plan));
  const broken = await plans.all('EXPLAIN (FORMAT JSON,COSTS OFF) '+guardSql.replaceAll(' OFFSET 0',''), 'plan-1', BEFORE);
  check(`${mode}: the fixture exposes an unfenced global answer-index scan`, !boundedAnswers(broken), JSON.stringify(broken));
}
await plans.exec('RESET enable_seqscan; RESET enable_bitmapscan; RESET plan_cache_mode;');
await plans.close();

check("direct pruning is opt-in and gives the archive at least one extra day",
  DIALS.settled_prune_on.default === 0 && DIALS.settled_keep_ms.min >= KEPT_MS + DAY
  && resolvedDials({}, [{ name: "settled_keep_ms", value: 2 * DAY }]).settled_keep_ms >= KEPT_MS + DAY);
const auto = await testDb("library");
const AUTO_OLD = iso(NOW - DIALS.settled_keep_ms.default - DAY), AUTO_RECENT = iso(NOW - KEPT_MS), AUTO_BEFORE = iso(NOW - DIALS.settled_keep_ms.default);
const seedAuto = async (id, state, at, { unpaid = false, live = false } = {}) => {
  await seedComputeWork(auto, {
    id, verb: "simulate", request: { weapon: "braton", id }, state, due_at: at, opened_at: at,
    canon: state === "fact" ? '{"score":42}' : null, fact_engine: state === "fact" ? "e1" : null,
    fact_at: state === "fact" ? at : null, withdrawn_at: state === "withdrawn" ? at : null,
  });
  await auto.run(
    "INSERT INTO relation_task_consumers(producer, ref, question, state, asked_at, due_at, payload, served_at) VALUES ('sweep', ?, ?, ?, ?, ?, '{}', ?)",
    `ref-${id}`, id, live ? "live" : "served", at, at, live ? null : at);
  if (state === "fact") await auto.run(
    "INSERT INTO record_candidate_answers(question, engine, device, owner, canon, result, work, at, credited, credit_work) VALUES (?, 'e1', 'd1', 'o1', '{\"score\":42}', '{}', 100, ?, ?, ?)",
    id, at, unpaid ? 0 : 1, unpaid ? 100 : null);
};
await auto.run("INSERT INTO entity_weapon_builds(id, at, record) VALUES ('b1', '2026-10-01', '{}')");
await auto.run("INSERT INTO state_board_measurement_selection(identity, ruler, mode, measured_by, score, metric, cost_seconds, started_at, finished_at) VALUES ('b1', 'r1', 'base', 'verified:e1', 42, 'kpm', 0, ?, ?)", AUTO_OLD, AUTO_OLD);
await auto.run("INSERT INTO entity_compute_devices(id, seen, work) VALUES ('d1', ?, 500)", AUTO_OLD);
await auto.run("INSERT INTO record_hourly_compute_totals(verifier, hour, work) VALUES ('o1', '2026-10-28T00', 500)");
await seedAuto("auto-old-fact", "fact", AUTO_OLD);
await seedAuto("auto-old-withdrawn", "withdrawn", AUTO_OLD);
await seedAuto("auto-recent-fact", "fact", AUTO_RECENT);
await seedAuto("auto-unpaid", "fact", AUTO_OLD, { unpaid: true });
await seedAuto("auto-live", "fact", AUTO_OLD, { live: true });
await seedAuto("auto-open", "open", AUTO_OLD, { live: true });
await seedAuto("auto-reported", "fact", AUTO_OLD);
const repRow = await auto.get("SELECT result_id FROM state_compute_scheduling WHERE id = 'auto-reported'");
await auto.run("INSERT INTO entity_calculation_reports(result_id, question, engine, at) SELECT id, computation, engine, accepted_at FROM entity_compute_results WHERE id = ?",
  repRow.result_id);
await auto.run("INSERT INTO entity_build_workflow_scopes(id, definition) VALUES ('sc1', '{}')");
for (const [wf, st, doneAt, nst, def] of [
  ["wf-old", "succeeded", AUTO_OLD, "succeeded", '{"kind":"measure"}'],
  ["wf-opt", "succeeded", AUTO_OLD, "succeeded", '{"kind":"optimize"}'],
  ["wf-recent", "succeeded", AUTO_RECENT, "succeeded", '{"kind":"measure"}'],
  ["wf-active", "active", null, "queued", '{"kind":"measure"}'],
]) {
  await auto.run("INSERT INTO entity_build_workflows(id, build_id, scope_key, kind, scope_id, source, created_at) VALUES (?, 'b1', ?, 'intake', 'sc1', '{}', ?)", wf, `sk-${wf}`, AUTO_OLD);
  await auto.run("INSERT INTO state_build_workflows(id, build_id, scope_key, state, zone, due_at, completed_at) VALUES (?, 'b1', ?, ?, 3, ?, ?)", wf, `sk-${wf}`, st, AUTO_OLD, doneAt);
  await auto.run("INSERT INTO entity_build_workflow_expansions(id, workflow, parent_node, plan, created_at) VALUES (?, ?, NULL, '{}', ?)", `${wf}:root`, wf, AUTO_OLD);
  await auto.run("INSERT INTO state_build_workflow_nodes(workflow, id, expansion, definition, state, computation, retry_at) VALUES (?, '0', ?, (?::text)::jsonb, ?, ?, ?)",
    wf, `${wf}:root`, def, nst, wf === "wf-old" ? "auto-old-fact" : "auto-recent-fact", AUTO_OLD);
}
const autoPruned = Number((await auto.get("SELECT factory_prune_settled(?::text, 100) AS n", AUTO_BEFORE)).n);
check("factory_prune_settled removes expired settled workflows and tasks with their specs, tasks and results",
  autoPruned === 3
  && !(await auto.get("SELECT 1 FROM entity_build_workflows WHERE id = 'wf-old'"))
  && !(await auto.get("SELECT 1 FROM state_compute_scheduling WHERE id = 'auto-old-fact'"))
  && !(await auto.get("SELECT 1 FROM entity_compute_specs WHERE id = 'auto-old-fact'"))
  && !(await auto.get("SELECT 1 FROM entity_compute_tasks WHERE computation = 'auto-old-fact'"))
  && !(await auto.get("SELECT 1 FROM entity_compute_results WHERE computation = 'auto-old-fact'"))
  && !(await auto.get("SELECT 1 FROM entity_compute_specs WHERE id = 'auto-old-withdrawn'")),
  `pruned=${autoPruned}`);
check("factory_prune_settled retains recent, optimize, unpaid, live, open, reported, score and credit records",
  !!(await auto.get("SELECT 1 FROM entity_build_workflows WHERE id = 'wf-recent'"))
  && !!(await auto.get("SELECT 1 FROM entity_build_workflows WHERE id = 'wf-opt'"))
  && !!(await auto.get("SELECT 1 FROM entity_build_workflows WHERE id = 'wf-active'"))
  && !!(await auto.get("SELECT 1 FROM entity_compute_specs WHERE id = 'auto-recent-fact'"))
  && !!(await auto.get("SELECT 1 FROM entity_compute_specs WHERE id = 'auto-unpaid'"))
  && !!(await auto.get("SELECT 1 FROM entity_compute_specs WHERE id = 'auto-live'"))
  && !!(await auto.get("SELECT 1 FROM entity_compute_specs WHERE id = 'auto-open'"))
  && !!(await auto.get("SELECT 1 FROM entity_compute_specs WHERE id = 'auto-reported'"))
  && (await auto.get("SELECT score FROM state_board_measurement_selection WHERE identity = 'b1'")).score === 42
  && (await auto.get("SELECT work FROM record_hourly_compute_totals WHERE verifier = 'o1'")).work === 500);

// ---- bounded-scan cursor step skips permanently-protected head rows ----
for (let i = 0; i < 6; i++) {
  await seedAuto(`auto-sel-${i}`, "fact", `2026-09-01T00:00:0${i}Z`, { live: true });
}
await seedAuto("auto-after-sel", "fact", "2026-09-01T00:01:00Z");
let cursor = { fact_at: "", fact_id: "", withdrawn_at: "", withdrawn_id: "" };
let stepPruned = 0, steps = 0;
for (; steps < 10; steps++) {
  const raw = (await auto.get("SELECT factory_prune_settled_step(?::text, 1, ?::text, ?::text, ?::text, ?::text) AS step",
    AUTO_BEFORE, cursor.fact_at, cursor.fact_id, cursor.withdrawn_at, cursor.withdrawn_id)).step;
  const st = typeof raw === "string" ? JSON.parse(raw) : raw;
  stepPruned += Number(st.n);
  cursor = st;
  if (st.done) break;
}
check("factory_prune_settled_step advances past protected head rows in bounded scans and deletes eligible rows behind them",
  stepPruned === 1 && steps >= 1
  && !(await auto.get("SELECT 1 FROM state_compute_scheduling WHERE id = 'auto-after-sel'"))
  && !!(await auto.get("SELECT 1 FROM state_compute_scheduling WHERE id = 'auto-sel-0'")),
  `pruned=${stepPruned} steps=${steps}`);
await auto.close();

console.log(failures ? `\n${failures} failed` : "\nthe library keeps a window, and only what the window and the board still need");
process.exit(failures ? 1 : 0);
