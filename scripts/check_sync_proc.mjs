// PROTOCOL 8'S SYNC AS ONE CALL (dial `sync_proc`, worker/pg/sync.sql
// `board_sync`) answers and writes what the worker's statements do: on random
// books, with answers settled in the request and queued for the settler alike,
// two databases are handed the same syncs in the same order — one through the
// procedure, one through the statements — and every reply and every table must
// match, leases named by the order they were first handed out. Then the ratchet:
// through the procedure a sync is at most two waits on a database — the call,
// and the accounts' read of the device's span — where the statements are many.
//   node scripts/check_sync_proc.mjs
import { syncRoute } from "../worker/sync.js";
import { boardTasksRoute } from "../worker/board_tasks.js";
import { facts } from "../worker/factory.js";
import { PICK_ROUNDS } from "../worker/tasks.js";
import { forgetDials } from "../worker/dials.js";
import { readFileSync } from "node:fs";
import { testDb } from "./pg/test_db.mjs";

let failures = 0;
const check = (what, ok, detail = "") => {
  console.log(`  ${ok ? "ok " : "FAIL"}  ${what}${ok || !detail ? "" : `   ${detail}`}`);
  if (!ok) failures++;
};

// ONE CLOCK, moved by the check, and dice that never change, so both paths see one world.
let T = Date.parse("2026-10-14T06:00:00.000Z");
Date.now = () => T;
Math.random = () => 0.5;
const iso = (t) => new Date(t).toISOString();
const rng = (seed) => () => {
  seed = (seed + 0x6d2b79f5) | 0;
  let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};

// THE FAIR TABLE, the same for both: one account over its share, so a short
// sync of its devices is handed nothing (worker/fair.js `throttled`, dice 0.5).
const TABLE = { acc1: { target: 0.2, share: 0.6, ratio: 3 }, acc2: { target: 0.5, share: 0.5, ratio: 1 }, "walk-ins": { target: 0.3, share: 0.3, ratio: 1 } };
globalThis.caches = { default: { match: async () => new Response(JSON.stringify(TABLE)), put: async () => {} } };
// THE ENGINE SERVED, an older one still accepted on all but one weapon, and one joining only.
const ASSETS = { fetch: async () => new Response(JSON.stringify({ engine: "e1", release: "r1", accepted: [
  { engine: "eg", until: "2027-01-01T00:00:00.000Z", changed: ["lex"] }, { engine: "ej", until: "2027-01-01T00:00:00.000Z", join: true }] })) };
const CALLS = { made: 0, js: 0 };
const DEVICES = ["a", "b", "c", "d", "e", "f"].map((x) => x.repeat(24));
const IPS = ["203.0.113.1", "203.0.113.1", "198.51.100.2", "192.0.2.3", "203.0.113.4", "198.51.100.5"];
const WEAPONS = ["braton_prime", "lex", "torid", "soma"];

async function world(proc, settle) {
  const L = await testDb("library"), A = await testDb("accounts");
  const env = { LIBRARY: L, ACCOUNTS: A, FACTORY_TOKEN: "ft", ASSETS };
  // EACH CALL COUNTED, and each one the procedure handed back to the worker (WS001).
  const prepare = L.prepare, counted = (s) => ({ ...s, bind: (...a) => counted(s.bind(...a)),
    first: () => { CALLS.made++; return s.first().catch((e) => { if (e && e.code === "WS001") CALLS.js++; throw e; }); } });
  L.prepare = (sql) => (/^CALL board_sync/.test(sql) ? counted(prepare(sql)) : prepare(sql));
  for (const [name, v] of [["board_admission", 1], ["sync_proc", proc], ["settle_async", settle]]) {
    await L.run("INSERT INTO state_factory_parameters (name, value, set_by, set_at) VALUES (?, ?, 'check', '2026-01-01T00:00:00.000Z')", name, v);
  }
  await A.run("INSERT INTO entity_accounts (id, created_at) VALUES ('acc1', '2026-01-01T00:00:00.000Z'), ('acc2', '2026-01-01T00:00:00.000Z')");
  await A.run(`INSERT INTO relation_account_compute_devices (verifier, account, claimed_at) VALUES (?, 'acc1', '2026-01-01'), (?, 'acc1', '2026-01-01'), (?, 'acc2', '2026-01-01')`,
    DEVICES[0], DEVICES[1], DEVICES[2]);
  // A DEVICE AN ACCOUNT HOLDS NOW, and one an account held once.
  await A.run(`INSERT INTO record_compute_device_ownership_intervals (verifier, account, from_hour, until_hour) VALUES (?, 'acc1', '2026-10-01T00', NULL),
    (?, 'acc2', '2026-10-01T00', '2026-10-14T03')`, DEVICES[0], DEVICES[2]);
  return { env, L };
}
const post = (env, route, path, body, ip = "") => route(new Request(`https://x${path}`, { method: "POST",
  headers: { authorization: "Bearer ft", ...(ip ? { "cf-connecting-ip": ip } : {}) }, body: JSON.stringify(body) }), env, path).then((r) => r.json());

