// ---- Home benchmark leaders & popularity ranking -------------------------
//
// Benchmark leaders read the published static index (`benchIndexOf`) for the
// selected ruler, defaulting to riven-free builds (`plain`) inside one weapon
// slot at a time. Popularity ranks buildable items by deduplicated 28-day reach
// (`/api/popularity`), defaulting to a single slot so categories never mix on
// the top-3 podium.

/// Home benchmark showcase state.
let homeBenchRuler = null;
let homeBenchSlot = null;
let homeBenchView = "plain";
const HOME_BENCH_SHOWN = 9;
const homeBenchFallback = new Map();

function homeBenchCurrent() {
  const list = benchList();
  return list.find((b) => b.id === homeBenchRuler) || list[0] || null;
}

function homeBenchRulers() {
  // Show one primary representative per benchmark family in the compact home picker.
  const seen = new Set(), out = [];
  for (const b of benchList()) {
    const base = b.base || b.id;
    if (seen.has(base)) continue;
    seen.add(base);
    out.push(b);
  }
  return out;
}

function homeBenchIndexOf(cur) {
  const live = benchIndexOf(cur);
  if (live.index) return live.index;
  const key = cur?.cell_dir || "";
  return homeBenchFallback.get(key)?.index || null;
}

function homeBenchEntriesFor(cur, idx, weapons, view) {
  const accept = (r) => view === "all" || (view === "riven") === rowHasRiven(r);
  const out = [];
  for (const w of weapons) {
    const wRows = (idx && idx[w.id]) || [];
    let best = null, bestMode = (w.modes || ["base"])[0];
    for (const m of w.modes || ["base"]) {
      const rows = wRows
        .filter((r) => r.benchmark === cur.id && (r.mode || "base") === m)
        .filter(accept);
      const row = rows.length ? rows.reduce((a, r) => (r.score > a.score ? r : a), rows[0]) : null;
      if (row && (!best || row.score > best.score)) { best = row; bestMode = m; }
    }
    if (best) out.push({ w, mode: bestMode, row: best });
  }
  return out.sort((a, b) => b.row.score - a.row.score);
}

function homeBenchLink(cur, e) {
  return localizedAppPath(`${weaponPath(e.w.id)}/builder?bench=${encodeURIComponent(cur.id)}&mode=${encodeURIComponent(e.mode)}&riven=${rowHasRiven(e.row) ? 1 : 0}`);
}

