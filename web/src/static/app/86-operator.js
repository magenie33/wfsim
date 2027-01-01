// ---- THE OPERATOR ------------------------------------------------------
//
// `/operator`: the active Focus school (all school nodes and all ten Waybounds
// unlocked at max rank) and its Tektolyst Artifact. A Warframe build LINKS to
// one by its `id`, so a Focus choice is made once and every frame reads it.
const OPS = "operators";
const itemMarketLink = (x) =>
  marketLink(x && x.market_slug && marketItemUrl(x.market_slug), tr("price on warframe.market"));
if ($("market-on")) {
  $("market-on").addEventListener("change", () => {
    if (document.body.classList.contains("on-warframe") && typeof wf !== "undefined" && wf) {
      renderWarframe();
      if (typeof wfExWeaponId !== "undefined" && wfExWeaponId && typeof wfExState !== "undefined" && wfExState) {
        const ex = wfExaltedWeapons(wf.frame).find((x) => x.id === wfExWeaponId);
        if (ex) renderWfExaltedBody(ex);
      }
    }
    if (document.body.classList.contains("on-companion") && typeof comp !== "undefined" && comp) renderCompanion();
    if (document.body.classList.contains("on-operator") && typeof op !== "undefined" && op) renderOpArtifact();
  });
}
let op = null;
let opActive = "";
let opUserEdited = false;
/// A LIST WHOSE `id`s A LINK MAY STORE — a Warframe build links an Operator
/// build by it. Every list is minted at load (`mintStoredPresetIds`); this
/// covers one written since by an older tab, straight to storage and past
/// undo, since an undo that dropped the id would mint another.
function presetListWithIds(d, scope) {
  const ps = loadPresetList(d, scope);
  if (!mintPresetIds(ps)) return ps;
  try { localStorage.setItem(presetListKey(d), JSON.stringify(loadPresetWhole(d))); } catch (_) { /* unsaved: minted again next read */ }
  return ps;
}
const opList = () => presetListWithIds(OPS);
const opHasSavedPreset = () => !!opActive && opActive !== DEFAULT_PRESET_ID && opList().some((x) => presetId(x) === opActive);
const focusSchool = (id) => (WFCAT && id && WFCAT.focus.find((s) => s.id === id)) || null;
const opAMod = (id) => (WFCAT && id && WFCAT.artifact_mods.find((m) => m.id === id)) || null;
const opAArcane = (id) => (WFCAT && id && WFCAT.artifact_arcanes.find((a) => a.id === id)) || null;
const opBlank = () => opNormalize(null);
/// The artifact stays with the build when the school changes: any artifact
/// seats any school's card, and the page shows the one the school owns.
///
/// **A BUILD WITH NO SCHOOL IS THE FLOOR, NOT NOTHING.** Focus is one-way, so
/// an account far enough in to have an Operator has picked one and cannot
/// un-pick it — the engine reads an unlinked build as `operator_floor` and this
/// is the same answer on the page, off the same served value.
function opNormalize(st) {
  const s = st || {};
  const school = focusSchool(s.school) || focusSchool(WFCAT.operator_floor);
  const art = s.artifact || {};
  const mods = Array.from({ length: WFCAT.artifact_slots }, (_, i) => (art.mods || [])[i])
    .map((id, i, all) => (opAMod(id) && all.indexOf(id) === i ? id : null));
  return {
    school: school ? school.id : null,
    artifact: { mods, arcane: opAArcane(art.arcane) ? art.arcane : null },
  };
}
function opBarCfg() {
  return {
    domain: OPS,
    info: p => operatorPresetInfo(p?.state),
    summary: (p,names) => [focusSchool(p?.state?.school)?.name, presetEquipmentSummary(p?.state,names)].filter(Boolean).join(" · "),
    label: tr("Operator builds"),
    noun: "operator",
    load: opList,
    usedBy: (p) => linkersOfOperatorPreset(p.id),
    store: (ps) => storePresetList(OPS, ps),
    active: () => opActive,
    setActive: (n) => {
      opActive = n;
      localStorage.setItem(presetActiveKey(OPS), n);
      // FRAMED BY A WARFRAME PAGE, the open build is that frame's link.
      if (EMBED && window.parent !== window) {
        const p = opList().find((x) => presetId(x) === n);
        if (p) window.parent.postMessage({ wfsim: "operator-build", id: p.id }, location.origin);
      }
    },
    snapshot: () => JSON.parse(JSON.stringify(op)),
    apply: (st) => opApply(st),
    blank: opBlank,
    isBlank: (st) => sameState(opNormalize(st), opBlank()),
    rerender: renderOpPresetBar,
  };
}
const renderOpPresetBar = () => renderPresetBarIn($("preset-bar-operators"), opBarCfg());
function opApply(st) {
  opUserEdited = false;
  op = opNormalize(st);
  renderOperator();
}
function opMarkDirty() {
  if (presetApplying || !op) return;
  const cfg = opBarCfg();
  savePresetEdit(cfg, cfg.snapshot());
}

/// One Focus node at max rank, shown read-only on the Operator page.
const opNodeHtml = (s, n) => `<div class="op-node${n.always ? " on" : ""}">
  <div class="mn">${wl(n.name, s.url)}${wfTagChips(n.tags)}</div>
  <div class="me">${escHtml(n.text)}</div>
  <div class="op-when">${n.always ? escHtml(tr("always on")) : escHtml(n.when)}</div></div>`;

/// **THE TEN WAYBOUNDS, SHOWN AND NOT OFFERED.** Two a school, and they apply
/// whichever school is active: "these can be 'unbound' from the Focus school
/// they are part of, therefore showing up … in any selected school afterwards"
/// (W`Focus`). Unlocking one cannot be undone, so an account that has played
/// far enough to pick a school has them — which is why they are drawn at max
/// rank with no control beside them. None of them reaches the Warframe, so
/// nothing here pays a weapon and none of it is part of a build.
function wayboundHtml() {
  const rows = (WFCAT.focus || []).flatMap((s) => (s.waybound || []).map((w) =>
    `<div class="op-node wb"><div class="mn">${wl(w.name, s.url)}<span class="exchip">${escHtml(s.name)}</span></div>
     <div class="me">${escHtml(w.text)}</div></div>`));
  if (!rows.length) return "";
  return `<div class="sb-h">${escHtml(tr("Waybound"))}</div>
    <div class="exhint">${escHtml(tr("unbound from their school and permanent, so they are always on, at max rank, whichever school is active — none of them reaches the Warframe"))}</div>
    ${rows.join("")}`;
}

function renderOperator() {
  renderOpPresetBar();
  $("op-schools").innerHTML = WFCAT.focus.map((s) =>
    `<button class="op-school${op.school === s.id ? " sel" : ""}" data-school="${s.id}">${escHtml(s.name)}</button>`).join("");
  $("op-schools").querySelectorAll("[data-school]").forEach((b) => b.addEventListener("click", () => {
    op.school = op.school === b.dataset.school ? null : b.dataset.school;
    opUserEdited = true;
    renderOperator();
    opMarkDirty();
  }));
  const s = focusSchool(op.school);
  $("op-nodes").innerHTML = (s
    ? s.nodes.map((n) => opNodeHtml(s, n)).join("")
    : `<div class="exhint">${escHtml(tr("pick the active Focus school"))}</div>`) + wayboundHtml();
  renderOpArtifact();
  refreshOpArtifact();
}

// ---- the Tektolyst Artifact ----
const opSchoolChip = (id) => `<span class="exchip">${escHtml((focusSchool(id) || {}).name || id)}</span>`;

