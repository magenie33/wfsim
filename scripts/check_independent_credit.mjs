// SPDX-License-Identifier: AGPL-3.0-or-later
// Exercise actual settlement and account attribution with isolated synthetic devices.
import assert from 'node:assert/strict';
import {testDb} from './pg/test_db.mjs';
import {factory, witnessOf} from '../worker/tasks.js';
import {claimDevice, contributionOf} from '../worker/contribution.js';
import {VERBS} from '../worker/factory.js';
import {iso} from '../worker/instant.js';
const db=await testDb('library'),accounts=await testDb('accounts');
const env={ACCOUNTS:accounts,LIBRARY:db};
const f=factory({verbs:VERBS,producers:{test:{on_fact:async()=>{}}},spot:0,recheck:0,random:()=>1});
const at=Date.now(), x='x'.repeat(24),y='y'.repeat(24),z='z'.repeat(24),a='a'.repeat(24),b='b'.repeat(24);
for(const id of [x,y,z,a,b])await db.run('INSERT INTO entity_compute_devices(id,seen) VALUES (?,?)',id,iso(at));
for(const id of ['one','two'])await accounts.run('INSERT INTO entity_accounts(id,username,created_at) VALUES (?,?,?)',id,id,iso(at));
const claim=async (verifier,account='one')=>assert.equal((await claimDevice(env,account,{verifier})).status,200);
const ask=ref=>f.demand(env,{producer:'test',ref,verb:'simulate',request:{ref},payload:{},due_in_ms:100000},'current',at);
const who=async id=>({device:id,net:id,...await witnessOf(env,id,at)});
const send=async(w,l)=>f.answer(env,w,{lease:l.lease,engine:'current',work:1e9,result:{score:7,metric:'kpm'}},at+100);
const give=async id=>{const w=await who(id),l=await f.next(env,w,'current',at);assert(l);await send(w,l);};
const state=async q=>(await db.get("SELECT state FROM state_compute_work WHERE id=?",q)).state;
try{
 const first=await ask('first');
 await give(x);
 const stale=await who(y),leased=await f.next(env,stale,'current',at);
 await claim(x);await claim(y);
 assert((await who(y)).siblings.includes(x),'new ownership must be visible to the next dispatch');
 await send(stale,leased);
 assert.equal(await state(first),'open','an ownership change during a lease must not create a quorum');
 await give(z);assert.equal(await state(first),'fact');
 assert.equal((await contributionOf(env,'one')).signatures,1);
 await f.repay(env,at+3600000);
 assert.equal((await contributionOf(env,'one')).signatures,1,'recovery cannot pay a related witness twice');
 console.log('PASS fresh ownership at settlement and recovery');
 const second=await ask('second');await give(a);await give(b);
 assert.equal(await state(second),'fact');
 await claim(a,'two');await claim(b,'two');
 const earned=await contributionOf(env,'two');
 assert.equal(earned.points,2);
 const {reviewClaims}=await import('../worker/witness_trust.js');
 // Current score attribution remains auditable even if the raw answer has expired.
 const identity='a'.repeat(32),ruler='standard_single_target',mode='base',stamp=iso(at);
 const record=JSON.stringify({weapon:'torid',mods:['serration']});
 await db.run("INSERT INTO entity_weapon_builds(id,at,record) VALUES(?,?,?)",identity,stamp,record);
 await db.run(`INSERT INTO state_board_measurement_selection(identity,ruler,mode,measured_by,score,metric,cost_seconds,started_at,finished_at)
   VALUES(?,?,?,'verified:current',7,'kpm',0,?,?)`,identity,ruler,mode,stamp,stamp);
 for(const [position,id] of [a,b].entries())await db.run(`INSERT INTO relation_measurement_witnesses
    (identity,ruler,mode,measured_at,engine,owner,device,official,completed_at,credited_at,position)
    VALUES(?,?,?,?,'current',?,?,0,?,?,?)`,identity,ruler,mode,stamp,id,id,stamp,stamp,position);
 const {retireBoardRows}=await import('../worker/board_reviews.js');
 let repairs=0;
 const repair=async row=>{
  const r=await retireBoardRows(env,[row],'current');
  assert(r.ok);repairs++;
 };
 for(let i=0;i<6;i++)await reviewClaims(env,at+600000,repair);
 assert.equal(repairs,1);
 assert.equal((await db.get("SELECT count(*) n FROM entity_measurement_reviews WHERE state='waiting' AND invalidated_at IS NOT NULL")).n,1);
 assert.equal((await db.get("SELECT count(*) n FROM relation_task_consumers WHERE producer='board_review' AND state='live'")).n,1);
 assert.equal((await accounts.get("SELECT count(*) n FROM state_witness_claim_audits")).n,0);
 console.log('PASS collapsed score evidence requests an independent replacement exactly once');

 assert.equal(await state(second),'spot');
 assert.deepEqual(await contributionOf(env,'two'),earned);
 await claim(a,'two');await claim(b,'two');
 assert.deepEqual(await contributionOf(env,'two'),earned);
 console.log('PASS retroactive review preserves settled credit and repeated claims are idempotent');
 await accounts.run("DELETE FROM relation_account_compute_devices WHERE verifier=?",b);
 assert((await witnessOf(env,b,at+1000)).siblings.includes(a));
 assert(!(await witnessOf(env,b,at+31*86400000)).siblings.includes(a));
 console.log('PASS detached devices retain a bounded association');
 const old=await ask('legacy-comparison');
 const devices=['1','2','3','4'].map(k=>k.repeat(24));
 for(const [i,device] of devices.entries()){
  const engine=i<2?'prior':'current';
  const result={score:i<2?8:7,metric:'kpm'};
  await db.run('INSERT INTO entity_compute_devices(id,seen) VALUES (?,?)',device,stamp);
  await db.run(`INSERT INTO record_candidate_answers(question,engine,device,owner,net,canon,result,work,at)
    VALUES(?,?,?,?,?,?,?,?,?)`,old,engine,device,device,device,VERBS.simulate.canon(result,1e9),JSON.stringify(result),1e9,stamp);
 }
 await f.settle(env,old,'current',at+1000);
 const selected=await db.get('SELECT witnesses FROM state_compute_work WHERE id=?',old);
 assert.deepEqual(JSON.parse(selected.witnesses).map(w=>w.device),devices.slice(2));
 assert.equal((await db.get('SELECT count(*) n FROM record_candidate_answers WHERE question=? AND credited=1',old)).n,4);
 console.log('PASS independently confirmed older work earns points without signing the selected score');
 await f.refuse(env,a,at+5000);
 assert.deepEqual(await contributionOf(env,'two'),earned);
 console.log('PASS invalid evidence cannot debit settled work');
}finally{await db.close();await accounts.close();}
