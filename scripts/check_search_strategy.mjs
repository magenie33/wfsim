import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createContext, runInContext } from "node:vm";
import { headlessRivenGainRequest, headlessBoardLeader, headlessWarmStarts, headlessResolveWarmPlan } from "../mcp/headless.js";
import { questionId } from "../worker/task_contract.js";

const source = name => readFileSync(`web/src/static/app/${name}.js`, "utf8");
const scope = createContext({ console });
for (const name of ["83-headless-card", "92-riven-input", "87-headless", "78-optimizer-page", "80-optimizer-preset", "08-checkpoint-api"]) runInContext(source(name), scope);
const read = text => JSON.parse(runInContext(`JSON.stringify(${text})`, scope));
runInContext(`
  const presetWeapon = () => "test";
  const META = {
    weapons: [{ id: "test", modes: ["base"], mods: ["heat_card", "cold_card", "electric_card", "toxin_card"],
      evolutions: [{ tier: 1, options: [{ id: "first" }, { id: "second" }] }] }],
    search_presets: {
      default_strategy: "regular",
      strategies: [
        { id: "regular", name: "Regular strategy" },
        { id: "four_elements", name: "Four elements strategy" }
      ],
      element_starts: [["heat_card"], ["cold_card"], ["electric_card"], ["toxin_card"]],
      presets: [{ id: "riven_appraisal", riven: true, finalists: 1, candidate_runs: 10, search_strategy: "four_elements" }]
    },
    mod_pools: { rifle: ["heat_card", "cold_card", "electric_card", "toxin_card"].map(id => ({ id, max_rank: 3 })) },
    benchmarks: [{ id: "test_ruler", scenario: { duration: 10, runs: 1000 } }],
    defaults: {}, riven_rules: { max_rank: 8 }
  };
  const select = { value: "", innerHTML: "" };
  const elements = {
    weapon: { value: "test" }, "opt-search-strategy": select,
    "opt-results": { innerHTML: "" }, "opt-cancel": { addEventListener() {} }
  };
  const $ = id => elements[id] || null;
  const tr = text => text, DT = text => text;
  const escHtml = text => String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;");
  let opt = { starts: [], limits: null }, optRun = { candidate_runs: 10, finalists: 10 };
  const OPT_RUN_DEFAULTS = { finalists: 10 };
  normalizeLimits = limits => JSON.parse(JSON.stringify(limits || { exclude: { mods: [] } }));
  const normalizeStart = start => JSON.parse(JSON.stringify(start));
  const blankStart = () => headlessBuiltinStarts(META, "test")[0];
  const startsPayload = () => opt.starts.map(start => headlessStartPayload(META, start));
  const rivenPayload = () => [], everyRank = () => ({ mods: [], arcanes: [] });
  const mode = "base", valence = { element: "", bonus: 0 }, assembly = null;
  const buildPayload = () => ({ weapon: $("weapon").value, mode, mods: [], rivens: rivenPayload(), valence_element: valence.element, valence_bonus: valence.bonus });
  const evoSel = { 1: "second" };
  const slots = [], STANCE = 9, slotModId = () => null;
  let activeScenario = null;
  const scenarioNamed = id => id ? { builtin: id } : null, benchList = () => META.benchmarks, simRuns = () => 73;
  const theFight = (overrides = {}) => ({ duration: 10, runs: simRuns(), ...overrides }), startPayload = start => headlessStartPayload(META, start);
  const currentSimulationRequest = over => ({ ...theFight(over), ...buildPayload() });
  let updates = 0;
  updateOptEstimate = () => { updates++; };
  const document = { activeElement: null };
  const optimizationFinalStage = () => false;
  const optimizationTaskProgress = () => ({ phase: "Optimization", count: "", detail_html: "" });
  const watchOptimizationClocks = () => {};
`, scope);