/// Each seated card as `/api/operator/panel` pays it out, by id. Until it answers
/// a card shows its catalogue text.
let opPanel = {};
let opPanelSeq = 0;
async function refreshOpArtifact() {
  const seq = ++opPanelSeq;
  const r = await api("/api/operator/panel", { artifact: { mods: op.artifact.mods.filter(Boolean), arcane: op.artifact.arcane } });
  if (seq !== opPanelSeq || !r || !r.ok) return;
  opPanel = Object.fromEntries(r.mods.map((m) => [m.id, m]));
  // Only explicit edits or standalone saved presets count — never the
  // untouched default floor (`operator_floor`) or a passive framed pane.
  const intentional = opUserEdited || (!EMBED && opHasSavedPreset());
  if (intentional && (op.school || r.mods.length || op.artifact.arcane)) {
    track("builder.operator", op.school || "");
  }
  renderOpArtifact();
}

function opBonusNote(m) {
  const p = opPanel[m.id];
  if (!m.bonus || !p) return "";
  const text = m.bonus.per === "unique_school"
    ? tr("other schools seated: {n}")
    : tr("{school} mods seated: {n}").replace("{school}", (focusSchool(m.bonus.per) || {}).name || m.bonus.per);
  return `<div class="op-when">${escHtml(text.replace("{n}", p.count))}</div>`;
}

function opCardEl(kind, i) {
  const m = kind === "mod" ? opAMod(op.artifact.mods[i]) : opAArcane(op.artifact.arcane);
  const el = document.createElement("div");
  if (!m) {
    el.className = "slot empty" + (kind === "mod" ? "" : " arc");
    el.innerHTML = `<span class="plus">${escHtml(kind === "mod" ? tr("+ add mod") : "+ " + tr("add arcane"))}</span>`;
    el.addEventListener("click", (e) => { e.stopPropagation(); openOpPicker(kind, i, el); });
    return el;
  }
  el.className = `slot filled${kind === "mod" ? "" : " arc"} rar-${m.rarity}`;
  el.innerHTML = imgTag(IMG(m.image), "mod")
    + `<div class="info"><div class="mn">${kind === "mod" ? modEntityLink(m) : arcaneEntityLink(m)}${itemMarketLink(m)}${kind === "mod" ? " " + opSchoolChip(m.school) : ""}</div>`
    + `${effLines((kind === "mod" && opPanel[m.id] ? opPanel[m.id].lines : m.effects).map(escHtml))}`
    + `${kind === "mod" ? opBonusNote(m) : ""}</div>`
    + `<button class="dots" title="options">⋯</button>`;
  el.querySelector(".dots").addEventListener("click", (e) => {
    e.stopPropagation();
    openSlotMenu(e.currentTarget, null, {
      label: tr(kind === "mod" ? "Mod" : "Arcane"), removable: true,
      onSwap: () => openOpPicker(kind, i, el),
      onPick: () => {
        if (kind === "mod") op.artifact.mods[i] = null; else op.artifact.arcane = null;
        opArtifactChanged();
      },
    });
  });
  return el;
}

function renderOpArtifact() {
  const s = focusSchool(op.school);
  $("op-artifact-block").hidden = !s;
  if (!s || !s.artifact) return;
  const a = s.artifact;
  $("op-artifact").innerHTML = `<div class="op-artifact-head">${a.image ? imgTag(IMG(a.image), "mod") : ""}`
    + `<div class="mn">${wl(a.name, wikiUrl("Tektolyst Artifact"))}</div>`
    + `<span class="op-when">${escHtml(tr("5 mod slots · 1 arcane slot · every card at max rank"))}</span></div>`
    + `<div class="slots" id="op-artifact-mods"></div><div class="slots" id="op-artifact-arcane"></div>`;
  op.artifact.mods.forEach((_, i) => $("op-artifact-mods").appendChild(opCardEl("mod", i)));
  $("op-artifact-arcane").appendChild(opCardEl("arcane", 0));
}

function opArtifactChanged() {
  opUserEdited = true;
  renderOpArtifact();
  refreshOpArtifact();
  opMarkDirty();
}

function openOpPicker(kind, idx, anchor) {
  closePopovers();
  place($("wf-popover"), anchor);
  const s = $("wf-search");
  s.value = "";
  s.oninput = () => renderOpMenu(kind, idx, s.value);
  renderOpMenu(kind, idx, "");
  s.focus();
}

/// A card seated in another slot MOVES here and the two swap, as on a Warframe:
/// one card is seated once.
function renderOpMenu(kind, idx, query) {
  const q = query.trim().toLowerCase();
  const menu = $("wf-menu");
  const cur = kind === "mod" ? op.artifact.mods[idx] : op.artifact.arcane;
  const hits = (kind === "mod" ? WFCAT.artifact_mods : WFCAT.artifact_arcanes).filter((x) => searchHit(x, q))
    .sort((a, b) => (b.id === cur) - (a.id === cur) || a.name.localeCompare(b.name));
  menu.innerHTML = hits.length ? hits.map((x) => {
    const placed = kind === "mod" && x.id !== cur && op.artifact.mods.includes(x.id);
    return `<div class="opt ${x.id === cur ? "cur" : placed ? "placed" : ""} rar-${x.rarity}" data-id="${x.id}">`
      + `${imgTag(IMG(x.image), "mod")}<div class="info"><div class="mn">${kind === "mod" ? modEntityLink(x) : arcaneEntityLink(x)}${itemMarketLink(x)}${kind === "mod" ? " " + opSchoolChip(x.school) : ""}</div>`
      + `${effLines(x.effects.map(escHtml))}</div></div>`;
  }).join("") : `<div class="opt dis">${escHtml(tr("no matches"))}</div>`;
  menu.querySelectorAll(".opt[data-id]").forEach((o) => o.addEventListener("click", () => {
    const id = o.dataset.id;
    if (kind === "mod") {
      const from = op.artifact.mods.indexOf(id);
      if (from >= 0) op.artifact.mods[from] = op.artifact.mods[idx];
      op.artifact.mods[idx] = id;
    } else {
      op.artifact.arcane = id;
    }
    closePopovers();
    opArtifactChanged();
  }));
}

function showOperator() {
  if (!op) {
    const list = opList();
    const last = localStorage.getItem(presetActiveKey(OPS));
    const want = new URLSearchParams(location.search).get("build");
    const p = presetToOpen(list, want, last);
    opActive = p ? presetId(p) : "";
    op = opNormalize(p ? p.state : null);
  }
  renderOperator();
}

/// The Operator build a Warframe build links, as the engine reads it.
const wfOperatorPick = () => (wf ? operatorPickFor(wf.operator) : null);

/// …by the Operator build's id. Null before the catalogue has loaded, which a
/// weapon page may not have fetched: the Operator reaches a wielder once it has.
function operatorPickFor(id) {
  if (!WFCAT) return null;
  const p = opBuildOf(id);
  const st = p && opNormalize(p.state);
  return st && st.school ? { ...st, artifact: { mods: st.artifact.mods.filter(Boolean), arcane: st.artifact.arcane } } : null;
}

/// WHAT A WARFRAME BUILD'S OPERATOR LINK NAMES, resolved the way a weapon's
/// wielder link is: a preset that exists by its id; the DEFAULT — the read-only
/// blank, no Operator — when it names the default or one that was deleted; and,
/// unset, the first preset, or the default while there is none.
const opIdOf = (id) => {
  const list = opList();
  if (id) return list.some((x) => x.id === id) ? id : DEFAULT_PRESET_ID;
  return list[0] ? list[0].id : DEFAULT_PRESET_ID;
};
/// The stored Operator build a link means; `null` for the blank.
const opBuildOf = (id) => opList().find((x) => x.id === opIdOf(id)) || null;

