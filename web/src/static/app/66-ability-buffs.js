// ---- WARFRAME ABILITY BUFFS (scenario section 3) ------------------------
//
// ABILITY STRENGTH IS PER BUFF WHEN TYPED, ELSE THE FIGHT'S, ELSE THE WIELDER'S:
// each added buff row may carry its own `strength` (e.g. 100% Roar alongside
// 200% Toxic Lash), falling back to `sim.ability_strength` and then the linked
// Warframe build's Ability Strength.
//
// It is the SCENARIO's, not the build's: a thing done TO this weapon for a
// while. That is what puts it in section 3 beside the wielder, what carries it
// into the optimizer read-only, and what keeps it off the board — a board row
// is a statement about the weapon, and no ruler casts Roar.
const wfAbilities = () => (META && META.abilities) || [];
// DE'S OWN NAME for the ability, never a translation of ours (the house rule).
// The FRAME keeps its English name because DE's Chinese client does too.
const wfName = (a) => I18N?.abilities?.[a.id] || I18N?.warframe_abilities?.[a.id] || a.name;

/// THE WIELDER'S OWN ABILITY STRENGTH, as the server resolved it on the last
/// panel (`panelWielder`) — the same resolve the fight makes.
const wielderStrength = () => {
  const f = typeof tennoFloor === "function" ? tennoFloor() : null;
  return f && typeof f.ability_strength === "number" ? f.ability_strength : 1;
};
/// The default strength a scenario runs at when a buff row leaves its own blank.
const simStrengthOf = (s = sim) =>
  s && typeof s.ability_strength === "number" ? s.ability_strength : wielderStrength();
const simStrength = () => simStrengthOf(sim);

/// The strength a single buff row runs at: its own typed `strength`, else the fight's.
const wfEntryStrength = (p, s = sim) =>
  p && typeof p.strength === "number" ? p.strength : simStrengthOf(s);

// The strength-scaled value for a specific buff row. Linear, matching
// `data::abilities::at_strength`. Abilities with `scales_with_strength: false`
// (such as Energized Munitions' flat 75% ammo efficiency) stay unscaled.
const wfEntryValue = (a, p = null, s = sim) =>
  Math.min(a.kind === "takedown" ? 1 : Infinity, a.value * (a.scales_with_strength === false ? 1 : wfEntryStrength(p, s)));

const wfEntryElement = (a, p = null) => (p && p.element) || a.element;

const wfAmmoRank = (p) => (p === "max" ? 3 : p === "medium" ? 2 : p === "low" ? 1 : 0);

// WHICH ADDED ROWS ARE ACTUALLY RUNNING. Within one `family`, multiple instances
// never stack in-game — only the single entry with the highest resolved value
// takes effect (ties keep the first row in list order, matching
// `engine::data::abilities::resolve`). Elemental Ammo buffs also share a single
// prioritized slot (`Max > Medium > Low`), so pure Elemental Ammo rows overridden
// by a higher-priority Elemental Ammo row stand down while multi-grant rows such
// as Demonium Rune retain their independent Fire Rate bonus.
function wfRunningState(s = sim) {
  const best = new Map();
  const list = (s && s.abilities) || [];
  list.forEach((p, idx) => {
    const def = wfAbilities().find((a) => a.id === p.id);
    if (!def) return;
    const val = wfEntryValue(def, p, s);
    const cur = best.get(def.family);
    if (!cur || val > cur.val) best.set(def.family, { idx, val, def, pick: p });
  });
  const familyWinners = [...best.values()].sort((a, b) => a.idx - b.idx);
  let bestAmmo = null;
  for (const e of familyWinners) {
    const rank = wfAmmoRank(e.def.elemental_ammo_priority);
    if (!rank) continue;
    if (!bestAmmo || rank > bestAmmo.rank || (rank === bestAmmo.rank && e.val > bestAmmo.val + 1e-9)) {
      bestAmmo = { idx: e.idx, rank, val: e.val };
    }
  }
  const overriddenAmmoIndices = new Set();
  for (const e of familyWinners) {
    const rank = wfAmmoRank(e.def.elemental_ammo_priority);
    if (rank && bestAmmo && e.idx !== bestAmmo.idx && ((e.def.grants || []).length <= 1)) {
      overriddenAmmoIndices.add(e.idx);
    }
  }
  const entries = familyWinners.filter((e) => !overriddenAmmoIndices.has(e.idx));
  const winningIndices = new Set(entries.map((e) => e.idx));
  const maxByFamily = new Map(familyWinners.map((e) => [e.def.family, e.val]));
  return { entries, winningIndices, maxByFamily, overriddenAmmoIndices };
}

function wfRunning(s = sim) {
  return new Set(wfRunningState(s).entries.map((e) => e.def.id));
}

function wfPick(id, s = sim) {
  const win = wfRunningState(s).entries.find((e) => e.def.id === id);
  if (win) return win.pick;
  return ((s && s.abilities) || []).find((a) => a.id === id);
}

const wfValue = (a) => wfEntryValue(a, wfPick(a.id));
const wfElement = (a) => wfEntryElement(a, wfPick(a.id));
// `DT` is the one place a damage type is named, and it reads the locale:
// reaching into META instead prints `corrosive` on a Chinese page.
const wfElementName = (id) => DT(id);

function wfGrantLabel(g, a, p = null, s = sim) {
  const mult = a.scales_with_strength === false ? 1 : wfEntryStrength(p, s);
  const gv = g.value * mult;
  if (g.kind === "final_crit_damage") return `+${Math.round(gv * 100) / 100}x`;
  const pct = Math.round(gv * 1000) / 10;
  if (g.kind === "add_element" || g.kind === "extra_hit") {
    const el = g.element === "selectable" || !g.element ? wfEntryElement(a, p) : g.element;
    return `+${pct}% ${wfElementName(el)}`;
  }
  if (g.kind === "fire_rate") return `+${pct}% ${tr("Fire Rate")}`;
  if (g.kind === "takedown") return Math.min(100, pct) + "%";
  if (g.kind === "multishot") return `+${pct}% ${tr("Multishot")}`;
  return `+${pct}%`;
}

function wfEntryValueLabel(a, p = null, s = sim) {
  if ((a.grants || []).length > 1) {
    return a.grants.map((g) => wfGrantLabel(g, a, p, s)).join(" · ");
  }
  const v = wfEntryValue(a, p, s);
  // A MULTIPLIER, written the way the card writes it ("+3x"), never as a percent.
  if (a.kind === "final_crit_damage") return `+${Math.round(v * 100) / 100}x`;
  const pct = Math.round(v * 1000) / 10;
  if (a.kind === "weakpoint_damage") return `+${pct}% ${tr("Weak Point Damage")}`;
  if (a.kind === "add_element" || a.kind === "extra_hit") {
    return `+${pct}% ${wfElementName(wfEntryElement(a, p))}`;
  }
  return `+${pct}%`;
}

function wfValueLabel(a) {
  return wfEntryValueLabel(a, wfPick(a.id));
}

