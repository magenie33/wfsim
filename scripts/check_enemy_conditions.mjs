// Exercise batch edits and the scenario document consumed by both calculation pages.
import {openApp} from "./cdp.mjs";

const app = await openApp();
try {
  await app.load("/weapons/Braton/simulator");
  const result = await app.evaluate(`(() => {
    pickPreset(scenarioBarCfg(), "standard_single_target");
    copyActiveScenario();
    setScenarioFields({formation:[{id:"e2",enemy:sim.enemy,at:[2,3]}]});
    const host = $("sim-enemy-conditions");
    const edit = (selector,value) => {
      const node = host.querySelector(selector);
      node.value = value;
      node.dispatchEvent(new Event("change",{bubbles:true}));
    };
    const field = (key,value) => edit('[data-condition="'+key+'"]',value);
    field("armor_strip_pct",75);
    host.querySelector('[data-target="0"]').click();
    field("shield_strip_pct",50);
    edit("[data-status-name]","slash");
    field("stacks",3);
    field("damage_per_tick",500);
    field("mode","fixed");
    field("count",0);
    const saved = snapshotScenario();
    applyScenario(saved);
    const fight = theFight();
    return {primary:fight.starting_conditions,second:fight.formation[0].starting_conditions,
      correctPlace:$("scenario-buffs-section").nextElementSibling.id === "scenario-enemy-conditions-section",
      total:host.querySelector(".sim-hint")?.textContent};
  })()`);
  app.check("enemy starting conditions follow starting buffs", result.correctPlace);
  app.check("changing one selected target preserves the batch armor setting",
    result.primary.armor_strip_pct === 75 && result.primary.shield_strip_pct == null &&
    result.second.armor_strip_pct === 75 && result.second.shield_strip_pct === 50);
  app.check("the scenario round trip retains fixed zero and the external damage unit",
    result.second.fixed_types === 0 && result.second.statuses.slash.stacks === 3 &&
    result.second.statuses.slash.damage_per_tick === 500 && result.total.includes("1500"));
  await app.finish("enemy starting conditions persist per body");
} finally {
  await app.close();
}
