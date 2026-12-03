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

const near = (point, x, y) => Math.hypot(point[0]-x, point[1]-y) < .1;
for (const p of r.probes) {
  check("drag returns to its origin (snap=" + p.snapping + ", group=" + p.group + ")",
    near(p.away, p.group ? 1 : 2, 0) && near(p.back, 0, 0), JSON.stringify(p));
  if (p.group) check("a selection moves together and stops together at an outside obstacle",
    near(p.other, 2, 0) && near(p.blocked, 1, 0) && near(p.blockedOther, 2, 0), JSON.stringify(p));
}

await finish("the floor is in metres and snapping lands on it");
