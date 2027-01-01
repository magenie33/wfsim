// SPDX-License-Identifier: AGPL-3.0-or-later
// ---- The optimizer preset — ONE document per weapon
// (`wfsim-presets-<weapon>-optimizer`).
//
// What it holds is the SEARCH: the starts and the runs per candidate. No scope — the candidates are the quick calc's, every one the
// weapon takes. NOT the scenario — the optimizer runs the simulator's, which
// has its own preset domain.
//
// `threads` stays out too: it is a property of the MACHINE, not of a search,
// and a preset carrying it would re-tune the CPU on every load.
const OPT_DOMAIN = "optimizer";
// Saved searches use the shared document model; without one the editor is a draft.
let activeOptPreset = null;

const loadOptPresets = () => loadPresetList(OPT_DOMAIN);
const storeOptPresets = (ps) => storePresetList(OPT_DOMAIN, ps);

// ---- the built-in searches -------------------------------------------------
//
// `data/search/presets.yaml`, served as `META.search_presets`: read-only like the
// official rulers in the scenario bar — never stored, never edited; ⧉ copies one
// into a search of your own. Appraisal opens its own built-in; ordinary searches
// begin as editable drafts.

/// A built-in search's starts on weapon `wId` (`headlessBuiltinStarts`), the
/// cards it equips under the builder's evolutions.
const builtinSearchStarts = (wId, rivenMod) => headlessBuiltinStarts(META, wId, rivenMod, evoSel);
/// A built-in search as a whole search state, on the open weapon.
function builtinSearchState(p, rivenMod, card = null, leader = null) {
  const wId = $("weapon").value;
  const plan = p.riven && rivenMod && typeof headlessBuiltinRivenPlan === "function"
    ? headlessBuiltinRivenPlan(META, wId, rivenMod, card, leader, evoSel)
    : { starts: builtinSearchStarts(wId, rivenMod), search_strategy: p.search_strategy || "four_elements" };
  return { starts: plan.starts, search_strategy: plan.search_strategy,
    limits: normalizeLimits(null), candidate_runs: p.candidate_runs, finalists: p.finalists };
}
/// The search bar's built-in entries: the listed ones, and the riven appraisal's
/// own while an appraisal is open on this page (81-appraisal.js).
const builtinSearches = () => ((META.search_presets || {}).presets || [])
  .filter((p) => p.listed || (p.riven && appraisalActive() && appraisal.rivenMod))
  .map((p) => ({ name: tr(p.name), builtin: "search:" + p.id, savedAt: 0,
    state: builtinSearchState(p, p.riven ? appraisal.rivenMod : null, p.riven ? appraisal.card : null, p.riven ? appraisal.leader : null) }));
const builtinSearchActive = () => String(activeOptPreset || "").startsWith("search:");

/// A BUILT-IN SEARCH, ON SCREEN: the starts, the limits and the run terms are
/// read-only regions (`lockReadOnly`) and a note says why and offers the copy.
/// Only the visible half — a built-in is never stored, so the auto-save has
/// nothing to write it into.
/// A box marked `data-view-only` stays live: locked, a reader could not even
/// look for what a built-in leaves out.
function lockBuiltinSearch() {
  const on = builtinSearchActive();
  // The two run terms are bare controls, so their LABEL is the region.
  ["opt-starts", "opt-final", "opt-limits", "opt-finalists", "opt-cand-runs"].map((id) => $(id)).filter(Boolean)
    .map((el) => (el.matches("input,select") ? el.closest("label") || el : el))
    .forEach((b) => lockReadOnly(b, on, optBarCfg));
  const note = $("opt-builtin");
  if (!note) return;
  note.hidden = !on;
  if (on) {
    note.innerHTML = `<b>${escHtml(tr("Built-in search"))}</b> — ${escHtml(tr("the same on every weapon. It cannot be edited."))}`
      + ` <button class="ghost-btn small" id="opt-builtin-copy">⧉ ${escHtml(tr("edit a copy of this search"))}</button>`;
    $("opt-builtin-copy").onclick = () => copyActivePreset(optBarCfg());
  }
}

// Called from renderOpt's seed block (page load AND weapon switch): the active
// saved search replaces the blank draft when one is selected.
function bootstrapOptPresets() {
  // NOTHING IS AUTO-CREATED here either — see `initPresets`. A search that has
  // never been run is not a search you own, and the scope controls are already
  // a complete live state without one (`OPT_RUN_DEFAULTS` plus one blank start).
  const ps = loadOptPresets();
  const want = activeOptPreset || localStorage.getItem(presetActiveKey(OPT_DOMAIN));
  const cur = presetFind(ps.concat(builtinSearches()), want) || ps[0] || builtinSearches()[0] || null;
  activeOptPreset = cur ? presetId(cur) : "";
  localStorage.setItem(presetActiveKey(OPT_DOMAIN), activeOptPreset);
  applyOptState(cur ? cur.state : blankOpt());
}

