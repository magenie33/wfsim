// BUFF CARDS: named in the display language, opened at the right stack count,
// and honest about coverage.
//
// Four things this guards, each of which has been wrong:
//   · a buff granted by an EVOLUTION was the only card left in English,
//     because the name lookup knew about mods and arcanes and nothing else;
//   · the earned-from-zero default has to REACH the card, not just the server;
//   · uptime was rounding 99.83% up to a flat "100%", which is the one number
//     a reader will not believe;
//   · a buff with no card at all: the Ocucor's TENDRILS, which are what its
//     only augment scales with. A tendril costs a kill, so against a target
//     that dies slowly the mod measured as nothing and there was no knob to
//     say otherwise.
//
//   node scripts/check_buff_cards.mjs
//
// Exits non-zero on the first failure.
import { openApp } from "./cdp.mjs";

const app = await openApp({ lang: "zh" });
const { evaluate, check, sleep, send } = app;

const r = await evaluate(`(async () => {
  const sleep=ms=>new Promise(r=>setTimeout(r,ms));
  history.pushState({},'','/weapons/Laetum/builder'); route(); await sleep(3000);
  evoSel = {1:'laetum_evo1_incarnon_form',2:'laetum_rapid_wrath',3:'laetum_lethal_rearmament',
            4:'laetum_caput_mortuum',5:'laetum_overwhelming_attrition'};
  markPresetDirty(); renderEvo(); refreshPanel(); await sleep(2500);
  history.pushState({},'','/weapons/Laetum/simulator'); route();
  await sleep(1200);
  document.getElementById('sim-official-copy').click(); await sleep(1200);
  const cards = [...document.querySelectorAll('#sim-buffs .buff-card:not(.off)')].map(e=>({
    name: e.querySelector('.bn').textContent.trim(),
    stacks: e.querySelector('input[data-f="stacks"]').value,
    cap: e.querySelector('.bmax').textContent.trim(),
  }));
  sim.level = 300; sim.steel_path = true; sim.duration = 60; sim.runs = 6;
  markScenarioDirty(); await sleep(600);
  document.getElementById('run-sim').click();
  for (let k=0;k<40 && !document.querySelector('.rp-row'); k++) await sleep(1000);
  const rows = [...document.querySelectorAll('.rp-row')].map(e=>({
    name: e.querySelector('.rp-name').textContent.trim(),
    stat: e.querySelector('.rp-stat').textContent.split(/\\s+/).join(' ').trim(),
    now: e.querySelector('.rp-now').textContent.trim(),
    mean: !!e.querySelector('.rp-mean'),
    dead: e.querySelectorAll('.rp-dead').length,
  }));
  // Rewind to t=0, where every buff is off, and read the live counts.
  const sc = document.getElementById('rp-scrub');
  sc.value = 0; sc.dispatchEvent(new Event('input')); await sleep(400);
  const atZero = [...document.querySelectorAll('.rp-now')].map(e=>e.textContent.trim());
  // The UNCAPPED card: Secondary Enervate ramps with no ceiling, so its card
  // must show an infinity rather than a number somebody invented.
  history.pushState({},'','/weapons/Dual_Toxocyst/builder'); route(); await sleep(3000);
  arcanes = ['secondary_enervate']; markPresetDirty(); renderMods(); refreshPanel(); await sleep(2500);
  history.pushState({},'','/weapons/Dual_Toxocyst/simulator'); route();
  await sleep(1500);
  const un = [...document.querySelectorAll('#sim-buffs .buff-card')]
    .map(e=>({ name:e.querySelector('.bn').textContent.trim(),
               cap:e.querySelector('.bmax').textContent.trim(),
               stacks:e.querySelector('input[data-f="stacks"]').value,
               hasMax:e.querySelector('input[data-f="stacks"]').hasAttribute('max') }))
    .filter(c=>/失活|Enervate/.test(c.name));
  // THE WEAPON-PASSIVE CARD. The Ocucor's tendrils are a buff by every test
  // that matters — gained on a kill, cleared by a magazine event, capped by
  // the weapon — and Sentient Surge is the mod that reads the count. The card
  // has to exist, cap at the WEAPON's 4, and REACH the fight: set it and the
  // replay must show the count it was set to.
  history.pushState({},'','/weapons/Ocucor/builder'); route(); await sleep(3000);
  slots[0] = { mod:'sentient_surge', pol:slots[0].pol, rank:null };
  markPresetDirty(); renderMods(); refreshPanel(); await sleep(2500);
  history.pushState({},'','/weapons/Ocucor/simulator'); route();
  await sleep(1500);
  const tend = [...document.querySelectorAll('#sim-buffs .buff-card')].map(e=>({
    name: e.querySelector('.bn').textContent.trim(),
    id: e.querySelector('input[data-f="stacks"]').dataset.b,
    stacks: e.querySelector('input[data-f="stacks"]').value,
    cap: e.querySelector('.bmax').textContent.trim(),
  }));
  sim.level = 300; sim.steel_path = true; sim.duration = 30; sim.runs = 4;
  markScenarioDirty(); await sleep(600);
  const set = (f, v) => {
    const el = document.querySelector('#sim-buffs input[data-b="tendrils"][data-f="'+f+'"]');
    if (el.type === 'checkbox') el.checked = v; else el.value = v;
    el.dispatchEvent(new Event('change'));
  };
  set('stacks', 4);
  // A tendril has no clock — what ends it is the magazine event — so "no
  // timeout" is what stops a reload from taking them.
  set('locked', true);
  await sleep(800);
  document.getElementById('run-sim').click();
  for (let k=0;k<40 && !document.querySelector('.rp-row'); k++) await sleep(1000);
  const tendRows = [...document.querySelectorAll('.rp-row')].map(e=>({
    name: e.querySelector('.rp-name').textContent.trim(),
    stat: e.querySelector('.rp-stat').textContent.split(/\\s+/).join(' ').trim(),
    now: e.querySelector('.rp-now').textContent.trim(),
  }));
  // THE SHOT COMBO COUNTER — the second weapon-passive card, and the one the
  // gating matters on. It is UNCAPPED (the tiers keep climbing), it belongs to
  // the BASE form of an Incarnon cycle, and it exists only while the fight is
  // scoped in — so this walks all three: the card is there aiming, it is GONE
  // from the hip, and setting it moves the number.
  history.pushState({},'','/weapons/Vectis_Prime/builder'); route(); await sleep(3000);
  slots.forEach(s => { s.mod = null; s.rank = null; });
  ['serration','split_chamber','point_strike','vital_sense'].forEach((id,i) => {
    slots[i] = { mod:id, pol:slots[i].pol, rank:null };
  });
  markPresetDirty(); renderMods(); refreshPanel(); await sleep(2500);
  history.pushState({},'','/weapons/Vectis_Prime/simulator'); route();
  await sleep(1500);
  const card = () => [...document.querySelectorAll('#sim-buffs .buff-card:not(.off)')].map(e=>({
    name: e.querySelector('.bn').textContent.trim(),
    id: e.querySelector('input[data-f="stacks"]').dataset.b,
    stacks: e.querySelector('input[data-f="stacks"]').value,
    cap: e.querySelector('.bmax').textContent.trim(),
    hasMax: e.querySelector('input[data-f="stacks"]').hasAttribute('max'),
  })).find(c => c.id === 'sniper_combo');
  sim.level = 9999; sim.steel_path = true; sim.duration = 30; sim.runs = 6;
  sim.headshot_pct = 100; markScenarioDirty(); await sleep(600);
  const combo = card();
  const setC = (f, v) => {
    const el = document.querySelector('#sim-buffs input[data-b="sniper_combo"][data-f="'+f+'"]');
    if (el.type === 'checkbox') el.checked = v; else el.value = v;
    el.dispatchEvent(new Event('change'));
  };
  // The answer is taken off the WIRE rather than off the page: a DPS read from
  // a formatted cell is a test of the formatter.
  let shot = null;
  const realApi = window.api;
  window.api = async (path, body) => {
    const res = await realApi(path, body);
    if (path === '/api/simulate') shot = res;
    return res;
  };
  // …AND OFF THE FLEET, which is what Run Sim uses now: a sharded simulation
  // never touches api at all, so an interception of it alone came back null
  // and this file's whole point — that a card MOVES THE NUMBER — went untested.
  const realFleet = window.simulateFleet;
  window.simulateFleet = async (body, onProgress) => {
    const res = await realFleet(body, onProgress);
    shot = res;
    return res;
  };
  const runDps = async () => {
    shot = null;
    document.getElementById('run-sim').click();
    for (let k=0;k<60 && !shot; k++) await sleep(1000);
    return shot && shot.dps;
  };
  const dpsCold = await runDps();
  setC('stacks', 405); setC('locked', true); await sleep(800);
  const dpsHeld = await runDps();
  const comboRows = [...document.querySelectorAll('.rp-row')].map(e=>e.querySelector('.rp-name').textContent.trim());
  // ...AND FROM THE HIP IT IS NOT THERE. The mechanic's own condition is
  // "requires being scoped in", answered once in resolve() — so this is the
  // assertion that the card follows the FIGHT rather than the weapon.
  sim.aiming = false; markScenarioDirty(); refreshPanel(); await sleep(2000);
  const hipCombo = card();
  sim.aiming = true; markScenarioDirty(); await sleep(300);
  // A ROW DRAWN AS A NUMBER. Hata-Satya is the one buff whose ceiling DE
  // publishes as a VALUE (500%) instead of as a stack count, so its curve is a
  // curve of per cent — and the stepper beside it is still in HITS, because a
  // hit is what a player would count. Galvanized Chamber rides along as the
  // negative control: an ordinary stack-capped buff in the same run must still
  // read a count out of a count.
  history.pushState({},'','/weapons/Soma_Prime/builder'); route(); await sleep(3000);
  slots.forEach(s => { s.mod = null; s.rank = null; });
  slots[0] = { mod:'hata_satya', pol:slots[0].pol, rank:null };
  slots[1] = { mod:'galvanized_chamber', pol:slots[1].pol, rank:null };
  markPresetDirty(); renderMods(); refreshPanel(); await sleep(2500);
  history.pushState({},'','/weapons/Soma_Prime/simulator'); route();
  await sleep(1500);
  const hsCard = [...document.querySelectorAll('#sim-buffs .buff-card')].map(e=>({
    id: e.querySelector('input[data-f="stacks"]').dataset.b,
    cap: e.querySelector('.bmax').textContent.trim(),
  })).find(c => c.id === 'crit_per_hit');
  sim.level = 300; sim.steel_path = true; sim.duration = 30; sim.runs = 4;
  markScenarioDirty(); await sleep(600);
  document.getElementById('run-sim').click();
  for (let k=0;k<60 && !document.querySelector('.rp-row'); k++) await sleep(1000);
  const hsRows = [...document.querySelectorAll('.rp-row[data-buff]')].map(e=>({
    name: e.querySelector('.rp-name').textContent.trim(),
    stat: e.querySelector('.rp-stat').textContent.split(/\\s+/).join(' ').trim(),
    now: e.querySelector('.rp-now').textContent.trim(),
  }));
  // A CARD THAT OPENS FULL, and the one claim that earns it. Fresh Havoc's own
  // text says a mission never takes the buff, so it is not one a player keeps
  // up — it is one they walk in carrying, and a card at 0/2 models somebody who
  // just spawned. Every other buff on the same weapon still opens earned.
  history.pushState({},'','/weapons/Soma_Prime/builder'); route(); await sleep(3000);
  slots.forEach(s => { s.mod = null; s.rank = null; });
  slots[0] = { mod:'galvanized_chamber', pol:slots[0].pol, rank:null };
  // The whole ladder, because a tier only unlocks under the ones below it.
  evoSel = {1:'soma_prime_evo1_incarnon_form',2:'soma_prime_fortress_salvo',
            3:'soma_prime_rapid_reinforcement',4:'soma_prime_fresh_havoc'};
  markPresetDirty(); renderMods(); renderEvo(); refreshPanel(); await sleep(3000);
  history.pushState({},'','/weapons/Soma_Prime/simulator'); route();
  await sleep(1500);
  const havoc = [...document.querySelectorAll('#sim-buffs .buff-card')].map(e=>({
    id: e.querySelector('input[data-f="stacks"]').dataset.b,
    name: e.querySelector('.bn').textContent.trim(),
    stacks: e.querySelector('input[data-f="stacks"]').value,
    cap: e.querySelector('.bmax').textContent.trim(),
    locked: e.querySelector('input[data-f="locked"]') ? e.querySelector('input[data-f="locked"]').disabled : null,
  }));
  return { cards, rows, atZero, un, tend, tendRows, lang: LANG,
           combo, hipCombo, comboRows, dpsCold, dpsHeld, hsCard, hsRows, havoc };
})()`);

