// SPDX-License-Identifier: AGPL-3.0-or-later
// THE NUMBERS A FIGHT POPS, over the bodies they landed on.
//
// Everything else the replay draws is a CURVE — a pool falling, a stack count,
// a damage total. This is the one thing that is an EVENT: a discrete number at
// a place at a time, which is how the game reports damage and the only view
// where "one big hit" and "twenty small ones" look different.
//
// THEY ARE THE COMBAT RECORD, REPLAYED, not a second account of it. Two lists
// filled from one `log_damage` call hold DIFFERENT SETS, so a number floats
// over a body with no row to explain it — and for a panel whose claim is "this
// is what happened", one-to-one IS the claim.
//
// So `/api/log` is the ledger, the table lists it, this draws it, and every
// number carries the id of its row. The CAP is a DISPLAY decision made here —
// twelve a frame, biggest kept, the rest counted, which is how the game caps
// its own and unavoidable besides at ~320,000 instances over 600 frames.
//
// A DOM OVERLAY RATHER THAN THE CANVAS: the arena repaints on every resize and
// heat change, and a number wants a CSS animation. `pointer-events: none`, so
// the scene underneath still picks.
const POP_KIND_CLASS = {
  direct: "p-direct", crit: "p-crit", head: "p-head", head_crit: "p-headcrit",
  status: "p-status", blast: "p-blast", blast_area: "p-area",
  field: "p-field", extra: "p-extra", arcane: "p-arcane",
};

// WHERE A BODY STANDS, in the scene's own metres. Index 0 is the aimed body and
// `i + 1` is `formation[i]` — the same numbering `damage_by_body`, the roll
// call and the heat map use, so a number lands on the body the rest of the
// panel is talking about.
const popBodyAt = (i) => (i === 0
  ? (resultFight().target_at || [0, 0.5])
  : (((resultFight().formation || [])[i - 1] || {}).at || null));

/// HOW MANY NUMBERS ONE FRAME MAY SHOW. Twelve, and the BIGGEST win: keeping
/// the first twelve would be arbitrary — which twelve depends on the order the
/// engine happened to settle them in — while a reader's eye goes to the big
/// one. What did not fit is counted, never swallowed.
const POPS_PER_FRAME = 12;

/// THE RECORD, BUCKETED INTO THE REPLAY'S OWN FRAMES.
///
/// The engine quantises a replay by pushing a frame every `frame_seconds`, so
/// frame `i` covers `(i x fs, (i+1) x fs]` — the same slice of the clock the
/// curves beside it are drawn from. Computed once per record and cached on it,
/// because a scrub redraws a frame on every pointer move.
///
/// It returns null when there is no record for the result on screen, which is
/// the honest answer rather than an empty overlay: the numbers ARE the record,
/// so before it is read there is nothing to draw. `wireReplay` asks for it.
function popFrames(rp) {
  const st = recordState && shownResult
    && recordState.key === recordKey(shownResult.r) ? recordState : null;
  if (!st || st.loading || !st.events) return null;
  const n = rp.t.length;
  if (st.popFrames && st.popFrames.length === n) return st.popFrames;
  const frames = Array.from({ length: n }, () => []);
  for (const e of st.events) {
    if (e.kind !== "damage" || e.body == null || !(e.effective > 0)) continue;
    const i = Math.min(n - 1, Math.max(0, Math.ceil(e.t / rp.frame_seconds) - 1));
    frames[i].push(e);
  }
  st.popFrames = frames.map((list) => {
    if (list.length <= POPS_PER_FRAME) return { v: list, n: 0 };
    const by = [...list].sort((a, b) => b.effective - a.effective);
    return { v: by.slice(0, POPS_PER_FRAME), n: list.length - POPS_PER_FRAME };
  });
  return st.popFrames;
}