function snapshotOpt() {
  return {
    starts: JSON.parse(JSON.stringify(opt.starts)),
    ...(opt.search_strategy ? { search_strategy: opt.search_strategy } : {}),
    final: opt.final ? JSON.parse(JSON.stringify(opt.final)) : null,
    limits: JSON.parse(JSON.stringify(opt.limits || normalizeLimits(null))),
    candidate_runs: optRun.candidate_runs,
    finalists: optRun.finalists,
  };
}

// A new search: one blank start, the run settings left alone.
const blankOpt = () => ({ starts: [blankStart()], final: null, limits: normalizeLimits(null),
  search_strategy: defaultOptStrategy(),
  candidate_runs: optRun.candidate_runs, finalists: optRun.finalists });

/// How many builds a search answers with: 1–100, the server's own clamp.
const finalistsOf = (n) => {
  const v = Math.round(Number(n));
  return Number.isFinite(v) && v >= 1 ? Math.min(100, v) : OPT_RUN_DEFAULTS.finalists;
};

// State-only apply (validation + cross-weapon dropping); no re-render.
function applyOptState(st) {
  // A preset from before the quick descent also carries a scope (`mods`,
  // `arcanes`, …); nothing reads it now, and the next save drops it.
  const w = $("weapon").value;
  opt.search_strategy = st.search_strategy || defaultOptStrategy();
  optRun.candidate_runs = st.candidate_runs === 1 ? 1 : 10;
  optRun.finalists = finalistsOf(st.finalists);
  const cr = $("opt-cand-runs");
  if (cr) cr.value = String(optRun.candidate_runs);
  const fin = $("opt-finalists");
  if (fin) fin.value = String(optRun.finalists);
  // Limits name THIS weapon's options; another weapon's do not apply here. A
  // search saved with only an excluded-mods list carries it into the limits.
  opt.limits = normalizeLimits(st.limits || (st.exclude ? { exclude: { mods: st.exclude } } : null));
  // Starts: builds, each a build of THIS weapon — another weapon's start is
  // not a start here, the way another weapon's build is not a build here.
  opt.starts = (st.starts || [])
    .map((s) => normalizeStart(s, w))
    .filter((s) => s.build && (!s.build.weapon || s.build.weapon === w));
  if (!opt.starts.length) opt.starts = [blankStart()];
  opt.final = st.final ? normalizeStart(st.final, w) : null;
  if (opt.final?.build.weapon && opt.final.build.weapon !== w) opt.final = null;
}

function applyOptPreset(st) {
  applyOptState(st);
  optSeeded = true;
  renderOpt(); updateOptEstimate();
}

function renderOptPresetBars() {
  const bar = $("preset-bar-" + OPT_DOMAIN);
  if (!bar) return;
  renderPresetBarIn(bar, optBarCfg());
}

/// The search bar's document model — what the bar and the agent door both
/// pick, start and copy.
function optBarCfg() {
  const cfg = {
    domain: OPT_DOMAIN,
    info: p => searchPresetInfo(p),
    summary: p => `${(p.state.starts || []).length} ${tr("starts")} · ${tr("finalists")} ${p.state.finalists || 1} · ${p.state.candidate_runs || 10} ${tr("runs per candidate")}`,
    context: p => tf(weaponInfo(p.scope || presetWeapon()).name),
    libraryPath: p => weaponPath(p.scope) + "/optimizer",
    label: tr("Searches"),
    noun: "search",
    hint: "starts, limits, results and runs per candidate",
    load: loadOptPresets,
    store: storeOptPresets,
    active: () => activeOptPreset,
    setActive: (n) => { activeOptPreset = n; localStorage.setItem(presetActiveKey(OPT_DOMAIN), n); },
    snapshot: snapshotOpt,
    copyState: materialiseReferencedRivens,
    apply: (st) => applyOptPreset(st || {}),
    blank: blankOpt,
    isBlank: (st) => sameState(st, blankOpt()),
    // THE BUILT-IN SEARCHES, read-only, as the scenario bar's rulers are.
    published: builtinSearches,
    pins: { key: () => "wfsim-opened-searches", ref: (p) => ({ id: p.builtin }), same: (a, b) => a.id === b.id },
    roGroup: tr("Built-in searches · read-only"),
    openable: builtinSearches().length ? builtinSearches : null,
    openLabel: tr("built-in search"),
    openHint: tr("searches every reader has, the same on every weapon"),
    readonly: (p) => !!p.builtin,
    roTitle: () => tr("a built-in search — copy it to edit"),
    unpin: (id) => unpinPublished(cfg, id),
    // Appraisal keeps its built-in; ordinary searches return to a blank draft.
    fallback: () => builtinSearches()[0] || null,
    pinned: true,
    // …and a switch to or from one relocks the controls.
    rerender: () => { renderOptPresetBars(); lockBuiltinSearch(); },
  };
  return cfg;
}

/// The search's run settings, from the run bar or the agent door.
function setOptSizes({ candidate_runs, finalists }) {
  if (candidate_runs != null) optRun.candidate_runs = candidate_runs === 1 ? 1 : 10;
  if (finalists != null) optRun.finalists = finalistsOf(finalists);
  const cr = $("opt-cand-runs");
  if (cr) cr.value = String(optRun.candidate_runs);
  const fin = $("opt-finalists");
  if (fin) fin.value = String(optRun.finalists);
  updateOptEstimate();
}

