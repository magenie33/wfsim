// ---- Riven appraisal: a chat's riven, searched in the reader's own browser ----
//
// docs/AGENT.md §"Riven appraisal". `/appraise/<code>` opens the weapon's
// OPTIMIZER under the official ruler with the appraisal's own built-in search
// (`riven_appraisal` in `data/search/presets.yaml`, read-only like every
// built-in) and starts it at once. The tab keeps nothing: its storage lives in memory, so none of it
// reaches the reader's own builds, rivens or optimizer. When it finishes the
// winner goes back to the appraisal and every finalist to the board; the page
// sends a BUILD and never a number — the chat's bot replays it before it says one.

/// The appraisal open on this page: `{ code, job, phase, first }`, or null.
let appraisal = null;

const appraisalActive = () => !!(appraisal && appraisal.job);

/// THIS TAB KEEPS NOTHING: from here on its `localStorage` is a copy in memory,
/// read through to the real one for what it has not written. The appraisal's
/// riven, ruler, search and other local writes live and die with the tab.
function isolateAppraisalStorage() {
  if (isolateAppraisalStorage.done) return;
  isolateAppraisalStorage.done = true;
  const real = { get: Storage.prototype.getItem, set: Storage.prototype.setItem, del: Storage.prototype.removeItem };
  const mem = new Map();
  const ours = (st) => { try { return st === window.localStorage; } catch (_) { return false; } };
  Storage.prototype.getItem = function (k) { return ours(this) && mem.has(k) ? mem.get(k) : real.get.call(this, k); };
  Storage.prototype.setItem = function (k, v) {
    if (ours(this)) mem.set(k, String(v)); else real.set.call(this, k, v);
  };
  Storage.prototype.removeItem = function (k) { if (ours(this)) mem.set(k, null); else real.del.call(this, k); };
}

/// THE LINK, ANSWERED: read the appraisal, put the address on its weapon's
/// optimizer, draw that page, set it up and start. The search it runs is
/// `headlessRivenGainRequest`'s — the one the bot freezes with no page, so every
/// computer that runs this riven gain searches the same question — and the
/// controls set up beside it show that search. `freeze` stops before running,
/// writing `{ engine, request, context }` to `body[data-request]`.
async function openAppraisal(code, freeze = false) {
  isolateAppraisalStorage();
  let job = null;
  try {
    const r = await fetch(`/api/appraise/${encodeURIComponent(code)}`);
    job = r.ok ? await r.json() : null;
  } catch (_) { job = null; }
  const w = job && job.ok && weaponInfo(job.weapon);
  if (!w) {
    history.replaceState(null, "", "/");
    await route();
    presetToast(tr("This riven gain could not be found — it may have expired."));
    return;
  }
  appraisal = { code: job.code, job, phase: job.done ? "done-before" : "setting-up", first: null };
  history.replaceState(null, "", `${weaponPath(w.id)}/optimizer`);
  await route();
  renderAppraisal();
  if (job.done && !freeze) return;
  try {
    await setUpAppraisal(w, job);
    const asked = headlessRivenGainRequest(META, { weapon: w.id, ruler: job.ruler, card: job.riven || {},
      rivenId: appraisal.rivenMod.slice(RIVEN_PREFIX.length), leader: appraisal.leader || null });
    if (!asked) throw new Error(`unknown ruler ${job.ruler}`);
    if (freeze) {
      const normalized = await api("/api/computation/input", { kind: "optimization", request: asked.request, context: asked.context });
      if (!normalized?.ok) throw new Error(normalized?.error || "Invalid appraisal input.");
      asked.request = normalized.request;
      asked.context = normalized.context;
      asked.input_schema = normalized.schema;
      document.body.dataset.request = JSON.stringify({ engine: ENGINE_ID, ...asked });
      return;
    }
    appraisal.phase = "searching";
    renderAppraisal();
    await runSearch(() => asked.request, { appraisal: { code: appraisal.code, profile: accountState.account?.profile_id || null } });
  } catch (e) {
    appraisal.phase = "failed";
    appraisal.error = String((e && e.message) || e);
    if (freeze) document.body.dataset.request = JSON.stringify({ error: appraisal.error });
    renderAppraisal();
  }
}

