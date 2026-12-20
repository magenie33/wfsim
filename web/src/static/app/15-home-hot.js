// ---- Popularity: every buildable item, ranked by recent usage ------------
//
// docs/ANALYTICS.md §"Shown publicly". Weapons rank by finished simulations or
// searches (`scores`); Warframes and Companions rank by builder usage
// (`warframes`, `companions`); Operator Focus schools rank by combined builder
// configuration and finished simulation/search usage (`operators`, from
// `operator.used`), each over the last 30 finished days (`/api/popularity`).
// The PLACE and relative bar are shown, never the count behind them. Top 9 show
// (3 podium + 6 two-column rows); the rest is one click away.

/// `/api/popularity`'s answer; null while unasked, false where it is not offered.
let hotScores = null;
let hotAsk = null;
let hotSlot = "all";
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
        tags: [tr("Builder")],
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
  if (hotSlot !== "all" && !slots.some((sl) => sl.id === hotSlot)) hotSlot = "all";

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
  const tabsHtml = `<button type="button" class="htab${hotSlot === "all" ? " on" : ""}" data-hslot="all">${escHtml(tr("All"))}<span class="hcnt">${allEntries.filter((e) => e.score > 0).length}</span></button>`
    + slots.map((sl) => {
      const cnt = allEntries.filter((e) => e.slot === sl.id && e.score > 0).length;
      return `<button type="button" class="htab${hotSlot === sl.id ? " on" : ""}" data-hslot="${escHtml(sl.id)}">${escHtml(tr(sl.name))}<span class="hcnt">${cnt}</span></button>`;
    }).join("");

  const filterHtml = isWeaponSlot
    ? `<details class="slotf-box hot-filters"${open ? " open" : ""}><summary>${escHtml(tr("Filters"))}${
        activeFilters ? ` <span class="bcnt">${activeFilters}</span>` : ""}</summary>${
        slotFilterRows(pool.map((e) => e.weapon), hotFilter)}</details>`
    : "";

  const podiumHtml = podium.length
    ? `<div class="hot-podium">${podium.map((e, i) => `<a class="pod-card r${i + 1}" href="${escHtml(e.href)}">
        <div class="pod-head">
          <span class="pod-rank">#0${i + 1}</span>
          <span class="pod-kind">${escHtml(e.kind)}</span>
        </div>
        <div class="pod-body">
          ${hotArtHtml(e, "pod-art")}
          <div class="pod-info">
            <div class="pod-name">${escHtml(e.name)}</div>
            <div class="pod-tags">${e.tags.map((t) => `<span>${escHtml(t)}</span>`).join("")}</div>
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
            <div class="hmeta">${pct ? `<span class="hot-bar" aria-hidden="true"><i style="width:${pct}%"></i></span>` : ""}<span class="hsub">${escHtml(e.tags.join(" · "))}</span></div>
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