const blank = read(`headlessBuiltinStarts(META, "test")`);
assert.equal(blank.length, 1);
assert.ok(blank[0].build.slots.every(slot => slot.mod == null));
assert.deepEqual(blank[0].fixed, []);
const pinned = read(`headlessBuiltinStarts(META, "test", "riven:R", { 1: "second" })`);
assert.equal(pinned.length, 1);
assert.deepEqual(pinned[0].build.slots.filter(slot => slot.mod).map(slot => slot.mod), ["riven:R"]);
assert.deepEqual(pinned[0].fixed, ["mods:0"]);
assert.deepEqual(pinned[0].build.evoSel, { 1: "second" });
const appraisal = read(`headlessRivenGainRequest(META, { weapon: "test", ruler: "test_ruler", card: {}, rivenId: "R" }).request`);
assert.equal(appraisal.strategy, "quick");
assert.equal(appraisal.search_strategy, "four_elements");
assert.equal(appraisal.starts.length, 1);
assert.deepEqual(appraisal.starts[0].slots.filter(Boolean), ["riven:R"]);
assert.deepEqual(appraisal.starts[0].fixed, [{ kind: "mods", idx: 0 }]);
assert.deepEqual(JSON.parse(JSON.stringify(headlessRivenGainRequest(read("META"),
  { weapon: "test", ruler: "test_ruler", card: {}, rivenId: "R" }).request)), appraisal);
runInContext(`applyOptState(builtinSearchState(META.search_presets.presets[0], "riven:R"));`, scope);
assert.equal(read(`optimizeBody().search_strategy`), appraisal.search_strategy);
assert.equal(Object.hasOwn(read(`optimizeBody()`), "stance"), false, "the builder's stance must not fix every search start");
assert.equal(Object.hasOwn(appraisal, "stance"), false, "ordinary headless appraisals search the stance slot");
assert.equal(read(`optimizeBody().starts.length`), 1);
assert.deepEqual(read(`optimizeBody().starts[0].fixed`), appraisal.starts[0].fixed);
assert.equal(read(`optimizeBody().runs`), 73);
runInContext('activeScenario = "test_ruler";', scope);
assert.equal(read(`optimizeBody().runs`), 1000);
runInContext('activeScenario = null;', scope);
console.log("  ok  built-ins and headless appraisal supply one user start, retaining its riven and evolutions");

runInContext(`
  META.weapons.push({ ...META.weapons[0], id: "valkyr_talons", fixed_stance: "hysteria" });
  elements.weapon.value = "valkyr_talons";
`, scope);
const fixedAppraisal = read(`headlessRivenGainRequest(META, { weapon: "valkyr_talons", ruler: "test_ruler", card: {}, rivenId: "R" })`);
const fixedPage = read("optimizeBody()");
assert.equal(fixedPage.weapon, fixedAppraisal.request.weapon);
assert.equal(Object.hasOwn(fixedAppraisal.request, "stance"), Object.hasOwn(fixedPage, "stance"),
  "fixed-stance appraisals must send the same stance axis as the actual page");
assert.equal(fixedAppraisal.request.stance, fixedPage.stance);
assert.equal(fixedAppraisal.context.stance, "hysteria", "fixed stance remains part of the build context");
assert.deepEqual(JSON.parse(JSON.stringify(headlessRivenGainRequest(read("META"),
  { weapon: "valkyr_talons", ruler: "test_ruler", card: {}, rivenId: "R" }))), fixedAppraisal);
runInContext('META.weapons.pop(); elements.weapon.value = "test";', scope);
console.log("  ok  fixed Hysteria appraisals match the page request and retain their fixed build context");

const card = { bonuses: [{ id: "critical_damage", roll: 1.07 }, { id: "multishot", roll: 0.94 }],
  malus: { id: "status_duration", roll: 1.03 }, rank: 8, polarity: "madurai" };