/// THE SAME BOOKS IN EVERY WORLD: rows owed and asked, some waited on, one asked by a riven chat too.
async function books(w, rand, n, dead = 0) {
  const batch = "arrivals-2026-10-14";
  await w.L.run("INSERT INTO entity_compute_batches (id, at, why, total) VALUES (?, ?, 'test', 0)", batch, batch);
  const ids = [];
  for (let i = 0; i < n; i++) {
    const id = `b${String(i).padStart(3, "0")}`;
    ids.push(id);
    await w.L.run("INSERT INTO entity_weapon_builds (id, at, record) VALUES (?, '2026-10-14T00:00:00.000Z', ?)", id, JSON.stringify({ weapon: WEAPONS[i % 4], mods: [id] }));
    for (const ruler of ["standard_single_target", "aoe"]) {
      if (ruler === "aoe" && rand() < 0.5) continue;
      await w.L.run("INSERT INTO state_board_pending_work (batch, build_id, ruler, mode) VALUES (?, ?, ?, 'base')", batch, id, ruler);
    }
  }
  const rows = (await w.L.all("SELECT build_id, ruler, mode FROM state_board_pending_work ORDER BY build_id, ruler")).map((r) => ({ identity: r.build_id, ruler: r.ruler, mode: r.mode }));
  await post(w.env, boardTasksRoute, "/api/board/ask", { batch, rows });
  // …AND A THIRD OF THEM ASKED AGAIN BY A REFRESH: one question, two producers' demands.
  const again = "refresh-2026-10-14";
  await w.L.run("INSERT INTO entity_compute_batches (id, at, why, total) VALUES (?, ?, 'test', 0)", again, again);
  const some = rows.filter((_, i) => i % 3 === 0);
  for (const r of some) await w.L.run("INSERT INTO state_board_pending_work (batch, build_id, ruler, mode) VALUES (?, ?, ?, 'base')", again, r.identity, r.ruler);
  await post(w.env, boardTasksRoute, "/api/board/ask", { batch: again, rows: some });
  // …AND A FEW LEFT OPEN WITH EVERY DEMAND WITHDRAWN, which a pack must withdraw.
  await w.L.run("UPDATE relation_task_consumers SET state = 'withdrawn' WHERE ref IN (SELECT ref FROM relation_task_consumers ORDER BY ref LIMIT 3)");
  if (dead) await cancelHead(w, dead);
}
/// ORDERS CANCELLED AT THE HEAD: the queue rows of the first `n` open questions
/// in the order deleted, their demands and questions left as they were.
async function cancelHead(w, n) {
  await w.L.run(`DELETE FROM state_board_pending_work WHERE (build_id, ruler, mode) IN (SELECT d.payload::jsonb ->> 'identity', d.payload::jsonb ->> 'ruler',
      d.payload::jsonb ->> 'mode' FROM relation_task_consumers d WHERE d.state = 'live' AND d.question IN (SELECT id FROM state_compute_work WHERE state = 'open'
      ORDER BY waits DESC, due_at, id LIMIT ?))`, n);
}

