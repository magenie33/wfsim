// Personal analysis uses immutable optimization artifacts; published comparisons read the board.

/// The ruler the reader picked, by id. Null = the first one with a riven row.
let raRuler = null;
/// The riven row the reader has open, by its board key.
let raPick = null;

const raStat = (id) => {
  const s = rivenStat(id);
  return s ? rivenStatName(s) : id;
};
const raShown = (r) => String(r.shown != null ? r.shown : (r.score || 0).toFixed(4));
/// A board riven's stats WITH the roll each was stored at — the shape alone is
/// not the card the score was measured on.
const raRolls = (rv) => {
  const rows = rv.bonuses.map((id, i) => ({ id, slot: String(i), roll: rv.rolls?.[i] }))
    .concat(rv.malus ? [{ id: rv.malus, slot: "malus", roll: rv.rolls?.[rv.bonuses.length] }] : []);
  return rivenDisplayOrder(rivenPoolAll(), rows).map((s) => `${s.slot === "malus" ? "−" : "+"}${raStat(s.id)}`
    + (s.roll == null ? "" : ` ×${Number(Number(s.roll).toFixed(3))}`)).join(" · ");
};

/// A BOARD ROW AS THE SIMULATOR DRAWS A BUILD, and the way into the Builder.
function raBuild(w, x, head) {
  const rec = measuredRecordHtml(x.row);
  return `<div class="ra-build"><div class="sb-h">${escHtml(head)} · <b>${escHtml(raShown(x.row))}</b>${
    rec ? ` <span class="fd-when" title="${escHtml(measuredNote())}">${rec}</span>` : ""}</div>`
    + cardOfState(boardRowState(w, x.row), w)
    + `<a class="ghost-btn small sb-edit" href="${weaponPath(w.id)}/builder" data-ra-open="${escHtml(x.key)}">${
      escHtml(tr("open in Builder"))}</a></div>`;
}

/// THE ROW OPENED THE WAY THE BUILD BAR OPENS IT — its ruler, then the row,
/// through the door — and then the Builder, where an official build is read-only.
async function raOpen(w, x) {
  await agentDo("shell.preset.open", { bar: "scenario", preset: x.row.benchmark });
  await agentDo("shell.preset.open", { bar: "build", preset: x.key });
  nav(weaponPath(w.id) + "/builder");
}

// Published row arrays are replaced on reload. The selected row and language
// affect rendering, not ranking.
let raRankMemo = null;
function raRankedGroups(meta, w, rows, depth) {
  const memo = raRankMemo;
  if (memo && memo.meta === meta && memo.w === w && memo.rows === rows && memo.depth === depth) return memo.groups;
  const deep = boardGroupLeaders(rows);
  const groups = rivenGroups(meta, w, (rows || []).filter((r) => deep(r, depth)));
  raRankMemo = { meta, w, rows, depth, groups };
  return groups;
}

