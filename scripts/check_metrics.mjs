// SPDX-License-Identifier: AGPL-3.0-or-later
// EVERY METRIC THE ENGINE DECLARES REACHES THE PAGE, and this check does not
// know what they are either.
//
// The check is driven by `/api/meta`: whatever the table holds is
// offered by the Measure control, and picking each one puts ITS unit on the
// headline. Add a metric to the engine and this covers it without being edited.
//
//   node scripts/check_metrics.mjs
//
// Exits non-zero on the first failure.
import { openApp } from "./cdp.mjs";

const app = await openApp({ boot: 12000, base: process.env.WFSIM_BASE });
const { evaluate, check, send, sleep, BASE } = app;

await evaluate("localStorage.clear(); localStorage.setItem('wfsim-lang', 'en')");
await send("Page.navigate", { url: `${BASE}/weapons/Braton_Prime/simulator` });
await sleep(12000);

const table = await evaluate(`(() => ({
  metrics: META.metrics || null,
  fallback: META.metric_default || null,
}))()`);

check("the engine publishes its metric table", Array.isArray(table.metrics) && table.metrics.length >= 2,
  JSON.stringify(table.metrics));
check("...and names one of them the default",
  !!table.fallback && (table.metrics || []).some((m) => m.id === table.fallback),
  String(table.fallback));
check("...and every entry states an id, a field and a unit",
  (table.metrics || []).every((m) => m.id && m.field && m.label && typeof m.per_minute === "boolean" && typeof m.lower_is_better === "boolean"),
  JSON.stringify(table.metrics));

// WHAT THE CONTROL OFFERS, against the table rather than against a literal.
const offered = await evaluate(`(() => {
  const el = document.getElementById('dd-metric');
  if (!el) return null;
  const txt = (el.textContent || '');
  return { present: true, text: txt.trim() };
})()`);
check("the Measure control is on the page", !!(offered && offered.present),
  JSON.stringify(offered));

// Make the scenario editable through the page's own copy control so #dd-metric
// is interactive without bypassing the UI path.
await evaluate(`(async () => {
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const copy = document.getElementById('sim-official-copy');
  if (copy) { copy.click(); await sleep(800); }
})()`);

// EACH METRIC IN TURN: pick through #dd-metric, assert the trigger face and
// reopened .cur highlight immediately (before runSim), then run and check the
// headline unit and trigger face together.
for (const m of table.metrics || []) {
  const label = m.lower_is_better || m.id === "first_shot" ? m.hint + " (" + m.label + ")" : m.label;
  const seen = await evaluate(`(async () => {
    const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
    const pop = () => document.getElementById('dd-popover');
    const dd = document.getElementById('dd-metric');
    dd.click(); await sleep(300);
    const opt = pop().querySelector('.opt[data-v=' + JSON.stringify(${JSON.stringify(m.id)}) + ']');
    if (!opt) return { missingOpt: true };
    opt.click(); await sleep(300);
    const afterPick = document.getElementById('dd-metric');
    const faceBeforeRun = afterPick.querySelector('.dd-v')?.textContent.trim() || null;
    const valBeforeRun = afterPick.value;
    const simBeforeRun = sim.metric;
    afterPick.click(); await sleep(250);
    const curOnReopen = pop().querySelector('.opt.cur')?.dataset.v || null;
    document.body.click(); await sleep(150);
    await runSim();
    await sleep(500);
    const afterRun = document.getElementById('dd-metric');
    const num = document.querySelector('[data-hero]');
    const unit = num && num.querySelector('.hero-unit');
    return {
      faceBeforeRun,
      valBeforeRun,
      simBeforeRun,
      curOnReopen,
      faceAfterRun: afterRun.querySelector('.dd-v')?.textContent.trim() || null,
      hero: num ? num.dataset.hero : null,
      unit: unit ? unit.textContent.trim() : null,
      value: num ? (num.textContent || '').replace(unit ? unit.textContent : '', '').trim() : null,
    };
  })()`);
  check(
    `picking "${m.id}" in #dd-metric immediately updates sim.metric, value, face, and .cur`,
    seen.simBeforeRun === m.id && seen.valBeforeRun === m.id
      && seen.faceBeforeRun === label && seen.curOnReopen === m.id,
    JSON.stringify(seen),
  );
  check(
    `the headline is drawn in "${m.id}" when the scenario says so`,
    seen.hero === m.id && seen.faceAfterRun === label,
    JSON.stringify(seen),
  );
  check(
    `...labelled ${m.label}, which is the table's own unit`,
    seen.unit === label,
    JSON.stringify(seen),
  );
  check(
    `...carrying a number`,
    !!seen.value && (Number.isFinite(Number(seen.value.replace(/,/g, ""))) || (m.lower_is_better && seen.value === "—")),
    JSON.stringify(seen),
  );
}