console.log("lang:", r.lang);
console.log("cards:", JSON.stringify(r.cards, null, 1));
console.log("rows :", JSON.stringify(r.rows, null, 1));
check("both evolution buffs have a card", r.cards.length === 2, JSON.stringify(r.cards.map(c=>c.name)));
check("their names are Chinese", r.cards.every(c => /[\u4e00-\u9fff]/.test(c.name)), r.cards.map(c=>c.name).join(","));
check("they open at 0 stacks", r.cards.every(c => c.stacks === "0"), r.cards.map(c=>c.stacks).join(","));
check("a capped buff shows its own ceiling", r.cards.every(c => /\/ ?\d+/.test(c.cap)), r.cards.map(c=>c.cap).join(","));
check("the coverage rows are Chinese too", r.rows.every(x => /[\u4e00-\u9fff]/.test(x.name)), r.rows.map(x=>x.name).join(","));
// ...and the "full at" figure only where there IS one: a buff that never
// reached its cap says so in words, and demanding a time off it was demanding
// the row lie. The Ocucor's tendrils against a target that dies slowly is
// exactly that row, which is the case the card was added for.
// …AGAINST A CEILING THAT MAY BE AN INFINITY. An uncapped row prints "0.20/∞"
// and this demanded a digit after the slash, so it had been red since the
// debuff table started drawing the uncapped DoT families — the
// two-decimal property it exists for was holding the whole time.
check("every figure carries two decimals",
  r.rows.every(x => /[\d]+\.\d\d\/(\d|∞)/.test(x.stat) && /\d+\.\d\d%/.test(x.stat)
    && (/\d+\.\d\ds/.test(x.stat) || /never|未满层/.test(x.stat))),
  r.rows.map(x=>x.stat).join(" | "));