/// Spawn one frame's numbers over the scene.
///
/// `live` distinguishes PLAYING from SCRUBBING: playing spawns each frame once
/// as the clock passes it, scrubbing replaces what is on screen with the frame
/// you landed on. Without that distinction a scrub would either stack hundreds
/// of numbers or show none.
function popsDraw(rp, i, live) {
  const scene = $("rp-scene");
  const host = scene && scene.querySelector(".rp-pops");
  if (!host || !rp) return;
  // VIEWBOX TO PIXELS. The result's scene is the SVG mount, which draws in a
  // fixed coordinate space and lets the browser fit it to the box — so a
  // number's place is that map's answer put through the same fit. Doing the
  // arithmetic here rather than reading a DOM box keeps ONE geometry: whatever
  // `__arena` says is where the body was drawn.
  const ar = scene.__arena;
  const svg = scene.querySelector(".ar-svg");
  if (!ar || !ar.vb || !svg) return;
  const sb = svg.getBoundingClientRect();
  if (!sb.width || !sb.height) return;
  // `xMidYMid meet`, which is the default and what `arenaSvg` relies on.
  const k = Math.min(sb.width / ar.vw, sb.height / ar.vh);
  const ox = (sb.width - ar.vw * k) / 2;
  const oy = (sb.height - ar.vh * k) / 2;
  const map = (m) => {
    const [vx, vy] = ar.vb(m);
    return [ox + vx * k, oy + vy * k];
  };
  // THE MODE IS ON THE LAYER, because it decides the ANIMATION and a CSS class
  // is the only thing that can. Parked numbers rise and hold; playing ones
  // float away.
  host.classList.toggle("live", !!live);
  if (!live) host.textContent = "";
  const all = popFrames(rp);
  if (!all) return;
  const frame = all[i];
  if (!frame) return;
  const box = scene.getBoundingClientRect();
  const dx = sb.left - box.left;
  const dy = sb.top - box.top;
  // FANNED, NOT JITTERED. Several numbers land on ONE body in the same instant —
  // a hit, its crit, three status ticks — and scattering them by a hash of their
  // own value still piles them up as often as not. Counting per BODY and
  // stepping each one out along a fixed fan is readable at any count and
  // identical every time the same frame is drawn, which is what a scrub needs.
  //
  // BIGGEST NEAREST THE BODY, because that is the one the reader came for; the
  // rest step outward and up from it.
  const perBody = new Map();
  // HOW MANY DID NOT FIT ON SCREEN, as opposed to how many the frame's own cap
  // dropped. They are the same fact to a reader — "there were more than this" —
  // so they are counted together and stated in one chip.
  let skipped = 0;
  const ordered = [...(frame.v || [])].sort((a, b) => b.effective - a.effective);
  for (const e of ordered) {
    const body = e.body;
    const amount = e.effective;
    const dtype = e.type;
    const kind = e.pop_kind || "direct";
    const at = body === 0 && ar.primaryAt ? ar.primaryAt : popBodyAt(body);
    if (!at) continue;
    const [x, y] = map(at);
    const seen = perBody.get(body) || 0;
    perBody.set(body, seen + 1);
    // A RISING COLUMN, not a fan. A fan needs to clear the number's WIDTH and a
    // five-figure number is 45 px wide, so anything narrow enough to look tidy
    // still overlaps; stacking upward only has to clear the line height. The
    // small left/right alternation is there to break the column's edge so two
    // equal numbers are still visibly two.
    // …AND THE COLUMN STAYS INSIDE THE SCENE, or it is not drawn at all.
    //
    // Twelve numbers can all land on ONE body, and twelve is 250 px of column —
    // taller than the gap above a body standing near the top of the map, so the
    // biggest numbers, which are the ones a reader came for, climbed off the
    // panel entirely (seen on the board's leading Laetum, 2026-08-27). A second
    // COLUMN was the first fix and was worse: a six-figure number is ~110 px
    // wide, so the columns ran through each other and produced digits that
    // belonged to neither.
    //
    // So the geometry decides how many fit, and what does not fit joins the
    // count already beside them. That keeps the two claims this layer makes
    // both true: every number drawn names the row it is, and everything not
    // drawn is stated rather than silently missing.
    const fits = Math.max(1, Math.floor((dy + y - 36) / 21) + 1);
    if (seen >= fits) { skipped += 1; continue; }
    // The step clears the LARGEST line here: a headcrit is set at 19 px, so 17
    // put two of them on top of each other. Starting at -32 clears the body's
    // own name and distance labels rather than landing in them.
    const fx = seen === 0 ? 0 : (seen % 2 ? 11 : -11);
    const fy = -32 - seen * 21;
    const el = document.createElement("span");
    el.className = `rp-pop ${POP_KIND_CLASS[kind] || "p-direct"}`;
    el.style.left = `${dx + x + fx}px`;
    el.style.top = `${dy + y + fy}px`;
    const c = dtColor(dtype);
    if (c) el.style.setProperty("--pop-dt", c);
    el.textContent = Math.round(amount).toLocaleString();
    // THE ROW THIS NUMBER IS. `id` is the event's own place in the stream, so
    // a number on the scene and a line in the table below are the same thing
    // under the same name — which is what one-to-one has to mean to be worth
    // claiming.
    el.dataset.rpevent = e.id;
    el.title = `${DT(dtype)} · ${tr(kind)} · #${e.id}`;
    host.appendChild(el);
    if (live) el.addEventListener("animationend", () => el.remove());
  }
  // …AND WHAT DID NOT FIT. Never silent: a cap nobody is told about reads as
  // "that is all of them", which is the one thing it must not.
  const more = (frame.n || 0) + skipped;
  if (more > 0) {
    const chip = document.createElement("span");
    chip.className = "rp-pop p-more";
    // IN THE CORNER, not above the tallest column. One line above the topmost
    // number is one line above the last line that fits, so the chip itself
    // never does — and the one thing on this layer whose whole job is to say
    // "there were more" is the thing clipped off
    // the top. It is a statement about the FRAME rather than
    // about a body, so the frame's own corner is where it belongs.
    // `.rp-pop` is centred on its point, so the corner needs half a chip of
    // clearance or it hangs over the edge it was moved here to stay inside.
    chip.style.left = `${dx + 26}px`;
    chip.style.top = `${dy + 16}px`;
    chip.textContent = `+${more}`;
    chip.title = tr("more numbers than fit here — the biggest are drawn");
    host.appendChild(chip);
    if (live) chip.addEventListener("animationend", () => chip.remove());
  }
}

/// WHAT IS ON SCREEN RIGHT NOW, and the ONLY thing a redraw reads.
///
/// Picking an enemy in the result must not call `renderStoredSimResult`, which
/// looks the result up in a preset collection: a pick is then a bet that the
/// SAVE worked, and every way it could not have takes the result off screen
/// with it. A full disk is one way. A preset that
/// is not in the list is another, and `saveSimResult` returns early on it
/// without storing anywhere. Neither has anything to do with picking an enemy.
///
/// So a redraw takes the object the panel was drawn from. Storage is what
/// survives a RELOAD or a preset switch, and nothing else asks it a question.
let shownResult = null;

/// THE MEASURED BUILD AS A START (`simulator.result.send`): the copy
/// taken when the shown result's run was sent, never the preset as it stands
/// now, which may have moved since — then the optimizer, opened. Null when the
/// shown result carries no build.
async function startFromResult() {
  const build = shownResult && shownResult.build;
  const w = weaponInfo($("weapon").value);
  if (!w || !build) return null;
  const start = JSON.parse(JSON.stringify(build));
  history.pushState({}, "", localizedAppPath(`${weaponPath(w.id)}/optimizer`));
  await route();
  const added = !opt.starts.some((s) => JSON.stringify(s.build) === JSON.stringify(start));
  if (added) addStart(start);
  return { added, starts: opt.starts.length };
}

const FIGHT_CURVES = [
  { id: "dps", label: "DPS", unit: "DPS" },
  { id: "kpm", label: "KPM", unit: "KPM" },
  { id: "kills", label: "Kills", unit: "kills" },
  { id: "damage", label: "Total damage", unit: "damage" },
];
let fightCurveId = "dps";

function fightCurveData(r, id) {
  const damage = r.timeline || [];
  const kills = r.kill_timeline;
  if ((id === "kills" || id === "kpm") && !Array.isArray(kills)) return null;
  const duration = Number(r.duration) || 0;
  const buckets = id === "kills" || id === "kpm" ? kills : damage;
  let total = 0;
  return [{ t: 0, value: 0 }, ...buckets.map((value, i) => {
    const t = Math.min(i + 1, duration);
    const seconds = Math.min(1, Math.max(0, duration - i));
    total += value;
    return { t, value: id === "damage" || id === "kills" ? total
      : seconds > 0 ? value * (id === "kpm" ? 60 : 1) / seconds : 0 };
  })];
}

function fightCurveMarkup(r) {
  if (!(r.timeline || []).length) return "";
  return `<div class="fight-curves">
    <div class="curve-tabs" role="tablist" aria-label="${escHtml(tr("Fight over time"))}">
      ${FIGHT_CURVES.map(c => `<button type="button" class="mtab" id="curve-tab-${c.id}"
        role="tab" data-curve="${c.id}" aria-controls="curve-panel" aria-selected="false" tabindex="-1"
        ${fightCurveData(r, c.id) ? "" : `disabled title="${escHtml(tr("Run again to view this curve"))}"`}>${escHtml(tr(c.label))}</button>`).join("")}
    </div>
    <div id="curve-panel" role="tabpanel" tabindex="0"><div class="tl-wrap"></div></div>
  </div>`;
}