const SORT = {
  state_compute_work: "id", relation_task_consumers: "producer, ref", record_candidate_answers: "id",
  state_pending_verifications: "question, engine, peer", entity_compute_devices: "id",
  record_hourly_work_requests: "verifier, hour", record_hourly_compute_totals: "verifier, hour",
  state_producer_compute_usage: "producer", record_engine_refusals: "question, device, engine",
  record_refusal_withdrawals: "question", state_board_measurement_selection: "identity, ruler, mode",
  state_board_pending_work: "batch, build_id, ruler, mode",
};
/// EVERY LEASE NAMED by the order this world first handed it out; the client
/// keeps the names, and each world is sent its own lease under each.
function namer() {
  const names = new Map(), raws = new Map();
  const name = (l) => {
    if (l == null) return l;
    if (!names.has(l)) { names.set(l, `L${names.size}`); raws.set(names.get(l), l); }
    return names.get(l);
  };
  const walk = (v, k) => (Array.isArray(v) ? v.map((x) => walk(x, k)) : v && typeof v === "object"
    ? Object.fromEntries(Object.entries(v).map(([key, x]) => [key, walk(x, key)])) : /^(lease|lease_prev|claim)$/.test(k || "") ? name(v) : v);
  const rawOf = (v, k) => (Array.isArray(v) ? v.map((x) => rawOf(x, k)) : v && typeof v === "object"
    ? Object.fromEntries(Object.entries(v).map(([key, x]) => [key, rawOf(x, key)])) : k === "lease" ? raws.get(v) ?? v : v);
  return Object.assign((v) => walk(v), { rawOf: (v) => rawOf(v) });
}
// AN ANSWER'S ID IS ITS PLACE, not its number: a call handed back to the worker
// used up the numbers it drew, as every rolled-back insert does.
const tables = async (w, name) => Object.fromEntries(await Promise.all(Object.entries(SORT).map(async ([t, by]) =>
  [t, name((await w.L.all(`SELECT * FROM ${t} ORDER BY ${by}`)).map(({ id, ...r }) => (t === "record_candidate_answers" ? r : { id, ...r })))])));
const firstDiff = (a, b, path = "") => {
  if (JSON.stringify(a) === JSON.stringify(b)) return null;
  if (a && b && typeof a === "object" && typeof b === "object") {
    for (const k of new Set([...Object.keys(a), ...Object.keys(b)])) {
      const d = firstDiff(a[k], b[k], `${path}.${k}`);
      if (d) return d;
    }
  }
  return `${path}: ${JSON.stringify(a)?.slice(0, 300)} ≠ ${JSON.stringify(b)?.slice(0, 300)}`;
};