check("uptime is never a flat 100%", r.rows.every(x => !/(^|[^.\d])100%/.test(x.stat)), r.rows.map(x=>x.stat).join(" | "));
check("the average is drawn on the curve", r.rows.every(x => x.mean));
check("the inactive stretches are banded", r.rows.every(x => x.dead > 0), r.rows.map(x=>x.dead).join(","));
// THE LIVE READOUT IS THE VALUE ALONE. The ceiling is printed once, by the
// stat line beside it, so every assertion below reads the quantity from `now`
// and the cap it is measured against from `stat`.
check("at t=0 every buff reads zero",
  r.atZero.every(x => Number.parseFloat(x) === 0), r.atZero.join(" | "));
check("Secondary Enervate has a card of its own", r.un.length === 1, JSON.stringify(r.un));
check("...uncapped, shown as infinity", r.un[0] && /∞/.test(r.un[0].cap), r.un[0] && r.un[0].cap);
check("...starting at 0, with no invented maximum",
  r.un[0] && r.un[0].stacks === "0" && !r.un[0].hasMax, JSON.stringify(r.un[0]));
console.log("tendrils:", JSON.stringify(r.tend), JSON.stringify(r.tendRows));
const td = (r.tend || []).find((c) => c.id === "tendrils");
check("the Ocucor's tendrils have a card", !!td, JSON.stringify(r.tend));
check("...named in Chinese, saying what a stack IS",
  td && /卷须/.test(td.name), td && td.name);