function renderHomeBench() {
  const box = $("home-bench");
  if (!box || !META) return;
  const cur = homeBenchCurrent();
  if (!cur) { box.hidden = true; box.innerHTML = ""; return; }
  const leaders = benchIndexOf(cur);
  const key = cur.cell_dir || "";
  const refreshAfterLoad = () => {
    if ($("home-bench") && !$("home-page")?.hidden) {
      renderHomeBench();
      if (box && !box.hidden && !$("home-nav")?.querySelector('[data-anchor="home-bench"]')) renderHome();
    }
  };
  if (!leaders.index && !leaders.asking && !leaders.lost) {
    leaders.load().then(refreshAfterLoad);
  }
  // When the live paginated catalog is absent (e.g. local dev server), read the
  // static published index file if present.
  if (!leaders.index && leaders.lost) {
    let fb = homeBenchFallback.get(key);
    if (!fb) {
      fb = { index: null, asking: true };
      homeBenchFallback.set(key, fb);
      const path = `${key ? `/board/${key}` : "/board"}/index.json`;
      fetchJson(path).then((data) => {
        fb.index = data && typeof data === "object" ? data : {};
      }).finally(() => { fb.asking = false; refreshAfterLoad(); });
    }
  }
  const idx = homeBenchIndexOf(cur);
  if (!idx) { box.hidden = true; box.innerHTML = ""; return; }

  const weaponSlots = ((META && META.equipment_slots) || []).filter((sl) => sl.holds === "weapon");
  const slotPools = weaponSlots.map((sl) => {
    const ws = (META.weapons || []).filter((w) => w.slot === sl.id && (sl.id === "exalted" ? true : !w.exalted));
    const allMeasured = homeBenchEntriesFor(cur, idx, ws, "all");
    return { slot: sl, ws, totalMeasured: allMeasured.length };
  }).filter((x) => x.totalMeasured > 0);

  if (!slotPools.length) { box.hidden = true; box.innerHTML = ""; return; }
  if (!homeBenchSlot || !slotPools.some((x) => x.slot.id === homeBenchSlot)) {
    const pref = slotPools.find((x) => x.slot.id === "primary") || slotPools[0];
    homeBenchSlot = pref.slot.id;
  }

  const activePool = slotPools.find((x) => x.slot.id === homeBenchSlot) || slotPools[0];
  const rows = homeBenchEntriesFor(cur, idx, activePool.ws, homeBenchView);
  const shown = rows.slice(0, HOME_BENCH_SHOWN);
  const podium = shown.slice(0, 3);
  const rest = shown.slice(3);
  const maxScore = shown.length ? shown[0].row.score : 1;
  const pctOf = (s) => (maxScore > 0 && s > 0 ? Math.max(8, Math.round((s / maxScore) * 100)) : 0);
  const metric = metricLabel(metricOf((cur.scenario || {}).metric));
  const scoreText = (r) => (r.shown != null ? String(r.shown) : r.score.toFixed(2));
  const gapMark = (w) => (w.unmodeled || []).length
    ? ` <span class="bgap" title="${escHtml(tr("this weapon has unmodelled mechanics — see the limits below") + ": " + gapsOf(w).map(trGap).join(" · "))}">◈</span>`
    : "";

  const rulers = homeBenchRulers();
  const rulerSelect = rulers.length > 1
    ? `<select class="hb-select" aria-label="${escHtml(tr("Benchmark"))}">${rulers.map((b) =>
      `<option value="${escHtml(b.id)}"${b.id === cur.id ? " selected" : ""}>${escHtml(benchShort(b.id))}</option>`).join("")}</select>`
    : `<span class="home-sec-sub">${escHtml(benchShort(cur.id))}</span>`;

  const benchParams = new URLSearchParams();
  if (cur !== benchList()[0]) benchParams.set("ruler", cur.id);
  if (activePool.slot.id) benchParams.set("slot", activePool.slot.id);
  if (homeBenchView !== "all") benchParams.set("riven", homeBenchView);
  const benchHref = localizedAppPath(`/benchmark${benchParams.toString() ? "?" + benchParams.toString() : ""}`);

  const slotTabs = slotPools.map((x) => {
    const cnt = homeBenchEntriesFor(cur, idx, x.ws, homeBenchView).length;
    return `<button type="button" class="htab${x.slot.id === activePool.slot.id ? " on" : ""}" data-hbslot="${escHtml(x.slot.id)}">${escHtml(tr(x.slot.name))}<span class="hcnt">${cnt}</span></button>`;
  }).join("");

  const viewChips = [["plain", "No riven"], ["all", "All builds"], ["riven", "Riven only"]].map(([val, label]) =>
    `<button type="button" class="bchip${homeBenchView === val ? " sel" : ""}" data-hbview="${val}">${escHtml(tr(label))}</button>`
  ).join("");

  const podiumHtml = podium.length
    ? `<div class="hot-podium hb-podium">${podium.map((e, i) => {
      const tags = hotWeaponTags(e.w);
      return `<a class="pod-card gold-spot r${i + 1}" href="${escHtml(homeBenchLink(cur, e))}">
        <div class="pod-head">
          <span class="pod-rank">#0${i + 1}</span>
          <span class="pod-kind">${escHtml(tags.join(" · "))}</span>
        </div>
        <div class="hb-stage">${imgTag(IMG(e.w.image), "hb-art")}</div>
        <div class="hb-foot">
          <div class="pod-name">${escHtml(weaponEntryName(e.w))}${gapMark(e.w)}</div>
          <div class="hb-score-row">
            <span class="hb-score">${escHtml(scoreText(e.row))}</span>
            <span class="hb-unit">${escHtml(metric)}</span>
          </div>
          <div class="heat-track" aria-hidden="true"><div class="heat-fill" style="width:${pctOf(e.row.score)}%"></div></div>
        </div>
      </a>`;
    }).join("")}</div>`
    : "";

  const restHtml = rest.length
    ? `<div class="hot-list">${rest.map((e, i) => {
      const idx = podium.length + i + 1;
      const tags = hotWeaponTags(e.w);
      return `<a class="hrow" href="${escHtml(homeBenchLink(cur, e))}">
        <span class="hrank">${String(idx).padStart(2, "0")}</span>
        <span class="hart">${imgTag(IMG(e.w.image), "")}</span>
        <div class="hmain">
          <div class="hname">${escHtml(weaponEntryName(e.w))}${gapMark(e.w)}</div>
          <div class="hmeta"><span class="hot-bar" aria-hidden="true"><i style="width:${pctOf(e.row.score)}%"></i></span><span class="hsub">${escHtml(tags.join(" · "))}</span></div>
        </div>
        <span class="hb-row-score"><b>${escHtml(scoreText(e.row))}</b><small>${escHtml(metric)}</small></span>
      </a>`;
    }).join("")}</div>`
    : "";

  box.hidden = false;
  box.innerHTML = `<div class="hot-top hb-head">
      <h2 class="home-h">${escHtml(tr("Benchmark"))}</h2>
      <div class="hb-head-right">
        ${rulerSelect}
        <a class="home-more-link" href="${escHtml(benchHref)}">${escHtml(tr("All"))} →</a>
      </div>
    </div>
    <div class="hb-toolbar">
      <div class="hot-tabs">${slotTabs}</div>
      <div class="hb-views" role="group" aria-label="${escHtml(tr("Builds"))}">${viewChips}</div>
    </div>
    ${shown.length ? `${podiumHtml}${restHtml}` : `<div class="sim-empty">${escHtml(tr("No weapon matches these filters."))}</div>`}`;

  box.querySelectorAll("[data-hbslot]").forEach((el) => {
    el.onclick = () => { homeBenchSlot = el.dataset.hbslot; renderHomeBench(); };
  });
  box.querySelectorAll("[data-hbview]").forEach((el) => {
    el.onclick = () => { homeBenchView = el.dataset.hbview; renderHomeBench(); };
  });
  const sel = box.querySelector(".hb-select");
  if (sel) {
    sel.onchange = () => {
      homeBenchRuler = sel.value;
      renderHomeBench();
    };
  }
}