// …and WHERE it lands, which is the half a number cannot say. Two buffs both
// reading "+50%" are worth different amounts on a DoT weapon, and this line is
// the difference.
function wfEffectLine(a) {
  if (a.kind === "weakpoint_damage") {
    return tr("Adds to Weak Point Damage from mods against scanned enemies. Normal body hits are unchanged.");
  }
  if (a.kind === "faction_damage") {
    return tr("faction damage — the bracket a Bane mod is in, so a status tick takes it twice");
  }
  if (a.kind === "final_crit_damage") {
    return tr("critical damage added flat to the finished multiplier, after the mods and before the crit tier — the same +x on every weapon, so it is worth more the lower the weapon's own crit damage");
  }
  if (a.kind === "final_damage") {
    return tr("damage on its own multiplier — applied once, to the hit and to the status alike");
  }
  // AN EXTRA HIT IS NOT A MULTIPLIER, and the line has to say so or the card
  // reads as "+26% damage" — which is not what it is worth. It is a second
  // damage instance, so it takes the faction bonus and the headshot multiplier
  // a SECOND time, and 26% on the card is more like 40% on the number.
  if (a.kind === "extra_hit") {
    return tr("a second damage instance, not a multiplier — it takes faction damage and the headshot multiplier one more time than the hit it copies");
  }
  // NOT A DAMAGE BRACKET AT ALL. What it buys is reloads not taken, so on a
  // weapon that never reloads it is worth nothing and the line has to say
  // where to look instead of implying a damage number.
  if (a.kind === "ammo_efficiency") {
    return tr("ammo efficiency — it does not touch damage: it divides what a shot costs the magazine, so what it buys is reloads not taken. Multiplicative with other ammo-efficiency sources");
  }
  // NOT A DAMAGE BRACKET EITHER, and worth saying where it lands: it buys
  // swings, so on a weapon whose fight is not rate-bound it is worth less than
  // the percentage reads.
  if (a.kind === "fire_rate") {
    return tr("attack speed, in the same sum a fire-rate mod is in — it buys attacks rather than damage, so what it is worth is whatever more attacks are worth in this fight");
  }
  if (a.kind === "takedown") {
    return tr("Health and shield damage shared with each linked enemy. Repeated hits from the same explosion count once.");
  }
  if (a.kind === "multishot") {
    return tr("multishot, in the same sum a multishot mod is in — adds extra projectiles per shot (or damage on fixed-volley firearms), doubled on Corecracker");
  }
  return tr("added on top and NOT combined with the weapon's own elements");
}

function renderWfBuffs(host, readonly) {
  const box = $(host);
  if (!box) return;
  const list = wfAbilities();
  if (!list.length) { box.innerHTML = ""; return; }
  const picks = sim.abilities || [];
  const state = wfRunningState(sim);
  const typed = typeof sim.ability_strength === "number";
  const strength = typed ? Math.round(sim.ability_strength * 100) : "";
  const own = Math.round(wielderStrength() * 100);
  const defStr = Math.round(simStrength() * 100);
  // THE TARGET GETS A SAY. A Demolisher pulses every 5 s and dispels every
  // Warframe ability in range — so against one, nothing added here is up, and
  // the sim scores it that way.
  const nulled = (allEnemies().find((e) => e.id === sim.enemy) || {}).nullifies_abilities;
  const optionItems = list.map((x) => ({
    value: x.id,
    label: wfName(x),
    hint: `${tr(x.frame)} · ${wfEntryValueLabel(x, null)}`,
  }));
  const rows = picks.map((p, i) => {
    const a = list.find((x) => x.id === p.id);
    if (!a) return "";
    const winning = state.winningIndices.has(i);
    const dead = !winning;
    const val = wfEntryValue(a, p);
    const maxVal = state.maxByFamily.get(a.family) ?? val;
    const deadMsg = state.overriddenAmmoIndices && state.overriddenAmmoIndices.has(i)
      ? tr("a higher-priority Elemental Ammo buff is running — weapons hold only one Elemental Ammo slot")
      : val < maxVal - 1e-9
        ? tr("a stronger buff of the same kind is running — this one adds nothing")
        : tr("same buff already running — multiple instances of the same kind do not stack");
    const rowStr = typeof p.strength === "number" ? Math.round(p.strength * 100) : "";
    return `<div class="wfb on${(dead || nulled) ? " dead" : ""}" data-wfrow="${i}" data-wfid-val="${escHtml(a.id)}">
      <div class="wfb-top">
        ${ddButton(`wfpick-${host}-${i}`, {
          value: a.id,
          search: true,
          data: { wfid: String(i) },
          disabled: !!readonly,
          items: optionItems,
        })}
        <span class="wfb-n" hidden>${escHtml(wfName(a))}</span>
        <span class="wfb-f">${escHtml(tr(a.frame))}</span>
        ${a.scales_with_strength !== false
          ? `<label class="wfb-str" title="${escHtml(tr("per-buff Ability Strength % — leave empty to use the fight's Ability Strength"))}">${escHtml(tr("Ability Strength %"))}
               <input type="number" min="0" max="1000" step="1" value="${rowStr}" placeholder="${defStr}" data-wfstr="${i}"${readonly ? " disabled" : ""}></label>`
          : `<span class="wfb-str wfb-mute" title="${escHtml(tr("this buff does not scale with Ability Strength"))}">${escHtml(tr("fixed"))}</span>`}
        ${(a.elements || []).length
          ? `<label class="wfb-el" title="${escHtml(tr("this ability lets you pick the element — the gear wheel in game"))}">${
              escHtml(tr("element"))} ${ddButton(`wfel-${host}-${i}`, {
              value: wfEntryElement(a, p),
              items: a.elements.map((e) => ({ value: e, label: wfElementName(e) })),
              data: { wfel: String(i) },
              disabled: !!readonly,
            })}</label>`
          : ""}
        <div class="wfb-v">${escHtml(wfEntryValueLabel(a, p))}</div>
        <button type="button" class="ghost-btn small wfb-drop" data-wfdrop="${i}" title="${escHtml(tr("Remove"))}"${readonly ? " disabled" : ""}>&#10005;</button>
      </div>
      <div class="wfb-e">${escHtml(wfEffectLine(a))}</div>
      <div class="wfb-u">${notModeledLines(a).join("")}</div>
      ${dead ? `<div class="wfb-dead">${escHtml(deadMsg)}</div>` : ""}
      ${nulled ? `<div class="wfb-dead">${escHtml(tr("this target dispels it — nothing ticked here is running against it"))}</div>` : ""}
      ${a.url ? `<a class="wfb-w" href="${escHtml(a.url)}" target="_blank" rel="noopener">${escHtml(tr("wiki"))} ↗</a>` : ""}
    </div>`;
  }).join("");
  const sub = $(host === "sim-wfbuffs" ? "wfbuff-sub" : "");
  if (sub) {
    sub.textContent = nulled
      ? tr("none — this target dispels them")
      : state.winningIndices.size
        ? `${state.winningIndices.size} ${tr("running")}`
        : tr("none — the weapon on its own");
  }
  box.innerHTML =
    `<div class="wfb-head">
       <label title="${escHtml(tr("empty is your Warframe build's own Ability Strength; a number here overrides it for this fight — every value below is this times the wiki's max-rank number"))}">${escHtml(tr("Ability Strength %"))}
         <input type="number" id="${host}-str" min="0" max="1000" step="1" value="${strength}" placeholder="${own}"${readonly ? " disabled" : ""}></label>
       <span class="sb-empty wfb-src">${escHtml(typed ? tr("typed for this fight") : tr("from the Warframe build"))}</span>
       <span class="wfb-early">${escHtml(tr("what the fight hands this weapon — a squadmate's Roar, your own frame's, an arcane or a companion's precept — assumed up while ticked. WHEN an ability is cast is the action priority list's question and not this block's"))}</span>
     </div>
     ${nulled ? `<div class="wfb-null">${escHtml(
        tr("this target nullifies Warframe abilities — it pulses every 5 seconds and dispels everything in range, so none of these are running and the sim scores it that way"))}</div>` : ""}
     <div class="wfb-list">${rows || `<div class="sq-none">${escHtml(tr("none — the weapon on its own"))}</div>`}</div>
     <div class="sq-add wfb-add">${ddButton(`wfadd-${host}`, {
       value: "",
       placeholder: `+ ${tr("add a buff")}`,
       search: true,
       data: { wfadd: "1" },
       disabled: !!readonly,
       items: optionItems,
     })}</div>`;
  if (readonly) {
    box.querySelectorAll("button,input").forEach((el) => {
      el.disabled = true;
      el.title = tr("edit this in the Simulator");
    });
    return;
  }
  const touched = () => { markScenarioDirty(); renderSim(); };
  const idxOf = (el, k) => {
    const i = Number(el.dataset[k]);
    return Number.isFinite(i) ? i : -1;
  };
  const str = $(`${host}-str`);
  if (str) str.addEventListener("change", () => {
    setAbilityStrength(str.value.trim() === "" ? null : Number(str.value) || 0);
    touched();
  });
  box.querySelectorAll("[data-wfadd]").forEach((el) => el.addEventListener("change", () => {
    if (!el.value) return;
    addWfAbility(el.value);
    touched();
  }));
  box.querySelectorAll("[data-wfid]").forEach((el) => el.addEventListener("change", () => {
    const i = idxOf(el, "wfid");
    if (i >= 0 && el.value) { updateWfAbilityAt(i, { id: el.value }); touched(); }
  }));
  box.querySelectorAll("[data-wfstr]").forEach((el) => el.addEventListener("change", () => {
    const i = idxOf(el, "wfstr");
    if (i >= 0) {
      updateWfAbilityAt(i, { strengthPercent: el.value.trim() === "" ? null : Number(el.value) || 0 });
      touched();
    }
  }));
  box.querySelectorAll("[data-wfel]").forEach((el) => el.addEventListener("change", () => {
    const i = idxOf(el, "wfel");
    if (i >= 0) { updateWfAbilityAt(i, { element: el.value }); touched(); }
  }));
  box.querySelectorAll("[data-wfdrop]").forEach((el) => el.addEventListener("click", () => {
    const i = idxOf(el, "wfdrop");
    if (i >= 0) { removeWfAbilityAt(i); touched(); }
  }));
}

