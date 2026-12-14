// THE FLOOR CARRIES A UNIT, and what you snap onto is a line you can see.
//
//   · THE GRID IS 5 m OVER 1 m, not an unexplained two-metre step: the faint
//     lines are metres and every fifth is the one a fight is laid out on.
//   · A CORNER SCALE BAR says how long a metre is before anything stands on
//     the floor.
//   · SNAPPING PLACES THE BODY ON THE GRID. Quantising the POINTER moved a body
//     by whole cells from wherever it already stood, so one pinned at
//     (0.1, 0.4) could never reach an intersection — the bug this check pins.
//
//   WFSIM_BASE=http://127.0.0.1:<port> node scripts/check_arena_grid.mjs
import { openApp } from "./cdp.mjs";

const app = await openApp({ boot: 14000 });
const { evaluate, check, finish } = app;

const r = await evaluate(`(async () => {
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const out = {};
  localStorage.clear();
  history.pushState({}, '', '/weapons/Braton/simulator'); route(); await sleep(3500);
  const add = document.querySelector('#preset-bar-simulator-scenarios .pchip.add');
  if (add) { add.click(); await sleep(1500); }
  out.editable = typeof officialScenarioActive === 'function' && !officialScenarioActive();

  const host = () => document.querySelector('#sim-target-arena');
  const cv = () => host().querySelector('.arc-cv');
  const arena = () => host().__arena;
  const atPx = (p) => {
    const [x, y] = arena().px(p);
    const b = cv().getBoundingClientRect();
    return [b.left + x, b.top + y];
  };
  // HOW FAR A PIXEL IS FROM THE FLOOR'S OWN COLOUR — a line is ink, the floor
  // is not, and a STRONGER line is more of it.
  const tone = (p) => {
    const c = cv(), b = c.getBoundingClientRect();
    const [cx, cy] = atPx(p);
    const g = c.getContext('2d');
    const sx = (cx - b.left) * (c.width / b.width);
    const sy = (cy - b.top) * (c.height / b.height);
    const px = g.getImageData(Math.round(sx), Math.round(sy), 1, 1).data;
    const bg = g.getImageData(2, 2, 1, 1).data;
    return Math.abs(px[0] - bg[0]) + Math.abs(px[1] - bg[1]) + Math.abs(px[2] - bg[2]);
  };

  // A FLOOR WITH ROOM: the two bodies far apart, and OFF the lines so a drag
  // has something to snap.
  sim.player_at = [12, 2]; sim.target_at = [0.1, 0.4]; sim.aim_at = null;
  markScenarioDirty(); renderSim(); await sleep(700);
  arena().fit(); await sleep(300);
  out.k = arena().view.k;

  // 1. THE SCALE BAR, read off the renderer's own answer.
  const scale = arena().scale;
  out.scale = scale;
  out.barInk = (() => {
    const c = cv();
    const g = c.getContext('2d');
    const b = c.getBoundingClientRect();
    const d = c.width / b.width;
    // THE BAR'S OWN MIDPOINT, from the renderer rather than a guess at where
    // the corner is: it sits beside the read-out, which changes width.
    const p = g.getImageData(
      Math.round((scale.x + scale.px / 2) * d), Math.round(scale.y * d), 1, 1).data;
    const bg = g.getImageData(2, 2, 1, 1).data;
    return Math.abs(p[0] - bg[0]) + Math.abs(p[1] - bg[1]) + Math.abs(p[2] - bg[2]);
  })();

  // 2. THE GRID PAIRS A FAINT METRE WITH A STRONG FIVE.
  // Sample OFF the shot line and off the bodies: x=3 is a metre line, x=5 a
  // five-metre one, x=3.5 neither.
  out.floorTone = tone([3.5, 3.5]);
  out.fineTone = tone([3, 3.5]);
  out.majorTone = tone([5, 3.5]);

  // 3. SNAPPING PUTS THE BODY ON AN INTERSECTION, from an off-grid start.
  out.before = [...sim.target_at];
  document.querySelector('#sim-target-arena [data-opt="snap"]').click();
  await sleep(200);
  out.snapOn = arena().snap;
  const c = cv(); c.setPointerCapture = () => {};
  const [x, y] = atPx(sim.target_at);
  const fire = (t, cx, cy) => c.dispatchEvent(new PointerEvent(t,
    { clientX: cx, clientY: cy, bubbles: true, cancelable: true, pointerId: 1, button: 0 }));
  // A DRAG IS MANY MOVES, not one: a delta recomputed from the body's LAST
  // position spends the pointer's travel again on every frame, and one move
  // would never show it.
  fire('pointerdown', x, y);
  for (let i = 1; i <= 8; i++) fire('pointermove', x + i * 9, y - i * 4);
  fire('pointerup', x + 72, y - 32);
  await sleep(400);
  out.after = [...sim.target_at];
  out.onGrid = out.after.every((v) => Math.abs(v - Math.round(v)) < 1e-9);
  out.moved = Math.hypot(out.after[0] - out.before[0], out.after[1] - out.before[1]);
  // …AND IT STAYS UNDER THE POINTER: the body's travel is the pointer's, not
  // a multiple of it.
  const [wx, wy] = arena().mt((x - cv().getBoundingClientRect().left) + 72,
    (y - cv().getBoundingClientRect().top) - 32);
  out.pointerGap = Math.hypot(out.after[0] - wx, out.after[1] - wy);

  // 4. A DRAG THAT COMES BACK TO ITS START PUTS THE BODY BACK. Displacement is
  //    measured from where the gesture began, so the frame that returns to the
  //    start is a displacement of zero — and it still has to WRITE the starting
  //    positions, or the body stays where the last frame left it.
  sim.player_at = [-5, 0]; sim.target_at = [0, 0]; sim.aim_at = null; sim.formation = [];
  markScenarioDirty(); renderSim(); await sleep(600);
  {
    const c2 = cv(); c2.setPointerCapture = () => {};
    const b2 = c2.getBoundingClientRect();
    const [sx, sy] = atPx([0, 0]);
    const perM = arena().view.k;   // pixels per metre, from the renderer itself
    const fire2 = (t, cx, cy) => c2.dispatchEvent(new PointerEvent(t,
      { clientX: cx, clientY: cy, bubbles: true, cancelable: true, pointerId: 3, button: 0 }));
    fire2('pointerdown', sx, sy);
    for (let i = 1; i <= 6; i++) fire2('pointermove', sx + i * (2 * perM / 6), sy);
    for (let i = 5; i >= 0; i--) fire2('pointermove', sx + i * (2 * perM / 6), sy);
    fire2('pointerup', sx, sy);
    await sleep(300);
    out.roundTrip = [...sim.target_at];
  }

  // 5. A MULTI-BODY DRAG MOVES AS ONE. The selection keeps its own shape and
  //    only the player and the bodies OUTSIDE it are obstacles; settling each
  //    body against the others let the first one shove its neighbour, which
  //    turned a 1 m drag into a 0.5 m jog.
  sim.player_at = [-5, 0]; sim.target_at = [0, 0]; sim.aim_at = null;
  sim.formation = [{ at: [1, 0], enemy: sim.enemy }];
  markScenarioDirty(); renderSim(); await sleep(600);
  {
    const c3 = cv(); c3.setPointerCapture = () => {};
    const fire3 = (t, cx, cy, shift) => c3.dispatchEvent(new PointerEvent(t,
      { clientX: cx, clientY: cy, bubbles: true, cancelable: true, pointerId: 4, button: 0, shiftKey: !!shift }));
    const [ax, ay] = atPx([0, 0]);
    fire3('pointerdown', ax, ay); fire3('pointerup', ax, ay);
    const [bx, by] = atPx([1, 0]);
    const perM3 = arena().view.k;
    fire3('pointerdown', bx, by, true);
    // ONE MOVE, not five: the bug is that each body is settled against where
    // its neighbours stood at THIS frame, so splitting the drag lets them step
    // out of each other's way one frame at a time and the fault disappears.
    fire3('pointermove', bx + perM3, by, true);
    fire3('pointerup', bx + perM3, by, true);
    await sleep(300);
    out.selected = arena().sel.size;
    out.group = [ [...sim.target_at], [...(sim.formation[0] ? sim.formation[0].at : [0, 0])] ];
  }

  // 6. THE SAME DRAG, SAMPLED LIKE A MOUSE RATHER THAN A SCRIPT. A human drag
  //    arrives as dozens of pointermoves and a script may send one; the answer
  //    must not depend on that sampling, so the selection travels the same 1 m
  //    in twelve steps and has to land in the same place.
  sim.player_at = [-5, 0]; sim.target_at = [0, 0]; sim.aim_at = null;
  sim.formation = [{ at: [1, 0], enemy: sim.enemy }];
  markScenarioDirty(); renderSim(); await sleep(600);
  {
    const c4 = cv(); c4.setPointerCapture = () => {};
    const fire4 = (t, cx, cy, shift) => c4.dispatchEvent(new PointerEvent(t,
      { clientX: cx, clientY: cy, bubbles: true, cancelable: true, pointerId: 5, button: 0, shiftKey: !!shift }));
    const [ax, ay] = atPx([0, 0]);
    fire4('pointerdown', ax, ay); fire4('pointerup', ax, ay);
    const [bx, by] = atPx([1, 0]);
    const perM4 = arena().view.k;
    fire4('pointerdown', bx, by, true);
    for (let i = 1; i <= 12; i++) fire4('pointermove', bx + i * (perM4 / 12), by, true);
    fire4('pointerup', bx + perM4, by, true);
    await sleep(300);
    out.groupSteps = [ [...sim.target_at], [...(sim.formation[0] ? sim.formation[0].at : [0, 0])] ];
  }

  // 7. A BLOCKED DRAG STOPS AT CONTACT, and stops in the SAME place whether it
  //    arrived as one move or twelve. The player stands at (3, 0), so the body
  //    at (1, 0) can travel 1.5 m before the two touch.
  const blockedRun = async (steps) => {
    sim.player_at = [3, 0]; sim.target_at = [0, 0]; sim.aim_at = null;
    sim.formation = [{ at: [1, 0], enemy: sim.enemy }];
    markScenarioDirty(); renderSim(); await sleep(600);
    const c5 = cv(); c5.setPointerCapture = () => {};
    const fire5 = (t, cx, cy, shift) => c5.dispatchEvent(new PointerEvent(t,
      { clientX: cx, clientY: cy, bubbles: true, cancelable: true, pointerId: 6, button: 0, shiftKey: !!shift }));
    const [ax, ay] = atPx([0, 0]);
    fire5('pointerdown', ax, ay); fire5('pointerup', ax, ay);
    const [bx, by] = atPx([1, 0]);
    const perM5 = arena().view.k;
    fire5('pointerdown', bx, by, true);
    for (let i = 1; i <= steps; i++) fire5('pointermove', bx + i * (2 * perM5 / steps), by, true);
    fire5('pointerup', bx + 2 * perM5, by, true);
    await sleep(300);
    return [ [...sim.target_at], [...(sim.formation[0] ? sim.formation[0].at : [0, 0])] ];
  };
  out.blockedOne = await blockedRun(1);
  out.blockedMany = await blockedRun(12);
  const roundTrip = async (group, snapping) => {
    sim.player_at = [12, 2];
    sim.target_at = [0, 0];
    sim.aim_at = null;
    sim.formation = group ? [{id: 'e2', enemy: sim.enemy, level: sim.level, at: [1, 0]}] : [];
    renderSim();
    await sleep(150);
    arena().fit();
    if (arena().snap !== snapping) host().querySelector('[data-opt="snap"]').click();
    const canvas = cv();
    canvas.setPointerCapture = () => {};
    arena().sel.add(0);
    if (group) arena().sel.add(1);
    const drag = (event, point) => {
      const [clientX, clientY] = atPx(point);
      canvas.dispatchEvent(new PointerEvent(event, {clientX, clientY, pointerId: 2, button: 0, bubbles: true}));
    };
    drag('pointerdown', [0, 0]);
    drag('pointermove', [group ? 1 : 2, 0]);
    const away = [...sim.target_at];
    const other = group ? [...sim.formation[0].at] : null;
    if (group) drag('pointermove', [11, 2]);
    const blocked = [...sim.target_at];
    const blockedOther = group ? [...sim.formation[0].at] : null;
    drag('pointermove', [0, 0]);
    drag('pointerup', [0, 0]);
    return {group, snapping, away, other, blocked, blockedOther, back: [...sim.target_at]};
  };
  out.probes = [await roundTrip(false, true), await roundTrip(false, false), await roundTrip(true, true)];
  return out;
})()`);