// A foreign start changes elements while the roll belongs to the weapon being searched.
await app.load("/weapons/Coda_Hema/optimizer", 3000);
const contract = await evaluate(`(async () => {
  setValence({ element: "cold", bonus: 0.6 });
  const foreign = snapshotState();
  sim.valence_bonus = 0.25;
  opt.starts = [{build: foreign, fixed: ["valence:0"]}];
  renderOptStarts();
  setValence({ element: "heat", bonus: 0.575 });
  const rows = [];
  for (const metric of META.metrics) {
    sim.metric = metric.id;
    const body = optimizeBody(), build = buildPayload();
    const terms = Object.keys(build).filter(k => !["mods","mod_slots","arcane","arcane_rank","evolutions"].includes(k));
    const same = terms.every(k => JSON.stringify(body[k]) === JSON.stringify(build[k]));
    const ask = {...body, mods: {}, build_size: 0, build_min: 0, valence: {cold: "search"}, runs: 1, duration: 2, finalists: 1};
    const job = await api("/api/optimize", ask);
    let result;
    for (let i = 0; i < 100 && !result; i++) {
      await new Promise(resolve => setTimeout(resolve, 100));
      result = (await api("/api/optimize/status", {id: job.job_id, job_token: job.job_token})).result;
    }
    const row = result.results[0], again = await api("/api/simulate", row.replay);
    const rate = metricRate(metric, again), duration = again.duration;
    const expected = !metric.lower_is_better ? again[metric.field]
      : rate === 1 ? 2 * duration + Math.max(0, duration - again[metric.field])
      : rate > 0 ? duration * (1 + rate)
      : duration * again.score / (1 + again.score);
    renderOptResults(result);
    rows.push({ metric: metric.id, same, card: $("opt-starts").textContent.includes("57.5%"),
      replay: row.replay.valence_element === "cold" && row.replay.valence_bonus === 0.575,
      score: row[metric.field] === again[metric.field] && row.rank_pair[0] === expected,
      unit: metricLabel(metric), label: $("opt-results").querySelector(".opt-kills small")?.textContent.trim(),
      restored: (await resultToState(row)).valence.bonus });
  }
  return rows;
})()`);
for (const r of contract) {
  check(`the ${r.metric} search preserves the weapon roll through its start, replay and saved build`,
    r.same && r.card && r.replay && r.restored === 0.575, JSON.stringify(r));
  check(`the ${r.metric} search ranks and displays the replay's metric`,
    r.score && r.label === r.unit, JSON.stringify(r));
}

// A METRIC NOBODY DECLARES IS REFUSED, not drawn in the default's units — the
// door, not the page, because a share link is where one arrives.
const refused = await evaluate(`(async () => {
  const r = await api('/api/simulate', {
    weapon: 'braton_prime', mods: [], metric: 'not_a_metric', duration: 10, runs: 1,
  });
  return { ok: r && r.ok, error: (r && r.error) || null };
})()`);
check("a metric the engine does not declare is refused", refused.ok === false,
  JSON.stringify(refused));
check("...and the refusal names what it would accept",
  !!refused.error && (table.metrics || []).every((m) => refused.error.includes(m.id)),
  JSON.stringify(refused));

await app.finish("every metric the engine declares reaches the page, and nothing names one");
