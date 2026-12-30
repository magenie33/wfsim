// The shared dropdown handles language search, small lists, scenario
// bindings and nested pickers. The router and optimizer own native selects.
import { openApp } from "./cdp.mjs";
const app = await openApp({ boot: 11000 });
const { evaluate, check, sleep, send, BASE } = app;
const script = String.raw`(async () => {
  const s = (ms) => new Promise(r => setTimeout(r, ms));
  const out = {};
  const pop = () => document.getElementById('dd-popover');
  try {
    out.nativeSelects = [...document.querySelectorAll('select')]
      .map(x => ({ id: x.id || '(anon)', hidden: !x.offsetParent }));
    // The search affordance is DRAWN, not typed. An emoji is the one glyph the
    // platform renders in its own colour and its own shape, so it was the only
    // colour thing in a monochrome UI and looked different on every OS.
    out.addbars = [...document.querySelectorAll('.addbar')].map(b => {
      const st = getComputedStyle(b, '::before');
      return {
        text: b.innerText.trim(),
        drawn: (st.maskImage || st.webkitMaskImage || 'none') !== 'none',
        tinted: st.backgroundColor,
      };
    });
    // The language picker covers every configured locale.
    const lang = document.getElementById('lang-select');
    out.locales = LOCALES;
    out.langIsDD = !!(lang && lang.dataset.dd);
    if (!lang.offsetWidth) document.getElementById('menu-toggle').click();
    lang.click(); await s(300);
    out.langOpen = !pop().hidden;
    out.langRows = [...pop().querySelectorAll('.opt')].map(r => r.dataset.v);
    out.langSearchShown = !document.getElementById('dd-addbar').hidden;
    document.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape'}));
    out.returned = pop().hidden && document.activeElement === lang;
    const pair = document.createElement('div');
    pair.innerHTML = ddButton('check-pair',{value:'a',items:[{value:'a',label:'A'},{value:'b',label:'B'}]});
    document.body.append(pair);
    pair.querySelector('button').click();
    out.small = !pop().hidden && pop().querySelectorAll('.opt').length===2 && document.getElementById('dd-addbar').hidden;
    document.body.click(); pair.remove(); ddReg.delete('check-pair');
    // a data-k scenario field — the generic binding must still fire
    history.pushState({}, '', '/weapons/Burston_Prime/simulator'); route(); await s(3500);
    const dk = [...document.querySelectorAll('[data-dd][data-k]')][0];
    // The scenario fields come up disabled on this navigation path — a
    // PRE-EXISTING behaviour, identical in the build before the swap — so the
    // check forces one live rather than measuring that instead of the contract.
    if (dk) dk.disabled = false;
    out.dataKField = dk ? dk.dataset.k : null;
    out.dataKTag = dk ? dk.tagName : null;
    if (dk) {
      const before = dk.value;
      dk.click(); await s(400);
      const rows = [...pop().querySelectorAll('.opt')];
      const other = rows.find(r => r.dataset.v !== before);
      if (other) {
        const want = other.dataset.v;
        const cfg = ddReg.get(dk.id);
        const wantItem = cfg && cfg.items.find(i => String(i.value) === String(want));
        out.wantLabel = wantItem ? wantItem.label : null;
        other.click(); await s(600);
        const afterEl = document.querySelector('[data-dd][data-k="' + dk.dataset.k + '"]');
        out.picked = want;
        out.simAfter = sim[dk.dataset.k];
        out.valueAfter = afterEl ? afterEl.value : null;
        out.faceAfter = afterEl && afterEl.querySelector('.dd-v')
          ? afterEl.querySelector('.dd-v').textContent.trim() : null;
        out.regValueAfter = ddReg.get(dk.id) ? String(ddReg.get(dk.id).value) : null;
        afterEl.click(); await s(300);
        out.curAfterReopen = pop().querySelector('.opt.cur')?.dataset.v || null;
      }
    }
    document.body.click(); await s(200);
    // Arch-Gun Environment dropdown (dd-deployment) uses generic data-k without
    // a host redraw: picking must immediately sync face, value, state, and .cur.
    history.pushState({}, '', '/weapons/Arbucep/simulator'); route(); await s(3000);
    const copyBtn = document.getElementById('sim-official-copy');
    if (copyBtn) { copyBtn.click(); await s(800); }
    const dep = document.getElementById('dd-deployment');
    if (dep) {
      if (dep.disabled) dep.disabled = false;
      const before = dep.value;
      dep.click(); await s(400);
      const other = [...pop().querySelectorAll('.opt[data-v]:not(.dis)')]
        .find(r => r.dataset.v !== before);
      if (other) {
        const want = other.dataset.v;
        const item = ddReg.get('dd-deployment')?.items?.find(i => String(i.value) === String(want));
        other.click(); await s(400);
        const curEl = document.getElementById('dd-deployment');
        curEl.click(); await s(300);
        const curV = pop().querySelector('.opt.cur')?.dataset.v || null;
        document.body.click(); await s(200);
        out.dep = {
          picked: want,
          wantLabel: item ? item.label : null,
          sim: sim.deployment,
          value: curEl.value,
          face: curEl.querySelector('.dd-v')?.textContent.trim() || null,
          cur: curV,
        };
      }
    }
    // THE QUICK CALC'S FIGHT IS NOT A DROPDOWN, and that is the assertion.
    // It was one until 2026-08-17 — a second, persisted pointer at a scenario,
    // sticky across weapons and sessions, silently disagreeing with the fight
    // the simulator was on. The control that replaced it STATES the fight and
    // cannot be picked from; see theFight().
    history.pushState({}, '', '/weapons/Burston_Prime/builder'); route(); await s(2500);
    const scen = document.getElementById('gp-scen');
    out.scenExists = !!scen;
    out.scenIsDD = !!(scen && scen.dataset.dd);
    out.scenNames = scen ? scen.textContent.trim() : null;
    out.scenIsActiveFight = scen
      ? scen.textContent.trim() === gainScenario().name : null;
    document.body.click(); await s(200);
    // NESTED — the mod picker's Sort is inside #mod-popover
    const slot = document.querySelector('#mod-slots .slot');
    slot.click(); await s(1500);
    out.pickerOpen = !document.getElementById('mod-popover').hidden;
    const pk = document.getElementById('pk-sort');
    out.pkIsDD = !!(pk && pk.dataset.dd);
    if (pk) {
      pk.click(); await s(400);
      out.ddOpenInsidePicker = !pop().hidden;
      out.pickerStillOpen = !document.getElementById('mod-popover').hidden;
    }
  } catch (e) { out.threw = String((e && e.message) || e); }
  return out;
})()`;
const r = await send("Runtime.evaluate", { expression: script, awaitPromise: true, returnByValue: true });
const v = r.result?.result?.value;
if (!v || v.threw) {
  console.log("FAIL  the page threw:", (v && v.threw) || r.result?.exceptionDetails?.exception?.description?.slice(0, 400));
  check("the page did not throw", false);
  await app.finish("");   // unreachable: the check above already failed
}
const visibleSelects = v.nativeSelects.filter((x) => !x.hidden || !["weapon", "opt-search-strategy", "opt-cand-runs"].includes(x.id));
check("only the hidden router and optimizer selects are mounted",
  visibleSelects.length === 0, JSON.stringify(v.nativeSelects));
