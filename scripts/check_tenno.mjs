// The TENNO block, on screen: the fields exist, they change the panel, and
// they survive a share link.
import { openApp } from "./cdp.mjs";

const app = await openApp({ boot: 12000 });
const { evaluate, check, sleep, send, BASE } = app;

const r = await evaluate(`(async () => {
  const sleep = (ms) => new Promise(r => setTimeout(r, ms));
  localStorage.clear();
  history.pushState({}, '', '/weapons/Torid/builder'); route(); await sleep(2500);
  history.pushState({}, '', weaponTabPath($('weapon').value, 'simulator')); await route();
  await sleep(1200);
  // IN A FIGHT OF ITS OWN. A first-time visitor lands ON the official ruler,
  // whose fields are locked — so every field this check sets was being set on a
  // control a player cannot touch, and it only appeared to work because setting
  // .value and dispatching by hand goes around the disabled attribute. Same
  // fault check_arena found in itself.
  document.querySelector('#preset-bar-simulator-scenarios .pchip.add').click();
  await sleep(1500);
  const editable = typeof officialScenarioActive === 'function' && !officialScenarioActive();
  const box = document.getElementById('sim-technique');
  const keys = [...box.querySelectorAll('[data-k]')].map(e => e.dataset.k);

  // Equip Primary Bulwark, then give the Warframe armor.
  arcanes = ['primary_bulwark'];
  markPresetDirty(); renderMods(); refreshPanel(); await sleep(2200);
  // Bulwark is NOT a buff card — its value is a Warframe stat, not a stack
  // anyone earns. It lists as a CONDITIONAL, the panel's channel for "this
  // pays and here is what decides it".
  const conds = () => [...document.querySelectorAll('#stats-conditionals .scond')]
    .map(e => e.textContent).join(' | ');
  const before = conds();
  let out_floorArmorShown, out_noKeyBefore, out_numDisabled, out_afterTick;

  // AN OVERRIDE IS A TICK AND A NUMBER as of 2026-08-26, so the number box is
  // disabled until the tick is on — and the tick is the thing that decides
  // whether the key exists on the fight at all. Off, the fight sends nothing
  // and the server falls back to the floor in data/tenno/default.yaml.
  const ovBox = (k) => box.querySelector('input[type=checkbox][data-k="' + k + '"]');
  const ovNum = (k) => box.querySelector('input[type=number][data-k="' + k + '"]');
  const tick = async (k) => { ovBox(k).click(); await sleep(600); };
  const typeIn = async (k, v) => {
    const n = ovNum(k); n.value = String(v); n.dispatchEvent(new Event('change'));
    await sleep(900);
  };
  // BOTH DIRECTIONS, from wherever this scenario happens to start. A ruler PINS
  // every wielder field on purpose (its own rule: name every field, so the
  // board cannot move when a default does), and a new scenario is made from the
  // one you were on — so "the box starts unticked" is not a property of the
  // page and asserting it would be asserting which scenario the check landed
  // on.
  //
  // What IS the mechanism: unticking DELETES the key, and ticking seeds the
  // floor. Those hold anywhere.
  if (!ovBox('wf_armor').checked) await tick('wf_armor');
  await tick('wf_armor');                       // …now definitely OFF
  out_noKeyBefore = !('wf_armor' in sim);
  out_numDisabled = ovNum('wf_armor').disabled === true;
  out_floorArmorShown = Number(ovNum('wf_armor').value);

  await tick('wf_armor');                       // …and back ON
  // TICKING ALONE CHANGES NOTHING — it seeds the floor, so a reader sees what
  // they are about to override before they override it.
  out_afterTick = sim.wf_armor;
  await typeIn('wf_armor', 1500);
  // The panel resolves asynchronously; wait for its value before reading it.
  const panelDue = Date.now() + 15000;
  while (Date.now() < panelDue && !(/Bulwark/i.test(conds()) && /500/.test(conds()))) await sleep(100);
  const armorAfterTyping = sim.wf_armor;
  const after = conds();
  const floorLine = (document.querySelector('.wffloor') || {}).textContent || '';

  // …AND A WIELDER MOVES THE WHOLE FLOOR. The frame is the BUILD's (the
  // Wielder picker in the build bar), and the server resolves its stats, so the
  // claim is read off the floor the panel answers with — sprint included, which
  // no Prototype reaches. Opened and clicked, the only path a player has.
  const pop = () => document.getElementById('dd-popover');
  document.getElementById('dd-wielder').click(); await sleep(400);
  const rows = pop() && !pop().hidden ? [...pop().querySelectorAll('.opt')] : [];
  const wielders = rows.map((o) => o.dataset.v);
  const row = rows.find((o) => o.dataset.v === 'valkyr_prime');
  if (row) row.click();
  await sleep(2500);
  const f = tennoFloor();
  const picked = { armor: f.armor, energy: f.energy, sprint: f.sprint,
                   inBuild: (snapshotState().wielder || {}).frame || null };
  // The ticked armor OUTRANKS the frame: an override is the player's word.
  const armorAfterPick = sim.wf_armor;
  // …and the stats stay EDITABLE, since one gate no frame opens is only
  // askable by typing.
  await tick('wf_energy');
  await typeIn('wf_energy', 900);

  return { keys, editable, wielders, picked, armorAfterPick, overridden: sim.wf_energy,
           floorArmorShown: out_floorArmorShown, noKeyBefore: out_noKeyBefore,
           numDisabled: out_numDisabled, afterTick: out_afterTick,
           floorLine,
           // THE STATE, not a literal: this read simArmor: 1500 and the
           // assertion below compared 1500 to 1500, which is not a check.
           typedArmor: armorAfterTyping, simArmor: sim.wf_armor,
           before: before.replace(/\s+/g,' ').trim().slice(0,120),
           after: after.replace(/\s+/g,' ').trim().slice(0,120),
           url: await shareUrl() };
})()`);

