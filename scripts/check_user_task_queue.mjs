import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";
import { webcrypto } from "node:crypto";

const source = readFileSync(new URL("../web/src/static/app/53-task-store.js", import.meta.url), "utf8");
function classes(code = source) {
  const context = vm.createContext({ crypto: webcrypto, TextEncoder, AbortController, console });
  vm.runInContext(code + "\nglobalThis.classes = { UserTaskQueue, UserTaskMemoryStore };", context);
  return context.classes;
}
const locks = () => {
  const held = new Map();
  return (name, work) => {
    const next = (held.get(name) || Promise.resolve()).catch(() => {}).then(work);
    held.set(name, next);
    return next;
  };
};
function fixture({ run = async () => ({ value: 1 }), implementation = classes(), store, lock = locks(), tabId, visible } = {}) {
  const artifacts = new Map();
  const type = { schema: 1, validate: (request) => { if (!(request.count > 0)) throw new Error("Invalid request"); },
    execute: run, save: async (task, value) => { artifacts.set(task.attempt, value); return task.attempt; },
    recover: async (task) => artifacts.has(task.attempt) ? task.attempt : null };
  store ||= new implementation.UserTaskMemoryStore();
  const queue = new implementation.UserTaskQueue({ store, types: new Map([["new-calculation", type]]), engine: "engine-a", lock, tabId, visible });
  queue.wake = () => {};
  return { queue, store, type, artifacts };
}
const origin = { context: { weapon: "original", preset: "build-a", scenario: "fight-a", key: "original" } };
const create = (queue, count = 5) => queue.create("new-calculation", { count, nested: { value: "original" } }, origin);
const deferred = () => { let resolve; const promise = new Promise((done) => { resolve = done; }); return { promise, resolve }; };
let passed = 0;
async function check(name, run) { await run(); passed++; console.log(`  ok  ${name}`); }

function tabs() {
  const implementation = classes(), store = new implementation.UserTaskMemoryStore(), lock = locks();
  const requests = [], runs = [];
  async function open(id, visible = true, execute = async () => ({})) {
    const closed = deferred();
    const { queue } = fixture({ implementation, store, tabId: id, visible: () => visible, lock: (name, work) => {
      if (name === "runner:local") requests.push(id);
      return lock(name, work);
    }, run: async task => { runs.push([id, task.request.count]); return execute(); } });
    await queue.holdTab(closed.promise);
    queue.close = closed.resolve;
    return queue;
  }
  return { open, requests, runs, store };
}
async function observe(queue) {
  delete queue.wake;
  await queue.refresh();
  queue.wake();
  await new Promise(resolve => setImmediate(resolve));
}
await check("an observer never requests the local runner for a live owner's work", async () => {
  const { open, requests, runs, store } = tabs(), finish = deferred();
  const a = await open("a", true, () => finish.promise), b = await open("b");
  const task = await create(a);
  await observe(b);
  assert.deepEqual(requests, []);
  assert.equal(task.owner_tab, "a");
  await observe(a);
  await observe(b);
  assert.deepEqual(requests, ["a"]);
  b.close();
  assert.equal((await store.read()).tasks[0].state, "running");
  finish.resolve({});
  assert.equal((await a.wait(task.id)).state, "succeeded");
  assert.deepEqual(runs, [["a", 5]]);
});
await check("a delayed runner skips another tab's work even after finishing its own", async () => {
  const { open, runs } = tabs();
  const a = await open("a"), b = await open("b", false);
  await create(b, 6);
  await create(a);
  await observe(b);
  assert.deepEqual(runs, [["b", 6]]);
  assert.equal(await b.runNext("local"), false);
  await observe(a);
  assert.deepEqual(runs, [["b", 6], ["a", 5]]);
});
await check("only visible observers adopt queued work when the owner disappears", async () => {
  const { open, requests, runs, store } = tabs();
  const a = await open("a"), b = await open("b", false), c = await open("c");
  await create(a);
  await observe(b); await observe(c);
  a.close();
  await new Promise(resolve => setImmediate(resolve));
  assert.deepEqual(requests, ["c"]);
  assert.deepEqual(runs, [["c", 5]]);
  assert.equal((await store.read()).tasks[0].owner_tab, "c");
});
await check("legacy work waits for visibility and a retry belongs to the retrying tab", async () => {
  const { open, requests, store } = tabs();
  const a = await open("a"), b = await open("b", false);
  const task = await create(a);
  await store.change(state => { delete state.tasks[0].owner_tab; });
  await observe(b);
  assert.deepEqual(requests, []);
  await a.cancel(task.id);
  await b.retry(task.id);
  assert.equal((await store.read()).tasks[0].owner_tab, "b");
});

await check("a lost local runner is recovered when its tab lock releases", async () => {
  const { open, store, requests } = tabs();
  const a = await open("a"), b = await open("b");
  await create(a);
  await store.change(state => Object.assign(state.tasks[0], { state: "running", attempt: "lost" }));
  await observe(b);
  assert.deepEqual(requests, []);
  a.close();
  await new Promise(resolve => setImmediate(resolve));
  assert.deepEqual(requests, ["b"]);
  assert.equal(b.list()[0].state, "interrupted");
});
await check("local handoff recovery keeps the requesting tab as owner", async () => {
  const { open, store } = tabs();
  const a = await open("a"), b = await open("b");
  for (const queue of [a, b]) {
    queue.executors = new Map(queue.executors);
    queue.executors.set("remote", { supports: () => true });
    queue.executors.set("local", { ...queue.executors.get("local"), accept: async () => ({ id: null }) });
  }
  const task = await a.create("new-calculation", { count: 5 }, origin, "remote");
  b.executors.get("local").accept = async () => { throw new Error("lost response"); };
  await assert.rejects(b.transfer(task.id, "local"), /lost response/);
  await a.refresh();
  await a.recover("remote");
  assert.equal((await store.read()).tasks[0].owner_tab, "b");
  assert.equal(await a.runNext("local"), false);
  assert.equal(await b.runNext("local"), true);
});