function renderWfOperator() {
  const ps = opList();
  const cur = opIdOf(wf.operator);
  // THE SAME TWO CONTROLS AS A WEAPON'S WIELDER — the type, then which preset of
  // it — though there is one Operator: one shape for every link. The default is
  // always the last entry, and the only one while none is owned.
  const items = [...ps.map((p) => ({ value: p.id, label: p.name, info: () => operatorPresetInfo(p.state),
    hint: (focusSchool((p.state || {}).school) || {}).name || tr("no school picked") })),
    { value: DEFAULT_PRESET_ID, label: `${tr("Default")} · ${tr("read-only")}`, hint: tr("no Operator") }];
  const box = $("wf-operator");
  // THE OPERATOR IS EDITED HERE, INSIDE THE FRAME THAT HOLDS IT: the Operator
  // page, framed as itself. The row only chooses WHICH build this frame links.
  // A build born or picked in the frame is announced (`opAnnounceBuild`) and
  // linked without reloading it; an unchanged `src` is left alone for the same
  // reason a weapon's wielder pane is.
  let row = box.querySelector(".wf-op-row");
  if (!row) {
    box.innerHTML = `<div class="wf-op-row"></div>
      <iframe class="wld-frame" loading="lazy" title="${escHtml(tr("Operator"))}"></iframe>`;
    row = box.querySelector(".wf-op-row");
  }
  row.innerHTML = `<label>${escHtml(tr("Operator"))} ${ddButton("dd-wf-operator-type", {
    value: "operator", items: [{ value: "operator", label: tr("Operator"), image: META.operator_image }],
    onPick: () => {},
  })}</label> <label>${escHtml(tr("Preset"))} ${ddButton("dd-wf-operator", {
    value: cur, items, onPick: (v) => { wf.operator = v; wfChanged(); },
  })}</label> <a class="ghost-btn small" href="/operator?build=${encodeURIComponent(cur)}">${escHtml(tr("open the full page"))}</a>`;
  const frame = box.querySelector("iframe");
  const src = `/operator?embed=1&build=${encodeURIComponent(cur)}`;
  if (frame.dataset.src !== src) { frame.dataset.src = src; frame.src = src; }
}

// AN OPERATOR BUILD OPENED OR BORN IN THE FRAMED PAGE IS THIS FRAME'S LINK.
addEventListener("message", (e) => {
  const d = e.data;
  if (e.origin !== location.origin || !d || d.wfsim !== "operator-build" || !wf) return;
  if (!d.id || opIdOf(wf.operator) === d.id) return;
  const frame = document.querySelector("#wf-operator iframe");
  if (frame) frame.dataset.src = `/operator?embed=1&build=${encodeURIComponent(d.id)}`;
  wf.operator = d.id;
  wfChanged();
});
// …AND WHAT IT WRITES IS READ BACK: the numbers above resolve the linked build.
let wfOperatorSync = null;
addEventListener("storage", (e) => {
  if (!wf || !e.key || e.key !== presetListKey(OPS)) return;
  clearTimeout(wfOperatorSync);
  wfOperatorSync = setTimeout(() => { renderWfOperator(); refreshWfPanel(); }, 200);
});

/// Active semantic build options triggered by the loadout's seated cards.
function wfActiveOptions(s) {
  if (!WFCAT || !Array.isArray(WFCAT.options) || !s) return [];
  const carries = wfLoadoutOf(s).map((a) => a && a.id);
  const sources = new Map();
  for (const x of (s.slots || [])) {
    const m = wfMod(x && x.mod);
    if (!m || !wfModFitsFrame(m, s.frame) || (m.augments && !carries.includes(m.augments))) continue;
    for (const optId of (m.activates_options || [])) {
      if (!sources.has(optId)) sources.set(optId, []);
      if (!sources.get(optId).includes(m.id)) sources.get(optId).push(m.id);
    }
  }
  return WFCAT.options.filter((o) => sources.has(o.id)).map((o) => {
    const cur = s.options && o.choices.includes(s.options[o.id]) ? s.options[o.id] : o.default;
    return { ...o, value: cur, sources: sources.get(o.id) };
  });
}

function renderWfOptions() {
  const box = $("wf-options");
  if (!box || !wf) return;
  const active = wfActiveOptions(wf);
  box.hidden = !active.length;
  if (!active.length) { box.innerHTML = ""; return; }
  box.innerHTML = active.map((o) => {
    const from = o.sources.map((id) => (wfMod(id) || wfAbility(id) || {}).name || id).join(" · ");
    const choiceLabel = (v) => (o.id === "emissive_element" ? DT(v) : tr(v));
    return `<div class="wf-opt-row" data-wf-opt="${escHtml(o.id)}">`
      + `<div class="wf-opt-head"><b>${escHtml(tr(o.label))}</b><span>${escHtml(from)}</span></div>`
      + `<div class="wf-opt-pills">${o.choices.map((c) => `<button type="button" class="pchip${c === o.value ? " sel" : ""}" data-wf-opt-val="${escHtml(c)}" aria-pressed="${c === o.value}">${escHtml(choiceLabel(c))}</button>`).join("")}</div>`
      + `</div>`;
  }).join("");
  box.querySelectorAll("[data-wf-opt-val]").forEach((btn) => btn.addEventListener("click", () => {
    const row = btn.closest("[data-wf-opt]");
    if (!row) return;
    wf.options = wf.options || {};
    wf.options[row.dataset.wfOpt] = btn.dataset.wfOptVal;
    wfChanged();
  }));
}

function renderWarframe() {
  const f = wfFrame(wf.frame);
  const img = $("wf-img");
  img.hidden = !f.image;
  if (f.image) img.src = IMG(f.image);
  $("wf-name").innerHTML = escHtml(f.name) + wikiBadgeLink(f.url || wikiUrl(f.name_en || f.name)) + itemMarketLink(f);
  $("wf-tags").innerHTML = [["Health", f.health], ["Shield", f.shield], ["Armor", f.armor], ["Energy", f.energy], ["Sprint", f.sprint]]
    .map(([k, v]) => `<span class="tag">${escHtml(tr(k))} ${wfNum(v)}</span>`).join("");
  const passive = (I18N && (I18N.warframe_passives || {})[f.id]) || f.passive;
  $("wf-passive").innerHTML = passive ? `<div>${escHtml(passive)}${wfTagChips(f.passive_tags)}</div>` : "";
  renderWfPresetBar();
  if (wfTabOf(f.id) === "library") return;
  renderWfMods();
  renderWfOptions();
  renderWfArcanes();
  renderWfShards();
  renderWfOperator();
  renderWfHelminth();
  wfLockDefault();
  refreshWfPanel();
}

/// The route's door: the catalogue once, then this frame's open build.
function showWarframe(id) {
  if (!wfWired) {
    wfWired = true;
    $("wf-auto-forma").addEventListener("click", () => wfAutoForma().then(() => wfChanged()));
    $("wf-clear").addEventListener("click", () => {
      wf.slots = wfBlank(wf.frame).slots;
      wfChanged();
    });
  }
  const requested = new URLSearchParams(location.search).get("build");
  if (!wf || wf.frame !== id || (requested && requested !== wfActive)) {
    const list = presetListWithIds(WF_BUILDS, id);
    const last = localStorage.getItem(presetActiveKey(WF_BUILDS, id));
    // `?build=` NAMES THE BUILD TO OPEN — a weapon's wielder link.
    const p = presetToOpen(list, requested || (last === DEFAULT_PRESET_ID ? DEFAULT_PRESET_ID : null), last);
    wfActive = p ? presetId(p) : DEFAULT_PRESET_ID;
    wf = wfNormalize(p ? p.state : wfDefaultState(id), id);
  }
  renderWarframe();
  scheduleEquipmentPublish("warframe", wfPayload());
}


