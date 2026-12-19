// ---- WHAT THE FRAME DOES ------------------------------------------------
//
// docs/BUFFS.md §"Cast, or assumed up" and §"The Operator's actions". Under the
// simulator's build card: the linked Operator's action-triggered Focus nodes
// (each OFF or SIMULATED by the fight's action list) and the rules the fight's
// action list plans for the frame. Each state is stored in the scenario's list,
// so this block holds no state of its own.

const aplRules = () => (Array.isArray(sim.apl) ? sim.apl : (sim.apl = []));
const aplIsOp = (a) => (a || {}).do === "operator";
const OP_PARTS = ["sling", "ability", "ability2", "slam", "finisher", "tauron"];
const TRIGGER_PART = {
  operator_sling: "sling",
  operator_ability_1: "ability",
  operator_ability_2: "ability2",
  operator_slam: "slam",
  operator_finisher: "finisher",
  tauron_strike: "tauron",
};
const OP_PART_LABELS = {
  sling: "Chained Sling",
  ability: "Ability 1",
  ability2: "Ability 2",
  slam: "Slam",
  finisher: "Finisher",
  tauron: "Tauron Strike",
};
const aplIsCast = (id) => (a) => (a || {}).do === "cast" && a.ability === id;
const aplHas = (pred) => aplRules().some((r) => pred(r.action));
const aplDrop = (pred) => { sim.apl = aplRules().filter((r) => !pred(r.action)); };

/// THE OPERATOR THE WIELDER LINKS — the preset a tick is written to, its state
/// and its school. The same resolution the payload makes (`operatorPickFor`).
function simOperator() {
  const held = buildWielder;
  if (!WFCAT || !held || isHostId(held.frame)) return null;
  const f = (META.warframes || []).find((x) => x.id === held.frame);
  if (!f) return null;
  const b = wielderBuild(held);
  const st = wfNormalize(b ? b.state : null, f.id);
  const preset = opBuildOf(st.operator);
  const state = opNormalize(preset ? preset.state : null);
  return { preset, state, school: focusSchool(state.school) };
}

/// A NODE'S STATE: simulated when the list performs its action, else off.
function nodeState(o, n) {
  if (!n || !n.trigger) return "off";
  if (n.trigger === "operator_return") return aplHas(aplIsOp) ? "sim" : "off";
  const part = TRIGGER_PART[n.trigger];
  return (part && aplHas((a) => aplIsOp(a) && !!a[part])) ? "sim" : "off";
}

/// The first timed Focus node this Operator trip earns, if any.
function opWindowNode(a) {
  const nodes = (((simOperator() || {}).school) || { nodes: [] }).nodes || [];
  const timed = nodes.filter((n) => n.trigger && (Number(n.duration_seconds) || 0) > 0);
  const byPart = timed.find((n) => {
    const p = TRIGGER_PART[n.trigger];
    return p && a && !!a[p];
  });
  if (byPart) return byPart.id;
  const ret = timed.find((n) => n.trigger === "operator_return");
  return ret ? ret.id : null;
}

/// ONE OPERATOR TRIP: Transference out, chosen Operator actions, and back.
function opRule(parts, w) {
  const action = { do: "operator" };
  for (const k of OP_PARTS) {
    if (parts && parts[k]) action[k] = true;
  }
  const win = opWindowNode(action);
  const when = (w && w.summoned_by) || !win
    ? { if: "once" }
    : { if: "buff_remains_under", ability: win, seconds: 0 };
  return { action, when };
}
/// The list's one Operator trip, if it has one.
const aplOpRule = () => aplRules().find((r) => aplIsOp(r.action));
/// TURN ONE PART OF THE TRIP ON OR OFF; a trip with no parts left is dropped.
function setOpPart(part, on) {
  const r = aplOpRule();
  const w = weaponInfo($("weapon").value);
  if (!r) {
    // THE OPERATOR ACTS FIRST: a cast below it reads what it earned.
    if (on) sim.apl = [opRule({ [part]: true }, w), ...aplRules()];
    return;
  }
  if (on) r.action[part] = true;
  else delete r.action[part];
  const any = OP_PARTS.some((k) => !!r.action[k]);
  if (!any) {
    aplDrop(aplIsOp);
  } else {
    const win = opWindowNode(r.action);
    if (!win) r.when = { if: "once" };
    else if ((r.when || {}).if === "buff_remains_under") r.when.ability = win;
  }
}
const castRule = (id) => ({ action: { do: "cast", ability: id }, when: { if: "always" } });

