// Borrowed work uses the existing engine and community power controls.
async function communitySimulationReport(request, signal) {
  const runs = request.runs || 1, count = 64, pieces = new Array(Math.ceil(runs / count));
  const lanes = Array.from({ length: Math.min(communityLanes(), pieces.length) }, () => makeLane("community"));
  let next = 0, finished = 0;
  const stop = () => lanes.forEach((lane) => { lane.abandon(); lane.worker.terminate(); });
  signal.addEventListener("abort", stop, { once: true });
  try {
    await Promise.all(lanes.map(async (lane, index) => {
      while (next < pieces.length && !signal.aborted) {
        while (!signal.aborted && next < pieces.length && index >= communityLanes()) await new Promise((resolve) => setTimeout(resolve, 250));
        if (signal.aborted) throw new Error("Cancelled");
        if (next >= pieces.length) break;
        const at = next++, from = at * count, n = Math.min(count, runs - from);
        const part = await lane.send({ kind: "shard", body: request, from, count: n, prepared: true }, null, true);
        if (!part || part.ok === false || part.cancelled) throw Object.assign(new Error(part?.error || "The worker could not finish."),
          { engineRefused: part?.ok === false && !part.worker_dead && !part.cancelled && !signal.aborted });
        pieces[at] = part; finished += n;
        computeProgress(finished, runs);
      }
    }));
    if (signal.aborted) throw new Error("Cancelled");
    return await lanes[0].send({ kind: "merge", body: request, shards: pieces, prepared: true }, null, true);
  } finally { signal.removeEventListener("abort", stop); stop(); }
}
async function communityOptimizationReport(request, { signal, buildSource }) {
  if (signal.aborted) throw new Error("Cancelled");
  const job = quickFleet(request, () => communityLanes(), async () => {},
    { keep: true, kind: "together", onBuilds: builds => keepOptimizationBuilds(builds, buildSource) });
  const stop = job.cancel;
  signal.addEventListener("abort", stop, { once: true });
  try {
    while (!job.result && !signal.aborted) {
      if (job.status) computeProgress(job.status.sims_done || 0, 0, job.status);
      await new Promise((resolve) => setTimeout(resolve, 250));
    }
    if (signal.aborted) throw new Error("Cancelled");
    return job.result;
  } finally { signal.removeEventListener("abort", stop); }
}
const COMMUNITY_CALCULATIONS = new Map([
  ["simulation", (request, execution) => communitySimulationReport(request, execution.signal)],
  ["optimization", communityOptimizationReport],
]);
async function flushCommunityReports() {
  const queue = await initUserTasks(), saved = await queue.store.value("community-reports") || [];
  for (const row of saved) {
    const response = await postBoardWork("/api/user-tasks/answer", row.body);
    if (!response?.ok) break;
    await userTaskLock("community-reports", async () => {
      const current = await queue.store.value("community-reports") || [];
      await queue.store.value("community-reports", current.filter((item) => item.id !== row.id));
    });
  }
}
async function keepCommunityReport(row) {
  const queue = await initUserTasks();
  await userTaskLock("community-reports", async () => {
    const saved = await queue.store.value("community-reports") || [];
    await queue.store.value("community-reports", saved.filter((item) => item.id !== row.id).concat(row));
  });
  await flushCommunityReports();
}
async function userCalculationOnce(work, verifier) {
  const controller = new AbortController(), began = performance.now();
  let renewAt = 0, renewing = false;
  heldLease = { lease: work.lease, verifier };
  computeStart({ kind: "user_calculation", weapon: work.request.weapon, calculation: work.calculation });
  const timer = setInterval(() => {
    computeBeats += 1;
    if (computeFrozen || !boardVerifyOn() || computeHeld()) controller.abort();
    if (!renewing && Date.now() - renewAt >= RIVEN_RENEW_MS) {
      renewAt = Date.now(); renewing = true;
      postBoardWork("/api/board/renew", { lease: work.lease, verifier, question: work.question })
        .then((response) => { if (response?.held === false) controller.abort(); }).finally(() => { renewing = false; });
    }
  }, 1000);
  try {
    const compute = COMMUNITY_CALCULATIONS.get(work.calculation);
    if (!compute) throw new Error("This task type cannot run here.");
    const buildSource = work.calculation === "optimization" ? await communityOptimizationBuildSource(work, verifier) : null;
    const report = await compute(work.request, { signal: controller.signal, buildSource });
    if (controller.signal.aborted || !report || report.ok === false) throw Object.assign(new Error(report?.error || "Cancelled"), { engineRefused: !controller.signal.aborted && report?.ok === false && !report.worker_dead });
    const row = { id: work.question, body: { lease: work.lease, question: work.question, verifier, engine: ENGINE_ID,
      report, work: report.work || 0, compute_ms: Math.round(performance.now() - began), lanes: communityLanes() } };
    await keepCommunityReport(row);
    heldLease = null; computeFinished += 1;
    computeEnd({ ms: Math.round(performance.now() - began), work: report.work || 0 });
  } catch (error) {
    if (error.engineRefused) await keepCommunityReport({ id: work.question, body: { lease: work.lease, question: work.question,
      verifier, engine: ENGINE_ID, refused: true } }).catch(() => {});
    giveBack(); computeEnd(null);
  }
  finally { clearInterval(timer); }
  return true;
}
USER_TASK_TYPES.set("community-work", {
  icon: "↗",
  describe(task) { return { title: tr("Computing for other players"), note: task.origin.name }; },
  details() { return `<a href="/compute">${escHtml(tr("View contribution"))}</a>`; },
});
userTaskSources.set("community-work", () => computeNow ? [{ id: "community-work", state: "running", origin: { name: computeKind(computeNow).what(computeNow) },
  progress: { done: computeNow.done, total: computeNow.total, phase: computeKind(computeNow).name } }] : []);

// Public names resolve on arrival; stored calculation records carry only their reference.
const computationRows = new Map();
const computationTokens = new WeakMap();
let computationSequence = 0, computationTimer = null, computationBusy = false;
let computationProfile = null;
let profileWeaponPicker = null;
const computationMinute = value => String(value || "").slice(0, 16);
const computationWitnessHtml = (witnesses, roles = true) => !witnesses?.length ? aT("Contributor not recorded") : witnesses.map((w, i) => {
  const name = w.official ? `<span>${aT("Official compute")}${w.name ? ` · ${escHtml(w.name)}` : ""}</span>`
    : publicIdentityName(w);
  return roles ? `<span class="computation-witness"><span class="muted">${aT((w.role ? w.role === "verifier" : i > 0) ? "Verified by" : "Calculated by")}</span> ${name}</span>` : name;
}).join(`<span aria-hidden="true"> · </span>`);
function deliveryRecordHtml(source) {
  const known = /^[a-f0-9]{32}$/.test(source || "");
  return `<p class="calculation-record fine">${aT("Delivered by")} <span${known ? ` data-delivery-source="${source}"` : ""}>${known ? loadingHtml() : aT("Contributor not recorded")}</span></p>`;
}
function calculationRecordHtml(record) {
  if (!record) return "";
  const computation = record.computation || record.r?.computation;
  const at = computation?.completed_at || record.at;
  return `<div class="calculation-record fine">${at ? escHtml(new Date(at).toLocaleString(accountLocale())) + " · " : ""}${record.engine ? `${aT("engine")} ${escHtml(record.engine)} · ` : ""}${computation?.question
    ? `<a href="/calculations/${escHtml(computation.question)}">${aT("Computed and verified by")}</a><span data-calculation-names="${escHtml(computation.question)}">${loadingHtml()}</span>`
    : aT(computation?.local ? "This device" : "Contributor not recorded")}</div>`;
}
const calculationNameRequests = new Map();
const calculationNameError = error => error?.status === 410
  ? `<span class="muted">${aT("This calculation record has expired.")}</span>`
  : attributionRetry();
async function refreshCalculationNames() {
  for (const node of document.querySelectorAll("[data-calculation-names]")) {
    if (!node.getClientRects().length) continue;
    const id = node.dataset.calculationNames;
    if (!calculationNameRequests.has(id)) calculationNameRequests.set(id, computationCall("/api/computations/" + id)
      .then(value => computationWitnessHtml(value.record.witnesses)).catch(calculationNameError));
    const html = await calculationNameRequests.get(id), wanted = html ? " · " + html : "";
    if (node.isConnected && node.innerHTML !== wanted) node.innerHTML = wanted;
  }
  for (const node of document.querySelectorAll("[data-delivery-source]")) {
    if (!node.getClientRects().length) continue;
    const id = node.dataset.deliverySource, key = "delivery:" + id;
    if (!calculationNameRequests.has(key)) calculationNameRequests.set(key, computationCall("/api/computations/" + id)
      .then(value => value.record.kind === "delivery" ? computationWitnessHtml(value.record.witnesses.slice(0, 1), false) : aT("Contributor not recorded"))
      .catch(calculationNameError));
    const html = await calculationNameRequests.get(key);
    if (node.isConnected && node.innerHTML !== html) node.innerHTML = html;
  }
}