/// The fight's Ability Strength, typed in percent as the arsenal shows it —
/// null hands it back to the wielder's build.
function setAbilityStrength(percent) {
  sim.ability_strength = percent == null ? null : Math.max(0, percent) / 100;
}

/// Append a new Warframe ability buff row to the scenario (allowing multiple
/// rows, each with its own optional `strength` and `element`).
function addWfAbility(id, strengthPercent = null, element = null) {
  const def = wfAbilities().find((a) => a.id === id);
  if (!def) return null;
  const el = element || (def.elements || [])[0] || null;
  const row = { id, secs: null };
  if (el) row.element = el;
  if (def.scales_with_strength !== false && strengthPercent != null && strengthPercent !== "") {
    const n = Number(strengthPercent);
    if (Number.isFinite(n)) row.strength = Math.max(0, n) / 100;
  }
  sim.abilities = [...(sim.abilities || []), row];
  return row;
}

/// Edit an existing Warframe ability buff row in place by index.
function updateWfAbilityAt(index, patch) {
  const list = [...(sim.abilities || [])];
  const cur = list[index];
  if (!cur) return;
  const next = { ...cur };
  if (patch.id && patch.id !== cur.id) {
    const def = wfAbilities().find((a) => a.id === patch.id);
    if (!def) return;
    next.id = patch.id;
    const els = def.elements || [];
    if (els.length) {
      if (!els.includes(next.element)) next.element = els[0];
    } else {
      delete next.element;
    }
    if (def.scales_with_strength === false) delete next.strength;
  }
  if ("element" in patch) {
    if (patch.element) next.element = patch.element;
    else delete next.element;
  }
  if ("strengthPercent" in patch) {
    const def = wfAbilities().find((a) => a.id === next.id);
    if (!def || def.scales_with_strength === false || patch.strengthPercent == null || patch.strengthPercent === "") {
      delete next.strength;
    } else {
      const n = Number(patch.strengthPercent);
      next.strength = Math.max(0, Number.isFinite(n) ? n : 0) / 100;
    }
  }
  list[index] = next;
  sim.abilities = list;
}

/// Remove a Warframe ability buff row by index.
function removeWfAbilityAt(index) {
  sim.abilities = (sim.abilities || []).filter((_, i) => i !== index);
}

/// Set or clear an ability buff by id (updating an existing row in place or
/// appending one when absent; `on: false` removes all rows with that `id`).
function setWfAbility(id, on, element, strengthPercent) {
  const idx = (sim.abilities || []).findIndex((a) => a.id === id);
  if (!on) {
    sim.abilities = (sim.abilities || []).filter((a) => a.id !== id);
    return;
  }
  if (idx >= 0) {
    const patch = {};
    if (element !== undefined) patch.element = element;
    if (strengthPercent !== undefined) patch.strengthPercent = strengthPercent;
    updateWfAbilityAt(idx, patch);
    return;
  }
  addWfAbility(id, strengthPercent, element);
}

/// THE RUN COUNT, on its own — the page's, not the fight's.
///
/// GLOBAL, and it stays put: switching weapons, switching fights and opening an
/// OFFICIAL ruler all leave it alone, because how long you are willing to wait
/// is not one of a board fight's terms. The METRIC is the opposite and sits in
/// the block above — KPM is a term of the scenario, so a ruler pins it.
/// THE BUILDER'S STEP NUMBERS, recomputed from what is on screen.
///
/// A block whose axis this weapon does not have is hidden, and the visible ones
/// are then 1..n in document order. Only badges that are already a NUMBER are
/// touched: `Σ`, `≡` and `▶` mark panels that are not steps in the build and
/// say so by not being counted.
/// The BUILDER's blocks, in document order — DERIVED, never listed.
///
/// A list of ids is the right answer to the wrong question: `.config-page` also
/// holds the Sim, Rivens, Enemies and Optimizer pages, so a sweep over `.block`
/// renumbers the Rivens editor as step 5 of building a gun. What needs saying
/// is which MODULE a block belongs to, and once every block says it
/// (`data-module`) this, the CSS and the official-build lock are one query —
/// where four hand lists left the Parts block out of all of them.
const builderBlocks = () => [...document.querySelectorAll('[data-module="builder"]')];

/// …and of those, the ones that are a STEP rather than a read-out.
///
/// The badge already says which, and `renumberBlocks` already reads it: a step
/// carries a NUMBER, while `Σ`, `≡` and `▶` mark panels that only report. So
/// the lock derives from the same fact the numbering does, instead of naming
/// four blocks and going stale on the fifth.
const builderSteps = () => builderBlocks().filter((b) => {
  const n = b.querySelector(".bh .n");
  return !!n && /^\d+$/.test(n.textContent.trim());
});

function renumberBlocks() {
  let n = 0;
  // THE STEPS, not every builder block — see `builderSteps`. The doc above has
  // always said "only badges that are already a NUMBER are touched", and the
  // code never did: it was true because the LIST left the read-outs out. Derive
  // the list and the claim has to be implemented, which is how the Stats
  // panel's `Σ` came back as "5" the first time this was a query
  // (caught by check_valence, 2026-08-24).
  builderSteps().forEach((b) => {
    if (b.hidden) return;
    b.querySelector(".bh .n").textContent = String(++n);
  });
}

function renderSimRuns() {
  const box = $("sim-runs-block");
  if (!box) return;
  const board = boardSimRuns() != null;
  const note = board ? trF("Board standard: {n} runs. Your own setting is kept.", { n: simRuns() })
    : tr("yours, not the fight's — the boards score at 1,000");
  box.innerHTML =
    `<label title="${escHtml(board ? note : tr("how many times to replay this fight HERE. Not part of the scenario: it follows you across fights and weapons, and an official ruler does not pin it. The boards themselves are scored at 1,000 by the server whatever this says"))}">${
      escHtml(tr("Runs"))} <input type="number" id="sim-runs-input" min="1" max="20000" step="10" value="${simRuns()}"${board ? " disabled" : ""}></label>` +
    `<span class="sim-hint">${escHtml(note)}</span>`
    + `<label class="sim-review-auto"><input id="sim-board-review-auto" type="checkbox"${boardReviewEnabled() ? " checked" : ""}> ${escHtml(tr("Automatically review matching board scores"))}</label>`;
  $("sim-board-review-auto").onchange = event => localStorage.setItem("wfsim-board-review", event.target.checked ? "on" : "off");
  const el = $("sim-runs-input");
  el.addEventListener("change", () => {
    setSimRuns(el.value);
    el.value = String(simRuns());
  });
}

