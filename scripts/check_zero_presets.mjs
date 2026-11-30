/// THE THIRTY-SIXTH: YOU OWN NOTHING UNTIL YOU MAKE SOMETHING.
///
/// Opening a weapon must not write a blank "01" into storage, opening the
/// app must not write a "scenario 1", and opening the optimizer must not write
/// a "01" — or a reader who browsed forty weapons owns forty builds they
/// never made. That is invisible while a preset is listed only in the bar of
/// the weapon you are standing on, and stops being invisible the moment one
/// page lists everything you own, where the answer becomes "everything".
///
/// THE RULE THIS LOOKS LIKE IT BREAKS, AND DOES NOT: "the modules always have a
/// state, and 'no build' is not something the builder can show". Still true. It
/// conflated the LIVE state with the SAVED one — the builder opens on
/// `blankBuildState()` and the simulator on an official ruler, which is a
/// BUILTIN and never was in these lists.
///
/// THE SHARP ONE IS THE LAST PAIR. A search is born from `updateOptEstimate`,
/// which — unlike the build's marker — also runs on every RENDER, including the
/// first paint of a tab nobody has touched. So "the funnel ran" is not evidence
/// of an edit and the state has to be. Opening the optimizer must create
/// nothing; changing the scope must create exactly one.
import { openApp } from "./cdp.mjs";

const app = await openApp({ boot: 12000 });
const { evaluate, check } = app;

const counts = `({
  builds: loadPresetList('builder-builds').length,
  scenarios: loadPresetList('simulator-scenarios').length,
  searches: loadPresetList('optimizer').length,
})`;

const r = await evaluate(`(async () => {
  const sleep = (ms) => new Promise(r => setTimeout(r, ms));
  // WHAT THE OPEN ENTRY IS CALLED: the pointer holds its id.
  const nameOf = (d, id) => (id ? ((loadPresetList(d).find((p) => p.id === id) || {}).name || id) : id);
  localStorage.clear();
  history.pushState({}, '', '/weapons/Torid/builder'); route(); await sleep(3000);
  const fresh = Object.assign(${counts}, {
    active: nameOf('builder-builds', activePreset),
    bareWeapon: slots.every(s => !s.mod) && (arcanes || []).every(a => !a || a === 'none'),
    // The bar must SURVIVE an empty collection: it is the only deliberate way
    // to make one, and a collection you can only fill by accident is worse
    // than one that fills itself.
    addThere: !!document.querySelector('#preset-bar-builder-builds .pchip.add'),
    // …and the simulator still has a fight, because a ruler is a builtin.
    fightThere: !!sim && typeof sim.level === 'number',
    // THE BAR IS EMPTY, and says where the editor stands: on the default.
    chips: document.querySelectorAll('#preset-bar-builder-builds .pchip:not(.add):not(.share)').length,
    note: !!document.querySelector('#preset-bar-builder-builds .pnote'),
  });

  // BROWSING IS NOT OWNING.
  for (const w of ['Braton', 'Lex', 'Boltor']) {
    history.pushState({}, '', '/weapons/' + w); route(); await sleep(2200);
  }
  const browsed = ${counts};

  // OPENING THE OPTIMIZER IS NOT EDITING IT — the funnel runs on render.
  history.pushState({}, '', '/weapons/Torid/optimizer'); route(); await sleep(2600);
  updateOptEstimate(); await sleep(1200);
  const opened = ${counts};

  // …CHANGING THE SEARCH IS: the built-in copied, a second start added.
  copyActivePreset(optBarCfg()); await sleep(300);
  opt.starts.push(blankStart());
  updateOptEstimate(); await sleep(1200);
  const scoped = Object.assign(${counts}, { active: nameOf('optimizer', activeOptPreset) });

  // AND THE FIRST BUILD EDIT MAKES A BUILD.
  history.pushState({}, '', '/weapons/Torid/builder'); route(); await sleep(2600);
  slots[0].mod = 'serration'; slots[0].rank = 10;
  markPresetDirty(); renderMods(); await sleep(1400);
  const edited = Object.assign(${counts}, {
    active: nameOf('builder-builds', activePreset),
    chips: [...document.querySelectorAll('#preset-bar-builder-builds .pchip:not(.add):not(.share)')].map(c => c.querySelector('.dd-v').textContent.trim()),
    kept: ((((loadPresetList('builder-builds')[0] || {}).state || {}).slots || [])[0] || {}).mod,
  });

  // EDITED BACK TO THE BLANK, IT IS THE DEFAULT AGAIN: the build is deleted, and
  // what is left is a bare weapon and an empty bar.
  slots[0].mod = null; slots[0].rank = null;
  markPresetDirty(); renderMods(); await sleep(1600);
  const emptied = Object.assign(${counts}, {
    active: nameOf('builder-builds', activePreset), bareWeapon: slots.every(s => !s.mod),
    chips: document.querySelectorAll('#preset-bar-builder-builds .pchip:not(.add):not(.share)').length,
  });

  // …AND THE NEXT EFFECTIVE EDIT WRITES ONE AGAIN, which can then be deleted by
  // hand: what is left is a bare weapon rather than a broken page.
  slots[0].mod = 'serration'; slots[0].rank = 10;
  markPresetDirty(); renderMods(); await sleep(1400);
  const reborn = Object.assign(${counts}, { active: nameOf('builder-builds', activePreset) });
  const del = document.querySelector('#preset-bar-builder-builds .pchip.sel .pop.del');
  if (del) del.click();
  await sleep(1600);
  const deleted = Object.assign(${counts}, {
    active: nameOf('builder-builds', activePreset),
    bareWeapon: slots.every(s => !s.mod),
    stillDrawn: document.querySelectorAll('#mod-slots .slot').length,
  });
  return { fresh, browsed, opened, scoped, edited, emptied, reborn, deleted };
})()`);

