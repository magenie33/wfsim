// ---- THE BOARD: consent, then submission -------------------------------
//
// WHEN THE ASK HAPPENS, and why it is here rather than on load: the first time
// you finish a run under the OFFICIAL scenario. Only then is there any context
// for the question — a score is on screen and "should this build go on the
// board" is a sentence that means something. Asking at startup would be a
// modal before you have done anything, which is a dialog people click away
// rather than a disclosure. (It is also inline: `prompt`/`alert`/`confirm` are
// blocked in this project.)
//
// Public submissions carry build axes without names or player scores.
// A private receipt, when requested, is stored separately under the session.
const BOARD_CONSENT = "wfsim-board-consent";   // "yes" | "no" | absent = never chosen

// DEFAULT ON — and the important word is not "on", it is
// NOT SILENT. Opt-out versus opt-in is a policy choice the owner gets to make;
// silent versus stated is a trust choice, and the board's whole value is that
// its numbers are believable. One screenshot captioned "wfsim 偷偷上传你的配装"
// costs more than every submission it would ever gain.
//
// So the default is yes, and the line saying so is on screen from the moment
// the official scenario is active — before any run, with a one-click opt-out
// beside it. `check_official.mjs` asserts that pairing rather than asserting
// nothing leaves: what has to be true is that nothing leaves UNSAID.
const boardConsent = () => {
  try { return localStorage.getItem(BOARD_CONSENT) || "yes"; } catch (_) { return "yes"; }
};
/// Has the player actually decided, as against inheriting the default? Only
/// this tells the notice apart from the settled state.
const boardConsentChosen = () => {
  try { return localStorage.getItem(BOARD_CONSENT) !== null; } catch (_) { return false; }
};
// WHY the board turned this build away, in its own words. Kept beside
// `boardState` rather than inside it: the state is what happened, this is what
// was said, and only one of the states has anything to say.
let boardRefusal = "";
/// HOW MANY BOARDS TOOK IT, out of how many were asked. Null until a run has
/// asked — "sent" alone does not say whether it will be RANKED anywhere, which
/// is the question a submitter actually has.
let boardBoards = null;
const setBoardConsent = (v) => {
  try { localStorage.setItem(BOARD_CONSENT, v); } catch (_) { /* private mode */ }
  renderBoardConsent();
  renderOptimizationBuildConsent();
  refreshBoardDoor();
  optimizationBuildUploads?.wake();
};

function renderOptimizationBuildConsent() {
  for (const box of document.querySelectorAll("[data-optimization-build-consent]")) {
    const on = boardConsent() === "yes";
    box.innerHTML = `<span>${escHtml(tr(on
      ? "Legal builds found during optimization enter the Build Library using each task's saved upload setting."
      : "New tasks keep build uploads off."))}</span> <button type="button" class="ghost-btn small" data-opt-board-consent>${escHtml(tr(on ? "stop submitting" : "start submitting"))}</button>`;
    box.querySelector("[data-opt-board-consent]").onclick = () => setBoardConsent(on ? "no" : "yes");
  }
}

let optimizationBuildUploads = null;
function initOptimizationBuildUploads(queue) {
  if (optimizationBuildUploads) return optimizationBuildUploads;
  optimizationBuildUploads = new OptimizationBuildOutbox({ store: queue.store, lock: userTaskLock, engine: ENGINE_ID,
    consent: () => boardConsent() === "yes", send: sendOptimizationBuildBatch, failed: userTaskFailed });
  optimizationBuildUploads.wake();
  Promise.all([queue.store.countValues("optimization-build-refused:"), queue.store.takeValues("optimization-build-refused:", 1)])
    .then(([count, rows]) => {
      if (count) userTaskFailed(new Error(tr("{n} could not be sent").replace("{n}", count) + ": " + (rows[0]?.value.error || tr("refused"))));
    }).catch(userTaskFailed);
  if (!WASM) setTimeout(() => recoverNativeOptimizationBuilds().catch(userTaskFailed), 0);
  return optimizationBuildUploads;
}
async function keepOptimizationBuilds(builds, source) {
  if (!builds?.length || source?.kind === "disabled") return;
  const queue = await initUserTasks();
  await initOptimizationBuildUploads(queue).add(builds, source);
}
async function sendOptimizationBuildBatch(source, builds) {
  const body = { ...optimizationBuildUploads.envelope(source), builds };
  const response = await fetch("/api/board/submit", { method: "POST", headers: { "content-type": "application/json" },
    body: JSON.stringify(body), signal: timeoutSignal(30_000) });
  let verdict;
  try { verdict = await response.json(); } catch (_) { /* an incomplete response remains queued */ }
  if (response.ok && verdict?.ok) {
    if (source?.requested === true && Array.isArray(verdict.results)) {
      return verdict.results.map(item => item?.ok && !/^[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}$/i.test(item.request || "")
        ? { ok: false, error: "The board request was not confirmed.", retryable: true } : item);
    }
    return verdict.results;
  }
  if (response.status >= 400 && response.status < 500 && response.status !== 429)
    return builds.map(() => ({ ok: false, error: verdict?.error || `Upload refused (${response.status}).`, retryable: false }));
  throw new Error(verdict?.error || "The builds could not be uploaded.");
}
async function communityOptimizationBuildSource(work, verifier) {
  if (work.request?.__board_upload === false) return { kind: "disabled" };
  const queue = await initUserTasks();
  const key = "optimization-build-receipt:" + ENGINE_ID + ":" + (work.question || work.code || work.lease);
  const held = await queue.store.value(key);
  if (held && Date.parse(held.expires_at) > Date.now()) return held.source;
  const response = await fetch("/api/board/submit", { method: "POST", headers: { "content-type": "application/json" },
    body: JSON.stringify({ builds: [], harvest: { engine: ENGINE_ID, ...(work.lease ? { lease: work.lease, verifier } : { code: work.code }),
      ...(work.question ? { question: work.question } : {}) } }), signal: timeoutSignal(30_000) });
  const result = await response.json();
  if (response.ok && result.ok && result.disabled) return { kind: "disabled" };
  if (!response.ok || !result.ok || !result.receipt) throw new Error(result.error || "Build delivery could not be authorized.");
  const source = { kind: "community", explicit: true, harvest: { receipt: result.receipt, question: result.question, engine: result.engine } };
  await queue.store.value(key, { source, expires_at: result.expires_at });
  return source;
}
async function optimizationTaskBuildSource(task) {
  const origins = task.sources?.length ? task.sources.map(source => source.origin) : [task.origin];
  const explicit = origins.find(origin => origin?.appraisal?.code);
  if (explicit) return communityOptimizationBuildSource({ code: explicit.appraisal.code });
  const upload = origins.some(origin => typeof origin?.board_upload === "boolean" ? origin.board_upload : task.request?.__board_upload === true);
  return { kind: upload ? "public" : "disabled" };
}

/// The submission itself: the BUILD, and nothing else about you.

/// THE EQUIPPED RIVEN AS A SHAPE, for a board record: `{riven_pos, riven_neg}`,
/// or `{}` when the build wears none.
///
/// Two flat fields rather than an object, because that is the worker's shape —
/// it validates `id` and `ids` and has no game data to check anything richer
/// against. Spellings are per-protocol and always have been; what is shared is
/// the AXIS, which both fields name.
///
/// `rivenMod` names WHICH riven — a search result carries its own, which need not
/// be the one in the builder; without it, the builder's main slots are read.
function boardRivenShape(rivenMod) {
  const mod = rivenMod || (mainSlots().find((s) => isRivenId(s.mod)) || {}).mod;
  if (!mod) return { riven_pos: [], riven_neg: "" };
  return headlessRivenShape((rivenEntryFor(mod) || {}).state || {});
}

