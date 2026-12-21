// SPDX-License-Identifier: AGPL-3.0-or-later
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { resolve } from 'node:path';
import { factory, canon } from '../worker/tasks.js';
import { placeholders } from '../worker/db.js';
import { seedComputeWork, seedComputeWorkMany } from './pg/fixtures.mjs';

export async function officialSourceIndexCases(db) {
  await seedComputeWorkMany(db,Array.from({length:2000},(_,i)=>({id:'source-'+i,state:'open',due_at:'2026-01-01',opened_at:'2026-01-01'})));
  await db.exec(`INSERT INTO relation_task_consumers(producer,ref,question,state,asked_at,due_at)
    SELECT CASE WHEN task_id%100=0 THEN 'sparse' ELSE 'common' END,id,id,'live',opened_at,due_at FROM state_compute_work`);
  await db.exec('VACUUM ANALYZE relation_task_consumers');
  const row=await db.get(`EXPLAIN(ANALYZE,BUFFERS,TIMING OFF,FORMAT JSON)
    SELECT question FROM relation_task_consumers WHERE producer='sparse'`);
  const reads=[];
  const walk=p=>{if(p['Relation Name']==='relation_task_consumers')reads.push(p);for(const child of p.Plans || [])walk(child);};
  walk(row['QUERY PLAN'][0].Plan);
  assert.equal(reads.length,1);
  assert.equal(reads[0]['Node Type'],'Index Only Scan');
  assert.equal(reads[0]['Index Name'],'demands_producer_question');
  assert.equal(reads[0]['Actual Rows'],20);
}

export async function officialClaimGuardCases(db) {
  const now=Date.parse('2026-11-14T08:00:00.000Z'),at=new Date(now).toISOString();
  const old='2026-11-13T08:00:00.000Z',future='2026-11-15T08:00:00.000Z';
  const f=factory({verbs:{simulate:{cap:2,canon:r=>canon(r)}},producers:{common:{},selected:{}}});
  const ids=['unrelated','leased','answered','incapable','future','pinned','multi','withdrawn-source','duplicate','spot'];
  for(const [position,id] of ids.entries()) {
    await seedComputeWork(db,{id,verb:'simulate',producer:'common',state:id==='spot'?'spot':'open',fact_engine:'7bd3c7f00f18',
      due_at:id==='future'?future:old,opened_at:old,lease_until:id==='leased'?future:null});
    await db.run('UPDATE state_compute_scheduling SET zone=1,zone_position=? WHERE id=?',position,id);
    await db.run(`INSERT INTO relation_task_consumers(producer,ref,question,state,asked_at,due_at)
      VALUES('common',?,?,'live',?,?)`,id,id,old,old);
    if(id!=='unrelated')await db.run(`INSERT INTO relation_task_consumers(producer,ref,question,state,asked_at,due_at)
      VALUES('selected',?,?,?,?,?)`,id,id,id==='withdrawn-source'?'withdrawn':'live',old,old);
  }
  await db.run("UPDATE state_compute_work SET required_engine='different' WHERE id='pinned'");
  await db.run("UPDATE state_compute_work SET required_capability='other-capability' WHERE id='incapable'");
  await db.run(`INSERT INTO relation_task_consumers(producer,ref,question,state,asked_at,due_at)
    VALUES('selected','duplicate-again','duplicate','live',?,?)`,old,old);
  for(const engine of ['7bd3c7f00f18','84dd66d22de7']) {
    await db.run(`INSERT INTO record_candidate_answers(question,engine,device,owner,net,canon,result,work,at,official)
      VALUES('answered',?,'official:guard','official:guard','','{}','{}',1,?,1)`,engine,at);
    await db.run(`UPDATE state_compute_work SET lease=NULL,lease_until=NULL,leased_to=NULL WHERE id IN('multi','withdrawn-source','duplicate','spot')`);
    const jobs=await f.claim({LIBRARY:db},{device:'official:guard',capabilities:['fixed-board-input-v1']},
      {states:['open','spot'],producers:['selected'],max:4},engine,now);
    const expected=['multi','withdrawn-source','duplicate'];
    if(engine==='7bd3c7f00f18')expected.push('spot');
    assert.deepEqual(jobs.map(job=>job.question),expected);
    assert.equal(jobs[0].demands[0].state,'live');
    assert.equal(new Set(jobs.map(job=>job.question)).size,expected.length);
    assert(jobs.every(job=>job.lease));
    assert.equal((await db.get("SELECT lease_until FROM state_compute_work WHERE id='leased'")).lease_until,future);
  }
}

