// The surrounding native PostgreSQL fixture owns the schema and connections.
import assert from "node:assert/strict";

export async function checkDispatchPhases(sql) {
  const complete = new Error("rollback dispatch fixture");
  await assert.rejects(sql.begin(async tx => {
    const at = "2026-11-01T12:00:00.000Z", until = "2026-11-01T13:00:00.000Z";
    const sample = { rows: 500, max: 500, horizon: 600000, low: 120000, slots: 2, want: 600000,
      pace: 100, first: 3, row_max: 500, sample_limit: 501, since: "2026-11-01T11:50:00.000Z" };
    const budget = async (overrides = {}) => (await tx`SELECT * FROM factory_refill('speed-probe','fleet-engine',
      ${at}::text,${JSON.stringify({...sample,...overrides})}::text::jsonb)`)[0];
    const deliver = async (name, when, count) => tx`INSERT INTO record_candidate_answers
      (question,engine,device,owner,canon,result,work,at)
      SELECT ${name}::text||i,'fleet-engine','speed-probe','speed-probe','ok','{}',1,${when}
      FROM generate_series(1,${count}::int) i`;
    assert.equal((await budget({pace:null,rows:3})).row_cap,3);
    await deliver("anchor","2026-11-01T11:59:00.000Z",1);
    assert.equal((await budget()).row_cap,3,"one timestamp is only a baseline");
    await deliver("burst","2026-11-01T11:59:10.000Z",10);
    assert.equal((await budget()).row_cap,60,"one batch counts its ten rows over the receipt interval");
    await deliver("slow",at,1);
    const slower = await budget();
    assert(slower.row_cap>1 && slower.row_cap<11,"recent slow work outweighs an earlier burst");
    assert.equal((await budget({since:"2026-11-01T11:59:30.000Z"})).row_cap,3,"expired history cannot boost a new session");
    await tx`DELETE FROM record_candidate_answers WHERE device='speed-probe'`;
    await tx.unsafe(`INSERT INTO entity_compute_specs(id,verb,request)
      SELECT 'fleet-'||i,'simulate','{}' FROM generate_series(1,1085)i;
      INSERT INTO entity_compute_tasks(computation,generation,created_at,reason)
      SELECT id,1,'2026-11-01','fixture' FROM entity_compute_specs WHERE id LIKE 'fleet-%';
      INSERT INTO state_compute_scheduling(id,task_id,verb,state,due_at,opened_at,zone,zone_position)
      SELECT computation,id,'simulate','open','2026-11-01','2026-11-01',3,substr(computation,7)::int
      FROM entity_compute_tasks WHERE computation LIKE 'fleet-%';
      UPDATE state_compute_scheduling SET zone=0 WHERE id='fleet-1085';
      INSERT INTO record_candidate_answers(question,engine,device,owner,net,canon,result,work,at)
      SELECT 'fleet-'||i,'fleet-engine','prior','fleet-a','campus-a','ok','{}',1,'2026-11-01'
      FROM generate_series(1,1024)i;
      ANALYZE state_compute_dispatch_phases; ANALYZE state_compute_scheduling;`);
    const stock = async review => Number((await tx`SELECT factory_phase_stock('fleet-engine',${at},10000,${review}) AS n`)[0].n);
    const head = async (ownerId, networkId) => (await tx`SELECT id FROM factory_head(${at},0,3,'fleet-engine','[]',${ownerId},${networkId},NULL,600,0,'[]')`)[0]?.id;
    assert.equal(await stock(false),61);
    assert.equal(await stock(true),1024);
    assert.equal(await head("fleet-b","campus-b"),"fleet-1085");
    await tx`UPDATE state_compute_scheduling SET state='withdrawn' WHERE id='fleet-1085'`;
    assert.equal(await head("fleet-b","campus-b"),"fleet-1");
    const join = async siblings => (await tx`SELECT id FROM factory_candidates(${at},0,3,'old-engine',${JSON.stringify(siblings)},
      'fresh','net-fresh',NULL,7200,0,'["open"]','["simulate"]',1,NULL,'fleet-engine',NULL,false)`)[0]?.id;
    assert.equal(await join([]),'fleet-1');
    await tx`INSERT INTO record_candidate_answers(question,engine,device,owner,net,canon,result,work,at)
      VALUES ('fleet-1','fleet-engine','second','second','network-2','ok','{}',1,${at})`;
    assert.equal(await join(['prior']),undefined,'a second lead cannot make a sibling independent');
    await tx`DELETE FROM record_candidate_answers WHERE device='second'`;
    await tx`INSERT INTO record_candidate_answers(question,engine,device,owner,net,canon,result,work,at)
      VALUES ('fleet-1','old-engine','x','x','x','{"score":2}','{}',1,${at})`;
    assert.equal(await join([]),'fleet-1','one divergent answer still needs independent confirmation');
    await tx`INSERT INTO record_candidate_answers(question,engine,device,owner,net,canon,result,work,at)
      VALUES ('fleet-1','old-engine','y','y','y','{"score":2}','{}',1,${at})`;
    assert.equal(await join([]),'fleet-2','a completed grace pair must yield to the next eligible question');
    assert.equal(await join(['prior']),undefined,'a linked device cannot validate its peer across versions');
    await tx`UPDATE record_candidate_answers SET void=1 WHERE device='y'`;
    assert.equal(await join([]),'fleet-1');
    await tx`DELETE FROM record_candidate_answers WHERE engine='old-engine'`;
    assert.equal(await head("fleet-a","another-net"),"fleet-1025");
    assert.equal(await head("another-owner","campus-a"),"fleet-1025");
    for (let i=0;i<60;i++) {
      const device="fleet-device-"+i;
      const leased=await tx`SELECT id FROM factory_lease_pack_zoned(${at},3,'fleet-engine',${JSON.stringify([device])},
        'fleet-a','campus-a',NULL,600,0,'["simulate"]',NULL,NULL,NULL,1,${"lease-"+i},${until},${device},3)`;
      assert.equal(leased[0]?.id,"fleet-"+(1025+i));
      await tx`INSERT INTO record_candidate_answers(question,engine,device,owner,net,canon,result,work,at)
        VALUES (${leased[0].id},'fleet-engine',${device},'fleet-a','campus-a','ok','{}',1,${at})`;
      await tx`UPDATE state_compute_scheduling SET lease=NULL,leased_to=NULL,lease_until=NULL WHERE id=${leased[0].id}`;
    }
    assert.equal(Number((await tx`SELECT factory_first_completions('fleet-engine',${at},${until}) AS n`)[0].n),60);
    assert.equal(await stock(false),0);
    assert.equal(await stock(true),1084);
    assert.equal(await head("fleet-a","campus-a"),undefined);
    assert.equal((await tx`SELECT factory_only_own_reviews('fleet-engine','fleet-a','campus-a') AS waiting`)[0].waiting,true);
    const plan=(await tx`EXPLAIN (ANALYZE,BUFFERS,TIMING OFF,FORMAT JSON) SELECT id FROM factory_head(${at},0,3,
      'fleet-engine','[]','fleet-a','campus-a',NULL,600,0,'[]')`)[0]["QUERY PLAN"][0].Plan;
    assert(plan["Shared Hit Blocks"]<500,"own-answer bucket must be skipped in one seek: "+plan["Shared Hit Blocks"]);
    await tx`UPDATE state_compute_dispatch_build SET ready=false`;
    const legacy=(await tx`EXPLAIN (ANALYZE,BUFFERS,TIMING OFF,FORMAT JSON) SELECT id FROM factory_head(${at},0,3,
      'fleet-engine','[]','fleet-a','campus-a',NULL,600,0,'[]')`)[0]["QUERY PLAN"][0].Plan;
    assert(legacy["Shared Hit Blocks"]>500,"the same FIFO-only workload must exceed the phase-index budget");
    await tx`UPDATE state_compute_dispatch_build SET ready=true`;

    await tx`UPDATE record_candidate_answers SET void=1 WHERE question='fleet-1'`;
    assert.equal(await stock(false),1);
    assert.equal(await head("fleet-b","campus-b"),"fleet-2");
    const priced=await tx`INSERT INTO state_compute_rcs_prices(engine,model,computation,rcs_ms)
      SELECT 'fleet-engine','model',id,600000 FROM state_compute_scheduling WHERE id IN ('fleet-1','fleet-2') RETURNING computation`;
    assert.equal(priced.length,2);
    const pack=await tx`SELECT id FROM factory_lease_pack_rcs(${at},3,'fleet-engine','[]','fleet-b','campus-b',
      NULL,600,0,'["simulate"]',NULL,NULL,NULL,2,'priced',${until},'other',3,
      '{"model":"model","target_rcs_ms":600000,"max_rcs_ms":600000,"fallback_rows":1}')`;
    assert.deepEqual(pack.map(x=>x.id),["fleet-2"]);
    assert.equal(await stock(false),1);
    await tx`UPDATE state_compute_scheduling SET state='fact' WHERE id='fleet-2'`;
    assert.equal((await tx`SELECT count(*)::integer AS n FROM state_compute_dispatch_phases WHERE question='fleet-2'`)[0].n,0);
    await tx`UPDATE state_compute_dispatch_build SET ready=false,cursor_id=NULL`;
    await tx`DELETE FROM state_compute_dispatch_phases`;
    assert.equal((await tx`SELECT factory_build_phase_page(100) AS ready`)[0].ready,false);
    assert.equal((await tx`SELECT factory_phase_stock('fleet-engine',${at},1000,false) AS n`)[0].n,null);
    while (!(await tx`SELECT factory_build_phase_page(250) AS ready`)[0].ready) {}
    assert.equal(await stock(false),1);
    assert.equal(await stock(true),1082);
    assert.equal(await stockForOtherEngine(),1083);
    async function stockForOtherEngine() {
      return Number((await tx`SELECT factory_phase_stock('another-engine',${at},10000,false) AS n`)[0].n);
    }
    console.log("ok 60 campus devices receive distinct first computations; independent verification, RCS order, voiding and zone priority hold; self-only lookup used "+plan["Shared Hit Blocks"]+" buffers (FIFO control "+legacy["Shared Hit Blocks"]+")");
    throw complete;
  }), error => error === complete);
}