function boardPayload() {
  const bench = (scenarioNamed(activeScenario) || {}).builtin;
  return {
    // WHERE THE SUBMITTER HAPPENED TO BE STANDING — provenance, not identity. A submission has never carried a score, so the ruler
    // was never a property of the record; the store is a LIBRARY OF BUILDS and
    // every ruler crosses the whole of it. A build measured under a scenario of
    // the player's own has no ruler to name and simply omits the field.
    // `undefined`, not a conditional spread and not `null`: `JSON.stringify`
    // drops an undefined key, which is exactly "omit it on the wire", while the
    // key stays visible at this indentation to the cross-file check that reads
    // this literal against the worker's own table (`check_board_submit`). A
    // `null` would travel and the worker would refuse it as a non-string id.
    benchmark: bench || undefined,
    weapon: $("weapon").value,
    // HOW IT IS PLAYED, and it has to travel or the dimension is fed by
    // nothing. The scorer's fallback for a mode-less submission is "the cycle
    // where there is one", which is a MIGRATION rule for rows submitted before
    // the dimension existed — and while this field was missing it was the only
    // rule in play, so every Incarnon weapon's row said `cycle` and no board
    // could ever hold a base-form Torid. Measured on the published boards:
    // 62 cycle rows and 41 base ones, and not one weapon with both — every
    // Incarnon weapon cycle, every other one base, which is the fallback's
    // signature rather than anybody's choice.
    mode,
    // THE EIGHT MAIN SLOTS, and the exilus one is DROPPED here — it has to
    // happen on this side, because the payload is a flat list with no slot
    // positions and an exilus-eligible mod is legal in a MAIN slot. Sending all
    // nine turns away exactly the wrong people: a player who fills their exilus
    // slot sends 9 mods and is refused for not being a complete build.
    //
    // AS PLACED, not sorted: mods combine elements in the order they sit in,
    // so sorting here submits a build the player never made — on the Torid,
    // 12,424 DPS against 46,583. The scorer canonicalises with the pool in
    // front of it, the only place that knows an elemental mod.
    // THE RIVEN RIDES AT ITS OWN POSITION, under the bare id `riven`, because
    // position is the build: an elemental riven pairs with the build's other
    // elementals. The endpoint's ids are `[a-z0-9_]`, so its local name cannot
    // travel — and should not, being what one player called their item.
    // …AND THE STANCE RIDES WITH THEM, appended. It needs no field of its own
    // because a stance mod is legal in the stance slot and NOWHERE else, which
    // is what the exilus slot cannot say and why THAT one is its own key.
    // APPENDED RATHER THAN INSERTED, because the order of `mods` pairs the
    // elementals and a stance carries no element.
    mods: mainSlots()
      .filter((s) => s.mod)
      .map((s) => (isRivenId(s.mod) ? BOARD_RIVEN_SLOT : slotModId(s)))
      .concat((slots[STANCE] || {}).mod ? [slotModId(slots[STANCE])] : []),
    // Stat names and their paired rolls identify the submitted build.
    riven_pos: boardRivenShape().riven_pos,
    riven_neg: boardRivenShape().riven_neg,
    riven_rolls: boardRivenShape().riven_rolls,
    evolutions: Object.values(evoSel).filter(Boolean),
    arcanes: arcanes.slice(),
    // THE PROGENITOR ELEMENT, for an adversary weapon. The ELEMENT only: the
    // ruler scores every row at the roll's maximum, so the percentage is not a
    // row's to state — every player can Valence-fuse to it, which makes it
    // investment rather than a choice (the same rule that scores every row at
    // full Forma).
    valence: valence.element,
    // THE EXILUS SLOT'S MOD, as its own field — optional on every ruler, and
    // sent rather than dropped here and never counted.
    //
    // IT HAS TO BE ITS OWN FIELD, which is the same reason it was dropped
    // rather than appended before: the payload's `mods` is a flat list with no
    // slot positions, and an exilus-eligible mod is legal in a MAIN slot, so
    // nothing downstream could tell which entry came out of the exilus slot.
    // Only the page knows, because only the page has the slots.
    //
    // WHY IT IS COUNTED NOW: "exilus mods are handling and mobility, with no
    // single-target damage model" was true of most of the pool and false of the
    // part that decides a group fight — BEAM RANGE is exilus, and beam range is
    // how many bodies a beam reaches.
    exilus: (slots[boardBuildMods()] || {}).mod || undefined,
    // THE PARTS of a modular weapon, flat, because that is the worker's shape.
    // Empty strings on everything else — the field is always sent so a record
    // written today and one written by a Kitgun submitter have the same keys,
    // and the scorer's own fallback never has to guess which kind it is looking
    // at.
    grip: (assembly && assembly.grip) || "",
    loader: (assembly && assembly.loader) || "",
    link: (assembly && assembly.link) || "",
    // WHO IS HOLDING IT, and it is part of the BUILD on exactly one kind of
    // weapon. Every ruler scores a gun in a frameless Tenno's hands, so the
    // door drops this and two players who tested one build on two frames send
    // one build; an Exalted weapon's numbers ARE its ability's, so there the
    // frame — and the Operator in the same payload — is the build's own.
    //
    // SENT ALWAYS rather than only for those weapons: which ones they are is
    // game data, and the engine at the door already has it. A page that had to
    // know would be a second answer to a question with one.
    wielder: wielderPayload(),
  };
}

/// THE SAME PAYLOAD, FROM A SEARCH RESULT rather than from the page.
///
/// A FINALIST IS A BUILD AND THE BOARD TAKES BUILDS. A search that ranks twenty
/// of them uploaded NONE: the only path to the store ran off a simulator run,
/// one build at a time, so the strongest thing this app produces reached the
/// board only if a player copied a row into the builder by hand and ran it
/// again. Every axis below comes off the ROW — mods, arcanes, evolutions, mode,
/// valence, exilus — because the page's own state is a different build.
///
/// THE RIVEN AND THE ASSEMBLY COME FROM THE PAGE, and that is not an
/// inconsistency: the search was handed the riven the player defined and the
/// weapon they assembled, so those are the row's too. It has no separate answer
/// to give.
/// WHICH MOD CAME OUT OF THE EXILUS SLOT, said once for the two places that
/// need it — the list it must leave and the key it must arrive in.
const exilusOf = (res) =>
  (res && res.exilus && res.exilus !== "none" ? res.exilus : undefined);

/// WHAT A RESULT DOES NOT SAY ABOUT ITS BUILD, read off this page: the ruler,
/// the weapon, its mode, stance, valence and assembly, the hands it was run in.
/// A riven gain run for someone else freezes it on the page that set the search
/// up (81-appraisal.js) and hands it back here, so one function turns any
/// computer's result into the build that page would have sent. `rivens`, when
/// given, names each riven in the search by its shape — the computer running it
/// holds none of them.
function boardBuildContext() {
  return {
    benchmark: (scenarioNamed(activeScenario) || {}).builtin,
    weapon: $("weapon").value,
    mode,
    stance: (slots[STANCE] || {}).mod || "",
    valence: valence.element,
    grip: (assembly && assembly.grip) || "",
    loader: (assembly && assembly.loader) || "",
    link: (assembly && assembly.link) || "",
    wielder: wielderPayload(),
  };
}

function boardPayloadFromResult(res, ctx = boardBuildContext()) {
  const riven = (res.mods || []).find(isRivenId) || "-";
  return headlessBoardPayloadFromResult(res, ctx.rivens ? ctx : { ...ctx, rivens: { [riven]: boardRivenShape(riven) } });
}

/// EVERY FINALIST, THROUGH THE BOARD'S OWN DOOR.
///
/// NO CLIENT-SIDE PRE-FILTER, HERE OR ANYWHERE. A search result can be short —
/// how full a build must be is the searcher's own setting, and a seven-mod
/// scope produces seven-mod winners — and those are refused by
/// `/api/board/check`, which IS `validate_for_board` rather than a copy of it:
/// a second implementation is a second answer, and the player has to be given
/// the board's. The simulator's path asks the same door for the same reason.
///
/// NO CAP ON HOW MANY. The finalist count is the searcher's setting, they are
/// all real builds, and the store is keyed by identity — so twenty submissions
/// of which twelve are already held collapse onto twelve rows.
async function boardRequestedTarget(body) {
  const boards = benchList(), primary = boards.find(b => b.primary)?.id;
  const order = [...new Set([body.benchmark, primary, ...boards.map(b => b.id)].filter(Boolean))];
  for (const id of order) {
    const v = await api("/api/board/check", { ...body, benchmark: id });
    if (!v?.ok) return { ok: false };
    if (v.accepted !== false) return { ok: true, target: id };
  }
  return { ok: true, target: null };
}