check("the Tenno block carries every player field",
  ["aiming", "weakpoint_aim_pct", "miss_pct", "invisible", "airborne", "overshields", "channeling", "solo_weapon",
   "wf_health", "wf_shield", "wf_armor", "wf_energy", "wf_sprint"]
    .every((k) => r.keys.includes(k)),
  r.keys.join(","));
check("the check is standing on a fight of its own, not the locked ruler",
  r.editable === true);
// THE PROTOTYPE ENDS EVERY ROSTER: it is the floor, not the pick
// (`engine::data::warframes::all`).
check("the build's Wielder picker offers the modelled frames, and the Prototype last",
  r.wielders.at(-1) === "prototype" && r.wielders.includes("valkyr_prime"), r.wielders.join(","));
// Valkyr Prime, from data/frames.yaml: 1000 armor, 1.1 sprint, 225 max energy
// (175 at rank 0, +50). Three DIFFERENT numbers from one pick is the claim —
// moving only armor and energy would leave every sprint gate shut.
check("picking one moves the floor's armor, max energy AND sprint",
  r.picked.armor === 1000 && r.picked.sprint === 1.1 && r.picked.energy === 225,
  JSON.stringify(r.picked));
check("...and the wielder is saved with the BUILD", r.picked.inBuild === "valkyr_prime",
  String(r.picked.inBuild));
check("...while a ticked override still wins over it", r.armorAfterPick === 1500,
  String(r.armorAfterPick));
check("...and they stay editable — no frame reaches the 700-energy gate",
  r.overridden === 900, String(r.overridden));
