// PROTOCOL 8 (worker/sync.js, docs/CLIENTS.md §"The cycle, protocol 8"), with no
// network: one sync hands in results, renews what it names, gives back what it
// does not, and is handed a pack under the same order, eligibility and fair
// share as protocol 7 — or told when to come back, and held to it. A result
// sent twice is one answer; a result whose lease ran out still counts while
// nobody took the row; a row the client's engine refused is not handed to it
// again, and is withdrawn once enough owners refused it.
//   node scripts/check_board_sync.mjs
import { explorationKey } from "../worker/explorations.js";
import { PROTOCOL, PACK_PROTOCOL, PROTOCOLS_SERVED, verifyRoute } from "../worker/verify.js";
import { noteFactoryCall } from "../worker/factory_calls.js";
import { syncRoute, forgetWitnesses, HELD_MAX } from "../worker/sync.js";
import { dialsOf, setDial, forgetDials, DIALS, SYNC_CLIENT_DIALS } from "../worker/dials.js";
import { boardTasksRoute } from "../worker/board_tasks.js";
import { facts, packTaskOf } from "../worker/factory.js";
import { testDb } from "./pg/test_db.mjs";
import { clientSource } from "./ci_client_inputs.mjs";
import { runInNewContext } from "node:vm";

Math.random = () => 0.5;
let failures = 0;
const check = (what, ok, detail = "") => {
  console.log(`  ${ok ? "ok " : "FAIL"}  ${what}${ok || !detail ? "" : `   ${detail}`}`);
  if (!ok) failures++;
};

const LIBRARY = await testDb("library"), ACCOUNTS = await testDb("accounts"), L = LIBRARY;
const env = { LIBRARY, ACCOUNTS, FACTORY_TOKEN: "ft",
  ASSETS: { fetch: async () => new Response(JSON.stringify({ engine: "e1", release: "r1" })) } };
await setDial(env,'board_admission',1,'fixture');
const post = async (route, path, body, ip = "") =>
  (await route(new Request(`https://x${path}`, { method: "POST", headers: { authorization: "Bearer ft", ...(ip ? { "cf-connecting-ip": ip } : {}) },
    body: JSON.stringify(body) }), env, path)).json();
const YES = { v: 1, at: "2026-10-08T08:00:00.000Z" };
const WORK = 7_000_000_000, SCORE = 1.25;
const measuredSync = (request, env, path) => noteFactoryCall(request, env, path, onReply => syncRoute(request, env, { onReply }));
const sync = (v, body = {}, ip = "") => post(measuredSync, "/api/board/sync",
  { verifier: v, engine: "e1", protocol: PROTOCOL, consent: YES, lanes: 4, want_ms: 600_000, ...body }, ip);
const result = (lease, question, extra = {}) => ({ lease, question, score: SCORE, metric: "kpm", work: WORK, compute_ms: 1000, ...extra });
const today = new Date().toISOString().slice(0, 10);
const ask = (batch, ...ids) => post(boardTasksRoute, "/api/board/ask", { batch, rows: ids.map((identity) => ({ identity, ruler: "standard_single_target", mode: "base" })) });
const build = (id) => L.run("INSERT INTO entity_weapon_builds (id, at, record) VALUES (?, ?, ?)", id, new Date().toISOString(), JSON.stringify({ weapon: "braton_prime", mods: ["serration", id] }));
const queue = async (batch, ...ids) => {
  await L.run("INSERT INTO entity_compute_batches (id, at, why, total) VALUES (?, ?, 'test', 0) ON CONFLICT DO NOTHING", batch, batch);
  for (const id of ids) await L.run("INSERT INTO state_board_pending_work (batch, build_id, ruler, mode) VALUES (?, ?, 'standard_single_target', 'base') ON CONFLICT DO NOTHING", batch, id);
};
const qOf = async (id) => (await L.get("SELECT q.id FROM state_compute_work q JOIN relation_task_consumers d ON d.question = q.id WHERE d.ref = ?", `${id}|standard_single_target|base`)).id;
const answersOf = (q, v) => L.get("SELECT count(*) AS n FROM record_candidate_answers WHERE question = ? AND device = ?", q, v).then((r) => r.n);
// Two server receipt times anchor a known device. Each answer is one real row of work.
const deliveries = async (db, device, gap, now = Date.now()) => {
  for (const [i, age] of [gap, 0].entries()) {
    await db.run(`INSERT INTO record_candidate_answers(question,engine,device,owner,canon,result,work,at)
      VALUES (?,'e1',?,?,'ok','{}',1,?)`, "sample-" + i, device, device, new Date(now-age).toISOString());
  }
};
const comeBack = (v) => L.run("UPDATE entity_compute_devices SET next_at = NULL WHERE id = ?", v);
const free = () => L.run("UPDATE state_compute_work SET lease = NULL, lease_until = NULL, leased_to = NULL, lease_prev = NULL, leased_to_prev = NULL, lease_prev_until = NULL");
const A = "a".repeat(24), B = "b".repeat(24), C = "c".repeat(24), D = "d".repeat(24), E = "e".repeat(24);
const ips = { [A]: "203.0.113.1", [B]: "198.51.100.2", [C]: "192.0.2.3", [D]: "203.0.113.4", [E]: "198.51.100.5" };
const as = (v, body) => sync(v, body, ips[v]);
for (const v of [A, B, C, D, E]) await L.run("INSERT INTO entity_compute_devices (id, seen) VALUES (?, '2026-10-08')", v);

const batch = `arrivals-${today}`;
const ids = Array.from({ length: 30 }, (_, i) => `b${String(i).padStart(2, "0")}`);
for (const id of ids) await build(id);
await queue(batch, ...ids);
const asked = await ask(batch, ...ids);
check("thirty owed rows are asked for", asked.asked === 30, JSON.stringify(asked));

console.log("the door");
check("protocol 8 is the current one, 7 and 6 served beside it", PROTOCOL === 8 && PACK_PROTOCOL === 7 && [...PROTOCOLS_SERVED].join() === "8,7,6");
check("an id the site does not make is told so", (await sync("a7i8qmmcffo718dya4q5")).error === "unrecognised_client");
check("a malformed result refuses the whole sync", (await sync(A, { results: [{ lease: "x", question: "y" }] })).error === "bad request");
check("another protocol at /sync is told it is stale", (await sync(A, { protocol: PACK_PROTOCOL })).stale === true);
const heldOf = (n) => [{ lease: "e".repeat(32), rows: Array.from({ length: n }, (_, i) => i.toString(16).padStart(32, "0")) }];
check("a many-core client may name two full packs of held rows", (await sync(A, { want_ms: 0, held: heldOf(HELD_MAX) })).ok === true
  && (await sync(A, { want_ms: 0, held: heldOf(HELD_MAX + 1) })).error === "bad request" && HELD_MAX >= 2 * DIALS.pack8_max.default);
const fullPack = heldOf(500)[0];
const fullResults = fullPack.rows.map(q => result(fullPack.lease, q));
check("one full pack fits a single result upload", (await as(A, { want_ms: 0, results: fullResults })).dropped?.length === 500
  && (await as(A, { want_ms: 0, results: [...fullResults, fullResults[0]] })).error === "bad request");
await comeBack(A);
check("no yes, no work", !(await as(A, { consent: null })).pack);
await comeBack(A);

console.log("\na pack, and the time to come back");
// A PACE IS KNOWN, so the pack is sized by time: many rows, enough to test with.
const first = await as(A, { pace_ms: 30_000 });
check("a sync is handed a pack of board rows, and when to come back", first.pack && first.pack.tasks.length >= 6 && first.pack.tasks[0].record.weapon === "braton_prime"
  && first.next_ms > 0 && first.next_ms <= DIALS.sync_floor_ms.default && first.protocol === 8, JSON.stringify(first).slice(0, 400));
check("…with every dial a protocol 8 client reads", SYNC_CLIENT_DIALS.every((k) => first.dials && first.dials[k] === DIALS[k].default), JSON.stringify(first.dials));
check("…and the protocols served, as release.json says them", JSON.stringify(first.protocols_served) === "[8,7,6]");
const queuedClient = "f".repeat(24);
const queuedOptions = { pace_ms: 60_000, want_ms: 240_000, capabilities: ["queued-pack-v1"] };
const current = await sync(queuedClient, queuedOptions);
const namedPack = (p) => ({ lease: p.lease, rows: p.tasks.map((t) => t.question) });
const spare = await sync(queuedClient, { ...queuedOptions, held: [namedPack(current.pack)] });
check("a queued-pack client gets a spare immediately after a paced grant",
  current.next_ms === 0 && spare.pack?.lease !== current.pack.lease && spare.pack?.tasks.length > 0);
await setDial(env, 'packs_held', 4, 'fixture');
const full = await sync(queuedClient, { ...queuedOptions, held: [namedPack(current.pack), namedPack(spare.pack)] });
check("the database limits queued-pack clients to two packs", !full.pack && full.held.every((row) => row.held));
const retrySpare = await sync(queuedClient, { ...queuedOptions, held: [namedPack(current.pack)] });
const leasesAfterRetry = await L.get("SELECT count(DISTINCT lease) AS n FROM state_compute_work WHERE leased_to = ?", queuedClient);
check("retrying after a lost spare reply preserves the current pack and only one spare",
  retrySpare.pack?.tasks.length > 0 && retrySpare.held.every((row) => row.held) && leasesAfterRetry.n === 2);
await setDial(env, "packs_held", 2, "fixture");

const trial = { ...queuedOptions, capabilities: [...queuedOptions.capabilities, "two-spares-v1"] };
const trialHeld = [namedPack(current.pack), namedPack(retrySpare.pack)];
const { definition: headDefinition } = await L.get(
  "SELECT pg_get_functiondef('factory_head(text,bigint,bigint,text,text,text,text,text,bigint,bigint,text,text)'::regprocedure) AS definition");
await L.exec(`CREATE OR REPLACE FUNCTION factory_head(text,bigint,bigint,text,text,text,text,text,bigint,bigint,text,text)
  RETURNS TABLE (id text, verb text, request text, state text, due_at text, waits bigint, producer text)
  LANGUAGE plpgsql STABLE AS $$ BEGIN RAISE EXCEPTION 'refill scanned the head before leasing'; END $$`);