const OPTIMIZER_PLAN_ACTION = {
  id: "optimizer.plan.set",
  writes: "search",
  what: "Select a built-in search strategy, how many builds the search answers with (the best N it scored, 1-100), and how many fights each candidate gets (1 or 10).",
  anchor: "#opt-runbar",
  needs_weapon: true,
  args: {
    search_strategy: { kind: "string", what: "a built-in strategy, selected without editing it",
      enum: () => optStrategies().map(s => s.id) },
    finalists: { kind: "number", min: 1, max: 100, what: "how many builds the search answers with" },
    candidate_runs: { kind: "number", min: 1, max: 10, what: "1 or 10 fights a candidate" },
  },
  run({ search_strategy, finalists, candidate_runs }) {
    if (search_strategy != null) setOptStrategy(search_strategy);
    setOptSizes({ finalists, candidate_runs });
    return { search_strategy: opt.search_strategy || null, finalists: optRun.finalists, candidate_runs: optRun.candidate_runs, estimate: $("opt-estimate").textContent.trim() };
  },
};

function pageWarmLeader(weapon, ruler) {
  const rows = typeof BOARD !== "undefined" ? BOARD[weapon] : null;
  return headlessBoardLeader(META, weapon, rows, ruler);
}

async function ensureWarmBoardLoaded(weapon, ruler) {
  if (!weapon || typeof loadBoardRulers !== "function") return;
  const primary = (META.benchmarks || []).find((b) => b.primary)?.id || "standard_single_target";
  const want = [...new Set([ruler, primary].filter(Boolean))];
  if (!want.length || want.some((r) => typeof boardHasCell === "function" && boardHasCell(weapon, r) && pageWarmLeader(weapon, ruler))) return;
  try {
    await Promise.race([
      loadBoardRulers(weapon, want),
      new Promise((resolve) => setTimeout(resolve, 3000)),
    ]);
  } catch (_) { /* falls back to four_elements when offline */ }
}

/// WHAT A RUN WILL DO. How many fights a descent takes is not known until it
/// settles, so this states the inputs that decide it rather than a number.
function updateOptEstimate() {
  let n = Math.max(1, opt.starts.length);
  if (opt.search_strategy === HEADLESS_SMART_WARM_STRATEGY.id && typeof $("weapon")?.value === "string") {
    const ruler = scenarioNamed(activeScenario)?.builtin || null;
    const leader = pageWarmLeader($("weapon").value, ruler);
    if (leader) {
      const plan = headlessResolveWarmPlan(META, { weapon: $("weapon").value, leader, starts: opt.starts, limits: opt.limits, rivens: rivenPayload() });
      if (plan.warm) n = Math.max(1, plan.starts.length);
    }
  }
  // The run bar shows what will run: a weapon change resets `optRun` and
  // redraws nothing else.
  if ($("opt-finalists")) $("opt-finalists").value = String(optRun.finalists);
  if ($("opt-cand-runs")) $("opt-cand-runs").value = String(optRun.candidate_runs);
  const en = allEnemies().find((e) => e.id === sim.enemy) || {};
  $("opt-estimate").innerHTML = escHtml(tr("{n} starts · best {k} · {r} runs a candidate · final round {f} runs")
    .replace("{n}", n).replace("{k}", optRun.finalists).replace("{r}", optRun.candidate_runs).replace("{f}", optimizationFinalRuns().toLocaleString()))
    + ` · ${escHtml(tr("vs"))} <b>${escHtml(en.name || sim.enemy)}</b> Lv ${sim.level}${empowermentLabel(sim.steel_path, sim.empowered, true) ? ` (${empowermentLabel(sim.steel_path, sim.empowered, true)})` : ""} · ${sim.duration} s`;
  // A START THAT PINS WHAT A LIMIT RULES OUT has no answer to give: the run
  // waits until one side changes, and says so here.
  const blocked = opt.limits && startsBlocked();
  if (blocked) {
    const why = [...requiredConflicts({}), ...opt.starts.flatMap((s, i) => startConflicts(s).blocked.map((e) => `${tr("start")} ${i + 1}: ${e}`))];
    $("opt-estimate").innerHTML += ` · <span class="warn">${escHtml(why.join(" · ") || tr("The search conditions are incompatible."))}</span>`;
  }
  // Never re-enable while a background job is still running.
  setOptimizationRunButton(optimizationTaskForPage(), blocked);
  lockBuiltinSearch();
  scheduleOptCompatibility();
  if (!presetApplying && !optimizationReport && !builtinSearchActive()) savePresetEdit(optBarCfg(), snapshotOpt());
}

// The existing controls and agent door read only the current editor's task.
let optJobId = null, optLastStatus = null;
const optIsLive = () => !!userTasks?.view().some((task) => task.state === "running" && task.destination === "local");