// READ AT THE MOMENT IT WAS TYPED. This read a literal 1500 the page-side body
// returned, so it compared 1500 to 1500 and could not fail; the assertion above
// is what actually covers a frame pick overwriting it (owner rule: prove it
// bites). 2026-08-20.
// AN OVERRIDE IS A TICK AND A NUMBER. Four assertions,
// and the first two are the ones the design exists for.
//
// A bare number whose tooltip says "0 = no frame" is not enough, and the
// page sent it on EVERY fight — so the floor in data/tenno/default.yaml was
// overwritten with 0 before it could be read, and "the neutral Tenno has 105
// armor" was true of the data and false of what the simulator ran. It could not
// say the other thing either: four frames genuinely have no energy pool, so 0
// is a real value and a control where 0 means "unset" cannot express it.
// Artax defaults to the Sentinel Prototype; the Warframe remains behind it
// bringing the aura and shards. The displayed floor belongs to the carrier.
{
  await evaluate(`(() => { history.pushState({}, '', '/weapons/Artax/simulator'); route(); })()`);
  await sleep(3000);
  const sen = await evaluate(`(async () => {
    await new Promise(r => setTimeout(r, 1500));
    const l = document.querySelector('.wffloor');
    return { line: l ? l.textContent : '', floor: tennoFloor() };
  })()`);
  check("a companion weapon states the SENTINEL's floor",
    sen.floor && sen.floor.name === "Sentinel" && sen.floor.armor === 80,
    JSON.stringify(sen.floor));
  check("...which is a different wielder from the Warframe's",
    sen.floor.health === 450 && sen.floor.health !== 250,
    `health ${sen.floor && sen.floor.health}`);
  // A SENTINEL FLIES, so the line does not offer it a sprint gate it can never
  // open — and the heading says WHOSE floor it is, since the numbers alone
  // cannot.
  check("...and the line names the wielder rather than a generic one",
    /Sentinel|守护/.test(sen.line), JSON.stringify(sen.line).slice(0, 120));
}

check("the wielder floor is stated before the boxes that override it",
  /105/.test(r.floorLine) && /0/.test(r.floorLine), JSON.stringify(r.floorLine).slice(0, 140));
check("...and unticking drops the key, so the floor is what the fight uses",
  r.noKeyBefore === true && r.numDisabled === true,
  `key absent ${r.noKeyBefore}, number disabled ${r.numDisabled}`);
check("...the box shows the floor it would replace",
  r.floorArmorShown === 105, String(r.floorArmorShown));
// TICKING ALONE CHANGES NOTHING, which is what makes the tick safe to click:
// it seeds the floor, so the reader sees the number before they move it.
check("...and ticking it seeds that same number rather than a zero",
  r.afterTick === 105, String(r.afterTick));
check("typing armor reaches the scenario state", r.typedArmor === 1500, String(r.typedArmor));
check("no frame: Bulwark says nothing", !/Bulwark/i.test(r.before), r.before || "(no conditionals)");
check("1,500 armor: the panel states Bulwark's +500%", /Bulwark/i.test(r.after) && /500/.test(r.after), r.after || "(no conditionals)");

// OVERSHIELDS, the one player state that is not a number and not derivable from
// a frame: every Warframe can hold them and none has them by default, so it is
// a declaration the player makes. VERBATIM (Paris_Incarnon_Genesis, Guardian's
// Might): "*Increase Base Damage by +X. *With Overshields: Increase Base Damage
// by +Y." — the Paris Prime's Y is 74 against an X of 20, so the gate is worth
// more than the unconditional half and cannot hide inside rounding.
//
// It is checked on the DAMAGE rather than on the checkbox, because a control
// that stores a flag nobody reads looks exactly like one that works.
const os = await evaluate(`(async () => {
  const sleep = (ms) => new Promise(r => setTimeout(r, ms));
  localStorage.clear();
  history.pushState({}, '', '/weapons/Paris_Prime/builder'); route(); await sleep(3500);
  history.pushState({}, '', weaponTabPath($('weapon').value, 'simulator')); await route();
  await sleep(1200);
  // THE BASE FORM, so the number under test is the one the card's X and Y are
  // printed against. The default mode is the Incarnon cycle, whose panel is a
  // different weapon entry with its own stats.
  mode = 'base';
  // The PANEL's own number, not a fight's: this grant lands on base damage,
  // which the panel reports exactly where a hundred rolls report it through
  // noise. buildPayload() already carries tennoPayload(), so the state travels.
  const mb = async () => {
    const s = await api('/api/simulate', { ...buildPayload(), ...theFight(), runs: 2 });
    return (s.panel || {}).modified_base;
  };
  const bare = await mb();
  // BOTH TIERS. A tier-2 perk needs its tier-1 rung — the server enforces the
  // ladder and drops a perk whose rung is missing, which is why this reads as
  // "the perk does nothing" if only tier 2 is set.
  evoSel[1] = 'paris_prime_evo1_incarnon_form';
  evoSel[2] = 'paris_prime_guardians_might';
  markPresetDirty(); renderMods(); refreshPanel(); await sleep(2200);
  const withEvo = await mb();

  const box = document.getElementById('sim-technique');
  const cb = box.querySelector('[data-k="overshields"]');
  cb.checked = true; cb.dispatchEvent(new Event('change'));
  await sleep(2200);
  const withOS = await mb();
  return { present: !!cb, sent: !!sim.overshields, bare, withEvo, withOS,
           url: await shareUrl() };
})()`);

