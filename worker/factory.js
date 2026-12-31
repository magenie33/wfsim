// SPDX-License-Identifier: AGPL-3.0-or-later
// THE SITE'S FACT FACTORY (worker/tasks.js): its verbs, deadlines and producers.
// A new kind of task is one more
// producer here and in its own file; worker/tasks.js does not change.
import { USER_TASK_PRODUCERS, userCalculationWork, reportCanon, purgeUserCalculations } from "./user_tasks.js";
import { factory, canon, nearAnswer, inIdOrder } from "./tasks.js";
import { attributionAudit, computationWrites } from "./computation_records.js";
import { RIVEN_PRODUCERS, rivenWork } from "./appraise.js";
import { BOARD_REVIEW_PRODUCER, retireBoardRows } from "./board_reviews.js";
import { FAMILY_PRODUCERS, askFamilyTransfers } from "./board_family.js";
import { BUILD_WORKFLOW_PRODUCER, workflowWork } from './build_workflows.js';
import { BOARD_PRODUCERS, boardWork, boardPackTask, cellsFilling } from "./board_tasks.js";
import { BOARD_ORDER_PRODUCER } from "./board_orders.js";
import { CLIENTS_PER_FACT, SPOT_SHARE, RECHECK_SHARE, REFUSING, servedRelease } from "./verify.js";
import { reviewClaims } from "./witness_trust.js";
import { watchdogText } from "./watchdog_say.js";
import { idleFindings } from "./idle_devices.js";
import { iso } from "./instant.js";
import { fairShadow, settleBatch } from "./settler.js";
import { DEMAND_KEY, depletedOf, waitingOf } from "./contribution.js";
import { watchdogFailure } from "./task_observation.js";

/// How long each ask may wait, stated in worker/deadlines.js.
export { DEADLINE_MS, REFRESH_WITHIN_MS } from "./deadlines.js";
/// A SCENE'S FIRST PASS: a cell row with no fact yet, whichever batch asked it,
/// is due this long after its ask — ahead of every refresh still days from its
/// own bound, so a new scene fills before the base is measured again.
export const SCENE_FIRST_MS = 3 * 86_400_000;

/// HOW A COMPUTER ANSWERS. The canonical answer is all two equal answers share —
/// and so all of it must be deterministic under every split of the work
/// (`a_search_costs_the_same_work_however_the_fleet_splits_it`).
export const VERBS = {
  simulate_report: { cap: 3, lease_ms: 30 * 60_000, spot: 0, recheck: 0, canon: reportCanon, official_producers: ["user_calculation"] },
  optimize_report: { cap: 3, lease_ms: 30 * 60_000, spot: 0, recheck: 0, canon: reportCanon, official_producers: ["user_calculation"] },
  // A board row: its score, the metric it is in, and the fight's work. Two
  // answers that differ are a dispute; leased half an hour, past the slowest row.
  // Seconds of work each, so handed out in packs (worker/verify.js `PACK_MS`).
  simulate: { cap: 2, lease_ms: 30 * 60_000, pack: true, canon: (r, work) => canon({ score: r.score, metric: r.metric, work }),
    near: nearAnswer(["metric", "work"]) },
  // A riven gain: the quick search's best build, its score and the search's work,
  // leased a quarter of an hour and renewed while it runs. Three answers without
  // two agreeing is a dispute. No spot checks yet: no official machine runs a
  // search, and a check nobody makes is a question left waiting.
  optimize: { cap: 3, lease_ms: 15 * 60_000, spot: 0, recheck: 0, canon: (r, work) => canon({ build: r.build, score: r.score, work }),
    near: nearAnswer(["build", "work"]) },
};

let made = null, refusing = null;
/// THE FACTORY, made on first use: its producers' modules import this one.
export function facts() {
  made ||= factory({ verbs: VERBS, producers: { ...BOARD_PRODUCERS, ...RIVEN_PRODUCERS, ...USER_TASK_PRODUCERS, ...FAMILY_PRODUCERS, board_review: BOARD_REVIEW_PRODUCER, board_order: BOARD_ORDER_PRODUCER, build_workflow: BUILD_WORKFLOW_PRODUCER }, threshold: CLIENTS_PER_FACT, spot: SPOT_SHARE,
    on_fact_writes: (env, q, fact) => computationWrites(env.LIBRARY, q, fact.witnesses, fact.engine, fact.at),
    recheck: RECHECK_SHARE, refusing: refusing ?? REFUSING });
  return made;
}
/// A check of the refusal path turns it on whatever `REFUSING` says.
export function refusalsFor(on) { refusing = on; made = null; }