/// THE SEARCH THE PAGE WOULD RUN, as the request it sends — read off the builder
/// and the optimizer as they stand. A riven gain freezes it once, on a page that
/// holds nothing of anyone's (81-appraisal.js), so every computer searches the
/// same question.
function optimizationFinalRuns() {
  const ruler = scenarioNamed(activeScenario)?.builtin;
  const bench = benchList().find(bench => bench.id === ruler);
  return headlessRulerScenario(META, bench?.scenario, presetWeapon()).runs ?? simRuns();
}
function optimizeBody() {
  // NO SCOPE: the server searches every candidate the quick calc offers.
  const simReq = currentSimulationRequest({ runs: optimizationFinalRuns() });
  let searchStrategy = opt.search_strategy;
  let starts = startsPayload();
  if (searchStrategy === HEADLESS_SMART_WARM_STRATEGY.id) {
    const ruler = scenarioNamed(activeScenario)?.builtin || null;
    const leader = pageWarmLeader($("weapon").value, ruler);
    const plan = headlessResolveWarmPlan(META, {
      weapon: $("weapon").value, leader, starts: opt.starts, limits: opt.limits, rivens: simReq.rivens || [],
    });
    searchStrategy = plan.search_strategy;
    starts = plan.starts;
  }
  return {
    ...searchBuildTerms(simReq),
    every_rank: everyRank(),
    // The best N of every whole build the starts' sweeps scored, each
    // re-measured at the final runs.
    finalists: optRun.finalists,
    strategy: "quick",
    ...(searchStrategy ? { search_strategy: searchStrategy } : {}),
    starts, candidate_runs: optRun.candidate_runs,
    ...(opt.final && opt.final.fixed.length ? { final: startPayload(opt.final) } : {}),
    // What the player ruled out; the rest of the builder's lists is the scope.
    limits: opt.limits,
  };
}

const pendingOptimizerRuns = new Map();
function setOptimizationRunButton(task, blocked) {
  const button = $("run-opt"), pending = pendingOptimizerRuns.has(presetWeapon());
  const label = task ? (task.state === "queued" ? "Waiting" : "Optimizing…") : pending ? "Preparing compute" : "Run Optimizer";
  button.disabled = !!(task || pending || blocked);
  if (button.textContent !== tr(label)) button.textContent = tr(label);
}

/// The search this page's controls state. It takes no argument: it is a click
/// listener, and the event it is handed is not a request.
function runOptimize() {
  const weapon = presetWeapon();
  if (pendingOptimizerRuns.has(weapon)) return pendingOptimizerRuns.get(weapon);
  const pending = (async () => {
    if (opt.search_strategy === HEADLESS_SMART_WARM_STRATEGY.id) {
      await ensureWarmBoardLoaded(weapon, scenarioNamed(activeScenario)?.builtin || null);
    }
    return runSearch(optimizeBody);
  })().catch(e => {
    const error = e?.message || String(e);
    presetToast(error);
    return { ok: false, error };
  }).finally(() => {
    pendingOptimizerRuns.delete(weapon);
    if (presetWeapon() === weapon) setOptimizationRunButton(optimizationTaskForPage(), startsBlocked());
  });
  pendingOptimizerRuns.set(weapon, pending);
  setOptimizationRunButton(null, false);
  return pending;
}

/// `request()` builds the whole request: a riven gain's, the one search every
/// computer runs, or the one this page's controls state.
async function runSearch(request, options = {}) {
  leaveOptimizationReport();
  const body = taskClone(nameableOptimizeBody(request()));
  const origin = captureOptimizationOrigin();
  origin.build = frozenTaskBuild(origin.build, body);
  origin.appraisal = options.appraisal ? taskClone(options.appraisal) : null;
  const checked = await checkOptimizationRequest(body);
  const key = JSON.stringify(body);
  if (body.weapon === presetWeapon() && key === optCompatibilityKey()) {
    optCompatibility = { key, result: checked };
    renderOptCompatibility();
  }
  if (!checked.compatible) {
    throw new Error((checked?.starts || []).filter(s => !s.compatible).map(s => `${tr("Start")} ${s.start + 1}: ${tf(s.error)}`).join(" · ") || checked?.error || tr("The search conditions are incompatible."));
  }
  const queue = await initUserTasks();
  const task = await queue.create("optimization", body, origin);
  renderOptimizationTask();
  return task;
}

/// ONE START'S LANE, in words — here and on the compute page. A start whose
/// fill reads differently either way descends twice, and says which time.
function optLaneText(s) {
  const at = s.settled
    ? tr("settled")
    : s.round === 0
      ? tr("filling {k} of {n}").replace("{k}", s.at + 1).replace("{n}", s.of)
      : tr("round {r}, position {k} of {n}").replace("{r}", s.round).replace("{k}", s.at + 1).replace("{n}", s.of);
  return !s.settled && s.passes > 1 ? `${tr("descent {p} of {n}").replace("{p}", s.pass).replace("{n}", s.passes)} · ${at}` : at;
}