/// `/api/popularity`'s answer; null while unasked, false where it is not offered.
let hotScores = null;
let hotAsk = null;
let hotSlot = null;
let hotFilter = slotFilterNew();
let hotAll = false;
const HOT_SHOWN = 9;

const HOT_COMPANION_KIND = {
  sentinel: "Sentinel",
  kavat: "Kavat",
  kubrow: "Kubrow",
  vulpaphyla: "Vulpaphyla",
  predasite: "Predasite",
  hound: "Hound",
  moa: "MOA",
  helminth: "Helminth Charger",
};

const HOT_FOCUS_SCHOOLS = [
  { id: "madurai", name: "Madurai", pol: "Madurai_Pol.svg" },
  { id: "naramon", name: "Naramon", pol: "Naramon_Pol.svg" },
  { id: "vazarin", name: "Vazarin", pol: "Vazarin_Pol.svg" },
  { id: "zenurik", name: "Zenurik", pol: "Zenurik_Pol.svg" },
  { id: "unairu", name: "Unairu", pol: "Unairu_Pol.svg" },
];

function loadHot() {
  if (hotScores !== null || hotAsk) return;
  hotAsk = fetch("/api/popularity")
    .then((r) => (r.ok ? r.json() : null))
    .then((j) => { hotScores = j && j.ok ? j : false; }, () => { hotScores = false; })
    .finally(() => { hotAsk = null; renderHomeHot(); });
}

function hotSlotLabel(slotId) {
  const sl = ((META && META.equipment_slots) || []).find((x) => x.id === slotId);
  return sl ? tr(sl.name) : tr(slotId);
}

function hotWeaponTags(w) {
  const cls = tr(weaponClassKey(w));
  const out = [cls];
  for (const t of w.tags || []) {
    if (t === "prime") continue;
    const lab = weaponTagLabel(t);
    if (lab && !out.includes(lab)) out.push(lab);
    if (out.length >= 2) break;
  }
  return out;
}