async function offerOptBoardSubmit(r, captured = null) {
  const context = captured?.context || boardBuildContext();
  const visible = () => !captured || optimizationShown === captured.task;
  const paint = (html) => { const box = $("opt-board"); if (box && visible()) box.innerHTML = html; };
  const rows = (r.results || []).filter((x) => x && (x.mods || []).length);
  const extras = Array.isArray(r.board_candidates) ? r.board_candidates.filter((x) => x && (x.mods || []).length) : [];
  if (!rows.length && !extras.length) return;
  // AN APPRAISAL'S SEARCH IS SUBMITTED WITHOUT ASKING: the reader opened a
  // link whose whole purpose is to put this riven's best build on the board.
  if (captured?.source?.kind === "disabled" || boardConsent() !== "yes" && !(captured ? captured.appraisal : appraisalActive())) {
    paint(`<span class="ob-off">${escHtml(
      tr("board upload is off, so these were not sent"))}</span>`);
    return;
  }
  paint(`<span class="ob-run">${escHtml(
    tr("sending {n} finalists to the board…").replace("{n}", rows.length))}</span>`);
  const requestedBuilds = [], ordinaryBuilds = [];
  for (const row of rows) {
    const body = boardPayloadFromResult(row, context), verdict = await boardVerdict(body, true);
    if (!verdict?.ok) throw new Error("The board could not check this build.");
    if (verdict.accepted === false) continue;
    if (verdict.target) {
      requestedBuilds.push({ ...body, ...(verdict.target !== body.benchmark ? { requested_ruler: verdict.target } : {}) });
    } else ordinaryBuilds.push(body);
  }
  for (const cand of extras) {
    const body = { ...cand, ...(context.benchmark ? { benchmark: context.benchmark } : {}) };
    const picked = await boardRequestedTarget(body);
    if (!picked?.ok) throw new Error("The board could not check this build.");
    if (picked.target) {
      requestedBuilds.push({ ...body, ...(picked.target !== body.benchmark ? { requested_ruler: picked.target } : {}) });
    }
  }
  const baseSource = captured?.source || { kind: "public", ...(captured?.appraisal ? { explicit: true } : {}) };
  if (requestedBuilds.length) await keepOptimizationBuilds(requestedBuilds, { ...baseSource, requested: true });
  if (ordinaryBuilds.length) await keepOptimizationBuilds(ordinaryBuilds, baseSource);
  paint(`<span class="ob-sent">${escHtml(tr("Build uploads queued"))} (${requestedBuilds.length + ordinaryBuilds.length})</span>`);
}

let boardState = "";   // "" | "sent" | "failed" | "onboard"
/// THE ROW THIS BUILD ALREADY IS, when it is one — a `builtinBuilds()` entry,
/// so it can be NAMED ("#1 · Incarnon cycle") rather than merely asserted.
let boardOnBoard = null;
let explorationSaved = null;

/// How many mods a board build is, from the ENGINE via META — never a literal
/// here. The rule is `board::builds::validate_for_board`; this is the page repeating
/// what it was told so it can explain itself before sending nothing.
const boardBuildMods = () => (META || {}).board_build_mods || 8;
/// The slots a benchmark build is made of: the main ones. `slots` holds nine —
/// the exilus slot is the last — and the benchmark does not count it.
const mainSlots = () => slots.slice(0, boardBuildMods());
/// Filled main slots. The exilus slot is not part of the answer either way.
const buildMods = () => mainSlots().filter((s) => s.mod).length;

/// WHAT THE ACTIVE BENCHMARK ADMITS — its own `build` block, from META. Not a
/// constant here: admission is the benchmark's, so a second ruler answers
/// differently and this page must not assume otherwise.
const boardRequirement = () => {
  const id = (scenarioNamed(activeScenario) || {}).builtin;
  const b = (META.benchmarks || []).find((x) => x.id === id);
  return (b && b.build) || {};
};

/// WHAT THE BOARD SAYS ABOUT THE BUILD ON SCREEN — its own words, cached.
///
/// ONE RULE, AND IT IS THE BOARD'S. This was a second implementation of
/// admission living on the page — how many mods, how many evolution tiers, how
/// many arcane seats, and a capacity floor of its own — and a second
/// implementation is a second answer. It drifted exactly where a copy does: the
/// floor it computed ignored the capacity a STANCE hands back, so a melee build
/// that fits could be told it does not and never reach the door at all.
///
/// `/api/board/check` IS `validate_for_board`, the same call the scorer makes.
/// Asking costs nothing — it is the engine already in this page — and what it
/// answers is what will happen, which no copy can promise.
///
/// `null` = accepted, or not asked yet. A string = the board's own reason.
let boardDoor = null;

/// Ask the door about the build on screen, then repaint what says so.
///
/// TRAILING, because the build changes a slot at a time and the answer is only
/// wanted about the one the reader stopped on. `boardDoorGen` drops a reply
/// that lost the race, so a slow answer about an old build cannot land on top
/// of a fast answer about the current one.
let boardDoorGen = 0;
let boardDoorTimer = null;
function refreshBoardDoor() {
  clearTimeout(boardDoorTimer);
  const gen = ++boardDoorGen;
  boardDoorTimer = setTimeout(async () => {
    if (boardConsent() !== "yes" || officialBuildActive()) {
      boardDoor = null;
      return;
    }
    const body = boardPayload();
    if (!body) return;
    const v = await boardVerdict(body);
    if (gen !== boardDoorGen) return;
    boardDoor = v && v.ok && v.accepted === false ? (v.reason || "") : null;
    renderBoardConsent();
    renderBoardOutcome();
  }, 250);
}

/// Library legality controls retention; ruler eligibility only counts its boards.
async function boardVerdict(body, findTarget = false) {
  const legal=await api("/api/board/check",{...body,scope:"library"});
  if(!legal?.ok || legal.accepted===false)return legal;
  const boards = benchList(), primary = boards.find(b => b.primary)?.id;
  const ids = body.benchmark ? [body.benchmark] : boards.map(b => b.id);
  let accepted = 0, target = null;
  for (const id of ids) {
    const v = await api("/api/board/check", { ...body, benchmark: id });
    if (!v?.ok) return { ok: false };
    if (v.accepted !== false) {
      accepted++;
      if (!target || id === primary) target = id;
    }
  }
  if (findTarget && body.benchmark && !target) {
    for (const id of new Set([primary, ...boards.map(b => b.id)])) {
      if (!id || id === body.benchmark) continue;
      const v = await api("/api/board/check", { ...body, benchmark: id });
      if (!v?.ok) return { ok: false };
      if (v.accepted !== false) { target = id; break; }
    }
  }
  return { ok: true, accepted: true, reason: "", boards: accepted, of: ids.length, target };
}

/// **IS THIS BUILD ALREADY A ROW?** — asked of the ENGINE, in one call.
///
/// Answering it with a POINTER fails: `officialBuildActive()` says whether the
/// ACTIVE PRESET is a builtin, true of a board row opened from the picker and
/// false of the same build reached any other way — so a player who copies one
/// into a preset of their own is told their run is being uploaded to a board
/// that already holds it.
///
/// A BUILD IS NOT ITS SPELLING, which is why this cannot be a comparison here:
/// `board::builds::canonical_mods` sorts the non-elementals by drain and leaves the
/// elementals in the order that PAIRS them, evolutions are a set, a riven is a
/// stat/roll pairs stay together, and only the engine has the mod POOL that tells
/// an elemental mod from any other. `/api/build/keys` IS `board::builds::board_key`,
/// the key the scorer files rows under, asked of the build on screen and every
/// row this weapon holds in one pass.
///
/// A MATCH IS PROOF, AN ABSENCE IS NOT. The board LISTS only builds scoring at
/// least half their weapon's leading row, so a build the store already holds
/// can be missing from the board — which is why this only ever suppresses an
/// upload it can prove is redundant, and never claims the reverse.
async function boardRowMatching(body) {
  const rows = builtinBuilds();
  if (!rows.length) return null;
  const asBuild = (r) => ({
    weapon: body.weapon,
    mods: r.board.mods || [],
    evolutions: r.board.evolutions || [],
    arcanes: r.board.arcanes || [],
    valence: r.board.valence || "",
    exilus: r.board.exilus || undefined,
    mode: r.board.mode || "base",
    // A ROW'S RIVEN IS A SHAPE, in the same two fields the submission uses —
    // the ROLLS beside it are what this engine happened to settle on and are
    // not part of the build.
    riven_pos: (r.board.riven || {}).bonuses || [],
    riven_neg: (r.board.riven || {}).malus || "",
    riven_rolls: (r.board.riven || {}).rolls,
  });
  const res = await api("/api/build/keys", { kind:"build",builds: [body].concat(rows.map(asBuild)) });
  const keys = res && res.ok ? res.keys || [] : [];
  if (!keys[0]) return null;
  const i = keys.findIndex((k, n) => n > 0 && k === keys[0]);
  return i > 0 ? rows[i - 1] : null;
}

