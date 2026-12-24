// SPDX-License-Identifier: AGPL-3.0-or-later
// Equal local measurements do not create reviews merely because provenance differs.
import assert from 'node:assert/strict';
import { runInNewContext } from 'node:vm';
import { clientSource } from './ci_client_inputs.mjs';

const text=clientSource('scripts/check_board_review_trigger.mjs');
let fn=text.slice(text.indexOf('async function requestBoardReview('),text.indexOf('async function acceptBoardReview('));
if(process.argv.includes('--break-version-guard')) fn=fn.replace('if (Math.abs(measured - old)', 'if (task.engine === matched.row.measured_by && Math.abs(measured - old)');
for(const delta of [-1,0,1e-13,1]) {
  const sweeps=[], trackers=new Map(),ruler='standard_single_target';
  const matched={identity:'a'.repeat(32),weapon:'laetum',ruler,mode:'cycle',row:{score:10,measured_by:'old-engine'}};
  const context={structuredClone,scheduleIncumbentBoardSweep:async (...args)=>sweeps.push(args),matchingBoardReview:async()=>matched,metricValue:(_,result)=>result.score,metricOf:x=>({id:x}),
    benchList:()=>[{id:ruler,scenario:{metric:'kpm'}}],boardReviewTrackers:trackers,boardReviewRecord:(weapon,row)=>({weapon,...row}),
    saveBoardReviewTrackers:async()=>{},renderBoardReviewNote(){},scheduleUserTasks(){},scheduleBoardReviews(){}};
  const run=runInNewContext(fn+'requestBoardReview',context);
  await run({engine:'e2',request:{weapon:'laetum'}},{score:10+delta},{id:'local'});
  assert.equal(trackers.size,Math.abs(delta)===1?1:0);
  assert.equal(sweeps.length,delta<0?1:0);
  if (delta<0) assert.equal(sweeps[0][2].trigger,"review");
}

// Completion delivers submit and review from the frozen final replay, off-page.
const reviewDefinition=text.match(/async function requestOptimizationReviews\([^]*?\n\}/)?.[0] || '';
const completion=text.match(/  async completed\(task\) \{[^]*?\n  \},/)[0];
const request={weapon:'laetum',mods:['serration'],mode:'cycle',runs:1000,seed:123,duration:180};
for(const cancelled of [false,true]) {
  const calls=[],types=new Map(),record={id:'artifact',result:{ok:true,cancelled,final_runs:1000,
    results:[{rank:1,replay:request,kill_progress:12,dps:34},{rank:2,simulator_error:'refused',replay:request,kill_progress:99},
      {rank:3,replay:{...request,runs:10},kill_progress:99},{rank:4,replay:request,rough:true,kill_progress:99}]}};
  const complete=runInNewContext(reviewDefinition+"\n({"+completion+"}).completed",{
    USER_TASK_TYPES:types,window:{addEventListener(){}},structuredClone,taskClone:structuredClone,
    userTasks:{store:{value:async()=>record}},offerOptBoardSubmit:async()=>calls.push({kind:'submit'}),
    optimizationTaskBuildSource:async()=>({kind:'public'}),boardReviewEnabled:()=>true,
    requestBoardReview:async(task,result,source)=>calls.push({kind:'review',task,result,source})
  });
  await complete({id:'search',kind:'optimization',engine:'e',result_ref:'artifact',origin:{board:{},fight:{},scenario:'standard_single_target'}});
  assert.equal(calls.filter(c=>c.kind==='submit').length,1);
  const reviews=calls.filter(c=>c.kind==='review');
  assert.equal(reviews.length,cancelled?0:1,'only completed valid finalists reuse review');
  if(!cancelled) {
    assert.deepEqual(reviews[0].task.request,request);
    assert.equal(reviews[0].result.score,12);
    assert.equal(reviews[0].result.duration,180);
    assert.ok(reviews[0].source.id.includes('artifact'),'review delivery retains a stable completion source');
  }
}
const precision=text.match(/function optimizationFinalRuns\(\) \{[^]*?\n\}/)?.[0];
assert.ok(precision,'official optimizer final precision has one resolver');
const selectScene = text.match(/function headlessRulerScenario\([^]*?\n\}/)?.[0];
assert.ok(selectScene,'official optimizer reads the shared scene selector');
for(const builtin of ['standard_single_target',null]) {
  const runs=runInNewContext(selectScene+'\n'+precision+'\noptimizationFinalRuns()',{
    activeScenario:'selected',scenarioNamed:()=>({builtin}),presetWeapon:()=> 'laetum',
    META:{}, headlessWeaponOf:()=>({weapon_type:'secondary'}),
    benchList:()=>[{id:'standard_single_target',scenario:{runs:1000,
      scenes:{ranged:{runs:1200}},scene_selection:{weapon_types:{secondary:'ranged'}}}}],simRuns:()=>7
  });
  assert.equal(runs,builtin?1200:7);
}
const matchDef=text.slice(text.indexOf('async function matchingBoardReview('),text.indexOf('async function requestBoardReview('));
{
  const loadedRulers=[],boardHave=new Set();
  const row={benchmark:'standard_single_target__sp200',mode:'cycle',mods:['a','b','c'],exilus:'ex',score:10};
  const matchFn=runInNewContext(matchDef+'matchingBoardReview',{
    ENGINE_ID:'e2',META:{},BOARD:{furis:[row]},BOARD_HAVE:boardHave,BOARD_RIVEN_SLOT:'riven',
    taskClone:structuredClone,isRivenId:id=>String(id).startsWith('riven:'),
    benchList:()=>[{id:'standard_single_target__sp200',scenario:{runs:1000}}],
    headlessRulerScenario:(_meta,scenario)=>scenario,
    loadBoard:async()=>{throw new Error('should load the target ruler explicitly');},
    loadBoardRulers:async(w,rulers)=>{loadedRulers.push([w,rulers]);boardHave.add(w);},
    api:async()=>({ok:true,request:{mods:['c','ex','a','b']}}),
    matchBoardReviewRow:async(_task,r)=>({row:r,identity:'a'.repeat(32),ruler:r.benchmark,mode:r.mode,weapon:'furis'}),
  });
  const matched=await matchFn({engine:'e2',request:{weapon:'furis',mode:'cycle',runs:1000},origin:{board:{benchmark:'standard_single_target__sp200'}}});
  assert.deepEqual(JSON.parse(JSON.stringify(loadedRulers)),[['furis',['standard_single_target__sp200']]]);
  assert.equal(matched?.ruler,'standard_single_target__sp200','non-canonical mod order and non-base ruler must still match');
}
console.log('review triggers: intermediate submit, final completion review, cancellation and official final precision pass');