scope.identityCard = card;
runInContext(`
  const savedClock = Date.now, savedRandom = Math.random;
  let identityClock = 1700000000000;
  Date.now = () => identityClock++;
  Math.random = () => 0.25;
`, scope);
const freeze = () => read(`headlessRivenGainRequest(META, { weapon: "test", ruler: "test_ruler", card: identityCard })`);
const firstFreeze = freeze(), secondFreeze = freeze();
runInContext(`Date.now = savedClock; Math.random = savedRandom;`, scope);
assert.deepEqual(firstFreeze, secondFreeze, "separate appraisals of the same inputs must freeze the same question");
const meta = read("META");
const wire = value => JSON.parse(JSON.stringify(value));
const frozen = wire(headlessRivenGainRequest(meta, { weapon: "test", ruler: "test_ruler", card }));
assert.deepEqual(frozen, firstFreeze, "the bot and page share default request identity");
const identity = await questionId("optimize", frozen);
assert.equal(await questionId("optimize", secondFreeze), identity);
const riven = frozen.request.rivens[0];
assert.equal(frozen.request.starts[0].slots[0], `riven:${riven.id}`);
assert.deepEqual(Object.keys(frozen.context.rivens), [`riven:${riven.id}`]);
for (const change of [
  copy => { copy.bonuses[0].roll = 1.08; }, copy => { copy.bonuses[0].id = "damage"; },
  copy => { copy.malus.roll = 1.02; }, copy => { copy.malus.id = "zoom"; },
  copy => { copy.rank = 7; }, copy => { copy.polarity = "naramon"; },
]) {
  const changed = structuredClone(card); change(changed);
  const other = wire(headlessRivenGainRequest(meta, { weapon: "test", ruler: "test_ruler", card: changed }));
  assert.notEqual(await questionId("optimize", other), identity, "card values must remain distinct questions");
}
for (const key of ["weapon", "duration", "runs", "seed", "candidate_runs", "search_strategy"]) {
  const changed = structuredClone(frozen);
  changed.request[key] = typeof changed.request[key] === "number" ? changed.request[key] + 1 : "other";
  assert.notEqual(await questionId("optimize", changed), identity, `${key} remains part of the question`);
}
for (const id of ["saved-card-A", "saved-card-B"]) {
  const explicit = headlessRivenGainRequest(meta, { weapon: "test", ruler: "test_ruler", card, rivenId: id });
  assert.equal(explicit.request.rivens[0].id, id, "owned card references are preserved");
  const normalized = JSON.parse(JSON.stringify(explicit).replaceAll(id, riven.id));
  assert.deepEqual(normalized, JSON.parse(JSON.stringify(frozen)), "only the task-local name differs");
}
console.log("  ok  fresh appraisal identity is deterministic; card values, fight and explicit saved-card references stay distinct");

runInContext(`
  const legacy = {
    starts: [
      { build: { weapon: "test", slots: [{ mod: "heat_card", rank: 2 }, { mod: null }] }, fixed: ["mods:1"] },
      { build: { weapon: "test", slots: [{ mod: "cold_card" }] }, fixed: ["mods:0"] }
    ],
    final: { build: { weapon: "test", slots: [{ mod: "heat_card" }] }, fixed: ["mods:0"] },
    limits: { exclude: { mods: ["excluded_card"] } }, candidate_runs: 1, finalists: 3
  };
  applyOptState(legacy);
  renderOptStrategy();
`, scope);
assert.equal(read(`optimizeBody().strategy`), "quick");
assert.equal(read(`optimizeBody().search_strategy`), "four_elements");
assert.equal(read(`snapshotOpt().search_strategy`), "smart_warm");
assert.deepEqual(read(`snapshotOpt().starts`), read(`legacy.starts`));
assert.deepEqual(read(`snapshotOpt().final`), read(`legacy.final`));
assert.deepEqual(read(`optimizeBody().limits`), read(`legacy.limits`));
assert.match(read(`select.innerHTML`), /value="smart_warm" selected>Smart warm-start strategy/);
runInContext(`select.value = "regular"; select.onchange();`, scope);
assert.equal(read(`optimizeBody().search_strategy`), "regular");
assert.equal(read(`snapshotOpt().search_strategy`), "regular");
runInContext(`select.value = "four_elements"; select.onchange();`, scope);
assert.equal(read(`optimizeBody().search_strategy`), "four_elements");
assert.equal(read(`snapshotOpt().search_strategy`), "four_elements");
assert.deepEqual(read(`snapshotOpt().starts`), read(`legacy.starts`));
assert.deepEqual(read(`snapshotOpt().final`), read(`legacy.final`));
assert.deepEqual(read(`optimizeBody().limits`), read(`legacy.limits`));
runInContext(`applyOptState(blankOpt()); renderOptStrategy();`, scope);
assert.equal(read(`optimizeBody().starts.length`), 1);
assert.equal(read(`optimizeBody().search_strategy`), "four_elements");
assert.equal(read(`snapshotOpt().search_strategy`), "smart_warm");
assert.match(read(`select.innerHTML`), /value="smart_warm" selected>Smart warm-start strategy/);
assert.equal(read(`select.innerHTML.includes("Saved starts only")`), false);
console.log("  ok  smart_warm is the default (falling back to four_elements without a board leader) and switching strategies preserves saved starts, pins and constraints");

