// SPDX-License-Identifier: AGPL-3.0-or-later
import assert from "node:assert/strict";
import { seedComputeWork } from "./pg/fixtures.mjs";
import { testDb } from "./pg/test_db.mjs";
import { retireStaleSpot } from "./retire_stale_spot.mjs";

const db = await testDb("library");
const current = "aaaaaaaaaaaa", old = "bbbbbbbbbbbb", older = "cccccccccccc";
const at = "2026-01-01T00:00:00.000Z";
const witnesses = [{ device: "one", owner: "first" }, { device: "two", owner: "second" }];
const run = (args = [], served = async () => current) =>
  retireStaleSpot(db, ["--engine", current, "--batch=2", ...args], served);
const apply = ["--apply", "--operator=check"];
const receipts = () => db.all("SELECT kind,body::jsonb AS body,at FROM state_factory_findings WHERE kind LIKE 'retire_stale_spot:%'");
const schedules = () => db.all("SELECT * FROM state_compute_scheduling ORDER BY id");
const evidence = () => Promise.all(["record_candidate_answers", "record_compute_result_proofs",
  "record_compute_result_selections", "entity_compute_results", "relation_task_consumers"]
  .map(table => db.all(`SELECT * FROM ${table} t ORDER BY to_jsonb(t)::text`)));

for (const [id, state, fact_engine] of [
  ["a", "spot", old], ["b", "spot", older], ["c", "spot", old], ["d", "spot", older],
  ["current", "spot", current], ["dispute", "disputed", old], ["unstable", "nondeterministic", old],
  ["fact", "fact", old], ["live", "spot", old], ["missing", "spot", old], ["prior", "spot", old],
  ["claimed", "spot", old], ["pending", "spot", old], ["unselected", "open", old],
]) {
  await seedComputeWork(db, { id, state, fact_engine, opened_at: at, witnesses });
}
await db.exec(`UPDATE state_compute_scheduling SET state='spot' WHERE id='unselected';
  INSERT INTO relation_task_consumers(producer,ref,question,state,asked_at,due_at,served_at)
    SELECT 'test',id,id,'served','${at}','${at}',CASE WHEN id='prior' THEN '2025-01-01T00:00:00.000Z' ELSE '${at}' END
    FROM state_compute_scheduling WHERE id<>'missing';
  INSERT INTO relation_task_consumers(producer,ref,question,state,asked_at,due_at)
    VALUES('test','waiting','live','live','${at}','${at}');
  UPDATE state_compute_scheduling SET lease='held',lease_until='2999-01-01T00:00:00.000Z' WHERE id='claimed';
  INSERT INTO state_pending_verifications(question,engine,queued_at) VALUES('pending','${old}','${at}');
  INSERT INTO record_candidate_answers(question,task_id,engine,device,owner,canon,result,work,at)
    SELECT id,task_id,fact_engine,'one','first','{}','{}',1,'${at}' FROM state_compute_scheduling WHERE id='a'`);
const before = await schedules(), proofs = await evidence();
assert.ok(proofs[1].some(row => row.witnesses === JSON.stringify(witnesses)));
assert.equal((await run()).count, 4);
assert.equal((await run(["--dry-run", "--limit=1"])).count, 1);
await assert.rejects(run(["--apply"]), /operator/);
await assert.rejects(run([...apply, "--dry-run"]), /dry-run/);
await assert.rejects(run([...apply, "--limit=0"]), /positive integer/);
await assert.rejects(run(apply, async () => old), /served engine/);
assert.deepEqual(await schedules(), before);
assert.deepEqual(await receipts(), []);

// A receipt failure must roll back the withdrawal in the same statement.
await db.exec("ALTER TABLE state_factory_findings ADD CONSTRAINT reject_audit CHECK (kind NOT LIKE 'retire_stale_spot:%')");
await assert.rejects(run(apply), /reject_audit/);
assert.deepEqual(await schedules(), before);
await db.exec("ALTER TABLE state_factory_findings DROP CONSTRAINT reject_audit");
const first = await run([...apply, "--limit=1"]);
assert.equal(first.count, 1);
let calls = 0;
await assert.rejects(run(apply, async () => ++calls === 1 ? current : old), /served engine/);
assert.equal(calls, 2);
assert.equal((await db.get("SELECT state FROM state_compute_scheduling WHERE id='d'")).state, "spot");
const partial = (await receipts()).find(r => !r.kind.startsWith(first.run));
assert.ok(partial);
assert.equal(partial.body.count, 2);
assert.deepEqual(partial.body.engines, { [old]: 1, [older]: 1 });
const last = await run(apply);
assert.equal(last.count, 1);
assert.deepEqual({ ...last.engines }, { [older]: 1 });
const after = await schedules();
for (const [i, row] of after.entries()) {
  if (["a", "b", "c", "d"].includes(row.id)) {
    assert.ok(row.withdrawn_at);
    assert.deepEqual(row, { ...before[i], state: "withdrawn", withdrawn_at: row.withdrawn_at });
  } else assert.deepEqual(row, before[i]);
}
assert.deepEqual(await evidence(), proofs);
const audit = await receipts();
assert.equal(audit.length, 3);
for (const { kind, body, at } of audit) {
  const result = [first, last].find(r => kind.startsWith(r.run + ":"));
  if (result) {
    assert.equal(body.count, result.count);
    assert.deepEqual(body.engines, { ...result.engines });
  } else assert.equal(kind, partial.kind);
  assert.equal(body.operator, "check");
  assert.equal(body.at, at);
  assert.equal(body.served_engine, current);
  assert.equal(body.reason, first.reason);
  assert.equal(body.items.length, body.count);
  for (const [id, task, selected] of body.items) {
    const row = before.find(r => r.id === id);
    assert.equal(task, String(row.task_id));
    assert.equal(selected, String(row.result_id));
  }
}
assert.equal((await run(apply)).count, 0);
assert.deepEqual(await schedules(), after);
assert.deepEqual(await receipts(), audit);
await db.close();
console.log("ok: stale spot withdrawal preserves evidence, fences delivery and claims, and commits its receipt atomically");
