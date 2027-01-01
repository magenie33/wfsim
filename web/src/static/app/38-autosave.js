// SPDX-License-Identifier: AGPL-3.0-or-later
// ---- Auto-save ---------------
// Edits persist in the current document. Applying a document only updates its editor.
let presetApplying = 0;
function whileApplying(fn) {
  presetApplying++;
  try {
    fn();
  } finally {
    presetApplying--;
  }
}

// Deferred editor refreshes may be flushed when switching documents. Document writes are synchronous.
const pendingSaves = new Map();
function deferSave(key, fn, ms) {
  dropSave(key);
  const run = () => { pendingSaves.delete(key); fn(); };
  const t = setTimeout(run, ms);
  pendingSaves.set(key, { t, run });
  return t;
}
function dropSave(key) {
  const p = pendingSaves.get(key);
  if (p) { clearTimeout(p.t); pendingSaves.delete(key); }
}
function flushPresetSaves() {
  for (const [key, p] of [...pendingSaves]) { clearTimeout(p.t); pendingSaves.delete(key); p.run(); }
}
// …AND BEFORE THE PAGE GOES: a tab closed inside the debounce kept nothing.
window.addEventListener("pagehide", () => flushPresetSaves());
/// TWO STATES ARE THE SAME STATE WHATEVER ORDER THEIR KEYS CAME IN.
///
/// `JSON.stringify` is key-ORDER sensitive, and the order is whatever order the
/// producer happened to assign in. `snapshotOpt()` and `blankOpt()` build the
/// identical object and spell it `…modes, evos…` and `…evos, modes…`, so a
/// plain stringify comparison of the two is false for every input — which made
/// the "is this still untouched" guard below always answer "touched" and gave a
/// search preset to anyone who so much as opened the optimizer tab.
const canon = (v) => {
  if (Array.isArray(v)) return v.map(canon);
  if (v && typeof v === "object") {
    return Object.fromEntries(Object.keys(v).sort().map((k) => [k, canon(v[k])]));
  }
  return v;
};
const sameState = (a, b) => JSON.stringify(canon(a)) === JSON.stringify(canon(b));

/// THE LIVE BUILD AS IT STANDS WITH NOTHING OWNED, recorded at the two moments
/// a blank is applied — the boot of a weapon nobody has built for, and the
/// delete of the last build.
///
/// It exists because `markPresetDirty` is NOT only an edit: `refreshPanel`
/// calls it, and `refreshPanel` runs from `renderMods`, `restoreState` and
/// `applyWeapon`. So with birth-on-edit, a render was enough to create a build
/// — and deleting your last one grew it straight back, on the re-render that
/// the delete itself caused.
///
/// It cannot be `sameState(snapshotState(), blankBuildState())`, which was the
/// first attempt: `blankBuildState()` is SPARSE — `slots: []`, `evoSel: {}`, no
/// mode, no valence, every one of them meaning "the weapon's own default" for
/// `restoreState` to fill in — while `snapshotState()` is the dense realized
/// state. They describe the same build and never compare equal.
///
/// So the blank is realized ONCE, through the same path every other state goes
/// through, and remembered. Derived rather than declared: an axis added
/// tomorrow is in the snapshot on the day it is added, and nobody has to be
/// told about this variable.
const pristineBuilds = new Map();
const notePristineBuild = () => pristineBuilds.set(presetWeapon(), JSON.stringify(canon(snapshotState())));
// The last realized editor state distinguishes an edit from a panel refresh.
let buildEditorState = null;
function snapshotBuildDocument() {
  return keepAbsent(BUILDS, activePreset, snapshotState());
}
function observeBuildState(state = snapshotBuildDocument()) {
  const entry = loadPresetList(BUILDS).find(p => p.id === activePreset);
  buildEditorState = { id: activePreset, weapon: presetWeapon(), value: JSON.stringify(canon(state)),
    stored: entry ? JSON.stringify(canon(entry.state)) : null, name: entry?.name };
}

