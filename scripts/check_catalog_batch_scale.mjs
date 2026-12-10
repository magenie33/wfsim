// SPDX-License-Identifier: AGPL-3.0-or-later
import assert from 'node:assert/strict';
import {DatabaseSync} from 'node:sqlite';
import {coverage} from './rank_catalog_coverage.mjs';
import {initializeJournal,planBatch,transaction} from './board_catalog_batch_state.mjs';
import {sha256} from './board_catalog_readback.mjs';
import {sampleCapacity,rankWalVolume} from './board_catalog_batch_capacity.mjs';

const size=16384,empty=sha256(''),source='batch-scale',native=sha256('native'),original=sha256('archive'),ruler='standard_single_target';
const [capture,archive,ledger,journal]=Array.from({length:4},()=>new DatabaseSync(':memory:'));
const epoch=JSON.stringify([source,'cluster',native,original,'snapshot','time']);
capture.exec('CREATE TABLE progress(k TEXT PRIMARY KEY,v TEXT);CREATE TABLE facts(weapon TEXT,ruler TEXT);CREATE INDEX by_scope ON facts(weapon,ruler)');
for(const [k,v] of Object.entries({spec:{source,cluster:'cluster',native,archive:original},replay:{snapshot:'snapshot',captured_at:'time'}}))
 capture.prepare('INSERT INTO progress VALUES(?,?)').run(k,JSON.stringify(v));
archive.exec('CREATE TABLE sealed(id INTEGER PRIMARY KEY,archive TEXT);CREATE TABLE scopes(weapon TEXT,ruler TEXT);CREATE TABLE members(id TEXT)');
archive.prepare('INSERT INTO sealed VALUES(1,?)').run(original);
coverage(capture,archive,ledger);
ledger.exec('CREATE TABLE verified_outputs(weapon TEXT,ruler TEXT,rows INTEGER,ordered TEXT,PRIMARY KEY(weapon,ruler)) WITHOUT ROWID');
const put=ledger.prepare('INSERT INTO receipts VALUES(?,?,?)'),prove=ledger.prepare('INSERT INTO evidenced VALUES(?,?)');
const out=ledger.prepare('INSERT INTO verified_outputs VALUES(?,?,0,?)'),scope=archive.prepare('INSERT INTO scopes VALUES(?,?)');
transaction(ledger,()=>{
 for(let i=0;i<size;i++){
  const weapon='w'+String(i).padStart(5,'0');
  scope.run(weapon,ruler);
  put.run(weapon,ruler,JSON.stringify({eligible:true,unresolved:0,source,weapon,ruler,native,archive:original,snapshot:'snapshot',members:0,rows:0,pages_sha256:empty}));
  prove.run(weapon,ruler);out.run(weapon,ruler,empty);
 }
});
const final=coverage(capture,archive,ledger,null,{readOnly:true});assert.equal(final.scopes,size);
const options={journal,capture,archive,ledger,sets:new Map(),final,budget:{preliminary_capacity_pass:true,scope_count:size},
 contract:{source,native,archive:original,snapshot:'snapshot',epoch},reservations:[],selected:[],scenes:new Map([[ruler,'']])};
initializeJournal(journal);
ledger.prepare("UPDATE verified_outputs SET weapon='extra' WHERE weapon='w00001'").run();
assert.throws(()=>planBatch(options),/verified|cover every scope/);
assert.equal(journal.prepare('SELECT count(*) n FROM run').get().n,0);
ledger.prepare("UPDATE verified_outputs SET weapon='w00001' WHERE weapon='extra'").run();
const start=performance.now();planBatch(options);
assert.equal(journal.prepare('SELECT count(*) n FROM scopes').get().n,size);
planBatch(options);assert.equal(journal.prepare('SELECT count(*) n FROM scopes').get().n,size);
console.log('ok — '+size+' qualified scopes, rejected a same-count substitution, resumed the same plan in '+Math.round(performance.now()-start)+' ms');
for(const db of [capture,archive,ledger,journal])db.close();

const capacityJournal=new DatabaseSync(':memory:'),gib=1024**3;
initializeJournal(capacityJournal);
const capacity={work:'/catalog',budget:{preliminary_capacity_pass:true,scope_count:1,
 source_cut:{snapshot:'capacity-cut'},budget_total:24*gib,root_required:4*gib,wal_observed:2*gib},
 contract:{snapshot:'capacity-cut',scopes:1}};