export async function officialClaimCutIndexCases(db) {
  await db.exec(readFileSync(new URL('../worker/pg/order_cut_indexes.sql', import.meta.url), 'utf8').replaceAll('INDEX CONCURRENTLY', 'INDEX'));
  const now = Date.parse('2026-12-21T04:15:00.000Z');
  const dueOld = '2026-11-25T00:00:00.000Z', dueOrder = '2026-12-09T00:00:00.000Z', dueFuture = '2026-12-25T00:00:00.000Z';
  const cutAt = '2026-11-15T19:20:30.870Z';
  const f = factory({ verbs: { simulate: { cap: 2, canon: r => canon(r) } }, producers: { selected: {}, board_order: {}, user_calculation: {}, rare: {} } });

  const preIds = ['pre-prefix', 'pre-protected', 'pre-cancelled-a', 'pre-cancelled-b'];
  for (const [i, id] of preIds.entries()) {
    await seedComputeWork(db, { id, verb: 'simulate', producer: 'selected', state: 'open', due_at: dueOld, opened_at: dueOld });
    const pos = id === 'pre-prefix' ? 10 : 500 + i;
    await db.run('UPDATE state_compute_scheduling SET zone=3, zone_position=? WHERE id=?', pos, id);
    await db.run("INSERT INTO relation_task_consumers(producer,ref,question,state,asked_at,due_at) VALUES('selected',?,?,'live',?,?)", id, id, dueOld, dueOld);
  }
  await seedComputeWorkMany(db, Array.from({ length: 2000 }, (_, i) => ({
    id: `pre-cancelled-${i}`, state: 'open', due_at: dueOld, opened_at: dueOld,
  })));
  await db.exec(`
    UPDATE state_compute_scheduling SET producer='selected', zone=3, zone_position=1000+task_id WHERE id LIKE 'pre-cancelled-%';
    INSERT INTO relation_task_consumers(producer,ref,question,state,asked_at,due_at)
      SELECT 'board_order', id, id, 'live', opened_at, due_at FROM state_compute_scheduling WHERE id LIKE 'pre-cancelled-%';
  `);
  const cutoff = (await db.get('SELECT max(id) n FROM entity_compute_tasks')).n;
  await db.run('SELECT compute_order_cut_stage((?::text)::jsonb)', JSON.stringify({ id: 'claim-cut', cut_at: cutAt, task_cutoff: cutoff, keep_boundary: [3, 100, 'z'], source: { fixture: true } }));
  await db.run('SELECT compute_order_cut_protect(?::text,(?::text)::jsonb)', 'claim-cut', JSON.stringify(['pre-protected']));
  await db.run('SELECT compute_order_cut_capture(?::text)', 'claim-cut');
  const digest = createHash('sha256').update('pre-protected').digest('hex');
  await db.run('SELECT compute_order_cut_activate(?::text,1,?::text)', 'claim-cut', digest);

  await seedComputeWorkMany(db, [
    ...Array.from({ length: 400 }, (_, i) => ({
      id: `order-due-${String(i).padStart(3, '0')}`, state: 'open',
      due_at: i < 200 ? dueOrder : dueFuture, opened_at: dueOrder,
    })),
    ...Array.from({ length: 400 }, (_, i) => ({
      id: `post-fact-${String(i).padStart(3, '0')}`, state: 'fact',
      due_at: dueOrder, opened_at: dueOrder, fact_at: dueOrder, fact_engine: 'e1',
    })),
    ...Array.from({ length: 40 }, (_, i) => ({
      id: `post-sel-${String(i).padStart(2, '0')}`, state: 'open',
      due_at: dueOld, opened_at: dueOld,
    })),
    { id: 'post-z0-shared', state: 'open', due_at: dueOrder, opened_at: dueOrder },
    { id: 'post-z0-future', state: 'open', due_at: dueFuture, opened_at: dueOrder },
  ]);
  await db.exec(`
    UPDATE state_compute_scheduling SET producer='board_order', zone=1, zone_position=task_id WHERE id LIKE 'order-due-%';
    UPDATE state_compute_scheduling SET producer='board_order' WHERE id LIKE 'post-fact-%';
    UPDATE state_compute_scheduling SET producer='selected', zone=3, zone_position=10000+task_id,
      waits=CASE WHEN id='post-sel-00' THEN 1 ELSE 0 END WHERE id LIKE 'post-sel-%';
    UPDATE state_compute_scheduling SET producer='user_calculation', zone=0, zone_position=1 WHERE id='post-z0-shared';
    UPDATE state_compute_scheduling SET producer='selected', zone=0, zone_position=2 WHERE id='post-z0-future';
    INSERT INTO relation_task_consumers(producer,ref,question,state,asked_at,due_at)
      SELECT 'board_order', id, id, 'live', opened_at, due_at FROM state_compute_scheduling WHERE id LIKE 'order-due-%';
    INSERT INTO relation_task_consumers(producer,ref,question,state,asked_at,due_at)
      SELECT 'selected', id, id, 'live', opened_at, due_at FROM state_compute_scheduling WHERE id LIKE 'post-sel-%' OR id='post-z0-future';
    INSERT INTO relation_task_consumers(producer,ref,question,state,asked_at,due_at)
      VALUES ('user_calculation','post-z0-shared','post-z0-shared','live','${dueOrder}','${dueOrder}'),
             ('selected','post-z0-shared','post-z0-shared','live','${dueOrder}','${dueOrder}'),
             ('rare','order-due-000','order-due-000','live','${dueOrder}','${dueOrder}');
    CREATE INDEX compute_scheduling_stock_epoch_due ON state_compute_scheduling(waits DESC, due_at, id)
      WHERE state='open' AND task_id>${cutoff} AND waits IN (0, 1);
    CREATE INDEX compute_scheduling_stock_epoch_zone ON state_compute_scheduling(
      (coalesce(zone, factory_default_zone(producer))::numeric), coalesce(zone_position, task_id), id)
      WHERE state='open' AND task_id>${cutoff};
    CREATE INDEX compute_scheduling_pre_cut_open ON state_compute_scheduling(id)
      INCLUDE (task_id, producer, waits, due_at, zone, zone_position)
      WHERE state='open' AND task_id<=${cutoff};
    ANALYZE state_compute_scheduling; ANALYZE relation_task_consumers; ANALYZE entity_compute_tasks;
  `);

  let capturedSql = null, capturedArgs = null;
  const captureDb = {
    prepare: (text) => {
      const real = db.prepare(text);
      return {
        ...real,
        bind: (...values) => {
          if (text.includes('UPDATE state_compute_work')) { capturedSql = placeholders(text); capturedArgs = values; }
          return { sql: text, args: values, all: async () => ({ results: [] }) };
        },
      };
    },
    batch: async (stmts) => stmts.map(() => ({ results: [] })),
  };
  await f.claim({ LIBRARY: captureDb }, { device: 'official:cut', capabilities: ['fixed-board-input-v1'] },
    { states: ['open'], producers: ['selected'], max: 3 }, 'e1', now);
  assert.ok(capturedSql, 'captured official open claim SQL');
  const literal = v => v === null ? 'NULL' : typeof v === 'number' ? String(v) : `'${String(v).replaceAll("'", "''")}'`;
  await db.exec(`PREPARE cut_claim AS ${capturedSql}`);
  try {
    for (const mode of ['force_generic_plan', 'force_custom_plan']) {
      await db.exec(`SET plan_cache_mode = ${mode}; BEGIN`);
      const explained = await db.get(`EXPLAIN (ANALYZE, FORMAT JSON, TIMING OFF) EXECUTE cut_claim(${capturedArgs.map(literal).join(',')})`);
      await db.exec('ROLLBACK');
      let taskScans = 0, consumerReads = 0, stockDueUsed = false, openVerbUsed = false;
      const walk = node => {
        if (node['Relation Name'] === 'entity_compute_tasks' && (node['Actual Loops'] || 0) > 0) taskScans += node['Actual Loops'];
        if (node['Relation Name'] === 'relation_task_consumers' && (node['Actual Loops'] || 0) > 0)
          consumerReads += Math.max(1, (node['Actual Rows'] || 0) + (node['Rows Removed by Filter'] || 0)) * node['Actual Loops'];
        if (node['Index Name'] === 'compute_scheduling_stock_epoch_due' && (node['Actual Loops'] || 0) > 0) stockDueUsed = true;
        if (node['Index Name'] === 'compute_scheduling_open_verb' && (node['Actual Loops'] || 0) > 0) openVerbUsed = true;
        for (const child of node.Plans || []) walk(child);
      };
      walk(explained['QUERY PLAN'][0].Plan);
      assert.equal(taskScans, 0, `${mode}: indexed cut claim must not scan entity_compute_tasks (${taskScans})`);
      assert.equal(stockDueUsed, true, `${mode}: indexed cut claim must use compute_scheduling_stock_epoch_due`);
      assert.equal(openVerbUsed, false, `${mode}: indexed cut claim must not fall back to compute_scheduling_open_verb`);
      assert.ok(consumerReads <= 100, `${mode}: dense cut claim must not probe relation_task_consumers per board_order row (${consumerReads})`);
    }
  } finally {
    await db.exec('DEALLOCATE cut_claim; RESET plan_cache_mode');
  }

  const claimed = await f.claim({ LIBRARY: db }, { device: 'official:cut', capabilities: ['fixed-board-input-v1'] },
    { states: ['open'], producers: ['selected'], max: 5 }, 'e1', now);
  assert.deepEqual(claimed.map(j => j.question), ['post-z0-shared', 'pre-prefix', 'pre-protected', 'post-sel-00', 'post-sel-01']);
  const rare = await f.claim({ LIBRARY: db }, { device: 'official:cut', capabilities: ['fixed-board-input-v1'] },
    { states: ['open'], producers: ['rare'], max: 2 }, 'e1', now);
  assert.deepEqual(rare.map(j => j.question), ['order-due-000']);
  const all = await f.claim({ LIBRARY: db }, { device: 'official:cut', capabilities: ['fixed-board-input-v1'] },
    { states: ['open'], producers: null, max: 2 }, 'e1', now);
  assert.deepEqual(all.map(j => j.question), ['order-due-001', 'order-due-002']);

  await db.exec('DROP INDEX compute_scheduling_stock_epoch_due');
  const zoneOnly = await f.claim({ LIBRARY: db }, { device: 'official:cut', capabilities: ['fixed-board-input-v1'] },
    { states: ['open'], producers: ['selected'], max: 2 }, 'e1', now);
  assert.deepEqual(zoneOnly.map(j => j.question), ['post-sel-02', 'post-sel-03']);
}

if(process.argv[1] && pathToFileURL(resolve(process.argv[1])).href===import.meta.url) {
  const {testDb}=await import('./pg/test_db.mjs');
  for(const run of [officialSourceIndexCases,officialClaimGuardCases,officialClaimCutIndexCases]) {
    const db=await testDb('library');
    try{await run(db);console.log(run.name+': pass');}finally{await db.close();}
  }
}