// Smart warm-start: leader selection, data-driven archetype branches, pins/limits, and riven safety net.
{
  const warmMeta = {
    weapons: [
      {
        id: "warm_rifle", slot: "primary", modes: ["base", "cycle"], mod_pools: ["rifle"],
        arcane_pools: ["primary"], valence: { elements: ["heat", "cold", "toxin"], min: 25, max: 60 },
        evolutions: [
          { tier: 1, options: [{ id: "evo_crit", desc: ["+20% Critical Chance"] }, { id: "evo_flat", desc: ["+10 Base Damage"] }] },
          { tier: 2, options: [{ id: "evo_attrition", desc: ["50% chance to deal +2000% damage on non-critical hits"] }, { id: "evo_other", desc: ["+30% Reload"] }] },
        ],
      },
      {
        id: "warm_melee", slot: "melee", modes: ["base", "heavy"], mod_pools: ["melee"], arcane_pools: ["melee"],
      },
    ],
    mod_pools: {
      rifle: [
        { id: "galvanized_chamber", drain: 16, max_rank: 10, family: "multishot", effects: ["+80% multishot"] },
        { id: "primary_acuity", drain: 11, max_rank: 10, effects: ["+350% weak point damage"], desc_ranks: ["Multishot cannot be modified"] },
        { id: "semi_rifle_cannonade", drain: 11, max_rank: 5, effects: ["+240% base damage"], desc_ranks: ["Fire rate cannot be modified"] },
        { id: "vile_acceleration", drain: 9, max_rank: 5, effects: ["+90% fire rate", "\u221215% base damage"] },
        { id: "speed_trigger", drain: 9, max_rank: 5, effects: ["+60% fire rate"] },
        { id: "serration", drain: 14, max_rank: 10, effects: ["+165% base damage"] },
        { id: "vital_sense", drain: 9, max_rank: 5, effects: ["+120% crit damage"] },
        { id: "point_strike", drain: 9, max_rank: 5, effects: ["+150% crit chance"] },
        { id: "rime_rounds", drain: 7, max_rank: 3, element: "cold", effects: ["+60% cold"] },
        { id: "thermite_rounds", drain: 7, max_rank: 3, element: "heat", effects: ["+60% heat"] },
      ],
      melee: [
        { id: "blood_rush", drain: 14, max_rank: 10, effects: ["+40% crit chance per melee combo"], desc_ranks: ["Stacks with Combo Multiplier"] },
        { id: "killing_blow", drain: 11, max_rank: 5, effects: ["+120% heavy attack damage"], desc_ranks: ["+120% Heavy Attack Damage"] },
        { id: "shocking_touch", drain: 11, max_rank: 5, element: "electricity", effects: ["+90% electricity"] },
        { id: "pressure_point", drain: 9, max_rank: 5, effects: ["+120% base damage"] },
      ],
    },
    arcanes: [
      { id: "primary_crux", slot: "primary", max_rank: 5 },
      { id: "primary_deadhead", slot: "primary", max_rank: 5 },
      { id: "melee_influence", slot: "melee", max_rank: 5 },
      { id: "melee_exposure", slot: "melee", max_rank: 5 },
    ],
    search_presets: {
      element_starts: [["thermite_rounds"], ["rime_rounds"]],
      presets: [{ id: "riven_appraisal", riven: true, finalists: 1, candidate_runs: 10, search_strategy: "four_elements" }],
    },
    benchmarks: [
      { id: "standard_single_target", primary: true, scenario: { duration: 180, runs: 1000 } },
      { id: "standard_multi_target", scenario: { duration: 180, runs: 1000 } },
    ],
    defaults: { runs: 1000 }, riven_rules: { max_rank: 8 },
  };
  const rifleRows = [
    { benchmark: "standard_single_target", riven: { bonuses: ["multishot"] }, score: 999, mode: "cycle", mods: ["serration"] },
    { benchmark: "standard_single_target", riven: null, score: 120, mode: "cycle", valence: "heat", arcanes: ["primary_crux"],
      evolutions: ["evo_crit", "evo_other"], mods: ["galvanized_chamber", "semi_rifle_cannonade", "vital_sense", "point_strike"] },
    { benchmark: "standard_multi_target", riven: null, score: 80, mode: "base", mods: ["serration"] },
  ];
  assert.equal(headlessBoardLeader(warmMeta, "warm_rifle", rifleRows, "standard_single_target").score, 120);
  assert.equal(headlessBoardLeader(warmMeta, "warm_rifle", rifleRows, "demolisher").score, 120, "falls back to primary benchmark when target ruler has no rows");
  assert.equal(headlessBoardLeader(warmMeta, "warm_rifle", [rifleRows[0]], "standard_single_target"), null, "ignores riven rows");

  const leader = headlessBoardLeader(warmMeta, "warm_rifle", rifleRows, "standard_single_target");
  const warmRifle = headlessWarmStarts(warmMeta, "warm_rifle", leader, {});
  assert.ok(warmRifle.length >= 4, "emits leader + mode + acuity + cannonade->fr+dmg + attrition branches");
  assert.ok(warmRifle.some(s => s.build.mode === "base"), "mode branch flips cycle -> base");
  assert.ok(warmRifle.some(s => s.build.slots.some(x => x.mod === "primary_acuity") && !s.build.slots.some(x => x.mod === "galvanized_chamber")),
    "multishot -> acuity branch strips multishot");
  assert.ok(warmRifle.some(s => !s.build.slots.some(x => x.mod === "semi_rifle_cannonade")
    && s.build.slots.some(x => x.mod === "speed_trigger") && s.build.slots.some(x => x.mod === "serration")),
    "cannonade -> fire_rate + base_damage joint hop avoids malus fire rate mod");
  const attrition = warmRifle.find(s => Object.values(s.build.evoSel).includes("evo_attrition"));
  assert.ok(attrition, "non-crit evolution branch emitted");
  assert.ok(!attrition.build.slots.some(x => x.mod === "vital_sense" || x.mod === "point_strike"), "non-crit branch clears crit mods");
  assert.deepEqual(attrition.build.arcane, ["none"], "non-crit branch clears unpinned arcanes");
  assert.ok(!Object.values(attrition.build.evoSel).includes("evo_crit"), "non-crit branch switches away from crit-chance tier evo");

  const warmRivenReq = headlessRivenGainRequest(warmMeta, {
    weapon: "warm_rifle", ruler: "standard_single_target",
    card: { bonuses: [{ id: "multishot", roll: 1.0 }, { id: "critical_damage", roll: 1.0 }], malus: { id: "critical_chance", roll: 1.0 } },
    rivenId: "R", leader,
  }).request;
  assert.equal(warmRivenReq.search_strategy, "regular");
  assert.ok(warmRivenReq.starts.length >= 5, "non-melee riven warm search includes archetype branches + blank safety net");
  assert.ok(warmRivenReq.starts.every(s => s.slots[0] === "riven:R" && s.fixed.some(f => f.kind === "mods" && f.idx === 0)),
    "every warm riven start pins the riven in slot 0");
  assert.ok(warmRivenReq.starts.some(s => s.slots.filter(Boolean).length === 1 && s.slots[0] === "riven:R"),
    "non-melee riven warm search retains one blank riven-pinned safety net");

  const meleeLeader = { benchmark: "standard_single_target", riven: null, score: 50, mode: "base", arcanes: ["melee_exposure"],
    mods: ["blood_rush", "pressure_point"] };
  const warmMeleeRiven = headlessRivenGainRequest(warmMeta, {
    weapon: "warm_melee", ruler: "standard_single_target",
    card: { bonuses: [{ id: "critical_damage", roll: 1.0 }, { id: "attack_speed", roll: 1.0 }], malus: null },
    rivenId: "MR", leader: meleeLeader,
  }).request;
  assert.equal(warmMeleeRiven.search_strategy, "regular");
  assert.ok(warmMeleeRiven.starts.some(s => s.mode === "heavy" && !s.slots.includes("blood_rush")), "melee light -> heavy strips combo mods");
  assert.ok(warmMeleeRiven.starts.some(s => s.arcane[0] === "melee_influence" && s.slots.includes("shocking_touch")), "melee influence branch seeds electricity");
  assert.ok(!warmMeleeRiven.starts.some(s => s.slots.filter(Boolean).length === 1), "melee skips blank safety net");

  const restricted = headlessResolveWarmPlan(warmMeta, {
    weapon: "warm_rifle", leader,
    starts: [{ build: { weapon: "warm_rifle", slots: Array.from({ length: 10 }, () => ({ mod: null, rank: null })) }, fixed: [] }],
    limits: { require: { mods: [] }, exclude: { mods: ["primary_acuity", "vital_sense"], arcanes: ["primary_crux"], evolutions: ["evo_attrition"], modes: ["base"], valence: [] }, mods: 6, exilus: false, arcane_seats: [true] },
  });
  assert.equal(restricted.warm, true);
  assert.equal(restricted.search_strategy, "regular");
  assert.ok(restricted.starts.every(s => !s.slots.includes("primary_acuity") && !s.slots.includes("vital_sense")
    && s.arcane[0] !== "primary_crux" && !s.evolutions.includes("evo_attrition") && s.mode !== "base"
    && s.slots.slice(0, 8).filter(Boolean).length <= 6), "warm plan strictly obeys all exclusions and slot limits");
  console.log("  ok  smart warm-start planner handles leader selection, archetype branches, melee, riven safety net, and limits");
}