/// ONE RUN: the same syncs to both worlds, compared reply by reply and table by table.
async function run(seed, settle, steps) {
  const rand = rng(seed), pick = (xs) => xs[Math.floor(rand() * xs.length)];
  T = Date.parse("2026-10-14T06:00:00.000Z");
  const worlds = [await world(0, settle), await world(1, settle)], names = [namer(), namer()];
  for (const w of worlds) await books(w, rng(seed), 24, 12);
  // A ROW SOMEONE WAITS ON goes alone; a row a riven chat asks too is judged in JS.
  for (const w of worlds) {
    await w.L.run("UPDATE state_compute_work SET waits = 1 WHERE id = (SELECT id FROM state_compute_work ORDER BY id OFFSET 3 LIMIT 1)");
    const q = (await w.L.get("SELECT id, due_at FROM state_compute_work ORDER BY id OFFSET 7 LIMIT 1"));
    await w.L.run("INSERT INTO relation_task_consumers (producer, ref, question, state, asked_at, due_at, waits, payload) VALUES ('chat', 'riv1', ?, 'live', ?, ?, 0, '{}')",
      q.id, iso(T), q.due_at);
    await w.L.run("UPDATE state_compute_work SET producer = 'chat' WHERE id = ?", q.id);
  }
  const clients = new Map(DEVICES.map((v) => [v, { packs: new Map(), sent: [], given: [] }]));
  let syncs = 0, packs = 0, results = 0, refused = 0, dropped = 0, stale = 0, early = 0, idle = 0, alone = 0;
  for (let step = 0; step < steps; step++) {
    // THE WORLD MOVES: time, a device let back early, a row the scorer measured, a settler pass.
    T += Math.floor(rand() * 240_000);
    const k = Math.floor(rand() * DEVICES.length), v = DEVICES[k], me = clients.get(v);
    if (rand() < 0.5) for (const w of worlds) await w.L.run("UPDATE entity_compute_devices SET next_at = NULL WHERE id = ?", v);
    if (rand() < 0.12) {
      const owed = await worlds[0].L.get("SELECT build_id, ruler FROM state_board_pending_work ORDER BY build_id, ruler OFFSET ? LIMIT 1", Math.floor(rand() * 10));
      if (owed) for (const w of worlds) await w.L.run("DELETE FROM state_board_pending_work WHERE build_id = ? AND ruler = ?", owed.build_id, owed.ruler);
    }
    if (settle && rand() < 0.3) for (const w of worlds) await facts().settleQueued(w.env, T);
    // WHAT THE CLIENT SAYS: results for some rows it holds, a refusal, the rest held, some forgotten.
    const body = { verifier: v, engine: rand() < 0.08 ? pick(["e0", "eg", "ej"]) : "e1", protocol: 8,
      consent: rand() < 0.95 ? { v: 1, at: "2026-10-08T08:00:00.000Z" } : null, lanes: 1 + Math.floor(rand() * 8),
      want_ms: rand() < 0.05 ? 0 : 60_000 + Math.floor(rand() * 600_000), ...(rand() < 0.7 ? { pace_ms: 500 + Math.floor(rand() * 4000) } : {}),
      ...(step % 2 ? { capabilities: ["queued-pack-v1"] } : {}),
      results: [], held: [], refused: [] };
    for (const [lease, rows] of me.packs) {
      const keep = [];
      for (const q of rows) {
        const r = rand();
        if (r < 0.45) body.results.push({ lease, question: q, score: rand() < 0.1 ? k + 0.5 : (parseInt(q.slice(0, 6), 16) % 1000) / 8, metric: "kpm",
          work: 1_000_000 + (parseInt(q.slice(6, 12), 16) % 1000), compute_ms: Math.floor(rand() * 3000), ...(rand() < 0.3 ? { counts: { fights: 3 } } : {}),
          ...(rand() < 0.3 ? { lanes: 2 } : {}) });
        else if (r < 0.48) body.refused.push({ lease, question: q, step: "order" });
        else if (r < 0.9) keep.push(q);
        // A ROW SENT AS DONE AND NAMED AS HELD TOO is renewed by neither path.
        if (r < 0.48 && rand() < 0.2) keep.push(q);
      }
      if (keep.length) body.held.push({ lease, rows: keep });
    }
    if (me.sent.length && rand() < 0.3) body.results.push(...me.sent.slice(-2));
    if (rand() < 0.1 && me.given.length) body.keep = { lease: me.given.at(-1).lease, question: me.given.at(-1).question };
    if (me.given.length) body.states = me.given.slice(-5).map((x) => x.question);
    if (rand() < 0.6) body.since = rand() < 0.5 ? "2026-10-14T00" : "yesterday";
    if (rand() < 0.2) body.idle = [{ hour: iso(T).slice(0, 13), asks: 2, failed: 1, lanes: 3 }];
    me.sent = body.results.slice();

    const replies = [];
    for (const [i, w] of worlds.entries()) {
      forgetDials();
      const got = await post(w.env, syncRoute, "/api/board/sync", names[i].rawOf(body), IPS[k]);
      replies.push(names[i](got));
    }
    syncs++;
    const diff = firstDiff(replies[0], replies[1]);
    if (diff) { check(`seed ${seed}, settle_async ${settle}: sync ${step} answers alike`, false, diff); return; }
    const r = replies[0];
    if (!r.ok) { check(`seed ${seed}: sync ${step} is answered`, false, JSON.stringify(r).slice(0, 300)); return; }
    // THE CLIENT LEARNS from the reply — held rows it lost, a new pack.
    for (const h of r.held || []) if (!h.held) for (const [l, rows] of me.packs) me.packs.set(l, rows.filter((q) => q !== h.question));
    const named = new Set(body.held.flatMap((h) => h.rows));
    for (const [l, rows] of me.packs) {
      const left = rows.filter((q) => named.has(q) && !(r.held || []).some((h) => h.question === q && !h.held));
      if (left.length) me.packs.set(l, left); else me.packs.delete(l);
    }
    if (r.pack) {
      me.packs.set(r.pack.lease, r.pack.tasks.map((t) => t.question));
      for (const t of r.pack.tasks) me.given.push({ lease: r.pack.lease, question: t.question });
      packs++;
    }
    results += (r.taken || []).length; dropped += (r.dropped || []).length; refused += body.refused.length;
    stale += r.stale ? 1 : 0; early += r.early ? 1 : 0; idle += !r.pack && !r.work ? 1 : 0; alone += r.work ? 1 : 0;
  }
  const [a, b] = [await tables(worlds[0], names[0]), await tables(worlds[1], names[1])];
  const diff = firstDiff(a, b);
  check(`seed ${seed}, settle_async ${settle}: ${syncs} syncs (${packs} packs, ${results} results taken, ${dropped} dropped, ${refused} refused, `
    + `${stale} stale, ${early} early, ${idle} without work) leave every table alike`, !diff, diff || "");
  return a;
}