check("...capped at the WEAPON's tendril limit, and earned from zero",
  td && td.cap === "/ 4" && td.stacks === "0", JSON.stringify(td));
check("...and the count reaches the fight",
  (r.tendRows || []).some((x) => x.now === "4" && /\/4( |$)/.test(x.stat)),
  JSON.stringify(r.tendRows));
console.log("combo:", JSON.stringify(r.combo), "hip:", JSON.stringify(r.hipCombo),
  "dps", r.dpsCold, "->", r.dpsHeld);
check("the sniper's Shot Combo Counter has a card", !!r.combo, JSON.stringify(r.combo));
// THE NAME ITSELF, not the grants line under it. A weapon passive has no mod
// to borrow a localized name from, which is exactly how this card shipped
// reading "Shot Combo Counter" over a Chinese subtitle and passed a laxer
// assertion.
check("...named in Chinese", r.combo && /^[一-鿿]/.test(r.combo.name), r.combo && r.combo.name);
check("...and what a stack buys is Chinese too, whole rather than half",
  r.combo && !/(hits?|every|Damage)/.test(r.combo.name), r.combo && r.combo.name);
// UNCAPPED, and for a stated reason: the wiki's tiers keep climbing (the
// eighth is 11025 hits), so any ceiling here would be invented.
check("...uncapped, with no invented maximum",
  r.combo && /∞/.test(r.combo.cap) && !r.combo.hasMax, JSON.stringify(r.combo));
