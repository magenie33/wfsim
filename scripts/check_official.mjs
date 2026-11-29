// THE OFFICIAL THINGS ARE READ-ONLY, AND NOTHING CAN WRITE TO THEM.
//
// Two of them, one contract: the official SCENARIO (data/benchmarks/) and the
// official BUILDS (boards/). Neither is a preset — no weapon
// owns them, nothing stores them, nobody edits them — and both sit in the bar
// that already holds their kind, marked, selectable, copyable. Three claims,
// each failing in its own way:
//
//   - it APPEARS on every weapon in the roster, where a per-weapon list would
//     make it a preset again and presets never cross weapons;
//   - it is READ-ONLY where a write would actually happen, which is auto-save
//     rather than the disabled attribute: a control that looks inert while
//     auto-save still reads it is the exact bug this guards;
//   - it can be COPIED into an ordinary scenario, the whole answer to "but I
//     want to change it".
//
// Run twice, in both languages: the name is translated for display but its
// IDENTITY is the benchmark id, so switching language must not orphan the
// pointer that says which scenario is open.
import { openApp } from "./cdp.mjs";

const app = await openApp({ boot: 12000 });
const { evaluate, check, sleep, send } = app;

const PROBE = (lang) => `(async () => {
  const sleep=ms=>new Promise(r=>setTimeout(r,ms));
  localStorage.clear(); localStorage.setItem('wfsim-lang', ${JSON.stringify(lang)});
  // LANG is read once at module load, so setting the key alone changes nothing
  // in an already-booted page — switch the live pair the way the picker does.
  LANG = ${JSON.stringify(lang)};
  I18N = LANG === 'en' ? null : ((await api('/api/i18n'))[LANG] || null);
  history.pushState({},'','/weapons/Boar_Prime/builder'); route(); await sleep(4500);
  const out = { lang: ${JSON.stringify(lang)} };

  // 1. IT EXISTS, and its identity is the benchmark id rather than its name.
  const official = builtinScenarios();
  out.count = official.length;
  out.name = (official[0] || {}).name;
  out.id = (official[0] || {}).builtin;

  // 2. ON EVERY WEAPON. A preset collection is per weapon; a ruler is not.
  out.everyWeapon = [];
  for (const w of META.weapons) {
    switchWeapon(w.id); await sleep(150);
    out.everyWeapon.push({ id: w.id, has: scenarioList().some((p) => p.builtin === out.id) });
  }
  switchWeapon('boar_prime'); await sleep(250);

  // 3. OPEN IT — by id, which is what a stored pointer holds.
  // THE READ-ONLY GROUP of the one scenario bar, as a board build sits in the
  // build bar's: never among your own chips, where it would read as yours.
  const own = $('preset-bar-simulator-scenarios');
  out.barVisible = !!own && !own.hidden;
  out.notInOwnBar = ![...own.querySelectorAll('.pchip:not(.ro)')].some((c) => c.dataset.name === out.id);
  // THE WAY IN is the bar's own list of rulers. BY ID: a row's value is the
  // ruler's id, not the translated sentence it shows.
  $('dd-open-simulator-scenarios').click(); await sleep(800);
  const chip = [...document.querySelectorAll('#dd-menu .opt[data-v]')]
    .find((c) => c.dataset.v === out.id);
  out.chipFound = !!chip;
  chip.click(); await sleep(700);
  // OPEN, IT IS A READ-ONLY CHIP: a copy and nothing that would edit it.
  const ro = $('preset-bar-simulator-scenarios').querySelector('.pchip.ro.sel');
  out.chipMarked = !!ro && !!ro.querySelector('.pop.dup')
    && !ro.querySelector('.pop.ren') && !ro.querySelector('.pop.del');
  out.active = activeScenario;
  out.isOfficial = officialScenarioActive();

  // ...the fight on screen IS the benchmark's.
  out.level = sim.level; out.duration = sim.duration; out.metric = sim.metric; out.enemy = sim.enemy;

  // 4. THE NOTE, in the display language.
  const note = $('sim-official');
  out.noteShown = !!(note && !note.hidden);
  out.noteText = (note && note.textContent || '').trim().slice(0, 120);

  // 5. CONTROLS INERT.
  const inputs = ['sim-target','sim-technique','sim-limits','sim-run']
    .flatMap((b) => [...($(b) ? $(b).querySelectorAll('input,select') : [])]);
  out.inputs = inputs.length;
  out.allDisabled = inputs.length > 0 && inputs.every((el) => el.disabled);
  // How many this LOCKED, as against how many were already unavailable for
  // their own reason (a weapon with no ammo reserve has its infinite-ammo box
  // ticked and disabled whatever scenario is open — asserting on that one
  // would test the mechanic, not the lock).
  // THE FIGHT'S boxes only: a built-in search locks the same way on its own tab.
  const SIM_LOCKS = ['sim-target','sim-technique','sim-wfbuffs','sim-limits','sim-run']
    .map((b) => '#' + b + ' [data-ro-lock]').join(',');
  out.lockedByUs = document.querySelectorAll(SIM_LOCKS).length;

  // 6. NOTHING WRITES TO IT — the assertion that matters, because auto-save is
  //    what would make a disabled control a lie. Edit the live fight and wait
  //    out the debounce; the stored list must not have grown an entry, and the
  //    official scenario's own state must be untouched.
  const before = JSON.stringify(loadPresetList('simulator-scenarios'));
  const wasLevel = sim.level;
  sim.level = 55; markScenarioDirty();
  await sleep(900);
  out.storeUntouched = JSON.stringify(loadPresetList('simulator-scenarios')) === before;
  out.officialStateIntact = scenarioNamed(out.id).state.level === wasLevel;

  // 7. AND IT CAN BE COPIED into an ordinary, editable scenario.
  // Copy is offered on its chip, and nothing else is: no rename, no delete,
  // because none of it is yours.
  const roChip = $('preset-bar-simulator-scenarios').querySelector('.pchip.ro.sel');
  out.hasCopy = !!roChip.querySelector('.pop.dup');
  out.hasRename = !!roChip.querySelector('.pop.ren');
  out.hasDelete = !!roChip.querySelector('.pop.del');
  roChip.querySelector('.pop.dup').click();
  await sleep(700);
  out.copyIsOwn = !officialScenarioActive();
  out.copyStored = loadPresetList('simulator-scenarios').some((p) => presetId(p) === activeScenario);
  // ...and it lands in YOUR bar, which is the point of copying it.
  out.copyInOwnBar = [...$('preset-bar-simulator-scenarios').querySelectorAll('.pchip')]
    .some((c) => c.dataset.name === activeScenario);
  // Everything this locked is released, and nothing it did not touch moved.
  out.stillLocked = document.querySelectorAll(SIM_LOCKS).length;
  const lvl = document.querySelector('#sim-target input[data-k="level"], #sim-target input');
  out.copyEditable = !!lvl && !lvl.disabled;

  // 8. A CLICK ON THE LOCKED FIGHT IS THE COPY. A disabled control swallows
  //    its click and says nothing; the box says not-allowed and forks instead.
  pickPreset(scenarioBarCfg(), out.id); await sleep(700);
  const box = $('sim-wfbuffs');
  out.forkCursor = !!box && getComputedStyle(box).cursor === 'not-allowed';
  const tick = box && box.querySelector('[data-wfadd], input');
  // The control passes the pointer through, so a click on it lands on the box.
  out.forkTarget = !!tick && getComputedStyle(tick).pointerEvents === 'none';
  const owned = loadPresetList('simulator-scenarios').length;
  box && box.click(); await sleep(700);
  out.forkOwn = !officialScenarioActive()
    && loadPresetList('simulator-scenarios').length === owned + 1;
  const tick2 = $('sim-wfbuffs').querySelector('[data-wfadd], input');
  out.forkEditable = !!tick2 && !tick2.disabled;

  return out;
})()`;