let data=64*gib,root=16*gib,wal=2*gib;
const available=path=>path==='/'?root:data;
const sql={unsafe:async()=>[{bytes:String(wal)}]};
try{
 await sampleCapacity(capacityJournal,sql,capacity,available);
 const originalReserve=process.env.WFSIM_BOARD_DATA_RESERVE_BYTES;
 const configuredJournal=new DatabaseSync(':memory:');initializeJournal(configuredJournal);
 try{
  process.env.WFSIM_BOARD_DATA_RESERVE_BYTES=String(16*gib);data=41*gib;
  await sampleCapacity(configuredJournal,sql,capacity,available);
  data=40*gib-1;
  await assert.rejects(sampleCapacity(configuredJournal,sql,capacity,available),/insufficient remaining/);
 }finally{
  configuredJournal.close();
  if(originalReserve===undefined)delete process.env.WFSIM_BOARD_DATA_RESERVE_BYTES;
  else process.env.WFSIM_BOARD_DATA_RESERVE_BYTES=originalReserve;
 }
 data=50*gib;
 await assert.rejects(sampleCapacity(capacityJournal,sql,capacity,available),/insufficient remaining/,
  'unrelated archives must not spend the catalog reservation');
 await assert.rejects(sampleCapacity(capacityJournal,sql,capacity,available),/insufficient remaining/,
  'a retained journal must not turn unrelated consumption into catalog progress');
 assert.equal(capacityJournal.prepare('SELECT first_data FROM high_water WHERE id=1').get().first_data,64*gib);
 data=56*gib;root=3*gib;
 await sampleCapacity(capacityJournal,sql,capacity,available);
 data--;
 await assert.rejects(sampleCapacity(capacityJournal,sql,capacity,available),/insufficient remaining/);
 data=60*gib;
 await sampleCapacity(capacityJournal,sql,capacity,available);
 root--;
 await assert.rejects(sampleCapacity(capacityJournal,sql,capacity,available),/insufficient remaining/);
 root=16*gib;wal=4*gib+1;
 await assert.rejects(sampleCapacity(capacityJournal,sql,capacity,available),/allocation exceeds/);
 wal=2*gib;
 await assert.rejects(sampleCapacity(capacityJournal,sql,{...capacity,contract:{...capacity.contract,snapshot:'other-cut'}},available),
  /forecast differs/);
 console.log('ok — unattributed storage retains the forecast across samples, with Data, WAL and cut guards');
}finally{capacityJournal.close();}

const sameVolumeJournal=new DatabaseSync(':memory:');
initializeJournal(sameVolumeJournal);
try{
 const byPath={'/':1n,'/catalog':2n,'/postgres/pg_wal':2n};
 const stat=p=>({dev:byPath[p]});
 assert.equal(rankWalVolume('/catalog','/postgres',stat),'data');
 byPath['/postgres/pg_wal']=1n;assert.equal(rankWalVolume('/catalog','/postgres',stat),'root');
 byPath['/postgres/pg_wal']=3n;assert.throws(()=>rankWalVolume('/catalog','/postgres',stat),/outside the qualified/);
 const scope={...capacity,budget:{...capacity.budget,budget_total:2*gib,non_wal_budget_bytes:gib,wal_on_root:false}};
 data=35*gib;root=gib;wal=2*gib;
 const good=await sampleCapacity(sameVolumeJournal,sql,scope,available);
 assert.equal(good.dataRequired,3*gib);assert.equal(good.rootRequired,0);
 data--;await assert.rejects(sampleCapacity(sameVolumeJournal,sql,scope,available),/insufficient remaining/);
 data=34*gib;wal=3*gib;
 assert.equal((await sampleCapacity(sameVolumeJournal,sql,scope,available)).dataRequired,2*gib);
 wal=4*gib+1;await assert.rejects(sampleCapacity(sameVolumeJournal,sql,scope,available),/allocation exceeds/);
 await assert.rejects(sampleCapacity(sameVolumeJournal,sql,{...scope,budget:{...scope.budget,non_wal_budget_bytes:3*gib}},available),/invalid capacity/);
 console.log('ok — actual WAL device selection and same-volume reservation without double counting');
}finally{sameVolumeJournal.close();}

const priorityJournal=new DatabaseSync(':memory:');
initializeJournal(priorityJournal);
try{
 priorityJournal.prepare('INSERT INTO high_water VALUES(1,?,?,?,?,?,100)').run(120*gib,64*gib,50*gib,64*gib,2*gib);
 const priorityBudget={...capacity.budget,budget_total:40*gib,non_wal_budget_bytes:32*gib,root_required:8*gib,wal_observed:2*gib,
  wal_on_root:false,priority_budget_total:16*gib,priority_non_wal_budget_bytes:8*gib};
 const originalReserve=process.env.WFSIM_BOARD_DATA_RESERVE_BYTES;
 try{
  process.env.WFSIM_BOARD_DATA_RESERVE_BYTES=String(16*gib);
  const sessionBaseline={};
  data=48*gib;root=16*gib;wal=2*gib;
  const steady=await sampleCapacity(priorityJournal,sql,{...capacity,budget:priorityBudget,continuous:true,sessionBaseline},available);
  assert.equal(steady.dataRequired,16*gib);
  assert.equal(steady.used,0);
  data=32*gib;
  const atFloor=await sampleCapacity(priorityJournal,sql,{...capacity,budget:priorityBudget,continuous:true,sessionBaseline},available);
  assert.equal(atFloor.used,16*gib);
  data=32*gib-1;
  await assert.rejects(sampleCapacity(priorityJournal,sql,{...capacity,budget:priorityBudget,continuous:true,sessionBaseline},available),
   /allocation exceeds|insufficient remaining/);
  data=31*gib;
  await assert.rejects(sampleCapacity(priorityJournal,sql,{...capacity,budget:priorityBudget,continuous:true,sessionBaseline:{}},available),
   /insufficient remaining/);
  data=90*gib;
  await assert.rejects(sampleCapacity(priorityJournal,sql,{...capacity,budget:{...capacity.budget,budget_total:24*gib,root_required:8*gib,wal_observed:2*gib},continuous:true,sessionBaseline:{}},available),
   /allocation exceeds/);
  console.log('ok — continuous priority publication uses steady-state budget and session baseline without dropping reserve or WAL guards');
 }finally{
  if(originalReserve===undefined)delete process.env.WFSIM_BOARD_DATA_RESERVE_BYTES;
  else process.env.WFSIM_BOARD_DATA_RESERVE_BYTES=originalReserve;
 }
}finally{priorityJournal.close();}