function optStartLabel(s, fallback = 0) {
  const start = `${tr("start")} ${(s.start ?? fallback) + 1}`;
  if (!s.branch) return start;
  const branch = s.branch === "original" ? tr("original") : DT(s.branch);
  return `${start} · ${branch}`;
}

/// HOW FAR A SEARCH IS, 0–1, or null before there is anything to count. A
/// descent counts its starts' finished descents: how many rounds one takes is
/// found by taking them, so the only totals are the starts and their descents.
function optProgressOf(st) {
  if (st.phase === "done") return 1;
  if (optimizationFinalStage(st)) return st.sims_planned ? Math.min(1, (st.final_sims_done ?? st.sims_done) / st.sims_planned) : null;
  const lanes = st.starts || [];
  if (!st.rounds && lanes.length) {
    const of = (s) => Math.max(1, s.passes || 1);
    const done = (s) => (s.settled ? of(s) : Math.max(0, (s.pass || 1) - 1));
    return lanes.reduce((a, s) => a + done(s), 0) / lanes.reduce((a, s) => a + of(s), 0);
  }
  return st.sims_planned ? Math.min(1, st.sims_done / st.sims_planned) : null;
}

function renderOptProgress(st) {
  const lanes = st.starts || [];
  const fraction = optProgressOf(st), pct = 100 * (fraction || 0);
  const view = optimizationTaskProgress({ progress: { phase: "Optimization", status: st, done: fraction || 0, total: fraction == null ? 0 : 1 } });
  const descending = !optimizationFinalStage(st);
  const notes = (st.notes || []).map(n => {
    const metric = metricOf(n.metric), unit = metricLabel(metric);
    const best = metricValue(metric, { [metric.field]: n.best, duration: sim.duration });
    return `<div class="opt-note">round ${n.round}: ${n.jobs.toLocaleString()} × ${n.runs} → keep ${n.kept.toLocaleString()} · best ${sig2(best)} ${escHtml(unit)} · ${(n.ms / 1000).toFixed(1)}s</div>`;
  }).join("");
  const lane = (s, i) => `<div class="opt-note">${escHtml(optStartLabel(s, i))}: ${escHtml(optLaneText(s))}</div>`;
  const branched = lanes.some(s => s.branch != null);
  const sub = descending
    ? `<div class="opt-prog-sub">${escHtml(tr(branched ? "{d} of {n} branches settled" : "{d} of {n} starts settled").replace("{d}", lanes.filter((s) => s.settled).length).replace("{n}", lanes.length || "…"))}</div>${lanes.map(lane).join("")}`
    : st.phase === "enumerating" || !st.sims_planned
    ? ""
    : `<div class="opt-prog-sub">${pct.toFixed(1)}% · ${(st.final_sims_done ?? st.sims_done).toLocaleString()} / ${st.sims_planned.toLocaleString()} sims${st.jobs ? ` · ${st.jobs.toLocaleString()} candidate builds` : ""}</div>`;
  const focused = document.activeElement?.id === "opt-cancel";
  $("opt-results").innerHTML = `<div class="opt-progress">
    <div class="opt-prog-head"><span>${escHtml(view.phase)}</span></div>
    <div class="opt-prog-sub">${escHtml(view.count)}</div>
    <div class="opt-bar${fraction == null ? " indeterminate" : ""}" role="progressbar" aria-label="${escHtml(view.phase)}"${fraction == null ? "" : ` aria-valuemin="0" aria-valuemax="100" aria-valuenow="${Math.round(pct)}"`}><i style="width:${fraction == null ? 30 : pct}%"></i></div>
    ${view.detail_html}${sub}${notes}
    <button class="ghost-btn small" id="opt-cancel">${escHtml(tr("Cancel"))}</button>
  </div>`;
  $("opt-cancel").addEventListener("click", cancelOptimize);
  if (focused) $("opt-cancel").focus({ preventScroll: true });
  watchOptimizationClocks();
}

/// STOPPING A SEARCH, from its button or the agent door. The poll reports the
/// outcome; a stopped search keeps what it had ranked.
async function cancelOptimize() {
  const task = optimizationTaskForPage();
  if (task) await userTasks.cancel(task.id);
}
async function reattachOptimize() {
  await initUserTasks();
  renderOptimizationTask(true);
  if (!optimizationTaskForPage() && !optimizationReport) offerResume();
}

// The run itself is gone, but the field it had narrowed to is not. Offer to
// continue from the last completed round instead of paying for it again.
// Never auto-start: resuming costs minutes of the visitor's CPU, so it takes a
// click — and the offer only appears for the weapon the checkpoint belongs to.
function offerResume() {
  const el = resumeControl();
  if (!el) return;
  const box = $("opt-results");
  box.innerHTML = "";
  box.append(el);
}