check("a fresh reader owns nothing at all",
  r.fresh.builds === 0 && r.fresh.scenarios === 0 && r.fresh.searches === 0,
  JSON.stringify(r.fresh));
check("...but the builder still shows a bare weapon", r.fresh.bareWeapon === true
  && r.fresh.active === "", `active="${r.fresh.active}"`);
check("...and the simulator still has a fight (a ruler is a builtin)",
  r.fresh.fightThere === true);
check("...and there is still a deliberate way to make one", r.fresh.addThere === true);

check("...the bar is empty, and says the editor stands on the default",
  r.fresh.chips === 0 && r.fresh.note === true, JSON.stringify([r.fresh.chips, r.fresh.note]));

check("browsing three more weapons creates nothing", r.browsed.builds === 0,
  `${r.browsed.builds} builds after three weapons`);
check("opening the optimizer creates nothing", r.opened.searches === 0,
  `${r.opened.searches} searches from a render`);
check("...but changing the scope creates exactly one", r.scoped.searches === 1
  && r.scoped.active === "01", `${r.scoped.searches} · active="${r.scoped.active}"`);

check("the first build edit creates exactly one build", r.edited.builds === 1
  && r.edited.active === "01", `${r.edited.builds} · active="${r.edited.active}"`);
check("...carrying the edit that created it", r.edited.kept === "serration", String(r.edited.kept));

check("...as the one chip in the bar", r.edited.chips.length === 1 && r.edited.chips[0] === "01",
  JSON.stringify(r.edited.chips));

check("a build edited back to the blank is deleted: the default again",
  r.emptied.builds === 0 && r.emptied.chips === 0 && r.emptied.bareWeapon === true && r.emptied.active === "",
  JSON.stringify(r.emptied));
check("...and the next effective edit writes one again", r.reborn.builds === 1 && r.reborn.active === "01",
  JSON.stringify(r.reborn));

check("the last build can be deleted", r.deleted.builds === 0,
  `${r.deleted.builds} left · active="${r.deleted.active}"`);
check("...and what is left is a bare weapon, not a broken page",
  r.deleted.bareWeapon === true && r.deleted.stillDrawn === 8,
  `bare=${r.deleted.bareWeapon} slots=${r.deleted.stillDrawn}`);

await app.load("/weapons/Coda_Hema/builder", 2500);
const history = await evaluate(`(() => {
  const cfg = buildBarCfg(), id = newPreset(cfg);
  setValence({bonus:0.25});
  const box = $("build-version-history");
  box.open = true; buildHistoryPanel();
  box.querySelector("input").value = "before fusion"; box.querySelector("button").click();
  setValence({bonus:0.575});
  const list = presetListKey(BUILDS);
  syncShow({ lists:new Set([list]), ids:new Set(["different-build"]), removed:new Set() });
  const persisted = loadPresetList(BUILDS).find(p => p.id === id)?.state.valence.bonus;
  const current = valence.bonus;
  buildHistoryPanel();
  const select = box.querySelector("select");
  select.selectedIndex = [...select.options].findIndex(o => o.textContent.includes("before fusion"));
  select.onchange();
  [...box.querySelectorAll("button")].find(b => b.textContent === tr("Save as a new build")).click();
  const copy = activePreset;
  const preserved = loadPresetList(BUILDS).find(p => p.id === id)?.state.valence.bonus;
  return {persisted, current, preserved, separate:copy !== id, copied:valence.bonus,
    status:$("build-save-status").textContent === tr("Saved on this device")};
})()`);
check("an unrelated sync inside the same turn preserves the equipped roll on disk and on screen",
  history.current === 0.575 && history.persisted === 0.575, JSON.stringify(history));