/// The linked Operator and its nodes that are not always on — what the frame
/// block lists and the door's `simulator.node*` and `simulator.nodes.list` name.
function operatorNodes() {
  const o = simOperator();
  return { o, nodes: o && o.school ? o.school.nodes.filter((n) => !n.always) : [] };
}

/// SIMULATED IS THE FIGHT'S: the list performs the node's action, or stops.
function simulateNode(node, on) {
  if (!node || !node.trigger) return;
  if (node.trigger === "operator_return") {
    const w = weaponInfo($("weapon").value);
    if (on && !aplOpRule()) sim.apl = [opRule({}, w), ...aplRules()];
    else if (!on) aplDrop(aplIsOp);
  } else {
    const part = TRIGGER_PART[node.trigger];
    if (part) setOpPart(part, on);
  }
  markScenarioDirty();
  renderSim();
}

/// What a planned rule is called on the page.
function aplRuleLabel(r) {
  const a = r.action || {};
  if (aplIsOp(a)) return tr("Operator: Transference and back");
  if (a.do === "cast") {
    const card = ((WFCAT && WFCAT.abilities) || []).find((x) => x.id === a.ability)
      || wfAbilities().find((x) => x.id === a.ability);
    const name = ((I18N && I18N.abilities) || {})[a.ability] || (card && card.name) || a.ability;
    return `${tr("Cast")} ${name}`;
  }
  return a.do || "?";
}

/// THE ACTIONS THE LIST COULD ADD: the Operator's trip, the ability that
/// summons this weapon, and every ticked buff with a stated price.
function aplCandidates(w) {
  const out = [];
  if (!aplOpRule()) {
    out.push({ key: "sling", label: tr("Operator: Transference and back"), rule: opRule({ sling: true }, w) });
  }
  if (w && w.summoned_by && !aplHas(aplIsCast(w.summoned_by))) {
    out.push({ key: w.summoned_by, label: aplRuleLabel(castRule(w.summoned_by)), rule: castRule(w.summoned_by) });
  }
  const seenCast = new Set();
  for (const p of sim.abilities || []) {
    if (seenCast.has(p.id)) continue;
    seenCast.add(p.id);
    const def = wfAbilities().find((a) => a.id === p.id);
    if (def && def.castable && !aplHas(aplIsCast(p.id))) {
      out.push({ key: p.id, label: aplRuleLabel(castRule(p.id)), rule: castRule(p.id) });
    }
  }
  return out;
}

/// The seconds early a rule re-acts: `buff_remains_under` names them.
const aplLead = (r) => ((r.when || {}).if === "buff_remains_under" ? Number(r.when.seconds) || 0 : 0);
/// `once`, `keep` — re-done when it lapses, or `seconds` before — or `gain`:
/// also re-done when a cast now would snapshot more, once every stack is in.
const aplMode = (r) => ({ once: "once", strength_gain: "gain" })[(r.when || {}).if] || "keep";
function setAplWhen(r, mode, seconds) {
  const a = r.action || {};
  const win = aplIsOp(a) ? (opWindowNode(a) || (r.when || {}).ability || "sling_strength") : a.ability;
  r.when = mode === "once" ? { if: "once" }
    : mode === "gain" ? { if: "strength_gain" }
    : seconds > 0 || aplIsOp(a) ? { if: "buff_remains_under", ability: win, seconds: Math.max(0, seconds) }
    : { if: "always" };
}

/// THE WIELDER'S WARFRAME BUILD AS STORED — the preset a setting is written to
/// (null for the blank build, which stores nothing), and its arcanes.
function simWarframe() {
  const held = buildWielder;
  if (!WFCAT || !held || isHostId(held.frame) || held.frame === PROTOTYPE_ID) return null;
  const preset = wielderBuild(held);
  const st = wfNormalize(preset ? preset.state : null, held.frame);
  return { preset, frame: held.frame, arcanes: st.arcanes.filter((a) => a.id) };
}