/// That row, named the way the picker names it: the ruler it is on and its rank
/// within it. A bare "already on the board" would leave the reader hunting for
/// which row they are looking at.
const boardRowLabel = (r) =>
  `${r.group}${r.name ? ` · ${r.name}` : ""}`;

/// The payload is captured by the submitting page; outcomes only repaint that context.
async function submitBoardPayload(body, exploration) {
  const outcome = { state: "failed", onBoard: null, boards: null, door: null, refusal: "" };
  if (body.weapon === presetWeapon()) outcome.onBoard = await boardRowMatching(body);
  const verdict = await boardVerdict(body, true);
  if (!verdict?.ok) return outcome;
  outcome.boards = verdict && verdict.ok ? { n: verdict.boards, of: verdict.of } : null;
  outcome.door = verdict && verdict.ok && verdict.accepted === false ? verdict.reason || "" : null;
  if (verdict && verdict.ok && verdict.accepted === false) {
    return { ...outcome, state: "refused", refusal: verdict.reason || "" };
  }
  try {
    const target = verdict.target;
    const coverage = target ? { requested: true, ...(target !== body.benchmark ? { requested_ruler: target } : {}) } : {};
    const choice = exploration && explorationChoice();
    if (choice && choice.profile === exploration.profile) {
      coverage.exploration = { profile: choice.profile, prefer: exploration.prefer && choice.prefer };
    }
    const response = await fetch("/api/board/submit", {
      method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ ...body, ...coverage }),
      signal: timeoutSignal(30_000),
    });
    const receipt = response.ok && await response.json();
    if (receipt?.ok !== true || (target && !/^[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}$/i.test(receipt.request || ""))) return outcome;
    if (coverage.exploration) outcome.remembered = receipt.remembered === true;
    outcome.state = outcome.onBoard ? "onboard" : "sent";
    track("board.submit", body.weapon);
  } catch (_) { /* a board upload does not invalidate a measurement */ }
  return outcome;
}

async function offerBoardSubmit(captured) {
  if (!captured && officialBuildActive()) return;
  const context = captured ? captured.context : resultContext();
  const current = () => presetWeapon() === context.weapon && activePreset === context.preset && simKey() === context.key;
  if (boardConsent() !== "yes") {
    if (current()) { renderBoardConsent(); renderBoardOutcome(); }
    return;
  }
  const body = captured ? captured.body : boardPayload();
  if (!body) return;
  const outcome = await submitBoardPayload(body, captured?.exploration);
  if (!current() || boardConsent() !== "yes") return;
  explorationSaved = outcome.remembered;
  boardState = outcome.state; boardOnBoard = outcome.onBoard;
  boardBoards = outcome.boards; boardDoor = outcome.door; boardRefusal = outcome.refusal;
  renderBoardConsent(); renderBoardOutcome();
}

/// THE LINE THE BOARD DRAWS, said to the person it applies to. A submission
/// below the entry line of its group is stored, scored and then not listed,
/// which from the submitter's side is indistinguishable from one that was lost
/// — and that exact silence has cost this board two migrations already. The
/// rule is stated rather than the consequence counted: a number of hidden rows
/// would need the scorer to publish one, while the RULE is what makes an
/// absence readable, and it is checkable against the board on screen.
/// The share is `META.board_entry_share`, the scorer's own constant.
const boardCutNote = () =>
  tr("Only builds scoring at least {share}% of their group's leader are listed.")
    .replace("{share}", String(Math.round((META.board_entry_share || 0) * 100)));

/// **WHAT HAPPENED TO THIS RUN**, in one sentence — the ONE statement of it.
///
/// It is written once and read twice: by the consent box at the top of the Sim
/// panel, where the standing policy lives, and by the RESULT, where the reader
/// actually is when they want to know. A run that was sent
/// and a run that was never going to be sent looked identical from the result,
/// which is the same silence the consent box itself was written to end — a
/// player who built their own scenario, ran it, and watched the board.
///
/// A second copy of these branches would be a second answer to "was it sent",
/// which is what `/api/board/check` exists not to have.
function boardRunOutcome() {
  if (officialBuildActive()) {
    return { kind: "none", text: tr("This build is already on the board. Matching official runs can request an independent review.") };
  }

  if (boardConsent() !== "yes") return { kind: "none", text: tr("nothing is sent from here") };
  // AN INCOMPLETE BUILD IS A REFUSED ONE, said in the board's own words. It had
  // a branch of its own here fed by a page-side copy of admission, which is how
  // the two could disagree; there is one rule now and one sentence for it.
  if (boardDoor) {
    return { kind: "short",
      text: tr("{what} — the board takes a weapon built as far as it goes, so this one is not sent")
        .replace("{what}", boardDoor) };
  }
  if (boardState === "onboard" && boardOnBoard) {
    // NAMED, not merely asserted. "It is already there" that cannot say WHERE
    // is indistinguishable from a page that declined to send for its own
    // reasons, which is the silence this whole panel exists to end.
    return { kind: "none",
      text: tr("this build is already on the board ({row})")
        .replace("{row}", boardRowLabel(boardOnBoard)) };
  }
  if (boardState === "refused") {
    return { kind: "refused",
      text: `${tr("the board would not take this build, so nothing was sent")}: ${boardRefusal}` };
  }
  if (boardState === "failed") {
    return { kind: "failed", text: tr("could not reach the board — nothing was sent") };
  }
  if (boardState === "sent") {
    // WHICH BOARDS, when there is more than one to qualify for. "Sent" alone
    // does not say whether it will be RANKED anywhere, which is the question a
    // submitter actually has — and from a fight of your own it is the only
    // thing the page can honestly answer, since the SCORE is the scorer's.
    //
    // IT SAYS "A BUILD" AND NOT "THIS RUN", because that is what was stored: no
    // submission carries a name, a score or the mode it was tuned for, so the
    // scorer plays it in every mode the weapon has and every ruler crosses the
    // whole library. A sentence about "your run on this mode" would describe a
    // record that does not exist and leave the reader looking for one row when
    // there may be four.
    const b = boardBoards;
    const where = b && b.of > 1
      ? " " + tr("({n} of {of} boards will take it)")
        .replace("{n}", b.n).replace("{of}", b.of)
      : "";
    return { kind: "sent",
      text: tr("uploaded — it is scored on the fight you ran first, then in every mode of this weapon, on every board that takes it") + where };
  }
  // NOT YET ANSWERED. `offerBoardSubmit` runs after the result is drawn, so
  // this is the state the first paint is in and it has to say so rather than
  // claiming either outcome.
  return { kind: "pending", text: tr("submitting to the board…") };
}

/// WHERE THIS RUN WOULD STAND, answered without waiting for the pipeline.
///
/// It returns null wherever the two numbers are not ONE number, which is most
/// of the reasoning — docs/BOARD.md §"The standing a submitter sees at once".
///
/// A PROJECTION IS NOT A ROW: it is against the board as it stands, it is shown
/// to the submitter alone, and it is never sent. The ranking holds numbers this
/// project measured, which is the whole of where it gets its authority.
function boardProjection() {
  // A BOARD THAT DID NOT LOAD IS NOT AN EMPTY BOARD. Both leave `BOARD[w.id]`
  // undefined, and the second is ordinary — a weapon nobody has submitted is
  // the invitation — but the first would answer "#1 of 1" to a reader whose
  // network dropped one file. So the file has to be here before this speaks.
  const body = boardPayload();
  if (!body || !body.benchmark) return null;
  if ((body.mods || []).includes(BOARD_RIVEN_SLOT) || body.valence) return null;
  const w = weaponInfo(body.weapon) || {};
  if (!boardHasCell(w.id, body.benchmark)) {
    ensureBoardCell(w.id, body.benchmark, renderMods); return null;
  }
  const p = loadPresetList(BUILDS).find((z) => presetId(z) === activePreset);
  const r = p && matchingResult()?.r;
  if (!r || !w.id) return null;
  const met = metricOf((scenarioNamed(activeScenario) || {}).metric);
  const mine = metricValue(met, r);
  if (!(mine > 0)) return null;
  // THE CELL, spelled the way `builtinBuilds` spells it — one benchmark, one
  // mode, one riven-ness. A rank across anything wider names nothing.
  const rows = (BOARD[w.id] || []).filter((x) =>
    x.benchmark === body.benchmark
    && (x.mode || "base") === (body.mode || "base")
    && !rowHasRiven(x));
  return {
    text: fmtScore(mine)
      + " " + metricLabel(met),
    place: placeAmong(rows.map((x) => x.score || 0), mine),
    of: rows.length + 1,
    group: `${benchmarkName(body.benchmark)} · ${modeLabel(w, body.mode || "base")}`,
  };
}