function normalizeWarframeLibraryAddress() {
  const lp = urlLocalePrefix(location.pathname);
  const hit = stripLocalePrefix(location.pathname).match(/^\/warframes\/([^/]+?)(?:\/(builder|build-library|exalted|simulator))?\/?$/);
  if (!hit) return;
  const q = new URLSearchParams(location.search);
  const sub = hit[2];
  const next = lp + (sub === "exalted" || sub === "simulator"
    ? "/warframes/" + hit[1] + "/" + sub + location.search + location.hash
    : "/warframes/" + hit[1] + (sub === "builder" || q.has("embed") || q.has("build") ? "/builder" : "") + location.search + location.hash);
  if (location.pathname + location.search + location.hash !== next) history.replaceState(history.state, "", next);
}
function wfTabOf(frameId) {
  const hasEx = wfExaltedWeapons(frameId).length > 0;
  if (/\/exalted\/?$/.test(location.pathname)) return hasEx ? "exalted" : "builder";
  if (/\/simulator\/?$/.test(location.pathname)) return hasEx ? "simulator" : "builder";
  if (/\/builder\/?$/.test(location.pathname) || EMBED || new URLSearchParams(location.search).has("build")) return "builder";
  return "library";
}
function warframeCardDescriptor(st, frameId, { arcanes = true } = {}) {
  const f = wfFrame(frameId) || {};
  const rules = formaRules();
  const slotOf = (i) => st.slots[i] || { mod: null, pol: null, rank: null };
  const makeMod = (s, isAura = false) => {
    const pol = headlessPolCap(s && s.pol) || null;
    const m = s && wfMod(s.mod);
    if (!m) return null;
    const rank = s.rank == null ? m.max_rank : s.rank;
    const base = wfDrainAt(m, rank);
    return {
      label: m.name, img: IMG(m.image), rank, maxRank: m.max_rank || 0,
      pol, modPol: headlessPolCap(m.polarity), baseDrain: base,
      ...(isAura ? { grant: headlessGrantDrain(base, m.polarity, pol) }
        : { drain: headlessSlotDrain(base, m.polarity, pol) }),
      fit: headlessSlotFit(m.polarity, pol),
    };
  };
  const special = (i, isAura = false) => {
    const s = slotOf(i), built = makeMod(s, isAura);
    if (built) return [built];
    return s.pol ? [{ empty: true, pol: headlessPolCap(s.pol) }] : [];
  };
  const auraSlot = slotOf(WF_AURA), auraMod = wfMod(auraSlot.mod);
  const auraGrant = auraMod ? headlessGrantDrain(wfDrainAt(auraMod, auraSlot.rank), auraMod.polarity, auraSlot.pol) : 0;
  let used = 0;
  for (let i = 0; i <= WF_EXILUS; i++) {
    const s = slotOf(i), m = wfMod(s.mod);
    if (m) used += headlessSlotDrain(wfDrainAt(m, s.rank), m.polarity, s.pol);
  }
  const innatePols = [...(f.polarities || []), f.exilus_polarity, f.aura_polarity].filter(Boolean);
  return {
    investment: {
      used,
      cap: WF_BASE_CAPACITY / (rules.catalyst ? 1 : 2) + auraGrant,
      forma: headlessPoolForma(st.slots, innatePols),
    },
    aura: special(WF_AURA, true),
    slots: Array.from({ length: 8 }, (_, i) => {
      const s = slotOf(i), built = makeMod(s);
      return built ? { ...built, slot: i + 1 } : { slot: i + 1, empty: true, pol: headlessPolCap(s.pol) || null };
    }),
    exilus: special(WF_EXILUS),
    ...(arcanes ? { arcanes: (st.arcanes || []).map((a) => {
      const arc = wfArcane(a.id);
      return arc ? { label: arc.name, img: IMG(arc.image), rank: a.rank ?? arc.max_rank, maxRank: arc.max_rank || 0 } : null;
    }).filter(Boolean) } : {}),
  };
}
function warframeLibraryCard(state, frame = state?.frame || wf.frame) {
  const st = wfNormalize(state, frame);
  const chips = (title, values) => `<div class="sb-h">${escHtml(title)}</div><div class="sb-chips">${values.length ? values.map(label => `<span class="sb-chip"><span>${escHtml(label)}</span></span>`).join('') : `<span class="sb-empty">${escHtml(tr('none selected'))}</span>`}</div>`;
  const shards = st.shards.filter(Boolean).map(s => {
    const d = SHARDS().find(x => x.id === s.shard), o = d?.options.find(x => x.id === s.effect);
    return d && o ? wfShardLine(d,o,s.tauforged) : '';
  }).filter(Boolean);
  const activeOpts = wfActiveOptions(st);
  return buildCardHtml(warframeCardDescriptor(st, frame)) + chips(tr('Archon Shards'),shards)
    + chips(tr('Helminth'),st.helminth.ability ? [(wfAbility(st.helminth.ability)?.name || st.helminth.ability)] : [])
    + activeOpts.map((o) => chips(tr(o.label), [o.id === "emissive_element" ? DT(o.value) : tr(o.value)])).join('')
    + chips(tr('Operator'),[opBuildOf(st.operator)?.name || tr('Default')]);
}
function renderWarframeLibrary() {
  const page=$('warframe-page'), f=wfFrames().find(f=>f.id===wf?.frame);
  if (!f || page.hidden) return;
  const base = warframePath(f);
  const exalted = wfExaltedWeapons(f.id);
  const tab = wfTabOf(f.id);
  page.classList.toggle("wf-library", tab === "library");
  page.classList.toggle("wf-tab-exalted", tab === "exalted");
  page.classList.toggle("wf-tab-simulator", tab === "simulator");
  const tabs = [["", "library", tr("Build Library")], ["/builder", "builder", tr("Builder")]];
  if (exalted.length) {
    tabs.push(["/exalted", "exalted", exalted.length === 1 ? wfExaltedDisplayName(exalted[0], f.id) : tr("Exalted")]);
    tabs.push(["/simulator", "simulator", tr("Simulator")]);
  }
  $("wf-module-tabs").innerHTML = tabs
    .map(([suffix, id, label]) => `<a class="mtab${tab === id ? " sel" : ""}" href="${base + suffix}">${escHtml(label)}</a>`).join("");
  $("wf-module-tabs").hidden = !!EMBED;
  $("wf-library").hidden = tab !== "library";
  $("wf-exalted-panel").hidden = tab !== "exalted";
  $("wf-sim-panel").hidden = tab !== "simulator";
  if (tab === "library") renderEquipmentLibrary("warframe", f.id, $("wf-library"));
  else if (tab === "exalted") renderWfExalted();
  else if (tab === "simulator") renderWfSim();
}

// ---- WARFRAME SIMULATOR (APL-DRIVEN ABILITY + EXALTED SIMULATION) -------
const wfSimByFrame = new Map();

function wfFightAbilityForSlot(slotIdx, w) {
  const f = wfFrame(wf.frame);
  if (!f) return null;
  const infused = wf.helminth && wf.helminth.slot === slotIdx + 1 && wf.helminth.ability;
  const rawId = infused ? wf.helminth.ability : f.abilities[slotIdx];
  if (!rawId) return null;
  if (w && rawId === w.summoned_by) {
    const card = wfAbility(rawId);
    return { id: rawId, slot: slotIdx + 1, name: card ? card.name : rawId, summon: true, infused: false };
  }
  const pool = wfAbilities();
  const hit = (infused && pool.find((a) => a.id === `${rawId}_helminth` && a.castable))
    || pool.find((a) => a.id === rawId && a.castable);
  if (!hit) return null;
  const card = wfAbility(rawId);
  return {
    id: hit.id,
    slot: slotIdx + 1,
    name: ((I18N && I18N.abilities) || {})[hit.id] || (card && card.name) || hit.name || hit.id,
    summon: false,
    infused: !!infused,
  };
}

function wfCastableAbilities(w) {
  const out = [];
  for (let i = 0; i < 4; i++) {
    const a = wfFightAbilityForSlot(i, w);
    if (a) out.push(a);
  }
  return out;
}

function wfSimDefaultRules(w) {
  const rules = [];
  for (const a of wfCastableAbilities(w)) {
    rules.push({ action: { do: "cast", ability: a.id }, when: { if: "always" } });
  }
  return rules;
}