function hotBuildEntries() {
  const wScores = (hotScores && hotScores.scores) || {};
  const fScores = (hotScores && hotScores.warframes) || {};
  const cScores = (hotScores && hotScores.companions) || {};
  const oScores = (hotScores && hotScores.operators) || {};
  const entries = [];
  for (const w of (META && META.weapons) || []) {
    entries.push({
      slot: w.slot,
      kind: hotSlotLabel(w.slot),
      name: weaponEntryName(w),
      href: weaponPath(w.id),
      img: IMG(w.image),
      tags: hotWeaponTags(w),
      score: Number(wScores[w.id]) || 0,
      weapon: w,
    });
  }
  const wfSlot = ((META && META.equipment_slots) || []).find((x) => x.holds === "warframe");
  if (wfSlot) {
    for (const f of wfFrames()) {
      if (f.id === "prototype") continue;
      entries.push({
        slot: wfSlot.id,
        kind: tr(wfSlot.name),
        name: f.name,
        href: warframePath(f),
        img: IMG(f.image),
        tags: [],
        score: Number(fScores[f.id]) || 0,
      });
    }
  }
  const compSlot = ((META && META.equipment_slots) || []).find((x) => x.holds === "companion");
  if (compSlot) {
    for (const c of compHosts()) {
      if (c.prototype_scope) continue;
      entries.push({
        slot: compSlot.id,
        kind: tr(compSlot.name),
        name: tr(c.name),
        href: companionPath(c),
        img: null,
        tags: [tr(HOT_COMPANION_KIND[c.kind] || c.kind || "Companion")],
        score: Number(cScores[c.id]) || 0,
      });
    }
  }
  const opSlot = ((META && META.equipment_slots) || []).find((x) => x.holds === "operator");
  if (opSlot && Object.values(oScores).some((n) => Number(n) > 0)) {
    for (const s of HOT_FOCUS_SCHOOLS) {
      entries.push({
        slot: opSlot.id,
        kind: tr("Focus school"),
        name: tr(s.name),
        href: "/operator",
        img: `/pol/${s.pol}`,
        isPol: true,
        tags: [tr("Operator")],
        score: Number(oScores[s.id]) || 0,
      });
    }
  }
  return entries;
}

function hotArtHtml(item, cls) {
  if (item.img) {
    return `<span class="${cls}${item.isPol ? " is-pol" : ""}">${imgTag(item.img, "")}</span>`;
  }
  const mark = (item.kind || "?").slice(0, 2);
  return `<span class="${cls} is-empty">${escHtml(mark)}</span>`;
}