function renderSim() {
  if (!META) return;
  renderScenarioBar();
  if (modSuffix() !== "simulator") return;
  renderSimBuild();
  const enemies = allEnemies();
  const en = enemies.find((e) => e.id === sim.enemy) || enemies[0];
  renderScenarioFields({ target: "sim-target", technique: "sim-technique",
    limits: "sim-limits", extra: "sim-extra", run: "sim-run", squad: "sim-squad" });
  renderRoster();
  renderSimRuns();
  renderWfBuffs("sim-wfbuffs", false);
  // …AND THE OPTIMIZER'S FIGHT CARD, whenever the fight is redrawn.
  renderOptFight();
  $("sim-sub").textContent = "current build vs the enemy";
  renderSimBuffs();
  renderEnemyConditions();
  renderScenarioEditorView();
  lockOfficialScenario();
  renderBoardConsent();
  refreshBoardDoor();
  renderQuickCalc();
  renderStoredSimResult();
}

// ---- Triggered-effect restriction checklist & flat fast-filter toolbar ----

const BUFF_TRIGGER_NAME = {
  kill: "any kill",
  headshot_kill: "weak-point kills",
  melee_kill: "melee kills",
  airborne_kill: "airborne kills",
  cold_kill: "kills on targets with 3+ Cold stacks",
  hit: "any hit",
  crit: "critical hits",
  final_neutral_hit: "final neutral combo hits",
  plain_hit: "hits that neither crit nor proc",
  headshot: "weak-point hits",
  weakpoint_hit: "weak-point hits, counted per pellet",
  consecutive_headshot: "weak-point hits in a row",
  punch_through: "punch through into a second body",
  pierce_three_targets: "piercing three targets",
  reel_target: "reeling a target",
  five_head_pellets: "five weak-point pellets in one shot",
  status_applied: "a status landing",
  hit_enemy_with_status: "hitting a target that already carries a status",
  puncture_status: "a Puncture status landing",
  heat_status: "a Heat status landing",
  electricity_status: "an Electricity status landing",
  toxin_status: "a Toxin status landing",
  cold_status: "a Cold status landing",
  equip: "drawing the weapon",
  swap_consume_combo: "weapon swap consuming melee combo",
  reload_complete: "a completed reload",
  reload_from_empty: "reloads from empty",
  firing: "a round leaving the barrel",
  full_burst: "a burst landing whole",
  ability_cast: "casting an ability",
  roll: "rolling / dodging",
  bullet_jump_land: "landing from a Double or Bullet Jump",
};
const BUFF_GROUP_NAME = {
  kill: "killing", hit: "hitting", status: "status effects",
  equip: "equipping", reload: "reloading", firing: "firing",
  cast: "casting", movement: "movement",
};
const BUFF_LIFETIME_ORDER = ["timed", "magazine", "persistent", "instant"];
const BUFF_LIFETIME_NAME = {
  all: "All buff types",
  timed: "Timed decay",
  magazine: "Magazine / cycle",
  persistent: "Persistent",
  instant: "Instant effect",
};
const BUFF_LIFETIME_SHORT = {
  timed: "Timed",
  magazine: "Magazine-bound",
  persistent: "Persistent",
  instant: "Instant",
};
const BUFF_LIFETIME_HINT = {
  all: "Switch off every buff and triggered effect from the ticked triggers.",
  timed: "Finite duration or combo decay — expires during a long traversal without combat.",
  magazine: "No timer, cleared on reload, empty magazine, next shot, or critical discharge.",
  persistent: "No timer and survives normal reloads — stays stacked across rooms.",
  instant: "One-shot payload at the moment of the event (refill, instant reload, corpse blast).",
};
const BUFF_EFFECT_KIND_NAME = {
  mod: "Mod",
  arc: "Arcane",
  evo: "Evolution",
  wfarc: "Warframe Arcane",
  pas: "Passive",
};
const BUFF_EFFECT_KIND_ORDER = ["mod", "arc", "evo", "wfarc", "pas"];
const BUFF_SCOPE_TAG_LABEL = {
  rifle: "Rifle",
  shotgun: "Shotgun",
  pistol: "Pistol",
  melee: "Melee",
  sniper: "Sniper",
  bow: "Bow",
  archgun: "Archgun",
  primary: "Primary",
  secondary: "Secondary",
  kitgun: "Kitgun",
};
const EVO_ROMAN = ["", "I", "II", "III", "IV", "V"];

const buffLifetimes = () => (META && META.buff_lifetimes) || BUFF_LIFETIME_ORDER;
const triggeredEffects = () => (META && META.triggered_effects) || [];