await check("an unrelated calculation type executes through the same lifecycle", async () => {
  const { queue, artifacts } = fixture({ run: async (task, { report }) => { report({ phase: "a new stage", done: 2, total: task.request.count }); return { value: 17 }; } });
  const task = await create(queue);
  await queue.runNext();
  const done = queue.list()[0];
  assert.equal(done.id, task.id);
  assert.equal(done.state, "succeeded");
  assert.equal(artifacts.get(done.result_ref).value, 17);
});
await check("queued requests and origin context are immutable snapshots", async () => {
  const { queue } = fixture();
  const request = { count: 5, nested: { value: "original" } }, context = structuredClone(origin);
  const task = await queue.create("new-calculation", request, context);
  request.nested.value = "edited"; context.context.weapon = "other";
  task.request.count = 99;
  const held = queue.list()[0];
  assert.equal(held.request.nested.value, "original");
  assert.equal(held.request.count, 5);
  assert.equal(held.origin.context.weapon, "original");
});
await check("editing origin context during an acceptance transaction cannot change the task", async () => {
  const { queue, store } = fixture(), gate = deferred(), entered = deferred();
  const change = store.change.bind(store);
  store.change = async (transform) => { entered.resolve(); await gate.promise; return change(transform); };
  const context = structuredClone(origin);
  const accepted = queue.create("new-calculation", { count: 5 }, context);
  await entered.promise;
  context.context.weapon = "edited while saving";
  gate.resolve(); await accepted;
  assert.equal(queue.list()[0].origin.context.weapon, "original");
});
await check("invalid and unknown requests never enter the queue", async () => {
  const { queue } = fixture();
  await assert.rejects(create(queue, 0));
  await assert.rejects(queue.create("absent", {}, origin));
  await assert.rejects(queue.create("new-calculation", { count: 1 }, origin, "absent"));
  assert.equal(queue.list().length, 0);
});
await check("a new executor can run a type without changing the queue", async () => {
  const { queue, type, artifacts } = fixture();
  type.execute = null;
  queue.executors = new Map([["another-destination", { supports: () => true,
    run: async () => ({ value: "another executor" }) }]]);
  const task = await queue.create("new-calculation", { count: 5 }, origin, "another-destination");
  await queue.runNext();
  assert.equal(queue.list()[0].destination, "another-destination");
  assert.equal(queue.list()[0].state, "succeeded");
  assert.equal(artifacts.get(queue.list()[0].result_ref).value, "another executor");
  assert.equal(queue.list()[0].id, task.id);
});
await check("waiting order determines the next executed task", async () => {
  const { queue } = fixture();
  const first = await create(queue), second = await create(queue, 6);
  await queue.move(second.id, -1);
  await queue.runNext();
  assert.equal(queue.list().find((task) => task.id === second.id).state, "succeeded");
  assert.equal(queue.list().find((task) => task.id === first.id).state, "queued");
});
await check("an arrival as the runner becomes idle is not stranded", async () => {
  const { queue } = fixture();
  await create(queue);
  const runNext = queue.runNext.bind(queue);
  let arrived = false;
  queue.runNext = async () => {
    const ran = await runNext();
    if (!ran && !arrived) { arrived = true; await create(queue); }
    return ran;
  };
  delete queue.wake;
  queue.wake();
  for (let index = 0; index < 200 && queue.list().filter((task) => task.state === "succeeded").length < 2; index++) {
    await new Promise((resolve) => setTimeout(resolve, 5));
  }
  assert.equal(queue.list().filter((task) => task.state === "succeeded").length, 2);
});
async function cancellationInvariant(implementation = classes()) {
  const ready = deferred(), finish = deferred();
  let report;
  const { queue, artifacts } = fixture({ implementation, run: async (task, executor) => { report = executor.report; ready.resolve(); await finish.promise; return { value: "late" }; } });
  const task = await create(queue), running = queue.runNext();
  await ready.promise;
  await queue.cancel(task.id);
  report({ phase: "late", done: 99, total: 100 });
  finish.resolve(); await running;
  assert.equal(queue.list()[0].state, "cancelled");
  assert.equal(artifacts.size, 0);
}
await check("cancelled attempts cannot save late progress or results", () => cancellationInvariant());
await check("a retry retains identity and inputs while replacing its attempt", async () => {
  const { queue, type } = fixture({ run: async () => { throw new Error("Temporary failure"); } });
  const task = await create(queue);
  await queue.runNext();
  const oldAttempt = queue.list()[0].attempt;
  type.execute = async () => ({ value: "retried" });
  await queue.retry(task.id); await queue.runNext();
  assert.equal(queue.list()[0].id, task.id);
  assert.notEqual(queue.list()[0].attempt, oldAttempt);
  assert.equal(queue.list()[0].request.count, 5);
  assert.equal(queue.list()[0].state, "succeeded");
});
await check("removing cancelled work cannot strand the next task", async () => {
  const ready = deferred(), finish = deferred();
  const { queue, type } = fixture({ run: async () => { ready.resolve(); await finish.promise; throw new Error("Aborted"); } });
  const task = await create(queue), running = queue.runNext();
  await ready.promise; await queue.cancel(task.id); await queue.remove(task.id);
  finish.resolve(); await running;
  type.execute = async () => ({ value: 1 });
  await create(queue); await queue.runNext();
  assert.equal(queue.list()[0].state, "succeeded");
});
await check("recovery interrupts abandoned work and adopts a committed result", async () => {
  const { queue, store, artifacts } = fixture();
  const first = await create(queue), second = await create(queue, 6);
  await store.change((state) => {
    Object.assign(state.tasks[0], { state: "running", attempt: "abandoned" });
    Object.assign(state.tasks[1], { state: "running", attempt: "committed" });
  });
  artifacts.set("committed", { value: 7 });
  await queue.refresh(); await queue.recover();
  assert.equal(queue.list().find((task) => task.id === first.id).state, "interrupted");
  assert.equal(queue.list().find((task) => task.id === second.id).result_ref, "committed");
});
await check("a queued calculation uses the current engine while incompatible schemas stay interrupted", async () => {
  const { queue, type } = fixture();
  const task = await create(queue);
  queue.engine = "engine-b";
  await queue.runNext();
  assert.equal(queue.list()[0].state, "succeeded");
  assert.equal(queue.list()[0].engine, "engine-b");
  assert.equal(queue.list()[0].submitted_engine, "engine-a");
  const next = await create(queue); type.schema = 2;
  await queue.runNext(); assert.equal(queue.list().find(row => row.id === next.id).state, "interrupted");
  await assert.rejects(queue.retry(next.id));
});
await check("a storage failure cannot acknowledge task acceptance", async () => {
  const { queue, store } = fixture();
  store.change = async () => { throw new Error("Storage full"); };
  await assert.rejects(create(queue), /Storage full/);
  assert.equal(queue.list().length, 0);
});
await check("clearing a task keeps its authoritative result artifact", async () => {
  const { queue, artifacts } = fixture();
  const task = await create(queue); await queue.runNext();
  await queue.remove(task.id);
  assert.equal(queue.list().length, 0);
  assert.equal(artifacts.size, 1);
});
await check("artifact histories read isolated records by prefix", async () => {
  const { store } = fixture();
  await store.value("artifact:one", { id: "one", result: { grade: 75 } });
  await store.value("checkpoint:one", { id: "checkpoint" });
  const records = await store.entries("artifact:");
  assert.equal(records.length, 1);
  records[0].result.grade = 0;
  assert.equal((await store.entries("artifact:"))[0].result.grade, 75);
});
await check("captured result records do not read the current editor", async () => {
  const resultSource = readFileSync(new URL("../web/src/static/app/35-results.js", import.meta.url), "utf8");
  const from = resultSource.indexOf("function resultRecord(");
  const until = resultSource.indexOf("/// Every record of one build", from);
  const context = vm.createContext({ RESULT_SCHEMA: 1, ENGINE_ID: "a", RELEASE_ID: "b" });
  vm.runInContext(resultSource.slice(from, until) + "\nglobalThis.capture = resultRecord;", context);
  const recorded = context.capture({ runs: 3 }, { weapon: "original" }, origin.context, "stable-result");
  assert.equal(recorded.weapon, "original");
  assert.equal(recorded.preset, "build-a");
  assert.equal(recorded.scenario, "fight-a");
  assert.equal(recorded.id, "stable-result");
  assert.equal(recorded.r.replay, null);
});
await check("a background board upload uses its captured build without repainting another editor", async () => {
  const boardSource = readFileSync(new URL("../web/src/static/app/68-board-submit.js", import.meta.url), "utf8");
  const from = boardSource.indexOf("async function submitBoardPayload(");
  const until = boardSource.indexOf("/// THE LINE THE BOARD DRAWS", from);
  let sent, renders = 0;
  const context = vm.createContext({
    presetWeapon: () => "another-weapon", activePreset: "another-build", simKey: () => "another-key",
    boardConsent: () => "yes", boardState: "unchanged", boardOnBoard: null, boardBoards: null, boardDoor: null, boardRefusal: "",
    boardVerdict: async () => ({ ok: true, accepted: true, boards: 1, of: 1, target: "standard_single_target" }),
    timeoutSignal: AbortSignal.timeout,
    boardRowMatching: () => { throw new Error("The other weapon's rows must not be read"); },
    boardPayload: () => { throw new Error("The current build must not be read"); },
    fetch: async (url, options) => {
      sent = JSON.parse(options.body);
      return Response.json({ ok: true, request: "00000000-0000-4000-8000-000000000044" });
    }, track: () => {},
    renderBoardConsent: () => { renders++; }, renderBoardOutcome: () => { renders++; },
  });
  vm.runInContext(boardSource.slice(from, until) + "\nglobalThis.offer = offerBoardSubmit;", context);
  await context.offer({ body: { weapon: "original", mods: ["original-mod"] }, context: origin.context });
  assert.equal(sent.weapon, "original");
  assert.equal(sent.requested, true);
  assert.equal(sent.mods[0], "original-mod");
  assert.equal(sent.exploration, undefined);
  const captured = {body:{weapon:"original",mods:["original-mod"]},context:origin.context,exploration:{profile:"alice",prefer:true}};
  context.explorationChoice = () => ({profile:"bob",prefer:true});
  await context.offer(captured); assert.equal(sent.exploration,undefined);
  context.explorationChoice = () => ({profile:"alice",prefer:false});
  await context.offer(captured); assert.deepEqual(sent.exploration,{profile:"alice",prefer:false});
  context.explorationChoice = () => null;
  await context.offer(captured); assert.equal(sent.exploration,undefined);
  assert.equal(context.boardState, "unchanged");
  assert.equal(renders, 0);
});
await check("the cancellation assertion fails with its attempt guard removed", async () => {
  const guard = 'held && held.state === "running" && held.attempt === task.attempt && held.generation === task.generation';
  assert(source.includes(guard));
  const broken = classes(source.replace(guard, "held"));
  await assert.rejects(() => cancellationInvariant(broken), /AssertionError/);
});
await check("a batch is admitted atomically and never partly queued", async () => {
  const { queue } = fixture();
  await assert.rejects(queue.createMany([{ kind: "new-calculation", request: { count: 1 }, origin }, { kind: "new-calculation", request: { count: 0 }, origin }]));
  assert.equal(queue.list().length, 0);
});
await check("a task's checkpoint is isolated from every other task", async () => {
  const { queue, store, type } = fixture();
  type.execute = async (task, { checkpoint }) => { await checkpoint({ marker: task.id }); return {}; };
  const first = await create(queue), second = await create(queue, 6);
  await queue.runNext(); await queue.runNext();
  assert.equal(await store.value('checkpoint:' + first.id), null);
  assert.equal(await store.value('checkpoint:' + second.id), null);
});
await check("handoff retains local execution until durable remote acceptance", async () => {
  const { queue } = fixture(), accepted = deferred();
  queue.executors = new Map(queue.executors);
  queue.executors.set('remote', { supports: () => true, accept: () => accepted.promise, run: async () => ({}) });
  const task = await create(queue), transfer = queue.transfer(task.id, 'remote');
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(queue.list()[0].destination, 'local');
  accepted.resolve({ id: 'remote-command' }); await transfer;
  const held = queue.list()[0];
  assert.equal(held.id, task.id); assert.equal(held.destination, 'remote'); assert.equal(held.remote_command, 'remote-command');
  assert.deepEqual(held.request, task.request);
});
await check("a lost handoff response retries the same command", async () => {
  const { queue } = fixture(), commands = [];
  queue.executors = new Map(queue.executors);
  queue.executors.set('remote', { supports: () => true, accept: async (task, id) => { commands.push(id); if (commands.length === 1) throw new Error('network'); return { id }; }, run: async () => ({}) });
  const task = await create(queue);
  await assert.rejects(queue.transfer(task.id, 'remote'));
  await queue.transfer(task.id, 'remote');
  assert.equal(commands[0], commands[1]); assert.equal(queue.list()[0].destination, 'remote');
});
await check("local completion during handoff cancels the remote duplicate", async () => {
  const { queue, artifacts } = fixture(), accept = deferred(), cancelled = [];
  queue.executors = new Map(queue.executors);
  queue.executors.set('remote', { supports: () => true, accept: () => accept.promise, cancel: async id => cancelled.push(id), run: async () => ({}) });
  const task = await create(queue), transfer = queue.transfer(task.id, 'remote');
  await new Promise(resolve => setImmediate(resolve));
  await queue.runNext(); accept.resolve({ id: 'remote-duplicate' }); await transfer; await queue.deliverCommands();
  assert.equal(queue.list()[0].state, 'succeeded'); assert.equal(artifacts.size, 1); assert.deepEqual(cancelled, ['remote-duplicate']);
});
await check("completion delivery is recovered and idempotent", async () => {
  const { queue, type, store } = fixture(), delivered = [];
  type.completed = async task => delivered.push(task.attempt);
  await create(queue); await queue.runNext(); await queue.deliverEvents(); await queue.deliverEvents();
  assert.equal(delivered.length, 1);
  assert.ok((await store.read()).events[0].delivered_at);
});
await check("transient replacement rejects a superseded scan", async () => {
  const context = vm.createContext({ crypto: webcrypto, AbortController });
  vm.runInContext(source + '\nglobalThis.Transient = UserTransientTask;', context);
  const slot = new context.Transient('automatic');
  const old = slot.replace({ weapon: 'a' }, {}), current = slot.replace({ weapon: 'b' }, {});
  assert.equal(slot.report(old, 'succeeded', { done: 2 }), false);
  assert.equal(slot.report(current, 'running', { done: 1 }), true);
  assert.equal(slot.current.request.weapon, 'b'); slot.cancel();
  assert.equal(slot.report(current, 'succeeded', {}), false);
});
await check("remote recovery retains a lost acceptance command", async () => {
  const { queue, store } = fixture();
  const task = await create(queue);
  await store.change(state => Object.assign(state.tasks[0], { state: 'running', destination: 'remote', attempt: 'accepted-command' }));
  await queue.refresh(); await queue.recover('remote');
  assert.equal(queue.list()[0].id, task.id);
  assert.equal(queue.list()[0].state, 'queued'); assert.equal(queue.list()[0].remote_command, 'accepted-command');
});
await check("removing history preserves a pending completion delivery", async () => {
  const { queue, type, store } = fixture(); let available = false, delivered = 0;
  type.completed = async () => { if (!available) throw Object.assign(new Error('offline'), { retryable: false }); delivered++; };
  const task = await create(queue); await queue.runNext(); await queue.deliverEvents(); await queue.remove(task.id);
  assert.equal(queue.list().length, 0); assert.equal((await store.read()).tasks.length, 1);
  available = true; await queue.deliverEvents();
  assert.equal(delivered, 1); assert.equal((await store.read()).tasks.length, 0);
});
await check("concurrent equal submissions keep every source on one pending execution", async () => {
  const { queue, type } = fixture();
  const delivered = []; type.completed = async task => delivered.push(task.origin.context.preset);
  const tasks = await Promise.all(Array.from({length: 8}, (_, i) => queue.create("new-calculation",{count:5},
    {context:{...origin.context,preset:"source-"+i}})));
  assert.equal(new Set(tasks.map(task => task.id)).size,1); assert.equal(queue.list().length,1);
  assert.equal(queue.list()[0].sources.length,8);
  await queue.runNext(); await queue.deliverEvents(); await queue.deliverEvents();
  assert.equal(delivered.length,8); assert.equal(new Set(delivered).size,8);
  await queue.create("new-calculation",{count:5},origin);
  assert.equal(queue.list().filter(task => task.state === "queued").length,1);
});
await check("a running computation keeps its attempt when another source arrives", async () => {
  const ready = deferred(), finish = deferred();
  const {queue,type} = fixture({run:async()=>{ready.resolve();await finish.promise;return {};}});
  const delivered=[];type.completed=async task=>delivered.push(task.origin.context.preset);
  const original=await create(queue),running=queue.runNext();await ready.promise;
  const attempt=queue.list()[0].attempt;
  const duplicate=await queue.create("new-calculation",original.request,{context:{...origin.context,preset:"second"}});
  assert.equal(duplicate.id,original.id);assert.equal(queue.list()[0].attempt,attempt);
  finish.resolve();await running;await queue.deliverEvents();assert.equal(delivered.length,2);
});
await check("existing legacy queue entries remain untouched",async()=>{
  const {queue,store}=fixture();await create(queue);
  await store.change(state=>{delete state.tasks[0].computation;delete state.tasks[0].sources;
    state.tasks.push({...structuredClone(state.tasks[0]),id:"legacy-duplicate"});
    state.tasks.push({...structuredClone(state.tasks[0]),id:"untraced",request:{count:19},origin:null});});
  const before=await store.read();await queue.prepare();assert.deepEqual(await store.read(),before);
});
await check("a completed calculation retains its ID until every source delivery finishes",async()=>{
  const {queue,type}=fixture();let available=false;const delivered=[];
  type.completed=async task=>{if(!available)throw Object.assign(new Error('offline'),{retryable:false});delivered.push(task.source_id);};
  const original=await create(queue);await queue.runNext();await queue.deliverEvents();
  assert.equal((await create(queue)).id,original.id);assert.equal(queue.list().length,1);
  available=true;await queue.deliverEvents();assert.equal(delivered.length,2);
  assert.notEqual((await create(queue)).id,original.id);
});
await check("the duplicate assertion fails when active lookup is removed",async()=>{
  const needle='const held = state.tasks.find(row => row.computation === task.computation && (["queued", "running"].includes(row.state) || state.events?.some(event => event.task === row.id && !event.delivered_at)));';
  assert.ok(source.includes(needle));
  const {queue}=fixture({implementation:classes(source.replace(needle,'const held = null;'))});
  await create(queue);await create(queue);
  assert.throws(()=>assert.equal(queue.list().filter(row=>row.state==="queued").length,1));
});
await check("remote command retries keep their captured authorization after a source joins",async()=>{
  const {queue,store}=fixture(),sent=[];
  const code=readFileSync(new URL("../web/src/static/app/61-community-tasks.js",import.meta.url),"utf8");
  const body=code.slice(code.indexOf('async function communityTaskAccept('),code.indexOf('async function observeCommunityTasks('));
  const context=vm.createContext({COMPUTATION_INPUT_SCHEMA:1,taskSources:task=>task.sources?.length?task.sources:[{origin:task.origin}],
    USER_TASK_TYPES:new Map([['optimization',{community:{kind:'optimization'}}]]),initUserTasks:async()=>queue,userTaskLock:locks(),
    communityTaskCall:async(_action,body)=>{sent.push(structuredClone(body));return {};}});
  vm.runInContext(body+'\nglobalThis.accept=communityTaskAccept;',context);
  const task={id:'task',kind:'optimization',engine:'one',request:{weapon:'braton',runs:1},origin:{board_upload:false}};
  await context.accept(task,'command');
  task.sources=[{origin:task.origin},{origin:{board_upload:true}}];task.engine='two';
  await context.accept(task,'command');
  assert.deepEqual(sent[0],sent[1]);assert.equal(sent[1].request.__board_upload,false);
  await context.accept(task,'second-command');assert.equal(sent[2].request.__board_upload,true);
  assert.ok(await store.value('community-acceptance:command'));
});
await check("hasRunningLocal detects active local runs without scanning full view",async()=>{
  const ready = deferred(), finish = deferred();
  const {queue} = fixture({run:async()=>{ready.resolve();await finish.promise;return {};}});
  assert.equal(queue.hasRunningLocal(),false);
  await create(queue);
  assert.equal(queue.hasRunningLocal(),false);
  let views = 0;
  const origView = queue.view.bind(queue);
  queue.view = () => { views++; return origView(); };
  const running = queue.runNext();
  await ready.promise;
  assert.equal(queue.hasRunningLocal(),true);
  assert.equal(views,0);
  finish.resolve();
  await running;
  assert.equal(queue.hasRunningLocal(),false);
  assert.equal(views,0);
});
await check("hidden-tab optimization state and progress flush without waiting for rAF", async () => {
  const centerSource = readFileSync(new URL("../web/src/static/app/55-task-center.js", import.meta.url), "utf8");
  const optTaskSource = readFileSync(new URL("../web/src/static/app/57-optimization-tasks.js", import.meta.url), "utf8");
  const optPresetSource = readFileSync(new URL("../web/src/static/app/80-optimizer-preset.js", import.meta.url), "utf8");
  const setBtnStart = optPresetSource.indexOf("const pendingOptimizerRuns = new Map();");
  const setBtnEnd = optPresetSource.indexOf("/// The search this page's controls state.", setBtnStart);
  const renderOptStart = optTaskSource.indexOf("function editorOptimizationRequest()");
  const renderOptEnd = optTaskSource.indexOf("async function openOptimizationReport(", renderOptStart);
  assert.ok(setBtnStart >= 0 && setBtnEnd > setBtnStart);
  assert.ok(renderOptStart >= 0 && renderOptEnd > renderOptStart);

  const listeners = new Map();
  let visibility = "visible";
  const makeEl = (extra = {}) => ({
    textContent: "", innerHTML: "", disabled: false, hidden: false, value: "",
    dataset: {}, attrs: new Map(), classes: new Set(),
    classList: { toggle(name, on) { if (on) this._set.add(name); else this._set.delete(name); }, _set: new Set() },
    setAttribute(k, v) { this.attrs.set(k, String(v)); },
    querySelectorAll() { return []; }, querySelector() { return null; },
    ...extra,
  });
  const elements = {
    "weapon": makeEl({ value: "torid" }),
    "run-opt": makeEl({ textContent: "Run Optimizer" }),
    "opt-results": makeEl(),
    "user-tasks-toggle": makeEl(),
    "user-tasks-panel": makeEl({ hidden: true }),
    "user-tasks-count": makeEl(),
  };
  const frames = new Map();
  let nextFrameId = 1, rAFCalls = 0, rAFExecuted = 0, progressRenders = [];
  const doc = {
    get visibilityState() { return visibility; },
    get hidden() { return visibility === "hidden"; },
    addEventListener(name, fn) { (listeners.get(name) || listeners.set(name, []).get(name)).push(fn); },
    body: { classList: { contains: () => false } },
  };
  const dispatchVisibility = (next) => {
    visibility = next;
    for (const fn of listeners.get("visibilitychange") || []) fn();
  };
  const flushFrames = () => {
    const pending = [...frames.entries()];
    frames.clear();
    for (const [, cb] of pending) { rAFExecuted++; cb(); }
  };
  const ready = deferred(), finish = deferred();
  let reportProgress = null;
  const req = { weapon: "torid", starts: [{ fixed: [] }], finalists: 5 };
  const context = vm.createContext({
    crypto: webcrypto, TextEncoder, AbortController, console, setTimeout, clearTimeout,
    document: doc,
    window: { addEventListener() {} },
    navigator: {},
    requestAnimationFrame: (cb) => { rAFCalls++; const id = nextFrameId++; frames.set(id, cb); return id; },
    cancelAnimationFrame: (id) => { frames.delete(id); },
    $: (id) => elements[id] || null,
    META: { weapons: [] },
    ENGINE_ID: "engine-a",
    tr: (s) => s,
    escHtml: (s) => String(s),
    resultsDb: async () => null,
    initOptimizationBuildUploads: () => {},
    presetWeapon: () => "torid",
    optimizeBody: () => req,
    nameableOptimizeBody: (b) => b,
    optimizationKey: (r) => JSON.stringify(r),
    optimizationReport: null,
    optJobId: null,
    optLastStatus: null,
    renderOptProgress: (st) => { progressRenders.push(st); elements["opt-results"].innerHTML = `progress:${st.enumerated}:${st.sims_done}`; },
    updateOptEstimate: () => {},
    watchOptimizationClocks: () => {},
    communityTaskCapabilities: null,
    communityTaskCapable: () => false,
    api: async (_p, body) => ({ ok: true, request: body.request, aliases: {} }),
  });
  vm.runInContext(
    source + "\n" + centerSource + "\n"
    + optPresetSource.slice(setBtnStart, setBtnEnd) + "\n"
    + optTaskSource.slice(renderOptStart, renderOptEnd)
    + "\nglobalThis.exports = { initUserTasks, USER_TASK_TYPES, scheduleUserTasks };",
    context,
  );
  context.exports.USER_TASK_TYPES.set("optimization", {
    schema: 1,
    validate: () => {},
    execute: async (_task, { report }) => {
      reportProgress = report;
      ready.resolve();
      await finish.promise;
      return { results: [] };
    },
    save: async (task) => task.attempt,
  });
  const queue = await context.exports.initUserTasks();
  // Hold runner initially so task stays queued.
  const origWake = queue.wake.bind(queue);
  queue.wake = () => {};
  await queue.create("optimization", req, { weapon: "torid", preset_name: "Test" });

  // While visible, updates coalesce into rAF and do not flush synchronously before rAF fires.
  assert.ok(frames.size > 0, "visible update schedules rAF");
  assert.equal(elements["run-opt"].textContent, "Run Optimizer");
  flushFrames();
  assert.equal(elements["run-opt"].textContent, "Waiting");
  assert.equal(elements["user-tasks-count"].textContent, "01");

  // Hide the tab; rAF is now paused and will never execute while hidden.
  visibility = "hidden";
  const rAFBeforeHidden = rAFCalls;
  const running = queue.runNext("local");
  await ready.promise;

  // Without running any rAF callbacks, the hidden fallback updates #run-opt from Waiting to Optimizing….
  await new Promise((resolve) => setTimeout(resolve, 10));
  assert.equal(rAFCalls, rAFBeforeHidden, "no rAF scheduled while hidden");
  assert.equal(elements["run-opt"].textContent, "Optimizing…");

  // Progress reported while hidden also updates without waiting for rAF.
  reportProgress({ phase: "Optimization", done: 0.25, total: 1, status: { phase: "running", enumerated: 12, sims_done: 48 } });
  await new Promise((resolve) => setTimeout(resolve, 10));
  assert.equal(rAFCalls, rAFBeforeHidden, "progress while hidden does not rely on rAF");
  assert.equal(elements["opt-results"].innerHTML, "progress:12:48");
  assert.equal(progressRenders.at(-1).enumerated, 12);

  // Returning visible flushes the latest known state synchronously before timers/rAF or async refresh.
  reportProgress({ phase: "Optimization", done: 0.75, total: 1, status: { phase: "running", enumerated: 99, sims_done: 400 } });
  assert.equal(progressRenders.at(-1).enumerated, 12, "not yet flushed before visibilitychange");
  dispatchVisibility("visible");
  assert.equal(progressRenders.at(-1).enumerated, 99, "visibilitychange flushed synchronously");
  assert.equal(elements["opt-results"].innerHTML, "progress:99:400");
  assert.equal(frames.size, 0, "no stale rAF left queued after synchronous flush");

  finish.resolve();
  await running;
  flushFrames();
  assert.equal(elements["user-tasks-count"].textContent, "00");
});

