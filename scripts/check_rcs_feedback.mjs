// SPDX-License-Identifier: AGPL-3.0-or-later
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

// Use the native factory fixture's disposable schema and a rolled back transaction.
export async function checkRcsFeedback(sql, schema) {
  assert.match(schema, /^factory_signal_[0-9a-f]+$/);
  const ddl = readFileSync(new URL("pg/install_rcs_reference.sql", import.meta.url), "utf8");
  const functions = ddl.match(/CREATE OR REPLACE FUNCTION public\.rcs_reference_.*?\$\$;/gs);
  assert.equal(functions.length, 3);
  const done = Error("rollback RCS fixture");
  await assert.rejects(sql.begin(async tx => {
    await tx.unsafe(functions.join("\n").replaceAll("public.", schema + ".").replaceAll("pg_catalog,public,", "pg_catalog," + schema + ","));
    await tx.unsafe(`
      INSERT INTO entity_compute_specs(id,verb,request)
      SELECT 'feedback-'||i,'simulate',jsonb_build_object('record',jsonb_build_object('weapon','fixture'),
        'ruler',CASE WHEN i<=120 THEN 'reference' ELSE 'live' END,'mode','base')::text
      FROM generate_series(1,280) i;
      INSERT INTO entity_compute_tasks(computation,generation,created_at,reason)
      SELECT id,1,'now','fixture' FROM entity_compute_specs;
      INSERT INTO entity_compute_results(computation,task_id,canon,engine,accepted_at)
      SELECT computation,id,'ok',repeat('a',12),to_char(now() AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"')
      FROM entity_compute_tasks WHERE split_part(computation,'-',2)::int<=240;
      INSERT INTO state_compute_scheduling(id,verb,task_id,state,due_at,opened_at,result_id,fact_engine,fact_at)
      SELECT t.computation,'simulate',t.id,CASE WHEN r.id IS NULL THEN 'open' ELSE 'fact' END,
        'now','now',r.id,r.engine,r.accepted_at
      FROM entity_compute_tasks t LEFT JOIN entity_compute_results r ON r.task_id=t.id;
      INSERT INTO state_compute_rcs_prices(engine,model,computation,rcs_ms)
      SELECT repeat('a',12),repeat('b',64),'feedback-'||i,1000 FROM generate_series(1,120) i;
      INSERT INTO record_candidate_answers(question,task_id,engine,device,owner,net,canon,result,work,at,credited)
      SELECT r.computation,r.task_id,r.engine,d,d,d,'ok','{}',
        CASE WHEN split_part(r.computation,'-',2)::int<=120 THEN 100 ELSE 200 END,r.accepted_at,1
      FROM entity_compute_results r CROSS JOIN (VALUES ('one'),('two')) a(d);
    `);
    const refresh = async () => (await tx`SELECT rcs_reference_refresh(repeat('a',12),repeat('b',64)) AS active`)[0].active;
    const cost = async (id, hours=0) => (await tx`SELECT (SELECT rcs_ms FROM factory_rcs_costs(repeat('a',12),repeat('b',64),
      ARRAY[${id}::text], to_char((now()+make_interval(hours=>${hours}::integer)) AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"'))) AS price`)[0].price;
    assert.equal(await refresh(),1);
    assert.equal(await cost("feedback-241"),2000);
    assert.equal(await cost("feedback-241",4),null);
    assert.equal(await cost("feedback-1",4),1000);
    const [sample] = await tx`SELECT count(*) AS n FROM rcs_reference_inputs(repeat('a',12),repeat('b',64))`;
    assert.equal(sample.n,32);
    await tx`UPDATE record_candidate_answers SET compute_ms=999999999`;
    assert.equal(await refresh(),1);
    assert.equal(await cost("feedback-241"),2000,"elapsed time cannot reprice tasks");
    await tx`UPDATE record_candidate_answers SET work=240 WHERE work=200`;
    assert.equal(await refresh(),1);
    assert.equal(await cost("feedback-241"),2400,"recent verified work changes the next estimate");
    await tx`INSERT INTO state_compute_rcs_prices VALUES(repeat('a',12),repeat('b',64),'feedback-241',900)`;
    assert.equal(await cost("feedback-241"),900,"direct measurements always win");
    await tx`UPDATE record_candidate_answers SET work=900 WHERE work=240 AND left(md5(question),1) IN ('0','1','2','3')`;
    assert.equal(await refresh(),0,"held-out work detects drift");
    assert.equal(await cost("feedback-242"),null);
    await tx`UPDATE record_candidate_answers SET work=240 WHERE work=900`;
    await tx`UPDATE record_candidate_answers SET void=1 WHERE work=100 AND device='two'`;
    assert.equal(await refresh(),0,"one witness cannot renew a conversion");
    assert.equal(await cost("feedback-241"),900);
    throw done;
  }), error => error === done);
  console.log("PASS RCS calibration, feedback, holdout rejection, direct price precedence and expiry");
}