function wfSimStateFor(frameId, w) {
  if (!wfSimByFrame.has(frameId)) {
    const modes = (w && w.modes) || [];
    const defMode = (modes[0] && modes[0][0]) || "base";
    const defEnemy = (META && META.defaults && META.defaults.enemy) || "corrupted_heavy_gunner";
    const defLevel = (META && META.defaults && META.defaults.level) || 225;
    wfSimByFrame.set(frameId, {
      weaponId: w ? w.id : "",
      rules: wfSimDefaultRules(w),
      mode: defMode,
      tennokai: true,
      enemy: defEnemy,
      level: defLevel,
      steel_path: true,
      eximus: true,
      targets: 1,
      duration_seconds: 30,
      runs: 32,
      melee_combo: 0,
      melee_combo_lock: false,
      valkyr_rage: 0,
      valkyr_rage_lock: false,
      lastResult: null,
    });
  }
  const s = wfSimByFrame.get(frameId);
  if (w && s.weaponId !== w.id) {
    s.weaponId = w.id;
    s.mode = ((w.modes || [])[0] || ["base"])[0];
  }
  return s;
}

function wfSimOpRule(st) {
  return st.rules.find((r) => (r.action || {}).do === "operator") || null;
}

function wfSimHasTennokai(exState, w) {
  if (!exState || !w) return false;
  const pool = weaponModPool(w);
  return (exState.slots || []).some((s) => {
    const m = s && s.mod && pool.find((x) => x.id === s.mod);
    return !!(m && (m.tennokai || /tennokai/i.test(m.id) || (m.family && /tennokai/i.test(m.family))));
  });
}

function wfSimRuleLabel(r, w) {
  const a = r.action || {};
  if (a.do === "operator") return tr("Operator: Transference and back");
  if (a.do === "cast") {
    const ab = wfCastableAbilities(w).find((x) => x.id === a.ability);
    const slotTag = ab ? `[${ab.slot}] ` : "";
    const name = ab ? ab.name : (((I18N && I18N.abilities) || {})[a.ability] || a.ability);
    return `${slotTag}${tr("Cast")} ${name}`;
  }
  return a.do || "?";
}