check("...earned from zero", r.combo && r.combo.stacks === "0", r.combo && r.combo.stacks);
check("...and it is drawn as a curve in the replay",
  (r.comboRows || []).some((n) => /连击|Combo/i.test(n)), JSON.stringify(r.comboRows));
// The card has to MOVE THE NUMBER. A control that draws and does nothing is
// the failure this whole file exists for.
check("...holding it at 405 multiplies the fight",
  r.dpsHeld > r.dpsCold * 1.1, `${r.dpsCold} -> ${r.dpsHeld}`);
// THE GATE. "Building combo and benefiting from its multiplier requires being
// scoped in" — a hip-fired fight has no active counter.
check("a sniper fired from the HIP has no active counter",
  !r.hipCombo, JSON.stringify(r.hipCombo));

// A CEILING THAT IS A NUMBER IS DRAWN AS A NUMBER.
// Hata-Satya publishes "capped at 500% at all mod ranks" and lets the counter
// run, so a stack count charted against 417 would be a chart of a quantity DE
// never printed — the row draws the per cent instead, and the ceiling it is
// drawn against is the card's own.
console.log("hata-satya:", JSON.stringify(r.hsCard), JSON.stringify(r.hsRows));
const hs = (r.hsRows || []).find((x) => /^\d+(\.\d+)?%$/.test(x.now) && /%\/500%/.test(x.stat));
check("the crit-per-hit row is drawn as a PER CENT against the published cap",
  !!hs, JSON.stringify(r.hsRows));
check("...and its average is the same quantity, not a stack count",
  hs && /\d+\.\d%\/500%/.test(hs.stat), hs && hs.stat);
// THE STEPPER IS STILL IN HITS, and its maximum is the first hit that reaches
// the ceiling — 417 at max rank, which is the wiki's own column and one more
// than the "last stack that fits under 500%".
check("...while the card that seeds it counts HITS, to the 417th",
  r.hsCard && r.hsCard.cap === "/ 417", JSON.stringify(r.hsCard));
// THE NEGATIVE CONTROL, in the same run: an ordinary stack-capped buff is
// still a count out of a count. A page that had simply started formatting
// every row as a percentage would pass everything above and fail here.
check("...and an ordinary buff beside it still reads a count",
  (r.hsRows || []).some((x) => /^\d+$/.test(x.now) && /\d+\.\d\d\/\d+( |$)/.test(x.stat)),
  JSON.stringify(r.hsRows));