/// AN ARCANE'S OPENING STACKS ARE THE WARFRAME BUILD'S, so they are written there.
function setArcaneStacks(id, stacks) {
  const f = simWarframe();
  if (!f || !f.preset) return;
  const ps = presetListWithIds(WF_BUILDS, f.frame);
  const i = ps.findIndex((p) => p.id === f.preset.id);
  if (i < 0) return;
  const st = JSON.parse(JSON.stringify(ps[i].state || {}));
  (st.arcanes || []).forEach((a) => { if (a && a.id === id) a.stacks = stacks; });
  ps[i] = { ...ps[i], savedAt: Date.now(), state: st };
  storePresetList(WF_BUILDS, ps, f.frame);
  if (typeof refreshPanel === "function") refreshPanel();
  renderSim();
}

/// THE WIELDER'S ARCANES THAT A FIGHT RUNS, each with the one setting its rule
/// has — Molt Augmented's opening stacks — or what earns it.
function arcaneRows() {
  const f = simWarframe();
  if (!f) return "";
  const op = aplOpRule();
  const rows = f.arcanes.map((p) => {
    const a = wfArcane(p.id);
    const rule = a && (a.fight_rules || [])[0];
    if (!rule) return "";
    const head = `<div class="sf-name"><b>${escHtml(a.name)}</b>`;
    if (rule.rule === "per_kill") {
      const off = f.preset ? "" : " disabled";
      return `<div class="sf-row">${head}<span class="sb-empty">${escHtml(tr(f.preset
          ? "stacks when the fight opens; kills during it add none yet"
          : "save the Warframe build to set its opening stacks"))}</span></div>
        <input type="number" class="sf-lead" data-arc-stacks="${escHtml(p.id)}" min="0" max="${rule.max_stacks}" value="${p.stacks || 0}"${off}>
        <button class="ghost-btn small" data-arc-full="${escHtml(p.id)}" data-max="${rule.max_stacks}"${off}>${escHtml(tr("full"))}</button></div>`;
    }
    const armed = !!(op && op.action.ability);
    const note = rule.rule === "after_operator_ability"
      ? (armed ? tr("spent by the first cast after the Operator's school ability")
        : tr("needs the Operator's school ability in the action list"))
      : rule.rule === "per_cast_stack" ? tr("each cast in the action list arms the next; the same ability twice running starts over")
      : rule.rule === "pistol_weakpoint_kill" ? tr("a pistol weak-point kill can grant infinite ammo")
      : rule.rule === "ability_slash" ? tr("Slash damage from an exalted weapon restores health over time")
      : rule.rule === "per_max_health" ? tr("from the build's Max Health")
      : rule.rule === "energy_per_armor" ? tr("from the build's Armor")
      : tr("armed by the weapon's own hits in the fight");
    const arm = rule.rule === "after_operator_ability" && !armed
      ? `<button class="ghost-btn small" data-arc-vigor="1">+ ${escHtml(tr("school ability"))}</button>` : "";
    return `<div class="sf-row">${head}<span class="sb-empty">${escHtml(note)}</span></div>${arm}</div>`;
  }).join("");
  return rows ? `<div class="sb-h">${escHtml(tr("Arcanes"))}</div>${rows}` : "";
}