check("the overshield state has a control", os.present, String(os.present));
check("...ticking it reaches the scenario", os.sent === true, String(os.sent));
// EXACT NUMBERS, all readable off the sources. 360 is the Paris Prime's own
// base (9 Impact + 63 Slash + 288 Puncture, data/weapons/); +20 is the card's X
// and +74 its Y, from the Paris Prime column of Guardian's Might. A direction
// check would pass on any bracket pointing the right way — these say the grant
// landed on the BASE, undiluted, and the gate is worth its printed number.
// THERE IS NO BARE 360 TO START FROM: every Incarnon tier is always installed,
// and tier 2's other card, Deadly Pace, prints the same unconditional +20.
check("the perk's unconditional half is +20 base damage",
  os.withEvo === 380, `360 -> ${os.withEvo}`);
check("...and overshields pay its +74, exactly",
  os.withOS === 454, `${os.withEvo} -> ${os.withOS}`);

// THE LOADOUT — the fourth player state, and the first that is not about the
// wielder's body or what it is doing but about WHAT ELSE IS ON THEIR BACK.
//
// VERBATIM (Vasto_Incarnon_Genesis, EVO2 Perk 1, Lone Gun):
//   *Increase Base Damage by '''+X'''.        X = 24 on the Prime
//   *With No Primary Equipped:
//   **Increase Base Damage by '''+40'''
//   **Increase Base Magazine Capacity by '''+14'''.
//
// Checked on BOTH halves and on exact numbers, because this control exists to
// make a clause reachable that the app spent a week answering "no" to — a
// checkbox that stores a flag nobody reads looks exactly like one that works.
const solo = await evaluate(`(async () => {
  const sleep = (ms) => new Promise(r => setTimeout(r, ms));
  localStorage.clear();
  history.pushState({}, '', '/weapons/Vasto_Prime/builder'); route(); await sleep(3500);
  history.pushState({}, '', weaponTabPath($('weapon').value, 'simulator')); await route();
  await sleep(1200);
  // THE BASE FORM: the card's numbers are printed against it, and the magazine
  // half is the one clause that says "does not affect Incarnon Form".
  mode = 'base';
  // TWO ENDPOINTS, because the two halves of this card are reported by two
  // different ones: base damage is the simulate call's resolved panel, and the
  // magazine is a STATS ROW on the panel call — the number the page prints.
  // (No backticks in here: this whole block is a template literal.)
  const panel = async () => {
    const body = { ...buildPayload(), ...theFight() };
    const s = await api('/api/simulate', { ...body, runs: 2 });
    const p = await api('/api/panel', body);
    const rows = (((p.forms || [])[0] || {}).stats) || [];
    const row = rows.find(x => x.key === 'magazine') || {};
    // …and WHO grew it. A magazine that moves with no source listed is the
    // panel telling half a story, and the gated add reaches the number by a
    // different route than the ungated one, so it needs its own row.
    const src = (row.sources || []).map(x => x.mod + ' ' + x.value).join(' | ');
    return { base: (s.panel || {}).modified_base, mag: Number(row.final), src };
  };
  const bare = await panel();
  evoSel[1] = 'vasto_prime_evo1_incarnon_form';
  evoSel[2] = 'vasto_prime_lone_gun';
  // EVERY TIER IS INSTALLED, and tier 3's first card (Extended Volley) adds
  // six rounds of its own — so tier 3 holds one that leaves the magazine alone.
  evoSel[3] = 'vasto_prime_marksmans_hand';
  markPresetDirty(); renderMods(); refreshPanel(); await sleep(2200);
  const withEvo = await panel();

  const box = document.getElementById('sim-technique');
  const cb = box.querySelector('[data-k="solo_weapon"]');
  cb.checked = true; cb.dispatchEvent(new Event('change'));
  await sleep(2200);
  const withSolo = await panel();
  // Read the flag HERE, while it is on: the negative control below unticks it.
  const sent = !!sim.solo_weapon;

  // …AND THE TIER-MATE IS NOT REACHED BY IT. Deathtrap Trigger's clause is "On
  // Equip From Primary", which with no primary is not merely unmodelled but
  // impossible — so the same tick must move nothing.
  evoSel[2] = 'vasto_prime_deathtrap_trigger';
  markPresetDirty(); renderMods(); refreshPanel(); await sleep(2200);
  const trapSolo = await panel();
  cb.checked = false; cb.dispatchEvent(new Event('change'));
  await sleep(2200);
  const trapFull = await panel();

  return { present: !!cb, sent, bare, withEvo, withSolo, trapSolo, trapFull };
})()`);