check("a new scenario is editable", r.editable === true, JSON.stringify(r.editable));
check("the floor is laid out at a readable zoom", r.k >= 9, String(r.k));
check("a scale bar states the metre", r.scale && r.scale.px > 20 && r.scale.metres >= 1, JSON.stringify(r.scale));
check("…and it is drawn beside the read-out", r.barInk > 8, String(r.barInk));
check("a metre line is on the floor", r.fineTone > r.floorTone + 4, JSON.stringify({ fine: r.fineTone, floor: r.floorTone }));
check("the five-metre line is the strong one", r.majorTone > r.fineTone * 1.5, JSON.stringify({ major: r.majorTone, fine: r.fineTone }));
check("snap is a switch, and it was off", r.snapOn === true, String(r.snapOn));
check("a body pinned off-grid starts off-grid", Math.abs(r.before[0] - Math.round(r.before[0])) > 1e-6, JSON.stringify(r.before));
check("…and a drag lands it on an intersection", r.onGrid === true, JSON.stringify(r.after));
check("…having actually moved", r.moved > 1, String(r.moved));
check("…by the pointer's own travel, not a multiple of it", r.pointerGap < 2, JSON.stringify({ gap: r.pointerGap, after: r.after }));
check("a drag that returns to its start restores the body", Math.hypot(r.roundTrip[0], r.roundTrip[1]) < 1e-6, JSON.stringify(r.roundTrip));
check("both bodies are in the selection", r.selected === 2, String(r.selected));
check("a multi-body drag moves the whole selection", Math.abs(r.group[0][0] - 1) < 1e-6 && Math.abs(r.group[0][1]) < 1e-6 && Math.abs(r.group[1][0] - 2) < 1e-6 && Math.abs(r.group[1][1]) < 1e-6, JSON.stringify(r.group));
check("…and keeps its shape", Math.abs((r.group[1][0] - r.group[0][0]) - 1) < 1e-6 && Math.abs(r.group[1][1] - r.group[0][1]) < 1e-6, JSON.stringify(r.group));

