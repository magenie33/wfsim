import { seedComputeWork,seedComputeWorkMany,replaceComputeResult } from "./pg/fixtures.mjs";
// THE FACT FACTORY'S TWO PROPERTIES (worker/tasks.js), on random books, with no
// network: LIVENESS — a witness is handed nothing only when nothing exists that
// it may answer, and otherwise the first eligible zone/FIFO entry — and
// TERMINATION — with honest, lying and non-deterministic witnesses answering at
// random, every question ends a fact or withdrawn once the official machines
// have had their turn. Then the cases that once failed in production, one each.
//   node scripts/check_tasks.mjs [trials=400]
import { factory, questionId, canon, nearAnswer } from "../worker/tasks.js";
import { placeholders } from "../worker/placeholders.js";
import { writeFileSync } from "node:fs";
import { testDb, testDbTiming } from "./pg/test_db.mjs";
import { factoryCases, factorySelection } from "./factory_shards.mjs";
import { officialSourceIndexCases, officialClaimGuardCases } from "./check_official_claims.mjs";
import {orderCutKeyCases} from './check_order_cut_keyed.mjs';

const selection = factorySelection(process.argv.slice(2));
const wanted = new Set(selection.cases.map(row => row.id)), known = new Set(factoryCases(selection.trials).map(row => row.id));
const completed = [], seen = new Set(), started = performance.now();
let failures = 0, checks = 0, finished = false;
const check = (what, ok, detail = "") => {
  checks++;
  console.log(`  ${ok ? "ok " : "FAIL"}  ${what}${ok || !detail ? "" : `   ${detail}`}`);
  if (!ok) failures++;
};
const TRIALS = selection.trials;
const runCase = async (id, run) => {
  if (!known.has(id)) throw Error(`unknown factory case: ${id}`);
  if (!wanted.has(id)) return;
  if (seen.has(id)) throw Error(`duplicate factory case: ${id}`);
  seen.add(id);
  const start = performance.now(), before = testDbTiming(), failed = failures, count = checks;
  const outcome = await run();
  const after = testDbTiming();
  completed.push({ id, ok: failures === failed && outcome !== false, checks: checks - count, ms: performance.now() - start,
    ...(after ? { phases: Object.fromEntries(Object.entries(after).map(([phase, value]) => [phase,
      { calls: value.calls - before[phase].calls, ms: value.ms - before[phase].ms }])) } : {}) });
};
if (selection.receipt) process.on("exit", code => {
  const { receipt, ...manifest } = selection;
  writeFileSync(receipt, JSON.stringify({ ...manifest, completed, failures, checks, ms: performance.now() - started,
    success: finished && code === 0 && failures === 0 && completed.length === wanted.size,
    timing: testDbTiming(), transaction_timing_includes_queries: true }, null, 2) + "\n");
});