/// THE SEARCH, as its preset states it: the official ruler, the riven as the
/// asker's card reads, and one riven-pinned start under the preset's strategy,
/// answering with the preset's count at its runs a candidate.
async function setUpAppraisal(w, job) {
  if (w.no_riven) throw new Error("This weapon takes no riven.");
  await agentDo("shell.preset.open", { bar: "scenario", preset: job.ruler });
  const rv = job.riven || {};
  const id = newRiven({ bonuses: (rv.bonuses || []).map((b) => ({ id: b.id, roll: b.roll })),
    malus: rv.malus ? { id: rv.malus.id, roll: rv.malus.roll } : null,
    rank: rv.rank != null ? rv.rank : rivenRules().max_rank, polarity: rv.polarity || "madurai" });
  // THE APPRAISAL'S OWN BUILT-IN SEARCH, opened like any other: read-only, so
  // the starts the asker's riven rides in cannot be taken out from under it.
  appraisal.rivenMod = RIVEN_PREFIX + id;
  appraisal.card = rv;
  appraisal.leader = await headlessFetchBoardLeader(META, w.id, job.ruler, (wid, ruler) => pageBoardReader().weapon(META, wid, ruler));
  const own = ((META.search_presets || {}).presets || []).find((p) => p.riven);
  if (own) pickPreset(optBarCfg(), "search:" + own.id);
}

/// THE BANNER over the optimizer: what this page is doing for whom, and how far.
function renderAppraisal() {
  const block = $("opt-block");
  if (!block) return;
  let box = $("appraisal-banner");
  if (!appraisalActive()) { if (box) box.remove(); return; }
  if (!box) {
    box = document.createElement("div");
    box.id = "appraisal-banner";
    box.className = "appraisal";
    block.prepend(box);
  }
  const p = appraisal.phase;
  const said = {
    "setting-up": tr("Setting up the search…"),
    searching: tr("Someone asked Nona about this riven in a chat. Your browser is finding its best build — a minute or a few. When it finishes, the build goes back to the chat and onto the board."),
    sending: tr("Sending the build back…"),
    sent: appraisal.first ? tr("Done — Nona will post the result in the chat. Thank you!")
      : tr("Someone finished first; your build still went onto the board. Thank you!"),
    "done-before": tr("This riven's gain has already been found. Thank you for coming!"),
    failed: `${tr("The riven gain could not finish")}: ${appraisal.error || ""}`,
  }[p] || "";
  box.innerHTML = `<div class="appraisal-h"><b>${escHtml(weaponEntryName(weaponInfo(appraisal.job.weapon)))} · ${escHtml(tr("Riven gain"))}</b></div>
    <div class="appraisal-b">${escHtml(said)}</div>`;
}

// The task owns the chat reply even after its original page has closed.
async function sendCapturedAppraisal(task, result) {
  const best = (result.results || []).find((row) => row?.mods?.length);
  if (!best) throw new Error("the search ranked nothing");
  if (appraisal?.code === task.origin.appraisal.code) { appraisal.phase = "sending"; renderAppraisal(); }
  const response = await fetch(`/api/appraise/${encodeURIComponent(task.origin.appraisal.code)}/result`, {
    method: "POST", headers: { "content-type": "application/json" },
    body: JSON.stringify({ build: boardPayloadFromResult(best, task.origin.board), task: task.id,
      owner: await communityTaskOwner(), profile: task.origin.appraisal.profile, engine: task.engine, weapon: task.request.weapon }),
  });
  const body = await response.json();
  if (!response.ok || !body.ok) {
    const error = new Error(body.error || "The build could not be sent."); error.retryable = response.status >= 500 || response.status === 429; throw error;
  }
  if (appraisal?.code === task.origin.appraisal.code) {
    appraisal.phase = "sent"; appraisal.first = !!body.first; renderAppraisal();
  }
}