for (const lang of ["en", "zh"]) {
  const r = await evaluate(PROBE(lang));
  console.log(`\n[${lang}] ${r.name}`);
  check("the official scenario is served", r.count > 0 && !!r.id, JSON.stringify(r.id));
  const missing = (r.everyWeapon || []).filter((w) => !w.has).map((w) => w.id);
  check(`it is on all ${r.everyWeapon.length} weapons`, missing.length === 0, missing.join(","));
  check("it offers a copy and nothing that would edit it", r.chipFound && r.chipMarked);
  check("...in the bar's read-only group, not among yours", r.barVisible && r.notInOwnBar);
  check("opening it makes it the active fight", r.isOfficial === true, r.active);
  // 180 s since 2026-08-10, down from 300 — see data/benchmarks/standard_single_target.yaml
  // for the argument, which cuts both ways and is why the number moved.
  check("...and that fight is the benchmark's", r.level === 9999 && r.duration === 180 && r.metric === "kpm" && r.enemy === "thrax_centurion",
    `lv ${r.level}, ${r.duration}s, ${r.metric}, ${r.enemy}`);
  check("a note says what it is", r.noteShown === true, JSON.stringify(r.noteText.slice(0, 60)));
  if (lang === "zh") check("...in Chinese", /官方/.test(r.noteText), JSON.stringify(r.noteText.slice(0, 40)));
  check(`its ${r.inputs} controls are inert`, r.allDisabled === true);
  check(`...${r.lockedByUs} of them locked BY the official scenario`, r.lockedByUs > 0, String(r.lockedByUs));
  check("EDITING THE FIGHT WRITES NOTHING", r.storeUntouched === true && r.officialStateIntact === true,
    `store untouched ${r.storeUntouched}, state intact ${r.officialStateIntact}`);
  check("it offers copy, and neither rename nor delete",
    r.hasCopy === true && r.hasRename === false && r.hasDelete === false);
  check("...and the copy is an ordinary editable scenario",
    r.copyIsOwn === true && r.copyStored === true && r.copyEditable === true && r.stillLocked === 0,
    `own ${r.copyIsOwn}, stored ${r.copyStored}, editable ${r.copyEditable}, still locked ${r.stillLocked}`);
  check("a locked box shows not-allowed and takes the click itself", r.forkCursor === true && r.forkTarget === true,
    `cursor ${r.forkCursor}, target ${r.forkTarget}`);
  check("...and the click makes an editable copy", r.forkOwn === true && r.forkEditable === true,
    `own ${r.forkOwn}, editable ${r.forkEditable}`);
}