for (const proc of [0, 1]) {
  await setDial(env, "sync_proc", proc, "fixture");
  const scarce = await sync(queuedClient, { ...trial, want_ms: 600_000, held: trialHeld });
  check("scarcity defers the third lease", scarce.pack_slots === 3 && !scarce.pack && scarce.next_ms > 0);
  await comeBack(queuedClient);
  const third = await sync(queuedClient, { ...trial, want_ms: 60_000, held: trialHeld });
  check("a capable client receives its third lease by default", third.pack_slots === 3 && third.pack?.tasks.length > 0);
  if (third.pack) {
    const allHeld = [...trialHeld, namedPack(third.pack)];
    const renewed = await sync(queuedClient, { ...trial, held: allHeld });
    check("three leases renew without a fourth grant", !renewed.pack && renewed.held.length === allHeld.flatMap(h => h.rows).length && renewed.held.every(row => row.held));
  }
  await sync(queuedClient, { ...trial, want_ms: 0, held: trialHeld });
}
await L.exec(headDefinition);
const { definition: slotDefinition } = await L.get("SELECT pg_get_functiondef('factory_admit_spare(integer)'::regprocedure) AS definition");
await L.exec(`CREATE OR REPLACE FUNCTION factory_admit_spare(integer) RETURNS void LANGUAGE plpgsql AS $$
  BEGIN RAISE EXCEPTION 'occupied test slots' USING ERRCODE='WS003'; END $$`);
let metric;
env.FACTORY_CALLS = { writeDataPoint(point) { metric = point; } };
await setDial(env, "spare_pick_slots", 2, "fixture");
for (const proc of [0, 1]) {
  await setDial(env, "sync_proc", proc, "fixture");
  await comeBack(queuedClient);
  const deferred = await sync(queuedClient, { ...trial, want_ms: 60_000, held: trialHeld });
  check("occupied spare slots preserve both held packs on path " + proc,
    deferred.ok && deferred.spare_deferred && deferred.busy && !deferred.pack && deferred.next_ms > 0
    && deferred.held.length === trialHeld.flatMap(h => h.rows).length && deferred.held.every(row => row.held));
  check("refill latency is recorded with the deferral outcome", metric.blobs[3] === "refill" && metric.blobs[4] === "spare_deferred" && metric.doubles[5] === 0);
  const emptyDevice = "1".repeat(24);
  await comeBack(emptyDevice);
  const firstWithBusySpares = await sync(emptyDevice, { ...trial, want_ms: 60_000 });
  check("first grant bypasses occupied spare slots on path " + proc, firstWithBusySpares.pack?.tasks.length > 0);
  check("first-grant latency records the granted task count", metric.blobs[3] === "foreground" && metric.blobs[4] === "grant" && metric.doubles[5] === firstWithBusySpares.pack?.tasks.length);
  await sync(emptyDevice, { ...trial, want_ms: 0 });
}
const gapRows = [
  {question:"a",pack_gap_ms:0,pack_slots:3}, {question:"b",pack_gap_ms:37,pack_slots:2},
  {question:"b",pack_gap_ms:50,pack_slots:2}, {question:"c",pack_gap_ms:800,pack_slots:3},
  {question:"d",pack_gap_ms:-1,pack_slots:1},
];
await noteFactoryCall(new Request("https://wfsim.app/api/board/sync", {method:"POST",
  body:JSON.stringify({verifier:A,protocol:8,results:gapRows})}), env, "/api/board/sync", observe => {
  observe({taken:["a","b","d"],dropped:[{question:"c"}]});
  return new Response("{}");
});
check("acknowledged pack handoffs retain their slot count and exclude retries within a reply",
  JSON.stringify(metric.doubles.slice(8)) === JSON.stringify([0,0,1,37,1,0,0,37,0]));
delete env.FACTORY_CALLS;
await L.exec(slotDefinition);
for (const proc of [0, 1]) {
  await setDial(env, "sync_proc", proc, "fixture");
  await comeBack(queuedClient);
  const admitted = await sync(queuedClient, { ...trial, want_ms: 60_000, held: trialHeld });
  check("a free spare slot admits the third pack on path " + proc, admitted.pack?.tasks.length > 0);
  await sync(queuedClient, { ...trial, want_ms: 0, held: trialHeld });
}
await setDial(env, "spare_pick_slots", 0, "fixture");
await setDial(env, "sync_proc", DIALS.sync_proc.default, "fixture");
env.WFSIM_TWO_SPARES = "0"; forgetDials();
check("disabling the second spare returns the two-pack limit", (await sync(queuedClient, { ...trial, want_ms: 0, held: trialHeld })).pack_slots === 2);
delete env.WFSIM_TWO_SPARES; forgetDials();
await sync(queuedClient, { ...queuedOptions, want_ms: 0 });
check("omitting trial holdings releases all leases",
  (await L.get("SELECT count(*) AS n FROM state_compute_work WHERE leased_to = ?", queuedClient)).n === 0);
await setDial(env, 'packs_held', DIALS.packs_held.default, 'fixture');
const lease = first.pack.lease, rows = first.pack.tasks.map((t) => t.question);

// F4 — NO HEAD START FROM ASKING OFTEN: a sync before its time gets no work,
// but its results are taken and its rows renewed.
const early = await as(A, { results: [result(lease, rows[0])], held: [{ lease, rows: rows.slice(1) }] });
check("a sync before its time is handed nothing, told how long to wait", early.early === true && !early.pack && early.next_ms > 0, JSON.stringify(early).slice(0, 300));
check("…yet its result is taken", early.taken.includes(rows[0]) && await answersOf(rows[0], A) === 1, JSON.stringify(early.taken));
check("…and the rows it names are still its own", early.held.length === rows.length - 1 && early.held.every((h) => h.held));