const same = (a, b) => Math.abs(a[0] - b[0]) < 1e-9 && Math.abs(a[1] - b[1]) < 1e-9;
check("…and the same drag sampled in many moves lands in the same place", same(r.groupSteps[0], r.group[0]) && same(r.groupSteps[1], r.group[1]), JSON.stringify({ one: r.group, many: r.groupSteps }));
check("a blocked drag stops at contact", Math.abs(r.blockedOne[1][0] - 2.5) < 1e-6 && Math.abs(r.blockedOne[1][1]) < 1e-6, JSON.stringify(r.blockedOne));
check("…and stops in the same place however it is sampled", same(r.blockedMany[0], r.blockedOne[0]) && same(r.blockedMany[1], r.blockedOne[1]), JSON.stringify({ one: r.blockedOne, many: r.blockedMany }));

const near = (point, x, y) => Math.hypot(point[0]-x, point[1]-y) < .1;
for (const p of r.probes) {
  check("drag returns to its origin (snap=" + p.snapping + ", group=" + p.group + ")",
    near(p.away, p.group ? 1 : 2, 0) && near(p.back, 0, 0), JSON.stringify(p));
  if (p.group) check("a selection moves together and stops together at an outside obstacle",
    near(p.other, 2, 0) && near(p.blockedOther, p.blocked[0] + 1, p.blocked[1]) && Math.abs(Math.hypot(p.blockedOther[0] - 12, p.blockedOther[1] - 2) - .5) < .01, JSON.stringify(p));
}