// ---- THE OFFICIAL BUILDS ------------------------------------------------
const BUILDS_PROBE = `(async () => {
  const sleep=ms=>new Promise(r=>setTimeout(r,ms));
  localStorage.clear();
  history.pushState({},'','/weapons/Torid/builder'); route(); await sleep(4500);
  const out = {};
  // AN EMPTY BOARD IS A REAL STATE — a weapon nobody has submitted for shows no
  // chips, which is right rather than a bug to work around.
  //
  // CONSTRUCTED, not borrowed. Reading the live board and relying on a weapon
  // having no rows fails the day players submit some — the check failing on the
  // board WORKING. What it means to assert is "empty board -> no chips", so it
  // empties the board and asks.
  BOARD = {};
  out.emptyBoardChips = builtinBuilds().length;

  // The machinery is exercised with a row this check INJECTS. That is the
  // point: the read-only-build path has to be tested against code, not against
  // whatever the board happens to hold on the day — a check that only works
  // while data exists stops testing the moment the data is cleared, which is
  // exactly what happened when the seed was removed.
  const inject = { benchmark: 'standard_single_target', score: 1.2345,
                   mods: ['serration','split_chamber','point_strike'],
                   evolutions: [], arcanes: ['none'] };
  BOARD = { torid: [inject] };     // the runtime board, as /board.json would give it
  renderPresetBar(); await sleep(300);

  const rows = builtinBuilds();
  out.count = rows.length;
  out.first = rows[0] ? { name: rows[0].name, id: rows[0].builtin, mods: (rows[0].board||{}).mods } : null;

  const box = $('build-finder');
  const own = $('preset-bar-builder-builds');
  // IN THE FINDER, and in the build bar only once it is opened.
  out.barVisible = !box.hidden && !!box.querySelector('tr.fr');
  out.notInBarYet = !own.querySelector('.pchip.ro');
  const open = box.querySelector('[data-fopen]');
  out.chipFound = !!open;
  open.click(); await sleep(700);
  // AFTER opening: a read-only chip, selected, offering the copy and nothing
  // that would edit it — and never written into your own list.
  const roSel = () => own.querySelector('.pchip.ro.sel');
  out.chipMarked = !!roSel() && !!roSel().querySelector('.pop.dup')
    && !roSel().querySelector('.pop.ren') && !roSel().querySelector('.pop.del');
  out.notStored = !loadPresetList('builder-builds').some((p) => p.builtin);
  out.isOfficial = officialBuildActive();
  // ...and the BUILD on screen is the board's.
  out.slots = slots.filter((s) => s.mod).map((s) => s.mod).sort();

  // WHAT IT SCORED is the finder's row to state — the build bar says which
  // build is open, and the score belongs to the table it was ranked in.
  out.finderScore = (box.textContent || '').replace(/\s+/g, ' ');

  // The editor is inert — pointer-events, since a slot is a div.
  out.locked = ['mod-block','arcane-block','evo-block']
    .every((id) => $(id) && $(id).classList.contains('locked-hard'));

  // NOTHING WRITES TO IT.
  const before = JSON.stringify(loadPresetList('builder-builds'));
  slots[0].mod = null; markPresetDirty();
  await sleep(900);
  out.storeUntouched = JSON.stringify(loadPresetList('builder-builds')) === before;

  // ...and the ⧉ on its chip gives an ordinary editable build.
  const sel = roSel();
  out.hasCopy = !!sel.querySelector('.pop.dup');
  out.hasRename = !!sel.querySelector('.pop.ren');
  sel.querySelector('.pop.dup').click();
  await sleep(800);
  out.copyIsOwn = !officialBuildActive();
  out.copyStored = loadPresetList('builder-builds').some((p) => presetId(p) === activePreset);
  out.copyEditable = ['mod-block','arcane-block','evo-block']
    .every((id) => $(id) && !$(id).classList.contains('locked-hard'));
  return out;
})()`;