function renderWfSim() {
  if (!wf) return;
  const list = wfExaltedWeapons(wf.frame);
  if (!list.length) return;
  const w = list.find((x) => x.id === wfExWeaponId) || list[0];
  wfExWeaponId = w.id;
  const st = wfSimStateFor(wf.frame, w);
  const f = wfFrame(wf.frame);
  const base = warframePath(f);
  const exRes = wfExActiveStateFor(w);
  const wfBuildObj = wfActiveBuild();
  const opPreset = opBuildOf(wf.operator);
  const exName = wfExaltedDisplayName(w, wf.frame);

  // Loadout summary strip.
  $("wf-sim-loadout").innerHTML =
    `<span class="wf-sim-pill"><b>${escHtml(f.name)}</b> · ${escHtml(presetLabel(wfBuildObj) || tr("Default"))} <a class="ghost-btn small" href="${base}/builder">${escHtml(tr("edit"))}</a></span>`
    + `<span class="wf-sim-pill"><b>${escHtml(exName)}</b> · ${escHtml(exRes.preset ? presetLabel(exRes.preset) : tr("Default"))} <a class="ghost-btn small" href="${base}/exalted">${escHtml(tr("edit"))}</a></span>`
    + `<span class="wf-sim-pill"><b>${escHtml(tr("Operator"))}</b> · ${escHtml(opPreset ? presetLabel(opPreset) : tr("Default"))}</span>`;

  // Prune rules whose ability is no longer equipped (e.g., changed Helminth).
  const castables = wfCastableAbilities(w);
  const castIds = new Set(castables.map((a) => a.id));
  st.rules = st.rules.filter((r) => {
    const a = r.action || {};
    return a.do !== "cast" || castIds.has(a.ability);
  });

  // 1 · Action Priority List (selection-based).
  const modeOf = (r) => ({ once: "once", strength_gain: "gain" })[(r.when || {}).if] || "keep";
  const leadOf = (r) => ((r.when || {}).if === "buff_remains_under" ? Number(r.when.seconds) || 0 : 0);
  const setWhen = (r, mode, sec) => {
    const a = r.action || {};
    const key = a.do === "operator" ? "sling_strength" : a.ability;
    r.when = mode === "once" ? { if: "once" }
      : mode === "gain" ? { if: "strength_gain" }
      : sec > 0 ? { if: "buff_remains_under", ability: key, seconds: Math.max(0, sec) }
      : { if: "always" };
  };
  const hasEternalWar = wf.slots.some((s) => s.mod === "eternal_war");
  const ruleRows = st.rules.map((r, i) => {
    const a = r.action || {};
    const isOp = a.do === "operator";
    const isSummon = a.do === "cast" && a.ability === w.summoned_by;
    const mode = modeOf(r);
    const lead = leadOf(r);
    const fixedOnce = isOp && !a.sling && !a.ability && !a.ability2 && !a.slam && !a.finisher && !a.tauron;
    const seg = (m, label) => `<span class="seg${mode === m ? " on" : ""}" data-wfs-mode="${i}" data-s="${m}">${escHtml(label)}</span>`;
    const part = (k, label) => `<span class="seg${a[k] ? " on" : ""}" data-wfs-part="${i}" data-k="${k}">${escHtml(label)}</span>`;
    const hint = isSummon
      ? (mode === "gain" ? tr("cast when not active, or recast when stronger and stacks are full")
        : tr("cast when not active — summons the Exalted weapon and snapshots Ability Strength"))
      : a.ability === "warcry" && hasEternalWar
        ? tr("cast when not active; Eternal War extends duration on melee kills")
        : mode === "once" ? tr("once, at its turn")
        : mode === "gain" ? tr("when not active, or when a recast snapshots higher strength")
        : tr("when not active, or this many seconds before it expires");
    return `<div class="sf-row"><div class="sf-name"><code>${escHtml(wfSimRuleLabel(r, w))}</code>`
      + `<span class="sb-empty">${escHtml(hint)}</span></div>`
      + (isOp ? `<span class="oseg">${part("sling", tr("Chained Sling"))}${part("ability", tr("Ability 1"))}${part("ability2", tr("Ability 2"))}${part("slam", tr("Slam"))}${part("finisher", tr("Finisher"))}${part("tauron", tr("Tauron Strike"))}</span>` : "")
      + (fixedOnce ? "" : `<span class="oseg">${seg("keep", tr("when not active"))}${isSummon ? seg("gain", tr("when stronger")) : seg("once", tr("once")) + (isOp ? "" : seg("gain", tr("when stronger")))}</span>`)
      + (!isSummon && !fixedOnce && mode === "keep" ? `<input type="number" class="sf-lead" data-wfs-lead="${i}" min="0" max="60" step="0.5" value="${lead}" title="${escHtml(tr("recast seconds early"))}">` : "")
      + `<button class="ghost-btn small" data-wfs-up="${i}"${i === 0 ? " disabled" : ""}>↑</button>`
      + `<button class="ghost-btn small" data-wfs-down="${i}"${i === st.rules.length - 1 ? " disabled" : ""}>↓</button>`
      + `<button class="ghost-btn small" data-wfs-del="${i}">×</button></div>`;
  }).join("");

  const usedCast = new Set(st.rules.filter((r) => (r.action || {}).do === "cast").map((r) => r.action.ability));
  const addBtns = [];
  if (!wfSimOpRule(st)) {
    addBtns.push(`<button class="ghost-btn small" data-wfs-add="operator">+ ${escHtml(tr("Operator: Transference and back"))}</button>`);
  }
  for (const ab of castables) {
    if (!usedCast.has(ab.id)) {
      addBtns.push(`<button class="ghost-btn small" data-wfs-add="${escHtml(ab.id)}">+ [${ab.slot}] ${escHtml(tr("Cast"))} ${escHtml(ab.name)}</button>`);
    }
  }

  const modes = (w.modes && w.modes.length) ? w.modes : [["base", "Base"]];
  if (!modes.some(([id]) => id === st.mode)) st.mode = modes[0][0];
  const hasTennokai = wfSimHasTennokai(exRes.state, w);
  const isCustomApl = st.rules.length > 0 || (hasTennokai && !st.tennokai);
  const modeLabel = isCustomApl ? "custom" : ((modes.find(([id]) => id === st.mode) || [st.mode, st.mode])[1]);
  const tennokaiRow = hasTennokai
    ? `<div class="sf-row"><div class="sf-name"><code>${escHtml(tr("Heavy Attack"))} · if=tennokai</code>`
      + `<span class="sb-empty">${escHtml(tr("when Tennokai procs, execute a Heavy Attack"))}</span></div>`
      + `<span class="oseg"><span class="seg${st.tennokai ? " on" : ""}" data-wfs-tennokai="1">${escHtml(tr("on"))}</span>`
      + `<span class="seg${!st.tennokai ? " on" : ""}" data-wfs-tennokai="0">${escHtml(tr("off"))}</span></span></div>`
    : "";
  const fallbackRow = `<div class="sf-row"><div class="sf-name"><code>${escHtml(exName)} · ${escHtml(tr("attack"))}</code>`
    + `<span class="sb-empty">${escHtml(tr("fallback attack when no higher-priority rule fires (quick mode preset)"))}</span></div>`
    + `<select id="wf-sim-mode">${modes.map(([id, label]) =>
      `<option value="${escHtml(id)}"${id === st.mode ? " selected" : ""}>${escHtml(tr(label))}</option>`).join("")}</select></div>`;

  $("wf-sim-apl-sub").innerHTML = `<span class="sb-chip">${escHtml(tr("Mode"))}: <b>${escHtml(tr(modeLabel))}</b></span>`;
  $("wf-sim-apl").innerHTML =
    ruleRows + tennokaiRow + fallbackRow
    + (addBtns.length ? `<div class="sf-add" style="margin-top:8px">${addBtns.join(" ")}</div>` : "");

  const aplBox = $("wf-sim-apl");
  aplBox.querySelectorAll("[data-wfs-tennokai]").forEach((el) => el.addEventListener("click", () => {
    st.tennokai = el.dataset.wfsTennokai === "1";
    renderWfSim();
  }));
  aplBox.querySelectorAll("[data-wfs-add]").forEach((b) => b.addEventListener("click", () => {
    const k = b.dataset.wfsAdd;
    if (k === "operator") {
      st.rules.unshift({ action: { do: "operator", sling: true, ability: false }, when: { if: "once" } });
    } else {
      st.rules.push({ action: { do: "cast", ability: k }, when: { if: "always" } });
    }
    renderWfSim();
  }));
  aplBox.querySelectorAll("[data-wfs-del]").forEach((b) => b.addEventListener("click", () => {
    st.rules.splice(Number(b.dataset.wfsDel), 1);
    renderWfSim();
  }));
  aplBox.querySelectorAll("[data-wfs-up]").forEach((b) => b.addEventListener("click", () => {
    const i = Number(b.dataset.wfsUp);
    if (i > 0) { [st.rules[i - 1], st.rules[i]] = [st.rules[i], st.rules[i - 1]]; renderWfSim(); }
  }));
  aplBox.querySelectorAll("[data-wfs-down]").forEach((b) => b.addEventListener("click", () => {
    const i = Number(b.dataset.wfsDown);
    if (i < st.rules.length - 1) { [st.rules[i + 1], st.rules[i]] = [st.rules[i], st.rules[i + 1]]; renderWfSim(); }
  }));
  aplBox.querySelectorAll("[data-wfs-mode]").forEach((el) => el.addEventListener("click", () => {
    const r = st.rules[Number(el.dataset.wfsMode)];
    if (r) { setWhen(r, el.dataset.s, 0); renderWfSim(); }
  }));
  aplBox.querySelectorAll("[data-wfs-lead]").forEach((el) => el.addEventListener("change", () => {
    const r = st.rules[Number(el.dataset.wfsLead)];
    if (r) { setWhen(r, "keep", Number(el.value) || 0); renderWfSim(); }
  }));
  aplBox.querySelectorAll("[data-wfs-part]").forEach((el) => el.addEventListener("click", () => {
    const i = Number(el.dataset.wfsPart);
    const r = st.rules[i];
    if (!r) return;
    r.action[el.dataset.k] = !r.action[el.dataset.k];
    if (!r.action.sling && !r.action.ability && !r.action.ability2 && !r.action.slam && !r.action.finisher && !r.action.tauron) {
      st.rules.splice(i, 1);
    }
    renderWfSim();
  }));
  $("wf-sim-mode").addEventListener("change", (e) => { st.mode = e.target.value; });

  // 2 · Target & Scenario controls.
  const enemies = allEnemies();
  if (!enemies.some((e) => e.id === st.enemy) && enemies.length) st.enemy = enemies[0].id;
  const isValkyr = wf.frame === "valkyr" || wf.frame === "valkyr_prime";
  $("wf-sim-scenario").innerHTML = `<div class="wf-sim-grid">`
    + `<label>${escHtml(tr("Enemy"))}<select id="wf-sim-enemy">${enemies.map((e) =>
      `<option value="${escHtml(e.id)}"${e.id === st.enemy ? " selected" : ""}>${escHtml(e.name)}</option>`).join("")}</select></label>`
    + `<label>${escHtml(tr("Level"))}<input type="number" id="wf-sim-level" min="1" max="9999" value="${st.level}"></label>`
    + `<label>${escHtml(tr("Targets"))}<input type="number" id="wf-sim-targets" min="1" max="25" value="${st.targets}"></label>`
    + `<label>${escHtml(tr("Duration (s)"))}<input type="number" id="wf-sim-dur" min="5" max="600" value="${st.duration_seconds}"></label>`
    + `<label>${escHtml(tr("Runs"))}<input type="number" id="wf-sim-runs" min="1" max="1000" value="${st.runs}"></label>`
    + `<label>${escHtml(tr("Starting Combo"))}<input type="number" id="wf-sim-combo" min="0" max="220" value="${st.melee_combo}"></label>`
    + (isValkyr ? `<label>${escHtml(tr("Starting Rage %"))}<input type="number" id="wf-sim-rage" min="0" max="300" value="${st.valkyr_rage}"></label>` : "")
    + `<label class="check"><input type="checkbox" id="wf-sim-sp"${st.steel_path ? " checked" : ""}> ${escHtml(tr("Steel Path"))}</label>`
    + `<label class="check"><input type="checkbox" id="wf-sim-eximus"${st.eximus ? " checked" : ""}> ${escHtml(tr("Eximus"))}</label>`
    + `<label class="check"><input type="checkbox" id="wf-sim-combo-lock"${st.melee_combo_lock ? " checked" : ""}> ${escHtml(tr("Maintain combo"))}</label>`
    + (isValkyr ? `<label class="check"><input type="checkbox" id="wf-sim-rage-lock"${st.valkyr_rage_lock ? " checked" : ""}> ${escHtml(tr("Lock Rage"))}</label>` : "")
    + `</div>`;

  $("wf-sim-enemy").onchange = (e) => { st.enemy = e.target.value; };
  $("wf-sim-level").onchange = (e) => { st.level = Math.max(1, Math.min(9999, Number(e.target.value) || 225)); };
  $("wf-sim-targets").onchange = (e) => { st.targets = Math.max(1, Math.min(25, Number(e.target.value) || 1)); };
  $("wf-sim-dur").onchange = (e) => { st.duration_seconds = Math.max(5, Math.min(600, Number(e.target.value) || 30)); };
  $("wf-sim-runs").onchange = (e) => { st.runs = Math.max(1, Math.min(1000, Number(e.target.value) || 32)); };
  $("wf-sim-combo").onchange = (e) => { st.melee_combo = Math.max(0, Math.min(220, Number(e.target.value) || 0)); };
  $("wf-sim-sp").onchange = (e) => { st.steel_path = e.target.checked; };
  $("wf-sim-eximus").onchange = (e) => { st.eximus = e.target.checked; };
  $("wf-sim-combo-lock").onchange = (e) => { st.melee_combo_lock = e.target.checked; };
  if (isValkyr) {
    $("wf-sim-rage").onchange = (e) => { st.valkyr_rage = Math.max(0, Math.min(300, Number(e.target.value) || 0)); };
    $("wf-sim-rage-lock").onchange = (e) => { st.valkyr_rage_lock = e.target.checked; };
  }

  $("wf-sim-run").onclick = () => runWfSim(w, st);
  renderWfSimResults(st.lastResult);
}