// A BUFF THE MISSION NEVER TAKES OPENS FULL — and it is a
// claim off DE's card, not a shape: twenty evolution buffs reach the engine with
// no clock and nothing that clears them, and only Fresh Havoc says so.
console.log("fresh havoc:", JSON.stringify(r.havoc));
const fh = (r.havoc || []).find((c) => c.id === "on_empty_reload_damage");
check("Fresh Havoc's card opens at its cap, because a mission never takes it",
  fh && fh.stacks === "2" && /2/.test(fh.cap), JSON.stringify(fh));
// …AND IT IS STILL EARNABLE, which is what tells it from Fevered Frenzy: that
// one has no trigger the sim can fire, so its lock is greyed out. This one is
// earned by an empty reload the fight performs several times over — set it to
// zero and the run builds it back.
check("...and it is still a buff the fight can earn, so the lock stays live",
  fh && fh.locked === false, JSON.stringify(fh));
// THE NEGATIVE CONTROL, on the same weapon in the same run: a card that says
// nothing about lasting still opens earned at zero. Without it this passes just
// as well on a page that went back to opening everything full.
const gal = (r.havoc || []).find((c) => c.id === "on_kill_multishot");
check("...while an ordinary earned buff beside it still opens at zero",
  gal && gal.stacks === "0", JSON.stringify(r.havoc));

// ---------------------------------------------------------------------------
// WHICH TRIGGERS FIRE NO BUFF, in LIMITS — every one, on every weapon.
//
// It first shipped in the Buffs block, filtered to the kinds the build in hand
// asked for, so a weapon with nothing equipped drew nothing and the control
// could not be found. It is a scenario term: it belongs beside Infinite ammo,
// and a ruler does not change shape between weapons.
//
// The bare Ocucor has one mode and no active buffs; named effect rows and flat
// fast-filter controls still belong to its scenario.
await evaluate('localStorage.clear()');
await app.load('/weapons/Ocucor/simulator',6500);
const bev = await evaluate(`(async () => {
  const sleep=ms=>new Promise(r=>setTimeout(r,ms));
  history.pushState({},'','/weapons/Ocucor/simulator'); route(); await sleep(3500);
  const rows = () => [...document.querySelectorAll('#sim-limits [data-bef]')];
  const out = {
    vocab: (META.buff_triggers || []).map(t => t.id),
    catalogCount: (META.triggered_effects || []).length,
    weaponRows: rows().map(x => x.dataset.bef),
    flatLifetimes: [...document.querySelectorAll('#sim-limits [data-bev-flife]')].map(x => x.dataset.bevFlife),
    flatTriggers: [...document.querySelectorAll('#sim-limits [data-bev-ftrig]')].map(x => x.dataset.bevFtrig),
    noCoarseGroup: document.querySelectorAll('#sim-limits [data-bevg]').length === 0,
    lockedUnderOfficial: rows().length > 0 && rows().every(x => x.disabled),
  };
  const host = document.querySelector('#sim-limits .scenario-trigger-rules');
  host.querySelector('[data-bev-scope="all"]').click();
  const kill = () => host.querySelector('[data-bev-ftrig="kill"]');
  const total = rows().length;
  const kills = Number(kill().querySelector('em').textContent);
  const observer = new MutationObserver(() => {});
  observer.observe(host, { childList: true });
  out.toggles = [];
  for (let i = 0; i < 10; i++) {
    const on = i % 2 === 0;
    const start = performance.now();
    kill().click();
    const ms = performance.now() - start;
    const paints = observer.takeRecords().length;
    const active = kill().getAttribute('aria-pressed');
    const shown = rows();
    const ok = paints === 1 && ms < 2000 && active === String(on)
      && kills > 0 && kills < total && shown.length === (on ? kills : total)
      && shown.every(x => x.disabled);
    out.toggles.push({ ok, active, rows: shown.length, paints, ms });
    if (!ok) break;
  }
  observer.disconnect();
  host.querySelector('[data-bev-scope="weapon"]').click();
  document.getElementById('sim-official-copy').click(); await sleep(1200);
  const ss0 = document.querySelector('#sim-limits [data-bef="ef:mod:sentient_surge#0"]');
  const ss1 = document.querySelector('#sim-limits [data-bef="ef:mod:sentient_surge#1"]');
  out.hasSentientSurgeClauses = !!(ss0 && ss1);
  if (ss0) { ss0.click(); await sleep(700); }
  out.afterAtomic = (sim.buff_triggers_off || []).slice();
  for (const selector of ['[data-bev-flife="timed"]', '[data-bev-ftrig="kill"]', '[data-bev-ftrig="headshot_kill"]']) {
    document.querySelector('#sim-limits ' + selector).click();
  }
  await sleep(300);
  const bucketBtn = document.querySelector('#sim-limits [data-bev-batch="bucket"]');
  if (bucketBtn) { bucketBtn.click(); await sleep(700); }
  out.afterBucket = (sim.buff_triggers_off || []).slice();
  const gd = document.querySelector('#sim-limits [data-bef="ef:mod:galvanized_diffusion#1"]');
  if (gd && gd.checked) { gd.click(); await sleep(700); }
  out.afterAllow = (sim.buff_triggers_off || []).slice();
  out.sent = (theFight() || {}).buff_triggers_off;
  const resetBtn = document.querySelector('#sim-limits [data-bev-freset]');
  if (resetBtn) resetBtn.click();
  const allScope = document.querySelector('#sim-limits [data-bev-scope="all"]');
  if (allScope) allScope.click();
  await sleep(300);
  const allRows = [...document.querySelectorAll('#sim-limits .bef-row')];
  out.everyRowHasOwner = allRows.length > 150 && allRows.every(r => !!r.querySelector('.bef-owner')?.textContent.trim());
  out.vicissDeduped = [...document.querySelectorAll('#sim-limits [data-bef^="ef:pas:dual_viciss"]')].length === 1;
  return out;
})()`);