check("the loadout has a control", solo.present, String(solo.present));
check("...ticking it reaches the scenario", solo.sent === true, String(solo.sent));
// 110 is the Vasto Prime's own base (16.5 Impact + 77 Slash + 16.5 Puncture),
// +24 is the card's X and +40 its conditional half. Exact numbers rather than a
// direction, so the grant is shown to land on the BASE and undiluted — against
// 110 and not a measured bare state, since tier 2 is never empty and Deathtrap
// Trigger prints the same +24.
check("Lone Gun's unconditional half is +24 base damage",
  solo.withEvo.base === 134, `110 -> ${solo.withEvo.base}`);
check("...and carrying nothing else pays its +40, exactly",
  solo.withSolo.base === 174, `${solo.withEvo.base} -> ${solo.withSolo.base}`);
// THE SECOND HALF, which no other player state has: a gated grant that is not
// damage. 6 rounds + 14.
check("...and the magazine half lands too: 6 -> 20",
  solo.withEvo.mag === 6 && solo.withSolo.mag === 20,
  `${solo.withEvo.mag} -> ${solo.withSolo.mag}`);
check("...and the panel says WHICH perk grew it",
  /Lone Gun/.test(solo.withSolo.src) && /14/.test(solo.withSolo.src)
    && !/Lone Gun/.test(solo.withEvo.src),
  `${solo.withEvo.src || "(none)"} -> ${solo.withSolo.src || "(none)"}`);
// THE NEGATIVE CONTROL, and the reason the option is not a blanket "turn the
// tier-2 perks on": its sibling asks to have SWAPPED FROM a primary, which
// carrying none makes impossible rather than possible.
check("...and Deathtrap Trigger is unmoved by it — no primary to equip from",
  solo.trapSolo.base === solo.trapFull.base && solo.trapSolo.mag === solo.trapFull.mag,
  `${solo.trapFull.base}/${solo.trapFull.mag} -> ${solo.trapSolo.base}/${solo.trapSolo.mag}`);