console.log("the procedure and the statements, on random books");
for (const settle of [0, 1]) for (const seed of [11, 29, 47]) await run(seed, settle, 160);
check(`the runs went through the call (${CALLS.made}) and, where it needs JS, through the worker (${CALLS.js})`, CALLS.made > 500 && CALLS.js > 0);

// A SYNC BEHIND MANY CANCELLED ROWS is handed the pack it would have been
// handed with none cancelled, of live rows alone, on either path.
console.log("\ncancelled rows at the head");
for (const proc of [1, 0]) {
  const handed = async (dead) => {
    T = Date.parse("2026-10-15T06:00:00.000Z");
    forgetDials();
    const w = await world(proc, 1);
    await books(w, rng(5), 60);
    const owedNow = async () => new Set((await w.L.all("SELECT build_id, ruler, mode FROM state_board_pending_work")).map((r) => `${r.build_id}|${r.ruler}|${r.mode}`));
    const before = (await owedNow()).size;
    await cancelHead(w, dead);
    const owed = await owedNow();
    const r = await post(w.env, syncRoute, "/api/board/sync", { verifier: DEVICES[3], engine: "e1", protocol: 8,
      consent: { v: 1, at: "2026-10-08T08:00:00.000Z" }, lanes: 4, want_ms: 600_000, pace_ms: 60_000 }, IPS[3]);
    const tasks = r.pack ? r.pack.tasks : [];
    return { n: tasks.length, dead: tasks.filter((t) => !owed.has(`${t.identity}|${t.ruler}|${t.mode}`)).length, cancelled: before - owed.size };
  };
  const none = await handed(0), many = await handed(40);
  check(`${proc ? "through the procedure" : "through the statements"}, a sync behind ${many.cancelled} cancelled rows is handed a full pack (${many.n} of ${none.n}), none of them cancelled`,
    none.n > 0 && many.cancelled > 3 * none.n && many.n === none.n && many.dead === 0, JSON.stringify({ none, many }));
}