/// The result's own copy of that sentence. Re-rendered when the verdict lands.
function renderBoardOutcome() {
  const box = $("sim-board-outcome");
  if (!box) return;
  const o = boardRunOutcome();
  const stand = o.kind === "sent" ? boardProjection() : null;
  box.className = `board-outcome ${o.kind}`;
  box.innerHTML = `<div class="bo-h">${escHtml(o.text)}</div>`
    // THE CUT LINE FOLLOWS A SENT RUN, because that is the reader who is about
    // to go and look for a row that may never appear — and it is its OWN line.
    // Trailing it onto the sentence above made one run-on paragraph out of two
    // separate facts: what happened to this run, and the rule that decides
    // whether it will be listed.
    // THE STANDING FIRST, then the rule that decides listing. A submitter reads
    // the panel to find out how they did; the cut line answers a question they
    // have not asked yet, and putting it first buries the answer under it.
    + (stand
      ? `<div class="board-place">${escHtml(
        tr("this run measured {v} — #{n} of {of} in {group}, against the board as it stands")
          .replace("{v}", stand.text)
          .replace("{n}", stand.place)
          .replace("{of}", stand.of)
          .replace("{group}", stand.group))}</div>` : "")
    + (o.kind === "sent"
      ? `<div class="board-state">${escHtml(boardCutNote())}</div>` : "")
    // THE SWITCH STANDS WHERE THE OUTCOME IS READ. Submission is automatic and
    // default-on, so the line above is a statement about something that has
    // ALREADY happened — and the one control it wants is the one that stops it
    // happening again. It sat only in the scenario block above the fight, which
    // is where a first-time reader is warned; this is where a reader who just
    // watched it happen looks.
    //
    // ONE STATE, TWO SWITCHES. Both read and write `boardConsent()` and both
    // repaint, so there is no second answer to keep in step — and the sentence
    // beside it says what travels, because the strongest thing this mechanism
    // has going for it is that the SCORE is not sent: the board re-runs it.
    + (explorationSaved != null && explorationChoice() && ["sent","onboard"].includes(boardState)
      ? `<p class="fine">${aT(explorationSaved ? "Saved privately" : "Private record unavailable")} · <a href="${userProfilePath()}?section=explorations#explorations">${aT("My explorations")}</a></p>` : "")
    + `<div class="bo-consent">
        <span>${escHtml(boardConsent() === "yes"
          ? explorationChoice() ? tr("Your private submission record is separate from the anonymous build.") : tr("the build is sent — the weapon, its mods, evolutions and arcanes. No account, no names and no score.")
          : tr("nothing is sent from here."))}</span>
        <button type="button" class="ghost-btn small" id="bo-consent">${escHtml(
          boardConsent() === "yes" ? tr("turn automatic submission off") : tr("turn automatic submission on"))}</button>
      </div>`;
  const sw = $("bo-consent");
  if (sw) sw.onclick = () => { setBoardConsent(boardConsent() === "yes" ? "no" : "yes"); renderBoardOutcome(); };
}

function renderBoardConsent() {
  const box = $("board-consent");
  // NOT BEFORE META: the device points answer can land first, and the build
  // lookup below reads META's weapons; the load draws this again once META is in.
  if (!box || !META) return;
  // TWO REASONS NOTHING IS SENT, and they must not collapse into one silence.
  // A board ROW explains itself elsewhere ("it is already a row on the
  // board"); with no box on a player's OWN fight, someone who builds a
  // scenario, runs it and watches the board never learns why nothing appeared
  // (player report via the owner, 2026-08-10).
  if (officialBuildActive()) { box.hidden = true; return; }
  box.hidden = false;
  const c = boardConsent();
  // THE FLOOR IS A SUFFIX, NOT A REPLACEMENT. While the build is half-built the
  // standing policy is still the thing a reader most needs to know — replacing
  // it with "this one is not sent" would state the exception and hide the rule,
  // which is the same silence the default-on setting exists not to have.
  const floorNote =
    c === "yes" && boardDoor
      ? ` <span class="board-state">` +
        escHtml(tr("{what} — the board takes a weapon built as far as it goes, so this one is not sent")
          .replace("{what}", boardDoor)) +
        `</span>`
      : "";
  if (!boardConsentChosen()) {
    // THE DEFAULT, STATED. Not a question — the answer is already yes — so it
    // reads as what will happen and what it contains, with the way out next to
    // it. Asking would be dishonest when the default has already decided.
    box.innerHTML =
      `<b>${escHtml(tr("Builds you run here are added to the official board."))}</b> ` +
      escHtml(explorationChoice() ? tr("Your private submission record is separate from the anonymous build.") : tr("Only the build is sent: the weapon and its mods, evolutions and arcanes. Not your fight, and nothing about you: no account and no score. The board takes builds with every main slot filled.")) +
      // WHEN, on the FIRST visit too — this is the branch a new player reads,
      // and saying it only after the consent had been chosen told the fact to
      // everyone except the person meeting the board for the first time.
      ` ${escHtml(tr("A submitted build is scored on the fight you ran first, then on every board that takes it."))}` +
      ` ${escHtml(boardCutNote())}` +
      floorNote +
      ` <button class="ghost-btn small" id="board-no">${escHtml(tr("don't submit"))}</button>` +
      boardVerifyHtml() + explorationOptions();
    $("board-no").onclick = () => setBoardConsent("no");
    wireBoardVerify();
    return;
  }
  // WHAT HAPPENS NEXT, not just whether: the fight the player ran is asked first
  // and waited on (worker/board_tasks.js `rowAsk`). No time is promised; the
  // wait is the volunteers' and moves with them.
  // THE SAME SENTENCE THE RESULT SHOWS — see `boardRunOutcome`. Before any run
  // this box states the standing POLICY instead, which is what a reader at the
  // top of an unrun panel needs; the result says what happened to a run.
  const state = c !== "yes"
    ? tr("nothing is sent from here")
    : boardState === ""
      ? tr("builds you run here are submitted and scored, the fight you ran first")
      : boardRunOutcome().text;
  box.innerHTML =
    `<span class="board-state">${escHtml(state)}</span>` +
    // THE RULE FOLLOWS THE STATE, and only where it can bite: a reader who
    // has turned submission off is not waiting for a row to appear.
    (c === "yes" ? ` <span class="board-state">${escHtml(boardCutNote())}</span>` : "") +
    floorNote + ` ` +
    `<button class="ghost-btn small" id="board-flip">${escHtml(c === "yes" ? tr("stop submitting") : tr("start submitting"))}</button>` +
    boardVerifyHtml() + explorationOptions();
  $("board-flip").onclick = () => setBoardConsent(c === "yes" ? "no" : "yes");
  wireBoardVerify();
}

// The official BUILD, on screen: every builder step is a read-only region
// (`lockReadOnly`), whose `pointer-events` covers the click handlers on divs a
// slot or a polarity is, and anything the region grows later.
function lockOfficialBuild() {
  const on = officialBuildActive();
  // MODE IS PART OF THE BUILD, so it locks with the build. It was the one
  // control on a read-only board row that stayed live, and the consequence was
  // silent in both directions: switching a #1 Felarx to its base form ran the
  // base form, wrote nothing (`markPresetDirty` refuses an official build), and
  // sent nothing (`offerBoardSubmit` refuses one too) — so a player testing the
  // base form several times saw no row appear and nothing on screen said why.
  // EVERY BUILDER STEP, derived — see `builderSteps`. It was four ids, which
  // is why the Parts block stayed live on a read-only board row. The Stats
  // panel is deliberately not among them: there is nothing in it to click.
  builderSteps().forEach((b) => lockReadOnly(b, on, buildBarCfg));
}