function computationBadge(weapon, row) {
  if (!weapon || !row?.measured_at || !row.measured_by || !row.benchmark || !Number.isFinite(row.score)) return "";
  let byWeapon = computationTokens.get(row);
  if (!byWeapon) { byWeapon = new Map(); computationTokens.set(row, byWeapon); }
  let token = byWeapon.get(weapon);
  if (!token) {
    token = String(++computationSequence); byWeapon.set(weapon, token);
    computationRows.set(token, { weapon, row, at: 0, html: loadingHtml(), identity: null });
  }
  const item = computationRows.get(token);
  return `<span class="computation-names" data-computation="${token}">${item.html}</span>`;
}
async function computationCall(path, body) {
  const response = await fetch(path, { method: body ? "POST" : "GET", cache: "no-store", credentials: "same-origin",
    headers: body ? { "content-type": "application/json" } : {}, ...(body ? { body: JSON.stringify(body) } : {}), signal: timeoutSignal(15000) });
  const value = await response.json();
  if (!response.ok || !value.ok) {
    const error = new Error(value.reason === "not_signed_in" ? "Sign in first." : response.status === 410 ? "This calculation record has expired."
      : response.status === 404 ? "User profile is unavailable." : "Calculation records are unavailable. Try again.");
    error.status = response.status; throw error;
  }
  return value;
}
async function refreshComputationNames() {
  if (computationBusy || document.hidden) return;
  const nodes = [...document.querySelectorAll("[data-computation]")].filter(node => node.getClientRects().length);
  const items = [...new Set(nodes.map(node => computationRows.get(node.dataset.computation)).filter(item => item && Date.now() - item.at > 60_000))].slice(0, 200).filter(item => {
    const library = recommendationLibrary?.weapon === item.weapon ? recommendationLibrary : null;
    if (library?.ids.has(item.row)) {
      item.identity = library.ids.get(item.row);
      if (!item.identity) { item.at = Date.now(); item.html = attributionRetry(); return false; }
    } else if (library?.loading) return false;
    return true;
  });
  for (const node of nodes) {
    const item = computationRows.get(node.dataset.computation);
    if (item && node.innerHTML !== item.html) node.innerHTML = item.html;
  }
  if (!items.length) return;
  computationBusy = true;
  try {
    const missing = items.filter(item => !item.identity);
    if (missing.length) {
      const value = await api("/api/build/keys", { kind: "build", builds: missing.map(item => ({ ...boardReviewRecord(item.weapon, item.row), benchmark: item.row.benchmark })) });
      if (!value?.ok || value.keys?.length !== missing.length) throw new Error("identity unavailable");
      missing.forEach((item, i) => { item.identity = value.keys[i]; });
    }
    const resolved = items.filter(item => item.identity);
    const value = resolved.length ? await computationCall("/api/computations/names", { rows: resolved.map(item => ({ identity: item.identity,
      ruler: item.row.benchmark, mode: item.row.mode || "base", score: item.row.score, measured_at: item.row.measured_at, measured_by: item.row.measured_by })) }) : { rows: [] };
    for (const item of items) {
      const found = value.rows.find(row => row.identity === item.identity && row.ruler === item.row.benchmark && row.mode === (item.row.mode || "base")
        && computationMinute(row.measured_at) === computationMinute(item.row.measured_at));
      item.html = found ? ` · ${aT("Score verification")} · ${computationWitnessHtml(found.witnesses)}` : attributionRetry();
      item.at = Date.now();
    }
  } catch (_) {
    for (const item of items) { item.html = attributionRetry(); item.at = Date.now(); }
  } finally {
    computationBusy = false;
    for (const node of document.querySelectorAll("[data-computation]")) {
      const item = computationRows.get(node.dataset.computation);
      if (item && node.innerHTML !== item.html) node.innerHTML = item.html;
    }
  }
}
const attributionRetry = () => `<button class="ghost-btn small" data-retry-attribution>${aT("Attribution is unavailable.")} ${aT("Retry")}</button>`;
document.addEventListener("click", event => {
  const button = event.target.closest("[data-retry-attribution]");
  if (!button) return;
  const row = button.closest("[data-computation]");
  if (!row) { calculationNameRequests.clear(); queueComputationNames(); return; }
  const item = computationRows.get(row.dataset.computation);
  if (item) { item.at = 0; item.html = loadingHtml(); queueComputationNames(); }
});
function queueComputationNames() {
  if (computationTimer != null) return;
  computationTimer = setTimeout(() => { computationTimer = null; refreshComputationNames(); refreshCalculationNames(); }, 80);
}
new MutationObserver(queueComputationNames).observe(document.documentElement, { childList: true, subtree: true });
window.addEventListener("scroll", queueComputationNames, { passive: true });
window.addEventListener("focus", () => {
  for (const item of computationRows.values()) item.at = 0;
  calculationNameRequests.clear();
  queueComputationNames();
  const kind = authKindOf(location.pathname);
  if (kind === "profile" && computationProfile?.value) {
    if (!computationProfile.loading && !computationProfile.statsLoading && !computationProfile.recordsLoading) {
      loadComputationProfile(computationProfile, kind); renderAuthPage(kind);
    }
  } else if (["profile", "calculation"].includes(kind)) { computationProfile = null; renderAuthPage(kind); }
});
setInterval(() => { calculationNameRequests.clear(); queueComputationNames(); }, 60_000);