const squad = await evaluate(`(async () => {
  const field = key => document.querySelector('#sim-target [data-k="'+key+'"]');
  const change = async (key,value) => {
    const el = field(key);
    if (!el) return;
    el.value = value;
    el.dispatchEvent(new Event('change',{bubbles:true}));
    await loadTargetStats();
    await new Promise(resolve=>setTimeout(resolve,80));
  };
  writeScenarioFields({enemy:'angst',level:1000,steel_path:false,empowered:'icebind',squad_size:1,
    formation:[],player_at:[0,0],target_at:[0,5]});
  renderSim(); await loadTargetStats();
  const card = () => $('sim-target-pick').textContent;
  const inspect = () => document.querySelector('#sim-target-arena .ai-who')?.textContent;
  const cv = document.querySelector('#sim-target-arena .arc-cv');
  cv.setPointerCapture=()=>{};
  const rect=cv.getBoundingClientRect(),[x,y]=$('sim-target-arena').__arena.px(sim.target_at);
  for(const type of ['pointerdown','pointerup']) cv.dispatchEvent(new PointerEvent(type,{
    clientX:rect.left+x,clientY:rect.top+y,pointerId:1,button:0,bubbles:true,cancelable:true}));
  const before = [card(),inspect(),targetStats.by.angst.health];
  await change('squad_size','6');
  const req=currentSimulationRequest({runs:1,duration:1});
  const fight=await api('/api/simulate',req);
  const meta=enemyMeta(enemyCard('angst'));
  const out={number:sim.squad_size===6 && req.squad_size===6 && snapshotScenario().squad_size===6,
    updated:card()!==before[0] && inspect()!==before[1] && card().includes(meta) && inspect()?.includes(meta),
    matches:fight.target?.empowered?.squad_size===6 && fight.target.health===targetStats.by.angst.health && fight.target.health>before[2]};
  await change('empowered','steel_path');
  out.steel=sim.squad_size===1 && field('squad_size')?.options.length===4 && field('squad_size').value==='1';
  const solo=targetStats.by.angst.health;
  await change('squad_size','4');
  out.scaled=sim.squad_size===4 && targetStats.by.angst.health>solo;
  await change('empowered','icebind');
  out.ice=sim.squad_size===6 && field('squad_size').value==='6';
  await change('empowered','archimedea');
  out.arch=sim.squad_size===4 && field('squad_size').value==='4';
  const full = targetStats.by.angst.shield;
  await change('squad_size','1');
  out.archSolo=targetStats.by.angst.shield<full && card().includes(enemyMeta(enemyCard('angst')));
  await change('empowered','none');
  out.none=sim.squad_size===1 && !field('squad_size');
  writeScenarioFields({enemy:'crewman',steel_path:true,formation:[{at:[1,5],enemy:'angst'}],squad_size:2});
  renderSim();
  out.formation=field('squad_size')?.value==='2';
  applyScenario({...snapshotScenario(),empowered:'icebind',steel_path:false,squad_size:'3'});
  out.legacy=sim.squad_size===3 && theFight().squad_size===3;
  return out;
})()`);
for (const key of ['number','updated','matches','steel','scaled','ice','arch','archSolo','none','formation','legacy'])
  check('squad control: '+key,squad[key]===true,JSON.stringify(squad));