const b = await evaluate(BUILDS_PROBE);
console.log("");
console.log("[board]");
check("an empty board shows no chips at all", b.emptyBoardChips === 0, String(b.emptyBoardChips));
check("a board row becomes a chip", b.count === 1, JSON.stringify(b.first));
check("it offers a copy and nothing that would edit it", b.chipFound && b.chipMarked);
check("...listed in the FINDER, and in the build bar only once opened, never stored as yours",
  b.barVisible && b.notInBarYet && b.notStored);
check("opening it puts the board's build on screen",
  b.isOfficial === true
    && JSON.stringify(b.slots) === JSON.stringify(((b.first || {}).mods || []).slice().sort()),
  JSON.stringify(b.slots));
// The row prints what the SCORER formatted (`shown`), and falls back to two
// decimals of the raw score — which is what an injected row without one gets.
check("the finder's row says what it scored",
  /1\.23/.test(b.finderScore), JSON.stringify(b.finderScore.slice(0, 120)));
check("the editor is inert", b.locked === true);
check("EDITING THE BUILD WRITES NOTHING", b.storeUntouched === true);
check("it offers copy and not rename", b.hasCopy === true && b.hasRename === false);
check("...and the copy is an ordinary editable build",
  b.copyIsOwn === true && b.copyStored === true && b.copyEditable === true,
  `own ${b.copyIsOwn}, stored ${b.copyStored}, editable ${b.copyEditable}`);