// The API supplies current accepted witnesses; publication is independent of participation.
async function verifiedComputationRows(candidates) {
  if (!candidates.length) return [];
  const value = await api("/api/build/keys", { kind: "build", builds: candidates.map(entry => entry.record) });
  if (!value?.ok || value.keys?.length !== candidates.length) throw new Error("Calculation records are unavailable. Try again.");
  return Promise.all(candidates.filter((entry, i) => entry.identity === value.keys[i] && weaponInfo(entry.weapon)).map(async entry => ({
    ...entry, buildLink: weaponPath(entry.weapon) + "?" + new URLSearchParams({ [SHARE_PARAM]: await shareCode(computationBuild(entry)) }),
  })));
}
const computationPageKey = () => {
  const query = new URLSearchParams(location.search); query.delete("section");
  return location.pathname + (query.size ? "?" + query : "") + ":" + (accountState.account?.id || "");
};
function computationPage(main, kind) {
  if (kind === "profile") normalizeUserProfileAddress();
  if (!META) { main.innerHTML = `<p>${loadingHtml("Loading user profile…")}</p>`; return; }
  const key = computationPageKey();
  if (computationProfile?.key !== key) {
    const owner = location.pathname.split("/").filter(Boolean).at(-1) + ":" + (accountState.account?.id || "");
    const prior = kind === "profile" && computationProfile?.owner === owner ? computationProfile.value : null;
    const selected = new URLSearchParams(location.search).get("kind");
    const tab = ["optimization", "recent"].includes(selected) ? selected : "board";
    computationProfile = { key, owner, tab, loading: true, statsLoading: false, recordsLoading: false, rows: [],
      value: prior ? { ...prior, kind: tab } : null, error: "", statsError: "", recordsError: "", next: null, recordPage: 0, recordCursors: [null], closed: false };
    loadComputationProfile(computationProfile, kind);
  }
  const state = computationProfile, value = state.value;
  const status = state.error ? `<p role="status">${aT(state.error)} <button class="ghost-btn small" data-computation-retry>${aT("Retry")}</button></p>`
    : state.loading ? `<p>${loadingHtml(kind === "profile" ? "Loading user profile…" : "Loading calculation records…")}</p>` : "";
  if (!value) {
    main.innerHTML = `<div class="auth-page"><div class="auth-card">${status}${stripLocalePrefix(location.pathname) === userProfilePath() && !accountState.account ? `<a href="/login?return=${userProfilePath()}">${aT("Sign in")}</a>` : ""}</div></div>`;
    return;
  }
  if (kind === "calculation") {
    const r = value.record, w = weaponInfo(r.weapon);
    main.innerHTML = `<div class="auth-page"><article class="auth-card computation-record"><h2>${aT(r.kind === "delivery" ? "Riven analysis" : r.kind === "simulation" ? "Simulation" : "Optimization")}${w ? ` · ${escHtml(weaponEntryName(w))}` : ""}</h2>
      <p>${escHtml(measuredText(r.completed_at, pageSay().zone))} · ${aT("engine")} ${escHtml(r.engine)}</p>
      <p class="computation-credits">${computationWitnessHtml(r.witnesses)}</p><p class="fine">${aT("Calculation records are shown for 14 days. Lifetime signatures are kept.")}</p>${status}</article></div>`;
    return;
  }
  const p = value.profile, query = new URLSearchParams(location.search), tab = state.tab;
  const href = (selected, role = "") => { const q = new URLSearchParams(query); q.delete("before");
    if (role) q.set("role", role); else q.delete("role");
    if (selected === "recent") q.delete("weapon");
    q.set("kind", selected);
    return location.pathname + (q.size ? "?" + q : ""); };
  const total = field => p[field] == null ? "…" : Number(p[field]).toLocaleString(accountLocale());
  const stats = state.statsError ? `<p role="status">${aT(state.statsError)} <button class="ghost-btn small" data-computation-retry="summary">${aT("Retry")}</button></p>`
    : state.statsLoading ? `<p class="profile-status">${loadingHtml("Loading contribution…")}</p>` : "";
  const records = state.recordsError ? `<p role="status">${aT(state.recordsError)} <button class="ghost-btn small" data-computation-retry="records">${aT("Retry")}</button></p>`
    : state.recordsLoading ? `<p class="profile-status">${loadingHtml("Loading calculation records…")}</p>` : "";
  const weapon = (META.weapons || []).find(item => item.id === query.get("weapon"));
  const roleLink = (role, text) => `<a href="${escHtml(href("board", role))}" ${(query.get("role") || "") === role ? 'aria-current="page"' : ""}>${aT(text)}</a>`;
  const split = [];
  if (p.calculations || p.verifications) split.push(aT("Calculated by") + " × " + total("calculations"), aT("Verified by") + " × " + total("verifications"));
  const unknown = p.signatures - p.calculations - p.verifications;
  if (unknown > 0) split.push(aT("Role not recorded") + " × " + unknown.toLocaleString(accountLocale()));
  const body = `<div class="profile-tools" ${tab === "recent" ? "hidden" : ""}><button class="profile-search" data-computation-weapon aria-haspopup="dialog" aria-expanded="${!!profileWeaponPicker}">
      <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" aria-hidden="true"><circle cx="10.5" cy="10.5" r="6.5"/><path d="m16 16 5 5"/></svg>
      <span>${escHtml(weapon ? weaponEntryName(weapon) : tr("Search weapons…"))}</span><span class="muted">${aT("Weapon")}</span></button>
      <button class="ghost-btn small" data-computation-retry="records">${aT("Refresh")}</button><span class="muted">${escHtml(trF("Showing {n}", { n: state.rows.length }))}</span></div>
    ${tab === "board" ? `<nav class="credit-roles">${roleLink("", "All")}${roleLink("calculator", "Calculated by")}${roleLink("verifier", "Verified by")}
      <button class="ghost-btn small" data-signature-count>${aT("Current signatures")}${state.signatureCount == null ? "" : " · " + escHtml(state.signatureCount)}</button></nav>` : ""}
    ${weapon && tab !== "recent" ? `<button class="ghost-btn small profile-filter" data-profile-weapon="" aria-label="${aT("All weapons")}">${escHtml(weaponEntryName(weapon))} <span aria-hidden="true">×</span></button>` : ""}
    <div class="profile-builds home-record-list scroll-thin" aria-busy="${state.recordsLoading}">${state.rows.map(entry => tab === "recent" ? recentCreditHtml(entry) : tab === "board" ? computationBuildHtml(entry, p.you) : computationOptimizationHtml(entry, p.you)).join("")}</div>
    ${!state.recordsLoading && !state.rows.length && !state.recordsError && !state.next ? `<p class="muted">${aT("No calculation records here yet.")}</p>` : ""}${records}
    ${computePagerHtml({ page: state.recordPage, hasNext: !!state.next, loading: state.recordsLoading }, page => `data-profile-page="${page}"`)}`;
  main.innerHTML = `<div class="contributor-profile"><header class="profile-heading"><span class="avatar">${escHtml((p.name || "?").slice(0, 1).toUpperCase())}</span>
    <div><span class="profile-eyebrow">${aT(p.you ? "My profile" : "User profile")}</span><h2>${publicIdentityName(p, false)} ${p.contributor_rank == null ? "" : contributorRankBadge(p.contributor_rank)}</h2><span class="muted">@${escHtml(p.username || "")}</span></div>
    <div class="profile-totals"><b>${total("signatures")}</b><span>${aT("Lifetime signatures")}</span></div>
    <div class="profile-totals"><b>${total("points")}</b><span>${aT("Contribution points")}</span></div></header>${profileBadgesHtml(p)}
    ${split.length ? `<p class="fine">${split.join(" · ")}</p>` : ""}
    ${userHomeControlsHtml(p)}${stats}
    <h2 class="profile-section-title">${aT("Verified calculations")}</h2>
    <nav class="profile-tabs" aria-label="${aT("Verified calculations")}"><a href="${escHtml(href("board"))}" ${tab === "board" ? 'aria-current="page"' : ""}>${aT("Verified builds")}</a>
      <a href="${escHtml(href("optimization"))}" ${tab === "optimization" ? 'aria-current="page"' : ""}>${aT("Optimizations · last 14 days")}</a>
      ${p.you ? `<a href="${escHtml(href("recent"))}" ${tab === "recent" ? 'aria-current="page"' : ""}>${aT("My credits · 30 days")}</a>` : ""}</nav>
    ${tab === "board" ? `<p class="credit-note">${aT("Each build shows who calculated and verified its latest result. Recalculation keeps your points and lifetime counts.")}</p>` : ""}
    ${body}${userHomePrivateHtml(p)}</div>`;
  if (location.hash === "#explorations" && $("explorations") && !state.explorationLocated && !state.explorations?.loading) {
    state.explorationLocated = true;
    $("explorations").scrollIntoView({block:"start"});
  }
}
const homeRecordOpen = new Set();
function homeRecordHtml(key, card, body) {
  return `<details class="home-record" data-home-record="${escHtml(key)}"${homeRecordOpen.has(key) ? " open" : ""}>${computeCompactCardHtml({ ...card, tag: "summary",
    side: card.side + `<span class="rt-chevron" aria-hidden="true">⌄</span>` })}<div class="rt-detail">${body}</div></details>`;
}
document.addEventListener("toggle", event => {
  const details = event.target;
  if (!details.isConnected || !details.matches("details[data-home-record]")) return;
  if (details.open) homeRecordOpen.add(details.dataset.homeRecord); else homeRecordOpen.delete(details.dataset.homeRecord);
}, true);
function recentCreditHtml(entry) {
  const labels = { simulate: "Simulation", simulate_report: "Simulation", optimize: "Optimization", optimize_report: "Optimization" };
  const kinds = [...new Set(entry.kinds.flat().map(kind => labels[kind] || "Task"))];
  return `<p class="credit-recent"><time>${escHtml(new Date(entry.credited_at).toLocaleString(accountLocale()))}</time>
    <span>${kinds.map(k => aT(k)).join(" · ")}</span>
    <span>${[entry.calculations && aT("Calculated by") + " × " + entry.calculations,
      entry.verifications && aT("Verified by") + " × " + entry.verifications].filter(Boolean).join(" · ")}</span></p>`;
}
document.addEventListener("click", async event => {
  const button = event.target.closest("[data-signature-count]");
  if (!button) return;
  const state = computationProfile;
  button.disabled = true;
  button.textContent = tr("Loading…");
  try {
    const value = await computationCall(state.api + "?view=count");
    state.signatureCount = value.count.toLocaleString(accountLocale());
    button.textContent = tr("Current signatures") + " · " + state.signatureCount;
  } catch (_) { button.textContent = tr("Retry"); }
  finally { button.disabled = false; }
});
const profileVerificationHtml = (own, entry) => own && entry.my_role ? `<span class="rt-pill rt-ok profile-verification"><svg class="rt-tick" viewBox="0 0 12 12" aria-hidden="true"><path d="M2 6.5 5 9.2 10 3"/></svg>${aT(entry.my_role === "calculator" ? "You calculated this result" : "You verified this calculation")}</span>` : "";
function computationBuildHtml(entry, own = false) {
  const w = weaponInfo(entry.weapon);
  if (!w) return "";
  const context = escHtml(benchLabelOr(entry.ruler, entry.ruler)) + " · " + escHtml(modeLabel(w, entry.mode));
  const body = `<p class="fine">${context}</p>${entry.witnesses.map(w => `<p class="fine">${computationWitnessHtml([w])} · ${escHtml(new Date(w.completed_at).toLocaleString(accountLocale()))}</p>`).join("")}${recommendationHistoryCard(entry)}<p class="fine">${escHtml(measuredText(entry.finished_at, pageSay().zone))} · ${aT("engine")} ${escHtml(entry.measured_by.replace(/^verified:/, ""))}</p>
    <div class="rt-acts"><a class="ghost-btn small" data-profile-build-link href="${escHtml(computationBuildLink(entry))}">${aT("View build")}</a>
    <button class="ghost-btn small" data-profile-share="${escHtml(entry.identity)}" data-ruler="${escHtml(entry.ruler)}" data-mode="${escHtml(entry.mode)}">${aT("share")}</button></div>`;
  return `<article class="profile-build">${homeRecordHtml(["verified", entry.identity, entry.ruler, entry.mode].join(":"), {
    image: w.image ? IMG(w.image) : "", name: escHtml(weaponEntryName(w)),
    sub: context,
    result: `<span class="computation-credits">${computationWitnessHtml(entry.witnesses)}</span>`,
    side: `<span class="rt-result">${escHtml(fmtScore(entry.score))} ${escHtml(rulerUnit(tr(benchList().find(bench => bench.id === entry.ruler)?.name || "")))}</span>${profileVerificationHtml(own, entry)}`,
  }, body)}</article>`;
}
const computationBuildLink = entry => entry.buildLink;
function computationBuild(entry) {
  const w = weaponInfo(entry.weapon), defs = {};
  const state = { weapon: w.id, ...headlessBoardRowAxes(pageSay(), w, recommendationRow(entry), defs) };
  const rivens = Object.fromEntries(Object.entries(defs).map(([id, spec]) => [id, { name: boardRivenName(spec), state: boardRivenState(spec) }]));
  return { state, rivens };
}
function computationOptimizationHtml(entry, own = false) {
  const w = weaponInfo(entry.weapon);
  return `<article class="profile-build">${homeRecordHtml("optimization:" + entry.question, {
    image: w?.image ? IMG(w.image) : "", name: `${aT("Optimization")}${w ? ` · ${escHtml(weaponEntryName(w))}` : ""}`,
    sub: escHtml(measuredText(entry.completed_at, pageSay().zone)),
    result: `<span class="computation-credits">${computationWitnessHtml(entry.witnesses, true)}</span>`, side: profileVerificationHtml(own, entry),
  }, `<p class="fine">${aT("engine")} ${escHtml(entry.engine)}</p><a class="ghost-btn small" href="/calculations/${entry.question}">${aT("Calculation details")}</a>`)}</article>`;
}
function renderComputationState(state, kind = "profile") {
  if (userHomeEditing()) return;
  if (state === computationProfile && state.key === computationPageKey()) renderAuthPage(kind);
}
function rejectComputationProfile(state, error) {
  if ([401, 404].includes(error.status)) { state.closed = true; state.value = null; state.rows = []; state.error = error.message; }
}
async function loadProfileSummary(state) {
  state.statsLoading = true; state.statsError = "";
  try {
    const value = await computationCall(state.api + "?view=summary");
    if (state !== computationProfile || state.closed) return;
    state.value.profile = { ...state.value.profile, ...value.profile };
  } catch (error) {
    if (state !== computationProfile) return;
    rejectComputationProfile(state, error); state.statsError = error.message;
  } finally { state.statsLoading = false; renderComputationState(state); }
}
async function loadProfileRecords(state, page = 0) {
  const generation = state.recordsGeneration = (state.recordsGeneration || 0) + 1;
  if (page === state.recordPage + 1) state.recordCursors[page] = state.next;
  state.recordsLoading = true; state.recordsError = "";
  try {
    const query = new URLSearchParams(state.query);
    query.set("view", "records"); query.set("limit", String(LIST_PAGE_SIZE)); query.set("kind", state.tab);
    if (page && state.recordCursors[page]) query.set("before", JSON.stringify(state.recordCursors[page])); else query.delete("before");
    const value = await computationCall(state.api + "?" + query);
    if (state !== computationProfile || state.closed || generation !== state.recordsGeneration) return;
    const rows = value.kind === "board" ? await verifiedComputationRows(value.candidates || []) : value.candidates || [];
    if (state !== computationProfile || state.closed || generation !== state.recordsGeneration) return;
    state.value.profile = { ...state.value.profile, ...value.profile };
    state.rows = rows; state.next = value.next; state.recordPage = page;
    state.recordCursors.length = page + 1;
  } catch (error) {
    if (state !== computationProfile || generation !== state.recordsGeneration) return;
    rejectComputationProfile(state, error); state.recordsError = error.message;
  } finally { if (generation === state.recordsGeneration) { state.recordsLoading = false; renderComputationState(state); } }
}
async function loadComputationProfile(state, kind, more = false) {
  if (more && kind === "profile") { await loadProfileRecords(state, state.recordPage + 1); return; }
  state.loading = true; state.error = "";
  const id = location.pathname.split("/").filter(Boolean).at(-1);
  state.api = kind === "calculation" ? "/api/computations/" + id : id === "me" ? "/api/account/contribution-profile" : "/api/contributors/profile/" + id;
  state.query = location.search;
  try {
    const value = await computationCall(state.api + (kind === "profile" ? "?view=identity" : ""));
    if (state !== computationProfile) return;
    if (kind === "calculation") { state.value = value; return; }
    if (id === "me" && value.profile.you) {
      history.replaceState(history.state, "", localizedAppPath(userProfilePath(value.profile.id)) + location.search + location.hash);
      state.key = computationPageKey();
      state.owner = value.profile.id + ":" + (accountState.account?.id || "");
      state.api = "/api/contributors/profile/" + value.profile.id;
    }
    state.value = { profile: { ...state.value?.profile, ...value.profile }, kind: state.tab };
    state.loading = false; state.statsLoading = true; state.recordsLoading = true;
    renderComputationState(state);
    await Promise.all([loadProfileSummary(state), loadProfileRecords(state), ...(value.profile.you ? [loadRecommendationPoints()] : [])]);
  } catch (error) {
    if (state !== computationProfile) return;
    state.value = null; state.error = error.message;
  } finally { state.loading = false; renderComputationState(state, kind); }
}
function setProfileWeapon(id, context = profileWeaponPicker?.dataset.context || "records") {
  closeProfileWeaponPicker(false);
  if (context === "recommendations") {
    recommendationHistoryWeapon = id; recommendationHistoryOffset = 0;
    recommendationHistory = null; loadRecommendationHistory(); renderAuthPage("profile"); return;
  }
  const query = new URLSearchParams(location.search); query.delete("before");
  if (id) query.set("weapon", id); else query.delete("weapon");
  nav(location.pathname + (query.size ? "?" + query : "") + location.hash);
}
function closeProfileWeaponPicker(restore = true) {
  if (!profileWeaponPicker) return;
  profileWeaponPicker.remove(); profileWeaponPicker = null;
  document.body.classList.remove("profile-picker-open");
  const button = document.querySelector("[data-computation-weapon]");
  button?.setAttribute("aria-expanded", "false");
  if (restore) button?.focus({ preventScroll: true });
}
function openProfileWeaponPicker(context = "records") {
  if (profileWeaponPicker || authKindOf(location.pathname) !== "profile") return;
  setAccountPanel(false, false); closePopovers();
  const overlay = document.createElement("div"); overlay.className = "profile-weapon-window";
  overlay.dataset.context = context;
  overlay.innerHTML = `<section class="profile-weapon-dialog" role="dialog" aria-modal="true" aria-labelledby="profile-weapon-title">
    <header class="jump-head"><h2 id="profile-weapon-title">${aT("Search verified calculations")}</h2><button class="ghost-btn small" data-profile-picker-close>${aT("Close")} · Esc</button></header>
    <div class="profile-picker-tools"><div class="addbar"><input type="search" aria-label="${aT("Search weapons…")}" placeholder="${aT("Search weapons…")}"></div><button class="ghost-btn small" data-profile-weapon="">${aT("All weapons")}</button><span class="muted" role="status" data-profile-picker-count></span></div>
    <div class="combo-menu scroll-thin profile-picker-results"></div></section>`;
  profileWeaponPicker = overlay; document.body.append(overlay); document.body.classList.add("profile-picker-open");
  document.querySelector("[data-computation-weapon]")?.setAttribute("aria-expanded", "true");
  const input = overlay.querySelector("input"), results = overlay.querySelector(".combo-menu");
  const selected = context === "recommendations" ? recommendationHistoryWeapon : new URLSearchParams(location.search).get("weapon");
  const weapons = (META.weapons || []).filter(w => !w.hidden && (context !== "recommendations" || recommendationHistory?.weapons?.includes(w.id))).slice().sort((a, b) => weaponEntryName(a).localeCompare(weaponEntryName(b), LANG));
  const render = () => {
    const query = input.value.trim().toLocaleLowerCase(), matches = weapons.filter(w => searchHit(w, query));
    overlay.querySelector("[data-profile-picker-count]").textContent = trF("{n} results", { n: matches.length });
    results.innerHTML = matches.map(w => `<button type="button" class="opt" data-profile-weapon="${escHtml(w.id)}" aria-pressed="${w.id === selected}">
      ${imgTag(IMG(w.image), "mod")}<span class="info"><span class="mn">${escHtml(weaponEntryName(w))}</span><span class="me">${escHtml(tr(w.subtype || w.category || ""))}</span></span>${w.id === selected ? '<span aria-hidden="true">✓</span>' : ""}</button>`).join("") || `<p class="sim-empty">${aT("No matches")}</p>`;
  };
  onTyped(input, render);
  overlay.addEventListener("click", event => {
    if (event.target === overlay || event.target.closest("[data-profile-picker-close]")) closeProfileWeaponPicker();
    const pick = event.target.closest("[data-profile-weapon]");
    if (pick) setProfileWeapon(pick.dataset.profileWeapon, context);
  });
  overlay.addEventListener("keydown", event => {
    if (imeComposing(event)) return;
    if (event.key === "Escape") { event.preventDefault(); event.stopPropagation(); closeProfileWeaponPicker(); return; }
    const rows = [...results.querySelectorAll("button")];
    if (["ArrowDown", "ArrowUp"].includes(event.key) && (event.target === input || rows.includes(event.target))) {
      event.preventDefault(); event.stopPropagation();
      const index = rows.indexOf(event.target), next = index + (event.key === "ArrowDown" ? 1 : -1);
      (next < 0 ? input : rows[Math.min(next, rows.length - 1)])?.focus(); return;
    }
    if (event.key === "Enter" && event.target === input) { event.preventDefault(); rows[0]?.click(); }
    if (event.key !== "Tab") return;
    const nodes = [...overlay.querySelectorAll("button,input")].filter(node => !node.disabled && node.getClientRects().length);
    if (event.shiftKey && document.activeElement === nodes[0]) { event.preventDefault(); nodes.at(-1)?.focus(); }
    else if (!event.shiftKey && document.activeElement === nodes.at(-1)) { event.preventDefault(); nodes[0]?.focus(); }
  }, true);
  render(); input.focus({ preventScroll: true });
}
document.addEventListener("click", event => {
  const share = event.target.closest("[data-profile-share]");
  if (share) {
    const entry = computationProfile?.rows.find(row => row.identity === share.dataset.profileShare && row.ruler === share.dataset.ruler && row.mode === share.dataset.mode);
    if (entry) openBuildShare("profile", share.closest(".profile-build"), computationBuild(entry));
  }
  const search = event.target.closest("[data-computation-weapon]");
  if (search) openProfileWeaponPicker(search.dataset.computationWeapon || "records");
  const weapon = event.target.closest(".profile-filter[data-profile-weapon]");
  if (weapon) setProfileWeapon(weapon.dataset.profileWeapon);
  const retry = event.target.closest("[data-computation-retry]");
  if (retry) {
    if (retry.dataset.computationRetry && computationProfile?.value) {
      if (retry.dataset.computationRetry === "summary" && !computationProfile.statsLoading) loadProfileSummary(computationProfile);
      if (retry.dataset.computationRetry === "records" && !computationProfile.recordsLoading) loadProfileRecords(computationProfile);
      renderAuthPage("profile");
    } else { computationProfile = null; renderAuthPage(authKindOf(location.pathname)); }
  }
  const page = event.target.closest("[data-profile-page]");
  if (page && computationProfile && !computationProfile.recordsLoading) {
    const to = Number(page.dataset.profilePage);
    if (to >= 0 && Number.isInteger(to) && (to < computationProfile.recordPage || computationProfile.next)) {
      loadProfileRecords(computationProfile, to); renderAuthPage("profile");
    }
  }
});
// Public content is shared; account-owned controls and collections are rendered only for the owner.
function userHomeOwner(section = null) {
  return authKindOf(location.pathname) === "profile" && computationProfile?.key === computationPageKey()
    && !!accountState.account && !!computationProfile.value?.profile.you
    && (!section || (new URLSearchParams(location.search).get("section") || "recommendations") === section);
}
function userHomeEditing() {
  return userHomeOwner() && authFlow.open === "profile" && !!document.activeElement?.closest(".profile-inline-editor");
}
function userHomeSectionPath(section) {
  const query = new URLSearchParams(location.search); query.set("section", section); query.delete("before");
  return location.pathname + "?" + query + location.hash;
}
function userHomeControlsHtml(profile) {
  if (!profile.you || !userHomeOwner()) return "";
  return `<nav class="profile-private" aria-label="${aT("Personal center")}">
    <button class="ghost-btn btn-sm" data-auth="open" data-open="profile">${aT(authFlow.open === "profile" ? "Close" : "Edit profile")}</button>
    <a class="ghost-btn btn-sm" data-user-section="presets" href="${escHtml(userHomeSectionPath("presets"))}">${aT("My presets")}</a>
    <a class="ghost-btn btn-sm" data-user-section="recommendations" href="${escHtml(userHomeSectionPath("recommendations"))}">${aT("My recommendations")}</a>
    <a class="ghost-btn btn-sm" data-user-section="explorations" href="${escHtml(userHomeSectionPath("explorations"))}">${aT("My explorations")}</a>
    ${contributionNameButton(profile)}</nav>
    <p class="fine">${aT(profile.named ? "Your name is public on calculations and the ranking." : "You are anonymous. Your calculation credit is kept.")}</p>
    ${authFlow.open === "profile" ? `<div class="profile-inline-editor">${accountProfileBlock(accountState.account)}</div>` : ""}`;
}
function userHomePrivateHtml(profile) {
  if (!profile.you || !userHomeOwner()) return "";
  const selected = new URLSearchParams(location.search).get("section");
  const section = ["presets","explorations"].includes(selected) ? selected : "recommendations";
  let content;
  if (section === "presets") {
    cloudForget(accountState.account.id);
    content = `<div class="block" id="cloud-items">${cloudListHtml()}</div><a class="ghost-btn small" href="/account/sync">${aT("Cloud sync")}</a>`;
  } else content = section === "explorations" ? explorationHistoryHtml() : recommendationsPage(accountState.account, true);
  return `<section class="profile-owner-section" aria-labelledby="profile-owner-title"><header class="profile-owner-heading"><h2 id="profile-owner-title">${aT("Personal center")}</h2><span class="tag muted">${aT("Only you")}</span></header>
    <nav class="profile-tabs" aria-label="${aT("Personal center")}">${[["recommendations", "My recommendations"], ["presets", "My presets"], ["explorations", "My explorations"]].map(([id, label]) => `<a data-user-section="${id}" href="${escHtml(userHomeSectionPath(id))}"${section === id ? ' aria-current="page"' : ""}>${aT(label)}</a>`).join("")}</nav>${content}</section>`;
}
document.addEventListener("click", event => {
  const link = event.target.closest("[data-user-section]");
  if (!link || !userHomeOwner() || event.button || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
  event.preventDefault(); event.stopPropagation();
  history.pushState(history.state, "", link.href); renderAuthPage("profile");
  document.querySelector(".profile-owner-section")?.scrollIntoView({ block: "start" });
}, true);
onTyped(document, event => {
  if (!["auth-username", "auth-display"].includes(event.target?.id) || authFlow.open !== "profile") return;
  const field = event.target.id === "auth-username" ? "username" : "display_name";
  authFlow.profileDraft = { ...(authFlow.profileDraft || accountState.account), [field]: event.target.value };
});

let accountIdentity = null;
function identityControlsHtml(state) {
  if (state.error) return `<p role="status">${aT(state.error)} <button class="ghost-btn small" data-auth="identity-retry">${aT("Retry")}</button></p>`;
  const value = state.value;
  if (!value) return `<p>${loadingHtml()}</p>`;
  const labelText = item => typeof item.label === "string" ? tr(item.label) : item.label?.[LANG] || item.label?.en || "";
  const selected = value.label || "none", available = value.labels.some(item => item.id === selected);
  return `<div class="inline-form identity-settings"><h3>${aT("Public identity")}</h3>
    <label><input type="checkbox" data-identity-anonymous${value.named ? "" : " checked"}> ${aT("Anonymous")}</label>
    <div class="field" data-identity-label${value.named ? "" : " hidden"}><label>${aT("Identity label")}
      <select data-identity-label-choice${value.named ? "" : " disabled"}><option value="none"${selected === "none" ? " selected" : ""}>${aT("No label")}</option>
      ${selected !== "none" && !available ? `<option value="${escHtml(selected)}" selected disabled>${aT("Unavailable")}</option>` : ""}
      ${value.labels.map(item => `<option value="${escHtml(item.id)}"${selected === item.id ? " selected" : ""}>${escHtml(labelText(item))}</option>`).join("")}</select></label></div>
    <button class="ghost-btn small" data-auth="identity-save">${aT("Save identity settings")}</button>
    <p class="set-note">${aT("Used wherever your contribution name appears.")}</p></div>`;
}
async function loadAccountIdentity(state) {
  try {
    const value = await accountCall("GET", "/api/account/identity");
    if (!value?.ok) throw new Error(ACCOUNT_SAYS[value?.reason] || "Account settings are unavailable.");
    state.value = value;
  } catch (error) { state.error = error.message; }
  if (state === accountIdentity && state.account === accountState.account?.id)
    for (const box of document.querySelectorAll("[data-identity-settings]")) box.innerHTML = identityControlsHtml(state);
}
function accountIdentityHtml(a) {
  if (accountIdentity?.account !== a.id) {
    accountIdentity = { account: a.id, value: null, error: "" }; loadAccountIdentity(accountIdentity);
  }
  return `<section data-identity-settings>${identityControlsHtml(accountIdentity)}</section>`;
}
document.addEventListener("change", event => {
  if (!event.target.matches("[data-identity-anonymous]")) return;
  const box = event.target.closest("[data-identity-settings]"), select = box.querySelector("[data-identity-label-choice]");
  box.querySelector("[data-identity-label]").hidden = event.target.checked; select.disabled = event.target.checked;
  if (!event.target.checked && select.selectedOptions[0]?.disabled) select.value = "none";
});

function developerHonors(honors = []) {
  const labels = [["core_developer", "WFSim Core Developer", '<svg viewBox="0 0 12 12" width="12" height="12" fill="none" stroke="currentColor"><path d="M4 3L1 6l3 3M8 3l3 3-3 3M7 1L5 11"/></svg>'], ["community_developer", "WFSim Community Developer", '<svg viewBox="0 0 12 12" width="12" height="12" fill="none" stroke="currentColor"><path d="M3 3l6 3-6 3V3"/><circle cx="3" cy="3" r="1.5" fill="currentColor"/><circle cx="9" cy="6" r="1.5" fill="currentColor"/><circle cx="3" cy="9" r="1.5" fill="currentColor"/></svg>']];
  return labels.filter(([id]) => honors.includes(id)).map(([id, name, icon]) =>
    ` <span class="contrib-mark developer-honor ${id}"><span aria-hidden="true">${icon}</span>${aT(name)}</span>`).join("");
}

function identityMarks(person) {
  return (extHookNow("contributorMark", person.mark) || "") + developerHonors(person.developer_honors);
}
function publicIdentityName(person, linked = true) {
  if (!person?.name) return `<span class="public-identity"><span class="rank-name muted">${aT("Anonymous contributor")}</span></span>`;
  const name = linked && person.profile ? userProfileLink(person.profile, person.name, "rank-name")
    : `<span class="rank-name">${escHtml(person.name)}</span>`;
  return `<span class="public-identity">${name}${identityMarks(person)}</span>`;
}
function contributorsCountText(n) {
  return n > 0 ? trF(n === 1 ? "{n} contributor" : "{n} contributors", { n: n.toLocaleString(accountLocale()) }) : "";
}
function contributorsCountHtml() {
  return contributorsState == null ? "" : escHtml(contributorsCountText(contributorsTotal));
}
function contributorsYourRanksHtml(d) {
  if (!d || !d.ranks) return "";
  const fmt = (n) => Number(n).toLocaleString(accountLocale());
  const parts = [["week", "Weekly ranking"], ["recent", "Monthly ranking"], ["all", "All-time ranking"]]
    .filter(([id]) => Number.isFinite(d.ranks[id]))
    .map(([id, label]) => {
      const of = d.rank_totals && Number.isFinite(d.rank_totals[id]) && d.rank_totals[id] > 0
        ? ` / ${fmt(d.rank_totals[id])}` : "";
      return `${aT(label)} <span class="rank-place">#${fmt(d.ranks[id])}${escHtml(of)}</span>`;
    });
  return parts.length ? `<div class="kv"><dt>${aT("Your ranking")}</dt><dd>${parts.join(" · ")}</dd></div>` : "";
}
function communityProjectCard(project) {
  const links = [["homepage", "Project homepage"], ["source", "Source code"], ["download", "Download"]];
  const icon = project.icon ? `<img class="community-project-icon" src="${escHtml(project.icon)}" width="32" height="32" alt="">`
    : '<svg class="community-project-icon" viewBox="0 0 32 32" width="32" height="32" aria-hidden="true"><rect x="2" y="5" width="28" height="22" rx="5" fill="none" stroke="currentColor" stroke-width="1.6"/><path d="m8 12 5 4-5 4m8 0h8" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>';
  return `<article class="block community-project">
    <div class="bh"><h2>${icon} ${escHtml(project.name)}</h2>${project.verified ? `<span class="tag ok">${aT("Verified by WFSim")}</span>` : ""}</div>
    <div class="bb"><div class="rank-who">${publicIdentityName(project.developer)}</div>
    <p>${aT(project.description)}</p>
    <div class="community-project-links">${links.filter(([key]) => project.links?.[key]).map(([key, label]) =>
      `<a class="ghost-btn" href="${escHtml(project.links[key])}" target="_blank" rel="noopener">${aT(label)}</a>`).join("")}</div></div></article>`;
}
async function communityProjectsPage(main) {
  main.innerHTML = `<div class="settings solo community-projects-page"><div class="set-main"><h1 class="page">${aT("Community Projects")}</h1>
    <p>${aT("Discover independent projects built around WFSim and verified by WFSim.")}</p>
    <div class="community-project-grid" data-community-projects aria-live="polite">${aT("Loading…")}</div>
    <p class="set-note">${aT("Verification confirms usefulness and compatibility, not official authorship.")}</p>
    <h2>${aT("Apply for project listing")}</h2>
    <div class="community-project-apply">
      <a class="ghost-btn" href="https://discord.gg/H4BMqvYFVg" target="_blank" rel="noopener">Discord</a>
      <a class="ghost-btn" href="https://qm.qq.com/q/uiXrMSTs8S" target="_blank" rel="noopener">${aT("QQ group")}</a>
    </div>
    </div></div>`;
  const list = main.querySelector("[data-community-projects]");
  const result = await accountCall("GET", "/api/community/projects");
  if (!list.isConnected) return;
  if (!result?.ok) { list.textContent = tr("Could not load community projects."); return; }
  list.innerHTML = result.projects.map(communityProjectCard).join("");
}
// Personal history and linked-device priority default on for this account and
// can be switched off independently on this browser. The task captures the
// active choice so a later login cannot claim another person's build.
const explorationPreferenceKey = profile => "wfsim-explore:" + profile;
function explorationChoice() {
  const profile = accountState.account?.profile_id;
  if (!profile || boardConsent() !== "yes") return null;
  try {
    const setting = localStorage.getItem(explorationPreferenceKey(profile));
    return setting === "off" ? null : { profile, prefer: setting !== "keep" };
  } catch { return { profile, prefer: true }; }
}
function explorationOptions() {
  if (!accountState.account?.profile_id || boardConsent() !== "yes") return "";
  const choice = explorationChoice();
  return `<div class="explore-options">
    <label><input type="checkbox" data-explore-save${choice ? " checked" : ""}> ${aT("Keep my simulator submissions in private history")}</label>
    <span class="fine">${aT("Saves future simulator submissions from this browser to your account. Public builds stay anonymous.")} <a href="${userProfilePath()}?section=explorations#explorations">${aT("My explorations")}</a></span>
    <label><input type="checkbox" data-explore-prefer${choice?.prefer ? " checked" : ""}${choice ? "" : " disabled"}> ${aT("Prefer my submissions on my linked devices")}</label>
    <span class="fine">${aT("For 24 hours, linked devices that already compute may take these tasks first. No reservation or extra points.")}</span>
    <span role="status"></span></div>`;
}
document.addEventListener("change", event => {
  const box = event.target.closest?.(".explore-options"), profile = accountState.account?.profile_id;
  if (!box || !profile) return;
  const keep = box.querySelector("[data-explore-save]"), prefer = box.querySelector("[data-explore-prefer]");
  if (!keep.checked) prefer.checked = false;
  prefer.disabled = !keep.checked;
  try {
    localStorage.setItem(explorationPreferenceKey(profile), keep.checked ? prefer.checked ? "prefer" : "keep" : "off");
    renderBoardConsent();
    renderBoardOutcome();
    $("board-consent")?.querySelector(keep === event.target ? "[data-explore-save]" : "[data-explore-prefer]")?.focus({preventScroll:true});
  } catch {
    keep.checked = prefer.checked = false; prefer.disabled = true;
    box.querySelector('[role="status"]').textContent = tr("Could not save this setting.");
  }
});

async function loadExplorations(state, page, action = {}) {
  if (state.loading || !userHomeOwner("explorations")) return;
  state.loading = true; state.error = false;
  const owner = accountState.account.id;
  const answer = await accountCall("POST", "/api/account/explorations", {before: state.cursors[page], ...action}, 20000);
  if (computationProfile?.explorations !== state || owner !== accountState.account?.id) return;
  state.loading = false;
  if (answer?.ok && Array.isArray(answer.rows)) {
    state.rows = answer.rows; state.page = page; state.cursors.length = page+1;
    if (answer.next) state.cursors.push(answer.next);
  } else if (answer?.ok && (action.stop || action.remove)) {
    return loadExplorations(state, action.remove && state.rows.length === 1 ? Math.max(0,page-1) : page);
  } else state.error = true;
  if (userHomeOwner("explorations")) renderComputationState(computationProfile);
}
function explorationSummary(row) {
  const w = weaponInfo(row.weapon);
  const title = w ? weaponEntryName(w) : row.weapon;
  const lines = [title + " · " + (row.ruler ? benchmarkName(row.ruler) : tr("Build Library")) + " · " + (w ? modeLabel(w,row.mode) : row.mode),
    tr("Submitted") + " · " + new Date(row.submitted_at).toLocaleString(accountLocale())];
  if (row.phase === "rejected" || row.phase === "cancelled") lines.push(tr("Not admitted"));
  else if (row.first_entry == null) lines.push(tr(row.phase === "admitted" ? "Added to the library" : "Awaiting intake"));
  else {
    lines.push(tr(row.first_entry ? "First added to the library" : "Already in the library"));
    if (row.ruler) lines.push(row.score == null ? tr("Awaiting measurement") :
      [tr("Recorded score"),fmtScore(row.score) + " " + (row.metric || "").toUpperCase(),
        measuredText(row.measured_at,pageSay().zone),row.measured_by?.replace(/^verified:/,"")].filter(Boolean).join(" · "));
    if (row.best_place) lines.push([tr("Best published group rank") + " #" + row.best_place,fmtScore(row.ranked_score),measuredText(row.ranked_at,pageSay().zone),row.ranked_engine].filter(Boolean).join(" · "));
    if (row.record_score != null) lines.push(tr("Group record improved") + " · " + fmtScore(row.previous_best) + " → " + fmtScore(row.record_score) +
      (row.previous_best > 0 ? " (+" + ((row.record_score/row.previous_best-1)*100).toFixed(2) + "%)" : ""));
  }
  return lines;
}
function explorationCard(row,i) {
  const [title, ...lines] = explorationSummary(row);
  const button = (action,label) => `<button type="button" class="ghost-btn small" data-explore-action="${action}" data-row="${i}">${aT(label)}</button>`;
  const active = row.prefer && row.score == null && !["cancelled","rejected"].includes(row.phase) &&
    Date.now() - Date.parse(row.submitted_at) < 86400000;
  let card = "";
  if (row.first_entry != null) {
    try { card = recommendationHistoryCard({...row,record:row.build}); } catch { /* Keep the captured axes readable. */ }
  }
  if (!card) card = `<code>${escHtml(JSON.stringify(row.build))}</code>`;
  return `<article class="explore-entry"><details><summary><b>${escHtml(title)}</b>
    ${lines.map(line=>`<span>${escHtml(line)}</span>`).join("")}</summary>
    ${card}</details>
    <div class="explore-actions">${button("copy","Copy submission record")}${active ? button("stop","Stop preferring this task") : ""}
    ${button("remove","Delete private record")}</div><div role="status"></div></article>`;
}
function explorationHistoryHtml() {
  let state = computationProfile.explorations;
  if (!state) {
    state = computationProfile.explorations = {rows:[], page:0, cursors:[null]};
    loadExplorations(state,0);
  }
  const note = aT("These records show submissions to WFSim. They do not establish authorship or ownership.")
    + " " + aT("Scores use board rules, including standardized riven rolls. Ranks update after publication.");
  const nav = (n,label) => `<button class="ghost-btn small" data-explore-page="${n}">${aT(label)}</button>`;
  return `<div id="explorations"><p class="fine">${note}</p>${state.loading ? loadingHtml() :
    (state.error ? aT("Could not load records.") : state.rows.map(explorationCard).join("") || aT("No saved submissions yet.")) +
    `<div class="explore-actions">${nav(0,"Refresh")}${state.page ? nav(state.page-1,"Previous") : ""}
    ${state.cursors[state.page+1] ? nav(state.page+1,"Next") : ""}</div>`}</div>`;
}
document.addEventListener("click", async event => {
  const b = event.target.closest?.("[data-explore-action],[data-explore-page]");
  if (!b || !userHomeOwner("explorations")) return;
  const state = computationProfile.explorations;
  if (!state || state.loading) return;
  if (b.dataset.explorePage != null) return loadExplorations(state,Number(b.dataset.explorePage));
  const row = state.rows[Number(b.dataset.row)], status = b.closest("article").querySelector(':scope > [role="status"]');
  if (b.dataset.exploreAction === "copy") {
    let share = JSON.stringify(row.build);
    if (row.first_entry != null && weaponInfo(row.weapon)) {
      try {
        const build = computationBuild({...row,record:row.build});
        share = inlineShareUrl(row.weapon,prepareShare(build).inline);
      } catch { /* An unavailable item keeps its submitted data. */ }
    }
    const text = ["WFSim",...explorationSummary(row),share,
      tr("These records show submissions to WFSim. They do not establish authorship or ownership.")].join("\n");
    try { await navigator.clipboard.writeText(text); status.textContent = tr("text copied"); }
    catch { const field=document.createElement("textarea");field.readOnly=true;field.value=text;status.replaceChildren(field);field.select(); }
    return;
  }
  if (b.dataset.exploreAction === "remove" && !b.dataset.confirmed) {
    b.dataset.confirmed="1"; b.textContent=tr("Confirm deletion");
    b.onblur=()=>{delete b.dataset.confirmed; b.textContent=tr("Delete private record");};
    return;
  }
  return loadExplorations(state,state.page,{[b.dataset.exploreAction]:row.request_id});
});

// ---- CONTRIBUTOR BADGES AND HONOURS ------------------------------------------------
//
// docs/BOARD.md §"Contributor badges" owns the rules. The ids and English names
// below mirror the public catalogue `worker/badges.js` `BADGES`; the names are
// the tr keys, so translations live in data/i18n. A closed ranking period's
// badges carry counts and awards; the long-term badge derives its stage and
// stars from credited UTC days. Anonymous rows and profiles show none.

const BADGE_CATALOG = {
  weekly_champion: { name: "Weekly Champion", kind: "week" },
  weekly_top3: { name: "Weekly Gold", kind: "week" },
  weekly_top10: { name: "Weekly Silver", kind: "week" },
  weekly_top20: { name: "Weekly Bronze", kind: "week" },
  monthly_champion: { name: "Monthly Champion", kind: "month" },
  monthly_top3: { name: "Monthly Gold", kind: "month" },
  monthly_top10: { name: "Monthly Silver", kind: "month" },
  monthly_top20: { name: "Monthly Bronze", kind: "month" },
  contribution: { name: "Long-Term Contribution", kind: "day" },
};
const BADGE_ROMAN = ["", "I", "II", "III", "IV", "V"];
const BADGE_LONG_ICON = `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="8.7" stroke-dasharray="50.4 4.3" transform="rotate(-58 12 12)"/><circle cx="12" cy="12" r="5.5"/><circle cx="12" cy="12" r="1.7" fill="currentColor" stroke="none"/></svg>`;
let badgeIconSeq = 0;
function badgeGlyphHtml(id) {
  const info = badgeInfo(id);
  if (id === "contribution") return `<span class="badge-glyph" aria-hidden="true">${BADGE_LONG_ICON}</span>`;
  const tier = /_champion$/.test(id) ? "crown" : /_top3$/.test(id) ? "gold" : /_top10$/.test(id) ? "silver" : "bronze";
  const shape = tier === "crown"
    ? `<path d="M2.5 6.4 7.3 10.6 12 2.4l4.7 8.2 4.8-4.2-1.6 11H4.1L2.5 6.4z"/>`
    : `<circle cx="12" cy="9" r="8"/><path d="M8.3 14 6 23.4 9.2 21.2 10.4 23.4 11 15zM15.7 14 18 23.4 14.8 21.2 13.6 23.4 13 15z"/>`;
  const mask = `badge-mask-${++badgeIconSeq}`;
  const letters = tier === "crown"
    ? (info.kind === "month" ? "M8.8 15.2v-4.7l3.2 3 3.2-3v4.7" : "M7.8 10.8l1 4.9 3.2-4.2 3.2 4.2 1-4.9")
    : (info.kind === "month" ? "M8.8 11.3V6.6l3.2 3 3.2-3v4.7" : "M7.8 6.6l1 4.7 3.2-4 3.2 4 1-4.7");
  const width = info.kind === "month" ? "1.55" : "1.75";
  return `<span class="badge-glyph badge-glyph-${tier}" aria-hidden="true"><svg viewBox="0 0 24 24" aria-hidden="true" fill="currentColor"><defs><mask id="${mask}" maskUnits="userSpaceOnUse" x="0" y="0" width="24" height="24"><rect width="24" height="24" fill="#000"/><g fill="#fff">${shape}</g><path d="${letters}" fill="none" stroke="#000" stroke-width="${width}" stroke-linecap="butt" stroke-linejoin="miter"/></mask></defs><g mask="url(#${mask})">${shape}</g></svg></span>`;
}
const badgeSeen = new Map();
const badgeInfo = (id) => BADGE_CATALOG[id] || { name: id, kind: "week" };
const badgeKind = (b) => (b.id === "contribution" ? "day" : badgeInfo(b.id).kind);
const badgeKey = (b) => (b.stage ? `${b.id}:${b.stage}` : b.id);
function badgeText(b, { count = true } = {}) {
  let text = tr(badgeInfo(b.id).name);
  if (b.stage) {
    text += ` ${BADGE_ROMAN[b.stage] || b.stage}`;
    if (b.stars > 0) text += ` ${b.stars >= 6 ? "★×" + b.stars : "★".repeat(b.stars)}`;
  }
  if (count && b.count) text += ` ×${b.count}`;
  return text;
}
function badgePillHtml(b, { interactive = true, count = true, detailKey = "" } = {}) {
  if (!b || !b.id) return "";
  const key = detailKey || badgeKey(b), prev = badgeSeen.get(key) || {};
  const merged = { ...prev, ...b, awards: b.awards && b.awards.length ? b.awards : prev.awards || [] };
  badgeSeen.set(key, merged);
  const shown = { ...b, awards: merged.awards }, kind = badgeKind(merged);
  const inner = `${badgeGlyphHtml(shown.id)}<span class="badge-text">${escHtml(badgeText(shown, { count }))}</span>`;
  return interactive
    ? `<button type="button" class="badge-pill badge-${kind}" data-badge-detail="${escHtml(key)}" aria-haspopup="dialog">${inner}</button>`
    : `<span class="badge-pill badge-${kind}">${inner}</span>`;
}
function honoursSpan(starts_at, ends_at) {
  const day = (at, shift = 0) => {
    const d = new Date(at);
    d.setUTCDate(d.getUTCDate() + shift);
    return `${d.getUTCFullYear()}-${String(d.getUTCMonth() + 1).padStart(2, "0")}-${String(d.getUTCDate()).padStart(2, "0")}`;
  };
  return `${day(starts_at)} - ${day(ends_at, -1)}`;
}
function honoursPeriodLabel(p) {
  const label = p.kind === "week"
    ? trF("Week {week} of {year}", { week: p.week, year: p.year })
    : trF("Month {month} of {year}", { month: p.month, year: p.year });
  return `${label} · ${honoursSpan(p.starts_at, p.ends_at)}`;
}
function honoursHref(kind, p = null) {
  const params = new URLSearchParams({ period: kind });
  if (p) {
    params.set("year", String(p.year));
    params.set(kind === "week" ? "week" : "month", String(kind === "week" ? p.week : p.month));
  }
  return "/honours?" + params.toString();
}
function badgeDetailHtml(b) {
  const kind = badgeKind(b);
  const rule = kind === "week" ? "Given to the contributors ranked in one closed UTC week."
    : kind === "month" ? "Given to the contributors ranked in one closed UTC month."
    : "Given for each UTC day with credited contribution: stages at 7, 30, 90, 180 and 365 days, then a star for each further 365 days.";
  let html = `<div class="badge-detail-head">${badgePillHtml(b, { interactive: false, count: false })}</div><p class="set-note">${aT(rule)}</p>`;
  if (kind === "day") {
    if (b.days !== undefined) html += `<p class="badge-detail-line">${escHtml(trF("{n} credited days", { n: b.days }))}${b.next !== undefined ? ` · ${escHtml(trF("{n} more days to the next step.", { n: b.to_next }))}` : ""}</p>`;
  } else if (b.awards && b.awards.length) {
    html += `<ul class="badge-detail-list">${b.awards.map((a) => {
      const period = honoursHref(a.kind, a);
      return `<li><a href="${escHtml(period)}">${escHtml(honoursPeriodLabel(a))}</a> · #${a.rank} · ${escHtml(trF("{n} points", { n: a.points }))}</li>`;
    }).join("")}</ul>`;
  }
  return html;
}
let badgePopKey = null;
function badgePopClose() {
  const pop = $("badge-detail-pop");
  if (pop) pop.remove();
  badgePopKey = null;
}
function badgeDetailOpen(key, anchor) {
  if (badgePopKey === key) { badgePopClose(); return; }
  badgePopClose();
  const b = badgeSeen.get(key);
  if (!b) return;
  const pop = document.createElement("div");
  pop.id = "badge-detail-pop";
  pop.className = "badge-detail-pop";
  pop.setAttribute("role", "dialog");
  pop.innerHTML = badgeDetailHtml(b);
  document.body.appendChild(pop);
  badgePopKey = key;
  const r = anchor.getBoundingClientRect(), box = pop.getBoundingClientRect();
  const left = Math.min(window.innerWidth - box.width - 8, Math.max(8, r.left + r.width / 2 - box.width / 2));
  let top = r.bottom + 6;
  if (top + box.height > window.innerHeight - 8) top = Math.max(8, r.top - box.height - 6);
  pop.style.left = `${Math.round(left)}px`;
  pop.style.top = `${Math.round(top)}px`;
}

let badgeAccount = null;
let badgeLoad = { owner: null, done: false, loading: false, unavailable: false, error: "" };
let badgePick = null, badgeSaving = false, badgeMsg = "";
async function loadAccountBadges(force = false) {
  const owner = accountState.account?.id || null;
  if (!owner) {
    badgeAccount = null; badgePick = null; badgeMsg = "";
    badgeLoad = { owner: null, done: true, loading: false, unavailable: false, error: "" };
    return;
  }
  if (!force && badgeLoad.owner === owner && (badgeLoad.done || badgeLoad.loading)) return;
  badgeLoad = { owner, done: false, loading: true, unavailable: false, error: "" };
  badgeMsg = "";
  const r = await accountCall("GET", "/api/account/badges");
  if ((accountState.account?.id || null) !== owner) return;
  badgeLoad.loading = false; badgeLoad.done = true;
  if (r && r.ok) {
    badgeAccount = r; badgeLoad.unavailable = false; badgeLoad.error = "";
  } else {
    badgeAccount = null;
    badgeLoad.unavailable = !!r && r.reason === "unavailable";
    badgeLoad.error = (r && r.reason) || "network";
  }
  badgePick = badgeAccount ? { profile: badgeAccount.shown.profile.slice(), row: badgeAccount.shown.row } : null;
  if (authKindOf(location.pathname) === "account") renderAuthPage("account");
}
async function saveBadgeChoice(profile, row) {
  if (badgeSaving || !badgeAccount) return;
  const chosen = profile.filter(Boolean);
  if (chosen.length > 5) {
    badgeMsg = "too_many";
    if (authKindOf(location.pathname) === "account") renderAuthPage("account");
    return;
  }
  badgeSaving = true; badgeMsg = "";
  const r = await accountCall("POST", "/api/account/badges/show", { profile: chosen, row });
  badgeSaving = false;
  if (r && r.ok) {
    badgeAccount.shown = r.shown;
    badgePick = { profile: r.shown.profile.slice(), row: r.shown.row };
    badgeMsg = "Saved";
  } else {
    badgeMsg = r && r.reason === "not_earned" ? "not_earned" : r && r.reason === "bad_choice" ? "bad_choice" : "save_failed";
  }
  if (authKindOf(location.pathname) === "account") renderAuthPage("account");
}
function badgePickRowHtml(b, pick) {
  const inProfile = pick.profile.includes(b.id), inRow = pick.row === b.id;
  const slot = pick.profile.indexOf(b.id);
  const name = escHtml(tr(badgeInfo(b.id).name));
  return `<tr><td class="badge-pick-main" aria-label="${escHtml(badgeText(b))}">${badgePillHtml(b, { interactive: false })}</td>
    <td><label class="badge-pick-cell"><input type="checkbox" data-badge-pick="profile" data-badge-id="${escHtml(b.id)}" aria-label="${name} · ${escHtml(aT("Profile page"))}"${inProfile ? " checked" : ""}>${slot >= 0 ? `<span class="badge-slot">${slot + 1}</span>` : ""}</label></td>
    <td><label class="badge-pick-cell"><input type="radio" name="badge-row" data-badge-pick="row" value="${escHtml(b.id)}" aria-label="${name} · ${escHtml(aT("Ranking row"))}"${inRow ? " checked" : ""}></label></td></tr>`;
}
function accountBadgesBlock() {
  if (!accountState.account) return "";
  const owner = accountState.account.id;
  const head = `<div class="block" id="badges"><div class="bh"><h2>${aT("Badges")}</h2></div><div class="bb">`;
  if (badgeLoad.owner !== owner || !badgeLoad.done) {
    return `${head}<p class="set-note" style="margin:0">${loadingHtml("Loading…")}</p></div></div>`;
  }
  if (badgeLoad.unavailable || !badgeAccount) {
    const why = badgeLoad.unavailable ? "The badge archive is not enabled on this site." : "Could not load badges.";
    return `${head}<p class="set-note" style="margin:0">${aT(why)}</p></div></div>`;
  }
  const pick = badgePick || { profile: [], row: null };
  const chosen = pick.profile.filter(Boolean);
  const over = chosen.length > 5;
  const earned = badgeAccount.badges || [];
  const list = earned.length
    ? `<table class="badge-pick-table"><thead><tr><th>${aT("Badges")}</th><th>${escHtml(trF("Shown on {place}", { place: aT("Profile page") }))}</th><th>${escHtml(trF("Shown on {place}", { place: aT("Ranking row") }))}</th></tr></thead>
      <tbody>${earned.map((b) => badgePickRowHtml(b, pick)).join("")}<tr><td class="badge-pick-main set-note">${aT("No ranking badge")}</td><td></td>
        <td><label class="badge-pick-cell"><input type="radio" name="badge-row" data-badge-pick="row" value="none" aria-label="${escHtml(aT("No ranking badge"))}"${pick.row ? "" : " checked"}></label></td></tr></tbody></table>`
    : `<p class="set-note" style="margin:0 0 8px">${aT("No badges yet. Finishing in a closed ranking period or contributing on 7 UTC days earns the first one.")}</p>`;
  const say = badgeMsg === "Saved" ? "Saved" : badgeMsg === "not_earned" ? "One of those badges is no longer earned."
    : badgeMsg === "bad_choice" ? "That badge choice is not valid." : badgeMsg === "save_failed" ? "Could not save badges." : "";
  return `${head}<p class="set-note" style="margin:0 0 10px">${aT("When anonymous, your ranking row and profile page show no badges.")}</p>
    ${list}${earned.length ? `<div class="badge-pick-actions"><button type="button" class="ghost-btn btn-sm" data-badge-action="hide"${badgeSaving ? " disabled" : ""}>${aT("Hide all")}</button>
      <button type="button" class="run-btn btn-sm" data-badge-action="save"${badgeSaving || over ? " disabled" : ""}>${aT("Save badges")}</button>
      <span class="set-note" role="status">${over ? aT("Choose at most five profile badges.") : say ? aT(say) : ""}</span></div>` : ""}</div></div>`;
}
function contributorsBadgesHtml(d) {
  const owner = accountState.account && accountState.account.id;
  if (!owner || !d || !d.named || !badgeAccount || badgeLoad.owner !== owner) return "";
  const shown = (badgeAccount.shown && badgeAccount.shown.profile) || [];
  const badges = shown.map((id) => (badgeAccount.badges || []).find((b) => b.id === id)).filter(Boolean);
  const body = badges.length
    ? `<span class="badge-row">${badges.map((b) => badgePillHtml(b)).join("")}</span> <a class="set-note badge-edit-link" href="/account">${aT("Edit badges")}</a>`
    : `<span class="set-note">${aT("None shown")}</span> <a class="set-note badge-edit-link" href="/account">${aT("Choose badges")}</a>`;
  return `<div class="kv"><dt>${aT("Badges")}</dt><dd>${body}</dd></div>`;
}
function profileBadgesHtml(p) {
  if (!p || !p.named || !Array.isArray(p.badges) || !p.badges.length) return "";
  return `<div class="profile-badges badge-row">${p.badges.map((b) => badgePillHtml(b)).join("")}</div>`;
}
function ownProfileBadgesHtml() {
  const owner = accountState.account && accountState.account.id;
  if (!owner || !badgeAccount || badgeLoad.owner !== owner) return "";
  return (badgeAccount.shown?.profile || []).map((id) => (badgeAccount.badges || []).find((b) => b.id === id))
    .filter(Boolean).map((b) => badgePillHtml(b)).join("");
}

let honoursState = null;
function honoursQuery() {
  const q = new URLSearchParams(location.search);
  const period = q.get("period") === "month" ? "month" : "week";
  const year = q.get("year"), count = period === "week" ? q.get("week") : q.get("month");
  const key = year && count ? `${period}:${year}:${count}` : `${period}:latest`;
  const params = new URLSearchParams({ period });
  if (year && count) {
    params.set("year", year);
    params.set(period === "week" ? "week" : "month", count);
  }
  return { period, year, count, key, query: params.toString() };
}
function honoursRowHtml(r) {
  const who = r.name ? `<span class="public-identity">${r.profile ? userProfileLink(r.profile, r.name, "rank-name") : `<span class="rank-name">${escHtml(r.name)}</span>`}${identityMarks(r)}${r.badge ? badgePillHtml(r.badge, { detailKey: `honours:${r.profile || r.name}:${r.rank}` }) : ""}</span>`
    : `<span class="rank-name muted">${aT("Anonymous contributor")}</span>`;
  const points = r.points == null ? "" : `<span class="rank-pts">${escHtml(r.points.toLocaleString(accountLocale()))}</span>`;
  return `<li class="honours-row"><span class="rank-n">#${r.rank}</span><span class="rank-who">${who}</span>${points}</li>`;
}
function honoursBoardHtml(board, latest) {
  const p = board.period, kind = p.kind;
  const tiers = [[1, 1, "champion"], [2, 4, "top3"], [5, 10, "top10"], [11, 20, "top20"]];
  const rows = board.rows || [];
  const sections = tiers.map(([from, to, tier]) => {
    const got = rows.filter((r) => r.rank >= from && r.rank <= to);
    if (!got.length) return "";
    const id = `${kind === "week" ? "weekly" : "monthly"}_${tier}`;
    const ranks = from === to ? trF("Rank {n}", { n: from }) : trF("Ranks {from}~{to}", { from, to });
    return `<section class="honours-tier"><h3><span class="badge-tier-name">${escHtml(tr(badgeInfo(id).name))}</span><span class="set-note">${escHtml(ranks)}</span></h3>
      <ol class="honours-list">${got.map(honoursRowHtml).join("")}</ol></section>`;
  }).join("");
  const rest = rows.filter((r) => r.rank > 20);
  const restHtml = rest.length ? `<details class="honours-tier honours-fold"><summary><span class="badge-tier-name">${aT("Other contributors")}</span><span class="set-note">${escHtml(trF("{n} contributors", { n: rest.length }))}</span></summary>
      <ol class="honours-list honours-other">${rest.map(honoursRowHtml).join("")}</ol></details>` : "";
  return `<div class="honours-head"><span class="honours-when">${escHtml(honoursPeriodLabel(p))} · ${escHtml(trF("{n} contributors", { n: board.total }))}</span>
    ${latest ? `<a class="ghost-btn btn-sm" href="/contributors">${aT("Full ranking")}</a>` : ""}</div>
    ${sections || `<p class="set-note">${aT("No ranked contributors in this period.")}</p>`}${restHtml}`;
}
function honoursKeyGroupHtml(title, items, note) {
  return `<div class="kv"><dt>${escHtml(tr(title))}</dt><dd><ul class="honours-key-list">${items}</ul>
    <p class="set-note">${aT(note)}</p></dd></div>`;
}
function honoursKeyHtml() {
  const rankNote = (from, to) => from === to ? trF("Rank {n}", { n: from }) : trF("Ranks {from}~{to}", { from, to });
  const tiers = (kind) => [[1, 1, "champion"], [2, 4, "top3"], [5, 10, "top10"], [11, 20, "top20"]].map(([from, to, tier]) =>
    `<li>${badgePillHtml({ id: `${kind}_${tier}` }, { interactive: false, count: false })}<span class="set-note">${escHtml(rankNote(from, to))}</span></li>`).join("");
  const stages = [7, 30, 90, 180, 365].map((days, i) =>
    `<li>${badgePillHtml({ id: "contribution", stage: i + 1 }, { interactive: false, count: false })}<span class="set-note">${escHtml(`${days} ${tr("days")}`)}</span></li>`).join("");
  return `<div class="block honours-key"><div class="bh"><h2>${aT("How badges are earned")}</h2></div><div class="bb"><dl class="kvs">
    ${honoursKeyGroupHtml("Weekly badges", tiers("weekly"), "The top 20 contributors of each closed UTC week earn a weekly badge for that ranking.")}
    ${honoursKeyGroupHtml("Monthly badges", tiers("monthly"), "The top 20 contributors of each closed UTC month earn a monthly badge for that ranking.")}
    ${honoursKeyGroupHtml("Long-term badge", stages, "Credited UTC days count toward the long-term badge: stages at 7, 30, 90, 180 and 365 days, and a star for each further 365 days.")}
  </dl></div></div>`;
}
function honoursHtml(state) {
  const h = state.h;
  const tabs = ["week", "month"].map((k) => segmentButton(tr(k === "week" ? "Weekly" : "Monthly"), h.period === k,
    `data-honours-period="${k}"`)).join(" ");
  let body;
  if (!state.loaded) body = `<p class="set-note" style="margin:0">${loadingHtml("Loading…")}</p>`;
  else if (state.reason === "unavailable") body = `<p class="set-note" style="margin:0">${aT("The badge archive is not enabled on this site.")}</p>`;
  else if (!state.board) body = `<p class="set-note" style="margin:0">${aT(state.reason === "bad_period" ? "That period is not available." : "No settled period here yet.")}</p>`;
  else body = honoursBoardHtml(state.board, !h.year);
  const selected = (p) => h.year === String(p.year) && h.count === String(h.period === "week" ? p.week : p.month);
  const options = [`<option value="${h.period}:"${h.year ? "" : " selected"}>${aT("Latest")}</option>`]
    .concat(state.periods.map((p) => `<option value="${escHtml(`${h.period}:${p.year}:${h.period === "week" ? p.week : p.month}`)}"${selected(p) ? " selected" : ""}>${escHtml(honoursPeriodLabel(p))}</option>`)).join("");
  return `<div class="settings solo"><div class="set-main honours-page"><h1 class="page">${aT("Honours")}</h1>
    <p class="set-note">${aT("Contributors who ranked highest in each closed week and month, and the long-term contribution badges.")}</p>
    <div class="block"><div class="bh"><span class="oseg">${tabs}</span>
      <label class="set-note honours-pick">${aT("Period")} <select id="honours-period">${options}</select></label></div>
      <div class="bb">${body}</div></div>${honoursKeyHtml()}</div></div>`;
}
function honoursPage(main) {
  const h = honoursQuery();
  if (!honoursState || honoursState.key !== h.key) {
    const state = { key: h.key, h, loaded: false, periods: [], board: null, reason: "" };
    honoursState = state;
    Promise.all([
      accountCall("GET", `/api/badges/periods?period=${h.period}`),
      accountCall("GET", "/api/badges/honours?" + h.query),
    ]).then(([periods, board]) => {
      if (honoursState !== state) return;
      state.loaded = true;
      state.periods = periods && periods.ok ? periods.periods : [];
      state.board = board && board.ok ? board : null;
      state.reason = (!board && !periods) ? "send_failed"
        : (board && !board.ok && board.reason) || (periods && !periods.ok && periods.reason) || (board ? "" : "not_found");
      if (authKindOf(location.pathname) === "honours") renderAuthPage("honours");
    });
  }
  const state = honoursState;
  main.innerHTML = honoursHtml(state);
  const sel = $("honours-period");
  if (sel) sel.addEventListener("change", () => {
    const [kind, year, count] = sel.value.split(":");
    nav(year && count ? honoursHref(kind, { year: Number(year), [kind === "week" ? "week" : "month"]: Number(count) }) : honoursHref(kind));
  });
}