const readouts = await evaluate(`(async () => {
  const savedSim = sim, savedApi = api;
  const calls = [];
  const load = () => loadTargetStats();
  const answer = call => call.resolve({ targets: [{ id: call.body.enemy, level: call.body.level }] });
  try {
    sim = { ...sim, enemy: 'crewman', level: 101, eximus: false, empowered: 'archimedea', squad_size: 4 };
    api = (path, body) => new Promise(resolve => calls.push({ body, resolve }));
    const first = load();
    answer(calls[0]);
    await first;
    sim.enemy = 'corrupted_heavy_gunner';
    const other = load();
    if (calls.length !== 2) return {};
    sim.level = 201;
    const latest = load();
    answer(calls[2]);
    await latest;
    answer(calls[1]);
    await other;
    const ordered = targetStats.by[sim.enemy]?.level === 201;
    sim.squad_size = 2;
    const squad = load();
    if (calls.length !== 4) return {};
    answer(calls[3]);
    await squad;
    sim.empowered = 'icebind';
    const mode = load();
    if (calls.length !== 5) return {};
    answer(calls[4]);
    await mode;
    return { ordered, terms: calls[0].body.squad_size === 4 && calls[0].body.empowered === 'archimedea'
      && calls[3].body.squad_size === 2 && calls[4].body.empowered === 'icebind' };
  } finally { sim = savedSim; api = savedApi; }
})()`);
check("target, empowerment and squad changes request their own rows", readouts.terms === true);
check("late responses keep the most recent target rows", readouts.ordered === true);

await finish("the floor is in metres and snapping lands on it");
