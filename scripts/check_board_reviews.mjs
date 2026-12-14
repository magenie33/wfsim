import { prepareIntakeBuild } from './build_batches.mjs';
import { BUILD_WORKFLOW_PRODUCER } from '../worker/build_workflows.js';
import { seedComputeWork } from "./pg/fixtures.mjs";
import assert from 'node:assert/strict';
import {drainBuildAdmission} from './pg/build_admission_fixture.mjs';
import { testDb } from './pg/test_db.mjs';
import { boardReviewsRoute, BOARD_REVIEW_PRODUCER, calibrateBoard } from '../worker/board_reviews.js';
import { BOARD_PRODUCERS } from '../worker/board_tasks.js';
import { facts } from '../worker/factory.js';
import { questionId, canon } from '../worker/tasks.js';
import { syncRoute } from '../worker/sync.js';
import { setDial } from '../worker/dials.js';
import { readFileSync } from 'node:fs';
import { tell } from './order_credit.mjs';
import { runInNewContext } from 'node:vm';
import { clientSource } from './ci_client_inputs.mjs';
import { appraiseRoute } from '../worker/appraise.js';

const realRandom = Math.random; Math.random = () => 0.5;
const db = await testDb('library');
if(process.argv.includes('--break-source-ack')) {
 const original=readFileSync(new URL('../worker/pg/build_workflows.sql',import.meta.url),'utf8').match(/CREATE OR REPLACE FUNCTION build_spend_submissions[^]*?END \$\$;/)[0];
 const broken=original.replace("    IF EXISTS(SELECT 1 FROM relation_build_intake_sources WHERE source_id=input.id) THEN CONTINUE;END IF;\n",'');
 assert.notEqual(broken,original);await db.exec(broken);
}
let engine = 'e1';
const env = { LIBRARY: db, ASSETS: { fetch: async () => Response.json({engine}) } };
const identity='a'.repeat(32), ruler='standard_single_target', mode='cycle';
const record={weapon:'laetum',mods:['serration']};
const target={identity,ruler,mode,engine};
const now=new Date().toISOString(), old='2026-01-01T00:00:00.000Z';
await db.run('INSERT INTO entity_weapon_builds(id,at,record) VALUES (?,?,?)',identity,old,JSON.stringify(record));
await db.run('INSERT INTO state_board_measurement_selection(identity,ruler,mode,measured_by,score,metric,cost_seconds,started_at,finished_at) VALUES (?,?,?,?,?,?,?,?,?)',identity,ruler,mode,'old-engine',10,'kpm',1,old,old);
const call=async(body,path='/api/board/review')=>{
 if(path==='/api/board/review') {
  const baseline=await db.get('SELECT score,metric FROM state_board_measurement_selection WHERE identity=? AND ruler=? AND mode=?',body.identity,body.ruler,body.mode);
  body={request:{record,ruler,mode},observed_score:(baseline?.score??10)+5,baseline_score:baseline?.score??10,metric:baseline?.metric??'kpm',...body};
 }
 const res=await boardReviewsRoute(new Request('https://wfsim.test'+path,{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify(body)}),env,path);
 const result={status:res.status,...await res.json()};
 if(path==='/api/board/review' && result.accepted) {
  const inbox=await db.get('SELECT * FROM record_build_submissions WHERE id=?','review:'+result.id);
  const observation={...JSON.parse(inbox.observation),valid:true};
  const input=await prepareIntakeBuild({id:identity,at:inbox.at,record,observation,from:[inbox.id],initiator:'anonymous',
    flow:{schema:1,scope:{boards:[{id:ruler}],modes:{laetum:[mode]}},builds:[],templates:[{record,ruler,mode}],patches:[{set:{},remove:[]}],
      nodes:[{kind:'measure',identity,ruler,mode,template:0,patch:0}]}});
  await db.run('SELECT build_intake_batch(?::text)',JSON.stringify([input]));
  await db.run('SELECT build_ack_submissions(?::text)',JSON.stringify([inbox]));
  await drainBuildAdmission(db);
 }
 return result;
};
async function cancelFlow(reviewId) {
 const r=await db.get('SELECT * FROM entity_measurement_reviews WHERE id=?',reviewId);
 if(r.workflow) {
  await db.run("UPDATE state_build_workflows SET state='cancelled' WHERE id=?",r.workflow);
  const demands=await db.all("SELECT ref FROM relation_task_consumers WHERE producer='build_workflow' AND split_part(ref,'|',1)=?",r.workflow);
  for(const d of demands)await facts().withdraw(env,'build_workflow',d.ref);
 } else await facts().withdraw(env,'board_review',r.ref);
}
const proof = () => {
 const at=new Date().toISOString();
 return {at,witnesses:[0,1].map(position=>({position,device:'device'+position,owner:'owner'+position,official:0,completed_at:at,credited_at:at}))};
};
async function publishReview(demand,fact) {
 Object.assign(fact,proof());
 const row=await db.get('SELECT workflow FROM entity_measurement_reviews WHERE id=?',demand.payload.review);
 if(!row.workflow)return db.batch(BOARD_REVIEW_PRODUCER.on_fact_writes(env,demand,fact));
 const d=await db.get("SELECT * FROM relation_task_consumers WHERE producer='build_workflow' AND payload::jsonb->>'review'=?",demand.payload.review);
 return db.batch(BUILD_WORKFLOW_PRODUCER.on_fact_writes(env,{...d,payload:JSON.parse(d.payload)},fact));
}
let clockShift=0;
const age=()=>db.run('UPDATE entity_measurement_reviews SET created_at=?,round_at=? WHERE id=?',old,new Date(Date.parse(old)+clockShift++*3_600_000).toISOString(),accepted.id);
const score=()=>db.get('SELECT * FROM state_board_measurement_selection WHERE identity=?',identity);
const state=async id=>(await call({ids:[id]},'/api/board/review/status')).reviews[0];
let passed=0;
const check=async(name,fn)=>{await fn();passed++;console.log('  ok  '+name);};
let accepted;
await check('only a current-engine stored row can ask for review',async()=>{
 assert.equal((await call({...target,identity:'b'.repeat(32)})).status,404);
 assert.equal((await call({...target,engine:'old'})).status,409);
 assert.equal((await call({...target,score:999})).status,400);
});
await check('ordinary scorer receipts never answer a fresh review round',async()=>{
 await tell([{identity,ruler,mode,score:999,metric:'kpm',work:100}],engine,async(action,body)=>{
  assert.equal(action,'answer');assert.ok(!body.producers.includes('board_review'));return {states:[null]};
 });
});
const cached=await questionId('simulate',{record,ruler,mode});
await check('legacy version-only review requests cannot create work',async()=>{
 const raw=await boardReviewsRoute(new Request('https://wfsim.test/api/board/review',{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify(target)}),env,'/api/board/review');
 assert.equal(raw.status,400);
 assert.equal((await call({...target,observed_score:10})).skipped,true);
 assert.equal((await call({...target,baseline_score:11})).status,409);
 assert.equal((await db.get('SELECT count(*) n FROM entity_measurement_reviews')).n,0);
});
await (async (fixtureDb,args)=>{await seedComputeWork(fixtureDb,{id:args[0],verb:"simulate",request:args[1],state:"fact",due_at:args[2],opened_at:args[3],canon:args[4],fact_engine:args[5],fact_at:args[6]});})(db,[cached,canon({record,ruler,mode}),old,old,canon({score:10,metric:'kpm',work:100}),engine,old]);
await db.run('INSERT INTO record_candidate_answers(question,engine,device,owner,canon,result,work,at) VALUES (?,?,?,?,?,?,?,?)',cached,engine,'cached-witness','cached-owner',canon({score:10,metric:'kpm',work:100}),JSON.stringify({score:10,metric:'kpm'}),100,old);
await check('review opens a fresh round under the same computation and preserves the old public score',async()=>{
 accepted=await call(target);assert.equal(accepted.ok,true);
 const row=await db.get('SELECT * FROM entity_measurement_reviews');
 assert.equal(row.question,cached);assert.equal((await score()).score,10);
  const source=await db.get('SELECT source FROM entity_build_workflows WHERE id=?',row.workflow);
 assert.deepEqual(source.source.observation,{score:15,metric:'kpm',engine,baseline_score:10,baseline_finished_at:old,request:{record,ruler,mode},ruler,mode,review:row.id,valid:true});
 assert.equal((await db.get('SELECT state FROM state_compute_work WHERE id=?',row.question)).state,'open');
});
await check('repeated and concurrent requests share one review',async()=>{
 const duplicates=await Promise.all([call(target),call(target),call(target)]);
 assert.ok(duplicates.every(row=>row.id===accepted.id));
 assert.equal((await db.get('SELECT count(*) AS n FROM entity_measurement_reviews')).n,1);
});
await check('acceptance retries and status keep the frozen record after library changes',async()=>{
 await db.run('UPDATE entity_weapon_builds SET record=? WHERE id=?',JSON.stringify({...record,mods:['changed']}),identity);
 assert.equal((await call(target)).id,accepted.id);
 const review=await db.get('SELECT * FROM entity_measurement_reviews WHERE id=?',accepted.id);
 const q=await db.get('SELECT request FROM state_compute_work WHERE id=?',review.question);
 assert.deepEqual(JSON.parse(q.request).record,record);
 assert.deepEqual((await state(accepted.id)).record,record);
 await db.run('UPDATE entity_weapon_builds SET record=? WHERE id=?',JSON.stringify(record),identity);
});
const witness=d=>({device:d.repeat(24),owner:'owner-'+d,siblings:[d.repeat(24),'cap:fixed-board-input-v1'],net:'net-'+d,lanes:8});
await check('one witness cannot replace a published score',async()=>{
 const who=witness('1'),work=await facts().next(env,who,engine);
 assert.equal(work.demands[0].producer,'build_workflow');
 await facts().answer(env,who,{lease:work.lease,engine,result:{score:15,metric:'kpm'},work:100});
 assert.equal((await score()).score,10);assert.equal((await state(accepted.id)).state,'waiting');
});
await check('review status exposes frozen public inputs and aggregate progress only',async()=>{
 const status=await state(accepted.id);
 assert.deepEqual(Object.keys(status).sort(),['id','identity','ruler','mode','record','state','phase','witnesses',
  'created_at','completed_at','engine','score','baseline','current_score','metric','current_by'].sort());
 assert.deepEqual(status.record,record);
 assert.equal(status.witnesses,1);
 assert.equal(status.current_score,10);assert.equal(status.current_by,'old-engine');
});
await check('an independent agreeing witness atomically replaces only the reviewed row',async()=>{
 const who=witness('2'),work=await facts().next(env,who,engine);
 await facts().answer(env,who,{lease:work.lease,engine,result:{score:15,metric:'kpm'},work:100});
 assert.equal((await score()).score,15);assert.equal((await score()).review_id,accepted.id);
 assert.equal(Number((await score()).publication_zone),0,'an accepted correction inherits its computation zone');
 assert.equal((await state(accepted.id)).state,'succeeded');
 const status=await state(accepted.id);
 assert.deepEqual(status.record,record);
 assert.equal(status.current_score,15);assert.equal(status.current_by,'verified:'+engine);
});
await check('a completed review is coalesced during its cooldown',async()=>{
 assert.equal((await call(target)).id,accepted.id);
 assert.equal((await db.get('SELECT count(*) AS n FROM state_compute_work')).n,1);
});
await check('older cached board facts cannot overwrite a newer verified review',async()=>{
 await db.run("INSERT INTO entity_compute_batches(id,at,total) VALUES ('cached',?,1)",now);
 await db.run("INSERT INTO state_board_pending_work(batch,build_id,ruler,mode) VALUES ('cached',?,?,?)",identity,ruler,mode);
 await facts().demand(env,{producer:'refresh',ref:identity+'|'+ruler+'|'+mode,verb:'simulate',request:{record,ruler,mode},due_in_ms:100,payload:{identity,ruler,mode,batch:'cached'}},engine);
 assert.equal((await score()).score,15);
});
await check('retracting an older ordinary fact preserves a reviewed score',async()=>{
 await BOARD_PRODUCERS.refresh.on_retract(env,{payload:{identity,ruler,mode,batch:'cached'}});
 assert.equal((await score()).score,15); assert.equal((await score()).review_id,accepted.id);
 await db.run("DELETE FROM state_board_pending_work WHERE batch='cached'");
});
await check('a changed baseline is not overwritten by a late review',async()=>{
 await age();
 accepted=await call(target);
 await db.run("UPDATE state_board_measurement_selection SET score=20,measured_by='e1',finished_at=?,review_id=NULL",now);
 for(const digit of ['3','4']){const who=witness(digit),work=await facts().next(env,who,engine);assert.ok(work);await facts().answer(env,who,{lease:work.lease,engine,result:{score:17,metric:'kpm'},work:100});}
 assert.equal((await score()).score,20);assert.equal((await state(accepted.id)).state,'superseded');
});
await check('both protocol 8 paths dispatch review rows as ordinary board work',async()=>{
 for(const proc of [0,1]){
  await age();const review=await call(target); accepted=review;
  await setDial(env,'sync_proc',proc,'check');
  const digit=String(5+proc),verifier=digit.repeat(24);
  const response=await syncRoute(new Request('https://wfsim.test/api/board/sync',{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify({verifier,engine,protocol:8,capabilities:['fixed-board-input-v1'],consent:{v:3,at:now},lanes:8,want_ms:1000})}),env);
  const got=await response.json();assert.ok(got.pack?.tasks?.some(task=>task.identity===identity),JSON.stringify(got));
  assert.equal((await score()).score,20);
  const q=await db.get('SELECT question FROM entity_measurement_reviews WHERE id=?',review.id);
  await db.run("UPDATE entity_measurement_reviews SET state='failed' WHERE id=?",review.id);
  await cancelFlow(review.id);
  await facts().release(env,verifier,got.pack.lease);
  assert.ok(q.question);
 }
});
await check('a withdrawn round terminates and can be requested again after cooldown',async()=>{
 await age(); accepted=await call(target);
 const review=await db.get('SELECT * FROM entity_measurement_reviews WHERE id=?',accepted.id);
 await cancelFlow(review.id);
 assert.equal((await state(accepted.id)).state,'failed');
 await age();
 const pendingRes=await boardReviewsRoute(new Request('https://wfsim.test/api/board/review',{method:'POST',headers:{'content-type':'application/json'},
  body:JSON.stringify({request:{record,ruler,mode},observed_score:25,baseline_score:20,metric:'kpm',...target})}),env,'/api/board/review');
 const pending={status:pendingRes.status,...await pendingRes.json()};
 assert.equal(pending.status,200);assert.equal(pending.accepted,true);assert.notEqual(pending.id,accepted.id);
 const polled=await state(pending.id);
 assert.equal(polled.state,'waiting','status poll before admission must not kill a new review on a previously withdrawn question');
 assert.equal(polled.phase,'Preparing task');
 const inbox=await db.get('SELECT * FROM record_build_submissions WHERE id=?','review:'+pending.id);
 const observation={...JSON.parse(inbox.observation),valid:true};
 const input=await prepareIntakeBuild({id:identity,at:inbox.at,record,observation,from:[inbox.id],initiator:'anonymous',
  flow:{schema:1,scope:{boards:[{id:ruler}],modes:{laetum:[mode]}},builds:[],templates:[{record,ruler,mode}],patches:[{set:{},remove:[]}],
   nodes:[{kind:'measure',identity,ruler,mode,template:0,patch:0}]}});
 await db.run('SELECT build_intake_batch(?::text)',JSON.stringify([input]));
 await db.run('SELECT build_ack_submissions(?::text)',JSON.stringify([inbox]));
 await drainBuildAdmission(db);
 const admitted=await db.get('SELECT * FROM entity_measurement_reviews WHERE id=?',pending.id);
 assert.equal(admitted.state,'waiting');assert.ok(admitted.workflow,'admitted review must open a workflow');
 accepted=pending;
});
await check('overdue reviews use the official backstop and the same guarded publication',async()=>{
 await db.run('UPDATE state_compute_work SET due_at=? WHERE id=(SELECT question FROM entity_measurement_reviews WHERE id=?)',old,accepted.id);
 await db.run(`INSERT INTO relation_measurement_witnesses
   SELECT identity,ruler,mode,finished_at,measured_by,'official:baseline','official:baseline',1,finished_at,finished_at,0
   FROM state_board_measurement_selection WHERE identity=?`,identity);
 const who={device:'official:review',capabilities:['fixed-board-input-v1']},[job]=await facts().claim(env,who,{states:['open'],producers:['build_workflow'],max:1},engine);
 assert.ok(job?.question);
 await facts().answerOfficial(env,who,{question:job.question,engine,result:{score:21,metric:'kpm'},work:100});
 assert.equal((await score()).score,21);assert.equal((await state(accepted.id)).state,'succeeded');
});
await check('retraction skips invalid older review proofs and leaves newer proofs intact',async()=>{
 const first=await db.get('SELECT * FROM entity_measurement_reviews WHERE id=?',accepted.id);
 await age();accepted=await call(target);
 for(const digit of ['8','9']){const who=witness(digit),work=await facts().next(env,who,engine);assert.ok(work);await facts().answer(env,who,{lease:work.lease,engine,result:{score:22,metric:'kpm'},work:100});}
 const second=await db.get('SELECT * FROM entity_measurement_reviews WHERE id=?',accepted.id);
 const retract=row=>BOARD_REVIEW_PRODUCER.on_retract(env,{ref:row.ref,question:row.question,payload:{review:row.id}});
 await retract(first);assert.equal((await score()).score,22);assert.equal((await score()).review_id,second.id);
 await retract(second);assert.equal((await score()).score,20);assert.equal((await score()).review_id,null);
 assert.equal((await db.get('SELECT device FROM relation_measurement_witnesses WHERE identity=?',identity)).device,'official:baseline');
});
await check('the deployed daemon role can deliver a review with its proof atomically',async()=>{
 await age();accepted=await call(target);
 const row=await db.get('SELECT * FROM entity_measurement_reviews WHERE id=?',accepted.id);
 const schema=(await db.get('SELECT current_schema() AS name')).name;
 await db.exec(`CREATE ROLE wfsim_factoryd; GRANT USAGE ON SCHEMA ${schema} TO wfsim_factoryd;`);
 const grants=readFileSync(new URL('../deploy/factoryd_grants.sql',import.meta.url),'utf8');
 await db.exec([...grants.matchAll(/GRANT (?!CONNECT)[^;]+;/g)].map(match=>match[0]).join('\n'));
 await db.exec('SET ROLE wfsim_factoryd');
 try{
  assert.equal(await BOARD_REVIEW_PRODUCER.still_wanted(env,{ref:row.ref,question:row.question}),true);
  await publishReview({ref:row.ref,question:row.question,payload:{review:row.id}},
   {engine,task_id:row.task_id,result:{score:20,metric:'kpm'}});
 }finally{await db.exec('RESET ROLE');}
 assert.equal((await score()).review_id,row.id);assert.equal((await state(row.id)).state,'succeeded');
});
await check('an invalidated review cannot resurrect an unproven community baseline',async()=>{
 await age();await db.run("UPDATE state_board_measurement_selection SET review_id=NULL,measured_by='verified:e1' WHERE identity=?",identity);
 accepted=await call(target);const row=await db.get('SELECT * FROM entity_measurement_reviews WHERE id=?',accepted.id);
 const demand={ref:row.ref,question:row.question,payload:{review:row.id}};
 await publishReview(demand,{engine,task_id:row.task_id,result:{score:23,metric:'kpm'}});
 await BOARD_REVIEW_PRODUCER.on_retract(env,demand);await BOARD_REVIEW_PRODUCER.on_retract(env,demand);
 assert.ok((await db.get('SELECT retired_at FROM board_facts WHERE identity=?',identity)).retired_at);
 assert.equal((await db.get('SELECT count(*) AS n FROM state_board_measurement_selection WHERE identity=?',identity)).n,1,'the invalid score remains an auditable removal event');
 await db.run('DELETE FROM state_board_measurement_selection WHERE identity=?',identity);
 await db.run('INSERT INTO state_board_measurement_selection(identity,ruler,mode,measured_by,score,metric,cost_seconds,started_at,finished_at) VALUES (?,?,?,?,?,?,?,?,?)',identity,ruler,mode,'e1',20,'kpm',0,now,now);
 await db.run('DELETE FROM state_board_pending_work WHERE batch=?','review-repair:'+row.id);
});
await check('a queued review survives deployment while its baseline stays until agreement',async()=>{
 await age();accepted=await call(target);
 engine='e2'; env.ASSETS={fetch:async()=>Response.json({engine})};
 assert.equal((await state(accepted.id)).state,'waiting');
 const who=witness('7'),work=await facts().next(env,who,engine);
 if(work)await facts().answer(env,who,{lease:work.lease,engine,result:{score:999,metric:'kpm'},work:100});
 assert.equal((await score()).score,20);
});
await check('legacy calibration calls create no task and touch no database',async()=>{
 const forbidden={get LIBRARY(){throw new Error('calibration opened the database');}};
 await calibrateBoard(forbidden,{weapon:'torid',ruler,engine});
 const before=await db.all('SELECT * FROM state_compute_work ORDER BY id');
 await Promise.all([calibrateBoard(env,{weapon:'torid',ruler,engine}),calibrateBoard(env,{weapon:'torid',ruler,engine:'old'})]);
 assert.deepEqual(await db.all('SELECT * FROM state_compute_work ORDER BY id'),before);
});
await check('old calibration HTTP calls return disabled without background work',async()=>{
 const fake={...env,LIBRARY:{prepare(){throw new Error('calibration scanned the library');}}},background=[];
 const response=await boardReviewsRoute(new Request('https://wfsim.test/api/board/calibrate',{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify({weapon:'torid',ruler,engine})}),fake,'/api/board/calibrate',{waitUntil:work=>background.push(work)});
 assert.equal(response.status,200);assert.deepEqual(await response.json(),{ok:true,accepted:false,disabled:true});
 assert.equal(background.length,0);
 assert.equal((await call({weapon:'torid',ruler,engine,score:999},'/api/board/calibrate')).status,400);
 assert.equal((await call({weapon:'torid',ruler,engine:'old'},'/api/board/calibrate')).disabled,true);
});
await check('chat appraisal freezing does not spawn board calibration',async()=>{
 const before=await db.all('SELECT * FROM entity_measurement_reviews ORDER BY id');
 const background=[],ctx={waitUntil:work=>background.push(work)},botEnv={...env,BOT_RELAY_TOKEN:'check'};
 const invoke=async(path,body)=>{
  const response=await appraiseRoute(new Request('https://wfsim.test'+path,{method:'POST',headers:{'content-type':'application/json',authorization:'Bearer check'},body:JSON.stringify(body)}),botEnv,path,ctx);
  assert.equal(response.status,200);return response.json();
 };
 const opened=await invoke('/api/appraise/new',{channel:'qq',asker:'calibration',weapon:'torid',ruler,riven:{bonuses:[]}});
 await invoke('/api/appraise/'+opened.code+'/request',{input_schema:1,engine,request:{weapon:'torid',strategy:'quick'},context:{weapon:'torid'}});
 await invoke('/api/appraise/'+opened.code+'/request',{input_schema:1,engine,request:{weapon:'torid',strategy:'quick'},context:{weapon:'torid'}});
 assert.equal(background.length,0);
 assert.deepEqual(await db.all('SELECT * FROM entity_measurement_reviews ORDER BY id'),before);
});
await check('matching local values skip review across engine releases',async()=>{
 await import('./check_board_review_trigger.mjs');
});