let triggeredEffectMemo = null;
function triggeredEffectIndex() {
  const src = triggeredEffects();
  if (triggeredEffectMemo && triggeredEffectMemo.src === src && triggeredEffectMemo.i18n === I18N) return triggeredEffectMemo;
  const byId = new Map();
  const names = new Map();
  const metaOf = new Map();
  const modMap = new Map();
  for (const m of [...(META?.mods || []), ...Object.values(META?.mod_pools || {}).flat()]) {
    if (m && m.id && !modMap.has(m.id)) modMap.set(m.id, m);
  }
  const arcMap = new Map((META?.arcanes || []).map((a) => [a.id, a]));
  const evoMap = new Map();
  for (const w of META?.weapons || []) {
    for (const tier of w.evolutions || []) {
      for (const o of tier.options || []) if (o && o.id && !evoMap.has(o.id)) evoMap.set(o.id, o);
    }
  }
  const weaponMap = new Map((META?.weapons || []).map((w) => [w.id, w]));
  const formatWeaponList = (ids) => {
    const list = (ids || []).map((id) => weaponMap.get(id)?.name || prettify(id));
    const full = (ids || []).map((id) => {
      const w = weaponMap.get(id);
      return w ? [w.name, w.name_en, id].filter(Boolean).join(" ") : id;
    }).join(" ");
    if (!list.length) return { short: "", tip: "", full: "" };
    if (list.length <= 2) return { short: list.join(" / "), tip: list.join(" · "), full };
    return { short: `${list[0]} / ${list[1]} (+${list.length - 2})`, tip: list.join(" · "), full };
  };

  for (const e of src) {
    byId.set(e.id, e);
    let nm = e.source_name;
    let thumb = null;
    let owner = "";
    let ownerTip = "";
    let ownerSearch = "";
    let exclusive = false;
    const wl = formatWeaponList(e.weapons);

    if (e.kind === "mod") {
      const m = modMap.get(e.source_id);
      nm = (m && m.name) || e.source_name;
      thumb = IMG(m && m.image);
      if ((e.weapons || []).length) {
        owner = trF("{w} exclusive", { w: wl.short });
        ownerTip = wl.tip;
        ownerSearch = wl.full;
        exclusive = true;
      } else if (e.scope_tag) {
        owner = tr(BUFF_SCOPE_TAG_LABEL[e.scope_tag] || prettify(e.scope_tag));
      }
    } else if (e.kind === "arc") {
      const a = arcMap.get(e.source_id);
      nm = (a && a.name) || e.source_name;
      thumb = IMG(a && a.image);
      if ((e.weapons || []).length) {
        owner = trF("{w} exclusive", { w: wl.short });
        ownerTip = wl.tip;
        ownerSearch = wl.full;
        exclusive = true;
      } else if (e.scope_tag) {
        owner = tr(BUFF_SCOPE_TAG_LABEL[e.scope_tag] || prettify(e.scope_tag));
      }
    } else if (e.kind === "evo") {
      const o = evoMap.get(e.source_id);
      const rawName = (o && o.name) || e.source_name;
      nm = rawName === e.source_name ? tr(rawName) : rawName;
      const w0 = weaponMap.get((e.weapons || [])[0]);
      thumb = IMG((w0 && w0.image) || (o && o.icon));
      const tierStr = e.tier ? trF("Evo {r}", { r: EVO_ROMAN[e.tier] || e.tier }) : "";
      owner = [wl.short, tierStr].filter(Boolean).join(" · ");
      ownerTip = [wl.tip, tierStr].filter(Boolean).join(" · ");
      ownerSearch = wl.full;
      exclusive = true;
    } else if (e.kind === "wfarc") {
      const wa = typeof wfArcane === "function" ? wfArcane(e.source_id) : null;
      nm = (wa && wa.name)
        || (I18N && I18N.warframe_arcanes && I18N.warframe_arcanes[e.source_id])
        || tr(e.source_name);
      thumb = IMG((wa && wa.image) || (META?.assets?.warframe_arcanes || {})[e.source_id]);
      const slotNames = (e.slots || []).map((s) => tr(BUFF_SCOPE_TAG_LABEL[s] || prettify(s))).join(" / ");
      owner = slotNames ? trF("Warframe → {s}", { s: slotNames }) : "";
    } else if (e.kind === "pas") {
      nm = tr(e.source_name);
      if (e.scope_tag === "valkyr") {
        const vf = (META?.warframes || []).find((f) => f.id === "valkyr_prime" || f.id === "valkyr");
        thumb = IMG(vf && vf.image);
        owner = tr("Valkyr → Melee");
        ownerSearch = "valkyr";
        exclusive = true;
      } else if ((e.weapons || []).length > 4) {
        const w0 = weaponMap.get(e.weapons[0]);
        thumb = IMG(w0 && w0.image);
        owner = e.scope_tag === "sniper"
          ? trF("Sniper Rifles ({n})", { n: e.weapons.length })
          : `${wl.short}`;
        ownerTip = wl.tip;
        ownerSearch = wl.full;
      } else if ((e.weapons || []).length) {
        const w0 = weaponMap.get(e.weapons[0]);
        thumb = IMG(w0 && w0.image);
        owner = trF("{w} exclusive", { w: wl.short });
        ownerTip = wl.tip;
        ownerSearch = wl.full;
        exclusive = true;
      }
    }
    names.set(e.id, nm);
    metaOf.set(e.id, { thumb, owner, ownerTip: ownerTip || owner, ownerSearch, exclusive, weaponLead: wl.short });
  }
  triggeredEffectMemo = { src, i18n: I18N, byId, names, metaOf };
  return triggeredEffectMemo;
}
const triggeredEffectById = (id) => triggeredEffectIndex().byId.get(id) || null;
const triggeredEffectDisplayName = (e) => triggeredEffectIndex().names.get(e.id) || e.source_name;
const triggeredEffectMeta = (e) => triggeredEffectIndex().metaOf.get(e.id) || {};

function buffTriggerGroups() {
  const out = [];
  for (const t of (META && META.buff_triggers) || []) {
    const last = out[out.length - 1];
    if (last && last.id === t.group) last.ids.push(t.id);
    else out.push({ id: t.group, ids: [t.id] });
  }
  return out;
}

function deniedLifetimesOf(offSet, id) {
  const all = buffLifetimes();
  return offSet.has(id) ? all.slice() : all.filter((l) => offSet.has(`${id}:${l}`));
}
function triggerScopeState(offSet, id, scope = "all") {
  const all = buffLifetimes(), denied = deniedLifetimesOf(offSet, id);
  if (scope === "all") return { full: offSet.has(id) || denied.length === all.length, some: denied.length > 0 && denied.length < all.length, denied };
  return { full: denied.includes(scope), some: false, denied };
}

function isEffectIdDenied(offList, e) {
  if (!e) return false;
  const set = offList instanceof Set ? offList : new Set(offList || []);
  if (e.id && set.has("!" + e.id)) return false;
  if (e.id && set.has(e.id)) return true;
  if (!e.trigger) return false;
  return set.has(e.trigger) || (!!e.lifetime && set.has(`${e.trigger}:${e.lifetime}`));
}

const buffDenied = (b) => {
  const off = new Set(sim.buff_triggers_off || []);
  if (!off.size) return false;
  if (Array.isArray(b.effect_ids) && b.effect_ids.length) {
    return b.effect_ids.every((eid) => {
      const entry = triggeredEffectById(eid) || { id: eid, trigger: b.trigger, lifetime: b.lifetime };
      return isEffectIdDenied(off, entry);
    });
  }
  if (!b.trigger) return false;
  return off.has(b.trigger) || (!!b.lifetime && off.has(`${b.trigger}:${b.lifetime}`));
};

function currentEquippedEffectSources(w) {
  const modSet = new Set((slots || []).map((s) => (s && s.mod ? splitRank(s.mod)[0] : "")).filter(Boolean));
  const arcSet = new Set((arcanes || []).filter((a) => a && a !== "none").map((a) => splitRank(a)[0]));
  const evoSet = new Set(Object.values(evoSel || {}).filter(Boolean));
  const wfArcSet = new Set();
  if (typeof wielderBuild === "function" && typeof buildWielder !== "undefined" && buildWielder) {
    const b = wielderBuild(buildWielder);
    for (const a of (b && b.state && b.state.arcanes) || []) if (a && a.id) wfArcSet.add(a.id);
  }
  return { modSet, arcSet, evoSet, wfArcSet, frame: (typeof buildWielder !== "undefined" && buildWielder && buildWielder.frame) || "" };
}

function isTriggeredEffectUsableOn(e, w, weaponModSet, weaponArcSet) {
  if (!w || w.sentinel) return false;
  if (e.kind === "mod") return weaponModSet.has(e.source_id);
  if (e.kind === "arc") return weaponArcSet.has(e.source_id);
  if (e.kind === "evo") return (e.weapons || []).includes(w.id);
  const wSlot = w.weapon_type || w.slot;
  if (e.kind === "wfarc") return (e.slots || []).includes(wSlot);
  if (e.kind === "pas") return (e.weapons || []).includes(w.id) || (e.slots || []).includes(wSlot);
  return false;
}

function isTriggeredEffectEquipped(e, w, eq) {
  if (!w || w.sentinel) return false;
  if (e.kind === "mod") return eq.modSet.has(e.source_id);
  if (e.kind === "arc") return eq.arcSet.has(e.source_id);
  if (e.kind === "evo") return eq.evoSet.has(e.source_id);
  const wSlot = w.weapon_type || w.slot;
  if (e.kind === "wfarc") return (e.slots || []).includes(wSlot) && eq.wfArcSet.has(e.source_id);
  if (e.kind === "pas") {
    if (e.source_id === "valkyr_rage") return wSlot === "melee" && String(eq.frame).startsWith("valkyr");
    return (e.weapons || []).includes(w.id);
  }
  return false;
}