runInContext(`renderOptProgress({ phase: "running", rounds: 0, starts: [
  { start: 0, branch: "original", branch_index: 0, settled: true },
  { start: 0, branch: "heat", branch_index: 1, settled: false },
  { start: 0, branch: "heat", branch_index: 2, settled: false },
  { start: 1, branch: "cold", branch_index: 3, settled: true }
] });`, scope);
const progress = read(`elements["opt-results"].innerHTML`);
assert.match(progress, /2 of 4 branches settled/);
assert.equal((progress.match(/start 1 · heat/g) || []).length, 2);
assert.match(progress, /start 2 · cold/);
assert.doesNotMatch(progress, /start [34]/);
runInContext(`renderOptProgress({ phase: "running", rounds: 0, starts: [{ settled: true }, { settled: false }] });`, scope);
assert.match(read(`elements["opt-results"].innerHTML`), /1 of 2 starts settled/);
assert.match(read(`elements["opt-results"].innerHTML`), /start 2:/);
console.log("  ok  branch progress retains original start indexes and distinguishes branches from user starts");

const compute = source("73-compute"), computeAt = compute.indexOf("function computeLanes(");
runInContext(compute.slice(computeAt, compute.indexOf("\n}\n", computeAt) + 3), scope);
runInContext(`
  const computeBox = { children: [0, 1].map(() => {
    const label = { textContent: "" }, bar = { style: {} };
    return { label, classList: { toggle() {} }, querySelector: name => name === "span" ? label : bar };
  }) };
  computeLanes(computeBox, [
    { start: 0, branch: "heat", settled: true },
    { start: 0, branch: "cold", settled: true }
  ]);
`, scope);
assert.deepEqual(read(`computeBox.children.map(child => child.label.textContent)`), [
  "start 1 · heat · settled", "start 1 · cold · settled"
]);
console.log("  ok  compute-page lanes retain the same original start and branch labels");

