import { openApp } from "./cdp.mjs";

const app = await openApp({lang:"zh",boot:12000});
const {evaluate,check}=app;
const ready = await evaluate(`typeof presetInfoButton === 'function' && typeof openPresetLibrary === 'function' && newPresetName([]) === '01'`);
check("numeric presets and the shared info browser exist", ready === true);
if (!ready) await app.finish("preset library requires the shared numeric implementation");
const r = await evaluate(`(async () => {
  const sleep = ms => new Promise(r => setTimeout(r, ms));
  localStorage.clear();
  history.pushState({}, '', '/weapons/Laetum/builder'); route(); await sleep(1800);
  const exact = newPresetName([{name:'1'},{name:'001'},{name:'preset 1'},{name:'build 01'}]);
  const gap = newPresetName([{name:'01'},{name:'03'},{name:'005'}]);
  const growth = [99,999].map(n => newPresetName(Array.from({length:n},(_,i)=>({name:presetNumber(i+1)}))));
  const localized = tr("Manage presets") === "管理预设";
  const cfg = buildBarCfg();
  const id1 = newPreset(cfg), id2 = copyActivePreset(cfg);
  const names = cfg.load().map(p=>p.name);
  const stable = cfg.load()[0].id === id1 && id1 !== id2;
  storePresetList(BUILDS,[presetEntry('03',{weapon:'braton'})], 'braton');
  const acrossScopes = newPresetName(cfg.load(), BUILDS) === '04';
  const before = JSON.stringify(snapshotState()), fight = JSON.stringify(snapshotScenario());
  document.querySelector('#preset-bar-builder-builds [data-preset-info]').click();
  const info = document.querySelector('#preset-info-popover').textContent;
  const inert = before === JSON.stringify(snapshotState()) && fight === JSON.stringify(snapshotScenario()) && cfg.active() === id2;
  closePopovers();
  renderBuilderFormaPlan();
  const formaBefore = JSON.stringify(formaGroup(presetWeapon()));
  const formaInfo = document.querySelector('#forma-plan [data-preset-info]');
  formaInfo?.click();
  const formaInert = !!formaInfo && formaBefore === JSON.stringify(formaGroup(presetWeapon())) && cfg.active() === id2;
  closePopovers();
  openPresetLibrary(cfg, document.getElementById('preset-bar-builder-builds'));
  const manager = document.querySelector('.preset-library-window');
  const row = manager.querySelector('[data-entry="'+id1+'"]');
  row.querySelector('.preset-library-info').open = true; await sleep(50);
  const expanded = !!row.querySelector('.preset-info-body .sb-chips');
  row.querySelector('[data-library-rename]').click();
  row.querySelector('input').value = 'My test build';
  row.querySelector('form').dispatchEvent(new Event('submit',{bubbles:true,cancelable:true}));
  const renamed = cfg.load().find(p=>p.id===id1)?.name === 'My test build';
  const search = manager.querySelector('input[type=search]');
  search.value = 'My test'; search.dispatchEvent(new Event('input',{bubbles:true})); await sleep(500);
  const filtered = manager.querySelectorAll('[data-entry]').length === 1;
  const noNativeSort = !manager.querySelector('select');
  manager.querySelector('[data-library-close]').click();
  const scenario = scenarioBarCfg(), oldFight = JSON.stringify(snapshotScenario());
  const settingsSearch = presetSearchText(scenario, {name:'scene',state:{level:9999}}, presetSearchNames()).includes('9999');
  const scenarioInfo = scenario.info(builtinScenarios()[0]);
  const sceneInert = oldFight === JSON.stringify(snapshotScenario());
  const copiedScenario = copyActivePreset(scenario);
  const numberedScene = scenario.load().find(p=>p.id===copiedScenario)?.name === '01';
  await loadWarframeCatalog();
  const f = wfFrames()[0];
  const c = compHosts()[0];
  const cards = {
    build:cfg.info(cfg.load()[0]),
    scenario:scenarioInfo,
    search:optBarCfg().info({state:blankOpt()}),
    frame:warframeLibraryCard(wfBlank(f.id),f.id),
    companion:companionPresetInfo(compBlank(c.id)),
    operator:operatorPresetInfo(opBlank())
  };
  const allInfo = Object.values(cards).every(s=>typeof s === 'string' && s.includes('sb-'));
  let picked = 0;
  const holder = document.createElement('div'); document.body.append(holder);
  holder.innerHTML = ddButton('preset-test-link',{value:id1,items:seatPresetItems('laetum'),onPick:()=>picked++});
  holder.querySelector('button').click();
  document.querySelector('#dd-menu [data-dd-info]').click();
  const ddBody = document.querySelector('#dd-menu [data-dd-info-body]:not([hidden])');
  const dropdownInfo = !!ddBody && ddBody.innerHTML.includes('sb-');
  ddBody.click();
  const dropdownInert = picked === 0 && !document.getElementById('dd-popover').hidden;
  holder.remove(); closePopovers();
  const saved = {format:'wfsim-saves',version:1,lists:{'builder-builds':[{id:'import-test',scope:'laetum',name:'old file name',savedAt:1,state:blankBuildState()}]}};
  savesImport(JSON.stringify(saved));
  const importedName = loadPresetWhole(BUILDS).find(p=>p.id==='import-test')?.name;
  const count = loadPresetWhole(BUILDS).length;
  savesImport(JSON.stringify(saved));
  const idempotent = count === loadPresetWhole(BUILDS).length;
  openPresetLibrary(cfg, document.getElementById('preset-bar-builder-builds'));
  const delRow = document.querySelector('.preset-library-window [data-entry="'+id2+'"]');
  delRow.querySelector('[data-library-delete]').click();
  const firstDeleteInert = !!cfg.load().find(p=>p.id===id2);
  delRow.querySelector('[data-library-delete]').click();
  const deleted = !cfg.load().find(p=>p.id===id2) && !!cfg.load().find(p=>p.id===id1);
  const reusedId = newPreset(cfg);
  const reused = cfg.load().find(p=>p.id===reusedId)?.name === '02';
  document.querySelector('.preset-library-window [data-library-close]').click();
  return {settingsSearch,formaInert,localized,acrossScopes,dropdownInfo,dropdownInert,firstDeleteInert,deleted,reused,exact,gap,growth,names,stable,info:info.length,inert,expanded,renamed,filtered,noNativeSort,sceneInert,numberedScene,allInfo,importedName,idempotent};
})()`);
check("Forma partner info does not change the shared layout group",r.formaInert);
check("new controls use the Chinese overlay",r.localized);
check("number allocation sees every scope in its collection",r.acrossScopes);
check("linked preset info does not select an option",r.dropdownInfo && r.dropdownInert);
check("management confirms deletion and reuses the free label",r.firstDeleteInert && r.deleted && r.reused);
check("old and custom labels do not occupy numeric candidates",r.exact==='01');
check("allocation fills exact holes",r.gap==='02');
check("minimum width grows past 99 and 999",JSON.stringify(r.growth)==='["100","1000"]');
check("new and duplicate share numbering with distinct identities",JSON.stringify(r.names)==='["01","02"]' && r.stable);
check("info reads contents without selecting or changing either editor",r.info>10 && r.inert);
check("management expands the existing info card",r.expanded);
check("rename keeps identity and search finds the renamed entry",r.renamed && r.filtered);
check("sort uses the site dropdown",r.noNativeSort);
check("scenario info is inert and scenario copies use numeric labels",r.sceneInert && r.numberedScene);
check("scenario settings can be searched by their saved values",r.settingsSearch);
check("all six preset domains render content info",r.allInfo);
check("file additions use the free number and reimport preserves identity",r.importedName==='01' && r.idempotent);
const frameDefault = await evaluate(`(async () => {
  localStorage.removeItem(presetListKey(WF_BUILDS));
  history.pushState({}, '', '/warframes/Volt/builder'); await route();
  await new Promise(resolve => setTimeout(resolve,600));
  const cfg=wfBarCfg(); cfg.store([]); cfg.setActive(DEFAULT_PRESET_ID); wfApply(wfBlank('volt'));
  const bar=()=>document.getElementById('preset-bar-warframes');
  const offered=()=>ddReg.get('dd-preset-warframes').items.some(p=>p.value===DEFAULT_PRESET_ID);
  const fresh={noneOwned:cfg.load().length===0,visible:offered() && !!bar().querySelector('.pchip.ro'),
    protected:!bar().querySelector('.ren,.del,.unpin'),locked:document.getElementById('wf-mod-block').classList.contains('locked-hard')};
  document.querySelector('#wf-mod-slots .slot').click();
  const first=cfg.load()[0];
  const copied=first?.name==='01' && cfg.active()===first.id && !document.getElementById('wf-mod-block').classList.contains('locked-hard');
  wf.slots[0].mod='intensify'; wfChanged(); flushPresetSaves();
  pickPreset(cfg,DEFAULT_PRESET_ID);
  const restored=cfg.active()===DEFAULT_PRESET_ID && wf.slots.every(s=>!s.mod) && cfg.load()[0].state.slots[0].mod==='intensify';
  const next=newPreset(cfg);
  const numbered=cfg.load().find(p=>p.id===next)?.name==='02';
  deleteOwnedPreset(cfg,next); pickPreset(cfg,DEFAULT_PRESET_ID);
  return {fresh,copied,restored,numbered};
})()`);
check("the Warframe Default is visible without creating an owned preset",frameDefault.fresh.noneOwned && frameDefault.fresh.visible);
check("the Default cannot be renamed, removed or unpinned, and its editor is locked",frameDefault.fresh.protected && frameDefault.fresh.locked);
check("editing the Default forks an editable 01",frameDefault.copied);
check("returning to Default preserves the owned build",frameDefault.restored);
check("new Warframe builds continue with the next numeric label",frameDefault.numbered);
await app.load('/warframes/Volt/builder',2000);
const frameReload=await evaluate(`({active:wfActive,owned:wfBarCfg().load().map(p=>({name:p.name,mod:p.state.slots[0].mod})),locked:document.getElementById('wf-mod-block').classList.contains('locked-hard')})`);
check("a reload retains the chosen Default and the customized 01",frameReload.active==='default' && frameReload.locked
  && frameReload.owned.length===1 && frameReload.owned[0].name==='01' && frameReload.owned[0].mod==='intensify',JSON.stringify(frameReload));