function instrumentedIdb() {
  const backing = new Map();
  const indexes = new Map();
  const storeNames = [
    "entity_calculation_tasks", "record_task_completions", "state_task_commands",
    "state_task_queue", "entity_calculation_reports", "entity_report_meta",
    "state_task_client_data", "state_build_uploads", "record_build_deliveries",
    "state_build_streams", "state_build_authorizations",
  ];
  for (const name of storeNames) backing.set(name, new Map());
  indexes.set("entity_report_meta", new Map([["weapon", "weapon"]]));
  const ops = { txCount: 0, clear: {}, getAll: {}, put: {}, delete: {}, get: {}, indexGetAll: {}, indexRowsRead: 0 };
  const bump = (bucket, key) => { bucket[key] = (bucket[key] || 0) + 1; };
  const reset = () => {
    ops.txCount = 0; ops.indexRowsRead = 0;
    for (const bucket of [ops.clear, ops.getAll, ops.put, ops.delete, ops.get, ops.indexGetAll]) {
      for (const key of Object.keys(bucket)) delete bucket[key];
    }
  };
  const IDBKeyRange = {
    only: (value) => ({ kind: "only", value }),
    bound: (lower, upper) => ({ kind: "bound", lower, upper }),
  };
  const matchRange = (key, range) => {
    if (!range) return true;
    if (range.kind === "only") return key === range.value;
    if (range.kind === "bound") return key >= range.lower && key <= range.upper;
    return true;
  };
  const db = {
    transaction(names) {
      ops.txCount += 1;
      const list = Array.isArray(names) ? names : [names];
      const tx = { aborted: false, error: null, oncomplete: null, onerror: null, onabort: null };
      let pending = 0, settled = false;
      const finish = () => {
        if (settled || pending > 0) return;
        settled = true;
        if (tx.aborted) tx.onabort?.();
        else tx.oncomplete?.();
      };
      const schedule = (work) => {
        pending += 1;
        const req = { result: undefined, onsuccess: null };
        queueMicrotask(() => {
          if (tx.aborted) { pending -= 1; finish(); return; }
          try {
            req.result = work();
            req.onsuccess?.();
          } catch (error) {
            tx.error = error;
            tx.aborted = true;
          } finally {
            pending -= 1;
            queueMicrotask(finish);
          }
        });
        return req;
      };
      tx.abort = () => { tx.aborted = true; };
      tx.objectStore = (name) => {
        if (!list.includes(name)) throw new Error(`Store ${name} not in transaction`);
        const map = backing.get(name);
        return {
          get: (key) => { bump(ops.get, name); return schedule(() => map.has(key) ? structuredClone(map.get(key)) : undefined); },
          getAll: (range) => {
            bump(ops.getAll, name);
            return schedule(() => [...map.entries()].filter(([k]) => matchRange(k, range)).map(([, v]) => structuredClone(v)));
          },
          put: (value, key) => { bump(ops.put, name); return schedule(() => { map.set(key, structuredClone(value)); return key; }); },
          add: (value, key) => {
            bump(ops.put, name);
            return schedule(() => {
              if (map.has(key)) throw new Error("ConstraintError");
              map.set(key, structuredClone(value));
              return key;
            });
          },
          delete: (key) => { bump(ops.delete, name); return schedule(() => { map.delete(key); }); },
          clear: () => { bump(ops.clear, name); return schedule(() => { map.clear(); }); },
          index: (indexName) => {
            const keyPath = indexes.get(name)?.get(indexName);
            if (!keyPath) throw new Error(`Missing index ${indexName} on ${name}`);
            return {
              getAll: (range) => {
                bump(ops.indexGetAll, `${name}:${indexName}`);
                return schedule(() => {
                  const rows = [...map.values()].filter(v => matchRange(v?.[keyPath], range)).map(v => structuredClone(v));
                  ops.indexRowsRead += rows.length;
                  return rows;
                });
              },
            };
          },
        };
      };
      queueMicrotask(finish);
      return tx;
    },
  };
  return { db, backing, ops, reset, IDBKeyRange };
}