async function runWfSim(w, st) {
  const btn = $("wf-sim-run");
  const status = $("wf-sim-status");
  btn.disabled = true;
  status.textContent = tr("Simulating…");
  try {
    const exRes = wfExActiveStateFor(w);
    const seat = headlessSeat(META, exRes.state, wfPayload());
    const castAbilities = [];
    const seen = new Set();
    for (const r of st.rules) {
      const a = r.action || {};
      if (a.do === "cast" && a.ability !== w.summoned_by && !seen.has(a.ability)) {
        seen.add(a.ability);
        castAbilities.push({ id: a.ability });
      }
    }
    const buffs = {};
    if (st.melee_combo > 0 || st.melee_combo_lock) {
      buffs.melee_combo = { stacks: st.melee_combo, locked: st.melee_combo_lock };
    }
    if ((wf.frame === "valkyr" || wf.frame === "valkyr_prime") && (st.valkyr_rage > 0 || st.valkyr_rage_lock)) {
      buffs.valkyr_rage = { stacks: st.valkyr_rage, locked: st.valkyr_rage_lock };
    }
    const hasTennokai = wfSimHasTennokai(exRes.state, w);
    const isCustomApl = st.rules.length > 0 || (hasTennokai && !st.tennokai);
    const actionForMode = (m) => ({
      base: "shoot", incarnon: "shoot", heat: "shoot", electricity: "shoot", cold: "shoot",
    }[m] || m);
    const fullApl = isCustomApl
      ? [
        ...st.rules,
        ...(hasTennokai && st.tennokai && st.mode !== "heavy" && st.mode !== "heavy_slam"
          ? [{ action: { do: "heavy" }, when: { if: "tennokai" } }]
          : []),
        { action: { do: actionForMode(st.mode) }, when: { if: "always" } },
      ]
      : [];
    const req = {
      ...seat,
      mode: isCustomApl ? "custom" : st.mode,
      form: st.mode,
      enemy: st.enemy,
      level: st.level,
      steel_path: st.steel_path,
      eximus: st.eximus,
      targets: st.targets,
      duration_seconds: st.duration_seconds,
      runs: st.runs,
      abilities: castAbilities,
      apl: fullApl,
      buffs,
    };
    const r = await api("/api/simulate", req);
    if (!r || r.ok === false) throw new Error((r && r.error) || "simulation failed");
    if (req.wielder?.operator?.school) track("operator.run", req.wielder.operator.school, req.runs);
    st.lastResult = { ...r, _mode: isCustomApl ? "custom" : st.mode };
    status.textContent = "";
    renderWfSimResults(r);
  } catch (e) {
    status.textContent = "";
    $("wf-sim-results").innerHTML = `<div class="error">${escHtml(String(e.message || e))}</div>`;
  } finally {
    btn.disabled = false;
  }
}

function renderWfSimResults(r) {
  const box = $("wf-sim-results");
  if (!r) {
    box.innerHTML = `<div class="sb-empty">${escHtml(tr("Click Run simulation to execute the Warframe APL."))}</div>`;
    return;
  }
  const fmtInt = (v) => (Number.isFinite(v) ? Math.round(v).toLocaleString() : "—");
  const fmtDec = (v, d = 2) => (Number.isFinite(v) ? v.toFixed(d) : "—");
  const dps = Number.isFinite(r.dps) ? r.dps : null;
  const kills = Number.isFinite(r.kills) ? r.kills : null;
  const dur = Number.isFinite(r.duration) && r.duration > 0 ? r.duration : null;
  const kpm = kills != null && dur ? (kills / dur) * 60 : null;
  const ttk = Number.isFinite(r.ttk) ? r.ttk : (r.ttk && Number.isFinite(r.ttk.mean) ? r.ttk.mean : null);
  const fr = r.frame || null;
  const kpis = [
    [tr("Sustained DPS"), dps != null ? fmtInt(dps) : "—", Number.isFinite(r.dps_se) ? `± ${fmtInt(r.dps_se)}` : ""],
    [tr("Kills / min"), kpm != null ? fmtDec(kpm, 1) : "—", kills != null ? `${fmtDec(kills, 1)} ${tr("kills")}` : ""],
    [tr("Mean TTK"), ttk != null ? `${fmtDec(ttk, 2)} s` : "—", ""],
    fr ? [tr("Ability Strength"), `${Math.round(fr.ability_strength * 100)}%`,
      fr.summon_strength != null ? `${tr("summoned at")} ${Math.round(fr.summon_strength * 100)}%` : ""] : null,
  ].filter(Boolean);
  const aplLines = Array.isArray(r.apl) ? r.apl.join("\n") : (typeof r.apl === "string" ? r.apl : "");
  const modeTag = r._mode ? ` · ${tr("Mode")}: ${r._mode}` : "";
  box.innerHTML = `<div class="wf-sim-kpis">${kpis.map(([k, v, sub]) =>
    `<div class="wf-sim-kpi"><div class="k">${escHtml(k)}</div><div class="v">${escHtml(v)}</div>${sub ? `<div class="sub">${escHtml(sub)}</div>` : ""}</div>`).join("")}</div>`
    + (aplLines ? `<div class="sb-h">${escHtml(tr("Executed APL") + modeTag)}</div><pre class="wf-sim-apl-code">${escHtml(aplLines)}</pre>` : "");
}

const equipmentLibraries = new Map(), equipmentUploads = new Map();
const equipmentScope = (kind, id) => kind + ":" + id;
const companionLibraryPayload = () => ({companion:comp.companion,
  assembly:comp.assembly, gilded:comp.gilded, gild_polarity:comp.gild_polarity || undefined,
  mods:comp.slots.filter(s => s.mod).map(s => ({id:s.mod, rank:s.rank}))});
const equipmentBase = (kind, id) => kind === "warframe" ? warframePath(wfFrames().find(f => f.id === id)) : companionPath(compHost(id));
const equipmentStatus = (kind, text) => {
  const el = $(kind === "warframe" ? "wf-library-status" : "comp-library-status");
  if (el) el.textContent = text;
};

function scheduleEquipmentPublish(kind, build) {
  const snapshot = JSON.parse(JSON.stringify(build));
  delete snapshot.operator;
  const id = snapshot.frame || snapshot.companion, key = equipmentScope(kind, id);
  clearTimeout(equipmentUploads.get(key)?.timer);
  const job = {kind, build:snapshot};
  equipmentUploads.set(key, job);
  const status = text => {
    if ((kind === "warframe" ? wf?.frame : comp?.companion) === id) equipmentStatus(kind, text);
  };
  const run = async () => {
    if (equipmentUploads.get(key) !== job) return;
    try {
      const checked = await api("/api/equipment/build", {kind, build:snapshot});
      if (equipmentUploads.get(key) !== job) return;
      if (!checked?.ok) throw new Error("admission unavailable");
      if (!checked.accepted) { status(""); return; }
      const storage = "wfsim-equipment-uploaded-" + key;
      let sent;
      try { sent = JSON.parse(localStorage.getItem(storage) || "[]"); } catch { sent = []; }
      if (!Array.isArray(sent)) sent = [];
      if (sent.includes(checked.id)) { status(tr("Submitted to the public library")); return; }
      status(tr("Adding to the public library…"));
      const response = await fetch("/api/equipment/submit", {method:"POST", headers:{"content-type":"application/json"},
        body:JSON.stringify(checked.record)});
      const result = await response.json();
      if (!response.ok || !result.ok || !result.queued) throw new Error("upload failed");
      try { localStorage.setItem(storage, JSON.stringify(sent.concat(checked.id).slice(-128))); } catch (_) { /* storage is optional */ }
      equipmentLibraries.delete(key);
      if (equipmentUploads.get(key) === job) status(tr("Submitted to the public library"));
    } catch (_) {
      if (equipmentUploads.get(key) !== job) return;
      status(tr("Could not upload; retrying"));
      job.timer = setTimeout(run, 15000);
    }
  };
  job.timer = setTimeout(run, 1500);
}