/// A LEASED QUESTION IN THE SHAPE ITS PAGE RUNS, by the producer that asked it.
export function workOf(leased) {
  const p = leased.demands[0] && leased.demands[0].producer;
  if(p==='build_workflow') return workflowWork(leased);
  if(p==='board_order') return boardWork(leased);
  return USER_TASK_PRODUCERS[p] || FAMILY_PRODUCERS[p] ? userCalculationWork(leased) : RIVEN_PRODUCERS[p] ? rivenWork(leased) : BOARD_PRODUCERS[p] ? boardWork(leased) : null;
}
/// …AND ONE QUESTION OF A PACK (`nextPack`); only a board row is packed today.
export function packTaskOf(q) {
  const d = q.demands[0], p = d && d.producer;
  const task = p === 'build_workflow'
    ? (q.verb === 'simulate' && d.payload?.node_kind !== 'optimize' ? workflowWork(q) : null)
    : p === 'board_order' || BOARD_PRODUCERS[p] ? boardPackTask(q) : null;
  if (task && q.zone != null) {
    task.zone = Number(q.zone);
    task.dispatch_order = q.dispatch_order;
  }
  return task;
}

/// WHAT A LEASED QUESTION IS, for a device list: its kind and its public facts.
export function kindOf(producer, request, payload) {
  if(producer==='build_workflow') return payload.node_kind==='optimize'
    ? {kind:'user_calculation',weapon:request.weapon||null} : {kind:'board',weapon:payload.record?.weapon||null,ruler:payload.ruler,mode:payload.mode};
  if (USER_TASK_PRODUCERS[producer] || FAMILY_PRODUCERS[producer]) return { kind: "user_calculation", weapon: request.weapon || null };
  if (RIVEN_PRODUCERS[producer]) return { kind: "riven_gain", weapon: payload.weapon || null, ruler: payload.ruler || null };
  if (producer === "board_order" || BOARD_PRODUCERS[producer]) return { kind: "board", weapon: (request.record || {}).weapon || null, ruler: request.ruler, mode: request.mode };
  return null;
}

/// THE OFFICIAL MACHINES AND THE PRODUCERS THAT RUN OFF THE SITE (the scorer,
/// the live loop, `ship_queue.sh`) carry the factory's own secret.
export const factoryAuthed = (request, env) => {
  const auth = request.headers.get("authorization") || "";
  return !!env.FACTORY_TOKEN && auth === `Bearer ${env.FACTORY_TOKEN}`;
};

const json = (body, status = 200) => new Response(JSON.stringify(body), {
  status, headers: { "content-type": "application/json; charset=utf-8", "cache-control": "no-store" } });
const OFFICIAL_ID = /^official:[a-z0-9._-]{1,60}$/;
const ENGINE_ID = /^[A-Za-z0-9._-]{1,40}$/;