runInContext(`
  const result = (score, start, branch) => ({
    mods: [String(score)], kill_progress: score, from_starts: [{ start, branch }]
  });
  const parts = [
    { ok: true, search_strategy: "four_elements", starts: 1, branches: 2, finalists: 3,
      results: [result(4, 0, "original")], start_results: [{ start: 0, result: result(4, 0, "original") }] },
    { ok: true, search_strategy: "four_elements", starts: 2, branches: 2, finalists: 3,
      results: [result(7, 0, "heat"), result(3, 1, "cold")],
      start_results: [{ start: 0, result: result(7, 0, "heat") }, { start: 1, result: result(3, 1, "cold") }] },
    { ok: true, search_strategy: "four_elements", starts: 1, branches: 1, finalists: 3,
      results: [], failed_starts: [{ start: 1, why: "no legal build" }],
      failed_branches: [{ start: 1, branch: "toxin", why: "no legal build" }] }
  ];
`, scope);
const opposed = read(`woptMerge([1, 2].map(kills => {
  const dps = 1000 / kills, row = { mods: [String(kills)], kill_progress: kills, dps, rank_pair: [dps, kills] };
  return { results: [row], start_results: [{start: 0, result: row}] };
}))`);
assert.equal(opposed.results[0].dps, 1000);
assert.equal(opposed.start_results[0].result.dps, 1000);
assert.equal(read(`woptMerge([{results: [
  {mods: ["a", "b"], candidate_id: "slot-one", rank_pair: [1, 0]},
  {mods: ["b", "a"], candidate_id: "slot-two", rank_pair: [2, 0]}
]}]).results.length`), 2, "distinct engine candidates survive a shard merge");
const merged = read(`woptMerge(parts)`);
assert.equal(merged.starts, 2);
assert.equal(merged.branches, 5);
assert.deepEqual(merged.failed_starts, []);
assert.deepEqual(merged.failed_branches, [{ start: 1, branch: "toxin", why: "no legal build" }]);
assert.deepEqual(read(`woptMerge([parts[2]], { search_strategy: "four_elements", starts: [{}, {}] }).failed_starts`),
  [{ start: 1, why: "no legal build" }]);
