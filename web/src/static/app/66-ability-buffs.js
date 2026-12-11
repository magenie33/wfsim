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
const wfName = (a) => ((I18N && I18N.abilities) || {})[a.id] || a.name;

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
  a.value * (a.scales_with_strength === false ? 1 : wfEntryStrength(p, s));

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