await check("incremental task persistence avoids clear(), full rewrites, and redundant reads on large history", async () => {
  const idb = instrumentedIdb();
  const context = vm.createContext({ crypto: webcrypto, TextEncoder, AbortController, console, IDBKeyRange: idb.IDBKeyRange });
  vm.runInContext(source + "\nglobalThis.exports = { UserTaskBrowserStore, UserTaskQueue };", context);
  const { UserTaskBrowserStore, UserTaskQueue } = context.exports;

  // Seed N=520 tasks and N=520 delivered events into backing IndexedDB.
  const N = 520;
  const order = [], eventOrder = [];
  for (let i = 0; i < N; i++) {
    const id = `task-${String(i).padStart(4, "0")}`;
    const state = i < 2 ? "queued" : "succeeded";
    idb.backing.get("entity_calculation_tasks").set(id, {
      id, kind: "optimization", destination: "local", state, generation: 1, attempt: `att-${i}`,
      request_schema: 1, request: { weapon: "torid", starts: [] }, origin: { weapon: "torid" },
      result_ref: state === "succeeded" ? `att-${i}` : null,
      created_at: "2026-01-01T00:00:00.000Z", updated_at: "2026-01-01T00:00:00.000Z",
    });
    order.push(id);
    const eid = `evt-${String(i).padStart(4, "0")}`;
    idb.backing.get("record_task_completions").set(eid, { id: eid, task: id, delivered_at: "2026-01-01T00:00:01.000Z" });
    eventOrder.push(eid);
  }
  idb.backing.get("state_task_queue").set("state", { revision: 1, order, event_order: eventOrder, command_order: [] });

  const published = [];
  const storeA = new UserTaskBrowserStore(idb.db);
  const storeB = new UserTaskBrowserStore(idb.db);
  const types = new Map([["optimization", { schema: 1, validate: () => {}, execute: async () => ({}), save: async (t) => t.attempt }]]);
  const queueA = new UserTaskQueue({ store: storeA, types, engine: "e1", lock: locks(), tabId: "tab-a", publish: (msg) => published.push(msg) });
  const queueB = new UserTaskQueue({ store: storeB, types, engine: "e1", lock: locks(), tabId: "tab-b" });
  queueA.wake = () => {}; queueB.wake = () => {};
  await queueA.refresh();
  await queueB.refresh();
  assert.equal(queueA.rows.length, N);
  assert.equal(queueB.rows.length, N);

  // Single-task transition on warm cache: 0 clear, 0 getAll, 1 task put, 1 order put, 1 tx total (no redundant read).
  idb.reset();
  published.length = 0;
  await queueA.change((state) => {
    const task = state.tasks.find((row) => row.id === "task-0000");
    task.state = "running";
    task.attempt = "att-live";
  });
  assert.equal(idb.ops.clear.entity_calculation_tasks || 0, 0, "no clear() on tasks");
  assert.equal(idb.ops.clear.record_task_completions || 0, 0, "no clear() on events");
  assert.equal(idb.ops.clear.state_task_commands || 0, 0, "no clear() on commands");
  assert.equal(idb.ops.getAll.entity_calculation_tasks || 0, 0, "no getAll() on warm cache");
  assert.equal(idb.ops.getAll.record_task_completions || 0, 0, "no event getAll() on warm cache");
  assert.equal(idb.ops.put.entity_calculation_tasks || 0, 1, "only 1 changed task written");
  assert.equal(idb.ops.put.record_task_completions || 0, 0, "no untouched events written");
  assert.equal(idb.ops.put.state_task_queue || 0, 1, "state_task_queue revision updated");
  assert.equal(idb.ops.txCount, 1, "queue.change() does not trigger redundant read transaction");
  assert.equal(queueA.rows.find((row) => row.id === "task-0000").state, "running");
  assert.equal(published.length, 1);
  assert.equal(published[0].delta.prevRevision, 1);
  assert.equal(published[0].delta.revision, 2);
  assert.equal(published[0].delta.tasks.put.length, 1);

  // Cross-tab BroadcastChannel delta applies in O(delta) with ZERO IDB transactions.
  idb.reset();
  await queueB.hearChange(published[0]);
  assert.equal(idb.ops.txCount, 0, "cross-tab delta needs zero IDB transactions");
  assert.equal(idb.ops.getAll.entity_calculation_tasks || 0, 0);
  assert.equal(queueB.rows.find((row) => row.id === "task-0000").state, "running");

  // Refresh when IDB revision is unchanged checks only state_task_queue and skips getAll().
  idb.reset();
  await queueB.refresh();
  assert.equal(idb.ops.get.state_task_queue || 0, 1);
  assert.equal(idb.ops.getAll.entity_calculation_tasks || 0, 0, "unchanged revision skips getAll()");

  // Reordering queued tasks writes 0 task rows and only updates state_task_queue.
  await queueA.change((state) => { state.tasks[0].state = "queued"; });
  await queueB.hearChange(published.at(-1));
  idb.reset();
  await queueA.move("task-0001", -1);
  assert.equal(idb.ops.clear.entity_calculation_tasks || 0, 0);
  assert.equal(idb.ops.put.entity_calculation_tasks || 0, 0, "reorder writes 0 task records");
  assert.equal(idb.ops.put.state_task_queue || 0, 1);
  assert.equal(queueA.rows[0].id, "task-0001");

  // Removing 1 completed task issues 1 delete, 0 clear, 0 task puts.
  idb.reset();
  await queueA.remove("task-0010");
  assert.equal(idb.ops.clear.entity_calculation_tasks || 0, 0);
  assert.equal(idb.ops.delete.entity_calculation_tasks || 0, 1, "only 1 task deleted");
  assert.equal(idb.ops.put.entity_calculation_tasks || 0, 0, "no untouched tasks rewritten");
  assert.equal(idb.backing.get("entity_calculation_tasks").size, N - 1);

  // Stale-cache change on tab B (missed move + remove) still diffs and writes ONLY the 1 modified row.
  idb.reset();
  await queueB.change((state) => {
    state.tasks.find((row) => row.id === "task-0002").read_at = "2026-01-02T00:00:00.000Z";
  });
  assert.equal(idb.ops.clear.entity_calculation_tasks || 0, 0, "stale-cache change never calls clear()");
  assert.equal(idb.ops.put.entity_calculation_tasks || 0, 1, "stale-cache change rewrites only affected task");
  assert.equal(idb.ops.put.record_task_completions || 0, 0, "stale-cache change never rewrites untouched events");
  assert.equal(queueB.rows.length, N - 1);

  // Diverged delta on tab A falls back cleanly to refresh() and converges.
  idb.reset();
  await queueA.hearChange({ kind: "changed", delta: { prevRevision: 99, revision: 100, tasks: { put: [], del: [] }, events: { put: [], del: [] }, commands: { put: [], del: [] } } });
  assert.equal(queueA.rows.find((row) => row.id === "task-0002").read_at, "2026-01-02T00:00:00.000Z");
});