// ---- CONSENT: nothing leaves before it is given -------------------------
const CONSENT_PROBE = `(async () => {
  const sleep=ms=>new Promise(r=>setTimeout(r,ms));
  localStorage.clear();
  history.pushState({},'','/weapons/Torid/builder'); route(); await sleep(4500);
  const out = {};
  // Watch the WIRE, not the function: what matters is whether a request left.
  const real = window.fetch;
  let posts = [];
  window.fetch = (u, o) => { if (String(u).includes('/api/board/')) posts.push({ u: String(u), body: o && o.body }); return real(u, o); };

  // …AND IT IS ASKED UNDER AN ORDINARY SCENARIO TOO, as of 2026-08-25. It used
  // to be silent there, because only the official ruler fed the board; the
  // store is a LIBRARY OF BUILDS now and any fight can contribute, so the
  // notice is the same one everywhere. That unification is the point: a reader
  // should not have to work out which of two policies they are under.
  //
  // RENDERED FIRST, then read. The old assertion here was "the notice is
  // absent", and it passed on a box nothing had drawn yet — the panel starts
  // hidden in the markup, so reading it before a render asserts the initial
  // state of the DOM rather than the policy. It would have passed under the old
  // rule and under the new one alike, which is the definition of a vacuous
  // assertion (found 2026-08-25).
  renderBoardConsent();
  out.askedOffOfficial = !$('board-consent').hidden;
  out.offOfficialText = ($('board-consent').textContent || '').trim().slice(0, 200);

  // Open the official scenario.
  // From the bar's list of rulers, by its first row rather than by name: the
  // name is translated and this probe runs after the language ones.
  $('dd-open-simulator-scenarios').click(); await sleep(800);
  const off = document.querySelector('#dd-menu .opt[data-v]');
  out.chipSeen = !!off;
  if (off) off.click();
  await sleep(1500);
  renderBoardConsent();
  out.askedOnOfficial = !$('board-consent').hidden;
  out.asksFirst = /board|榜单/.test($('board-consent').textContent || '');
  out.saysWhatIsSent = /mod/i.test($('board-consent').textContent || '');
  // THE NOTICE IS UP BEFORE ANY RUN. Submission defaults to ON, so what has to
  // be true is not that nothing leaves — it is that nothing leaves UNSAID.
  out.statesDefaultOn = /added to the official board|加入官方榜单/.test(
    $('board-consent').textContent || '');
  out.hasOptOut = !!$('board-no') || !!$('board-flip');

  // AN INCOMPLETE BUILD IS NOT SENT. This is the first visit's actual state —
  // the default build is empty — so it is also the state the default-on setting
  // would otherwise fire a pointless request from.
  out.modCount = slots.filter((s) => s.mod).length;
  await offerBoardSubmit();
  await sleep(600);
  out.postsWhileIncomplete = posts.length;
  out.incompleteText = ($('board-consent').textContent || '').trim().slice(0, 400);

  // Fill the build to the floor, from this weapon's own pool.
  const pool = (weaponInfo($('weapon').value) || {}).mods || [];
  const need = (META.board_build_mods || 8);
  out.floor = need;
  let k = 0;
  for (const id of pool) {
    if (k >= need) break;
    if (!modById(id)) continue;
    slots[k].mod = id; slots[k].rank = modById(id).max_rank; k++;
  }
  // ...and the rest of what THIS benchmark asks for. "Full" is per weapon, so
  // the probe reads the requirement rather than assuming eight mods is it:
  // Torid has four evolution tiers and one arcane seat.
  const w = weaponInfo($('weapon').value) || {};
  for (let t = 1; t <= (w.evo_tiers || 0); t++) {
    const opts = (weaponAxes(w.id).evolutions[t - 1] || {}).options || [];
    if (opts.length) evoSel[t] = opts[0].id;
  }
  const seats = (w.arcane_pools || []).length;
  if (seats) {
    const ax = weaponAxes(w.id).arcanes;
    arcanes = arcanes.slice();
    for (let i = 0; i < seats; i++) {
      const o = ((ax[i] || {}).options || []).filter((x) => x.id !== 'none');
      if (o.length) arcanes[i] = o[0].id;
    }
  }
  markPresetDirty(); renderMods(); renderEvo(); renderArcanes(); refreshPanel(); await sleep(1500);
  out.modCountAfter = slots.filter((s) => s.mod).length;
  // WHAT THE BOARD SAYS, not what the page thinks. The page kept a second copy
  // of admission and this check read that copy, so the two could agree with
  // each other and both be wrong about the door.
  out.shortfalls = (await boardVerdict(boardPayload())).reason || null;

  // AN EXILUS MOD ON TOP. The build is complete at 8 main slots; filling the
  // exilus slot must not make it "9 mods" — the most thoroughly built players
  // were the ones that refused — and as of 2026-08-25 it TRAVELS,
  // in a field of its own, because the rulers stopped excluding the slot.
  //
  // ITS OWN FIELD, not a ninth entry in mods: an exilus-eligible mod is legal
  // in a MAIN slot too, so a flat list cannot say which one came out of the
  // exilus slot, and only the page has the slots.
  const exi = pool.find((id) => modById(id) && modById(id).exilus && !slots.some((s) => s.mod === id));
  if (exi) { slots[8].mod = exi; slots[8].rank = modById(exi).max_rank; markPresetDirty(); renderMods(); await sleep(900); }
  out.exilusEquipped = !!exi && !!slots[8].mod;
  out.stillComplete = (await boardVerdict(boardPayload())).accepted === true;

  // A complete build under the default DOES go — that is the change.
  await offerBoardSubmit(); await sleep(800);
  out.postsOnDefault = posts.length;
  const first = posts.length ? JSON.parse(posts[posts.length - 1].body || '{}') : null;
  out.sentModCount = first ? first.mods.length : null;
  out.sentHasExilus = first ? first.mods.includes(exi) : null;
  // …AND THE FIELD THAT SHOULD CARRY IT INSTEAD.
  out.sentExilus = first ? (first.exilus || null) : null;

  out.boxHtml = ($('board-consent').innerHTML || '').slice(0, 200);
  out.hasNo = !!$('board-no') || !!$('board-flip');
  // Opt OUT: nothing further leaves, and the line says so.
  const optOut = $('board-no') || $('board-flip');
  if (!optOut) { window.fetch = real; return out; }
  optOut.click(); await sleep(300);
  const before = posts.length;
  await offerBoardSubmit(); await sleep(600);
  out.postsAfterNo = posts.length - before;
  out.declinedText = ($('board-consent').textContent || '').trim().slice(0, 60);

  // Back on. Flipping the setting is NOT itself a submission — turning a
  // preference on should not fire a request — so the next RUN is what sends.
  const back = posts.length;
  $('board-flip').click(); await sleep(400);
  out.postsOnFlip = posts.length - back;
  await offerBoardSubmit(); await sleep(700);
  out.postsAfterYes = posts.length - back;
  const sent = posts.length ? JSON.parse(posts[posts.length - 1].body || '{}') : null;
  out.sentKeys = sent ? Object.keys(sent).sort() : null;
  out.sentHasScore = sent ? ('score' in sent || 'dps' in sent) : null;
  out.sentBenchmark = sent && sent.benchmark;
  // The MODE, against the page's own live value rather than against a literal
  // — the check asserts that what left is what was played, and a hard-coded
  // "cycle" here would agree with the very fallback this field exists to end.
  out.sentMode = sent && sent.mode;
  out.modeOnScreen = mode;

  window.fetch = real;
  return out;
})()`;