/// THE OFFICIAL WITNESS'S DOOR — worker/tasks.js `claim`, `answerOfficial`:
///   POST /api/tasks/official/claim    { witness, engine, states?, producers?, max, lease_ms? } → { tasks }
///   POST /api/tasks/official/answer   { witness, engine, producers, answers: [{ ref, question, task_id, lease, result, work | null }] } → { states }
///   POST /api/tasks/official/release  { witness, claims: [{ question, task_id, lease }] } → {}
/// A witness is `official:<name>`, one per run; its answers are facts alone.
export async function officialRoute(request, env, path) {
  if (!path.startsWith("/api/tasks/official/")) return null;
  if (request.method !== "POST") return json({ ok: false, error: "POST only" }, 405);
  if (!factoryAuthed(request, env)) return json({ ok: false, error: "unauthorized" }, 401);
  let b;
  try { b = await request.json(); } catch (_) { return json({ ok: false, error: "not json" }, 400); }
  if (!OFFICIAL_ID.test(b.witness || "")) return json({ ok: false, error: "needs witness official:<name>" }, 400);
  const w = { device: b.witness, owner: b.witness, official: true, capabilities: Array.isArray(b.capabilities) ? b.capabilities.filter(c=>typeof c==='string') : [] };
  const db = env.LIBRARY;
  if (path === "/api/tasks/official/release") {
    if (!Array.isArray(b.claims) || b.claims.length>5000 || b.claims.some(c=>!c || typeof c.question!=="string"
        || !Number.isSafeInteger(c.task_id) || c.task_id<=0 || typeof c.lease!=="string" || !c.lease))
      return json({ok:false,error:"captured claims required"},400);
    if(b.claims.length) await db.prepare(`UPDATE state_compute_work SET lease=NULL,lease_until=NULL,leased_to=NULL
      WHERE ${inIdOrder(`leased_to=?1::text AND EXISTS(SELECT 1 FROM jsonb_to_recordset((?2::text)::jsonb)
        c(question text,task_id bigint,lease text) WHERE c.question=state_compute_work.id
          AND c.task_id=state_compute_work.task_id AND c.lease=state_compute_work.lease)`)}`)
      .bind(b.witness,JSON.stringify(b.claims)).run();
    return json({ ok: true });
  }
  if (path === "/api/tasks/official/report") return report(db, b);
  if (!ENGINE_ID.test(b.engine || "")) return json({ ok: false, error: "needs engine" }, 400);
  if (path === "/api/tasks/official/claim") {
    const max = Math.min(5000, Math.max(0, Number(b.max) || 0));
    const tasks = await facts().claim(env, w, { states: Array.isArray(b.states) ? b.states : undefined,
      producers: Array.isArray(b.producers) ? b.producers : null, max,
      lease_ms: Number.isFinite(b.lease_ms) ? Math.min(b.lease_ms, 12 * 3_600_000) : undefined }, b.engine);
    return json({ ok: true, tasks });
  }
  if (path === "/api/tasks/official/answer") {
    const answers = (Array.isArray(b.answers) ? b.answers : []).slice(0, 200);
    const producers = JSON.stringify(Array.isArray(b.producers) ? b.producers : []);
    const states = [];
    for (const a of answers) {
      // THE DEMAND IT ANSWERS, by its ref among the named producers — a live one first.
      if (!a || !Number.isSafeInteger(a.task_id) || a.task_id <= 0 || typeof a.question !== "string"
          || typeof a.lease !== "string" || !a.lease) { states.push(null); continue; }
      const d = a && typeof a.ref === "string" && await db.prepare(`SELECT question FROM relation_task_consumers WHERE ref = ?1::text AND producer IN (SELECT value FROM jsonb_array_elements_text((?2::text)::jsonb))
          AND (?3::text IS NULL OR question=?3::text)
          ORDER BY state = 'live' DESC, asked_at DESC LIMIT 1`).bind(a.ref, producers, a.question).first();
      // `work: null` is a witness of the score alone (worker/tasks.js `settleOfficial`).
      if (!d || !(a.work === null || Number.isSafeInteger(a.work)) || !a.result || typeof a.result !== "object") { states.push(null); continue; }
      states.push(await facts().answerOfficial(env, w, { question: d.question, engine: b.engine, result: a.result, work: a.work,
        task_id: a.task_id, lease: a.lease }));
    }
    return json({ ok: true, states });
  }
  return json({ ok: false, error: "not found" }, 404);
}

/// WHAT THE SCRIPTS READ OF THE FACTORY, named, from whichever database holds
/// it — never a query of their own on its tables:
///   claimed     { rows: [{ batch, build_id, ruler, mode }] } → the rows no board
///               demand asks for, or one live and leased to `witness` (scripts/fetch_queue.sh)
///   refresh_live                                            → { n } (queue.yml)
///   calibration { since, until?, after?, offset? }           → paid questions, 2000 a page

