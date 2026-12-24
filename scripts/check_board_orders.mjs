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
import { planBoardOrder } from "../worker/board_order_planner.js";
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
} from "../worker/board_orders.js";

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
    [bToridLow, "standard_single_target", "incarnon", "verified:eng-old", 60.0],
    [bToridTop, "standard_single_target", "incarnon", "verified:eng-old", 120.0],
    [bToridTop, "standard_multi_target", "incarnon", "verified:eng-old", 340.0],
    [bGlaxion, "standard_single_target", "base", "verified:eng-old", 95.0],
    [bPhantasma, "standard_single_target", "base", "verified:eng-new", 110.0],
    [bBraton, "standard_single_target", "incarnon", "verified:eng-old", 150.0],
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
    "SELECT score, measured_by FROM state_board_measurement_selection WHERE identity = ? AND ruler = 'standard_multi_target' AND mode = 'incarnon'",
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
    "SELECT score, measured_by, publication_zone FROM state_board_measurement_selection WHERE identity = ? AND ruler = 'standard_multi_target' AND mode = 'incarnon'",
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
      ["60000000000000000000000000000001", { weapon: "torid", mods: fullMods("serration"), evolutions: ["evo1", "evo2", "evo3", "evo4"], arcanes: ["primary_merciless"] }],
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

  console.log("board orders: planner, popularity sort, zone merge, in-zone reorder, cross-zone move, lossless cancel rollback, 2-witness rescore overwrite, dual-watermark refill and stale-engine rollover pass");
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