check("saving a named version as a new build retains the current version and its identity",
  history.separate && history.preserved === 0.575 && history.copied === 0.25 && history.status, JSON.stringify(history));

const safety = await evaluate(`(() => {
  const weapon = presetWeapon(), id = activePreset;
  const amount = () => loadPresetList(BUILDS).find(p => p.id === id)?.state.valence.bonus;
  const original = amount(), state = snapshotState();
  state.valence = {...state.valence, bonus:0.44};
  openBuildPreview(state, weapon);
  const previewKept = amount() === original && buildPreviewActive();
  $("build-apply-preview").click();
  const applied = activePreset === id && amount() === 0.44;
  const nativeSet = Storage.prototype.setItem;
  try {
    Storage.prototype.setItem = function(key, value) {
      if (key === presetListKey(BUILDS)) throw new DOMException("Fixture full", "QuotaExceededError");
      return nativeSet.call(this, key, value);
    };
    setValence({bonus:0.47});
  } finally { Storage.prototype.setItem = nativeSet; }
  const failed = amount() === 0.44 && $("build-save-status").textContent === tr("Changes not saved on this device");
  markPresetDirty();
  return {previewKept, applied, failed, retried:amount() === 0.47};
})()`);
check("a preview preserves the active build until explicit apply", safety.previewKept && safety.applied, JSON.stringify(safety));
check("a refused local write stays visibly unsaved and can be retried", safety.failed && safety.retried, JSON.stringify(safety));

await evaluate(`(() => {
  const key = presetListKey(BUILDS), list = JSON.parse(localStorage.getItem(key));
  const state = list.find(entry => entry.id === activePreset).state;
  state.slots[0] = {mod:"missing_catalog_mod", rank:3, pol:"v"};
  state.valence = {element:"", bonus:0};
  localStorage.setItem(key, JSON.stringify(list));
})()`);
await app.load("/weapons/Coda_Hema/builder", 2500);
const restored = await evaluate(`(async () => {
  const key = presetListKey(BUILDS), id = activePreset;
  const read = () => JSON.parse(localStorage.getItem(key)).find(entry => entry.id === id).state;
  const raw = localStorage.getItem(key), nativeSet = Storage.prototype.setItem;
  let writes = 0;
  Storage.prototype.setItem = function(k, value) {
    if (k === key) writes++;
    return nativeSet.call(this, k, value);
  };
  try {
    refreshPanel(); refreshPanel();
    await new Promise(resolve => setTimeout(resolve, 2200));
  } finally { Storage.prototype.setItem = nativeSet; }
  const unchanged = raw === localStorage.getItem(key);
  const roll = valence.bonus, visible = $("mod-slots").textContent.includes("missing_catalog_mod");
  setValence({bonus:0.41});
  const kept = read().slots[0];
  const cfg = buildBarCfg(), copyId = copyActivePreset(cfg);
  const readCopy = () => loadPresetList(BUILDS).find(p => p.id === copyId)?.state;
  const copied = readCopy()?.slots[0].mod;
  equipMod(0, null); renderMods();
  const cleared = readCopy()?.slots[0].mod === null;
  pickPreset(cfg, id);
  equipMod(0, "serration", 2); renderMods();
  setValence({bonus:0.45});
  return {writes, unchanged, roll, visible, kept, copied, cleared, replacement:read().slots[0].mod};
})()`);
check("idle panel refreshes never write the restored build", restored.writes === 0 && restored.unchanged, JSON.stringify(restored));
check("a zero legacy roll opens at the weapon default", restored.roll === 0.6, JSON.stringify(restored));
check("an unavailable mod stays visible and survives an unrelated edit until replaced",
  restored.visible && restored.kept.mod === "missing_catalog_mod" && restored.kept.rank === 3
  && restored.kept.pol === "v" && restored.replacement === "serration", JSON.stringify(restored));

check("duplicating the build preserves the missing mod and clearing the copy is an edit",
  restored.copied === "missing_catalog_mod" && restored.cleared, JSON.stringify(restored));

await app.finish("nothing is owned until it is made");