export async function checkPhaseClaimRace(sql) {
  await sql.unsafe(`INSERT INTO entity_compute_specs(id,verb,request) VALUES ('race-a','simulate','{}'),('race-b','simulate','{}');
    INSERT INTO entity_compute_tasks(computation,generation,created_at,reason)
      SELECT id,1,'2026-11-01','fixture' FROM entity_compute_specs;
    INSERT INTO state_compute_scheduling(id,task_id,verb,state,due_at,opened_at)
      SELECT computation,id,'simulate','open','2026-11-01','2026-11-01' FROM entity_compute_tasks`);
  await sql.begin(async tx => {
    await tx`SELECT 1 FROM state_compute_scheduling WHERE id='race-a' FOR UPDATE`;
    const [next] = await sql`SELECT factory_take('2026-11-02',3,'e','[]','b','net-b',NULL,600,0,'["simulate"]',NULL,NULL,NULL,1) AS id`;
    assert.equal(next.id,'race-b');
  });
  const head=async () => (await sql`SELECT id FROM factory_head('2026-11-02',0,3,'e','[]','b','net-b',NULL,600,0,'[]')`)[0].id;
  await sql.begin(async tx => {
    await tx`INSERT INTO record_candidate_answers(question,engine,device,owner,net,canon,result,work,at)
      VALUES ('race-b','e','a','a','net-a','ok','{}',1,'2026-11-01')`;
    assert.equal(await head(),'race-a');
  });
  assert.equal(await head(),'race-b');
  await sql.unsafe(`INSERT INTO entity_compute_specs(id,verb,request)
      SELECT 'parallel-'||i,'simulate','{}' FROM generate_series(1,60)i;
    INSERT INTO entity_compute_tasks(computation,generation,created_at,reason)
      SELECT id,1,'2026-11-01','fixture' FROM entity_compute_specs WHERE id LIKE 'parallel-%';
    INSERT INTO state_compute_scheduling(id,task_id,verb,state,due_at,opened_at,zone)
      SELECT computation,id,'simulate','open','2026-11-01','2026-11-01',1 FROM entity_compute_tasks WHERE computation LIKE 'parallel-%'`);
  const grants = await Promise.all(Array.from({length:60}, (_,i) => sql`
    SELECT id FROM factory_lease_pack_zoned('2026-11-02',3,'e','[]','a','net-a',NULL,600,0,
      '["simulate"]',NULL,NULL,NULL,1,${"parallel-lease-"+i},'2026-11-03',${"device-"+i},3)`));
  assert(grants.every(g => g.length===1 && g[0].id.startsWith("parallel-")));
  assert.equal(new Set(grants.map(g => g[0].id)).size,60);
  console.log('ok 60 concurrent first-pack requests from the same campus claim 60 distinct tasks');
  console.log('ok locked FIFO head yields to another first task; verification priority becomes visible with the answer commit');
}