function replayTimelineAt(frac) {
  const svg = $("tl-svg");
  if (!svg) return;
  const x = 8 + 584 * frac;
  const now = $("tl-now"), ahead = $("tl-ahead");
  now.hidden = false;
  now.setAttribute("x1", x); now.setAttribute("x2", x);
  ahead.hidden = false;
  ahead.setAttribute("x", x); ahead.setAttribute("width", 600 - x);
}

function wireFightCurve(r) {
  const root = $("sim-results").querySelector(".fight-curves");
  if (!root) return;
  const wrap = root.querySelector(".tl-wrap");
  const tabs = [...root.querySelectorAll("[data-curve]")];
  const n0 = x => Math.round(x || 0).toLocaleString();
  let points = [], current;
  const select = id => {
    const values = fightCurveData(r, id);
    if (!values) return;
    fightCurveId = id;
    points = values;
    current = FIGHT_CURVES.find(c => c.id === id);
    const max = Math.max(1, ...points.map(p => p.value));
    const px = t => 8 + 584 * t / Math.max(r.duration, 1e-9);
    const py = v => 8 + 156 * (1 - v / max);
    const xy = (p, v = p.value) => `${px(p.t)},${py(v)}`;
    const path = points.map((p, i) => id === "kills" && i > 0
      ? `${xy(p, points[i - 1].value)} ${xy(p)}` : xy(p)).join(" ");
    tabs.forEach(tab => {
      const active = tab.dataset.curve === id;
      tab.classList.toggle("sel", active);
      tab.setAttribute("aria-selected", String(active));
      tab.tabIndex = active ? 0 : -1;
    });
    root.querySelector("#curve-panel").setAttribute("aria-labelledby", `curve-tab-${id}`);
    wrap.innerHTML = `<svg id="tl-svg" viewBox="0 0 600 170" preserveAspectRatio="none" role="img" aria-label="${escHtml(tr(current.label))}">
      ${[0.25, 0.5, 0.75].map(f => `<line class="tl-grid" x1="8" x2="592" y1="${py(max * f)}" y2="${py(max * f)}"/>`).join("")}
      <polyline class="tl-line" points="${path}"/>
      <rect id="tl-ahead" class="tl-ahead" x="600" y="0" width="0" height="170" hidden/>
      <line id="tl-now" class="tl-now" y1="0" y2="170" hidden/>
      <line id="tl-cross" class="tl-cross" y1="8" y2="164" hidden/>
      </svg><div class="tl-x"><span>0s</span><span>${r.duration}s</span></div>
      <div class="tl-ymax">${n0(max)} ${escHtml(tr(current.unit))}</div>
      <div id="tl-tip" class="tl-tip" hidden></div>`;
    if (replayState && replayState.data === r.replay) {
      const rp = r.replay;
      replayTimelineAt(replayState.i / Math.max(rp.t.length - 1, 1));
    }
  };
  tabs.forEach(tab => {
    tab.onclick = () => select(tab.dataset.curve);
    tab.onkeydown = event => {
      if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) return;
      event.preventDefault();
      const enabled = tabs.filter(t => !t.disabled);
      const i = enabled.indexOf(tab);
      const next = event.key === "Home" ? 0 : event.key === "End" ? enabled.length - 1
        : (i + (event.key === "ArrowRight" ? 1 : -1) + enabled.length) % enabled.length;
      enabled[next].click(); enabled[next].focus();
    };
  });
  wrap.addEventListener("pointermove", event => {
    const b = $("tl-svg").getBoundingClientRect();
    const time = Math.max(0, Math.min(1, ((event.clientX - b.left) / b.width * 600 - 8) / 584)) * r.duration;
    let i = points.findIndex(p => p.t >= time);
    if (i < 0) i = points.length - 1;
    if (i > 0 && time - points[i - 1].t < points[i].t - time) i--;
    const p = points[i], x = 8 + 584 * p.t / Math.max(r.duration, 1e-9);
    const cross = $("tl-cross"), tip = $("tl-tip");
    cross.hidden = false; cross.setAttribute("x1", x); cross.setAttribute("x2", x);
    tip.hidden = false;
    const value = current.id === "kpm" ? p.value.toLocaleString(undefined, { maximumFractionDigits: 2 }) : n0(p.value);
    tip.textContent = `${p.t.toFixed(1)}s · ${value} ${tr(current.unit)}`;
    tip.style.left = `${Math.max(0, Math.min(b.width - tip.offsetWidth, event.clientX - b.left + 10))}px`;
  });
  wrap.addEventListener("pointerleave", () => { $("tl-cross").hidden = true; $("tl-tip").hidden = true; });
  select(fightCurveData(r, fightCurveId) ? fightCurveId : "dps");
}