// The official scenario, ON SCREEN: every box of the fight is a read-only
// region (`lockReadOnly`) and the note says why.
//
// This is the VISIBLE half of read-only, and deliberately only the visible
// half — the rule is enforced in `markScenarioDirty`, which is where a write
// would actually happen. A disabled input that auto-save still read would be a
// lie told twice, so the two are separate on purpose.
function lockOfficialScenario() {
  const note = $("sim-official");
  const on = officialScenarioActive();
  // `sim-whole-fight-body` IS IN THE SWEEP, and it was missing for as long as
  // the panel existed. It draws a live control for every editable
  // axis of the fight, so a ruler's pinned level, duration and distance were
  // all editable there — auto-save refuses to write them, which hides the fault
  // rather than preventing it: `sim` still moves in memory, so Run Sim reports
  // a modified ruler under the ruler's own name, which is the exact thing this
  // lock exists to stop. An escape hatch is a place to LOOK at the whole
  // document, not a second editor that outranks the rule.
  const boxes = ["sim-target", "sim-technique", "sim-wfbuffs", "sim-limits", "sim-run",
                 "sim-buffs", "sim-enemy-conditions", "sim-roster", "sim-extra", "sim-squad", "sim-whole-fight-body"]
    .map((id) => $(id)).filter(Boolean);
  // The ARENA's bodies are SVG circles that no control sweep reaches,
  // so the scene is marked as well and refuses a drag itself.
  const arena = $("sim-target-arena");
  if (arena) arena.classList.toggle("ar-ro", on);
  boxes.forEach((b) => lockReadOnly(b, on, scenarioBarCfg));
  if (!note) return;
  note.hidden = !on;
  if (on) {
    // A DOOR, NOT A WALL. This is now the scenario a first-time visitor lands
    // on, so the first thing they see is a panel of greyed-out controls — which
    // reads as broken until you know why. The note has always explained it and
    // pointed at the ⧉ on the chip; a chip they have not learned to look at yet
    // is not a route. The button does the same copy, where the locked controls
    // are.
    note.innerHTML =
      `<b>${escHtml(tr("Official test scenario"))}</b> — ` +
      escHtml(tr("the same fight on every weapon, so results can be compared. It cannot be edited.")) +
      ` <span class="official-def">${escHtml((scenarioNamed(activeScenario) || {}).name || "")}</span>` +
      ` <button class="ghost-btn small" id="sim-official-copy">⧉ ${escHtml(tr("edit a copy of this fight"))}</button>`;
    const cp = $("sim-official-copy");
    // The SAME copy the chip's ⧉ performs — `copyActivePreset` with the
    // scenario bar's own config — so there is one implementation of "make me an
    // editable copy" and it cannot drift from the bar.
    if (cp) cp.onclick = () => copyActiveScenario();
  }
}

// Global buff values use the current source's metadata for defaults and effective caps.
const buffViewConfig = (b, cfg) => ({ stacks: b.default_stacks, locked: b.default_locked, ...((cfg || {})[b.id]) });

// Shared buff-card renderer (Sim panel + Optimizer scope). `list` = the buff
// metadata; `cfg` = the global configuration map.
/// A buff card's name, in the display language.
///
/// The server names a buff after the mod or arcane that grants it — in
/// ENGLISH, because English is the source everywhere. The overlay that
/// translates that name is already on the client (every mod and arcane in
/// META carries `name_en`), so the lookup is by English name and the grant
/// suffix goes through the ordinary UI table. Invisible while the panel only
/// ever showed a build's own two or three cards; the all-potential view shows
/// eleven at once.
function buffCardName(name) {
  const [head, tail] = String(name).split(" (");
  // EVOLUTIONS grant buffs too (Overwhelming Attrition, Lethal Rearmament),
  // and they were missing from this lookup — so those two cards were the only
  // ones on the page still in English.
  const evos = (META.weapons || []).flatMap(w => w.evolutions || [])
    .flatMap((tier) => tier.options || []);
  const owner = [...(META.mods || []), ...(META.arcanes || []), ...evos,
    ...Object.values(META.mod_pools || {}).flat()]
    .find((x) => (x.name_en || x.name) === head);
  // NO OWNER MEANS THE NAME IS OURS. While every card here is a mod's, an
  // arcane's or an evolution's, a head with no owner can only be a lookup that
  // has gone stale — and falling through to the English is the
  // right way to notice. A WEAPON PASSIVE has no owner by construction (the
  // sniper's Shot Combo Counter is the weapon's, not a mod's), so its name is
  // an ordinary UI string and belongs in the overlay like every other one.
  const label = owner ? owner.name : tr(head);
  return tail ? `${label} (${tr(tail.replace(/\)$/, ""))})` : label;
}