assert.deepEqual(merged.start_results.map(answer => [answer.start, answer.result.kill_progress]), [[0, 7], [1, 3]]);
assert.equal(read(`woptMerge(parts.map(({ search_strategy, ...part }) => part)).starts`), 4);
assert.equal(read(`woptMerge([{ starts: 1, branches: 2 }, { starts: 1, branches: 3 }],
  { search_strategy: "four_elements", starts: [{}, {}] }).starts`), 2);
console.log("  ok  fleet merging counts distinct original starts, sums branches and retains each start's best answer");

const workers = [];
const fleet = createContext({
  performance, Date, poolSize: () => 2,
  computeRun: async (_, work, live) => live() ? work() : { cancelled: true },
  watchSilence: () => ({ heard() {}, start() {}, done() {}, clear() {} }),
  spawnEngine: () => {
    const worker = { postMessage() {}, terminate() {} };
    workers.push(worker); return worker;
  }
});
runInContext("let wopt = null, woptNextId = 1;", fleet);
runInContext(source("08-checkpoint-api"), fleet);
runInContext(`woptStart({ strategy: "descent", search_strategy: "four_elements", starts: [{}, {}] });`, fleet);
workers[0].onmessage({ data: { kind: "progress", payload: {
  phase: "searching", starts: [{ start: 0, branch: "heat", branch_index: 1 }]
} } });
workers[1].onmessage({ data: { kind: "progress", payload: {
  phase: "searching", starts: [{ start: 0, branch: "cold", branch_index: 2 }, { start: 1, branch: "original", branch_index: 3 }]
} } });
const lanes = JSON.parse(runInContext("JSON.stringify(woptStatus().starts)", fleet));
assert.deepEqual(lanes.map(lane => [lane.start, lane.branch_index]), [[0, 1], [0, 2], [1, 3]]);
console.log("  ok  sharded progress includes all branches without renumbering original starts");