function resumeControl() {
  const saved = loadCheckpoint();
  const box = $("opt-results");
  if (!saved || !box || optJobId != null) return null;
  if (saved.body.weapon !== $("weapon").value) return null;
  const cp = saved.cp;
  const el = document.createElement("div");
  el.className = "opt-resume";
  const sel = $("weapon");
  const shown = (sel.selectedOptions[0] || {}).textContent || sel.value;
  const where = cp.kind === "screen"
    ? `while screening — ${cp.start_seq.toLocaleString()} candidates walked, `
      + `${(cp.keepers.length / 2).toLocaleString()} jobs still standing`
    : `after round ${cp.round} — ${cp.alive.length.toLocaleString()} builds still standing`;
  el.innerHTML = `<div>An optimization for <b>${escHtml(shown)}</b> stopped ${where}.</div>`;
  const go = document.createElement("button");
  go.className = "ghost-btn"; go.textContent = "resume it";
  go.onclick = () => resumeOptimize(saved);
  const no = document.createElement("button");
  no.className = "ghost-btn small"; no.textContent = "discard";
  no.onclick = () => { clearCheckpoint(); el.remove(); };
  el.append(go, no);
  return el;
}

async function resumeOptimize(saved) {
  await runSearch(() => ({ ...saved.body, __resume: saved.cp }));
  clearCheckpoint();
}

const prettify = (id) => headlessPrettify(id);
const arcName = (id) => (id === "none" ? "no arcane" : ((META.arcanes || []).find((a) => a.id === id) || {}).name || prettify(id));
const evoName = (id) => {
  for (const t of weaponEvos()) { const o = t.options.find((o) => o.id === id); if (o) return o.name; }
  return prettify(id);
};

/// The ranking on screen, which the agent door reads. Cleared with the results
/// themselves when the weapon changes.
let optLast = null;
/// …AND KEPT FOR THIS TAB (sessionStorage), so a reload — a release, a language
/// switch — draws it again rather than throwing away a search's hours. What
/// the load found is drawn whenever its weapon is applied (the boot applies it
/// several times, each clearing the panel) until a ranking is drawn anew or
/// another weapon opens.
const OPT_KEPT_KEY = "wfsim-opt-results";
let optKept = (() => { try { return JSON.parse(sessionStorage.getItem(OPT_KEPT_KEY) || "null"); } catch (_) { return null; } })();
function keepOptResults(r) {
  if (!optKept || optKept.result !== r) optKept = null;
  try { sessionStorage.setItem(OPT_KEPT_KEY, JSON.stringify({ weapon: $("weapon").value, result: r })); } catch (_) { /* too big: not kept */ }
}
/// …FORGOTTEN when another weapon opens.
function forgetOptResults(weapon) {
  if (optKept && optKept.weapon === weapon) {
    setTimeout(() => {
      if (!optKept || optLast || $("weapon").value !== weapon) return;
      try { renderOptResults(optKept.result); } catch (_) { /* a ranking this page cannot draw is not kept */ }
    }, 0);
    return;
  }
  optKept = null;
  try { sessionStorage.removeItem(OPT_KEPT_KEY); } catch (_) { /* nothing kept */ }
}