function canonicalizeBuffTriggersOff(rawSet) {
  const set = new Set(rawSet || []);
  const triggers = ((META && META.buff_triggers) || []).map((t) => t.id);
  const lifetimes = buffLifetimes();
  for (const id of triggers) {
    if (set.has(id)) lifetimes.forEach((l) => set.delete(`${id}:${l}`));
    else if (lifetimes.length && lifetimes.every((l) => set.has(`${id}:${l}`))) {
      lifetimes.forEach((l) => set.delete(`${id}:${l}`));
      set.add(id);
    }
  }
  const hasBroad = (e) => set.has(e.trigger) || set.has(`${e.trigger}:${e.lifetime}`);
  for (const e of triggeredEffects()) {
    if (hasBroad(e)) {
      set.delete(e.id);
    } else {
      set.delete("!" + e.id);
    }
  }
  const broadKnown = triggers.flatMap((id) => [id, ...lifetimes.map((l) => `${id}:${l}`)]);
  const efOrder = triggeredEffects().map((e) => e.id);
  const allowOrder = efOrder.map((id) => "!" + id);
  const knownSet = new Set([...broadKnown, ...efOrder, ...allowOrder]);
  return [
    ...broadKnown.filter((x) => set.has(x)),
    ...efOrder.filter((x) => set.has(x)),
    ...allowOrder.filter((x) => set.has(x)),
    ...[...set].filter((x) => !knownSet.has(x)),
  ];
}

function setBuffTriggersOff(set) {
  sim.buff_triggers_off = canonicalizeBuffTriggersOff(set);
  markScenarioDirty();
  renderSim();
}

function applyNamedEffectToggle(set, efId, deny) {
  const e = triggeredEffectById(efId);
  if (!e) {
    if (deny) set.add(efId); else set.delete(efId);
    return;
  }
  const broad = set.has(e.trigger) || set.has(`${e.trigger}:${e.lifetime}`);
  if (broad) {
    set.delete(efId);
    if (deny) set.delete("!" + efId);
    else set.add("!" + efId);
  } else {
    set.delete("!" + efId);
    if (deny) set.add(efId);
    else set.delete(efId);
  }
}

function toggleNamedEffect(efId, deny) {
  const set = new Set(sim.buff_triggers_off || []);
  applyNamedEffectToggle(set, efId, deny);
  setBuffTriggersOff(set);
}

function applyScopedTriggerToggle(set, id, on, scope = "all") {
  const lifetimes = buffLifetimes();
  const clearExceptions = (lifeFilter) => {
    for (const e of triggeredEffects()) {
      if (e.trigger === id && (!lifeFilter || e.lifetime === lifeFilter)) {
        set.delete(e.id);
        set.delete("!" + e.id);
      }
    }
  };
  if (scope === "all") {
    set.delete(id);
    lifetimes.forEach((l) => set.delete(`${id}:${l}`));
    clearExceptions(null);
    if (on) set.add(id);
    return;
  }
  const cur = new Set(deniedLifetimesOf(set, id));
  if (on) cur.add(scope); else cur.delete(scope);
  set.delete(id);
  lifetimes.forEach((l) => set.delete(`${id}:${l}`));
  clearExceptions(scope);
  if (cur.size === lifetimes.length) set.add(id);
  else lifetimes.forEach((l) => { if (cur.has(l)) set.add(`${id}:${l}`); });
}

function toggleBuffTrigger(id, on, scope = "all") {
  const set = new Set(sim.buff_triggers_off || []);
  applyScopedTriggerToggle(set, id, on, scope);
  setBuffTriggersOff(set);
}

function toggleBuffTriggerGroup(group, on, scope = "all") {
  const g = buffTriggerGroups().find((x) => x.id === group);
  if (!g) return;
  const set = new Set(sim.buff_triggers_off || []);
  g.ids.forEach((id) => applyScopedTriggerToggle(set, id, on, scope));
  setBuffTriggersOff(set);
}

const buffEffectFilter = {
  scope: "weapon", // "weapon" | "equipped" | "all" | "denied"
  q: "",
  kinds: new Set(),
  lifetimes: new Set(),
  triggers: new Set(),
};

function formatBuffOffToken(tok) {
  if (tok.startsWith("!ef:") || tok.startsWith("ef:")) {
    const allow = tok.startsWith("!");
    const id = allow ? tok.slice(1) : tok;
    const e = triggeredEffectById(id);
    if (!e) return tok;
    const nm = triggeredEffectDisplayName(e);
    const m = triggeredEffectMeta(e);
    const prefix = (e.kind === "evo" || e.kind === "pas") && m.weaponLead ? `${m.weaponLead} · ` : "";
    const idx = e.effect_total > 1 ? ` #${e.effect_index + 1}` : "";
    const full = `${prefix}${nm}${idx}`;
    return allow ? `${tr("Keep")}: ${full}` : full;
  }
  const [trig, life] = tok.split(":");
  const tName = tr(BUFF_TRIGGER_NAME[trig] || trig);
  return life ? `${tName} · ${tr(BUFF_LIFETIME_SHORT[life] || life)}` : tName;
}

function buffTriggerScopedPool(w, offSet) {
  const all = triggeredEffects();
  const weaponModSet = new Set((w && w.mods) || []);
  const weaponArcSet = new Set((w && w.arcanes) || []);
  const eq = currentEquippedEffectSources(w);
  const rows = all.map((e) => ({
    e,
    usable: isTriggeredEffectUsableOn(e, w, weaponModSet, weaponArcSet),
    equipped: isTriggeredEffectEquipped(e, w, eq),
    denied: isEffectIdDenied(offSet, e),
  }));
  const inScope = (r) => {
    if (buffEffectFilter.scope === "weapon") return r.usable;
    if (buffEffectFilter.scope === "equipped") return r.equipped;
    if (buffEffectFilter.scope === "denied") return r.denied;
    return true;
  };
  return { rows, scoped: rows.filter(inScope) };
}

function buffTriggerFilteredRows(scoped) {
  const q = buffEffectFilter.q.trim().toLocaleLowerCase();
  const out = scoped.filter(({ e }) => {
    if (buffEffectFilter.kinds.size && !buffEffectFilter.kinds.has(e.kind)) return false;
    if (buffEffectFilter.lifetimes.size && !buffEffectFilter.lifetimes.has(e.lifetime)) return false;
    if (buffEffectFilter.triggers.size && !buffEffectFilter.triggers.has(e.trigger)) return false;
    if (!q) return true;
    const nm = triggeredEffectDisplayName(e);
    const m = triggeredEffectMeta(e);
    const clause = tf(e.clause);
    const tName = tr(BUFF_TRIGGER_NAME[e.trigger] || e.trigger);
    const lName = tr(BUFF_LIFETIME_SHORT[e.lifetime] || e.lifetime);
    const hay = `${nm} ${e.source_name} ${e.source_id} ${m.owner || ""} ${m.ownerSearch || ""} ${clause} ${e.clause} ${tName} ${lName}`.toLocaleLowerCase();
    return hay.includes(q);
  });
  out.sort((a, b) => {
    if (a.equipped !== b.equipped) return a.equipped ? -1 : 1;
    if (a.usable !== b.usable) return a.usable ? -1 : 1;
    const ka = BUFF_EFFECT_KIND_ORDER.indexOf(a.e.kind), kb = BUFF_EFFECT_KIND_ORDER.indexOf(b.e.kind);
    if (ka !== kb) return ka - kb;
    const ma = triggeredEffectMeta(a.e), mb = triggeredEffectMeta(b.e);
    if (a.e.kind === "evo" || a.e.kind === "pas") {
      const wa = ma.weaponLead || "", wb = mb.weaponLead || "";
      if (wa !== wb) return wa.localeCompare(wb);
      const ta = a.e.tier || 0, tb = b.e.tier || 0;
      if (ta !== tb) return ta - tb;
    }
    const na = triggeredEffectDisplayName(a.e), nb = triggeredEffectDisplayName(b.e);
    if (na !== nb) return na.localeCompare(nb);
    return a.e.effect_index - b.e.effect_index;
  });
  return out;
}