document.addEventListener("click", (event) => {
  const pill = event.target.closest?.("[data-badge-detail]");
  if (pill) { event.preventDefault(); badgeDetailOpen(pill.dataset.badgeDetail, pill); return; }
  if (event.target.closest?.("#badge-detail-pop a")) { badgePopClose(); return; }
  const tab = event.target.closest?.("[data-honours-period]");
  if (tab) { event.preventDefault(); badgePopClose(); nav(honoursHref(tab.dataset.honoursPeriod)); return; }
  const action = event.target.closest?.("[data-badge-action]");
  if (action) {
    event.preventDefault();
    if (action.dataset.badgeAction === "save" && badgePick) saveBadgeChoice(badgePick.profile, badgePick.row);
    else if (action.dataset.badgeAction === "hide" && badgePick) saveBadgeChoice([], null);
    return;
  }
  if (badgePopKey && !event.target.closest?.("#badge-detail-pop")) badgePopClose();
});
document.addEventListener("change", (event) => {
  const el = event.target.closest?.("[data-badge-pick]");
  if (!el || !badgeAccount || !badgePick) return;
  if (el.dataset.badgePick === "row") {
    if (el.checked) badgePick.row = el.value === "none" ? null : el.value;
  } else {
    const id = el.dataset.badgeId;
    if (el.checked) {
      if (!badgePick.profile.includes(id)) {
        const free = badgePick.profile.indexOf(null);
        if (free >= 0) badgePick.profile[free] = id; else badgePick.profile.push(id);
      }
    } else {
      const at = badgePick.profile.indexOf(id);
      if (at >= 0) badgePick.profile[at] = null;
    }
  }
  badgeMsg = "";
  if (authKindOf(location.pathname) === "account") renderAuthPage("account");
});
document.addEventListener("keydown", (event) => { if (event.key === "Escape" && badgePopKey && !imeComposing(event)) badgePopClose(); });
window.addEventListener("resize", badgePopClose);
window.addEventListener("popstate", badgePopClose);