// THE FIGHT'S OWN STAT BONUSES — a panel, not a buff.
// Three claims, and the third is the one a screenshot cannot show: it is the
// SCENARIO's, so it saves with the fight, travels to the optimizer read-only,
// and no ruler carries one.
const extra = await evaluate(`(async () => {
  const sleep = (ms) => new Promise(r => setTimeout(r, ms));
  localStorage.clear();
  history.pushState({}, '', '/weapons/Torid/builder'); route(); await sleep(3000);
  history.pushState({}, '', weaponTabPath($('weapon').value, 'simulator')); await route();
  await sleep(1200);
  // A FIGHT OF ITS OWN, for the same reason as the first block: the ruler locks these.
  document.querySelector('#preset-bar-simulator-scenarios .pchip.add').click();
  await sleep(1500);
  const box = document.getElementById('sim-extra');
  const keys = [...box.querySelectorAll('[data-xk]')].map(e => e.dataset.xk);
  const dps = async () => {
    const s = await api('/api/simulate', { ...buildPayload(), ...theFight(), runs: 6, seed: 4 });
    return { base: (s.panel || {}).modified_base, ms: (s.panel || {}).multishot };
  };
  const before = await dps();

  // TYPED IN PERCENT, stored as the fraction the engine holds.
  const set = async (k, pct) => {
    const el = box.querySelector('[data-xk="' + k + '"]');
    el.value = String(pct); el.dispatchEvent(new Event('change'));
    await sleep(900);
  };
  await set('base_damage', 165);
  await set('multishot', 90);
  const after = await dps();
  const stored = JSON.parse(JSON.stringify(sim.extra_stats || {}));

  // …AND IT IS PART OF THE FIGHT'S DOCUMENT. snapshotScenario() is what a
  // scenario preset stores and snapshotState() is what a build preset does,
  // so asking both is the claim itself: this saves with the fight and is not
  // the build's.
  //
  // Asserted on the DOCUMENTS rather than on a stored preset, because the
  // scenario a fresh page opens on is the OFFICIAL ruler — which is read-only
  // by design and therefore saves nothing, which would make a storage read
  // green for the wrong reason.
  await sleep(600);
  const saved = snapshotScenario();
  const buildDoc = snapshotState();

  // BLANK IS ABSENT, not a zero nobody typed.
  await set('base_damage', '');
  const cleared = JSON.parse(JSON.stringify(sim.extra_stats || {}));
  return { keys, before, after, stored, savedExtra: saved.extra_stats || null, cleared,
           inBuild: JSON.stringify(buildDoc).includes('extra_stats') };
})()`);

check("the extra-stats panel carries every mod-like bucket",
  ["base_damage", "multishot", "crit_chance", "crit_damage", "status_chance",
   "status_damage", "fire_rate", "reload_speed", "magazine", "status_duration", "flat_crit_chance"]
    .every((k) => extra.keys.includes(k)),
  extra.keys.join(","));
// STORED AS A FRACTION, typed as a percent — the units every bucket in the
// engine holds, and the units a mod's own `rankMax` is in.
check("...typed in percent, stored as the fraction the engine holds",
  extra.stored.base_damage === 1.65 && extra.stored.multishot === 0.9,
  JSON.stringify(extra.stored));
// THE ONLY CLAIM THAT MATTERS: it lands in the bucket, in the shipping build.
// The Torid's base is 45; +165% is x2.65, and 1 multishot + 90% is 1.9.
check("...and it reaches the number as a mod would",
  Math.abs(extra.after.base / extra.before.base - 2.65) < 1e-6
    && Math.abs(extra.after.ms - (extra.before.ms + 0.9)) < 1e-6,
  `base x${(extra.after.base / extra.before.base).toFixed(3)}, multishot ${extra.before.ms} -> ${extra.after.ms}`);
check("...it saves with the SCENARIO, not the build",
  extra.savedExtra && extra.savedExtra.base_damage === 1.65 && extra.inBuild === false,
  JSON.stringify({ scenario: extra.savedExtra, inBuild: extra.inBuild }));
// A BLANK BOX IS NOT A ZERO. Keeping the key would send a bonus nobody set and
// put an empty object into every share link.
check("...and clearing a box drops the key entirely",
  !("base_damage" in extra.cleared) && extra.cleared.multishot === 0.9,
  JSON.stringify(extra.cleared));

// ...AND IT DOES **NOT** TRAVEL IN A SHARE LINK. The
// wielder is part of the FIGHT, and a share link is a build and nothing else —
// so a recipient keeps their own floor rather than inheriting the sender's
// frame. The opposite assertion is right only while a link can
// carry a scenario and is the exact behaviour that was removed: a link must
// never move somebody else's fight.
//
// Sharing can be switched off (SHARE_ENABLED); the claim is about the PAYLOAD,
// so it is asserted whenever a payload can be made and returns of its own
// accord when the feature does.
const canShare = await evaluate("typeof SHARE_ENABLED === 'undefined' ? true : SHARE_ENABLED");
if (canShare) {
  await evaluate(`(() => { localStorage.clear(); location.href = ${JSON.stringify(r.url)}; })()`);
  await sleep(12000);
  const got = await evaluate(`(async () => { await new Promise(r=>setTimeout(r,2500)); return { armor: sim.wf_armor }; })()`);
  check("the Warframe does NOT travel in a share link — the fight is the reader's",
    got.armor !== 1500, String(got.armor));
} else {
  console.log("  --  sharing is off; the share half of this check is waiting for it");
}