console.log("\nround trips");
async function measured(proc) {
  T = Date.parse("2026-10-15T06:00:00.000Z");
  forgetDials();
  const w = await world(proc, 1);
  await books(w, rng(5), 12);
  const v = DEVICES[3], body = { verifier: v, engine: "e1", protocol: 8, consent: { v: 1, at: "2026-10-08T08:00:00.000Z" }, lanes: 4, want_ms: 600_000, pace_ms: 60_000 };
  const waits = () => w.env.LIBRARY.cost.calls + w.env.ACCOUNTS.cost.calls;
  const beforeFirst = waits();
  const first = await post(w.env, syncRoute, "/api/board/sync", body, IPS[3]);
  const firstCalls = waits() - beforeFirst;
  const rows = first.pack.tasks.map((t) => t.question);
  const lease = (await w.L.get("SELECT lease FROM state_compute_work WHERE id = ?", rows[0])).lease;
  await w.L.run("UPDATE entity_compute_devices SET next_at = NULL WHERE id = ?", v);
  T += 30_000;
  const before = waits();
  const r = await post(w.env, syncRoute, "/api/board/sync", { ...body, since: "2026-10-15T00", states: rows.slice(0, 2),
    results: rows.slice(0, 3).map((q) => ({ lease, question: q, score: 1.5, metric: "kpm", work: 1_000_000, compute_ms: 900 })),
    held: [{ lease, rows: rows.slice(3) }] }, IPS[3]);
  return { firstCalls, calls: waits() - before, r };
}
const viaProc = await measured(1), viaStatements = await measured(0);
check(`through the procedure a sync with results, renewals, states and points is at most 2 waits on a database (${viaProc.calls})`,
  viaProc.calls <= 2 && viaProc.r.taken.length === 3 && !!viaProc.r.points && !!viaProc.r.pack,
  JSON.stringify({ ...viaProc.r, held: undefined, dials: undefined }).slice(0, 600));
check(`a first pack uses at most 11 statement-path waits (${viaStatements.firstCalls})`, viaStatements.firstCalls <= 11);
check(`a refill with results, states and points uses at most 14 statement-path waits (${viaStatements.calls})`,
  viaStatements.calls <= 14 && viaStatements.r.taken.length === 3 && !!viaStatements.r.points && !!viaStatements.r.pack);

const rolling = await world(1, 1);
await books(rolling, rng(41), 12);
const rollingPrepare = rolling.L.prepare;
rolling.L.prepare = (sql) => /^CALL board_sync/.test(sql) ? {
  bind(payload) {
    const body = JSON.parse(payload);
    delete body.pack.refill;
    return rollingPrepare(sql).bind(JSON.stringify(body));
  },
} : rollingPrepare(sql);
forgetDials();
const rollingReply = await post(rolling.env, syncRoute, "/api/board/sync", {
  verifier: DEVICES[3], engine: "e1", protocol: 8, lanes: 4, consent: { v: 1, at: iso(T) },
  held: [], results: [],
}, IPS[3]);
const rollingGate = await rolling.L.prepare("SELECT next_at FROM entity_compute_devices WHERE id = ?").bind(DEVICES[3]).first();
check("an older worker's pack parameters retain its floor gate during a SQL-first rollout",
  !!rollingReply.pack?.tasks.length && rollingGate?.next_at === iso(T + 60_000), JSON.stringify(rollingGate));

// PRODUCER_USE IS WRITTEN LAST (`board_sync`): nothing the steps reach, followed
// through every function of sync.sql they name, locks or writes it.
const SQL = readFileSync(new URL("../worker/pg/sync.sql", import.meta.url), "utf8");
const bodies = Object.fromEntries([...SQL.matchAll(/CREATE OR REPLACE (?:FUNCTION|PROCEDURE) (\w+)\([^$]*?\$\$([\s\S]*?)\$\$/g)]
  .map(([, name, body]) => [name, body]));
const reached = new Set(["board_sync_steps"]);
for (const name of reached) {
  for (const other of Object.keys(bodies)) if (other !== name && new RegExp(`\\b${other}\\(`).test(bodies[name])) reached.add(other);
}
const writers = [...reached].filter((n) => /UPDATE state_producer_compute_usage|producer_use[^;]*FOR UPDATE/.test(bodies[n]));
check(`a sync's steps (${reached.size} functions) neither lock nor write producer_use, which board_sync does last`,
  reached.size > 10 && writers.length === 0, writers.join(", "));
// …AND A PACK PICKS AS OFTEN THROUGH EITHER PATH (worker/tasks.js `PICK_ROUNDS`).
const rounds = /FOR v_round IN 1\.\.(\d+) LOOP/.exec(bodies.board_sync_steps || "");
check(`the procedure picks a pack at most PICK_ROUNDS (${PICK_ROUNDS}) times`, !!rounds && Number(rounds[1]) === PICK_ROUNDS, rounds ? rounds[0] : "no pick loop");

console.log(failures ? `\n${failures} failed` : "\nthe procedure answers and writes what the statements do, in one call");
process.exit(failures ? 1 : 0);