async function renderSimFrame(host) {
  if (!await ensureWarframeCatalog(host, () => renderSimFrame(host), tr("Warframe"))) return;
  const w = weaponInfo($("weapon").value);
  const o = simOperator();
  const locked = typeof officialScenarioActive === "function" && officialScenarioActive();
  const seg = (id, s, now, label, off) =>
    `<span class="seg${s === now ? " on" : ""}${off ? " dis" : ""}" data-node="${escHtml(id)}" data-s="${s}">${escHtml(label)}</span>`;

  // THE OPERATOR'S ACTION-TRIGGERED NODES: always-on passives apply automatically;
  // conditional nodes are earned only when the fight's action list performs them.
  const { nodes } = operatorNodes();
  const nodeRows = nodes.map((n) => {
    const now = nodeState(o, n);
    const ctl = n.trigger
      ? `<span class="oseg">${seg(n.id, "off", now, tr("off"))}${seg(n.id, "sim", now, tr("simulated"))}</span>`
      : `<span class="sb-empty" data-node="${escHtml(n.id)}">${escHtml(tr("not yet simulated"))}</span>`;
    return `<div class="sf-row"><div class="sf-name"><b>${escHtml(n.name)}</b>
        <span class="sb-empty">${escHtml(n.text)}</span></div>${ctl}</div>`;
  }).join("");

  // THE LIST'S PLANNED RULES, in the order the fight scans them.
  const rules = aplRules();
  const ruleRows = rules.map((r, i) => {
    const lead = aplLead(r);
    const summon = (r.action || {}).do === "cast" && w && r.action.ability === w.summoned_by;
    const mode = aplMode(r);
    const once = mode === "once";
    const op = aplIsOp(r.action);
    const hasWin = !op || !!opWindowNode(r.action);
    const fixedOnce = summon || (op && !hasWin);
    const part = (k, label) => `<span class="seg${r.action[k] ? " on" : ""}" data-apl-part="${k}">${escHtml(label)}</span>`;
    const opParts = OP_PARTS.filter((k) =>
      k === "sling" || k === "ability" || k === "ability2" || k === "tauron"
      || !!r.action[k]
      || nodes.some((n) => TRIGGER_PART[n.trigger] === k));
    const modeSeg = (m, label) => `<span class="seg${mode === m ? " on" : ""}" data-apl-mode="${i}" data-s="${m}">${escHtml(label)}</span>`;
    return `<div class="sf-row"><div class="sf-name"><code>${escHtml(aplRuleLabel(r))}</code>
        <span class="sb-empty">${escHtml(summon ? tr("once, at its turn — the snapshot holds for the fight")
          : once ? tr("once, at its turn")
          : mode === "gain" ? tr("again when it is down, or when a cast now would be stronger and every stack is full")
          : tr("again when it is down, or this many seconds before"))}</span></div>
      ${op ? `<span class="oseg">${opParts.map((k) => part(k, tr(OP_PART_LABELS[k]))).join("")}</span>` : ""}
      ${fixedOnce ? "" : `<span class="oseg">${modeSeg("once", tr("once"))}${modeSeg("keep", tr("keep up"))}${op ? "" : modeSeg("gain", tr("when stronger"))}</span>`}
      ${fixedOnce || mode !== "keep" ? "" : `<input type="number" class="sf-lead" data-apl-lead="${i}" min="0" max="60" step="0.5" value="${lead}">`}
      <button class="ghost-btn small" data-apl-up="${i}"${i === 0 ? " disabled" : ""}>↑</button>
      <button class="ghost-btn small" data-apl-down="${i}"${i === rules.length - 1 ? " disabled" : ""}>↓</button>
      <button class="ghost-btn small" data-apl-del="${i}">×</button></div>`;
  }).join("");
  const adds = aplCandidates(w);
  const frame = shownResult && shownResult.r && shownResult.r.frame;
  const pct = (x) => `${Math.round(x * 100)}%`;

  host.innerHTML = `<div class="sb-h">${escHtml(tr("What the frame does"))}</div>`
    + (o ? (o.school
      ? `<div class="sb-empty">${escHtml(o.school.name)}${o.preset ? ` · ${escHtml(o.preset.name)}` : ""}</div>${nodeRows}`
      : "") : `<div class="sb-empty">${escHtml(tr("no Warframe holds this weapon"))}</div>`)
    + arcaneRows()
    + `<div class="sf-plan"><div class="sb-h">${escHtml(tr("Planned actions"))}</div>`
    + (ruleRows || `<div class="sb-empty">${escHtml(tr("none — only always-on passives apply"))}</div>`)
    + (adds.length
      ? `<div class="sf-add">${adds.map((c) => `<button class="ghost-btn small" data-apl-add="${escHtml(c.key)}">+ ${escHtml(c.label)}</button>`).join(" ")}</div>`
      : "") + "</div>"
    + (frame ? `<div class="sb-empty">${escHtml(tr("last run"))}: ${escHtml(tr("Ability Strength"))} ${pct(frame.ability_strength)}${
        frame.summon_strength != null ? ` · ${escHtml(tr("summoned at"))} ${pct(frame.summon_strength)}` : ""}</div>` : "");

  // THE PLANNED ACTIONS ARE THE SCENARIO'S, so an official one makes them a
  // read-only region.
  if (locked) {
    lockReadOnly(host.querySelector(".sf-plan"), true, scenarioBarCfg);
    host.querySelectorAll("[data-node][data-s], [data-arc-vigor]").forEach((el) => lockReadOnly(el, true, scenarioBarCfg));
  }
  const redraw = () => { markScenarioDirty(); renderSim(); };
  // THROUGH THE DOOR: which state may be set, and by whom, is decided there.
  host.querySelectorAll("[data-node][data-s]").forEach((el) => el.addEventListener("click", () => {
    const n = nodes.find((x) => x.id === el.dataset.node);
    if (!n || el.classList.contains("dis") || nodeState(o, n) === el.dataset.s) return;
    wfsim.do("simulator.node.simulate", { node: n.id, simulated: el.dataset.s === "sim" });
  }));
  host.querySelectorAll("[data-apl-add]").forEach((el) => el.addEventListener("click", () => {
    const c = adds.find((x) => x.key === el.dataset.aplAdd);
    if (!c) return;
    // THE OPERATOR ACTS FIRST, so the casts after it snapshot what it earned.
    sim.apl = c.key === "sling" ? [c.rule, ...aplRules()] : [...aplRules(), c.rule];
    redraw();
  }));
  host.querySelectorAll("[data-apl-del]").forEach((el) => el.addEventListener("click", () => {
    sim.apl = aplRules().filter((_, i) => i !== Number(el.dataset.aplDel));
    redraw();
  }));
  const move = (i, by) => {
    const r = aplRules().slice();
    const j = i + by;
    if (j < 0 || j >= r.length) return;
    [r[i], r[j]] = [r[j], r[i]];
    sim.apl = r;
    redraw();
  };
  host.querySelectorAll("[data-apl-up]").forEach((el) => el.addEventListener("click", () => move(Number(el.dataset.aplUp), -1)));
  host.querySelectorAll("[data-apl-down]").forEach((el) => el.addEventListener("click", () => move(Number(el.dataset.aplDown), 1)));
  host.querySelectorAll("[data-apl-lead]").forEach((el) => el.addEventListener("change", () => {
    const r = aplRules()[Number(el.dataset.aplLead)];
    if (r) { setAplWhen(r, "keep", Number(el.value) || 0); redraw(); }
  }));
  host.querySelectorAll("[data-apl-mode]").forEach((el) => el.addEventListener("click", () => {
    const r = aplRules()[Number(el.dataset.aplMode)];
    if (r && !el.classList.contains("dis") && el.dataset.s !== aplMode(r)) { setAplWhen(r, el.dataset.s, 0); redraw(); }
  }));
  host.querySelectorAll("[data-apl-part]").forEach((el) => el.addEventListener("click", () => {
    const r = aplOpRule();
    if (!r || el.classList.contains("dis")) return;
    const k = el.dataset.aplPart;
    setOpPart(k, !r.action[k]);
    redraw();
  }));
  host.querySelectorAll("[data-arc-stacks]").forEach((el) => el.addEventListener("change", () => {
    setArcaneStacks(el.dataset.arcStacks, Math.max(0, Math.round(Number(el.value) || 0)));
  }));
  host.querySelectorAll("[data-arc-full]").forEach((el) => el.addEventListener("click", () => {
    setArcaneStacks(el.dataset.arcFull, Number(el.dataset.max) || 0);
  }));
  host.querySelectorAll("[data-arc-vigor]").forEach((el) => el.addEventListener("click", () => {
    setOpPart("ability", true);
    redraw();
  }));
}
