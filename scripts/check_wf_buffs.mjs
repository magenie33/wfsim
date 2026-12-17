// A WARFRAME BUFF IS THE FIGHT'S, AND IT REACHES THE NUMBER.
//
// Addable `+` rows (`#sim-wfbuffs`) let a scenario stack buffs across families
// at independent Ability Strengths (e.g. 100% Roar alongside 200% Toxic Lash),
// while resolving multiple instances of the same family (such as ten Roars)
// by Warframe's own non-stacking highest-value rule:
//
//   · the `+ add a buff` picker offers every ability in `data/abilities/`, in
//     both languages, under DE's own transcribed ability names;
//   · each added row scales with the fight's Ability Strength by default and
//     accepts its own per-buff Ability Strength % override, while flat buffs
//     (`scales_with_strength: false`) stay fixed;
//   · adding buffs MOVES THE SIM, asserted against a real /api/simulate;
//   · multiple buffs of a FAMILY (including 10 Roar rows) do not stack — only
//     the single strongest runs, and superseded/duplicate rows say why;
//   · the OPTIMIZER shows the active buffs and their per-row values read-only;
//   · and the BOARD carries none.
import { openApp } from "./cdp.mjs";

const app = await openApp({ boot: 12000 });
const { evaluate, check, send, sleep, BASE } = app;