check("All effects toggles Kill ten times with one repaint per click and locked rows",
  bev.toggles.length === 10 && bev.toggles.every(t => t.ok), JSON.stringify(bev.toggles));
check("Limits draws the weapon's concrete named triggered effects with flat filters and zero coarse group checkboxes",
  bev.vocab.length >= 30 && bev.catalogCount > 150 && bev.weaponRows.length > 10
    && bev.flatLifetimes.join() === "timed,magazine,persistent,instant"
    && bev.flatTriggers.includes("kill") && bev.flatTriggers.includes("headshot_kill")
    && bev.noCoarseGroup === true
    && bev.everyRowHasOwner === true && bev.vicissDeduped === true,
  JSON.stringify({ vocab: bev.vocab.length, catalog: bev.catalogCount, rows: bev.weaponRows.length, owner: bev.everyRowHasOwner, viciss: bev.vicissDeduped }));
check("...the official ruler's copy locks effect checkboxes while filters stay viewable", bev.lockedUnderOfficial === true);
check("...Sentient Surge's two clauses (#0 refill, #1 tendril crit/status) can be blocked individually",
  bev.hasSentientSurgeClauses && bev.afterAtomic.join() === "ef:mod:sentient_surge#0",
  bev.afterAtomic.join(" "));
check("...flat retention + trigger filters write portable kill:timed and headshot_kill:timed rules",
  bev.afterBucket.includes("kill:timed") && bev.afterBucket.includes("headshot_kill:timed")
    && bev.afterBucket.includes("ef:mod:sentient_surge#0"),
  bev.afterBucket.join(" "));
check("...unchecking one clause inside a denied bucket writes an !ef:... allow exception and reaches the request",
  bev.afterAllow.includes("!ef:mod:galvanized_diffusion#1")
    && JSON.stringify(bev.sent) === JSON.stringify(bev.afterAllow),
  JSON.stringify(bev.sent));

await app.finish("the buff cards read right in Chinese");