function renderBuffEffectListInner(filtered, offList) {
  const ro = typeof officialScenarioActive === "function" && officialScenarioActive();
  const disAttr = ro ? " disabled" : "";
  const deniedInView = filtered.filter((r) => r.denied).length;
  const hasFacet = buffEffectFilter.lifetimes.size > 0 || buffEffectFilter.triggers.size > 0;
  const canBucket = hasFacet && !buffEffectFilter.q.trim() && !buffEffectFilter.kinds.size;
  const batchBar = `<div class="bev-batch">`
    + `<span class="bev-count">${escHtml(trF("Showing {n} effects ({d} blocked)", { n: filtered.length, d: deniedInView }))}</span>`
    + `<div class="bev-batch-btns">`
    + `<button type="button" class="ghost-btn small" data-bev-batch="off"${!filtered.length || deniedInView === filtered.length ? " disabled" : disAttr}>${escHtml(trF("Block shown ({n})", { n: filtered.length }))}</button>`
    + `<button type="button" class="ghost-btn small" data-bev-batch="on"${!deniedInView ? " disabled" : disAttr}>${escHtml(tr("Unblock shown"))}</button>`
    + (canBucket ? `<button type="button" class="ghost-btn small bev-bucket-btn" data-bev-batch="bucket"${disAttr} title="${escHtml(tr("Write a portable trigger × retention rule that applies across every weapon"))}">${escHtml(tr("Block selected trigger × retention rule"))}</button>` : "")
    + `</div></div>`;
  if (!filtered.length) {
    return batchBar + `<div class="bev-empty">${escHtml(tr("No triggered effects match the current filter."))}</div>`;
  }
  const rowsHtml = filtered.map(({ e, equipped, denied }) => {
    const nm = triggeredEffectDisplayName(e);
    const m = triggeredEffectMeta(e);
    const clause = tf(e.clause);
    const kindLabel = tr(BUFF_EFFECT_KIND_NAME[e.kind] || e.kind);
    const thumbHtml = m.thumb
      ? `<img class="bef-thumb" src="${escHtml(m.thumb)}" alt="" loading="lazy" width="28" height="28">`
      : `<span class="bef-thumb bef-thumb-empty" aria-hidden="true"></span>`;
    const ownerBadge = m.owner
      ? `<span class="bef-owner${m.exclusive ? " excl" : ""}" title="${escHtml(m.ownerTip || m.owner)}">${escHtml(m.owner)}</span>`
      : "";
    const idxBadge = e.effect_total > 1
      ? `<span class="bef-idx" title="${escHtml(trF("Effect {i} of {n} on this card", { i: e.effect_index + 1, n: e.effect_total }))}">${escHtml(trF("Effect #{i}", { i: e.effect_index + 1 }))}</span>`
      : "";
    const eqBadge = equipped ? `<span class="bef-eq">${escHtml(tr("equipped"))}</span>` : "";
    const trigBadge = `<span class="bef-trig">${escHtml(tr(BUFF_TRIGGER_NAME[e.trigger] || e.trigger))}</span>`;
    const dur = e.lifetime === "timed" && Number.isFinite(e.duration_seconds) && e.duration_seconds > 0
      ? ` · ${Number(e.duration_seconds.toFixed(1))}s` : "";
    const lifeBadge = `<small class="blife blife-${escHtml(e.lifetime)}" title="${escHtml(tr(BUFF_LIFETIME_HINT[e.lifetime] || ""))}">${escHtml(tr(BUFF_LIFETIME_SHORT[e.lifetime] || e.lifetime))}${escHtml(dur)}</small>`;
    const search = `${nm} ${e.source_name} ${m.owner || ""} ${m.ownerSearch || ""} ${clause} ${tr(BUFF_TRIGGER_NAME[e.trigger] || e.trigger)} ${tr(BUFF_LIFETIME_SHORT[e.lifetime] || e.lifetime)}`;
    return `<label class="bef-row${denied ? " on" : ""}${equipped ? " eq" : ""}" data-search="${escHtml(search)}">`
      + `<input type="checkbox" data-bef="${escHtml(e.id)}"${denied ? " checked" : ""}${disAttr}>`
      + thumbHtml
      + `<span class="bef-main">`
      + `<span class="bef-top"><span class="bef-title"><small class="bef-kind bef-kind-${escHtml(e.kind)}">${escHtml(kindLabel)}</small>${ownerBadge}<b>${escHtml(nm)}</b>${idxBadge}${eqBadge}</span>`
      + `<span class="bef-tags">${trigBadge}${lifeBadge}</span></span>`
      + `<span class="bef-clause">${escHtml(clause)}</span>`
      + `</span></label>`;
  }).join("");
  return batchBar + `<div class="bev-list">${rowsHtml}</div>`;
}