async function report(db, b) {
  const kinds = Object.keys(BOARD_PRODUCERS).map((k) => `'${k}'`).join(", ");
  if (b.report === "claimed") {
    const rows = (Array.isArray(b.rows) ? b.rows : []).filter((r) => r && typeof r.build_id === "string").slice(0, 10_000);
    const refs = rows.map((r) => `${r.build_id}|${r.ruler}|${r.mode}`);
    const { results } = await db.prepare(`SELECT d.ref, d.state, q.leased_to FROM relation_task_consumers d JOIN state_compute_work q ON q.id = d.question
        WHERE d.ref IN (SELECT value FROM jsonb_array_elements_text((?::text)::jsonb)) AND d.producer IN (${kinds})`)
      .bind(JSON.stringify(refs)).all();
    const asked = new Set(results.map((r) => r.ref));
    const mine = new Set(results.filter((r) => r.state === "live" && r.leased_to === b.witness).map((r) => r.ref));
    return json({ ok: true, rows: rows.filter((r, i) => !asked.has(refs[i]) || mine.has(refs[i])) });
  }
  if (b.report === "refresh_live") {
    return json({ ok: true, n: (await db.prepare("SELECT count(*) AS n FROM relation_task_consumers WHERE producer = 'refresh' AND state = 'live'").first()).n });
  }
  if (b.report === "calibration") {
    const row = await db.prepare("SELECT factory_calibration_page(?1::text,?2::text,?3::text,?4::bigint,2000,true,false) AS rows")
      .bind(String(b.since || ""), String(b.until || "9999-12-31T23:59:59.999Z"),
        String(b.after || ""), Number(b.offset) || 0).first();
    return json({ ok: true, rows: row.rows });
  }
  return json({ ok: false, error: "no such report" }, 400);
}

/// AN EVENT, from its first sight to its last (`factory_events`, docs/BOARD.md
/// §"Outages"): seen again within `gap_ms` it is the same one, lasting longer.
/// Never throws — what it records must not be what breaks.
export async function noteEvent(db, kind, now, gap_ms) {
  try {
    const r = await db.prepare("UPDATE record_factory_incidents SET last_at = ? WHERE kind = ? AND last_at >= ?")
      .bind(iso(now), kind, iso(now - gap_ms)).run();
    if (!r.meta.changes) {
      await db.prepare("INSERT INTO record_factory_incidents (kind, started_at, last_at) VALUES (?, ?, ?) ON CONFLICT DO NOTHING")
        .bind(kind, iso(now), iso(now)).run();
    }
  } catch (_) { /* the outage it records may be the database's own */ }
}
/// A PAUSE IS NOTED by the asks it turns away, once a minute an isolate.
const PAUSE_NOTE_MS = 60_000, PAUSE_GAP_MS = 10 * 60_000;
let pauseNotedAt = 0;
export async function notePause(env, now) {
  if (now - pauseNotedAt < PAUSE_NOTE_MS) return;
  pauseNotedAt = now;
  await noteEvent(env.LIBRARY, "pause", now, PAUSE_GAP_MS);
}

/// A FLEET ASKING AND HANDED NOTHING OR RUNNING OUT OF ORDERS, read off the
/// daemon's own `demand.json` (`now`, worker/contribution.js `starvedOf` /
/// `depletedOf`): the page and scripts/check_dispatch.py read the same object.
async function fleetFindings(env) {
  const obj = env.PUBLIC && await env.PUBLIC.get(DEMAND_KEY);
  const d = obj && await new Response(obj.body).json();
  if (!d?.now) return [];
  const waiting = waitingOf(d.orders);
  const out = [];
  if (d.now.starved) out.push({ kind: "starved", ...d.now, waiting, at: d.at });
  const depleted = typeof d.now.depleted === "boolean" ? d.now.depleted : depletedOf(d.now, d.orders);
  if (depleted) out.push({ kind: "orders_depleted", ...d.now, waiting, at: d.at });
  return out;
}

/// THE WATCHDOG'S SCHEDULE (wrangler.jsonc `triggers`), how often what is wrong
/// is written down, and how long a round of it is kept.
export const WATCHDOG_CRON = "*/10 * * * *";
const SAY_EVERY_MS = 3_600_000, SAID_KEPT_MS = 30 * 24 * 3_600_000;
/// THE SETTLER IS GONE once it has not beaten this long, and the cron settles its queue.
export const SETTLER_SILENT_MS = 5 * 60_000;