await app.load('/weapons/Torid/builder',8000);
const completeCard = await evaluate(`(async () => {
  await loadWarframeCatalog();
  const w = weaponInfo('torid'), st = blankBuildState();
  const serration = modById('serration'), split = modById('split_chamber'), vital = modById('vital_sense'), exMod = weaponAxes().exilus[0];
  st.slots[0] = { mod: serration.id, pol: 'Madurai', rank: serration.max_rank };
  st.slots[1] = { mod: null, pol: 'Vazarin', rank: null };
  st.slots[2] = { mod: split.id, pol: 'Vazarin', rank: 3 };
  st.slots[3] = { mod: null, pol: null, rank: null };
  st.slots[4] = { mod: vital.id, pol: null, rank: vital.max_rank };
  st.slots[EXILUS] = { mod: exMod.id, pol: 'Naramon', rank: exMod.max_rank };
  st.arcane = ['primary_merciless'];
  st.arcaneRank = [3];
  const box = document.createElement('div');
  box.style.width = '560px';
  document.body.appendChild(box);
  box.innerHTML = cardOfState(st, w);
  const inv = box.querySelector('.sb-inv');
  const grid = box.querySelector('.sb-grid');
  const cells = grid ? [...grid.children] : [];
  const indices = cells.map((c) => c.querySelector('.sb-idx')?.textContent);
  const slot1 = cells[0], slot2 = cells[1], slot3 = cells[2], slot4 = cells[3], slot5 = cells[4];
  const gridDisplay = grid ? getComputedStyle(grid).display : '';
  const slot1Height = slot1 ? Math.round(slot1.getBoundingClientRect().height) : 0;
  const idxPos = slot1?.querySelector('.sb-idx') ? getComputedStyle(slot1.querySelector('.sb-idx')).position : '';
  const arcChips = [...box.querySelectorAll('.sb-h')].find((h) => h.textContent === tr('Arcane'))?.nextElementSibling?.querySelectorAll('.sb-chip') || [];
  const boardRow = { mode: 'cycle', mods: [serration.id, split.id + '@3', vital.id, 'point_strike', 'hunter_munitions', 'malignant_force', 'rime_rounds', 'vile_acceleration'], arcanes: ['primary_merciless'] };
  const boardAxes = headlessBoardRowAxes(pageSay(), w, boardRow, {});
  const boardBox = document.createElement('div');
  boardBox.innerHTML = headlessCardOfState(pageSay(), boardAxes, w, () => ({ name: '', section: '' }));
  const boardPlan = headlessPlanWeaponSlots(META, w, boardAxes.slots, () => ({}));
  const enginePlan = await api('/api/forma/plan', {
    weapon: w.id,
    rules: { ...FORMA_RULES_DEFAULT },
    loadouts: [weaponLoadout(boardAxes.slots)],
  });
  const boardPlanParity = Boolean(enginePlan?.ok && enginePlan.fits)
    && boardPlan.investment.forma.regular === enginePlan.regular
    && boardPlan.investment.forma.umbra === enginePlan.umbra
    && boardPlan.investment.forma.omni === enginePlan.omni
    && boardPlan.investment.used <= boardPlan.investment.cap;
  const corruptSummaryOk = (() => {
    const raw = localStorage.getItem(presetListKey(BUILDS));
    try {
      const s = weaponPresetSummary({ id: 'corrupt', scope: 'torid' }, presetSearchNames());
      localStorage.setItem(presetListKey(BUILDS), JSON.stringify([
        { id: 'tomb', scope: 'torid', cloud_sync: false },
        { id: 'good', scope: 'torid', name: '01', state: blankBuildState() },
      ]));
      presetParseCache.clear();
      renderPresetBar();
      const loaded = loadPresetList(BUILDS, 'torid');
      return typeof s === 'string' && loaded.length === 1 && loaded[0].id === 'good';
    } finally {
      if (raw === null) localStorage.removeItem(presetListKey(BUILDS));
      else localStorage.setItem(presetListKey(BUILDS), raw);
      presetParseCache.clear();
      renderPresetBar();
    }
  })();
  const wfSt = wfBlank('volt');
  wfSt.slots[0] = { mod: 'intensify', pol: 'Madurai', rank: 3 };
  wfSt.slots[1] = { mod: 'umbral_intensify', pol: 'Omni', rank: 10 };
  wfSt.slots[2] = { mod: null, pol: 'Vazarin', rank: null };
  const wfBox = document.createElement('div');
  wfBox.innerHTML = warframeLibraryCard(wfSt, 'volt');
  const wfOmniUmbra = wfBox.querySelectorAll('.sb-grid > *')[1];
  box.remove();
  return {
    invText: inv?.textContent || '',
    hasForma: /\\d+ Forma/.test(inv?.textContent || ''),
    cellCount: cells.length,
    indices: JSON.stringify(indices),
    slimStrip: gridDisplay === 'flex' && slot1Height > 0 && slot1Height <= 34 && idxPos === 'absolute',
    slot1Matched: slot1?.classList.contains('sb-chip') && !slot1.classList.contains('partial') && !slot1.querySelector('.sb-rk')
      && !!slot1.querySelector('.sb-cost.matched .sb-spol img.pol')
      && slot1.querySelector('.sb-base')?.textContent === '14→' && slot1.querySelector('.sb-eff')?.textContent === '7',
    slot2EmptyPol: slot2?.classList.contains('sb-slot-empty') && slot2.classList.contains('has-pol') && !!slot2.querySelector('.sb-empty-pol img.pol'),
    slot3Partial: slot3?.classList.contains('partial') && slot3.querySelector('.sb-rk.partial')?.textContent === 'R3/5' && !!slot3.querySelector('.sb-rbar')
      && !!slot3.querySelector('.sb-cost.mismatched .sb-spol img.pol')
      && slot3.querySelector('.sb-base')?.textContent === '13→' && slot3.querySelector('.sb-eff')?.textContent === '16',
    slot4EmptyBare: slot4?.classList.contains('sb-slot-empty') && !slot4.classList.contains('has-pol') && slot4.querySelector('.sb-empty-mark')?.textContent === '—',
    slot5Unpolarized: !!slot5?.querySelector('.sb-cost:not(.matched):not(.mismatched) .sb-spol.unpol')
      && !slot5.querySelector('.sb-base') && slot5.querySelector('.sb-eff')?.textContent === '9',
    arcPartial: arcChips.length === 1 && arcChips[0].classList.contains('partial') && arcChips[0].querySelector('.rk.partial')?.textContent === 'R3/5',
    boardPlanned: /\\d+ Forma/.test(boardBox.querySelector('.sb-inv')?.textContent || '')
      && !!boardBox.querySelector('.sb-cost.matched .sb-spol img.pol')
      && boardBox.querySelectorAll('.sb-grid > *').length === 8 && boardBox.querySelector('.sb-rk.partial')?.textContent === 'R3/5',
    boardPlanParity,
    corruptSummaryOk,
    wfComplete: !!wfBox.querySelector('.sb-inv') && wfBox.querySelectorAll('.sb-grid > *').length === 8 && wfBox.querySelector('.sb-rk.partial')?.textContent === 'R3/5',
    omniUmbraNeutral: !!wfOmniUmbra?.querySelector('.sb-cost:not(.matched):not(.mismatched) .sb-spol img.pol')
      && !wfOmniUmbra.querySelector('.sb-base') && wfOmniUmbra.querySelector('.sb-eff')?.textContent === '16',
  };
})()`);
check("info card shows capacity and Forma summary for polarized builds", completeCard.hasForma && completeCard.invText.includes('/'), completeCard.invText);
check("info card uses compact single-row flow strips with zero-footprint corner indices", completeCard.slimStrip, JSON.stringify(completeCard));
check("info card draws all 8 main slots in 1..8 order including empty slots and polarities",
  completeCard.cellCount === 8 && completeCard.indices === '["1","2","3","4","5","6","7","8"]' && completeCard.slot2EmptyPol && completeCard.slot4EmptyBare,
  JSON.stringify(completeCard));
check("info card shows slot polarity, base-to-effective drain (green/white/red), and only highlights non-max ranks",
  completeCard.slot1Matched && completeCard.slot3Partial && completeCard.slot5Unpolarized && completeCard.arcPartial, JSON.stringify(completeCard));
check("unpolarized board rows plan real Forma counts and slot polarities matching /api/forma/plan",
  completeCard.boardPlanned && completeCard.boardPlanParity, JSON.stringify(completeCard));
check("preset bars survive state-less presets and filter off-sync tombstones", completeCard.corruptSummaryOk, JSON.stringify(completeCard));
check("Warframe info cards show capacity, Forma, neutral Omni+Umbra drain and non-max ranks", completeCard.wfComplete && completeCard.omniUmbraNeutral, JSON.stringify(completeCard));
await app.finish("preset naming and info stay consistent across collections");