const c = await evaluate(CONSENT_PROBE);
console.log("");
console.log("[consent]");
if (!c.hasNo) console.log("      [diag] " + JSON.stringify({ chipSeen: c.chipSeen, asked: c.askedOnOfficial, html: c.boxHtml }));
// ONE STORY FOR EVERY FIGHT. Any fight can contribute, so the notice is
// present everywhere and says the same thing: what leaves is the BUILD, and
// the
// board scores it under its own rulers.
check("the notice is up under an ordinary scenario too", c.askedOffOfficial === true,
  JSON.stringify(c.offOfficialText));
check("...and it is the SAME notice, not a second policy",
  /added to the official board|加入官方榜单/.test(c.offOfficialText || ""),
  JSON.stringify(c.offOfficialText));
check("...and present under the official one", c.askedOnOfficial === true);
check("it says what would be sent", c.saysWhatIsSent === true);
// THE CONTRACT CHANGED: submission is default-ON, so the property
// worth asserting is no longer "nothing leaves" — it is that nothing leaves
// UNSAID. The notice states the default and carries a working opt-out, both
// visible before any run.
check("...states that runs are submitted, BEFORE any run", c.statesDefaultOn === true,
  c.incompleteText);
check("...and offers a way out in the same view", c.hasOptOut === true);
check("an INCOMPLETE build is not sent", c.postsWhileIncomplete === 0,
  `${c.modCount} mods, ${c.postsWhileIncomplete} posts`);
check("...and the line says why", /as far as it goes|最努力/.test(c.incompleteText || ""), c.incompleteText);
check("a COMPLETE build goes under the default", c.postsOnDefault === 1,
  `${c.modCountAfter}/${c.floor} mods, missing ${JSON.stringify(c.shortfalls)}, ${c.postsOnDefault} posts`);
check("an EXILUS mod does not make it incomplete", c.exilusEquipped === true && c.stillComplete === true,
  `equipped ${c.exilusEquipped}, complete ${c.stillComplete}`);
check("...and travels in a field of its own, leaving the mod list eight long",
  c.sentModCount === c.floor && c.sentHasExilus === false && !!c.sentExilus,
  `sent ${c.sentModCount} mods, exilus among them: ${c.sentHasExilus}, exilus field: ${c.sentExilus}`);