check("every search bar draws its icon rather than typing one",
  v.addbars.length > 0 && v.addbars.every((b) => b.drawn),
  JSON.stringify(v.addbars.map((b) => b.drawn)));
check("...and none of them contains an emoji",
  v.addbars.every((b) => !/\p{Extended_Pictographic}/u.test(b.text)),
  JSON.stringify(v.addbars.map((b) => b.text)));
check("the topbar language control is the shared dropdown",
  v.langIsDD && v.langOpen && JSON.stringify(v.langRows) === JSON.stringify(v.locales),
  JSON.stringify({ isDD: v.langIsDD, open: v.langOpen, rows: v.langRows }));
check("the language picker is searchable", v.langSearchShown);
check("Escape restores focus on the language button", v.returned);
check("a two-option list opens without search", v.small);
check("the quick calc's fight is NOT a dropdown — there is nothing to pick",
  v.scenExists === true && v.scenIsDD === false,
  JSON.stringify({ exists: v.scenExists, isDD: v.scenIsDD }));
check("...it NAMES the fight the simulator is on instead",
  v.scenIsActiveFight === true, `on screen: ${v.scenNames}`);
check("a scenario field is a button that still carries data-k",
  v.dataKTag === "BUTTON" && !!v.dataKField, JSON.stringify({ tag: v.dataKTag, k: v.dataKField }));
check("picking writes through the GENERIC data-k binding",
  !!v.picked && v.simAfter === v.picked,
  JSON.stringify({ picked: v.picked, sim: v.simAfter }));
check("...and the trigger's own value reflects it",
  v.valueAfter === v.picked, JSON.stringify({ value: v.valueAfter, picked: v.picked }));
check("...and the visible trigger label updates without a full redraw",
  !!v.wantLabel && v.faceAfter === v.wantLabel,
  JSON.stringify({ face: v.faceAfter, want: v.wantLabel }));
check("...and reopening the list highlights the newly picked item",
  v.regValueAfter === v.picked && v.curAfterReopen === v.picked,
  JSON.stringify({ reg: v.regValueAfter, cur: v.curAfterReopen, picked: v.picked }));