/// ③ THE RESULTS: the best N builds the search scored. A row a start settled on
/// names its starts, what each scored before and how many changes it took; any
/// other row names the answer it is nearest to and what differs from it. A
/// start that reached no legal build is said so rather than left out.
let optResultStart = "all";
function renderOptResults(r) {
  if (optLast !== r) optResultStart = "all";
  optLast = r;
  keepOptResults(r);
  const w = weaponInfo($("weapon").value) || {};
  const d = r.duration;
  const answers = r.start_results || [];
  const selected = answers.find(a => String(a.start) === optResultStart);
  const rows = selected ? [{...selected.result, rank:1}] : r.results || [];
  const lead = rows[0];
  const metric = metricOf(r.metric), unit = escHtml(metricLabel(metric));
  const raw = (res) => metricRate(metric, res) === 0 ? null : r.metric ? res[metric.field] : res.kill_progress ?? res.kills;
  const error = (res) => r.metric ? res[metric.field + "_se"] : res.kill_progress_se;
  const shown = (value) => value == null ? "—" : sig2(metricValue(metric, { [metric.field]: value, duration: d }));
  const tied = (res) => lead && res !== lead && raw(res) != null && metricRate(metric, lead) === metricRate(metric, res) && Math.abs(raw(lead) - raw(res)) < 2 * Math.hypot(error(lead), error(res));
  const lanes = (res) => (res.from_starts || []).map((l) => `<span class="opt-lane">${escHtml(optStartLabel(l))}: ${
    shown(l.from)} → ${shown(raw(res))} ${unit} · ${
    escHtml(tr("{n} changes").replace("{n}", l.moves))}</span>`).join("");
  const said = (axis, id) => {
    if (id == null) return tr("empty");
    if (axis === "arcane") return arcName(String(id).split("@")[0]);
    if (axis === "evolution") return evoName(id);
    if (axis === "mode") return modeLabel(w, id);
    if (axis === "valence") return DT(id);
    if (axis === "emissive_element") return DT(id);
    const [card, rank] = String(id).split("@");
    return ((modById(card) || {}).name || prettify(card)) + (rank != null ? ` R${rank}` : "");
  };
  const near = (res) => {
    const n = res.near;
    if (!n) return "";
    const whose = n.starts.map((s) => `${tr("start")} ${s + 1}`).join(", ");
    const what = (n.changes || []).map((c) => `${escHtml(said(c.axis, c.from))} → ${escHtml(said(c.axis, c.to))}`).join(" · ");
    return `<span class="opt-lane">${escHtml(tr("{s}'s answer with").replace("{s}", whose))} ${what}</span>`;
  };
  const html = rows.map((res) => `<div class="opt-row">
      <div class="opt-head">
        <span class="opt-rank">#${res.rank}</span>
        <span class="opt-kills" id="opt-kpm-${res.rank}">${
          shown(raw(res))}<small> ${unit}</small>${res.simulator_error ? `<span class="opt-repro failed" title="${
          escHtml(tr("the simulator refused this build — see the build's own card"))}">!</span>` : ""}</span>
        <span class="opt-dps">${raw(res) == null ? "—" : "± " + shown(error(res))}${metric.lower_is_better ? " · " + sig2(100 * metricRate(metric, res)) + "%" : ""}</span>
        ${tied(res) ? `<span class="opt-tie">${escHtml(tr("tied"))}</span>` : ""}
        <span class="forma-badge legal">${res.forma.used} Forma</span>
        <span style="flex-grow:1"></span>
        <button class="ghost-btn small opt-add" title="${escHtml(tr("save as a new build"))}" data-r='${JSON.stringify(res).replace(/'/g, "&#39;")}'>+ add</button>
        <button class="ghost-btn small opt-restart" data-rank="${res.rank}">${escHtml(tr("use as a new start"))}</button>
        ${SHARE_ENABLED ? `<button class="ghost-btn small opt-share" data-rank="${res.rank}">${escHtml(tr("share"))}</button>` : ""}
      </div>
      <div class="opt-lanes">${res.near ? near(res) : `${escHtml(tr("from"))} ${lanes(res)}`}</div>
      <div class="opt-card" data-rank="${res.rank}"></div>
    </div>`).join("");
  const failed = (r.failed_starts || []).map((f) => `<div class="opt-row opt-failed"><b>${escHtml(optStartLabel(f))}</b> — ${
    escHtml(tr("no legal build from this start"))} <span class="sim-hint">${escHtml(f.why)}</span></div>`).join("");
  const meta = `<span class="${r.cut ? "warn" : "ok"}">${escHtml(tr(r.cut
    ? "the time budget ran out before every start settled — strong builds, short of what those starts reach"
    : "each start improved until no change helped — the best those starts reach, not a proven best; add a start to look further"))}</span>`
    + `${r.cancelled ? ` · <span class="warn">${escHtml(tr("cancelled — best so far"))}</span>` : ""}`
    + ` · vs ${escHtml(r.target.name)} Lv ${r.target.level}${r.target.steel_path ? " (SP)" : ""}${r.target.empowered ? ` (${escHtml(empowermentLabel(false, r.target.empowered))})` : ""} · ${d ?? "?"} s · ${(r.final_runs || 0).toLocaleString()} ${escHtml(tr("runs each"))}`;
  const filter = answers.length ? `<label class="opt-result-filter">${escHtml(tr("Result set"))} <select id="opt-result-start"><option value="all">${escHtml(tr("Overall top results"))}</option>${
    answers.map(a => `<option value="${a.start}"${String(a.start) === optResultStart ? " selected" : ""}>${escHtml(tr("Start"))} ${a.start + 1} · ${escHtml(tr("answer with its pins"))}</option>`).join("")}</select></label>` : "";
  const leadShare = SHARE_ENABLED && lead
    ? `<button type="button" class="ghost-btn small opt-share-lead">${escHtml(tr("share"))} #${lead.rank}</button>`
    : "";
  $("opt-results").innerHTML = `<div class="opt-results-head"><h4 class="sim-h">③ ${escHtml(tr("Results"))}</h4>${leadShare}</div>${calculationRecordHtml(optimizationReport || { at: r.computation?.completed_at, engine: r.computation?.engine || ENGINE_ID, computation: r.computation })}<div class="opt-board" id="opt-board"></div><div class="opt-meta">${meta}</div>${filter}${html}${failed}`;
  if ($("opt-result-start")) $("opt-result-start").onchange = e => { optResultStart = e.target.value; renderOptResults(r); };
  const leadBtn = $("opt-results").querySelector(".opt-share-lead");
  if (leadBtn) leadBtn.onclick = () => $("opt-results").querySelector(".opt-share")?.click();
  const byRank = new Map(rows.map((res) => [res.rank, res]));
  $("opt-results").querySelectorAll(".opt-add").forEach((el) =>
    el.addEventListener("click", () => addResult(JSON.parse(el.dataset.r), el)));
  $("opt-results").querySelectorAll(".opt-restart").forEach((el) => el.addEventListener("click", async () => {
    leaveOptimizationReport();
    addStart(await resultToState(byRank.get(Number(el.dataset.rank))));
    el.textContent = "✓ " + tr("start") + " " + opt.starts.length; el.disabled = true;
  }));
  // A FINALIST IS SHARED WITHOUT BEING OPENED — opening a build resets the
  // search — so the panel opens under its row, for that row's build.
  $("opt-results").querySelectorAll(".opt-share").forEach((el) => el.addEventListener("click", async () => {
    openBuildShare("optimizer", el.closest(".opt-row"), { state: await resultToState(byRank.get(Number(el.dataset.rank))) });
  }));
  // THE SIMULATOR'S CARD, once each row's build is planned.
  $("opt-results").querySelectorAll(".opt-card").forEach(async (el) => {
    try { el.innerHTML = cardOfState(await resultToState(byRank.get(Number(el.dataset.rank))), w); } catch (_) { /* the row still stands */ }
  });
}