for (const weapon of ["felarx", "kuva_nukor"]) {
  const ruler = "standard_multi_target", sims = [], trackers = new Map(), posts = [];
  const rows = Array.from({length: 5}, (_, i) => ({ benchmark: ruler, mode: "cycle",
    mods: ["cycle" + i], score: 60 - i, measured_by: "old" }));
  rows.push({ benchmark: ruler, mode: "base", mods: ["stable"], score: 15 },
    { benchmark: ruler, mods: ["current"], score: 60, measured_by: "verified:e2" },
    { benchmark: ruler, mods: ["secondary_irradiate"], score: 50 });
  const context = {
    structuredClone, ENGINE_ID: "e2", BOARD: { [weapon]: rows }, boardReviewEnabled: () => true,
    benchList: () => [{id:ruler,scenario:{metric:"kpm"}}], loadBoardRulers: async () => {},
    boardReviewTrackers: trackers, boardReviewRecord: (weapon, row) => ({weapon,mods:row.mods}),
    boardReviewCanonical: x => x, rowHasRiven: row => !!row.riven, isRivenId: () => false,
    metricOf: id => ({id}), metricValue: (_, result) => result.score, matchingBoardReview: async () => null,
    saveBoardReviewTrackers: async () => {}, renderBoardReviewNote(){}, scheduleUserTasks(){},
    scheduleBoardReviews(){}, timeoutSignal(){},
    async fetch(path) { posts.push(path); return {ok:true,json:async()=>({ok:true,skipped:true})}; },
    async api(path, body) {
      if (path === "/api/board/order") return {ok:true, identity:rows.findIndex(r=>r.mods===body.record.mods).toString().padStart(32,"0"),request:body.record};
      assert.equal(path, "/api/simulate");
      sims.push(body.mods[0]);
      return {score:body.mods[0] === "stable" ? 15 : 2};
    }
  };
  const run = runInNewContext(reviewDefinition + "\n" + fn + text.slice(text.indexOf("async function acceptBoardReview("),
    text.indexOf("async function saveBoardReviewTrackers(")) + "\nrequestOptimizationReviews", context);
  const optimize = () => run({engine:"e2", request:{weapon}, origin:{scenario:ruler}},
    {final_runs:1000,results:[{replay:{...request,weapon,mode:"base"},kill_progress:20}]},{id:"new"});
  await optimize();
  await new Promise(setImmediate);
  assert.equal(sims[0], "secondary_irradiate", "check a stale leader absent from finalists first");
  assert.equal(sims.length, 7);
  assert.equal(trackers.size, 6);
  assert.equal([...trackers.values()].filter(item => item.mode === "cycle").length, 5);
  await optimize();
  await new Promise(setImmediate);
  assert.equal(sims.length, 7, "skip clean and tracked rows");
  for (const task of trackers.values()) {
    assert.ok(task.incumbent_sweep);
    await context.acceptBoardReview(task);
  }
  assert.deepEqual(posts, Array(6).fill("/api/board/review"));
  rows.splice(0, rows.length, rows[5], rows[6]);
  await optimize();
  await new Promise(setImmediate);
  assert.equal(sims.length, 7);
  assert.equal(trackers.size, 0);
  rows.splice(0, rows.length, ...Array.from({length:30}, (_, i) => ({
    benchmark:ruler, mods:["base" + i], score:100-i
  })), {benchmark:ruler, mods:["riven"], riven:{}, score:5},
    {benchmark:ruler, mode:"cycle", mods:["cycle"], score:3});
  sims.length = 0;
  const start = () => context.scheduleIncumbentBoardSweep(weapon, ruler);
  await Promise.all([start(), start(), start()]);
  assert.equal(sims.length, 24, "concurrent calls share one bounded pass");
  assert.deepEqual(sims.slice(0,4), ["base0","riven","cycle","base1"]);
  context.ENGINE_ID = "changed";
  context.loadBoardRulers = async () => { context.ENGINE_ID = "new"; };
  await start();
  assert.equal(sims.length, 24, "an engine change cancels queued replays");

  // Incumbent verification shards through simulateFleet as idle background work
  // and yields to interactive reader work instead of blocking a reader lane.
  const fleetCalls = [];
  let yields = 0;
  const fleetContext = {
    structuredClone, ENGINE_ID: "e2", BOARD: { [weapon]: [{ benchmark: ruler, mode: "base", mods: ["stale"], score: 50 }] },
    boardReviewEnabled: () => true, benchList: () => [{ id: ruler, scenario: { metric: "kpm" } }],
    loadBoardRulers: async () => {}, boardReviewTrackers: new Map(),
    boardReviewRecord: (w, row) => ({ weapon: w, mods: row.mods }),
    boardReviewCanonical: x => x, rowHasRiven: () => false, isRivenId: () => false,
    metricOf: id => ({ id }), metricValue: (_, result) => result.score, matchingBoardReview: async () => null,
    saveBoardReviewTrackers: async () => {}, renderBoardReviewNote() {}, scheduleUserTasks() {},
    scheduleBoardReviews() {}, timeoutSignal() {},
    async yieldToInteractive() { yields += 1; },
    async simulateFleet(req, onProgress, opts) {
      fleetCalls.push({ req, onProgress, opts });
      return { ok: true, score: 50 };
    },
    async api(path, body) {
      assert.equal(path, "/api/board/order", "incumbent replay must not block a single lane via raw api('/api/simulate')");
      return { ok: true, identity: "0".repeat(32), request: { ...body.record, runs: 1000 } };
    },
  };
  const runSweep = runInNewContext(fn + text.slice(text.indexOf("async function acceptBoardReview("),
    text.indexOf("async function saveBoardReviewTrackers(")) + "\nscheduleIncumbentBoardSweep", fleetContext);
  await runSweep(weapon, ruler);
  assert.equal(fleetCalls.length, 1, "incumbent sweep runs through simulateFleet");
  assert.equal(fleetCalls[0].opts?.background, true);
  assert.equal(fleetCalls[0].opts?.idle, true);
  assert.equal(typeof fleetCalls[0].opts?.live, "function");
  assert.ok(yields >= 2, "incumbent sweep yields to interactive reader work before ordering and replaying");
}