function renderBuffCards(box, list, cfg, have, opts = {}) {
  if (!box) return;
  cfg = cfg || {};
  if (!list.length) {
    box.innerHTML = `<div class="sim-empty">no configurable buffs here.</div>`;
    return;
  }
  const card = (b) => {
    const c = buffViewConfig(b, cfg);
    const meleeCombo = b.id === "melee_combo";
    const startingLabel = meleeCombo ? "Starting points" : "Starting stacks";
    // ONE control for every buff, a toggle included: a
    // one-stack buff reads "1 / 1" like the rest instead of a checkbox that
    // said "active" and meant the same thing in different words.
    // WHERE THE RUN STARTS, not what the buff is worth. A timed buff opens at
    // 0 because the modelled fight is "in it a while, but not in contact for
    // the last few seconds" — it is earned back on its own trigger. Only a
    // permanent buff opens full, because a lull cannot take it away.
    const startWhy = meleeCombo
      ? tr("Points present when the fight starts. They build, expire and are spent normally.")
      : b.permanent
      ? tr("permanent — nothing grants or decays it, so it holds all run")
      : tr("stacks the run STARTS with. 0 = earned in-fight on this buff's own trigger, which is what a fight that has not been in contact for a few seconds looks like");
    // UNCAPPED buffs exist: Secondary Enervate ramps a stack per hit with no
    // ceiling until a big crit wipes it. `/ ∞` is the honest maximum, and the
    // input takes no `max` — clamping it to a number we invented would be the
    // one place the UI disagreed with the mechanic.
    const cap = b.cap_varies ? tr("by source") : b.uncapped ? "∞" : b.max_stacks ?? "—";
    const ctl = `<span class="bstep" title="${escHtml(startWhy)}"><input type="number" data-b="${b.id}" data-f="stacks" min="0" value="${b.default_varies && !cfg[b.id] ? "" : c.stacks ?? ""}" placeholder="${escHtml(tr("Default"))}" aria-label="${escHtml(tr(startingLabel))}"><span class="bmax" title="${escHtml(tr("This build's cap; the global setting is retained."))}">/ ${cap}</span></span>`;
    // NOT "lock": that read as "freeze this buff", so
    // locking one at zero looked like a way to switch it off forever. It only
    // removes the TIMEOUT — the count still starts where it is set and still
    // climbs on every trigger.
    const lock = meleeCombo
      ? `<label class="block-lock" title="${escHtml(tr("Keep at least these points throughout the fight, including after heavy attacks. Off: starting points only."))}"><input type="checkbox" data-b="${b.id}" data-f="locked" ${c.locked ? "checked" : ""}> ${escHtml(tr("Maintain throughout"))}</label>`
      : b.permanent
      ? `<label class="block-lock dis" title="${escHtml(tr("permanent stacks — they never decay and cannot build in-sim, so the count holds for the whole run"))}"><input type="checkbox" checked disabled> ${escHtml(tr("no timeout"))}</label>`
      : `<label class="block-lock" title="${escHtml(tr("the stacks never expire — they still start where you set them and still build on every trigger"))}"><input type="checkbox" data-b="${b.id}" data-f="locked" ${c.locked ? "checked" : ""}> ${escHtml(tr("no timeout"))}</label>`;
    // In the WIDER view, a buff the build does not carry is still settable —
    // it just says so, so the panel never reads as "this is active now".
    const off = have && !have.has(b.id);
    // …AND A BUFF THE FIGHT DENIES IS SHOWN, NOT HIDDEN: "no such buff" and
    // "nothing here triggers it" are the one pair a reader must tell apart.
    const denied = b.applicable !== false && buffDenied(b);
    // What one stack count buys, when the source grants more than one thing
    // off the same trigger — they are the same count by construction.
    const grants = b.grants ? `<small class="bgr">${escHtml(tf(b.grants))}</small>` : "";
    const life = b.lifetime || (b.permanent ? "persistent" : "");
    const lifeDur = life === "timed" && Number.isFinite(b.duration_seconds) && b.duration_seconds > 0
      ? ` · ${Number(b.duration_seconds.toFixed(1))}s` : "";
    const lifeTag = life && BUFF_LIFETIME_SHORT[life]
      ? `<small class="blife blife-${escHtml(life)}" title="${escHtml(tr(BUFF_LIFETIME_HINT[life] || ""))}">${escHtml(tr(BUFF_LIFETIME_SHORT[life]))}${escHtml(lifeDur)}</small>`
      : "";
    const why = denied
      ? ` <small class="bnot bdenied" title="${escHtml(
          tr("what would trigger it triggers no buff in this fight, so it stays at zero all run"))}">${
          escHtml(tr("not triggered here"))}</small>`
      : "";
    const weapons = (b.source_weapons || []).map(id => {
      const weapon = (META.weapons || []).find(row => row.id === id);
      return weapon ? [weapon.name,weapon.name_en,weapon.slot,weapon.weapon_class].filter(Boolean).join(" ") : id;
    });
    const search = [b.name, life, life && tr(BUFF_LIFETIME_SHORT[life] || ""), ...(b.source_names || []), ...weapons].filter(Boolean).join(" ");
    const effective = have?.has(b.id) && (denied || (c.stacks > b.max_stacks && !b.uncapped))
      ? `<small class="scenario-effective">${escHtml(tr("Current effective value"))}: ${denied ? 0 : b.max_stacks}</small>` : "";
    return `<div class="buff-card${off ? " off" : ""}${denied ? " denied" : ""}" data-buff-id="${escHtml(b.id)}" data-buff-lifetime="${escHtml(life)}" data-search="${escHtml(search)}">
      <span class="bn">${escHtml(buffCardName(b.name))}${lifeTag}${grants}<span class="buff-status">${b.applicable === false ? escHtml(tr("Not used by this weapon")) : off ? escHtml(tr("not equipped")) : ""}${why}</span></span>
      <span class="bctl"><span class="buff-control-label">${escHtml(tr(startingLabel))}</span>${ctl}</span>
      ${lock}${effective}
      ${cfg[b.id] ? `<button type="button" class="ghost-btn small buff-reset" data-buff-reset="${escHtml(b.id)}">${escHtml(tr("Use source default"))}</button>` : `<small class="buff-default">${escHtml(tr(b.default_varies ? "Defaults depend on source" : "Source default"))}</small>`}
    </div>`;
  };
  box.innerHTML = list.map(card).join("");
  for (const buff of list) if (buff.default_varies && !cfg[buff.id]) {
    const checkbox = box.querySelector(`[data-b="${CSS.escape(buff.id)}"][data-f="locked"]`);
    if (checkbox) checkbox.indeterminate = true;
  }
  // READ-ONLY: the same cards, the same values, and no way to change them. A
  // preset is edited in exactly one place (the rule the fight above already
  // follows), so the optimizer SHOWS the buffs and links to the module that
  // owns them.
  if (opts.readonly) {
    box.querySelectorAll("[data-b],[data-buff-reset]").forEach((el) => {
      el.disabled = true;
      el.title = tr("edit this in the Simulator");
    });
    return;
  }
  const byId = new Map(list.map((b) => [b.id, b]));
  box.querySelectorAll("[data-buff-reset]").forEach(button => { button.onclick = () => {
    const next = {...cfg}; delete next[button.dataset.buffReset]; setScenarioFields({buffs:next});
  }; });
  box.querySelectorAll("[data-b]").forEach((el) => {
    el.addEventListener("change", () => {
      const id = el.dataset.b, f = el.dataset.f;
      const buff = byId.get(id);
      if (!buff) return;
      const c = {...buffViewConfig(buff,cfg)};
      if (f === "locked") c.locked = el.checked;
      else if (el.type === "checkbox") c.stacks = el.checked ? 1 : 0;
      else c.stacks = Math.max(0,Number(el.value) || 0);
      setScenarioFields({buffs:{...cfg,[id]:c}});
    });
  });
}

/// WHICH TRIGGERS FIRE NO BUFF IN THIS FIGHT — the subject is docs/BUFFS.md and
/// the vocabulary is `/api/meta.buff_triggers`, which is the DATA'S OWN: a buff
/// declares what fires it, so a switch per trigger conflates nothing. A coarse
/// set came first and collapsed the distinctions the data already draws — a
/// weak-point KILL is not a kill, and there was no way to say so.
///
/// IT SWITCHES OFF A TRIGGER, NOT AN EVENT. The run still kills, still hits weak
/// points, still procs, and the score still counts every one; what stops is the
/// BUFF those would have granted.
///
/// IT SITS IN LIMITS, beside Infinite ammo, because it is the same kind of
/// statement — not a technique anybody plays, but what this run is allowed to
/// assume. Every trigger is drawn on every weapon: a scenario describes a FIGHT
/// and not a build, and a term that vanished with the mods equipped would be a
/// ruler that changed shape between weapons.
///
/// NINETEEN IS A WALL, so they are GROUPED and folded. The group is presentation
/// and the switches are the truth — a header ticks its members and stores
/// nothing of its own, so a ruler can say `kill` alone or name `headshot_kill`.
const BUFF_TRIGGER_NAME = {
  kill: "any kill",
  headshot_kill: "weak-point kills",
  melee_kill: "melee kills",
  airborne_kill: "airborne kills",
  cold_kill: "kills on targets with 3+ Cold stacks",
  hit: "any hit",
  crit: "critical hits",
  final_neutral_hit: "final neutral combo hits",
  plain_hit: "hits that neither crit nor proc",
  headshot: "weak-point hits",
  weakpoint_hit: "weak-point hits, counted per pellet",
  consecutive_headshot: "weak-point hits in a row",
  punch_through: "punch through into a second body",
  pierce_three_targets: "piercing three targets",
  reel_target: "reeling a target",
  five_head_pellets: "five weak-point pellets in one shot",
  status_applied: "a status landing",
  hit_enemy_with_status: "hitting a target that already carries a status",
  puncture_status: "a Puncture status landing",
  heat_status: "a Heat status landing",
  electricity_status: "an Electricity status landing",
  toxin_status: "a Toxin status landing",
  cold_status: "a Cold status landing",
  equip: "drawing the weapon",
  reload_complete: "a completed reload",
  reload_from_empty: "reloads from empty",
  firing: "a round leaving the barrel",
  full_burst: "a burst landing whole",
};
const BUFF_GROUP_NAME = {
  kill: "killing", hit: "hitting", status: "status effects",
  equip: "equipping", reload: "reloading", firing: "firing",
};
const BUFF_LIFETIME_ORDER = ["timed", "magazine", "persistent", "instant"];
const BUFF_LIFETIME_NAME = {
  all: "All buff types",
  timed: "Timed decay",
  magazine: "Magazine / cycle",
  persistent: "Persistent",
  instant: "Instant effect",
};
const BUFF_LIFETIME_SHORT = {
  timed: "Timed",
  magazine: "Magazine-bound",
  persistent: "Persistent",
  instant: "Instant",
};
const BUFF_LIFETIME_HINT = {
  all: "Switch off every buff and triggered effect from the ticked triggers.",
  timed: "Finite duration or combo decay — expires during a long traversal without combat.",
  magazine: "No timer, cleared on reload, empty magazine, next shot, or critical discharge.",
  persistent: "No timer and survives normal reloads — stays stacked across rooms.",
  instant: "One-shot payload at the moment of the event (refill, instant reload, corpse blast).",
};
let buffTriggerScope = "all";
const buffLifetimes = () => (META && META.buff_lifetimes) || BUFF_LIFETIME_ORDER;
function deniedLifetimesOf(offSet, id) {
  const all = buffLifetimes();
  return offSet.has(id) ? all.slice() : all.filter((l) => offSet.has(`${id}:${l}`));
}
function triggerScopeState(offSet, id, scope = buffTriggerScope) {
  const all = buffLifetimes(), denied = deniedLifetimesOf(offSet, id);
  if (scope === "all") return { full: offSet.has(id) || denied.length === all.length, some: denied.length > 0 && denied.length < all.length, denied };
  return { full: denied.includes(scope), some: false, denied };
}