function renderPublishedRivens() {
  const box = $("riven-published");
  const w = weaponInfo($("weapon").value);
  if (!box || !w || !META) return;
  const wanted = raRuler || libraryDefaultBenchmark();
  if (!ensureBoardCell(w.id, wanted, renderPublishedRivens)) {
    const failed = boardCellUnavailable(w.id, wanted);
    box.innerHTML = benchSelectorHtml(wanted) + `<p class="wb-empty">${failed ? escHtml(tr("The board could not be reached.")) : loadingHtml()}</p>`;
    wireBenchSelector(box, (id) => { raRuler = id; renderPublishedRivens(); }); return;
  }
  // AS DEEP AS THE BUILD BAR READS, so every row drawn here is one it can open.
  const groups = raRankedGroups(META, w, BOARD[w.id], boardDepth);
  if (!benchList().some((b) => b.id === raRuler)) raRuler = benchList()[0]?.id;
  const ruler = raRuler;
  const selector = benchSelectorHtml(ruler);
  const wire = () => wireBenchSelector(box, (id) => { raRuler = id; raPick = null; renderPublishedRivens(); });
  if (!groups.some((g) => g.ruler_id === ruler)) {
    box.innerHTML = selector + `<p class="wb-empty">${escHtml(tr("No riven build of this weapon has been measured yet."))}</p>`;
    wire(); return;
  }
  const mine = groups.filter((g) => g.ruler_id === ruler);
  const all = mine.flatMap((g) => g.rivens);
  const pick = all.find((x) => x.key === raPick) || all[0];
  const group = mine.find((g) => g.rivens.includes(pick));
  const tables = mine.map((g) => {
    const rows = g.rivens.map((x) => `<tr class="wb-row${x === pick ? " sel" : ""}" data-ra="${escHtml(x.key)}">`
      + `<td>${escHtml(raRolls(x.row.riven))}</td><td class="wb-score">${escHtml(raShown(x.row))}</td>`
      + `<td class="wb-score">${x.gain == null ? "—" : escHtml(gainPct(x.gain))}</td>`
      + `<td class="wb-when">${measuredRecordHtml(x.row, false)}</td></tr>`).join("");
    return `<p class="wb-ceiling">${escHtml(modeLabel(w, g.mode))} · ${escHtml(tr("The board's best riven-free build"))}: <b>${
      g.top ? escHtml(raShown(g.top.row)) : "—"}</b></p>`
      + `<table class="wb-tab"><thead><tr><th>${escHtml(tr("Riven"))}</th><th>${escHtml(tr("Score"))}</th>`
      + `<th>${escHtml(tr("vs the best riven-free build"))}</th><th>${escHtml(tr("Record"))}</th></tr></thead><tbody>${rows}</tbody></table>`;
  }).join("");
  const builds = [pick && raBuild(w, pick, tr("With this riven")),
    group && group.top && raBuild(w, group.top, tr("The board's best riven-free build"))].filter(Boolean).join("");
  box.innerHTML = selector
    + `<p class="wb-terms">${escHtml(benchmarkName(ruler))}</p>` + tables
    + `<div class="ra-builds">${builds}</div>`;
  const byKey = new Map(mine.flatMap((g) => (g.top ? [g.top] : []).concat(g.rivens)).map((x) => [x.key, x]));
  wire();
  box.querySelectorAll("[data-ra]").forEach((el) => el.addEventListener("click", () => {
    raPick = el.dataset.ra;
    renderPublishedRivens();
  }));
  box.querySelectorAll("[data-ra-open]").forEach((el) => el.addEventListener("click", (e) => {
    e.preventDefault();
    const x = byKey.get(el.dataset.raOpen);
    if (x) raOpen(w, x);
  }));
}