check("nothing leaves after opting out", c.postsAfterNo === 0, String(c.postsAfterNo));
check("...and the line says nothing is sent", /not|nothing|不会/.test(c.declinedText), JSON.stringify(c.declinedText));
check("turning it back on is not itself a submission", c.postsOnFlip === 0, String(c.postsOnFlip));
check("...and the next run sends exactly one", c.postsAfterYes === 1, String(c.postsAfterYes));
// AN EXACT LIST, so a field added to the payload has to be argued for here
// rather than noticed later. `mode` joined it because it is half of what a
// board row IS — a Torid through its cycle and a Torid that never transmutes
// are two entrants — and while it was missing the scorer fell back to "the
// cycle where there is one" for every submission, so no board could hold a
// base-form Incarnon weapon. It says nothing about the person: it is a
// property of the build, like the mods beside it.
check("...carrying the BUILD and no score",
  // `valence` joined the payload on 2026-08-14 — an adversary weapon's
  // progenitor element is part of the build, and seven submissions were
  // silently refused while it was carried by the page and dropped by the
  // worker (see check_board_submit).
  // IT HAD GONE STALE, and silently: `riven_pos`/`riven_neg` joined the payload
  // when a riven could reach the board and `grip`/`loader` when a Kitgun could,
  // and neither updated this literal — so the check had been red for days
  // (found 2026-08-25). The CROSS-FILE version of this assertion, which cannot
  // go stale, is `check_board_submit`'s first: the axes the page emits must be
  // exactly the axes the worker's own table knows how to keep. This one stays a
  // literal because a browser check cannot read the worker, and it earns its
  // place by being the only one that watches the WIRE.
  JSON.stringify(c.sentKeys) === JSON.stringify(
    ["arcanes","benchmark","evolutions","exilus","grip","loader","mode","mods",
     "riven_neg","riven_pos","valence","weapon"]) && c.sentHasScore === false,
  JSON.stringify(c.sentKeys));
check("...against the official benchmark", c.sentBenchmark === "standard_single_target", String(c.sentBenchmark));
// ...and the mode is the one on screen, not a default the scorer guessed.
check("...and the mode it was played in", !!c.sentMode && c.sentMode === c.modeOnScreen,
  `sent ${JSON.stringify(c.sentMode)}, on screen ${JSON.stringify(c.modeOnScreen)}`);

// ...and the QUICK CALC ranks under the fight on screen. It resolves the
// selected scenario by IDENTITY, and an official ruler's identity is its id
// while its name is a translated sentence — comparing the two fell through to
// the first ruler, so every slot was ranked under a fight nobody had chosen.
const qc = await evaluate(`(async () => {
  const s = (ms) => new Promise(r => setTimeout(r, ms));
  const out = {};
  const ids = builtinScenarios().map(x => x.builtin);
  out.ids = ids;
  for (const id of ids) {
    pickPreset(scenarioBarCfg(), id);
    await s(700);
    const g = gainScenario();
    out[id] = { active: activeScenario, name: g.name,
                headshot: g.scenario.headshot_pct, aiming: g.scenario.aiming,
                // THE WHOLE FIGHT, so "these are different" holds no list of
                // fields — see below.
                fight: JSON.stringify(g.scenario) };
  }
  return out;
})()`);
for (const id of qc.ids || []) {
  check(`the quick calc measures under ${id}`, qc[id].active === id,
    JSON.stringify(qc[id]));
}
// EVERY RULER IS A DIFFERENT FIGHT, pairwise, so "it followed" is a claim with
// teeth rather than N readings of one fight.
//
// It compared headshot_pct and aiming, which was the whole difference between
// the two rulers that existed when it was written and stopped being one the day
// a third arrived: standard_multi_target differs from standard_single_target by its FORMATION —
// 361 bodies against one — and matches it on both of the fields this named, so
// the check failed for a ruler that is as distinct as a ruler can be. The expected value is now the fight ITSELF, which is the same
// rule check_one_fight rests on: a check about "the fight" that holds a list of
// the fight's fields goes stale the next time the fight gains one.
{
  const ids = qc.ids || [];
  const same = [];
  for (let i = 0; i < ids.length; i++) {
    for (let j = i + 1; j < ids.length; j++) {
      if (qc[ids[i]].fight === qc[ids[j]].fight) same.push(`${ids[i]} == ${ids[j]}`);
    }
  }
  check(`...and all ${ids.length} rulers really are different fights`,
    ids.length > 1 && same.length === 0, same.join(" | "));
}

await app.finish("the official benchmark is the fight, and it is locked");