/// The groups, in the order `/api/meta.buff_triggers` lists them.
function buffTriggerGroups() {
  const out = [];
  for (const t of META.buff_triggers || []) {
    const last = out[out.length - 1];
    if (last && last.id === t.group) last.ids.push(t.id);
    else out.push({ id: t.group, ids: [t.id] });
  }
  return out;
}

function buffTriggersField() {
  const groups = buffTriggerGroups();
  if (!groups.length) return "";
  const off = new Set(sim.buff_triggers_off || []);
  const allIds = groups.flatMap((g) => g.ids);
  const scopePills = ["all", ...buffLifetimes()].map((life) => {
    const active = life === "all" ? off.size : allIds.filter((id) => deniedLifetimesOf(off, id).includes(life)).length;
    return `<button type="button" class="bev-life${buffTriggerScope === life ? " on" : ""}" data-view-only data-bev-life="${escHtml(life)}" aria-pressed="${buffTriggerScope === life}" title="${escHtml(tr(BUFF_LIFETIME_HINT[life] || ""))}">${escHtml(tr(BUFF_LIFETIME_NAME[life] || life))}${life !== "all" && active ? ` <em>${active}</em>` : ""}</button>`;
  }).join("");
  const box = (id, label, extra) => {
    const st = triggerScopeState(off, id);
    const sub = buffTriggerScope === "all" && st.some
      ? ` <small class="bev-sub">${escHtml(st.denied.map((l) => tr(BUFF_LIFETIME_SHORT[l] || l)).join("+"))}</small>`
      : "";
    return `<label class="bev${st.full ? " on" : st.some ? " some" : ""}"><input type="checkbox" ${extra}${
      st.full ? " checked" : st.some ? " data-some=\"1\"" : ""}> ${escHtml(label)}${sub}</label>`;
  };
  return `<div class="bev-h">${escHtml(tr("no buff is triggered by"))}</div>`
    + `<div class="bev-scope" role="group" aria-label="${escHtml(tr("Buff retention scope"))}"><span class="bev-scope-k">${escHtml(tr("Retention class"))}</span>${scopePills}</div>`
    + groups.map((g) => {
      const states = g.ids.map((id) => triggerScopeState(off, id));
      const fullCount = states.filter((s) => s.full).length;
      const anyCount = states.filter((s) => s.full || s.some).length;
      const mark = fullCount === g.ids.length ? " checked" : (anyCount ? " data-some=\"1\"" : "");
      return `<div class="bevg">
        <label class="bevg-h${anyCount ? " on" : ""}"><input type="checkbox" data-bevg="${
          escHtml(g.id)}"${mark}> ${escHtml(tr(BUFF_GROUP_NAME[g.id] || g.id))}${
          anyCount && fullCount < g.ids.length ? ` <small>${fullCount}/${g.ids.length}</small>` : ""}</label>
        <div class="bev-row">${g.ids.map((id) =>
          box(id, tr(BUFF_TRIGGER_NAME[id] || id), `data-bev="${escHtml(id)}"`)).join("")}</div>
      </div>`;
    }).join("")
    + `<div class="bev-why">${escHtml(tr(
      "the run still does all of these and the score still counts them — only the buffs they would trigger are off"))}</div>`;
}

/// THE VOCABULARY'S ORDER, not click order: this travels in a share link, and
/// two spellings of one fight compare as two fights. An id the page does not
/// know is KEPT, so an older page cannot strip a newer fight's terms.
function setBuffTriggersOff(set) {
  const triggers = (META.buff_triggers || []).map((t) => t.id);
  const lifetimes = buffLifetimes();
  const known = triggers.flatMap((id) => [id, ...lifetimes.map((l) => `${id}:${l}`)]);
  sim.buff_triggers_off = known.filter((x) => set.has(x))
    .concat([...set].filter((x) => !known.includes(x)));
  markScenarioDirty();
  renderSim();
}

function applyScopedTriggerToggle(set, id, on, scope = buffTriggerScope) {
  const lifetimes = buffLifetimes();
  if (scope === "all") {
    set.delete(id);
    lifetimes.forEach((l) => set.delete(`${id}:${l}`));
    if (on) set.add(id);
    return;
  }
  const cur = new Set(deniedLifetimesOf(set, id));
  if (on) cur.add(scope); else cur.delete(scope);
  set.delete(id);
  lifetimes.forEach((l) => set.delete(`${id}:${l}`));
  if (cur.size === lifetimes.length) set.add(id);
  else lifetimes.forEach((l) => { if (cur.has(l)) set.add(`${id}:${l}`); });
}

function toggleBuffTrigger(id, on, scope = buffTriggerScope) {
  const set = new Set(sim.buff_triggers_off || []);
  applyScopedTriggerToggle(set, id, on, scope);
  setBuffTriggersOff(set);
}

/// A GROUP TICKS ITS MEMBERS AND STORES NOTHING. Off = every one of them off,
/// which is what makes the header's own state readable back out of the list.
function toggleBuffTriggerGroup(group, on, scope = buffTriggerScope) {
  const g = buffTriggerGroups().find((x) => x.id === group);
  if (!g) return;
  const set = new Set(sim.buff_triggers_off || []);
  g.ids.forEach((id) => applyScopedTriggerToggle(set, id, on, scope));
  setBuffTriggersOff(set);
}

/// Is this card's trigger switched off? Bare `kill` denies all retention
/// classes; `kill:timed` denies only cards whose `lifetime === "timed"`.
const buffDenied = (b) => {
  if (!b.trigger) return false;
  const off = sim.buff_triggers_off || [];
  return off.includes(b.trigger) || (!!b.lifetime && off.includes(`${b.trigger}:${b.lifetime}`));
};

async function runSim() {
  markPresetDirty();
  const btn = $("run-sim");
  const activeBuild = buildNamed(activePreset), scenario = scenarioNamed(activeScenario);
  const reference = activeBuild?.builtin ? activeBuild.board : null;
  let request = taskClone(currentSimulationRequest({ replay: true }));
  const origin = { context: resultContext(), build: taskClone(snapshotState()),
    fight: taskClone(snapshotScenario()), benchmark: scenario?.builtin || null,
    preset_name: presetLabel(activeBuild), scenario_name: presetLabel(scenario),
    exploration: explorationChoice(), board: officialBuildActive() ? null : taskClone(boardPayload()) };
  const submitting = simulationContextId(origin.context);
  const submission = randomId();
  simulationSubmitting.set(submitting, submission);
  const accepted = () => { if (simulationSubmitting.get(submitting) === submission) simulationSubmitting.delete(submitting); };
  boardState = ""; boardOnBoard = null; explorationSaved = null;
  btn.disabled = true;
  try {
    if (reference && reference.benchmark === origin.benchmark) {
      const ordered = await api("/api/board/order", {
        record: boardReviewRecord(origin.context.weapon, reference), ruler: reference.benchmark, mode: reference.mode || "base",
      });
      if (!ordered?.ok) throw new Error(ordered?.error || "The board could not be reached.");
      request = { ...ordered.request, replay: true };
    }
    const queue = await initUserTasks();
    const existing = queue.list().find((task) => task.kind === "simulation" && userTaskActive(task)
      && task.origin.context.weapon === origin.context.weapon && task.origin.context.preset === origin.context.preset
      && task.origin.context.key === origin.context.key && task.request.runs === request.runs);
    const task = existing || await queue.create("simulation", request, origin);
    accepted();
    renderSimulationTask();
    await queue.wait(task.id);
    renderSimulationTask(true);
  } catch (error) {
    userTaskFailed(error);
    if (presetWeapon() === origin.context.weapon && activePreset === origin.context.preset && simKey() === origin.context.key) {
      show("sim-results-block", true);
      $("sim-results").innerHTML = `<div class="error">${escHtml(tr(String(error.message || error)))}</div>`;
    }
  } finally { accepted(); renderSimulationTask(); }
}