await check("optimizer and analysis history read weapon-indexed metadata without scanning full artifacts", async () => {
  const idb = instrumentedIdb();
  const rivenTasksSource = readFileSync(new URL("../web/src/static/app/63-riven-tasks.js", import.meta.url), "utf8");
  const rivenAnalystSource = readFileSync(new URL("../web/src/static/app/21-riven-analyst.js", import.meta.url), "utf8");
  const optHistStart = rivenTasksSource.indexOf("let optimizerHistorySignature =");
  const analystStart = rivenAnalystSource.indexOf("const analysisOptimizerLink =");
  const analystEnd = rivenAnalystSource.indexOf("async function refreshRivenAnalysis(", analystStart);
  assert.ok(optHistStart >= 0 && analystStart >= 0 && analystEnd > analystStart);

  const historyBox = { innerHTML: "" };
  let currentWeapon = "torid";
  const context = vm.createContext({
    crypto: webcrypto, TextEncoder, AbortController, console, IDBKeyRange: idb.IDBKeyRange,
    document: { body: { classList: { contains: (cls) => cls === "on-optimizer" } } },
    $: (id) => id === "optimizer-history-rows" ? historyBox : null,
    META: { weapons: [] },
    LANG: "en",
    presetWeapon: () => currentWeapon,
    weaponPath: (w) => `/weapons/${w}`,
    rivenAnalysisPath: (w, id) => `/weapons/${w}/riven-analyst?analysis-result=${id}`,
    benchmarkName: (id) => id || "",
    tr: (s) => s,
    escHtml: (s) => String(s),
    userTasks: null,
    initUserTasks: null,
  });
  vm.runInContext(
    source + "\n"
    + rivenAnalystSource.slice(analystStart, analystEnd) + "\n"
    + rivenTasksSource.slice(optHistStart)
    + "\nglobalThis.exports = { UserTaskBrowserStore, UserTaskQueue, refreshOptimizerHistory, analysisArtifacts };",
    context,
  );
  const { UserTaskBrowserStore, UserTaskQueue, refreshOptimizerHistory, analysisArtifacts } = context.exports;
  const store = new UserTaskBrowserStore(idb.db);
  const types = new Map([["optimization", { schema: 1, validate: () => {}, execute: async () => ({}), save: async (t) => t.attempt }]]);
  const queue = new UserTaskQueue({ store, types, engine: "e1", lock: locks(), tabId: "tab-a" });
  queue.wake = () => {};
  context.userTasks = queue;
  context.initUserTasks = async () => queue;

  // Store 3 artifacts for weapon A ("torid") and 200 bulky artifacts for weapon B ("phenmor").
  for (let i = 0; i < 200; i++) {
    await store.value(`artifact:phenmor-${i}`, {
      id: `phenmor-${i}`, kind: "optimization", at: `2026-01-01T00:${String(i % 60).padStart(2, "0")}:00.000Z`,
      request: { weapon: "phenmor", starts: [] }, origin: { weapon: "phenmor", preset_name: `Phenmor ${i}` },
      result: { results: Array.from({ length: 20 }, (_, k) => ({ score: k, blob: "x".repeat(200) })) },
    });
  }
  await store.value("artifact:torid-1", {
    id: "torid-1", kind: "optimization", at: "2026-01-02T01:00:00.000Z",
    request: { weapon: "torid", starts: [] }, origin: { weapon: "torid", preset_name: "Torid Opt 1", scenario: "s1" },
    result: { results: [{ score: 100 }] },
  });
  await store.value("artifact:torid-2", {
    id: "torid-2", kind: "appraisal", at: "2026-01-02T02:00:00.000Z",
    request: { weapon: "torid", starts: [] }, origin: { weapon: "torid", riven_name: "Torid Riven", ruler: "s1" },
    result: { verdict: { grade: 88, gain: 0.25 }, search: { results: [] } },
  });
  await store.value("artifact:torid-3", {
    id: "torid-3", kind: "optimization", at: "2026-01-02T03:00:00.000Z",
    request: { weapon: "torid", starts: [] }, origin: { weapon: "torid", preset_name: "Torid Opt 3", scenario: "s1" },
    result: { results: [{ score: 120 }] },
  });

  // Removing a completed task retains both its full artifact and its metadata index row.
  const task = await queue.create("optimization", { weapon: "torid", starts: [] }, { weapon: "torid" });
  await queue.change((state) => {
    const row = state.tasks.find((r) => r.id === task.id);
    row.state = "succeeded"; row.result_ref = "torid-3";
  });
  await queue.remove(task.id);
  assert.equal((await store.value("artifact:torid-3")).id, "torid-3");

  // Guard against full artifact scans and full queue.view() scans.
  let viewCalls = 0;
  const origView = queue.view.bind(queue);
  queue.view = () => { viewCalls++; return origView(); };
  store.entries = async () => { throw new Error("Full entries('artifact:') scan must not be called"); };

  idb.reset();
  await refreshOptimizerHistory(true);
  assert.equal(viewCalls, 0, "refreshOptimizerHistory uses O(1) revision instead of queue.view()");
  assert.equal(idb.ops.getAll.entity_calculation_reports || 0, 0, "full artifact payloads are never scanned");
  assert.equal(idb.ops.indexGetAll["entity_report_meta:weapon"] || 0, 1, "queries entity_report_meta by weapon index");
  assert.equal(idb.ops.indexRowsRead, 3, "reads only torid's 3 metadata rows, independent of phenmor's 200 artifacts");
  assert.ok(historyBox.innerHTML.includes("Torid Opt 3"));
  assert.ok(historyBox.innerHTML.includes("Torid Riven") && historyBox.innerHTML.includes("88/100"));
  assert.ok(!historyBox.innerHTML.includes("Phenmor"));

  // Repeated refresh with unchanged signature does ZERO IDB transactions and ZERO queue.view() calls.
  idb.reset();
  await refreshOptimizerHistory();
  assert.equal(viewCalls, 0);
  assert.equal(idb.ops.txCount, 0, "unchanged history signature skips IDB completely");

  // Analysis history also reads only weapon-indexed lightweight metadata.
  idb.reset();
  const appraisals = await analysisArtifacts("torid");
  assert.equal(appraisals.length, 1);
  assert.equal(appraisals[0].id, "torid-2");
  assert.equal(appraisals[0].grade, 88);
  assert.equal(idb.ops.getAll.entity_calculation_reports || 0, 0);
  assert.equal(idb.ops.indexGetAll["entity_report_meta:weapon"] || 0, 1);
  assert.equal(idb.ops.indexRowsRead, 3);
});
console.log(`\n${passed} user task queue checks passed`);