/// WHAT IS WRONG IS WRITTEN DOWN in `watchdog_said` as a ROUND: every finding at
/// once, one row each under one `at`, at most every `SAY_EVERY_MS` — so the
/// latest round is the whole picture and the rounds before it are its history.
/// A trouble after a quiet spell is written within ten minutes. Nothing is sent
/// to the owner — the bot's messages are his clan's. A scene still filling and
/// idle computers are read only for a round that is written.
export async function watchdog(env, now = Date.now()) {
  if (!env.LIBRARY) return [];
  const db = env.LIBRARY, found = [];
  const observe = async (step, read, fallback) => {
    try { return await read(); } catch (error) { found.push(watchdogFailure(step, error)); return fallback; }
  };
  await observe("purge_user_calculations", () => purgeUserCalculations(env, now));
  await observe("family_transfers", () => askFamilyTransfers(env));
  // THE SETTLER'S QUEUE, emptied here when the daemon beside the database has
  // not beaten in `SETTLER_SILENT_MS` (dial `settle_async`): its rows are handed
  // to anyone again after the grace, but nobody else settles them.
  const beat = await observe("heartbeat", () => db.prepare("SELECT daemon_at FROM state_factory_snapshot WHERE id = 1").first(), null);
  if (!beat || Date.parse(beat.daemon_at) <= now - SETTLER_SILENT_MS) await observe("settle", () => settleBatch(env, now, Date.now() + 20_000));
  // EACH REPAIR APART: one that throws never keeps the round from being found
  // and written down.
  for (const [name, step] of [["redeliver", () => facts().runStage(env,"delivery",now,{runtime:"edge",legacy:true})], ["repay", () => facts().runStage(env,"contribution",now,{runtime:"edge",legacy:true})],
    ["liftIdle", () => facts().liftIdle(env)]]) {
    await observe(name, step);
  }
  const { engine } = await observe("release", async () => {
    const release = await servedRelease(env);
    if (env.ASSETS && !release.engine) throw new Error("served engine unavailable");
    return release;
  }, {});
  found.push(...await observe("audit", () => facts().audit(env, now, engine), []));
  found.push(...await observe("measurement_attribution", () => attributionAudit(db), []));
  if (engine) await observe("witness_claims", () => reviewClaims(env, now, async row => {
    const response = await retireBoardRows(env, [row], engine);
    if (!response.ok) throw Error("independent review unavailable");
  }));
  found.push(...await observe("starved", () => fleetFindings(env), []));
  // THE SETTLER'S FAIR TABLE AGAINST THIS WORKER'S, while it runs in shadow
  // (docs/BOARD.md §"The settler"): a comparison that fails changes nothing.
  if (engine) await observe("fair_shadow", () => fairShadow(env, engine, now));
  // EVERY ROUND IT STANDS, not only when it is said: the event's span is the outage's.
  for (const f of found) await noteEvent(db, `alert:${f.kind}`, now, 3 * 10 * 60_000);
  const last = await db.prepare("SELECT max(at) AS at FROM record_monitor_findings").first();
  if (last?.at && Date.parse(last.at) > now - SAY_EVERY_MS) {
    const failed = found.filter((f) => f.kind.startsWith("watchdog_failed:"));
    if (!failed.length) return found;
    const { results: said } = await db.prepare("SELECT cause FROM record_monitor_findings WHERE at = ?").bind(last.at).all();
    if (failed.every((f) => said.some((s) => s.cause === f.kind))) return found;
  }
  const cells = await observe("cells_filling", () => cellsFilling(env, now), []);
  if (cells.length) found.push({ kind: "cells_filling", cells });
  if (engine) found.push(...await observe("idle", () => idleFindings(env, engine, now), []));
  for (const f of found) {
    const said = watchdogText(f, now);
    await db.prepare("INSERT INTO record_monitor_findings (at, cause, said) VALUES (?, ?, ?) ON CONFLICT DO NOTHING")
      .bind(iso(now), f.kind, said).run();
  }
  await db.prepare("DELETE FROM record_monitor_findings WHERE at < ?").bind(iso(now - SAID_KEPT_MS)).run();
  return found;
}
