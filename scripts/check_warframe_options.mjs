// Conditional Warframe semantic build options (emissive_element via Chromatic Blade)
// across the Warframe builder, Exalted weapon builder, quick calc and optimizer.
import { openApp } from "./cdp.mjs";

const app = await openApp({ boot: 12000 });
const { evaluate, check } = app;

const r = await evaluate(`(async () => {
  const sleep = (ms) => new Promise((res) => setTimeout(res, ms));
  localStorage.clear();

  // 1. Warframe page: Excalibur Umbra without Chromatic Blade has no visible options.
  history.pushState({}, "", "/warframes/Excalibur_Umbra/builder");
  route();
  await sleep(2500);

  const beforeHidden = !!document.getElementById("wf-options") && document.getElementById("wf-options").hidden;

  // Create an editable build by equipping Chromatic Blade in slot 0.
  const cfg = wfBarCfg();
  const st = wfBlank("excalibur_umbra");
  st.slots[0].mod = "chromatic_blade";
  const created = presetEntry("ChromaTest", st);
  cfg.store([created]);
  cfg.setActive(created.id);
  wfApply(created.state);
  await sleep(600);

  const optsEl = document.getElementById("wf-options");
  const shownWithAug = !!optsEl && !optsEl.hidden;
  const pills = [...document.querySelectorAll("#wf-options [data-wf-opt-val]")].map((b) => b.dataset.wfOptVal);
  const defaultSel = (document.querySelector("#wf-options [data-wf-opt-val].sel") || {}).dataset?.wfOptVal || "";

  // Click Electricity directly (no colour picker).
  document.querySelector('#wf-options [data-wf-opt-val="electricity"]').click();
  await sleep(600);
  const afterElecPayload = wfPayload();

  // Helminth over slot 4 sheds Chromatic Blade and hides #wf-options.
  const stHelminth = JSON.parse(JSON.stringify(wf));
  stHelminth.helminth = { slot: 4, ability: "roar" };
  wfShedAugments(stHelminth);
  const shedActive = wfActiveOptions(stHelminth).length;

  // 2. Exalted Blade page: links ChromaTest and shows #emissive-block with Electricity.
  history.pushState({}, "", "/weapons/Exalted_Blade/builder");
  route();
  await sleep(2500);

  const emBlock = document.getElementById("emissive-block");
  const emShown = !!emBlock && !emBlock.hidden;
  const emCurrent = (activeWeaponEmissive("exalted_blade", buildWielder) || {}).value || "";
  const panelDmg = (p) => Object.fromEntries((((p.forms || [])[0] || {}).parts?.[0]?.damage || []).map((d) => [String(d.type || "").toLowerCase(), Number(d.amount) || 0]));
  const panelElec = await api("/api/panel", { ...buildPayload(), form: mode });
  const cands = await gainCandidates({ kind: "emissive_element", idx: 0 });
  const candIds = cands.map((c) => c.id);

  // Switch to Toxin directly from Exalted Blade and confirm Warframe preset + panel sync.
  setWeaponEmissive("toxin");
  await sleep(400);
  const panelToxin = await api("/api/panel", { ...buildPayload(), form: mode });
  const syncedWf = (presetListWithIds(WF_BUILDS, "excalibur_umbra").find((p) => p.id === created.id) || {}).state?.options?.emissive_element || "";

  // 3. Optimizer tab: Limits offers all 4 emissive elements and Start Edit pins #emissive-block.
  history.pushState({}, "", "/weapons/Exalted_Blade/optimizer");
  route();
  await sleep(1000);
  const limitRows = [...document.querySelectorAll('#opt-limits .opt[data-axis="emissive_element"]')].map((x) => x.dataset.id);

  editStart(0);
  await sleep(600);
  const hasStartPin = !!document.querySelector('#emissive-block .bh > .start-pin[data-k="emissive_element:0"]');
  finishStartEdit(false);
  await sleep(400);

  // 4. Plain Excalibur build (no Chromatic Blade) hides #emissive-block.
  const plain = presetEntry("PlainExcal", wfBlank("excalibur_umbra"));
  storePresetList(WF_BUILDS, [created, plain], "excalibur_umbra");
  history.pushState({}, "", "/weapons/Exalted_Blade/builder");
  route();
  await sleep(1200);
  setWielder({ frame: "excalibur_umbra", preset: plain.id });
  await sleep(500);
  const hiddenWhenPlain = !!document.getElementById("emissive-block") && document.getElementById("emissive-block").hidden;

  return {
    beforeHidden, shownWithAug, pills, defaultSel,
    afterElec: afterElecPayload.options?.emissive_element || "",
    shedActive, emShown, emCurrent,
    elecDmg: panelDmg(panelElec),
    candIds,
    toxinDmg: panelDmg(panelToxin),
    syncedWf, limitRows, hasStartPin, hiddenWhenPlain,
  };
})()`);

check("Warframe options stay hidden without Chromatic Blade", r.beforeHidden === true, String(r.beforeHidden));
check("Chromatic Blade reveals the four primary emissive element choices",
  r.shownWithAug && JSON.stringify(r.pills) === JSON.stringify(["heat", "cold", "electricity", "toxin"]) && r.defaultSel === "heat",
  JSON.stringify({ shown: r.shownWithAug, pills: r.pills, defaultSel: r.defaultSel }));
check("picking Electricity updates the Warframe build payload directly",
  r.afterElec === "electricity", String(r.afterElec));
check("replacing Exalted Blade via Helminth sheds Chromatic Blade and clears active options",
  r.shedActive === 0, String(r.shedActive));
check("Exalted Blade shows #emissive-block with the linked Warframe element",
  r.emShown && r.emCurrent === "electricity", JSON.stringify({ shown: r.emShown, cur: r.emCurrent }));
check("Exalted Blade panel converts base IPS to Electricity",
  (r.elecDmg.electricity || 0) > 200 && !(r.elecDmg.heat || 0) && !(r.elecDmg.slash || 0),
  JSON.stringify(r.elecDmg));
check("quick calc /api/candidates offers the other three emissive elements",
  JSON.stringify(r.candIds) === JSON.stringify(["heat", "cold", "toxin"]),
  JSON.stringify(r.candIds));
check("changing element on Exalted Blade updates panel to Toxin and syncs Warframe preset",
  (r.toxinDmg.toxin || 0) > 200 && !(r.toxinDmg.electricity || 0) && r.syncedWf === "toxin",
  JSON.stringify({ dmg: r.toxinDmg, syncedWf: r.syncedWf }));
check("optimizer limits list all four emissive elements",
  JSON.stringify(r.limitRows) === JSON.stringify(["heat", "cold", "electricity", "toxin"]),
  JSON.stringify(r.limitRows));
check("start editor places a pin on #emissive-block",
  r.hasStartPin === true, String(r.hasStartPin));
check("switching to a Warframe build without Chromatic Blade hides #emissive-block",
  r.hiddenWhenPlain === true, String(r.hiddenWhenPlain));

await app.finish("Warframe emissive options flow across Warframe, Exalted weapon and optimizer");