function equipmentState(record) {
  const b = JSON.parse(JSON.stringify(record.build));
  if (record.kind === "warframe") {
    const state = wfBlank(b.frame);
    state.slots = b.mods.concat([b.exilus, b.aura]).map(p => ({mod:p.id, rank:p.rank ?? null, pol:wfMod(p.id)?.polarity || null}));
    state.arcanes = b.arcanes.map(p => ({id:p.id, rank:p.rank ?? null}));
    state.shards = b.shards;
    state.helminth = b.helminth || {slot:0, ability:null};
    return state;
  }
  return {companion:b.companion, assembly:b.assembly, gilded:b.gilded !== false, gild_polarity:b.gild_polarity,
    slots:b.mods.map(p => ({mod:p.id, rank:p.rank ?? null, pol:compMod(p.id)?.polarity || null}))};
}

async function readEquipmentLibrary(kind, id, more = false) {
  const key = equipmentScope(kind, id);
  let entry = equipmentLibraries.get(key);
  if (entry?.pending || (more && !entry?.next)) return;
  if (!entry || !more) entry = {rows:[], next:null};
  entry.pending = true; entry.error = false; equipmentLibraries.set(key, entry);
  try {
    const response = await fetch("/api/equipment/library", {method:"POST", headers:{"content-type":"application/json"},
      body:JSON.stringify({kind, equipment:id, after:more ? entry.next : undefined})});
    const result = await response.json();
    if (!response.ok || !result.ok) throw new Error("library unavailable");
    entry.rows.push(...result.builds); entry.next = result.next;
  } catch (_) {
    entry.error = true;
    setTimeout(() => {
      if (equipmentLibraries.get(key) === entry) readEquipmentLibrary(kind, id);
    }, 15000);
  }
  entry.pending = false;
  if (kind === "warframe" && wf?.frame === id) renderWarframeLibrary();
  if (kind === "companion" && comp?.companion === id) renderCompanionLibrary();
}

function openEquipmentBuild(kind, id, state, preset) {
  flushPresetSaves();
  const domain = kind === "warframe" ? WF_BUILDS : COMP_BUILDS;
  let p = preset;
  if (!p) {
    const own = presetListWithIds(domain, id);
    p = presetEntry(newPresetName(own, domain), state);
    storePresetList(domain, own.concat(p), id);
  }
  if (kind === "warframe") { wfActive = p.id; wfBarCfg().setActive(p.id); wfApply(p.state); }
  else { compActive = p.id; compBarCfg().setActive(p.id); comp = compNormalize(p.state, id); }
  nav(equipmentBase(kind, id) + "/builder?build=" + encodeURIComponent(p.id));
}

function renderEquipmentLibrary(kind, id, box) {
  const previousSearch = box.querySelector("[data-equipment-search]");
  if (previousSearch?.dataset.composing === "true") {
    previousSearch.addEventListener("compositionend", () => queueMicrotask(() => renderEquipmentLibrary(kind, id, box)), {once:true});
    return;
  }
  const query = previousSearch?.value || "", focused = previousSearch === document.activeElement;
  const key = equipmentScope(kind, id), base = equipmentBase(kind, id);
  const own = presetListWithIds(kind === "warframe" ? WF_BUILDS : COMP_BUILDS, id);
  const entry = equipmentLibraries.get(key);
  const card = state => kind === "warframe" ? warframeLibraryCard(state, id) : companionPresetInfo(state);
  box.innerHTML = `<div class="library-toolbar"><div class="library-toolbar-row"><b>${escHtml(tr("Build Library"))}</b>`
    + `<a class="ghost-btn small" href="${base}/builder">${escHtml(tr("Builder"))} →</a></div>`
    + `<input class="slotf-search" type="search" placeholder="${escHtml(tr("Search builds"))}" data-equipment-search></div>`
    + `<h2 class="sb-h">${escHtml(tr("Saved builds on this browser"))} · ${own.length}</h2>`
    + own.map(p => `<article class="wf-library-entry"><div class="wf-library-build-head"><b>${escHtml(p.name)}</b>`
      + `<a class="ghost-btn small" data-wf-library-open="${escHtml(p.id)}" href="${base}/builder?build=${encodeURIComponent(p.id)}">${escHtml(tr("Open"))}</a></div>`
      + `<div class="fd-card">${card(p.state)}</div></article>`).join("")
    + (!own.length ? `<div class="sim-empty">${escHtml(tr("No saved builds yet"))}</div>` : "")
    + `<h2 class="sb-h">${escHtml(tr("Public builds"))}</h2>`
    + (entry?.rows || []).map(row => `<article class="wf-library-entry"><div class="wf-library-build-head"><b>${escHtml(row.id.slice(0,8))}</b>`
      + `<button type="button" class="ghost-btn small" data-equipment-copy="${row.id}">${escHtml(tr("Copy to Builder"))}</button></div>`
      + `<div class="fd-card">${card(equipmentState(row))}</div></article>`).join("")
    + (entry?.pending || !entry ? `<div class="sim-empty">${loadingHtml()}</div>` : entry.error
      ? `<div class="sim-empty">${escHtml(tr("The public library is unavailable"))}</div>` : !entry.rows.length
        ? `<div class="sim-empty">${escHtml(tr("No public builds yet"))}</div>` : "")
    + (entry?.next ? `<button type="button" class="ghost-btn" data-equipment-more>${escHtml(tr("Load more"))}</button>` : "");
  box.querySelectorAll("[data-wf-library-open]").forEach(a => a.onclick = event => {
    event.preventDefault(); openEquipmentBuild(kind, id, null, own.find(p => p.id === a.dataset.wfLibraryOpen));
  });
  box.querySelectorAll("[data-equipment-copy]").forEach(button => button.onclick = () => {
    const row = entry.rows.find(row => row.id === button.dataset.equipmentCopy);
    openEquipmentBuild(kind, id, equipmentState(row));
  });
  const more = box.querySelector("[data-equipment-more]");
  if (more) more.onclick = () => readEquipmentLibrary(kind, id, true);
  const input = box.querySelector("[data-equipment-search]");
  input.value = query;
  input.addEventListener("compositionstart", () => { input.dataset.composing = "true"; });
  input.addEventListener("compositionend", () => { delete input.dataset.composing; });
  const filter = () => box.querySelectorAll(".wf-library-entry").forEach(row => {
    row.hidden = !squash(row.textContent.toLowerCase()).includes(squash(input.value.toLowerCase()));
  });
  onTyped(input, filter); filter();
  if (focused) input.focus();
  if (!entry) readEquipmentLibrary(kind, id);
}

const companionEditorRoute = () => /\/builder\/?$/.test(location.pathname) || !!EMBED || new URLSearchParams(location.search).has("build");

function renderCompanionLibrary() {
  if (!comp || $("companion-page").hidden) return;
  const base = companionPath(compHost(comp.companion));
  const editor = companionEditorRoute();
  $("comp-module-tabs").innerHTML = [["", "Build Library"], ["/builder", "Builder"]]
    .map(([suffix, label]) => `<a class="mtab${editor === (suffix === "/builder") ? " sel" : ""}" href="${base + suffix}">${escHtml(tr(label))}</a>`).join("");
  $("comp-module-tabs").hidden = !!EMBED;
  ["preset-bar-companions", "comp-body-block", "comp-mods-block", "comp-catalogue-block"].forEach(id => $(id).hidden = !editor);
  $("comp-library").hidden = editor;
  if (!editor) renderEquipmentLibrary("companion", comp.companion, $("comp-library"));
}