// Zoom levels are sniper play modes, not a Scenario setting: Scenario stays
// purely on aiming on/off, while a sniper's mode selector picks the magnification
// (ignored when hip-firing).
const zoom = await evaluate(`(async () => {
  const sleep = (ms) => new Promise(r => setTimeout(r, ms));
  const open = async (w) => {
    history.pushState({}, '', '/weapons/' + w + '/simulator'); route(); await sleep(3000);
    document.querySelector('#preset-bar-simulator-scenarios .pchip.add').click();
    await sleep(1500);
    return document.querySelector('#sim-technique select[data-k="scope_zoom"]');
  };
  const torid = await open('Torid');
  const scenarioPicker = await open('Vectis_Prime');
  const w = weaponInfo('vectis_prime');
  const labels = (w.modes || []).map(id => id + '=' + modeLabel(w, id));
  const dps = async (mode, aiming) => {
    const f = theFight(); f.runs = 12; f.headshot_pct = 100; f.aiming = aiming;
    const r = await api('/api/simulate', { ...f, weapon: 'vectis_prime', mode,
      mods: [], build_size: 0 });
    return r && r.dps;
  };
  const komorexPanel = async (mode, aiming) => {
    const r = await api('/api/panel', { weapon: 'komorex', mode, aiming, mods: [] });
    const f0 = r && r.forms && r.forms[0];
    const frRaw = f0 && (f0.stats || []).find(s => s.key === 'fire_rate')?.final;
    const fr = frRaw ? parseFloat(frRaw) : 0;
    const hasRadial = !!(f0 && (f0.parts || []).some(p => p.id === 'radial'));
    return { fr, hasRadial };
  };
  return {
    torid: !!torid,
    scenarioPicker: !!scenarioPicker,
    labels,
    top: await dps('zoom_2', true),
    low: await dps('zoom_1', true),
    hipTop: await dps('zoom_2', false),
    hipLow: await dps('zoom_1', false),
    k35: await komorexPanel('zoom_2', true),
    k20: await komorexPanel('zoom_1', true),
  };
})()`);
check("scenario editor no longer carries a scope_zoom picker",
  zoom.torid === false && zoom.scenarioPicker === false, JSON.stringify(zoom));
check("a sniper exposes its zoom magnifications as play modes",
  zoom.labels.some(x => x.startsWith("zoom_2=") && x.includes("6.0x"))
  && zoom.labels.some(x => x.startsWith("zoom_1=") && x.includes("3.5x"))
  && zoom.labels.some(x => x.startsWith("cycle_zoom_2=") && x.includes("6.0x"))
  && zoom.labels.some(x => x.startsWith("cycle_zoom_1=") && x.includes("3.5x")),
  JSON.stringify(zoom.labels));
check("the lower zoom mode pays its smaller buff while aiming",
  zoom.low < zoom.top, `zoom_1 ${zoom.low} vs zoom_2 ${zoom.top}`);
check("hip-firing ignores scope zoom regardless of zoom mode",
  Math.abs(zoom.hipTop - zoom.hipLow) < 1e-6 && zoom.hipTop < zoom.low,
  `hip zoom_2=${zoom.hipTop} zoom_1=${zoom.hipLow} vs aimed low=${zoom.low}`);
check("Komorex zoom_1 switches to 2.0x fast piercing shot without 3.5x blast",
  zoom.k20 && zoom.k35 && zoom.k20.fr > zoom.k35.fr * 3 && !zoom.k20.hasRadial && zoom.k35.hasRadial,
  JSON.stringify({ k20: zoom.k20, k35: zoom.k35 }));

await app.finish("the Tenno is on the field, and the page knows it");