for (const lang of ["en", "zh"]) {
  await send("Page.navigate", { url: BASE });
  await sleep(lang === "en" ? 12000 : 4000);
  await evaluate(`localStorage.clear(); localStorage.setItem('wfsim-lang', ${JSON.stringify(lang)})`);
  await send("Page.navigate", { url: BASE });
  await sleep(12000);

  const r = await evaluate(`(async () => {
    const sleep = ms => new Promise(r => setTimeout(r, ms));
    const out = { lang: ${JSON.stringify(lang)} };
    history.pushState({}, '', '/weapons/Torid/simulator'); route(); await sleep(3800);
    if (officialScenarioActive()) { copyActiveScenario(); await sleep(1500); }

    const cards = () => [...document.querySelectorAll('#sim-wfbuffs .wfb')];
    const pop = () => document.getElementById('dd-popover');
    const addBtn = () => document.querySelector('#sim-wfbuffs [data-wfadd]');
    const addViaUi = async (id) => {
      addBtn().click(); await sleep(220);
      const opt = pop() ? [...pop().querySelectorAll('.opt')].find(o => o.dataset.v === id) : null;
      if (opt) opt.click();
      await sleep(260);
    };
    const setRowStr = async (idx, val) => {
      const inp = cards()[idx].querySelector('[data-wfstr]');
      inp.value = val;
      inp.dispatchEvent(new Event('change'));
      await sleep(260);
    };
    const clearAll = async () => {
      while (cards().length) {
        cards()[0].querySelector('[data-wfdrop]').click();
        await sleep(180);
      }
    };

    // 1. EMPTY BY DEFAULT, WITH A + PICKER LISTING EVERY ABILITY IN THE DATA.
    out.catalogue = (META.abilities || []).length;
    const takedown = wfAbilities().find(a => a.id === "takedown");
    out.takedown = takedown && [
      wfName(takedown), takedown.castable,
      wfEntryValueLabel(takedown, { strength: 1 }),
      wfEntryValueLabel(takedown, { strength: 2.6 })
    ];
    out.initialCards = cards().length;
    out.hasAddBtn = !!addBtn();
    out.addBtnLabel = (addBtn() ? addBtn().textContent : '').trim();
    addBtn().click(); await sleep(260);
    const opts = pop() && !pop().hidden ? [...pop().querySelectorAll('.opt')] : [];
    out.menuCount = opts.length;
    out.names = opts.map(o => (o.querySelector('.opt-l') || o).textContent.trim());
    document.body.click(); await sleep(150);

    out.insideFight = !!document.querySelector('#sim-block #wfbuff-block #sim-wfbuffs');
    out.wrapped = !!document.querySelector('#wfbuff-block.fold.sect');
    const panel = document.getElementById('wfbuff-block');
    const runh = [...document.querySelectorAll('#sim-block .sim-h')].pop();
    out.beforeRun = !!(panel && runh &&
      (panel.compareDocumentPosition(runh) & Node.DOCUMENT_POSITION_FOLLOWING));
    out.early = ((document.querySelector('#sim-wfbuffs .wfb-early') || {}).textContent || '').trim();

    // 2. DEFAULT STRENGTH SCALES SCALING BUFFS AND LEAVES FLAT ONES ALONE.
    await addViaUi('roar');
    await addViaUi('energized_munitions');
    out.effects = cards().map(c => (c.querySelector('.wfb-e') || {}).textContent || '');
    out.roarAt100 = (cards()[0].querySelector('.wfb-v') || {}).textContent || '';
    out.emAt100 = (cards()[1].querySelector('.wfb-v') || {}).textContent || '';
    out.emHasNoStrInput = !cards()[1].querySelector('[data-wfstr]');
    const str = document.getElementById('sim-wfbuffs-str');
    str.value = '200'; str.dispatchEvent(new Event('change')); await sleep(300);
    out.roarAt200 = (cards()[0].querySelector('.wfb-v') || {}).textContent || '';
    out.emAt200 = (cards()[1].querySelector('.wfb-v') || {}).textContent || '';
    str.value = '100'; str.dispatchEvent(new Event('change')); await sleep(300);
    await clearAll();

    // 3. PER-BUFF INDEPENDENT STRENGTH: 100% ROAR + 200% TOXIC LASH TOGETHER.
    const body = () => ({ ...buildPayload(), ...sim, buffs: {},
      enemy: 'corrupted_heavy_gunner', level: 500, steel_path: true,
      duration: 20, runs: 20, seed: 11 });
    const dpsOf = async () => {
      const x = await api('/api/simulate', body());
      return x && x.ok !== false ? Math.round(x.dps || 0) : -1;
    };
    await addViaUi('seek');
    const seekCard = () => cards()[0]?.querySelector('.wfb-v')?.textContent || '';
    out.seek = [wfName(wfAbilities().find(a => a.id === 'seek')), seekCard()];
    await setRowStr(0, '200');
    out.seek.push(seekCard());
    await clearAll();
    out.dpsPlain = await dpsOf();
    await addViaUi('roar');
    await setRowStr(0, '100');
    out.sent = JSON.parse(JSON.stringify(sim.abilities || []));
    out.dpsRoar100 = await dpsOf();

    await addViaUi('toxic_lash');
    await setRowStr(1, '200');
    out.mixedValues = cards().map(c => (c.querySelector('.wfb-v') || {}).textContent || '');
    out.dpsRoar100Lash200 = await dpsOf();
    const mixedSim = await api('/api/simulate', body());
    const mixedXh = ((mixedSim && mixedSim.damage_sources) || []).find(x => x.source === 'extra hit');
    out.mixedXhTypes = mixedXh && mixedXh.by_type ? mixedXh.by_type.map(t => t.type.toLowerCase()) : [];
    await clearAll();

    // 4. TEN ROARS AT MIXED STRENGTHS: ONLY ONE WINS, NINE STAND DOWN.
    await addViaUi('roar');
    await setRowStr(0, '240');
    out.dpsSingleRoar240 = await dpsOf();
    await clearAll();

    const tenPlan = [
      ['roar', '100'],
      ['roar', '120'],
      ['roar_helminth', '200'],
      ['roar', '150'],
      ['roar', '240'],
      ['roar', '240'],
      ['roar_helminth', '400'],
      ['roar', '80'],
      ['roar', ''],
      ['roar', '190'],
    ];
    for (let i = 0; i < tenPlan.length; i++) {
      await addViaUi(tenPlan[i][0]);
      if (tenPlan[i][1] !== '') await setRowStr(i, tenPlan[i][1]);
    }
    out.tenCount = cards().length;
    out.tenDeadCount = cards().filter(c => c.classList.contains('dead')).length;
    out.tenWinnerIdx = cards().findIndex(c => !c.classList.contains('dead'));
    out.tenWinnerVal = (cards()[out.tenWinnerIdx].querySelector('.wfb-v') || {}).textContent || '';
    out.tenWeakerWhy = ((cards()[0].querySelector('.wfb-dead') || {}).textContent || '').trim();
    out.tenTieWhy = ((cards()[5].querySelector('.wfb-dead') || {}).textContent || '').trim();
    out.dpsTenRoars = await dpsOf();
    await clearAll();

    // 4a. ELEMENT GEAR-WHEEL PICKER (Resupply) vs FIXED ELEMENT (Xata's Whisper).
    out.selectable = (META.abilities || []).filter(a => (a.elements || []).length).map(a => a.id);
    await addViaUi('resupply');
    await addViaUi('xatas_whisper');
    out.noPickerWhenFixed = !cards()[1].querySelector('[data-wfel]');
    out.pickedDefault = (sim.abilities[0] || {}).element;
    const sel = cards()[0].querySelector('[data-wfel]');
    sel.click(); await sleep(300);
    out.pickerOptions = pop() && !pop().hidden ? [...pop().querySelectorAll('.opt')].length : 0;
    const row = pop() ? [...pop().querySelectorAll('.opt')].find(o => o.dataset.v === 'corrosive') : null;
    if (row) row.click();
    await sleep(400);
    out.pickedAfter = (sim.abilities[0] || {}).element;
    out.valueLine = (cards()[0].querySelector('.wfb-v') || {}).textContent || '';
    out.valuesCaseCheck = cards().map(c => (c.querySelector('.wfb-v') || {}).textContent || '');
    await clearAll();

    // 4b. QUICK CALC READS PER-BUFF ROWS AND OFFICIAL RULERS INHERIT NONE.
    await addViaUi('roar');
    await setRowStr(0, '100');
    await addViaUi('toxic_lash');
    await setRowStr(1, '200');
    await sleep(1500);
    out.gainScenario = JSON.parse(JSON.stringify(gainScenario().scenario.abilities || []));
    const keyWith = gainKey();
    await clearAll();
    await sleep(1500);
    out.gainKeyMoved = gainKey() !== keyWith;
    out.gainScenarioOff = (gainScenario().scenario.abilities || []).length;

    await addViaUi('roar');
    await setRowStr(0, '100');
    await addViaUi('toxic_lash');
    await setRowStr(1, '200');
    await sleep(600);
    const ruler = (scenarioList().find(x => x.builtin) || {});
    const cfg = scenarioBarCfg();
    const prevId = activeScenario;
    const prevState = snapshotScenario();
    cfg.setActive(presetId(ruler)); cfg.apply(ruler.state); await sleep(600);
    out.rulerGain = (theFight().abilities || []).length;
    cfg.setActive(prevId); cfg.apply(prevState); await sleep(600);

    // 4c. SIMULATOR-ONLY VISIBILITY.
    const seen = (id) => {
      const e = document.getElementById(id);
      if (!e) return null;
      return !!e.offsetParent && !e.hidden;
    };
    out.blockByTab = {};
    for (const [name, suffix] of [['builder', ''], ['simulator', '/simulator'],
                                  ['optimizer', '/optimizer']]) {
      history.pushState({}, '', '/weapons/Torid' + (suffix || '/builder')); route(); await sleep(2200);
      out.blockByTab[name] = seen('wfbuff-block');
    }

    // 5. OPTIMIZER FIGHT BRIEF NAMES BOTH BUFFS AND THEIR INDEPENDENT VALUES READ-ONLY.
    history.pushState({}, '', '/weapons/Torid/optimizer'); route(); await sleep(3000);
    const card = document.getElementById('opt-fight-brief');
    const activeEntries = wfRunningState(sim).entries;
    out.optPicked = activeEntries.length;
    out.optNamed = activeEntries.every(e => card.textContent.includes(wfName(e.def)));
    out.optText = card.textContent || '';
    out.optControls = card.querySelectorAll('input,select,button,textarea').length;

    // 6. THE BOARD CARRIES NONE.
    history.pushState({}, '', '/benchmark'); route(); await sleep(3000);
    const rulers = (META.benchmarks || []).map(b => b.scenario || {});
    out.rulerAbilities = rulers.reduce(
      (n, s) => n + ((s.abilities || []).length) + (s.ability_strength ? 1 : 0), 0);
    out.rulers = rulers.length;

    // 7. EXTRA HIT ADMISSIONS & DAMAGE METER SOURCE (Xata's Whisper).
    history.pushState({}, '', '/weapons/Torid/simulator'); route(); await sleep(3000);
    await clearAll();
    await addViaUi('xatas_whisper');
    await addViaUi('roar');
    await sleep(300);
    const xcard = cards()[0];
    out.xhValue = (xcard.querySelector('.wfb-v') || {}).textContent || '';
    out.xhChips = [...xcard.querySelectorAll('.wfb-u > span')]
      .map(s => (s.className || '') + '|' + (s.getAttribute('title') || ''));
    out.roarChips = cards()[1].querySelectorAll('.wfb-u > span').length;
    cards()[1].querySelector('[data-wfdrop]').click();
    await sleep(250);

    out.dpsWhisper = await dpsOf();
    const sim1 = await api('/api/simulate', body());
    const rows = (sim1 && sim1.damage_sources) || [];
    const xh = rows.find(x => x.source === 'extra hit');
    out.xhDamage = xh ? xh.dmg : 0;
    out.xhTypes = xh && xh.by_type ? xh.by_type.map(t => t.type) : [];
    out.xhLabel = tr('Extra hit (ability)');
    await clearAll();

    // 8. ELEMENTAL AMMO FAMILY (Silken Stride, Resupply, Demonium Rune, Sangodae, Gastroparesis).
    history.pushState({}, '', '/weapons/Braton_Prime/simulator'); route(); await sleep(3000);
    if (officialScenarioActive()) { copyActiveScenario(); await sleep(1200); }
    await clearAll();
    await addViaUi('demonium_rune');
    await addViaUi('sangodae');
    await addViaUi('gastroparesis');
    out.ammoVals100 = cards().map(c => (c.querySelector('.wfb-v') || {}).textContent || '');
    out.ammoTooltips = cards().flatMap(c => [...c.querySelectorAll('.wfb-u > span')].map(s => s.getAttribute('title') || ''));
    const str2 = document.getElementById('sim-wfbuffs-str');
    str2.value = '200'; str2.dispatchEvent(new Event('change')); await sleep(300);
    out.ammoVals200 = cards().map(c => (c.querySelector('.wfb-v') || {}).textContent || '');
    str2.value = '100'; str2.dispatchEvent(new Event('change')); await sleep(300);
    await clearAll();

    await addViaUi('silken_stride');
    const dpsStrideOnly = await dpsOf();
    await addViaUi('resupply');
    out.resupplyOverridden = cards()[1].classList.contains('dead');
    out.resupplyDeadWhy = ((cards()[1].querySelector('.wfb-dead') || {}).textContent || '').trim();
    const dpsStridePlusResupply = await dpsOf();
    cards()[1].querySelector('[data-wfdrop]').click(); await sleep(200);
    await addViaUi('demonium_rune');
    out.runeStaysLiveForFireRate = !cards()[1].classList.contains('dead');
    const dpsStridePlusRune = await dpsOf();
    out.dpsStrideOnly = dpsStrideOnly;
    out.dpsStridePlusResupply = dpsStridePlusResupply;
    out.dpsStridePlusRune = dpsStridePlusRune;
    await clearAll();
    return out;
  })()`);

  const cjk = /[一-鿿]/;
  check(`[${lang}] Seek adds a strength-scaled weak point bonus`,
    r.seek?.[0] === (lang === "zh" ? "侦察" : "Seek")
      && r.seek[1].includes("75%") && r.seek[2].includes("150%")
      && r.seek[2].includes(lang === "zh" ? "弱点伤害" : "Weak Point Damage"),
    JSON.stringify(r.seek));
  check(`[${lang}] Takedown has a cast and caps damage sharing at 100%`,
    r.takedown?.[0] === (lang === "zh" ? "围剿" : "Takedown") && r.takedown[1]
      && r.takedown[2].includes("50%") && r.takedown[3].includes("100%"),
    JSON.stringify(r.takedown));
  check(`[${lang}] starts empty with a + add-a-buff picker offering every ability`,
    r.initialCards === 0 && r.hasAddBtn === true && r.menuCount === r.catalogue && r.catalogue >= 10
      && cjk.test(r.addBtnLabel) === (lang === "zh"),
    `initial=${r.initialCards}, menu=${r.menuCount}/${r.catalogue}, btn=${r.addBtnLabel}`);
  check(`[${lang}] …named the way DE names them`,
    r.names.every((n) => n.length > 1 && cjk.test(n) === (lang === "zh")),
    JSON.stringify(r.names.slice(0, 3)));
  check(`[${lang}] …and where each lands, in the display language`,
    r.effects.every((e) => e.length > 8 && cjk.test(e) === (lang === "zh")),
    JSON.stringify(r.effects[0] || "").slice(0, 100));
  check(`[${lang}] the buffs are a wrapped section OF the fight`,
    r.insideFight === true && r.wrapped === true,
    `inside=${r.insideFight} wrapped=${r.wrapped}`);
  check(`[${lang}] …and sit last, right above the run`, r.beforeRun === true);
  check(`[${lang}] …and the block admits it is early access`,
    r.early.length > 10 && cjk.test(r.early) === (lang === "zh"),
    r.early.slice(0, 70));
  check(`[${lang}] default Ability Strength scales scaling buffs`,
    r.roarAt100.includes("50%") && r.roarAt200.includes("100%"),
    `${r.roarAt100} -> ${r.roarAt200}`);
  check(`[${lang}] …and a flat one stays fixed — Energized Munitions stays 75%`,
    r.emAt100.includes("75%") && r.emAt200.includes("75%") && r.emHasNoStrInput === true,
    `${r.emAt100} -> ${r.emAt200}`);
  check(`[${lang}] adding 100% Roar moves the SIM and records per-buff strength`,
    r.dpsPlain > 0 && r.dpsRoar100 > r.dpsPlain * 1.2
      && Array.isArray(r.sent) && r.sent.length === 1 && r.sent[0].id === "roar"
      && r.sent[0].secs === null && r.sent[0].strength === 1,
    `${r.dpsPlain} -> ${r.dpsRoar100} · ${JSON.stringify(r.sent)}`);
  check(`[${lang}] 100% Roar (+50%) and 200% Toxic Lash (+60%) run simultaneously at independent strengths`,
    r.mixedValues.length === 2
      && r.mixedValues[0].includes("50%")
      && r.mixedValues[1].includes("60%")
      && r.dpsRoar100Lash200 > r.dpsRoar100 * 1.15
      && (r.mixedXhTypes.includes("toxin") || r.mixedXhTypes.some((t) => cjk.test(t))),
    `${JSON.stringify(r.mixedValues)} · ${r.dpsRoar100} -> ${r.dpsRoar100Lash200} · xh=${JSON.stringify(r.mixedXhTypes)}`);
  check(`[${lang}] adding 10 Roars resolves to the single strongest (+120%) without stacking`,
    r.tenCount === 10 && r.tenDeadCount === 9 && r.tenWinnerIdx === 4
      && r.tenWinnerVal.includes("120%")
      && Math.abs(r.dpsTenRoars - r.dpsSingleRoar240) < Math.max(2, r.dpsSingleRoar240 * 0.005),
    `winner=${r.tenWinnerIdx} (${r.tenWinnerVal}), dead=${r.tenDeadCount}/10, dps=${r.dpsTenRoars} vs ${r.dpsSingleRoar240}`);
  check(`[${lang}] …and superseded and tied duplicate rows both explain why in the display language`,
    r.tenWeakerWhy.length > 6 && r.tenTieWhy.length > 6
      && r.tenWeakerWhy !== r.tenTieWhy
      && cjk.test(r.tenWeakerWhy) === (lang === "zh")
      && cjk.test(r.tenTieWhy) === (lang === "zh"),
    `weaker="${r.tenWeakerWhy.slice(0, 40)}" · tie="${r.tenTieWhy.slice(0, 40)}"`);
  check(`[${lang}] an ability with a choice of element offers one`,
    (r.selectable || []).includes("resupply") && r.pickerOptions === 10,
    `${JSON.stringify(r.selectable)} · ${r.pickerOptions} options`);
  check(`[${lang}] …and one with a fixed element does not`, r.noPickerWhenFixed === true);
  check(`[${lang}] …the choice reaches the fight`,
    r.pickedDefault === "heat" && r.pickedAfter === "corrosive",
    `${r.pickedDefault} -> ${r.pickedAfter}`);
  check(`[${lang}] …and the card's value line names it properly`,
    /25/.test(r.valueLine) && cjk.test(r.valueLine) === (lang === "zh")
      && r.valuesCaseCheck.every((v) => !/ [a-z]/.test(v)),
    `${r.valueLine} · ${JSON.stringify(r.valuesCaseCheck)}`);
  check(`[${lang}] the quick calc measures under per-buff strengths`,
    r.gainScenario.length === 2
      && r.gainScenario[0].id === "roar" && r.gainScenario[0].strength === 1
      && r.gainScenario[1].id === "toxic_lash" && r.gainScenario[1].strength === 2,
    JSON.stringify(r.gainScenario));
  check(`[${lang}] …and its cache key follows them`,
    r.gainKeyMoved === true && r.gainScenarioOff === 0,
    `moved=${r.gainKeyMoved}, off=${r.gainScenarioOff}`);
  check(`[${lang}] …but an official ruler inherits none of them`,
    r.rulerGain === 0, `${r.rulerGain} on the ruler`);
  check(`[${lang}] the buff block is the SIMULATOR's alone`,
    r.blockByTab.simulator === true && r.blockByTab.builder === false
      && r.blockByTab.optimizer === false,
    JSON.stringify(r.blockByTab));
  check(`[${lang}] the optimizer's fight card names both active buffs and their per-buff values`,
    r.optPicked === 2 && r.optNamed === true
      && r.optText.includes("+50%") && r.optText.includes("+60%"),
    `${r.optPicked} active, named=${r.optNamed}`);
  check(`[${lang}] …and cannot edit them`, r.optControls === 0, `${r.optControls} controls`);
  check(`[${lang}] no ruler carries a Warframe buff`,
    r.rulers >= 1 && r.rulerAbilities === 0,
    `${r.rulerAbilities} across ${r.rulers} rulers`);
  check(`[${lang}] an extra hit names the element it lands as`,
    /^\+26/.test(r.xhValue) && r.xhValue.length > 4,
    r.xhValue);
  check(`[${lang}] …and it reaches the sim`,
    r.dpsWhisper > r.dpsPlain * 1.05, `${r.dpsPlain} -> ${r.dpsWhisper}`);
  check(`[${lang}] …reported as its own damage source, as Void`,
    r.xhDamage > 0 && r.xhTypes.map((t) => t.toLowerCase()).includes("void"),
    `${Math.round(r.xhDamage)} as ${JSON.stringify(r.xhTypes)}`);
  check(`[${lang}] …under a label in the display language`,
    r.xhLabel.length > 4 && cjk.test(r.xhLabel) === (lang === "zh"), r.xhLabel);
  check(`[${lang}] …and the card admits its gaps and its live bug`,
    r.xhChips.some((c) => c.startsWith("unmodeled")) &&
      r.xhChips.some((c) => c.includes("livebug")),
    JSON.stringify(r.xhChips.map((c) => c.split("|")[0])));
  check(`[${lang}] …in the display language, sentences included`,
    r.xhChips.every((c) => cjk.test(c.split("|")[1] || "") === (lang === "zh")),
    (r.xhChips[0] || "").slice(0, 90));
  check(`[${lang}] …while a buff with nothing to admit shows no chips`,
    r.roarChips === 0, `${r.roarChips} on Roar`);
  check(`[${lang}] Demonium Rune shows dual Heat + Fire Rate scaling while Sangodae and Gastroparesis stay fixed`,
    r.ammoVals100.length === 3
      && r.ammoVals100[0].includes("30%") && r.ammoVals100[0].includes("·")
      && r.ammoVals200[0].includes("60%")
      && r.ammoVals100[1].includes("50%") && r.ammoVals200[1].includes("50%")
      && r.ammoVals100[2].includes("75%") && r.ammoVals200[2].includes("75%")
      && r.ammoTooltips.every((t) => t.length > 10 && cjk.test(t) === (lang === "zh")),
    `${JSON.stringify(r.ammoVals100)} -> ${JSON.stringify(r.ammoVals200)}`);
  check(`[${lang}] Silken Stride overrides Resupply on the Elemental Ammo slot while Demonium Rune keeps its Fire Rate`,
    r.resupplyOverridden === true
      && r.resupplyDeadWhy.length > 8 && cjk.test(r.resupplyDeadWhy) === (lang === "zh")
      && Math.abs(r.dpsStridePlusResupply - r.dpsStrideOnly) < Math.max(2, r.dpsStrideOnly * 0.005)
      && r.runeStaysLiveForFireRate === true
      && r.dpsStridePlusRune > r.dpsStrideOnly * 1.10,
    `dead=${r.resupplyOverridden} (${r.resupplyDeadWhy}) · dps=${r.dpsStrideOnly} / ${r.dpsStridePlusResupply} / ${r.dpsStridePlusRune}`);
}

await app.finish("a Warframe buff is the fight's, and it reaches the number");