function renderHomeHot() {
  const box = $("home-hot");
  if (!box || !META) return;
  loadHot();
  box.hidden = !hotScores;
  if (!hotScores) { box.innerHTML = ""; return; }

  const allEntries = hotBuildEntries();
  const slots = ((META && META.equipment_slots) || []).filter((sl) =>
    allEntries.some((e) => e.slot === sl.id));
  // Default to a single populated slot so Focus schools and weapons never share a podium.
  if (!hotSlot || (hotSlot !== "all" && !slots.some((sl) => sl.id === hotSlot))) {
    const rankedSlot = (id) => slots.some((sl) => sl.id === id) && allEntries.some((e) => e.slot === id && e.score > 0);
    const firstRanked = slots.find((sl) => allEntries.some((e) => e.slot === sl.id && e.score > 0));
    hotSlot = rankedSlot("primary") ? "primary" : (firstRanked ? firstRanked.id : (slots[0]?.id || "all"));
  }

  const activeSlot = slots.find((sl) => sl.id === hotSlot) || null;
  const isWeaponSlot = !!(activeSlot && activeSlot.holds === "weapon");
  const pool = allEntries.filter((e) => hotSlot === "all" || e.slot === hotSlot);
  const filtered = isWeaponSlot
    ? pool.filter((e) => e.weapon && slotFilterMatch(hotFilter, e.weapon))
    : pool;
  // AN ITEM NOBODY USED HAS NO RANK: a zero sorts after every ranked item.
  const rows = filtered.sort((a, b) => b.score - a.score || a.name.localeCompare(b.name));
  const ranked = rows.filter((e) => e.score > 0).length;
  const maxScore = rows.length && rows[0].score > 0 ? rows[0].score : 0;
  const heatPct = (s) => (maxScore > 0 && s > 0 ? Math.max(8, Math.round((s / maxScore) * 100)) : 0);
  const shown = hotAll ? rows : rows.slice(0, HOT_SHOWN);
  const podium = shown.slice(0, Math.min(3, ranked));
  const rest = shown.slice(podium.length);

  const activeFilters = isWeaponSlot ? (!!hotFilter.type + !!hotFilter.cls + hotFilter.tags.length) : 0;
  const open = box.querySelector("details") ? box.querySelector("details").open : false;
  const tabsHtml = slots.map((sl) => {
    const cnt = allEntries.filter((e) => e.slot === sl.id && e.score > 0).length;
    return `<button type="button" class="htab${hotSlot === sl.id ? " on" : ""}" data-hslot="${escHtml(sl.id)}">${escHtml(tr(sl.name))}<span class="hcnt">${cnt}</span></button>`;
  }).join("")
    + `<button type="button" class="htab${hotSlot === "all" ? " on" : ""}" data-hslot="all">${escHtml(tr("All"))}<span class="hcnt">${allEntries.filter((e) => e.score > 0).length}</span></button>`;

  const filterHtml = isWeaponSlot
    ? `<details class="slotf-box hot-filters"${open ? " open" : ""}><summary>${escHtml(tr("Filters"))}${
        activeFilters ? ` <span class="bcnt">${activeFilters}</span>` : ""}</summary>${
        slotFilterRows(pool.map((e) => e.weapon), hotFilter)}</details>`
    : "";

  const podiumHtml = podium.length
    ? `<div class="hot-podium">${podium.map((e, i) => `<a class="pod-card gold-spot r${i + 1}" href="${escHtml(e.href)}">
        <div class="pod-head">
          <span class="pod-rank">#0${i + 1}</span>
          <span class="pod-kind">${escHtml(e.kind)}</span>
        </div>
        <div class="pod-body">
          ${hotArtHtml(e, "pod-art")}
          <div class="pod-info">
            <div class="pod-name">${escHtml(e.name)}</div>
            ${e.tags.length ? `<div class="pod-tags">${e.tags.map((t) => `<span>${escHtml(t)}</span>`).join("")}</div>` : ""}
          </div>
        </div>
        <div class="heat-track" aria-hidden="true"><div class="heat-fill" style="width:${heatPct(e.score)}%"></div></div>
      </a>`).join("")}</div>`
    : "";

  const restHtml = rest.length
    ? `<div class="hot-list">${rest.map((e, i) => {
        const idx = podium.length + i + 1;
        const pct = heatPct(e.score);
        return `<a class="hrow${e.score ? "" : " none"}" href="${escHtml(e.href)}">
          <span class="hrank">${e.score ? String(idx).padStart(2, "0") : "—"}</span>
          ${hotArtHtml(e, "hart")}
          <div class="hmain">
            <div class="hname">${escHtml(e.name)}</div>
            <div class="hmeta">${pct ? `<span class="hot-bar" aria-hidden="true"><i style="width:${pct}%"></i></span>` : ""}${e.tags.length ? `<span class="hsub">${escHtml(e.tags.join(" · "))}</span>` : ""}</div>
          </div>
          <span class="hkind">${escHtml(e.kind)}</span>
        </a>`;
      }).join("")}</div>`
    : "";

  box.innerHTML = `<div class="hot-top">
      <h2 class="home-h">${escHtml(tr("Popular"))}</h2>
      <div class="hot-tabs">${tabsHtml}</div>
    </div>
    ${filterHtml}
    ${rows.length ? `${podiumHtml}${restHtml}` : `<div class="sim-empty">${escHtml(tr("No item matches these filters."))}</div>`}
    ${rows.length > HOT_SHOWN ? `<div class="hot-foot"><button type="button" class="ghost-btn small hot-more">${escHtml(hotAll
      ? tr("Show the top 9") : trF("Show all {n}", { n: rows.length }))}</button></div>` : ""}`;

  box.querySelectorAll("[data-hslot]").forEach((el) => {
    el.onclick = () => { hotSlot = el.dataset.hslot; hotFilter = slotFilterNew(); hotAll = false; renderHomeHot(); };
  });
  box.querySelectorAll("[data-sf]").forEach((el) => {
    el.onclick = () => { slotFilterClick(hotFilter, el); renderHomeHot(); };
  });
  const more = box.querySelector(".hot-more");
  if (more) more.onclick = () => { hotAll = !hotAll; renderHomeHot(); };
}

// Restrained gold cursor spotlight on home podium cards (fine pointers only,
// skipped under prefers-reduced-motion).
(function initHomeSpotlight() {
  if (!matchMedia("(hover: hover) and (pointer: fine)").matches) return;
  let active = null;
  document.addEventListener("pointermove", (e) => {
    if (e.pointerType === "touch" || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const card = e.target instanceof Element ? e.target.closest(".gold-spot") : null;
    if (active && active !== card) { active.style.removeProperty("--glow-o"); active = null; }
    if (!card) return;
    active = card;
    const r = card.getBoundingClientRect();
    card.style.setProperty("--mx", `${(e.clientX - r.left).toFixed(1)}px`);
    card.style.setProperty("--my", `${(e.clientY - r.top).toFixed(1)}px`);
    card.style.setProperty("--glow-o", "1");
  }, { passive: true });
  document.addEventListener("pointerleave", () => {
    if (active) { active.style.removeProperty("--glow-o"); active = null; }
  });
})();
