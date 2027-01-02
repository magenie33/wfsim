// SPDX-License-Identifier: AGPL-3.0-or-later
// End-to-end verification of the declarative board order planner, partitioned
// queue zone/position merging, manual order reordering, cross-zone movement,
// shared-task cancellation rollback and two-witness in-place rescore overwrite.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { facts, refusalsFor } from "../worker/factory.js";
import { PROTOCOL } from "../worker/verify.js";
import { syncRoute, forgetWitnesses } from "../worker/sync.js";
import { questionId } from "../worker/tasks.js";
import { canon } from "../worker/task_contract.js";
import { BOARD_ORDER_CATALOG } from "../worker/board_order_catalog.js";
import { admitsBuildForRuler, planBoardOrder } from "../worker/board_order_planner.js";
import { createServedOrderValidator } from "./board_order_validator.mjs";
import {
  previewBoardOrder,
  createBoardOrder,
  reorderBoardOrder,
  rezoneBoardOrder,
  cancelBoardOrder,
  updateBoardOrderReason,
  inspectQueueAndOrders,
  countReadyInPool,
  createBoardOrderRefill,
  createStaleEngineRollover,
  admitBoardOrderSlice,
  refreshBoardPending,
} from "../worker/board_orders.js";
import worker from "../worker/index.js";
import {
  AUTOFILL_BASE_ZONE,
  AUTOFILL_CURSOR_FINDING,
  AUTOFILL_FAMILY_ZONE,
  AUTOFILL_LIBRARY_ZONE,
  classifyRulers,
  buildAutofillWaves,
  createBoardCoverageFill,
  countOpenAutofillItems,
} from "../worker/board_autofill.js";

function fullMods(prefix = "serration") {
  return [
    prefix,
    "split_chamber",
    "vital_sense",
    "point_strike",
    "infected_clip",
    "stormbringer",
    "hellfire",
    "cryo_rounds",
  ];
}