// An optimizer result as a builder-builds preset STATE (snapshotState
// shape) — built without touching the build being edited.
async function resultToState(res) {
  // THE ROW'S OWN REQUEST, not a build re-derived from a description of one.
  //
  // `replay` is a complete simulate request written by the server out of the
  // very candidate it scored, so applying a result reads exactly ONE field and
  // there is nothing here to keep in step with the search. Every axis the row
  // was measured under is in it, including the ones nobody has invented yet.
  //
  // A row from a run predating `replay` still has to open, so the named fields
  // remain the fallback — and they are a translation, with everything that
  // implies: `mode` and `valence` fall back to the PAGE, which is the mode and
  // the element that run was launched in.
  const payload = res.replay || {
    mods: (res.mods || []).concat(
      res.exilus && res.exilus !== "none" ? [res.exilus] : [],
    ),
    evolutions: res.evolutions || [],
    arcane: res.arcane,
    arcane_rank: res.arcane_rank,
    mode: res.mode || mode,
    valence_element: res.valence || valence.element,
    valence_bonus: valence.bonus,
  };
  const st = frozenTaskBuild(stateFromBuild(payload, $("weapon").value, res.exilus), { ...payload, weapon: $("weapon").value });
  const em = payload.wielder?.options?.emissive_element || res.emissive_element || null;
  if (payload.wielder && optLast?.wielder_link) {
    st.wielder = em
      ? { ...optLast.wielder_link, options: { ...(optLast.wielder_link.options || {}), emissive_element: em } }
      : { ...optLast.wielder_link };
  }
  if (em) st.emissive_element = em;
  // …and the POLARITIES, which are the page's alone: a payload states the
  // build, and the cheapest layout that fits it is a plan the builder makes.
  st.slots = await planSlotsAlone(st.slots.map((s, i) => ({ mod: s.mod, pol: innate[i], rank: s.rank })), !!payload.mod_slots);
  // NO `sim`. Copying the optimizer's own buff config into the scenario so
  // that "add then Run Sim" matches its score makes a result rewrite the fight
  // you are working in; a result is a BUILD. The two configs can still
  // disagree — the search's is scope-wide, the scenario's is this build's —
  // and that disagreement is now visible instead of resolved by silently
  // editing a preset the user owns.
  return st;
}

// The scoped collection and readOnlyRiven both enforce family and class.
// Compare only the fields read by riven_specs_from, including bonus order.
function resultRivenKey(state) {
  const line = s => s && [s.id, s.roll ?? 1];
  return JSON.stringify([(state.bonuses || state.positives || []).map(line),
    line(state.malus ?? state.curse ?? null), state.rank ?? rivenRules().max_rank, state.polarity || "madurai"]);
}

function resultRivenPreference(res) {
  const id = (res.replay?.mods || res.mods || []).find(isRivenId);
  if (!id) return null;
  const aliases = optLast?.riven_aliases || {};
  const equipped = optLast?.equipped_riven;
  if (equipped && (!aliases[equipped] || aliases[equipped] === id)) return equipped;
  const originals = Object.keys(aliases).filter(ref => aliases[ref] === id && !isReadOnlyRivenId(ref));
  return originals.length === 1 ? originals[0] : null;
}

// "+ add" (not load): the result becomes a NEW preset
// appended after the existing builds; the build being edited is never
// clobbered. It takes the next available numeric preset label.
async function addResult(res, btn) {
  const preferred = resultRivenPreference(res);
  const result = await resultToState(res);
  for (const slot of result.slots) {
    const source = readOnlyRiven(slot.mod);
    if (!source) continue;
    const key = resultRivenKey(source.state);
    const matches = loadPresetList(RIVENS).filter(p => p.state && resultRivenKey(p.state) === key);
    const owned = matches.length === 1 ? matches[0] : matches.find(p => RIVEN_PREFIX + p.id === preferred);
    if (owned) slot.mod = RIVEN_PREFIX + owned.id;
  }
  const state = materialiseReferencedRivens(result);
  const ps = loadPresetList(BUILDS);
  const e = presetEntry(newPresetName(ps, BUILDS), state);
  ps.push(e);
  storePresetList(BUILDS, ps);
  renderPresetBar(); // the builder's bar shows the new chip when you switch back
  if (btn) { btn.textContent = "✓ " + e.name; btn.disabled = true; }
  return e.id;
}