function buffTriggersField() {
  if (!META || !(META.buff_triggers || []).length) return "";
  const w = weaponInfo($("weapon") ? $("weapon").value : presetWeapon());
  const offList = sim.buff_triggers_off || [];
  const offSet = new Set(offList);
  const { rows, scoped } = buffTriggerScopedPool(w, offSet);
  for (const t of [...buffEffectFilter.triggers]) {
    if (!(META.buff_triggers || []).some((x) => x.id === t)) buffEffectFilter.triggers.delete(t);
  }
  const filtered = buffTriggerFilteredRows(scoped);
  const totalDenied = rows.filter((r) => r.denied).length;
  const weaponDenied = rows.filter((r) => r.usable && r.denied).length;
  const weaponCount = rows.filter((r) => r.usable).length;
  const equippedCount = rows.filter((r) => r.equipped).length;

  const chips = offList.slice(0, 24).map((tok) =>
    `<span class="bev-chip${tok.startsWith("!") ? " allow" : ""}"><span>${escHtml(formatBuffOffToken(tok))}</span>`
    + `<button type="button" data-bev-chip-rm="${escHtml(tok)}" aria-label="${escHtml(tr("remove"))}">×</button></span>`
  ).join("") + (offList.length > 24 ? `<span class="bev-chip-more">+${offList.length - 24}</span>` : "");

  const activeStrip = `<div class="bev-active">`
    + `<div class="bev-active-head"><span class="bev-active-sum">${
      totalDenied
        ? escHtml(trF("{n} triggered effects blocked ({w} on this weapon)", { n: totalDenied, w: weaponDenied }))
        : escHtml(tr("All triggered buffs and effects are active"))
    }</span>`
    + (offList.length ? `<button type="button" class="ghost-btn small" data-bev-clear>${escHtml(tr("Clear all blocks"))}</button>` : "")
    + `</div>`
    + (chips ? `<div class="bev-chips">${chips}</div>` : "")
    + `</div>`;

  const scopes = [
    ["weapon", tr("This weapon"), weaponCount],
    ["equipped", tr("Equipped"), equippedCount],
    ["all", tr("All effects"), rows.length],
    ["denied", tr("Blocked only"), totalDenied],
  ];
  const scopeHtml = scopes.map(([id, label, cnt]) =>
    `<button type="button" class="bev-fchip${buffEffectFilter.scope === id ? " on" : ""}" data-view-only data-bev-scope="${id}" aria-pressed="${buffEffectFilter.scope === id}">${escHtml(label)} <em>${cnt}</em></button>`
  ).join("");

  const kindCounts = new Map();
  const lifeCounts = new Map();
  const trigCounts = new Map();
  for (const { e } of scoped) {
    kindCounts.set(e.kind, (kindCounts.get(e.kind) || 0) + 1);
    lifeCounts.set(e.lifetime, (lifeCounts.get(e.lifetime) || 0) + 1);
    trigCounts.set(e.trigger, (trigCounts.get(e.trigger) || 0) + 1);
  }
  const kindHtml = BUFF_EFFECT_KIND_ORDER
    .filter((k) => (kindCounts.get(k) || 0) > 0 || buffEffectFilter.kinds.has(k))
    .map((k) => {
      const on = buffEffectFilter.kinds.has(k);
      const cnt = kindCounts.get(k) || 0;
      return `<button type="button" class="bev-fchip${on ? " on" : ""}" data-view-only data-bev-fkind="${escHtml(k)}" aria-pressed="${on}">${escHtml(tr(BUFF_EFFECT_KIND_NAME[k] || k))} <em>${cnt}</em></button>`;
    }).join("");
  const lifeHtml = buffLifetimes().map((life) => {
    const on = buffEffectFilter.lifetimes.has(life);
    const cnt = lifeCounts.get(life) || 0;
    return `<button type="button" class="bev-fchip bev-flife-${escHtml(life)}${on ? " on" : ""}" data-view-only data-bev-flife="${escHtml(life)}" aria-pressed="${on}" title="${escHtml(tr(BUFF_LIFETIME_HINT[life] || ""))}">${escHtml(tr(BUFF_LIFETIME_SHORT[life] || life))} <em>${cnt}</em></button>`;
  }).join("");

  const trigHtml = (META.buff_triggers || [])
    .filter((t) => (trigCounts.get(t.id) || 0) > 0 || buffEffectFilter.triggers.has(t.id))
    .map((t) => {
      const on = buffEffectFilter.triggers.has(t.id);
      const cnt = trigCounts.get(t.id) || 0;
      return `<button type="button" class="bev-fchip${on ? " on" : ""}" data-view-only data-bev-ftrig="${escHtml(t.id)}" aria-pressed="${on}">${escHtml(tr(BUFF_TRIGGER_NAME[t.id] || t.id))} <em>${cnt}</em></button>`;
    }).join("");

  const hasFilter = buffEffectFilter.q.trim() || buffEffectFilter.kinds.size || buffEffectFilter.lifetimes.size || buffEffectFilter.triggers.size;
  const toolbar = `<div class="bev-toolbar" data-view-only>`
    + `<div class="bev-frow bev-frow-top">`
    + `<input type="search" class="bev-q" data-view-only data-bev-q value="${escHtml(buffEffectFilter.q)}" placeholder="${escHtml(tr("Search card, weapon, or effect clause…"))}" aria-label="${escHtml(tr("Filter triggered effects"))}">`
    + `<div class="bev-scopes" role="group" aria-label="${escHtml(tr("Effect scope"))}">${scopeHtml}</div>`
    + (hasFilter ? `<button type="button" class="ghost-btn small" data-view-only data-bev-freset>${escHtml(tr("Reset filter"))}</button>` : "")
    + `</div>`
    + (kindHtml ? `<div class="bev-frow"><span class="bev-fk">${escHtml(tr("Source type"))}</span><div class="bev-fchips">${kindHtml}</div></div>` : "")
    + `<div class="bev-frow"><span class="bev-fk">${escHtml(tr("Retention class"))}</span><div class="bev-fchips">${lifeHtml}</div></div>`
    + (trigHtml ? `<div class="bev-frow"><span class="bev-fk">${escHtml(tr("Trigger condition"))}</span><div class="bev-fchips">${trigHtml}</div></div>` : "")
    + `</div>`;

  return `<div class="bev-h">${escHtml(tr("no buff is triggered by"))}</div>`
    + activeStrip
    + toolbar
    + `<div class="bev-list-body">${renderBuffEffectListInner(filtered, offList)}</div>`
    + `<div class="bev-why">${escHtml(tr(
      "the run still does all of these and the score still counts them — only the buffs they would trigger are off"))}</div>`;
}

function wireBuffTriggerControls(box, readonly = false) {
  if (!box) return;
  const host = box.querySelector(".scenario-trigger-rules");
  if (!host) return;
  const applyReadonly = () => {
    if (!readonly) return;
    host.querySelectorAll("[data-bef],[data-bev-batch],[data-bev-clear],[data-bev-chip-rm]").forEach((el) => {
      el.disabled = true;
      el.title = tr("edit this in the Simulator");
    });
  };
  const repaintHost = () => {
    host.innerHTML = buffTriggersField();
    wireBuffTriggerControls(box, readonly);
  };
  applyReadonly();

  const qInput = host.querySelector("[data-bev-q]");
  if (qInput) {
    qInput.addEventListener("input", () => {
      buffEffectFilter.q = qInput.value;
      const w = weaponInfo($("weapon") ? $("weapon").value : presetWeapon());
      const offList = sim.buff_triggers_off || [];
      const { scoped } = buffTriggerScopedPool(w, new Set(offList));
      const body = host.querySelector(".bev-list-body");
      if (body) {
        body.innerHTML = renderBuffEffectListInner(buffTriggerFilteredRows(scoped), offList);
        applyReadonly();
      }
    });
    qInput.addEventListener("keydown", (e) => {
      if (imeComposing(e)) return;
      if (e.key === "Escape" && qInput.value) {
        qInput.value = "";
        buffEffectFilter.q = "";
        repaintHost();
        const next = host.querySelector("[data-bev-q]");
        if (next) next.focus();
      }
    });
  }

  // Repainting replaces the search input but keeps this delegation host.
  host.onchange = (e) => {
    const cb = e.target.closest && e.target.closest("[data-bef]");
    if (!cb || readonly) return;
    toggleNamedEffect(cb.dataset.bef, cb.checked);
  };

  host.onclick = (e) => {
    const g = (sel) => e.target.closest && e.target.closest(sel);
    let el;
    if ((el = g("[data-bev-scope]"))) {
      buffEffectFilter.scope = el.dataset.bevScope;
      return repaintHost();
    }
    if ((el = g("[data-bev-fkind]"))) {
      const k = el.dataset.bevFkind;
      if (!buffEffectFilter.kinds.delete(k)) buffEffectFilter.kinds.add(k);
      return repaintHost();
    }
    if ((el = g("[data-bev-flife]"))) {
      const l = el.dataset.bevFlife;
      if (!buffEffectFilter.lifetimes.delete(l)) buffEffectFilter.lifetimes.add(l);
      return repaintHost();
    }
    if ((el = g("[data-bev-ftrig]"))) {
      const t = el.dataset.bevFtrig;
      if (!buffEffectFilter.triggers.delete(t)) buffEffectFilter.triggers.add(t);
      return repaintHost();
    }
    if (g("[data-bev-freset]")) {
      buffEffectFilter.q = "";
      buffEffectFilter.kinds.clear();
      buffEffectFilter.lifetimes.clear();
      buffEffectFilter.triggers.clear();
      return repaintHost();
    }
    if (readonly) return;
    if (g("[data-bev-clear]")) {
      return setBuffTriggersOff(new Set());
    }
    if ((el = g("[data-bev-chip-rm]"))) {
      const tok = el.dataset.bevChipRm;
      const set = new Set(sim.buff_triggers_off || []);
      set.delete(tok);
      return setBuffTriggersOff(set);
    }
    if ((el = g("[data-bev-batch]"))) {
      const action = el.dataset.bevBatch;
      const set = new Set(sim.buff_triggers_off || []);
      if (action === "bucket") {
        const trigs = buffEffectFilter.triggers.size
          ? [...buffEffectFilter.triggers]
          : (META.buff_triggers || []).map((t) => t.id);
        const lives = buffEffectFilter.lifetimes.size ? [...buffEffectFilter.lifetimes] : ["all"];
        for (const t of trigs) {
          for (const l of lives) applyScopedTriggerToggle(set, t, true, l);
        }
      } else {
        const deny = action === "off";
        const w = weaponInfo($("weapon") ? $("weapon").value : presetWeapon());
        const { scoped } = buffTriggerScopedPool(w, set);
        for (const { e: entry } of buffTriggerFilteredRows(scoped)) {
          applyNamedEffectToggle(set, entry.id, deny);
        }
      }
      return setBuffTriggersOff(set);
    }
  };
}