export async function boardOrderCases(db) {
  const originalRandom = Math.random;
  Math.random = () => 0.5;
  try {
  refusalsFor(false);
  const f = facts();
  const baseNow = Date.parse("2026-11-27T06:00:00.000Z");
  const iso = (ms) => new Date(ms).toISOString();
  const env = { LIBRARY: db, FACTORY_TOKEN: "secret-token" };
  const witness = (name) => ({ device: `dev-${name}`, owner: `own-${name}`, net: `net-${name}`, lanes: 16 });

  // 1. Negative control & fix for same-batch duplicate question zone merging.
  const sharedReq = { record: { weapon: "torid", mods: fullMods() }, ruler: "standard_single_target", mode: "incarnon" };
  if (process.argv.includes("--break-zone-merge")) {
    const { readFileSync } = await import("node:fs");
    const schema = readFileSync(new URL("../worker/pg/schema.sql", import.meta.url), "utf8");
    const admitDef = schema.match(/CREATE OR REPLACE FUNCTION compute_admit_tasks\([^]*?\$\$;/)[0];
    await db.exec(admitDef.replace(
      /'zone',\(SELECT min\(coalesce\(\(y->>'zone'\)::bigint,factory_default_zone\(y->>'producer'\)\)\)\s*FROM jsonb_array_elements\(d\) y WHERE y->>'question'=source\.value->>'id'\),/,
      "'zone',5::bigint,",
    ).replace(
      /PERFORM factory_restate\(id\)[^;]*;/,
      "",
    ));
  }
  const [dupA, dupB] = await f.demandAll(env, [
    { producer: "sweep", ref: "b0000000000000000000000000000001|standard_single_target|incarnon", verb: "simulate", request: sharedReq, due_in_ms: 60_000, zone: 5, payload: { identity: "b0000000000000000000000000000001", ruler: "standard_single_target", mode: "incarnon", batch: "b1" } },
    { producer: "user_calculation", ref: "uc-1", verb: "simulate", request: sharedReq, due_in_ms: 60_000, zone: 0, payload: {} },
  ], "eng-new", baseNow);
  assert.equal(dupA, dupB);
  const mergedRow = await db.get("SELECT zone FROM state_compute_work WHERE id = ?", dupA);
  assert.equal(mergedRow.zone, 0, "same-batch duplicate question must merge to minimum zone 00");
  await f.withdraw(env, "sweep", "b0000000000000000000000000000001|standard_single_target|incarnon");
  await f.withdraw(env, "user_calculation", "uc-1");

  // 2. Seed library builds, popularity and baseline scores for beam & non-beam weapons.
  const bToridTop = "10000000000000000000000000000001";
  const bToridLow = "10000000000000000000000000000002";
  const bPhantasma = "20000000000000000000000000000001";
  const bGlaxion = "30000000000000000000000000000001";
  const bBraton = "40000000000000000000000000000001";
  const bIncomplete = "50000000000000000000000000000001";

  const builds = [
    [bToridTop, { weapon: "torid", mods: fullMods("serration"), evolutions: ["evo1", "evo2", "evo3", "evo4"], arcanes: ["primary_merciless"] }],
    [bToridLow, { weapon: "torid", mods: fullMods("heavy_caliber"), evolutions: ["evo1", "evo2", "evo3", "evo4"], arcanes: ["primary_deadhead"] }],
    [bPhantasma, { weapon: "phantasma_prime", mods: fullMods("primed_point_blank"), arcanes: ["primary_merciless"] }],
    [bGlaxion, { weapon: "tenet_glaxion", mods: fullMods("serration"), valence: "magnetic", arcanes: ["primary_merciless"] }],
    [bBraton, { weapon: "braton_prime", mods: fullMods("serration"), evolutions: ["evo1", "evo2", "evo3", "evo4"], arcanes: ["primary_merciless"] }],
    [bIncomplete, { weapon: "phantasma_prime", mods: ["primed_point_blank"], arcanes: [] }],
  ];
  for (const [id, rec] of builds) {
    await db.run("INSERT INTO entity_weapon_builds (id, at, record) VALUES (?, '2026-11-20', ?)", id, JSON.stringify(rec));
  }

  // Popularity: torid (500) > tenet_glaxion (200) > phantasma_prime (80), braton_prime (900, non-beam).
  for (const [subject, n] of [["all", 2000], ["torid", 500], ["tenet_glaxion", 200], ["phantasma_prime", 80], ["braton_prime", 900]]) {
    await db.run(
      "INSERT INTO record_daily_usage_summaries (day, event, subject, market, visitors, points, sampled) VALUES ('2026-11-26', ?, ?, 'all', ?, ?, ?)",
      subject === "all" ? "visitors" : "tested",
      subject,
      n,
      n,
      n,
    );
  }

  // Baseline scores: bToridTop (120 KPM, old engine), bToridLow (60 KPM, old engine),
  // bGlaxion (95 KPM, old engine), bPhantasma (already measured on eng-new -> skipped by default rescore!),
  // bBraton (150 KPM, old engine, non-beam -> excluded by tags=['beam']).
  const oldAt = iso(baseNow - 86_400_000);
  const seededScores = [
    [bToridLow, "standard_single_target", "cycle", "verified:eng-old", 60.0],
    [bToridTop, "standard_single_target", "cycle", "verified:eng-old", 120.0],
    [bToridTop, "standard_multi_target", "cycle", "verified:eng-old", 340.0],
    [bGlaxion, "standard_single_target", "base", "verified:eng-old", 95.0],
    [bPhantasma, "standard_single_target", "base", "verified:eng-new", 110.0],
    [bBraton, "standard_single_target", "cycle", "verified:eng-old", 150.0],
  ];
  for (const [id, ruler, mode, by, score] of seededScores) {
    await db.run(
      `INSERT INTO state_board_measurement_selection
         (identity, ruler, mode, measured_by, score, metric, cost_seconds, started_at, finished_at)
       VALUES (?, ?, ?, ?, ?, 'kpm', 1.2, ?, ?)`,
      id, ruler, mode, by, score, oldAt, oldAt,
    );
  }

  // 3. Planner verification: beam filter, engine-aware rescore, popularity -> score -> ruler ordering, SHA-256 identity parity.
  const preview = await previewBoardOrder(env, {
    zone: 0,
    engine: "eng-new",
    specification: { tags: ["beam"], policy: "rescore", sort: "popularity" },
  });
  assert.equal(preview.ok, true);
  assert(preview.summary.weapons_matched >= 50, `expected >=50 beam weapons, got ${preview.summary.weapons_matched}`);
  assert.equal(preview.summary.total_items, 4, "excludes non-beam Braton and already-verified Phantasma on eng-new");
  assert.deepEqual(
    preview.summary.preview.map((p) => `${p.weapon}:${p.identity.slice(-2)}:${p.ruler}`),
    [
      "torid:01:standard_single_target",
      "torid:02:standard_single_target",
      "torid:01:standard_multi_target",
      "tenet_glaxion:01:standard_single_target",
    ] === null ? [] : [
      // Within torid (pop 500): score 340 (multi) > score 120 (single) > score 60 (single), then tenet_glaxion (pop 200).
      "torid:01:standard_multi_target",
      "torid:01:standard_single_target",
      "torid:02:standard_single_target",
      "tenet_glaxion:01:standard_single_target",
    ],
  );

  // Verify computation hash equals canonical questionId("simulate", ...).
  const fullPlan = await planBoardOrder(db, { tags: ["beam"], policy: "rescore_all", pinned_weapons: ["phantasma_prime"] }, { engine: "eng-new" });
  assert.equal(fullPlan.items.length, 5, "rescore_all includes Phantasma on eng-new");
  assert.equal(fullPlan.items[0].weapon, "phantasma_prime", "pinned_weapons places Phantasma ahead of Torid");
  const expectedQid = await questionId("simulate", {
    record: builds.find(([id]) => id === bPhantasma)[1],
    ruler: "standard_single_target",
    mode: "base",
  });
  assert.equal(fullPlan.items[0].computation, expectedQid, "planner fast SHA-256 matches canonical questionId");

  // Verify `missing` policy finds unmeasured admissible cells and rejects incomplete builds.
  const missingPlan = await planBoardOrder(db, { weapons: ["phantasma_prime"], rulers: ["standard_single_target", "standard_multi_target"], modes: ["base"], policy: "missing" }, { engine: "eng-new" });
  assert.deepEqual(
    missingPlan.items.map((x) => `${x.identity}:${x.ruler}:${x.mode}`),
    [`${bPhantasma}:standard_multi_target:base`],
    "incomplete build excluded; already-measured single_target skipped; missing multi_target selected",
  );

  // 4. Admit order A in Zone 03, then order B + order C in Zone 00; verify FIFO, manual reorder, rezone, and cancellation rollback.
  const orderA = await createBoardOrder(env, {
    order_id: "order-zone03-beams",
    zone: 3,
    engine: "eng-new",
    why: "background beam rescore in zone 03",
    specification: { tags: ["beam"], policy: "rescore", sort: "popularity" },
  }, baseNow);
  assert.equal(orderA.ok && orderA.done, true);
  assert.equal(orderA.total_items, 4);

  // Order B (Glaxion only) and Order C (Torid only) in Zone 00.
  const orderB = await createBoardOrder(env, {
    order_id: "order-zone00-glaxion",
    zone: 0,
    engine: "eng-new",
    why: "glaxion check",
    specification: { weapons: ["tenet_glaxion"], policy: "rescore" },
  }, baseNow + 1000);
  const orderC = await createBoardOrder(env, {
    order_id: "order-zone00-torid",
    zone: 0,
    engine: "eng-new",
    why: "torid urgent check",
    specification: { weapons: ["torid"], policy: "rescore", sort: "popularity" },
  }, baseNow + 2000);
  assert.equal(orderB.ok && orderC.ok, true);

  // Initially in Zone 00: Order B was created before Order C, so Glaxion leads Zone 00.
  const headBeforeReorder = await f.nextPack(env, witness("peek1"), "eng-new", { n: 4, lease_ms: 60_000 }, baseNow + 3000);
  assert.deepEqual(
    headBeforeReorder.questions.map((q) => q.request.record.weapon),
    ["tenet_glaxion", "torid", "torid", "torid"],
  );
  await f.release(env, "dev-peek1", headBeforeReorder.lease);

  // Manually reorder Order C BEFORE Order B inside Zone 00!
  const reordered = await reorderBoardOrder(env, {
    order_id: "order-zone00-torid",
    before_order_id: "order-zone00-glaxion",
  }, baseNow + 4000);
  assert.equal(reordered.ok && reordered.done, true);

  // Verify Order C now dispatches ahead of Order B AND keeps its internal 340 -> 120 -> 60 score order!
  const headAfterReorder = await f.nextPack(env, witness("peek2"), "eng-new", { n: 4, lease_ms: 60_000 }, baseNow + 5000);
  assert.deepEqual(
    headAfterReorder.questions.map((q) => `${q.request.record.weapon}:${q.demands.find((d) => d.payload.order_id === "order-zone00-torid")?.payload.ordinal ?? "glax"}`),
    ["torid:1", "torid:2", "torid:3", "tenet_glaxion:glax"],
    "reorder moves Order C ahead of Order B while preserving Order C's 1..3 popularity/score order",
  );
  await f.release(env, "dev-peek2", headAfterReorder.lease);

  // Cancel Order B (Glaxion in Zone 00): shared Glaxion task must roll back losslessly to Order A's exact Zone 03 position!
  const glaxionQid = headAfterReorder.questions[3].question;
  const orderAItem4Pos = orderA.order_base + 4;
  const cancelledB = await cancelBoardOrder(env, { order_id: "order-zone00-glaxion" }, baseNow + 6000);
  assert.equal(cancelledB.ok && cancelledB.done, true);
  const rolledBack = await db.get("SELECT zone, zone_position, state FROM state_compute_work WHERE id = ?", glaxionQid);
  assert.equal(rolledBack.state, "open", "shared task remains open for Order A");
  assert.equal(rolledBack.zone, 3, "shared task demotes back to Order A's Zone 03");
  assert.equal(rolledBack.zone_position, orderAItem4Pos, "shared task snaps back to its exact ordinal position inside Order A");

  // Rezone Order A from Zone 03 to Zone 01, then update its reason.
  const rezonedA = await rezoneBoardOrder(env, { order_id: "order-zone03-beams", zone: 1 }, baseNow + 7000);
  assert.equal(rezonedA.ok && rezonedA.done && rezonedA.zone === 1, true);
  const glaxionInZ1 = await db.get("SELECT zone, zone_position FROM state_compute_work WHERE id = ?", glaxionQid);
  assert.equal(glaxionInZ1.zone, 1);
  assert.equal(glaxionInZ1.zone_position, rezonedA.order_base + 4);
  assert.equal((await updateBoardOrderReason(env, { order_id: "order-zone03-beams", why: "moved to zone 01" }, baseNow + 7500)).ok, true);

  // 5. Two-witness verification: old score remains until 2nd witness agrees, then overwrites in place and settles BOTH sharing orders!
  const pack1 = await f.nextPack(env, witness("vol1"), "eng-new", { n: 3, lease_ms: 60_000 }, baseNow + 8000);
  assert.equal(pack1.questions.length, 3, "takes all 3 Torid tasks in Zone 00");
  await f.answerPack(env, witness("vol1"), {
    lease: pack1.lease,
    engine: "eng-new",
    done: true,
    answers: pack1.questions.map((q, idx) => ({
      question: q.question,
      result: { score: [410.5, 145.25, 72.0][idx], metric: "kpm" },
      work: 5_000_000,
    })),
  }, baseNow + 9000);

  // After only 1 witness, published score on board MUST still be the old baseline (340.0)!
  const midScore = await db.get(
    "SELECT score, measured_by FROM state_board_measurement_selection WHERE identity = ? AND ruler = 'standard_multi_target' AND mode = 'cycle'",
    bToridTop,
  );
  assert.equal(midScore.score, 340.0, "old score stays intact until second independent witness agrees");
  assert.equal(midScore.measured_by, "verified:eng-old");

  // Second independent witness confirms!
  const pack2 = await f.nextPack(env, witness("vol2"), "eng-new", { n: 3, lease_ms: 60_000 }, baseNow + 10_000);
  assert.equal(pack2.questions.length, 3);
  await f.answerPack(env, witness("vol2"), {
    lease: pack2.lease,
    engine: "eng-new",
    done: true,
    answers: pack2.questions.map((q, idx) => ({
      question: q.question,
      result: { score: [410.5, 145.25, 72.0][idx], metric: "kpm" },
      work: 5_000_000,
    })),
  }, baseNow + 11_000);

  // Now scores overwrite in place, Order C auto-completes (3/3 settled), and Order A is 3/4 settled!
  const newMulti = await db.get(
    "SELECT score, measured_by, publication_zone FROM state_board_measurement_selection WHERE identity = ? AND ruler = 'standard_multi_target' AND mode = 'cycle'",
    bToridTop,
  );
  assert.equal(newMulti.score, 410.5);
  assert.equal(newMulti.measured_by, "verified:eng-new");
  assert.equal(newMulti.publication_zone, 0);

  const inspected = await inspectQueueAndOrders(env, baseNow + 12_000);
  const activeA = inspected.orders.find((o) => o.id === "order-zone03-beams");
  assert(activeA, "Order A remains active with 1 Glaxion item left");
  assert.equal(activeA.settled_items, 3, "shared Torid tasks settled Order A's 3 Torid items at the same time");
  assert.equal(activeA.queued_items, 1);
  assert.equal(activeA.zone, 1);
  const endedC = inspected.ended.find((o) => o.id === "order-zone00-torid");
  assert(endedC && endedC.state === "completed", "Order C automatically transitioned to completed");
  assert.equal(BOARD_ORDER_CATALOG.weapons.length > 500, true);

  // 6. Protocol 8 syncRoute (including WFSIM_SYNC_PROC=1 stored procedure) leases and settles remaining Order A item.
  const accounts = await (await import("./pg/test_db.mjs")).testDb("accounts");
  try {
    forgetWitnesses();
    const syncEnv = {
      LIBRARY: db,
      ACCOUNTS: accounts,
      FACTORY_TOKEN: "secret-token",
      ASSETS: { fetch: async () => new Response(JSON.stringify({ engine: "eng-new", release: "rel-1" })) },
    };
    const devA = "a".repeat(24), devB = "b".repeat(24);
    const callSync = async (verifier, ip, extra = {}) => (await syncRoute(
      new Request("https://x/api/board/sync", {
        method: "POST",
        headers: { "cf-connecting-ip": ip },
        body: JSON.stringify({
          verifier,
          engine: "eng-new",
          protocol: PROTOCOL,
          consent: { v: 1, at: "2026-10-08T08:00:00.000Z" },
          lanes: 4,
          want_ms: 600_000,
          ...extra,
        }),
      }),
      syncEnv,
    )).json();

    const s1 = await callSync(devA, "203.0.113.10");
    assert.equal(s1.pack?.tasks?.length, 1, "Protocol 8 leases remaining Order A Glaxion item");
    assert.equal(s1.pack.tasks[0].record.weapon, "tenet_glaxion");
    await db.run("UPDATE entity_compute_devices SET next_at = NULL WHERE id = ?", devA);
    await callSync(devA, "203.0.113.10", {
      results: [{ lease: s1.pack.lease, question: s1.pack.tasks[0].question, score: 108.5, metric: "kpm", work: 5_000_000, compute_ms: 800 }],
    });

    const s2 = await callSync(devB, "198.51.100.20");
    assert.equal(s2.pack?.tasks?.length, 1);
    await db.run("UPDATE entity_compute_devices SET next_at = NULL WHERE id = ?", devB);
    await callSync(devB, "198.51.100.20", {
      results: [{ lease: s2.pack.lease, question: s2.pack.tasks[0].question, score: 108.5, metric: "kpm", work: 5_000_000, compute_ms: 800 }],
    });

    const glaxScore = await db.get(
      "SELECT score, measured_by, publication_zone FROM state_board_measurement_selection WHERE identity = ? AND ruler = 'standard_single_target' AND mode = 'base'",
      bGlaxion,
    );
    assert.equal(glaxScore.score, 108.5);
    assert.equal(glaxScore.measured_by, "verified:eng-new");
    assert.equal(glaxScore.publication_zone, 1);

    const finalInspect = await inspectQueueAndOrders(env, baseNow + 20_000);
    assert.equal(finalInspect.orders.length, 0, "Order A completed after Protocol 8 settlement");
    assert(finalInspect.ended.some((o) => o.id === "order-zone03-beams" && o.state === "completed"));
  } finally {
    await accounts.close();
  }

  // 8. Automatic dual-watermark board-order refill (ready low -> high hysteresis,
  //    excluding leased/verifying rows from ready, crossing orders in zone/base order).
  {
    const refillNow = baseNow + 60_000;
    const extraBuilds = [
      ["60000000000000000000000000000001", { weapon: "torid", mods: fullMods("shred"), evolutions: ["evo1", "evo2", "evo3", "evo4"], arcanes: ["primary_merciless"] }],
      ["60000000000000000000000000000002", { weapon: "torid", mods: fullMods("heavy_caliber"), evolutions: ["evo1", "evo2", "evo3", "evo4"], arcanes: ["primary_merciless"] }],
      ["60000000000000000000000000000003", { weapon: "torid", mods: fullMods("galvanized_aptitude"), evolutions: ["evo1", "evo2", "evo3", "evo4"], arcanes: ["primary_merciless"] }],
      ["60000000000000000000000000000004", { weapon: "torid", mods: fullMods("vile_acceleration"), evolutions: ["evo1", "evo2", "evo3", "evo4"], arcanes: ["primary_merciless"] }],
      ["60000000000000000000000000000005", { weapon: "tenet_glaxion", mods: fullMods("shred"), valence: "magnetic", arcanes: ["primary_merciless"] }],
      ["60000000000000000000000000000006", { weapon: "tenet_glaxion", mods: fullMods("heavy_caliber"), valence: "magnetic", arcanes: ["primary_merciless"] }],
      ["60000000000000000000000000000007", { weapon: "tenet_glaxion", mods: fullMods("galvanized_aptitude"), valence: "magnetic", arcanes: ["primary_merciless"] }],
      ["60000000000000000000000000000008", { weapon: "tenet_glaxion", mods: fullMods("vile_acceleration"), valence: "magnetic", arcanes: ["primary_merciless"] }],
    ];
    for (const [id, rec] of extraBuilds) {
      await db.run("INSERT INTO entity_weapon_builds (id, at, record) VALUES (?, '2026-11-20', ?)", id, JSON.stringify(rec));
    }

    // Create two staged orders with admit_limit: 1 (each has 1 initially admitted + 3 staged pending items).
    const z0 = await createBoardOrder(env, {
      order_id: "order-refill-z0",
      zone: 0,
      why: "refill z0",
      engine: "eng-new",
      admit_limit: 1,
      specification: { policy: "missing", build_ids: extraBuilds.slice(0, 4).map(([id]) => id), rulers: ["standard_single_target"], modes: ["cycle"] },
    }, refillNow);
    const z1 = await createBoardOrder(env, {
      order_id: "order-refill-z1",
      zone: 1,
      why: "refill z1",
      engine: "eng-new",
      admit_limit: 1,
      specification: { policy: "missing", build_ids: extraBuilds.slice(4, 8).map(([id]) => id), rulers: ["standard_single_target"], modes: ["base"] },
    }, refillNow + 1_000);
    assert.equal(z0.total_items, 4);
    assert.equal(z0.admitted_items, 1);
    assert.equal(z0.state, "admitting");
    assert.equal(z1.total_items, 4);
    assert.equal(z1.admitted_items, 1);
    assert.equal(z1.state, "admitting");
    assert.equal(await countReadyInPool(db, refillNow), 2);

    const refill = createBoardOrderRefill();
    const mkDials = (over = {}) => ({
      board_order_refill_on: 1,
      board_order_refill_low: 3,
      board_order_refill_high: 6,
      board_order_refill_slice: 2,
      ...over,
    });

    const boundedDb = Object.create(db);
    boundedDb.prepare = sql => {
      if (sql.includes("AS busy_ceiling")) return { first: async () => ({ zones: [[0, 900000]], busy_ceiling: 200000 }) };
      assert.ok(!sql.includes("led_ids AS MATERIALIZED"), "an above-watermark proof skips the exact inventory scan");
      return db.prepare(sql);
    };
    const standby = await refill.step({ ...env, LIBRARY: boundedDb }, { engine: "eng-new", now: refillNow, dials: mkDials() });
    assert.deepEqual(standby.bounds, { min: 700000, max: 900000 });
    assert.equal(standby.mode, "idle");
    assert.equal(standby.admitted, 0);

    // Disabled switch admits nothing.
    const rOff = await refill.step(env, { engine: "eng-new", now: refillNow, dials: mkDials({ board_order_refill_on: 0 }) });
    assert.equal(rOff.mode, "disabled");
    assert.equal(rOff.admitted, 0);
    assert.equal(await countReadyInPool(db, refillNow), 2);

    // ready=2 < low=3 -> latches refilling=true, admits slice=2 from zone 0 first (ready becomes 4).
    const r1 = await refill.step(env, { engine: "eng-new", now: refillNow, dials: mkDials() });
    assert.equal(r1.mode, "admitted");
    assert.equal(r1.admitted, 2);
    assert.equal(r1.order_id, "order-refill-z0");
    assert.equal(r1.refilling, true, "must stay latched while ready (4) < high (6)");
    assert.equal(await countReadyInPool(db, refillNow), 4);

    // ready=4 is >= low=3, but refilling is latched true -> admits 2 more (1 remaining from z0 + 1 from z1) to reach high=6!
    const r2 = await refill.step(env, { engine: "eng-new", now: refillNow, dials: mkDials() });
    assert.equal(r2.mode, "admitted");
    assert.equal(r2.admitted, 2);
    assert.equal(r2.order_id, "order-refill-z1", "must cross into next admitting order in zone order");
    assert.equal(r2.refilling, false, "must unlatch once projected ready reaches high=6");
    assert.equal(await countReadyInPool(db, refillNow), 6);

    // Simulate 2 tasks leased (computing) and 1 task answered (verifying): open is still 6, but ready drops to 3 (>= low=3).
    const openIds = (await db.all("SELECT id FROM state_compute_scheduling WHERE state = 'open' ORDER BY task_id ASC")).map((r) => r.id);
    assert.equal(openIds.length, 6);
    await db.run(
      "UPDATE state_compute_scheduling SET leased_to = 'dev-x', lease_until = ? WHERE id IN (?, ?)",
      iso(refillNow + 600_000),
      openIds[0],
      openIds[1],
    );
    await db.run(
      "INSERT INTO state_task_answer_heads (question, engine) VALUES (?, 'eng-new')",
      openIds[2],
    );
    assert.equal(await countReadyInPool(db, refillNow), 3, "leased and verifying rows must not count as ready");

    // While unlatched and ready (3) >= low (3), refill must stay idle (hysteresis!).
    const rIdle = await refill.step(env, { engine: "eng-new", now: refillNow, dials: mkDials() });
    assert.equal(rIdle.mode, "idle");
    assert.equal(rIdle.admitted, 0);
    assert.equal(rIdle.refilling, false);

    // Lease one more row so ready drops to 2 (< low=3) -> triggers refill again and drains remaining 2 items from z1.
    await db.run(
      "UPDATE state_compute_scheduling SET leased_to = 'dev-y', lease_until = ? WHERE id = ?",
      iso(refillNow + 600_000),
      openIds[3],
    );
    assert.equal(await countReadyInPool(db, refillNow), 2);
    const r3 = await refill.step(env, { engine: "eng-new", now: refillNow, dials: mkDials() });
    assert.equal(r3.mode, "admitted");
    assert.equal(r3.admitted, 2);
    assert.equal(r3.order_id, "order-refill-z1");
    assert.equal(await countReadyInPool(db, refillNow), 4);

    // No admitting orders left -> empty & unlatched.
    const rEmpty = await refill.step(env, { engine: "eng-new", now: refillNow, dials: mkDials() });
    assert.equal(rEmpty.mode, "empty");
    assert.equal(rEmpty.refilling, false);
  }

  // 9. Deployed daemon role can refill a board-order item whose prior round was cancelled by an active order cut.
  {
    const cutNow = baseNow + 120_000;
    const cutBuilds = [
      ["60000000000000000000000000000009", { weapon: "torid", mods: fullMods("bladed_rounds"), evolutions: ["evo1", "evo2", "evo3", "evo4"], arcanes: ["primary_merciless"] }],
      ["6000000000000000000000000000000a", { weapon: "torid", mods: fullMods("argon_scope"), evolutions: ["evo1", "evo2", "evo3", "evo4"], arcanes: ["primary_merciless"] }],
    ];
    for (const [id, rec] of cutBuilds) {
      await db.run("INSERT INTO entity_weapon_builds (id, at, record) VALUES (?, '2026-11-20', ?)", id, JSON.stringify(rec));
    }
    const priorReq = {
      record: cutBuilds[1][1],
      ruler: "standard_single_target",
      mode: "cycle",
    };
    const priorQuestion = await questionId("simulate", priorReq);
    const priorAt = iso(cutNow - 60_000);
    const prunedBuildId = "6000000000000000000000000000000b";
    const prunedRec = { weapon: "torid", mods: fullMods("speed_trigger"), evolutions: ["evo1", "evo2", "evo3", "evo4"], arcanes: ["primary_merciless"] };
    await db.run("INSERT INTO entity_weapon_builds (id, at, record) VALUES (?, '2026-11-10', ?)", prunedBuildId, JSON.stringify(prunedRec));
    const prunedReq = { record: prunedRec, ruler: "standard_single_target", mode: "cycle" };
    const prunedQuestion = await questionId("simulate", prunedReq);
    await db.run("INSERT INTO entity_compute_specs (id, verb, request) VALUES (?, 'simulate', ?)", prunedQuestion, canon(prunedReq));
    await db.run(
      "INSERT INTO entity_compute_tasks (computation, generation, created_at, reason) VALUES (?, 1, ?, 'request')",
      prunedQuestion,
      priorAt,
    );
    await db.run("INSERT INTO entity_compute_specs (id, verb, request) VALUES (?, 'simulate', ?)", priorQuestion, canon(priorReq));
    const priorTask = await db.get(
      "INSERT INTO entity_compute_tasks (computation, generation, created_at, reason) VALUES (?, 1, ?, 'legacy_sweep') RETURNING id",
      priorQuestion,
      priorAt,
    );
    await db.run(
      `INSERT INTO state_compute_scheduling (id, verb, task_id, state, due_at, opened_at, zone, zone_position, producer)
       VALUES (?, 'simulate', ?, 'open', ?, ?, 3, ?, 'sweep')`,
      priorQuestion,
      priorTask.id,
      priorAt,
      priorAt,
      priorTask.id,
    );
    const cutMeta = JSON.stringify({
      id: "cut-refill-role",
      cut_at: iso(cutNow),
      task_cutoff: Number(priorTask.id),
      keep_boundary: [2, 0, ""],
      source: {},
    });
    const cutIndexes = readFileSync(new URL("../worker/pg/order_cut_indexes.sql", import.meta.url), "utf8");
    await db.exec(cutIndexes.replaceAll("INDEX CONCURRENTLY", "INDEX"));
    await db.run("SELECT compute_order_cut_stage((?::text)::jsonb)", cutMeta);
    await db.run("SELECT compute_order_cut_capture('cut-refill-role')");
    await db.run("SELECT compute_order_cut_activate('cut-refill-role', 0, encode(sha256(''::bytea), 'hex'))");

    const cutOrder = await createBoardOrder(env, {
      order_id: "order-refill-cut",
      zone: 1,
      why: "refill across order cut",
      engine: "eng-new",
      admit_limit: 1,
      specification: {
        policy: "missing",
        build_ids: cutBuilds.map(([id]) => id),
        rulers: ["standard_single_target"],
        modes: ["cycle"],
      },
    }, cutNow + 5_000);
    assert.equal(cutOrder.admitted_items, 1);
    assert.equal(cutOrder.state, "admitting");

    const grants = readFileSync(new URL("../deploy/factoryd_grants.sql", import.meta.url), "utf8");
    const schema = (await db.get("SELECT current_schema() AS name")).name;
    await db.exec(`DO $$ BEGIN IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'wfsim_factoryd') THEN CREATE ROLE wfsim_factoryd; END IF; END $$;
      GRANT USAGE ON SCHEMA ${schema} TO wfsim_factoryd;`);
    await db.exec([...grants.matchAll(/GRANT (?!CONNECT)[^;]+;/g)].map((m) => m[0]).join("\n"));
    await db.exec("SET ROLE wfsim_factoryd");
    try {
      const admitted = await admitBoardOrderSlice(env, {
        order_id: "order-refill-cut",
        limit: 1,
        engine: "eng-new",
      }, cutNow + 10_000);
      assert.equal(admitted.ok, true);
      assert.equal(admitted.admitted, 1);
      assert.equal(admitted.done, true);
    } finally {
      await db.exec("RESET ROLE");
    }
    const cancelledRow = await db.get(
      "SELECT cut_id FROM record_compute_order_cancellations WHERE question = ? AND task_id = ?",
      priorQuestion,
      priorTask.id,
    );
    assert.equal(cancelledRow?.cut_id, "cut-refill-role");

    // Post-cut Zone >= keep_zone orders must admit computations whose pre-cut
    // scheduling row was archived while entity_compute_specs/tasks remained.
    const postCutAutofill = await createBoardOrder(env, {
      order_id: "order-refill-cut-pruned",
      zone: 21,
      why: "post-cut autofill over archived pre-cut task",
      engine: "eng-new",
      admit_limit: 10,
      specification: {
        policy: "missing",
        build_ids: [prunedBuildId],
        rulers: ["standard_single_target"],
        modes: ["cycle"],
      },
    }, cutNow + 20_000);
    assert.equal(postCutAutofill.admitted_items, 1);
    assert.equal(postCutAutofill.state, "active");
    const prunedSched = await db.get("SELECT state, zone FROM state_compute_scheduling WHERE id = ?", prunedQuestion);
    assert.equal(prunedSched?.state, "open");
    assert.equal(Number(prunedSched?.zone), 21);
  }

  // 10. Stale required_engine rollover on engine release: open board_order and
  //     board_review tasks pinned to retired engines advance to the served engine
  //     under wfsim_factoryd privileges, orphaned stale-engine rows with zero live
  //     consumers are withdrawn via factory_restate, non-board live pins stay
  //     untouched, pagination visits all rows without gaps, and idle ticks skip DB.
  {
    const rollNow = baseNow + 180_000;
    const rollBuilds = [
      ["70000000000000000000000000000001", { weapon: "torid", mods: fullMods("critical_delay"), evolutions: ["evo1", "evo2", "evo3", "evo4"], arcanes: ["primary_merciless"] }],
      ["70000000000000000000000000000002", { weapon: "torid", mods: fullMods("hammer_shot"), evolutions: ["evo1", "evo2", "evo3", "evo4"], arcanes: ["primary_merciless"] }],
      ["70000000000000000000000000000003", { weapon: "torid", mods: fullMods("vile_precision"), evolutions: ["evo1", "evo2", "evo3", "evo4"], arcanes: ["primary_merciless"] }],
    ];
    for (const [id, rec] of rollBuilds) {
      await db.run("INSERT INTO entity_weapon_builds (id, at, record) VALUES (?, '2026-11-20', ?)", id, JSON.stringify(rec));
      await db.run(
        "INSERT INTO state_board_measurement_selection (identity, ruler, mode, measured_by, score, metric, cost_seconds, started_at, finished_at) VALUES (?, 'standard_single_target', 'cycle', 'verified:eng-old', 100.0, 'kills_per_minute', 1.0, '2026-11-20', '2026-11-20')",
        id,
      );
    }

    const oldOrd = await createBoardOrder(env, {
      order_id: "order-rollover-old",
      zone: 1,
      why: "rescore pinned to eng-old",
      engine: "eng-old",
      admit_limit: 10,
      specification: { policy: "rescore_all", build_ids: rollBuilds.map(([id]) => id), rulers: ["standard_single_target"], modes: ["cycle"] },
    }, rollNow);
    assert.equal(oldOrd.ok, true);
    assert.equal(oldOrd.admitted, 3);

    const ordQs = await db.all(
      "SELECT i.ordinal, i.computation, s.required_engine, s.producer FROM relation_board_order_items i JOIN state_compute_scheduling s ON s.id = i.computation WHERE i.order_id = 'order-rollover-old' ORDER BY i.ordinal",
    );
    assert.equal(ordQs.length, 3);
    assert.ok(ordQs.every((r) => r.required_engine === "eng-old"), "rescore order starts pinned to eng-old");

    // Turn ordinal 2 into an orphaned stale-engine row (zero live consumers).
    const orphanQ = ordQs[1].computation;
    await db.run("UPDATE relation_task_consumers SET state = 'withdrawn' WHERE question = ?", orphanQ);
    // Turn ordinal 3 into a Zone 0 board_review row pinned to eng-old.
    const reviewQ = ordQs[2].computation;
    await db.run("UPDATE state_compute_scheduling SET producer = 'board_review', zone = 0 WHERE id = ?", reviewQ);

    // Seed a non-board live task pinned to eng-old (must stay untouched).
    const userQ = await facts().demand(env, {
      producer: "user_calculation",
      ref: "user-rollover-keep",
      verb: "simulate",
      request: { record: rollBuilds[0][1], ruler: "demolisher", mode: "cycle" },
      due_in_ms: 3_600_000,
      force: true,
      payload: { request_id: "user-rollover-keep" },
    }, "eng-old", rollNow);
    assert.equal((await db.get("SELECT required_engine FROM state_compute_scheduling WHERE id = ?", userQ)).required_engine, "eng-old");

    // Pre-rollover, rebuild dispatch phases after section 9's order cut so we
    // exercise the production factory_phase_candidates path, and confirm stale
    // eng-old board_order tasks cannot dispatch to eng-current.
    await db.run("SELECT factory_build_phase_page(1000)");
    const prePick = await facts().nextPack(env, { device: "dev-roll-1", owner: "own-roll-1", net: "net-roll-1", lanes: 4 }, "eng-current", {
      n: 20, lease_ms: 60_000, producer: "board_order",
    }, rollNow);
    assert.ok(!prePick || !prePick.questions.some((q) => q.question === ordQs[0].computation),
      "stale eng-old board_order row must not dispatch to eng-current before rollover");

    // Execute paginated rollover under the deployed wfsim_factoryd role.
    const rollover = createStaleEngineRollover({ pageSize: 2, settleDelayMs: 120_000, recheckMs: 900_000 });
    let totalAdvanced = 0, totalWithdrawn = 0, steps = 0;
    await db.exec("SET ROLE wfsim_factoryd");
    try {
      while (steps < 40) {
        const res = await rollover.step(env, { engine: "eng-current", now: rollNow + steps * 1_000 });
        totalAdvanced += res.advanced;
        totalWithdrawn += res.withdrawn;
        steps++;
        if (!res.sweeping) break;
      }
    } finally {
      await db.exec("RESET ROLE");
    }
    assert.ok(steps >= 2, `pagination must span multiple pages with pageSize=2 (took ${steps})`);
    assert.ok(totalAdvanced >= 2, `must advance live board_order and board_review rows (got ${totalAdvanced})`);
    assert.equal(totalWithdrawn, 1, "must withdraw the orphaned stale-engine row");

    assert.equal((await db.get("SELECT required_engine FROM state_compute_scheduling WHERE id = ?", ordQs[0].computation)).required_engine, "eng-current");
    assert.equal((await db.get("SELECT required_engine FROM state_compute_scheduling WHERE id = ?", reviewQ)).required_engine, "eng-current");
    assert.equal((await db.get("SELECT state FROM state_compute_scheduling WHERE id = ?", orphanQ)).state, "withdrawn");
    assert.equal(Number((await db.get("SELECT count(*)::bigint AS n FROM state_compute_dispatch_phases WHERE question = ?", orphanQ)).n), 0,
      "withdrawn orphan must leave state_compute_dispatch_phases");
    assert.equal((await db.get("SELECT required_engine FROM state_compute_scheduling WHERE id = ?", userQ)).required_engine, "eng-old",
      "non-board live task must keep its required_engine");

    // Unblocked board_order row is immediately dispatchable to eng-current.
    const postPick = await facts().nextPack(env, { device: "dev-roll-2", owner: "own-roll-2", net: "net-roll-2", lanes: 4 }, "eng-current", {
      n: 20, lease_ms: 60_000, producer: "board_order",
    }, rollNow + 30_000);
    assert.ok(postPick && postPick.questions.some((q) => q.question === ordQs[0].computation),
      "unblocked board_order row must be dispatchable to eng-current after rollover");

    // Steady-state idle makes zero DB calls until settleDelayMs.
    let dbTouched = false;
    const guardDb = Object.create(db);
    guardDb.prepare = () => { dbTouched = true; throw new Error("idle rollover must not query DB"); };
    const idleRes = await rollover.step({ ...env, LIBRARY: guardDb }, { engine: "eng-current", now: rollNow + 60_000 });
    assert.equal(idleRes.mode, "idle");
    assert.equal(dbTouched, false);

    // Engine release change immediately triggers a fresh sweep.
    const nextRes = await rollover.step(env, { engine: "eng-next", now: rollNow + 65_000 });
    assert.notEqual(nextRes.mode, "idle", "engine change must start a fresh sweep immediately");
    while (rollover.state().sweeping) {
      await rollover.step(env, { engine: "eng-next", now: rollNow + 66_000 });
    }
    assert.equal((await db.get("SELECT required_engine FROM state_compute_scheduling WHERE id = ?", ordQs[0].computation)).required_engine, "eng-next");
    assert.equal((await db.get("SELECT required_engine FROM state_compute_scheduling WHERE id = ?", reviewQ)).required_engine, "eng-next");
  }

  // 11. Scientific cross-scenario coverage auto-fill (Zone 20 base cross-fill +
  //     Zone 21 same-family variant fill): verifies catalog family metadata,
  //     graceful no_rank_index fallback, wfsim_factoryd grants, missing-partition
  //     boost, rank-1-rivenless-first & popularity & aim-tier ordering, same-family
  //     isolation, deduplication against measured & Zone 01 items, anti-preemption
  //     against Zones 00/01, buffer cap, idle zero-DB cooldown, and automatic
  //     discovery of newly added benchmarks and ladder rungs.
  {
    assert.deepEqual([AUTOFILL_BASE_ZONE, AUTOFILL_FAMILY_ZONE], [20, 21]);
    const autoNow = baseNow + 360_000;
    const realTopology = classifyRulers(BOARD_ORDER_CATALOG);
    assert.ok(realTopology.baseRulers.length >= 4, "catalog must expose all base benchmarks");
    assert.ok(realTopology.baseRulers[0].primary === true, "primary base benchmark must lead");
    assert.ok(realTopology.variantsByBase.get("standard_single_target").length >= 11, "single-target family variants must be classified");
    const sstVariants = realTopology.variantsByBase.get("standard_single_target");
    for (let i = 1; i < sstVariants.length; i++) {
      assert.ok(sstVariants[i - 1].aimTier <= sstVariants[i].aimTier, "family variants must sort full-aim before half/body aim");
    }

    const mkAutoDials = (over = {}) => ({
      board_autofill_on: 1,
      board_autofill_max_open: 20,
      board_autofill_batch: 10,
      board_autofill_top_base: 2,
      board_autofill_top_family: 1,
      board_autofill_library_on: 0,
      board_autofill_queue_ceiling: 1_500_000,
      ...over,
    });

    // Without state_board_rank_winners installed, auto-fill skips cleanly.
    const noRankFill = createBoardCoverageFill({ recheckMs: 60_000 });
    const noRankRes = await noRankFill.step(env, { engine: "eng-auto", now: autoNow, dials: mkAutoDials() });
    assert.equal(noRankRes.mode, "no_rank_index");
    assert.equal(noRankRes.created, 0);

    // Install production rank winner/partition tables and re-apply factoryd grants.
    await db.exec(`
      CREATE TABLE IF NOT EXISTS state_board_rank_partitions (
        weapon TEXT COLLATE "C" NOT NULL,
        ruler TEXT COLLATE "C" NOT NULL,
        complete BOOLEAN NOT NULL DEFAULT true,
        PRIMARY KEY (weapon, ruler)
      );
      CREATE TABLE IF NOT EXISTS state_board_rank_winners (
        weapon TEXT COLLATE "C" NOT NULL,
        ruler TEXT COLLATE "C" NOT NULL,
        identity TEXT COLLATE "C" NOT NULL,
        mode TEXT COLLATE "C" NOT NULL,
        mode_order BIGINT NOT NULL DEFAULT 0,
        shape TEXT COLLATE "C" NOT NULL,
        floor TEXT COLLATE "C" NOT NULL,
        def BOOLEAN NOT NULL DEFAULT false,
        score DOUBLE PRECISION NOT NULL,
        riven BOOLEAN NOT NULL,
        page TEXT COLLATE "C" NOT NULL DEFAULT '{}',
        PRIMARY KEY (weapon, ruler, shape)
      );
      CREATE INDEX IF NOT EXISTS board_rank_winner_floor ON state_board_rank_winners (weapon, ruler, floor, score DESC);
      CREATE INDEX IF NOT EXISTS board_rank_winner_order ON state_board_rank_winners (weapon, ruler, score DESC, def DESC, identity, mode_order);
    `);
    const grantsSql = readFileSync(new URL("../deploy/factoryd_grants.sql", import.meta.url), "utf8");
    await db.exec(grantsSql.replace(/GRANT CONNECT ON DATABASE wfsim TO wfsim_factoryd;\s*/g, ""));

    const miniCatalog = {
      main_slots: 8,
      stance_mods: [],
      rulers: [
        { id: "standard_single_target", name: "SST", base: "standard_single_target", cell: [], primary: true, allows_exilus: true, requires_full_mods: true, requires_full_evolutions: true, requires_full_arcanes: true },
        { id: "standard_single_target__aimed_half", name: "SST Half", base: "standard_single_target", cell: [["shooting", "aimed_half"]], primary: false, allows_exilus: true, requires_full_mods: true, requires_full_evolutions: true, requires_full_arcanes: true },
        { id: "standard_single_target__aimed_body", name: "SST Body", base: "standard_single_target", cell: [["shooting", "aimed_body"]], primary: false, allows_exilus: true, requires_full_mods: true, requires_full_evolutions: true, requires_full_arcanes: true },
        { id: "standard_single_target__sp200", name: "SST SP200", base: "standard_single_target", cell: [["scene", "sp200"]], primary: false, allows_exilus: true, requires_full_mods: true, requires_full_evolutions: true, requires_full_arcanes: true },
        { id: "standard_multi_target", name: "SMT", base: "standard_multi_target", cell: [], primary: false, allows_exilus: true, requires_full_mods: true, requires_full_evolutions: true, requires_full_arcanes: true },
        { id: "standard_multi_target__sp200", name: "SMT SP200", base: "standard_multi_target", cell: [["scene", "sp200"]], primary: false, allows_exilus: true, requires_full_mods: true, requires_full_evolutions: true, requires_full_arcanes: true },
        { id: "standard_multi_target__aimed_body", name: "SMT Body", base: "standard_multi_target", cell: [["shooting", "aimed_body"]], primary: false, allows_exilus: true, requires_full_mods: true, requires_full_evolutions: true, requires_full_arcanes: true },
      ],
      weapons: [
        { id: "torid", name: "Torid", weapon_class: "primary", tags: ["incarnon"], modes: ["base", "cycle"], evolution_tiers: 4, arcane_seats: 1, board_calibrated: true },
        { id: "braton_prime", name: "Braton Prime", weapon_class: "primary", tags: ["incarnon"], modes: ["base", "cycle"], evolution_tiers: 4, arcane_seats: 1, board_calibrated: true },
        { id: "rauta_prime", name: "Rauta Prime", weapon_class: "primary", tags: [], modes: ["base"], evolution_tiers: 0, arcane_seats: 1, board_calibrated: true },
      ],
    };

    // Popularity: torid (5000) > braton_prime (900) > rauta_prime (50).
    await db.run("INSERT INTO record_daily_usage_summaries (day, event, subject, market, visitors, points, sampled) VALUES ('2026-11-26', 'tested', 'torid', 'all', 5000, 5000, 5000) ON CONFLICT (day, event, subject, market) DO UPDATE SET visitors = 5000");
    await db.run("INSERT INTO record_daily_usage_summaries (day, event, subject, market, visitors, points, sampled) VALUES ('2026-11-26', 'tested', 'braton_prime', 'all', 900, 900, 900) ON CONFLICT (day, event, subject, market) DO UPDATE SET visitors = 900");
    await db.run("INSERT INTO record_daily_usage_summaries (day, event, subject, market, visitors, points, sampled) VALUES ('2026-11-26', 'tested', 'rauta_prime', 'all', 50, 50, 50) ON CONFLICT (day, event, subject, market) DO UPDATE SET visitors = 50");

    // Seed builds: rivenless #1 and #2 for torid, riven #1 for torid, rivenless #1 for braton_prime,
    // rivenless #1 for rauta_prime (missing SMT partition), plus a distinct SMT winner for torid.
    const autoBuilds = [
      ["80000000000000000000000000000001", { weapon: "torid", mods: fullMods("serration"), evolutions: ["e1", "e2", "e3", "e4"], arcanes: ["primary_crux"] }],
      ["80000000000000000000000000000002", { weapon: "torid", mods: fullMods("heavy_caliber"), evolutions: ["e1", "e2", "e3", "e4"], arcanes: ["primary_deadhead"] }],
      ["80000000000000000000000000000003", { weapon: "torid", mods: fullMods("galvanized_chamber"), evolutions: ["e1", "e2", "e3", "e4"], arcanes: ["primary_merciless"], riven_pos: ["multishot", "critical_damage"] }],
      ["80000000000000000000000000000004", { weapon: "torid", mods: fullMods("primed_shred"), evolutions: ["e1", "e2", "e3", "e4"], arcanes: ["primary_crux"] }],
      ["80000000000000000000000000000005", { weapon: "braton_prime", mods: fullMods("serration"), evolutions: ["e1", "e2", "e3", "e4"], arcanes: ["primary_crux"] }],
      ["80000000000000000000000000000006", { weapon: "rauta_prime", mods: fullMods("primed_point_blank"), arcanes: ["shotgun_vendetta"] }],
    ];
    for (const [id, rec] of autoBuilds) {
      await db.run("INSERT INTO entity_weapon_builds (id, at, record) VALUES (?, '2026-11-26', ?)", id, JSON.stringify(rec));
    }

    // Existing partitions: torid and braton_prime already have SMT partition; rauta_prime does NOT!
    for (const [w, r] of [
      ["torid", "standard_single_target"], ["torid", "standard_multi_target"],
      ["braton_prime", "standard_single_target"], ["braton_prime", "standard_multi_target"],
      ["rauta_prime", "standard_single_target"],
    ]) {
      await db.run("INSERT INTO state_board_rank_partitions (weapon, ruler) VALUES (?, ?) ON CONFLICT DO NOTHING", w, r);
    }

    // Seed winners in state_board_rank_winners.
    const insertWinner = async (weapon, ruler, identity, mode, riven, score, shape) => {
      await db.run(
        `INSERT INTO state_board_rank_winners (weapon, ruler, identity, mode, shape, floor, score, riven)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)`,
        weapon, ruler, identity, mode, shape, JSON.stringify([weapon, mode, riven]), score, riven,
      );
      await db.run(
        `INSERT INTO state_board_measurement_selection (identity, ruler, mode, measured_by, score, metric, cost_seconds, started_at, finished_at)
         VALUES (?, ?, ?, 'verified:eng-auto', ?, 'kills_per_minute', 1.0, '2026-11-26', '2026-11-26') ON CONFLICT DO NOTHING`,
        identity, ruler, mode, score,
      );
    };
    await insertWinner("torid", "standard_single_target", "80000000000000000000000000000001", "cycle", false, 50.0, "s1");
    await insertWinner("torid", "standard_single_target", "80000000000000000000000000000002", "cycle", false, 48.0, "s2");
    await insertWinner("torid", "standard_single_target", "80000000000000000000000000000003", "cycle", true, 80.0, "s3");
    await insertWinner("torid", "standard_multi_target", "80000000000000000000000000000004", "cycle", false, 140.0, "s4");
    await insertWinner("braton_prime", "standard_single_target", "80000000000000000000000000000005", "cycle", false, 35.0, "s5");
    await insertWinner("rauta_prime", "standard_single_target", "80000000000000000000000000000006", "base", false, 28.0, "s6");

    // Pre-existing Zone 01 order already asks for torid #1 on standard_multi_target (must be deduped!).
    const z1Pre = await createBoardOrder(env, {
      order_id: "order-autofill-z01-pre",
      zone: 1,
      why: "existing z01 order",
      engine: "eng-auto",
      admit_limit: 10,
      specification: { policy: "missing", builds: "explicit", build_ids: ["80000000000000000000000000000001"], rulers: ["standard_multi_target"], modes: ["cycle"] },
    }, autoNow);
    assert.equal(z1Pre.ok, true);
    assert.equal(z1Pre.admitted, 1);

    const fill = createBoardCoverageFill({
      catalog: miniCatalog,
      maxFloorsPerQuery: 32,
      maxPagesPerStep: 4,
      recheckMs: 600_000,
    });

    // Disabled dial produces zero work.
    const disabledRes = await fill.step(env, { engine: "eng-auto", now: autoNow, dials: mkAutoDials({ board_autofill_on: 0 }) });
    assert.equal(disabledRes.mode, "disabled");
    assert.equal(disabledRes.created, 0);

    // Run Wave 1 (Zone 20 base #1 rivenless) under deployed wfsim_factoryd role!
    let w1;
    await db.exec("SET ROLE wfsim_factoryd");
    try {
      w1 = await fill.step(env, { engine: "eng-auto", now: autoNow + 1_000, dials: mkAutoDials() });
    } finally {
      await db.exec("RESET ROLE");
    }
    assert.equal(w1.mode, "created", `Wave 1 should create a Zone 20 order: ${JSON.stringify(w1)}`);
    assert.equal(w1.zone, AUTOFILL_BASE_ZONE);
    const w1Items = await db.all(
      "SELECT ordinal, identity, ruler, mode, force_recalculation FROM relation_board_order_items WHERE order_id = ? ORDER BY ordinal",
      w1.order_id,
    );
    // Expected in Wave 1 (#1 rivenless base cross-fill):
    // 1. rauta_prime (800...06) -> standard_multi_target FIRST because missing_partition = true!
    // 2. torid SMT winner (800...04) -> standard_single_target (pop 500)
    // 3. braton_prime (800...05) -> standard_multi_target (pop 200)
    // Excluded: torid SST #1 (800...01) -> standard_multi_target (already queued in Zone 01!)
    assert.equal(w1Items.length, 3, `Expected 3 base r1 rivenless items (deduping z01), got ${JSON.stringify(w1Items)}`);
    assert.equal(w1Items[0].identity, "80000000000000000000000000000006", "missing partition (rauta_prime) must be boosted first");
    assert.equal(w1Items[0].ruler, "standard_multi_target");
    assert.equal(w1Items[1].identity, "80000000000000000000000000000004", "higher popularity (torid) must precede braton_prime");
    assert.equal(w1Items[1].ruler, "standard_single_target");
    assert.equal(w1Items[2].identity, "80000000000000000000000000000005");
    assert.equal(w1Items[2].ruler, "standard_multi_target");
    assert.ok(w1Items.every((x) => !x.force_recalculation), "auto-fill must never force recalculation");

    // Anti-preemption: Zones 00/01 MUST always dispatch ahead of Zone 20 auto-fill!
    await db.run("SELECT factory_build_phase_page(1000)");
    const z1First = await facts().nextPack(env, { device: "dev-auto-1", owner: "own-auto-1", net: "net-auto-1", lanes: 4 }, "eng-auto", {
      n: 20, lease_ms: 60_000, producer: "board_order",
    }, autoNow + 2_000);
    assert.ok(z1First && z1First.questions.length >= 2);
    assert.ok(Number(z1First.questions[0].zone) < AUTOFILL_BASE_ZONE, `Zone 00/01 must dispatch before Zone 20 auto-fill (got zone ${z1First.questions[0].zone})`);
    for (let i = 1; i < z1First.questions.length; i++) {
      assert.ok(Number(z1First.questions[i - 1].zone) <= Number(z1First.questions[i].zone), "dispatch order must remain monotonically non-decreasing by zone");
    }

    // Advance remaining waves under wfsim_factoryd until complete (raising buffer cap to allow all waves).
    const createdWaves = [w1];
    await db.exec("SET ROLE wfsim_factoryd");
    try {
      for (let i = 0; i < 20; i++) {
        const r = await fill.step(env, { engine: "eng-auto", now: autoNow + 5_000 + i * 1_000, dials: mkAutoDials({ board_autofill_max_open: 200 }) });
        if (r.mode === "created") createdWaves.push(r);
        if (r.mode === "complete" || r.mode === "idle") break;
      }
    } finally {
      await db.exec("RESET ROLE");
    }

    // Verify Zone 20 waves all preceded Zone 21 waves, and Zone 21 aim tiers came in 0 -> 1 -> 2 order!
    const baseWaves = createdWaves.filter((w) => w.zone === AUTOFILL_BASE_ZONE);
    const familyWaves = createdWaves.filter((w) => w.zone === AUTOFILL_FAMILY_ZONE);
    assert.ok(baseWaves.length >= 2, `Expected Zone 20 rivenless + riven + rank2 waves: ${JSON.stringify(baseWaves)}`);
    assert.ok(familyWaves.length >= 3, `Expected Zone 21 aim-tier 0, 1, 2 waves: ${JSON.stringify(familyWaves)}`);
    const lastBaseIdx = createdWaves.findLastIndex((w) => w.zone === AUTOFILL_BASE_ZONE);
    const firstFamilyIdx = createdWaves.findIndex((w) => w.zone === AUTOFILL_FAMILY_ZONE);
    assert.ok(lastBaseIdx < firstFamilyIdx, "All Zone 20 base waves must precede Zone 21 family waves");

    // Verify same-family isolation in Zone 21:
    // torid's SST winner (800...01) must only fill standard_single_target__*, NEVER standard_multi_target__*!
    // torid's SMT winner (800...04) must only fill standard_multi_target__*, NEVER standard_single_target__*!
    const familyRows = await db.all(
      `SELECT o.id AS order_id, o.order_base, i.identity, i.ruler, i.mode
       FROM entity_board_orders o
       JOIN relation_board_order_items i ON i.order_id = o.id
       WHERE o.zone = ? AND o.id LIKE 'autofill-%'
       ORDER BY o.order_base ASC, i.ordinal ASC`,
      AUTOFILL_FAMILY_ZONE,
    );
    const sstBuildFamily = familyRows.filter((r) => r.identity === "80000000000000000000000000000001").map((r) => r.ruler);
    const smtBuildFamily = familyRows.filter((r) => r.identity === "80000000000000000000000000000004").map((r) => r.ruler);
    assert.deepEqual(sstBuildFamily, [
      "standard_single_target__sp200",
      "standard_single_target__aimed_half",
      "standard_single_target__aimed_body",
    ], `SST winner must fill SST variants in aim-tier order 0 -> 1 -> 2, got ${JSON.stringify(sstBuildFamily)}`);
    assert.deepEqual(smtBuildFamily, [
      "standard_multi_target__sp200",
      "standard_multi_target__aimed_body",
    ], `SMT winner must fill only SMT variants in aim-tier order 0 -> 2, got ${JSON.stringify(smtBuildFamily)}`);

    // Idle after complete sweep must perform ZERO DB queries.
    let autoDbTouched = false;
    const autoGuardDb = Object.create(db);
    autoGuardDb.prepare = () => { autoDbTouched = true; throw new Error("idle auto-fill must not touch DB"); };
    const autoIdle = await fill.step({ ...env, LIBRARY: autoGuardDb }, { engine: "eng-auto", now: autoNow + 60_000, dials: mkAutoDials() });
    assert.equal(autoIdle.mode, "idle");
    assert.equal(autoDbTouched, false);

    // Buffer cap: when open auto-fill items >= board_autofill_max_open, pause cleanly.
    const openNow = await countOpenAutofillItems(db);
    assert.ok(openNow > 0);
    fill.changed("eng-auto");
    const capRes = await fill.step(env, { engine: "eng-auto", now: autoNow + 65_000, dials: mkAutoDials({ board_autofill_max_open: openNow }) });
    assert.equal(capRes.mode, "buffer_full");
    assert.equal(capRes.created, 0);

    // Future scenario auto-discovery: add a brand-new base benchmark ("acolyte") and
    // a new ladder rung ("standard_single_target__sp500") to the catalog and verify
    // auto-fill immediately discovers and schedules both without code changes.
    const futureCatalog = {
      ...miniCatalog,
      rulers: [
        ...miniCatalog.rulers,
        { id: "standard_single_target__sp500", name: "SST SP500", base: "standard_single_target", cell: [["scene", "sp500"]], primary: false, allows_exilus: true, requires_full_mods: true, requires_full_evolutions: true, requires_full_arcanes: true },
        { id: "acolyte", name: "Acolyte", base: "acolyte", cell: [], primary: false, allows_exilus: true, requires_full_mods: true, requires_full_evolutions: true, requires_full_arcanes: true },
        { id: "acolyte__sp500", name: "Acolyte SP500", base: "acolyte", cell: [["scene", "sp500"]], primary: false, allows_exilus: true, requires_full_mods: true, requires_full_evolutions: true, requires_full_arcanes: true },
      ],
    };
    const futureFill = createBoardCoverageFill({ catalog: futureCatalog, maxFloorsPerQuery: 32, maxPagesPerStep: 4, recheckMs: 600_000 });
    const futureCreated = [];
    await db.exec("SET ROLE wfsim_factoryd");
    try {
      for (let i = 0; i < 20; i++) {
        const r = await futureFill.step(env, { engine: "eng-auto", now: autoNow + 120_000 + i * 1_000, dials: mkAutoDials({ board_autofill_max_open: 500 }) });
        if (r.mode === "created") futureCreated.push(r);
        if (r.mode === "complete" || r.mode === "idle") break;
      }
    } finally {
      await db.exec("RESET ROLE");
    }
    const futureOrderIds = futureCreated.map((w) => w.order_id);
    const futureItems = futureOrderIds.length ? await db.all(
      `SELECT o.zone, i.identity, i.ruler FROM entity_board_orders o JOIN relation_board_order_items i ON i.order_id = o.id
       WHERE o.id IN (SELECT value FROM jsonb_array_elements_text((?1::text)::jsonb))`,
      JSON.stringify(futureOrderIds),
    ) : [];
    assert.ok(futureItems.some((x) => x.zone === AUTOFILL_BASE_ZONE && x.ruler === "acolyte" && x.identity === "80000000000000000000000000000001"),
      "newly added base benchmark (acolyte) must be auto-discovered in Zone 20");
    assert.ok(futureItems.some((x) => x.zone === AUTOFILL_FAMILY_ZONE && x.ruler === "standard_single_target__sp500" && x.identity === "80000000000000000000000000000001"),
      "newly added ladder rung (standard_single_target__sp500) must be auto-discovered in Zone 21");
    // Ensure waves helper stays deterministic across repeated calls.
    assert.equal(buildAutofillWaves({ topBase: 3, topFamily: 2, baseRulers: realTopology.baseRulers, variantsByBase: realTopology.variantsByBase }).length, 16);

    // Rescan livelock & Zone 21 cursor preservation ratchet:
    // Even when a Zone 20 pass takes longer than baseRescanMs, auto-fill must
    // advance into Zone 21 (never reset immediately back to wave 0), and when a
    // later Zone 20 recheck triggers after Zone 21 progress, finishing Zone 20
    // must resume Zone 21 at its saved cursor rather than restarting wave 0 of Zone 21.
    const slowCatalog = {
      ...miniCatalog,
      rulers: [
        ...miniCatalog.rulers,
        { id: "acolyte_2", name: "Acolyte 2", base: "acolyte_2", cell: [], primary: false, allows_exilus: true, requires_full_mods: true, requires_full_evolutions: true, requires_full_arcanes: true },
        { id: "acolyte_2__sp500", name: "Acolyte 2 SP500", base: "acolyte_2", cell: [["scene", "sp500"]], primary: false, allows_exilus: true, requires_full_mods: true, requires_full_evolutions: true, requires_full_arcanes: true },
        { id: "acolyte_2__aimed_half", name: "Acolyte 2 Half", base: "acolyte_2", cell: [["shooting", "aimed_half"]], primary: false, allows_exilus: true, requires_full_mods: true, requires_full_evolutions: true, requires_full_arcanes: true },
        { id: "acolyte_2__aimed_body", name: "Acolyte 2 Body", base: "acolyte_2", cell: [["shooting", "aimed_body"]], primary: false, allows_exilus: true, requires_full_mods: true, requires_full_evolutions: true, requires_full_arcanes: true },
      ],
    };
    const slowFill = createBoardCoverageFill({
      catalog: slowCatalog,
      maxFloorsPerQuery: 4,
      maxPagesPerStep: 1,
      baseRescanMs: 10_000,
      recheckMs: 600_000,
    });
    const slowDials = mkAutoDials({ board_autofill_max_open: 1_000, board_autofill_top_base: 2, board_autofill_top_family: 1 });
    let slowNow = autoNow + 500_000;
    const seenFamilyWaves = [];
    let sawBaseRecheck = false;
    let resumedWaveAfterRecheck = null;
    for (let i = 0; i < 120; i++) {
      // Every step takes 3s so a full 12-step Zone 20 pass takes 36s > baseRescanMs (10s).
      slowNow += 3_000;
      const before = slowFill.state();
      const res = await slowFill.step(env, { engine: "eng-auto", now: slowNow, dials: slowDials });
      const after = slowFill.state();
      if (res.wave && res.wave.startsWith("fam-")) {
        seenFamilyWaves.push(res.wave);
        if (sawBaseRecheck && resumedWaveAfterRecheck === null) resumedWaveAfterRecheck = res.wave;
      }
      if (seenFamilyWaves.length > 0 && before.waveIdx >= 4 && after.waveIdx < 4) {
        sawBaseRecheck = true;
      }
      if (res.mode === "complete" || res.mode === "idle") break;
    }
    assert.ok(seenFamilyWaves.includes("fam-a0-r1-nl"), `slow Zone 20 sweep must reach Zone 21 wave fam-a0-r1-nl, saw ${JSON.stringify(seenFamilyWaves)}`);
    assert.ok(seenFamilyWaves.includes("fam-a1-r1-nl"), `Zone 21 must progress past aimTier 0 to fam-a1-r1-nl without livelock, saw ${JSON.stringify(seenFamilyWaves)}`);
    assert.ok(seenFamilyWaves.includes("fam-a2-r1-nl"), `Zone 21 must reach aimTier 2 (fam-a2-r1-nl) across base rechecks, saw ${JSON.stringify(seenFamilyWaves)}`);
    assert.equal(sawBaseRecheck, true, "periodic Zone 20 recheck must still trigger after Zone 21 progress");
    assert.notEqual(resumedWaveAfterRecheck, "fam-a0-r1-nl", `after Zone 20 recheck, Zone 21 must resume at saved cursor instead of restarting fam-a0-r1-nl (got ${resumedWaveAfterRecheck})`);

    // Dual-watermark hysteresis & immediate wave-depth wakeup ratchet:
    // When board_autofill_min_open > 0, auto-fill stays idle in buffer_ok while
    // open >= min_open; once open < min_open it latches refilling = true and
    // keeps filling through [min_open, max_open) until open >= max_open, then
    // returns to buffer_full (refilling = false). Raising top_base/top_family
    // must also wake an idle controller immediately without waiting recheckMs.
    const hystCatalog = {
      ...slowCatalog,
      rulers: [
        ...slowCatalog.rulers,
        { id: "acolyte_3", name: "Acolyte 3", base: "acolyte_3", cell: [], primary: false, allows_exilus: true, requires_full_mods: true, requires_full_evolutions: true, requires_full_arcanes: true },
        { id: "acolyte_3__sp500", name: "Acolyte 3 SP500", base: "acolyte_3", cell: [["scene", "sp500"]], primary: false, allows_exilus: true, requires_full_mods: true, requires_full_evolutions: true, requires_full_arcanes: true },
      ],
    };
    const hystFill = createBoardCoverageFill({ catalog: hystCatalog, maxFloorsPerQuery: 32, maxPagesPerStep: 4, recheckMs: 600_000 });
    const openBase = await countOpenAutofillItems(db);
    assert.ok(openBase >= 2);
    // Above min_open while not refilling -> buffer_ok (0 created).
    const okRes = await hystFill.step(env, {
      engine: "eng-auto",
      now: autoNow + 900_000,
      dials: mkAutoDials({ board_autofill_min_open: openBase, board_autofill_max_open: openBase + 4, board_autofill_batch: 2 }),
    });
    assert.equal(okRes.mode, "buffer_ok", `open >= min_open while not refilling must return buffer_ok, got ${JSON.stringify(okRes)}`);
    assert.equal(okRes.created, 0);
    assert.equal(hystFill.state().refilling, false);

    // Drop below min_open (by raising min_open = openBase + 1) -> latches refilling = true and creates 2 items
    // so open becomes openBase + 2 (which is >= min_open = openBase + 1, yet < max_open = openBase + 4).
    const refillStep1 = await hystFill.step(env, {
      engine: "eng-auto",
      now: autoNow + 901_000,
      dials: mkAutoDials({ board_autofill_min_open: openBase + 1, board_autofill_max_open: openBase + 4, board_autofill_batch: 2 }),
    });
    assert.equal(refillStep1.mode, "created", `open < min_open must trigger refill, got ${JSON.stringify(refillStep1)}`);
    assert.equal(refillStep1.created, 2);
    assert.equal(hystFill.state().refilling, true);

    // Next step has open = openBase + 2 >= min_open, MUST STILL refill because refilling is latched until max_open!
    const refillStep2 = await hystFill.step(env, {
      engine: "eng-auto",
      now: autoNow + 902_000,
      dials: mkAutoDials({ board_autofill_min_open: openBase + 1, board_autofill_max_open: openBase + 4, board_autofill_batch: 2 }),
    });
    assert.equal(refillStep2.mode, "created", `latched refilling must continue past min_open up to max_open, got ${JSON.stringify(refillStep2)}`);
    assert.equal(refillStep2.created, 2);

    // Now open = openBase + 4 >= max_open -> buffer_full and refilling resets to false.
    const fullRes = await hystFill.step(env, {
      engine: "eng-auto",
      now: autoNow + 903_000,
      dials: mkAutoDials({ board_autofill_min_open: openBase + 1, board_autofill_max_open: openBase + 4, board_autofill_batch: 2 }),
    });
    assert.equal(fullRes.mode, "buffer_full", `reaching max_open must return buffer_full, got ${JSON.stringify(fullRes)}`);
    assert.equal(hystFill.state().refilling, false);

    // Raising top_base/top_family while idle must wake immediately (not stay idle for recheckMs).
    const wakeFill = createBoardCoverageFill({ catalog: miniCatalog, maxFloorsPerQuery: 32, maxPagesPerStep: 4, recheckMs: 600_000 });
    for (let i = 0; i < 10; i++) {
      const r = await wakeFill.step(env, { engine: "eng-auto", now: autoNow + 950_000 + i * 1_000, dials: mkAutoDials({ board_autofill_max_open: openBase + 500, board_autofill_top_base: 1, board_autofill_top_family: 1 }) });
      if (r.mode === "complete" || r.mode === "idle") break;
    }
    const stillIdle = await wakeFill.step(env, { engine: "eng-auto", now: autoNow + 965_000, dials: mkAutoDials({ board_autofill_max_open: openBase + 500, board_autofill_top_base: 1, board_autofill_top_family: 1 }) });
    assert.equal(stillIdle.mode, "idle");
    const woke = await wakeFill.step(env, { engine: "eng-auto", now: autoNow + 966_000, dials: mkAutoDials({ board_autofill_max_open: openBase + 500, board_autofill_top_base: 3, board_autofill_top_family: 2 }) });
    assert.notEqual(woke.mode, "idle", `raising top_base/top_family while idle must wake immediately, got ${JSON.stringify(woke)}`);

    // /api/board/pending must surface active entity_board_orders items per ruler
    // both via live fallback and via the cached board_pending finding.
    const livePendingRes = await worker.fetch(
      new Request("https://wfsim.app/api/board/pending"),
      { LIBRARY: db, ASSETS: { fetch: async () => new Response("site") } },
    );
    assert.equal(livePendingRes.status, 200);
    const livePending = await livePendingRes.json();
    assert.equal(livePending.ok, true);
    const liveTotal = Object.values(livePending.owed || {}).reduce((s, v) => s + v, 0);
    assert.ok(liveTotal >= openBase, `live /api/board/pending must count open board order items (>= ${openBase}), got ${JSON.stringify(livePending.owed)}`);

    const refreshed = await refreshBoardPending(env, Date.now());
    assert.ok(refreshed && refreshed.owed && Object.values(refreshed.owed).reduce((s, v) => s + v, 0) === liveTotal);
    const cachedPendingRes = await worker.fetch(
      new Request("https://wfsim.app/api/board/pending"),
      { LIBRARY: db, ASSETS: { fetch: async () => new Response("site") } },
    );
    assert.equal(cachedPendingRes.status, 200);
    const cachedPending = await cachedPendingRes.json();
    assert.deepEqual(cachedPending.owed, refreshed.owed, "cached /api/board/pending must match refreshed board_pending finding");

    // Zone 22 scientific completion: deep ranked winners beyond top-K, complete
    // library backfill for unranked builds, durable cursor persistence across
    // restarts, withdrawn ghost exclusion, and Zone 22 -> Zone 00 promotion.
    assert.equal(AUTOFILL_LIBRARY_ZONE, 22);
    const fullWaves = buildAutofillWaves({
      topBase: 3,
      topFamily: 2,
      baseRulers: realTopology.baseRulers,
      variantsByBase: realTopology.variantsByBase,
      includeLibrary: true,
    });
    assert.equal(fullWaves.length, 21, `Expected 16 top-K + 5 Zone 22 waves, got ${fullWaves.length}`);
    assert.deepEqual(
      fullWaves.slice(16).map((w) => [w.zone, w.label]),
      [[22, "deep-base"], [22, "deep-a0"], [22, "deep-a1"], [22, "deep-a2"], [22, "lib-all"]],
    );

    const deepBuildId = "80000000000000000000000000000007";
    const unrankedLibBuildId = "80000000000000000000000000000008";
    await db.run(
      "INSERT INTO entity_weapon_builds (id, at, record) VALUES (?, '2026-12-30', ?)",
      deepBuildId,
      JSON.stringify({ weapon: "torid", mods: fullMods("vital_sense"), evolutions: ["e1", "e2", "e3", "e4"], arcanes: ["primary_crux"] }),
    );
    await db.run(
      "INSERT INTO entity_weapon_builds (id, at, record) VALUES (?, '2026-12-30', ?)",
      unrankedLibBuildId,
      JSON.stringify({ weapon: "rauta_prime", mods: fullMods("blunderbuss"), arcanes: ["shotgun_vendetta"] }),
    );
    // Rank #3 rivenless Torid winner (beyond topBase = 2, topFamily = 1).
    await insertWinner("torid", "standard_single_target", deepBuildId, "cycle", false, 40.0, "s7");

    // Exhaust Waves 1..3 + Zone 22 deep + library waves under wfsim_factoryd grants.
    const libFill = createBoardCoverageFill({
      catalog: miniCatalog,
      maxFloorsPerQuery: 32,
      maxPagesPerStep: 4,
      deepPageSize: 16,
      libraryPageSize: 4,
      recheckMs: 600_000,
    });
    const libCreated = [];
    const libDials = mkAutoDials({
      board_autofill_max_open: 5_000,
      board_autofill_batch: 100,
      board_autofill_top_base: 2,
      board_autofill_top_family: 1,
      board_autofill_library_on: 1,
    });
    await db.exec("SET ROLE wfsim_factoryd");
    try {
      for (let i = 0; i < 60; i++) {
        const r = await libFill.step(env, { engine: "eng-auto", now: autoNow + 1_100_000 + i * 1_000, dials: libDials });
        if (r.mode === "created") libCreated.push(r);
        if (r.mode === "complete" || r.mode === "idle") break;
      }
    } finally {
      await db.exec("RESET ROLE");
    }
    const z22Orders = libCreated.filter((r) => r.zone === AUTOFILL_LIBRARY_ZONE);
    assert.ok(z22Orders.some((r) => r.wave === "deep-base"), `deep-base wave must schedule rank 3+ build, got ${JSON.stringify(libCreated)}`);
    assert.ok(z22Orders.some((r) => r.wave === "deep-a0"), `deep-a0 wave must schedule rank 2+ family variants, got ${JSON.stringify(libCreated)}`);
    assert.ok(z22Orders.some((r) => r.wave === "lib-all"), `lib-all wave must schedule unranked library build, got ${JSON.stringify(libCreated)}`);

    // Verify scientific ordering: deep-base precedes deep-a0..a2 which precede lib-all.
    const idxDeepBase = z22Orders.findIndex((r) => r.wave === "deep-base");
    const idxDeepA0 = z22Orders.findIndex((r) => r.wave === "deep-a0");
    const idxLibAll = z22Orders.findIndex((r) => r.wave === "lib-all");
    assert.ok(idxDeepBase < idxDeepA0 && idxDeepA0 < idxLibAll, `scientific Zone 22 wave order broken: ${JSON.stringify(z22Orders.map((r) => r.wave))}`);

    // Verify the unranked library build received ALL 7 applicable rulers in lib-all, base rulers before variants.
    const libOrderIds = z22Orders.filter((r) => r.wave === "lib-all").map((r) => r.order_id);
    const libRows = await db.all(
      `SELECT ordinal, ruler, computation FROM relation_board_order_items
       WHERE order_id = ANY($1::text[]) AND identity = $2 ORDER BY array_position($1::text[], order_id), ordinal`,
      libOrderIds,
      unrankedLibBuildId,
    );
    assert.equal(libRows.length, 7, `unranked rauta_prime build must cover all 7 rulers, got ${JSON.stringify(libRows)}`);
    assert.deepEqual(
      libRows.map((r) => r.ruler),
      [
        "standard_multi_target",
        "standard_single_target__sp200",
        "standard_multi_target__sp200",
        "standard_single_target__aimed_half",
        "standard_single_target__aimed_body",
        "standard_multi_target__aimed_body",
        "standard_single_target",
      ],
      `lib-all must order missing partitions first (base -> aim0 -> aim1 -> aim2), then existing partitions, got ${JSON.stringify(libRows.map((r) => r.ruler))}`,
    );

    // Durable cursor persistence: save a Zone 22 cursor and verify a fresh instance restores it directly.
    const cursorRow = await db.get("SELECT body FROM state_factory_findings WHERE kind = ?", AUTOFILL_CURSOR_FINDING);
    assert.ok(cursorRow && cursorRow.body, "Zone 22 progress must persist durable cursor in state_factory_findings");
    await db.run(
      `INSERT INTO state_factory_findings (kind, body, at) VALUES (?, ?, ?)
       ON CONFLICT (kind) DO UPDATE SET body = excluded.body, at = excluded.at`,
      AUTOFILL_CURSOR_FINDING,
      JSON.stringify({ engine: "eng-auto", wavesKey: "2:1:1", waveLabel: "lib-all", weaponIdx: 0, deepRulerIdx: 0, deepCursor: null, libAfterId: "80000000000000000000000000000007", resumeAfterBase: null }),
      "2026-12-30T00:00:00.000Z",
    );
    const restoredFill = createBoardCoverageFill({ catalog: miniCatalog, maxFloorsPerQuery: 32, maxPagesPerStep: 1, libraryPageSize: 4, recheckMs: 600_000 });
    const restoredStep = await restoredFill.step(env, { engine: "eng-auto", now: autoNow + 1_300_000, dials: libDials });
    assert.equal(restoredStep.wave, "lib-all", `fresh instance must restore Zone 22 cursor directly, got ${JSON.stringify(restoredStep)}`);

    // Withdrawn ghost exclusion: withdrawing one open Zone 22 scheduling row must immediately drop countOpenAutofillItems by 1.
    const openBeforeWithdraw = await countOpenAutofillItems(db);
    const victimComp = libRows[0].computation;
    await db.run("UPDATE state_compute_scheduling SET state = 'withdrawn', withdrawn_at = '2026-12-30T00:00:00.000Z' WHERE id = ?", victimComp);
    const openAfterWithdraw = await countOpenAutofillItems(db);
    assert.equal(openAfterWithdraw, openBeforeWithdraw - 1, `countOpenAutofillItems must exclude withdrawn rows (${openBeforeWithdraw} -> ${openAfterWithdraw})`);

    // Zone 22 -> Zone 00 promotion: when a player/operator actively requests a computation
    // already queued in Zone 22, compute_admit_tasks promotes it atomically to Zone 00!
    const promotedComp = libRows[1].computation;
    const beforePromote = await db.get("SELECT zone, state FROM state_compute_scheduling WHERE id = ?", promotedComp);
    assert.equal(Number(beforePromote.zone), AUTOFILL_LIBRARY_ZONE, "target must start queued in Zone 22");
    const promoteOrder = await createBoardOrder(env, {
      order_id: "order-z00-promote-from-z22",
      zone: 0,
      why: "player active promotion from zone 22",
      engine: "eng-auto",
      admit_limit: 5,
      specification: {
        policy: "missing",
        builds: "explicit",
        build_ids: [unrankedLibBuildId],
        rulers: [libRows[1].ruler],
        modes: ["base"],
      },
    }, autoNow + 1_305_000);
    assert.equal(promoteOrder.ok, true, `Zone 00 promotion order must succeed: ${JSON.stringify(promoteOrder)}`);
    const afterPromote = await db.get("SELECT zone, state FROM state_compute_scheduling WHERE id = ?", promotedComp);
    assert.equal(Number(afterPromote.zone), 0, `active Zone 00 request must promote Zone 22 task to Zone 00, got ${JSON.stringify(afterPromote)}`);
    await db.run("SELECT factory_build_phase_page(1000)");
    const promotedPack = await facts().nextPack(env, { device: "dev-promote-1", owner: "own-promote-1", net: "net-promote-1", lanes: 4 }, "eng-auto", {
      n: 10, lease_ms: 60_000, producer: "board_order",
    }, autoNow + 1_310_000);
    assert.ok(promotedPack && promotedPack.questions.some((q) => q.question === promotedComp && Number(q.zone) === 0),
      `promoted Zone 00 task must dispatch immediately ahead of Zone 20..22, got ${JSON.stringify(promotedPack?.questions?.map((q) => [q.question, q.zone]))}`);

    // Regression guard: illegal builds (missing adversary valence, semi_*_cannonade
    // on lacks_semi_auto_tag weapons, invalid riven shapes caught by served WASM
    // /api/board/order, and already-refused computations on the active engine)
    // must never enter board orders, and refusal withdrawal must cancel order items
    // and complete finished parent orders.
    const tenetMeta = BOARD_ORDER_CATALOG.weapons.find((w) => w.id === "tenet_exec");
    const pentaMeta = BOARD_ORDER_CATALOG.weapons.find((w) => w.id === "penta");
    const stRuler = BOARD_ORDER_CATALOG.rulers.find((r) => r.id === "standard_single_target");
    const stanceSet = new Set(BOARD_ORDER_CATALOG.stance_mods || []);
    assert.ok(Array.isArray(tenetMeta?.valence_elements) && tenetMeta.valence_elements.length > 0, "tenet_exec must export valence_elements");
    assert.equal(pentaMeta?.lacks_semi_auto_tag, true, "penta must export lacks_semi_auto_tag");

    const badTenetRec = {
      weapon: "tenet_exec",
      mods: ["primed_pressure_point", "galvanized_steel", "galvanized_reflex", "amalgam_organ_shatter", "gladiator_might", "vicious_frost", "volcanic_edge", "killing_blow", "rending_crane"],
      arcanes: ["melee_duplicate"],
      evolutions: [],
    };
    const goodTenetRec = { ...badTenetRec, valence: "heat" };
    assert.equal(admitsBuildForRuler(badTenetRec, tenetMeta, stRuler, stanceSet, 8), false, "adversary build missing valence must be rejected");
    assert.equal(admitsBuildForRuler(goodTenetRec, tenetMeta, stRuler, stanceSet, 8), true, "adversary build with valid valence must be admitted");

    const badPentaRec = {
      weapon: "penta",
      mods: ["primed_cryo_rounds", "high_voltage", "hellfire", "galvanized_chamber", "napalm_grenades", "rifle_elementalist", "semi_rifle_cannonade", "continuous_misery"],
      arcanes: ["primary_compression"],
      evolutions: [],
    };
    const goodPentaRec = {
      ...badPentaRec,
      mods: badPentaRec.mods.map((m) => (m === "semi_rifle_cannonade" ? "serration" : m)),
    };
    assert.equal(admitsBuildForRuler(badPentaRec, pentaMeta, stRuler, stanceSet, 8), false, "lacks_semi_auto_tag weapon with semi_rifle_cannonade must be rejected");
    assert.equal(admitsBuildForRuler(goodPentaRec, pentaMeta, stRuler, stanceSet, 8), true, "valid penta build without cannonade must be admitted");

    const badTenetId = "90000000000000000000000000000001";
    const goodTenetId = "90000000000000000000000000000002";
    const badPentaId = "90000000000000000000000000000003";
    const goodPentaId = "90000000000000000000000000000004";
    const badRivenGlaiveId = "90000000000000000000000000000005";
    const badRivenGlaiveRec = {
      weapon: "glaive_prime",
      mods: ["primed_fever_strike", "sacrificial_steel", "galvanized_reflex", "amalgam_organ_shatter", "killing_blow", "melee_elementalist", "volatile_quick_return", "riven", "astral_twilight"],
      riven_pos: ["critical_damage", "melee_damage", "melee_damage_on_heavy_attack"],
      riven_neg: "impact",
      riven_rolls: [1.1, 1.1, 1.1, 0.9],
      arcanes: ["melee_exposure"],
      evolutions: [],
    };
    for (const [id, rec] of [
      [badTenetId, badTenetRec],
      [goodTenetId, goodTenetRec],
      [badPentaId, badPentaRec],
      [goodPentaId, goodPentaRec],
      [badRivenGlaiveId, badRivenGlaiveRec],
    ]) {
      await db.run("INSERT INTO entity_weapon_builds (id, at, record) VALUES (?, '2026-12-31', ?)", id, JSON.stringify(rec));
      await db.run(
        `INSERT INTO state_board_measurement_selection
           (identity, ruler, mode, measured_by, score, metric, cost_seconds, started_at, finished_at)
         VALUES (?, 'standard_single_target', 'base', 'verified:eng-old', 50.0, 'kpm', 1.0, ?, ?)`,
        id, oldAt, oldAt,
      );
    }

    // Both `rescore` and `missing` policies must exclude illegal builds.
    const rescoreFiltered = await planBoardOrder(db, {
      weapons: ["tenet_exec", "penta"],
      rulers: ["standard_single_target"],
      modes: ["base"],
      policy: "rescore",
    }, { engine: "eng-new" });
    assert.deepEqual(
      rescoreFiltered.items.map((x) => x.identity).sort(),
      [goodTenetId, goodPentaId].sort(),
      `rescore must exclude illegal tenet_exec & penta builds, got ${JSON.stringify(rescoreFiltered.items)}`,
    );

    // Served-engine WASM validator rejects illegal riven shapes that pass structural checks.
    const wasmValidator = createServedOrderValidator();
    assert.equal(await wasmValidator.validate(badRivenGlaiveRec, "standard_single_target", "base", badRivenGlaiveId), false,
      "served WASM validator must reject glaive_prime riven with invalid negative impact");
    assert.equal(await wasmValidator.validate(goodPentaRec, "standard_single_target", "base", goodPentaId), true,
      "served WASM validator must accept valid penta build");
    const rivenFiltered = await planBoardOrder(db, {
      weapons: ["glaive_prime", "penta"],
      rulers: ["standard_single_target"],
      modes: ["base"],
      policy: "rescore",
    }, { engine: "eng-new", validateOrder: wasmValidator.validate });
    assert.deepEqual(
      rivenFiltered.items.map((x) => x.identity),
      [goodPentaId],
      `validateOrder must exclude illegal glaive_prime riven build, got ${JSON.stringify(rivenFiltered.items)}`,
    );

    // Refusal withdrawal must cancel board order items and complete the parent order.
    const refuseOrder = await createBoardOrder(env, {
      order_id: "order-refuse-sync-check",
      zone: 0,
      why: "verify refusal withdrawal completes parent order",
      engine: "eng-refuse",
      admit_limit: 5,
      specification: {
        policy: "rescore_all",
        builds: "explicit",
        build_ids: [goodPentaId],
        weapons: ["penta"],
        rulers: ["standard_single_target"],
        modes: ["base"],
      },
    }, autoNow + 1_310_000);
    assert.equal(refuseOrder.ok, true);
    const refuseItem = await db.get("SELECT computation FROM relation_board_order_items WHERE order_id = ?", "order-refuse-sync-check");
    for (let k = 1; k <= 3; k++) {
      await f.refuseRows(env, { device: `dev-ref-${k}`, owner: `own-ref-${k}` }, "eng-refuse", "eng-refuse",
        [{ question: refuseItem.computation, step: "order" }], 3, autoNow + 1_311_000 + k * 1000);
    }
    const afterRefuseItem = await db.get("SELECT state FROM relation_board_order_items WHERE order_id = ?", "order-refuse-sync-check");
    const afterRefuseOrder = await db.get("SELECT state FROM entity_board_orders WHERE id = ?", "order-refuse-sync-check");
    assert.equal(afterRefuseItem.state, "cancelled", "refusal withdrawal must cancel relation_board_order_items");
    assert.equal(afterRefuseOrder.state, "completed", "refusal withdrawal must complete finished parent entity_board_orders");
  }

  console.log("board orders: planner, popularity sort, zone merge, in-zone reorder, cross-zone move, lossless cancel rollback, 2-witness rescore overwrite, dual-watermark refill, stale-engine rollover and cross-scenario auto-fill pass");
  } finally {
    Math.random = originalRandom;
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const { testDb } = await import("./pg/test_db.mjs");
  const db = await testDb("library");
  try {
    await boardOrderCases(db);
  } finally {
    await db.close();
  }
}