const headless=runInNewContext(clientSource('scripts/check_board_reviews.mjs')+`
headlessBoardRowAxes=()=>({slots:[]}); headlessWithDrafts=(_meta,card)=>card;
headlessSeat=()=>({}); headlessScenarioOnto=()=>({}); headlessBuiltinStarts=()=>[];
headlessAppraisalReplay;
`);
await check('grading reads the current board after replay and reranks corrected leaders',async()=>{
 const say={meta:{metrics:[{id:'kpm',field:'score'}],benchmarks:[{id:ruler,scenario:{metric:'kpm',runs:1}}]},t:x=>x};
 const w={id:'torid',modes:['base','cycle']},job={ruler,riven:{bonuses:[]},result:{build:{mods:[]}}};
 const row=(score,riven,mode='base')=>({benchmark:ruler,mode,score,...(riven?{riven:{bonuses:['multishot'],rolls:[1.1]}}:{})});
 let replayed=false;
 const current=[row(120,false),row(200,true),row(240,true,'cycle')];
 const verdict=await headless(say,w,job,[row(100,false),row(300,true)],{
  check:async()=>({ok:true}),simulate:async()=>{replayed=true;return {score:180};},
  board:async(weapon,scene)=>{assert.ok(replayed);assert.equal(weapon,'torid');assert.equal(scene,ruler);return current;},
 });
 assert.equal(verdict.grade,50);assert.equal(verdict.top,'120.0000');assert.equal(verdict.best,'240.0000');
 assert.equal(verdict.reference_rows.length,3);
 current[2]={...current[2],score:999};assert.equal(verdict.grade,50);
 const failed=await headless(say,w,job,[],{check:async()=>({ok:true}),simulate:async()=>({score:180}),board:async()=>null});
 assert.equal(failed.ok,false);
});
Math.random = realRandom;
await check('confirmed incorrect scores retire through a trusted independent review',async()=>{
 const id='f'.repeat(32),ruler='standard_multi_target__sp200',mode='base';
 await db.run('INSERT INTO entity_weapon_builds(id,at,record) VALUES (?,?,?)',id,old,JSON.stringify(record));
 await db.run('INSERT INTO state_board_measurement_selection(identity,ruler,mode,measured_by,score,metric,cost_seconds,started_at,finished_at) VALUES (?,?,?,?,?,?,?,?,?)',id,ruler,mode,'broken',33,'kpm',1,old,old);
 const body={rows:[{identity:id,ruler,mode}],engine,reason:'corrected melee attack timing'};
 assert.equal((await call(body,'/api/board/retire')).status,403,'visitors cannot retire scores');
 env.FACTORY_TOKEN='retirement-check';
 const response=await boardReviewsRoute(new Request('https://wfsim.test/api/board/retire',{method:'POST',headers:{'content-type':'application/json',authorization:'Bearer retirement-check'},body:JSON.stringify(body)}),env,'/api/board/retire');
 assert.equal(response.status,200,await response.clone().text());
 const result=await response.json(); assert.equal(result.reviews.length,1);
 const held=await db.get('SELECT * FROM board_facts WHERE identity=?',id);
 assert.ok(held.retired_at); assert.equal(held.score,33,'retirement preserves the original measurement');
 const review=await db.get('SELECT * FROM entity_measurement_reviews WHERE id=?',held.review_id);
 assert.equal(review.state,'waiting'); assert.equal(review.invalidation_reason,body.reason);
 assert.equal(review.question,await questionId('simulate',{record,ruler,mode}),'retirement retains the computation identity');
 assert.equal((await db.get('SELECT state FROM state_compute_work WHERE id=?',review.question)).state,'open','retirement requires a fresh execution');
 await db.run('UPDATE state_board_measurement_selection SET score=777,review_id=NULL WHERE identity=?',id);
 assert.equal((await db.get('SELECT score FROM state_board_measurement_selection WHERE identity=?',id)).score,33,'database protection also rejects old unpatched writers');
 const again=await boardReviewsRoute(new Request('https://wfsim.test/api/board/retire',{method:'POST',headers:{'content-type':'application/json',authorization:'Bearer retirement-check'},body:JSON.stringify(body)}),env,'/api/board/retire');
 assert.equal((await again.json()).reviews[0].id,review.id,'repeated retirement shares the existing review');
 await db.run("INSERT INTO entity_compute_batches(id,at,why,total) VALUES ('retirement-test',?,'test',1)",old);
 await db.run("INSERT INTO state_board_pending_work(batch,build_id,ruler,mode) VALUES ('retirement-test',?,?,?)",id,ruler,mode);
 const demand={payload:{identity:id,ruler,mode}},ordinary={engine,result:{score:99,metric:'kpm'},at:now};
 await db.batch(BOARD_PRODUCERS.new_build.on_fact_writes(env,demand,ordinary));
 assert.equal((await db.get('SELECT score FROM state_board_measurement_selection WHERE identity=?',id)).score,33,'ordinary cached deliveries cannot revive a retired score');
 assert.equal((await db.get('SELECT count(*) AS n FROM state_board_pending_work WHERE build_id=?',id)).n,1);
 await db.batch(BOARD_REVIEW_PRODUCER.on_fact_writes(env,{ref:review.ref,question:review.question,payload:{review:review.id}},{...ordinary,task_id:review.task_id}));
 const replaced=await db.get('SELECT * FROM board_facts WHERE identity=?',id);
 assert.equal(replaced.retired_at,null); assert.equal(replaced.score,99);
 assert.equal((await db.get('SELECT count(*) AS n FROM state_board_pending_work WHERE build_id=?',id)).n,0);
 const trusted=async input=>{
  const response=await boardReviewsRoute(new Request('https://wfsim.test/api/board/retire',{method:'POST',headers:{'content-type':'application/json',authorization:'Bearer retirement-check'},body:JSON.stringify(input)}),env,'/api/board/retire');
  assert.equal(response.status,200,await response.clone().text());return response.json();
 };
 assert.equal((await trusted(body)).reviews[0].id,review.id,'replaying a completed correction cannot retire its corrected score');
 const changed=await trusted({...body,reason:'a stale selection',rows:[{identity:id,ruler,mode,measured_at:old}]});
 assert.equal(changed.reviews.length,0,'a changed baseline cannot be retired by an old selection');
 await db.run('UPDATE state_board_measurement_selection SET review_id=NULL WHERE identity=?',id);
 assert.equal((await trusted(body)).reviews[0].id,review.id,'a later ordinary receipt does not reopen a completed correction');
 const next=await trusted({...body,reason:'a second confirmed correction'});
 const failed=next.reviews[0].id;
 const interrupted=await db.get('SELECT * FROM entity_measurement_reviews WHERE id=?',failed);
 await db.run("DELETE FROM relation_task_consumers WHERE producer='board_review' AND ref=?",interrupted.ref);
 const resumed=await trusted({repair:true});
 assert.equal(resumed.reviews.find(r=>r.identity===id)?.id,failed,'an interrupted retirement resumes its original fresh question');
 assert.equal((await db.get("SELECT count(*) AS n FROM relation_task_consumers WHERE producer='board_review' AND ref=?",interrupted.ref)).n,1);
 await db.run("UPDATE entity_measurement_reviews SET state='failed' WHERE id=?",failed);
 const repaired=await trusted({repair:true});
 const retry=repaired.reviews.find(r=>r.identity===id);
 assert.ok(retry && retry.id!==failed,'a failed retirement round retries without the public cooldown');
 const before=await db.get('SELECT * FROM entity_measurement_reviews WHERE id=?',retry.id);
 engine='e3';env.ASSETS={fetch:async()=>Response.json({engine})};
 const moved=await trusted({repair:true}),current=moved.reviews.find(r=>r.identity===id);
 assert.equal(current,undefined,'a deployment change does not reopen the pending retirement');
 const currentId=retry.id;
 await db.batch(BOARD_REVIEW_PRODUCER.on_fact_writes(env,{ref:before.ref,question:before.question,payload:{review:before.id}},
  {engine:before.engine,result:{score:1000,metric:'kpm'}}));
 assert.ok((await db.get('SELECT retired_at FROM board_facts WHERE identity=?',id)).retired_at,'superseded review cannot revive a score');
 const fresh=await db.get('SELECT * FROM entity_measurement_reviews WHERE id=?',currentId);
 await db.batch(BOARD_REVIEW_PRODUCER.on_fact_writes(env,{ref:fresh.ref,question:fresh.question,payload:{review:fresh.id}},
  {...proof(),engine,task_id:fresh.task_id,result:{score:25,metric:'kpm'}}));
 const final=await db.get('SELECT * FROM board_facts WHERE identity=?',id);
 assert.equal(final.retired_at,null);assert.equal(final.score,25);
});
await check('a retracted community baseline emits a removal event and opens independent replacement work',async()=>{
 const identity='9'.repeat(32),ruler='standard_single_target',mode='base';
 await db.run('INSERT INTO entity_weapon_builds(id,at,record) VALUES (?,?,?)',identity,old,JSON.stringify(record));
 await db.run('INSERT INTO state_board_measurement_selection(identity,ruler,mode,measured_by,score,metric,cost_seconds,started_at,finished_at) VALUES (?,?,?,?,?,?,?,?,?)',identity,ruler,mode,'verified:old',10,'kpm',1,old,old);
 await BOARD_PRODUCERS.new_build.on_retract(env,{payload:{identity,ruler,mode,batch:'retirement-test'}});
 const row=await db.get('SELECT * FROM board_facts WHERE identity=?',identity);
 assert.ok(row.retired_at);assert.equal(row.score,10);
 const review=await db.get('SELECT * FROM entity_measurement_reviews WHERE id=?',row.review_id);
 assert.equal(review.state,'waiting');
 assert.ok(await db.get('SELECT id FROM state_compute_work WHERE id=?',review.question));
});
console.log('\n'+passed+' board review checks passed');
