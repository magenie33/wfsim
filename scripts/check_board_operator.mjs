// SPDX-License-Identifier: AGPL-3.0-or-later
// Real stopped and killed native processes cannot leave a board stage waiting on stdin forever.
import assert from 'node:assert/strict';
import childProcess from 'node:child_process';
import {syncBuiltinESMExports} from 'node:module';
import {createHash} from 'node:crypto';
import {chmodSync,mkdtempSync,readFileSync,rmSync,writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join,resolve} from 'node:path';

const pipeline=readFileSync(new URL('./split_board_pipeline.mjs',import.meta.url),'utf8');
assert.match(pipeline,/import \{openBoardOperator as openInventoryOperator\} from '\.\/board_operator\.mjs'/);
assert(!pipeline.includes("from './inventory_operator.mjs'"),'every production stage opens the bounded operator');
const original=childProcess.spawn,children=new Map(),writes=new Map();
childProcess.spawn=(...args)=>{
 const child=original(...args);
 if(args[1]?.includes('--inventory-operator')) {
  children.set(child.pid,child);const write=child.stdin.write.bind(child.stdin);
  child.stdin.write=(...values)=>{const result=write(...values);writes.set(child.pid,{bytes:Buffer.byteLength(values[0]),returned:result});return result;};
 }
 return child;
};
syncBuiltinESMExports();
const [{openInventoryOperator},{openBoardOperator,openRankInventoryOperator}]=await Promise.all([import('./inventory_operator.mjs'),import('./board_operator.mjs')]);
const open=process.argv[2]==='unguarded'?openInventoryOperator:openBoardOperator;
const binary=resolve(process.env.WFSIM_INVENTORY_BOARD_BIN||'target/debug/wfsim-board');
const record=JSON.parse(readFileSync(new URL('../tests/gas/rows.json',import.meta.url)))[0].record;
const items=Array.from({length:256},(_,id)=>({id:String(id),record:{...record,qualification_padding:'x'.repeat(24000)}}));
let native;
try {
 const plain=await openInventoryOperator(binary);
 let expected;
 try{expected=await plain.call('describe',[{id:'baseline',record}]);}finally{await plain.close();}
 for(const killed of [false,true]) {
  native=await open(binary,{timeoutMs:5000});
  assert.deepEqual(await native.call('describe',[{id:'baseline',record}]),expected,'successful values changed');
  assert.equal((await native.call('describe',[items[0]]))[0].candidate,expected[0].candidate,'padding changes the candidate');
  process.kill(native.pid,'SIGSTOP');
  let timer,killTimer;
  const started=Date.now(),request=native.call('describe',items).then(value=>({value}),error=>({error}));
  assert.equal(writes.get(native.pid).returned,false,'the real pipe did not apply backpressure');
  if(killed)killTimer=setTimeout(()=>{try{process.kill(native.pid,'SIGKILL');}catch{}},50);
  let result;
  try{result=await Promise.race([request,new Promise(resolve=>{timer=setTimeout(()=>resolve({expired:true}),12000);})]);}
  finally{clearTimeout(timer);clearTimeout(killTimer);}
  assert(!result.expired,'the request exceeded its deadline while waiting on the real native pipe');
  assert(result.error,'a stopped or killed native operator answered successfully');
  if(!killed)assert.equal(result.error.code,'INVENTORY_OPERATOR_DEADLINE');
  assert.equal(native.healthy,false,'a failed stage retained a reusable operator');
  const child=children.get(native.pid);
  assert(child.exitCode!==null||child.signalCode!==null,'native process survived failed-call cleanup');
  console.log(JSON.stringify({killed,bytes:writes.get(native.pid).bytes,elapsed_ms:Date.now()-started,closed:true,code:result.error.code||''}));
  await native.close();native=null;
 }
 const scratch=mkdtempSync(join(tmpdir(),'wfsim-rank-op-'));
 try {
  const shim=(name,body)=>{
   const p=join(scratch,name);
   writeFileSync(p,'#!'+process.execPath+'\n'+body+'\n');chmodSync(p,0o755);
   return {path:p,sha:createHash('sha256').update(readFileSync(p)).digest('hex')};
  };
  const oldBin=shim('old.mjs',`
import {createInterface} from 'node:readline';
const rulers=[{id:'standard_single_target',scene:''},{id:'standard_single_target__aimed_half',scene:'aimed_half'}];
console.log(JSON.stringify({v:1,ready:true,max_items:256,operators:['describe','render','floor'],rulers}));
for await (const line of createInterface({input:process.stdin})) {
 const req=JSON.parse(line);
 const items=req.op==='render'
  ?req.items.map(it=>({source:'old',benchmark:it.benchmark}))
  :req.items.map(it=>it.id==='old'?{id:it.id,candidate:'old-id',admit:'00000000000000000000000000000003'}:it.id==='renamed'?{id:it.id,candidate:'renamed-id',modes:['base']}:{id:it.id,candidate:null});
 console.log(JSON.stringify({ok:true,items}));
}`);
  const curBin=shim('cur.mjs',`
import {createInterface} from 'node:readline';
const rulers=[
 {id:'standard_single_target',scene:''},
 {id:'standard_single_target__boss',scene:'boss'},
 {id:'standard_single_target__aimed_half',scene:'aimed_half'},
 {id:'standard_single_target__aimed_half__boss',scene:'aimed_half__boss'},
];
console.log(JSON.stringify({v:1,ready:true,max_items:256,operators:['describe','standard_riven','render','floor'],rulers}));
for await (const line of createInterface({input:process.stdin})) {
 const req=JSON.parse(line);
 const items=req.op==='standard_riven'?req.items.map(()=>({eligible:true}))
  :req.op==='render'?req.items.map(it=>({source:'cur',benchmark:it.benchmark}))
  :req.items.map(it=>it.id==='new'?{id:it.id,candidate:'new-id',admit:'0000000000000000000000000000000f'}:it.id==='renamed'?{id:it.id,candidate:'renamed-id',modes:['zoom_2','zoom_1']}:{id:it.id,candidate:null});
 console.log(JSON.stringify({ok:true,items}));
}`);
  await assert.rejects(()=>openRankInventoryOperator(oldBin.path,{policyBinary:curBin.path,policySha:curBin.sha,describeBinary:curBin.path,describeSha:'bad'}),/pin the ranking describe fallback binary/);
  await assert.rejects(()=>openRankInventoryOperator(oldBin.path,{policyBinary:curBin.path,policySha:curBin.sha,describeBinary:curBin.path,describeSha:'0'.repeat(64)}),/ranking describe fallback native contract changed/);
  const op=await openRankInventoryOperator(oldBin.path,{policyBinary:curBin.path,policySha:curBin.sha,describeBinary:curBin.path,describeSha:curBin.sha});
  try {
   assert.equal(op.adapter,oldBin.sha);
   assert.equal(op.policyAdapter,curBin.sha);
   assert.equal(op.describeAdapter,curBin.sha);
   assert.deepEqual(op.contract.rulers.map(r=>r.id),['standard_single_target','standard_single_target__boss','standard_single_target__aimed_half','standard_single_target__aimed_half__boss'],'operator contract must expose current superset rulers');
   const merged=await op.call('describe',[{id:'old',record:{}},{id:'new',record:{}},{id:'renamed',record:{}},{id:'bad',record:{}}]);
   assert.deepEqual(merged,[
    // Old bit 0 -> cur bit 0 (1), old bit 1 -> cur bit 2 (4) => 0x5
    {id:'old',candidate:'old-id',admit:'00000000000000000000000000000005'},
    {id:'new',candidate:'new-id',admit:'0000000000000000000000000000000f'},
    {id:'renamed',candidate:'renamed-id',modes:['zoom_2','zoom_1']},
    {id:'bad',candidate:null},
   ]);
   assert.deepEqual(await op.call('render',[
    {benchmark:'standard_single_target'},
    {benchmark:'standard_single_target__boss'},
    {benchmark:'standard_single_target__aimed_half'},
    {benchmark:'standard_single_target__aimed_half__boss'},
   ]),[
    {source:'old',benchmark:'standard_single_target'},
    {source:'cur',benchmark:'standard_single_target__boss'},
    {source:'old',benchmark:'standard_single_target__aimed_half'},
    {source:'cur',benchmark:'standard_single_target__aimed_half__boss'},
   ],'render must keep old rulers on baseline native and route new rulers to current native');
   assert.deepEqual(await op.call('standard_riven',[{}]),[{eligible:true}]);
  }finally{await op.close();}
  const {cachedRankInputs,storeRankInputs}=await import('./board_rank_inputs.mjs');
  const seenSql=[];
  const mockSql={unsafe:async(q,params)=>{seenSql.push({q,params});return q.includes('RETURNING identity')?[{identity:'id-1'}]:[];}};
  const part={weapon:'perigale_prime',ruler:'standard_single_target',native:oldBin.sha};
  await cachedRankInputs(mockSql,part,[{identity:'id-1',record:{weapon:'perigale_prime'}}],curBin.sha);
  assert.equal(seenSql[0].params[3],curBin.sha,'cachedRankInputs must key descriptions on describeNative');
  assert.equal(seenSql[0].params[4],oldBin.sha,'cachedRankInputs must guard inline descriptor fallback against stale part.native');
  seenSql.length=0;
  await storeRankInputs(mockSql,part,[{identity:'id-1',record_sha256:'abc',descriptor:{modes:['zoom_2']},input_sha256:'def',dependencies:[]}],true,curBin.sha);
  assert.equal(seenSql[1].params[0],curBin.sha,'storeRankInputs insert must key descriptions on describeNative');
  assert.equal(seenSql[3].params[3],curBin.sha,'storeRankInputs join must key descriptions on describeNative');
 }finally{rmSync(scratch,{recursive:true,force:true});}
 console.log('ok: production stages bound the complete native request; stopped pipe and SIGKILL settle, close and retain successful values');
}finally {
 if(native){try{process.kill(native.pid,'SIGCONT');}catch{}await native.close();}
 childProcess.spawn=original;syncBuiltinESMExports();
}