// A SYNC SENT TWICE IS ONE ANSWER.
const again = await as(A, { results: [result(lease, rows[0])], held: [{ lease, rows: rows.slice(1) }] });
check("a result sent again is taken again and recorded once", again.taken.includes(rows[0]) && await answersOf(rows[0], A) === 1);
// …AND SENT TWICE AT ONCE (a beacon on the way out beside a sync in flight):
// both pass the checks before either writes, played here by a database whose
// checks answer each send as they answered the first — the row still held, the
// answer not yet given — and still one answer lands.
const raced = rows[rows.length - 1];
const heldThen = await L.all("SELECT * FROM state_compute_work WHERE id = ?", raced);
const blindTo = [];
const blind = { ...env, LIBRARY: { ...env.LIBRARY, prepare: (sql) => (/FROM factory_given\(/.test(sql)
  ? (blindTo.push("given"), { bind: () => ({ all: async () => ({ results: [] }) }) })
  : /FROM factory_held\(/.test(sql)
    ? (blindTo.push("held"), { bind: () => ({ all: async () => ({ results: heldThen }) }) })
  : env.LIBRARY.prepare(sql)) } };
const racedAnswer = { question: raced, result: { score: SCORE, metric: "kpm" }, work: WORK };
for (let k = 0; k < 2; k++) {
  await facts().answerPack(blind, { device: A, owner: A, net: "" }, { lease, engine: "e1", answers: [racedAnswer], late: true });
}
check("a result sent twice at once is recorded once", await answersOf(raced, A) === 1 && blindTo.join() === "held,given,held,given",
  `${await answersOf(raced, A)} ${blindTo}`);

// A LATE RESULT: the lease ran out, nobody took the row since.
await L.run("UPDATE state_compute_work SET lease_until = ? WHERE id = ?", new Date(Date.now() - 60_000).toISOString(), rows[1]);
const late = await as(A, { results: [result(lease, rows[1])], held: [{ lease, rows: rows.slice(2) }] });
check("a result whose lease ran out still counts while nobody took the row", late.taken.includes(rows[1]) && await answersOf(rows[1], A) === 1, JSON.stringify(late).slice(0, 300));
// …BUT NOT ONCE ANOTHER TOOK IT.
await L.run("UPDATE state_compute_work SET lease = ?, leased_to = ?, lease_until = ? WHERE id = ?", "f".repeat(32), B, new Date(Date.now() + 600_000).toISOString(), rows[2]);
const lost = await as(A, { results: [result(lease, rows[2])], held: [{ lease, rows: rows.slice(3) }] });
check("a result for a row taken since is dropped, and said why", lost.dropped.some((x) => x.question === rows[2] && x.why === "not_held") && await answersOf(rows[2], A) === 0,
  JSON.stringify(lost.dropped));

// A SYNC STATES EVERYTHING ITS ID HOLDS: what it does not name goes back.
const before = await L.get("SELECT count(*) AS n FROM state_compute_work WHERE leased_to = ? AND lease_until > ?", A, new Date().toISOString());
const named = rows.slice(3, 5);
await as(A, { held: [{ lease, rows: named }] });
const after = await L.all("SELECT id FROM state_compute_work WHERE leased_to = ? AND lease_until > ?", A, new Date().toISOString());
check("a held row it names is kept, every other one it held goes back", before.n > named.length && after.length === named.length
  && after.every((r) => named.includes(r.id)), JSON.stringify({ before: before.n, after }));

// PROTOCOL 7 AND 8 ON ONE ID: one answer however it arrives.
await free(); await comeBack(A);
const p8 = await as(A);
const q8 = p8.pack.tasks[0].question, l8 = p8.pack.lease;
await post(verifyRoute, "/api/board/answers", { lease: l8, verifier: A, engine: "e1", answers: [{ question: q8, score: SCORE, metric: "kpm", work: WORK }] }, ips[A]);
await as(A, { results: [result(l8, q8)] });
check("an answer given by protocol 7 and sent again by 8 is one answer", await answersOf(q8, A) === 1);

console.log("\nrefused by the engine");
await free();
for (const v of [A, B, C, D, E]) await comeBack(v);
const target = await qOf("b29");
// ONLY b29 IN PLAY, so every sync is handed it.
await L.run("UPDATE state_compute_work SET state = 'withdrawn' WHERE state = 'open' AND id <> ?", target);
const r1 = await as(B);
check("the row is handed out", r1.pack && r1.pack.tasks[0].question === target, JSON.stringify(r1).slice(0, 200));
await as(B, { refused: [{ lease: r1.pack.lease, question: target, step: "order" }] });
await comeBack(B);
check("a row its engine refused is not handed to it again", !(await as(B)).pack);
for (const v of [C, E]) {
  await comeBack(v);
  const r = await as(v);
  await as(v, { refused: [{ lease: r.pack.lease, question: target, step: "order" }] });
}
const gone = await L.get("SELECT state FROM state_compute_work WHERE id = ?", target);
check(`refused by ${DIALS.refusals_to_withdraw.default} owners on the served engine, it is withdrawn and written down`,
  gone.state === "withdrawn" && !!(await L.get("SELECT 1 FROM record_refusal_withdrawals WHERE question = ?", target)), JSON.stringify(gone));
const found = await facts().audit(env, Date.now(), "e1");
check("…and the watchdog says so", found.some((f) => f.kind === "refused_rows" && f.questions === 1), JSON.stringify(found));
await ask(batch, "b29");
check("asked for again on the same engine, it stays withdrawn", (await L.get("SELECT state FROM state_compute_work WHERE id = ?", target)).state === "withdrawn");

console.log("\nfair share and who waits");
// F2 — SHORT WORK: a pack is at most open over asking, leased short.
await L.run("SELECT compute_open_task(id,'renewed_request','e1',?2::text) FROM state_compute_work WHERE state='withdrawn' AND id<>?1::text", target, new Date().toISOString());
await free();
for (const v of [A, B, C, D, E]) await comeBack(v);
await L.run("UPDATE entity_compute_devices SET asked_at = ?", new Date().toISOString());
const open = (await L.get("SELECT count(*) AS n FROM state_compute_work WHERE state = 'open' AND waits = 0")).n;
await setDial(env, "compute_cap", 1, "fixture");
for (const proc of [0, 1]) {
  await setDial(env, "sync_proc", proc, "fixture");
  const overloaded = await as(C, { pace_ms: 1000 });
  check("an idle device receives the overload backoff on dispatch path " + proc,
    overloaded.ok && overloaded.busy && !overloaded.pack && overloaded.next_ms > 0);
  await comeBack(C);
}
await setDial(env, "sync_proc", DIALS.sync_proc.default, "fixture");
await setDial(env, "compute_cap", DIALS.compute_cap.default, "fixture");
const shortPack = await as(C, { pace_ms: 1000 });
const cap = Math.floor(open / 5);
check("while work is short a pack is at most open over asking, and leased short",
  shortPack.pack && shortPack.pack.tasks.length <= cap && shortPack.pack.lease_ms === DIALS.pack_lease_ms.default,
  JSON.stringify({ open, cap, got: shortPack.pack && shortPack.pack.tasks.length, lease_ms: shortPack.pack && shortPack.pack.lease_ms }));
// F8 — A QUESTION SOMEONE WAITS ON goes alone, to a computer holding nothing.
await L.run("UPDATE state_compute_scheduling SET waits = 1,zone=0 WHERE id = (SELECT id FROM state_compute_work WHERE state = 'open' AND leased_to IS NULL ORDER BY id LIMIT 1)");
const waiting = (await L.get("SELECT id FROM state_compute_work WHERE waits = 1")).id;
const fairRefill = await L.get("SELECT id,producer,due_at FROM state_compute_work WHERE state='open' AND waits=0 AND leased_to IS NULL ORDER BY id DESC LIMIT 1");
await L.run("UPDATE state_compute_work SET producer='survey_build',due_at='2999-01-01' WHERE id=?", fairRefill.id);
await L.run("UPDATE relation_task_consumers SET producer='survey_build' WHERE question=?", fairRefill.id);
await L.run("INSERT INTO state_producer_compute_usage (producer,used,answer_ms) VALUES ('survey_build',-1000000,1)");
await comeBack(C);
const refillOrder=await L.all("SELECT id FROM state_compute_work WHERE state='open' AND waits=0 AND leased_to IS NULL ORDER BY zone,zone_position,id");
const busy = await as(C, { held: [{ lease: shortPack.pack.lease, rows: shortPack.pack.tasks.map((t) => t.question) }] });
check("a computer holding a pack is never handed a question someone waits on",
  !(busy.work && busy.work.question === waiting) && !(busy.pack && busy.pack.tasks.some((t) => t.question === waiting)), JSON.stringify(busy).slice(0, 200));
check("…but is handed a pack of the rest, not idled while it stands open", !!(busy.pack && busy.pack.tasks.length), JSON.stringify(busy).slice(0, 200));
check("a busy refill retains FIFO behind an ineligible held head", JSON.stringify(busy.pack?.tasks.map(t=>t.question))===JSON.stringify(refillOrder.slice(0,busy.pack?.tasks.length).map(t=>t.id)),JSON.stringify(busy.pack?.tasks.map(t=>t.question)));
await L.run("UPDATE state_compute_work SET producer=?,due_at=? WHERE id=?", fairRefill.producer, fairRefill.due_at, fairRefill.id);
await L.run("UPDATE relation_task_consumers SET producer=? WHERE question=?", fairRefill.producer, fairRefill.id);
await L.run("DELETE FROM state_producer_compute_usage WHERE producer='survey_build'");
await comeBack(D);
const alone = await as(D);
check("…a computer holding nothing is, alone, as a pack of one its page runs",
  !alone.work && alone.pack && alone.pack.tasks.length === 1 && alone.pack.tasks[0].question === waiting, JSON.stringify(alone).slice(0, 300));

console.log("\nwhether work is short, and coming back");
// THE SETTLER'S SNAPSHOT DECIDES, while it is fresh: open past any fixed ceiling
// on a count is plenty, and a fast computer is handed a long-leased pack.
await L.run("UPDATE state_compute_work SET waits = 0");
const snap = (open, at) => L.run(`INSERT INTO state_factory_snapshot (id, at, open, urgent, asking, computing, queue_rows, settle_queue_rows, daemon_at, daemon_commit)
  VALUES (1, ?1, ?2, 0, 5, 0, 0, 0, ?1, 'check') ON CONFLICT (id) DO UPDATE SET at = excluded.at, open = excluded.open, asking = excluded.asking`, at, open);
await free(); await comeBack(E);
await snap(1_000_000, new Date().toISOString());
const initialSyncProc = (await dialsOf(env)).sync_proc;
for (const proc of [0, 1]) {
  await setDial(env, "sync_proc", proc, "fixture");
  await free();
  const probe = (proc ? "46" : "45").repeat(12);
  const request = { capabilities: ["queued-pack-v1"], pace_ms: 100 };
  const cold = await sync(probe, request);
  check("a fast claim alone earns only a bootstrap pack on path " + proc,
    cold.pack?.tasks.length === DIALS.pack_first.default);
  await deliveries(L, probe, 5000);
  const warm = await sync(probe, request);
  check("five seconds per delivered row yields a minute of work per slot on path " + proc,
    warm.pack?.tasks.length === 12, String(warm.pack?.tasks.length));
  const slower = await sync(probe, { ...request, pace_ms: 20000, held: [namedPack(warm.pack)] });
  check("a full buffer after slowdown defers only the spare on path " + proc,
    !slower.pack && slower.spare_deferred && slower.held.length === 12 && slower.held.every(r => r.held));
  const drained = await sync(probe, { ...request, pace_ms: 20000 });
  check("returned leases immediately free the smaller budget on path " + proc,
    drained.pack?.tasks.length === 3);
  await free();
}
for (const proc of [0, 1]) {
  await setDial(env, 'sync_proc', proc, 'fixture');
  await free(); await comeBack(E);
  const slow = await as(E, { ...trial, pace_ms: 100000, want_ms: 600000 });
  check("slow devices split a ten-minute buffer across three packs on path " + proc,
    slow.pack?.tasks.length === 2, String(slow.pack?.tasks.length));
  const next = await as(E, { ...trial, pace_ms: 100000, want_ms: 600000, held: [namedPack(slow.pack)] });
  check("a spare is bounded without waiting for a first pack to drain on path " + proc,
    next.pack?.tasks.length === 2 && next.next_ms === 0, String(next.pack?.tasks.length));
}
await setDial(env, "sync_proc", initialSyncProc, "fixture");
await free(); await comeBack(E);
const plenty = await as(E, { pace_ms: 1000 });
check("a fresh snapshot of plenty open is not short: a fast computer's pack is leased long",
  plenty.pack && plenty.pack.lease_ms === DIALS.sync_lease_ms.default, JSON.stringify(plenty.pack && { n: plenty.pack.tasks.length, lease_ms: plenty.pack.lease_ms }));
// A bootstrap pack cannot establish a safe delay before its first measurement.
await free(); await comeBack(E);
const cold = await as(E);
check("a bootstrap pack allows refill as soon as its pace is measured",
  cold.pack && cold.next_ms === 0, JSON.stringify({ n: cold.pack && cold.pack.tasks.length, next_ms: cold.next_ms }));
check("the persisted bootstrap gate agrees with the reply",
  Date.parse((await L.get("SELECT next_at FROM entity_compute_devices WHERE id = ?", E)).next_at) <= Date.now());
await free(); await comeBack(E);
const small = await as(E, { pace_ms: 1000 });
check("a small pack does not gate refill beyond its low-work threshold",
  small.pack && small.next_ms === Math.min(DIALS.sync_floor_ms.default,
    Math.max(0, small.pack.tasks.length * 1000 - DIALS.sync_low_ms.default)), JSON.stringify({ n: small.pack?.tasks.length, next_ms: small.next_ms }));
const renewOnly = await as(E, { want_ms: 0, held: [{ lease: small.pack.lease, rows: small.pack.tasks.map((t) => t.question) }] });
check("a renewal without new work does not impose a new refill delay", renewOnly.next_ms === 0, JSON.stringify(renewOnly).slice(0, 200));
await free(); await comeBack(E);
await setDial(env, "sync_scale_pct", 125, "check");
const wallClock = Date.now, beforeScaled = wallClock();
let timedAt = beforeScaled, scaled;
const slowRelease = { ...env, ASSETS: { fetch: async () => {
  timedAt += 12_000;
  return new Response(JSON.stringify({ engine: "e1", release: "r1" }));
} } };
try {
  Date.now = () => timedAt;
  scaled = await (await syncRoute(new Request("https://x/api/board/sync", { method: "POST", body: JSON.stringify({
    verifier: E, engine: "e1", protocol: PROTOCOL, consent: YES, lanes: 4, pace_ms: 30_000, want_ms: 150_000,
  }) }), slowRelease)).json();
} finally { Date.now = wallClock; }
const scaledGate = Date.parse((await L.get("SELECT next_at FROM entity_compute_devices WHERE id = ?", E)).next_at);
check("a slow sync replies with the remaining time to the persisted scaled deadline",
  scaled.pack?.tasks.length === 5 && scaledGate === beforeScaled + 37_500 && scaled.next_ms === 25_500,
  JSON.stringify({ n: scaled.pack?.tasks.length, next_ms: scaled.next_ms, scaledGate, beforeScaled }));
await setDial(env, "sync_scale_pct", 100, "check");
// …A SNAPSHOT OVER A MINUTE OLD IS NOT READ: open is counted here, and these few rows are short.
await free(); await comeBack(E);
await snap(1_000_000, new Date(Date.now() - 120_000).toISOString());
const counted = await as(E, { pace_ms: 1000 });
check("a stale snapshot is not read: open counted here is short, the pack leased short",
  counted.pack && counted.pack.lease_ms === DIALS.pack_lease_ms.default, JSON.stringify(counted.pack && { n: counted.pack.tasks.length, lease_ms: counted.pack.lease_ms }));
await L.run("DELETE FROM state_factory_snapshot");

console.log("\nthe owner's switches");
await setDial(env, "sync_off", 1, "check");
check("sync_off answers every sync with fallback 7", (await as(E)).fallback === 7);
await setDial(env, "sync_off", 0, "check");
forgetDials(); forgetWitnesses();

console.log("\ngrace engines skip head scans when priority rows pin the served engine");
{
  const until = new Date(Date.now() + 86_400_000).toISOString();
  const savedAssets = env.ASSETS;
  await free();
  await L.run("UPDATE state_compute_scheduling SET zone = 0, required_engine = 'e1' WHERE state = 'open'");
  const held = await as(A);
  const graceRow = held.pack.tasks[0].question, graceLease = held.pack.lease;
  env.ASSETS = { fetch: async () => new Response(JSON.stringify({
    engine: "e1", release: "r2", accepted: [{ engine: "ej", until, join: true }],
  })) };
  await L.run(`CREATE OR REPLACE FUNCTION factory_head(text, bigint, bigint, text, text, text, text, text, bigint, bigint, text, text)
    RETURNS TABLE (id text, verb text, request text, state text, due_at text, waits bigint, producer text)
    LANGUAGE plpgsql STABLE AS $$
    BEGIN
      IF $4 = 'ej' THEN RAISE EXCEPTION 'grace sync scanned factory_head'; END IF;
      RETURN QUERY SELECT q.id, q.verb, q.request, q.state, q.due_at, q.waits, q.producer
        FROM factory_candidates($1, $2, $3, $4, $5, $6, $7, $8, $9, $10,
          CASE WHEN $2 = 0 THEN '["open"]' ELSE ('["open"]'::jsonb || coalesce(($11::text)::jsonb, '[]'::jsonb))::text END,
          $12, 1, NULL, NULL, NULL, false) q;
    END $$`);
  try {
    for (const proc of [0, 1]) {
      await setDial(env, "sync_proc", proc, "check");
      forgetDials();
      await comeBack(A);
      let res = null;
      try {
        res = await post(syncRoute, "/api/board/sync", {
          verifier: A, engine: "ej", protocol: PROTOCOL, consent: YES, lanes: 4, want_ms: 600_000,
          results: [result(graceLease, graceRow)],
        }, ips[A]);
      } catch (err) {
        res = { ok: false, error: String(err) };
      }
      check(`grace sync (${proc ? "proc" : "js"}) acknowledges results and idles without scanning factory_head`,
        res.ok === true && res.release === "r2" && res.taken?.includes(graceRow) && res.empty === true && res.pack === null,
        JSON.stringify(res));
    }
  } finally {
    env.ASSETS = savedAssets;
    await L.run("UPDATE state_compute_scheduling SET zone = NULL, required_engine = NULL WHERE required_engine = 'e1'");
    await setDial(env, "sync_proc", 0, "check");
    forgetDials();
    forgetWitnesses();
  }
}

console.log("\nthe official page and desktop refill loop");
const source = clientSource('scripts/check_board_sync.mjs');
const orderSource = source.slice(source.indexOf("function boardDispatchOrder("), source.indexOf("async function keptResults("));
{
  const outbox = fullResults.map((r, at) => ({ ...r, engine: "e1", verifier: A, at }));
  let beacon;
  const fixture = {
    resultsMem: outbox, heldPack: null, packQueue: [], lostRows: new Set(), ENGINE_ID: "e1",
    verifierId: () => A, boardPaceMs: 0, computeConsent: () => null, idleLoad: () => ({}),
    communityLanes: () => 1, pendingMem: [], refusedPending: [], pointsSince: () => "",
    BEACON_BYTES: 60000, Blob, navigator: { sendBeacon: (_, body) => { beacon = JSON.parse(body); } },
  };
  const browser = runInNewContext(orderSource + source.slice(source.indexOf("function heldRows("), source.indexOf("/// ONE SYNC, its reply"))
    + source.slice(source.indexOf("function giveBack8("), source.indexOf("/// THE WORK SIGNAL"))
    + "\n({ boardSyncBody, giveBack8 });", fixture);
  outbox.at(-1).dispatch_order = "01:1:000010";
  const body = browser.boardSyncBody(A, { want: 0, results: outbox.slice(0, 400) });
  check("a restored outbox retains the 100 completed rows beyond its upload batch",
    JSON.stringify(body.held) === JSON.stringify([{ lease: fullPack.lease, rows: fullPack.rows.slice(400) }]));
  fixture.refusedPending = outbox.slice(0, 72);
  fixture.resultsMem = [];
  const refused = browser.boardSyncBody(A, { want: 0, results: [] });
  check("refusals beyond the first fifty retain their leases until reported", refused.refused.length === 50
    && JSON.stringify(refused.held[0].rows) === JSON.stringify(fullPack.rows.slice(50, 72)));
  fixture.resultsMem = outbox;
  fixture.refusedPending = [];
  browser.giveBack8(null, true);
  check("a pagehide beacon keeps every completed row outside its byte budget",
    beacon?.results.length > 0 && beacon.results.length < 400 && Buffer.byteLength(JSON.stringify(beacon)) <= fixture.BEACON_BYTES
    && new Set([...beacon.results.map(r => r.question), ...beacon.held.flatMap(p => p.rows)]).size === 500);
  check("the pagehide byte limit retains the earliest dispatch key in the upload",
    beacon.results[0]?.question === outbox.at(-1).question && !("dispatch_order" in beacon.results[0]));
  const restored = runInNewContext(source.slice(source.indexOf("function boardDispatchOrder("),
    source.indexOf("/// POINTS NOT YET CONFIRMED")) + "\nkeptResults", {
    resultsMem: structuredClone(outbox), pendingMem: [], ENGINE_ID: "e1", RESULT_KEEP_MS: Infinity, PENDING_KEEP_MS: Infinity,
  });
  const retry = await restored(A);
  check("a restored partial upload retries in dispatch order and keeps legacy results FIFO",
    retry[0].question === outbox.at(-1).question && retry[1].question === outbox[0].question);
  const violations = [];
  for (const size of [1, 49, 50, 51, 99, 100, 101, 399, 400, 401, 500, 1000]) {
    const rows = Array.from({ length: size }, (_, i) => ({ verifier: A, engine: "e1",
      lease: Math.floor(i / 2) % 2 ? "x" : "y", question: String(i) }));
    const completed = fixture.resultsMem = rows.filter((_, i) => i % 3 === 0);
    fixture.refusedPending = rows.filter((_, i) => i % 3 === 1);
    fixture.packQueue = ["x", "y"].map(lease => ({ proto: 8, lease, done: new Set(), tasks: rows.filter(r => r.lease === lease) }));
    const keep = rows.find((_, i) => i % 3 === 2);
    const key = r => r.lease + "/" + r.question;
    const expected = rows.map(key).sort().join();
    for (const cap of [0, 1, 49, 100, 400]) {
      const body = browser.boardSyncBody(A, { want: 0, keep, results: completed.slice(0, cap) });
      const named = [...body.results, ...(body.refused || []), ...(body.keep ? [body.keep] : [])].map(key);
      for (const group of body.held) for (const question of group.rows) named.push(key({ lease: group.lease, question }));
      if (named.sort().join() !== expected) violations.push([size, cap]);
    }
  }
  check("every owned lease and question appears exactly once across all wire fields", !violations.length, JSON.stringify(violations.slice(0, 4)));
  const uploader = "9".repeat(24);
  await free();
  await L.run("UPDATE entity_compute_devices SET asked_at = NULL");
  const batchIds = Array.from({ length: 500 }, (_, i) => "upload" + i);
  for (const id of batchIds) await build(id);
  await queue(batch, ...batchIds);
  let admitted = 0;
  for (let i = 0; i < batchIds.length; i += 50) admitted += (await ask(batch, ...batchIds.slice(i, i + 50))).asked;
  await setDial(env, "settle_async", 1, "fixture");
  await deliveries(L, uploader, 100);
  const grant = await sync(uploader, { pace_ms: 100, capabilities: ["queued-pack-v1"] });
  check("the upload fixture starts with a full live pack", admitted === 500 && grant.pack?.tasks.length === 500, JSON.stringify({ admitted, granted: grant.pack?.tasks.length }));
  if (grant.pack) {
    fixture.packQueue = []; fixture.refusedPending = [];
    fixture.resultsMem = grant.pack.tasks.map(t => ({ ...result(grant.pack.lease, t.question), engine: "e1", verifier: uploader }));
    for (const size of [400, 100]) {
      const request = browser.boardSyncBody(uploader, { want: 0, results: fixture.resultsMem.slice(0, size) });
      const ack = await sync(uploader, request);
      const replay = await sync(uploader, request);
      check("a real partial upload and replay accept the same " + size + " results",
        ack.taken?.length === size && ack.dropped?.length === 0 && ack.held?.length === fixture.resultsMem.length - size
        && ack.held.every(h => h.held) && JSON.stringify(ack.taken) === JSON.stringify(replay.taken));
      const accepted = new Set(replay.taken);
      fixture.resultsMem = fixture.resultsMem.filter(r => !accepted.has(r.question));
    }
    const recorded = await L.get("SELECT count(*) AS n FROM record_candidate_answers WHERE device = ? AND question NOT LIKE 'sample-%'", uploader);
    check("the two browser batches leave exactly 500 recorded answers", recorded.n === 500 && !fixture.resultsMem.length);
  }
  const holder = { proto: 8, lease: fullPack.lease, until: 42 };
  const leasePage = { heldPack: holder, packQueue: [], syncDials: { sync_lease_ms: 500 }, lostRows: new Set() };
  const receipt = runInNewContext(source.slice(source.indexOf("async function takeSynced("), source.indexOf("/// A REPLY'S WORD")) + "\ntakeSynced", leasePage);
  await receipt({ paused: true, held: [] }, [], 100, [fullPack]);
  check("maintenance leaves the local lease deadline intact", holder.until === 42);
  await receipt({ held: [{ question: fullPack.rows[0], held: true }] }, [], 100, [fullPack]);
  check("an acknowledged renewal advances the local deadline", holder.until === 600);
  const calls = [];
  const signedIn = {
    boardVerifyOn: () => true, computeHeld: () => false, verifierId: () => A,
    boardProtocol: 0, openResults: async () => true, resultsMem: outbox, deviceClaimDue: () => true,
    heldPack: null, loadCut: () => ({ lease: fullPack.lease, task: { question: "cut" } }),
    boardSync: async (_, opts) => { calls.push(opts.keep.question); },
    claimDevice: async () => { calls.push("claim"); }, flushCommunityReports: async () => {}, workOnce8: () => true,
  };
  const cycle = runInNewContext(source.slice(source.indexOf("async function workOnce()"), source.indexOf("async function packRowOnce(")) + "\nworkOnce", signedIn);
  await cycle();
  check("login flushes the outbox and preserves the checkpoint before awaiting a claim", calls.join() === "cut,claim");
  let loads = 0;
  const ledger = { accountState: { account: { id: "owner" } }, devicesState: null, BOARD_ASK_MS: 30000,
    loadDevices: () => { loads++; return new Promise(() => {}); }, renderBoardConsent() {} };
  const takePoints = runInNewContext(source.slice(source.indexOf("let pointsDevicesLoad"), source.indexOf("/// EVERY ASK HAS A CLOCK")) + "\ntakeDevicePoints", ledger);
  takePoints({ points: 1 });
  check("ongoing account reads leave subsequent device point receipts free to finish",
    takePoints({ points: 2 }) === undefined && ledger.devicePoints.points === 2 && loads === 1);
}
let monotonic = 0;
const page = {
  Date: class extends Date { static now() { return 100_000; } },
  setTimeout, heldPack: null, packQueue: [], lostRows: new Set(), boardPaceMs: 1000,
  syncDials: { packs_held: 2, pack8_ms: 600_000, poll_ms: 10_000, flush_ms: 600_000, report_ms: 0 },
  boardProtocol: 8, spareNotBefore: 0, syncNotBefore: 0, syncInFlight: null, syncWork: null, bootSyncAt: 1, lastSyncAt: 100_000, resultsMem: [],
  jittered: (ms) => ms, keptResults: async () => [], loadCut: () => null, maybeReloadForRelease() {}, idleCount() {},
  communityLanes: () => 4,
  communityPower: () => 4, computeElapsed: (_, began) => monotonic - began, performance: { now: () => monotonic }, PIECE_MS: 250,
  boardVerifyOn: () => true, computeHeld: () => false, computeFrozen: false, returned: 0,
  reads: 0, measured: 0, asked: 0,
};
page.giveBack = () => { page.returned++; page.heldPack = null; page.packQueue = []; page.syncWork = null; };
page.readSignal = async () => { page.reads++; return { open: 0, urgent: 0 }; };
page.packRowOnce = async () => { page.measured++; return true; };
page.boardSync = async () => { page.asked++; return null; };
const client = runInNewContext(orderSource + source.slice(source.indexOf("async function prepareBoardRow("), source.indexOf("function boardSyncBody(")) +
  source.slice(source.indexOf("const idleWaitMs ="), source.indexOf("function keepRow8(")) +
  "\n({ workOnce8, refill8, idleWaitMs });", page);
const pack = (lease) => ({ proto: 8, lease, next: 0, tasks: [{ question: lease }], done: new Set() });
{
  const older = pack("older"), spare = pack("spare");
  older.receivedAt = 1;
  spare.receivedAt = 2;
  spare.tasks = [{ question: "human", zone: 0 }, { question: "background" }];
  page.heldPack = older;
  page.packQueue = [spare];
  await client.workOnce8("device");
  check("a zone 00 spare runs at the next row boundary", page.heldPack === spare && page.packQueue[0] === older);
  spare.next++;
  await client.workOnce8("device");
  check("ordinary work resumes in grant order after a priority row", page.heldPack === older && page.packQueue[0] === spare);
  older.tasks[older.next] = { question: "bulk", zone: 3, dispatch_order: "03:1:000003" };
  spare.tasks[spare.next] = { question: "requested", zone: 1, dispatch_order: "01:1:000010" };
  await client.workOnce8("device");
  check("zone 01 crosses a held zone 03 pack", page.heldPack === spare);
  older.tasks[older.next] = { question: "review", zone: 1, dispatch_order: "01:0:000011" };
  await client.workOnce8("device");
  check("same-zone verification keeps the server dispatch order", page.heldPack === older);
  spare.tasks[spare.next] = { question: "earlier", zone: 1, dispatch_order: "01:0:000002" };
  await client.workOnce8("device");
  check("an earlier FIFO position wins even in a later grant", page.heldPack === spare);
  page.resultsMem = [{ question: "human", zone: 0, at: page.Date.now() }];
  page.syncNotBefore = page.Date.now() + 600000;
  client.refill8("device");
  check("one fresh zone 00 result flushes while refill is gated", page.asked === 1);
  page.measured = page.asked = page.syncNotBefore = 0;
  page.resultsMem = [];
  page.packQueue = [];
}
{
  const legacy = { heldPack: pack("older"), aheadHeld: pack("newer"), aheadAsk: null };
  legacy.heldPack.unsent = [{question:"finished"}];
  legacy.heldPack.tasks[0].dispatch_order = "03:1:000001";
  legacy.aheadHeld.tasks[0].dispatch_order = "01:1:000002";
  const select = runInNewContext(orderSource + source.slice(source.indexOf("function selectLegacyBoardPack("),
    source.indexOf("/// …GIVEN BACK on every way out")) + "\nselectLegacyBoardPack", legacy);
  const old = legacy.heldPack;
  select();
  check("a protocol 7 prefetch keeps the deferred pack and its unsent results",
    legacy.heldPack.lease === "newer" && (await legacy.aheadAsk).bufferedPack === old && old.unsent[0].question === "finished");
}
let finishSync;
page.heldPack = { ...pack("old"), next: 1, done: new Set(["old"]) };
page.syncInFlight = new Promise((ok) => { finishSync = ok; }).then(() => { page.packQueue.push(pack("next")); page.syncInFlight = null; });
let settled = false;
const handoff = client.workOnce8("device").then((worked) => { settled = true; return worked; });
for (let i = 0; i < 10; i++) await Promise.resolve();
const waitedForReply = !settled;
finishSync();
const worked = await handoff;
check("an exhausted pack waits for its refill rather than entering the idle poll",
  waitedForReply && worked && page.measured === 1 && page.reads === 0, JSON.stringify({ waitedForReply, worked, measured: page.measured, reads: page.reads }));
page.heldPack = null; page.packQueue = [];
page.syncInFlight = new Promise((ok) => { finishSync = ok; }).then(() => { page.packQueue.push(pack("stopped")); page.syncInFlight = null; });
const stopped = client.workOnce8("device");
page.computeHeld = () => true;
finishSync();
check("pausing during a slow refill returns the new work without starting it",
  !(await stopped) && page.measured === 1 && page.returned === 1);
page.computeHeld = () => false;
page.heldPack = pack("ready"); page.packQueue = []; page.syncInFlight = new Promise(() => {});
check("a refill in flight never blocks work already buffered", await client.workOnce8("device") && page.measured === 2);
page.syncInFlight = null;
page.syncNotBefore = 101_000;
check("an idle retry wakes at its gate, not a whole poll later", client.idleWaitMs() === 1000, String(client.idleWaitMs()));
page.syncNotBefore = 0; page.heldPack = pack("one"); page.packQueue = [pack("two")]; page.asked = 0;
client.refill8("device");
check("a full local buffer does not ask for a third pack", page.asked === 0);
page.syncDials.pack_slots = 3;
client.refill8("device");
check("one spare leaves room for a second spare", page.asked === 1);
page.packQueue.push(pack("three"));
client.refill8("device");
check("two spares fill the buffer", page.asked === 1);
delete page.syncDials.pack_slots;
page.asked = 0; page.packQueue = []; page.syncDials.packs_held = 1;
client.refill8("device");
check("a one-pack server limit suppresses refill until the held pack is done", page.asked === 0);
page.syncDials.packs_held = 2;
client.refill8("device");
check("an empty spare slot refills while a pack is active", page.asked === 1);
page.heldPack = null; page.packQueue = [];
page.refusedPending = []; page.syncFailures = 0;
page.boardSyncBody = () => ({ held: [], results: [] });
page.takeSynced = async () => {};
page.noteHandOut = () => {};
page.idleKept = () => {};
page.postBoardWork = async () => ({ ok: true, next_ms: 60_000, work: { kind: "user_calculation" } });
const send = runInNewContext(source.slice(source.indexOf("async function boardSync("), source.indexOf("async function takeSynced(")) + "\nboardSync;", page);
await send("device");
let calculations = 0;
page.userCalculationOnce = async () => { calculations++; return true; };
check("a standalone task handed to a completed refill is run, not given back by another sync",
  await client.workOnce8("device") && calculations === 1 && page.syncWork === null && page.reads === 0);
let networkCalls = 0;
page.syncWork = null; page.syncNotBefore = 101_000; page.syncFailures = 1;
page.postBoardWork = async () => { networkCalls++; return { ok: true, next_ms: 0 }; };
await send("device", { want: 0 });
check("result flushing and renewal cannot bypass a failed-sync backoff", networkCalls === 0, String(networkCalls));
page.syncFailures = 0;
await send("device", { want: 0 });
check("an ordinary server gate still allows results and renewals", networkCalls === 1, String(networkCalls));
page.syncFailures = 1; page.syncNotBefore = 99_000;
await send("device", { want: 0 });
check("a failed request retries once its backoff expires", networkCalls === 2, String(networkCalls));

const idleReports = [], initialBody = page.boardSyncBody, initialIdleCount = page.idleCount;
page.boardSyncBody = (_id, { want }) => ({ want_ms: want, lanes: 4, held: [], results: [] });
page.idleCount = (_at, idle, failed, lanes) => idleReports.push([idle, failed, lanes]);
page.SYNC_BACKOFF_MS = 5000; page.SYNC_BACKOFF_MAX_MS = 600000; page.roadDropped = "";
const healthyEmpty = { ok: true, next_ms: 20_000 };
for (const [reply, want] of [[null, 1000], [healthyEmpty, 1000], [{ ...healthyEmpty, early: true }, 1000],
  [{ ...healthyEmpty, busy: true }, 1000], [healthyEmpty, 0], [{ ok: true, next_ms: 0 }, 1000],
  [{ ok: true, next_ms: 0, empty: true }, 1000]]) {
  page.syncFailures = 0; page.syncNotBefore = 0; page.postBoardWork = async () => reply;
  await send("device", { want });
}
check("protocol 8 reports lost and empty attempts without counting renewals or dispatch gates",
  JSON.stringify(idleReports) === JSON.stringify([[true, true, 4], [true, false, 4], [true, false, 4]]), JSON.stringify(idleReports));
page.boardSyncBody = initialBody; page.idleCount = initialIdleCount;

page.refusedPending = [{ question: "refused" }];
page.boardSyncBody = () => ({ held: [], results: [], refused: page.refusedPending });
page.postBoardWork = async () => ({ ok: true, paused: true, held: [], next_ms: 5000 });
await send("device", { want: 0 });
check("a maintenance reply leaves refusal reports queued", page.refusedPending.length === 1);
page.postBoardWork = async () => ({ ok: true, kept: true, held: [], next_ms: 5000 });
await send("device", { want: 0 });
check("a processed sync retires the refusal report", page.refusedPending.length === 0);
page.refusedPending = [{ lease: "a", question: "reissued" }];
page.postBoardWork = async () => {
  page.refusedPending = [...page.refusedPending, { lease: "b", question: "reissued" }];
  return { ok: true, kept: true };
};
await send("device", { want: 0 });
check("a delayed receipt clears only refusal reports included in its request",
  page.refusedPending.length === 1 && page.refusedPending[0].lease === "b");
page.refusedPending = [];
page.lostRows.add("returned");
page.postBoardWork = async () => ({ ok: true, pack: { lease: "new", lease_ms: 25000, tasks: [{ question: "returned" }] } });
await send("device", { want: 0 });
check("a fresh grant can resume a question whose earlier lease was lost", !page.lostRows.has("returned"));
page.packQueue = [];
page.boardSyncBody = initialBody;

page.syncNotBefore = 0;
page.postBoardWork = async () => ({ ok: true, busy: true, spare_deferred: true, next_ms: 5000 });
await send("device", { want: 1000 });
check("deferring a spare leaves the first-pack gate open",
  page.spareNotBefore === page.lastSyncAt + 5000 && page.syncNotBefore === 0);
page.spareNotBefore = 0;
const savedClientClock = page.Date, savedTake = page.takeSynced;
let clientAt = 100_000;
page.Date = class extends Date { static now() { return clientAt; } };
page.syncNotBefore = 0;
page.postBoardWork = async () => healthyEmpty;
page.takeSynced = async () => { clientAt += 7_000; };
await send("device", { want: 0 });
check("local result bookkeeping does not extend the refill deadline", page.syncNotBefore === 120_000, String(page.syncNotBefore));
page.Date = savedClientClock; page.takeSynced = savedTake; page.syncNotBefore = 0;

let toggledWake = 0;
const togglePage = { localStorage: { setItem() {} }, COMPUTE_RANGES_KEY: "ranges", computeRanges: {},
  CONSENT_KEY: "consent", COMPUTE_CONSENT_V: 3, renderBoardConsent() {}, computeRedraw() {},
  computeChrome() {}, renderComputePicker() {}, computeWake: () => { toggledWake++; } };
const toggle = runInNewContext(source.slice(source.indexOf("function setBoardVerify("), source.indexOf("// Compatibility setters"))
  + "\nsetBoardVerify;", togglePage);
toggle(false);
check("turning off computing does not wake the idle dispatcher", toggledWake === 0);
toggle(true);
check("turning on computing immediately wakes the idle dispatcher", toggledWake === 1);

let routeClock = 700_000, releaseProbes;
const probed = new Promise((resolve) => { releaseProbes = resolve; });
const routePage = { location: { origin: "https://wfsim.app" }, Date: class extends Date { static now() { return routeClock; } },
  timeoutSignal: () => null, performance: { now: () => routeClock }, localStorage: { getItem: () => "auto" },
  fetch: async () => { await probed; return { ok: true, json: async () => ({}) }; } };
const routeCode = source.slice(source.indexOf("const RELAY = "), source.indexOf("/// HOW EACH ROAD CARRIES A PUBLIC FILE"));
const routes = runInNewContext(routeCode + "\n({ chooseRoute, postBoardWork, known: () => { routeBase = RELAY; routeAt = 1; }, active: () => routing });", routePage);
let coldRoute;
const coldChoice = routes.chooseRoute().then(base => { coldRoute = base; });
await Promise.resolve();
check("the first ask uses direct immediately while both routes are measured", coldRoute === "" && !!routes.active());
routes.known();
let foregroundRoute;
const routeChoice = routes.chooseRoute().then((base) => { foregroundRoute = base; });
await Promise.resolve();
check("auto route refresh leaves the last usable route available immediately", foregroundRoute === "https://cn.wfsim.app" && !!routes.active());
releaseProbes();
await routes.active(); await routeChoice; await coldChoice;
check("the completed route refresh selects the measured route for later calls", await routes.chooseRoute() === "");
const slowProbe = new Promise((resolve) => { releaseProbes = resolve; });
routePage.fetch = async (url) => {
  await slowProbe;
  if (!url.startsWith("https:")) {
    await new Promise((resolve) => setTimeout(resolve, 5));
    routeClock += 100;
  }
  return { ok: true, json: async () => ({}) };
};
routePage.postBoardTo = async (base) => base === "" ? { ok: true } : null;
routes.known();
const inFlight = routes.postBoardWork("/api/board/sync", {}), olderProbe = routes.active();
check("a failed route can switch while the probe is still pending", (await inFlight)?.ok === true);
releaseProbes(); await olderProbe;
check("a stale route probe cannot undo a successful failover", await routes.chooseRoute() === "");

Object.assign(page, {
  setInterval, clearInterval, RENEW_RETRY_MS: 30_000, RESUME_SAVE_MS: 15_000, AHEAD_AT: 0.8,
  computeBeats: 0, resumeCut: null, resumeSavedAt: 100_000, boardPaceMs: 300_000,
  keepRow8: async () => {}, dropCut() {}, computeStart() {}, computeProgress() {}, computeEnd() {},
  api: async () => ({ ok: true, request: {} }), saveCut() {}, syncInFlight: null, syncNotBefore: 0,
});
page.heldPack = pack("start");
page.heldPack.tasks[0].record = { weapon: "braton_prime" };
page.ENGINE_ID = "engine";
const measure = runInNewContext(source.slice(source.indexOf("async function packRowOnce("), source.indexOf("/// DOES THIS BROWSER KEEP COMPUTING")) + "\npackRowOnce;", page);
page.refill8 = client.refill8;
page.asked = 0;
page.boardSync = async () => { page.asked++; page.syncInFlight = new Promise(() => {}); };
page.measureRow = async () => {
  check("the first row starts after asking for its spare, before any progress", page.asked === 1);
  client.refill8("device");
  check("an in-flight request occupies the spare slot", page.asked === 1);
  return null;
};
await measure("device", page.heldPack);
page.syncInFlight = null;

let orders = 0;
page.heldPack = pack("working"); page.packQueue = []; page.syncNotBefore = 0;
page.api = async () => { orders++; monotonic += 120; return { ok: true, request: { runs: 100 } }; };
page.postBoardWork = async () => {
  monotonic += 300;
  return { ok: true, next_ms: 0, pack: { lease: "prepared", lease_ms: 60_000,
    tasks: [{ question: "prepared", record: { weapon: "braton_prime" } }] } };
};
await send("device");
const prepared = page.packQueue.shift();
check("background refill prepares the first next row while the current row computes",
  !!prepared.prepared && orders === 1);
page.heldPack = prepared;
page.measureRow = async (_request, _ruler, _live, onPiece) => { monotonic += 100; onPiece(10, 100, { folded: 10 }); return null; };
await measure("device", prepared);
check("the next row reuses its prepared order without another preparation call", orders === 1);
page.heldPack = { ...pack("retry-prepare"), prepared: { question: "retry-prepare", promise: Promise.resolve(null) } };
page.heldPack.tasks[0].record = { weapon: "braton_prime" };
await measure("device", page.heldPack);
check("a transient background preparation failure is retried when the row starts", orders === 2);

Object.assign(page, {
  taskKey: () => "row", idbWrite: async () => {}, computeFinished: 0, renderBoardConsent() {},
});
page.syncInFlight = null;
page.heldPack = pack("current");
page.heldPack.tasks[0].record = { weapon: "braton_prime" };
const successor = pack("successor");
successor.tasks[0].record = { weapon: "lex" };
page.packQueue = [successor];
page.asked = 0;
page.boardSync = async () => { page.asked++; page.syncInFlight = new Promise(() => {}); };
page.measureRow = async () => {
  check("the queued pack does not trigger another request during current work", page.asked === 0);
  return { score: 1 };
};
await measure("device", page.heldPack);
page.packRowOnce = measure;
page.measureRow = async () => {
  check("promoting the queued pack immediately requests its successor", page.heldPack === successor && page.asked === 1);
  return null;
};
await client.workOnce8("device");
page.syncInFlight = null;

{
  const priority = pack("priority");
  priority.tasks[0] = { question: "priority", zone: 0, record: { weapon: "lex" } };
  page.heldPack = priority;
  page.resultsMem = [];
  let finish;
  const busy = new Promise(resolve => { finish = resolve; });
  page.syncInFlight = busy.finally(() => { page.syncInFlight = null; });
  page.measureRow = async () => ({ score: 1 });
  const uploads = [];
  page.boardSync = async (_, opts) => { uploads.push([opts.want, page.resultsMem[0]?.question]); };
  await measure("device", priority);
  check("an urgent answer is retained while another sync is in flight", page.resultsMem[0]?.zone === 0 && !uploads.length);
  finish();
  await busy;
  await new Promise(resolve => setImmediate(resolve));
  check("the urgent answer uploads as soon as the in-flight sync finishes", JSON.stringify(uploads) === '[[0,"priority"]]');
}

console.log("\nreference core-second pilot");
const pricedDb = await testDb("library");
const model = "a".repeat(64), policy = { engine: "e1", model, percent: 10, target_rcs_ms: 600_000, max_rcs_ms: 720_000,
  expires_at: new Date(Date.now() + 60_000).toISOString() };
const pricedEnv = { ...env, LIBRARY: pricedDb, WFSIM_RCS_PACK_PILOT: JSON.stringify(policy) };
const pricedPost = async (route, path, body) => (await route(new Request(`https://x${path}`, {
  method: "POST", headers: { authorization: "Bearer ft" }, body: JSON.stringify(body),
}), pricedEnv, path)).json();
await setDial(pricedEnv, "board_admission", 1, "fixture");
const pricedIds = ["rcs-a", "rcs-b", "rcs-oversized", "rcs-unpriced", "rcs-e", "rcs-f"];
await pricedDb.run("INSERT INTO entity_compute_batches (id, at, why, total) VALUES (?, ?, 'test', 0)", batch, batch);
for (const identity of pricedIds) {
  await pricedDb.run("INSERT INTO entity_weapon_builds (id, at, record) VALUES (?, ?, ?)", identity, new Date().toISOString(),
    JSON.stringify({ weapon: "braton_prime", mods: ["serration", identity] }));
  await pricedDb.run("INSERT INTO state_board_pending_work (batch, build_id, ruler, mode) VALUES (?, ?, 'standard_single_target', 'base')", batch, identity);
  const demanded = await pricedPost(boardTasksRoute, "/api/board/ask", { batch, rows: [{ identity, ruler: "standard_single_target", mode: "base" }] });
  check("reference price fixture registers " + identity, demanded.asked === 1);
  if (identity !== "rcs-unpriced") await pricedDb.run(
    "INSERT INTO state_compute_rcs_prices (engine, model, computation, rcs_ms) SELECT 'e1', ?, question, ? FROM relation_task_consumers WHERE ref = ?",
    model, identity === "rcs-oversized" ? 1_200_000 : 300_000, `${identity}|standard_single_target|base`);
}
await pricedDb.run(`INSERT INTO state_factory_snapshot (id, at, open, urgent, asking, computing, queue_rows, settle_queue_rows, daemon_at, daemon_commit)
  VALUES (1, ?, 200, 0, 1, 0, 200, 0, ?, '')`, new Date().toISOString(), new Date().toISOString());
let pilotDevice;
for (let i = 1; !pilotDevice && i <= 100; i++) {
  const device = i.toString(16).padStart(24, "0");
  const key = new TextEncoder().encode("rcs-pack-v1:" + device);
  if (new DataView(await crypto.subtle.digest("SHA-256", key)).getUint32(0) < 2 ** 32 / 10) pilotDevice = device;
}
check("an enrolled pilot device is available", !!pilotDevice);
const pilotSync = (extra = {}) => pricedPost(syncRoute, "/api/board/sync", {
  verifier: pilotDevice, engine: "e1", protocol: PROTOCOL, consent: YES, lanes: 4,
  want_ms: 600_000, pace_ms: 20_000, capabilities: ["fixed-board-input-v1", "queued-pack-v1"], ...extra,
});
const grantIds = (reply) => reply.pack?.tasks.map(task => task.identity);
// A current estimate applies to unmeasured tasks sharing one family on both dispatch paths.
{
  delete pricedEnv.WFSIM_RCS_PACK_PILOT;
  pricedEnv.WFSIM_RCS_ADAPTIVE = "1";
  const key = "c".repeat(64);
  const reset = async () => {
    await pricedDb.run("UPDATE state_compute_work SET lease=NULL,lease_until=NULL,leased_to=NULL");
    await pricedDb.run("UPDATE entity_compute_devices SET next_at=NULL");
  };
  for (const proc of [0, 1]) {
    await setDial(pricedEnv, "sync_proc", proc, "fixture");
    const verifier = (proc ? "94" : "95").repeat(12);
    await pricedDb.run(`INSERT INTO state_compute_rcs_estimates
      (engine,model,family,rcs_ms,training,validation,reference_training,reference_validation,refreshed_at,expires_at)
      SELECT 'e1',?,factory_rcs_family(request),700000,50,10,50,10,
        to_char((now()-interval '1 minute') AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"'),
        to_char((now()+interval '1 hour') AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"')
      FROM entity_compute_specs WHERE verb='simulate' LIMIT 1`, key);
    const one = await pilotSync({verifier});
    check("automatic RCS uses a validated estimate on path " + proc, grantIds(one)?.length === 1,JSON.stringify(grantIds(one)));
    await reset();
    await pricedDb.run("UPDATE state_compute_rcs_estimates SET rcs_ms=500000");
    check("a smaller estimate fits two rows on path " + proc, grantIds(await pilotSync({verifier}))?.length === 2);
    await reset();
    await pricedDb.run(`UPDATE state_compute_rcs_estimates SET expires_at=to_char((now()-interval '1 second') AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"')`);
    check("expiry returns to row sizing on path " + proc, grantIds(await pilotSync({verifier}))?.length === 3);
    await reset();
    await pricedDb.run("DELETE FROM state_compute_rcs_estimates");
  }
  delete pricedEnv.WFSIM_RCS_ADAPTIVE;
  pricedEnv.WFSIM_RCS_PACK_PILOT = JSON.stringify(policy);
  forgetDials();
}
// A personal preference affects only a linked volunteer's own eligible pack.
{
  const player="exploration-owner", linked="a1".repeat(12), stranger="b1".repeat(12);
  const now=new Date().toISOString();
  pricedEnv.AUTH_SECRET="private-test";
  await ACCOUNTS.run("INSERT INTO entity_accounts(id,created_at) VALUES(?,?)",player,now);
  await ACCOUNTS.run("INSERT INTO relation_account_compute_devices(account,verifier,claimed_at) VALUES(?,?,?)",player,linked,now);
  const prefer=await explorationKey(pricedEnv,player);
  await deliveries(pricedDb, stranger, 5000);
  const clear=async()=>{
    await pricedDb.run("UPDATE state_compute_work SET lease_until=NULL,leased_to=NULL,lease=NULL");
    await pricedDb.run("UPDATE entity_compute_devices SET next_at=NULL");
    forgetWitnesses();
  };
  await pricedDb.run(`INSERT INTO record_private_explorations
    (request_id,holder,submitted_at,weapon,ruler,mode,prefer,build,question,task_id)
    SELECT 'test',?,?,'braton_prime','standard_single_target','base',true,'{}',s.id,s.task_id FROM state_compute_scheduling s
    JOIN relation_task_consumers d ON d.question=s.id WHERE d.ref LIKE 'rcs-f|%'`,prefer,now);
  for(const proc of [0,1]){
    await clear();await setDial(pricedEnv,"sync_proc",proc,"fixture");
    const mine=await pilotSync({verifier:linked});
    check("linked volunteer receives an eligible own task first on path "+proc, grantIds(mine)?.[0]==="rcs-f",JSON.stringify(grantIds(mine)));
    const other=await pilotSync({verifier:stranger,prefer:true,holder:prefer});
    check("another device cannot steal a held task or claim a preference on path "+proc,
      grantIds(other)?.[0]==="rcs-a" && !grantIds(other).includes("rcs-f"));
    await clear();
    const publicGrant=await pilotSync({verifier:stranger,holder:prefer,pace_ms:5000});
    check("a preference never reserves work from the public on path "+proc,
      grantIds(publicGrant)?.[0]==="rcs-a" && grantIds(publicGrant).includes("rcs-f"));
    const after=await pilotSync({verifier:linked});
    check("preference cannot take another volunteer's lease on path "+proc,!grantIds(after)?.includes("rcs-f"));
    await clear();
    await pricedDb.run("UPDATE record_private_explorations SET submitted_at='2000-01-01T00:00:00.000Z'");
    check("an expired preference does not change order on path "+proc,grantIds(await pilotSync({verifier:linked}))?.[0]==="rcs-a");
    await pricedDb.run("UPDATE record_private_explorations SET submitted_at=?",now);
  }
  await clear();
  await pricedDb.run("DELETE FROM record_private_explorations");
  delete pricedEnv.AUTH_SECRET;
}
const defaultPolicy = { ...policy };
delete defaultPolicy.target_rcs_ms;
delete defaultPolicy.max_rcs_ms;
pricedEnv.WFSIM_RCS_PACK_PILOT = JSON.stringify(defaultPolicy); forgetDials();
await pricedDb.run("UPDATE state_compute_rcs_prices SET rcs_ms = 400000");
await setDial(pricedEnv, "pack8_max", 1, "fixture");
const defaultGrant = await pilotSync();
check("the default 1200 RCS grant fits three 400 RCS tasks", grantIds(defaultGrant)?.length === 3);
await pilotSync({ want_ms: 0 });
await setDial(pricedEnv, "pack8_max", DIALS.pack8_max.default, "fixture");
await pricedDb.run("UPDATE entity_compute_devices SET next_at = NULL WHERE id = ?", pilotDevice);
await pricedDb.run("UPDATE state_compute_rcs_prices SET rcs_ms = CASE WHEN computation IN (SELECT question FROM relation_task_consumers WHERE ref LIKE 'rcs-oversized|%') THEN 1200000 ELSE 300000 END");
pricedEnv.WFSIM_RCS_PACK_PILOT = JSON.stringify(policy); forgetDials();
const pilotFirst = await pilotSync();
check("RCS grant stops at the work target in FIFO order", JSON.stringify(grantIds(pilotFirst)) === JSON.stringify(pricedIds.slice(0, 2)),
  JSON.stringify(grantIds(pilotFirst)));
const pilotSpare = await pilotSync({ held: [{ lease: pilotFirst.pack.lease, rows: pilotFirst.pack.tasks.map(t => t.question) }] });
check("an oversized RCS head is one whole pack", JSON.stringify(grantIds(pilotSpare)) === '["rcs-oversized"]', JSON.stringify(grantIds(pilotSpare)));
await setDial(pricedEnv, "packs_held", 4, "fixture");
const heldPilot = [pilotFirst.pack, pilotSpare.pack].map(p => ({ lease: p.lease, rows: p.tasks.map(t => t.question) }));
const thirdPilot = await pilotSync({ held: heldPilot });
check("RCS grants preserve the two-pack cap with a higher server dial",
  !thirdPilot.pack && thirdPilot.held.every(row => row.held));
await setDial(pricedEnv, "packs_held", DIALS.packs_held.default, "fixture");
await pricedDb.run("UPDATE entity_compute_devices SET next_at = NULL WHERE id = ?", pilotDevice);
const oldClientGrant = await pilotSync({ capabilities: ["fixed-board-input-v1"] });
check("a client without the pilot capability uses row sizing", grantIds(oldClientGrant)?.length === pricedIds.length,
  JSON.stringify(grantIds(oldClientGrant)));
await pricedDb.run("UPDATE entity_compute_devices SET next_at = NULL WHERE id = ?", pilotDevice);
await pricedDb.run("UPDATE state_compute_work SET lease_until = ?, leased_to = ? WHERE id IN (SELECT question FROM relation_task_consumers WHERE ref LIKE 'rcs-a|%' OR ref LIKE 'rcs-b|%' OR ref LIKE 'rcs-oversized|%')",
  new Date(Date.now() + 300_000).toISOString(), B);
const unpriced = await pilotSync();
check("an unpriced FIFO head falls back to legacy rows without skipping it",
  JSON.stringify(grantIds(unpriced)) === JSON.stringify(pricedIds.slice(3)), JSON.stringify(grantIds(unpriced)));

pricedEnv.WFSIM_RCS_PACK_PILOT = JSON.stringify({ ...policy, expires_at: new Date(Date.now() - 1000).toISOString() });
await pricedDb.run("UPDATE entity_compute_devices SET next_at = NULL WHERE id = ?", pilotDevice);
await pricedDb.run("UPDATE state_compute_work SET lease_until = NULL, leased_to = NULL, lease = NULL");
check("an expired pilot returns an unmeasured device to a bootstrap pack", grantIds(await pilotSync())?.length === DIALS.pack_first.default);

await pricedDb.run("UPDATE state_compute_work SET lease_until=NULL,leased_to=NULL,lease=NULL");
await pricedDb.run(`INSERT INTO record_candidate_answers(question,engine,device,owner,net,canon,result,work,at)
  SELECT id,'e1','prior-campus-device',?,'','ok','{}',1,? FROM state_compute_work WHERE state='open'`,pilotDevice,new Date().toISOString());
await pricedDb.run("UPDATE state_compute_scheduling SET zone=0 WHERE id=(SELECT question FROM relation_task_consumers WHERE ref LIKE 'rcs-a|%' LIMIT 1)");
await pricedDb.run(`UPDATE state_compute_scheduling s SET zone=1,zone_position=CASE WHEN d.ref LIKE 'rcs-b|%' THEN 9007199254740993 ELSE 9007199254740992 END
  FROM relation_task_consumers d WHERE d.question=s.id AND (d.ref LIKE 'rcs-b|%' OR d.ref LIKE 'rcs-oversized|%')`);
for (const proc of [0,1]) {
  await setDial(pricedEnv,"sync_proc",proc,"fixture");
  await pricedDb.run("UPDATE entity_compute_devices SET next_at=NULL WHERE id=?",pilotDevice);
  const waiting=await pilotSync();
  check("an exhausted witness gets the independent-verification reason on path "+proc,
    waiting.empty && waiting.wait_reason==="independent_witness" && !waiting.pack);
  const peer=await pilotSync({verifier:"7".repeat(24)});
  check("the client sees zone 00 only on the priority row on path "+proc,
    peer.pack?.tasks[0].identity==="rcs-a" && peer.pack.tasks[0].zone===0 && peer.pack.tasks.slice(1).every(t=>t.zone>0 && typeof t.dispatch_order==="string"));
  const exact = peer.pack.tasks.filter(t => t.zone === 1);
  check("adjacent 64-bit FIFO positions survive dispatch on path "+proc, exact.length === 2 &&
    exact[0].identity === "rcs-oversized" && exact[1].identity === "rcs-b" &&
    exact[1].dispatch_order === "01:0:" + (9007199254740993n + (1n << 63n)).toString().padStart(20,"0") + ":" + exact[1].question);
  check("an independent device receives labelled verification work on path "+proc,
    peer.pack?.tasks.length && peer.pack.tasks.every(t=>t.dispatch_phase==="verification"));
  await pricedDb.run("UPDATE entity_compute_devices SET next_at=NULL WHERE id=?","7".repeat(24));
  await pricedDb.run("UPDATE state_compute_work SET lease_until=NULL,leased_to=NULL,lease=NULL");
}

// At 300 RCS every 45 seconds a two-minute buffer holds 800 RCS.
// One retained 300 RCS lease leaves 500 RCS. Never skip an oversized head.
pricedEnv.WFSIM_RCS_PACK_PILOT = JSON.stringify({ ...policy, percent: 100, expires_at: new Date(Date.now()+60000).toISOString() });
forgetDials();
for (const proc of [0, 1]) {
  await setDial(pricedEnv, "sync_proc", proc, "fixture");
  const verifier = (proc ? "82" : "81").repeat(12);
  const clock = Date.now();
  for (const [id, age] of [["rcs-e", 45000], ["rcs-f", 0]]) {
    await pricedDb.run(`INSERT INTO record_candidate_answers(question,engine,device,owner,canon,result,work,at)
      SELECT question,'e1',?,?,'ok','{}',1,? FROM relation_task_consumers WHERE ref=?`,
      verifier, verifier, new Date(clock-age).toISOString(), id+"|standard_single_target|base");
  }
  const first = await pilotSync({ verifier });
  check("measured RCS throughput bounds the first grant on path " + proc,
    JSON.stringify(grantIds(first)) === '["rcs-a"]', JSON.stringify(grantIds(first)));
  const spare = await pilotSync({ verifier, held: [namedPack(first.pack)] });
  check("an oversized spare waits for the live buffer to drain on path " + proc,
    !spare.pack && spare.spare_deferred && spare.held[0].held, JSON.stringify(grantIds(spare)));
  await pricedDb.run("UPDATE state_compute_work SET lease_until=NULL,leased_to=NULL,lease=NULL");
}

console.log("\nworkflow optimize_report goes as work, never inside a board pack");
{
  const wfOpt = {
    question: "wf-opt-1", lease: "l-opt", verb: "optimize_report",
    request: { weapon: "mk1_furis", mode: "cycle" },
    demands: [{ producer: "build_workflow", ref: "wf-1|0", payload: { workflow: "wf-1", node: "0", node_kind: "optimize" } }],
  };
  check("packTaskOf refuses build_workflow optimize_report rows", packTaskOf(wfOpt) === null, JSON.stringify(packTaskOf(wfOpt)));
  const W = await testDb("library"), wEnv = { LIBRARY: W, ACCOUNTS, FACTORY_TOKEN: "ft",
    ASSETS: { fetch: async () => new Response(JSON.stringify({ engine: "e1", release: "r1" })) } };
  const dev = "9".repeat(24), nowIso = new Date().toISOString();
  await W.run("INSERT INTO entity_compute_devices (id, seen) VALUES (?, '2026-10-08')", dev);
  await W.run(`INSERT INTO entity_compute_specs (id, verb, request) VALUES ('wf-opt-q', 'optimize_report', '{"weapon":"mk1_furis","mode":"cycle"}')`);
  await W.run(`INSERT INTO entity_compute_tasks (id, computation, generation, created_at, reason) VALUES (1, 'wf-opt-q', 1, ?, 'request')`, nowIso);
  await W.run(`INSERT INTO state_compute_scheduling (id, verb, task_id, state, due_at, waits, opened_at, producer, zone, required_capability)
    VALUES ('wf-opt-q', 'optimize_report', 1, 'open', ?, 0, ?, 'build_workflow', 21, 'calculation-reports-v1')`, nowIso, nowIso);
  await W.run(`INSERT INTO relation_task_consumers (producer, ref, question, state, asked_at, due_at, payload, zone)
    VALUES ('build_workflow', 'wf-1|0', 'wf-opt-q', 'live', ?, ?, '{"workflow":"wf-1","node":"0","node_kind":"optimize"}', 21)`, nowIso, nowIso);
  await W.run(`INSERT INTO entity_weapon_builds (id, at, record) VALUES ('b-wf-1', '2026-10-08', '{"weapon":"mk1_furis"}')`);
  await W.run(`INSERT INTO entity_build_workflow_scopes (id, definition) VALUES ('sc-1', '{}')`);
  await W.run(`INSERT INTO entity_build_workflows (id, build_id, scope_key, kind, scope_id, source, created_at)
    VALUES ('wf-1', 'b-wf-1', 'sk-1', 'intake', 'sc-1', '{}', ?)`, nowIso);
  await W.run(`INSERT INTO state_build_workflows (id, build_id, scope_key, state, zone, due_at)
    VALUES ('wf-1', 'b-wf-1', 'sk-1', 'active', 21, ?)`, nowIso);
  await W.run(`INSERT INTO entity_build_workflow_expansions (id, workflow, plan, created_at) VALUES ('exp-1', 'wf-1', '{}', ?)`, nowIso);
  await W.run(`INSERT INTO state_build_workflow_nodes (workflow, id, expansion, definition, state, retry_at, queue_position, computation, task_id)
    VALUES ('wf-1', '0', 'exp-1', '{"kind":"optimize"}', 'queued', ?, 1, 'wf-opt-q', 1)`, nowIso);
  for (const proc of [0, 1]) {
    await setDial(wEnv, "sync_proc", proc, "fixture");
    await W.run("UPDATE entity_compute_devices SET next_at = NULL WHERE id = ?", dev);
    await W.run("UPDATE state_compute_scheduling SET lease = NULL, lease_until = NULL, leased_to = NULL WHERE id = 'wf-opt-q'");
    const r = await (await syncRoute(new Request("https://x/api/board/sync", {
      method: "POST", headers: { "cf-connecting-ip": "198.51.100.99" },
      body: JSON.stringify({ verifier: dev, engine: "e1", protocol: PROTOCOL, consent: YES, lanes: 4, want_ms: 600_000,
        capabilities: ["calculation-reports-v1", "fixed-board-input-v1"] }),
    }), wEnv, "/api/board/sync")).json();
    check("sync hands build_workflow optimize_report as work (not pack) on path " + proc,
      r.pack === null && r.work?.kind === "user_calculation" && r.work?.calculation === "optimization" && r.work?.question === "wf-opt-q",
      JSON.stringify({ pack: r.pack, work: r.work }));
  }
  await W.close();
}

console.log(failures ? `\n${failures} failed` : "\nprotocol 8 hands out by protocol 7's rules and holds a client to its time");
process.exit(failures ? 1 : 0);