// A seeded generator, so a failing trial can be run again by its number.
const rng = (seed) => () => {
  seed = (seed + 0x6D2B79F5) | 0;
  let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
const pick = (r, xs) => xs[Math.floor(r() * xs.length)];
const iso = (ms) => new Date(ms).toISOString();
const NOW = Date.parse("2026-10-10T12:00:00.000Z");

const VERBS = {
  simulate: { cap: 2, lease_ms: 30 * 60_000, pack: true, canon: (r, work) => canon({ score: r.score, work }), near: nearAnswer(["work"]) },
  optimize: { cap: 3, lease_ms: 15 * 60_000, canon: (r, work) => canon({ build: r.build, score: r.score, work }) },
};
const told = [];
const PRODUCERS = {
  p: { on_fact: async (env, d, fact) => { told.push({ ref: d.ref, canon: fact.canon }); } },
  q: { on_fact: async (env, d, fact) => { told.push({ ref: d.ref, canon: fact.canon }); } },
};

console.log("liveness: handed nothing only when nothing may be answered, else zone order and FIFO");
{
  let bad = 0, first = "", badPack = 0, firstPack = "";
  const trials = selection.cases.filter(row => row.family === "liveness");
  for (const { index: t, id, seed } of trials) {
    if (bad >= 3) break;
    await runCase(id, async () => {
      const priorProblems = bad + badPack;
      const r = rng(seed), db = await testDb("library"), env = { LIBRARY: db };
      const f = factory({ verbs: VERBS, producers: PRODUCERS, random: r });
      const engines = ["e1", "e0"], owners = ["o1", "o2", "o3", "o4"], nets = ["", "n1", "n2", "n3"];
      const devices = Array.from({ length: 6 }, (_, i) => ({ device: `d${i}`, owner: pick(r, owners), net: pick(r, nets) }));
      const n = 1 + Math.floor(r() * 14);
      const qs = [];
      for (let i = 0; i < n; i++) {
        const id = `q${i}`, verb = pick(r, ["simulate", "optimize"]);
        const state = pick(r, ["open", "open", "open", "fact", "withdrawn", "disputed", "spot", "nondeterministic"]);
        const lanes = r() < 0.4 ? [{ lanes: 8, after_ms: 0 }, { lanes: 4, after_ms: 10_000 }, { lanes: 1, after_ms: 120_000 }] : null;
        const opened = NOW - Math.floor(r() * 300_000), due = NOW + Math.floor((r() - 0.5) * 7_200_000);
        const leased = r() < 0.2 ? pick(r, [NOW + 60_000, NOW - 60_000]) : null;
        const waits = r() < 0.2 ? 1 : 0;
        await (async (fixtureDb,args)=>{await seedComputeWork(fixtureDb,{id:args[0],verb:args[1],request:"{}",state:args[2],due_at:args[3],opened_at:args[4],lanes:args[5],lease:args[6],lease_until:args[7],leased_to:args[8],waits:args[9]});})(db,[id,verb,state,iso(due),iso(opened),lanes && JSON.stringify(lanes),leased ? "l" : null,leased ? iso(leased) : null,leased ? "dx" : null,waits]);
        await db.run("INSERT INTO relation_task_consumers (producer, ref, question, state, asked_at, due_at) VALUES ('p', ?, ?, 'live', ?, ?)", id, id, iso(opened), iso(due));
        const answers = [];
        for (let k = Math.floor(r() * 3); k > 0; k--) {
          const w = pick(r, devices), a = { device: w.device, owner: w.owner, net: w.net, engine: pick(r, engines) };
          // ONE ANSWER per question, device and engine (`answers_once`): a repeat is no book the factory can hold.
          if (answers.some((b) => b.device === a.device && b.engine === a.engine)) continue;
          await db.run(`INSERT INTO record_candidate_answers (question, engine, device, owner, net, canon, result, work, at) VALUES (?, ?, ?, ?, ?, 'c', '{}', 1, ?)`, id, a.engine, a.device, a.owner, a.net, iso(NOW));
          answers.push(a);
        }
        const zone=pick(r,[0,1,3,99]);
        await db.run("UPDATE state_compute_scheduling SET zone=?,zone_position=? WHERE id=?",zone,i+1,id);
        qs.push({id,verb,state,lanes,opened,due,leased,answers,waits,zone,position:i+1});
      }
      const me = pick(r, devices), lanes = pick(r, [0, 1, 2, 4, 8]), before = r() < 0.3 ? NOW + Math.floor((r() - 0.5) * 3_600_000) : null;
      const siblings = devices.filter((d) => d.owner === me.owner).map((d) => d.device);
      // THE RULE, said again the slow way.
      const may = (q) => q.state === "open" && !(q.leased && q.leased > NOW)
        && (!q.lanes || q.answers.length > 0
          || lanes >= Math.min(...q.lanes.filter((x) => x.after_ms <= NOW - q.opened).map((x) => x.lanes)))
        && (before === null || q.due < before)
        && !q.answers.some((a) => a.engine === "e1" && (siblings.includes(a.device) || a.owner === me.owner || (me.net && a.net === me.net)));
      const eligible = qs.filter(may).sort((a, b) => a.zone-b.zone || Number(b.answers.some(x=>x.engine==="e1"))-Number(a.answers.some(x=>x.engine==="e1")) || a.position-b.position);
      const w = { device: me.device, owner: me.owner, siblings, net: me.net, lanes, before: before === null ? null : iso(before) };
      // A PACK, by the same rule: the first `size` it may answer of a packable
      // verb that nobody waits on — read before `next` leases one of them — those
      // another witness answered first, on whatever engine.
      const size = 1 + Math.floor(r() * 5);
      const packable = eligible.filter((q) => !q.waits && q.verb === "simulate");
      const packWant = packable.slice(0,size).map((q) => q.id);
      const pack = await f.nextPack(env, w, "e1", { n: size, lease_ms: 60_000, most: 1 }, NOW);
      const packGot = pack ? pack.questions.map((q) => q.question) : [];
      if (JSON.stringify(packGot) !== JSON.stringify(packWant)) { badPack++; firstPack ||= `trial ${t}: got ${packGot}, want ${packWant}`; }
      if (pack) await db.run("UPDATE state_compute_work SET lease = NULL, lease_until = NULL, leased_to = NULL WHERE lease = ?", pack.lease);
      const got = await f.next(env, { ...w, most: 99 }, "e1", NOW);
      const want = eligible[0] ? eligible[0].id : null;
      if ((got ? got.question : null) !== want) {
        bad++;
        first ||= `trial ${t}: got ${got && got.question}, want ${want}`;
      }
      await db.close();
      return bad + badPack === priorProblems;
    });
  }
  if (selection.group !== "regressions") {
    check(`${trials.length} random books: next() is exactly the first eligible question in order, or null when there is none`, !bad, first);
    check(`...and nextPack(n) exactly the first n of them a pack may carry — none someone waits on`, !badPack, firstPack);
  }
}

console.log("\ntermination: every question ends a fact or withdrawn");
{
  let bad = 0, first = "", liarsCredited = 0, refusedHonest = 0;
  const trials = selection.cases.filter(row => row.family === "termination");
  for (const { index: t, id, seed } of trials) {
    if (bad >= 3) break;
    await runCase(id, async () => {
      const priorProblems = bad + refusedHonest;
      const r = rng(seed), db = await testDb("library"), env = { LIBRARY: db };
      const disproved = [];
      const f = factory({ verbs: VERBS, producers: PRODUCERS, random: r, spot: 0.2, recheck: 0.3,
        on_disproved: async (_, a) => { disproved.push(a); } });
      // Each question's true answer, and whether it is deterministic at all.
      const truth = new Map(), odd = new Set();
      const n = 1 + Math.floor(r() * 10);
      for (let i = 0; i < n; i++) {
        const verb = pick(r, ["simulate", "optimize"]);
        const id = await f.demand(env, { producer: pick(r, ["p", "q"]), ref: `r${i}`, verb, request: { i },
          due_in_ms: Math.floor(r() * 3_600_000), lanes: r() < 0.3 ? [{ lanes: 8, after_ms: 0 }, { lanes: 1, after_ms: 120_000 }] : null }, "e1", NOW);
        truth.set(id, Math.floor(r() * 1000));
        if (r() < 0.15) odd.add(id);
      }
      const owners = ["o1", "o2", "o3", "o4", "o5"];
      const people = Array.from({ length: 8 }, (_, i) => ({ device: `d${i}`, owner: pick(r, owners), net: pick(r, ["", "n1", "n2", "n3", "n4"]),
        liar: r() < 0.2, lanes: pick(r, [1, 4, 8]) }));
      const answerFor = (w, q) => {
        const v = truth.get(q.question);
        const score = w.liar ? v + 1 : v;
        const work = odd.has(q.question) && !w.official ? 100 + Math.floor(r() * 1e6) : 100;
        return { result: { score, build: "b" }, work };
      };
      let now = NOW;
      for (let step = 0; step < 2000; step++) {
        now += 1000;
        // Mostly volunteers; past every deadline, the official machines too.
        const official = step > 200 && r() < 0.3;
        const w = official ? { device: "official", owner: "official", official: true } : pick(r, people);
        const siblings = official ? ["official"] : people.filter((p) => p.owner === w.owner).map((p) => p.device);
        const q = await f.next(env, { ...w, siblings, most: 1 }, "e1", now);
        if (!q) {
          const open = (await db.get("SELECT count(*) AS n FROM state_compute_work WHERE state NOT IN ('fact', 'withdrawn')")).n;
          if (!open) break;
          if (step > 200) now += 3_600_000; // time passes; deadlines go by
          continue;
        }
        const { result, work } = answerFor(w, q);
        await f.answer(env, w, { lease: q.lease, engine: "e1", result, work }, now);
      }
      const left = await db.all("SELECT id, state FROM state_compute_work WHERE state NOT IN ('fact', 'withdrawn')");
      if (left.length) { bad++; first ||= `trial ${t}: ${JSON.stringify(left)}`; }
      for (const a of await db.all("SELECT device, credited FROM record_candidate_answers WHERE credited = 1")) {
        if (people.find((p) => p.device === a.device && p.liar)) liarsCredited++;
      }
      for (const d of disproved) if (people.find((p) => p.device === d.device && !p.liar)) refusedHonest++;
      // Nobody is refused for a question that was not deterministic.
      for (const id of odd) {
        const s = await db.get("SELECT state FROM state_compute_work WHERE id = ?", id);
        if (s.state === "nondeterministic") { bad++; first ||= `trial ${t}: ${id} stayed nondeterministic`; }
      }
      await db.close();
      return bad + refusedHonest === priorProblems;
    });
  }
  if (selection.group !== "regressions") {
    check(`${trials.length} random populations: no question is left waiting`, !bad, first);
    check("an honest witness is never refused", refusedHonest === 0, `${refusedHonest} refusals of honest witnesses`);
    console.log(`  (liars credited by agreeing with each other before a spot check: ${liarsCredited} answers)`);
  }
}

console.log("\nthe cases that failed in production");
await runCase("fixed:answered-out", async () => {
  const db = await testDb("library"), env = { LIBRARY: db };
  const f = factory({ verbs: VERBS, producers: PRODUCERS, random: () => 1, on_disproved: async (_, a) => { throw new Error(`refused ${a.device}`); } });
  // A WINDOW FULL OF ANSWERED-OUT QUESTIONS: nine optimize questions
  // three different owners each answered, never agreeing, then one more.
  for (let i = 0; i < 9; i++) {
    const id = await f.demand(env, { producer: "p", ref: `full${i}`, verb: "optimize", request: { full: i }, due_in_ms: -1000 }, "e1", NOW);
    for (const [k, o] of ["x", "y", "z"].entries()) {
      const q = await f.next(env, { device: `${o}${i}`, owner: o, net: `n${o}` }, "e1", NOW);
      await f.answer(env, { device: `${o}${i}`, owner: o, net: `n${o}` }, { lease: q.lease, engine: "e1", result: { build: "b", score: 1 }, work: 100 + k }, NOW);
      void id;
    }
  }
  const late = await f.demand(env, { producer: "p", ref: "late", verb: "optimize", request: { late: 1 }, due_in_ms: 86_400_000 }, "e1", NOW);
  const g = await f.next(env, { device: "w1", owner: "w", net: "nw" }, "e1", NOW);
  check("nine answered-out questions ahead of it do not starve the tenth", g && g.question === late, JSON.stringify(g));
  const states = await db.all("SELECT state, count(*) AS n FROM state_compute_work WHERE request LIKE '%full%' GROUP BY state");
  check("...and three witnesses differing only in work is an engine fault, not three liars",
    states.length === 1 && states[0].state === "nondeterministic" && states[0].n === 9, JSON.stringify(states));
});
await runCase("fixed:shared-producers", async () => {
  const db = await testDb("library"), env = { LIBRARY: db };
  told.length = 0;
  const f = factory({ verbs: VERBS, producers: PRODUCERS, random: () => 1 });
  await db.exec("INSERT INTO entity_compute_devices (id, seen) VALUES ('a', 'x'), ('b', 'x')");
  // ONE COMPUTATION FOR TWO PRODUCERS: a survey shape and a chat asking the same.
  const one = await f.demand(env, { producer: "p", ref: "survey-shape", verb: "optimize", request: { riven: "x" }, due_in_ms: 86_400_000 }, "e1", NOW);
  const two = await f.demand(env, { producer: "q", ref: "chat-ask", verb: "optimize", request: { riven: "x" }, due_in_ms: 120_000 }, "e1", NOW);
  check("two producers asking one thing share one question", one === two && (await db.get("SELECT count(*) AS n FROM state_compute_work")).n === 1);
  check("...whose deadline is the earlier one", (await db.get("SELECT due_at FROM state_compute_work")).due_at === iso(NOW + 120_000));
  for (const w of [{ device: "a", owner: "oa", net: "na" }, { device: "b", owner: "ob", net: "nb" }]) {
    const q = await f.next(env, w, "e1", NOW);
    await f.answer(env, w, { lease: q.lease, engine: "e1", result: { build: "b", score: 5 }, work: 7 }, NOW);
  }
  check("...answered once, told to both", told.length === 2 && new Set(told.map((x) => x.ref)).size === 2, JSON.stringify(told));
  const work = (await db.get("SELECT sum(work) AS w FROM entity_compute_devices")).w;
  check("...and credited once: the work done, to each witness that did it", work === 14, String(work));
  told.length = 0;
  await f.demand(env, { producer: "p", ref: "asked-again", verb: "optimize", request: { riven: "x" }, due_in_ms: 1000 }, "e1", NOW);
  check("a question already a fact on the served engine is told at once, unfought", told.length === 1 && told[0].ref === "asked-again");
  await f.demand(env, { producer: "p", ref: "next-release", verb: "optimize", request: { riven: "x" }, due_in_ms: 1000 }, "e2", NOW);
  check("another deployment reuses the accepted fact", (await db.get("SELECT state FROM state_compute_work")).state === "fact");
  check("its execution provenance stays with the actual engine", (await db.get("SELECT fact_engine FROM state_compute_work")).fact_engine === "e1");
  check("a later deployment does not create another execution round", (await db.get("SELECT count(*) AS n FROM entity_compute_tasks")).n===1);

});
await runCase("fixed:withdrawn", async () => {
  const db = await testDb("library"), env = { LIBRARY: db };
  const f = factory({ verbs: VERBS, producers: PRODUCERS });
  await f.demand(env, { producer: "p", ref: "gone", verb: "simulate", request: { row: 1 }, due_in_ms: 1000 }, "e1", NOW);
  await f.withdraw(env, "p", "gone", NOW);
  check("a question nobody asks for any more is withdrawn and handed to nobody",
    (await db.get("SELECT state FROM state_compute_work")).state === "withdrawn" && (await f.next(env, { device: "a" }, "e1", NOW)) === null);
  const gone = { p: { ...PRODUCERS.p, still_wanted: async () => false } };
  const f2 = factory({ verbs: VERBS, producers: gone });
  await f2.demand(env, { producer: "p", ref: "settled-elsewhere", verb: "simulate", request: { row: 2 }, due_in_ms: 1000 }, "e1", NOW);
  check("...nor is one its producer no longer wants, found where it is picked",
    (await f2.next(env, { device: "a" }, "e1", NOW)) === null);
  const id = await questionId("simulate", { row: 2 });
  check("...which is withdrawn there", (await db.get("SELECT state FROM state_compute_work WHERE id = ?", id)).state === "withdrawn");
  // AN OPEN QUESTION WITH NO LIVE DEMAND — its demands withdrawn, the question
  // left open — heads the order: the pack that picks it withdraws it and is
  // handed the row behind it, rather than nothing for ever.
  await f.demand(env, { producer: "p", ref: "orphan", verb: "simulate", request: { row: 4 }, due_in_ms: 1000 }, "e1", NOW);
  await f.demand(env, { producer: "p", ref: "behind", verb: "simulate", request: { row: 5 }, due_in_ms: 2000 }, "e1", NOW);
  await db.run("UPDATE relation_task_consumers SET state = 'withdrawn' WHERE ref = 'orphan'");
  const orphan = await questionId("simulate", { row: 4 });
  const after = await f.nextPack(env, { device: "a" }, "e1", { n: 1, lease_ms: 60_000 }, NOW);
  // A FACT A PLAYER WAITED ON, its demand served, asked again by a sweep on a
  // new engine: the question opens again, and nobody waits on it.
  await f.demand(env, { producer: "p", ref: "waited", verb: "simulate", request: { row: 6 }, due_in_ms: 1000, waits: true }, "e1", NOW);
  const waited = await questionId("simulate", { row: 6 });
  await replaceComputeResult(db,waited,{state:'fact',canon:'{}',fact_engine:'e1',fact_at:iso(NOW)});
  await db.run("UPDATE relation_task_consumers SET state = 'served' WHERE ref = 'waited'");
  await f.demand(env, { producer: "p", ref: "swept", verb: "simulate", request: { row: 6 }, due_in_ms: 1000 }, "e2", NOW);
  const reopened = await db.get("SELECT state, waits FROM state_compute_work WHERE id = ?", waited);
  check("a deployment change keeps the accepted fact outside the execution queue",
    reopened.state === "fact", JSON.stringify(reopened));
  check("an open question no demand asks for any more is withdrawn by the pack that picks it, which is the row behind",
    (await db.get("SELECT state FROM state_compute_work WHERE id = ?", orphan)).state === "withdrawn"
      && after && after.questions.length === 1 && after.questions[0].demands[0].ref === "behind", JSON.stringify(after));
});
await runCase("fixed:cancelled-head", async () => {
  // ORDERS CANCELLED AT THE HEAD (`DELETE FROM queue`): three packs' worth of
  // board rows no longer owed, and orphans with every demand withdrawn, ahead
  // of the live rows. One ask withdraws what its picks find and is handed a
  // full pack of live rows; so is the official machines' claim.
  const { BOARD_PRODUCERS, calculationId } = await import("../worker/board_tasks.js");
  const db = await testDb("library"), env = { LIBRARY: db };
  const f = factory({ verbs: VERBS, producers: { ...PRODUCERS, ...BOARD_PRODUCERS } });
  const board = Object.keys(BOARD_PRODUCERS)[0], N = 5;
  await db.run("INSERT INTO entity_compute_batches (id, at, why, total) VALUES ('b', 'x', 'test', 0)");
  const row = (i) => ({ identity: `r${String(i).padStart(3, "0")}`, ruler: "sst", mode: "base" });
  const asks = [];
  for (let i = 0; i < 4 * N + 2 * N; i++) {
    const r = row(i);
    await db.run("INSERT INTO state_board_pending_work (batch, build_id, ruler, mode) VALUES ('b', ?, ?, ?)", r.identity, r.ruler, r.mode);
    asks.push({ producer: board, ref: calculationId(r.identity, r.ruler, r.mode), verb: "simulate", request: r, due_in_ms: 1000 + i, payload: r });
  }
  await f.demandAll(env, asks, "e1", NOW);
  await db.run("DELETE FROM state_board_pending_work WHERE build_id < ?", row(3 * N).identity);
  await db.run("UPDATE relation_task_consumers SET state = 'withdrawn' WHERE ref IN (SELECT ref FROM relation_task_consumers ORDER BY ref OFFSET ? LIMIT ?)", 3 * N, N);
  const live = asks.slice(4 * N, 5 * N).map((a) => a.ref);
  const p = await f.nextPack(env, { device: "a" }, "e1", { n: N, lease_ms: 60_000 }, NOW);
  const got = p ? p.questions.map((q) => q.demands[0].ref) : [];
  check("a pack asked behind four packs' worth of cancelled rows is a full pack of the live ones",
    JSON.stringify(got) === JSON.stringify(live), JSON.stringify(got));
  check("...and every dead row its picks found is withdrawn",
    (await db.get("SELECT count(*) AS n FROM state_compute_work WHERE state = 'withdrawn'")).n === 4 * N
      && (await db.get("SELECT count(*) AS n FROM relation_task_consumers WHERE state = 'live'")).n === 2 * N);
  // …THE PACK'S ROWS CANCELLED TOO, its lease run out: the official machines'
  // claim past its deadline picks past them to the rows still owed.
  await db.run("DELETE FROM state_board_pending_work WHERE build_id < ?", row(5 * N).identity);
  const claimed = await f.claim(env, { device: "official" }, { states: ["open"], max: N }, "e1", NOW + 3_600_000);
  const refs = claimed.map((t) => t.demands.map((x) => x.ref).join());
  check("the official machines' claim behind cancelled rows is the live ones, and the dead are withdrawn",
    JSON.stringify(refs) === JSON.stringify(asks.slice(5 * N).map((a) => a.ref))
      && (await db.get("SELECT count(*) AS n FROM state_compute_work WHERE state = 'withdrawn'")).n === 5 * N, JSON.stringify(refs));
});
await runCase("fixed:withdrawn-spot", async () => {
  const db = await testDb("library"), env = { LIBRARY: db };
  const f = factory({ verbs: VERBS, producers: PRODUCERS });
  const id = await f.demand(env, { producer: "p", ref: "spotted", verb: "simulate", request: { row: 3 }, due_in_ms: 1000 }, "e1", NOW);
  await replaceComputeResult(db,id,{state:'spot',canon:'{}',fact_engine:'e1',fact_at:iso(NOW)});
  await f.withdraw(env, "p", "spotted", NOW);
  const [t] = await f.claim(env, { device: "official" }, { states: ["spot"], max: 1 }, "e1", NOW);
  check("a spot nobody asks for any more is still claimed with its demand, so the official machines can settle it",
    t && t.question === id && t.demands.length === 1 && t.demands[0].ref === "spotted", JSON.stringify(t));
});

await runCase("fixed:batch-asks", async () => {
  const db = await testDb("library"), env = { LIBRARY: db };
  told.length = 0;
  const f = factory({ verbs: VERBS, producers: PRODUCERS, random: () => 1 });
  await db.exec("INSERT INTO entity_compute_devices (id, seen) VALUES ('a', 'x'), ('b', 'x')");
  // MANY ASKS AT ONCE ARE THE SAME AS EACH ALONE: past a chunk, one asked
  // twice, and one whose fact on the served engine stands is delivered at once.
  const known = await f.demand(env, { producer: "p", ref: "known", verb: "simulate", request: { n: 0 }, due_in_ms: 1000 }, "e1", NOW);
  for (const w of [{ device: "a", owner: "oa", net: "na" }, { device: "b", owner: "ob", net: "nb" }]) {
    const q = await f.next(env, w, "e1", NOW);
    await f.answer(env, w, { lease: q.lease, engine: "e1", result: { score: 2 }, work: 3 }, NOW);
  }
  told.length = 0;
  const asks = Array.from({ length: 120 }, (_, i) => ({ producer: "q", ref: `many${i}`, verb: "simulate", request: { n: i % 119 }, due_in_ms: 86_400_000 }));
  const ids = await f.demandAll(env, asks, "e1", NOW);
  check("a batch of asks is a demand each, past one chunk, and one request asked twice is one question",
    ids.length === 120 && ids[0] === known && (await db.get("SELECT count(*) AS n FROM relation_task_consumers WHERE producer = 'q'")).n === 120
      && (await db.get("SELECT count(*) AS n FROM state_compute_work")).n === 119);
  check("...and one whose fact on the served engine stands is told at once", told.some((t) => t.ref === "many0"), JSON.stringify(told));
});

await runCase("fixed:answer-held", async () => {
  const db = await testDb("library"), env = { LIBRARY: db };
  // AN ANSWERED QUESTION IS NOBODY ELSE'S UNTIL IT IS SETTLED: it heads every
  // order, so a lease freed before the fact was handed out and answered for nothing.
  let f, during = [];
  const probe = { on_answer: async () => { during.push(await f.next(env, { device: "c", owner: "oc", net: "nc" }, "e1", NOW)); },
    on_fact: async () => {} };
  f = factory({ verbs: VERBS, producers: { ...PRODUCERS, r: probe }, random: () => 1 });
  await f.demand(env, { producer: "r", ref: "head", verb: "simulate", request: { n: 7 }, due_in_ms: 1000 }, "e1", NOW);
  for (const w of [{ device: "a", owner: "oa", net: "na" }, { device: "b", owner: "ob", net: "nb" }]) {
    const q = await f.next(env, w, "e1", NOW);
    if (q) await f.answer(env, w, { lease: q.lease, engine: "e1", result: { score: 2 }, work: 3 }, NOW);
  }
  check("a question being answered is handed to nobody else until it is settled", during.length === 2 && during.every((x) => x === null),
    JSON.stringify(during.map((x) => x && x.question)));
  check("...and is free once it is", (await db.get("SELECT count(*) AS n FROM state_compute_work WHERE lease IS NOT NULL")).n === 0);
});

await runCase("fixed:owner-claim", async () => {
  const db = await testDb("library"), env = { LIBRARY: db };
  // A BROWSER CLAIMED BY AN OWNER AFTER IT TOOK A QUESTION answers as that
  // owner's second: the same answer twice from one owner is no dispute.
  const f = factory({ verbs: VERBS, producers: PRODUCERS, random: () => 1 });
  const id = await f.demand(env, { producer: "p", ref: "claimed", verb: "simulate", request: { n: 8 }, due_in_ms: 1000 }, "e1", NOW);
  const a = { device: "a", owner: "oa", net: "na" }, d = { device: "d", owner: "d", net: "nd" };
  const qa = await f.next(env, a, "e1", NOW);
  await f.answer(env, a, { lease: qa.lease, engine: "e1", result: { score: 2 }, work: 3 }, NOW);
  const qd = await f.next(env, d, "e1", NOW);
  await f.answer(env, { ...d, owner: "oa" }, { lease: qd.lease, engine: "e1", result: { score: 2 }, work: 3 }, NOW);
  check("one owner's two answers fill no cap, and the question stays open for a second witness",
    (await db.get("SELECT state FROM state_compute_work WHERE id = ?", id)).state === "open");
});

console.log("\npacks");
await runCase("fixed:pack-equivalence", async () => {
  // A PACK'S ANSWERS TOGETHER ARE THE SAME AS EACH ALONE: two witnesses answer
  // the same rows — agreeing on some, not on others — once by packs and once one
  // by one; every state, fact and credit comes out equal.
  const run = async (packed) => {
    const db = await testDb("library"), env = { LIBRARY: db };
    told.length = 0;
    const f = factory({ verbs: VERBS, producers: PRODUCERS, random: () => 1 });
    await db.exec("INSERT INTO entity_compute_devices (id, seen) VALUES ('a', 'x'), ('b', 'x')");
    for (let i = 0; i < 9; i++) await f.demand(env, { producer: "p", ref: `row${i}`, verb: "simulate", request: { row: i }, due_in_ms: 1000 + i }, "e1", NOW);
    for (const w of [{ device: "a", owner: "oa", net: "na" }, { device: "b", owner: "ob", net: "nb" }]) {
      const score = async (q) => (w.device === "b" && JSON.parse((await db.get("SELECT request FROM state_compute_work WHERE id = ?", q)).request).row % 3 === 0 ? 2 : 1);
      if (packed) {
        // …SENT IN TWO PARTS, as a page sends them every half minute.
        const pack = await f.nextPack(env, w, "e1", { n: 9, lease_ms: 60_000 }, NOW);
        const rows = [];
        for (const q of pack.questions) rows.push({ question: q.question, result: { score: await score(q.question) }, work: 5 });
        await f.answerPack(env, w, { lease: pack.lease, engine: "e1", answers: rows.slice(0, 4) }, NOW);
        await f.answerPack(env, w, { lease: pack.lease, engine: "e1", answers: rows.slice(4), done: true }, NOW);
      } else {
        for (let q; (q = await f.next(env, w, "e1", NOW));) await f.answer(env, w, { lease: q.lease, engine: "e1", result: { score: await score(q.question) }, work: 5 }, NOW);
      }
    }
    return JSON.stringify({
      questions: await db.all("SELECT id, state, canon, lease FROM state_compute_work ORDER BY id"),
      paid: await db.all("SELECT id, work, agreed FROM entity_compute_devices ORDER BY id"),
      hours: await db.all("SELECT verifier, tasks, work FROM record_hourly_compute_totals ORDER BY verifier"),
      told: [...told].sort((x, y) => (x.ref < y.ref ? -1 : 1)),
    });
  };
  const alone = await run(false), together = await run(true);
  check("a pack's answers together make every state, fact and credit that each alone makes", alone === together, `${alone}\n  ${together}`);
  check("...three disputes and six facts among them", (JSON.parse(together).questions.filter((q) => q.state === "disputed").length === 3)
    && JSON.parse(together).questions.filter((q) => q.state === "fact").length === 6);
});
await runCase("fixed:settlement-race", async () => {
  // TWO WITNESSES SETTLING ONE QUESTION AT THE SAME MOMENT pay once: both read
  // the two agreeing answers before either writes.
  const db = await testDb("library"), env = { LIBRARY: db };
  const f = factory({ verbs: VERBS, producers: PRODUCERS, random: () => 1 });
  await db.exec("INSERT INTO entity_compute_devices (id, seen) VALUES ('a', 'x'), ('b', 'x')");
  const id = await f.demand(env, { producer: "p", ref: "race", verb: "simulate", request: { race: 1 }, due_in_ms: 1000 }, "e1", NOW);
  for (const [d, o] of [["a", "oa"], ["b", "ob"]]) {
    await db.run(`INSERT INTO record_candidate_answers (question, engine, device, owner, net, canon, result, work, at) VALUES (?, 'e1', ?, ?, ?, ?, '{"score":1}', 5, ?)`, id, d, o, `n${d}`, canon({ score: 1, work: 5 }), iso(NOW));
  }
  told.length = 0;
  await Promise.all([f.settle(env, id, "e1", NOW), f.settle(env, id, "e1", NOW)]);
  const paid = await db.get("SELECT sum(work) AS w, sum(agreed) AS n FROM entity_compute_devices");
  check("two settlings of one question at once credit each witness once", paid.w === 10 && paid.n === 2, JSON.stringify(paid));
  check("concurrent settlement selects one immutable output and records one selection",
    (await db.get("SELECT count(*) AS n FROM entity_compute_results")).n===1
    && (await db.get("SELECT count(*) AS n FROM record_compute_result_selections WHERE result_id IS NOT NULL")).n===1);
});
await runCase("fixed:correction-during-settlement", async () => {
  const db=await testDb("library"),env={LIBRARY:db};
  const f=factory({verbs:VERBS,producers:PRODUCERS,random:()=>1});
  await db.exec("INSERT INTO entity_compute_devices(id,seen) VALUES('a','x'),('b','x')");
  const id=await f.demand(env,{producer:'p',ref:'correction-race',verb:'simulate',request:{correction:1},due_in_ms:1000},'e1',NOW);
  const first=(await db.get("SELECT task_id FROM state_compute_work WHERE id=?",id)).task_id;
  await db.run("INSERT INTO record_candidate_answers(question,engine,device,owner,net,canon,result,work,at) VALUES(?,'e1','a','a','a',?,'{}',5,?)",id,canon({score:1,work:5}),iso(NOW));
  const witness={device:'b',owner:'b',net:'b'},held=await f.next(env,witness,'e1',NOW);
  let changed=false;
  const batch=db.batch.bind(db);
  env.LIBRARY={...db,batch:async statements=>{
    if(!changed && statements.some(statement=>/compute_accept_result\(/.test(statement.sql))) {
      changed=true;
      await db.run("SELECT compute_open_task(?1::text,'correction','e1',?2::text,true)",id,iso(NOW+1));
      await db.run("UPDATE state_compute_work SET lease='new-round',leased_to='b',leased_at=?,lease_until=? WHERE id=?",iso(NOW+1),iso(NOW+600000),id);
    }
    return batch(statements);
  }};
  await f.answer(env,witness,{lease:held.lease,engine:'e1',result:{score:1},work:5},NOW);
  const current=await db.get("SELECT * FROM state_compute_work WHERE id=?",id);
  check("correction during settlement replans from its new round without accepting old evidence",changed && current.task_id!==first && current.state==='open'
    && (await db.get("SELECT count(*) AS n FROM entity_compute_results")).n===0
    && (await db.get("SELECT count(*) AS n FROM state_compute_candidate_answers")).n===0);
  check("an older answer cannot release its device's new-round lease or pay retired evidence",current.lease==='new-round'
    && (await db.get("SELECT sum(work) AS n FROM entity_compute_devices")).n===0);
  await db.close();
});

console.log("\nthe watchdog");
await runCase("fixed:watchdog-stall", async () => {
  // A STALL: a survey's shapes overdue, volunteers at work on
  // other things, and not one answer to any shape for over an hour.
  const db = await testDb("library"), env = { LIBRARY: db };
  const f = factory({ verbs: VERBS, producers: PRODUCERS });
  const later = NOW + 3_600_000;
  await db.run("INSERT INTO entity_compute_devices (id, seen, last_at) VALUES ('busy', 'x', ?)", iso(later - 60_000));
  await f.demand(env, { producer: "p", ref: "shape", verb: "optimize", request: { shape: 1 }, due_in_ms: 1000 }, "e1", NOW);
  await f.demand(env, { producer: "q", ref: "row", verb: "simulate", request: { row: 1 }, due_in_ms: 10 * 3_600_000 }, "e1", NOW);
  const found = await f.audit(env, later);
  check("a kind whose overdue questions got no answer in half an hour, while witnesses worked, is a stall",
    found.length === 1 && found[0].kind === "stalled:p", JSON.stringify(found));
  await db.run("UPDATE state_compute_work SET lease = 'l', leased_to = 'slow', leased_at = ?, lease_until = ? WHERE verb = 'optimize'", iso(later - 40 * 60_000), iso(later + 4 * 60_000));
  check("...but not while a page computes one and renews it", !(await f.audit(env, later)).some((x) => x.kind === "stalled:p"));
  const pastCeiling = later + 2 * 3_600_000 - 40 * 60_000 + 60_000;
  await db.run("UPDATE entity_compute_devices SET last_at = ? WHERE id = 'busy'", iso(pastCeiling - 60_000));
  check("...and is one again once it is held past the ceiling", (await f.audit(env, pastCeiling)).some((x) => x.kind === "stalled:p"));
  await db.run("UPDATE entity_compute_devices SET last_at = ? WHERE id = 'busy'", iso(later - 60_000));
  await db.run("UPDATE state_compute_work SET lease = NULL, leased_to = NULL, leased_at = NULL, lease_until = NULL");
  const q = await f.next(env, { device: "busy", owner: "o", net: "n" }, "e1", later - 5 * 60_000);
  await f.answer(env, { device: "busy", owner: "o", net: "n" }, { lease: q.lease, engine: "e1", result: { build: "b", score: 1 }, work: 1 }, later - 5 * 60_000);
  check("...and one answer to it is not", !(await f.audit(env, later)).some((x) => x.kind === "stalled:p"));
  check("a healthy factory has nothing to say", (await f.audit(env, later)).length === 0, JSON.stringify(await f.audit(env, later)));
  await db.run("UPDATE state_compute_work SET state = 'disputed', opened_at = ?", iso(NOW - 2 * 3_600_000));
  check("a spot opened long ago, its last answer minutes old, is not unsettled",
    (await f.audit(env, later)).find((x) => x.kind === "unsettled")?.questions === 1, JSON.stringify(await f.audit(env, later)));
  check("a dispute nobody settled in two hours since its last answer is said",
    (await f.audit(env, later + 2 * 3_600_000)).find((x) => x.kind === "unsettled")?.questions === 2);
  // SAID ONCE, then again only once it has stood six hours.
  const sent = [];
  const { watchdog } = await import("../worker/factory.js");
  const tell = { LIBRARY: db, CLOUD: { fetch: async (r) => { sent.push(await r.json()); return new Response('{"ok":true}'); } } };
  const said = async () => (await db.all("SELECT cause, said FROM record_monitor_findings ORDER BY at")).filter((x) => x.cause === "unsettled");
  await watchdog(tell, later);
  await watchdog(tell, later + 600_000);
  check("the watchdog writes a round down, then nothing within the hour", (await said()).length === 1 && /unsettled/.test((await said())[0].said), JSON.stringify(await said()));
  check("...and sends nobody anything", sent.length === 0, JSON.stringify(sent));
  const round = await watchdog(tell, later + 3_600_000);
  check("...and the next round once the hour is up", (await said()).length === 2);
  const latest = await db.all("SELECT cause FROM record_monitor_findings WHERE at = (SELECT max(at) FROM record_monitor_findings)");
  check("...a round is every finding, under one instant", latest.length === round.length && round.length > 0, JSON.stringify(latest));
  await watchdog(tell, later + 40 * 24 * 3_600_000);
  check("...each saying kept thirty days", (await said()).length === 1, JSON.stringify(await said()));
});
await runCase("fixed:overdue", async () => {
  // A BACKLOG PAST DUE: one question four hours late is said, one an hour late is not.
  const db = await testDb("library"), env = { LIBRARY: db };
  const f = factory({ verbs: VERBS, producers: PRODUCERS });
  await f.demand(env, { producer: "q", ref: "late", verb: "simulate", request: { late: 1 }, due_in_ms: 0 }, "e1", NOW);
  check("a question an hour past due is a queue, not said", !(await f.audit(env, NOW + 3_600_000)).some((x) => x.kind === "overdue"));
  const late = (await f.audit(env, NOW + 4 * 3_600_000)).find((x) => x.kind === "overdue");
  check("...one four hours past due is said, by its kind", late && late.questions === 1 && late.producers[0].producer === "q", JSON.stringify(late));
  await f.demandAll(env, Array.from({ length: 1002 }, (_, i) => ({ producer: 'q', ref: 'late-' + i,
    verb: 'simulate', request: { late: i }, due_in_ms: 10 })), 'e1', NOW);
  const bounded = (await f.audit(env, NOW + 4 * 3_600_000)).find(x => x.kind === 'overdue');
  check('a large overdue queue is a bounded lower bound, not a full inventory', bounded.questions === 1001 && bounded.at_least, JSON.stringify(bounded));
  const { watchdogText } = await import('../worker/watchdog_say.js');
  check('a bounded overdue observation says at least and limits its age claim', watchdogText(bounded, NOW).includes('至少 1001')
    && watchdogText(bounded, NOW).includes('本次检查中'));
});
await runCase("fixed:disagreeing", async () => {
  // CLIENTS DISAGREEING with the hour's facts on the served engine are said, by
  // whose; a few disagreeing answers among many are not.
  const db = await testDb("library"), env = { LIBRARY: db };
  const f = factory({ verbs: VERBS, producers: PRODUCERS });
  const fact = canon({ score: 1, work: 5 }), other = canon({ score: 1, work: 4 });
  let k = 0;
  const put = async (n, owner, c) => {
    for (let i = 0; i < n; i++, k++) {
      await (async (fixtureDb,args)=>{await seedComputeWork(fixtureDb,{id:args[0],verb:"simulate",request:"{}",state:"fact",due_at:args[1],opened_at:args[2],canon:args[3]});})(db,[`f${k}`,iso(NOW),iso(NOW),fact]);
      await db.run("INSERT INTO record_candidate_answers (question, engine, device, owner, net, canon, result, work, at) VALUES (?, 'e1', ?, ?, '', ?, '{}', 5, ?)", `f${k}`, `${owner}-d`, owner, c, iso(NOW - 60_000));
    }
  };
  await put(500, "fine", fact); await put(10, "fine", other);
  check("a few disagreeing answers among many are not said", !(await f.audit(env, NOW, "e1")).some((x) => x.kind === "disagreeing"));
  await put(40, "odd", other);
  const d = (await f.audit(env, NOW, "e1")).find((x) => x.kind === "disagreeing");
  check("...a client disagreeing with the hour's facts is said, it first",
    d && d.differ === 50 && d.owners[0].owner === "odd" && d.owners[0].differ === 40, JSON.stringify(d));
  check("...on the served engine only", !(await f.audit(env, NOW, "e2")).some((x) => x.kind === "disagreeing"));
  check("...and only within the hour", !(await f.audit(env, NOW + 2 * 3_600_000, "e1")).some((x) => x.kind === "disagreeing"));
});
await runCase("fixed:cells-filling", async () => {
  // A SCENE STILL FILLING is said with its progress, and nothing once it is full.
  const db = await testDb("library");
  const { watchdog } = await import("../worker/factory.js");
  const env = { LIBRARY: db };
  await db.exec(`INSERT INTO entity_compute_batches (id, at, why, total) VALUES ('b', 'x', 'test', 2);
    INSERT INTO state_board_pending_work (batch, build_id, ruler, mode) VALUES ('b', 'x1', 'sst__sp200', 'base'), ('b', 'x2', 'sst__sp200', 'base'), ('b', 'x3', 'sst', 'base');
    INSERT INTO state_board_measurement_selection (identity, ruler, mode, measured_by, score, metric, cost_seconds, started_at, finished_at)
      VALUES ('x0', 'sst__sp200', 'base', 'v', 1, 'kpm', 0, 'x', '${iso(NOW - 7 * 3_600_000)}');`);
  const found = (await watchdog(env, NOW)).find((x) => x.kind === "cells_filling");
  const said = (await db.all("SELECT said FROM record_monitor_findings")).map((x) => x.said);
  check("a scene still filling is said: measured and owed, per cell ruler",
    found && JSON.stringify(found.cells) === JSON.stringify([{ ruler: "sst__sp200", measured: 1, recent: 0, recent_hours: 6, paced: 1, pace_hours: 24, owed: 2 }])
      && said.some((x) => /cells_filling/.test(x)), JSON.stringify(found));
  check("...and a cell that measured nothing in six hours is said as needing someone",
    said.some((x) => x.includes("🔴 要处理") && x.includes("sst · sp200")), JSON.stringify(said));
  const { watchdogText } = await import("../worker/watchdog_say.js");
  const moving = watchdogText({ kind: "cells_filling", cells: [{ ruler: "sst__sp200", measured: 30, recent: 12, recent_hours: 6, paced: 48, pace_hours: 24, owed: 60 }] }, NOW);
  check("...a cell that is moving is progress, with its pace and time left over the day's pace",
    moving.includes("🟢 进度") && moving.includes("30/90") && moving.includes("+12/6h") && moving.includes("约 30 小时"), moving);
  check("every finding the audit makes has its own words, none the fallback",
    ["stalled:p", "nondeterministic", "unsettled", "overdue", "disagreeing"].every((kind) => !watchdogText({ kind, producer: "p", questions: 1,
      oldest_due: iso(NOW), witnesses_active: 1, producers: [{ producer: "p", questions: 1, oldest_due: iso(NOW) }],
      engine: "e", answers: 10, differ: 5, owners: [{ owner: "o", answers: 10, differ: 5, devices: 1 }] }, NOW).includes("没有这一类的说明")));
  await db.exec("DELETE FROM state_board_pending_work WHERE ruler = 'sst__sp200'");
  check("...and nothing once it is full", !(await watchdog(env, NOW + 7 * 3_600_000)).some((x) => x.kind === "cells_filling"));
});

console.log("\na score a few ULP off, its work equal, is unpaid but never refused");
await runCase("fixed:ulp", async () => {
  const db = await testDb("library"), env = { LIBRARY: db }, refused = [];
  const f = factory({ verbs: VERBS, producers: PRODUCERS, random: () => 1, on_disproved: async (_, a) => { refused.push(a.device); } });
  const S = 6.785217593620141;
  for (const [ref, off] of [["ulp", { score: 6.785217593620138, work: 100 }], ["work", { score: S, work: 101 }], ["far", { score: S * (1 + 1e-9), work: 100 }]]) {
    const id = await f.demand(env, { producer: "p", ref, verb: "simulate", request: { ref }, due_in_ms: 3_600_000 }, "e1", NOW);
    for (const [who, r] of [[`a-${ref}`, { score: S, work: 100 }], [`b-${ref}`, off]]) {
      const w = { device: who, owner: who, net: `n${who}` };
      const q = await f.next(env, w, "e1", NOW);
      await f.answer(env, w, { lease: q.lease, engine: "e1", result: { score: r.score }, work: r.work }, NOW);
    }
    await f.answerOfficial(env, { device: "official", owner: "official" }, { question: id, engine: "e1", result: { score: S }, work: 100 }, NOW);
  }
  check("an ULP off with equal work is not refused", !refused.includes("b-ulp"), JSON.stringify(refused));
  check("...nor paid", !(await db.get("SELECT credited FROM record_candidate_answers WHERE device = 'b-ulp'")).credited);
  check("...while a score further off is refused", refused.includes("b-far"), JSON.stringify(refused));
  check("the official score with other work agrees, never refused and paid the official work",
    !refused.includes("b-work") && (await db.get("SELECT sum(work) AS w FROM record_hourly_compute_totals WHERE verifier = 'b-work'")).w === 100,
    JSON.stringify({ refused, v: await db.get("SELECT sum(work) AS w FROM record_hourly_compute_totals WHERE verifier = 'b-work'") }));
});
await runCase("fixed:next-engine", async () => {
  // A DISPUTE OF ONE RELEASE SETTLED ON THE NEXT, whose work is in other units.
  const db = await testDb("library"), env = { LIBRARY: db }, refused = [];
  const f = factory({ verbs: VERBS, producers: PRODUCERS, random: () => 1, on_disproved: async (_, a) => { refused.push(a.device); } });
  const S = 6.785217593620141;
  const id = await f.demand(env, { producer: "p", ref: "release", verb: "simulate", request: { ref: "release" }, due_in_ms: 3_600_000 }, "e1", NOW);
  for (const [who, score] of [["a-rel", S], ["b-rel", 6.785217593620138]]) {
    const w = { device: who, owner: who, net: `n${who}` };
    const q = await f.next(env, w, "e1", NOW);
    await f.answer(env, w, { lease: q.lease, engine: "e1", result: { score }, work: 100 }, NOW);
  }
  await f.answerOfficial(env, { device: "official", owner: "official" }, { question: id, engine: "e2", result: { score: S }, work: 140 }, NOW);
  check("a dispute settled on the next engine pays whoever gave its score, its work in the old units",
    !!(await db.get("SELECT credited FROM record_candidate_answers WHERE device = 'a-rel'")).credited
    && (await db.get("SELECT odd FROM state_compute_work WHERE id = ?", id)).odd === 0 && !refused.length,
    JSON.stringify({ refused, q: await db.get("SELECT state, odd FROM state_compute_work WHERE id = ?", id) }));
  // A dispute on an older engine settled on a newer engine whose score moved has
  // zero same-engine volunteers, so it is an engine change rather than nondeterminism.
  const idMoved = await f.demand(env, { producer: "p", ref: "release-moved", verb: "simulate", request: { ref: "release-moved" }, due_in_ms: 3_600_000 }, "e1", NOW);
  for (const [who, score] of [["a-mov", S], ["b-mov", 6.785217593620138]]) {
    const w = { device: who, owner: who, net: `n${who}` };
    const q = await f.next(env, w, "e1", NOW);
    await f.answer(env, w, { lease: q.lease, engine: "e1", result: { score }, work: 100 }, NOW);
  }
  await f.answerOfficial(env, { device: "official", owner: "official" }, { question: idMoved, engine: "e2", result: { score: S + 1 }, work: 140 }, NOW);
  check("an older-engine dispute settled on a moved newer engine is not marked nondeterministic",
    !(await db.get("SELECT credited FROM record_candidate_answers WHERE device = 'a-mov'")).credited
    && !(await db.get("SELECT credited FROM record_candidate_answers WHERE device = 'b-mov'")).credited
    && (await db.get("SELECT odd FROM state_compute_work WHERE id = ?", idMoved)).odd === 0 && !refused.length,
    JSON.stringify({ refused, q: await db.get("SELECT state, odd FROM state_compute_work WHERE id = ?", idMoved) }));
  // A same-engine dispute where the official answer matches nobody stays odd and refuses nobody.
  const idOdd = await f.demand(env, { producer: "p", ref: "same-engine-odd", verb: "simulate", request: { ref: "same-engine-odd" }, due_in_ms: 3_600_000 }, "e2", NOW);
  for (const [who, score] of [["a-odd", S], ["b-odd", S + 2]]) {
    const w = { device: who, owner: who, net: `n${who}` };
    const q = await f.next(env, w, "e2", NOW);
    await f.answer(env, w, { lease: q.lease, engine: "e2", result: { score }, work: 140 }, NOW);
  }
  await f.answerOfficial(env, { device: "official", owner: "official" }, { question: idOdd, engine: "e2", result: { score: S + 1 }, work: 140 }, NOW);
  check("a same-engine dispute where official agrees with nobody stays nondeterministic and refuses nobody",
    (await db.get("SELECT odd FROM state_compute_work WHERE id = ?", idOdd)).odd === 1 && !refused.length,
    JSON.stringify({ refused, q: await db.get("SELECT state, odd FROM state_compute_work WHERE id = ?", idOdd) }));
});

console.log("\nan official answer without work witnesses the score alone");
await runCase("fixed:official-score-only", async () => {
  const db = await testDb("library"), env = { LIBRARY: db }, refused = [];
  const f = factory({ verbs: VERBS, producers: PRODUCERS, random: () => 1, on_disproved: async (_, a) => { refused.push(a.device); } });
  const S = 3.25, OFF = { device: "official", owner: "official" };
  const state = async (id) => (await db.get("SELECT state FROM state_compute_work WHERE id = ?", id)).state;
  const paid = async (who) => !!(await db.get("SELECT credited FROM record_candidate_answers WHERE device = ?", who)).credited;
  const ask = async (ref) => f.demand(env, { producer: "p", ref, verb: "simulate", request: { ref }, due_in_ms: 3_600_000 }, "e1", NOW);
  const volunteer = async (who, work) => {
    const w = { device: who, owner: who, net: `n${who}` };
    const q = await f.next(env, w, "e1", NOW);
    await f.answer(env, w, { lease: q.lease, engine: "e1", result: { score: S }, work }, NOW);
  };
  const alone = await ask("alone");
  check("with nobody else's answer it is the fact", await f.answerOfficial(env, OFF, { question: alone, engine: "e1", result: { score: S }, work: null }, NOW) === "fact");
  const owed = await ask("owed");
  await volunteer("v-right", 100);
  check("a volunteer who gave its score is owed a check of the work: spot",
    await f.answerOfficial(env, OFF, { question: owed, engine: "e1", result: { score: S }, work: null }, NOW) === "spot" && !(await paid("v-right")));
  await f.answerOfficial(env, OFF, { question: owed, engine: "e1", result: { score: S }, work: 100 }, NOW);
  check("...and the witness that counts work then pays them", (await state(owed)) === "fact" && (await paid("v-right")));
  const lied = await ask("lied");
  await volunteer("v-lied", 999);
  await f.answerOfficial(env, OFF, { question: lied, engine: "e1", result: { score: S }, work: null }, NOW);
  await f.answerOfficial(env, OFF, { question: lied, engine: "e1", result: { score: S }, work: 100 }, NOW);
  check("...and one whose work it disproves is paid the official work, never refused", !refused.includes("v-lied") && (await paid("v-lied")),
    JSON.stringify(refused));
});

console.log("\na recheck: one more independent volunteer before a fact");
await runCase("fixed:recheck", async () => {
  const db = await testDb("library"), env = { LIBRARY: db };
  let roll = 0;
  const f = factory({ verbs: VERBS, producers: PRODUCERS, spot: 0, recheck: 0.5, random: () => roll, on_disproved: async () => {} });
  const ask = async (ref, due = 3_600_000) => f.demand(env, { producer: "p", ref, verb: "simulate", request: { ref }, due_in_ms: due }, "e1", NOW);
  const row = (id) => db.get("SELECT * FROM state_compute_work WHERE id = ?", id);
  const paid = async (id) => (await db.all("SELECT device FROM record_candidate_answers WHERE question = ? AND credited = 1 ORDER BY device", id)).map((a) => a.device).join();
  const delivered = (ref) => told.filter((x) => x.ref === ref).length;
  const who = (device, owner = device, net = `n${device}`, siblings = [device]) => ({ device, owner, net, siblings });
  const volunteer = async (w, score, at = NOW) => {
    const q = await f.next(env, w, "e1", at);
    if (!q) return null;
    await f.answer(env, w, { lease: q.lease, engine: "e1", result: { score }, work: 100 }, at);
    return q.question;
  };
  const agreed = await ask("agreed");
  await volunteer(who("r1"), 7);
  await volunteer(who("r2"), 7);
  check("two agreeing on a row the roll picks leave it open, needing a third, nobody credited and nothing delivered",
    (await row(agreed)).state === "open" && (await row(agreed)).needs === 3 && (await paid(agreed)) === "" && !delivered("agreed"), JSON.stringify(await row(agreed)));
  await f.settle(env, agreed, "e1", NOW);
  check("...and settled again before a third comes, it is still open, not a dispute", (await row(agreed)).state === "open", JSON.stringify(await row(agreed)));
  check("...and no device, owner or network of either is the third",
    !(await f.next(env, who("r1-alt", "r1", "nother", ["r1-alt", "r1"]), "e1", NOW))
      && !(await f.next(env, who("r3", "r3", "nr2"), "e1", NOW)));
  roll = 0.9;
  const p = await f.nextPack(env, who("r4"), "e1", { n: 5, lease_ms: 60_000 }, NOW);
  await f.answerPack(env, who("r4"), { lease: p.lease, engine: "e1", answers: [{ question: agreed, result: { score: 7 }, work: 100 }], done: true }, NOW);
  check("a third agreeing, from a pack, makes it a fact: all three credited once, delivered once",
    (await row(agreed)).state === "fact" && (await paid(agreed)) === "r1,r2,r4" && delivered("agreed") === 1
      && (await db.get("SELECT count(*) AS n FROM record_candidate_answers WHERE credited = 1")).n === 3, `${JSON.stringify(await row(agreed))} ${await paid(agreed)}`);
  roll = 0;
  const lied = await ask("lied");
  await volunteer(who("l1"), 5);
  await volunteer(who("l2"), 5);
  await volunteer(who("l3"), 6);
  check("a third who differs makes a dispute, nobody credited", (await row(lied)).state === "disputed" && (await paid(lied)) === "", JSON.stringify(await row(lied)));
  const late = await ask("late", 1000);
  await volunteer(who("t1"), 9);
  await volunteer(who("t2"), 9);
  roll = 0.9;
  const claimed = await f.claim(env, { device: "official" }, { states: ["open"], max: 5 }, "e1", NOW + 2000);
  await f.answerOfficial(env, { device: "official", owner: "official" }, { question: late, engine: "e1", result: { score: 9 }, work: 100 }, NOW + 2000);
  check("a rechecked row past its deadline is the official machines', and they credit the two who agreed",
    claimed.some((t) => t.question === late) && (await row(late)).needs === 3 && (await row(late)).state === "fact" && (await paid(late)) === "t1,t2",
    `${JSON.stringify(await row(late))} ${await paid(late)}`);
});

console.log("\nan engine whose code moved joins the served one by its result, and is handed only what one leads");
await runCase("fixed:join-engine", async () => {
  const db = await testDb("library"), env = { LIBRARY: db };
  const f = factory({ verbs: VERBS, producers: PRODUCERS, random: () => 1 });
  const who = (device, net = `n-${device}`) => ({ device, owner: device, siblings: [device], net });
  const ask = (ref) => f.demand(env, { producer: "p", ref, verb: "simulate", request: { ref }, due_in_ms: 3_600_000 }, "e1", NOW);
  const send = async (w, engine, id, score, work) => {
    const join = engine !== "e1";
    const p = await f.nextPack(env, w, engine, { n: 9, lease_ms: 60_000, join: join ? "e1" : null }, NOW);
    const held = p ? p.questions.map((x) => x.question) : [];
    if (p && held.includes(id)) await f.answerPack(env, w, { lease: p.lease, engine, served: join ? "e1" : null, join,
      answers: [{ question: id, result: { score }, work }], done: true }, NOW);
    else if (p) await f.answerPack(env, w, { lease: p.lease, engine, answers: [], done: true }, NOW);
    return held;
  };
  const state = async (id) => (await db.get("SELECT state FROM state_compute_work WHERE id = ?", id)).state;
  const lone = await ask("lone"), led = await ask("led");
  check("a join device is handed no row a served answer does not lead", (await send(who("j1"), "e0", lone, 4, 70)).length === 0);
  await send(who("s1"), "e1", led, 4, 100);
  const held = await send(who("j2"), "e0", led, 4, 70);
  check("...and handed the one it does, its equal result with other work makes it a fact, both credited",
    held.join() === led && (await state(led)) === "fact"
      && (await db.get("SELECT count(*) AS n FROM record_candidate_answers WHERE question = ? AND credited = 1", led)).n === 2, `${held} ${await state(led)}`);
  const mine = await ask("mine");
  await send(who("s2", "shared"), "e1", mine, 5, 100);
  check("...never one led by its own network", !(await send(who("j3", "shared"), "e0", mine, 5, 70)).includes(mine));
  const differs = await ask("differs");
  await send(who("s3"), "e1", differs, 6, 100);
  await send(who("j4"), "e0", differs, 7, 100);
  check("...and a different result does not join, whatever its work", (await state(differs)) === "open");
  await db.close();
  await checkJoinPlan();
});

console.log("\nfair share between producers: the one that has used least, by compute, earliest deadline inside it");
await runCase("fixed:fair-share", async () => {
  const db = await testDb("library"), env = { LIBRARY: db };
  const f = factory({ verbs: VERBS, producers: { ...PRODUCERS, r: PRODUCERS.p }, random: () => 1 });
  let k = 0;
  const who = () => { k++; return { device: `f${k}`, owner: `f${k}`, siblings: [`f${k}`], net: `fn${k}`, lanes: 8 }; };
  const ask = (producer, ref, due, extra = {}) => f.demand(env, { producer, ref, verb: "simulate", request: { ref }, due_in_ms: due, ...extra }, "e1", NOW);
  // p's rows are all due before any of q's: the plain order hands p every one first.
  for (let i = 0; i < 6; i++) await ask("p", `p${i}`, 60_000 + i);
  for (let i = 0; i < 6; i++) await ask("q", `q${i}`, 3_600_000 + i);
  const use = async (p, used, ms) => db.run("UPDATE state_producer_compute_usage SET used = ?, answer_ms = ? WHERE producer = ?", used, ms, p);
  await use("p", 0, 1000); await use("q", 0, 1000);
  const order = async (n) => { const out = []; for (let i = 0; i < n; i++) { const t = await f.next(env, who(), "e1", NOW); out.push(t && t.demands[0].producer); } return out.join(""); };
  check("one zone retains admission order across producers", (await order(4)) === "pppp");
  await use("p", 0, 3000); await use("q", 0, 1000);
  check("usage accounting does not reorder a zone", (await order(4)) === "ppqq");
  const waited = await ask("q", "waited", 7_200_000, { waits: true,zone:0 });
  await use("q", 1e9, 1000);
  const t = await f.next(env, who(), "e1", NOW);
  check("a question somebody waits on goes first, whatever its producer has used", t && t.question === waited);
  await ask("r", "r0", 7_200_000);
  const { used: least } = await db.get("SELECT min(used) AS used FROM state_producer_compute_usage WHERE producer IN ('p', 'q')");
  check("a producer never seen starts at the least any has used", (await db.get("SELECT used FROM state_producer_compute_usage WHERE producer = 'r'")).used === least);
  await db.run("UPDATE state_compute_work SET state = 'withdrawn' WHERE producer = 'r'");
  await db.run("UPDATE state_producer_compute_usage SET used = 0 WHERE producer = 'r'");
  await f.liftIdle(env);
  check("...and one with nothing open is lifted to it, so it never comes back with a share banked",
    (await db.get("SELECT used FROM state_producer_compute_usage WHERE producer = 'r'")).used === (await db.get("SELECT min(used) AS used FROM state_producer_compute_usage WHERE producer IN ('p', 'q')")).used);
  await use("p", 0, 0);
  await db.run("UPDATE state_compute_work SET lease=NULL,lease_until=NULL,leased_to=NULL");
  const w = who(), pk = await f.nextPack(env, w, "e1", { n: 9, lease_ms: 60_000, producer: "p" }, NOW);
  check("a pack holds one producer's rows", pk && pk.questions.every((x) => x.demands.every((d) => d.producer === "p")), JSON.stringify(pk && pk.questions.map((x) => x.demands[0].producer)));
  await f.answerPack(env, w, { lease: pk.lease, engine: "e1", answers: pk.questions.slice(0, 2).map((x) => ({ question: x.question, result: { score: 1 }, work: 1, compute_ms: 600 })), done: true }, NOW);
  check("...and its answers' fights are its producer's mean, the first ones whole",
    Math.abs((await db.get("SELECT answer_ms FROM state_producer_compute_usage WHERE producer = 'p'")).answer_ms - 600) < 1e-9);
  await (async (fixtureDb,args)=>{await seedComputeWork(fixtureDb,{id:"stray",verb:"simulate",request:"{}",state:"open",due_at:args[0],opened_at:args[1],producer:"nobody"});})(db,[iso(NOW - 1),iso(NOW)]);
  await db.run("INSERT INTO relation_task_consumers (producer, ref, question, state, asked_at, due_at) VALUES ('p', 'stray', 'stray', 'live', ?, ?)", iso(NOW), iso(NOW - 1));
  await db.run("UPDATE state_compute_work SET state = 'withdrawn' WHERE id <> 'stray'");
  const stray = await f.next(env, who(), "e1", NOW);
  check("a question whose producer has no row is still handed out", stray && stray.question === "stray");
});

console.log("\nrefusals paused");
await runCase("fixed:refusals-paused", async () => {
  const db = await testDb("library"), env = { LIBRARY: db }, refused = [];
  const f = factory({ verbs: VERBS, producers: PRODUCERS, random: () => 1, refusing: false, on_disproved: async (_, a) => { refused.push(a.device); } });
  const id = await f.demand(env, { producer: "p", ref: "paused", verb: "simulate", request: { ref: "paused" }, due_in_ms: 3_600_000 }, "e1", NOW);
  for (const [who, score] of [["p-right", 2], ["p-wrong", 3]]) {
    const w = { device: who, owner: who, net: `n${who}` };
    const q = await f.next(env, w, "e1", NOW);
    await f.answer(env, w, { lease: q.lease, engine: "e1", result: { score }, work: 100 }, NOW);
  }
  await f.answerOfficial(env, { device: "official", owner: "official" }, { question: id, engine: "e1", result: { score: 2 }, work: 100 }, NOW);
  check("with refusals paused a disproved client is unpaid and not refused, the agreeing one paid",
    !refused.length && !(await db.get("SELECT credited FROM record_candidate_answers WHERE device = 'p-wrong'")).credited
    && !!(await db.get("SELECT credited FROM record_candidate_answers WHERE device = 'p-right'")).credited, JSON.stringify(refused));
});


console.log("\na fact whose asker was never told is told again");
await runCase("fixed:redeliver", async () => {
  const db = await testDb("library"), env = { LIBRARY: db };
  const f = factory({ verbs: VERBS, producers: PRODUCERS, random: () => 1 });
  const old = new Date(NOW - 3_600_000).toISOString();
  await db.run("INSERT INTO state_factory_progress (name, through) VALUES ('redeliver', ?)", old);
  await (async (fixtureDb,args)=>{await seedComputeWork(fixtureDb,{id:"lost",verb:"simulate",request:"{}",state:"fact",due_at:args[0],opened_at:args[1],canon:"{\"score\":1,\"work\":1}",fact_engine:"e1",fact_at:args[2]});})(db,[old,old,old]);
  await db.run(`INSERT INTO relation_task_consumers (producer, ref, question, state, asked_at, due_at) VALUES ('p', 'lost-ref', 'lost', 'live', ?, ?)`, old, old);
  const before = told.length;
  const n = await f.redeliver(env, NOW);
  check("a settled question with a live demand is delivered by the sweep", n === 1 && told.slice(before).some((t) => t.ref === "lost-ref")
    && (await db.get("SELECT state FROM relation_task_consumers WHERE ref = 'lost-ref'")).state === "served", JSON.stringify({ n, told: told.slice(before) }));
  check("...and once delivered it is not told again", (await f.redeliver(env, NOW)) === 0);
});

console.log("\nthe sweep reads only the facts formed since it last ran, and holds at one it could not tell");
await runCase("fixed:redeliver-cursor", async () => {
  const db = await testDb("library"), env = { LIBRARY: db };
  let fail = true;
  const f = factory({ verbs: VERBS, random: () => 1, producers: {
    flaky: { on_fact: async () => { if (fail) throw new Error("busy"); } },
    p: PRODUCERS.p } });
  const at = (m) => new Date(NOW - m * 60_000).toISOString();
  await db.run("INSERT INTO state_factory_progress (name, through) VALUES ('redeliver', ?)", at(60));
  const fact = async (id, m, producer) => {
    await (async (fixtureDb,args)=>{await seedComputeWork(fixtureDb,{id:args[0],verb:"simulate",request:"{}",state:"fact",due_at:args[1],opened_at:args[2],canon:"{\"score\":1,\"work\":1}",fact_engine:"e1",fact_at:args[3]});})(db,[id,at(m),at(m),at(m)]);
    await db.run(`INSERT INTO relation_task_consumers (producer, ref, question, state, asked_at, due_at) VALUES (?, ?, ?, 'live', ?, ?)`, producer, `${id}-ref`, id, at(m), at(m));
  };
  await fact("f-flaky", 50, "flaky");
  await fact("f-after", 40, "p");
  check("a fact it could not tell stops none behind it", (await f.redeliver(env, NOW)) === 1);
  check("...and holds the cursor at that fact", (await db.get("SELECT through FROM state_factory_progress WHERE name = 'redeliver'")).through === at(50));
  fail = false;
  check("...so the next run tells it", (await f.redeliver(env, NOW + 60_000)) === 1
    && (await db.get("SELECT state FROM relation_task_consumers WHERE ref = 'f-flaky-ref'")).state === "served");
  // A FACT FORMED BEFORE WHERE THE CURSOR NOW STANDS is not read again.
  await fact("f-behind", 45, "p");
  check("a run reads only from its cursor on", (await f.redeliver(env, NOW + 120_000)) === 0
    && (await db.get("SELECT state FROM relation_task_consumers WHERE ref = 'f-behind-ref'")).state === "live");
});

console.log("\na fact's witnesses never paid are paid, and a late answer never");
await runCase("fixed:unpaid-witnesses", async () => {
  const db = await testDb("library"), env = { LIBRARY: db };
  const f = factory({ verbs: VERBS, producers: PRODUCERS, random: () => 1 });
  const t = (m) => new Date(NOW - m * 60_000).toISOString();
  await (async (fixtureDb,args)=>{await seedComputeWork(fixtureDb,{id:"unpaid",verb:"simulate",request:"{}",state:"fact",due_at:args[0],opened_at:args[1],canon:"c",fact_engine:"e1",fact_at:args[2]});})(db,[t(90),t(90),t(60)]);
  for (const [dev, at, canon] of [["w1", t(70), "c"], ["w2", t(65), "c"], ["late", t(50), "c"], ["wrong", t(66), "x"]]) {
    await db.run("INSERT INTO entity_compute_devices (id, seen) VALUES (?, '2026-10-01')", dev);
    await db.run(`INSERT INTO record_candidate_answers (question, engine, device, owner, net, official, canon, result, work, compute_ms, at, credited, void)
      VALUES ('unpaid', 'e1', ?, ?, ?, 0, ?, '{}', 100, 1, ?, 0, 0)`, dev, dev, dev, canon, at);
  }
  const n = await f.repay(env, NOW);
  const paid = (await db.all("SELECT device FROM record_candidate_answers WHERE credited = 1 ORDER BY device")).map((r) => r.device);
  check("the witnesses of a fact left unpaid are paid, the late answer and the disagreeing one not", n === 2 && paid.join() === "w1,w2"
    && (await db.get("SELECT work FROM entity_compute_devices WHERE id = 'w1'")).work === 100, JSON.stringify({ n, paid }));
  check("...and paid once", (await f.repay(env, NOW)) === 0);
});

console.log("\nan answer its owner was already paid for never holds a place in the sweep");
await runCase("fixed:already-paid", async () => {
  const db = await testDb("library"), env = { LIBRARY: db };
  const f = factory({ verbs: VERBS, producers: PRODUCERS, random: () => 1 });
  const t = (m) => new Date(NOW - m * 60_000).toISOString();
  // THE OLDER FACT is settled and paid: o1's second device is no witness, and
  // never will be. THE NEWER ONE still owes both of its witnesses.
  for (const [id, fact] of [["covered", t(120)], ["owed", t(60)]]) {
    await (async (fixtureDb,args)=>{await seedComputeWork(fixtureDb,{id:args[0],verb:"simulate",request:"{}",state:"fact",due_at:args[1],opened_at:args[2],canon:"c",fact_engine:"e1",fact_at:args[3]});})(db,[id,fact,fact,fact]);
  }
  for (const [q, dev, owner, at, credited] of [["covered", "a1", "o1", t(130), 1], ["covered", "a2", "o2", t(125), 1],
    ["covered", "a3", "o1", t(124), 0], ["owed", "b1", "o3", t(70), 0], ["owed", "b2", "o4", t(65), 0]]) {
    await db.run("INSERT INTO entity_compute_devices (id, seen) VALUES (?, '2026-10-01') ON CONFLICT DO NOTHING", dev);
    await db.run(`INSERT INTO record_candidate_answers (question, engine, device, owner, net, official, canon, result, work, compute_ms, at, credited, void)
      VALUES (?, 'e1', ?, ?, ?, 0, 'c', '{}', 100, 1, ?, ?, 0)`, q, dev, owner, dev, at, credited);
  }
  const n = await f.repay(env, NOW, 1);
  check("a sweep of one pays the fact still owed, behind one whose leftover answer is its owner's second, never paid",
    n === 2 && Number((await db.get("SELECT credited FROM record_candidate_answers WHERE device = 'a3'")).credited) !== 1
    && (await db.get("SELECT work FROM entity_compute_devices WHERE id = 'a3'")).work === 0, JSON.stringify({ n }));
});

console.log("\nan agreeing answer outside the witnesses is marked covered, and read no more");
await runCase("fixed:covered-answer", async () => {
  const db = await testDb("library"), env = { LIBRARY: db };
  const f = factory({ verbs: VERBS, producers: PRODUCERS, random: () => 1 });
  const t = (m) => new Date(NOW - m * 60_000).toISOString();
  await (async (fixtureDb,args)=>{await seedComputeWork(fixtureDb,{id:"twice",verb:"simulate",request:"{}",state:"fact",due_at:args[0],opened_at:args[1],canon:"c",fact_engine:"e1",fact_at:args[2]});})(db,[t(90),t(90),t(60)]);
  // c3 IS c1's OWNER AGAIN, after it: no witness while c1 is one.
  for (const [dev, owner, at] of [["c1", "o1", t(70)], ["c2", "o2", t(68)], ["c3", "o1", t(66)]]) {
    await db.run("INSERT INTO entity_compute_devices (id, seen) VALUES (?, '2026-10-01')", dev);
    await db.run(`INSERT INTO record_candidate_answers (question, engine, device, owner, net, official, canon, result, work, compute_ms, at, credited, void)
      VALUES ('twice', 'e1', ?, ?, ?, 0, 'c', '{}', 100, 1, ?, 0, 0)`, dev, owner, dev, at);
  }
  const n = await f.repay(env, NOW);
  const state = Object.fromEntries((await db.all("SELECT device, credited FROM record_candidate_answers")).map((r) => [r.device, Number(r.credited)]));
  check("the witnesses are paid (1) and the owner's second answer is covered (2)", n === 2 && state.c1 === 1 && state.c2 === 1 && state.c3 === 2,
    JSON.stringify({ n, state }));
  check("...and no sweep reads it again", (await f.repay(env, NOW)) === 0
    && Number((await db.get("SELECT credited FROM record_candidate_answers WHERE device = 'c3'")).credited) === 2
    && (await db.get("SELECT work FROM entity_compute_devices WHERE id = 'c3'")).work === 0);
});

console.log("\nthe repay reads the facts from its cursor on, an hour of them a call");
await runCase("fixed:repay-cursor", async () => {
  const db = await testDb("library"), env = { LIBRARY: db };
  const f = factory({ verbs: VERBS, producers: PRODUCERS, random: () => 1 });
  const t = (m) => new Date(NOW - m * 60_000).toISOString();
  const owe = async (id, m) => {
    await (async (fixtureDb,args)=>{await seedComputeWork(fixtureDb,{id:args[0],verb:"simulate",request:"{}",state:"fact",due_at:args[1],opened_at:args[2],canon:"c",fact_engine:"e1",fact_at:args[3]});})(db,[id,t(m + 30),t(m + 30),t(m)]);
    for (const dev of [`${id}-1`, `${id}-2`]) {
      await db.run("INSERT INTO entity_compute_devices (id, seen) VALUES (?, '2026-10-01')", dev);
      await db.run(`INSERT INTO record_candidate_answers (question, engine, device, owner, net, official, canon, result, work, compute_ms, at, credited, void)
        VALUES (?, 'e1', ?, ?, ?, 0, 'c', '{}', 100, 1, ?, 0, 0)`, id, dev, dev, dev, t(m + 5));
    }
  };
  const paidOf = async (id) => Number((await db.get("SELECT count(*) AS n FROM record_candidate_answers WHERE question = ? AND credited = 1", id)).n);
  // THE CURSOR STANDS FIVE HOURS BACK: one fact four and a half hours old, one
  // three hours old, one before the cursor.
  await db.run("INSERT INTO state_factory_progress (name, through) VALUES ('repay', ?)", t(300));
  await owe("first", 270); await owe("next", 180); await owe("behind", 330);
  check("a call reads an hour from its cursor: the fact in it paid, the one after not yet",
    (await f.repay(env, NOW)) === 2 && await paidOf("first") === 2 && await paidOf("next") === 0
    && (await db.get("SELECT through FROM state_factory_progress WHERE name = 'repay'")).through === t(240));
  check("...the next call the next hour, and nothing before the cursor ever",
    (await f.repay(env, NOW)) === 0 && (await f.repay(env, NOW)) === 2 && await paidOf("next") === 2 && await paidOf("behind") === 0);
  // A CREDIT THAT FAILS holds the cursor at its fact, and the next call pays it.
  await owe("flaky", 100);
  await db.run("UPDATE state_factory_progress SET through = ? WHERE name = 'repay'", t(110));
  const real = db.prepare.bind(db);
  let fail = true;
  const flaky = { ...env, LIBRARY: new Proxy(db, { get: (o, k) => k === "prepare"
    ? (sql) => (fail && /UPDATE entity_compute_devices/.test(sql) ? { bind: () => ({ run: async () => { throw new Error("busy"); }, all: async () => { throw new Error("busy"); } }) } : real(sql))
    : typeof o[k] === "function" ? o[k].bind(o) : o[k] }) };
  await f.repay(flaky, NOW).catch(() => 0);
  const held = (await db.get("SELECT through FROM state_factory_progress WHERE name = 'repay'")).through;
  fail = false;
  check("a credit that fails holds the cursor at its fact, and the next call pays it",
    held === t(100) && (await f.repay(env, NOW)) === 2 && await paidOf("flaky") === 2, JSON.stringify({ held, want: t(100) }));
});

console.log("\na fact is no older than its last witness");
await runCase("fixed:last-witness", async () => {
  const db = await testDb("library"), env = { LIBRARY: db };
  const f = factory({ verbs: VERBS, producers: PRODUCERS, random: () => 1 });
  await (async (fixtureDb,args)=>{await seedComputeWork(fixtureDb,{id:"late",verb:"simulate",request:"{}",state:"open",due_at:args[0],opened_at:args[1]});})(db,[new Date(NOW + 3_600_000).toISOString(),new Date(NOW - 60_000).toISOString()]);
  // THE SECOND ANSWER'S REQUEST STAMPED IT after the settler took its time.
  const later = new Date(NOW + 500).toISOString();
  for (const [dev, at] of [["l1", new Date(NOW - 30_000).toISOString()], ["l2", later]]) {
    await db.run("INSERT INTO entity_compute_devices (id, seen) VALUES (?, '2026-10-01')", dev);
    await db.run(`INSERT INTO record_candidate_answers (question, engine, device, owner, net, official, canon, result, work, compute_ms, at, credited, void)
      VALUES ('late', 'e1', ?, ?, ?, 0, 'c', '{}', 100, 1, ?, 0, 0)`, dev, dev, dev, at);
  }
  await f.settle(env, "late", "e1", NOW);
  const q = await db.get("SELECT state, fact_at FROM state_compute_work WHERE id = 'late'");
  check("a fact formed by an answer stamped after the pass's own time is dated no earlier than it",
    q.state === "fact" && q.fact_at >= later, JSON.stringify(q));
});

console.log("\nrefusals preserve earned credit");
await runCase("fixed:official-pool", async () => {
  const db = await testDb("library"), env = { LIBRARY: db };
  const f = factory({ verbs: VERBS, producers: PRODUCERS, random: () => 1 });
  await db.run("INSERT INTO entity_compute_devices (id, work, seen) VALUES ('r-lied', 300, '2026-10-01T00:00:00.000Z')");
  await db.run(`INSERT INTO record_candidate_answers (question, engine, device, owner, net, official, canon, result, work, compute_ms, at, credited, void)
    VALUES ('q', 'e1', 'r-lied', 'r-lied', '', 0, '{}', '{}', 300, 1, ?, 1, 0)`, new Date(NOW).toISOString());
  await f.refuse(env, "r-lied", NOW);
  const pool = await db.all("SELECT source, SUM(work) AS w FROM record_unowned_credit_transfers GROUP BY source");
  check("a refusal invalidates evidence without a debit or a transfer", pool.length === 0
    && (await db.get("SELECT work FROM entity_compute_devices WHERE id='r-lied'")).work === 300
    && (await db.get("SELECT count(*) n FROM record_candidate_answers WHERE device='r-lied' AND void=1 AND credited=1")).n === 1,
    JSON.stringify(pool));
});

console.log("many asks in two statements a chunk leave every table as one write a row did");
await runCase("fixed:demand-all-books", async () => {
  // The row-at-a-time adapter checks chunking, demand replacement and delivery;
  // storage boundaries use the shared primitives and have independent checks.
  const oneAtATime = async (env, producers, asks, engine, now) => {
    const db = env.LIBRARY, at = iso(now), ids = [];
    for (const a of asks) ids.push(await questionId(a.verb, a.request));
    const changed=new Set();
    for (const [k, { producer, ref, request, due_in_ms, payload = {}, lanes = null, waits = false }] of asks.entries()) {
      changed.add(ids[k]);
      const old=await db.get("SELECT question FROM relation_task_consumers WHERE producer=? AND ref=?",producer,ref);if(old)changed.add(old.question);
      const due = iso(now + due_in_ms);
      await db.run("SELECT compute_register_tasks(?1::text,?2::text,?3::text)",JSON.stringify([{id:ids[k],verb:asks[k].verb,
        request:canon(request),due_at:due,lanes:lanes ? JSON.stringify(lanes) : null,waits:waits ? 1 : 0,producer,initiator:null}]),engine,at);
      await db.run(`INSERT INTO relation_task_consumers (producer, ref, question, state, asked_at, due_at, waits, payload) VALUES (?, ?, ?, 'live', ?, ?, ?, ?)
          ON CONFLICT (producer, ref) DO UPDATE SET question = excluded.question, state = 'live', asked_at = excluded.asked_at,
            due_at = excluded.due_at, waits = excluded.waits, payload = excluded.payload, served_at = NULL`,
        producer, ref, ids[k], at, due, waits ? 1 : 0, JSON.stringify(payload));
      // Current consumers settle at each admission boundary, including ref moves.
      if((k+1)%250===0 || k===asks.length-1) {
        for(const id of changed)await db.run("SELECT factory_restate(?)",id);
        changed.clear();
      }
    }
    const facts = await db.all(`SELECT q.*, EXISTS (SELECT 1 FROM record_candidate_answers a WHERE a.question = q.id AND a.engine = ?) AS served_answered
        FROM state_compute_work q WHERE q.id IN (SELECT value FROM jsonb_array_elements_text((?::text)::jsonb))
        AND q.state IN ('fact', 'spot', 'disputed', 'nondeterministic')`, engine, JSON.stringify([...new Set(ids)]));
    for (const q of facts) {
      const settled = q.state === "fact" || q.state === "spot";
      if (!settled) continue;
      const a = await db.get("SELECT * FROM record_candidate_answers WHERE question = ? AND canon = ? ORDER BY official DESC, id LIMIT 1", q.id, q.canon);
      const fact = { question: q.id, verb: q.verb, request: JSON.parse(q.request), canon: q.canon, result: a ? JSON.parse(a.result) : null,
        work: a ? a.work : 0, engine: a ? a.engine : null, official: !!(a && a.official) };
      for (const d of await db.all("SELECT * FROM relation_task_consumers WHERE question = ? AND state = 'live'", q.id)) {
        const p = producers[d.producer], told = { ...d, payload: JSON.parse(d.payload) };
        if (p.on_fact_writes) for (const s of p.on_fact_writes(env, told, fact)) await s.run();
        else await p.on_fact(env, told, fact);
        await db.run("UPDATE relation_task_consumers SET state = 'served', served_at = ? WHERE producer = ? AND ref = ?", iso(now), d.producer, d.ref);
      }
    }
    return ids;
  };
  const book = async (r, db, n) => {
    await db.exec("CREATE TABLE told_log (ref TEXT, canon TEXT)");
    for (let k = 0; k < n; k++) {
      if (r() < 0.4) continue;
      const id = await questionId("simulate", { n: k }), state = pick(r, ["open", "fact", "fact", "spot", "withdrawn", "disputed"]);
      const lanes = r() < 0.3 ? JSON.stringify([{ lanes: 4, after_ms: 0 }]) : null;
      await (async (fixtureDb,args)=>{await seedComputeWork(fixtureDb,{id:args[0],verb:"simulate",request:args[1],state:args[2],due_at:args[3],opened_at:args[4],lanes:args[5],waits:args[6],canon:args[7],fact_engine:args[8],withdrawn_at:args[9]});})(db,[id,canon({ n: k }),state,iso(NOW + Math.floor((r() - 0.5) * 7_200_000)),iso(NOW - 600_000),lanes,r() < 0.2 ? 1 : 0,["fact", "spot"].includes(state) ? "c" : null,["fact", "spot"].includes(state) ? pick(r, ["e1", "e0", null]) : null,state === "withdrawn" ? iso(NOW - 600_000) : null]);
      if (["fact", "spot"].includes(state)) {
        for (const official of r() < 0.5 ? [0] : [0, 1]) {
          await db.run(`INSERT INTO record_candidate_answers (question, engine, device, owner, net, official, canon, result, work, at)
              VALUES (?, 'e1', ?, 'o', '', ?, 'c', ?, 5, ?)`, id, `d${official}`, official, JSON.stringify({ score: k, official }), iso(NOW));
        }
      }
      if (r() < 0.5) {
        await db.run("INSERT INTO relation_task_consumers (producer, ref, question, state, asked_at, due_at, waits, payload) VALUES (?, ?, ?, ?, ?, ?, 0, '{}') ON CONFLICT DO NOTHING",
          pick(r, ["p", "w"]), `r${k % 40}`, id, pick(r, ["live", "served", "withdrawn"]), iso(NOW - 600_000), iso(NOW + 3_600_000));
      }
    }
  };
  const asksOf = (r, n) => Array.from({ length: 1 + Math.floor(r() * (r() < 0.3 ? 600 : 40)) }, () => ({
    producer: pick(r, ["p", "q", "w"]), ref: `r${Math.floor(r() * 60)}`, verb: "simulate", request: { n: Math.floor(r() * (n + 10)) },
    trigger_id: `event-${r()}`, due_in_ms: Math.floor(r() * 86_400_000), waits: r() < 0.15, lanes: r() < 0.3 ? pick(r, [[{ lanes: 8, after_ms: 0 }], [{ lanes: 2, after_ms: 0 }]]) : null,
    payload: r() < 0.5 ? { k: Math.floor(r() * 9) } : undefined }));
  const state = async (db, said) => JSON.stringify([
    (await db.all("SELECT * FROM state_compute_work ORDER BY id")).map(({task_id,result_id,zone_position,withdrawn_at,...row})=>row.state==='withdrawn'?{...row,due_at:null,producer:null,initiator:null,waits:null}:row), (await db.all("SELECT * FROM relation_task_consumers ORDER BY producer, ref")).map(row=>({...row,zone:row.zone??3})),
    await db.all("SELECT * FROM told_log ORDER BY ref, canon"), [...said].sort()]);
  const difference=(left,right,path="root")=>{
    if(JSON.stringify(left)===JSON.stringify(right))return null;
    if(left && right && typeof left==='object' && typeof right==='object') {
      for(const key of new Set([...Object.keys(left),...Object.keys(right)])) {
        const found=difference(left[key],right[key],path+'.'+key);if(found)return found;
      }
    }
    return path+': '+JSON.stringify(left)+' != '+JSON.stringify(right);
  };
  let bad = 0, first = "";
  const trials = Math.max(20, Math.floor(TRIALS / 10));
  for (let t = 0; t < trials && bad < 3; t++) {
    const seed = t + 7001, n = 5 + Math.floor(rng(seed)() * 60), was = [], now = [];
    const producersOf = (said) => ({
      p: { on_fact: async (env, d, fact) => { said.push(`${d.ref} ${fact.canon} ${JSON.stringify(fact.result)}`); } },
      q: { on_fact: async (env, d, fact) => { said.push(`${d.ref} ${fact.canon} ${JSON.stringify(fact.result)}`); } },
      w: { on_fact_writes: (env, d, fact) => [env.LIBRARY.prepare("INSERT INTO told_log (ref, canon) VALUES (?, ?)").bind(d.ref, fact.canon)] },
    });
    const a = await testDb("library"), b = await testDb("library");
    await book(rng(seed), a, n); await book(rng(seed), b, n);
    const asks = asksOf(rng(seed + 1), n);
    await oneAtATime({ LIBRARY: a }, producersOf(was), asks, "e1", NOW);
    await factory({ verbs: VERBS, producers: producersOf(now) }).demandAll({ LIBRARY: b }, asks, "e1", NOW);
    const [x, y] = [await state(a, was), await state(b, now)];
    if (x !== y) { bad++; first ||= `trial ${t} (${asks.length} asks): ${difference(JSON.parse(x),JSON.parse(y))}`; }
  }
  check(`on ${trials} random books, asked a row at a time and asked at once leave the same questions, demands and tellings`, bad === 0, first);
});

async function checkJoinPlan() {
  const db = await testDb("library"), open = 10000;
  await seedComputeWorkMany(db, Array.from({length:open}, (_, i) => ({
    id:'join-'+String(i+1).padStart(5,'0'), state:'open', due_at:'2026-10-29', opened_at:'2026-10-28',
  })));
  await db.exec(`ANALYZE state_compute_scheduling; ANALYZE state_task_answer_heads;
    INSERT INTO record_candidate_answers (question,engine,device,owner,net,canon,result,work,at)
    SELECT id,'served','other','other','other','c','{}',1,opened_at FROM state_compute_work
    WHERE id IN('join-09998','join-09999','join-10000');
    UPDATE state_compute_scheduling SET zone=0,zone_position=1 WHERE id='join-10000';`);
  const args = ['2026-10-29T12:00:00.000Z',8,'old','["me"]','me','mine',null,7200,120,'["simulate"]',null,'served',null,2];
  const signature = 'factory_take(text,bigint,text,text,text,text,text,bigint,bigint,text,text,text,text,bigint)';
  const { prosrc } = await db.get('SELECT prosrc FROM pg_proc WHERE oid=?::regprocedure', signature);
  const literal = (v,i) => (v===null ? 'NULL' : typeof v==='number' ? String(v) : `'${v.replaceAll("'","''")}'`)
    + ([1,7,8,13].includes(i) ? '::bigint' : '::text');
  const types = signature.slice(signature.indexOf('('));
  for (const mode of ['force_generic_plan','force_custom_plan']) {
    await db.exec(`SET plan_cache_mode=${mode}; PREPARE join_pick${types} AS ${prosrc}; BEGIN`);
    const row = await db.get(`EXPLAIN (ANALYZE,FORMAT JSON,TIMING OFF) EXECUTE join_pick(${args.map(literal).join(',')})`);
    let reads=0;
    const walk = p => {
      if (p['Relation Name']==='state_compute_scheduling')
        reads+=(p['Actual Rows']+(p['Rows Removed by Filter']||0))*p['Actual Loops'];
      for (const child of p.Plans||[]) walk(child);
    };
    walk(row['QUERY PLAN'][0].Plan);
    const picked = await db.all(`SELECT factory_take(${args.map(literal).join(',')}) AS id`);
    check(`${mode}: grace candidates retain zone order then FIFO`, picked.map(x=>x.id).join(',')==='join-10000,join-09998', JSON.stringify(picked));
    check(`${mode}: a sparse grace pick reads its answer heads, not all open questions`, reads<=64, `${reads} question reads for 3 answer heads`);
    await db.exec('ROLLBACK; DEALLOCATE join_pick; RESET plan_cache_mode');
  }
  await db.close();
}

console.log("\na new engine before its first statistics refresh");
await runCase("fixed:eligibility-plan", async () => {
  const db = await testDb("library");
  // Statistics know only the old engine; the new one's answers arrive after
  // ANALYZE, mostly on questions outside the small open field.
  const open = 32, cold = 2000;
  await seedComputeWorkMany(db,Array.from({length:open+cold},(_,i)=>({id:'q'+(i+1),state:i<open ? 'open' : 'fact',due_at:'2026-10-29',opened_at:'2026-10-28'})));
  await db.exec(`INSERT INTO record_candidate_answers (question, engine, device, owner, net, canon, result, work, at)
    SELECT 'q'||i, 'old', 'other', 'other', '', 'c', '{}', 1, '2026-10-28' FROM generate_series(1, ${open + cold}) i;
    ANALYZE state_compute_scheduling;
    ANALYZE record_candidate_answers;
    INSERT INTO record_candidate_answers (question, engine, device, owner, net, canon, result, work, at)
    SELECT 'q'||i, 'fresh', 'other', 'other', '', 'c', '{}', 1, '2026-10-29' FROM generate_series(${open + 1}, ${open + cold}) i;`);
  const row = await db.get(`EXPLAIN (ANALYZE, FORMAT JSON, TIMING OFF)
    SELECT id FROM factory_eligible('2026-10-29T12:00:00.000Z', 0, 16, 'fresh', '["me"]', 'me', '', NULL, 7200, 120)
    WHERE state = 'open' ORDER BY waits DESC, due_at, id LIMIT ${open}`);
  const plan = row["QUERY PLAN"][0].Plan;
  let read = 0;
  const walk = (p) => {
    if (p["Relation Name"] === "record_candidate_answers") read += (p["Actual Rows"] + (p["Rows Removed by Filter"] || 0)) * p["Actual Loops"];
    for (const child of p.Plans || []) walk(child);
  };
  walk(plan);
  check("a new engine still offers every eligible open question", plan["Actual Rows"] === open, JSON.stringify(plan));
  check("eligibility reads answers for the open field, not the engine's other answers", read <= 4 * open, `${read} answers for ${open} questions`);
  await db.close();
  await checkCutGuardFirst();
  const keyed=await testDb('library');
  try {await orderCutKeyCases(keyed);}finally{await keyed.close();}
});

console.log("\nlane eligibility reads only the selected questions' answers");
await runCase("fixed:lane-answer-plan", async () => {
  const db = await testDb("library"), open = 1000, cold = 20000;
  await seedComputeWorkMany(db, Array.from({length:open+cold}, (_, i) => ({
    id:'lane-'+String(i+1).padStart(5,'0'), state:i<open ? 'open' : 'fact',
    due_at:'2026-10-29', opened_at:'2026-10-28',
  })));
  await db.exec(`UPDATE state_compute_work SET lanes = '[{"lanes":8,"after_ms":0}]';
    INSERT INTO record_candidate_answers (question, engine, device, owner, net, canon, result, work, at)
    SELECT id, 'old', 'other', 'other', '', 'c', '{}', 1, opened_at FROM state_compute_work
    WHERE state = 'fact' OR id = 'lane-00001';
    ANALYZE state_compute_scheduling; ANALYZE record_candidate_answers;
    ANALYZE relation_task_answer_evidence;
    PREPARE lane_eligible(text,bigint,bigint,text,text,text,text,text,bigint,bigint) AS
      SELECT id FROM factory_eligible($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)
      WHERE state = 'open' ORDER BY waits DESC, due_at, id LIMIT ${open}`);
  for (const mode of ['force_generic_plan','force_custom_plan']) {
    await db.exec(`SET plan_cache_mode = ${mode}`);
    for (const lanes of [1,8]) {
      const args = `'2026-10-29T12:00:00.000Z',0,${lanes},'fresh','["me"]','me','',NULL,7200,120`;
      const rows = await db.all(`EXECUTE lane_eligible(${args})`);
      check(`${mode}: a prior answer opens the lane gate; unanswered questions still need their lanes`,
        rows.length === (lanes === 1 ? 1 : open) && rows[0]?.id === 'lane-00001', JSON.stringify(rows));
      const row = await db.get(`EXPLAIN (ANALYZE, FORMAT JSON, TIMING OFF) EXECUTE lane_eligible(${args})`);
      let reads = 0;
      const walk = p => {
        if (p['Relation Name'] === 'record_candidate_answers')
          reads += Math.max(1, p['Actual Rows'] + (p['Rows Removed by Filter'] || 0)) * p['Actual Loops'];
        for (const child of p.Plans || []) walk(child);
      };
      walk(row['QUERY PLAN'][0].Plan);
      check(`${mode}, ${lanes} lanes: the lane gate never reads the closed answer history`,
        reads <= 4 * open, `${reads} answer reads for ${open} open questions`);
    }
  }
  await db.exec('DEALLOCATE lane_eligible; RESET plan_cache_mode');
  await db.close();
});

console.log("\nofficial claims keep bounded index plans when prepared statements are reused");
await runCase("fixed:official-source-index", async () => {
  for(const run of [officialSourceIndexCases,officialClaimGuardCases]) {
    const db=await testDb("library");
    try {await run(db);check(run.name,true);} finally {await db.close();}
  }
});
await runCase("fixed:official-claim-plans", async () => {
  const db = await testDb("library"), f = factory({ verbs: VERBS, producers: PRODUCERS });
  await seedComputeWorkMany(db,Array.from({length:20000},(_,i)=>({id:'claim-'+(i+1),state:i<1000 ? 'open' : i<1003 ? ['disputed','spot','nondeterministic'][i-1000] : 'fact',due_at:'2026-10-09',opened_at:'2026-10-08'})));
  await db.exec(`INSERT INTO relation_task_consumers (producer, ref, question, state, asked_at, due_at)
    SELECT 'p', id, id, 'live', opened_at, due_at FROM state_compute_work;
    INSERT INTO record_candidate_answers (question, engine, device, owner, net, canon, result, work, at, official)
    SELECT id, 'old', 'other', 'other', '', 'c', '{}', 1, opened_at, 1 FROM state_compute_work;
    ANALYZE state_compute_scheduling; ANALYZE relation_task_consumers; ANALYZE record_candidate_answers;
    INSERT INTO record_candidate_answers (question, engine, device, owner, net, canon, result, work, at, official)
    SELECT id, 'fresh', 'official', 'official', '', 'c', '{}', 1, opened_at, 1 FROM state_compute_work WHERE state = 'fact';`);
  let sql, args;
  const capture = { prepare: (text) => ({ bind: (...values) => {
    sql = placeholders(text); args = values;
    return { all: async () => ({ results: [] }) };
  } }) };
  const literal = (v) => v === null ? "NULL" : typeof v === "number" ? String(v) : `'${String(v).replaceAll("'", "''")}'`;
  for (const states of [["open"], ["disputed", "spot", "nondeterministic"], undefined]) {
    await f.claim({ LIBRARY: capture }, { device: "official" }, { states, max: 2, producers: ["p"] }, "fresh", NOW);
    await db.exec(`PREPARE official_claim AS ${sql}`);
    for (const mode of ["force_generic_plan", "force_custom_plan"]) {
      await db.exec(`SET plan_cache_mode = ${mode}`);
      await db.exec("BEGIN");
      const row = await db.get(`EXPLAIN (ANALYZE, FORMAT JSON, TIMING OFF) EXECUTE official_claim(${args.map(literal).join(",")})`);
      await db.exec("ROLLBACK");
      const reads = { answers: 0, demands: 0 }, scans = [], walk = (p) => {
        if (p["Relation Name"] === "state_compute_scheduling" && p["Node Type"] !== "ModifyTable"
            && (p["Node Type"] === "Seq Scan" || p["Plan Rows"] > 1003)) scans.push({ scan: p["Node Type"], rows: p["Plan Rows"] });
        const relation={record_candidate_answers:"answers",relation_task_consumers:"demands"}[p["Relation Name"]];
        if (relation) reads[relation]
          += Math.max(1, p["Actual Rows"] + (p["Rows Removed by Filter"] || 0)) * p["Actual Loops"];
        for (const child of p.Plans || []) walk(child);
      };
      walk(row["QUERY PLAN"][0].Plan);
      check(`${mode} (${states || "all"}): a small official claim never plans to read the closed field`, !scans.length, JSON.stringify(scans));
      check(`${mode} (${states || "all"}): eligibility reads only its candidate questions' answers and demands`,
        reads.answers <= 96 && reads.demands <= 96, JSON.stringify(reads));
    }
    await db.exec("DEALLOCATE official_claim; RESET plan_cache_mode");
  }
  await db.run(`INSERT INTO relation_task_consumers (producer, ref, question, state, asked_at, due_at)
    VALUES ('sparse', 'only-sparse', 'claim-1000', 'live', '2026-10-08', '2026-10-09')`);
  await db.exec("ANALYZE relation_task_consumers");
  for (const name of ["sparse", "absent"]) {
    await f.claim({ LIBRARY: capture }, { device: "official" }, { states: ["open"], max: 1, producers: [name] }, "fresh", NOW);
    await db.exec(`PREPARE official_claim AS ${sql}`);
    for (const mode of ["force_generic_plan", "force_custom_plan"]) {
      await db.exec(`SET plan_cache_mode = ${mode}; BEGIN`);
      const row = await db.get(`EXPLAIN (ANALYZE, FORMAT JSON, TIMING OFF) EXECUTE official_claim(${args.map(literal).join(",")})`);
      await db.exec("ROLLBACK");
      const reads = { questions: 0, answers: 0, demands: 0 }, walk = (p) => {
        const relation={state_compute_scheduling:"questions",record_candidate_answers:"answers",relation_task_consumers:"demands"}[p["Relation Name"]];
        if (p["Node Type"] !== "ModifyTable" && relation) reads[relation]
          += Math.max(1, p["Actual Rows"] + (p["Rows Removed by Filter"] || 0)) * p["Actual Loops"];
        for (const child of p.Plans || []) walk(child);
      };
      const plan = row["QUERY PLAN"][0].Plan;
      walk(plan);
      check(`${mode} (${name} producer): the exact eligible head is claimed`, plan["Actual Rows"] === (name === "sparse" ? 1 : 0));
      check(`${mode} (${name} producer): proving a sparse or absent producer never walks other producers' questions`,
        Object.values(reads).every(n => n <= 16), JSON.stringify(reads));
    }
    await db.exec("DEALLOCATE official_claim; RESET plan_cache_mode");
  }
  await db.close();
});

console.log("\nofficial producer constants are exact SQL text values");
await runCase("fixed:producer-literals", async () => {
  const db = await testDb("library"), env = { LIBRARY: db };
  const names = ["apostrophe'producer", "back\\slash", "both'\\\n雪"];
  const f = factory({ verbs: VERBS, producers: { ...PRODUCERS, ...Object.fromEntries(names.map(name => [name, PRODUCERS.p])) } });
  for (const [i, name] of ["p", ...names].entries()) {
    await (async (fixtureDb,args)=>{await seedComputeWork(fixtureDb,{id:args[0],verb:"simulate",request:"{}",state:"open",due_at:args[1],opened_at:args[2]});})(db,[`literal-${i}`,iso(NOW - 1000),iso(NOW - 2000)]);
    await db.run(`INSERT INTO relation_task_consumers (producer, ref, question, state, asked_at, due_at)
      VALUES (?, ?, ?, 'live', ?, ?)`, name, `literal-${i}`, `literal-${i}`, iso(NOW - 2000), iso(NOW - 1000));
  }
  for (const [i, name] of names.entries()) {
    const rows = await f.claim(env, { device: "official" }, { states: ["open"], producers: [name], max: 1 }, "e1", NOW);
    check(`an apostrophe, backslash or newline producer round-trips exactly (${i})`, rows.length === 1 && rows[0].question === `literal-${i + 1}`);
  }
  const attack = "missing') OR TRUE --";
  check("SQL punctuation in an unknown producer cannot claim a healthy row",
    !(await f.claim(env, { device: "official" }, { states: ["open"], producers: [attack], max: 1 }, "e1", NOW)).length
    && !(await db.get("SELECT lease FROM state_compute_work WHERE id = 'literal-0'")).lease);
  const mixed = await f.claim(env, { device: "official" }, { states: ["open"], producers: ["p", attack], max: 1 }, "e1", NOW);
  check("a known producer mixed with SQL punctuation still claims that producer", mixed.length === 1 && mixed[0].question === "literal-0");
  const noSql = { LIBRARY: { prepare: () => { throw new Error("invalid producer reached SQL"); } } };
  for (const producers of [[], [null, 3, {}], ["nul\0producer"]]) {
    check("an empty or malformed producer filter reaches no SQL", !(await f.claim(noSql, { device: "official" }, { producers, max: 1 }, "e1", NOW)).length);
  }
  await db.close();
});

console.log("\nofficial claims follow the requested states, producers, deadlines and leases");
await runCase("fixed:official-claim-books", async () => {
  let bad = 0, first = "";
  for (let trial = 0; trial < 40; trial++) {
    const r = rng(9000 + trial), db = await testDb("library"), env = { LIBRARY: db };
    const f = factory({ verbs: VERBS, producers: PRODUCERS }), rows = [];
    for (let i = 0; i < 16; i++) {
      const q = { id: `official-${i}`, state: pick(r, ["open", "disputed", "spot", "nondeterministic", "fact", "withdrawn"]),
        producer: pick(r, ["p", "q"]), waits: pick(r, [0, 1]), due: NOW + pick(r, [-1000, 1000]),
        held: r() < 0.25, answered: r() < 0.25, old: r() < 0.5 };
      rows.push(q);
      await seedComputeWork(db, { id:q.id, verb:"simulate", state:q.state, due_at:iso(q.due),
        opened_at:iso(NOW - 2000), waits:q.waits, lease_until:q.held ? iso(NOW + 1000) : null,
        fact_engine:q.old ? "e0" : "e1" });
      await db.run(`INSERT INTO relation_task_consumers (producer, ref, question, state, asked_at, due_at)
        VALUES (?, ?, ?, 'live', ?, ?)`, q.producer, q.id, q.id, iso(NOW - 2000), iso(q.due));
      if (q.answered) await db.run(`INSERT INTO record_candidate_answers (question, engine, device, owner, net, canon, result, work, at)
        VALUES (?, ?, 'official', 'official', '', 'c', '{}', 1, ?)`, q.id, q.old ? "e0" : "e1", iso(NOW));
    }
    const states = pick(r, [["open"], ["disputed", "spot", "nondeterministic"], ["open", "spot", "disputed"], [], ["fact", "spot", "spot", "'invalid"]]);
    const producers = pick(r, [null, [], ["p"], ["q"]]), max = 1 + Math.floor(r() * 5);
    const expected = rows.filter((q) => states.includes(q.state) && ["open", "disputed", "spot", "nondeterministic"].includes(q.state)
      && (q.state !== "spot" || !q.old) && (q.state !== "open" || q.due < NOW) && !q.held && !(q.answered && !q.old) && (!producers || producers.includes(q.producer)))
      .sort((a, b) => a.zone-b.zone || a.position-b.position).slice(0, max).map((q) => q.id);
    const actual = (await f.claim(env, { device: "official" }, { states, producers, max }, "e1", NOW)).map((q) => q.question);
    if (JSON.stringify(actual) !== JSON.stringify(expected)) { bad++; first ||= `trial ${trial}: ${actual} vs ${expected}`; }
    await db.close();
  }
  check("40 random books: official claims are exactly the eligible head, across states and producers", !bad, first);
  const f = factory({ verbs: VERBS, producers: PRODUCERS });
  const env = { LIBRARY: { prepare: () => { throw new Error("invalid claim reached SQL"); } } };
  for (const max of [0, -1, NaN, Infinity, "1; SELECT 1"]) {
    check(`an invalid claim limit (${max}) reaches no SQL`, !(await f.claim(env, { device: "official" }, { max }, "e1", NOW)).length);
  }
});

async function checkCutGuardFirst() {
  const {readFileSync}=await import('node:fs');
  const db=await testDb('library'),at='2026-10-10T12:00:00.000Z',count=60764;
  const caps=JSON.stringify(['guard-reader','cap:fixed-board-input-v1','cap:calculation-reports-v1']);
  const args=(extra={})=>[at,extra.official??0,1,extra.engine??'e1',caps,'guard-reader','',null,600,0,
    JSON.stringify(extra.states??['open']),null,extra.n??1,null,extra.join??null,null,extra.locked??false];
  const candidateSql=`SELECT id,zone,zone_position,state FROM factory_candidates(?::text,?::bigint,?::bigint,?::text,?::text,?::text,?::text,?::text,
    ?::bigint,?::bigint,?::text,?::text,?::bigint,?::text,?::text,?::text,?::boolean)`;
  const selected=async extra=>(await db.all(candidateSql,...args(extra))).map(q=>q.id);
  const measure=async extra=>{
    const plan=(await db.get('EXPLAIN(ANALYZE,BUFFERS,FORMAT JSON) '+candidateSql,...args(extra)))['QUERY PLAN'][0];
    return {rows:plan.Plan['Actual Rows'],blocks:Number(plan.Plan['Shared Hit Blocks']||0)+Number(plan.Plan['Shared Read Blocks']||0),ms:plan['Execution Time']};
  };
  try {
    await db.exec(readFileSync(new URL('../worker/pg/order_cut_indexes.sql',import.meta.url),'utf8').replaceAll('INDEX CONCURRENTLY','INDEX'));
    await db.exec(`INSERT INTO entity_compute_specs(id,verb,request)
        SELECT md5('guard-'||i::text),'simulate','{}' FROM generate_series(1,${count}) i;
      INSERT INTO entity_compute_tasks(computation,generation,created_at,reason)
        SELECT md5('guard-'||i::text),1,'2026-01-01','request' FROM generate_series(1,${count}) i;
      INSERT INTO entity_compute_results(computation,task_id,canon,engine,accepted_at)
        SELECT t.computation,t.id,'{}','e1','2026-01-01' FROM generate_series(40001,60760) i
          JOIN entity_compute_tasks t ON t.computation=md5('guard-'||i::text);
      INSERT INTO state_compute_scheduling(id,verb,task_id,state,due_at,opened_at,producer,zone,zone_position,result_id,fact_engine,fact_at,
        required_capability,required_engine,lease,leased_to,lease_until,leased_at)
        SELECT t.computation,'simulate',t.id,CASE i WHEN 50001 THEN 'spot' WHEN 50002 THEN 'disputed' WHEN 50003 THEN 'nondeterministic'
          ELSE CASE WHEN i BETWEEN 40001 AND 60760 THEN 'fact' ELSE 'open' END END,'2026-01-01','2026-01-01','sweep',
          CASE WHEN i IN(50001,50002,50003) THEN 0 ELSE 3 END,i,r.id,r.engine,r.accepted_at,
          CASE WHEN i=60763 THEN 'tail-only' ELSE 'fixed-board-input-v1' END,CASE WHEN i=60761 THEN 'other-engine' END,
          CASE WHEN i=60762 THEN 'busy' END,CASE WHEN i=60762 THEN 'busy' END,CASE WHEN i=60762 THEN '2999' END,
          CASE WHEN i=60762 THEN '${at}' END
        FROM generate_series(1,${count}) i JOIN entity_compute_tasks t ON t.computation=md5('guard-'||i::text)
          LEFT JOIN entity_compute_results r ON r.task_id=t.id;
      ANALYZE state_compute_scheduling;ANALYZE entity_compute_tasks;ANALYZE entity_compute_results;`);
    const id=async n=>(await db.get("SELECT md5('guard-'||?::text) id",n)).id;
    const first=await id(1),second=await id(2),last=await id(60764);
    check('no-cut ordinary selection retains its first eligible FIFO row',JSON.stringify(await selected())===JSON.stringify([first]));
    await db.run('SELECT compute_order_cut_stage((?::text)::jsonb)',JSON.stringify({id:'guard-cut',cut_at:at,task_cutoff:count,keep_boundary:[3,40000,'z'],source:{fixture:'guard-first'}}));
    await db.run("SELECT compute_order_cut_protect('guard-cut',(SELECT jsonb_agg(id ORDER BY id) FROM state_compute_scheduling))");
    await db.run("SELECT compute_order_cut_capture('guard-cut')");
    const manifest=await db.get("SELECT count(*) n,encode(sha256(convert_to(string_agg(question,E'\n' ORDER BY question),'UTF8')),'hex') digest FROM relation_compute_order_cut_protection WHERE cut_id='guard-cut' AND kind='manifest'");
    await db.run("SELECT compute_order_cut_activate('guard-cut',?::bigint,?::text)",manifest.n,manifest.digest);
    check('the regression uses all 60,764 captured protection ids',manifest.n===count);
    const prefix=await measure();
    check('a full eligible prefix does not visit the 60,764-id protected tail',prefix.rows===1&&prefix.blocks>0&&prefix.blocks<=4000,JSON.stringify(prefix));
    check('the prefix returns the same exact FIFO head after activation',JSON.stringify(await selected())===JSON.stringify([first]));
    for(let seed=1;seed<=5;seed++) {
      const states=['open','spot','disputed','nondeterministic'].filter((_,i)=>(seed>>i)&1);
      const n=1+seed%3;
      const expected=await db.all(`SELECT id FROM state_compute_scheduling WHERE state IN(SELECT jsonb_array_elements_text((?::text)::jsonb))
        AND (required_engine IS NULL OR required_engine='e1') AND (lease_until IS NULL OR lease_until<'${at}')
        ORDER BY coalesce(zone,factory_default_zone(producer)),coalesce(zone_position,task_id),id LIMIT ?::bigint`,JSON.stringify(states),n);
      check('official mixed-state ordering retains all nonopen candidates '+seed,
        JSON.stringify(await selected({official:1,states,n}))===JSON.stringify(expected.map(q=>q.id)));
    }
    await db.exec("INSERT INTO record_candidate_answers(question,task_id,engine,device,owner,net,canon,result,work,at) SELECT id,task_id,'served-join','other','other','other-net','{}','{}',1,'2026-01-01' FROM state_compute_scheduling WHERE zone_position IN(2,60764) AND zone=3");
    check('witness-filtered prefix keeps the sparse served-head path',JSON.stringify(await selected({join:'served-join'}))===JSON.stringify([second]));
    check('witness-filtered prefix retains its row-locking path',JSON.stringify(await selected({join:'served-join',locked:true}))===JSON.stringify([second]));
    await db.run("UPDATE state_compute_scheduling SET state='withdrawn',withdrawn_at=? WHERE state='open' AND zone=3 AND zone_position BETWEEN 2 AND 40000",at);
    check('a short prefix fills from the later eligible protected tail without duplicates',JSON.stringify(await selected({n:2}))===JSON.stringify([first,last]));
    check('the locking path preserves short-prefix and protected-tail FIFO',JSON.stringify(await selected({n:2,locked:true}))===JSON.stringify([first,last]));
    await db.run("UPDATE state_compute_scheduling SET state='withdrawn',withdrawn_at=? WHERE id=?",at,first);
    check('ineligible protected entries do not hide a later eligible candidate',JSON.stringify(await selected())===JSON.stringify([last]));
    await db.run("UPDATE state_compute_scheduling SET required_engine='not-served' WHERE id=?",last);
    const empty=await measure();
    check('zero eligible protected tail terminates without touching the retired prefix eligibility',empty.rows===0&&empty.blocks>0&&empty.blocks<=400000,JSON.stringify(empty));
    await db.exec(`INSERT INTO entity_compute_specs(id,verb,request) SELECT md5('new-guard-'||i::text),'simulate','{}' FROM generate_series(1,4) i;
      INSERT INTO entity_compute_tasks(computation,generation,created_at,reason) SELECT md5('new-guard-'||i::text),1,'2026-10-11','request' FROM generate_series(1,4) i;
      INSERT INTO entity_compute_tasks(computation,generation,created_at,reason) VALUES(md5('new-guard-2'),2,'2026-10-11','renewed_request');
      INSERT INTO state_compute_scheduling(id,verb,task_id,state,due_at,opened_at,producer,zone,zone_position,required_engine,required_capability)
        SELECT s.id,'simulate',(SELECT max(t.id) FROM entity_compute_tasks t WHERE t.computation=s.id),'open','2026-01-01','2026-10-11','sweep',3,70000+i,
          CASE WHEN i<4 THEN 'not-served' END,'fixed-board-input-v1' FROM generate_series(1,4) i JOIN entity_compute_specs s ON s.id=md5('new-guard-'||i::text);
      ANALYZE entity_compute_tasks;ANALYZE state_compute_scheduling;`);
    const newLast=(await db.get("SELECT md5('new-guard-4') id")).id;
    check('new-task scans reject old generations and continue beyond ineligible heads',JSON.stringify(await selected())===JSON.stringify([newLast]));
    check('the new-task guard retains its row-locking path',JSON.stringify(await selected({locked:true}))===JSON.stringify([newLast]));
    await db.run("UPDATE state_compute_scheduling SET required_engine='not-served' WHERE id=?",newLast);
    check('a new-task scan with no eligible row terminates',JSON.stringify(await selected())==='[]');
  } finally {await db.close();}
  const empty=await testDb('library');
  try {
    await empty.exec(readFileSync(new URL('../worker/pg/order_cut_indexes.sql',import.meta.url),'utf8').replaceAll('INDEX CONCURRENTLY','INDEX'));
    await seedComputeWork(empty,{id:'no-protection',verb:'simulate',request:'{}',state:'open',opened_at:'2026-01-01',due_at:'2026-01-01',zone:3,zone_position:1});
    const cutoff=(await empty.get('SELECT max(id) n FROM entity_compute_tasks')).n;
    await empty.run('SELECT compute_order_cut_stage((?::text)::jsonb)',JSON.stringify({id:'empty-guard-cut',cut_at:at,task_cutoff:cutoff,keep_boundary:[1,0,''],source:{fixture:'empty-protection'}}));
    await empty.run("SELECT compute_order_cut_capture('empty-guard-cut')");
    await empty.run("SELECT compute_order_cut_activate('empty-guard-cut',0,encode(sha256(convert_to('','UTF8')),'hex'))");
    const rows=await empty.all(candidateSql,...args());
    check('an active cut with zero protection rows has no eligible old tail',rows.length===0);
  } finally {await empty.close();}
}

console.log("\nlocks: every statement that gives back many leases takes their rows in id order");
await runCase("fixed:lease-locks", async () => {
  // A DEADLOCK NEEDS TWO ORDERS: a lease given back over many rows, and a
  // settlement over the same rows, each in the order its scan met them. Read off
  // the source, since one PGlite connection cannot race two transactions.
  const { readFileSync, readdirSync } = await import("node:fs");
  const loose = [];
  const modules = readdirSync(new URL("../worker/", import.meta.url)).filter(f => /^task_.*\.js$/.test(f));
  for (const f of ["tasks.js", ...modules, "factory.js", "pg/sync.sql"]) {
    const src = readFileSync(new URL(`../worker/${f}`, import.meta.url), "utf8");
    for (const m of src.matchAll(/UPDATE state_compute_work SET (?:state = 'withdrawn', )?lease = NULL[\s\S]{0,160}?WHERE([\s\S]{0,240})/g)) {
      const where = m[1];
      // IN SQL, `inIdOrder` written out: the rows picked in id order and locked first.
      const ordered = /^\s*id IN \(SELECT id FROM state_compute_work WHERE [^;]*?ORDER BY id FOR UPDATE\)/.test(where);
      if (!/inIdOrder\(/.test(where) && !ordered && !/^\s*id = (\?|\$1\b)/.test(where)) loose.push(`${f}: …${m[0].slice(0, 90).replace(/\s+/g, " ")}`);
    }
  }
  check("a lease given back over many rows locks them in id order (inIdOrder), one row by its id", !loose.length, loose.join(" | "));
});

if (completed.length !== wanted.size) check("every selected factory case completed", false, `${completed.length}/${wanted.size}`);
finished = true;
if (testDbTiming()) console.log("factory timing: " + JSON.stringify({ phases: testDbTiming(),
  slowest: [...completed].sort((a, b) => b.ms - a.ms).slice(0, 8).map(({ id, ms }) => ({ id, ms })) }));
console.log(failures ? `\n${failures} failed` : "\nevery question becomes a fact, and nobody waits on one that cannot");
process.exitCode = failures ? 1 : 0;