function renderResults(r, testedAt, build, context) {
  context ||= shownResult?.r === r ? shownResult.context : resultContext();
  shownResult = { r, at: testedAt, build, context };
  const fight = resultFight();
  // …AND THE BUILD CARD WITH IT: the action priority list it prints is this
  // run's answer, so a new verdict is a new list (`aplHtml`).
  renderSimBuild();
  const t = r.target || {};
  const pc = pct2; // 2 decimals, more when the value would otherwise vanish
  const n0 = (x) => Math.round(x || 0).toLocaleString();
  const n2 = sig2;
  const killed = (r.kills || 0) >= 1;
  // ONE scoring unit, killed or not: the KILL SCORE
  // (engine `kill_progress`) = whole kills + the fraction of the current
  // target's pool already drained. 0.85% of an EHP is 0.01; two kills and
  // 30% of the next is 2.30. The sub-line adds the context that differs.
  const ttk = killed ? r.duration / r.kills : Infinity;
  // The headline is a RATE, like DPS: kill score PER MINUTE, so a 20-second
  // run and a 120-second one produce comparable numbers.
  // The score itself is the total over the engagement and stays beside it,
  // the same way total damage sits beside DPS.
  // ---- ZONE 2: THE FIGHT, DRAWN ------------------------------------------
  //
  // TWO SIDES AND THE FLOOR BETWEEN THEM, so the LAYOUT is the claim this zone
  // makes — assumed on the left, simulated on the right (`docs/UI.md`
  // §"A fight is n against m, and zone 2 draws it").
  //
  // THE FLOOR IS THE FIGHT AS IT OPENED and never takes a clock: where
  // everyone started is a CONDITION, which is all this zone answers. Where
  // they got to belongs to the replay.
  const fightMarkup = (r) => {
    const t = r.target || {};
    const n0 = (x) => Math.round(x || 0).toLocaleString();
    const chip = (x) => `<span class="fc">${escHtml(x)}</span>`;
    const seats = r.combatants || [];
    const most = Math.max(...seats.map((c) => c.damage || 0), 1);
    // WHO IS FIRING — one row per seat, the open build first. Its share of the
    // total is the bar, because "who did the work" is the first thing a reader
    // of a squad's number asks and the answer is otherwise four zones down.
    const seatRows = seats.map((c, i) => `<button type="button" class="fs-seat${
      i === 0 ? " you" : ""}" data-fseat="${escHtml(c.id)}">
        <span class="fs-n">${i + 1}</span>
        <span class="fs-w">${escHtml(combatantName(c.id, c))}</span>
        <span class="fs-bar"><i style="width:${((c.damage || 0) / most * 100).toFixed(1)}%"></i></span>
        <span class="fs-d">${n0(c.damage)}</span>
      </button>`).join("");
    // WHAT THE TENNO IS DOING, which nothing simulates: it is granted. Each of
    // these is a knob in the scenario, and every one of them is the reader's
    // claim about their own play rather than this engine's finding.
    const assumed = [
      chip(fight.aiming ? tr("aiming throughout") : tr("firing from the hip")),
      chip(`${tr(fight.scene_3d ? "Weak-point aim %" : "Headshots")} ${Math.round(fight.weakpoint_aim_pct ?? fight.headshot_pct ?? 0)}%`),
      ...(fight.scene_3d ? [chip(`${tr("Miss %")} ${fight.miss_pct ?? 0}%`)] : []),
      fight.invisible ? chip(tr("invisible")) : "",
      fight.airborne ? chip(tr("airborne")) : "",
      fight.holster_to_refill ? chip(tr("Holster to refill the magazine")) : "",
      fight.sprint_on_reload ? chip(tr("Sprint while reloading")) : "",
      fight.sliding ? chip(tr("sliding")) : "",
      fight.aim_gliding ? chip(tr("aim gliding")) : "",
      fight.channeling ? chip(tr("channeling")) : "",
      fight.infinite_ammo ? chip(tr("ammo pickups keep coming")) : chip(tr("its own reserve, and no pickups")),
      chip(fight.melee_equipped ? tr("melee drawn") : tr("quick melee")),
      wfRunningState(fight).winningIndices.size
        ? chip(trF("{n} abilities held up", { n: wfRunningState(fight).winningIndices.size })) : "",
      (fight.auras || []).length ? chip(trF("{n} squad auras", { n: fight.auras.length })) : "",
    ].join("");
    const bodies = (r.bodies || []).length || 1;
    const pool = (label, v) => (v > 0
      ? `<div class="fs-stat"><span>${escHtml(label)}</span><b>${n0(v)}</b></div>` : "");
    return `<div class="fight-three">
      <div class="fight-side fs-them">
        <div class="fs-h">${escHtml(tr("Doing the fighting — assumed"))}</div>
        <div class="fs-card">${seatRows || `<div class="fs-none">${escHtml(tr("one gun"))}</div>`}</div>
        <div class="fs-card"><div class="fc-row">${assumed}</div></div>
        <p class="fs-n">${escHtml(tr("these are granted, not found: this engine models no movement, no survival and no missed shot you would have missed"))} <a href="/scope">${escHtml(tr("what is not modelled ↗"))}</a></p>
      </div>
      <div class="fight-floor">
        <div class="fs-h fs-h-mid">${escHtml(trF("the floor — {n} on it, as the fight opened", { n: bodies }))}</div>
        <div class="fight-scene" id="fight-scene"></div>
        <p class="fs-n fs-mid">${escHtml(tr("the darker a body, the more damage it took"))}</p>
      </div>
      <div class="fight-side fs-us">
        <div class="fs-h">${escHtml(tr("Being fought — simulated"))}</div>
        <div class="fs-card">
          <div class="fs-who">
            <div class="fs-wn">${escHtml(t.name || fight.enemy || "")}</div>
            <div class="fs-wb">${escHtml([
              `${tr("Level")} ${t.level ?? fight.level}`,
              empowermentLabel(t.steel_path, t.empowered),
              t.eximus ? tr("Eximus") : "",
            ].filter(Boolean).join(" · "))}</div>
          </div>
          ${pool(tr("Overguard"), t.overguard)}
          ${pool(tr("Shield"), t.shield)}
          ${pool(tr("Health"), t.health)}
          ${pool(tr("Armour"), t.armor)}
          <div class="fs-stat"><span>${escHtml(tr("on death"))}</span><b>${escHtml(tr("replaced at once"))}</b></div>
        </div>
        <p class="fs-n">${escHtml(tr("armour, resistances, overguard and every status pile are what this fight arrived at, not numbers typed in"))}</p>
      </div>
    </div>
    <div class="fight-foot">
      <span>${escHtml(trF("{runs} fights · {secs}s each · {rolls} damage instances rolled, on your own machine", {
        runs: Math.round(r.runs || 0).toLocaleString(),
        secs: Math.round(r.duration || 0),
        rolls: Math.round((r.runs || 0) * (r.pellets || 0)).toLocaleString(),
      }))}</span>
    </div>`;
  };

  // ---- WHO DEALT IT ------------------------------------------------------
  //
  // The same total as every other cut in this zone, sorted by the thing that
  // fired it. `combatants` is the engine's roster (`FightParams::combatant_ids`)
  // and it lists a seat that dealt NOTHING as well as one that did, which is
  // the opposite of the body roll call and deliberate: "the companion fired
  // nothing" and "there is no companion" are different fights, and a roster
  // that shrank to whoever scored would say them the same way.
  //
  // ONE COMBATANT IS A LIST OF LENGTH ONE. Not a special case and not hidden:
  // the block that draws a squad is the block that draws you alone, so nothing
  // has to be re-laid-out the day a second thing starts firing.
  const combatantBlock = (r) => {
    const list = r.combatants || [];
    if (!list.length) return "";
    const total = list.reduce((a, x) => a + (x.damage || 0), 0) || 1;
    const top = Math.max(...list.map((x) => x.damage || 0)) || 1;
    const rows = list.map((x, i) => `<div class="mrow" data-combatant="${escHtml(x.id)}" data-c="${(i % 8) + 1}">
      <span class="mname">${escHtml(combatantName(x.id, x))}</span>
      ${mbar((x.damage || 0) / top * 100, "", (i % 8) + 1, false)}
      <span class="mval">${n0(x.damage)} · ${pct2((x.damage || 0) / total)}</span>
    </div>`).join("");
    // …AND WHAT EACH OF THEM READS. A crit rate is a seat's or it is nobody's,
    // so these are per seat and the fight has no such figure at all.
    //
    // ONE TEMPLATE, WHATEVER n AND m ARE. A fight of one against one draws the
  // same block as three against nine: the list is simply one row long. Every
  // `if there is more than one` was a SECOND SHAPE to keep true, and the
  // shapes drift — a rule added to the crowded one and not to the lone one is
  // invisible until somebody fights a crowd.
    const each = `<div class="seat-table">
      <div class="seat-h">${["", tr("Shots"), tr("Pellets crit"), tr("Orange+"),
        tr("Crit tier"), tr("Procs"), tr("Reloads"), tr("Ammo spent"), tr("Finishes")]
        .map((h) => `<span>${escHtml(h)}</span>`).join("")}</div>
      ${list.map((x) => `<div class="seat-r" data-combatant="${escHtml(x.id)}">
        <span class="nm">${escHtml(combatantName(x.id, x))}</span>
        <span>${n0(x.shots)}</span><span>${pc(x.crit_rate)}</span><span>${pc(x.big_crit_rate)}</span>
        <span>${(x.crit_tier || 0).toFixed(2)}</span><span>${n0(x.procs)}</span>
        <span>${n0(x.reloads)}</span><span>${n0(x.ammo_spent)}</span><span>${n0(x.finishes)}</span>
      </div>`).join("")}
      <p class="fs-n">${escHtml(tr("a kill is the fight's and a finish is one seat's — without that split every seat claims them all"))}</p>
    </div>`;
    return foldBlock("combatants", tr("Damage by combatant"), tr("what each thing acting in this fight dealt"),
      `<div class="meter">${rows}</div>${each}`);
  };

  const met = metricOf(fight.metric);
  const heroNum = fmtScore(metricValue(met, r));
  // The UNIT belongs beside the number, not under it: "5.29" on one line and
  // "KPM · …" starting the next read as two facts. Set
  // small and spaced away, so it labels the figure without competing with it.
  const heroUnit = metricLabel(met);
  const heroTitle = met.lower_is_better
    ? tr(met.hint) + " · " + Math.round(metricRate(met, r) * r.runs) + "/" + r.runs
    : trF("Average of {runs} runs", { runs: n0(r.runs) });
  // HOW FIRM THE NUMBER IS, said beside the number.
  //
  // A mean with no spread invites a reader to compare two builds that differ by
  // less than either one's own run-to-run swing. The range and the deviation
  // are what say whether the gap they are looking at is a gap — and they belong
  // ON the answer rather than folded away under a table nobody opens.
  //
  // ONLY WHERE IT MEANS SOMETHING: one run has no spread to report, and a fight
  // that kills nothing has no kill count to spread.
  const spread = killed && (r.runs || 0) > 1 && r.kills_max > r.kills_min
    ? ` · ${n0(r.kills_min)}–${n0(r.kills_max)} over ${n0(r.runs)} runs (±${sig2(r.kills_std)})`
    : "";
  // …AND THE DEFAULT MEASURE BESIDE IT, when the headline is not it. What a
  // build is FOR is the kill rate, so a reader judging by anything else still
  // wants it — named by the table rather than by the word "KPM", so a third
  // metric borrows the sentence instead of needing a new one.
  const alt = met.id === metricOf().id ? "" : (() => {
    const d = metricOf();
    return `${fmtScore(metricValue(d, r))} ${metricLabel(d)} · `;
  })();
  const heroSub = alt +
    `${n2(r.score)} kill score in ${n0(r.duration)}s · ` + (killed
    ? `${n2(r.kills)} killed · ~${isFinite(ttk) ? ttk.toFixed(2) : "∞"}s avg per kill`
    : `${pc(r.score)} of one ${LN("enemies", fight.enemy, t.name || "enemy")}'s EHP drained`)
    + spread;
  // No Forma/capacity here — the simulator reports EFFECTS only; build
  // legality is the Builder's business.
  // `k` names the replay series that re-reads this cell, and only a cell of the
  // BENCHMARK FIGHT carries it (`live`): the row of means is every run at once,
  // and a replay of one of them has no business rewriting it.
  const kpi = (label, value, key, live) => metricCell(label, value, null, live && key);
  // KPI row: damage pace + crit feel + HANDLING feel (shots, reloads,
  // transforms). In THIS product "DPS" always means
  // EFFECTIVE dps — what the target actually lost, armor and on-target
  // amps included; the weapon-side raw number is out (user: in our
  // context every stat accounts for the enemy).
  const fmtRecoil = (rec) => {
    if (!rec) return "";
    const p = Number(rec.deg_per_s || 0);
    const y = Number(rec.yaw_deg || 0);
    const pTxt = `${p % 1 ? p.toFixed(1) : p} °/s`;
    return y > 0.005 ? `${pTxt} ±${y.toFixed(2).replace(/\.?0+$/, "")}°` : pTxt;
  };
  const fmtRange = (ar) => {
    if (!ar) return "";
    if (ar.summary) return tf(ar.summary);
    const fmtM = (v) => `${Number(Number(v).toFixed(2))} m`;
    const parts = [];
    if (ar.range_m != null) parts.push(fmtM(ar.range_m));
    else if (ar.falloff) parts.push(`${Number(ar.falloff.start_m)}–${Number(ar.falloff.end_m)} m`);
    else if (!ar.is_melee) parts.push("∞");
    if (ar.melee_radius_m > 0) parts.push(`R ${fmtM(ar.melee_radius_m)}`);
    if (ar.ray_width) {
      const fM = Number(ar.ray_width.focus_initial_m || 0);
      const sM = Number(ar.ray_width.start_m || 0);
      const eM = Number(ar.ray_width.end_m || sM);
      const wStr = fM > eM + 0.05
        ? `Width ${Number(fM.toFixed(2))}→${Number(eM.toFixed(2))} m`
        : Math.abs(eM - sM) >= 0.05
          ? `Width ${Number(sM.toFixed(2))}→${Number(eM.toFixed(2))} m`
          : `Width ${Number(eM.toFixed(2))} m`;
      parts.push(tf(wStr));
    }
    if (ar.blast_radius_m > 0) parts.push(`R ${fmtM(ar.blast_radius_m)}`);
    if (ar.chain) parts.push(`${ar.chain.hops}×${Number(ar.chain.range_m)} m`);
    if (ar.tendrils) parts.push(`+${ar.tendrils.max}×${Number(ar.tendrils.range_m)} m (${Number(ar.tendrils.acquire_deg)}°)`);
    if (ar.extra_beams) parts.push(`${ar.extra_beams.count}×${Number(ar.extra_beams.range_m)} m (${Number(ar.extra_beams.acquire_deg)}°)`);
    if (ar.infinite_body_punch_through) parts.push(tf("Body pierce ∞"));
    else if (ar.punch_through_m > 0) parts.push(tf(`Pierce ${fmtM(ar.punch_through_m)}`));
    return parts.join(" · ");
  };
  const rangeText = fmtRange(r.attack_range);
  const rangeViz = typeof renderCoverageDiagram === "function" && r.attack_range
    ? renderCoverageDiagram(r.attack_range, null, true)
    : "";
  const kpis = [
    kpi("DPS", n0(r.dps), "dps"),
    // The TIER leads, and the rate is renamed to what it actually measures.
    // "Crit rate" reads as "my crit chance", and it stops being that the
    // moment a build passes 100%: every pellet crits, so it pins at 100%
    // whether the build is at 110% or 410% (group, 2026-07-31). The tier is
    // the same number without that truncation — and the one that multiplies
    // the damage. 1 = yellow, 2 = orange, 3 = red, and it keeps going.
    kpi("Crit tier", (r.crit_tier ?? 0).toFixed(2), "crit_tier"),
    kpi("Pellets crit", pc(r.crit_rate), "crit_rate"), kpi("Orange+", pc(r.big_crit_rate), "big_crit_rate"),
    kpi("Procs", n0(r.procs), "procs"), kpi("Shots", n0(r.shots), "shots"),
    r.ammo_spent == null ? "" : kpi("Ammo spent", n0(r.ammo_spent), "ammo_spent"),
    // WHAT THE FIGHT SPENT ON NOTHING. A unit dies once however far past zero
    // it goes, so the excess on a killing blow bought nothing — and a build
    // can deal MORE damage while killing FEWER units by spending the
    // difference on corpses. Read against what the kills actually cost, so it
    // is not capped at 100%.
    kpi("Overkill", pc(r.overkill_rate), "overkill_rate"),
    // THE AVERAGE VIRAL PILE THE DAMAGE WAS DEALT THROUGH — every body and
    // every run, where the debuff chart below follows eight bodies of one
    // engagement. Absent on a build that never applies Viral.
    r.virus_stacks == null ? "" : kpi("Viral stacks", r.virus_stacks.toFixed(2), "virus_stacks"),
    // …AND WHAT WAS LEFT OF THE ARMOUR when it arrived. The companion to the
    // tile above: a Corrosive pile that finishes after the kill stripped
    // nothing, and only this says so.
    r.armor_left == null ? "" : kpi("Armour left", pc(r.armor_left), "armor_left"),
    kpi("Reloads", n0(r.reloads), "reloads"), kpi("Transforms", n0(r.transforms), "transforms"),
    r.recoil == null ? "" : kpi("Recoil", fmtRecoil(r.recoil), "recoil"),
    rangeText ? `<div class="kpi kpi-cov"><div class="kv cov-kv">${escHtml(rangeText)}</div>${rangeViz}<div class="kl">${tr("Attack range")}</div></div>` : "",
    // COUNTED, NOT FOUGHT. The row is drawn only where a weapon leaves
    // something standing, and it says BOTH numbers because neither is the
    // mechanic on its own: how many were left, and how many stood at once.
    r.ghosts == null ? "" : kpi("Ghosts", `${n0(r.ghosts)} (${n0(r.ghosts_peak)} ${tr("at once")})`, "ghosts"),
  ].join("");
  // WoW-style damage meter: effective damage BY SOURCE
  // over the whole engagement — what actually hurt the target. The panel's
  // per-shot theory lives in the Builder's Stats, not here.
  const srcs = r.damage_sources || [];
  const srcTotal = srcs.reduce((a, x) => a + x.dmg, 0) || 1;
  const srcMax = (srcs[0] && srcs[0].dmg) || 1;
  // Bucket rows are named; a status row is named by its damage type. `field`
  // and `radial` fell through to `DT()`, which knows damage types only, so
  // they printed their raw wire key in every language.
  const SRC_LABEL = { Takedown: "Takedown", direct: "Direct hits", radial: "Radial (AoE)",
    field: "Lingering field", arcane: "Arcane (on status)",
    syndicate: "Syndicate radial", "extra hit": "Extra hit (ability)",
    "External status": "External status", "magnetic break": "Magnetic break" };
  const srcLabel = (k) => (SRC_LABEL[k] ? tr(SRC_LABEL[k]) : DT(k));
  // A WEAPON-damage row EXPANDS into the damage types it was dealt as — a
  // status row already IS one type, which is what a proc is. Both levels use
  // the same denominator, so every percentage in the meter reads against the
  // engagement total and the numbers still sum to 100%.
  //
  // The shares are the QUANTIZED ones (the vector that actually landed), so
  // they will not match the Builder's panel exactly — the Torid's 164.73
  // Corrosive / 52.02 Magnetic reads 76/24 there and 75/25 here, because
  // quantization snaps each component to a multiple of total/32.
  // A BAR IS COLOURED BY WHAT IT IS, not by where it sits.
  //
  // A single-type source gets that type's official colour and glyph.
  // Mixed sources use the positional ramp; their expanded rows use type colours.
  const mbar = (w, ty, c, dim) => {
    const col = dtColor(ty) || `var(--s${c})`;
    return `<div class="mbar"><i style="width:${w.toFixed(1)}%;background:${col}${dim ? ";opacity:.65" : ""}"></i></div>`;
  };
  // The meter is re-read per frame too, so every row carries the key of the
  // series that feeds it — top-level by source, sub-rows by source+type.
  const mkey = (s, ty) => ` data-mk="${escHtml(ty ? `${s}::${ty}` : s)}"`;
  const meter = srcs.map((x, i) => {
    const c = (i % 8) + 1;
    const type = x.by_type?.length === 1 ? x.by_type[0].type : x.source;
    const parts = x.by_type && x.by_type.length > 1 ? x.by_type : null;
    const open = !!parts && simMeterOpen.has(x.source);
    const head = `<div class="mrow${parts ? " exp" : ""}" data-src="${escHtml(x.source)}"${mkey(x.source)} data-c="${c}">
      <span class="mname" title="${escHtml(srcLabel(x.source))}">${parts ? `<span class="mcaret">${open ? "▾" : "▸"}</span>` : ""}${dtIcon(type)}${srcLabel(x.source)}</span>
      ${mbar(x.dmg / srcMax * 100, type, c, false)}
      <span class="mval">${n0(x.dmg)} · ${pct2(x.dmg / srcTotal)}</span>
    </div>`;
    if (!parts) return head;
    return head + parts.map((p) => `<div class="mrow sub" data-of="${escHtml(x.source)}"${mkey(x.source, p.type)} data-c="${c}"${open ? "" : " hidden"}>
      <span class="mname">${dtIcon(p.type)}${DT(p.type)}</span>
      ${mbar(p.dmg / srcMax * 100, p.type, c, true)}
      <span class="mval">${n0(p.dmg)} · ${pct2(p.dmg / srcTotal)}</span>
    </div>`).join("");
  }).join("");
  // WHAT THE DAMAGE WAS MADE OF — one stacked bar in DE's own colours, over
  // the damage dealt so far. `data-dk` names the type each segment and each
  // legend line is drawn for, so the replay re-reads them at a frame the same
  // way it re-reads the meter's rows.
  //
  // The meter above answers "where did it come from" — direct hits, a cloud, a
  // proc. This answers a different question a build actually turns on: what
  // ELEMENTS is that, added up. They are the same damage counted two ways, so
  // both read against the same total and both come to 100%.
  //
  // Aggregated from the meter's own rows rather than from a second field, so
  // the bar cannot disagree with the list under it: a source that splits by
  // type contributes its split, and a source that IS a type (a status row)
  // contributes itself.
  const typeTotals = {};
  for (const x of srcs) {
    const parts = x.by_type && x.by_type.length ? x.by_type : [{ type: x.source, dmg: x.dmg }];
    for (const p of parts) {
      if (!dtKey(p.type)) continue;   // a source name is not a damage type
      typeTotals[dtKey(p.type)] = (typeTotals[dtKey(p.type)] || 0) + p.dmg;
    }
  }
  const typeRows = Object.entries(typeTotals)
    .filter(([, v]) => v > 0)
    .sort((a, b) => b[1] - a[1]);
  const typeSum = typeRows.reduce((a, [, v]) => a + v, 0);
  // Biggest first, so the bar reads left to right in the order the legend
  // does and the eye can match a segment to a line without hunting.
  const composition = typeRows.length ? `
      <h3>${tr("Damage by type")} <span class="sim-hint">${tr("share of the damage dealt")}</span></h3>
      <div class="dmg-bar">${typeRows.map(([ty, v]) =>
        `<i class="dmg-seg" data-dk="${escHtml(ty)}" style="flex:${(v / typeSum).toFixed(5)};background:${dtColor(ty)}" title="${escHtml(DT(ty))} ${pct2(v / typeSum)}"></i>`).join("")}</div>
      <div class="legend">${typeRows.map(([ty, v]) =>
        `<span class="li" data-dk="${escHtml(ty)}">${dtIcon(ty)}${escHtml(DT(ty))} <span class="lv">${pct2(v / typeSum)}</span></span>`).join("")}</div>` : "";

  const chart = fightCurveMarkup(r);
  const { bar: replayBar, where: whereBlock, curves: curveBlocks } = replayMarkup(r);
  // THE BENCHMARK FIGHT — one of the runs, the middle one by the metric
  // (`Summary::median_run`). Everything above it is a MEAN and holds still;
  // everything in its block is that one run and replays. Its figures differ
  // from the means, so the block states both numbers side by side.
  const sm = r.sample;
  // WHOSE THESE ARE. Every tile but DPS is one SEAT's — a rate is a seat's or
  // it is nobody's — and it is the same seat the buff curves are drawn for, so
  // one selection governs the whole per-seat half of this panel.
  const rpk = (r.replay && r.replay.kpi) || null;
  const lastOf = (s) => (s && s.length ? s[s.length - 1] : 0);
  const K = (key) => lastOf(kpiOf(r.replay, key));
  const sampleKpis = rpk ? [
    kpi("DPS", n0(K("dps")), "dps", true),
    kpi("Crit tier", K("crit_tier").toFixed(2), "crit_tier", true),
    kpi("Pellets crit", pc(K("crit_rate")), "crit_rate", true),
    kpi("Orange+", pc(K("big_crit_rate")), "big_crit_rate", true),
    kpi("Procs", n0(K("procs")), "procs", true),
    kpi("Shots", n0(K("shots")), "shots", true),
    r.ammo_spent == null ? "" : kpi("Ammo spent", n0(K("ammo_spent")), "ammo_spent", true),
    kpi("Reloads", n0(K("reloads")), "reloads", true),
    kpi("Transforms", n0(K("transforms")), "transforms", true),
  ].join("") : "";
  // …SAID OUT LOUD, whatever the roster's length. Naming the one seat a solo
  // fight has is not noise: it is the answer to "whose crit rate is that",
  // which is the same question either way.
  const kpiWhose = rpk && (r.combatants || []).length
    ? `<div class="sim-hint kpi-whose">${escHtml(trF(
        "every figure but DPS is {who}'s — DPS is the whole fight's",
        { who: combatantName(
            (r.combatants[replaySeatIdx(r.replay)] || r.combatants[0]).id,
            r.combatants[replaySeatIdx(r.replay)] || r.combatants[0]) }))}</div>`
    : "";
  const benchHead = sm ? `<div class="bench-head">
      <h3>${escHtml(tr("Benchmark fight"))}</h3>
      <div class="bench-num"><span data-hero="${met.id}">${fmtScore(metricValue(met, { ...sm, duration: r.duration }))}<span class="hero-unit">${heroUnit}</span></span>
        <span class="sim-hint">${escHtml(met.id === "ttk_p90" ? `${heroNum} ${heroUnit}` : trF("average {v}", { v: `${heroNum} ${heroUnit}` }))}</span></div>
      <div class="sim-hint">${escHtml(trF("one of the {runs} runs, the middle one when ranked by {unit} — its numbers differ from the average", { runs: n0(r.runs), unit: heroUnit }))}</div>
      <!-- WHOSE NUMBER IT IS, said out loud the moment it stops being one
           build's. A fight with a second seat in it scores the SQUAD, and the
           board takes one weapon — so a reader comparing this figure to a
           board row would be comparing a squad to a solo. The line is drawn
           only when there is a second seat, because with one it would be
           saying that a fight of one is a fight of one. -->
      ${(r.combatants || []).length > 1
        ? `<div class="sim-hint squad-note">${escHtml(trF(
            "the whole squad — {n} builds acting together, so it is not a board figure",
            { n: n0((r.combatants || []).length) }))}</div>`
        : ""}
    </div>` : "";
  // THE `Detail` TABLE IS GONE. Five of its six rows were the fight restated —
  // the target, its pools, its armour, the shot count — each of which the
  // scenario panel above states while it is being CHOSEN, which is when a
  // reader needs them. The sixth was the answer's own spread, and that has
  // moved onto the answer (`spread`), where a reader deciding between two
  // builds actually looks.
  // ---- THE PANEL IS SIX ZONES, AND NOTHING ELSE --------------------------
  //
  // Each answers ONE question, in the order a reader asks them: how much, under
  // what conditions, which engagement exactly, what it was made of, why believe
  // it, and what now. The rule this buys is the one worth having — anything
  // proposed for this panel has to name the question it answers, and a block
  // that answers none of them does not belong here.
  //
  // THE SEAM IS ZONE 3. Everything above it is a MEAN over every run and holds
  // still; everything from its heading down is ONE engagement and follows the
  // playhead. That was true before and lived only in a comment, which is why
  // two identical-looking KPI rows sat either side of it with nothing saying
  // that one was an average of a hundred fights and the other was one fight.
  $("sim-results").innerHTML = `
    <div class="results">
      <div class="sim-viewing" id="sim-result-context" role="status" hidden></div>
      ${calculationRecordHtml(context.id ? context : { at: testedAt, engine: r.computation?.engine, computation: r.computation })}
      ${zone(1, tr("The result"), tr("this build's output in this fight"), `
        <div class="hero"><div><div class="hero-label">${escHtml(heroTitle)}</div><div class="hero-num">${heroNum}<span class="hero-unit">${heroUnit}</span></div><div class="hero-sub">${heroSub}</div>${testedAt ? `<div class="hero-tested">${tr("last tested")} ${new Date(testedAt).toLocaleString()}</div>` : ""}</div>${SHARE_ENABLED ? `<div class="hero-actions"><button type="button" id="sim-hero-share" class="ghost-btn small">${escHtml(tr("share"))}</button>${SHARE_CARD_ENABLED ? `<button type="button" id="sim-hero-card" class="ghost-btn small">${escHtml(tr("Generate build image"))}</button>` : ""}</div>` : ""}</div>
        <div class="row-label">${escHtml(trF("averaged over {runs} fights", { runs: n0(r.runs) }))} <span class="who-tag">${escHtml(tr("whole fight"))}</span></div>
        <div class="kpi-row">${kpis}</div>
        ${speedMarkup(r)}`)}
      ${zone(2, tr("Fight conditions"), tr("the conditions the result was measured under"), fightMarkup(r))}
      ${zone(3, tr("One fight"), tr("one fight, following the playhead"), `
        ${benchHead}
        ${replayBar}
        ${sampleKpis ? `<div class="row-label">${escHtml(tr("this one fight, at the playhead"))} <span class="who-tag gold">${escHtml(tr("this fight"))}</span></div><div class="kpi-row bench-kpi">${sampleKpis}</div>${kpiWhose}` : ""}`)}
      ${zone(4, tr("What it was made of"), tr("the same total, split several ways"), `
        ${combatantBlock(r)}
        ${foldBlock("meter", tr("Damage by source"), tr("where it came from"),
          `<div class="meter">${meter.length ? meter : `<div class="sb-empty">${tr("no damage dealt")}</div>`}</div>${composition}`)}
        ${foldBlock("curve", tr("Fight over time"), tr("this fight, one bucket a second"), chart)}
        ${whereBlock}`)}
      ${zone(5, tr("Details"), tr("every damage instance, each checkable against in-game footage"), `
        ${recordMarkup(r)}
        ${curveBlocks}`)}
      ${zone(6, tr("Next"), tr("what happened to this run, and what can be done with it"), `
        <div id="sim-board-outcome" class="board-outcome"></div><div id="sim-board-review"></div>
        <div class="exits">
          <button type="button" id="exit-optimize" class="ghost-btn">${escHtml(tr("Send this build to the optimizer"))}</button>
          <button type="button" id="exit-share" class="ghost-btn">${escHtml(tr("Share this result"))}</button>
          <span class="exit-free">${escHtml(tr("Builder, simulator and optimizer are free for everyone."))} ${extHookNow("simExitHtml") || `<a href="/support">${escHtml(tr("Back it ↗"))}</a>`}</span>
        </div>`)}
    </div>`;
  // WHAT BECAME OF THIS RUN, drawn on EVERY result — a stored one re-rendered
  // after a reload, a pick in the roll call, and the fresh run that
  // `offerBoardSubmit` is about to repaint when its verdict lands. Filling it
  // only from there would leave "submitting…" standing for ever on the two
  // paths that submit nothing: a scenario of your own, and a board row.
  renderBoardOutcome(); renderBoardReviewNote();
  // THE TWO EXITS. A result that ends in a number is a dead end: the reader has
  // an answer and nowhere to take it. Neither of these is new machinery — the
  // optimizer is a module of this page and the link is `shareUrl` — they are
  // the door out standing where the reading finishes.
  // EVERY SEAT IN ZONE 2 OPENS ITS OWN SHEET — the same gesture a body on the
  // floor beside it uses, because "tell me about that one" is one question
  // whichever side of the fight it is asked about.
  document.querySelectorAll("[data-fseat]").forEach((b, i) => {
    const c = (r.combatants || [])[i] || {};
    b.onclick = () => openActor("ally", i, combatantName(c.id, c),
      i === 0 ? tr("the build this page is about") : tr("another gun in this fight"));
  });
  const toOpt = $("exit-optimize");
  if (toOpt) {
    toOpt.disabled = !build;
    if (!build) toOpt.title = tr("this result was stored without its build — run it again to send it");
    toOpt.onclick = () => startFromResult();
  }
  const heroShare = $("sim-hero-share");
  if (heroShare) heroShare.onclick = () => openBuildShare("simulator");
  const heroCard = $("sim-hero-card");
  if (heroCard) heroCard.onclick = () => openBuildShare("simulator", null, null, { autoCard: true });
  const toShare = $("exit-share");
  if (toShare) {
    toShare.onclick = () => openBuildShare("simulator");
  }
  // Meter rows that carry a per-type split toggle theirs. The choice is kept
  // across runs — a player who opened Direct hits wants it open on the next
  // simulate, not to reopen it every time.
  $("sim-results").querySelectorAll(".mrow.exp").forEach((el) => {
    el.addEventListener("click", () => {
      const k = el.dataset.src;
      const open = !simMeterOpen.has(k);
      if (open) simMeterOpen.add(k);
      else simMeterOpen.delete(k);
      el.querySelector(".mcaret").textContent = open ? "▾" : "▸";
      $("sim-results")
        .querySelectorAll(`.mrow.sub[data-of="${CSS.escape(k)}"]`)
        .forEach((c) => { c.hidden = !open; });
    });
  });
  wireFolds();
  // THE RECORD'S OWN CONTROLS. Its body is rebuilt with the rest of the panel,
  // so its buttons are rebound here rather than kept — and the state that says
  // WHICH body and WHICH filter lives outside the markup, the same rule the
  // fold state follows one function over.
  paintRecord(r);
  // THIS FIGHT'S OWN FLOOR — zone 2's, read-only and shaded by what each body
  // took. Mounted here because `mountArena` measures the box it is handed, so
  // it has to run after the markup is in the document.
  //
  // IT TAKES NO PLAYHEAD. It is the arrangement the engagement OPENED with;
  // the replay's copy is the one that follows a clock (and the one that will
  // animate when bodies can move).
  const fightScene = $("fight-scene");
  if (fightScene && (r.bodies || []).length) {
    const { heat, idAt } = bodyHeat(r);
    mountArena(fightScene, fight, allEnemies().find((e) => e.id === fight.enemy) || allEnemies()[0], {
      readonly: true,
      heat,
      // PICKING HERE OPENS THAT BODY, the same gesture the roll call below
      // uses — one way to ask about one enemy, wherever the reader is looking.
      onPick: (i) => openActor("foe", i, idAt(i) || `e${i + 1}`,
        i === 0 ? tr("the body the weapon was on") : tr("an enemy the shot reached")),
    });
  }
  refreshResultStatus();
  wireReplay(r);
  wireFightCurve(r);
}