// Personal reports read the task artifact, including its submitted card and board.
let pendingRivenAnalysis = null, rivenAnalysisDialog = null;
let rivenAnalysisGeneration = 0, rivenAnalysisSignature = "";
const rivenAnalysisPath = (weapon, id) => `${weaponPath(weapon)}/riven-analyst${id ? "?analysis-result=" + encodeURIComponent(id) : ""}`;
function openRivenAnalysisLink(event, anchor) {
  event.stopPropagation();
  if (event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
  event.preventDefault(); closePopovers(); nav(anchor.pathname + anchor.search);
}
function rivenAnalysisLink(id) {
  if (!isRivenId(id) || isReadOnlyRivenId(id)) return "";
  return `<a class="rv-analyze ghost-btn small" onclick="openRivenAnalysisLink(event, this)" href="${weaponPath(presetWeapon())}/riven-analyst?analyze=${encodeURIComponent(id.slice(RIVEN_PREFIX.length))}" title="${escHtml(tr("Analyze this riven"))}">${escHtml(tr("Analyze"))}</a>`;
}
function renderRivenAnalyst() {
  const box = $("riven-analyst"), weapon = presetWeapon();
  if (!box || !weapon || !META) return;
  if (box.dataset.weapon !== weapon || box.dataset.lang !== LANG || !$("riven-analysis-report")) {
    box.dataset.weapon = weapon; box.dataset.lang = LANG;
    box.innerHTML = `<section class="analysis-panel"><div class="analysis-heading"><div><h3>${escHtml(tr("My analyses"))}</h3><p class="sim-hint">${escHtml(tr("Your card's actual rolls, the fx search and the official fight."))}</p></div>`
      + `<div class="analysis-actions"><a class="ghost-btn" href="${weaponPath(weapon)}/rivens">${escHtml(tr("Manage rivens"))}</a><button class="cu-btn" id="riven-analysis-new">${escHtml(tr("Analyze a riven"))}</button></div></div>`
      + `<div id="riven-analysis-queue"></div><div id="riven-analysis-report"></div><div id="riven-analysis-history"></div></section>`
      + `<details class="analysis-panel" id="riven-published-panel"><summary>${escHtml(tr("Published rivens"))}</summary><div id="riven-published"></div></details>`;
    $("riven-analysis-new").onclick = () => openRivenAnalysisDialog();
  }
  renderPublishedRivens();
  refreshRivenAnalysis(true).catch(userTaskFailed);
  const query = new URLSearchParams(location.search), asked = query.get("analyze");
  const pending = pendingRivenAnalysis?.weapon === weapon ? pendingRivenAnalysis : null;
  pendingRivenAnalysis = null;
  if (asked || pending) {
    history.replaceState(history.state, "", localizedAppPath(rivenAnalysisPath(weapon)));
    openRivenAnalysisDialog(pending?.ids || [asked], pending?.ruler);
  }
}
function closeRivenAnalysisDialog(restore = true) {
  const dialog = rivenAnalysisDialog;
  if (!dialog) return;
  closePopovers(); dialog.overlay.remove(); rivenAnalysisDialog = null;
  document.body.classList.remove("analysis-dialog-open");
  if (restore && dialog.focus?.isConnected) dialog.focus.focus({ preventScroll: true });
}
function openRivenAnalysisDialog(ids = [], ruler = appraisalRuler || benchList()[0]?.id) {
  closeRivenAnalysisDialog(false);
  const weapon = presetWeapon();
  let cards;
  const selected = new Set(ids);
  const overlay = document.createElement("div"); overlay.className = "analysis-overlay";
  overlay.id = "riven-analysis-dialog";
  rivenAnalysisDialog = { overlay, focus: document.activeElement, weapon };
  overlay.innerHTML = `<div class="analysis-dialog" role="dialog" aria-modal="true" aria-labelledby="analysis-dialog-title"><div class="jump-head"><h3 id="analysis-dialog-title">${escHtml(tr("Analyze a riven"))}</h3><button class="ghost-btn" data-analysis-close aria-label="${escHtml(tr("Close"))}">×</button></div>`
    + `<div class="analysis-dialog-body"><p class="sim-hint">${escHtml(tr("Your card's actual rolls, the fx search and the official fight."))}</p><div id="analysis-cards"></div><div id="analysis-card-preview"></div><div id="analysis-board"></div>`
    + `<fieldset class="analysis-executors"><legend>${escHtml(tr("Compute with"))}</legend><label><input type="radio" name="analysis-executor" value="local" checked> ${escHtml(tr("This device"))}</label>`
    + `<label><input type="radio" name="analysis-executor" value="community"${communityTaskCapable({ kind: "appraisal" }) ? "" : " disabled"}> ${escHtml(tr("Community compute"))}</label></fieldset>`
    + `<p class="sim-hint" id="analysis-executor-note"></p><p class="sim-hint">${escHtml(tr("The card is fixed when you start. Grading reads the current board. Editing your riven later leaves this report unchanged."))}</p>`
    + `<p class="sim-hint" data-optimization-build-consent></p>`
    + `<a class="ghost-btn" href="${weaponPath(weapon)}/rivens">${escHtml(tr("Import or edit in Rivens"))} →</a></div>`
    + `<div class="analysis-dialog-foot"><span id="analysis-submit-note" role="status"></span><button class="cu-btn" id="analysis-submit">${escHtml(tr("Start analysis"))}</button></div></div>`;
  document.body.append(overlay); document.body.classList.add("analysis-dialog-open");
  renderOptimizationBuildConsent();
  const submit = $("analysis-submit");
  const drawCards = () => {
    cards = taskClone(loadPresetList(RIVENS));
    for (const id of selected) if (!cards.some(card => card.id === id)) selected.delete(id);
    $("analysis-cards").innerHTML = cards.length ? cards.map(card => `<div class="analysis-card-row"><label class="analysis-card-choice"><input type="checkbox" data-analysis-card="${escHtml(card.id)}"${selected.has(card.id) ? " checked" : ""}><span><b>${escHtml(card.name)}</b><span>${escHtml(raRolls({ bonuses: (card.state.bonuses || []).map(stat => stat.id), malus: card.state.malus?.id, rolls: (card.state.bonuses || []).map(stat => stat.roll).concat(card.state.malus ? [card.state.malus.roll] : []) }))}</span></span></label>${rivenEditButton(RIVEN_PREFIX + card.id)}</div>`).join("") : `<p class="wb-empty">${escHtml(tr("no rivens for this weapon yet"))}</p>`;
    submit.disabled = !!submit.dataset.running || !selected.size;
    const preview = () => { $("analysis-card-preview").innerHTML = cards.filter(card => selected.has(card.id)).map(card => rivenSpecCardHtml(weaponInfo(weapon), { spec: card.state })).join(""); };
    preview();
    $("analysis-cards").querySelectorAll("[data-analysis-card]").forEach(input => input.onchange = () => {
      if (input.checked) selected.add(input.dataset.analysisCard); else selected.delete(input.dataset.analysisCard);
      submit.disabled = !!submit.dataset.running || !selected.size; preview();
    });
  };
  const drawBoard = () => { $("analysis-board").innerHTML = benchSelectorHtml(ruler); wireBenchSelector($("analysis-board"), id => { ruler = id; drawBoard(); }); };
  const executorNote = () => { $("analysis-executor-note").textContent = tr(overlay.querySelector('[name="analysis-executor"]:checked').value === "community"
    ? "Community compute receives these calculation inputs. The official replay runs on this device; keep WFSim open."
    : "The search and official replay run on this device. You can keep using WFSim while they run."); };
  overlay.querySelectorAll('[name="analysis-executor"]').forEach(input => input.onchange = executorNote);
  rivenAnalysisDialog.refreshExecutor = () => {
    const community = overlay.querySelector('[name="analysis-executor"][value="community"]');
    community.disabled = !communityTaskCapable({ kind: "appraisal" });
    community.title = community.disabled ? tr("Community execution is unavailable.") : "";
    if (community.disabled && community.checked) overlay.querySelector('[name="analysis-executor"][value="local"]').checked = true;
    executorNote();
  };
  rivenAnalysisDialog.refreshCards = drawCards;
  drawCards(); drawBoard(); rivenAnalysisDialog.refreshExecutor();
  overlay.querySelector("[data-analysis-close]").onclick = () => closeRivenAnalysisDialog();
  overlay.onclick = event => { if (event.target === overlay) closeRivenAnalysisDialog(); };
  overlay.addEventListener("keydown", event => {
    if (imeComposing(event)) return;
    if (event.key === "Escape" && !document.querySelector('.popover:not([hidden])')) { event.preventDefault(); event.stopPropagation(); closeRivenAnalysisDialog(); }
    if (event.key !== "Tab") return;
    const nodes = [...overlay.querySelectorAll('button,input,a[href],[tabindex="0"]')].filter(node => !node.disabled && node.offsetParent !== null);
    if (event.shiftKey ? document.activeElement === nodes[0] : document.activeElement === nodes.at(-1)) {
      event.preventDefault(); (event.shiftKey ? nodes.at(-1) : nodes[0])?.focus();
    }
  }, true);
  submit.onclick = async () => {
    if (presetWeapon() !== weapon) return closeRivenAnalysisDialog(false);
    if (submit.dataset.running) return;
    submit.dataset.running = "1";
    submit.disabled = true;
    const requestedRuler = ruler, note = overlay.querySelector("#analysis-submit-note");
    try {
      const destination = overlay.querySelector('[name="analysis-executor"]:checked').value;
      note.textContent = tr("Loading the board…");
      await submitSavedAppraisals([...selected], requestedRuler, destination, { weapon, cards,
        progress: (done, total) => { note.textContent = trF("Replaying ranking builds {done} / {total}", { done, total }); } });
      appraisalRuler = requestedRuler;
      if (rivenAnalysisDialog?.overlay === overlay) closeRivenAnalysisDialog();
      await refreshRivenAnalysis(true);
    } catch (error) {
      note.textContent = tr(error.message);
    } finally {
      delete submit.dataset.running;
      submit.disabled = !selected.size;
    }
  };
  overlay.querySelector("[data-analysis-close]").focus({ preventScroll: true });
}
function analysisFrozenState(record) {
  const verdict = record.result.verdict;
  const refs = [...new Set((verdict.state.slots || []).map(slot => slot.mod).filter(isRivenId))];
  return frozenTaskBuild(verdict.state, { weapon: record.request.weapon,
    rivens: refs.map(id => ({ id: id.slice(RIVEN_PREFIX.length), spec: verdict.riven })) });
}
const analysisOptimizerLink = record => `${weaponPath(record.weapon || record.request.weapon)}/optimizer?task-result=${encodeURIComponent(record.id)}`;
async function analysisArtifacts(weapon) {
  const queue = userTasks || await initUserTasks();
  if (typeof queue.store.artifactMetas === "function") {
    return (await queue.store.artifactMetas(weapon, ["appraisal"])).filter(record => record.has_verdict);
  }
  return (await queue.store.entries("artifact:")).filter(record => record.kind === "appraisal" && record.request.weapon === weapon && record.result?.verdict)
    .sort((a, b) => b.at.localeCompare(a.at));
}
async function refreshRivenAnalysis(redraw = false) {
  rivenAnalysisDialog?.refreshExecutor?.();
  if (!META || !document.body.classList.contains("on-ranalyst") || !$("riven-analysis-history")) return;
  const weapon = presetWeapon(), queue = await initUserTasks();
  if (weapon !== presetWeapon() || !document.body.classList.contains("on-ranalyst")) return;
  const tasks = userTaskItems().filter(task => task.kind === "appraisal" && task.request.weapon === weapon);
  const pending = tasks.filter(task => task.state !== "succeeded");
  const waiting = tasks.filter(task => task.state === "queued");
  const focused = document.activeElement?.dataset;
  const list = $("riven-analysis-queue");
  const progressSignature = JSON.stringify([LANG, userTaskDetails, !!communityTaskCapabilities, pending.map(task => [task.id, task.state, task.error, task.result_ref, task.delivery_pending, task.destination])]);
  if (list.dataset.signature === progressSignature) {
    for (const row of list.querySelectorAll("[data-task-id]")) {
      const task = pending.find(item => item.id === row.dataset.taskId);
      if (task) updateUserTaskProgress(row, task);
    }
  } else {
    list.innerHTML = pending.map(task => userTaskRow(task, waiting)).join("");
    list.dataset.signature = progressSignature;
  }
  watchOptimizationClocks();
  $("riven-analysis-queue").onclick = event => {
    const action = event.target.closest("[data-user-task-action]");
    if (action) userTaskAction(action.dataset.userTaskAction, action.dataset.userTask).then(() => refreshRivenAnalysis(true)).catch(userTaskFailed);
  };
  if (focused?.userTask) [...$("riven-analysis-queue").querySelectorAll("[data-user-task]")].find(node => node.dataset.userTask === focused.userTask && node.dataset.userTaskAction === focused.userTaskAction)?.focus({ preventScroll: true });
  const chosen = new URLSearchParams(location.search).get("analysis-result");
  const signature = JSON.stringify([weapon, chosen, tasks.map(task => [task.id, task.state, task.result_ref]), LANG]);
  if (!redraw && signature === rivenAnalysisSignature) return;
  rivenAnalysisSignature = signature;
  const generation = ++rivenAnalysisGeneration;
  const records = await analysisArtifacts(weapon);
  if (generation !== rivenAnalysisGeneration || weapon !== presetWeapon() || !document.body.classList.contains("on-ranalyst")) return;
  const selectedId = chosen || records[0]?.id || null;
  const selected = selectedId ? await queue.store.value(`artifact:${selectedId}`) : null;
  if (generation !== rivenAnalysisGeneration || weapon !== presetWeapon() || !document.body.classList.contains("on-ranalyst")) return;
  const box = $("riven-analysis-history");
  box.innerHTML = `<h3>${escHtml(tr("Analysis history"))}</h3><p class="sim-hint">${escHtml(tr("Saved in this browser"))}</p>` + (records.length ? `<div class="analysis-table-wrap"><table class="wb-tab"><thead><tr>${["Riven", "Board", "Riven grade", "vs the best riven-free build", "Record"].map(label => `<th>${escHtml(tr(label))}</th>`).join("")}</tr></thead><tbody>${records.map(record => {
    const rivenName = record.riven_name || record.origin?.riven_name || tr("Riven");
    const ruler = record.ruler || record.origin?.ruler;
    const grade = record.grade ?? record.result?.verdict?.grade;
    const gain = record.gain !== undefined ? record.gain : record.result?.verdict?.gain;
    return `<tr><td><a href="${rivenAnalysisPath(weapon, record.id)}">${escHtml(rivenName)}</a></td><td>${escHtml(benchmarkName(ruler))}</td><td>${grade}/100</td><td>${gain == null ? "—" : escHtml(gainPct(gain))}</td><td>${escHtml(new Date(record.at).toLocaleString())}</td></tr>`;
  }).join("")}</tbody></table></div>` : `<p class="wb-empty">${escHtml(tr("No analyses yet. Choose a saved riven to start."))}</p>`);
  if (selected?.kind === "appraisal" && selected.request.weapon === weapon && selected.result?.verdict) renderRivenAnalysisReport(selected);
  else $("riven-analysis-report").innerHTML = chosen ? `<p class="wb-empty">${escHtml(tr("This result is no longer available."))}</p>` : "";
}
function analysisBuildHtml(state, w) {
  return `<section class="analysis-build"><h4>${escHtml(tr("Graded build"))}</h4>${cardOfState(state, w)}`
    + `<button type="button" class="ghost-btn" data-analysis-builder>${escHtml(tr("open in Builder"))}</button></section>`;
}
function wireAnalysisBuild(box, record) {
  box.querySelector("[data-analysis-builder]").onclick = async event => {
    const button = event.currentTarget;
    button.disabled = true;
    try { await openAnalysisBuild(record); }
    catch (error) { presetToast(tr(error.message)); }
    finally { button.disabled = false; }
  };
}
function renderRivenAnalysisReport(record) {
  const box = $("riven-analysis-report"), v = record.result.verdict, w = weaponInfo(record.request.weapon);
  const state = analysisFrozenState(record);
  const notes = headlessRivenGradeNotes(pageSay(), v);
  box.innerHTML = `<article class="analysis-report"><div class="analysis-heading"><div><h3>${escHtml(record.origin.riven_name || tr("Riven"))}</h3><p class="sim-hint">${escHtml(benchmarkName(record.origin.ruler))}</p></div><div class="analysis-heading-side"><div class="analysis-grade"><b>${v.grade}<small>/100</small></b><span>${escHtml(tr("Riven grade"))}</span></div>${SHARE_ENABLED ? `<button type="button" class="ghost-btn small" data-analysis-share-top>${escHtml(tr("Share analysis"))}</button>` : ""}</div></div>`
    + `<div class="analysis-metrics"><div><span>${escHtml(tr("Score"))} · ${escHtml(tr((META.metrics || []).find(metric => metric.id === v.metric)?.label || v.metric))}</span><b>${escHtml(v.shown)}</b></div><div><span>${escHtml(tr("vs the best riven-free build"))}</span><b>${v.gain == null ? "—" : escHtml(gainPct(v.gain))}</b></div><div><span>${escHtml(tr("The board's best riven-free build"))}</span><b>${v.top == null ? "—" : escHtml(v.top)}</b></div></div>`
    + `<p class="sim-hint">${escHtml(new Date(v.at).toLocaleString())} · ${escHtml(tr("Engine"))}: ${escHtml(record.engine)}${record.engine !== ENGINE_ID ? ` · ${escHtml(tr("Measured with a different engine version."))}` : ""}</p>`
    + deliveryRecordHtml(record.result.delivery)
    + `<details class="analysis-standard"><summary>${escHtml(tr("Scoring standard (fx)"))}</summary>${notes.map(note => `<p>${escHtml(note)}</p>`).join("")}</details>`
    + analysisBuildHtml(state, w)
    + `<div class="analysis-actions"><a class="ghost-btn" href="${analysisOptimizerLink(record)}">${escHtml(tr("Optimizer record"))}</a><button class="cu-btn" data-analysis-share>${escHtml(tr("Share analysis"))}</button></div>`
    + `<div class="analysis-share" hidden></div></article>`;
  wireAnalysisBuild(box, record);
  const shareHost = box.querySelector(".analysis-share");
  const openShare = () => openAnalysisShare(record, state, shareHost).catch(userTaskFailed);
  box.querySelector("[data-analysis-share]").onclick = openShare;
  const topShare = box.querySelector("[data-analysis-share-top]");
  if (topShare) topShare.onclick = () => {
    openShare();
    shareHost.scrollIntoView({ block: "nearest", behavior: "smooth" });
  };
}
async function openAnalysisBuild(record) {
  if (presetWeapon() !== record.request.weapon) throw new Error("This result belongs to another weapon.");
  const weapon = record.request.weapon;
  const state = analysisFrozenState(record);
  const path = weaponPath(weapon) + "/builder";
  await nav(path);
  if (stripLocalePrefix(location.pathname) === path && presetWeapon() === weapon) openBuildPreview(state, weapon);
}
async function openAnalysisShare(record, state, host) {
  if (!host.hidden) { host.hidden = true; return; }
  host.hidden = false;
  const weapon = record.request.weapon;
  const prepared = prepareShare({ state });
  let url = prepared.plainUrl || inlineShareUrl(weapon, prepared.inline);
  const v = record.result.verdict;
  const lines = await shareText({ state });
  if (!host.isConnected || presetWeapon() !== weapon) return;
  const formatText = (link) => [`${weaponEntryName(weaponInfo(weapon))} · ${tr("Riven Analyst")} — WFSim`, benchmarkName(record.origin.ruler),
    `${tr("Riven grade")}: ${v.grade}/100 · ${tr("Score")}: ${v.shown}`,
    `${tr("vs the best riven-free build")}: ${v.gain == null ? "—" : gainPct(v.gain)}`,
    ...lines, ...headlessRivenGradeNotes(pageSay(), v), `${tr("Engine")}: ${record.engine}`, link].join("\n");
  const native = typeof navigator.share === "function";
  host.innerHTML = `<p class="sim-hint">${escHtml(tr("Share the analysis text with its build link. The link opens the build; the dated score stays in the text."))}</p>`
    + `<div class="sh-row"><input class="sh-url" type="text" readonly value="${escHtml(url)}">`
    + `<button type="button" class="cu-btn sh-primary" data-analysis-link>${escHtml(tr("copy link"))}</button>`
    + `<button type="button" class="cu-btn" data-analysis-copy>${escHtml(tr("copy as text"))}</button>`
    + (native ? `<button type="button" class="cu-btn" data-analysis-native>${escHtml(tr("share…"))}</button>` : "")
    + `</div><textarea rows="7" readonly aria-label="${escHtml(tr("Share analysis"))}"></textarea><span role="status"></span>`;
  const urlInput = host.querySelector(".sh-url");
  const area = host.querySelector("textarea");
  const status = host.querySelector('[role="status"]');
  const syncUrl = (next) => {
    url = next;
    urlInput.value = url;
    area.value = formatText(url);
  };
  syncUrl(url);
  urlInput.onclick = () => urlInput.select();
  host.querySelector("[data-analysis-link]").onclick = async () => {
    track("share.create", weapon, 1);
    track("share.entry", "riven_analyst");
    try { await navigator.clipboard.writeText(url); status.textContent = tr("link copied"); presetToast(tr("link copied")); }
    catch (_) { urlInput.select(); status.textContent = tr("press Ctrl+C to copy the selected link"); }
  };
  host.querySelector("[data-analysis-copy]").onclick = async () => {
    track("share.create", weapon, 2);
    track("share.entry", "riven_analyst");
    try { await navigator.clipboard.writeText(area.value); status.textContent = tr("text copied"); }
    catch (_) { area.select(); status.textContent = tr("press Ctrl+C to copy the selected link"); }
  };
  const nat = host.querySelector("[data-analysis-native]");
  if (nat) nat.onclick = async () => {
    track("share.create", weapon, 3);
    track("share.entry", "riven_analyst");
    try { await navigator.share({ title: `${weaponEntryName(weaponInfo(weapon))} · ${tr("Riven Analyst")} — WFSim`, text: area.value, url }); }
    catch (_) { /* closed */ }
  };
  prepared.code.then(code => storedShareUrl(weapon, code)).then(shortUrl => {
    if (shortUrl && shortUrl.includes("/s/")) prepared.plainUrl = shortUrl;
    if (shortUrl && shortUrl !== url && host.isConnected && !host.hidden && presetWeapon() === weapon) syncUrl(shortUrl);
  }).catch(() => {});
}