function markPresetDirty() {
  refreshResultStatus();
  if (presetApplying || startEdit || !weaponEditorReady || officialBuildActive() || buildPreviewActive()) return;
  const weapon = presetWeapon(), id = activePreset;
  const state = snapshotBuildDocument(), value = JSON.stringify(canon(state));
  if (buildEditorState?.weapon === weapon && buildEditorState.id === id && buildEditorState.value === value) return;
  const ps = loadPresetList(BUILDS, weapon);
  let at = ps.findIndex(p => presetId(p) === id);
  const base = buildEditorState?.id === id && buildEditorState.weapon === weapon ? buildEditorState : null;
  const conflict = !!(id && base?.stored && (!ps[at] || JSON.stringify(canon(ps[at].state)) !== base.stored));
  if (id && at < 0 && !conflict) return;
  if (!id && (!pristineBuilds.has(weapon) || value === pristineBuilds.get(weapon))) return;
  if (at >= 0 && sameState(ps[at].state, state)) { observeBuildState(state); return; }
  if (conflict) at = -1;
  if (at >= 0 && deleteIfBlank(buildBarCfg(), ps[at].state, state)) { if (!buildSaveFailed) observeBuildState(state); return; }
  const entry = at >= 0 ? { ...ps[at], savedAt: Date.now(), state } : presetEntry(newPresetName(ps, BUILDS), state);
  if (conflict) {
    entry.name = tr("{name} (conflict)").replace("{name}", base.name || "");
    entry.cloud_sync = false;
  }
  if (at >= 0) ps[at] = entry; else ps.push(entry);
  if (!storePresetList(BUILDS, ps, weapon)) return;
  if (entry.id !== id) {
    const held = absentHolds.get(BUILDS);
    if (held?.entry === id) held.entry = entry.id;
    buildBarCfg().setActive(entry.id);
  }
  observeBuildState(state);
  if (entry.id !== id) renderPresetBar(); else renderBuildSaveStatus();
}

// A collection supplies its document rules; the edit commits against that identity immediately.
function savePresetEdit(cfg, state, create = true) {
  const id = cfg.active(), ps = cfg.load();
  const index = ps.findIndex(p => presetId(p) === id);
  if (index < 0) {
    if ((id && id !== DEFAULT_PRESET_ID) || !create || cfg.isBlank?.(state)) return;
    const entry = presetEntry(newPresetName(ps, cfg.domain), state);
    if (cfg.store([...ps, entry]) === false) return;
    cfg.setActive(entry.id); cfg.rerender();
    return;
  }
  if (sameState(ps[index].state, state) || deleteIfBlank(cfg, ps[index].state, state)) return;
  ps[index] = { ...ps[index], state, savedAt: Date.now() };
  cfg.store(ps);
}
let gainRefreshTimer = null;
// The scenario's own auto-save. Same contract as the build's — the editor IS
// the preset — but a different collection, because a build is tested against
// several fights and each of them is worth keeping.
/// Global scenario edits write the shared document, schedule its save and redraw.
/// The enemy's own legality rule is shared by field controls and the agent door.
function setScenarioFields(patch) {
  writeScenarioFields(patch);
  markScenarioDirty();
  renderSim();
}

/// WRITING A FIGHT FIELD IS ONE DECISION, shared by every field control and
/// the agent door — a copy per caller is how a door-set Tenno field once left
/// the panel resolving against the old player. A null DELETES the key: an
/// absent key is what the server reads as "unset", a null is not.
function writeScenarioFields(patch) {
  const previousMode = empowermentOf(sim);
  for (const [k, v] of Object.entries(patch)) {
    if (v === null) delete sim[k]; else sim[k] = v;
  }
  if ("squad_size" in patch || previousMode !== empowermentOf(sim)) {
    normalizeSquad(sim, !("squad_size" in patch));
  }
  applyEnemyLocks(sim, allEnemies().find(e => e.id === sim.enemy));
  // An explicit "yes, Eximus" cannot follow you onto a unit that has no Eximus
  // variant — the fight would be refused. Dropping it back to null hands the
  // new target its OWN default, which is the elite one wherever there is one.
  // An explicit "no" is legal everywhere and is kept.
  if ("enemy" in patch && sim.eximus === true) {
    const picked = allEnemies().find((e) => e.id === sim.enemy);
    if (!(picked && picked.can_be_eximus)) sim.eximus = null;
  }
  // A TENNO field changes what the BUILD is worth, not just what the fight
  // looks like — the panel resolves against the player, so it is asked again.
  if (Object.keys(patch).some((k) => TENNO_KEYS.includes(k))) refreshPanel();
}

function markScenarioDirty() {
  refreshResultStatus();
  if (presetApplying) return;
  if (activeScenario && !officialScenarioActive() && !(buildPreviewActive() && (simulationReport || optimizationReport)))
    savePresetEdit(scenarioBarCfg(), keepAbsent(SCENARIOS, activeScenario, snapshotScenario()), false);
  // Recalculate gains once the controls settle.
  clearTimeout(gainRefreshTimer);
  gainRefreshTimer = setTimeout(refreshGains, 450);
}