check("Arch-Gun dd-deployment syncs state, value, visible label, and .cur immediately",
  !!v.dep && v.dep.sim === v.dep.picked && v.dep.value === v.dep.picked
    && v.dep.face === v.dep.wantLabel && v.dep.cur === v.dep.picked,
  JSON.stringify(v.dep));
check("a dropdown INSIDE the mod picker opens",
  v.pkIsDD && v.pickerOpen && v.ddOpenInsidePicker,
  JSON.stringify({ isDD: v.pkIsDD, picker: v.pickerOpen, dd: v.ddOpenInsidePicker }));
check("...without closing the picker it belongs to",
  v.pickerStillOpen === true, `picker still open: ${v.pickerStillOpen}`);

// ---- 5. AND THERE IS ONE SLOT MENU -------------------------------------
//
// The same claim one level down. Every axis that can hold something draws the
// same card with the same ⋯ at its top right, and the ⋯ opens the same
// Swap/Remove menu — so the menu has to arrive in the same place. It did not:
// a MOD slot passed its own button as the anchor while the arcane, evolution,
// kitgun-part and valence slots passed the whole CARD, and `place` puts a
// popover under its anchor's bottom-LEFT. Same control, same gesture, and the
// menu appeared under the ⋯ on one and at the card's BOTTOM-LEFT on the other
// four. Measured on an evolution row: the fix moves it
// 152px right and 46px up.
//
// ASSERTED AS A RELATION, not as coordinates. Where the menu lands depends on
// the width, the clamp and where the card sits, none of which this is about —
// what has to hold is that it hangs off ITS OWN BUTTON, which is one number
// (the gap under the button) and one that no layout change can drift.
const MENUS = [
  // Laetum carries three of the five: mods, arcanes and Incarnon evolutions.
  ["Laetum", "mod-slots"], ["Laetum", "arcane-slots"], ["Laetum", "evo-rows"],
  // …and the two that are a weapon KIND rather than a slot everyone has.
  ["Tombfinger", "assembly-row"], ["Kuva_Nukor", "element-cfg"],
];
let lastWeapon = null;
for (const [weapon, host] of MENUS) {
  if (weapon !== lastWeapon) {
    await send("Page.navigate", { url: BASE + "/weapons/" + weapon + "/builder" });
    await sleep(11000);
    lastWeapon = weapon;
  }
  const m = await evaluate(`(async () => {
    const nap = (ms) => new Promise((r) => setTimeout(r, ms));
    // FILL WHAT IS EMPTY, because an empty slot has no ⋯ at all — the whole
    // plate opens the list — so this can only be asked of a filled one.
    const pool = poolWithRivens().filter((x) => !x.exilus);
    for (let i = 0; i < 8 && i < pool.length; i++) { slots[i].mod = pool[i].id; slots[i].rank = null; }
    renderMods();
    try { const ap = arcanePool(); if (ap && ap.length) { arcanes[0] = ap[0].id; renderArcanes(); } } catch (e) {}
    try {
      const wid = document.getElementById('weapon').value;
      const tiers = ((META.weapons.find((x) => x.id === wid) || {}).evolutions) || [];
      if (tiers.length && (tiers[0].options || []).length)
        pickEvolution(tiers[0].tier, tiers[0].options[0].id);
    } catch (e) {}
    await nap(900);
    const dots = document.querySelector('#' + ${JSON.stringify(host)} + ' .slot.filled .dots');
    if (!dots) return { missing: true };
    dots.click(); await nap(400);
    const menu = [...document.querySelectorAll('.popover')].find((p) => !p.hidden);
    if (!menu) return { noMenu: true };
    const d = dots.getBoundingClientRect(), b = menu.getBoundingClientRect();
    const card = dots.closest('.slot').getBoundingClientRect();
    return { gapUnderButton: Math.round(b.top - d.bottom),
             atCardBottom: Math.round(b.top - card.bottom),
             leftOfButton: Math.round(b.left - d.left) };
  })()`);
  check(`the ${host} card's ⋯ opens its menu`, !m.missing && !m.noMenu,
    JSON.stringify(m));
  if (m.missing || m.noMenu) continue;
  // The one number that is the claim: the menu sits just under the BUTTON.
  check(`...directly under that button, like every other axis`,
    m.gapUnderButton === 4, `${m.gapUnderButton}px under the ⋯`);
  // And the negative control, which is what the four broken ones scored: a
  // menu hung off the CARD lands under the card's bottom edge instead. Stated
  // so a future `place` that happens to put both in the same spot cannot make
  // the assertion above vacuous.
  check(`...rather than at the card's bottom-left`, m.atCardBottom !== 4,
    `${m.atCardBottom}px under the card, left offset ${m.leftOfButton}`);
}

await app.finish("every dropdown on the site is the same dropdown");
